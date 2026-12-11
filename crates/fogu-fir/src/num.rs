//! `fir.core` → `fir.num` (docs/architecture/fir-prototype.md §5): a type
//! inference over the unit's SSA from the facts, then the typed form of each
//! op. Anything it cannot prove is [`Unsupported`]; the unit it reads is never
//! changed.

use crate::ir::*;
use crate::lower::Unsupported;

/// The lattice of §5.2.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum L {
    Bot,
    Bool,
    Int,
    Float,
    /// a list a loop holds in a slot
    List,
    /// a map a loop holds in a slot
    Map,
    /// a text: an expression of texts, or an element of the snapshot
    Str,
    /// a new list or map a literal makes
    Val,
    Top,
}

impl L {
    pub fn join(self, o: L) -> L {
        match (self, o) {
            (L::Bot, x) | (x, L::Bot) => x,
            (a, b) if a == b => a,
            _ => L::Top,
        }
    }

    pub fn of(t: Ty) -> L {
        match t {
            Ty::Bool => L::Bool,
            Ty::Int => L::Int,
            Ty::Float => L::Float,
            Ty::List => L::List,
            Ty::Map => L::Map,
            Ty::Str => L::Str,
            Ty::Val => L::Val,
            _ => L::Top,
        }
    }

    fn ty(self) -> Option<Ty> {
        match self {
            L::Bool => Some(Ty::Bool),
            L::Int => Some(Ty::Int),
            L::Float => Some(Ty::Float),
            L::List => Some(Ty::List),
            L::Map => Some(Ty::Map),
            L::Str => Some(Ty::Str),
            L::Val => Some(Ty::Val),
            _ => None,
        }
    }

    fn num(self) -> bool {
        matches!(self, L::Int | L::Float)
    }
}

/// What the requester knows at run time (§2.3).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Facts {
    /// the types of the parameters (a loop's live-in variables)
    pub params: Vec<Ty>,
    /// the module binding named like the unit is stable and holds this function
    pub self_stable: bool,
    /// the range a parameter is known to lie in (empty: nothing known)
    pub ranges: Vec<Option<(i64, i64)>>,
    /// the element type speculated for a list parameter (empty: none)
    pub elems: Vec<Option<Ty>>,
    /// a parameter that holds a sized list (or its snapshot): what compiled
    /// code may store into it without a check (`TypedArray::store_class`)
    pub packed: Vec<Option<u8>>,
    /// The parameters (list and map slots of a loop) a `const` holds: a write
    /// to one is not lowered, so the interpreter runs it and reports it.
    pub frozen: Vec<bool>,
    /// what the names the unit calls are bound to, when the binding cannot
    /// change: `"int"`, `"math.sqrt"` (a member of a module) …
    pub natives: Vec<(String, Known)>,
}

/// A native the requester resolved for a name the unit calls.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Known {
    /// a function of `fogu:math` the runtime's JIT compiles, by its name there
    Math(&'static str),
    /// the built-in `int` and `float`
    ToInt,
    ToFloat,
    /// a sized conversion (`int8` … `uint64`, `float32`, `float64` and their
    /// short names), by its name
    Sized(&'static str),
    /// a native with a typed entry (`runtime::value::TypedNative`): the name
    /// it is called by, and the entry
    Typed { key: String, entry: usize, params: Vec<Ty>, ret: Ty, fallible: bool },
    /// another function of the program: the requester's number for it (see [`Resolve`])
    Fn(u32),
}

/// The requester compiles a function the unit calls: given the function
/// ([`Known::Fn`]) and the types of the arguments, the name of its code for
/// the code generator and the type of its result — or `None` when that
/// function is not one compiled code can call (then the unit is not taken).
/// The type is a point of the lattice: while the functions of a cycle of
/// calls are being typed together ([`results_of`]), a result may not be known
/// yet (`Bot`).
pub type Resolve<'a> = dyn FnMut(u32, &[Ty]) -> Option<(u32, L)> + 'a;

/// The code and result of a call of a function of the program with arguments
/// of these types, when they are all numbers or bools.
fn fn_call(resolve: &std::cell::RefCell<&mut Resolve>, f: u32, a: &[L]) -> Option<(u32, L)> {
    let tys: Vec<Ty> = a.iter().map(|x| matches!(x, L::Int | L::Float | L::Bool).then(|| x.ty()).flatten()).collect::<Option<_>>()?;
    (resolve.borrow_mut())(f, &tys)
}

/// What an annotation of the unit asks of a value of this type, as the
/// runtime's JIT decides it (`jit::annotation_for`); `None`: not a number or a
/// bool — the interpreter's.
fn annot_out(u: &Unit, name: u32, value: L) -> Option<fogu_core::runtime::jit::AnnOut> {
    use fogu_core::runtime::jit::{annotation_for, AnnSite};
    let Some(Side::Annot { ty, site, name }) = u.side_of(name) else { return None };
    let code = match value {
        L::Int => 1,
        L::Float => 2,
        L::Bool => 3,
        _ => return None,
    };
    let site = match site {
        0 => AnnSite::Let(name),
        1 => AnnSite::Param(name),
        _ => AnnSite::Return(name),
    };
    Some(annotation_for(ty, code, &site))
}

/// The native a call calls and its arguments, when the callee is a name read
/// from the environment (`global.get`) that the requester resolved.
pub fn known_call<'u>(u: &'u Unit, facts: &Facts, op: &Op) -> Option<(Known, &'u [ValueId])> {
    let global = |v: ValueId| -> Option<&'u str> {
        let i = &u.values[v as usize];
        if i.origin != Origin::Result {
            return None;
        }
        let p = &u.ops[i.producer as usize];
        (p.kind() == Kind::Core(Core::GlobalGet)).then(|| u.name_of(p.a))
    };
    let (key, args) = match op.kind() {
        Kind::Core(Core::Call) => {
            let w = u.wide(op);
            (global(w[0])?.to_string(), &w[1..])
        }
        Kind::Core(Core::CallMethod) => {
            let w = u.wide(op);
            (format!("{}.{}", global(w[1])?, u.name_of(w[0])), &w[2..])
        }
        _ => return None,
    };
    facts.natives.iter().find(|(n, _)| *n == key).map(|(_, k)| (k.clone(), args))
}

/// The type of what a known native gives for arguments of these types
/// (`Top`: not a form compiled code has — the interpreter's).
fn known_ty(k: &Known, a: &[L]) -> L {
    use fogu_core::runtime::jit::math_addr;
    if a.contains(&L::Bot) {
        return L::Bot;
    }
    let nums = a.iter().all(|x| x.num());
    let sized = |n: &str| fogu_core::runtime::ops::Sized::from_name(n);
    match (k, a) {
        (Known::Sized(n), [_]) if sized(n).is_some_and(|s| s.is_float()) && nums => L::Float,
        (Known::Sized(n), [L::Int | L::Float | L::Bool]) if sized(n).is_some_and(|s| !s.is_float()) => L::Int,
        (Known::Typed { params, ret, .. }, _) if params.len() == a.len() && params.iter().zip(a).all(|(p, x)| matches!((p, x), (Ty::Int, L::Int) | (Ty::Float, L::Float | L::Int) | (Ty::Bool, L::Bool))) => L::of(*ret),
        (Known::ToInt, [L::Int | L::Float | L::Bool]) => L::Int,
        (Known::ToFloat, [_]) if nums => L::Float,
        (Known::Math("abs"), [x]) if nums => *x,
        (Known::Math("floor" | "ceil" | "trunc" | "round"), [_]) if nums => L::Int,
        (Known::Math("min" | "max"), [L::Int, L::Int]) => L::Int,
        (Known::Math("random"), []) => L::Float,
        (Known::Math("sqrt"), [_]) | (Known::Math("lerp"), [_, _, _]) if nums => L::Float,
        (Known::Math(n), [_]) if nums && math_addr(n, 1).is_some() => L::Float,
        (Known::Math(n), [_, _]) if nums && math_addr(n, 2).is_some() => L::Float,
        _ => L::Top,
    }
}

fn arith(a: L, b: L) -> L {
    match (a, b) {
        (L::Bot, _) | (_, L::Bot) => L::Bot,
        (L::Int, L::Int) => L::Int,
        (x, y) if x.num() && y.num() => L::Float,
        _ => L::Top,
    }
}

/// The text of a value of this type is known without running anything: a
/// number, a bool, a text.
fn has_text(a: L) -> bool {
    matches!(a, L::Int | L::Float | L::Bool | L::Str)
}

fn compare(a: L, b: L, eq: bool) -> L {
    match (a, b) {
        (L::Bot, _) | (_, L::Bot) => L::Bot,
        // (an int and a float: the int as a float, as the interpreter compares them)
        (x, y) if x.num() && y.num() => L::Bool,
        (L::Bool, L::Bool) if eq => L::Bool,
        _ => L::Top,
    }
}

struct Infer<'a, 'r> {
    u: &'a Unit,
    facts: &'a Facts,
    resolve: &'a std::cell::RefCell<&'r mut Resolve<'r>>,
    lat: Vec<L>,
    ret: Vec<L>,
}

impl Infer<'_, '_> {
    /// Is the op a call of this very function through its module binding?
    fn self_call(&self, op: &Op) -> bool {
        if op.kind() != Kind::Core(Core::Call) || !self.facts.self_stable || self.u.kind != UnitKind::Function {
            return false;
        }
        let w = self.u.wide(op);
        let callee = &self.u.values[w[0] as usize];
        callee.origin == Origin::Result && {
            let p = &self.u.ops[callee.producer as usize];
            p.kind() == Kind::Core(Core::GlobalGet) && self.u.name_of(p.a) == self.u.name && w.len() - 1 == self.u.n_params as usize
        }
    }

    /// The element type speculated for `v`, when it is a list parameter itself
    /// (a list that went through anything else is not known to be one).
    fn elem_of(&self, v: ValueId) -> Option<L> {
        let i = self.u.params.iter().position(|p| *p == v)?;
        if !matches!(self.lat[v as usize], L::List | L::Map) {
            return None;
        }
        self.facts.elems.get(i).copied().flatten().map(L::of)
    }

    fn set(&mut self, v: ValueId, l: L, changed: &mut bool) {
        let n = self.lat[v as usize].join(l);
        if n != self.lat[v as usize] {
            self.lat[v as usize] = n;
            *changed = true;
        }
    }

    fn run(&mut self) {
        let u = self.u;
        // every value only moves up a lattice of height 2, every block becomes reachable once
        let bound = 2 * u.values.len() + u.blocks.len() + 2;
        // the blocks a path can reach, with what is known so far (the entry; then
        // what its branches lead to)
        let mut reach = vec![false; u.blocks.len()];
        reach[0] = true;
        for _ in 0..bound {
            let mut changed = false;
            for (bi, b) in u.blocks.iter().enumerate() {
                if !reach[bi] {
                    continue;
                }
                for oi in b.first..b.end {
                    let op = &u.ops[oi as usize];
                    let l = |v: ValueId| self.lat[v as usize];
                    let out: Vec<L> = match op.kind() {
                        Kind::Core(o) => match o {
                            Core::ConstInt => vec![L::Int],
                            Core::ConstFloat => vec![L::Float],
                            Core::ConstBool => vec![L::Bool],
                            Core::ConstStr => vec![L::Str],
                            // two texts joined (a text and a number is the interpreter's error)
                            Core::Add if l(op.a) == L::Str && l(op.b) == L::Str => vec![L::Str],
                            Core::Template => {
                                let w = u.wide(op);
                                vec![if w.iter().any(|v| l(*v) == L::Bot) {
                                    L::Bot
                                } else if w.iter().all(|v| has_text(l(*v))) {
                                    L::Str
                                } else {
                                    L::Top
                                }]
                            }
                            // a literal of numbers, bools, texts and literals
                            Core::ListMake | Core::MapMake => {
                                let w = u.wide(op);
                                let item = |v: &ValueId| has_text(l(*v)) || l(*v) == L::Val;
                                vec![if w.iter().any(|v| l(*v) == L::Bot) {
                                    L::Bot
                                } else if w.iter().all(item) {
                                    L::Val
                                } else {
                                    L::Top
                                }]
                            }
                            Core::CallNative if u.name_of(u.wide(op)[0]) == "str" && u.wide(op).len() == 2 => {
                                let a = l(u.wide(op)[1]);
                                vec![if a == L::Bot {
                                    L::Bot
                                } else if has_text(a) {
                                    L::Str
                                } else {
                                    L::Top
                                }]
                            }
                            Core::Add | Core::Sub | Core::Mul | Core::Div | Core::Rem | Core::Pow => vec![arith(l(op.a), l(op.b))],
                            // bits: ints only (anything else is the interpreter's error)
                            Core::BitAnd | Core::BitOr | Core::BitXor | Core::Shl | Core::Shr => vec![match (l(op.a), l(op.b)) {
                                (L::Bot, _) | (_, L::Bot) => L::Bot,
                                (L::Int, L::Int) => L::Int,
                                _ => L::Top,
                            }],
                            Core::BitNot => vec![match l(op.a) {
                                x @ (L::Bot | L::Int) => x,
                                _ => L::Top,
                            }],
                            Core::Lt | Core::Le | Core::Gt | Core::Ge => vec![compare(l(op.a), l(op.b), false)],
                            Core::Eq | Core::Ne => vec![compare(l(op.a), l(op.b), true)],
                            Core::Neg => vec![match l(op.a) {
                                x if x.num() || x == L::Bot => x,
                                _ => L::Top,
                            }],
                            Core::Annot => vec![match (l(op.b), annot_out(u, op.a, l(op.b))) {
                                (L::Bot, _) => L::Bot,
                                (x, Some(fogu_core::runtime::jit::AnnOut::Ok)) => x,
                                (_, Some(fogu_core::runtime::jit::AnnOut::IntAsFloat)) => L::Float,
                                (_, Some(fogu_core::runtime::jit::AnnOut::Range { .. })) => L::Int,
                                _ => L::Top,
                            }],
                            // (a value whose type is known here is a number, a bool, a text, a slot: not nil)
                            Core::IsNil => vec![match l(op.a) {
                                L::Bot => L::Bot,
                                L::Top => L::Top,
                                _ => L::Bool,
                            }],
                            Core::Not | Core::Truthy => vec![match l(op.a) {
                                L::Bot => L::Bot,
                                L::Top => L::Top,
                                _ => L::Bool,
                            }],
                            Core::RangeBounds => match (l(op.a), l(op.b)) {
                                (L::Bot, _) | (_, L::Bot) => vec![L::Bot, L::Bot],
                                (L::Int, L::Int) => vec![L::Int, L::Int],
                                _ => vec![L::Top, L::Top],
                            },
                            Core::Call | Core::CallMethod if known_call(u, self.facts, op).is_some() => {
                                let (k, args) = known_call(u, self.facts, op).unwrap();
                                let tys: Vec<L> = args.iter().map(|v| l(*v)).collect();
                                vec![match k {
                                    // another function: what its code gives for these types
                                    Known::Fn(_) if tys.contains(&L::Bot) => L::Bot,
                                    Known::Fn(f) => fn_call(self.resolve, f, &tys).map_or(L::Top, |(_, ret)| ret),
                                    k => known_ty(&k, &tys),
                                }]
                            }
                            Core::Call if self.self_call(op) => vec![self.ret.first().copied().unwrap_or(L::Top)],
                            // a read of a list slot: the element type the loop speculates
                            Core::Index if l(op.a) == L::Map => vec![match l(op.b) {
                                L::Bot => L::Bot,
                                L::Str => self.elem_of(op.a).filter(|e| *e != L::Str).unwrap_or(L::Top),
                                _ => L::Top,
                            }],
                            Core::Index if l(op.b) == L::Int && l(op.a) == L::List => vec![self.elem_of(op.a).filter(|e| *e != L::Str).unwrap_or(L::Top)],
                            Core::Index if l(op.b) == L::Bot => vec![L::Bot],
                            Core::Elem => vec![self.elem_of(op.a).unwrap_or(L::Top)],
                            Core::CallMethod => {
                                let w = u.wide(op);
                                vec![if u.name_of(w[0]) == "len" && w.len() == 2 && matches!(l(w[1]), L::List | L::Map | L::Str) { L::Int } else { L::Top }]
                            }
                            _ => vec![L::Top; op.nres as usize],
                        },
                        Kind::Cf(Cf::Br | Cf::CondBr) => {
                            // `a ?? b`: the side that replaces a nil `a` is followed only once `a`
                            // may be nil — a value of a known type never is. (Otherwise a `b` of
                            // another type, never run, would decide the type of what follows.)
                            let never_nil = op.kind() == Kind::Cf(Cf::CondBr) && {
                                let c = &u.values[op.a as usize];
                                c.origin == Origin::Result && {
                                    let test = &u.ops[c.producer as usize];
                                    test.kind() == Kind::Core(Core::IsNil) && self.lat[test.a as usize] != L::Top
                                }
                            };
                            for (si, s) in u.op_succs(op).iter().enumerate() {
                                if never_nil && si == 0 {
                                    continue;
                                }
                                if !reach[s.block as usize] {
                                    reach[s.block as usize] = true;
                                    changed = true;
                                }
                                let passed: Vec<ValueId> = u.succ_values(s).to_vec();
                                let targs: Vec<ValueId> = u.args_of(s.block).to_vec();
                                for (p, a) in passed.iter().zip(&targs) {
                                    let lp = self.lat[*p as usize];
                                    self.set(*a, lp, &mut changed);
                                }
                            }
                            Vec::new()
                        }
                        Kind::Cf(Cf::Try) => {
                            for s in u.op_succs(op) {
                                if !reach[s.block as usize] {
                                    reach[s.block as usize] = true;
                                    changed = true;
                                }
                                let targs: Vec<ValueId> = u.args_of(s.block).to_vec();
                                for a in targs {
                                    self.set(a, L::Top, &mut changed);
                                }
                            }
                            Vec::new()
                        }
                        Kind::Cf(Cf::NoMatch) => Vec::new(),
                        Kind::Cf(Cf::Ret) => {
                            let w: Vec<u32> = u.wide(op).to_vec();
                            for (i, v) in w.iter().enumerate() {
                                let n = self.ret[i].join(self.lat[*v as usize]);
                                if n != self.ret[i] {
                                    self.ret[i] = n;
                                    changed = true;
                                }
                            }
                            Vec::new()
                        }
                        Kind::Num(_) => vec![L::Top; op.nres as usize],
                    };
                    let res: Vec<ValueId> = u.results(op).collect();
                    for (r, x) in res.iter().zip(out) {
                        self.set(*r, x, &mut changed);
                    }
                }
            }
            if !changed {
                return;
            }
        }
        debug_assert!(false, "the type inference did not converge within its bound");
    }
}

/// May an op of this kind fail for good (an overflow, a division by zero)?
/// Such an op leaves a loop at the op, with its frame state if it has one (§16.5).
pub fn may_stop(kind: Kind) -> bool {
    matches!(kind, Kind::Num(Num::IAddOvf | Num::ISubOvf | Num::IMulOvf | Num::INegOvf | Num::IDiv | Num::IRem | Num::IPow | Num::IShl | Num::IShr | Num::IAbs | Num::FToI | Num::IRange | Num::IConv | Num::CallTyped | Num::CallFn | Num::CancelPoint) | Kind::Core(Core::CancelPoint | Core::Annot | Core::Add | Core::Sub | Core::Mul | Core::Div | Core::Rem | Core::Pow | Core::Neg | Core::Shl | Core::Shr | Core::Call | Core::CallMethod) | Kind::Cf(Cf::NoMatch))
}

/// Is this native, of an argument of this type, the argument itself?
fn same_value(k: &Known, a: L) -> bool {
    use fogu_core::runtime::ops::Sized;
    match (k, a) {
        (Known::ToInt, L::Int) | (Known::ToFloat, L::Float) | (Known::Math("floor" | "ceil" | "trunc" | "round"), L::Int) => true,
        (Known::Sized(n), L::Int) => Sized::from_name(n) == Some(Sized::I64),
        (Known::Sized(n), L::Float) => Sized::from_name(n) == Some(Sized::F64),
        _ => false,
    }
}

enum Plan {
    /// the value in the new unit
    New(ValueId),
    /// the same as another value of the old unit
    Alias(ValueId),
    /// no value: dropped, or not representable
    None,
}

/// The specialization of unit `idx` of the group for the facts.
pub fn convert(g: &Group, idx: usize, facts: &Facts) -> Result<Unit, Unsupported> {
    convert_with(g, idx, facts, &mut |_, _| None)
}

/// The types of the unit's results for the facts, by inference alone (nothing
/// is converted): what a cycle of calls needs first — the type of each
/// function's result depends on the others'. `None`: not a unit FIR converts.
pub fn results_of<'r>(g: &Group, idx: usize, facts: &Facts, resolve: &'r mut Resolve<'r>) -> Option<Vec<L>> {
    let u = &g.units[idx];
    if u.dialect != Dialect::Core || u.defers || u.n_captures != 0 || facts.params.len() != u.n_params as usize {
        return None;
    }
    let resolve = std::cell::RefCell::new(resolve);
    let mut inf = Infer { u, facts, resolve: &resolve, lat: vec![L::Bot; u.values.len()], ret: vec![L::Bot; u.results.len()] };
    for (p, t) in u.params.iter().zip(&facts.params) {
        inf.lat[*p as usize] = L::of(*t);
    }
    inf.run();
    Some(inf.ret)
}

/// [`convert`], with the requester compiling the functions the unit calls.
pub fn convert_with<'r>(g: &Group, idx: usize, facts: &Facts, resolve: &'r mut Resolve<'r>) -> Result<Unit, Unsupported> {
    let resolve = std::cell::RefCell::new(resolve);
    convert_in(g, idx, facts, &resolve)
}

fn convert_in<'r>(g: &Group, idx: usize, facts: &Facts, callee: &std::cell::RefCell<&'r mut Resolve<'r>>) -> Result<Unit, Unsupported> {
    let u = &g.units[idx];
    let no = |what: &str, line: u32| -> Unsupported { Unsupported { construct: what.to_string(), line } };
    if u.dialect != Dialect::Core {
        return Err(no("a unit that is not fir.core", 0));
    }
    if u.defers {
        return Err(no("defer", 0));
    }
    if u.n_captures != 0 {
        return Err(no("captures", 0));
    }
    if facts.params.len() != u.n_params as usize {
        return Err(no("facts that do not match the parameters", 0));
    }
    let mut inf = Infer { u, facts, resolve: callee, lat: vec![L::Bot; u.values.len()], ret: vec![L::Bot; u.results.len()] };
    for (p, t) in u.params.iter().zip(&facts.params) {
        inf.lat[*p as usize] = L::of(*t);
    }
    inf.run();
    let (lat, ret) = (inf.lat.clone(), inf.ret.clone());

    // `a ?? b` where `a` is known not to be nil is `a`: the test is false, and the
    // other side is not part of the unit (it is never run, whatever it is). The
    // test is written as its constant, the unit simplified, and converted again
    let known: Vec<OpId> = (0..u.ops.len() as OpId).filter(|oi| u.ops[*oi as usize].kind() == Kind::Core(Core::IsNil) && lat[u.ops[*oi as usize].a as usize].ty().is_some()).collect();
    if !known.is_empty() {
        let mut d = Draft::from_unit(u);
        for b in &mut d.blocks {
            for o in &mut b.ops {
                if known.contains(&o.origin) {
                    let mut c = DOp::new(Kind::Core(Core::ConstBool), o.line);
                    c.a = 0;
                    c.origin = o.origin;
                    c.res = o.res.clone();
                    *o = c;
                }
            }
        }
        let (simpler, _) = d.finish();
        let (simpler, _) = crate::passes::fold_cleanup(&simpler);
        let (simpler, _) = crate::passes::dce(&simpler);
        let mut g2 = g.clone();
        g2.units[idx] = simpler;
        return convert_in(&g2, idx, facts, callee);
    }

    let mut d = Draft::new(&u.name, u.kind, Dialect::Num, &u.file);
    d.n_params = u.n_params;
    d.names = u.names.clone();
    d.side = u.side.clone();
    d.live_in = u.live_in.clone();
    d.live_out = u.live_out.clone();
    d.param_ranges = facts.ranges.clone();
    for (i, r) in ret.iter().enumerate() {
        // a loop that never ends (`while true`, stopped by a deadline or an error) hands
        // nothing back: its result has the type of the variable it would have handed back
        let never = (*r == L::Bot && u.kind == UnitKind::Loop).then(|| u.live_out.get(i).and_then(|n| u.live_in.iter().position(|m| m == n)).and_then(|p| facts.params.get(p).copied())).flatten();
        // (a function that never returns gives nothing: an int, as the runtime's JIT takes it)
        let never = never.or((*r == L::Bot && u.kind == UnitKind::Function).then_some(Ty::Int));
        d.results.push(r.ty().or(never).ok_or_else(|| no("a result whose type is not known", 0))?);
    }
    // identity (§16.5, contract 2): a list is the program's own object, reached
    // through its slot. A variable that changes list, a list chosen where paths
    // meet or one an op makes would be another thing than a slot: not taken
    for (v, x) in lat.iter().enumerate() {
        let param = u.params.contains(&(v as ValueId));
        if matches!(x, L::List | L::Map) && !param {
            return Err(no("a list or a map that is not one of the loop's own slots (a variable that changes list)", 0));
        }
        // a text is an expression, made where it is used: not a variable that
        // goes around the loop or is chosen where paths meet
        if *x == L::Str && (param || u.values[v].origin != Origin::Result) {
            return Err(no("a text held by a variable across paths", 0));
        }
        if *x == L::Val && (param || u.values[v].origin != Origin::Result) {
            return Err(no("a new list or map held by a variable across paths", 0));
        }
    }
    // a function hands back a number or a bool; a loop, the numbers of its slots
    if d.results.iter().any(|t| !matches!(t, Ty::Int | Ty::Float | Ty::Bool)) {
        return Err(no("a result that is not a number or a bool", 0));
    }
    // plan every value first: blocks are not in dominance order
    let mut plan: Vec<Plan> = (0..u.values.len()).map(|_| Plan::None).collect();
    for p in &u.params {
        let t = lat[*p as usize].ty().ok_or_else(|| no("a parameter that is not a number or a bool", 0))?;
        let v = d.value(t, Origin::Param);
        d.params.push(v);
        plan[*p as usize] = Plan::New(v);
    }
    for (bi, _) in u.blocks.iter().enumerate() {
        d.block();
        for a in u.args_of(bi as u32) {
            if let Some(t) = lat[*a as usize].ty() {
                plan[*a as usize] = Plan::New(d.block_arg(bi, t));
            } else {
                return Err(no("a variable whose type is not known where paths meet", u.lines[u.blocks[bi].first as usize]));
            }
        }
    }
    for op in &u.ops {
        let res: Vec<ValueId> = u.results(op).collect();
        match op.kind() {
            Kind::Core(Core::Truthy) if lat[op.a as usize] == L::Bool => plan[res[0] as usize] = Plan::Alias(op.a),
            Kind::Core(Core::RangeBounds) if lat[op.a as usize] == L::Int && lat[op.b as usize] == L::Int => {
                plan[res[0] as usize] = Plan::Alias(op.a);
                plan[res[1] as usize] = Plan::Alias(op.b);
            }
            Kind::Core(Core::CallNative) if u.name_of(u.wide(op)[0]) == "print" => plan[res[0] as usize] = Plan::New(d.value(Ty::Nil, Origin::Result)),
            // an annotation the value satisfies, or is checked against: the value itself
            Kind::Core(Core::Annot) if matches!(annot_out(u, op.a, lat[op.b as usize]), Some(fogu_core::runtime::jit::AnnOut::Ok | fogu_core::runtime::jit::AnnOut::Range { .. })) => {
                plan[res[0] as usize] = Plan::Alias(op.b);
            }
            // a native that gives back what it was given: an int rounded, `int` of an int
            Kind::Core(Core::Call | Core::CallMethod) if known_call(u, facts, op).is_some_and(|(k, args)| args.len() == 1 && same_value(&k, lat[args[0] as usize])) => {
                plan[res[0] as usize] = Plan::Alias(known_call(u, facts, op).unwrap().1[0]);
            }
            // `xs.push(v)`: no value in fir.num
            Kind::Core(Core::CallMethod) if u.name_of(u.wide(op)[0]) == "push" && known_call(u, facts, op).is_none() => {}
            _ => {
                for r in res {
                    if let Some(t) = lat[r as usize].ty() {
                        plan[r as usize] = Plan::New(d.value(t, Origin::Result));
                    }
                }
            }
        }
    }
    let resolve = |mut v: ValueId, line: u32| -> Result<ValueId, Unsupported> {
        loop {
            match &plan[v as usize] {
                Plan::New(n) => return Ok(*n),
                Plan::Alias(a) => v = *a,
                Plan::None => return Err(no("a value whose type is not known", line)),
            }
        }
    };

    for (bi, b) in u.blocks.iter().enumerate() {
        for oi in b.first..b.end {
            let op = &u.ops[oi as usize];
            let line = u.lines[oi as usize];
            let res: Vec<ValueId> = u.results(op).collect();
            let l = |v: ValueId| lat[v as usize];
            // the frame state of the op, for the forms of it that may still stop
            let mut state = Vec::new();
            for v in u.state_of(oi) {
                state.push(resolve(*v, line)?);
            }
            let out = |d: &mut Draft, kind: Num, a: u32, b: u32, wide: Vec<u32>, res: Vec<ValueId>| {
                let mut o = DOp::new(Kind::Num(kind), line);
                o.a = a;
                o.b = b;
                o.wide = wide;
                o.res = res;
                if may_stop(Kind::Num(kind)) && u.stops(oi) {
                    o.stops = true;
                    o.state = state.clone();
                }
                d.blocks[bi].ops.push(o);
            };
            // an operand as a float: itself, or converted
            let as_float = |d: &mut Draft, v: ValueId| -> Result<ValueId, Unsupported> {
                let n = resolve(v, line)?;
                if lat[v as usize] == L::Float {
                    return Ok(n);
                }
                let f = d.value(Ty::Float, Origin::Result);
                let mut o = DOp::new(Kind::Num(Num::IToF), line);
                o.a = n;
                o.res = vec![f];
                d.blocks[bi].ops.push(o);
                Ok(f)
            };
            // a parameter that holds a sized list: what may be stored into it unchecked
            let sized = |v: ValueId| -> Option<u8> { u.params.iter().position(|p| *p == v).and_then(|i| facts.packed.get(i).copied().flatten()) };
            let held = |v: ValueId| -> bool { u.params.iter().position(|p| *p == v).is_some_and(|i| facts.frozen.get(i).copied().unwrap_or(false)) };
            // an operand as a text: itself, or the text of the number it is
            let as_text = |d: &mut Draft, v: ValueId| -> Result<ValueId, Unsupported> {
                let n = resolve(v, line)?;
                let kind = match lat[v as usize] {
                    L::Str => return Ok(n),
                    L::Int => Num::SFromI,
                    L::Float => Num::SFromF,
                    L::Bool => Num::SFromB,
                    _ => return Err(no("the text of a value whose type is not known", line)),
                };
                let t = d.value(Ty::Str, Origin::Result);
                let mut o = DOp::new(Kind::Num(kind), line);
                o.a = n;
                o.res = vec![t];
                d.blocks[bi].ops.push(o);
                Ok(t)
            };
            let empty = |d: &mut Draft| -> ValueId {
                let k = d.konst(Const::Str("".into()));
                let t = d.value(Ty::Str, Origin::Result);
                let mut o = DOp::new(Kind::Num(Num::SConst), line);
                o.a = k;
                o.res = vec![t];
                d.blocks[bi].ops.push(o);
                t
            };
            let new_res = |i: usize| -> Result<ValueId, Unsupported> {
                match &plan[res[i] as usize] {
                    Plan::New(n) => Ok(*n),
                    _ => Err(no(&format!("'{}' on values whose types are not known", op.kind().text()), line)),
                }
            };
            match op.kind() {
                Kind::Core(o) => match o {
                    Core::ConstInt | Core::ConstFloat => {
                        let k = d.konst(u.consts[op.a as usize].clone());
                        let kind = if o == Core::ConstInt { Num::IConst } else { Num::FConst };
                        out(&mut d, kind, k, NONE, Vec::new(), vec![new_res(0)?]);
                    }
                    Core::ConstBool => out(&mut d, Num::BConst, op.a, NONE, Vec::new(), vec![new_res(0)?]),
                    Core::ConstStr => {
                        let k = d.konst(u.consts[op.a as usize].clone());
                        out(&mut d, Num::SConst, k, NONE, Vec::new(), vec![new_res(0)?]);
                    }
                    Core::Add if l(op.a) == L::Str && l(op.b) == L::Str => out(&mut d, Num::SCat, resolve(op.a, line)?, resolve(op.b, line)?, Vec::new(), vec![new_res(0)?]),
                    // the parts joined left to right; the last join is the template's value
                    Core::Template => {
                        let r = new_res(0)?;
                        let mut parts = Vec::new();
                        for v in u.wide(op) {
                            parts.push(as_text(&mut d, *v)?);
                        }
                        while parts.len() < 2 {
                            let e = empty(&mut d);
                            parts.push(e);
                        }
                        let mut acc = parts[0];
                        for (i, p) in parts[1..].iter().enumerate() {
                            let t = if i + 2 == parts.len() { r } else { d.value(Ty::Str, Origin::Result) };
                            out(&mut d, Num::SCat, acc, *p, Vec::new(), vec![t]);
                            acc = t;
                        }
                    }
                    Core::CallNative if u.name_of(u.wide(op)[0]) == "str" && u.wide(op).len() == 2 => {
                        let (r, a) = (new_res(0)?, u.wide(op)[1]);
                        match l(a) {
                            L::Int => out(&mut d, Num::SFromI, resolve(a, line)?, NONE, Vec::new(), vec![r]),
                            L::Float => out(&mut d, Num::SFromF, resolve(a, line)?, NONE, Vec::new(), vec![r]),
                            L::Bool => out(&mut d, Num::SFromB, resolve(a, line)?, NONE, Vec::new(), vec![r]),
                            // the text of a text is that text
                            _ => {
                                let e = empty(&mut d);
                                out(&mut d, Num::SCat, resolve(a, line)?, e, Vec::new(), vec![r]);
                            }
                        }
                    }
                    Core::ListMake | Core::MapMake => {
                        let r = new_res(0)?;
                        let mut wide = Vec::new();
                        for (i, v) in u.wide(op).iter().enumerate() {
                            let key = o == Core::MapMake && i % 2 == 0;
                            let from = &u.values[*v as usize];
                            if key && (from.origin != Origin::Result || u.ops[from.producer as usize].kind() != Kind::Core(Core::ConstStr)) {
                                return Err(no("a map literal whose key is not a text of the program", line));
                            }
                            wide.push(resolve(*v, line)?);
                        }
                        out(&mut d, if o == Core::ListMake { Num::VList } else { Num::VMap }, NONE, NONE, wide, vec![r]);
                    }
                    Core::IndexSet => {
                        let w = u.wide(op);
                        let (t, k, v) = (w[0], w[1], w[2]);
                        if l(t) != L::Map || !u.params.contains(&t) || l(k) != L::Str {
                            return Err(no("an element assigned to something that is not a map slot under a text key", line));
                        }
                        if held(t) {
                            return Err(no("a write to a value held by a const", line));
                        }
                        let kind = match l(v) {
                            L::Int => Num::MapSetI,
                            L::Float => Num::MapSetF,
                            L::Bool => Num::MapSetB,
                            L::Str => Num::MapSetS,
                            L::Val => Num::MapSetV,
                            _ => return Err(no("a map value that is not a number, a bool, a text or a literal", line)),
                        };
                        out(&mut d, kind, NONE, NONE, vec![resolve(t, line)?, resolve(k, line)?, resolve(v, line)?], Vec::new());
                    }
                    Core::Index if l(op.a) == L::Map => {
                        let kind = match inf.elem_of(op.a).and_then(|e| e.ty()) {
                            Some(Ty::Int) => Num::MapGetI,
                            Some(Ty::Float) => Num::MapGetF,
                            Some(Ty::Bool) => Num::MapGetB,
                            _ => return Err(no("a read of a map whose values have no speculated number type", line)),
                        };
                        if l(op.b) != L::Str || !u.params.contains(&op.a) {
                            return Err(no("a map read under a key that is not a text", line));
                        }
                        out(&mut d, kind, resolve(op.a, line)?, resolve(op.b, line)?, Vec::new(), vec![new_res(0)?]);
                    }
                    Core::Add | Core::Sub | Core::Mul | Core::Div | Core::Rem | Core::Pow => {
                        let r = new_res(0)?;
                        if l(op.a) == L::Int && l(op.b) == L::Int {
                            let kind = match o {
                                Core::Add => Num::IAddOvf,
                                Core::Sub => Num::ISubOvf,
                                Core::Mul => Num::IMulOvf,
                                Core::Div => Num::IDiv,
                                Core::Rem => Num::IRem,
                                _ => Num::IPow,
                            };
                            out(&mut d, kind, resolve(op.a, line)?, resolve(op.b, line)?, Vec::new(), vec![r]);
                        } else {
                            let kind = match o {
                                Core::Add => Num::FAdd,
                                Core::Sub => Num::FSub,
                                Core::Mul => Num::FMul,
                                Core::Div => Num::FDiv,
                                Core::Rem => Num::FRem,
                                _ => Num::FPow,
                            };
                            let (a, b) = (as_float(&mut d, op.a)?, as_float(&mut d, op.b)?);
                            out(&mut d, kind, a, b, Vec::new(), vec![r]);
                        }
                    }
                    Core::Lt | Core::Le | Core::Gt | Core::Ge | Core::Eq | Core::Ne => {
                        let r = new_res(0)?;
                        // two numbers one of which is a float: both as floats
                        if l(op.a).num() && l(op.b).num() && (l(op.a), l(op.b)) != (L::Int, L::Int) {
                            let kind = match o {
                                Core::Eq => Num::FCmpEq,
                                Core::Ne => Num::FCmpNe,
                                Core::Lt => Num::FCmpLt,
                                Core::Le => Num::FCmpLe,
                                Core::Gt => Num::FCmpGt,
                                _ => Num::FCmpGe,
                            };
                            let (a, b) = (as_float(&mut d, op.a)?, as_float(&mut d, op.b)?);
                            out(&mut d, kind, a, b, Vec::new(), vec![r]);
                            continue;
                        }
                        let kind = match (l(op.a), o) {
                            (L::Int, Core::Eq) => Num::ICmpEq,
                            (L::Int, Core::Ne) => Num::ICmpNe,
                            (L::Int, Core::Lt) => Num::ICmpLt,
                            (L::Int, Core::Le) => Num::ICmpLe,
                            (L::Int, Core::Gt) => Num::ICmpGt,
                            (L::Int, _) => Num::ICmpGe,
                            (L::Float, Core::Eq) => Num::FCmpEq,
                            (L::Float, Core::Ne) => Num::FCmpNe,
                            (L::Float, Core::Lt) => Num::FCmpLt,
                            (L::Float, Core::Le) => Num::FCmpLe,
                            (L::Float, Core::Gt) => Num::FCmpGt,
                            (L::Float, _) => Num::FCmpGe,
                            (_, Core::Eq) => Num::BCmpEq,
                            _ => Num::BCmpNe,
                        };
                        out(&mut d, kind, resolve(op.a, line)?, resolve(op.b, line)?, Vec::new(), vec![r]);
                    }
                    Core::BitAnd | Core::BitOr | Core::BitXor | Core::Shl | Core::Shr => {
                        let kind = match o {
                            Core::BitAnd => Num::IAnd,
                            Core::BitOr => Num::IOr,
                            Core::BitXor => Num::IXor,
                            Core::Shl => Num::IShl,
                            _ => Num::IShr,
                        };
                        out(&mut d, kind, resolve(op.a, line)?, resolve(op.b, line)?, Vec::new(), vec![new_res(0)?]);
                    }
                    Core::BitNot => out(&mut d, Num::INot, resolve(op.a, line)?, NONE, Vec::new(), vec![new_res(0)?]),
                    Core::Neg => {
                        let kind = if l(op.a) == L::Int { Num::INegOvf } else { Num::FNeg };
                        out(&mut d, kind, resolve(op.a, line)?, NONE, Vec::new(), vec![new_res(0)?]);
                    }
                    Core::Not if l(op.a) == L::Bool => out(&mut d, Num::BNot, resolve(op.a, line)?, NONE, Vec::new(), vec![new_res(0)?]),
                    // only `false` and `nil` are falsy: a number is always truthy
                    Core::Not if l(op.a).num() => out(&mut d, Num::BConst, 0, NONE, Vec::new(), vec![new_res(0)?]),
                    Core::Truthy if l(op.a) == L::Bool => {}
                    Core::Truthy if l(op.a).num() => out(&mut d, Num::BConst, 1, NONE, Vec::new(), vec![new_res(0)?]),
                    Core::RangeBounds if l(op.a) == L::Int && l(op.b) == L::Int => {}
                    // a name read from the environment is only ever the callee of a call
                    // FIR knows: this function through its stable binding, a resolved native
                    Core::GlobalGet => {
                        let mut uses = Vec::new();
                        let only_callee = u.ops.iter().all(|x| {
                            u.uses(x, &mut uses);
                            let w = u.wide_or_empty(x);
                            let me = inf.self_call(x) && w[0] == res[0] && !w[1..].contains(&res[0]);
                            let native = known_call(u, facts, x).is_some() && uses.iter().filter(|v| **v == res[0]).count() == 1;
                            !uses.contains(&res[0]) || me || native
                        });
                        if !only_callee {
                            return Err(no(&format!("'{}', read from the environment, is not a function FIR knows", u.name_of(op.a)), line));
                        }
                    }
                    Core::CancelPoint => out(&mut d, Num::CancelPoint, NONE, NONE, Vec::new(), Vec::new()),
                    Core::Annot => match annot_out(u, op.a, l(op.b)) {
                        Some(fogu_core::runtime::jit::AnnOut::Ok) => {}
                        Some(fogu_core::runtime::jit::AnnOut::IntAsFloat) => out(&mut d, Num::IToF, resolve(op.b, line)?, NONE, Vec::new(), vec![new_res(0)?]),
                        // (the names of the unit are those of the new one: the same index)
                        Some(fogu_core::runtime::jit::AnnOut::Range { .. }) => out(&mut d, Num::IRange, op.a, resolve(op.b, line)?, Vec::new(), Vec::new()),
                        _ => return Err(no("a value that does not match its annotation here (the interpreter decides)", line)),
                    },
                    Core::Call | Core::CallMethod if known_call(u, facts, op).is_some() => {
                        let (k, args) = known_call(u, facts, op).unwrap();
                        let tys: Vec<L> = args.iter().map(|v| l(*v)).collect();
                        // another function of the program, compiled for these types
                        if let Known::Fn(f) = k {
                            let Some((spec, ret)) = fn_call(callee, f, &tys).and_then(|(s, r)| r.ty().map(|t| (s, t))) else {
                                return Err(no("a call of a function compiled code cannot call with these arguments", line));
                            };
                            let key = facts.natives.iter().find(|(_, x)| *x == Known::Fn(f)).map(|(n, _)| n.as_str()).unwrap_or("?");
                            let params: Vec<Ty> = tys.iter().map(|t| t.ty().unwrap()).collect();
                            let label = format!("{}({})", key, params.iter().map(|t| t.name()).collect::<Vec<_>>().join(", "));
                            let n = d.name(&label);
                            if !d.side.iter().any(|(i, _)| *i == n) {
                                d.side.push((n, Side::Fn { spec, params, ret }));
                            }
                            let mut wide = vec![n];
                            for a in args {
                                wide.push(resolve(*a, line)?);
                            }
                            out(&mut d, Num::CallFn, NONE, NONE, wide, vec![new_res(0)?]);
                            continue;
                        }
                        if known_ty(&k, &tys) == L::Top {
                            return Err(no("a native called with arguments compiled code has no form for", line));
                        }
                        // one more op of the expansion, into a new float
                        let step = |d: &mut Draft, kind: Num, a: ValueId, b: ValueId| -> ValueId {
                            let t = d.value(Ty::Float, Origin::Result);
                            out(d, kind, a, b, Vec::new(), vec![t]);
                            t
                        };
                        match (&k, args) {
                            // (what gives back its argument has no op: `plan` made it that value)
                            _ if args.len() == 1 && same_value(&k, tys[0]) => {}
                            (Known::Sized(name), [x]) => {
                                use fogu_core::runtime::ops::Sized;
                                let kind = Sized::from_name(name).unwrap();
                                let r = new_res(0)?;
                                if kind == Sized::F32 {
                                    let a = as_float(&mut d, *x)?;
                                    out(&mut d, Num::FF32, a, NONE, Vec::new(), vec![r]);
                                } else if kind.is_float() {
                                    // (a float as a float64 is itself: `plan` made it that value)
                                    out(&mut d, Num::IToF, resolve(*x, line)?, NONE, Vec::new(), vec![r]);
                                } else {
                                    // the int to convert: the value, a bool as 0 or 1, a float toward zero
                                    let whole = kind == Sized::I64;
                                    let src = match tys[0] {
                                        L::Int => resolve(*x, line)?,
                                        other => {
                                            let t = if whole { r } else { d.value(Ty::Int, Origin::Result) };
                                            out(&mut d, if other == L::Bool { Num::BToI } else { Num::FToISat }, resolve(*x, line)?, NONE, Vec::new(), vec![t]);
                                            t
                                        }
                                    };
                                    if !whole {
                                        let n = d.name(name);
                                        out(&mut d, Num::IConv, n, src, Vec::new(), vec![r]);
                                    }
                                }
                            }
                            (Known::Typed { key, entry, params, ret, fallible }, _) => {
                                let n = d.name(key);
                                if !d.side.iter().any(|(i, _)| *i == n) {
                                    d.side.push((n, Side::Typed { entry: *entry, params: params.clone(), ret: *ret, fallible: *fallible }));
                                }
                                let mut wide = vec![n];
                                for (p, x) in params.iter().zip(args) {
                                    wide.push(if *p == Ty::Float { as_float(&mut d, *x)? } else { resolve(*x, line)? });
                                }
                                out(&mut d, Num::CallTyped, NONE, NONE, wide, vec![new_res(0)?]);
                            }
                            (Known::ToInt, [x]) => out(&mut d, if tys[0] == L::Bool { Num::BToI } else { Num::FToI }, resolve(*x, line)?, NONE, Vec::new(), vec![new_res(0)?]),
                            (Known::ToFloat, [x]) => out(&mut d, Num::IToF, resolve(*x, line)?, NONE, Vec::new(), vec![new_res(0)?]),
                            (Known::Math("abs"), [x]) => out(&mut d, if tys[0] == L::Int { Num::IAbs } else { Num::FAbs }, resolve(*x, line)?, NONE, Vec::new(), vec![new_res(0)?]),
                            // a float rounded, then as an int
                            (Known::Math(name @ ("floor" | "ceil" | "trunc" | "round")), [x]) => {
                                let kind = match *name {
                                    "floor" => Num::FFloor,
                                    "ceil" => Num::FCeil,
                                    "trunc" => Num::FTrunc,
                                    _ => Num::FRound,
                                };
                                let r = step(&mut d, kind, resolve(*x, line)?, NONE);
                                out(&mut d, Num::FToI, r, NONE, Vec::new(), vec![new_res(0)?]);
                            }
                            (Known::Math(name @ ("min" | "max")), [x, y]) => out(&mut d, if *name == "min" { Num::IMin } else { Num::IMax }, resolve(*x, line)?, resolve(*y, line)?, Vec::new(), vec![new_res(0)?]),
                            (Known::Math("random"), []) => out(&mut d, Num::FRandom, NONE, NONE, Vec::new(), vec![new_res(0)?]),
                            (Known::Math("sqrt"), [x]) => {
                                let a = as_float(&mut d, *x)?;
                                out(&mut d, Num::FSqrt, a, NONE, Vec::new(), vec![new_res(0)?]);
                            }
                            // x + (y - x) * t
                            (Known::Math("lerp"), [x, y, t]) => {
                                let (a, b, t) = (as_float(&mut d, *x)?, as_float(&mut d, *y)?, as_float(&mut d, *t)?);
                                let diff = step(&mut d, Num::FSub, b, a);
                                let part = step(&mut d, Num::FMul, diff, t);
                                out(&mut d, Num::FAdd, a, part, Vec::new(), vec![new_res(0)?]);
                            }
                            (Known::Math(name), [x]) => {
                                let (n, a) = (d.name(name), as_float(&mut d, *x)?);
                                out(&mut d, Num::FCall1, n, a, Vec::new(), vec![new_res(0)?]);
                            }
                            (Known::Math(name), [x, y]) => {
                                let (n, a, b) = (d.name(name), as_float(&mut d, *x)?, as_float(&mut d, *y)?);
                                out(&mut d, Num::FCall2, NONE, NONE, vec![n, a, b], vec![new_res(0)?]);
                            }
                            _ => return Err(no("a native called in a way compiled code has no form for", line)),
                        }
                    }
                    Core::Call if inf.self_call(op) => {
                        let w = u.wide(op);
                        let mut args = Vec::new();
                        for (a, p) in w[1..].iter().zip(&u.params) {
                            if l(*a) != lat[*p as usize] {
                                return Err(no("a call of this function with other argument types", line));
                            }
                            args.push(resolve(*a, line)?);
                        }
                        out(&mut d, Num::CallSelf, NONE, NONE, args, vec![new_res(0)?]);
                    }
                    Core::CallNative if u.name_of(u.wide(op)[0]) == "print" => {
                        let w = u.wide(op);
                        let mut wide = vec![w[0]];
                        for a in &w[1..] {
                            // what is printed is a number, a bool or a text: never a slot's address
                            if !has_text(l(*a)) {
                                return Err(no("a print of something that is not a number, a bool or a text", line));
                            }
                            wide.push(resolve(*a, line)?);
                        }
                        out(&mut d, Num::CallNative, NONE, NONE, wide, vec![new_res(0)?]);
                    }
                    Core::Index | Core::Elem => {
                        let Some(t) = inf.elem_of(op.a).and_then(|e| e.ty()) else {
                            return Err(no("a read of something that is not a list slot with a known element type", line));
                        };
                        let kind = match (o, t) {
                            (Core::Index, Ty::Int) => Num::ListGetI,
                            (Core::Index, Ty::Float) => Num::ListGetF,
                            (Core::Index, Ty::Bool) => Num::ListGetB,
                            (Core::Elem, Ty::Int) if sized(op.a).is_some() => Num::SnapPkGetI,
                            (Core::Elem, Ty::Float) if sized(op.a).is_some() => Num::SnapPkGetF,
                            (Core::Elem, Ty::Bool) if sized(op.a).is_some() => Num::SnapPkGetB,
                            (Core::Elem, Ty::Int) => Num::SnapGetI,
                            (Core::Elem, Ty::Float) => Num::SnapGetF,
                            (Core::Elem, Ty::Bool) => Num::SnapGetB,
                            (Core::Elem, Ty::Str) if sized(op.a).is_none() => Num::SnapGetS,
                            _ => return Err(no("a read of an element that is not a number, a bool or (in a walk) a text", line)),
                        };
                        if l(op.b) != L::Int {
                            return Err(no("an index that is not an int", line));
                        }
                        out(&mut d, kind, resolve(op.a, line)?, resolve(op.b, line)?, Vec::new(), vec![new_res(0)?]);
                    }
                    Core::CallMethod => {
                        let w = u.wide(op);
                        let (name, recv) = (u.name_of(w[0]), w[1]);
                        let slot = u.params.contains(&recv);
                        match (l(recv), name, &w[2..]) {
                            (L::List, "len", []) if slot => out(&mut d, Num::ListLen, resolve(recv, line)?, NONE, Vec::new(), vec![new_res(0)?]),
                            (L::Map, "len", []) if slot => out(&mut d, Num::MapLen, resolve(recv, line)?, NONE, Vec::new(), vec![new_res(0)?]),
                            // the length of a text that exists: an element of the snapshot
                            (L::Str, "len", []) => {
                                let from = &u.values[recv as usize];
                                if from.origin != Origin::Result || u.ops[from.producer as usize].kind() != Kind::Core(Core::Elem) {
                                    return Err(no("the length of a text made in the loop", line));
                                }
                                out(&mut d, Num::SLen, resolve(recv, line)?, NONE, Vec::new(), vec![new_res(0)?]);
                            }
                            // (`xs.push(a, b, c)`: each value in order)
                            (L::List, "push", vs) if slot && !vs.is_empty() => {
                              if held(recv) {
                                  return Err(no("a write to a value held by a const", line));
                              }
                              for v in vs.iter() {
                                use fogu_core::runtime::array::{STORE_BOOL, STORE_FLOAT, STORE_INT};
                                let kind = match (sized(recv), l(*v)) {
                                    // a sized list: what its kind always holds is pushed as it is;
                                    // what it may refuse, with a check; the rest is the interpreter's
                                    (Some(STORE_INT), L::Int) | (Some(STORE_FLOAT), L::Int) => Num::ListPushI,
                                    (Some(STORE_FLOAT), L::Float) => Num::ListPushF,
                                    (Some(STORE_BOOL), L::Bool) => Num::ListPushB,
                                    (Some(_), L::Int) => Num::ListPushChkI,
                                    (Some(_), L::Float) => Num::ListPushChkF,
                                    (Some(_), _) => return Err(no("a push to a sized list of a value its kind does not hold", line)),
                                    (None, L::Int) => Num::ListPushI,
                                    (None, L::Float) => Num::ListPushF,
                                    (None, L::Bool) => Num::ListPushB,
                                    (None, L::Str) => Num::ListPushS,
                                    (None, L::Val) => Num::ListPushV,
                                    _ => return Err(no("a push of something that is not a number, a bool, a text or a literal", line)),
                                };
                                out(&mut d, kind, resolve(recv, line)?, resolve(*v, line)?, Vec::new(), Vec::new());
                              }
                            }
                            _ => return Err(no(&format!("the method '{}' of something that is not a slot that has it", name), line)),
                        }
                    }
                    other => return Err(no(&format!("'{}' has no fir.num form here", other.text()), line)),
                },
                Kind::Cf(c) => {
                    let mut o = DOp::new(Kind::Cf(c), line);
                    match c {
                        Cf::Try => return Err(no("'?'", line)),
                        Cf::Ret => {
                            for v in u.wide(op) {
                                o.wide.push(resolve(*v, line)?);
                            }
                        }
                        Cf::CondBr => o.a = resolve(op.a, line)?,
                        Cf::Br => {}
                        // (it stops with the loop's variables, like an op that fails)
                        Cf::NoMatch => {
                            if u.stops(oi) {
                                o.stops = true;
                                o.state = state.clone();
                            }
                        }
                    }
                    for s in u.op_succs(op) {
                        let mut args = Vec::new();
                        for v in u.succ_values(s) {
                            args.push(resolve(*v, line)?);
                        }
                        o.succs.push(DSucc { block: s.block as usize, args });
                    }
                    d.blocks[bi].ops.push(o);
                }
                Kind::Num(_) => return Err(no("a fir.num op in a fir.core unit", line)),
            }
        }
    }
    // a frame state hands each variable the loop carries back to the interpreter
    // with the type the loop compiled it for (§16.5). A variable that holds
    // another type where an op may stop (`b = x1` before a call, `b` a float
    // around the loop) cannot be handed back so: converting it would change
    // the program (an int would come back a float), so the loop is not taken
    for b in &d.blocks {
        for o in b.ops.iter().filter(|o| o.stops) {
            for (i, v) in o.state.iter().enumerate() {
                if d.results.get(i).is_some_and(|t| *t != d.values[*v as usize].ty) {
                    return Err(no("a variable the loop carries holds another type where the loop may stop", o.line));
                }
            }
        }
    }
    let unit = d.finish().0;
    linear(&unit).map_err(|e| no(&e, 0))?;
    Ok(unit)
}

/// A literal makes **one** object (§16.7): in `fir.num` the value of a
/// `v.list` / `v.map` is taken exactly once, by an op of the block that makes
/// it — a push, a write to a map, an enclosing literal. Built there, it is
/// built as many times as the program makes it; taken twice, or in a loop the
/// literal is outside of, it would be two objects where the program has one.
pub fn linear(u: &Unit) -> Result<(), String> {
    let mut made: Vec<Option<(u32, u32)>> = vec![None; u.values.len()]; // (block, uses)
    for (bi, b) in u.blocks.iter().enumerate() {
        for oi in b.first..b.end {
            let op = &u.ops[oi as usize];
            if matches!(op.kind(), Kind::Num(Num::VList | Num::VMap)) {
                made[u.result(op, 0) as usize] = Some((bi as u32, 0));
            }
        }
    }
    let mut uses = Vec::new();
    for (bi, b) in u.blocks.iter().enumerate() {
        for oi in b.first..b.end {
            let op = &u.ops[oi as usize];
            u.all_uses(oi, &mut uses);
            for (i, v) in uses.iter().enumerate() {
                if u.values[*v as usize].ty != Ty::Val {
                    continue;
                }
                let Some((at, n)) = made[*v as usize].as_mut() else {
                    return Err(format!("%{} is a new value that no literal makes", v));
                };
                *n += 1;
                let taker = match op.kind() {
                    Kind::Num(Num::VList | Num::VMap) => true,
                    Kind::Num(Num::ListPushV) => i == 1,
                    Kind::Num(Num::MapSetV) => i == 2,
                    _ => false,
                };
                if !taker || *at != bi as u32 || *n > 1 {
                    return Err(format!("the literal %{} is not taken exactly once, in its own block, by an op that stores it", v));
                }
            }
        }
    }
    Ok(())
}

/// The unit an engine compiles: the conversion, then the range facts applied
/// (`ranges::run`). With `check`, each boundary is verified and the pass checked.
pub fn specialize(g: &Group, idx: usize, facts: &Facts, check: bool) -> Result<Unit, Unsupported> {
    specialize_with(g, idx, facts, check, &mut |_, _| None)
}

/// [`specialize`], with the requester compiling the functions the unit calls.
pub fn specialize_with<'r>(g: &Group, idx: usize, facts: &Facts, check: bool, resolve: &'r mut Resolve<'r>) -> Result<Unit, Unsupported> {
    let u = convert_with(g, idx, facts, resolve)?;
    let (r, maps) = crate::ranges::run(&u);
    if check {
        let bad = |e: crate::verify::VerifyError| Unsupported { construct: format!("a fir.num unit that does not verify: {}", e), line: e.line };
        crate::verify::unit(&Group { units: vec![u.clone()] }, &u).map_err(bad)?;
        crate::verify::unit(&Group { units: vec![r.clone()] }, &r).map_err(bad)?;
        crate::passes::check_step(&u, &r, &maps, crate::passes::Step::Ranges).map_err(bad)?;
    }
    Ok(r)
}
