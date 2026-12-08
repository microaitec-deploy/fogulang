//! Escape analysis: which containers a function makes never leave it.
//!
//! Phase 1 of `docs/architecture/memory-scopes.md`. It only *answers*; nothing
//! at run time reads the answer yet, and nothing runs it but `fogu check
//! --escape` and the tests, so a program pays nothing for it.
//!
//! A **candidate** is a local declared with a list literal, a map literal or
//! `new T(…)` of a struct of this file without a constructor. It is *scoped*
//! (Tier 1) unless something makes it **escape** (Tier 2, shared): returned,
//! stored into something that outlives its scope, captured by a function,
//! given to a task, a channel, a `defer`, or to code this analysis cannot see
//! (any Fogu function, any native not listed in [`NON_RETAINING`]).
//!
//! The analysis is flow-insensitive and conservative: values that may end up
//! inside one another (an element pushed into a list, two locals bound to the
//! same value) share one fate (a union-find class). What it cannot prove
//! stays shared, which is what every value is today.
//!
//! A value stored in a container of an outer scope, or assigned to a variable
//! of one (a row made in a loop body and pushed to a list of the function),
//! has not left the function: it is scoped, *kept* until that outer scope
//! ends ([`Local::kept_by`]).
//!
//! Reading from a container (`m.count`, `xs[0]`, `xs.first()`, a `for` over
//! it) gives one of the function's containers only when one was ever stored
//! in it — under that key, for a read with a key written in the source
//! (`parent.name` is not `parent.child`). Since statements are not followed in
//! the order they run, the file is analyzed again with what the previous pass
//! found, until a pass finds nothing new (a least fixed point: every read of
//! the last pass knew every store of that pass).

use super::ast::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};

/// What a candidate is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    List,
    Map,
    Struct,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::List => "list",
            Kind::Map => "map",
            Kind::Struct => "struct",
        }
    }
}

/// Why, and where, a local stopped being scoped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Escape {
    pub line: u32,
    pub why: String,
}

/// A local that holds a container made in its function.
#[derive(Debug, Clone)]
pub struct Local {
    pub name: String,
    pub line: u32,
    pub kind: Kind,
    /// `None`: scoped (Tier 1). `Some`: shared (Tier 2), and why.
    pub escape: Option<Escape>,
    /// A scoped local that outlives the scope it is declared in: the local of
    /// the outer scope that keeps it (it lives until that scope ends).
    pub kept_by: Option<String>,
    /// Phase 2: a scoped local that can be part of a cycle (something of the
    /// function was stored in it or in a value that holds it): the runtime
    /// empties it when its scope ends. The others need nothing.
    pub emptied: bool,
}

/// The candidates of one function (`<module>` is the top level of the file).
#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub line: u32,
    pub locals: Vec<Local>,
}

/// Global functions that read their arguments and keep none of them.
const GLOBALS: &[&str] = &["print", "len", "str", "typeof", "int", "float"];

/// Functions of `fogu:` modules that read their arguments and keep none of
/// them: `(module, function)`. An entry is a promise about the native code —
/// add one only with a test of the function in `tests/`.
pub const NON_RETAINING: &[(&str, &str)] = &[("fogu:json", "stringify")];

/// List methods (`native/collections.rs`). Those of [`CALLBACKS`] hand the
/// elements to a function; those of [`PLAIN`] give back a number, a text or a
/// bool.
const LIST_METHODS: &[&str] = &[
    "len", "push", "pop", "shift", "unshift", "insert", "remove", "clear", "first", "last", "contains", "index_of", "join", "reverse",
    "slice", "concat", "sort", "map", "filter", "each", "find", "any", "all", "reduce", "clone", "deepClone",
];
const CALLBACKS: &[&str] = &["sort", "map", "filter", "each", "find", "any", "all", "reduce"];
const MAP_METHODS: &[&str] = &["len", "keys", "values", "entries", "has", "get", "set", "remove", "clear", "clone", "deepClone", "merge"];
const PLAIN: &[&str] = &["len", "join", "contains", "index_of", "has", "clear"];
/// Give back an element, or a new container of the elements — never the
/// receiver itself (checked against `native/collections.rs`).
const READS: &[&str] = &[
    "pop", "shift", "first", "last", "slice", "concat", "map", "filter", "each", "find", "any", "all", "reduce", "get", "keys", "values", "entries",
    "clone", "deepClone",
];
/// Compare with `==`, which runs a struct's `equals` method.
const COMPARING: &[&str] = &["contains", "index_of"];

/// Analyzes a parsed file.
pub fn analyze(program: &[Stmt]) -> Vec<Function> {
    settled(program).report()
}

/// `Stmt::Let::scoped` of a container literal the analysis has not seen yet.
pub const UNDECIDED: u8 = 3;

/// When programs get their marks (phase 2).
#[derive(Clone, Copy, PartialEq)]
enum When {
    /// `FOGU_SCOPES=0`: never; the runtime is what it was without this
    Never,
    /// `FOGU_SCOPES=load`: when a file is loaded (what the tests use: every
    /// run is the same)
    Load,
    /// the default: once the program has run for long enough that the
    /// analysis is under 1% of it, so starting a program costs nothing
    Later,
}

fn when() -> When {
    static WHEN: std::sync::OnceLock<When> = std::sync::OnceLock::new();
    *WHEN.get_or_init(|| match std::env::var("FOGU_SCOPES").as_deref() {
        Ok("0") => When::Never,
        Ok("load") => When::Load,
        _ => When::Later,
    })
}

/// What the analysis costs for a byte of source, with a wide margin (measured:
/// ~40 ns), times 100: the nanoseconds a program must have run for each byte
/// of its files before they are analyzed.
const RUN_PER_BYTE: u128 = 4_000;

/// The files of this thread's program that wait for their marks.
#[derive(Default)]
struct Waiting {
    programs: Vec<Rc<Vec<Stmt>>>,
    bytes: u128,
    since: Option<std::time::Instant>,
    /// undecided declarations that ran
    seen: u32,
    /// the files were analyzed: one loaded from now on is analyzed at once
    done: bool,
}

thread_local! {
    static WAITING: RefCell<Waiting> = RefCell::new(Waiting::default());
}

/// A file was parsed (`bytes` of source): it is marked now or kept to be
/// marked later, as [`When`] says. The program is returned shared, so that
/// the marks reach the functions made from it.
pub fn loaded(program: Vec<Stmt>, bytes: usize) -> Rc<Vec<Stmt>> {
    let program = Rc::new(program);
    match when() {
        When::Never => {}
        When::Load => {
            mark(&program);
        }
        When::Later => {
            let now = WAITING.with(|w| {
                let mut w = w.borrow_mut();
                if w.done {
                    return true;
                }
                w.programs.push(Rc::clone(&program));
                w.bytes += bytes as u128;
                w.since.get_or_insert_with(std::time::Instant::now);
                false
            });
            if now {
                mark(&program);
            }
        }
    }
    program
}

/// An undecided declaration ran. Once the program has run for long enough,
/// its files are analyzed here and every declaration gets its mark; until
/// then, and for code that was never given to [`loaded`], the answer is 0
/// (nothing is emptied, which is always correct). Returns the mark of `cell`.
#[cold]
#[inline(never)]
pub fn undecided(cell: &Cell<u8>) -> u8 {
    decide(cell, false)
}

/// The mark of an undecided declaration, analyzing the waiting files now
/// (`now`: the bytecode compiler, which must know before it compiles the
/// function) or when the program has run for long enough.
pub fn decide(cell: &Cell<u8>, now: bool) -> u8 {
    let programs = WAITING.with(|w| {
        let mut w = w.borrow_mut();
        if !w.done {
            if w.programs.is_empty() {
                // nothing waits (FOGU_SCOPES=0 or load, or a thread whose
                // code was not registered): nothing will be decided later
                w.done = true;
            } else {
                w.seen = w.seen.wrapping_add(1);
                // the clock is read once in 256 declarations
                let early = w.seen & 255 != 0 || w.since.is_some_and(|t| t.elapsed().as_nanos() < w.bytes * RUN_PER_BYTE);
                if early && !now {
                    return None;
                }
                w.done = true;
            }
        }
        Some(std::mem::take(&mut w.programs))
    });
    let Some(programs) = programs else { return 0 };
    for p in &programs {
        mark(p);
    }
    if cell.get() == UNDECIDED {
        // not a declaration of a file that was analyzed
        cell.set(0);
    }
    cell.get()
}

/// The process ends without freeing the program (`runtime::last_run`): the
/// files still waiting are not freed either.
pub fn forget() {
    WAITING.with(|w| std::mem::forget(std::mem::take(&mut w.borrow_mut().programs)));
}

/// Phase 2: marks the declarations (`Stmt::Let::scoped`) whose container is
/// scoped **and** can be part of a cycle — something of the function was
/// stored in it, or in a value that holds it. Those are emptied when their
/// scope ends (1) or, when an outer scope of the function keeps them, when the
/// function ends (2). A container nothing was stored in is freed by reference
/// counting alone and is left unmarked: it costs nothing. Returns how many
/// declarations were marked.
pub fn mark(program: &[Stmt]) -> usize {
    let mut a = settled(program);
    let mut n = 0;
    for i in 0..a.cands.len() {
        let r = a.find(i as u32) as usize;
        let class = &a.classes[r];
        let c = &a.cands[i];
        let Some(mark) = c.mark else { continue };
        mark.set(0);
        if c.escape.is_some() || !(class.elems || class.computed || !class.fields.is_empty()) {
            continue;
        }
        mark.set(if class.shallow < c.depth { 2 } else { 1 });
        n += 1;
    }
    n
}

/// The analysis at its fixed point.
fn settled(program: &[Stmt]) -> An<'_> {
    let mut seed: Vec<Inner> = Vec::new();
    // each pass can only find more; a file this does not settle on (it
    // always does: the facts are finite) is answered with everything a read
    // could ever give
    for round in 0..32 {
        let mut a = pass(program, std::mem::take(&mut seed), round == 31);
        let found = a.inner_flags();
        if found == a.seed || round == 31 {
            return a;
        }
        seed = found;
    }
    pass(program, Vec::new(), true)
}

/// Where the containers of a function were stored inside a class: as an
/// element of a list, under a computed key, and under which written keys.
type Inner<'a> = (bool, bool, Vec<&'a str>);

/// Where a value is stored in a container.
#[derive(Clone, Copy)]
enum Place<'a> {
    /// an element of a list (`xs.push(v)`, `[v]`, `xs[0] = v`)
    Elem,
    /// a key that is computed (`m[k] = v`, `m.set(k, v)`): any key, or an element
    Computed,
    /// a key written in the source (`m.child = v`, `{ child: v }`, `m["child"] = v`)
    Key(&'a str),
}

fn pass<'a>(program: &'a [Stmt], seed: Vec<Inner<'a>>, pessimistic: bool) -> An<'a> {
    let mut names = Names::default();
    names_stmts(program, &mut names);
    let mut a = An { seed, pessimistic, declared: names.declared, ..An::default() };
    a.struct_decls(program);
    a.funcs.push(FnRec { name: "<module>".into(), line: 1 });
    a.scopes.push(0);
    a.stmts(program);
    a
}

struct Cand<'a> {
    name: String,
    line: u32,
    kind: Kind,
    /// the declaration's mark (`Stmt::Let::scoped`), for [`mark`]
    mark: Option<&'a std::cell::Cell<u8>>,
    func: usize,
    /// the scope it is declared in
    depth: u32,
    /// why it is shared, noted when its class became so
    escape: Option<Escape>,
}

/// A union-find node; the fields are those of the class when it is a root.
struct Class<'a> {
    parent: u32,
    /// whether a member escaped (the reason is on each candidate)
    escaped: bool,
    /// the outermost scope that holds a member (in a variable or in a
    /// container declared there), and the name that holds it: the members
    /// live until that scope ends
    shallow: u32,
    owner: &'a str,
    members: Vec<u32>,
    has_struct: bool,
    /// a container of the function was stored in one of its members: as an
    /// element of a list…
    elems: bool,
    /// …under a computed key (it may be any key, or an element)…
    computed: bool,
    /// …or under these written keys (`m.child = c`, `{ child: c }`)
    fields: Vec<&'a str>,
    /// its elements were handed to a callback (`xs.map(f)`)
    callback: bool,
    /// compared with `==` (a struct's `equals` method runs)
    compared: bool,
    /// a map that may hold a function under the name of a map method, which
    /// would then be called instead of the method
    hides: bool,
    /// arguments of a map method were taken as stored in it
    took_args: bool,
}

struct Var<'a> {
    name: &'a str,
    class: Option<u32>,
    /// the candidate this variable declares
    cand: Option<u32>,
    depth: u32,
    /// a nested function mentions the name
    captured: bool,
    /// `import x from "fogu:…"`
    module: Option<&'a str>,
    /// it may name a value this function did not make (a parameter, something
    /// read or returned, a choice between values): what is stored through it
    /// may land outside the function
    foreign: bool,
    /// the function's containers stored through it while it named only
    /// containers of the function (they leave if it is assigned a foreign value)
    stored: Vec<u32>,
}

struct FnRec {
    name: String,
    line: u32,
}

#[derive(Default)]
struct An<'a> {
    classes: Vec<Class<'a>>,
    cands: Vec<Cand<'a>>,
    vars: Vec<Var<'a>>,
    /// the variables of each name, innermost last (indexes into `vars`)
    by_name: HashMap<&'a str, Vec<u32>>,
    /// each open scope: the index of its first variable
    scopes: Vec<usize>,
    funcs: Vec<FnRec>,
    cur_fn: usize,
    /// index in `scopes` of the scope of the current function's parameters
    fn_base: usize,
    line: u32,
    /// structs of the file by name (`None`: declared more than once)
    structs: HashMap<&'a str, Option<&'a StructDecl>>,
    /// how many times each name is declared anywhere in the file: a name is
    /// only taken for a global, an imported module or a struct when nothing
    /// declared later could be what it means when the code runs
    declared: HashMap<&'a str, u32>,
    /// `inner` of each candidate's class at the end of the previous pass
    seed: Vec<Inner<'a>>,
    /// last resort: every read gives what its container's class holds
    pessimistic: bool,
}

impl<'a> An<'a> {
    // ---------- classes ----------

    fn find(&mut self, mut c: u32) -> u32 {
        while self.classes[c as usize].parent != c {
            let p = self.classes[c as usize].parent;
            self.classes[c as usize].parent = self.classes[p as usize].parent;
            c = p;
        }
        c
    }

    fn escape(&mut self, c: Option<u32>, why: impl FnOnce() -> String) {
        if let Some(c) = c {
            let r = self.find(c) as usize;
            if !self.classes[r].escaped {
                self.classes[r].escaped = true;
                let e = Escape { line: self.line, why: why() };
                for i in 0..self.classes[r].members.len() {
                    let m = self.classes[r].members[i] as usize;
                    self.cands[m].escape = Some(e.clone());
                }
            }
        }
    }

    fn union(&mut self, a: u32, b: u32) -> u32 {
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return a;
        }
        let from = std::mem::replace(
            &mut self.classes[b as usize],
            Class { parent: a, escaped: false, shallow: 0, owner: "", members: Vec::new(), has_struct: false, elems: false, computed: false, fields: Vec::new(), callback: false, compared: false, hides: false, took_args: false },
        );
        // one side is shared already: the other becomes so here, through it
        if from.escaped != self.classes[a as usize].escaped {
            let (shared, fresh) = if from.escaped { (&from.members, &self.classes[a as usize].members) } else { (&self.classes[a as usize].members, &from.members) };
            let via = &self.cands[shared[0] as usize];
            let e = Escape {
                line: self.line,
                why: format!("it holds, or is held by, '{}', which is shared: {}", via.name, via.escape.as_ref().map(|e| e.why.as_str()).unwrap_or("")),
            };
            for m in fresh.clone() {
                self.cands[m as usize].escape = Some(e.clone());
            }
        }
        let to = &mut self.classes[a as usize];
        to.escaped |= from.escaped;
        if from.shallow < to.shallow {
            to.shallow = from.shallow;
            to.owner = from.owner;
        }
        to.members.extend(from.members);
        to.has_struct |= from.has_struct;
        to.elems |= from.elems;
        to.computed |= from.computed;
        for f in from.fields {
            if !to.fields.contains(&f) {
                to.fields.push(f);
            }
        }
        to.callback |= from.callback;
        to.compared |= from.compared;
        to.hides |= from.hides;
        to.took_args |= from.took_args;
        self.settle(a);
        a
    }

    /// What two facts of a class, noted at different places, mean together
    /// (the analysis does not follow the order statements run in).
    fn settle(&mut self, root: u32) {
        let c = &self.classes[root as usize];
        // (a container stored in itself is alone in its class, and still reaches the function)
        let why = if c.callback && (c.members.len() > 1 || c.elems || c.computed || !c.fields.is_empty()) {
            "a local stored in it reaches the function given to one of its methods"
        } else if c.compared && c.has_struct {
            "compared with '==', which runs the struct's 'equals' method"
        } else if c.hides && c.took_args {
            "it may hold a function under the name of a map method"
        } else {
            return;
        };
        self.escape(Some(root), || why.into());
    }

    fn join(&mut self, a: Option<u32>, b: Option<u32>) -> Option<u32> {
        match (a, b) {
            (Some(a), Some(b)) => Some(self.union(a, b)),
            (a, b) => a.or(b),
        }
    }

    /// A container of the function was stored, at `place`, inside a member
    /// of the class of `c`.
    fn nest(&mut self, c: u32, place: Place<'a>) {
        let r = self.find(c) as usize;
        match place {
            Place::Elem => self.classes[r].elems = true,
            Place::Computed => self.classes[r].computed = true,
            Place::Key(k) if !self.classes[r].fields.contains(&k) => self.classes[r].fields.push(k),
            Place::Key(_) => {}
        }
    }

    /// The value read out of a container of class `c`: one of the function's
    /// containers only when one was stored where the read looks. `Key`: a key
    /// written in the source; `Elem`: an index written as a number;
    /// `Computed`: anything else (a computed index, a `for`, a method that
    /// gives elements, `a + b`).
    fn read(&mut self, c: Option<u32>, place: Place<'_>) -> Option<u32> {
        let c = c?;
        if self.pessimistic {
            return Some(c);
        }
        let r = self.find(c);
        let class = &self.classes[r as usize];
        let found = class.computed
            || match place {
                Place::Key(k) => class.fields.iter().any(|f| *f == k),
                Place::Elem => class.elems,
                Place::Computed => class.elems || !class.fields.is_empty(),
            };
        found.then_some(r)
    }

    /// The class of `v` is held by `name`, of the scope at `depth`: its
    /// members live at least until that scope ends.
    fn keep(&mut self, v: u32, depth: u32, name: &'a str) {
        let r = self.find(v) as usize;
        if depth < self.classes[r].shallow {
            self.classes[r].shallow = depth;
            self.classes[r].owner = name;
        }
    }

    fn depth(&self) -> u32 {
        self.scopes.len() as u32
    }

    // ---------- variables ----------

    fn lookup(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).and_then(|v| v.last()).map(|i| *i as usize)
    }

    /// Ends the scope whose first variable is `start`.
    fn close(&mut self, start: usize) {
        for v in self.vars.drain(start..).rev() {
            if let Some(stack) = self.by_name.get_mut(v.name) {
                stack.pop();
            }
        }
    }

    fn declare(&mut self, name: &'a str, class: Option<u32>) -> usize {
        let depth = self.depth();
        self.vars.push(Var { name, class, cand: None, depth, captured: false, module: None, foreign: true, stored: Vec::new() });
        self.by_name.entry(name).or_default().push(self.vars.len() as u32 - 1);
        self.vars.len() - 1
    }

    /// A new candidate, declared by `name` in the current scope.
    fn candidate(&mut self, name: &'a str, kind: Kind, mark: Option<&'a std::cell::Cell<u8>>) -> u32 {
        let id = self.classes.len() as u32;
        let depth = self.depth();
        self.classes.push(Class {
            parent: id,
            escaped: false,
            shallow: depth,
            owner: name,
            members: vec![id],
            has_struct: false,
            elems: self.seed.get(id as usize).is_some_and(|s| s.0),
            computed: self.seed.get(id as usize).is_some_and(|s| s.1),
            fields: self.seed.get(id as usize).map(|s| s.2.clone()).unwrap_or_default(),
            callback: false,
            compared: false,
            hides: false,
            took_args: false,
        });
        self.cands.push(Cand { name: name.to_string(), line: self.line, kind, mark, func: self.cur_fn, depth, escape: None });
        let v = self.declare(name, Some(id));
        self.vars[v].cand = Some(id);
        self.vars[v].foreign = false;
        // the top level of the file is not a scope that ends
        if self.scopes.len() == 1 {
            self.escape(Some(id), || "a module-level variable lives as long as the program".into());
        }
        id
    }

    fn scope(&mut self, f: impl FnOnce(&mut Self)) {
        self.scopes.push(self.vars.len());
        f(self);
        let start = self.scopes.pop().unwrap_or(0);
        self.close(start);
    }

    // ---------- declarations ----------

    fn struct_decls(&mut self, program: &'a [Stmt]) {
        for s in program {
            let d = match s {
                Stmt::Struct(d) => &**d,
                Stmt::Export(e) => match &**e {
                    ExportKind::Struct(d) => d,
                    ExportKind::DefaultDecl(s) => match &**s {
                        Stmt::Struct(d) => &**d,
                        _ => continue,
                    },
                    _ => continue,
                },
                _ => continue,
            };
            let twice = self.structs.contains_key(d.name.as_str());
            self.structs.insert(&d.name, if twice { None } else { Some(d) });
        }
    }

    /// A nested function: what it mentions of the scopes around it is
    /// captured; then its body, as a function of its own.
    fn function(&mut self, name: String, params: &'a [String], body: &'a [Stmt], this: bool) {
        let mut names = Names::default();
        names_stmts(body, &mut names);
        for n in names.used {
            if let Some(i) = self.lookup(n) {
                self.vars[i].captured = true;
                let c = self.vars[i].class;
                self.escape(c, || format!("captured by {}", if name.starts_with('<') { "a function".to_string() } else { format!("'{}'", name) }));
            }
        }
        let saved = (self.cur_fn, self.fn_base, self.line);
        self.cur_fn = self.funcs.len();
        self.funcs.push(FnRec { name, line: self.line });
        self.fn_base = self.scopes.len();
        self.scope(|a| {
            if this {
                a.declare("this", None);
            }
            for p in params {
                a.declare(p.strip_prefix(REST_PREFIX).unwrap_or(p), None);
            }
            a.stmts(body);
        });
        (self.cur_fn, self.fn_base, self.line) = saved;
    }

    fn struct_decl(&mut self, d: &'a StructDecl) {
        self.declare(&d.name, None);
        for f in &d.fields {
            if let Some(e) = &f.default {
                self.ex(e);
            }
        }
        if let Some((params, body)) = &d.constructor {
            self.function(format!("{}.new", d.name), params, body, true);
        }
        for (name, params, body) in &d.methods {
            self.function(format!("{}.{}", d.name, name), params, body, true);
        }
    }

    fn import(&mut self, kind: &'a ImportKind, path: &'a str) {
        match kind {
            ImportKind::Named { alias } | ImportKind::Namespace { alias } => {
                let v = self.declare(alias, None);
                self.vars[v].module = Some(path);
            }
            ImportKind::Members { members } => {
                for (_, alias) in members {
                    self.declare(alias, None);
                }
            }
            ImportKind::Combined { alias, rest } => {
                let v = self.declare(alias, None);
                self.vars[v].module = Some(path);
                self.import(rest, path);
            }
        }
    }

    /// `let name = init`.
    fn let_decl(&mut self, name: &'a str, init: &'a Expr, mark: Option<&'a std::cell::Cell<u8>>) {
        match init {
            Expr::List(items) => {
                // the elements first: the name is not declared yet
                let inside = items.iter().fold(None, |acc, e| {
                    let v = self.ex(e);
                    if let Some(v) = v {
                        self.nest(v, Place::Elem);
                    }
                    self.join(acc, v)
                });
                let c = self.candidate(name, Kind::List, mark);
                self.join(Some(c), inside);
            }
            Expr::Map(entries) => {
                let mut hides = false;
                let inside = entries.iter().fold(None, |acc, (k, e)| {
                    hides |= MAP_METHODS.contains(&&**k) && maybe_fn(e);
                    let v = self.ex(e);
                    if let Some(v) = v {
                        self.nest(v, Place::Key(k));
                    }
                    self.join(acc, v)
                });
                let c = self.candidate(name, Kind::Map, mark);
                self.join(Some(c), inside);
                if hides {
                    self.hide(c);
                }
            }
            Expr::New { name: ty, args } => {
                let known = self.structs.get(ty.as_str()).copied();
                let once = self.declared.get(ty.as_str()) == Some(&1);
                let plain = once && matches!(known, Some(Some(d)) if d.constructor.is_none() && d.embeds.is_empty());
                let mut inside = None;
                for a in args {
                    let v = self.ex(a);
                    if plain {
                        // positional fields: stored in the new value
                        if let Some(v) = v {
                            self.nest(v, Place::Computed);
                        }
                        inside = self.join(inside, v);
                    } else {
                        self.escape(v, || format!("passed to the constructor of '{}'", ty));
                    }
                }
                let c = self.candidate(name, Kind::Struct, mark);
                // `==` only runs user code for a struct that has an `equals` method
                if matches!(known, Some(Some(d)) if d.methods.iter().any(|(m, _, _)| m == "equals")) || !plain {
                    self.classes[c as usize].has_struct = true;
                }
                if plain {
                    self.join(Some(c), inside);
                } else {
                    self.escape(Some(c), || match known {
                        Some(Some(d)) if d.constructor.is_some() => format!("the constructor of '{}' may keep 'this'", ty),
                        Some(Some(d)) if !d.embeds.is_empty() => format!("'{}' embeds another struct", ty),
                        _ => format!("struct '{}' is not declared (once) in this file", ty),
                    });
                }
            }
            Expr::Fn { params, body } => {
                self.declare(name, None);
                self.function(name.to_string(), params, body, false);
            }
            _ => {
                let v = self.ex(init);
                let foreign = self.foreign(init);
                let i = self.declare(name, v);
                self.vars[i].foreign = foreign;
            }
        }
    }

    /// Whether `e` may be a value this function did not make: everything but
    /// a container written here, `nil`, and the name of a declared container.
    fn foreign(&self, e: &Expr) -> bool {
        match e {
            Expr::List(_) | Expr::Map(_) | Expr::New { .. } | Expr::Nil => false,
            Expr::Ident(n) => !self.lookup(&n.text).is_some_and(|i| self.vars[i].cand.is_some()),
            _ => true,
        }
    }

    /// The class of a map may hold a function under a method's name.
    fn hide(&mut self, c: u32) {
        let r = self.find(c);
        self.classes[r as usize].hides = true;
        self.settle(r);
    }

    // ---------- statements ----------

    fn stmts(&mut self, stmts: &'a [Stmt]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Line(n) => self.line = *n,
            Stmt::Let { name, init, scoped, .. } => self.let_decl(name, init, Some(scoped)),
            Stmt::LetList { names, init, .. } => {
                let v = self.ex(init);
                for n in names {
                    self.declare(n, v);
                }
            }
            Stmt::CheckType { .. } | Stmt::ReturnType(_) | Stmt::Interface(_) | Stmt::Break | Stmt::Continue | Stmt::Return(None) => {}
            Stmt::Expr(e) => {
                self.ex(e);
            }
            Stmt::Block(b) => self.scope(|a| a.stmts(b)),
            Stmt::Deferring(b) => self.stmts(b),
            Stmt::If { cond, then_branch, else_branch } => {
                self.ex(cond);
                self.stmt(then_branch);
                if let Some(e) = else_branch {
                    self.stmt(e);
                }
            }
            Stmt::While { cond, body, .. } => {
                self.ex(cond);
                self.stmt(body);
            }
            Stmt::For { var, var2, iter, body, .. } => {
                let it = self.ex(iter);
                let it = self.read(it, Place::Computed);
                self.scope(|a| {
                    a.declare(var, it);
                    if let Some(v) = var2 {
                        a.declare(v, it);
                    }
                    a.stmt(body);
                });
            }
            Stmt::Return(Some(e)) => {
                let v = self.ex(e);
                self.escape(v, || "returned".into());
            }
            Stmt::FnDecl { name, params, body } => {
                self.declare(name, None);
                self.function(name.clone(), params, body, false);
            }
            Stmt::Import { kind, path } => self.import(kind, path),
            Stmt::Export(e) => match &**e {
                ExportKind::Fn { name, params, body } => {
                    self.declare(name, None);
                    self.function(name.clone(), params, body, false);
                }
                ExportKind::Let { name, init, .. } => self.let_decl(name, init, None),
                ExportKind::LetList { names, init, .. } => {
                    let v = self.ex(init);
                    for n in names {
                        self.declare(n, v);
                    }
                }
                ExportKind::Struct(d) => self.struct_decl(d),
                ExportKind::Default(e) => {
                    let v = self.ex(e);
                    self.escape(v, || "exported".into());
                }
                ExportKind::DefaultDecl(s) => self.stmt(s),
                ExportKind::Interface(_) | ExportKind::Names { .. } | ExportKind::All { .. } => {}
            },
            Stmt::Struct(d) => self.struct_decl(d),
            Stmt::Select { cases, default } => {
                for c in cases {
                    match c {
                        SelectCase::Recv { var, chan, body } => {
                            self.ex(chan);
                            self.scope(|a| {
                                a.declare(var, None);
                                a.stmts(body);
                            });
                        }
                        SelectCase::Send { chan, value, body } => {
                            self.ex(chan);
                            let v = self.ex(value);
                            self.escape(v, || "sent on a channel".into());
                            self.scope(|a| a.stmts(body));
                        }
                    }
                }
                if let Some(d) = default {
                    self.scope(|a| a.stmts(d));
                }
            }
            Stmt::MatchStmt { subject, arms } => {
                self.arms(subject, arms);
            }
            Stmt::SendStmt { chan, value } => {
                self.ex(chan);
                let v = self.ex(value);
                self.escape(v, || "sent on a channel".into());
            }
            Stmt::Defer(call) => self.kept(call, "deferred: kept until the function ends"),
        }
    }

    /// `fg call` / `defer call`: the receiver and the arguments are kept.
    fn kept(&mut self, call: &'a Expr, why: &str) {
        let Expr::Call { callee, args } = call else {
            let v = self.ex(call);
            return self.escape(v, || why.into());
        };
        let recv = match &**callee {
            Expr::Access { target, .. } | Expr::OptAccess { target, .. } => self.ex(target),
            other => self.ex(other),
        };
        self.escape(recv, || why.into());
        for a in args {
            let v = self.ex(a);
            self.escape(v, || why.into());
        }
    }

    fn arms(&mut self, subject: &'a Expr, arms: &'a [MatchArm]) -> Option<u32> {
        let s = self.ex(subject);
        let mut out = None;
        for arm in arms {
            self.scopes.push(self.vars.len());
            self.pattern(&arm.pattern, s);
            let v = self.ex(&arm.body);
            out = self.join(out, v);
            let start = self.scopes.pop().unwrap_or(0);
            self.close(start);
        }
        out
    }

    fn pattern(&mut self, p: &'a Pattern, subject: Option<u32>) {
        match p {
            Pattern::Wildcard => {}
            Pattern::Literal(e) => {
                self.ex(e);
                // a literal pattern is compared with `==`
                self.compared(subject);
            }
            Pattern::Ident(name) => {
                self.declare(name, subject);
            }
            Pattern::IdentBind { name, guard } => {
                self.declare(name, subject);
                if let Some(g) = guard {
                    self.ex(g);
                }
            }
            Pattern::Or(alts) => alts.iter().for_each(|p| self.pattern(p, subject)),
        }
    }

    fn compared(&mut self, c: Option<u32>) {
        if let Some(c) = c {
            let r = self.find(c);
            self.classes[r as usize].compared = true;
            self.settle(r);
        }
    }

    // ---------- expressions ----------

    /// The class of the candidates the value of `e` may be, or may hold.
    fn ex(&mut self, e: &'a Expr) -> Option<u32> {
        match e {
            Expr::Int(_) | Expr::Float(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Nil | Expr::Duration(_) => None,
            Expr::Ident(n) => {
                let c = self.lookup(&n.text).and_then(|i| self.vars[i].class)?;
                Some(self.find(c))
            }
            // a literal that is not a declaration: one more holder of what it
            // holds (the class of its contents, which then knows where they are)
            Expr::List(items) | Expr::Tuple(items) => items.iter().fold(None, |acc, e| {
                let v = self.ex(e);
                if let Some(v) = v {
                    self.nest(v, Place::Elem);
                }
                self.join(acc, v)
            }),
            Expr::Map(entries) => entries.iter().fold(None, |acc, (k, e)| {
                let v = self.ex(e);
                if let Some(v) = v {
                    self.nest(v, Place::Key(k));
                }
                self.join(acc, v)
            }),
            Expr::Template(parts) => {
                for p in parts {
                    self.ex(p);
                }
                None
            }
            Expr::Unary { right, .. } => {
                self.ex(right);
                None
            }
            Expr::Binary { left, op, right } => {
                let (l, r) = (self.ex(left), self.ex(right));
                match op {
                    BinaryOp::Eq | BinaryOp::Ne => {
                        // against `nil` no `equals` method runs
                        if !matches!(&**left, Expr::Nil) && !matches!(&**right, Expr::Nil) {
                            self.compared(l);
                            self.compared(r);
                        }
                        None
                    }
                    BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => None,
                    // `a + b` of two lists is a new list of the elements of both
                    _ => {
                        let (l, r) = (self.read(l, Place::Computed), self.read(r, Place::Computed));
                        self.join(l, r)
                    }
                }
            }
            Expr::Logical { left, right, .. } => {
                let (l, r) = (self.ex(left), self.ex(right));
                self.join(l, r)
            }
            Expr::Range { start, end } => {
                self.ex(start);
                self.ex(end);
                None
            }
            Expr::Index { target, index } => {
                self.ex(index);
                let t = self.ex(target);
                match &**index {
                    Expr::Str(k) => self.read(t, Place::Key(k)),
                    Expr::Int(_) => self.read(t, Place::Elem),
                    _ => self.read(t, Place::Computed),
                }
            }
            Expr::Access { target, field } | Expr::OptAccess { target, field } => {
                let t = self.ex(target);
                self.read(t, Place::Key(field))
            }
            Expr::OptChain(inner) | Expr::Try { expr: inner } => self.ex(inner),
            Expr::DynImport(spec) => {
                self.ex(spec);
                None
            }
            Expr::Call { callee, args } => self.call(callee, args),
            Expr::Assign { target, value, .. } => self.assign(target, value),
            Expr::New { name, args } => {
                for a in args {
                    let v = self.ex(a);
                    self.escape(v, || format!("passed to the constructor of '{}'", name));
                }
                None
            }
            Expr::Fn { params, body } => {
                self.function(format!("<fn at line {}>", self.line), params, body, false);
                None
            }
            Expr::Fg { call } => {
                self.kept(call, "given to an 'fg' task");
                None
            }
            Expr::Chan { buffer } => {
                if let Some(b) = buffer {
                    self.ex(b);
                }
                None
            }
            Expr::Recv { chan } => {
                self.ex(chan);
                None
            }
            Expr::Match { subject, arms } => self.arms(subject, arms),
            Expr::Block { body, value } => {
                self.scopes.push(self.vars.len());
                self.stmts(body);
                let v = self.ex(value);
                // the value of the branch lives on in the scope around it
                let depth = self.depth();
                if let Some(c) = v {
                    self.keep(c, depth - 1, "");
                }
                let start = self.scopes.pop().unwrap_or(0);
                self.close(start);
                v
            }
        }
    }

    fn assign(&mut self, target: &'a Expr, value: &'a Expr) -> Option<u32> {
        match target {
            Expr::Ident(n) => {
                let v = self.ex(value);
                let Some(i) = self.lookup(&n.text) else {
                    self.escape(v, || format!("assigned to '{}', which is not a local", n.text));
                    return v;
                };
                if !self.vars[i].foreign && self.foreign(value) {
                    // what was stored through `x` may have been stored outside
                    self.vars[i].foreign = true;
                    for c in std::mem::take(&mut self.vars[i].stored) {
                        self.escape(Some(c), || format!("stored through '{}', which may name a value this function did not make", n.text));
                    }
                }
                // `x = …`: what `x` declared is no longer the only thing it names
                if let Some(c) = self.vars[i].cand {
                    self.escape(Some(c), || format!("'{}' is assigned again", n.text));
                }
                let Some(c) = v else { return v };
                let own = i >= self.scopes[self.fn_base];
                let depth = self.vars[i].depth;
                if !own || depth == 1 {
                    self.escape(v, || format!("assigned to '{}', declared outside this function", n.text));
                } else {
                    let name = self.vars[i].name;
                    self.keep(c, depth, name);
                    let joined = self.join(self.vars[i].class, v);
                    self.vars[i].class = joined;
                    if self.vars[i].captured {
                        self.escape(joined, || format!("'{}' is captured by a function", n.text));
                    }
                }
                v
            }
            Expr::Access { target: obj, field } => {
                let hides = MAP_METHODS.contains(&field.as_str()) && maybe_fn(value);
                self.store(obj, value, hides, target, Place::Key(field))
            }
            Expr::Index { target: obj, index } => {
                self.ex(index);
                let hides = maybe_fn(value) && !matches!(&**index, Expr::Str(k) if !MAP_METHODS.contains(&&**k)) && !matches!(&**index, Expr::Int(_));
                let key = match &**index {
                    Expr::Str(k) => Place::Key(k),
                    Expr::Int(_) => Place::Elem,
                    _ => Place::Computed,
                };
                self.store(obj, value, hides, target, key)
            }
            other => {
                self.ex(other);
                self.ex(value)
            }
        }
    }

    /// `obj.field = value` / `obj[i] = value`.
    fn store(&mut self, obj: &'a Expr, value: &'a Expr, hides: bool, target: &Expr, key: Place<'a>) -> Option<u32> {
        let c = self.ex(obj);
        let v = self.ex(value);
        if let (Some(c), true) = (c, hides) {
            self.hide(c);
        }
        if let (Some(_), Some(val)) = (c, v) {
            // `obj` gave a container of the function, but is it only that?
            match obj {
                Expr::Ident(n) if self.lookup(&n.text).is_some_and(|i| !self.vars[i].foreign) => {
                    let i = self.lookup(&n.text).unwrap();
                    self.vars[i].stored.push(val);
                }
                _ => self.escape(v, || format!("stored into {}, which may be a value this function did not make", describe(target))),
            }
        }
        if let Some(val) = v {
            match c {
                Some(c) => {
                    self.union(c, val);
                    self.nest(c, key);
                }
                None => self.escape(v, || format!("stored into {}, which this function did not make", describe(target))),
            }
        }
        v
    }

    fn call(&mut self, callee: &'a Expr, args: &'a [Expr]) -> Option<u32> {
        match callee {
            Expr::Access { target, field } | Expr::OptAccess { target, field } => {
                if let Expr::Ident(n) = &**target {
                    match self.lookup(&n.text) {
                        Some(i) => {
                            // a native that keeps nothing: `json.stringify(x)`
                            let once = self.declared.get(n.text.as_str()) == Some(&1);
                            if once && self.vars[i].module.is_some_and(|m| NON_RETAINING.contains(&(m, field.as_str()))) {
                                args.iter().for_each(|a| {
                                    self.ex(a);
                                });
                                return None;
                            }
                            if let Some(c) = self.vars[i].cand {
                                return self.method(c, &n.text, field, args);
                            }
                        }
                        None => {}
                    }
                }
                // a method of a value whose type is not known here: user code
                // that gets the receiver as `this`
                let recv = self.ex(target);
                self.escape(recv, || format!("'.{}()' is called on it through {}: the method may keep it", field, describe(target)));
                self.pass(args, || format!("{}.{}", describe(target), field));
                None
            }
            Expr::Ident(n) if GLOBALS.contains(&n.text.as_str()) && !self.declared.contains_key(n.text.as_str()) => {
                args.iter().for_each(|a| {
                    self.ex(a);
                });
                None
            }
            _ => {
                self.ex(callee);
                self.pass(args, || describe(callee));
                None
            }
        }
    }

    /// Arguments of code the analysis does not see into.
    fn pass(&mut self, args: &'a [Expr], to: impl Fn() -> String) {
        for a in args {
            let v = self.ex(a);
            self.escape(v, || format!("passed to {}()", to()));
        }
    }

    /// `name.method(args)` where `name` declares the candidate `c`.
    fn method(&mut self, c: u32, name: &str, method: &str, args: &'a [Expr]) -> Option<u32> {
        let kind = self.cands[c as usize].kind;
        let root = self.find(c);
        let hides = self.classes[root as usize].hides;
        let builtin = match kind {
            Kind::List => LIST_METHODS.contains(&method),
            Kind::Map => MAP_METHODS.contains(&method) && !hides,
            Kind::Struct => false,
        };
        if !builtin {
            if kind == Kind::Struct {
                // user code, with the value as `this`
                self.escape(Some(c), || format!("'{}.{}()' runs a method, which may keep 'this'", name, method));
            }
            // a function held by the map (or an error): it gets the arguments
            self.pass(args, || format!("{}.{}", name, method));
            if kind == Kind::Map && MAP_METHODS.contains(&method) {
                // …or the map holds no function there and this is the method
                // after all: it may give the map or anything stored in it
                return Some(self.find(c));
            }
            return None;
        }
        if CALLBACKS.contains(&method) && !args.is_empty() {
            // the function gets the elements; other arguments go through it
            self.pass(args, || format!("{}.{}", name, method));
            let r = self.find(c);
            self.classes[r as usize].callback = true;
            self.settle(r);
        } else {
            for a in args {
                let Some(v) = self.ex(a) else { continue };
                self.union(c, v);
                self.nest(c, if kind == Kind::List { Place::Elem } else { Place::Computed });
                let r = self.find(c);
                self.classes[r as usize].took_args |= kind == Kind::Map;
                self.settle(r);
            }
            if COMPARING.contains(&method) {
                self.compared(Some(c));
            }
        }
        if PLAIN.contains(&method) {
            None
        } else if READS.contains(&method) {
            self.read(Some(c), Place::Computed)
        } else {
            // `push`, `sort`, `set`…: the receiver itself
            Some(self.find(c))
        }
    }

    // ---------- result ----------

    /// `inner` of the class of each candidate, for the second pass.
    fn inner_flags(&mut self) -> Vec<Inner<'a>> {
        (0..self.cands.len() as u32)
            .map(|i| {
                let r = self.find(i) as usize;
                let mut fields = self.classes[r].fields.clone();
                fields.sort_unstable();
                (self.classes[r].elems, self.classes[r].computed, fields)
            })
            .collect()
    }

    fn report(mut self) -> Vec<Function> {
        let mut out: Vec<Function> = self.funcs.iter().map(|f| Function { name: f.name.clone(), line: f.line, locals: Vec::new() }).collect();
        for i in 0..self.cands.len() {
            let r = self.find(i as u32) as usize;
            let c = &self.cands[i];
            let kept = c.escape.is_none() && self.classes[r].shallow < c.depth;
            let kept_by = kept.then(|| self.classes[r].owner.to_string());
            let class = &self.classes[r];
            let emptied = c.escape.is_none() && (class.elems || class.computed || !class.fields.is_empty());
            out[c.func].locals.push(Local { name: c.name.clone(), line: c.line, kind: c.kind, escape: c.escape.clone(), kept_by, emptied });
        }
        out.retain(|f| !f.locals.is_empty());
        out
    }
}

/// Could the value of `e` be a function? (Only what plainly is not says no.)
fn maybe_fn(e: &Expr) -> bool {
    !matches!(
        e,
        Expr::Int(_)
            | Expr::Float(_)
            | Expr::Str(_)
            | Expr::Bool(_)
            | Expr::Nil
            | Expr::Duration(_)
            | Expr::Template(_)
            | Expr::List(_)
            | Expr::Map(_)
            | Expr::Range { .. }
            | Expr::Binary { .. }
            | Expr::Unary { .. }
            | Expr::New { .. }
            | Expr::Chan { .. }
    )
}

/// An expression as the reason of an escape names it.
fn describe(e: &Expr) -> String {
    match e {
        Expr::Ident(n) => format!("'{}'", n.text),
        Expr::Access { target, field } | Expr::OptAccess { target, field } => match &**target {
            Expr::Ident(n) => format!("'{}.{}'", n.text, field),
            _ => format!("'….{}'", field),
        },
        Expr::Index { target, .. } => match &**target {
            Expr::Ident(n) => format!("'{}[…]'", n.text),
            _ => "an element".into(),
        },
        Expr::Fn { .. } => "a function".into(),
        _ => "a value".into(),
    }
}

// ---------- the names a function body mentions, and those it declares ----------

/// The names read or assigned in some code (`used`), and how many times each
/// name is declared in it (`declared`).
#[derive(Default)]
struct Names<'a> {
    used: HashSet<&'a str>,
    declared: HashMap<&'a str, u32>,
}

impl<'a> Names<'a> {
    fn declare(&mut self, name: &'a str) {
        *self.declared.entry(name).or_default() += 1;
    }

    fn params(&mut self, params: &'a [String]) {
        for p in params {
            self.declare(p.strip_prefix(REST_PREFIX).unwrap_or(p));
        }
    }

    fn import(&mut self, kind: &'a ImportKind) {
        match kind {
            ImportKind::Named { alias } | ImportKind::Namespace { alias } => self.declare(alias),
            ImportKind::Members { members } => members.iter().for_each(|(_, a)| self.declare(a)),
            ImportKind::Combined { alias, rest } => {
                self.declare(alias);
                self.import(rest);
            }
        }
    }
}

fn names_stmts<'a>(stmts: &'a [Stmt], out: &mut Names<'a>) {
    stmts.iter().for_each(|s| names_stmt(s, out));
}

fn names_stmt<'a>(s: &'a Stmt, out: &mut Names<'a>) {
    match s {
        Stmt::Line(_) | Stmt::CheckType { .. } | Stmt::ReturnType(_) | Stmt::Interface(_) | Stmt::Break | Stmt::Continue | Stmt::Return(None) => {}
        Stmt::Import { kind, .. } => out.import(kind),
        Stmt::Let { name, init, .. } => {
            out.declare(name);
            names_expr(init, out);
        }
        Stmt::LetList { names, init, .. } => {
            names.iter().for_each(|n| out.declare(n));
            names_expr(init, out);
        }
        Stmt::Expr(e) | Stmt::Return(Some(e)) | Stmt::Defer(e) => names_expr(e, out),
        Stmt::Block(b) => names_stmts(b, out),
        Stmt::Deferring(b) => names_stmts(b, out),
        Stmt::If { cond, then_branch, else_branch } => {
            names_expr(cond, out);
            names_stmt(then_branch, out);
            if let Some(e) = else_branch {
                names_stmt(e, out);
            }
        }
        Stmt::While { cond, body, .. } => {
            names_expr(cond, out);
            names_stmt(body, out);
        }
        Stmt::For { var, var2, iter, body, .. } => {
            out.declare(var);
            if let Some(v) = var2 {
                out.declare(v);
            }
            names_expr(iter, out);
            names_stmt(body, out);
        }
        Stmt::FnDecl { name, params, body } => {
            out.declare(name);
            out.params(params);
            names_stmts(body, out);
        }
        Stmt::Export(e) => match &**e {
            ExportKind::Fn { name, params, body } => {
                out.declare(name);
                out.params(params);
                names_stmts(body, out);
            }
            ExportKind::Let { name, init, .. } => {
                out.declare(name);
                names_expr(init, out);
            }
            ExportKind::LetList { names, init, .. } => {
                names.iter().for_each(|n| out.declare(n));
                names_expr(init, out);
            }
            ExportKind::Default(init) => names_expr(init, out),
            ExportKind::Struct(d) => names_struct(d, out),
            ExportKind::DefaultDecl(s) => names_stmt(s, out),
            ExportKind::Interface(_) | ExportKind::Names { .. } | ExportKind::All { .. } => {}
        },
        Stmt::Struct(d) => names_struct(d, out),
        Stmt::Select { cases, default } => {
            for c in cases {
                match c {
                    SelectCase::Recv { var, chan, body } => {
                        out.declare(var);
                        names_expr(chan, out);
                        names_stmts(body, out);
                    }
                    SelectCase::Send { chan, value, body } => {
                        names_expr(chan, out);
                        names_expr(value, out);
                        names_stmts(body, out);
                    }
                }
            }
            if let Some(d) = default {
                names_stmts(d, out);
            }
        }
        Stmt::MatchStmt { subject, arms } => {
            names_expr(subject, out);
            names_arms(arms, out);
        }
        Stmt::SendStmt { chan, value } => {
            names_expr(chan, out);
            names_expr(value, out);
        }
    }
}

fn names_struct<'a>(d: &'a StructDecl, out: &mut Names<'a>) {
    out.declare(&d.name);
    for f in &d.fields {
        if let Some(e) = &f.default {
            names_expr(e, out);
        }
    }
    if let Some((params, body)) = &d.constructor {
        out.params(params);
        names_stmts(body, out);
    }
    for (_, params, body) in &d.methods {
        out.params(params);
        names_stmts(body, out);
    }
}

fn names_arms<'a>(arms: &'a [MatchArm], out: &mut Names<'a>) {
    fn pattern<'a>(p: &'a Pattern, out: &mut Names<'a>) {
        match p {
            Pattern::Literal(e) => names_expr(e, out),
            Pattern::Ident(name) => out.declare(name),
            Pattern::IdentBind { name, guard } => {
                out.declare(name);
                if let Some(g) = guard {
                    names_expr(g, out);
                }
            }
            Pattern::Or(alts) => alts.iter().for_each(|p| pattern(p, out)),
            Pattern::Wildcard => {}
        }
    }
    for a in arms {
        pattern(&a.pattern, out);
        names_expr(&a.body, out);
    }
}

fn names_expr<'a>(e: &'a Expr, out: &mut Names<'a>) {
    match e {
        Expr::Int(_) | Expr::Float(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Nil | Expr::Duration(_) => {}
        Expr::Ident(n) => {
            out.used.insert(&n.text);
        }
        Expr::List(v) | Expr::Tuple(v) | Expr::Template(v) => v.iter().for_each(|x| names_expr(x, out)),
        Expr::Map(v) => v.iter().for_each(|(_, x)| names_expr(x, out)),
        Expr::Unary { right: x, .. } | Expr::OptChain(x) | Expr::DynImport(x) | Expr::Try { expr: x } | Expr::Fg { call: x } | Expr::Recv { chan: x } => {
            names_expr(x, out)
        }
        Expr::Access { target: x, .. } | Expr::OptAccess { target: x, .. } => names_expr(x, out),
        Expr::Binary { left, right, .. } | Expr::Logical { left, right, .. } => {
            names_expr(left, out);
            names_expr(right, out);
        }
        Expr::Range { start, end } => {
            names_expr(start, out);
            names_expr(end, out);
        }
        Expr::Index { target, index } => {
            names_expr(target, out);
            names_expr(index, out);
        }
        Expr::Call { callee, args } => {
            names_expr(callee, out);
            args.iter().for_each(|x| names_expr(x, out));
        }
        Expr::Assign { target, value, .. } => {
            names_expr(target, out);
            names_expr(value, out);
        }
        Expr::New { args, .. } => args.iter().for_each(|x| names_expr(x, out)),
        Expr::Fn { params, body } => {
            out.params(params);
            names_stmts(body, out);
        }
        Expr::Chan { buffer } => {
            if let Some(b) = buffer {
                names_expr(b, out);
            }
        }
        Expr::Match { subject, arms } => {
            names_expr(subject, out);
            names_arms(arms, out);
        }
        Expr::Block { body, value } => {
            names_stmts(body, out);
            names_expr(value, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `function/local: scoped` or `function/local: <why>` of every candidate.
    fn run(src: &str) -> Vec<String> {
        let tokens = crate::runtime::lexer::Lexer::new(src).tokenize().unwrap();
        let program = crate::runtime::parser::Parser::new(tokens).parse_program().unwrap();
        analyze(&program)
            .iter()
            .flat_map(|f| {
                f.locals.iter().map(move |l| match (&l.escape, &l.kept_by) {
                    (None, None) => format!("{}/{}: scoped", f.name, l.name),
                    (None, Some(k)) => format!("{}/{}: scoped, kept by {}", f.name, l.name, k),
                    (Some(e), _) => format!("{}/{}: {}", f.name, l.name, e.why),
                })
            })
            .collect()
    }

    /// The tier of one local: `true` when scoped.
    fn scoped(src: &str, local: &str) -> bool {
        let all = run(src);
        let hit: Vec<&String> = all.iter().filter(|l| l.split(": ").next().is_some_and(|n| n.ends_with(&format!("/{}", local)))).collect();
        assert_eq!(hit.len(), 1, "one local named {} in {:?}", local, all);
        hit[0].contains(": scoped")
    }

    #[test]
    fn a_container_used_inside_its_function_is_scoped() {
        let src = "fn total(n) {\n    const xs = []\n    for i in 0..n { xs.push(i) }\n    const seen = { count: 0 }\n    seen.count = len(xs)\n    let sum = 0\n    for x in xs { sum += x }\n    return sum + seen.count\n}\n";
        assert_eq!(run(src), ["total/xs: scoped", "total/seen: scoped"]);
    }

    #[test]
    fn what_leaves_the_function_is_shared() {
        assert_eq!(run("fn f() {\n    const xs = [1]\n    return xs\n}\n"), ["f/xs: returned"]);
        assert_eq!(run("fn f() {\n    const m = {}\n    return 1, m\n}\n"), ["f/m: returned"]);
        assert_eq!(run("fn f(out) {\n    const xs = [1]\n    out.items = xs\n}\n"), ["f/xs: stored into 'out.items', which this function did not make"]);
        assert_eq!(run("fn f(out) {\n    const xs = [1]\n    out.push(xs)\n}\n"), ["f/xs: passed to 'out'.push()"]);
        assert_eq!(run("fn g(x) {}\nfn f() {\n    const xs = [1]\n    g(xs)\n}\n"), ["f/xs: passed to 'g'()"]);
        assert_eq!(run("fn f(c) {\n    const xs = [1]\n    c <- xs\n}\n"), ["f/xs: sent on a channel"]);
        assert_eq!(run("fn g(x) {}\nfn f() {\n    const xs = [1]\n    fg g(xs)\n}\n"), ["f/xs: given to an 'fg' task"]);
        assert_eq!(run("fn f() {\n    const xs = [1]\n    defer print(xs)\n}\n"), ["f/xs: deferred: kept until the function ends"]);
    }

    #[test]
    fn a_captured_local_is_shared_even_when_assigned_later() {
        assert_eq!(run("fn f() {\n    const xs = [1]\n    const g = () => xs.len()\n    return g\n}\n"), ["f/xs: captured by 'g'"]);
        // the variable is captured first and gets the list afterwards
        let src = "fn f() {\n    let cur = nil\n    const g = () => cur\n    const xs = [1]\n    cur = xs\n    return g\n}\n";
        assert_eq!(run(src), ["f/xs: 'cur' is captured by a function"]);
    }

    #[test]
    fn values_that_hold_each_other_share_one_fate() {
        // the inner list is in the outer one, which is returned
        let src = "fn f() {\n    const inner = [1]\n    const outer = []\n    outer.push(inner)\n    return outer\n}\n";
        assert_eq!(run(src), ["f/inner: returned", "f/outer: returned"]);
        // tied to a value that is shared already: the reason names it
        let src = "fn f(out) {\n    const a = [1]\n    out.keep = a\n    const b = []\n    b.push(a)\n}\n";
        assert_eq!(
            run(src),
            ["f/a: stored into 'out.keep', which this function did not make", "f/b: it holds, or is held by, 'a', which is shared: stored into 'out.keep', which this function did not make"]
        );
        // a literal that holds a local, then leaves
        assert_eq!(run("fn f() {\n    const a = [1]\n    return { a: a }\n}\n"), ["f/a: returned"]);
        // reading a number out of a container gives nothing of the function…
        assert!(scoped("fn f() {\n    const m = { n: 1 }\n    return m.n + 1\n}\n", "m"));
        assert!(scoped("fn f() {\n    const xs = [1, 2]\n    return xs[0] + xs.first() + xs.slice(0, 1).len()\n}\n", "xs"));
        // …unless a container was stored there, before or after the read
        let src = "fn f(n) {\n    const m = {}\n    let out = nil\n    for i in 0..n {\n        out = m.row\n    }\n    const row = [1]\n    m.row = row\n    return out\n}\n";
        assert!(!scoped(src, "row"));
        assert!(!scoped(src, "m"));
        // facts that need more than two passes to meet: c is in b, b is in a, a is read twice
        let src = "fn f() {\n    const a = {}\n    const out = a.b.c\n    const b = {}\n    const c = [1]\n    b.c = c\n    a.b = b\n    return out\n}\n";
        assert_eq!(run(src), ["f/a: returned", "f/b: returned", "f/c: returned"]);
        // a key written in the source: `name` is not where the containers are
        assert!(!scoped("fn f() {\n    const row = [1]\n    const m = { name: \"m\", rows: row }\n    return m.rows\n}\n", "row"));
        assert!(!scoped("fn f() {\n    const row = [1]\n    const m = { name: \"m\" }\n    m[\"rows\"] = row\n    return m[\"rows\"]\n}\n", "row"));
        assert!(scoped("fn f() {\n    const row = [1]\n    const m = { name: \"m\", rows: row }\n    return m.name\n}\n", "row"));
        // through a literal that is not a local, and through a computed key
        assert!(!scoped("fn f() {\n    const row = [1]\n    const m = {}\n    m.x = { deep: row }\n    return m.x.deep\n}\n", "row"));
        assert!(!scoped("fn f() {\n    const row = [1]\n    const m = {}\n    m.x = [row]\n    return m.x[0]\n}\n", "row"));
        assert!(!scoped("fn f(k) {\n    const row = [1]\n    const m = {}\n    m[k] = row\n    return m.name\n}\n", "row"));
        assert!(!scoped("fn f(k) {\n    const row = [1]\n    const m = {}\n    m.set(k, row)\n    return m.name\n}\n", "row"));
        // an element of a list is not under a written key, but a number finds it
        assert!(scoped("fn f() {\n    const row = [1]\n    const m = { name: \"m\", rows: [] }\n    const xs = [row]\n    m.all = xs\n    return m.name\n}\n", "row"));
        assert!(!scoped("fn f() {\n    const row = [1]\n    const xs = []\n    xs.push(row)\n    return xs[0]\n}\n", "row"));
        assert!(!scoped("fn f(i) {\n    const row = [1]\n    const xs = [0]\n    xs[i] = row\n    return xs[0]\n}\n", "row"));
        assert!(!scoped("fn f(k) {\n    const row = [1]\n    const m = { rows: row }\n    return m[k]\n}\n", "row"));
        assert!(!scoped("fn f() {\n    const row = [1]\n    const m = { rows: row }\n    for k, v in m { return v }\n}\n", "row"));
        // a method that gives the receiver back
        assert!(!scoped("fn f() {\n    const xs = [2, 1]\n    return xs.sort()\n}\n", "xs"));
        assert!(!scoped("fn f() {\n    const xs = []\n    const ys = xs.push(1)\n    return ys\n}\n", "xs"));
        // `+` of two lists is a new list with the elements of both
        assert!(scoped("fn f() {\n    const a = [1]\n    const b = [2]\n    return a + b\n}\n", "a"));
        assert!(!scoped("fn f() {\n    const row = {}\n    const a = [row]\n    return a + [1]\n}\n", "row"));
        // an alias, and an element read back
        assert!(!scoped("fn f() {\n    const a = [1]\n    const b = a\n    return b\n}\n", "a"));
        assert!(!scoped("fn f() {\n    const a = {}\n    const all = [a]\n    return all[0]\n}\n", "a"));
        // the back-link pattern that leaks today: both stay scoped
        let src = "fn handle(n) {\n    const parent = { name: \"p\" }\n    const child = { name: \"c\" }\n    child.parent = parent\n    parent.child = child\n    return parent.name + str(n)\n}\n";
        assert_eq!(run(src), ["handle/parent: scoped", "handle/child: scoped"]);
    }

    #[test]
    fn a_value_kept_by_an_outer_scope_is_still_scoped() {
        // declared in the loop body, stored in a list of the function
        let src = "fn f(n) {\n    const all = []\n    for i in 0..n {\n        const row = [i]\n        all.push(row)\n    }\n    return len(all)\n}\n";
        assert_eq!(run(src), ["f/all: scoped", "f/row: scoped, kept by all"]);
        let src = "fn f(n) {\n    let last = nil\n    for i in 0..n {\n        const row = [i]\n        last = row\n    }\n    return len(last)\n}\n";
        assert_eq!(run(src), ["f/row: scoped, kept by last"]);
        // the other way (the inner value holds the outer one): values that hold each
        // other have one fate, so the row is kept as long as what it holds — later
        // than it could go, never earlier
        let src = "fn f(n) {\n    const shared = [0]\n    for i in 0..n {\n        const row = [i]\n        row.push(shared)\n    }\n}\n";
        assert_eq!(run(src), ["f/shared: scoped", "f/row: scoped, kept by shared"]);
        // the value of an `if` branch lives on around it
        let src = "fn f(c) {\n    const d = if c {\n        const t = [1]\n        t\n    } else { [] }\n    return len(d)\n}\n";
        assert_eq!(run(src), ["f/t: scoped, kept by "]);
        // kept by a list that leaves: shared, with it
        let src = "fn f(n) {\n    const all = []\n    for i in 0..n {\n        const row = [i]\n        all.push(row)\n    }\n    return all\n}\n";
        assert_eq!(run(src), ["f/all: returned", "f/row: returned"]);
        // rows that link back to their page, made in a loop: all of it scoped
        let src = "fn render(items) {\n    const page = { title: \"t\" }\n    const rows = []\n    for item in items {\n        const row = { name: item, page: page }\n        rows.push(row)\n    }\n    page.rows = rows\n    return page.title + str(len(rows))\n}\n";
        assert_eq!(run(src), ["render/page: scoped", "render/rows: scoped", "render/row: scoped, kept by rows"]);
    }

    #[test]
    fn assigned_again_or_outside() {
        assert_eq!(run("fn f() {\n    let xs = [1]\n    xs = [2]\n    return len(xs)\n}\n"), ["f/xs: 'xs' is assigned again"]);
        assert_eq!(run("let keep = nil\nfn f() {\n    const xs = [1]\n    keep = xs\n}\n"), ["f/xs: assigned to 'keep', declared outside this function"]);
        // a module-level variable is not scoped; a block of the top level is
        let src = "const table = {}\nfor i in 0..3 {\n    const row = [i]\n    print(row)\n}\n";
        assert_eq!(run(src), ["<module>/table: a module-level variable lives as long as the program", "<module>/row: scoped"]);
    }

    #[test]
    fn natives_that_keep_nothing() {
        let src = "import json from \"fogu:json\"\nfn f() {\n    const m = { a: 1 }\n    print(m, len(m), typeof(m))\n    return json.stringify(m)\n}\n";
        assert_eq!(run(src), ["f/m: scoped"]);
        // any other native may keep its argument
        let src = "import json from \"fogu:json\"\nimport fs from \"fogu:fs\"\nfn f() {\n    const m = { a: 1 }\n    fs.writeJson(\"x\", m)\n}\n";
        assert_eq!(run(src), ["f/m: passed to 'fs'.writeJson()"]);
        // a name declared later in an enclosing scope is what the code finds when it runs
        let src = "fn keep(x) {}\nfn outer() {\n    const g = () => {\n        const m = {}\n        print(m)\n    }\n    const print = (x) => keep(x)\n    g()\n}\n";
        assert_eq!(run(src), ["g/m: passed to 'print'()"]);
        // a local named like a global is not the global
        assert_eq!(run("fn f(print) {\n    const m = {}\n    print(m)\n}\n"), ["f/m: passed to 'print'()"]);
        assert_eq!(run("fn f(json) {\n    const m = {}\n    json.stringify(m)\n}\n"), ["f/m: passed to 'json'.stringify()"]);
    }

    #[test]
    fn callbacks_get_the_elements() {
        // numbers only: nothing of the function reaches the callback
        assert!(scoped("fn f() {\n    const xs = [1, 2]\n    return xs.map((x) => x * 2).len()\n}\n", "xs"));
        // a local stored in the list does, in whatever order the two lines are
        let a = "fn f() {\n    const row = {}\n    const xs = []\n    xs.push(row)\n    xs.each((r) => print(r))\n}\n";
        let b = "fn f() {\n    const row = {}\n    const xs = []\n    xs.each((r) => print(r))\n    xs.push(row)\n}\n";
        for src in [a, b] {
            assert!(!scoped(src, "row"), "{}", src);
            assert!(!scoped(src, "xs"), "{}", src);
        }
        // a callback that names the list captures it
        assert!(!scoped("fn f() {\n    const xs = [1]\n    xs.each((x) => print(xs))\n}\n", "xs"));
    }

    #[test]
    fn structs() {
        // a record without a constructor, used through its fields
        let src = "struct P { x = 0\n y = 0 }\nfn f() {\n    const p = new P()\n    p.x = 5\n    return p.x + p.y\n}\n";
        assert_eq!(run(src), ["f/p: scoped"]);
        // a method is user code that gets `this`
        let src = "struct P {\n    x = 0\n    fn show() { return this.x }\n}\nfn f() {\n    const p = new P()\n    return p.show()\n}\n";
        assert_eq!(run(src), ["f/p: 'p.show()' runs a method, which may keep 'this'"]);
        let src = "struct P {\n    x = 0\n    new(x) { this.x = x }\n}\nfn f() {\n    const p = new P(1)\n    return p.x\n}\n";
        assert_eq!(run(src), ["f/p: the constructor of 'P' may keep 'this'"]);
        assert_eq!(run("fn f() {\n    const p = new Q(1)\n    return p.x\n}\n"), ["f/p: struct 'Q' is not declared (once) in this file"]);
        // `==` runs `equals`, here or wherever the two facts meet
        let src = "struct P {\n    x = 0\n    fn equals(o) { return this.x == o.x }\n}\nfn f(other) {\n    const p = new P()\n    return p == other\n}\n";
        assert_eq!(run(src), ["f/p: compared with '==', which runs the struct's 'equals' method"]);
        let src = "struct P {\n    x = 0\n    fn equals(o) { return this.x == o.x }\n}\nfn f(other) {\n    const xs = []\n    const hit = xs.contains(other)\n    const p = new P()\n    xs.push(p)\n    return hit\n}\n";
        assert!(!scoped(src, "p"));
        // a struct without `equals`, or a comparison with nil: no code of the program runs
        let src = "struct P { x = 0 }\nfn f(other) {\n    const xs = []\n    const hit = xs.contains(other)\n    const p = new P()\n    xs.push(p)\n    return hit\n}\n";
        assert!(scoped(src, "p"));
        let src = "struct P {\n    x = 0\n    next = nil\n    fn equals(o) { return this.x == o.x }\n}\nfn f() {\n    const p = new P()\n    const q = new P()\n    p.next = q\n    let n = 0\n    let cur = p\n    while cur != nil { n += 1; cur = cur.next }\n    return n\n}\n";
        assert!(scoped(src, "p"));
        // a name that may be a container of the function or a value from outside
        assert!(!scoped("fn f(p, flag) {\n    const c = [1]\n    let a = if flag { p } else { c }\n    a.x = c\n}\n", "c"));
        assert!(!scoped("fn f(p, flag) {\n    const c = { b: p }\n    const d = {}\n    let a = c.b\n    if flag { a = c }\n    a.x = d\n}\n", "d"));
        assert!(!scoped("fn f(p) {\n    const c = {}\n    const d = {}\n    let a = c\n    a.x = d\n    a = p\n}\n", "d"));
        assert!(scoped("fn f() {\n    const c = {}\n    const d = {}\n    let a = c\n    a.x = d\n    return 1\n}\n", "d"));
        // a list stored in itself is an element the callback gets
        assert!(!scoped("fn keep(x) {}\nfn f() {\n    const xs = [1]\n    xs.push(xs)\n    xs.each((x) => keep(x))\n}\n", "xs"));
        // a map that may hide a method: the call is that function or the method, whose result may be an element
        assert!(!scoped("struct P { x = 0 }\nfn f(key) {\n    const m = { a: 1 }\n    const p = new P()\n    m[key] = p\n    return m.entries()\n}\n", "p"));
        assert!(!scoped("fn f(key) {\n    const m = { a: 1 }\n    const row = {}\n    m[key] = row\n    return m.values()\n}\n", "row"));
        // locals of a method are analyzed as those of a function
        let src = "struct S {\n    n = 0\n    fn sum() {\n        const xs = [this.n]\n        return len(xs)\n    }\n}\n";
        assert_eq!(run(src), ["S.sum/xs: scoped"]);
    }

    #[test]
    fn a_map_that_may_hold_a_function_under_a_method_name() {
        // `m.set` would call the function, with the argument
        let a = "fn f(cb) {\n    const row = [1]\n    const m = {}\n    m.set = cb\n    m.set(\"k\", row)\n}\n";
        let b = "fn f(cb) {\n    const row = [1]\n    const m = {}\n    m.set(\"k\", row)\n    m.set = cb\n}\n";
        let c = "fn f(cb, k) {\n    const row = [1]\n    const m = {}\n    m.set(\"k\", row)\n    m[k] = cb\n}\n";
        for src in [a, b, c] {
            assert!(!scoped(src, "row"), "{}", src);
        }
        // an ordinary key, or a value that is plainly not a function, hides nothing
        let src = "fn f(cb, k) {\n    const row = [1]\n    const m = {}\n    m.handler = cb\n    m[k] = 1\n    m.set(\"k\", row)\n    return len(m)\n}\n";
        assert_eq!(run(src), ["f/row: scoped", "f/m: scoped"]);
        // a function held by the map gets its arguments
        assert!(!scoped("fn f(cb) {\n    const row = [1]\n    const m = { run: cb }\n    m.run(row)\n}\n", "row"));
    }

    #[test]
    fn match_and_destructuring_carry_the_value() {
        let src = "fn f(k) {\n    const a = [1]\n    const b = [2]\n    const pick = match k { 0 => a, _ => b }\n    return pick\n}\n";
        assert_eq!(run(src), ["f/a: returned", "f/b: returned"]);
        assert!(!scoped("fn f() {\n    const a = [1]\n    const x, err = a\n    return x\n}\n", "a"));
        assert!(!scoped("fn f(c) {\n    const a = [1]\n    return c ? a : nil\n}\n", "a"));
        assert!(!scoped("fn f() {\n    const a = [1]\n    const r = match a { other => other }\n    return r\n}\n", "a"));
    }

    #[test]
    fn functions_inside_functions_have_their_own_locals() {
        let src = "fn outer() {\n    const a = [1]\n    const inner = fn() {\n        const b = [2]\n        return len(b)\n    }\n    return inner() + len(a)\n}\n";
        assert_eq!(run(src), ["outer/a: scoped", "inner/b: scoped"]);
    }
}
