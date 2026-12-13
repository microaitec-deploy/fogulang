use std::cell::{Cell, RefCell};
use ahash::AHashMap as HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::ast::*;
use super::environment::Environment;
use super::jit::{Jit, LoopKind, LoopOutcome};
use super::module::ModuleCache;
use super::ops;
use super::sched;
use crate::native::NativeObjectRef;
use super::symbol::Sym;
use super::value::{param_syms, 
    BoundMethodValue, ChanValue, ErrorValue, FnValue, ModuleValue, NativeFnValue, Str, StructBoundMethodValue,
    StructInstance, StructLayout, StructTypeValue, Value,
    ERR_VALUE_PREFIX,
};


pub enum Flow {
    Normal,
    Break,
    Continue,
    Return(Value),
}

thread_local! {
    /// The interpreter whose native code is running on this thread.
    static NATIVE: Cell<*const Interpreter> = const { Cell::new(std::ptr::null()) };
}

/// The interpreter whose compiled code is running on this thread, if any: a
/// C function called directly by compiled code (`fogu:ffi`) runs its Fogu
/// callbacks on it.
///
/// # Safety
/// The pointer is valid only while that native code is on the stack: use it
/// right away, on this thread, and do not keep it.
pub fn native_interpreter() -> Option<*const Interpreter> {
    let p = NATIVE.with(|n| n.get());
    (!p.is_null()).then_some(p)
}

/// Marks native code of an interpreter as running until dropped.
struct NativeGuard<'a> {
    interp: &'a Interpreter,
    prev: *const Interpreter,
}

impl<'a> NativeGuard<'a> {
    fn new(interp: &'a Interpreter) -> Self {
        interp.in_native.set(true);
        let prev = NATIVE.with(|n| n.replace(interp as *const _));
        NativeGuard { interp, prev }
    }
}

impl Drop for NativeGuard<'_> {
    fn drop(&mut self) {
        self.interp.in_native.set(false);
        NATIVE.with(|n| n.set(self.prev));
    }
}

pub struct Interpreter {
    globals: Rc<RefCell<Environment>>,
    module_cache: ModuleCache,
    base_dir: RefCell<PathBuf>,
    jit: RefCell<Jit>,
    jit_enabled: bool,
    jit_loop_threshold: u32,
    cur_line: Cell<u32>,
    /// File of the code being executed (for errors and `error` traces).
    cur_file: RefCell<Rc<str>>,
    pending: RefCell<Option<Value>>,
    rng: Cell<u64>,
    /// In the REPL redeclaring a name is allowed (replaces the previous one).
    redeclare_ok: Cell<bool>,
    /// `fogu:vm` timeouts and cancellations, per `fg` task: that task's
    /// loops and calls stop once its deadline passes (and it does not use the
    /// JIT meanwhile, since compiled loops cannot be interrupted). Other tasks
    /// are not affected.
    deadlines: RefCell<HashMap<usize, Deadline>>,
    /// `deadlines.len()`: the common case (none) costs one load.
    deadline_count: Cell<usize>,
    /// The scheduler's task-switch hook is installed (see `install_switch_hook`).
    switch_hook: Cell<bool>,
    /// Native (compiled) code of this interpreter is on the stack.
    in_native: Cell<bool>,
    /// The global natives alone, shared by every isolated `fogu:vm` context
    /// (built on the first one: copying them per context was most of its cost).
    vm_globals: RefCell<Option<Rc<RefCell<Environment>>>>,
    /// Function bodies run on the bytecode VM (`--engine=vm`); see `runtime/vm`.
    vm_enabled: bool,
    /// The compiled bodies (and the ones the compiler refused).
    vm_protos: vm::Protos,
}

impl Drop for Interpreter {
    fn drop(&mut self) {
        if self.switch_hook.get() {
            sched::clear_switch_hook(self as *const Interpreter as usize);
        }
    }
}

/// When a `fogu:vm` run must stop, and why.
#[derive(Clone, Copy)]
pub struct Deadline {
    pub at: std::time::Instant,
    pub timeout: std::time::Duration,
    pub cancelled: bool,
}

#[path = "vm/mod.rs"]
pub mod vm;

/// Sentinel used by `?` to unwind to the end of the function.
const PROPAGATE: &str = "\u{0}propagate";
/// The binding of a function's environment that holds its deferred calls.
const DEFER_LIST: &str = "\u{0}defer";
/// Sentinel of `?.` on `nil`: unwinds to the enclosing `OptChain`.
const OPT_NIL: &str = "\u{0}optnil";

impl Default for Interpreter {
    fn default() -> Self {
        Self::new()
    }
}

impl Interpreter {
    pub fn new() -> Self {
        let module_cache = ModuleCache::new();
        super::mark("module cache");
        let globals = Environment::new();
        {
            let mut g = globals.borrow_mut();
            for (name, value) in module_cache.natives().globals() {
                g.define_builtin(name, value);
            }
        }
        super::mark("globals");
        let jit = Jit::new();
        let jit_enabled = jit.enabled();
        let jit_loop_threshold = jit.loop_threshold();
        Self {
            globals,
            module_cache,
            base_dir: RefCell::new(PathBuf::from(".")),
            jit: RefCell::new(jit),
            jit_enabled,
            jit_loop_threshold,
            cur_line: Cell::new(0),
            cur_file: RefCell::new(Rc::from("")),
            pending: RefCell::new(None),
            redeclare_ok: Cell::new(false),
            deadlines: RefCell::new(HashMap::new()),
            deadline_count: Cell::new(0),
            switch_hook: Cell::new(false),
            in_native: Cell::new(false),
            vm_globals: RefCell::new(None),
            vm_enabled: vm::enabled(),
            vm_protos: vm::Protos::default(),
            rng: Cell::new(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(0x9E37_79B9_7F4A_7C15)
                    | 1,
            ),
        }
    }

    /// Line of the last executed statement.
    pub fn current_line(&self) -> u32 {
        self.cur_line.get()
    }

    /// File and line of the last executed statement (for errors).
    pub fn error_location(&self) -> (String, u32) {
        (self.cur_file.borrow().to_string(), self.cur_line.get())
    }

    /// The program's entry file (an import of it is a cycle, not a second run).
    pub fn enter_main(&self, path: &Path) {
        self.module_cache.enter_main(path);
    }

    pub fn set_main_file(&self, f: &str) {
        *self.cur_file.borrow_mut() = Rc::from(f);
        self.globals.borrow_mut().set_module(f);
    }

    /// `_x` fields and methods of structs are private to the module where the
    /// struct was declared (spec §26).
    fn check_private(
        &self,
        target: &Value,
        field: &str,
        env: &Rc<RefCell<Environment>>,
    ) -> Result<(), String> {
        if !field.starts_with('_') {
            return Ok(());
        }
        let Value::Struct(s) = target else {
            return Ok(());
        };
        let s = s.borrow();
        if s.module.is_some() && s.module != env.borrow().module_name() {
            return Err(format!(
                "'{}' is private to the module where '{}' was declared",
                field, s.type_name
            ));
        }
        Ok(())
    }

    /// Declares a name in the `env` scope (error if it already exists there).
    fn declare(
        &self,
        env: &Rc<RefCell<Environment>>,
        name: &str,
        value: Value,
        mutable: bool,
    ) -> Result<(), String> {
        let mut e = env.borrow_mut();
        if self.redeclare_ok.get() {
            e.define(name, value, mutable);
            Ok(())
        } else {
            e.declare(name, value, mutable)
        }
    }

    /// Enters the file (module) where the code of an environment was defined.
    /// Returns the previous position, to be restored with [`Self::leave`] on
    /// success; on error the innermost position (the error's) is kept.
    fn enter(&self, module: Option<&Rc<str>>) -> (Option<Rc<str>>, u32) {
        let line = self.cur_line.get();
        let file = module.map(|m| self.cur_file.replace(Rc::clone(m)));
        (file, line)
    }

    fn leave(&self, saved: (Option<Rc<str>>, u32)) {
        if let Some(f) = saved.0 {
            *self.cur_file.borrow_mut() = f;
        }
        self.cur_line.set(saved.1);
    }

    /// Runs `f` (which may yield to other `fg` tasks) and then restores the
    /// current position, which the other tasks may have changed.
    /// Each `fg` task keeps its own current file and line: the scheduler
    /// saves them when a task yields and restores them when it resumes.
    fn install_switch_hook(&self) {
        if self.switch_hook.replace(true) {
            return;
        }
        let me = self as *const Interpreter as usize;
        sched::set_switch_hook(
            me,
            Rc::new(move || {
                // SAFETY: as for `fg`: the interpreter outlives its tasks, and
                // the hook is removed when it is dropped.
                let it = unsafe { &*(me as *const Interpreter) };
                let file = it.cur_file.borrow().clone();
                let line = it.cur_line.get();
                Box::new(move || {
                    let it = unsafe { &*(me as *const Interpreter) };
                    *it.cur_file.borrow_mut() = file;
                    it.cur_line.set(line);
                })
            }),
        );
    }

    fn keep_loc<T>(&self, f: impl FnOnce() -> T) -> T {
        let file = self.cur_file.borrow().clone();
        let line = self.cur_line.get();
        let r = f();
        *self.cur_file.borrow_mut() = file;
        self.cur_line.set(line);
        r
    }

    /// Result of a native function: operational errors (marked with
    /// `io_err!`) become `error` values with the current position in the trace.
    fn native_result(&self, r: Result<Value, String>) -> Result<Value, String> {
        match r {
            Err(e) if e.starts_with(ERR_VALUE_PREFIX) => {
                Ok(Value::Error(Rc::new(ErrorValue {
                    message: e[ERR_VALUE_PREFIX.len()..].to_string(),
                    cause: Value::Nil,
                    trace: vec![format!("{}:{}", self.cur_file.borrow(), self.cur_line.get())],
                })))
            }
            other => other,
        }
    }

    /// `import(spec)` at run time: relative paths are resolved from the file of
    /// the code that runs it (like a static import). The module is loaded once
    /// and shared with static imports; a failure is an `error` value.
    fn dyn_import(&self, spec: &str, env: &Rc<RefCell<Environment>>) -> Value {
        let from_dir = env
            .borrow()
            .module_name()
            .and_then(|m| {
                let p = std::path::Path::new(&*m);
                let dir = p.parent().map(|d| if d.as_os_str().is_empty() { std::path::Path::new(".") } else { d });
                dir.map(|d| d.to_path_buf()).filter(|d| d.is_dir() || super::vfs::contains(d))
            })
            .unwrap_or_else(|| self.base_dir.borrow().clone());
        match self.keep_loc(|| self.module_cache.resolve(spec, &from_dir, self)) {
            Ok(imported) => imported.namespace(),
            Err(e) => {
                let msg = e.strip_prefix(ERR_VALUE_PREFIX).unwrap_or(&e).to_string();
                Value::Error(Rc::new(ErrorValue {
                    message: format!("import(\"{}\"): {}", spec, msg),
                    cause: Value::Nil,
                    trace: vec![format!("{}:{}", self.cur_file.borrow(), self.cur_line.get())],
                }))
            }
        }
    }

    /// Turns the `?` sentinel into a readable message.
    fn finish_err(&self, e: String) -> String {
        if let Some(msg) = e.strip_prefix(ERR_VALUE_PREFIX) {
            return msg.to_string();
        }
        if e == PROPAGATE {
            let msg = match self.pending.borrow_mut().take() {
                Some(Value::List(l)) => l
                    .borrow()
                    .get(1)
                    .map(|v| v.to_display_string())
                    .unwrap_or_default(),
                Some(v) => v.to_display_string(),
                None => "error".into(),
            };
            format!("{} (propagated by '?' outside a function)", msg)
        } else {
            e
        }
    }

    fn sync_jit_line(&self) {
        let l = self.jit.borrow().last_line();
        if l > 0 {
            self.cur_line.set(l);
        }
    }

    fn next_rand(&self) -> u64 {
        let mut x = self.rng.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng.set(x);
        x
    }

    pub fn set_base_dir(&self, dir: &Path) {
        *self.base_dir.borrow_mut() = dir.to_path_buf();
    }

    /// Global native names (for static name checking).
    pub fn builtin_names(&self) -> std::collections::HashSet<String> {
        self.globals.borrow().names().into_iter().collect()
    }

    pub fn globals_ref(&self) -> &Rc<RefCell<Environment>> {
        &self.globals
    }

    /// The scopes of the files this program imported, taken out of the module cache: a
    /// worker that ends empties them after this interpreter is dropped.
    pub fn take_module_scopes(&self) -> Vec<Rc<RefCell<Environment>>> {
        self.module_cache.take_scopes()
    }

    /// Prints JIT statistics (`--jit-stats` flag).
    pub fn jit_report(&self) -> String {
        self.jit.borrow().report()
    }

    pub fn interpret(&self, program: &[Stmt]) -> Result<(), String> {
        PROGRAM_NAMES.with(|n| *n.borrow_mut() = super::resolver::top_level_names(program));
        let exports = Rc::new(ModuleValue {
            name: "<main>".into(),
            exports: RefCell::new(HashMap::new()),
        });
        let env = Rc::clone(&self.globals);
        let result = (|| -> Result<(), String> {
            for stmt in program {
                match self.exec_in_module(stmt, env.clone(), &exports)? {
                    Flow::Normal => {}
                    Flow::Return(_) => return Err("'return' outside a function".into()),
                    Flow::Break => return Err("'break' outside a loop".into()),
                    Flow::Continue => return Err("'continue' outside a loop".into()),
                }
            }
            Ok(())
        })();
        sched::shutdown();
        result.map_err(|e| self.finish_err(e))
    }

    /// A global variable (for an embedding host: `crate::embed`).
    pub fn global(&self, name: &str) -> Option<Value> {
        self.globals.borrow().get(name)
    }

    /// Defines (or replaces) a global variable.
    pub fn set_global(&self, name: &str, v: Value) {
        self.globals.borrow_mut().define(name, v, true);
    }

    /// The global scope (calls made by an embedding host run in it).
    pub fn globals_env(&self) -> Rc<RefCell<Environment>> {
        Rc::clone(&self.globals)
    }

    /// Runs one REPL line; if it ends in an expression, returns its value.
    /// The `fg` tasks it started end with it.
    pub fn repl_eval(&self, program: &[Stmt]) -> Result<Option<Value>, String> {
        self.eval_global(program, true)
    }

    /// Like `repl_eval`, but tasks, servers and handlers keep running
    /// afterwards (an embedding host: `crate::embed`).
    pub fn embed_eval(&self, program: &[Stmt]) -> Result<Option<Value>, String> {
        self.eval_global(program, false)
    }

    fn eval_global(&self, program: &[Stmt], shutdown: bool) -> Result<Option<Value>, String> {
        self.redeclare_ok.set(true);
        let exports = Rc::new(ModuleValue {
            name: "<repl>".into(),
            exports: RefCell::new(HashMap::new()),
        });
        let env = Rc::clone(&self.globals);
        let mut last = None;
        let n = program.len();
        let result = (|| -> Result<(), String> {
            for (i, stmt) in program.iter().enumerate() {
                if let (true, Stmt::Expr(e)) = (i + 1 == n, stmt) {
                    last = Some(self.eval(e, env.clone())?);
                    continue;
                }
                match self.exec_in_module(stmt, env.clone(), &exports)? {
                    Flow::Normal => {}
                    Flow::Return(_) => return Err("'return' outside a function".into()),
                    Flow::Break => return Err("'break' outside a loop".into()),
                    Flow::Continue => return Err("'continue' outside a loop".into()),
                }
            }
            Ok(())
        })();
        if shutdown {
            sched::shutdown();
        }
        result.map_err(|e| self.finish_err(e))?;
        Ok(last.filter(|v| !matches!(v, Value::Nil)))
    }

    /// The deadline of the running task, if it is inside a `fogu:vm` run with one.
    pub fn deadline(&self) -> Option<Deadline> {
        if self.deadline_count.get() == 0 {
            return None;
        }
        self.deadlines.borrow().get(&sched::task_id()).copied()
    }

    /// Sets (or clears) the deadline of the task `task` (`sched::task_id()`).
    pub fn set_deadline(&self, task: usize, d: Option<Deadline>) {
        // (a sleep does not outlast it: `native::util::sleep_coop`)
        crate::native::util::set_wait_limit(task, d.map(|d| (d.at, d.timeout)));
        let mut m = self.deadlines.borrow_mut();
        match d {
            Some(d) => {
                m.insert(task, d);
            }
            None => {
                m.remove(&task);
            }
        }
        self.deadline_count.set(m.len());
    }

    /// The deadline of another task (`fogu:vm` cancellation).
    pub fn deadline_of(&self, task: usize) -> Option<Deadline> {
        self.deadlines.borrow().get(&task).copied()
    }

    /// May native code run now? `Some(deadline)`: yes, to be stopped at that
    /// deadline (`jit::deadline_ns`) if the running `fogu:vm` code has one.
    #[inline]
    fn jit_gate(&self) -> Option<Option<u64>> {
        // not while native code is already running on this interpreter (a C
        // function it called is running a Fogu callback)
        if !self.jit_enabled || self.in_native.get() {
            return None;
        }
        if self.deadline_count.get() == 0 {
            return Some(None);
        }
        match self.deadline() {
            None => Some(None),
            // cancelled: the interpreter reports it at its next check
            Some(d) if d.cancelled => None,
            Some(d) => Some(Some(super::jit::deadline_ns(d.at))),
        }
    }

    /// An error of native code: one stopped by its deadline is the timeout
    /// (or cancellation) of the `fogu:vm` run.
    fn jit_error(&self, e: String) -> String {
        if e == ops::ERR_CANCEL {
            if let Err(t) = self.check_deadline() {
                return t;
            }
        }
        e
    }

    fn check_deadline(&self) -> Result<(), String> {
        match self.deadline() {
            Some(d) if d.cancelled => Err("script execution cancelled".into()),
            Some(d) if std::time::Instant::now() >= d.at => Err(format!(
                "script execution timed out after {}",
                Value::Duration(d.timeout.as_nanos() as i64).to_display_string()
            )),
            _ => Ok(()),
        }
    }

    /// Environment for a `fogu:vm` context: only the global natives
    /// (`isolated`), or a child of this program's globals.
    pub fn vm_env(&self, isolated: bool, file: &str) -> Rc<RefCell<Environment>> {
        let parent = if isolated {
            // nothing writes to this environment: a context declares (and may
            // redeclare a native) in its own module environment, below it
            Rc::clone(self.vm_globals.borrow_mut().get_or_insert_with(|| {
                let g = Environment::new();
                for (name, value) in self.module_cache.natives().globals() {
                    g.borrow_mut().define_builtin(name, value);
                }
                g
            }))
        } else {
            Rc::clone(&self.globals)
        };
        let env = Environment::new_module(parent);
        env.borrow_mut().set_module(file);
        env
    }

    /// Runs `fogu:vm` code in `env` and returns the value of its last
    /// expression. Errors come back formatted (`file:line: runtime error: …`).
    pub fn vm_run(
        &self,
        program: &[Stmt],
        env: Rc<RefCell<Environment>>,
        file: &str,
        timeout: Option<std::time::Duration>,
    ) -> Result<Value, String> {
        let exports = Rc::new(ModuleValue {
            name: file.into(),
            exports: RefCell::new(HashMap::new()),
        });
        let prev_file = self.cur_file.replace(Rc::from(file));
        let prev_line = self.cur_line.get();
        let task = sched::task_id();
        let prev_deadline = self.deadline();
        if let Some(d) = timeout {
            let at = crate::native::util::deadline_after(d);
            // a nested timeout cannot outlive the outer one
            if prev_deadline.is_none_or(|outer| at < outer.at) {
                let cancelled = prev_deadline.is_some_and(|p| p.cancelled);
                self.set_deadline(task, Some(Deadline { at, timeout: d, cancelled }));
            }
        }
        let n = program.len();
        let mut last = Value::Nil;
        let result = (|| -> Result<(), String> {
            for (i, stmt) in program.iter().enumerate() {
                if let (true, Stmt::Expr(e)) = (i + 1 == n, stmt) {
                    last = self.eval(e, env.clone())?;
                    continue;
                }
                match self.exec_in_module(stmt, env.clone(), &exports)? {
                    Flow::Normal => {}
                    Flow::Return(_) => return Err("'return' outside a function".into()),
                    Flow::Break => return Err("'break' outside a loop".into()),
                    Flow::Continue => return Err("'continue' outside a loop".into()),
                }
            }
            Ok(())
        })();
        let result = result.map_err(|e| {
            let msg = self.finish_err(e);
            let (f, line) = self.error_location();
            if line > 0 {
                format!("{}:{}: runtime error: {}", f, line, msg)
            } else {
                format!("{}: runtime error: {}", f, msg)
            }
        });
        // keep a cancellation that arrived meanwhile
        let cancelled = self.deadline().is_some_and(|d| d.cancelled);
        self.set_deadline(task, prev_deadline.map(|d| Deadline { cancelled: d.cancelled || cancelled, ..d }));
        *self.cur_file.borrow_mut() = prev_file;
        self.cur_line.set(prev_line);
        result.map(|_| last)
    }

    pub fn eval_module(
        &self,
        program: &[Stmt],
        env: Rc<RefCell<Environment>>,
        path: &Path,
        exports: Rc<ModuleValue>,
    ) -> Result<(), String> {
        let prev_dir = self.base_dir.borrow().clone();
        let prev_file = self.cur_file.replace(Rc::from(super::module::display_path(path)));
        let prev_line = self.cur_line.get();
        if let Some(dir) = path.parent() {
            *self.base_dir.borrow_mut() = dir.to_path_buf();
        }

        let result = (|| -> Result<(), String> {
            for stmt in program {
                match self.exec_in_module(stmt, env.clone(), &exports)? {
                    Flow::Normal => {}
                    Flow::Return(_) => return Err("'return' outside a function".into()),
                    Flow::Break => return Err("'break' outside a loop".into()),
                    Flow::Continue => return Err("'continue' outside a loop".into()),
                }
            }
            self.export_stars(program, &exports)
        })();

        *self.base_dir.borrow_mut() = prev_dir;
        if result.is_ok() {
            *self.cur_file.borrow_mut() = prev_file;
            self.cur_line.set(prev_line);
        }
        result.map_err(|e| self.finish_err(e))
    }

    fn exec_in_module(
        &self,
        stmt: &Stmt,
        env: Rc<RefCell<Environment>>,
        exports: &Rc<ModuleValue>,
    ) -> Result<Flow, String> {
        match stmt {
            Stmt::Import { kind, path } => {
                let from_dir = self.base_dir.borrow().clone();
                let imported = self.module_cache.resolve(path, &from_dir, self)?;
                self.module_cache.bind_import(kind, &imported, &env, self.redeclare_ok.get())?;
                Ok(Flow::Normal)
            }
            Stmt::Export(inner) => {
                self.exec_export(inner, env, exports)?;
                Ok(Flow::Normal)
            }
            other => self.exec(other, env),
        }
    }

    #[inline(never)]
    fn exec_export(&self, kind: &ExportKind, env: Rc<RefCell<Environment>>, exports: &Rc<ModuleValue>) -> Result<(), String> {
        let lookup = |name: &str| env.borrow().get(name);
        match kind {
            ExportKind::Fn { name, params, body } => {
                let f = Value::Fn(Rc::new(FnValue {
                    name: name.clone(),
                    params: params.clone(),
                    param_syms: param_syms(params),
                    body: Rc::clone(body),
                    closure: Some(Rc::clone(&env)),
                    module: env.borrow().module_name(),
                }));
                self.declare(&env, name, f.clone(), false)?;
                add_export(exports, name, f)
            }
            ExportKind::Let {
                name,
                mutable,
                init,
                ty,
            } => {
                let value = self.eval(init, env.clone())?;
                if let Some(t) = ty {
                    self.check_var(name, &value, t, &env)?;
                }
                if !*mutable {
                    if super::value::tracing() {
                        let (f, l) = self.error_location();
                        super::value::note_const_site(&f, l);
                    }
                    super::value::freeze(&value);
                }
                self.declare(&env, name, value.clone(), *mutable)?;
                add_export(exports, name, value)
            }
            ExportKind::LetList { names, mutable, init } => {
                self.exec_let_list(names, mutable, init, env.clone())?;
                for n in names.iter().filter(|n| *n != "_") {
                    add_export(exports, n, lookup(n).unwrap_or(Value::Nil))?;
                }
                Ok(())
            }
            ExportKind::Interface(decl) => {
                let v = interface_value(decl, &env)?;
                self.declare(&env, &decl.name, v.clone(), false)?;
                add_export(exports, &decl.name, v)
            }
            ExportKind::Struct(decl) => {
                let t = Value::StructType(Rc::new(StructTypeValue {
                    decl: decl.clone(),
                    env: Rc::clone(&env),
                    layout: RefCell::new(None),
                }));
                self.declare(&env, &decl.name, t.clone(), false)?;
                add_export(exports, &decl.name, t)
            }
            ExportKind::Names { names, from: None } => {
                for (orig, alias) in names {
                    let v = lookup(orig).ok_or_else(|| format!("cannot export '{}': it is not defined", orig))?;
                    add_export(exports, alias, v)?;
                }
                Ok(())
            }
            ExportKind::Names { names, from: Some(path) } => {
                let from_dir = self.base_dir.borrow().clone();
                let imported = self.module_cache.resolve(path, &from_dir, self)?;
                for (orig, alias) in names {
                    add_export(exports, alias, imported.member(orig)?)?;
                }
                Ok(())
            }
            ExportKind::All { from, alias } => {
                let from_dir = self.base_dir.borrow().clone();
                let imported = self.module_cache.resolve(from, &from_dir, self)?;
                match alias {
                    Some(a) => add_export(exports, a, imported.namespace()),
                    // the names are added when the module ends (`eval_module`):
                    // its own exports win over them
                    None => imported.all().map(|_| ()),
                }
            }
            ExportKind::Default(e) => {
                let v = self.eval(e, env.clone())?;
                add_export(exports, super::module::DEFAULT_EXPORT, v)
            }
            ExportKind::DefaultDecl(decl) => {
                self.exec(decl, env.clone())?;
                let name = match &**decl {
                    Stmt::FnDecl { name, .. } => name.clone(),
                    Stmt::Struct(d) => d.name.clone(),
                    _ => return Err("'export default' expects a value, a function or a struct".into()),
                };
                add_export(exports, super::module::DEFAULT_EXPORT, lookup(&name).unwrap_or(Value::Nil))
            }
        }
    }

    /// `export * from "m"`: once the module has run, the names of `m` that
    /// it does not export itself (the first `export *` wins a name).
    fn export_stars(&self, program: &[Stmt], exports: &Rc<ModuleValue>) -> Result<(), String> {
        for stmt in program {
            match stmt {
                Stmt::Line(n) => self.cur_line.set(*n),
                Stmt::Export(e) => {
                    if let ExportKind::All { from, alias: None } = &**e {
                        let from_dir = self.base_dir.borrow().clone();
                        let imported = self.module_cache.resolve(from, &from_dir, self)?;
                        let mut out = exports.exports.borrow_mut();
                        for (k, v) in imported.all()? {
                            out.entry(k).or_insert(v);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Like `eval`: the heavier statements have their own `#[inline(never)]`
    /// methods, so nested blocks and calls keep small frames.
    fn exec(&self, stmt: &Stmt, env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        match stmt {
            Stmt::Line(n) => {
                self.cur_line.set(*n);
                Ok(Flow::Normal)
            }

            Stmt::LetList { names, mutable, init } => self.exec_let_list(names, mutable, init, env),

            Stmt::Let {
                name,
                mutable,
                init,
                ty,
                scoped,
            } => self.exec_let(name, mutable, init, ty, scoped, env),

            Stmt::CheckType { name, ty } => self.exec_check_type(name, ty, env),

            Stmt::ReturnType(_) => Ok(Flow::Normal),

            Stmt::Interface(decl) => self.exec_interface(decl, env),

            Stmt::Expr(expr) => {
                self.eval(expr, env)?;
                Ok(Flow::Normal)
            }

            Stmt::Block(stmts) => self.exec_scoped_block(stmts, env),

            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let c = self.eval(cond, env.clone())?;
                if c.is_truthy() {
                    self.exec(then_branch, env)
                } else if let Some(else_b) = else_branch {
                    self.exec(else_b, env)
                } else {
                    Ok(Flow::Normal)
                }
            }

            Stmt::While { id, cond, body } => self.exec_while(*id, cond, body, env),

            Stmt::For {
                id,
                var,
                var2,
                iter,
                body,
            } => self.exec_for_stmt(id, var, var2, iter, body, env),

            Stmt::Break => Ok(Flow::Break),

            Stmt::Continue => Ok(Flow::Continue),

            Stmt::Return(expr) => {
                let value = match expr {
                    Some(e) => self.eval(e, env)?,
                    None => Value::Nil,
                };
                Ok(Flow::Return(value))
            }

            Stmt::FnDecl { name, params, body } => self.exec_fn_decl(name, params, body, env),

            Stmt::Struct(decl) => self.exec_struct(decl, env),

            Stmt::MatchStmt { subject, arms } => self.exec_match_stmt(subject, arms, env),

            Stmt::Select { cases, default } => self.exec_select(cases, default.as_deref(), env),

            Stmt::SendStmt { chan, value } => self.exec_send(chan, value, env),

            Stmt::Defer(call) => self.exec_defer(call, env),

            Stmt::Deferring(body) => self.exec_deferring(body, env),

            Stmt::Import { .. } => Err("'import' is only allowed at the top of a module".into()),

            Stmt::Export(_) => Err("'export' is only allowed at the top of a module".into()),
        }
    }

    #[inline(never)]
    fn exec_let_list(&self, names: &[String], mutable: &bool, init: &Expr, env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let v = self.eval(init, env.clone())?;
        let items = destructure(&v, matches!(init, Expr::List(_)), names.len());
        for (i, n) in names.iter().enumerate() {
            if n == "_" {
                continue;
            }
            let x = items.get(i).cloned().unwrap_or(Value::Nil);
            if !*mutable {
                if super::value::tracing() {
                    let (f, l) = self.error_location();
                    super::value::note_const_site(&f, l);
                }
                super::value::freeze(&x);
            }
            self.declare(&env, n, x, *mutable)?;
        }
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn exec_let(&self, name: &str, mutable: &bool, init: &Expr, ty: &Option<TypeExpr>, scoped: &std::cell::Cell<u8>, env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let mut value = self.eval(init, env.clone())?;
        if let Some(t) = ty {
            value = self.annotated_value(name, value, t, &env)?;
        }
        // a container proved local to its function: emptied when its scope ends
        // (or its function, when an outer scope keeps it), which breaks its cycles
        let mut mark = scoped.get();
        if mark != 0 {
            if mark == super::escape::UNDECIDED {
                mark = super::escape::undecided(scoped);
            }
            if mark != 0 {
                Environment::note_scoped(&env, &value, mark == 2);
            }
        }
        if !*mutable {
            if super::value::tracing() {
                let (f, l) = self.error_location();
                super::value::note_const_site(&f, l);
            }
            super::value::freeze(&value);
        }
        self.declare(&env, name, value, *mutable)?;
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn exec_check_type(&self, name: &str, ty: &TypeExpr, env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let v = env.borrow().get(name).unwrap_or(Value::Nil);
        if !self.type_matches(&v, ty, &env)? {
            return Err(format!(
                "type mismatch: parameter '{}' expects {}, got {}",
                name,
                ty,
                describe_for(&v, ty)
            ));
        }
        // an int passed for a `float` parameter is that float (`area(7, 2)` is 3.5 / 2…)
        if matches!(v, Value::Int(_)) && float_annotation(ty).is_some() {
            env.borrow_mut().assign(name, as_annotated(v, ty))?;
        }
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn exec_interface(&self, decl: &InterfaceDecl, env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let v = interface_value(decl, &env)?;
        self.declare(&env, &decl.name, v, false)?;
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn exec_scoped_block(&self, stmts: &[Stmt], env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        // a block that declares nothing needs no scope of its own
        if !declares(stmts) {
            return self.exec_block(stmts, env);
        }
        let block_env = Environment::with_parent(env);
        let _end = ScopeEnd(&block_env);
        for s in stmts {
            match self.exec(s, block_env.clone())? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn exec_for_stmt(&self, id: &u32, var: &str, var2: &Option<String>, iter: &Expr, body: &Stmt, env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let iterable = self.eval(iter, env.clone())?;
        match var2 {
            None => self.exec_for(*id, var, iterable, body, env),
            Some(var2) => self.exec_for_pairs(var, var2, iterable, body, env),
        }
    }

    #[inline(never)]
    fn exec_fn_decl(&self, name: &str, params: &[String], body: &Block, env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let f = Value::Fn(Rc::new(FnValue {
            name: name.to_string(),
            params: params.to_vec(),
            param_syms: param_syms(params),
            body: Rc::clone(body),
            closure: Some(Rc::clone(&env)),
            module: env.borrow().module_name(),
        }));
        self.declare(&env, name, f, false)?;
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn exec_struct(&self, decl: &StructDecl, env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let t = Value::StructType(Rc::new(StructTypeValue {
            decl: decl.clone(),
            env: Rc::clone(&env),
            layout: RefCell::new(None),
        }));
        self.declare(&env, &decl.name, t, false)?;
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn exec_match_stmt(&self, subject: &Expr, arms: &[MatchArm], env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let v = self.eval(subject, env.clone())?;
        let _ = self.eval_match(&v, arms, env)?;
        Ok(Flow::Normal)
    }

    #[inline(never)]
    fn exec_send(&self, chan: &Expr, value: &Expr, env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let c = self.eval(chan, env.clone())?;
        let v = self.eval(value, env)?;
        match c {
            Value::Chan(ch) => {
                self.keep_loc(|| chan_send(&ch, v))?;
                Ok(Flow::Normal)
            }
            other => Err(format!(
                "'<-' expects a channel, got '{}'",
                other.type_name()
            )),
        }
    }

    // ---------- while ----------

    fn exec_while(
        &self,
        id: u32,
        cond: &Expr,
        body: &Stmt,
        env: Rc<RefCell<Environment>>,
    ) -> Result<Flow, String> {
        let mut iters: u32 = 0;
        let mut scope = LoopScope::default();
        loop {
            // On-stack replacement (OSR): after a few interpreted
            // iterations, try to compile the whole loop. The state lives in
            // `env`, so the switch is exact.
            self.check_deadline()?;
            if let Some(deadline) = self.jit_gate() {
                iters = iters.saturating_add(1);
                if iters == self.jit_loop_threshold {
                    let out = {
                        let _native = NativeGuard::new(self);
                        self.jit.borrow_mut().run_loop(id, LoopKind::While { cond, body }, &env, deadline)
                    };
                    match out {
                        LoopOutcome::Done => return Ok(Flow::Normal),
                        LoopOutcome::Err(e) => {
                            self.sync_jit_line();
                            return Err(self.jit_error(e));
                        }
                        // a speculation failed before any effect of the
                        // iteration: it is simply re-run here
                        LoopOutcome::Skip | LoopOutcome::Deopt(_) => {}
                    }
                }
            }

            let c = self.eval(cond, env.clone())?;
            if !c.is_truthy() {
                break;
            }
            match scope.run(self, body, &env)? {
                Flow::Normal | Flow::Continue => {}
                Flow::Break => break,
                Flow::Return(v) => return Ok(Flow::Return(v)),
            }
        }
        Ok(Flow::Normal)
    }

    // ---------- for ----------

    fn exec_for(
        &self,
        id: u32,
        var: &str,
        iterable: Value,
        body: &Stmt,
        env: Rc<RefCell<Environment>>,
    ) -> Result<Flow, String> {
        // Body of one iteration; returns Some(flow) if the loop must stop.
        // The scopes of an iteration are reused by the next one unless a
        // closure captured them.
        let mut iter_env = Environment::with_parent(env.clone());
        let mut scope = LoopScope::default();
        let var_sym = super::symbol::intern(var);
        macro_rules! run_body {
            ($item:expr) => {{
                self.check_deadline()?;
                if scope.captured(&iter_env) {
                    iter_env = Environment::with_parent(env.clone());
                    scope = LoopScope::default();
                }
                // the loop variable's slot is reused: no String allocation per iteration
                iter_env.borrow_mut().set_own_sym(var_sym, $item);
                match scope.run(self, body, &iter_env)? {
                    Flow::Normal | Flow::Continue => None,
                    Flow::Break => Some(Flow::Normal),
                    Flow::Return(v) => Some(Flow::Return(v)),
                }
            }};
        }

        match iterable {
            Value::Range(start, end) => {
                let mut resume = start;
                if let Some(deadline) =
                    self.jit_gate().filter(|_| end.saturating_sub(start) >= self.jit_loop_threshold as i64)
                {
                    let out = {
                        let _native = NativeGuard::new(self);
                        self.jit.borrow_mut().run_loop(
                            id,
                            LoopKind::For {
                                var,
                                body,
                                lo: start,
                                hi: end,
                            },
                            &env,
                            deadline,
                        )
                    };
                    match out {
                        LoopOutcome::Done => return Ok(Flow::Normal),
                        LoopOutcome::Err(e) => {
                            self.sync_jit_line();
                            return Err(self.jit_error(e));
                        }
                        LoopOutcome::Skip => {}
                        // the native code stopped before any effect of
                        // iteration `at`: continue from it
                        LoopOutcome::Deopt(at) => resume = at,
                    }
                }
                let mut i = if resume > start { resume } else { start };
                while i < end {
                    if let Some(f) = run_body!(Value::Int(i)) {
                        return Ok(f);
                    }
                    i += 1;
                }
                Ok(Flow::Normal)
            }

            Value::List(list) => {
                // a snapshot: the body may modify the list (values are Rc clones, cheap)
                let snapshot: Vec<Value> = list.borrow().clone();
                let mut from = 0usize;
                if let Some(deadline) = self.jit_gate().filter(|_| snapshot.len() >= self.jit_loop_threshold as usize) {
                    let out = {
                        let _native = NativeGuard::new(self);
                        self.jit.borrow_mut().run_loop(
                            id,
                            LoopKind::ForList { var, body, items: &snapshot },
                            &env,
                            deadline,
                        )
                    };
                    match out {
                        LoopOutcome::Done => return Ok(Flow::Normal),
                        LoopOutcome::Err(e) => {
                            self.sync_jit_line();
                            return Err(self.jit_error(e));
                        }
                        LoopOutcome::Skip => {}
                        LoopOutcome::Deopt(at) => from = at.max(0) as usize,
                    }
                }
                for item in snapshot.into_iter().skip(from) {
                    if let Some(f) = run_body!(item) {
                        return Ok(f);
                    }
                }
                Ok(Flow::Normal)
            }

            Value::Tuple(t) => {
                for item in t.iter().cloned() {
                    if let Some(f) = run_body!(item) {
                        return Ok(f);
                    }
                }
                Ok(Flow::Normal)
            }

            // a snapshot in its own (compact) storage; one element value at a time
            Value::Array(a) => {
                let snapshot = a.borrow().clone();
                let mut from = 0usize;
                // a long loop is compiled like the one over an ordinary list;
                // the compiled code reads the elements from this snapshot
                if let Some(deadline) = self.jit_gate().filter(|_| snapshot.len() >= self.jit_loop_threshold as usize) {
                    let out = {
                        let _native = NativeGuard::new(self);
                        self.jit.borrow_mut().run_loop(
                            id,
                            LoopKind::ForArray { var, body, items: &snapshot },
                            &env,
                            deadline,
                        )
                    };
                    match out {
                        LoopOutcome::Done => return Ok(Flow::Normal),
                        LoopOutcome::Err(e) => {
                            self.sync_jit_line();
                            return Err(self.jit_error(e));
                        }
                        LoopOutcome::Skip => {}
                        LoopOutcome::Deopt(at) => from = at.max(0) as usize,
                    }
                }
                for i in from..snapshot.len() {
                    if let Some(f) = run_body!(snapshot.get(i)) {
                        return Ok(f);
                    }
                }
                Ok(Flow::Normal)
            }

            Value::Buffer(b) => {
                let snapshot: Vec<u8> = b.borrow().clone();
                for byte in snapshot {
                    if let Some(f) = run_body!(Value::Int(byte as i64)) {
                        return Ok(f);
                    }
                }
                Ok(Flow::Normal)
            }

            Value::Chan(ch) => {
                loop {
                    let v = match self.keep_loc(|| chan_recv(&ch)) {
                        Ok(v) => v,
                        Err(RecvError::Closed) => break,
                        Err(RecvError::Other(e)) => return Err(e),
                    };
                    if let Some(f) = run_body!(v) {
                        return Ok(f);
                    }
                }
                Ok(Flow::Normal)
            }

            Value::Str(s) => {
                for ch in s.chars() {
                    if let Some(f) = run_body!(Value::Str(ch.into())) {
                        return Ok(f);
                    }
                }
                Ok(Flow::Normal)
            }

            Value::Map(m) => {
                // Deterministic (alphabetical) key order.
                let mut keys: Vec<Str> = m.borrow().keys().cloned().collect();
                keys.sort();
                for k in keys {
                    if let Some(f) = run_body!(Value::Str(k.into())) {
                        return Ok(f);
                    }
                }
                Ok(Flow::Normal)
            }

            // a readable stream (`fs.createReadStream`, `http.stream`): each
            // chunk (or line) until the end; an error ends the loop and stays
            // in `stream.error`
            Value::Object(o) if is_stream(&o) => {
                while let Some(item) = self.stream_next(&o)? {
                    if let Some(f) = run_body!(item) {
                        return Ok(f);
                    }
                }
                Ok(Flow::Normal)
            }

            Value::Object(o) if matches!(o.name().as_str(), "TcpListener" | "TlsListener" | "WebSocketServer") => {
                loop {
                    let conn = self.call_native_method(&o, "accept", &[])?;
                    if let Some(f) = run_body!(conn) {
                        return Ok(f);
                    }
                }
            }

            // a data channel of fogu:webrtc: each message until it closes
            Value::Object(o) if o.name() == "DataChannel" => {
                loop {
                    let msg = self.call_native_method(&o, "recv", &[])?;
                    if matches!(msg, Value::Nil) {
                        break;
                    }
                    if let Some(f) = run_body!(msg) {
                        return Ok(f);
                    }
                }
                Ok(Flow::Normal)
            }

            other => Err(format!(
                "value of type '{}' is not iterable",
                other.type_name()
            )),
        }
    }

    /// `for k, v in map` (key, value) and `for i, x in list|str` (index, item).
    fn exec_for_pairs(
        &self,
        var: &str,
        var2: &str,
        iterable: Value,
        body: &Stmt,
        env: Rc<RefCell<Environment>>,
    ) -> Result<Flow, String> {
        let pairs: Vec<(Value, Value)> = match &iterable {
            Value::Map(m) => {
                let b = m.borrow();
                let mut keys: Vec<&Str> = b.keys().collect();
                keys.sort();
                keys.into_iter()
                    .map(|k| (Value::Str(k.clone().into()), b[k].clone()))
                    .collect()
            }
            Value::Array(a) => {
                let a = a.borrow();
                (0..a.len()).map(|i| (Value::Int(i as i64), a.get(i))).collect()
            }
            Value::List(l) => l
                .borrow()
                .iter()
                .enumerate()
                .map(|(i, v)| (Value::Int(i as i64), v.clone()))
                .collect(),
            Value::Tuple(t) => t.iter().enumerate().map(|(i, v)| (Value::Int(i as i64), v.clone())).collect(),
            Value::Buffer(b) => b
                .borrow()
                .iter()
                .enumerate()
                .map(|(i, x)| (Value::Int(i as i64), Value::Int(*x as i64)))
                .collect(),
            Value::Str(s) => s
                .chars()
                .enumerate()
                .map(|(i, c)| (Value::Int(i as i64), Value::Str(c.to_string().into())))
                .collect(),
            other => {
                return Err(format!(
                    "'for {}, {} in' expects a map, list or str, got '{}'",
                    var,
                    var2,
                    other.type_name()
                ))
            }
        };
        let mut iter_env = Environment::with_parent(env.clone());
        let mut scope = LoopScope::default();
        let (sym1, sym2) = (super::symbol::intern(var), super::symbol::intern(var2));
        for (a, b) in pairs {
            self.check_deadline()?;
            if scope.captured(&iter_env) {
                iter_env = Environment::with_parent(env.clone());
                scope = LoopScope::default();
            }
            {
                let mut e = iter_env.borrow_mut();
                e.set_own_sym(sym1, a);
                e.set_own_sym(sym2, b);
            }
            match scope.run(self, body, &iter_env)? {
                Flow::Normal | Flow::Continue => {}
                Flow::Break => break,
                Flow::Return(v) => return Ok(Flow::Return(v)),
            }
        }
        Ok(Flow::Normal)
    }

    // ---------- select ----------

    fn exec_select(
        &self,
        cases: &[SelectCase],
        default: Option<&[Stmt]>,
        env: Rc<RefCell<Environment>>,
    ) -> Result<Flow, String> {
        // The channels and the values to send are evaluated only once.
        enum Ready {
            Recv(Rc<ChanValue>),
            Send(Rc<ChanValue>, Value),
        }
        let mut evaluated: Vec<Ready> = Vec::with_capacity(cases.len());
        for case in cases {
            match case {
                SelectCase::Recv { chan, .. } => match self.eval(chan, env.clone())? {
                    Value::Chan(c) => evaluated.push(Ready::Recv(c)),
                    other => {
                        return Err(format!(
                            "select: '<-' expects a channel, got '{}'",
                            other.type_name()
                        ))
                    }
                },
                SelectCase::Send { chan, value, .. } => {
                    let c = self.eval(chan, env.clone())?;
                    let v = self.eval(value, env.clone())?;
                    match c {
                        Value::Chan(c) => evaluated.push(Ready::Send(c, v)),
                        other => {
                            return Err(format!(
                                "select: '<-' expects a channel, got '{}'",
                                other.type_name()
                            ))
                        }
                    }
                }
            }
        }

        let is_ready = |r: &Ready| -> bool {
            match r {
                Ready::Recv(c) => match &c.shared {
                    Some(core) => crate::runtime::shared::ready_recv(core),
                    None => {
                        c.poll_timer();
                        !c.queue.borrow().is_empty() || c.closed.get()
                    }
                },
                Ready::Send(c, _) => match &c.shared {
                    Some(core) => crate::runtime::shared::ready_send(core),
                    None => c.closed.get() || c.queue.borrow().len() < c.capacity(),
                },
            }
        };
        let any_shared = evaluated.iter().any(|r| match r {
            Ready::Recv(c) | Ready::Send(c, _) => c.shared.is_some(),
        });

        loop {
            // Uniform choice among the ready cases (like Go).
            let ready: Vec<usize> = (0..evaluated.len())
                .filter(|&i| is_ready(&evaluated[i]))
                .collect();
            if !ready.is_empty() {
                let idx = ready[(self.next_rand() % ready.len() as u64) as usize];
                let r = &evaluated[idx];
                match (&cases[idx], r) {
                    (SelectCase::Recv { var, body, .. }, Ready::Recv(ch)) => {
                        let v = match &ch.shared {
                            // another thread may have taken it meanwhile: look again
                            Some(core) => match crate::runtime::shared::try_recv(core) {
                                Some(v) => v.unwrap_or(Value::Nil),
                                None => continue,
                            },
                            None => match chan_recv(ch) {
                                Ok(v) => v,
                                Err(RecvError::Closed) => Value::Nil,
                                Err(RecvError::Other(e)) => return Err(e),
                            },
                        };
                        let case_env = Environment::with_parent(env.clone());
                        case_env.borrow_mut().define(var.clone(), v, false);
                        return self.exec_block(body, case_env);
                    }
                    (SelectCase::Send { body, .. }, Ready::Send(ch, v)) => {
                        match &ch.shared {
                            Some(core) => {
                                if !crate::runtime::shared::try_send(core, v)? {
                                    continue;
                                }
                            }
                            None => chan_push(ch, v.clone())?,
                        }
                        return self.exec_block(body, env);
                    }
                    _ => unreachable!(),
                }
            }

            if let Some(d) = default {
                return self.exec_block(d, env);
            }
            if evaluated.is_empty() {
                return Err("select without cases".into());
            }

            // Block until some case is ready: a task parks behind one gate
            // added to every channel of the select.
            if !can_park() && !any_shared {
                self.keep_loc(|| sched::wait_until(|| evaluated.iter().any(|r| is_ready(r))))?;
                continue;
            }
            // with a shared channel the gate is opened from other threads too: not local
            let gate = if any_shared { sched::Gate::default() } else { sched::new_local_gate() };
            let in_flight = if any_shared { Some(sched::IoGuard::new()) } else { None };
            let mut timers = Vec::new();
            for r in &evaluated {
                match r {
                    Ready::Recv(c) => match &c.shared {
                        Some(core) => crate::runtime::shared::wait_recv(core, &gate),
                        None => {
                            c.recv_waiters.add(&gate);
                            c.note_parked();
                            if let Some(d) = c.timer.get() {
                                timers.push(sched::open_at(d, &gate));
                            }
                        }
                    },
                    Ready::Send(c, _) => match &c.shared {
                        Some(core) => crate::runtime::shared::wait_send(core, &gate),
                        None => {
                            c.send_waiters.add(&gate);
                            c.note_parked();
                        }
                    },
                }
            }
            // a case that became ready while the gate was being added would not open it
            if any_shared && evaluated.iter().any(|r| is_ready(r)) {
                gate.store(true, std::sync::atomic::Ordering::Release);
            }
            let r = self.keep_loc(|| sched::wait_until_on(Some(&gate), || gate.load(std::sync::atomic::Ordering::Acquire)));
            drop(in_flight);
            for k in timers {
                sched::cancel_open_at(k);
            }
            r?;
            // the wake-up that opened the gate may be for a case this select
            // will not take: hand it on to the next task waiting on that channel
            for r in &evaluated {
                match r {
                    Ready::Recv(c) if c.shared.is_some() => crate::runtime::shared::pass_on(c.shared.as_ref().expect("shared"), true),
                    Ready::Send(c, _) if c.shared.is_some() => crate::runtime::shared::pass_on(c.shared.as_ref().expect("shared"), false),
                    Ready::Recv(c) if !c.queue.borrow().is_empty() || c.closed.get() => c.wake_receiver(),
                    Ready::Send(c, _) if c.closed.get() || c.queue.borrow().len() < c.capacity() => c.wake_sender(),
                    _ => {}
                }
            }
        }
    }

    fn exec_block(
        &self,
        stmts: &[Stmt],
        env: Rc<RefCell<Environment>>,
    ) -> Result<Flow, String> {
        for s in stmts {
            match self.exec(s, env.clone())? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    // ---------- match ----------

    fn eval_match(
        &self,
        subject: &Value,
        arms: &[MatchArm],
        env: Rc<RefCell<Environment>>,
    ) -> Result<Value, String> {
        for arm in arms {
            if let Some(binds) = self.match_pattern(&arm.pattern, subject, env.clone())? {
                let arm_env = Environment::with_parent(env.clone());
                for (k, v) in binds {
                    arm_env.borrow_mut().define(k, v, false);
                }
                return self.eval(&arm.body, arm_env);
            }
        }
        Err(ops::ERR_MATCH.into())
    }

    fn match_pattern(
        &self,
        pattern: &Pattern,
        value: &Value,
        env: Rc<RefCell<Environment>>,
    ) -> Result<Option<Vec<(String, Value)>>, String> {
        match pattern {
            Pattern::Wildcard => Ok(Some(Vec::new())),
            Pattern::Literal(expr) => {
                let expected = self.eval(expr, env)?;
                if values_equal(&expected, value) {
                    Ok(Some(Vec::new()))
                } else {
                    Ok(None)
                }
            }
            Pattern::Ident(name) => Ok(Some(vec![(name.clone(), value.clone())])),
            Pattern::IdentBind { name, guard } => {
                let bind_env = Environment::with_parent(env.clone());
                bind_env
                    .borrow_mut()
                    .define(name.clone(), value.clone(), false);
                if let Some(g) = guard {
                    let v = self.eval(g, bind_env)?;
                    if v.is_truthy() {
                        Ok(Some(vec![(name.clone(), value.clone())]))
                    } else {
                        Ok(None)
                    }
                } else {
                    Ok(Some(vec![(name.clone(), value.clone())]))
                }
            }
            Pattern::Or(pats) => {
                for p in pats {
                    if let Some(b) = self.match_pattern(p, value, env.clone())? {
                        return Ok(Some(b));
                    }
                }
                Ok(None)
            }
        }
    }

    // ---------- eval ----------

    /// A small dispatcher: every non-trivial kind of expression has its own
    /// `#[inline(never)]` method, so the recursion through `eval` only pays
    /// for the locals of the kinds actually being evaluated (the native stack
    /// of a parked `fg` task is mostly these frames).
    fn eval(&self, expr: &Expr, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        match expr {
            Expr::Int(n) => Ok(Value::Int(*n)),
            Expr::Float(n) => Ok(Value::Float(*n)),
            Expr::Str(s) => Ok(Value::Str(s.clone())),
            Expr::Duration(ns) => Ok(Value::Duration(*ns)),
            Expr::DynImport(spec) => {
                let spec = match self.eval(spec, env.clone())? {
                    Value::Str(s) => s.to_string(),
                    other => return Err(format!("import() expects a module path (str), got {}", other.type_name())),
                };
                Ok(self.dyn_import(&spec, &env))
            }
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Nil => Ok(Value::Nil),
            Expr::Template(parts) => self.eval_template(parts, env),
            Expr::OptAccess { target, field } => self.eval_opt_access(target, field, env),
            Expr::OptChain(inner) => self.eval_opt_chain(inner, env),
            Expr::Ident(name) => env.borrow().get_sym(name.sym).ok_or_else(|| undefined(name)),
            Expr::List(elems) => self.eval_list(elems, env),
            Expr::Tuple(elems) => {
                let mut out = Vec::with_capacity(elems.len());
                for e in elems {
                    out.push(self.eval(e, env.clone())?);
                }
                Ok(Value::tuple(out))
            }
            Expr::Map(entries) => self.eval_map(entries, env),
            Expr::Assign { target, op, value } => self.eval_assign(target, *op, value, env),
            Expr::Unary { op, right } => self.eval_unary(op, right, env),
            Expr::Logical { left, op, right } => self.eval_logical(left, op, right, env),
            Expr::Range { start, end } => self.eval_range(start, end, env),
            Expr::Binary { left, op, right } => self.eval_binary_expr(left, op, right, env),
            Expr::Index { target, index } => self.eval_index_expr(target, index, env),
            Expr::Access { target, field } => self.eval_access_expr(target, field, env),
            Expr::Fn { params, body } => self.eval_fn_literal(params, body, env),
            Expr::Fg { call } => self.eval_fg(call, env),
            Expr::Chan { buffer } => self.eval_chan(buffer, env),
            Expr::Recv { chan } => self.eval_recv(chan, env),
            Expr::Match { subject, arms } => self.eval_match_expr(subject, arms, env),
            Expr::New { name, args } => self.eval_new(name, args, env),
            Expr::Call { callee, args } => self.eval_call(callee, args, env),
            Expr::Try { expr } => {
                let v = self.eval(expr, env)?;
                self.propagate(v)
            }
            Expr::Block { body, value } => self.eval_block_expr(body, value, env),
        }
    }

    /// `defer call`: the function (or the receiver of a method) and the
    /// arguments now, the call when the function returns (`exec_deferring`).
    #[inline(never)]
    fn exec_defer(&self, call: &Expr, env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let Expr::Call { callee, args } = call else {
            return Err("'defer' needs a call".into());
        };
        let list = match env.borrow().get(DEFER_LIST) {
            Some(Value::List(l)) => l,
            _ => return Err("'defer' can only be used inside a function".into()),
        };
        let (target, method) = match &**callee {
            Expr::Access { target, field } => (self.eval(target, env.clone())?, Value::str(field.as_str())),
            other => (self.eval(other, env.clone())?, Value::Nil),
        };
        let mut vals = Vec::with_capacity(args.len());
        for a in args {
            vals.push(self.eval(a, env.clone())?);
        }
        list.borrow_mut().push(Value::tuple(vec![target, method, Value::List(Rc::new(RefCell::new(vals)))]));
        Ok(Flow::Normal)
    }

    /// `recv.field(args)` with the arguments already evaluated: what
    /// `call_method` does after evaluating them, for a deferred call. Kept apart
    /// (and cold) so the hot `call_method` stays as it is.
    #[inline(never)]
    #[cold]
    fn call_method_vals(&self, recv: Value, field: &str, arg_vals: Vec<Value>, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let is_builtin_recv = match &recv {
            Value::List(_) | Value::Array(_) | Value::Str(_) | Value::Buffer(_) => true,
            Value::Map(m) => !map_key_is_method(m, field),
            _ => false,
        };
        self.check_private(&recv, field, &env)?;
        if is_builtin_recv {
            if let Some(r) = crate::native::collections::call_method(self, &recv, field, &arg_vals) {
                return r;
            }
            if matches!(&recv, Value::Map(m) if m.borrow().contains_key(field)) {
                let callee_val = self.eval_access(recv, field)?;
                return self.call_value(callee_val, arg_vals, env);
            }
            return Err(format!("'{}' has no method '{}'", recv.type_name(), field));
        }
        let callee_val = self.eval_access(recv, field)?;
        self.call_value(callee_val, arg_vals, env)
    }

    /// The body of a function with `defer`: runs it, then the deferred calls,
    /// last first, however it ends (a value, `?`, a runtime error). The first
    /// error wins: one of a deferred call is reported only when the body had none.
    #[inline(never)]
    fn exec_deferring(&self, body: &[Stmt], env: Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let list = Rc::new(RefCell::new(Vec::new()));
        env.borrow_mut().define(DEFER_LIST, Value::List(Rc::clone(&list)), false);
        let mut out = self.exec_block(body, env.clone());
        // `?`: the pending (nil, error) must survive the deferred calls
        let pending = if matches!(&out, Err(e) if e == PROPAGATE) { self.pending.borrow_mut().take() } else { None };
        let line = self.cur_line.get();
        loop {
            let Some(item) = list.borrow_mut().pop() else { break };
            let Value::Tuple(t) = item else { continue };
            let args = match &t[2] {
                Value::List(l) => std::mem::take(&mut *l.borrow_mut()),
                _ => Vec::new(),
            };
            let r = match &t[1] {
                Value::Str(m) => self.call_method_vals(t[0].clone(), m, args, env.clone()),
                _ => self.call_value(t[0].clone(), args, env.clone()),
            };
            if let Err(e) = r {
                if out.is_ok() {
                    out = Err(e);
                }
            }
        }
        self.cur_line.set(line);
        if pending.is_some() {
            *self.pending.borrow_mut() = pending;
        }
        out
    }

    /// `{ stmts; value }`, a branch of an `if` used as a value: the statements
    /// in a scope of their own, then the value in that scope.
    #[inline(never)]
    fn eval_block_expr(&self, body: &[Stmt], value: &Expr, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        if !declares(body) {
            for s in body {
                if !matches!(self.exec(s, env.clone())?, Flow::Normal) {
                    return Err("internal error: control flow left an 'if' used as a value".into());
                }
            }
            return self.eval(value, env);
        }
        let block_env = Environment::with_parent(env);
        let _end = ScopeEnd(&block_env);
        for s in body {
            if !matches!(self.exec(s, block_env.clone())?, Flow::Normal) {
                return Err("internal error: control flow left an 'if' used as a value".into());
            }
        }
        self.eval(value, block_env.clone())
    }

    #[inline(never)]
    fn eval_opt_chain(&self, inner: &Expr, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        match self.eval(inner, env) {
            Err(e) if e == OPT_NIL => Ok(Value::Nil),
            r => r,
        }
    }

    #[inline(never)]
    fn eval_fn_literal(&self, params: &[String], body: &Block, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        Ok(Value::Fn(Rc::new(FnValue {
            name: "<anonymous>".into(),
            params: params.to_vec(),
            param_syms: param_syms(params),
            body: Rc::clone(body),
            closure: Some(Rc::clone(&env)),
            module: env.borrow().module_name(),
        })))
    }

    #[inline(never)]
    fn eval_template(&self, parts: &[Expr], env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let mut out = String::new();
        for p in parts {
            match self.eval(p, env.clone())? {
                Value::Str(s) => out.push_str(&s),
                v => out.push_str(&v.to_display_string()),
            }
        }
        Ok(Value::Str(out.into()))
    }

    #[inline(never)]
    fn eval_opt_access(&self, target: &Expr, field: &str, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        match self.eval(target, env.clone())? {
        Value::Nil => Err(OPT_NIL.into()),
        // `f()?.x` where `f` returns `value, error`: the `?` of the error (propagated)
        // and then the value's field — a tuple has no fields of its own
        t @ Value::Tuple(_) => match self.propagate(t)? {
            Value::Nil => Err(OPT_NIL.into()),
            v => {
                self.check_private(&v, field, &env)?;
                self.eval_member(v, field)
            }
        },
        t => {
            self.check_private(&t, field, &env)?;
            self.eval_member(t, field)
        }
    }
    }

    #[inline(never)]
    fn eval_list(&self, elems: &[Expr], env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let mut out = Vec::with_capacity(elems.len());
        for e in elems {
            out.push(self.eval(e, env.clone())?);
        }
        Ok(Value::List(Rc::new(RefCell::new(out))))
    }

    #[inline(never)]
    fn eval_map(&self, entries: &[(Str, Expr)], env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let mut map = HashMap::new();
        for (k, v) in entries {
            map.insert(k.clone(), self.eval(v, env.clone())?);
        }
        Ok(Value::Map(Rc::new(RefCell::new(map))))
    }

    #[inline(never)]
    fn eval_unary(&self, op: &UnaryOp, right: &Expr, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let r = self.eval(right, env)?;
        match op {
            UnaryOp::Neg => match r {
                Value::Int(n) => n
                    .checked_neg()
                    .map(Value::Int)
                    .ok_or_else(|| ops::ERR_OVERFLOW.to_string()),
                Value::Float(n) => Ok(Value::Float(-n)),
                Value::Duration(n) => n
                    .checked_neg()
                    .map(Value::Duration)
                    .ok_or_else(|| ops::ERR_OVERFLOW.to_string()),
                other => Err(format!(
                    "operator '-' not applicable to '{}'",
                    other.type_name()
                )),
            },
            UnaryOp::Not => Ok(Value::Bool(!r.is_truthy())),
            UnaryOp::BitNot => match r {
                Value::Int(n) => Ok(Value::Int(!n)),
                other => Err(format!("operator '~' not applicable to '{}'", other.type_name())),
            },
        }
    }

    #[inline(never)]
    fn eval_logical(&self, left: &Expr, op: &LogicalOp, right: &Expr, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let l = self.eval(left, env.clone())?;
        match op {
            LogicalOp::And => {
                if !l.is_truthy() {
                    Ok(l)
                } else {
                    self.eval(right, env)
                }
            }
            LogicalOp::Or => {
                if l.is_truthy() {
                    Ok(l)
                } else {
                    self.eval(right, env)
                }
            }
            LogicalOp::Coalesce => {
                if matches!(l, Value::Nil) {
                    self.eval(right, env)
                } else {
                    Ok(l)
                }
            }
        }
    }

    #[inline(never)]
    fn eval_range(&self, start: &Expr, end: &Expr, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let s = self.eval(start, env.clone())?;
        let e = self.eval(end, env)?;
        match (s, e) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Range(a, b)),
            _ => Err("range '..' requires integers".into()),
        }
    }

    #[inline(never)]
    fn eval_binary_expr(&self, left: &Expr, op: &BinaryOp, right: &Expr, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let l = self.eval(left, env.clone())?;
        let r = self.eval(right, env.clone())?;
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) && matches!(l, Value::Struct(_) | Value::List(_) | Value::Map(_)) {
            let eq = self.equal(&l, &r, &env)?;
            return Ok(Value::Bool(eq == (*op == BinaryOp::Eq)));
        }
        eval_binary(l, *op, r)
    }

    #[inline(never)]
    fn eval_index_expr(&self, target: &Expr, index: &Expr, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let t = self.eval(target, env.clone())?;
        let i = self.eval(index, env)?;
        eval_index(t, i)
    }

    #[inline(never)]
    fn eval_access_expr(&self, target: &Expr, field: &str, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let t = self.eval(target, env.clone())?;
        self.check_private(&t, field, &env)?;
        self.eval_member(t, field)
    }

    #[inline(never)]
    fn eval_fg(&self, call: &Expr, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let Expr::Call { callee, args } = call else {
            return Err("'fg' requires a function call".into());
        };
        // Callee and arguments are evaluated now, in the current task.
        let callee_val = self.eval(callee, env.clone())?;
        let mut arg_vals = Vec::with_capacity(args.len());
        for a in args {
            arg_vals.push(self.eval(a, env.clone())?);
        }
        self.install_switch_hook();
        let me = self as *const Interpreter as usize;
        let genv = env.clone();
        let started = self.position();
        self.keep_loc(|| sched::spawn(Box::new(move || {
            // SAFETY: the interpreter lives until the end of the program;
            // pending tasks are discarded in `shutdown`.
            let it = unsafe { &*(me as *const Interpreter) };
            match it.call_value(callee_val, arg_vals, genv) {
                // nobody receives what a task returns: an error it ends with (`f()?`,
                // `return nil, error(…)`) is reported like one that stopped it
                Ok(v) => match v.into_result() {
                    Ok(_) => Ok(()),
                    Err(e) => Err(it.task_error(format!("unhandled error: {}", e.message), &started)),
                },
                Err(e) => Err(it.task_error(e, &started)),
            }
        })))?;
        Ok(Value::Nil)
    }

    /// `file:line` of the code running now.
    fn position(&self) -> String {
        format!("{}:{}", self.cur_file.borrow(), self.cur_line.get())
    }

    /// The error that ended an `fg` task, located like an error of the main
    /// program (`file:line: runtime error: msg`), with where the task started.
    fn task_error(&self, e: String, started: &str) -> String {
        let msg = self.finish_err(e);
        // already located (a native module ran the code and formatted it)
        if msg.lines().next().is_some_and(|l| l.contains(": runtime error: ")) {
            return format!("{}\nnote: in the fg task started at {}", msg, started);
        }
        let (file, line) = self.error_location();
        let at = if line > 0 { format!("{}:{}", file, line) } else { file };
        format!("{}: runtime error: {}\nnote: in the fg task started at {}", at, msg, started)
    }

    #[inline(never)]
    fn eval_chan(&self, buffer: &Option<Box<Expr>>, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let buf = match buffer {
            Some(b) => match self.eval(b, env)? {
                Value::Int(n) if n >= 0 => n as usize,
                Value::Int(n) => return Err(format!("chan buffer must be >= 0, got {}", n)),
                other => {
                    return Err(format!(
                        "chan buffer must be an int >= 0, got '{}'",
                        other.type_name()
                    ))
                }
            },
            None => 0,
        };
        Ok(Value::Chan(Rc::new(ChanValue::new(buf))))
    }

    #[inline(never)]
    fn eval_recv(&self, chan: &Expr, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let c = self.eval(chan, env)?;
        match c {
            Value::Chan(ch) => match self.keep_loc(|| chan_recv(&ch)) {
                Ok(v) => Ok(v),
                Err(RecvError::Closed) => Ok(Value::Nil),
                Err(RecvError::Other(e)) => Err(e),
            },
            other => Err(format!(
                "'<-' expects a channel, got '{}'",
                other.type_name()
            )),
        }
    }

    #[inline(never)]
    fn eval_match_expr(&self, subject: &Expr, arms: &[MatchArm], env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let v = self.eval(subject, env.clone())?;
        self.eval_match(&v, arms, env)
    }

    #[inline(never)]
    fn eval_new(&self, name: &str, args: &[Expr], env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        let tv = self.struct_type(name, &env)?;
        let mut arg_vals = Vec::with_capacity(args.len());
        for a in args {
            arg_vals.push(self.eval(a, env.clone())?);
        }
        let inst = self.instantiate_struct(&tv, arg_vals, false)?;
        Ok(Value::Struct(inst))
    }

    /// The struct type called `name` in `env` (for `new name(...)`).
    fn struct_type(&self, name: &str, env: &Rc<RefCell<Environment>>) -> Result<Rc<StructTypeValue>, String> {
        let t = match env.borrow().get(name) {
            Some(t) => t,
            // `new geo.Point()`: through the module value (a plain name is the usual case)
            None => match name.split_once('.') {
                Some((first, _)) => self.module_member(name, first, env)?,
                None => return Err(format!("struct '{}' is not defined", name)),
            },
        };
        match t {
            Value::StructType(d) => Ok(d),
            other => Err(format!(
                "'{}' is not a struct type (it is '{}')",
                name,
                other.type_name()
            )),
        }
    }

    /// An error located at `line` (when known): the line of a struct field.
    #[cold]
    #[inline(never)]
    fn at_line(&self, line: u32, e: String) -> String {
        if line > 0 {
            self.cur_line.set(line);
        }
        e
    }

    #[cold]
    fn module_member(&self, name: &str, first: &str, env: &Rc<RefCell<Environment>>) -> Result<Value, String> {
        let mut v = env.borrow().get(first).ok_or_else(|| format!("'{}' is not defined", first))?;
        for part in name.split('.').skip(1) {
            v = match v {
                Value::Module(m) => m
                    .exports
                    .borrow()
                    .get(part)
                    .cloned()
                    .ok_or_else(|| format!("struct '{}' is not defined (the module does not export '{}')", name, part))?,
                other => return Err(format!("'{}' is not a struct type (it is '{}')", name, other.type_name())),
            };
        }
        Ok(v)
    }

    /// `new name(args)` with the arguments already evaluated (the VM).
    fn new_struct(&self, name: &str, args: Vec<Value>, env: &Rc<RefCell<Environment>>) -> Result<Value, String> {
        let tv = self.struct_type(name, env)?;
        Ok(Value::Struct(self.instantiate_struct(&tv, args, false)?))
    }

    #[inline(never)]
    fn eval_call(&self, callee: &Expr, args: &[Expr], env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        match callee {
            Expr::Access { target, field } => {
                let recv = self.eval(target, env.clone())?;
                return self.call_method(recv, field, args, env);
            }
            // `target?.method(...)`: if the target is nil the chain is
            // nil (the arguments are not even evaluated).
            Expr::OptAccess { target, field } => {
                let recv = self.eval(target, env.clone())?;
                if matches!(recv, Value::Nil) {
                    return Err(OPT_NIL.into());
                }
                return self.call_method(recv, field, args, env);
            }
            _ => {}
        }
        let callee_val = self.eval(callee, env.clone())?;
        let mut arg_vals = Vec::with_capacity(args.len());
        for a in args {
            arg_vals.push(self.eval(a, env.clone())?);
        }
        self.call_value(callee_val, arg_vals, env)
    }

    /// `s.equals(other)` when `other` is a struct of the same type and the
    /// type has the method (never with `nil` or a value of another type, so
    /// `a == b` and `b == a` agree). `None`: identity decides.
    fn call_equals(
        &self,
        s: &Rc<RefCell<StructInstance>>,
        other: &Value,
        env: &Rc<RefCell<Environment>>,
    ) -> Result<Option<bool>, String> {
        let Value::Struct(o) = other else {
            return Ok(None);
        };
        {
            let (sb, ob) = (s.borrow(), o.borrow());
            if !sb.methods.contains_key("equals") || !Rc::ptr_eq(&sb.layout, &ob.layout) && sb.type_name != ob.type_name {
                return Ok(None);
            }
        }
        let m = Value::struct_bound(Rc::clone(s), "equals");
        match self.call_value(m, vec![other.clone()], Rc::clone(env))? {
            Value::Bool(b) => Ok(Some(b)),
            v => Err(format!(
                "'{}.equals' must return a bool, got '{}'",
                s.borrow().type_name,
                v.type_name()
            )),
        }
    }

    /// `l == r` (spec §12): structural for lists and maps, and a struct with an
    /// `equals(other)` method decides against another of its type, at any depth.
    pub fn equal(&self, l: &Value, r: &Value, env: &Rc<RefCell<Environment>>) -> Result<bool, String> {
        match (l, r) {
            (Value::Struct(_), _) | (Value::List(_), Value::List(_)) | (Value::Map(_), Value::Map(_)) => {
                deep_equal(l, r, 0, &mut None, &mut |s, o| self.call_equals(s, o, env))
            }
            (Value::Array(_), Value::Array(_) | Value::List(_)) | (Value::List(_), Value::Array(_)) => Ok(array_equal(l, r)),
            _ => Ok(scalar_equal(l, r)),
        }
    }

    /// `recv.field(args)`: built-in list/map/str methods (`xs.push(1)`)
    /// or a call of the field's value.
    fn call_method(
        &self,
        recv: Value,
        field: &str,
        args: &[Expr],
        env: Rc<RefCell<Environment>>,
    ) -> Result<Value, String> {
        let is_builtin_recv = match &recv {
            Value::List(_) | Value::Array(_) | Value::Str(_) | Value::Buffer(_) => true,
            Value::Map(m) => !map_key_is_method(m, field),
            _ => false,
        };
        let mut arg_vals = Vec::with_capacity(args.len());
        for a in args {
            arg_vals.push(self.eval(a, env.clone())?);
        }
        self.check_private(&recv, field, &env)?;
        if is_builtin_recv {
            if let Some(r) = crate::native::collections::call_method(self, &recv, field, &arg_vals) {
                return r;
            }
            // a key holding something else (`{keys: 5}.keys2()`): calling it says what it is
            if matches!(&recv, Value::Map(m) if m.borrow().contains_key(field)) {
                let callee_val = self.eval_access(recv, field)?;
                return self.call_value(callee_val, arg_vals, env);
            }
            return Err(format!(
                "'{}' has no method '{}'",
                recv.type_name(),
                field
            ));
        }
        let callee_val = self.eval_access(recv, field)?;
        self.call_value(callee_val, arg_vals, env)
    }

    // ---------- assignment ----------

    #[inline(never)]
    fn eval_assign(
        &self,
        target: &Expr,
        op: Option<BinaryOp>,
        value: &Expr,
        env: Rc<RefCell<Environment>>,
    ) -> Result<Value, String> {
        match target {
            Expr::Ident(name) => {
                // `s += x` and `s = s + x`: the operands, in the usual order
                let append = match (op, value) {
                    (Some(bop), _) => Some((bop, value)),
                    (None, Expr::Binary { left, op: BinaryOp::Add, right }) if matches!(&**left, Expr::Ident(l) if l == name) => Some((BinaryOp::Add, &**right)),
                    _ => None,
                };
                let v = match append {
                    None => self.eval(value, env.clone())?,
                    Some((bop, rhs_expr)) => {
                        let cur = env
                            .borrow()
                            .get_sym(name.sym)
                            .ok_or_else(|| format!("variable '{}' is not defined", name))?;
                        let rhs = self.eval(rhs_expr, env.clone())?;
                        if let (BinaryOp::Add, Value::Str(_), Value::Str(r)) = (bop, &cur, &rhs) {
                            return self.append_in_place(name, cur, r, &env);
                        }
                        eval_binary(cur, bop, rhs)?
                    }
                };
                env.borrow_mut().assign_sym(name.sym, v.clone())?;
                Ok(v)
            }

            Expr::Access { target: obj, field } => {
                let o = self.eval(obj, env.clone())?;
                self.check_private(&o, field, &env)?;
                let v = match op {
                    None => self.eval(value, env)?,
                    Some(bop) => {
                        let cur = self.eval_access(o.clone(), field)?;
                        let rhs = self.eval(value, env)?;
                        eval_binary(cur, bop, rhs)?
                    }
                };
                self.assign_field(&o, field, v.clone())?;
                Ok(v)
            }

            Expr::Index { target: obj, index } => {
                let o = self.eval(obj, env.clone())?;
                let i = self.eval(index, env.clone())?;
                let v = match op {
                    None => self.eval(value, env)?,
                    Some(bop) => {
                        let cur = eval_index(o.clone(), i.clone())?;
                        let rhs = self.eval(value, env)?;
                        eval_binary(cur, bop, rhs)?
                    }
                };
                assign_index(&o, i, v.clone())?;
                Ok(v)
            }

            _ => Err("invalid assignment target".into()),
        }
    }

    /// Runs an asynchronous native method (`start_async`) to completion,
    /// waiting cooperatively; `None` when `method` is an ordinary one.
    fn poll_async(&self, receiver: &NativeObjectRef, method: &str, args: &[Value]) -> Option<Result<Value, String>> {
        sched::take_offered_gate();
        let mut poller = match receiver.start_async(method, args)? {
            Ok(p) => p,
            Err(e) => return Some(Err(e)),
        };
        // the operation may say what its completion sets: until then this
        // task need not be asked
        let gate = sched::take_offered_gate();
        let mut out = None;
        let waited = self.keep_loc(|| {
            sched::wait_until_on_restored(gate.as_ref(), || {
                if out.is_none() {
                    out = poller();
                }
                out.is_some()
            })
        });
        Some(waited.and_then(|()| out.expect("ready")))
    }

    /// The next item of a readable stream for `for x in stream`: `None` at the
    /// end, and also after an error value, which the stream keeps in its
    /// `error` field (errors are values: the loop does not raise it).
    pub fn stream_next(&self, o: &NativeObjectRef) -> Result<Option<Value>, String> {
        // a stream of values (`fogu:stream`): pulled through its chain
        if crate::native::vstream::is_value_stream(o) {
            return crate::native::vstream::for_next(self, o);
        }
        match self.call_native_method(o, "next", &[]) {
            Ok(Value::Nil) => Ok(None),
            Ok(Value::Error(e)) => {
                o.call("__fail", &[Value::Error(e)])?;
                Ok(None)
            }
            Ok(v) => Ok(Some(v)),
            Err(e) if e.starts_with(super::value::ERR_VALUE_PREFIX) => {
                let msg = e.strip_prefix(super::value::ERR_VALUE_PREFIX).unwrap_or(&e).to_string();
                o.call("__fail", &[Value::Str(msg.into())])?;
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    /// A native method called by the interpreter itself (`for conn in
    /// listener`): asynchronous ones wait cooperatively.
    pub fn call_native_method(&self, receiver: &NativeObjectRef, method: &str, args: &[Value]) -> Result<Value, String> {
        match self.poll_async(receiver, method, args) {
            Some(r) => r,
            None => receiver.call(method, args),
        }
    }

    /// `name = cur + rhs` for strings, growing the text in place when the
    /// variable holds the only other reference (amortized O(1) appends
    /// instead of copying the whole string every time).
    fn append_in_place(&self, name: &str, cur: Value, rhs: &Str, env: &Rc<RefCell<Environment>>) -> Result<Value, String> {
        let Value::Str(mut s) = cur else { unreachable!() };
        env.borrow_mut().update(name, |slot| {
            // the variable still holds the value read above: let go of its reference
            if matches!(slot, Value::Str(old) if Str::ptr_eq(old, &s)) {
                *slot = Value::Nil;
            }
            s.push_str(rhs);
            *slot = Value::Str(s.clone());
            Value::Str(s)
        })
    }

    fn assign_field(&self, target: &Value, field: &str, v: Value) -> Result<(), String> {
        match target {
            Value::Map(m) => {
                super::value::wr(m)?.insert(field.into(), v);
                Ok(())
            }
            Value::Struct(s) => {
                let mut b = super::value::wr(s)?;
                match b.field_mut(field) {
                    Some(slot) => {
                        *slot = v;
                        Ok(())
                    }
                    None => Err(format!(
                        "field '{}' does not exist on '{}'",
                        field, b.type_name
                    )),
                }
            }
            Value::Object(o) => o.set(field, v),
            Value::Module(_) => Err(format!(
                "cannot assign to '{}': module exports are read-only",
                field
            )),
            other => Err(format!(
                "assignment '.{}' not applicable to '{}'",
                field,
                other.type_name()
            )),
        }
    }

    // ---------- call ----------

    /// Starts an `fg` task that runs `f` (used by native modules that must
    /// call Fogu code without blocking the caller, e.g. WebSocket handlers).
    pub fn spawn_task(&self, f: Box<dyn FnOnce(&Interpreter) -> Result<(), String>>) -> Result<(), String> {
        self.install_switch_hook();
        let me = self as *const Interpreter as usize;
        let started = self.position();
        sched::spawn(Box::new(move || {
            // SAFETY: as for `fg`: the interpreter lives until the end of the
            // program and pending tasks are discarded in `shutdown`.
            let it = unsafe { &*(me as *const Interpreter) };
            f(it).map_err(|e| it.task_error(e, &started))
        }))
    }

    pub fn call_value(
        &self,
        callee_val: Value,
        arg_vals: Vec<Value>,
        env: Rc<RefCell<Environment>>,
    ) -> Result<Value, String> {
        // the standard library serves some calls itself (servers, `fogu:vm`…);
        // it only intercepts native functions and native objects' methods, so
        // calls of Fogu functions and struct methods skip that chain
        if let Some(host) = crate::host::get() {
            let interceptable = match &callee_val {
                Value::NativeFn(f) => match f.intercept.get() {
                    0 => {
                        let may = host.may_intercept_native(f);
                        f.intercept.set(if may { 2 } else { 1 });
                        may
                    }
                    n => n == 2,
                },
                Value::BoundMethod(bm) => bm.receiver.with_name(|n| host.may_intercept_object(n)),
                _ => false,
            };
            if interceptable {
                match host.intercept(&callee_val, &arg_vals, self, &env) {
                    Some(crate::host::Handled::Native(r)) => return self.native_result(r),
                    Some(crate::host::Handled::Direct(r)) => return r,
                    None => {}
                }
            }
            host.before_call(self, &env);
        }

        // === EventEmitter.emit interception ===
        self.call_value_rest(callee_val, arg_vals, env)
    }

    fn call_value_rest(
        &self,
        callee_val: Value,
        arg_vals: Vec<Value>,
        env: Rc<RefCell<Environment>>,
    ) -> Result<Value, String> {
        // each kind of callee has its own `#[inline(never)]` method: the
        // recursion of Fogu calls only carries the frame of the kind in use
        match callee_val {
            Value::Fn(f) => self.call_fn(f, arg_vals),
            Value::NativeFn(f) => self.call_native_fn(&f, arg_vals),
            Value::BoundMethod(b) if b.method == "emit" && b.receiver.name() == "EventEmitter" => {
                self.emit_event(&b.receiver, arg_vals)
            }
            // a method value is usually fresh (`obj.m(...)`): take its parts without copying
            Value::BoundMethod(b) => {
                let b = Rc::try_unwrap(b).unwrap_or_else(|b| BoundMethodValue { receiver: b.receiver.clone(), method: b.method.clone() });
                self.call_bound(b.receiver, b.method, arg_vals, env)
            }
            Value::StructBoundMethod(b) => {
                let b = Rc::try_unwrap(b).unwrap_or_else(|b| StructBoundMethodValue { receiver: Rc::clone(&b.receiver), method: b.method.clone() });
                self.call_struct_method(b.receiver, b.method, arg_vals)
            }
            other => Err(format!(
                "value of type '{}' is not callable",
                other.type_name()
            )),
        }
    }

    /// `EventEmitter.emit(event, ...)` calls the listeners.
    #[inline(never)]
    fn emit_event(&self, receiver: &NativeObjectRef, arg_vals: Vec<Value>) -> Result<Value, String> {
        if arg_vals.is_empty() {
            return Err("emit(event, ...) expects at least 1 argument".into());
        }
        let event = match &arg_vals[0] {
            Value::Str(s) => s.clone(),
            other => {
                return Err(format!(
                    "emit: the event name must be str, got '{}'",
                    other.type_name()
                ))
            }
        };
        let call_args: Vec<Value> = arg_vals[1..].to_vec();

        let snap: Vec<(Value, u64, bool)> =
            receiver.with_emitter(|e| e.get_listeners(&event))?;

        if snap.is_empty() {
            return Ok(Value::Bool(false));
        }

        for (func, id, once) in &snap {
            // a `once` listener is removed before it runs (as in Node), so an
            // emit of the same event from inside it does not run it again;
            // `on` listeners stay
            if *once {
                receiver.with_emitter_mut(|e| {
                    e.remove_listener_by_id(&event, *id);
                })?;
            }
            self.call_value(func.clone(), call_args.clone(), self.globals.clone())?;
        }

        return Ok(Value::Bool(true));
    }

    #[inline(never)]
    fn call_fn(&self, f: Rc<FnValue>, arg_vals: Vec<Value>) -> Result<Value, String> {
        check_arity("function", &f.name, &f.params, arg_vals.len())?;
        let saved = self.enter(f.module.as_ref());

        // Try native execution (hot numeric functions).
        if let Some(deadline) = self.jit_gate() {
            let r = {
                let _native = NativeGuard::new(self);
                self.jit.borrow_mut().call_fn(&f, &arg_vals, deadline)
            };
            if let Some(r) = r {
                if r.is_err() {
                    self.sync_jit_line();
                } else {
                    self.leave(saved);
                }
                return r.map_err(|e| self.jit_error(e));
            }
        }

        if !sched::stack_ok() {
            return Err(ops::ERR_STACK.into());
        }
        if let Err(e) = self.check_deadline() {
            self.leave(saved);
            return Err(e);
        }

        if self.vm_enabled {
            if let Some(proto) = self.vm_protos.get(&f, false) {
                let r = vm::run(self, &proto, &f, None, arg_vals);
                if r.is_ok() {
                    self.leave(saved);
                }
                return r;
            }
        }

        let parent = f.closure.clone().unwrap_or_else(|| self.globals.clone());
        let fn_env = Environment::call_scope(parent);
        bind_params(&mut fn_env.borrow_mut(), &f.params, &f.param_syms, arg_vals);
        let end = CallEnd::new(fn_env);
        let r = self.run_body(&f.name, &f.body, Rc::clone(&*end.0));
        // the scope goes back for the next call, unless a closure kept it
        drop(end);
        if r.is_ok() {
            self.leave(saved);
        }
        r
    }

    #[inline(never)]
    fn call_native_fn(&self, f: &NativeFnValue, arg_vals: Vec<Value>) -> Result<Value, String> {
        // the few that read sized lists themselves get them as they are
        let arg_vals = if matches!(f.name.as_str(), "len" | "print" | "str" | "typeof" | "stringify") {
            arg_vals
        } else {
            lists_for_natives(arg_vals)
        };
        if f.variadic {
            if arg_vals.len() < f.arity {
                return Err(format!(
                    "native function '{}' expects at least {} arguments, got {}",
                    f.name,
                    f.arity,
                    arg_vals.len()
                ));
            }
        } else if arg_vals.len() != f.arity {
            return Err(format!(
                "native function '{}' expects {} arguments, got {}",
                f.name,
                f.arity,
                arg_vals.len()
            ));
        }
        self.native_result((f.func)(&arg_vals))
    }

    #[inline(never)]
    fn call_bound(&self, receiver: NativeObjectRef, method: String, arg_vals: Vec<Value>, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
        // a sized list crosses to a worker as it is (FDE M2, `docs/architecture/fde-m2.md` §3.5)
        let arg_vals = if method == "call" && arg_vals.iter().any(|v| matches!(v, Value::Array(_))) && receiver.with_name(|n| n == "Worker") {
            arg_vals
        } else {
            lists_for_natives(arg_vals)
        };
        // methods that need the interpreter (`Agent.run`, `GrpcServer.serve`)
        if let Some(r) = crate::host::get().and_then(|h| h.intercept_method(&receiver, &method, &arg_vals, self, &env)) {
            return self.native_result(r);
        }
        // the methods of `fogu:stream` call Fogu functions (`map`, `reduce` …)
        if receiver.with_name(|n| n == "Stream") {
            if let Some(r) = crate::native::vstream::method(self, &receiver, &method, &arg_vals) {
                return self.native_result(r);
            }
        }
        // blocking methods (`Mutex.lock`, `WaitGroup.wait`) first wait
        // cooperatively, without holding a borrow of the object
        if let Some(ready) = receiver.wait_for(&method) {
            self.keep_loc(|| sched::wait_until(|| ready()))?;
        }
        // asynchronous methods (network requests) are polled cooperatively
        if let Some(r) = self.poll_async(&receiver, &method, &arg_vals) {
            return self.native_result(r);
        }
        // `Once.do(fn)` calls a Fogu function: only the first time
        if method == "do" && receiver.name() == "Once" {
            let f = arg_vals.into_iter().next().ok_or("Once.do(fn) expects a function")?;
            return match receiver.call("claim", &[])? {
                Value::Bool(true) => self.call_value(f, Vec::new(), env),
                _ => Ok(Value::Nil),
            };
        }
        self.native_result(receiver.call(&method, &arg_vals))
    }

    #[inline(never)]
    fn call_struct_method(&self, receiver: Rc<RefCell<StructInstance>>, method: String, arg_vals: Vec<Value>) -> Result<Value, String> {
        let f = {
            let b = receiver.borrow();
            b.methods
                .get(&method)
                .cloned()
                .ok_or_else(|| format!("method '{}' does not exist", method))?
        };
        self.call_struct_fn(receiver, f, &method, arg_vals)
    }

    /// Calls the method `f` (named `method`) of `receiver`.
    fn call_struct_fn(&self, receiver: Rc<RefCell<StructInstance>>, f: Rc<FnValue>, method: &str, arg_vals: Vec<Value>) -> Result<Value, String> {
        check_arity("method", method, &f.params, arg_vals.len())?;
        if !sched::stack_ok() {
            return Err(ops::ERR_STACK.into());
        }
        let saved = self.enter(f.module.as_ref());
        if self.vm_enabled {
            if let Some(proto) = self.vm_protos.get(&f, true) {
                let r = vm::run(self, &proto, &f, Some(Value::Struct(receiver)), arg_vals);
                if r.is_ok() {
                    self.leave(saved);
                }
                return r;
            }
        }
        let fn_env = Environment::call_scope(
            f.closure.clone().unwrap_or_else(|| self.globals.clone()),
        );
        {
            let mut e = fn_env.borrow_mut();
            e.define("this", Value::Struct(Rc::clone(&receiver)), false);
            bind_params(&mut e, &f.params, &f.param_syms, arg_vals);
        }
        let end = CallEnd::new(fn_env);
        let r = self.run_body(&f.name, &f.body, Rc::clone(&*end.0));
        drop(end);
        if r.is_ok() {
            self.leave(saved);
        }
        r
    }

    fn run_body(
        &self,
        name: &str,
        body: &[Stmt],
        fn_env: Rc<RefCell<Environment>>,
    ) -> Result<Value, String> {
        let saved_line = self.cur_line.get();
        let mut out = Ok(Value::Nil);
        for stmt in body {
            match self.exec(stmt, fn_env.clone()) {
                Ok(Flow::Normal) => {}
                Ok(Flow::Return(v)) => {
                    out = Ok(v);
                    break;
                }
                Ok(Flow::Break) => return Err("'break' outside a loop".into()),
                Ok(Flow::Continue) => return Err("'continue' outside a loop".into()),
                Err(e) if e == PROPAGATE => {
                    // `?`: the function returns the saved (nil, error) pair —
                    // or just the error when its declared return type is not
                    // a tuple (`fn main(): error`), keeping the return type.
                    let err = self.pending.borrow_mut().take().unwrap_or(Value::Nil);
                    let ret = match body.first() {
                        Some(Stmt::ReturnType(t)) => Some(t),
                        _ => None,
                    };
                    out = Ok(propagated_return(ret, err));
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        if let (Ok(_), Some(Stmt::ReturnType(ty))) = (&out, body.first()) {
            out = self.check_return(name, out, ty, &fn_env);
            // a value the annotation refuses is an error of the `return` that gave it, as any
            // other error of the body: the line stays the one of that statement
            if out.is_err() {
                return out;
            }
        }
        self.cur_line.set(saved_line);
        out
    }

    /// The value a function annotated `: ty` returns: checked, and an int under a
    /// float annotation made a float (out of `run_body`, which every call runs).
    #[inline(never)]
    fn check_return(&self, name: &str, out: Result<Value, String>, ty: &TypeExpr, env: &Rc<RefCell<Environment>>) -> Result<Value, String> {
        let v = out?;
        if !self.type_matches(&v, ty, env)? {
            return Err(format!("type mismatch: function '{}' must return {}, got {}", name, ty, describe_for(&v, ty)));
        }
        Ok(as_annotated(v, ty))
    }

    /// `let x: T = v` — the value must match the annotation.
    fn check_var(
        &self,
        name: &str,
        v: &Value,
        ty: &TypeExpr,
        env: &Rc<RefCell<Environment>>,
    ) -> Result<(), String> {
        if self.type_matches(v, ty, env)? {
            return Ok(());
        }
        Err(format!(
            "type mismatch: variable '{}' is declared as {}, got {}",
            name,
            ty,
            describe_for(v, ty)
        ))
    }

    /// A list declared with a sized element type (`let xs: list<u8> = …`) is
    /// stored with that size, when the declaration owns it (a literal or a
    /// fresh result: nothing else references it); every element must fit. A
    /// list other variables still reference keeps its storage (packing it would
    /// split it in two). See `docs/architecture/sized-storage.md`.
    /// `let name: t = value`: checked, stored with its size, an int under a float
    /// annotation made a float (out of line: `exec_let` runs for every `let`).
    #[inline(never)]
    fn annotated_value(&self, name: &str, value: Value, t: &TypeExpr, env: &Rc<RefCell<Environment>>) -> Result<Value, String> {
        self.check_var(name, &value, t, env)?;
        let value = self.sized_storage(name, value, t)?;
        Ok(as_annotated(value, t))
    }

    pub(crate) fn sized_storage(&self, name: &str, v: Value, ty: &TypeExpr) -> Result<Value, String> {
        let TypeExpr::Generic(outer, args) = ty else { return Ok(v) };
        // `let c: chan<int> = chan(8)`: the channel keeps the type of its values
        if let (Value::Chan(c), "chan", [TypeExpr::Named(el)]) = (&v, outer.as_str(), args.as_slice()) {
            c.elem.set(ChanValue::elem_code(el));
            return Ok(v);
        }
        let (true, [TypeExpr::Named(el)]) = (outer == "list", args.as_slice()) else { return Ok(v) };
        let Some(kind) = super::array::Elem::from_name(el) else { return Ok(v) };
        let items = match &v {
            Value::List(l) if Rc::strong_count(l) == 1 && Rc::weak_count(l) == 0 => l.borrow().clone(),
            Value::Array(a) if Rc::strong_count(a) == 1 && a.borrow().kind() != kind => a.borrow().to_values(),
            _ => return Ok(v),
        };
        match super::array::TypedArray::from_values(kind, &items) {
            Ok(a) => Ok(Value::Array(Rc::new(RefCell::new(a)))),
            Err((i, why)) => Err(format!(
                "type mismatch: variable '{}' is declared as {}, element {} is {}",
                name, ty, i, why
            )),
        }
    }

    /// Does `v` match the annotation `ty`? Struct and interface names are
    /// looked up in `env`; generic arguments are not checked (spec §27).
    fn type_matches(
        &self,
        v: &Value,
        ty: &TypeExpr,
        env: &Rc<RefCell<Environment>>,
    ) -> Result<bool, String> {
        Ok(match ty {
            TypeExpr::Any => true,
            TypeExpr::Named(n) | TypeExpr::Generic(n, _) => self.named_type_matches(v, n, env)?,
            TypeExpr::Optional(t) => matches!(v, Value::Nil) || self.type_matches(v, t, env)?,
            TypeExpr::Union(ts) => {
                for t in ts {
                    if self.type_matches(v, t, env)? {
                        return Ok(true);
                    }
                }
                false
            }
            TypeExpr::Tuple(ts) => match v {
                Value::Tuple(items) => {
                    if items.len() != ts.len() {
                        return Ok(false);
                    }
                    // `return nil, err`: with an error, the other values are free
                    if matches!(items.last(), Some(Value::Error(_)))
                        && ts.last().is_some_and(TypeExpr::has_error)
                    {
                        return Ok(true);
                    }
                    for (item, t) in items.iter().zip(ts) {
                        if !self.type_matches(item, t, env)? {
                            return Ok(false);
                        }
                    }
                    true
                }
                _ => false,
            },
        })
    }

    fn named_type_matches(
        &self,
        v: &Value,
        name: &str,
        env: &Rc<RefCell<Environment>>,
    ) -> Result<bool, String> {
        Ok(match name {
            "int" => matches!(v, Value::Int(_)),
            // int → float promotion (spec §10)
            "float" | "float64" | "float32" | "f64" | "f32" => matches!(v, Value::Float(_) | Value::Int(_)),
            // sized integers (as in Go): an int inside the type's range
            "int8" | "int16" | "int32" | "int64" | "uint8" | "uint16" | "uint32" | "uint64" | "uint"
            | "uintptr" | "byte" | "rune" | "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" => match (v, ops::Sized::from_name(name)) {
                (Value::Int(n), Some(k)) => k.fits(*n),
                _ => false,
            },
            "str" | "string" => matches!(v, Value::Str(_)),
            // one character
            "char" => matches!(v, Value::Str(s) if s.char_len() == 1),
            "bool" => matches!(v, Value::Bool(_)),
            "nil" | "void" => matches!(v, Value::Nil),
            "duration" => matches!(v, Value::Duration(_)),
            "list" => matches!(v, Value::List(_) | Value::Array(_)),
            "tuple" => matches!(v, Value::Tuple(_)),
            "buffer" => matches!(v, Value::Buffer(_)),
            "map" => matches!(v, Value::Map(_)),
            "range" => matches!(v, Value::Range(..)),
            "chan" => matches!(v, Value::Chan(_)),
            // like Go, `error` also accepts nil (no error)
            "error" => matches!(v, Value::Error(_) | Value::Nil),
            "fn" => matches!(
                v,
                Value::Fn(_)
                    | Value::NativeFn(_)
                    | Value::BoundMethod(_)
                    | Value::StructBoundMethod(_)
            ),
            "struct" => matches!(v, Value::Struct(_)),
            "object" => matches!(v, Value::Object(_)),
            other => match env.borrow().get(other) {
                Some(Value::StructType(t)) => match v {
                    Value::Struct(s) => s.borrow().type_name == t.decl.name,
                    _ => false,
                },
                Some(Value::Interface(i)) => self.satisfies(v, &i, env)?,
                Some(_) => return Err(format!("'{}' is not a type", other)),
                None => return Err(format!("unknown type '{}'", other)),
            },
        })
    }

    /// Semantics of `expr?` (spec §30).
    ///
    /// Only an `error` or a tuple (`return a, b`) whose last value is an
    /// `error` stops the function. A tuple whose last value is `nil` gives its
    /// other values (one value, or a tuple of them); any other value — a list
    /// included — is the result as it is.
    fn propagate(&self, v: Value) -> Result<Value, String> {
        let (value, err) = match &v {
            Value::Error(_) => (None, Some(v.clone())),
            Value::Tuple(t) => match t.last() {
                Some(e @ Value::Error(_)) => (None, Some(e.clone())),
                Some(Value::Nil) if t.len() == 2 => (Some(t[0].clone()), None),
                Some(Value::Nil) if t.len() > 2 => (Some(Value::tuple(t[..t.len() - 1].to_vec())), None),
                _ => (Some(v.clone()), None),
            },
            _ => (Some(v.clone()), None),
        };
        if let Some(Value::Error(e)) = err {
            let mut trace = e.trace.clone();
            trace.push(format!("{}:{}", self.cur_file.borrow(), self.cur_line.get()));
            let ne = Value::Error(Rc::new(ErrorValue {
                message: e.message.clone(),
                cause: e.cause.clone(),
                trace,
            }));
            // the error alone: the function shapes what it returns (`propagated_return`)
            *self.pending.borrow_mut() = Some(ne);
            return Err(PROPAGATE.into());
        }
        Ok(value.unwrap_or(Value::Nil))
    }

    // ---------- structs ----------

    /// The struct types a struct embeds, looked up where it was declared.
    fn embed_types(&self, tv: &StructTypeValue) -> Result<Vec<Rc<StructTypeValue>>, String> {
        let mut out = Vec::new();
        for embed_name in &tv.decl.embeds {
            let t = tv
                .env
                .borrow()
                .get(embed_name)
                .ok_or_else(|| format!("embed '{}' is not defined", embed_name))?;
            match t {
                Value::StructType(d) => out.push(d),
                other => {
                    return Err(format!(
                        "'{}' is not a struct type (it is '{}')",
                        embed_name,
                        other.type_name()
                    ))
                }
            }
        }
        Ok(out)
    }

    /// The layout of a struct type (field slots, methods), built on its first
    /// `new` and again if one of its embedded types was redeclared (REPL).
    fn struct_layout(&self, tv: &StructTypeValue, embedded_types: &[Rc<StructTypeValue>]) -> Result<Rc<StructLayout>, String> {
        let mut inner: Vec<Rc<StructLayout>> = Vec::with_capacity(embedded_types.len());
        for t in embedded_types {
            let its = self.embed_types(t)?;
            inner.push(self.struct_layout(t, &its)?);
        }
        if let Some(l) = tv.layout.borrow().as_ref() {
            if l.embed_ids.len() == inner.len() && l.embed_ids.iter().zip(&inner).all(|(id, i)| *id == i.id) {
                return Ok(Rc::clone(l));
            }
        }
        let decl = &tv.decl;
        let denv = &tv.env;
        let module = denv.borrow().module_name();
        let mut names: Vec<String> = Vec::new();
        let mut index: HashMap<String, u32> = HashMap::new();
        let mut methods: HashMap<String, Rc<FnValue>> = HashMap::new();
        let mut slot = |name: &str| {
            if !index.contains_key(name) {
                index.insert(name.to_string(), names.len() as u32);
                names.push(name.to_string());
            }
        };
        for (embed_name, il) in decl.embeds.iter().zip(&inner) {
            for n in &il.names {
                slot(n);
            }
            for (m, f) in il.methods.iter() {
                methods.entry(m.clone()).or_insert_with(|| Rc::clone(f));
            }
            slot(embed_name);
        }
        for f in &decl.fields {
            slot(&f.name);
        }
        for (mname, params, body) in &decl.methods {
            methods.insert(
                mname.clone(),
                Rc::new(FnValue {
                    name: format!("{}.{}", decl.name, mname),
                    params: params.clone(),
                    param_syms: param_syms(params),
                    body: Rc::clone(body),
                    closure: Some(Rc::clone(denv)),
                    module: module.clone(),
                }),
            );
        }
        let ctor = decl.constructor.as_ref().map(|(params, body)| {
            Rc::new(FnValue {
                name: decl.name.clone(),
                params: params.clone(),
                param_syms: param_syms(params),
                body: Rc::clone(body),
                closure: Some(Rc::clone(denv)),
                module: module.clone(),
            })
        });
        let layout = Rc::new(StructLayout {
            id: super::value::next_layout_id(),
            type_name: decl.name.clone(),
            module,
            embeds: decl.embeds.clone(),
            names,
            index,
            methods,
            ctor,
            embed_ids: inner.iter().map(|l| l.id).collect(),
        });
        *tv.layout.borrow_mut() = Some(Rc::clone(&layout));
        Ok(layout)
    }

    /// Instantiates a struct. Methods and default values resolve names in
    /// the environment where the struct was *declared*.
    fn instantiate_struct(
        &self,
        tv: &StructTypeValue,
        args: Vec<Value>,
        embedded: bool,
    ) -> Result<Rc<RefCell<StructInstance>>, String> {
        let decl = &tv.decl;
        let denv = &tv.env;
        let embedded_types = self.embed_types(tv)?;
        let layout = self.struct_layout(tv, &embedded_types)?;
        let mut values = vec![Value::Nil; layout.names.len()];

        // 1) embeds (fields and methods of the embed become visible outside);
        //    a field two embeds have keeps the value of the first
        if !embedded_types.is_empty() {
            let mut set = vec![false; values.len()];
            for (embed_name, inner_tv) in decl.embeds.iter().zip(&embedded_types) {
                let inner = self.instantiate_struct(inner_tv, Vec::new(), true)?;
                {
                    let ib = inner.borrow();
                    for (k, v) in ib.fields() {
                        let i = layout.index[k] as usize;
                        if !set[i] {
                            values[i] = v.clone();
                            set[i] = true;
                        }
                    }
                }
                let i = layout.index[embed_name] as usize;
                values[i] = Value::Struct(inner);
                set[i] = true;
            }
        }

        // 2) own fields
        for f in &decl.fields {
            let v = match &f.default {
                // (an error is located at the field, not at the `struct` line — L13)
                Some(e) => match self.eval(e, denv.clone()) {
                    Ok(v) => v,
                    Err(e) => return Err(self.at_line(f.line, e)),
                },
                None => Value::Nil,
            };
            values[layout.index[&f.name] as usize] = v;
        }

        // 3) the methods are those of the layout
        let inst = Rc::new(RefCell::new(StructInstance { layout: Rc::clone(&layout), values }));

        // 4) constructor
        match &decl.constructor {
            Some((params, _)) if embedded && !params.is_empty() => {
                // Embed whose constructor requires arguments: keeps the
                // default values.
            }
            Some((params, body)) => {
                check_arity("constructor of", &decl.name, params, args.len())?;
                let module = denv.borrow().module_name();
                let saved = self.enter(module.as_ref());
                // on the VM, unless a `?` in it must end the function that
                // called `new` (the sentinel of the tree-walker does that)
                if self.vm_enabled {
                    if let Some(f) = &layout.ctor {
                        if let Some(proto) = self.vm_protos.get(f, true).filter(|p| !p.propagates) {
                            vm::run(self, &proto, f, Some(Value::Struct(Rc::clone(&inst))), args)?;
                            self.leave(saved);
                            return Ok(inst);
                        }
                    }
                }
                let ctor_env = Environment::with_parent(denv.clone());
                {
                    let mut e = ctor_env.borrow_mut();
                    e.define("this", Value::Struct(Rc::clone(&inst)), false);
                    bind_params(&mut e, params, &[], args);
                }
                for stmt in body.iter() {
                    match self.exec(stmt, ctor_env.clone())? {
                        Flow::Normal => {}
                        Flow::Return(_) => break,
                        Flow::Break => return Err("'break' outside a loop".into()),
                        Flow::Continue => return Err("'continue' outside a loop".into()),
                    }
                }
                self.leave(saved);
            }
            None => {
                if !args.is_empty() {
                    return Err(format!(
                        "struct '{}' has no constructor, but {} arguments were passed",
                        decl.name,
                        args.len()
                    ));
                }
            }
        }
        Ok(inst)
    }

    /// `target.field` read as a value (not called): on a native object, a name
    /// that is neither a field nor one of the methods it lists is `nil` — not a
    /// method value that would fail when called (`typeof(obj.missing)` said "fn").
    /// An object that lists no methods keeps giving a method value for any name.
    pub(crate) fn eval_member(&self, target: Value, field: &str) -> Result<Value, String> {
        if let Value::Object(o) = &target {
            if let Some(v) = o.get(field) {
                return Ok(v);
            }
            let known = {
                let inner = o.inner();
                let b = inner.borrow();
                let m = b.methods();
                m.is_empty() || m.contains(&field)
            };
            return Ok(if known { Value::bound(o.clone(), field) } else { Value::Nil });
        }
        self.eval_access(target, field)
    }

    fn eval_access(&self, target: Value, field: &str) -> Result<Value, String> {
        match target {
            Value::Map(m) => Ok(m.borrow().get(field).cloned().unwrap_or(Value::Nil)),
            Value::Module(m) => {
                if field.starts_with('_') {
                    return Err(format!(
                        "'{}' is private to module '{}' (names starting with '_')",
                        field, m.name
                    ));
                }
                Ok(m.exports.borrow().get(field).cloned().unwrap_or(Value::Nil))
            }
            Value::Object(o) => {
                if let Some(v) = o.get(field) {
                    return Ok(v);
                }
                Ok(Value::bound(o, field))
            }
            // a method value shows the fields of its object (`test.each`, `describe.only`)
            Value::BoundMethod(b) => b.receiver.get(field).ok_or_else(|| format!("access '.{}' not applicable to 'fn'", field)),
            Value::Struct(s) => {
                if s.borrow().methods.contains_key(field) {
                    return Ok(Value::struct_bound(Rc::clone(&s), field));
                }
                if let Some(v) = s.borrow().field(field) {
                    return Ok(v.clone());
                }
                Err(format!(
                    "field or method '{}' does not exist on '{}'",
                    field,
                    s.borrow().type_name
                ))
            }
            Value::Error(e) => match field {
                "message" => Ok(Value::Str(e.message.clone().into())),
                // the second argument of error(): a cause (an error) or data (a map)
                "cause" => Ok(if matches!(e.cause, Value::Map(_)) { Value::Nil } else { e.cause.clone() }),
                "data" => Ok(if matches!(e.cause, Value::Map(_)) { e.cause.clone() } else { Value::Nil }),
                "trace" => Ok(Value::List(Rc::new(RefCell::new(
                    e.trace.iter().map(|t| Value::Str(t.clone().into())).collect(),
                )))),
                _ => Err(format!("error has no field '{}'", field)),
            },
            Value::Duration(ns) => match field {
                "ns" => Ok(Value::Int(ns)),
                "us" => Ok(Value::Int(ns / 1_000)),
                "ms" => Ok(Value::Int(ns / 1_000_000)),
                "seconds" => Ok(Value::Float(ns as f64 / 1e9)),
                "minutes" => Ok(Value::Float(ns as f64 / 6e10)),
                "hours" => Ok(Value::Float(ns as f64 / 3.6e12)),
                _ => Err(format!(
                    "duration has no field '{}' (use ns, us, ms, seconds, minutes, hours)",
                    field
                )),
            },
            other => Err(format!(
                "access '.{}' not applicable to '{}'",
                field,
                other.type_name()
            )),
        }
    }
}

// ---------- Types ----------

/// Type of a value for error messages (struct name for instances).
/// `describe`, saying why an int does not match a sized annotation (`int8`…).
fn describe_for(v: &Value, ty: &TypeExpr) -> String {
    let named = match ty {
        TypeExpr::Optional(t) => &**t,
        t => t,
    };
    if let (Value::Str(s), TypeExpr::Named(n)) = (v, named) {
        if n == "char" {
            return format!("str of {} characters (a char is one character)", s.char_len());
        }
    }
    if let (Value::Int(_), TypeExpr::Named(n)) = (v, named) {
        if let Some(k) = ops::Sized::from_name(n).filter(|k| !k.is_float()) {
            return ops::out_of_range(n, k);
        }
    }
    // a tuple of the right size: which value does not fit (B18)
    if let (Value::Tuple(items), TypeExpr::Tuple(ts)) = (v, named) {
        if items.len() == ts.len() {
            let shown: Vec<String> = items.iter().map(describe).collect();
            if let Some(i) = items.iter().zip(ts).position(|(x, t)| !simple_fit(x, t)) {
                return format!("({}) — value {} is {}, not {}", shown.join(", "), i + 1, describe(&items[i]), ts[i]);
            }
            return format!("({})", shown.join(", "));
        }
        return format!("a tuple of {} values", items.len());
    }
    describe(v)
}

/// For a message only: does `v` look like the built-in type `t` (no struct lookups)?
fn simple_fit(v: &Value, t: &TypeExpr) -> bool {
    match t {
        TypeExpr::Any => true,
        TypeExpr::Optional(inner) => matches!(v, Value::Nil) || simple_fit(v, inner),
        TypeExpr::Named(n) => match n.as_str() {
            "int" => matches!(v, Value::Int(_)),
            "float" | "float64" | "f64" | "float32" | "f32" => matches!(v, Value::Float(_) | Value::Int(_)),
            "str" | "string" => matches!(v, Value::Str(_)),
            "bool" => matches!(v, Value::Bool(_)),
            "error" => matches!(v, Value::Error(_) | Value::Nil),
            "nil" | "void" => matches!(v, Value::Nil),
            "list" => matches!(v, Value::List(_) | Value::Array(_)),
            "map" => matches!(v, Value::Map(_)),
            _ => true,
        },
        _ => true,
    }
}

fn describe(v: &Value) -> String {
    match v {
        Value::Struct(s) => s.borrow().type_name.clone(),
        other => other.type_name().to_string(),
    }
}

/// The value of an `interface` declaration: its own requirements and those of
/// the interfaces it embeds (already declared), merged — a check then looks
/// at one flat list.
fn interface_value(decl: &InterfaceDecl, env: &Rc<RefCell<Environment>>) -> Result<Value, String> {
    if decl.embeds.is_empty() {
        return Ok(Value::Interface(Rc::new(decl.clone())));
    }
    let mut flat = InterfaceDecl { name: decl.name.clone(), methods: Vec::new(), fields: Vec::new(), embeds: Vec::new() };
    for e in &decl.embeds {
        match env.borrow().get(e) {
            Some(Value::Interface(other)) => {
                flat.methods.extend(other.methods.iter().cloned());
                flat.fields.extend(other.fields.iter().cloned());
            }
            Some(_) => return Err(format!("interface '{}' embeds '{}', which is not an interface", decl.name, e)),
            None => return Err(format!("interface '{}' embeds '{}', which is not defined", decl.name, e)),
        }
    }
    // its own requirements replace the embedded ones of the same name
    for (m, n) in &decl.methods {
        flat.methods.retain(|(x, _)| x != m);
        flat.methods.push((m.clone(), *n));
    }
    for (f, t) in &decl.fields {
        flat.fields.retain(|(x, _)| x != f);
        flat.fields.push((f.clone(), t.clone()));
    }
    Ok(Value::Interface(Rc::new(flat)))
}

/// Can a function with these parameters be called with `n` arguments?
fn accepts(params: &[String], n: usize) -> bool {
    match super::ast::rest_param(params) {
        Some(_) => true,
        None => params.len() >= n,
    }
}

impl Interpreter {
    /// Structural interfaces (spec §25): a struct (or a map) satisfies an
    /// interface when it has every required method — one that accepts the
    /// arguments the interface declares — and every required field, with a
    /// value of the field's type.
    fn satisfies(&self, v: &Value, iface: &InterfaceDecl, env: &Rc<RefCell<Environment>>) -> Result<bool, String> {
        match v {
            Value::Struct(s) => {
                let s = s.borrow();
                if !iface.methods.iter().all(|(m, n)| s.methods.get(m).is_some_and(|f| accepts(&f.params, *n))) {
                    return Ok(false);
                }
                for (name, ty) in &iface.fields {
                    match s.field(name) {
                        Some(value) if self.type_matches(value, ty, env)? => {}
                        _ => return Ok(false),
                    }
                }
                Ok(true)
            }
            Value::Map(m) => {
                let m = m.borrow();
                let methods = iface.methods.iter().all(|(name, n)| match m.get(name.as_str()) {
                    Some(Value::Fn(f)) => accepts(&f.params, *n),
                    Some(Value::NativeFn(_)) => true,
                    _ => false,
                });
                if !methods {
                    return Ok(false);
                }
                for (name, ty) in &iface.fields {
                    match m.get(name.as_str()) {
                        Some(value) if self.type_matches(value, ty, env)? => {}
                        _ => return Ok(false),
                    }
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

// ---------- Parameters ----------

/// Error if more arguments than parameters are passed (except with
/// `...rest`). Missing arguments are `nil` (or their default value).
fn check_arity(what: &str, name: &str, params: &[String], n: usize) -> Result<(), String> {
    if rest_param(params).is_none() && n > params.len() {
        return Err(format!(
            "{} '{}' expects at most {} arguments, got {}",
            what,
            name,
            params.len(),
            n
        ));
    }
    Ok(())
}

/// Binds the arguments to the parameters; `...rest` receives the list of the rest.
/// Binds the arguments to the parameters; `syms` are the parameters' interned
/// names when the function has them (a constructor binds by text).
/// `Some(true)` for `float32` / `f32`, `Some(false)` for the other float annotations
/// (`float`, `float64`, `f64`, and those with `?`), `None` for any other type.
pub(crate) fn float_annotation(ty: &TypeExpr) -> Option<bool> {
    match ty {
        TypeExpr::Named(n) => match n.as_str() {
            "float" | "float64" | "f64" => Some(false),
            "float32" | "f32" => Some(true),
            _ => None,
        },
        TypeExpr::Optional(inner) => float_annotation(inner),
        _ => None,
    }
}

/// A value as a name annotated `ty` holds it: an int under a float annotation is
/// that float (B03 — `let x: float = 3` is `3.0`, as in Go); anything else as it is.
#[inline]
pub(crate) fn as_annotated(v: Value, ty: &TypeExpr) -> Value {
    match v {
        Value::Int(n) => match float_annotation(ty) {
            Some(true) => Value::Float(n as f32 as f64),
            Some(false) => Value::Float(n as f64),
            None => v,
        },
        v => v,
    }
}

fn bind_params(e: &mut Environment, params: &[String], syms: &[Sym], mut args: Vec<Value>) {
    let rest = rest_param(params);
    let fixed = if rest.is_some() { params.len() - 1 } else { params.len() };
    let extra = if args.len() > fixed { args.split_off(fixed) } else { Vec::new() };
    // the common case: exactly the fixed parameters, moved into the scope
    let mut it = args.into_iter();
    for (i, _) in params[..fixed].iter().enumerate() {
        let v = it.next().unwrap_or(Value::Nil);
        match syms.get(i) {
            Some(s) => e.define_sym(*s, v, true),
            None => e.define(&params[i], v, true),
        }
    }
    if let Some(r) = rest {
        e.define(r, Value::List(Rc::new(RefCell::new(extra))), true);
    }
}

// ---------- Channels ----------

pub enum RecvError {
    Closed,
    Other(String),
}

/// Pushes without waiting (used when it is known there is room).
fn chan_push(ch: &Rc<ChanValue>, v: Value) -> Result<(), String> {
    if ch.closed.get() {
        return Err("send on a closed channel".into());
    }
    // `chan<int>`: the declared type of its values (§6)
    let elem = ch.elem.get();
    if elem != 0 && !ChanValue::elem_fits(elem, &v) {
        return Err(format!("type mismatch: a chan<{}> cannot carry '{}'", ChanValue::elem_name(elem), v.type_name()));
    }
    ch.queue.borrow_mut().push_back(v);
    ch.sent.set(ch.sent.get() + 1);
    ch.wake_receiver();
    sched::note_progress();
    Ok(())
}

/// Can an `fg` task park behind a gate (instead of being resumed by every
/// pass of the scheduler to check its condition)? Not the main program, which
/// runs the passes, and not on WebAssembly, where tasks never suspend. With
/// few tasks, resuming them to check costs less than a gate (an allocation
/// and the parked set): they park once there are many.
fn can_park() -> bool {
    !cfg!(target_family = "wasm") && sched::in_task() && sched::crowded()
}

/// Waits until `ready()`. A task parks behind a gate added to `waiters` (and
/// opened at `timer`, the deadline of a `timeout` channel): only a change of
/// the channel that may satisfy it wakes it, so many blocked tasks cost nothing.
fn chan_wait(ch: &ChanValue, waiters: &crate::runtime::value::Waiters, timer: Option<std::time::Instant>, mut ready: impl FnMut() -> bool) -> Result<(), String> {
    // the common case: no wait at all
    if ready() {
        return Ok(());
    }
    if !can_park() {
        return sched::wait_until(ready);
    }
    while !ready() {
        let gate = sched::new_local_gate();
        waiters.add(&gate);
        ch.note_parked();
        let key = timer.map(|d| sched::open_at(d, &gate));
        let r = sched::wait_until_on(Some(&gate), || gate.load(std::sync::atomic::Ordering::Acquire));
        if let Some(k) = key {
            sched::cancel_open_at(k);
        }
        r?;
    }
    Ok(())
}

/// Blocking (cooperative) send.
pub fn chan_send(ch: &Rc<ChanValue>, v: Value) -> Result<(), String> {
    if let Some(core) = &ch.shared {
        return shared_send(core, &v);
    }
    // WebAssembly: a task cannot be suspended, so sends never wait (see sched_wasm.rs)
    if cfg!(target_family = "wasm") {
        return chan_push(ch, v);
    }
    chan_wait(ch, &ch.send_waiters, None, || ch.closed.get() || ch.queue.borrow().len() < ch.capacity())?;
    chan_push(ch, v)?;
    // room left: the next sender waiting for it may go too
    if ch.parked.get() && ch.queue.borrow().len() < ch.capacity() {
        ch.wake_sender();
    }
    if ch.buffer == 0 {
        // Rendezvous: wait for the receiver to take the value.
        let my_seq = ch.sent.get();
        let taken = || ch.recvd.get() >= my_seq || ch.closed.get();
        if taken() {
            return Ok(());
        }
        if !can_park() {
            return sched::wait_until(taken);
        }
        while !taken() {
            let gate = sched::new_local_gate();
            ch.taken_waiters.borrow_mut().push_back((my_seq, sched::Gate::clone(&gate)));
            ch.note_parked();
            sched::wait_until_on(Some(&gate), || gate.load(std::sync::atomic::Ordering::Acquire))?;
        }
    }
    Ok(())
}

/// Blocking (cooperative) receive.
pub fn chan_recv(ch: &Rc<ChanValue>) -> Result<Value, RecvError> {
    if let Some(core) = &ch.shared {
        return shared_recv(core);
    }
    chan_wait(ch, &ch.recv_waiters, ch.timer.get(), || {
        ch.poll_timer();
        !ch.queue.borrow().is_empty() || ch.closed.get()
    })
    .map_err(RecvError::Other)?;
    let v = ch.queue.borrow_mut().pop_front();
    match v {
        Some(v) => {
            ch.recvd.set(ch.recvd.get() + 1);
            ch.taken();
            // more to take (or closed): the next receiver may go too
            if ch.parked.get() && (!ch.queue.borrow().is_empty() || ch.closed.get()) {
                ch.wake_receiver();
            }
            sched::note_progress();
            Ok(v)
        }
        None => {
            // closed and empty: every receiver ends
            ch.wake_receiver();
            Err(RecvError::Closed)
        }
    }
}

/// A `sync.Channel` (FDE M2): out of line, so a local channel's paths stay as they were.
#[cold]
#[inline(never)]
fn shared_send(core: &std::sync::Arc<crate::runtime::shared::SharedChan>, v: &Value) -> Result<(), String> {
    crate::runtime::shared::send(core, v)
}

#[cold]
#[inline(never)]
fn shared_recv(core: &std::sync::Arc<crate::runtime::shared::SharedChan>) -> Result<Value, RecvError> {
    match crate::runtime::shared::recv(core) {
        Ok(Some(v)) => Ok(v),
        Ok(None) => Err(RecvError::Closed),
        Err(e) => Err(RecvError::Other(e)),
    }
}

// ---------- Indexing ----------

thread_local! {
    /// What the main program declares at its top level: a name read before its
    /// declaration ran (a function called above `let x`) is reported as that (L14).
    static PROGRAM_NAMES: RefCell<std::collections::HashSet<String>> = RefCell::new(std::collections::HashSet::new());
}

#[cold]
#[inline(never)]
fn undefined(name: &str) -> String {
    if PROGRAM_NAMES.with(|n| n.borrow().contains(name)) {
        return format!("variable '{}' used before its declaration\n  help: declare '{}' before the code that uses it runs (there is no hoisting)", name, name);
    }
    format!("variable '{}' is not defined", name)
}

fn norm_index(i: i64, len: usize) -> Result<usize, String> {
    let len_i = len as i64;
    let idx = if i < 0 { i + len_i } else { i };
    if idx < 0 || idx >= len_i {
        return Err(format!("index {} out of bounds (length {})", i, len));
    }
    Ok(idx as usize)
}

fn eval_index(target: Value, index: Value) -> Result<Value, String> {
    match (target, index) {
        (Value::List(l), Value::Int(i)) => {
            let v = l.borrow();
            let idx = norm_index(i, v.len())?;
            Ok(v[idx].clone())
        }
        (Value::Tuple(t), Value::Int(i)) => {
            let idx = norm_index(i, t.len())?;
            Ok(t[idx].clone())
        }
        (Value::Array(a), Value::Int(i)) => {
            let a = a.borrow();
            let idx = norm_index(i, a.len())?;
            Ok(a.get(idx))
        }
        (Value::Map(m), Value::Str(k)) => Ok(m.borrow().get(k.as_str()).cloned().unwrap_or(Value::Nil)),
        (Value::Module(m), Value::Str(k)) => {
            Ok(m.exports.borrow().get(k.as_str()).cloned().unwrap_or(Value::Nil))
        }
        (Value::Buffer(b), Value::Int(i)) => {
            let b = b.borrow();
            let idx = norm_index(i, b.len())?;
            Ok(Value::Int(b[idx] as i64))
        }
        // O(1) on ASCII text (the char count is cached in the `Str`)
        (Value::Str(s), Value::Int(i)) => {
            let idx = norm_index(i, s.char_len())?;
            Ok(Value::Str(s.char_at(idx).unwrap_or_default().into()))
        }
        (t, i) => Err(format!(
            "cannot index '{}' with '{}'",
            t.type_name(),
            i.type_name()
        )),
    }
}

fn assign_index(target: &Value, index: Value, v: Value) -> Result<(), String> {
    match (target, index) {
        (Value::List(l), Value::Int(i)) => {
            let mut b = super::value::wr(l)?;
            let idx = norm_index(i, b.len())?;
            b[idx] = v;
            Ok(())
        }
        (Value::Map(m), Value::Str(k)) => {
            super::value::wr(m)?.insert(k, v);
            Ok(())
        }
        (Value::Array(a), Value::Int(i)) => {
            let mut a = super::value::wr(a)?;
            let idx = norm_index(i, a.len())?;
            a.set(idx, &v).map_err(|why| array_mismatch(&a, &why))
        }
        (Value::Buffer(b), Value::Int(i)) => {
            let byte = match v {
                Value::Int(n) if (0..=255).contains(&n) => n as u8,
                other => return Err(format!("a buffer holds bytes (ints 0..255), got {}", other.to_display_string())),
            };
            let mut b = b.borrow_mut();
            let idx = norm_index(i, b.len())?;
            b[idx] = byte;
            Ok(())
        }
        (t, i) => Err(format!(
            "cannot assign to index '{}' of '{}'",
            i.type_name(),
            t.type_name()
        )),
    }
}

// ---------- Arithmetic and comparison ----------

#[doc(hidden)]
pub fn eval_binary(l: Value, op: BinaryOp, r: Value) -> Result<Value, String> {
    use BinaryOp::*;

    match op {
        Eq => return Ok(Value::Bool(values_equal(&l, &r))),
        Ne => return Ok(Value::Bool(!values_equal(&l, &r))),
        Lt | Le | Gt | Ge => return compare_values(l, op, r),
        // bits: ints only
        BitAnd | BitOr | BitXor | Shl | Shr => {
            return match (&l, &r) {
                (Value::Int(a), Value::Int(b)) => match op {
                    BitAnd => Ok(a & b),
                    BitOr => Ok(a | b),
                    BitXor => Ok(a ^ b),
                    Shl => ops::int_shl(*a, *b),
                    _ => ops::int_shr(*a, *b),
                }
                .map(Value::Int)
                .map_err(|c| ops::code_message(c).to_string()),
                _ => Err(format!(
                    "operator not applicable between '{}' and '{}'",
                    l.type_name(),
                    r.type_name()
                )),
            };
        }
        _ => {}
    }

    match (l, r) {
        (Value::Int(a), Value::Int(b)) => {
            let res = match op {
                Add => a.checked_add(b).ok_or(ops::CODE_OVERFLOW),
                Sub => a.checked_sub(b).ok_or(ops::CODE_OVERFLOW),
                Mul => a.checked_mul(b).ok_or(ops::CODE_OVERFLOW),
                Div => ops::int_div(a, b),
                Rem => ops::int_rem(a, b),
                Pow => ops::int_pow(a, b),
                _ => unreachable!(),
            };
            res.map(Value::Int)
                .map_err(|c| ops::code_message(c).to_string())
        }

        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(match op {
            Add => a + b,
            Sub => a - b,
            Mul => a * b,
            Div => a / b,
            Rem => a % b,
            Pow => a.powf(b),
            _ => unreachable!(),
        })),

        (Value::Int(a), Value::Float(b)) => eval_binary(Value::Float(a as f64), op, Value::Float(b)),
        (Value::Float(a), Value::Int(b)) => eval_binary(Value::Float(a), op, Value::Float(b as f64)),

        (Value::Str(a), Value::Str(b)) => match op {
            Add => Ok(Value::Str(a + &b)),
            _ => Err("operator not applicable to strings".into()),
        },

        (Value::Duration(a), Value::Duration(b)) => match op {
            Add => a.checked_add(b).map(Value::Duration).ok_or_else(|| ops::ERR_OVERFLOW.into()),
            Sub => a.checked_sub(b).map(Value::Duration).ok_or_else(|| ops::ERR_OVERFLOW.into()),
            Rem => ops::int_rem(a, b)
                .map(Value::Duration)
                .map_err(|c| ops::code_message(c).to_string()),
            // duration / duration = how many times it fits (float)
            Div if b == 0 => Err(ops::ERR_DIV_ZERO.into()),
            Div => Ok(Value::Float(a as f64 / b as f64)),
            _ => Err("operator not applicable between 'duration' and 'duration'".into()),
        },
        (Value::Duration(d), Value::Int(n)) => match op {
            Mul => d.checked_mul(n).map(Value::Duration).ok_or_else(|| ops::ERR_OVERFLOW.into()),
            Div => ops::int_div(d, n)
                .map(Value::Duration)
                .map_err(|c| ops::code_message(c).to_string()),
            _ => Err("operator not applicable between 'duration' and 'int'".into()),
        },
        (Value::Int(n), Value::Duration(d)) if op == Mul => {
            d.checked_mul(n).map(Value::Duration).ok_or_else(|| ops::ERR_OVERFLOW.into())
        }
        (Value::Duration(d), Value::Float(f)) => match op {
            Mul => scale_duration(d, f),
            Div if f == 0.0 => Err(ops::ERR_DIV_ZERO.into()),
            Div => scale_duration(d, 1.0 / f),
            _ => Err("operator not applicable between 'duration' and 'float'".into()),
        },
        (Value::Float(f), Value::Duration(d)) if op == Mul => scale_duration(d, f),

        (Value::List(a), Value::List(b)) => match op {
            Add => {
                let mut result = a.borrow().clone();
                result.extend(b.borrow().iter().cloned());
                Ok(Value::List(Rc::new(RefCell::new(result))))
            }
            _ => Err("operator not applicable to lists".into()),
        },
        // a sized list with another list: an ordinary list of the values
        (a @ (Value::Array(_) | Value::List(_)), b @ (Value::Array(_) | Value::List(_))) => match op {
            Add => {
                let mut result = list_items(&a);
                result.extend(list_items(&b));
                Ok(Value::List(Rc::new(RefCell::new(result))))
            }
            _ => Err("operator not applicable to lists".into()),
        },

        (a, b) => Err(format!(
            "operator not applicable between '{}' and '{}'",
            a.type_name(),
            b.type_name()
        )),
    }
}

fn scale_duration(d: i64, f: f64) -> Result<Value, String> {
    let v = (d as f64 * f).round();
    if !v.is_finite() || v.abs() >= i64::MAX as f64 {
        return Err(ops::ERR_OVERFLOW.into());
    }
    Ok(Value::Duration(v as i64))
}

fn compare_values(l: Value, op: BinaryOp, r: Value) -> Result<Value, String> {
    use BinaryOp::*;
    use std::cmp::Ordering;

    let ordering: Option<Ordering> = match (&l, &r) {
        (Value::Int(a), Value::Int(b)) => Some(a.cmp(b)),
        (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
        (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b),
        (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)),
        (Value::Str(a), Value::Str(b)) => Some(a.cmp(b)),
        (Value::Duration(a), Value::Duration(b)) => Some(a.cmp(b)),
        _ => {
            return Err(format!(
                "cannot compare '{}' with '{}'",
                l.type_name(),
                r.type_name()
            ));
        }
    };

    // With NaN, all ordered comparisons are false (IEEE 754).
    let Some(ord) = ordering else {
        return Ok(Value::Bool(false));
    };

    Ok(Value::Bool(match op {
        Lt => ord == Ordering::Less,
        Le => ord != Ordering::Greater,
        Gt => ord == Ordering::Greater,
        Ge => ord != Ordering::Less,
        _ => unreachable!(),
    }))
}

/// The values `const [a, b, …] = v` binds (`n` names; spec §8.4, §30).
///
/// - a tuple (`return a, b`): its values, in order;
/// - a list written in the declaration itself (`const [a, b] = [1, 2]`): its items;
/// - an `error`: `nil`, then the error (`const [v, err] = f()` of a function
///   that failed);
/// - any other value — a list included — is one result: the value, then `nil`.
///   A function that returns a list returns one value, so
///   `const [rows, err] = db.query(…)` gives the whole list and `nil`.
///
/// Missing values are `nil`.
#[doc(hidden)]
pub fn destructure(v: &Value, literal: bool, n: usize) -> Vec<Value> {
    let mut items: Vec<Value> = match v {
        Value::Tuple(t) => t.to_vec(),
        Value::List(l) if literal => l.borrow().clone(),
        Value::Error(_) => vec![Value::Nil, v.clone()],
        other => vec![other.clone()],
    };
    items.resize(n.max(items.len()), Value::Nil);
    items
}

/// What a function returns when `?` meets `err` in it: the tuple `(nil, …, err)`
/// shaped like its declared return type (`(T1, T2, error)` gives three values),
/// or the error alone when the declared type is not a tuple (`fn main(): error`).
pub(crate) fn propagated_return(ret: Option<&TypeExpr>, err: Value) -> Value {
    match ret {
        Some(TypeExpr::Tuple(ts)) if ts.len() >= 2 => {
            let mut items = vec![Value::Nil; ts.len() - 1];
            items.push(err);
            Value::tuple(items)
        }
        Some(_) => err,
        None => Value::tuple(vec![Value::Nil, err]),
    }
}

/// Does `m.name(...)` call the function stored under the key `name`? Only when
/// that key holds a function: a map used as a namespace (`api.get(id)`). Any
/// other value leaves the built-in method in charge, so data cannot hide it
/// (`json.parse("{\"has\": 1}").has("x")` is still the method).
pub fn map_key_is_method(m: &RefCell<HashMap<Str, Value>>, name: &str) -> bool {
    matches!(
        m.borrow().get(name),
        Some(Value::Fn(_) | Value::NativeFn(_) | Value::BoundMethod(_) | Value::StructBoundMethod(_))
    )
}

/// `==` semantics (structural for lists and maps, identity for the rest).
/// Structs compare by identity here; [`Interpreter::equal`] also asks their
/// `equals(other)` method.
#[inline]
pub fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(_), Value::Array(_) | Value::List(_)) | (Value::List(_), Value::Array(_)) => array_equal(a, b),
        (Value::List(_), Value::List(_)) | (Value::Map(_), Value::Map(_)) | (Value::Tuple(_), Value::Tuple(_)) => {
            deep_equal(a, b, 0, &mut None, &mut |_, _| Ok(None)).unwrap_or(false)
        }
        _ => scalar_equal(a, b),
    }
}

/// Native code reads lists as `Vec<Value>`: a sized list given to it is passed
/// as an ordinary list of its values (a copy). A scan of the arguments, and
/// nothing else, when there is none.
#[inline]
fn lists_for_natives(mut args: Vec<Value>) -> Vec<Value> {
    if args.iter().any(|v| matches!(v, Value::Array(_))) {
        for v in args.iter_mut() {
            if let Value::Array(a) = v {
                let items = a.borrow().to_values();
                *v = Value::List(Rc::new(RefCell::new(items)));
            }
        }
    }
    args
}

/// The elements of a list or of a sized list, as values.
pub(crate) fn list_items(v: &Value) -> Vec<Value> {
    match v {
        Value::List(l) => l.borrow().clone(),
        Value::Array(a) => a.borrow().to_values(),
        _ => Vec::new(),
    }
}

/// `==` between a sized list and a list (or another sized list): the same
/// numbers in the same order. A sized list holds only numbers, so a nested
/// container on the other side is simply unequal.
fn array_equal(a: &Value, b: &Value) -> bool {
    if let (Value::Array(x), Value::Array(y)) = (a, b) {
        if Rc::ptr_eq(x, y) {
            return true;
        }
        let (x, y) = (x.borrow(), y.borrow());
        return x.len() == y.len() && (0..x.len()).all(|i| scalar_equal(&x.get(i), &y.get(i)));
    }
    let (xs, ys) = (list_items(a), list_items(b));
    xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(p, q)| scalar_equal(p, q))
}

/// Is `o` a readable stream (`for x in o` reads it a piece at a time)? A
/// WebSocket is one too: its messages until it closes, and so is a gRPC stream.
pub fn is_stream(o: &NativeObjectRef) -> bool {
    o.with_name(|n| matches!(n, "ReadStream" | "HttpStream" | "Stream" | "WebSocket" | "GrpcStream" | "AiStream" | "McpNotifications"))
}

/// The message of a value a sized list cannot hold.
pub(crate) fn array_mismatch(a: &super::array::TypedArray, why: &str) -> String {
    format!("type mismatch: a list<{}> holds {}, got {}", a.kind_name(), a.kind_name(), why)
}

/// Pairs of containers already being compared, once the comparison is deep
/// (a cyclic value): meeting a pair again assumes it equal, as Python does.
type SeenPairs = Option<rustc_hash::FxHashSet<(usize, usize)>>;

/// Below this depth no pair is recorded: shallow values pay nothing for the
/// cycle check.
const EQ_TRACK_DEPTH: u32 = 64;

/// Structural equality of lists and maps (any depth, cycles included);
/// `structs` decides a pair of distinct structs (`None`: they differ).
fn deep_equal<F>(a: &Value, b: &Value, depth: u32, seen: &mut SeenPairs, structs: &mut F) -> Result<bool, String>
where
    F: FnMut(&Rc<RefCell<StructInstance>>, &Value) -> Result<Option<bool>, String>,
{
    // a tuple cannot contain itself (it is built once, immutable): its values in order
    if let (Value::Tuple(x), Value::Tuple(y)) = (a, b) {
        if Rc::ptr_eq(x, y) {
            return Ok(true);
        }
        if x.len() != y.len() {
            return Ok(false);
        }
        for (p, q) in x.iter().zip(y.iter()) {
            if !deep_equal(p, q, depth + 1, seen, structs)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }
    if matches!(a, Value::Array(_)) || matches!(b, Value::Array(_)) {
        return Ok(matches!(a, Value::Array(_) | Value::List(_)) && matches!(b, Value::Array(_) | Value::List(_)) && array_equal(a, b));
    }
    let pair = match (a, b) {
        (Value::List(x), Value::List(y)) if !Rc::ptr_eq(x, y) => (Rc::as_ptr(x) as usize, Rc::as_ptr(y) as usize),
        (Value::Map(x), Value::Map(y)) if !Rc::ptr_eq(x, y) => (Rc::as_ptr(x) as usize, Rc::as_ptr(y) as usize),
        (Value::Struct(x), _) => {
            if let Value::Struct(y) = b {
                if Rc::ptr_eq(x, y) {
                    return Ok(true);
                }
            }
            return Ok(structs(x, b)?.unwrap_or(false));
        }
        _ => return Ok(scalar_equal(a, b)),
    };
    if depth >= EQ_TRACK_DEPTH && !seen.get_or_insert_with(Default::default).insert(pair) {
        return Ok(true);
    }
    if !sched::stack_ok() {
        return Err("== of values nested too deeply for the stack".into());
    }
    match (a, b) {
        (Value::List(x), Value::List(y)) => {
            if x.borrow().len() != y.borrow().len() {
                return Ok(false);
            }
            // scalars compared in place; a nested list, map or struct is copied
            // out first and compared without holding a borrow (`equals` may
            // change the lists)
            let mut i = 0;
            loop {
                let (p, q) = {
                    let (xb, yb) = (x.borrow(), y.borrow());
                    if xb.len() != yb.len() {
                        return Ok(false);
                    }
                    while i < xb.len() && !is_container(&xb[i]) && !is_container(&yb[i]) {
                        if !scalar_equal(&xb[i], &yb[i]) {
                            return Ok(false);
                        }
                        i += 1;
                    }
                    if i == xb.len() {
                        return Ok(true);
                    }
                    (xb[i].clone(), yb[i].clone())
                };
                if !deep_equal(&p, &q, depth + 1, seen, structs)? {
                    return Ok(false);
                }
                i += 1;
            }
        }
        (Value::Map(x), Value::Map(y)) => {
            let pairs: Vec<(Value, Value)> = {
                let (xb, yb) = (x.borrow(), y.borrow());
                if xb.len() != yb.len() {
                    return Ok(false);
                }
                let mut pairs = Vec::with_capacity(xb.len());
                for (k, v) in xb.iter() {
                    match yb.get(k) {
                        Some(w) => pairs.push((v.clone(), w.clone())),
                        None => return Ok(false),
                    }
                }
                pairs
            };
            for (p, q) in pairs.iter() {
                if !deep_equal(p, q, depth + 1, seen, structs)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        _ => unreachable!(),
    }
}

#[inline]
fn is_container(v: &Value) -> bool {
    matches!(v, Value::List(_) | Value::Map(_) | Value::Struct(_) | Value::Tuple(_))
}

/// `==` of everything but the contents of lists and maps.
#[inline]
fn scalar_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Nil, Value::Nil) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Int(x), Value::Float(y)) => (*x as f64) == *y,
        (Value::Float(x), Value::Int(y)) => *x == (*y as f64),
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Duration(x), Value::Duration(y)) => x == y,
        (Value::Range(a1, b1), Value::Range(a2, b2)) => a1 == a2 && b1 == b2,
        (Value::List(x), Value::List(y)) => Rc::ptr_eq(x, y),
        (Value::Buffer(x), Value::Buffer(y)) => Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow(),
        (Value::Map(x), Value::Map(y)) => Rc::ptr_eq(x, y),
        (Value::Struct(x), Value::Struct(y)) => Rc::ptr_eq(x, y),
        (Value::Error(x), Value::Error(y)) => Rc::ptr_eq(x, y),
        (Value::Chan(x), Value::Chan(y)) => Rc::ptr_eq(x, y),
        (Value::Fn(x), Value::Fn(y)) => Rc::ptr_eq(x, y),
        (Value::NativeFn(x), Value::NativeFn(y)) => Rc::ptr_eq(x, y),
        (Value::Module(x), Value::Module(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

/// The block scope of a loop body, reused across iterations: allocating two
/// environments per iteration was most of the cost of a simple loop.
#[derive(Default)]
struct LoopScope {
    block: Option<Rc<RefCell<Environment>>>,
}

impl Drop for LoopScope {
    fn drop(&mut self) {
        if let Some(b) = &self.block {
            Environment::break_cycles(b, 1);
        }
    }
}

/// Ends a call's scope on every way out of the call (`Environment::release`), an unwind
/// included: the tasks of an ended worker are dropped by unwinding their stacks, and a
/// scope a closure of its own holds would otherwise stay (FDE M3, `docs/architecture/fde-m3.md`
/// §3.5 A.5). Blocks, loops and the VM end theirs the same way (`ScopeEnd`, `LoopScope`, `Scopes`).
struct CallEnd(std::mem::ManuallyDrop<Rc<RefCell<Environment>>>);

impl CallEnd {
    #[inline]
    fn new(env: Rc<RefCell<Environment>>) -> Self {
        CallEnd(std::mem::ManuallyDrop::new(env))
    }
}

impl Drop for CallEnd {
    #[inline]
    fn drop(&mut self) {
        // SAFETY: taken once, here, and never used again
        let env = unsafe { std::mem::ManuallyDrop::take(&mut self.0) };
        Environment::release(env);
    }
}

/// Ends a block scope on every way out of the block (see
/// [`Environment::break_cycles`]).
struct ScopeEnd<'a>(&'a Rc<RefCell<Environment>>);

impl Drop for ScopeEnd<'_> {
    fn drop(&mut self) {
        if Rc::strong_count(self.0) > 1 {
            Environment::break_cycles(self.0, 1);
        }
    }
}

impl LoopScope {
    /// Did something keep the previous iteration's scopes (a closure or a
    /// task that captured the loop variable or a local of the body)? Then the
    /// next iteration needs fresh ones. `iter_env` (the loop variables) is held
    /// by the loop itself and, as their parent, by the reused body block — so
    /// it is free when its count is exactly that.
    fn captured(&self, iter_env: &Rc<RefCell<Environment>>) -> bool {
        // a closure the body stored in its own scope only holds that scope
        if let Some(b) = &self.block {
            if Rc::strong_count(b) > 1 {
                Environment::break_cycles(b, 1);
            }
        }
        let expected = match &self.block {
            Some(b) if Rc::strong_count(b) > 1 => return true,
            Some(_) => 2,
            None => 1,
        };
        Rc::strong_count(iter_env) > expected
    }

    /// Prepares `slot` (a child of `parent`) for a new iteration: emptied if
    /// nothing else holds it, else replaced (a closure or task captured the
    /// previous iteration's bindings). Returns true when it was replaced.
    fn recycle(slot: &mut Rc<RefCell<Environment>>, parent: &Rc<RefCell<Environment>>) -> bool {
        if Rc::strong_count(slot) == 1 || Environment::break_cycles(slot, 1) {
            slot.borrow_mut().reset();
            false
        } else {
            *slot = Environment::with_parent(Rc::clone(parent));
            true
        }
    }

    /// Runs one iteration of `body` in `env`; a block body gets the reused scope.
    fn run(&mut self, it: &Interpreter, body: &Stmt, env: &Rc<RefCell<Environment>>) -> Result<Flow, String> {
        let Stmt::Block(stmts) = body else {
            return it.exec(body, Rc::clone(env));
        };
        // a body that declares nothing runs in the loop's own scope
        if !declares(stmts) {
            return it.exec_block(stmts, Rc::clone(env));
        }
        let block = match &mut self.block {
            Some(b) => {
                LoopScope::recycle(b, env);
                Rc::clone(b)
            }
            None => {
                let b = Environment::with_parent(Rc::clone(env));
                self.block = Some(Rc::clone(&b));
                b
            }
        };
        for st in stmts {
            match it.exec(st, Rc::clone(&block))? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }
}

/// Does a block bind a name in its own scope (so it needs one)? Nested blocks,
/// loops and `match` arms have theirs.
fn declares(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| {
        matches!(
            s,
            Stmt::Let { .. }
                | Stmt::LetList { .. }
                | Stmt::FnDecl { .. }
                | Stmt::Struct(_)
                | Stmt::Interface(_)
                | Stmt::Import { .. }
                | Stmt::Export(_)
        )
    })
}

/// Adds a name to a module's exports; a name exported twice is an error.
fn add_export(exports: &Rc<ModuleValue>, name: &str, v: Value) -> Result<(), String> {
    let mut out = exports.exports.borrow_mut();
    if out.contains_key(name) {
        return Err(format!("duplicate export '{}'", name));
    }
    out.insert(name.to_string(), v);
    Ok(())
}
