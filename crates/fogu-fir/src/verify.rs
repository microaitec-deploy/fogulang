//! The verifier (docs/architecture/fir-prototype.md §9.1): the whole structure
//! of a group, not only its control flow. It detects and rejects; it never repairs.

use crate::ir::*;

#[derive(Debug, Clone)]
pub struct VerifyError {
    pub rule: &'static str,
    pub unit: String,
    pub op: Option<OpId>,
    pub line: u32,
    pub detail: String,
}

impl std::fmt::Display for VerifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fir verify: @{}", self.unit)?;
        if let Some(op) = self.op {
            write!(f, " op {} (line {})", op, self.line)?;
        }
        write!(f, ": {}: {}", self.rule, self.detail)
    }
}

pub fn group(g: &Group) -> Result<(), VerifyError> {
    for u in &g.units {
        unit(g, u)?;
    }
    Ok(())
}

struct V<'a> {
    g: &'a Group,
    u: &'a Unit,
}

type R = Result<(), VerifyError>;

/// How many results an op of this kind has (`None`: it depends on the op).
fn nres_of(kind: Kind) -> Option<u8> {
    Some(match kind {
        Kind::Cf(_) => 0,
        Kind::Core(Core::Unpack) => return None,
        Kind::Core(Core::RangeBounds) => 2,
        Kind::Core(Core::GlobalSet | Core::CellSet | Core::DeferPush | Core::DeferPushMethod | Core::IndexSet | Core::CancelPoint) => 0,
        Kind::Num(Num::IRange | Num::CancelPoint | Num::ListPushI | Num::ListPushF | Num::ListPushB | Num::ListPushS | Num::ListPushV | Num::ListPushChkI | Num::ListPushChkF | Num::MapSetI | Num::MapSetF | Num::MapSetB | Num::MapSetS | Num::MapSetV) => 0,
        _ => 1,
    })
}

/// The types an op of this kind takes, when they are fixed.
fn operand_tys(kind: Kind) -> Option<&'static [Ty]> {
    use Ty::*;
    Some(match kind {
        Kind::Cf(Cf::CondBr) => &[Bool],
        Kind::Core(Core::CellGet) => &[Cell],
        Kind::Core(Core::CellSet) => &[Cell, Any],
        Kind::Core(Core::ErrorTrace) => &[Error],
        Kind::Num(o) => match o {
            Num::IAdd | Num::ISub | Num::IMul | Num::IAddOvf | Num::ISubOvf | Num::IMulOvf | Num::IDiv | Num::IRem | Num::IPow | Num::IAnd | Num::IOr | Num::IXor | Num::IShl | Num::IShr => &[Int, Int],
            Num::INot => &[Int],
            Num::ICmpEq | Num::ICmpNe | Num::ICmpLt | Num::ICmpLe | Num::ICmpGt | Num::ICmpGe => &[Int, Int],
            Num::FAdd | Num::FSub | Num::FMul | Num::FDiv | Num::FRem | Num::FPow => &[Float, Float],
            Num::FCmpEq | Num::FCmpNe | Num::FCmpLt | Num::FCmpLe | Num::FCmpGt | Num::FCmpGe => &[Float, Float],
            Num::BCmpEq | Num::BCmpNe => &[Bool, Bool],
            Num::INegOvf | Num::IToF | Num::IAbs | Num::IRange | Num::IConv => &[Int],
            Num::FToISat | Num::FF32 => &[Float],
            Num::FSqrt | Num::FAbs | Num::FFloor | Num::FCeil | Num::FTrunc | Num::FRound | Num::FToI | Num::FCall1 => &[Float],
            Num::FCall2 => &[Float, Float],
            Num::BToI => &[Bool],
            Num::IMin | Num::IMax => &[Int, Int],
            Num::ListLen => &[List],
            Num::SCat => &[Str, Str],
            Num::SFromI => &[Int],
            Num::SFromF => &[Float],
            Num::SFromB => &[Bool],
            Num::SLen => &[Str],
            Num::ListPushS => &[List, Str],
            Num::MapLen => &[Map],
            Num::MapGetI | Num::MapGetF | Num::MapGetB => &[Map, Str],
            Num::MapSetI => &[Map, Str, Int],
            Num::MapSetF => &[Map, Str, Float],
            Num::MapSetB => &[Map, Str, Bool],
            Num::MapSetS => &[Map, Str, Str],
            Num::MapSetV => &[Map, Str, Val],
            Num::ListPushV => &[List, Val],
            Num::SnapPkGetI | Num::SnapPkGetF | Num::SnapPkGetB | Num::ListPushChkI => &[List, Int],
            Num::ListPushChkF => &[List, Float],
            Num::ListGetI | Num::ListGetF | Num::ListGetB | Num::SnapGetI | Num::SnapGetF | Num::SnapGetB | Num::ListPushI => &[List, Int],
            Num::ListPushF => &[List, Float],
            Num::ListPushB => &[List, Bool],
            Num::FNeg => &[Float],
            Num::BNot => &[Bool],
            _ => return None,
        },
        _ => return None,
    })
}

fn accepts(want: Ty, got: Ty) -> bool {
    want == Ty::Any || want == got
}

pub fn unit(g: &Group, u: &Unit) -> R {
    let v = V { g, u };
    v.shape()?;
    v.values()?;
    v.objects()?;
    v.ops()?;
    v.control_flow()?;
    v.states()?;
    v.ssa()
}

impl V<'_> {
    fn err<T>(&self, rule: &'static str, op: Option<OpId>, detail: String) -> Result<T, VerifyError> {
        Err(VerifyError { rule, unit: self.u.name.clone(), op, line: op.map(|o| self.u.lines[o as usize]).unwrap_or(0), detail })
    }

    fn shape(&self) -> R {
        let u = self.u;
        match u.kind {
            UnitKind::Function if u.results.len() != 1 => return self.err("unit.kind", None, format!("a function with {} results", u.results.len())),
            UnitKind::Loop if u.n_captures != 0 => return self.err("unit.kind", None, "a loop with captures".into()),
            UnitKind::Loop if u.results.len() != u.live_out.len() || u.live_in.len() != u.n_params as usize => {
                return self.err("unit.kind", None, "a loop whose signature does not match its live variables".into());
            }
            _ => {}
        }
        if u.params.len() != (u.n_params + u.n_captures) as usize {
            return self.err("unit.params", None, "the parameter list does not match the counts".into());
        }
        for (i, p) in u.params.iter().enumerate() {
            let Some(info) = u.values.get(*p as usize) else {
                return self.err("unit.params", None, format!("parameter {} is not a value", i));
            };
            let (origin, index) = if (i as u32) < u.n_params { (Origin::Param, i as u32) } else { (Origin::Capture, i as u32 - u.n_params) };
            if info.origin != origin || info.index != index {
                return self.err("unit.params", None, format!("%{} is not {:?} {}", p, origin, index));
            }
        }
        if u.blocks.is_empty() {
            return self.err("cf.terminator", None, "a unit without blocks".into());
        }
        for n in u.live_in.iter().chain(&u.live_out) {
            if *n as usize >= u.names.len() {
                return self.err("unit.names", None, "a live variable without a name".into());
            }
        }
        Ok(())
    }

    fn values(&self) -> R {
        let u = self.u;
        let mut defs = vec![0u32; u.values.len()];
        let mut def = |v: ValueId| {
            if let Some(d) = defs.get_mut(v as usize) {
                *d += 1;
            }
        };
        u.params.iter().for_each(|p| def(*p));
        u.block_args.iter().for_each(|a| def(*a));
        for op in &u.ops {
            if Kind::decode(op.kind).is_none() {
                return self.err("unit.dialect", None, format!("an unknown op kind {:#x}", op.kind));
            }
            for r in u.results(op) {
                def(r);
            }
        }
        for (i, d) in defs.iter().enumerate() {
            if *d != 1 {
                return self.err("value.single_def", None, format!("%{} has {} definitions", i, d));
            }
        }
        for (i, info) in u.values.iter().enumerate() {
            let ok = match info.origin {
                Origin::Result => u.ops.get(info.producer as usize).is_some_and(|op| u.results(op).nth(info.index as usize) == Some(i as u32)),
                Origin::BlockArg => (info.producer as usize) < u.blocks.len() && u.args_of(info.producer).get(info.index as usize) == Some(&(i as u32)),
                Origin::Param => u.params.get(info.index as usize) == Some(&(i as u32)),
                Origin::Capture => u.params.get((u.n_params + info.index) as usize) == Some(&(i as u32)),
            };
            if !ok {
                return self.err("value.origin", None, format!("%{} does not come from where it says ({:?} {} of {})", i, info.origin, info.index, info.producer));
            }
        }
        Ok(())
    }

    /// Identity (§16.5, contract 2): in `fir.num` a list is one of the unit's
    /// parameters — the program's own object in its slot. No op makes one, no
    /// block receives one, and the unit hands none back.
    fn objects(&self) -> R {
        let u = self.u;
        if u.dialect != Dialect::Num {
            return Ok(());
        }
        for (v, info) in u.values.iter().enumerate() {
            let op = (info.origin == Origin::Result).then_some(info.producer);
            if matches!(info.ty, Ty::List | Ty::Map) && info.origin != Origin::Param {
                return self.err("object.identity", op, format!("%{} is a {} that is not a parameter of the unit", v, info.ty.name()));
            }
            // a text is an expression: what an op of texts says, never a variable
            // that goes around (a parameter, an argument of a block)
            if info.ty == Ty::Str {
                let made = info.origin == Origin::Result && matches!(u.ops[info.producer as usize].kind(), Kind::Num(Num::SConst | Num::SCat | Num::SFromI | Num::SFromF | Num::SFromB | Num::SnapGetS));
                if !made {
                    return self.err("text.expression", op, format!("%{} is a text that no op of texts makes", v));
                }
            }
        }
        if u.results.iter().any(|t| matches!(t, Ty::List | Ty::Map | Ty::Str | Ty::Val)) {
            return self.err("object.identity", None, "a unit that hands a list, a map or a text back".into());
        }
        // a call of another function: the arguments its code was compiled for, its result
        for (oi, op) in u.ops.iter().enumerate() {
            if op.kind() != Kind::Num(Num::CallFn) {
                continue;
            }
            let w = u.wide(op);
            let Some(Side::Fn { params, ret, .. }) = u.side_of(w[0]) else {
                return self.err("call.signature", Some(oi as OpId), "a call of a function the unit does not describe".into());
            };
            let args_ok = w.len() - 1 == params.len() && w[1..].iter().zip(params).all(|(v, p)| u.values.get(*v as usize).is_some_and(|i| i.ty == *p));
            if !args_ok || u.values[u.result(op, 0) as usize].ty != *ret {
                return self.err("call.signature", Some(oi as OpId), format!("'{}' is not called with the types it was compiled for", u.name_of(w[0])));
            }
        }
        // a literal makes one object: it has one taker, in the block that makes it
        if let Err(e) = crate::num::linear(u) {
            return self.err("value.linear", None, e);
        }
        // the length of a text is read from a text that exists: an element of the snapshot
        for (oi, op) in u.ops.iter().enumerate() {
            if op.kind() == Kind::Num(Num::SLen) {
                let from = u.values.get(op.a as usize).filter(|i| i.origin == Origin::Result).map(|i| u.ops[i.producer as usize].kind());
                if from != Some(Kind::Num(Num::SnapGetS)) {
                    return self.err("text.reference", Some(oi as OpId), "'s.len' of a text that is not an element of the snapshot".into());
                }
            }
        }
        Ok(())
    }

    /// Frame states (§16.5): only on an op that may stop, in a loop unit, one
    /// value per variable the loop carries, of that variable's type.
    fn states(&self) -> R {
        let u = self.u;
        let mut last: Option<OpId> = None;
        for s in &u.states {
            if s.op as usize >= u.ops.len() || last.is_some_and(|l| l >= s.op) || (s.at + s.n) as usize > u.state_vals.len() {
                return self.err("state.shape", None, "the table of frame states is not ordered by op, or reaches outside the unit".into());
            }
            last = Some(s.op);
            let kind = u.ops[s.op as usize].kind();
            if !crate::num::may_stop(kind) {
                return self.err("state.op", Some(s.op), format!("'{}' cannot stop: it takes no frame state", kind.text()));
            }
            if u.kind != UnitKind::Loop || s.n as usize != u.live_out.len() {
                return self.err("state.complete", Some(s.op), format!("a frame state of {} values, for {} variables the loop carries", s.n, u.live_out.len()));
            }
            for (i, v) in u.state_of(s.op).iter().enumerate() {
                self.exists(s.op, *v)?;
                let (want, got) = (u.results[i], u.values[*v as usize].ty);
                if u.dialect == Dialect::Num && want != got {
                    return self.err("state.types", Some(s.op), format!("'{}' is a {}, its value in the frame state (%{}) a {}", u.name_of(u.live_out[i]), want.name(), v, got.name()));
                }
            }
        }
        Ok(())
    }

    fn exists(&self, oi: OpId, v: ValueId) -> R {
        if (v as usize) < self.u.values.len() { Ok(()) } else { self.err("value.exists", Some(oi), format!("%{} is not a value of the unit", v)) }
    }

    fn ops(&self) -> R {
        let u = self.u;
        let mut uses = Vec::new();
        for (oi, op) in u.ops.iter().enumerate() {
            let oi = oi as OpId;
            let kind = op.kind();
            let in_dialect = match kind {
                Kind::Cf(_) => true,
                Kind::Core(_) => u.dialect == Dialect::Core,
                Kind::Num(_) => u.dialect == Dialect::Num,
            };
            if !in_dialect {
                return self.err("unit.dialect", Some(oi), format!("'{}' in a {} unit", kind.text(), u.dialect.name()));
            }
            if u.lines[oi as usize] == 0 {
                return self.err("op.position", Some(oi), format!("'{}' has no line", kind.text()));
            }
            // results
            let want = match nres_of(kind) {
                Some(n) => n as u32,
                None => {
                    let n = op.b & !UNPACK_LITERAL;
                    if n == 0 || n > 255 {
                        return self.err("op.immediates", Some(oi), format!("unpack into {} values", n));
                    }
                    n
                }
            };
            if op.nres as u32 != want {
                return self.err("op.results", Some(oi), format!("'{}' has {} results, its kind has {}", kind.text(), op.nres, want));
            }
            if op.nres > 0 && u.values[u.result(op, 0) as usize].ty != op.ty {
                return self.err("value.type_cache", Some(oi), "the op's type is not its first result's".into());
            }
            // operands
            match kind.shape() {
                Shape::Imm => match kind {
                    Kind::Core(Core::ConstNil) => {}
                    Kind::Core(Core::ConstBool) | Kind::Num(Num::BConst) => {
                        if op.a > 1 {
                            return self.err("op.immediates", Some(oi), "a boolean constant that is not 0 or 1".into());
                        }
                    }
                    _ => {
                        let ok = match (kind, u.consts.get(op.a as usize)) {
                            (Kind::Core(Core::ConstInt) | Kind::Num(Num::IConst), Some(Const::Int(_))) => true,
                            (Kind::Core(Core::ConstFloat) | Kind::Num(Num::FConst), Some(Const::Float(_))) => true,
                            (Kind::Core(Core::ConstStr) | Kind::Num(Num::SConst), Some(Const::Str(_))) => true,
                            _ => false,
                        };
                        if !ok {
                            return self.err("op.immediates", Some(oi), format!("'{}' without a constant of its type", kind.text()));
                        }
                    }
                },
                Shape::Name | Shape::NameValue => {
                    if op.a as usize >= u.names.len() {
                        return self.err("unit.names", Some(oi), "a name that is not in the unit's table".into());
                    }
                }
                Shape::Wide(lead) => {
                    if (op.a as usize + op.b as usize) > u.operands.len() {
                        return self.err("op.operands", Some(oi), "operands outside the unit".into());
                    }
                    let w = u.wide(op);
                    match lead {
                        Lead::Name => {
                            if w.first().is_none_or(|n| *n as usize >= u.names.len()) {
                                return self.err("unit.names", Some(oi), "a name that is not in the unit's table".into());
                            }
                        }
                        Lead::Unit => {
                            let Some(target) = w.first().and_then(|i| self.g.units.get(*i as usize)) else {
                                return self.err("group.refs", Some(oi), "a closure of a unit that is not in the group".into());
                            };
                            let caps = &w[1..];
                            if caps.len() != target.n_captures as usize {
                                return self.err("closure.captures", Some(oi), format!("{} captures given, @{} takes {}", caps.len(), target.name, target.n_captures));
                            }
                            for (i, c) in caps.iter().enumerate() {
                                self.exists(oi, *c)?;
                                if caps[..i].contains(c) {
                                    return self.err("closure.captures", Some(oi), format!("%{} is captured twice", c));
                                }
                                let want = target.values[target.params[target.n_params as usize + i] as usize].ty;
                                if !accepts(want, u.values[*c as usize].ty) {
                                    return self.err("closure.captures", Some(oi), format!("capture {} is not a {}", i, want.name()));
                                }
                            }
                        }
                        Lead::Value if w.is_empty() => return self.err("op.operands", Some(oi), "a call without a callee".into()),
                        _ => {}
                    }
                    if kind == Kind::Core(Core::DeferPushMethod) && w.len() < 2 {
                        return self.err("op.operands", Some(oi), "a deferred method call without a receiver".into());
                    }
                }
                _ => {}
            }
            if matches!(kind, Kind::Core(Core::DeferPush | Core::DeferPushMethod)) && !u.defers {
                return self.err("op.effects", Some(oi), "a deferred action in a unit that is not marked 'defers'".into());
            }
            u.uses(op, &mut uses);
            for v in &uses {
                self.exists(oi, *v)?;
            }
            if let Some(tys) = operand_tys(kind) {
                for (want, v) in tys.iter().zip(&uses) {
                    if !accepts(*want, u.values[*v as usize].ty) {
                        return self.err("op.operands", Some(oi), format!("'{}' takes a {}, %{} is a {}", kind.text(), want.name(), v, u.values[*v as usize].ty.name()));
                    }
                }
            }
        }
        Ok(())
    }

    fn control_flow(&self) -> R {
        let u = self.u;
        let mut preds = vec![0u32; u.blocks.len()];
        for (bi, b) in u.blocks.iter().enumerate() {
            if b.first >= b.end {
                return self.err("cf.terminator", None, format!("^b{} is empty", bi));
            }
            for oi in b.first..b.end {
                let last = oi + 1 == b.end;
                if u.ops[oi as usize].kind().is_terminator() != last {
                    return self.err("cf.terminator", Some(oi), format!("^b{} must end with its only terminator", bi));
                }
            }
            let oi = b.end - 1;
            let op = &u.ops[oi as usize];
            let kind = op.kind();
            for s in u.op_succs(op) {
                let Some(_) = u.blocks.get(s.block as usize) else {
                    return self.err("cf.targets", Some(oi), format!("^b{} is not a block of the unit", s.block));
                };
                if s.block == 0 {
                    return self.err("cf.block_args", Some(oi), "a branch to the entry block".into());
                }
                preds[s.block as usize] += 1;
                let targs = u.args_of(s.block);
                if kind == Kind::Cf(Cf::Try) {
                    if s.nargs != 0 || targs.len() != 1 {
                        return self.err("cf.block_args", Some(oi), "a target of 'try' must have exactly one argument, which 'try' defines".into());
                    }
                    continue;
                }
                let passed = u.succ_values(s);
                if passed.len() != targs.len() {
                    return self.err("cf.block_args", Some(oi), format!("{} values passed to ^b{}, which has {} arguments", passed.len(), s.block, targs.len()));
                }
                for (p, a) in passed.iter().zip(targs) {
                    self.exists(oi, *p)?;
                    if !accepts(u.values[*a as usize].ty, u.values[*p as usize].ty) {
                        return self.err("cf.block_args", Some(oi), format!("%{} passed to ^b{} is not a {}", p, s.block, u.values[*a as usize].ty.name()));
                    }
                }
            }
            if kind == Kind::Cf(Cf::Ret) {
                let w = u.wide(op);
                let ok = match u.kind {
                    UnitKind::Function => w.len() == 1,
                    UnitKind::Loop => w.len() == u.results.len(),
                };
                if !ok {
                    return self.err("cf.returns", Some(oi), format!("'ret' with {} values in a {:?}", w.len(), u.kind));
                }
                for (v, t) in w.iter().zip(&u.results) {
                    self.exists(oi, *v)?;
                    if !accepts(*t, u.values[*v as usize].ty) {
                        return self.err("cf.returns", Some(oi), format!("'ret' of a {}, the unit returns a {}", u.values[*v as usize].ty.name(), t.name()));
                    }
                }
            }
        }
        if !u.args_of(0).is_empty() {
            return self.err("cf.block_args", None, "the entry block has arguments".into());
        }
        // a target of 'try' has no other predecessor
        for b in &u.blocks {
            let op = &u.ops[b.end as usize - 1];
            if op.kind() == Kind::Cf(Cf::Try) {
                for s in u.op_succs(op) {
                    if preds[s.block as usize] != 1 {
                        return self.err("cf.block_args", Some(b.end - 1), format!("^b{} is a target of 'try' and of another branch", s.block));
                    }
                }
            }
        }
        // reachable
        let mut seen = vec![false; u.blocks.len()];
        let mut stack = vec![0u32];
        seen[0] = true;
        while let Some(b) = stack.pop() {
            for s in u.op_succs(u.terminator(b)) {
                if !seen[s.block as usize] {
                    seen[s.block as usize] = true;
                    stack.push(s.block);
                }
            }
        }
        if let Some(b) = seen.iter().position(|s| !s) {
            return self.err("cf.reachable", None, format!("^b{} cannot be reached from the entry", b));
        }
        Ok(())
    }

    fn ssa(&self) -> R {
        let u = self.u;
        let dom = u.dominators();
        // where each value is defined: (block, position); -1: at the start of the block
        let mut at: Vec<(u32, i64)> = vec![(0, -1); u.values.len()];
        for (bi, b) in u.blocks.iter().enumerate() {
            for a in u.args_of(bi as u32) {
                at[*a as usize] = (bi as u32, -1);
            }
            for oi in b.first..b.end {
                for r in u.results(&u.ops[oi as usize]) {
                    at[r as usize] = (bi as u32, oi as i64);
                }
            }
        }
        let mut uses = Vec::new();
        for (bi, b) in u.blocks.iter().enumerate() {
            for oi in b.first..b.end {
                // (a frame state is read where the op is: its values must be defined there too)
                u.all_uses(oi, &mut uses);
                for v in &uses {
                    let (db, dp) = at[*v as usize];
                    if db == bi as u32 {
                        if dp >= oi as i64 {
                            return self.err("ssa.dominance", Some(oi), format!("%{} is used before its definition", v));
                        }
                    } else if !dom[bi][db as usize] {
                        return self.err("ssa.cross_block", Some(oi), format!("%{} is defined in ^b{}, which does not dominate ^b{}", v, db, bi));
                    }
                }
            }
        }
        Ok(())
    }
}
