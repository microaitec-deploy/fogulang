//! AST → `fir.core` (docs/architecture/fir-prototype.md §8).
//!
//! The only reader of the AST on the engines' side. One walk per unit, SSA
//! built directly: the control flow of Fogu is structured, so a merge knows
//! all its predecessors when it is made and a loop knows what it carries from
//! a scan of its body. Anything outside the prototype's subset is
//! [`Unsupported`], never an error for the user.

use crate::ir::*;
use crate::scan::{self, Ev};
use fogu_core::runtime::ast::{BinaryOp, Expr, LogicalOp, MatchArm, Pattern, Stmt, UnaryOp};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq)]
pub struct Unsupported {
    pub construct: String,
    pub line: u32,
}

impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unsupported: {} (line {})", self.construct, self.line)
    }
}

/// The natives a unit may call by name (`call.native`); any other goes through `call`.
pub const NATIVES: [&str; 4] = ["print", "error", "len", "str"];

/// What the lowering knows about the module besides the unit: a function of
/// the module's own AST (§2.3, §2.6).
pub struct ModuleContext {
    pub file: String,
    /// every name declared at module level
    pub names: HashSet<String>,
    /// the unit is for a run with a deadline: every turn of a loop is a point
    /// where the run can be stopped (`cancel.point`)
    pub checked: bool,
}

impl ModuleContext {
    pub fn of(file: &str, program: &[Stmt]) -> Self {
        let mut names = HashSet::new();
        for s in program {
            match s {
                Stmt::Let { name, .. } | Stmt::FnDecl { name, .. } => {
                    names.insert(name.clone());
                }
                Stmt::LetList { names: ns, .. } => names.extend(ns.iter().cloned()),
                _ => {}
            }
        }
        ModuleContext { file: file.to_string(), names, checked: false }
    }

    fn is_native(&self, name: &str) -> bool {
        NATIVES.contains(&name) && !self.names.contains(name)
    }
}

/// A module lowered whole: its units, and the ones to run, in order (the
/// segments of top-level code and, with `osr`, its top-level loops).
pub struct Program {
    pub group: Group,
    pub top: Vec<usize>,
}

struct Lowerer<'m> {
    ctx: &'m ModuleContext,
    units: Vec<Option<Unit>>,
    /// bindings of the outside that cannot change (a function the runtime hands over)
    outer: Vec<(String, Outer)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum VarKind {
    Ssa(ValueId),
    /// a captured local that is assigned: the value is its cell
    Cell(ValueId),
}

struct Var {
    name: String,
    kind: VarKind,
}

#[derive(Clone)]
struct LoopCtx {
    cont: usize,
    exit: usize,
    carried: Vec<usize>,
    has_break: bool,
}

type Pred = (Option<usize>, Vec<VarKind>, Option<ValueId>);

struct Fx<'a, 'm> {
    lw: &'a mut Lowerer<'m>,
    d: Draft,
    vars: Vec<Var>,
    scopes: Vec<usize>,
    cur: Option<usize>,
    line: u32,
    cells: HashSet<String>,
    loops: Vec<LoopCtx>,
    /// top-level code: declarations of the outermost scope are module bindings
    main: bool,
    /// `return` and `?` are not allowed (top-level code, a loop unit)
    no_return: bool,
    nested: usize,
    /// bindings of the outside that cannot change (a loop the runtime hands over)
    consts: Vec<(String, Outer)>,
    /// the variables the outermost loop of the unit carries, in the order of its header's arguments
    outer_carried: Option<Vec<String>>,
    /// the snapshot whose elements the next `for` walks (`for x in list`)
    for_elem: Option<ValueId>,
    /// the unit states what its loop's variables are at each op that may fail
    /// for good (a frame state, §16.5): a loop the runtime hands over
    frames: bool,
    /// those variables, while the body of the unit's loop is lowered
    frame_vars: Option<Vec<usize>>,
    /// inside a loop's condition or step: no frame state (the line the
    /// interpreter would report there is not known when the unit is made)
    no_state: u32,
    /// the declared type of the function's result
    ret_ty: Option<fogu_core::runtime::ast::TypeExpr>,
}

fn unsupported<T>(what: impl Into<String>, line: u32) -> Result<T, Unsupported> {
    Err(Unsupported { construct: what.into(), line })
}

fn is_loop(s: &Stmt) -> bool {
    matches!(s, Stmt::While { .. } | Stmt::For { .. })
}

/// The whole module, as the reference evaluator runs it.
pub fn lower_module(program: &[Stmt], ctx: &ModuleContext, osr: bool) -> Result<Program, Unsupported> {
    let mut lw = Lowerer { ctx, units: Vec::new(), outer: Vec::new() };
    let mut top = Vec::new();
    let mut declared: Vec<String> = Vec::new();
    let (mut start, mut line, mut seg) = (0usize, 0u32, 0usize);
    for (i, s) in program.iter().enumerate() {
        match s {
            Stmt::Line(l) => line = *l,
            Stmt::Let { name, .. } => declared.push(name.clone()),
            Stmt::LetList { names, .. } => declared.extend(names.iter().cloned()),
            _ => {}
        }
        if osr && is_loop(s) && scan::simple_loop(s, &|n| ctx.is_native(n)) {
            if start < i {
                top.push(lw.main(&program[start..i], seg)?);
                seg += 1;
            }
            top.push(lw.loop_unit(s, line, &declared)?);
            start = i + 1;
        }
    }
    if start < program.len() {
        top.push(lw.main(&program[start..], seg)?);
    }
    Ok(Program { group: lw.group(), top })
}

/// One function declared at module level, and the functions nested in it.
pub fn lower_function(program: &[Stmt], name: &str, ctx: &ModuleContext) -> Result<Group, Unsupported> {
    let mut lw = Lowerer { ctx, units: Vec::new(), outer: Vec::new() };
    for s in program {
        if let Stmt::FnDecl { name: n, params, body } = s {
            if n == name {
                lw.function(name, params, body, &[], 0)?;
                return Ok(lw.group());
            }
        }
    }
    unsupported(format!("no function '{}' at module level", name), 0)
}

/// A function given by its parameters and body (what the runtime holds of it),
/// and the functions nested in it.
pub fn lower_body(name: &str, params: &[String], body: &[Stmt], ctx: &ModuleContext) -> Result<Group, Unsupported> {
    lower_body_with(name, params, body, ctx, &[])
}

/// [`lower_body`], with the bindings of the outside that cannot change and
/// hold a number or a bool: the function reads them as constants.
pub fn lower_body_with(name: &str, params: &[String], body: &[Stmt], ctx: &ModuleContext, consts: &[(String, Outer)]) -> Result<Group, Unsupported> {
    let mut lw = Lowerer { ctx, units: Vec::new(), outer: Vec::new() };
    lw.outer = consts.to_vec();
    lw.function(name, params, body, &[], 0)?;
    Ok(lw.group())
}

/// A loop as the runtime's JIT sees it when it becomes hot.
pub enum RuntimeLoop<'a> {
    While { cond: &'a Expr, body: &'a Stmt },
    /// `for var in lo..hi`: the bounds are already numbers (two more parameters)
    For { var: &'a str, body: &'a Stmt },
    /// `for var in list`: a snapshot of the list and its length (two more parameters)
    ForList { var: &'a str, body: &'a Stmt },
}

/// A constant the loop reads from outside: a binding that cannot change.
#[derive(Clone, Debug)]
pub enum Outer {
    Int(i64),
    Float(f64),
    Bool(bool),
}

/// A hot loop, as a loop unit whose parameters are the runtime's slots (then
/// the bounds of a `for`) and whose results are the slots it assigns, in the
/// order of the loop header's arguments (`Unit::live_out`).
pub fn lower_runtime_loop(kind: &RuntimeLoop, slots: &[String], consts: &[(String, Outer)], ctx: &ModuleContext) -> Result<Group, Unsupported> {
    let mut lw = Lowerer { ctx, units: Vec::new(), outer: Vec::new() };
    lw.units.push(None);
    let mut d = Draft::new("loop", UnitKind::Loop, Dialect::Core, &ctx.file);
    let mut fx = Fx::new(&mut lw, std::mem::replace(&mut d, Draft::new("", UnitKind::Loop, Dialect::Core, "")));
    fx.no_return = true;
    // (until a statement of the body gives a line: the loop's own, which the runtime knows)
    fx.line = LINE_OUTER;
    fx.consts = consts.to_vec();
    fx.frames = true;
    for n in slots {
        let v = fx.d.value(Ty::Any, Origin::Param);
        fx.d.params.push(v);
        fx.d.n_params += 1;
        let ni = fx.d.name(n);
        fx.d.live_in.push(ni);
        fx.vars.push(Var { name: n.clone(), kind: VarKind::Ssa(v) });
    }
    match kind {
        RuntimeLoop::While { cond, body } => fx.while_loop(cond, body)?,
        RuntimeLoop::For { var, body } => {
            let bound = |fx: &mut Fx, name: &str| {
                let v = fx.d.value(Ty::Int, Origin::Param);
                fx.d.params.push(v);
                fx.d.n_params += 1;
                let ni = fx.d.name(name);
                fx.d.live_in.push(ni);
                v
            };
            let lo = bound(&mut fx, "<lo>");
            let hi = bound(&mut fx, "<hi>");
            fx.for_values(var, lo, hi, body)?;
        }
        RuntimeLoop::ForList { var, body } => {
            let items = fx.d.value(Ty::Any, Origin::Param);
            fx.d.params.push(items);
            let len = fx.d.value(Ty::Int, Origin::Param);
            fx.d.params.push(len);
            fx.d.n_params += 2;
            for n in ["<items>", "<len>"] {
                let ni = fx.d.name(n);
                fx.d.live_in.push(ni);
            }
            // the index runs over the snapshot; the variable is its element
            let k = fx.d.konst(Const::Int(0));
            let zero = fx.emit(Kind::Core(Core::ConstInt), k, NONE, Vec::new(), &[Ty::Int]);
            fx.for_elem = Some(items);
            fx.for_values(var, zero, len, body)?;
        }
    }
    let carried = fx.outer_carried.clone().unwrap_or_default();
    if let Some(b) = fx.cur {
        let mut op = DOp::new(Kind::Cf(Cf::Ret), fx.line);
        for n in &carried {
            op.wide.push(fx.read(n));
        }
        fx.d.blocks[b].ops.push(op);
    }
    for n in &carried {
        let ni = fx.d.name(n);
        fx.d.live_out.push(ni);
    }
    fx.d.results = vec![Ty::Any; carried.len()];
    let (u, _) = fx.d.finish();
    lw.units[0] = Some(u);
    Ok(lw.group())
}

/// The `nth` loop written at module level (0-based), as a loop unit.
pub fn lower_loop(program: &[Stmt], nth: usize, ctx: &ModuleContext) -> Result<Group, Unsupported> {
    let mut lw = Lowerer { ctx, units: Vec::new(), outer: Vec::new() };
    let mut declared: Vec<String> = Vec::new();
    let (mut line, mut seen) = (0u32, 0usize);
    for s in program {
        match s {
            Stmt::Line(l) => line = *l,
            Stmt::Let { name, .. } => declared.push(name.clone()),
            Stmt::LetList { names, .. } => declared.extend(names.iter().cloned()),
            _ => {}
        }
        if is_loop(s) {
            if seen == nth {
                if !scan::simple_loop(s, &|n| ctx.is_native(n)) {
                    return unsupported("a loop unit that calls a function, makes one or defers", line);
                }
                lw.loop_unit(s, line, &declared)?;
                return Ok(lw.group());
            }
            seen += 1;
        }
    }
    unsupported(format!("no loop number {} at module level", nth), 0)
}

impl<'m> Lowerer<'m> {
    fn group(self) -> Group {
        Group { units: self.units.into_iter().map(|u| u.expect("a unit that was never finished")).collect() }
    }

    fn cells_of(body: &[Stmt]) -> HashSet<String> {
        let assigned = scan::assigned_names(body);
        scan::captured_names(body).into_iter().filter(|n| assigned.contains(n)).collect()
    }

    /// A segment of top-level code.
    fn main(&mut self, stmts: &[Stmt], seg: usize) -> Result<usize, Unsupported> {
        let idx = self.units.len();
        self.units.push(None);
        let name = if seg == 0 { "main".to_string() } else { format!("main.{}", seg) };
        let d = Draft::new(&name, UnitKind::Function, Dialect::Core, &self.ctx.file);
        let mut fx = Fx::new(self, d);
        fx.main = true;
        fx.no_return = true;
        fx.cells = Self::cells_of(stmts);
        fx.d.results = vec![Ty::Any];
        fx.stmts(stmts)?;
        fx.ret_nil();
        let (u, _) = fx.d.finish();
        self.units[idx] = Some(u);
        Ok(idx)
    }

    fn function(&mut self, name: &str, params: &[String], body: &[Stmt], captures: &[(String, bool)], line: u32) -> Result<usize, Unsupported> {
        if params.iter().any(|p| p.starts_with("...")) {
            return unsupported("variadic parameters", line);
        }
        let idx = self.units.len();
        self.units.push(None);
        let d = Draft::new(name, UnitKind::Function, Dialect::Core, &self.ctx.file);
        let mut fx = Fx::new(self, d);
        fx.consts = fx.lw.outer.clone();
        // (a function the runtime hands over: until a statement gives a line, the
        // line is the caller's — an error before the first statement is reported there)
        fx.line = if line == 0 { LINE_OUTER } else { line };
        fx.cells = Self::cells_of(body);
        fx.d.results = vec![Ty::Any];
        for _ in params {
            let v = fx.d.value(Ty::Any, Origin::Param);
            fx.d.params.push(v);
            fx.d.n_params += 1;
        }
        for (_, is_cell) in captures {
            let v = fx.d.value(if *is_cell { Ty::Cell } else { Ty::Any }, Origin::Capture);
            fx.d.params.push(v);
            fx.d.n_captures += 1;
        }
        // captures first, so a parameter of the same name hides them
        for (i, (n, is_cell)) in captures.iter().enumerate() {
            let v = fx.d.params[params.len() + i];
            fx.vars.push(Var { name: n.clone(), kind: if *is_cell { VarKind::Cell(v) } else { VarKind::Ssa(v) } });
        }
        for (i, p) in params.iter().enumerate() {
            let v = fx.d.params[i];
            fx.declare(p, v);
        }
        fx.stmts(body)?;
        fx.ret_nil();
        let (u, _) = fx.d.finish();
        self.units[idx] = Some(u);
        Ok(idx)
    }

    /// A loop written at module level, with the module variables it uses as
    /// parameters and the ones it assigns as results (the JIT's slots).
    fn loop_unit(&mut self, s: &Stmt, line: u32, module_vars: &[String]) -> Result<usize, Unsupported> {
        let idx = self.units.len();
        self.units.push(None);
        let (free, assigned) = scan::free_names(&[], std::slice::from_ref(s));
        let live_in: Vec<String> = free.into_iter().filter(|n| module_vars.contains(n)).collect();
        let live_out: Vec<String> = live_in.iter().filter(|n| assigned.contains(n)).cloned().collect();
        let name = format!("{}:{}", self.ctx.file.rsplit('/').next().unwrap_or(&self.ctx.file), line);
        let mut d = Draft::new(&name, UnitKind::Loop, Dialect::Core, &self.ctx.file);
        d.results = vec![Ty::Any; live_out.len()];
        let mut fx = Fx::new(self, d);
        fx.no_return = true;
        fx.line = line;
        for n in &live_in {
            let v = fx.d.value(Ty::Any, Origin::Param);
            fx.d.params.push(v);
            fx.d.n_params += 1;
            let ni = fx.d.name(n);
            fx.d.live_in.push(ni);
            fx.vars.push(Var { name: n.clone(), kind: VarKind::Ssa(v) });
        }
        for n in &live_out {
            let ni = fx.d.name(n);
            fx.d.live_out.push(ni);
        }
        fx.stmt(s)?;
        if let Some(b) = fx.cur {
            let mut op = DOp::new(Kind::Cf(Cf::Ret), fx.line);
            for n in &live_out {
                op.wide.push(fx.read(n));
            }
            fx.d.blocks[b].ops.push(op);
        }
        let (u, _) = fx.d.finish();
        self.units[idx] = Some(u);
        Ok(idx)
    }
}

impl<'a, 'm> Fx<'a, 'm> {
    fn new(lw: &'a mut Lowerer<'m>, mut d: Draft) -> Self {
        let entry = d.block();
        Fx { lw, d, vars: Vec::new(), scopes: Vec::new(), cur: Some(entry), line: 0, cells: HashSet::new(), loops: Vec::new(), main: false, no_return: false, nested: 0, consts: Vec::new(), outer_carried: None, for_elem: None, frames: false, frame_vars: None, no_state: 0, ret_ty: None }
    }

    // ---------- emitting ----------

    fn push(&mut self, op: DOp) {
        let b = self.cur.expect("an op emitted in dead code");
        self.d.blocks[b].ops.push(op);
    }

    fn emit(&mut self, kind: Kind, a: u32, b: u32, wide: Vec<u32>, tys: &[Ty]) -> ValueId {
        let mut op = DOp::new(kind, self.line);
        op.a = a;
        op.b = b;
        op.wide = wide;
        op.res = tys.iter().map(|t| self.d.value(*t, Origin::Result)).collect();
        // an op that may fail for good, in the loop of the unit: the loop's variables as they are here
        if self.no_state == 0 && crate::num::may_stop(kind) {
            if let Some(vars) = &self.frame_vars {
                op.stops = true;
                op.state = self.values_of(vars);
            }
        }
        let first = op.res.first().copied().unwrap_or(NONE);
        self.push(op);
        first
    }

    fn terminate(&mut self, kind: Kind, a: u32, wide: Vec<u32>, succs: Vec<DSucc>) {
        let mut op = DOp::new(kind, self.line);
        op.a = a;
        op.wide = wide;
        op.succs = succs;
        // a terminator that fails for good, in the loop of the unit: the loop's variables as they are here
        if self.no_state == 0 && crate::num::may_stop(kind) {
            if let Some(vars) = &self.frame_vars {
                op.stops = true;
                op.state = self.values_of(vars);
            }
        }
        self.push(op);
        self.cur = None;
    }

    fn br(&mut self, block: usize, args: Vec<ValueId>) {
        self.terminate(Kind::Cf(Cf::Br), NONE, Vec::new(), vec![DSucc { block, args }]);
    }

    /// The value under a type annotation: an op named by the annotation, whose
    /// type, place and name are kept beside the unit's names (`Unit::side`).
    fn annot(&mut self, v: ValueId, ty: &fogu_core::runtime::ast::TypeExpr, site: u8, name: &str) -> ValueId {
        let label = match site {
            0 => format!("{}: {}", name, ty),
            1 => format!("parameter {}: {}", name, ty),
            _ => format!("result of {}: {}", name, ty),
        };
        let n = self.d.name(&label);
        if !self.d.side.iter().any(|(i, _)| *i == n) {
            self.d.side.push((n, Side::Annot { ty: ty.clone(), site, name: name.to_string() }));
        }
        self.emit(Kind::Core(Core::Annot), n, v, Vec::new(), &[Ty::Any])
    }

    /// The start of a turn of a loop, where a run with a deadline can be stopped.
    fn cancel_point(&mut self) {
        if self.lw.ctx.checked {
            self.emit(Kind::Core(Core::CancelPoint), NONE, NONE, Vec::new(), &[]);
        }
    }

    fn nil(&mut self) -> ValueId {
        self.emit(Kind::Core(Core::ConstNil), 0, NONE, Vec::new(), &[Ty::Nil])
    }

    fn ret_nil(&mut self) {
        if self.cur.is_some() {
            let v = self.nil();
            self.terminate(Kind::Cf(Cf::Ret), NONE, vec![v], Vec::new());
        }
    }

    fn ty(&self, v: ValueId) -> Ty {
        self.d.values[v as usize].ty
    }

    // ---------- variables ----------

    fn lookup(&self, name: &str) -> Option<usize> {
        self.vars.iter().rposition(|v| v.name == name)
    }

    fn read(&mut self, name: &str) -> ValueId {
        match self.lookup(name).map(|i| self.vars[i].kind) {
            Some(VarKind::Ssa(v)) => v,
            Some(VarKind::Cell(c)) => self.emit(Kind::Core(Core::CellGet), c, NONE, Vec::new(), &[Ty::Any]),
            None => {
                if let Some((_, c)) = self.consts.iter().find(|(n, _)| n == name).cloned() {
                    return match c {
                        Outer::Int(n) => {
                            let k = self.d.konst(Const::Int(n));
                            self.emit(Kind::Core(Core::ConstInt), k, NONE, Vec::new(), &[Ty::Int])
                        }
                        Outer::Float(x) => {
                            let k = self.d.konst(Const::Float(x));
                            self.emit(Kind::Core(Core::ConstFloat), k, NONE, Vec::new(), &[Ty::Float])
                        }
                        Outer::Bool(b) => self.emit(Kind::Core(Core::ConstBool), b as u32, NONE, Vec::new(), &[Ty::Bool]),
                    };
                }
                let n = self.d.name(name);
                self.emit(Kind::Core(Core::GlobalGet), n, NONE, Vec::new(), &[Ty::Any])
            }
        }
    }

    fn declare(&mut self, name: &str, value: ValueId) {
        if self.main && self.scopes.is_empty() {
            let n = self.d.name(name);
            self.emit(Kind::Core(Core::GlobalSet), n, value, Vec::new(), &[]);
        } else if self.cells.contains(name) {
            let c = self.emit(Kind::Core(Core::CellNew), value, NONE, Vec::new(), &[Ty::Cell]);
            self.vars.push(Var { name: name.to_string(), kind: VarKind::Cell(c) });
        } else {
            self.vars.push(Var { name: name.to_string(), kind: VarKind::Ssa(value) });
        }
    }

    fn assign(&mut self, name: &str, value: ValueId) {
        match self.lookup(name) {
            Some(i) => match self.vars[i].kind {
                VarKind::Ssa(_) => self.vars[i].kind = VarKind::Ssa(value),
                VarKind::Cell(c) => {
                    self.emit(Kind::Core(Core::CellSet), c, value, Vec::new(), &[]);
                }
            },
            None => {
                let n = self.d.name(name);
                self.emit(Kind::Core(Core::GlobalSet), n, value, Vec::new(), &[]);
            }
        }
    }

    fn snap(&self) -> Vec<VarKind> {
        self.vars.iter().map(|v| v.kind).collect()
    }

    fn restore(&mut self, s: &[VarKind]) {
        for (v, k) in self.vars.iter_mut().zip(s) {
            v.kind = *k;
        }
    }

    fn values_of(&self, vars: &[usize]) -> Vec<ValueId> {
        vars.iter()
            .map(|i| match self.vars[*i].kind {
                VarKind::Ssa(v) => v,
                VarKind::Cell(c) => c,
            })
            .collect()
    }

    /// Joins the ends of several paths: one block whose arguments are the
    /// variables (and the value, if any) that differ between them.
    fn merge(&mut self, preds: Vec<Pred>) -> Option<ValueId> {
        let live: Vec<&Pred> = preds.iter().filter(|p| p.0.is_some()).collect();
        match live.len() {
            0 => {
                self.cur = None;
                if let Some(p) = preds.first() {
                    let s = p.1.clone();
                    self.restore(&s);
                }
                None
            }
            1 => {
                let (b, s, v) = (live[0].0, live[0].1.clone(), live[0].2);
                self.cur = b;
                self.restore(&s);
                v
            }
            _ => {
                let m = self.d.block();
                let n = live[0].1.len();
                let differ: Vec<usize> = (0..n).filter(|i| live.iter().any(|p| p.1[*i] != live[0].1[*i])).collect();
                let common = |fx: &Self, vals: &[ValueId]| -> Ty {
                    let t = fx.ty(vals[0]);
                    if vals.iter().all(|v| fx.ty(*v) == t) { t } else { Ty::Any }
                };
                let has_value = live[0].2.is_some();
                let mut out_value = None;
                if has_value {
                    let vals: Vec<ValueId> = live.iter().map(|p| p.2.unwrap()).collect();
                    let t = common(self, &vals);
                    out_value = Some(self.d.block_arg(m, t));
                }
                let mut merged: Vec<(usize, ValueId)> = Vec::new();
                for i in &differ {
                    let vals: Vec<ValueId> = live
                        .iter()
                        .map(|p| match p.1[*i] {
                            VarKind::Ssa(v) | VarKind::Cell(v) => v,
                        })
                        .collect();
                    let t = common(self, &vals);
                    merged.push((*i, self.d.block_arg(m, t)));
                }
                let line = self.line;
                let edges: Vec<(usize, Vec<ValueId>)> = live
                    .iter()
                    .map(|p| {
                        let mut args: Vec<ValueId> = Vec::new();
                        if let Some(v) = p.2 {
                            args.push(v);
                        }
                        for i in &differ {
                            match p.1[*i] {
                                VarKind::Ssa(v) | VarKind::Cell(v) => args.push(v),
                            }
                        }
                        (p.0.unwrap(), args)
                    })
                    .collect();
                for (b, args) in edges {
                    let mut op = DOp::new(Kind::Cf(Cf::Br), line);
                    op.succs = vec![DSucc { block: m, args }];
                    self.d.blocks[b].ops.push(op);
                }
                let s = live[0].1.clone();
                self.restore(&s);
                for (i, v) in merged {
                    self.vars[i].kind = VarKind::Ssa(v);
                }
                self.cur = Some(m);
                out_value
            }
        }
    }

    // ---------- statements ----------

    fn stmts(&mut self, list: &[Stmt]) -> Result<(), Unsupported> {
        for s in list {
            self.stmt(s)?;
        }
        Ok(())
    }

    fn scoped(&mut self, s: &Stmt) -> Result<(), Unsupported> {
        self.scopes.push(self.vars.len());
        let r = match s {
            Stmt::Block(b) => self.stmts(b),
            other => self.stmt(other),
        };
        let mark = self.scopes.pop().unwrap();
        self.vars.truncate(mark);
        r
    }

    fn stmt(&mut self, s: &Stmt) -> Result<(), Unsupported> {
        if let Stmt::Line(l) = s {
            self.line = *l;
            return Ok(());
        }
        // §8.1: nothing is emitted after a terminator
        if self.cur.is_none() {
            return Ok(());
        }
        match s {
            Stmt::Let { name, init, ty, .. } => {
                let mut v = self.expr(init)?;
                if let Some(ty) = ty {
                    v = self.annot(v, ty, 0, name);
                }
                self.declare(name, v);
            }
            Stmt::LetList { names, init, .. } => {
                if matches!(init, Expr::List(_)) {
                    return unsupported("destructuring a list literal", self.line);
                }
                if names.len() > 255 {
                    return unsupported("destructuring into more than 255 names", self.line);
                }
                let t = self.expr(init)?;
                let mut op = DOp::new(Kind::Core(Core::Unpack), self.line);
                op.a = t;
                op.b = names.len() as u32;
                op.res = names.iter().map(|_| self.d.value(Ty::Any, Origin::Result)).collect();
                let res = op.res.clone();
                self.push(op);
                for (n, v) in names.iter().zip(res) {
                    self.declare(n, v);
                }
            }
            Stmt::Expr(e) => {
                self.expr(e)?;
            }
            Stmt::Block(_) => self.scoped(s)?,
            Stmt::If { cond, then_branch, else_branch } => {
                let c = self.cond(cond)?;
                let (t, e) = (self.d.block(), self.d.block());
                self.terminate(Kind::Cf(Cf::CondBr), c, Vec::new(), vec![DSucc { block: t, args: Vec::new() }, DSucc { block: e, args: Vec::new() }]);
                let s0 = self.snap();
                self.cur = Some(t);
                self.scoped(then_branch)?;
                let end_t: Pred = (self.cur, self.snap(), None);
                self.restore(&s0);
                self.cur = Some(e);
                if let Some(eb) = else_branch {
                    self.scoped(eb)?;
                }
                let end_e: Pred = (self.cur, self.snap(), None);
                self.merge(vec![end_t, end_e]);
            }
            Stmt::While { cond, body, .. } => self.while_loop(cond, body)?,
            Stmt::For { var, var2, iter, body, .. } => {
                let Expr::Range { start, end } = iter else {
                    return unsupported("'for' over anything but a range", self.line);
                };
                if var2.is_some() {
                    return unsupported("'for' with two variables", self.line);
                }
                self.for_range(var, start, end, body)?;
            }
            Stmt::Break | Stmt::Continue => {
                let Some(l) = self.loops.last().cloned() else {
                    return unsupported("'break' or 'continue' outside a loop", self.line);
                };
                let args = self.values_of(&l.carried);
                if matches!(s, Stmt::Break) {
                    self.br(l.exit, if l.has_break { args } else { Vec::new() });
                } else {
                    self.br(l.cont, args);
                }
            }
            Stmt::Return(e) => {
                if self.no_return {
                    return unsupported("'return' outside a function", self.line);
                }
                let mut v = match e {
                    None => self.nil(),
                    Some(e) => self.expr(e)?,
                };
                if let Some(ty) = self.ret_ty.clone() {
                    let name = self.d.name.clone();
                    v = self.annot(v, &ty, 2, &name);
                }
                self.terminate(Kind::Cf(Cf::Ret), NONE, vec![v], Vec::new());
            }
            Stmt::FnDecl { name, params, body } => {
                let global = self.main && self.scopes.is_empty();
                let v = self.closure(Some(name), params, body, global)?;
                self.declare(name, v);
            }
            Stmt::Deferring(body) => {
                self.d.defers = true;
                self.scopes.push(self.vars.len());
                let r = self.stmts(body);
                let mark = self.scopes.pop().unwrap();
                self.vars.truncate(mark);
                r?;
            }
            Stmt::Defer(call) => self.defer(call)?,
            // a parameter under its annotation: the name is that value from here on
            Stmt::CheckType { name, ty } => {
                let v = self.read(name);
                let a = self.annot(v, ty, 1, name);
                self.assign(name, a);
            }
            // (each `return` of the function goes under it)
            Stmt::ReturnType(ty) => self.ret_ty = Some(ty.clone()),
            Stmt::Struct(_) => return unsupported("struct", self.line),
            Stmt::Interface(_) => return unsupported("interface", self.line),
            Stmt::Import { .. } | Stmt::Export(_) => return unsupported("import / export", self.line),
            Stmt::Select { .. } => return unsupported("select", self.line),
            Stmt::MatchStmt { subject, arms } => {
                self.match_arms(subject, arms, false)?;
            }
            Stmt::SendStmt { .. } => return unsupported("channel send", self.line),
            Stmt::Line(_) => {}
        }
        Ok(())
    }

    /// The outer variables a loop assigns (they go around it as block arguments).
    fn carried(&self, body: &Stmt, cond: Option<&Expr>) -> Vec<usize> {
        let mut names: Vec<String> = Vec::new();
        let mut f = |ev: Ev<'_>| {
            if let Ev::Assign(n) = ev {
                if !names.iter().any(|x| x == n) {
                    names.push(n.to_string());
                }
            }
        };
        scan::stmt(body, &mut f);
        if let Some(c) = cond {
            scan::expr(c, &mut f);
        }
        let mut out: Vec<usize> = Vec::new();
        for n in names {
            if let Some(i) = self.lookup(&n) {
                if matches!(self.vars[i].kind, VarKind::Ssa(_)) && !out.contains(&i) {
                    out.push(i);
                }
            }
        }
        out
    }

    fn while_loop(&mut self, cond: &Expr, body: &Stmt) -> Result<(), Unsupported> {
        let carried = self.carried(body, Some(cond));
        let outermost = self.loops.is_empty() && self.outer_carried.is_none();
        if outermost {
            self.outer_carried = Some(carried.iter().map(|i| self.vars[*i].name.clone()).collect());
            self.frame_vars = self.frames.then(|| carried.clone());
        }
        let has_break = scan::has_break(body);
        let header = self.d.block();
        let args: Vec<ValueId> = carried.iter().map(|_| self.d.block_arg(header, Ty::Any)).collect();
        let entry = self.values_of(&carried);
        self.br(header, entry);
        self.cur = Some(header);
        for (i, a) in carried.iter().zip(&args) {
            self.vars[*i].kind = VarKind::Ssa(*a);
        }
        self.no_state += 1;
        let c = self.cond(cond);
        self.no_state -= 1;
        let c = c?;
        let (body_b, exit) = (self.d.block(), self.d.block());
        let exit_args: Vec<ValueId> = if has_break { carried.iter().map(|_| self.d.block_arg(exit, Ty::Any)).collect() } else { Vec::new() };
        let at_exit = self.snap();
        let leaving = if has_break { self.values_of(&carried) } else { Vec::new() };
        self.terminate(Kind::Cf(Cf::CondBr), c, Vec::new(), vec![DSucc { block: body_b, args: Vec::new() }, DSucc { block: exit, args: leaving }]);
        self.loops.push(LoopCtx { cont: header, exit, carried: carried.clone(), has_break });
        self.cur = Some(body_b);
        self.cancel_point();
        self.scoped(body)?;
        if self.cur.is_some() {
            let back = self.values_of(&carried);
            self.br(header, back);
        }
        self.loops.pop();
        if outermost {
            self.frame_vars = None;
        }
        self.restore(&at_exit);
        self.cur = Some(exit);
        for (i, a) in carried.iter().zip(&exit_args) {
            self.vars[*i].kind = VarKind::Ssa(*a);
        }
        Ok(())
    }

    fn for_range(&mut self, var: &str, start: &Expr, end: &Expr, body: &Stmt) -> Result<(), Unsupported> {
        let s = self.expr(start)?;
        let e = self.expr(end)?;
        // the bounds, once: two ints, or the interpreter's error
        let mut op = DOp::new(Kind::Core(Core::RangeBounds), self.line);
        op.a = s;
        op.b = e;
        op.res = vec![self.d.value(Ty::Int, Origin::Result), self.d.value(Ty::Int, Origin::Result)];
        let (lo, hi) = (op.res[0], op.res[1]);
        self.push(op);
        self.for_values(var, lo, hi, body)
    }

    /// `for var in lo..hi` with the bounds already values of the unit.
    fn for_values(&mut self, var: &str, lo: ValueId, hi: ValueId, body: &Stmt) -> Result<(), Unsupported> {
        let carried = self.carried(body, None);
        let outermost = self.loops.is_empty() && self.outer_carried.is_none();
        if outermost {
            self.outer_carried = Some(carried.iter().map(|i| self.vars[*i].name.clone()).collect());
            self.frame_vars = self.frames.then(|| carried.clone());
        }
        let has_break = scan::has_break(body);
        let header = self.d.block();
        let counter = self.d.block_arg(header, Ty::Int);
        let args: Vec<ValueId> = carried.iter().map(|_| self.d.block_arg(header, Ty::Any)).collect();
        let mut entry = vec![lo];
        entry.extend(self.values_of(&carried));
        self.br(header, entry);
        self.cur = Some(header);
        for (i, a) in carried.iter().zip(&args) {
            self.vars[*i].kind = VarKind::Ssa(*a);
        }
        let c = self.emit(Kind::Core(Core::Lt), counter, hi, Vec::new(), &[Ty::Bool]);
        let (body_b, exit, latch) = (self.d.block(), self.d.block(), self.d.block());
        let exit_args: Vec<ValueId> = if has_break { carried.iter().map(|_| self.d.block_arg(exit, Ty::Any)).collect() } else { Vec::new() };
        let latch_args: Vec<ValueId> = carried.iter().map(|_| self.d.block_arg(latch, Ty::Any)).collect();
        let at_exit = self.snap();
        let leaving = if has_break { self.values_of(&carried) } else { Vec::new() };
        self.terminate(Kind::Cf(Cf::CondBr), c, Vec::new(), vec![DSucc { block: body_b, args: Vec::new() }, DSucc { block: exit, args: leaving }]);

        self.loops.push(LoopCtx { cont: latch, exit, carried: carried.clone(), has_break });
        self.cur = Some(body_b);
        self.cancel_point();
        // a fresh binding of the variable in every iteration
        self.scopes.push(self.vars.len());
        let item = match self.for_elem.take() {
            Some(items) => self.emit(Kind::Core(Core::Elem), items, counter, Vec::new(), &[Ty::Any]),
            None => counter,
        };
        self.declare(var, item);
        let r = self.scoped(body);
        let mark = self.scopes.pop().unwrap();
        self.vars.truncate(mark);
        r?;
        if self.cur.is_some() {
            let on = self.values_of(&carried);
            self.br(latch, on);
        }
        self.loops.pop();

        // the next iteration
        self.cur = Some(latch);
        let k = self.d.konst(Const::Int(1));
        let one = self.emit(Kind::Core(Core::ConstInt), k, NONE, Vec::new(), &[Ty::Int]);
        self.no_state += 1;
        let next = self.emit(Kind::Core(Core::Add), counter, one, Vec::new(), &[Ty::Int]);
        self.no_state -= 1;
        let mut back = vec![next];
        back.extend(latch_args.iter().copied());
        self.br(header, back);
        if outermost {
            self.frame_vars = None;
        }

        self.restore(&at_exit);
        self.cur = Some(exit);
        for (i, a) in carried.iter().zip(&exit_args) {
            self.vars[*i].kind = VarKind::Ssa(*a);
        }
        Ok(())
    }

    fn defer(&mut self, call: &Expr) -> Result<(), Unsupported> {
        if !self.d.defers {
            return unsupported("'defer' outside a function", self.line);
        }
        let Expr::Call { callee, args } = call else {
            return unsupported("'defer' without a call", self.line);
        };
        let (kind, mut wide) = match &**callee {
            Expr::Access { target, field } => {
                let recv = self.expr(target)?;
                (Core::DeferPushMethod, vec![self.d.name(field), recv])
            }
            other => (Core::DeferPush, vec![self.expr(other)?]),
        };
        for a in args {
            wide.push(self.expr(a)?);
        }
        self.emit(Kind::Core(kind), NONE, NONE, wide, &[]);
        Ok(())
    }

    fn closure(&mut self, name: Option<&str>, params: &[String], body: &[Stmt], global: bool) -> Result<ValueId, Unsupported> {
        let (free, _) = scan::free_names(params, body);
        if let Some(n) = name {
            if !global && free.iter().any(|f| f == n) && self.lookup(n).is_none() {
                return unsupported("a nested function that calls itself", self.line);
            }
        }
        let mut spec: Vec<(String, bool)> = Vec::new();
        let mut vals: Vec<ValueId> = Vec::new();
        for f in &free {
            if let Some(i) = self.lookup(f) {
                match self.vars[i].kind {
                    VarKind::Ssa(v) => {
                        spec.push((f.clone(), false));
                        vals.push(v);
                    }
                    VarKind::Cell(c) => {
                        spec.push((f.clone(), true));
                        vals.push(c);
                    }
                }
            }
        }
        let unit_name = match name {
            Some(n) if global => n.to_string(),
            _ => {
                let n = format!("{}.{}", self.d.name, self.nested);
                self.nested += 1;
                n
            }
        };
        let line = self.line;
        let idx = self.lw.function(&unit_name, params, body, &spec, line)?;
        let mut wide = vec![idx as u32];
        wide.extend(vals);
        Ok(self.emit(Kind::Core(Core::Closure), NONE, NONE, wide, &[Ty::Fn]))
    }

    // ---------- expressions ----------

    /// A condition: a `bool` (`truthy` unless the value already is one).
    fn cond(&mut self, e: &Expr) -> Result<ValueId, Unsupported> {
        let v = self.expr(e)?;
        Ok(if self.ty(v) == Ty::Bool { v } else { self.emit(Kind::Core(Core::Truthy), v, NONE, Vec::new(), &[Ty::Bool]) })
    }

    fn expr(&mut self, e: &Expr) -> Result<ValueId, Unsupported> {
        Ok(match e {
            Expr::Int(n) => {
                let k = self.d.konst(Const::Int(*n));
                self.emit(Kind::Core(Core::ConstInt), k, NONE, Vec::new(), &[Ty::Int])
            }
            Expr::Float(x) => {
                let k = self.d.konst(Const::Float(*x));
                self.emit(Kind::Core(Core::ConstFloat), k, NONE, Vec::new(), &[Ty::Float])
            }
            Expr::Bool(b) => self.emit(Kind::Core(Core::ConstBool), *b as u32, NONE, Vec::new(), &[Ty::Bool]),
            Expr::Nil => self.nil(),
            Expr::Str(s) => {
                let k = self.d.konst(Const::Str(s.to_string().into()));
                self.emit(Kind::Core(Core::ConstStr), k, NONE, Vec::new(), &[Ty::Str])
            }
            Expr::Ident(n) => self.read(n.as_str()),
            Expr::Tuple(es) => {
                let mut wide = Vec::with_capacity(es.len());
                for x in es {
                    wide.push(self.expr(x)?);
                }
                self.emit(Kind::Core(Core::TupleMake), NONE, NONE, wide, &[Ty::Tuple])
            }
            Expr::Unary { op, right } => {
                let r = self.expr(right)?;
                match op {
                    UnaryOp::Neg => self.emit(Kind::Core(Core::Neg), r, NONE, Vec::new(), &[Ty::Any]),
                    UnaryOp::Not => self.emit(Kind::Core(Core::Not), r, NONE, Vec::new(), &[Ty::Bool]),
                    UnaryOp::BitNot => self.emit(Kind::Core(Core::BitNot), r, NONE, Vec::new(), &[Ty::Any]),
                }
            }
            Expr::Binary { left, op, right } => {
                let l = self.expr(left)?;
                let r = self.expr(right)?;
                self.binary(*op, l, r)
            }
            Expr::Logical { left, op, right } => {
                // the value of `a && b` is `a` when it is falsy, else `b` (`||`: the reverse);
                // the value of `a ?? b` is `a` unless it is nil, else `b`
                let l = self.expr(left)?;
                let c = if matches!(op, LogicalOp::Coalesce) {
                    self.emit(Kind::Core(Core::IsNil), l, NONE, Vec::new(), &[Ty::Bool])
                } else if self.ty(l) == Ty::Bool {
                    l
                } else {
                    self.emit(Kind::Core(Core::Truthy), l, NONE, Vec::new(), &[Ty::Bool])
                };
                let (rhs, skip) = (self.d.block(), self.d.block());
                let (t, f) = if matches!(op, LogicalOp::And | LogicalOp::Coalesce) { (rhs, skip) } else { (skip, rhs) };
                self.terminate(Kind::Cf(Cf::CondBr), c, Vec::new(), vec![DSucc { block: t, args: Vec::new() }, DSucc { block: f, args: Vec::new() }]);
                let s0 = self.snap();
                self.cur = Some(rhs);
                let r = self.expr(right)?;
                let end_r: Pred = (self.cur, self.snap(), Some(r));
                let end_s: Pred = (Some(skip), s0, Some(l));
                self.merge(vec![end_s, end_r]).expect("a merge with a value")
            }
            Expr::Call { callee, args } => {
                if let Expr::Ident(n) = &**callee {
                    if self.lookup(n.as_str()).is_none() && self.lw.ctx.is_native(n.as_str()) {
                        let mut wide = vec![self.d.name(n.as_str())];
                        for a in args {
                            wide.push(self.expr(a)?);
                        }
                        let ty = match n.as_str() {
                            "print" => Ty::Nil,
                            "error" => Ty::Error,
                            "str" => Ty::Str,
                            _ => Ty::Int,
                        };
                        return Ok(self.emit(Kind::Core(Core::CallNative), NONE, NONE, wide, &[ty]));
                    }
                }
                if let Expr::Access { target, field } = &**callee {
                    let recv = self.expr(target)?;
                    let mut wide = vec![self.d.name(field), recv];
                    for a in args {
                        wide.push(self.expr(a)?);
                    }
                    return Ok(self.emit(Kind::Core(Core::CallMethod), NONE, NONE, wide, &[Ty::Any]));
                }
                let mut wide = vec![self.expr(callee)?];
                for a in args {
                    wide.push(self.expr(a)?);
                }
                self.emit(Kind::Core(Core::Call), NONE, NONE, wide, &[Ty::Any])
            }
            Expr::Assign { target, op, value } => {
                // `target[index] = value`: the target, the index, then the value
                if let (Expr::Index { target: t, index }, None) = (&**target, op) {
                    let t = self.expr(t)?;
                    let i = self.expr(index)?;
                    let v = self.expr(value)?;
                    self.emit(Kind::Core(Core::IndexSet), NONE, NONE, vec![t, i, v], &[]);
                    return Ok(v);
                }
                let Expr::Ident(n) = &**target else {
                    return unsupported("assignment to a field or an element", self.line);
                };
                let v = match op {
                    None => self.expr(value)?,
                    Some(bop) => {
                        let cur = self.read(n.as_str());
                        let r = self.expr(value)?;
                        self.binary(*bop, cur, r)
                    }
                };
                self.assign(n.as_str(), v);
                v
            }
            Expr::Fn { params, body } => self.closure(None, params, body, false)?,
            Expr::Try { expr } => {
                if self.no_return {
                    return unsupported("'?' outside a function", self.line);
                }
                let v = self.expr(expr)?;
                let (ok, err) = (self.d.block(), self.d.block());
                let x = self.d.block_arg(ok, Ty::Any);
                let er = self.d.block_arg(err, Ty::Error);
                self.terminate(Kind::Cf(Cf::Try), v, Vec::new(), vec![DSucc { block: ok, args: Vec::new() }, DSucc { block: err, args: Vec::new() }]);
                // the error leaves the function as (nil, error), with this line in its trace
                self.cur = Some(err);
                let traced = self.emit(Kind::Core(Core::ErrorTrace), er, NONE, Vec::new(), &[Ty::Error]);
                let nil = self.nil();
                let t = self.emit(Kind::Core(Core::TupleMake), NONE, NONE, vec![nil, traced], &[Ty::Tuple]);
                self.terminate(Kind::Cf(Cf::Ret), NONE, vec![t], Vec::new());
                self.cur = Some(ok);
                x
            }
            Expr::List(items) => {
                let mut wide = Vec::with_capacity(items.len());
                for x in items {
                    wide.push(self.expr(x)?);
                }
                self.emit(Kind::Core(Core::ListMake), NONE, NONE, wide, &[Ty::Any])
            }
            // the keys are texts of the program; each value after its key
            Expr::Map(entries) => {
                let mut wide = Vec::with_capacity(2 * entries.len());
                for (k, x) in entries {
                    let c = self.d.konst(Const::Str(k.to_string().into()));
                    wide.push(self.emit(Kind::Core(Core::ConstStr), c, NONE, Vec::new(), &[Ty::Str]));
                    wide.push(self.expr(x)?);
                }
                self.emit(Kind::Core(Core::MapMake), NONE, NONE, wide, &[Ty::Any])
            }
            Expr::Range { .. } => return unsupported("a range outside 'for'", self.line),
            Expr::Index { target, index } => {
                let t = self.expr(target)?;
                let i = self.expr(index)?;
                self.emit(Kind::Core(Core::Index), t, i, Vec::new(), &[Ty::Any])
            }
            Expr::Access { .. } | Expr::OptAccess { .. } | Expr::OptChain(_) => return unsupported("field access", self.line),
            Expr::Template(parts) => {
                let mut wide = Vec::with_capacity(parts.len());
                for p in parts {
                    wide.push(self.expr(p)?);
                }
                self.emit(Kind::Core(Core::Template), NONE, NONE, wide, &[Ty::Str])
            }
            Expr::Duration(_) => return unsupported("duration literal", self.line),
            Expr::DynImport(_) => return unsupported("import", self.line),
            Expr::New { .. } => return unsupported("struct", self.line),
            Expr::Fg { .. } => return unsupported("fg", self.line),
            Expr::Chan { .. } | Expr::Recv { .. } => return unsupported("channel", self.line),
            Expr::Match { subject, arms } => match self.match_arms(subject, arms, true)? {
                Some(v) => v,
                // every arm left (a `return` in each): nothing follows
                None => return unsupported("a match that no path comes out of", self.line),
            },
            // statements, then a value, in a scope of their own
            Expr::Block { body, value } => {
                self.scopes.push(self.vars.len());
                let r = self.stmts(body).and_then(|_| if self.cur.is_some() { self.expr(value) } else { unsupported("control flow that leaves a block used as a value", self.line) });
                let mark = self.scopes.pop().unwrap();
                self.vars.truncate(mark);
                r?
            }
        })
    }

    /// `match`: the subject once, then the arms in order — each pattern a test
    /// with the ops of the language (`eq`, a guard as a condition), the first
    /// that holds gives the value. No arm: `no_match`, the interpreter's error.
    fn match_arms(&mut self, subject: &Expr, arms: &[MatchArm], want_value: bool) -> Result<Option<ValueId>, Unsupported> {
        let sv = self.expr(subject)?;
        let mut ends: Vec<Pred> = Vec::new();
        let mut open = true;
        for arm in arms {
            self.scopes.push(self.vars.len());
            let r = self.match_arm(sv, arm, want_value, &mut ends);
            let mark = self.scopes.pop().unwrap();
            self.vars.truncate(mark);
            // (an arm that always matches: the ones after it are never reached)
            if r? {
                open = false;
                break;
            }
        }
        if open {
            self.terminate(Kind::Cf(Cf::NoMatch), NONE, Vec::new(), Vec::new());
        }
        Ok(self.merge(ends))
    }

    /// One arm. Leaves `self.cur` where the next arm is tried; `true` when the
    /// pattern always matches (then nothing comes after it).
    fn match_arm(&mut self, sv: ValueId, arm: &MatchArm, want_value: bool, ends: &mut Vec<Pred>) -> Result<bool, Unsupported> {
        // the test: `cur` becomes the arm's body; `next` is where a failed test goes
        let mut next: Option<usize> = None;
        let mut test = |fx: &mut Self, e: &Expr, body: usize, last: bool| -> Result<(), Unsupported> {
            let before = fx.snap();
            let pv = fx.expr(e)?;
            if fx.snap() != before {
                return unsupported("a pattern that assigns a variable", fx.line);
            }
            let eq = fx.emit(Kind::Core(Core::Eq), pv, sv, Vec::new(), &[Ty::Bool]);
            let other = fx.d.block();
            fx.terminate(Kind::Cf(Cf::CondBr), eq, Vec::new(), vec![DSucc { block: body, args: Vec::new() }, DSucc { block: other, args: Vec::new() }]);
            if last {
                next = Some(other);
            } else {
                fx.cur = Some(other);
            }
            Ok(())
        };
        match &arm.pattern {
            Pattern::Wildcard => {}
            Pattern::Ident(name) | Pattern::IdentBind { name, guard: None } => self.declare(name, sv),
            Pattern::IdentBind { name, guard: Some(g) } => {
                self.declare(name, sv);
                let c = self.cond(g)?;
                let (body, other) = (self.d.block(), self.d.block());
                self.terminate(Kind::Cf(Cf::CondBr), c, Vec::new(), vec![DSucc { block: body, args: Vec::new() }, DSucc { block: other, args: Vec::new() }]);
                self.cur = Some(body);
                next = Some(other);
            }
            Pattern::Literal(e) => {
                let body = self.d.block();
                test(self, e, body, true)?;
                self.cur = Some(body);
            }
            Pattern::Or(pats) => {
                let body = self.d.block();
                let mut always = false;
                for (i, p) in pats.iter().enumerate() {
                    match p {
                        Pattern::Literal(e) => test(self, e, body, i + 1 == pats.len())?,
                        Pattern::Wildcard => {
                            self.br(body, Vec::new());
                            always = true;
                            break;
                        }
                        _ => return unsupported("a name among the alternatives of a pattern", self.line),
                    }
                }
                let _ = always;
                self.cur = Some(body);
            }
        }
        let at_test = self.snap();
        let v = self.expr(&arm.body)?;
        // the variables that outlive the arm: the name it bound ends with it, and every
        // path that reaches the join must describe the same ones
        let mut after = self.snap();
        after.truncate(*self.scopes.last().unwrap());
        ends.push((self.cur, after, want_value.then_some(v)));
        self.restore(&at_test);
        self.cur = next;
        Ok(next.is_none())
    }

    fn binary(&mut self, op: BinaryOp, l: ValueId, r: ValueId) -> ValueId {
        use BinaryOp::*;
        let (k, ty) = match op {
            Add => (Core::Add, Ty::Any),
            Sub => (Core::Sub, Ty::Any),
            Mul => (Core::Mul, Ty::Any),
            Div => (Core::Div, Ty::Any),
            Rem => (Core::Rem, Ty::Any),
            Pow => (Core::Pow, Ty::Any),
            Eq => (Core::Eq, Ty::Bool),
            Ne => (Core::Ne, Ty::Bool),
            Lt => (Core::Lt, Ty::Bool),
            Le => (Core::Le, Ty::Bool),
            Gt => (Core::Gt, Ty::Bool),
            Ge => (Core::Ge, Ty::Bool),
            BitAnd => (Core::BitAnd, Ty::Any),
            BitOr => (Core::BitOr, Ty::Any),
            BitXor => (Core::BitXor, Ty::Any),
            Shl => (Core::Shl, Ty::Any),
            Shr => (Core::Shr, Ty::Any),
        };
        self.emit(Kind::Core(k), l, r, Vec::new(), &[ty])
    }
}
