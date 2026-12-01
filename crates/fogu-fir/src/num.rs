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

    fn of(t: Ty) -> L {
        match t {
            Ty::Bool => L::Bool,
            Ty::Int => L::Int,
            Ty::Float => L::Float,
            Ty::List => L::List,
            _ => L::Top,
        }
    }

    fn ty(self) -> Option<Ty> {
        match self {
            L::Bool => Some(Ty::Bool),
            L::Int => Some(Ty::Int),
            L::Float => Some(Ty::Float),
            L::List => Some(Ty::List),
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
}

fn arith(a: L, b: L) -> L {
    match (a, b) {
        (L::Bot, _) | (_, L::Bot) => L::Bot,
        (L::Int, L::Int) => L::Int,
        (x, y) if x.num() && y.num() => L::Float,
        _ => L::Top,
    }
}

fn compare(a: L, b: L, eq: bool) -> L {
    match (a, b) {
        (L::Bot, _) | (_, L::Bot) => L::Bot,
        (L::Int, L::Int) | (L::Float, L::Float) => L::Bool,
        (L::Bool, L::Bool) if eq => L::Bool,
        _ => L::Top,
    }
}

struct Infer<'a> {
    u: &'a Unit,
    facts: &'a Facts,
    lat: Vec<L>,
    ret: Vec<L>,
}

impl Infer<'_> {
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
        if self.lat[v as usize] != L::List {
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
        // every value only moves up a lattice of height 2
        let bound = 2 * u.values.len() + 2;
        for _ in 0..bound {
            let mut changed = false;
            for b in &u.blocks {
                for oi in b.first..b.end {
                    let op = &u.ops[oi as usize];
                    let l = |v: ValueId| self.lat[v as usize];
                    let out: Vec<L> = match op.kind() {
                        Kind::Core(o) => match o {
                            Core::ConstInt => vec![L::Int],
                            Core::ConstFloat => vec![L::Float],
                            Core::ConstBool => vec![L::Bool],
                            Core::Add | Core::Sub | Core::Mul | Core::Div | Core::Rem | Core::Pow => vec![arith(l(op.a), l(op.b))],
                            Core::Lt | Core::Le | Core::Gt | Core::Ge => vec![compare(l(op.a), l(op.b), false)],
                            Core::Eq | Core::Ne => vec![compare(l(op.a), l(op.b), true)],
                            Core::Neg => vec![match l(op.a) {
                                L::Bool => L::Top,
                                x => x,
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
                            Core::Call if self.self_call(op) => vec![self.ret.first().copied().unwrap_or(L::Top)],
                            // a read of a list slot: the element type the loop speculates
                            Core::Index if l(op.b) == L::Int => vec![self.elem_of(op.a).unwrap_or(L::Top)],
                            Core::Index if l(op.b) == L::Bot => vec![L::Bot],
                            Core::Elem => vec![self.elem_of(op.a).unwrap_or(L::Top)],
                            Core::CallMethod => {
                                let w = u.wide(op);
                                vec![if u.name_of(w[0]) == "len" && w.len() == 2 && l(w[1]) == L::List { L::Int } else { L::Top }]
                            }
                            _ => vec![L::Top; op.nres as usize],
                        },
                        Kind::Cf(Cf::Br | Cf::CondBr) => {
                            for s in u.op_succs(op) {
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
                                let targs: Vec<ValueId> = u.args_of(s.block).to_vec();
                                for a in targs {
                                    self.set(a, L::Top, &mut changed);
                                }
                            }
                            Vec::new()
                        }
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
    matches!(kind, Kind::Num(Num::IAddOvf | Num::ISubOvf | Num::IMulOvf | Num::INegOvf | Num::IDiv | Num::IRem | Num::IPow) | Kind::Core(Core::Add | Core::Sub | Core::Mul | Core::Div | Core::Rem | Core::Pow | Core::Neg))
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
    let mut inf = Infer { u, facts, lat: vec![L::Bot; u.values.len()], ret: vec![L::Bot; u.results.len()] };
    for (p, t) in u.params.iter().zip(&facts.params) {
        inf.lat[*p as usize] = L::of(*t);
    }
    inf.run();
    let (lat, ret) = (inf.lat.clone(), inf.ret.clone());

    let mut d = Draft::new(&u.name, u.kind, Dialect::Num, &u.file);
    d.n_params = u.n_params;
    d.names = u.names.clone();
    d.live_in = u.live_in.clone();
    d.live_out = u.live_out.clone();
    d.param_ranges = facts.ranges.clone();
    for r in &ret {
        d.results.push(r.ty().ok_or_else(|| no("a result whose type is not known", 0))?);
    }
    // identity (§16.5, contract 2): a list is the program's own object, reached
    // through its slot. A variable that changes list, a list chosen where paths
    // meet or one an op makes would be another thing than a slot: not taken
    for (v, x) in lat.iter().enumerate() {
        if *x == L::List && !u.params.contains(&(v as ValueId)) {
            return Err(no("a list that is not one of the loop's own slots (a variable that changes list)", 0));
        }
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
            Kind::Core(Core::CallNative) => plan[res[0] as usize] = Plan::New(d.value(Ty::Nil, Origin::Result)),
            // `xs.push(v)`: no value in fir.num
            Kind::Core(Core::CallMethod) if u.name_of(u.wide(op)[0]) == "push" => {}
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
                if may_stop(Kind::Num(kind)) {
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
                    // the callee of a call of this function: read through a stable binding
                    Core::GlobalGet if u.name_of(op.a) == u.name && facts.self_stable && u.kind == UnitKind::Function => {
                        let mut uses = Vec::new();
                        let only_callee = u.ops.iter().all(|x| {
                            u.uses(x, &mut uses);
                            !uses.contains(&res[0]) || (inf.self_call(x) && u.wide(x)[0] == res[0] && !u.wide(x)[1..].contains(&res[0]))
                        });
                        if !only_callee {
                            return Err(no("a function used as a value", line));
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
                            (Core::Index, _) => Num::ListGetB,
                            (_, Ty::Int) => Num::SnapGetI,
                            (_, Ty::Float) => Num::SnapGetF,
                            _ => Num::SnapGetB,
                        };
                        if l(op.b) != L::Int {
                            return Err(no("an index that is not an int", line));
                        }
                        out(&mut d, kind, resolve(op.a, line)?, resolve(op.b, line)?, Vec::new(), vec![new_res(0)?]);
                    }
                    Core::CallMethod => {
                        let w = u.wide(op);
                        let (name, recv) = (u.name_of(w[0]), w[1]);
                        if l(recv) != L::List || !u.params.contains(&recv) {
                            return Err(no("a method of something that is not a list slot", line));
                        }
                        match (name, &w[2..]) {
                            ("len", []) => out(&mut d, Num::ListLen, resolve(recv, line)?, NONE, Vec::new(), vec![new_res(0)?]),
                            ("push", [v]) => {
                                let kind = match l(*v) {
                                    L::Int => Num::ListPushI,
                                    L::Float => Num::ListPushF,
                                    L::Bool => Num::ListPushB,
                                    _ => return Err(no("a push of something that is not a number or a bool", line)),
                                };
                                out(&mut d, kind, resolve(recv, line)?, resolve(*v, line)?, Vec::new(), Vec::new());
                            }
                            _ => return Err(no(&format!("the list method '{}'", name), line)),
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
    Ok(d.finish().0)
}

/// The unit an engine compiles: the conversion, then the range facts applied
/// (`ranges::run`). With `check`, each boundary is verified and the pass checked.
pub fn specialize(g: &Group, idx: usize, facts: &Facts, check: bool) -> Result<Unit, Unsupported> {
    let u = convert(g, idx, facts)?;
    let (r, maps) = crate::ranges::run(&u);
    if check {
        let bad = |e: crate::verify::VerifyError| Unsupported { construct: format!("a fir.num unit that does not verify: {}", e), line: e.line };
        crate::verify::unit(&Group { units: vec![u.clone()] }, &u).map_err(bad)?;
        crate::verify::unit(&Group { units: vec![r.clone()] }, &r).map_err(bad)?;
        crate::passes::check_step(&u, &r, &maps, crate::passes::Step::Ranges).map_err(bad)?;
    }
    Ok(r)
}
