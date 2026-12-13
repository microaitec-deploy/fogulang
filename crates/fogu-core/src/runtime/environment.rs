use std::cell::RefCell;
use rustc_hash::{FxHashMap, FxHashSet};
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, Ordering};

use super::symbol::{self, Sym};
use super::value::Value;

/// Incremented whenever a binding of a *stable* environment (globals/modules)
/// is redefined. The JIT uses it to invalidate code that assumed the old
/// value.
static REDEFINE_EPOCH: AtomicU64 = AtomicU64::new(0);

pub fn redefine_epoch() -> u64 {
    REDEFINE_EPOCH.load(Ordering::Relaxed)
}

thread_local! {
    /// Call scopes waiting to be reused ([`Environment::call_scope`]).
    static POOL: RefCell<Vec<Rc<RefCell<Environment>>>> = const { RefCell::new(Vec::new()) };
}

/// How many call scopes are kept for reuse (a deeper recursion allocates).
const POOL_MAX: usize = 64;

/// A scope with more names than this moves from the vector to the map.
const SMALL_MAX: usize = 16;

pub struct Environment {
    /// Block and call scopes hold a handful of names: a vector searched
    /// linearly beats hashing, costs one allocation (none when the scope is
    /// reused by a loop) and keeps the values in one cache line.
    small: Vec<(Sym, Value, bool)>,
    /// Stable environments (globals, modules) and the rare big scope: keyed by
    /// interned names (`Sym`), so a lookup hashes an integer, never a string.
    values: FxHashMap<Sym, (Value, bool)>,
    /// Which of the two holds the bindings.
    is_small: bool,
    parent: Option<Rc<RefCell<Environment>>>,
    /// Top-level environment (globals or module): lives for the whole program.
    stable: bool,
    /// Global native functions: the program may redeclare them.
    builtins: FxHashSet<Sym>,
    /// Name of the module (file) this top-level environment belongs to.
    module: Option<Rc<str>>,
    /// The scope of a function call (where containers kept by the function are noted).
    call: bool,
    /// Containers the escape analysis proved local (`Stmt::Let::scoped`) were
    /// noted for this scope, to empty when it ends. They are kept beside the
    /// scopes ([`NOTED`]), so that a scope is no bigger than it was and one
    /// without them only tests this flag.
    noted: bool,
}

thread_local! {
    /// The containers noted for each scope that has some (`Environment::noted`),
    /// by the address of the scope — which is taken out of here before the
    /// scope is reused or freed. Weak: noting a container keeps nothing alive.
    static NOTED: RefCell<FxHashMap<usize, Vec<Scoped>>> = RefCell::new(FxHashMap::default());
}

/// A container to empty at the end of a scope (memory-scopes, phase 2).
enum Scoped {
    List(Weak<RefCell<Vec<Value>>>),
    Map(Weak<RefCell<ahash::AHashMap<super::fstr::Str, Value>>>),
    Struct(Weak<RefCell<super::value::StructInstance>>),
}

impl Scoped {
    fn alive(&self) -> bool {
        match self {
            Scoped::List(w) => w.strong_count() > 0,
            Scoped::Map(w) => w.strong_count() > 0,
            Scoped::Struct(w) => w.strong_count() > 0,
        }
    }

    /// Empties the container, if anything still holds it: what it held is
    /// dropped here, so a cycle that ran through it is broken. The contents are
    /// taken out first and dropped with the container not borrowed.
    fn empty(self) {
        match self {
            Scoped::List(w) => {
                if let Some(rc) = w.upgrade() {
                    let taken = rc.try_borrow_mut().map(|mut v| std::mem::take(&mut *v));
                    drop(taken);
                }
            }
            Scoped::Map(w) => {
                if let Some(rc) = w.upgrade() {
                    let taken = rc.try_borrow_mut().map(|mut m| std::mem::take(&mut *m));
                    drop(taken);
                }
            }
            Scoped::Struct(w) => {
                if let Some(rc) = w.upgrade() {
                    let taken: Vec<Value> = match rc.try_borrow_mut() {
                        Ok(mut s) => s.values.iter_mut().map(|v| std::mem::replace(v, Value::Nil)).collect(),
                        Err(_) => Vec::new(),
                    };
                    drop(taken);
                }
            }
        }
    }
}

/// Empties the containers noted in a scope that ended.
#[cold]
#[inline(never)]
fn empty_scoped(list: Vec<Scoped>) {
    for s in list {
        s.empty();
    }
}

impl Drop for Environment {
    #[inline]
    fn drop(&mut self) {
        if self.noted {
            empty_scoped(self.take_noted());
        }
    }
}

/// Result of [`Environment::lookup`].
pub struct Binding {
    pub value: Value,
    pub mutable: bool,
    /// The binding lives in a stable environment (global/module).
    pub stable: bool,
}

impl Environment {
    /// Top-level environment (globals or a module).
    pub fn new() -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            small: Vec::new(),
            values: FxHashMap::default(),
            is_small: false,
            parent: None,
            stable: true,
            builtins: FxHashSet::default(),
            module: None,
            call: false,
            noted: false,
        }))
    }

    /// Module environment: child of the globals, but also stable.
    pub fn new_module(parent: Rc<RefCell<Environment>>) -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            small: Vec::new(),
            values: FxHashMap::default(),
            is_small: false,
            parent: Some(parent),
            stable: true,
            builtins: FxHashSet::default(),
            module: None,
            call: false,
            noted: false,
        }))
    }

    pub fn with_parent(parent: Rc<RefCell<Environment>>) -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            small: Vec::new(),
            values: FxHashMap::default(),
            is_small: true,
            parent: Some(parent),
            stable: false,
            builtins: FxHashSet::default(),
            module: None,
            call: false,
            noted: false,
        }))
    }

    /// Whether this is the scope of a function call (not of a block inside one).
    pub fn is_call(&self) -> bool {
        self.call
    }

    /// The scope of a function call: a recycled one when there is one (see
    /// [`release`](Self::release)), else a new one.
    pub fn call_scope(parent: Rc<RefCell<Environment>>) -> Rc<RefCell<Self>> {
        match POOL.with(|p| p.borrow_mut().pop()) {
            Some(env) => {
                env.borrow_mut().parent = Some(parent);
                env
            }
            None => {
                let env = Self::with_parent(parent);
                env.borrow_mut().call = true;
                env
            }
        }
    }

    /// Notes a container the escape analysis proved local, to empty it when
    /// its scope ends — this one, or (`kept`: an outer scope of the function
    /// holds it) the scope of the function call. Nothing is noted at the top
    /// level of a module, which never ends.
    #[cold]
    #[inline(never)]
    pub fn note_scoped(env: &Rc<RefCell<Self>>, value: &Value, kept: bool) {
        let item = match value {
            Value::List(l) => Scoped::List(Rc::downgrade(l)),
            Value::Map(m) => Scoped::Map(Rc::downgrade(m)),
            Value::Struct(s) => Scoped::Struct(Rc::downgrade(s)),
            _ => return,
        };
        let mut target = Rc::clone(env);
        if kept {
            loop {
                let parent = {
                    let e = target.borrow();
                    if e.call || e.stable {
                        break;
                    }
                    e.parent.clone()
                };
                match parent {
                    Some(p) => target = p,
                    None => break,
                }
            }
        }
        let mut e = target.borrow_mut();
        if e.stable {
            return;
        }
        // a function that runs for long (a loop that makes and lets go of rows):
        // what is gone already is forgotten, so the list follows what is alive
        e.noted = true;
        let key = &*e as *const Self as usize;
        NOTED.with(|n| {
            let mut n = n.borrow_mut();
            let list = n.entry(key).or_default();
            let len = list.len();
            if len >= 64 && len.is_power_of_two() {
                list.retain(Scoped::alive);
            }
            list.push(item);
        });
    }

    /// The containers noted for this scope, which has none from now on.
    #[cold]
    #[inline(never)]
    fn take_noted(&mut self) -> Vec<Scoped> {
        self.noted = false;
        let key = self as *const Self as usize;
        // (a thread that is ending has no table any more: nothing to empty)
        NOTED.try_with(|n| n.borrow_mut().remove(&key)).ok().flatten().unwrap_or_default()
    }

    /// Gives the scope of a finished call back for the next call. Only when
    /// nothing else holds it (a closure or a task that captured it keeps it)
    /// and it stayed small: its bindings are dropped, its storage is kept, so
    /// the next call allocates nothing.
    pub fn release(env: Rc<RefCell<Self>>) {
        // the function ended: the containers it kept to itself are emptied
        if env.try_borrow().is_ok_and(|e| e.noted) {
            let noted = match env.try_borrow_mut() {
                Ok(mut e) => e.take_noted(),
                Err(_) => Vec::new(),
            };
            empty_scoped(noted);
        }
        if Rc::strong_count(&env) != 1 && !Self::break_cycles(&env, 1) {
            return;
        }
        if Rc::strong_count(&env) != 1 || Rc::weak_count(&env) != 0 {
            return;
        }
        {
            let Ok(mut e) = env.try_borrow_mut() else { return };
            if !e.is_small || e.stable || e.module.is_some() || !e.builtins.is_empty() {
                return;
            }
            // dropping the bindings may run arbitrary drops (closing a file…):
            // the parent first, so the scope is already detached from the chain
            e.parent = None;
            e.small.clear();
        }
        POOL.with(|p| {
            let mut p = p.borrow_mut();
            if p.len() < POOL_MAX {
                p.push(env);
            }
        });
    }

    /// The end of a scope that something besides its `holders` still holds.
    /// A function value keeps the scope it was created in (`FnValue::closure`);
    /// when that function is stored in the scope itself (`const g = (x) => …`,
    /// a nested `fn`, a struct or map of the scope holding a closure), scope and
    /// function hold each other and reference counting never frees them — a
    /// handler with a local helper leaked its whole scope on every call.
    ///
    /// If every reference to the scope other than its `holders` comes from such
    /// a function, held only by the scope (directly or through lists, maps and
    /// structs held only by it), nothing outside can reach the scope or those
    /// functions: they are garbage. The bindings are then dropped, which breaks
    /// the cycle, and true is returned. Otherwise (the function escaped, a task
    /// or a child scope still uses the scope…) nothing changes.
    #[inline(never)]
    pub fn break_cycles(env: &Rc<RefCell<Self>>, holders: usize) -> bool {
        Self::break_cycles_of(env, holders, false)
    }

    /// [`break_cycles`](Self::break_cycles) for the module scope of a `fogu:vm`
    /// context that ended (P07): a function defined there holds the scope, the scope
    /// holds it, and every context leaked them. The same count decides — a function
    /// or a task that escaped the context keeps everything as it is.
    /// The JIT keeps the functions it compiled alive: it is told first to let go of
    /// those defined in this scope (`jit::forget_scope`), else they would not be the
    /// scope's alone, and an ended worker or context whose code was compiled kept it all.
    #[inline(never)]
    pub fn release_context(env: &Rc<RefCell<Self>>, holders: usize) -> bool {
        crate::runtime::jit::forget_scope(env);
        Self::break_cycles_of(env, holders, true)
    }

    /// A scope of a program that ended for good — a worker's thread, once its tasks are
    /// discarded and its interpreter dropped: emptied without counting who holds what.
    /// Nothing can reach it any more (a value leaves a worker only as a copy), and what
    /// keeps it alive is its own functions. Used for the scopes of imported files, which
    /// [`release_context`](Self::release_context) does not see, and for a global scope it
    /// would not release because functions of those files are still bound in it.
    #[inline(never)]
    pub fn end_scope(env: &Rc<RefCell<Self>>) {
        crate::runtime::jit::forget_scope(env);
        // taken out first: the drops run without the scope borrowed
        let taken = {
            let Ok(mut e) = env.try_borrow_mut() else { return };
            (std::mem::take(&mut e.small), std::mem::take(&mut e.values))
        };
        drop(taken);
    }

    fn break_cycles_of(env: &Rc<RefCell<Self>>, holders: usize, context: bool) -> bool {
        let count = Rc::strong_count(env);
        if count <= holders || Rc::weak_count(env) != 0 {
            return false;
        }
        let me = Rc::as_ptr(env);
        let inside = {
            let Ok(e) = env.try_borrow() else { return false };
            if !context && (e.stable || e.module.is_some()) {
                return false;
            }
            // a bounded look into containers: a big structure is not worth walking
            // here, and does not hide the functions bound next to it
            let mut budget = 256usize;
            let mut n = 0usize;
            let found = if e.is_small {
                e.small.iter().try_for_each(|(_, v, _)| refs_to(v, me, &mut budget).map(|k| n += k))
            } else {
                e.values.values().try_for_each(|(v, _)| refs_to(v, me, &mut budget).map(|k| n += k))
            };
            if found.is_none() {
                return false;
            }
            n
        };
        if inside == 0 || count != holders + inside {
            return false;
        }
        // taken out first: the drops run without the scope borrowed
        let (small, values) = {
            let Ok(mut e) = env.try_borrow_mut() else { return false };
            (std::mem::take(&mut e.small), std::mem::take(&mut e.values))
        };
        drop(small);
        drop(values);
        true
    }

    pub fn set_module(&mut self, name: &str) {
        self.module = Some(Rc::from(name));
    }

    /// Module where the code of this environment runs (the one of the nearest
    /// top-level environment). It does not depend on global state, so it is
    /// exact even with interleaved `fg` tasks.
    /// The scope this one is inside of.
    pub fn parent(&self) -> Option<Rc<RefCell<Environment>>> {
        self.parent.clone()
    }

    pub fn module_name(&self) -> Option<Rc<str>> {
        match (&self.module, &self.parent) {
            (Some(m), _) => Some(Rc::clone(m)),
            (None, Some(p)) => p.borrow().module_name(),
            (None, None) => None,
        }
    }

    // ---------- the two storages ----------

    #[inline]
    fn find(&self, s: Sym) -> Option<(&Value, bool)> {
        if self.is_small {
            self.small.iter().find(|(k, _, _)| *k == s).map(|(_, v, m)| (v, *m))
        } else {
            self.values.get(&s).map(|(v, m)| (v, *m))
        }
    }

    #[inline]
    fn find_mut(&mut self, s: Sym) -> Option<(&mut Value, bool)> {
        if self.is_small {
            self.small.iter_mut().find(|(k, _, _)| *k == s).map(|(_, v, m)| (v, *m))
        } else {
            self.values.get_mut(&s).map(|(v, m)| (v, *m))
        }
    }

    #[inline]
    fn contains(&self, s: Sym) -> bool {
        if self.is_small {
            self.small.iter().any(|(k, _, _)| *k == s)
        } else {
            self.values.contains_key(&s)
        }
    }

    /// Adds a binding that is not there yet.
    fn insert_new(&mut self, s: Sym, value: Value, mutable: bool) {
        if self.is_small {
            if self.small.len() < SMALL_MAX {
                self.small.push((s, value, mutable));
                return;
            }
            // a big scope: move to the map
            self.is_small = false;
            for (k, v, m) in self.small.drain(..) {
                self.values.insert(k, (v, m));
            }
        }
        self.values.insert(s, (value, mutable));
    }

    /// Names defined in this environment (excluding the parents').
    pub fn names(&self) -> Vec<String> {
        if self.is_small {
            self.small.iter().map(|(s, _, _)| symbol::name(*s).to_string()).collect()
        } else {
            self.values.keys().map(|s| symbol::name(*s).to_string()).collect()
        }
    }

    /// Names visible from this environment (its own and the parents').
    pub fn all_names(&self) -> Vec<String> {
        let mut out = self.names();
        if let Some(p) = &self.parent {
            out.extend(p.borrow().all_names());
        }
        out
    }

    /// The nearest binding of `name`: its value, whether it is mutable, and
    /// whether it belongs to a module's top level (or the globals) rather than
    /// to a function's or a block's scope.
    pub fn lookup_scoped(&self, name: &str) -> Option<(Value, bool, bool)> {
        let s = symbol::existing(name)?;
        self.lookup_scoped_sym(s)
    }

    fn lookup_scoped_sym(&self, s: Sym) -> Option<(Value, bool, bool)> {
        if let Some((v, m)) = self.find(s) {
            return Some((v.clone(), m, self.module.is_some() || self.parent.is_none()));
        }
        self.parent.as_ref()?.borrow().lookup_scoped_sym(s)
    }

    /// Own binding (value, mutable) of this environment.
    pub fn get_own(&self, name: &str) -> Option<(Value, bool)> {
        let (v, m) = self.find(symbol::existing(name)?)?;
        Some((v.clone(), m))
    }

    /// A mutable binding the program may still declare (`fogu:vm` sandbox keys).
    pub fn define_shadowable(&mut self, name: impl AsRef<str>, value: Value) {
        let s = symbol::intern(name.as_ref());
        self.builtins.insert(s);
        self.define_sym(s, value, true);
    }

    /// Defines a global native function (may be redeclared by the program).
    pub fn define_builtin(&mut self, name: impl AsRef<str>, value: Value) {
        let s = symbol::intern(name.as_ref());
        self.builtins.insert(s);
        self.define_sym(s, value, false);
    }

    /// Program declaration (`let`, `const`, `fn`, `struct`): it is an error if
    /// the name already exists in this same scope (spec §13.1).
    pub fn declare(&mut self, name: impl AsRef<str>, value: Value, mutable: bool) -> Result<(), String> {
        self.declare_sym(symbol::intern(name.as_ref()), value, mutable)
    }

    pub fn declare_sym(&mut self, s: Sym, value: Value, mutable: bool) -> Result<(), String> {
        if self.contains(s) && !self.builtins.remove(&s) {
            return Err(format!("'{}' is already declared in this scope", symbol::name(s)));
        }
        self.define_sym(s, value, mutable);
        Ok(())
    }

    /// Defines or replaces a binding (parameters, loop variables, imports).
    pub fn define(&mut self, name: impl AsRef<str>, value: Value, mutable: bool) {
        self.define_sym(symbol::intern(name.as_ref()), value, mutable);
    }

    pub fn define_sym(&mut self, s: Sym, value: Value, mutable: bool) {
        if let Some((slot, _)) = self.find_mut(s) {
            *slot = value;
            if self.stable {
                REDEFINE_EPOCH.fetch_add(1, Ordering::Relaxed);
            }
            // the mutability follows the new definition
            if self.is_small {
                if let Some(e) = self.small.iter_mut().find(|(k, _, _)| *k == s) {
                    e.2 = mutable;
                }
            } else if let Some(e) = self.values.get_mut(&s) {
                e.1 = mutable;
            }
            return;
        }
        self.insert_new(s, value, mutable);
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        self.get_sym(symbol::existing(name)?)
    }

    pub fn get_sym(&self, s: Sym) -> Option<Value> {
        if let Some((v, _)) = self.find(s) {
            return Some(v.clone());
        }
        match &self.parent {
            Some(parent) => parent.borrow().get_sym(s),
            None => None,
        }
    }

    /// Looks up the nearest binding, with the metadata the JIT needs.
    pub fn lookup(&self, name: &str) -> Option<Binding> {
        self.lookup_sym(symbol::existing(name)?)
    }

    fn lookup_sym(&self, s: Sym) -> Option<Binding> {
        if let Some((v, m)) = self.find(s) {
            return Some(Binding {
                value: v.clone(),
                mutable: m,
                stable: self.stable,
            });
        }
        match &self.parent {
            Some(parent) => parent.borrow().lookup_sym(s),
            None => None,
        }
    }

    /// Sets a binding of this environment (not a parent's), reusing its slot
    /// when it exists: a loop variable costs no allocation per iteration.
    pub fn set_own(&mut self, name: &str, value: Value) {
        self.set_own_sym(symbol::intern(name), value);
    }

    pub fn set_own_sym(&mut self, s: Sym, value: Value) {
        match self.find_mut(s) {
            Some((slot, _)) => *slot = value,
            None => self.insert_new(s, value, false),
        }
    }

    /// A loop scope nobody captured, ready for the next iteration: its
    /// bindings are dropped but the table keeps its memory.
    pub fn reset(&mut self) {
        if self.noted {
            empty_scoped(self.take_noted());
        }
        self.small.clear();
        self.values.clear();
        if !self.stable {
            self.is_small = true;
        }
    }

    /// Runs `f` on the slot of the nearest binding of `name` (which must be
    /// mutable, as for [`assign`](Self::assign)). Lets `s = s + x` append to
    /// the string in place.
    pub fn update<R>(&mut self, name: &str, f: impl FnOnce(&mut Value) -> R) -> Result<R, String> {
        match symbol::existing(name) {
            Some(s) => self.update_sym(s, f),
            None => Err(format!("variable '{}' is not defined", name)),
        }
    }

    pub fn update_sym<R>(&mut self, s: Sym, f: impl FnOnce(&mut Value) -> R) -> Result<R, String> {
        if let Some((existing, mutable)) = self.find_mut(s) {
            if !mutable {
                return Err(format!(
                    "cannot assign to '{}' because it is a const binding",
                    symbol::name(s)
                ));
            }
            return Ok(f(existing));
        }
        if let Some(parent) = &self.parent {
            return parent.borrow_mut().update_sym(s, f);
        }
        Err(format!("variable '{}' is not defined", symbol::name(s)))
    }

    pub fn assign(&mut self, name: &str, value: Value) -> Result<(), String> {
        match symbol::existing(name) {
            Some(s) => self.assign_sym(s, value),
            None => Err(format!("variable '{}' is not defined", name)),
        }
    }

    pub fn assign_sym(&mut self, s: Sym, value: Value) -> Result<(), String> {
        if let Some((existing, mutable)) = self.find_mut(s) {
            if !mutable {
                return Err(format!(
                    "cannot assign to '{}' because it is a const binding",
                    symbol::name(s)
                ));
            }
            *existing = value;
            return Ok(());
        }
        if let Some(parent) = &self.parent {
            return parent.borrow_mut().assign_sym(s, value);
        }
        Err(format!("variable '{}' is not defined", symbol::name(s)))
    }
}

/// How many references to the scope at `env` the value holds through function
/// values that nothing else holds (the value itself, or inside lists, maps and
/// structs that nothing else holds). The walk into containers stops after
/// `budget` values: what it did not reach is counted as nothing, and the caller
/// then finds a reference it cannot account for if one was there, and keeps the
/// scope. A function value costs no budget — a helper next to a big list of the
/// same scope is still seen (before 0.8.10 the big list alone ended the walk and
/// the whole scope leaked on every call). `None`: a container is borrowed, so
/// nothing can be told (see [`Environment::break_cycles`]).
fn refs_to(v: &Value, env: *const RefCell<Environment>, budget: &mut usize) -> Option<usize> {
    let mut n = 0;
    match v {
        Value::Fn(f) => {
            if Rc::strong_count(f) == 1 && Rc::weak_count(f) == 0 && f.closure.as_ref().is_some_and(|c| Rc::as_ptr(c) == env) {
                n = 1;
            }
        }
        Value::List(l) if Rc::strong_count(l) == 1 && Rc::weak_count(l) == 0 => {
            for x in l.try_borrow().ok()?.iter() {
                if !spend(budget) {
                    break;
                }
                n += refs_to(x, env, budget)?;
            }
        }
        Value::Map(m) if Rc::strong_count(m) == 1 && Rc::weak_count(m) == 0 => {
            for x in m.try_borrow().ok()?.values() {
                if !spend(budget) {
                    break;
                }
                n += refs_to(x, env, budget)?;
            }
        }
        Value::Struct(s) if Rc::strong_count(s) == 1 && Rc::weak_count(s) == 0 => {
            for x in s.try_borrow().ok()?.values.iter() {
                if !spend(budget) {
                    break;
                }
                n += refs_to(x, env, budget)?;
            }
        }
        _ => {}
    }
    Some(n)
}

/// One value of a container out of the walk's budget; false when none is left.
#[inline]
fn spend(budget: &mut usize) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_scopes_grow_into_maps() {
        let g = Environment::new();
        let e = Environment::with_parent(g);
        let mut env = e.borrow_mut();
        for i in 0..40 {
            env.define(format!("v{}", i), Value::Int(i), true);
        }
        assert!(!env.is_small);
        assert!(matches!(env.get("v0"), Some(Value::Int(0))));
        assert!(matches!(env.get("v39"), Some(Value::Int(39))));
        assert!(env.assign("v5", Value::Int(-5)).is_ok());
        assert!(matches!(env.get("v5"), Some(Value::Int(-5))));
        assert!(env.declare("v5", Value::Nil, true).is_err());
        env.reset();
        assert!(env.is_small);
        assert!(env.get("v0").is_none());
    }

    #[test]
    fn declare_and_assign_in_a_small_scope() {
        let g = Environment::new();
        g.borrow_mut().declare("x", Value::Int(1), true).unwrap();
        let e = Environment::with_parent(g);
        let mut env = e.borrow_mut();
        env.declare("y", Value::Int(2), false).unwrap();
        assert!(env.declare("y", Value::Int(3), false).is_err());
        assert!(env.assign("y", Value::Int(3)).is_err()); // const
        assert!(env.assign("x", Value::Int(10)).is_ok()); // the parent's
        assert!(matches!(env.get("x"), Some(Value::Int(10))));
        assert_eq!(env.names(), vec!["y".to_string()]);
    }
}
