//! The passes of the prototype and the check that follows each step
//! (docs/architecture/fir-prototype.md §9.2, §9.3).
//!
//! A step is `dce`, or `fold` followed at once by `cleanup` (fold may leave a
//! block unreachable). None moves an op to another block.

use crate::effects;
use crate::ir::*;
use crate::sem;
use crate::verify::{self, VerifyError};
use fogu_core::runtime::value::Value;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Dce,
    FoldCleanup,
    /// `ranges::run`: a checked op whose result provably fits becomes unchecked
    Ranges,
}

/// Removes ops whose effects are pure or `Alloc` and whose results are unused.
pub fn dce(u: &Unit) -> (Unit, Maps) {
    let mut d = Draft::from_unit(u);
    loop {
        let mut uses = vec![0u32; d.values.len()];
        for b in &mut d.blocks {
            for o in &mut b.ops {
                o.for_each_use(|v| uses[*v as usize] += 1);
            }
        }
        let mut removed = false;
        for b in &mut d.blocks {
            b.ops.retain(|o| {
                // an op without results is there for what it does (a store, a registration): it stays
                let keep = o.kind.is_terminator() || o.res.is_empty() || o.res.iter().any(|r| uses[*r as usize] > 0) || !effects::removable(&effects::of(u, &u.ops[o.origin as usize]));
                removed |= !keep;
                keep
            });
        }
        if !removed {
            break;
        }
    }
    d.finish()
}

fn const_op(d: &mut Draft, v: &Value, line: u32) -> Option<DOp> {
    let (kind, a) = match v {
        Value::Int(n) => (Core::ConstInt, d.konst(Const::Int(*n))),
        Value::Float(x) => (Core::ConstFloat, d.konst(Const::Float(*x))),
        Value::Bool(b) => (Core::ConstBool, *b as u32),
        Value::Nil => (Core::ConstNil, 0),
        Value::Str(s) => (Core::ConstStr, d.konst(Const::Str(s.to_string().into()))),
        _ => return None,
    };
    let mut op = DOp::new(Kind::Core(kind), line);
    op.a = a;
    Some(op)
}

fn value_ty(v: &Value) -> Ty {
    match v {
        Value::Int(_) => Ty::Int,
        Value::Float(_) => Ty::Float,
        Value::Bool(_) => Ty::Bool,
        Value::Nil => Ty::Nil,
        Value::Str(_) => Ty::Str,
        _ => Ty::Any,
    }
}

/// Constant operands: a pure op becomes its constant, an op that may fail only
/// when it does not, and a `cond_br` on a constant a `br`. Then `cleanup`.
pub fn fold_cleanup(u: &Unit) -> (Unit, Maps) {
    let mut d = Draft::from_unit(u);
    if u.dialect == Dialect::Core {
        for bi in 0..d.blocks.len() {
            for oi in 0..d.blocks[bi].ops.len() {
                let (origin, line) = (d.blocks[bi].ops[oi].origin, d.blocks[bi].ops[oi].line);
                let src = &u.ops[origin as usize];
                if src.kind() == Kind::Cf(Cf::CondBr) {
                    if let Some(Value::Bool(c)) = sem::constant_value(u, src.a) {
                        let taken = d.blocks[bi].ops[oi].succs[if c { 0 } else { 1 }].clone();
                        let mut op = DOp::new(Kind::Cf(Cf::Br), line);
                        op.origin = origin;
                        op.succs = vec![taken];
                        d.blocks[bi].ops[oi] = op;
                    }
                    continue;
                }
                if let Some(Ok(v)) = sem::fold(u, src) {
                    if let Some(mut op) = const_op(&mut d, &v, line) {
                        op.origin = origin;
                        op.res = d.blocks[bi].ops[oi].res.clone();
                        d.values[op.res[0] as usize].ty = value_ty(&v);
                        d.blocks[bi].ops[oi] = op;
                    }
                }
            }
        }
    }
    cleanup(d)
}

/// `cleanup` alone (a unit that is already clean comes back the same).
pub fn cleanup_only(u: &Unit) -> (Unit, Maps) {
    cleanup(Draft::from_unit(u))
}

fn cleanup(mut d: Draft) -> (Unit, Maps) {
    // 1. unreachable blocks
    let mut seen = vec![false; d.blocks.len()];
    let mut stack = vec![0usize];
    seen[0] = true;
    while let Some(b) = stack.pop() {
        if let Some(t) = d.blocks[b].ops.last() {
            for s in &t.succs {
                if !seen[s.block] {
                    seen[s.block] = true;
                    stack.push(s.block);
                }
            }
        }
    }
    for (b, s) in seen.iter().enumerate() {
        if !s {
            d.blocks[b].dead = true;
        }
    }
    // 2. merge B into P: P != B, P ends with `br B`, P is B's only predecessor, B is not the entry
    let mut subst: HashMap<ValueId, ValueId> = HashMap::new();
    let mut merged: Vec<(u32, u32)> = Vec::new();
    loop {
        let mut preds = vec![0u32; d.blocks.len()];
        for b in d.blocks.iter().filter(|b| !b.dead) {
            if let Some(t) = b.ops.last() {
                for s in &t.succs {
                    preds[s.block] += 1;
                }
            }
        }
        let found = (0..d.blocks.len()).find_map(|p| {
            let b = &d.blocks[p];
            let t = b.ops.last()?;
            if b.dead || t.kind != Kind::Cf(Cf::Br) {
                return None;
            }
            let target = t.succs[0].block;
            // (the entry of a loop unit stays what it is — the way into the loop's header —
            // even when the loop turns out to have no way back: whoever compiles it finds the header there)
            let into_loop_entry = d.kind == UnitKind::Loop && p == 0;
            (target != p && target != 0 && preds[target] == 1 && !into_loop_entry).then_some((p, target))
        });
        let Some((p, b)) = found else { break };
        let br = d.blocks[p].ops.pop().unwrap();
        let args = std::mem::take(&mut d.blocks[b].args);
        for (a, x) in args.iter().zip(&br.succs[0].args) {
            subst.insert(*a, *x);
        }
        let ops = std::mem::take(&mut d.blocks[b].ops);
        d.blocks[p].ops.extend(ops);
        d.blocks[b].dead = true;
        merged.push((d.blocks[b].origin, d.blocks[p].origin));
    }
    if !subst.is_empty() {
        let resolve = |mut v: ValueId| {
            while let Some(n) = subst.get(&v) {
                v = *n;
            }
            v
        };
        for b in &mut d.blocks {
            for o in &mut b.ops {
                o.for_each_use(|v| *v = resolve(*v));
            }
        }
    }
    let (u, mut maps) = d.finish();
    maps.merged = merged;
    (u, maps)
}

/// Runs the steps on every unit of a group, verifying and checking each
/// boundary when `check` is set.
pub fn optimize(g: &Group, check: bool) -> Result<Group, VerifyError> {
    let mut out = g.clone();
    for i in 0..out.units.len() {
        for step in [Step::Dce, Step::FoldCleanup, Step::FoldCleanup, Step::Dce] {
            let (after, maps) = match step {
                Step::Dce => dce(&out.units[i]),
                Step::FoldCleanup => fold_cleanup(&out.units[i]),
                Step::Ranges => crate::ranges::run(&out.units[i]),
            };
            let before = std::mem::replace(&mut out.units[i], after);
            if check {
                verify::unit(&out, &out.units[i])?;
                check_step(&before, &out.units[i], &maps, step)?;
            }
        }
    }
    Ok(out)
}

fn fail<T>(u: &Unit, rule: &'static str, op: Option<OpId>, detail: String) -> Result<T, VerifyError> {
    Err(VerifyError { rule, unit: u.name.clone(), op, line: op.map(|o| u.lines[o as usize]).unwrap_or(0), detail })
}

fn block_of(u: &Unit, op: OpId) -> u32 {
    u.blocks.iter().position(|b| b.first <= op && op < b.end).unwrap() as u32
}

/// The pass check (§9.2): what a step did, read through its maps.
pub fn check_step(before: &Unit, after: &Unit, maps: &Maps, step: Step) -> Result<(), VerifyError> {
    // where a block of `before` went: itself, or the block it was merged into (transitively)
    let root = |mut b: u32| -> (u32, u32) {
        let mut hops = 0;
        while let Some((_, p)) = maps.merged.iter().find(|(x, _)| *x == b) {
            b = *p;
            hops += 1;
        }
        (b, hops)
    };
    // the value a use of `before` must be after the step
    let expected = |mut v: ValueId| -> Option<ValueId> {
        loop {
            let n = maps.values[v as usize];
            if n != NONE {
                return Some(n);
            }
            // an argument of a merged block: what its predecessor passed
            let info = &before.values[v as usize];
            if info.origin != Origin::BlockArg {
                return None;
            }
            maps.merged.iter().find(|(x, _)| *x == info.producer)?;
            // its predecessor before the step: the one block still alive that branched to it
            // (through the successor a constant condition selects, if fold chose one)
            let alive = |q: u32| maps.blocks[q as usize] != NONE || maps.merged.iter().any(|(x, _)| *x == q);
            let s = (0..before.blocks.len() as u32).filter(|q| alive(*q)).find_map(|q| {
                let t = before.terminator(q);
                let ss = before.op_succs(t);
                if t.kind() == Kind::Cf(Cf::CondBr) {
                    if let Some(Value::Bool(c)) = sem::constant_value(before, t.a) {
                        let taken = &ss[if c { 0 } else { 1 }];
                        return (taken.block == info.producer).then_some(taken);
                    }
                }
                ss.iter().find(|s| s.block == info.producer)
            })?;
            v = before.succ_values(s)[info.index as usize];
        }
    };
    let mut origin_of = vec![NONE; after.ops.len()];
    let (mut bu, mut au) = (Vec::new(), Vec::new());
    for (old, new) in maps.ops.iter().enumerate() {
        let old = old as OpId;
        let op = &before.ops[old as usize];
        if *new == NONE {
            // removals
            let bb = block_of(before, old);
            let allowed = match step {
                Step::Dce => !op.kind().is_terminator() && op.nres > 0 && effects::removable(&effects::of(before, op)),
                Step::Ranges => false,
                Step::FoldCleanup => {
                    // (a chain of merges: the block the branch was in may itself have been merged)
                    let merged_br = op.kind().is_terminator() && before.op_succs(op).iter().any(|s| maps.merged.iter().any(|(b, p)| *b == s.block && root(*p).0 == root(bb).0));
                    let unreachable = maps.blocks[bb as usize] == NONE && !maps.merged.iter().any(|(b, _)| *b == bb);
                    merged_br || unreachable
                }
            };
            if !allowed {
                return fail(before, "pass.removal", Some(old), format!("'{}' may not be removed by {:?}", op.kind().text(), step));
            }
            continue;
        }
        origin_of[*new as usize] = old;
        let nop = &after.ops[*new as usize];
        // placement
        let (rb, _) = root(block_of(before, old));
        if maps.blocks[rb as usize] != block_of(after, *new) {
            return fail(before, "pass.placement", Some(old), format!("'{}' moved to another block", op.kind().text()));
        }
        // the frame state: the same values while the op may stop, gone only with the op's check
        let (bs, ast) = (before.state_of(old), after.state_of(*new));
        let (b_stops, a_stops) = (before.stops(old), after.stops(*new));
        let kept = nop.kind() == op.kind() && a_stops && bs.len() == ast.len() && bs.iter().zip(ast).all(|(b, a)| expected(*b) == Some(*a));
        let dropped = nop.kind() != op.kind() && !a_stops && !crate::num::may_stop(nop.kind());
        if b_stops && !kept && !dropped || !b_stops && a_stops {
            return fail(before, "pass.state", Some(old), format!("the frame state of '{}' was lost or changed", op.kind().text()));
        }
        if nop.kind() == op.kind() {
            // data dependences
            before.uses(op, &mut bu);
            after.uses(nop, &mut au);
            if bu.len() != au.len() {
                return fail(before, "pass.data", Some(old), "the op lost or gained operands".into());
            }
            for (b, a) in bu.iter().zip(&au) {
                if expected(*b) != Some(*a) {
                    return fail(before, "pass.data", Some(old), format!("a use of %{} now reads another value", b));
                }
            }
        } else if step == Step::FoldCleanup {
            // a fold: the constant is what the original op gives
            let ok = match (op.kind(), nop.kind()) {
                (Kind::Cf(Cf::CondBr), Kind::Cf(Cf::Br)) => match sem::constant_value(before, op.a) {
                    Some(Value::Bool(c)) => {
                        let taken = &before.op_succs(op)[if c { 0 } else { 1 }];
                        let now = &after.op_succs(nop)[0];
                        let (tb, _) = root(taken.block);
                        maps.blocks[tb as usize] == now.block || maps.merged.iter().any(|(b, _)| *b == taken.block)
                    }
                    _ => false,
                },
                _ => match (sem::fold(before, op), sem::constant(after, nop)) {
                    (Some(Ok(want)), Some(got)) => sem::same(&want, &got),
                    _ => false,
                },
            };
            if !ok {
                return fail(before, "pass.fold", Some(old), format!("'{}' was replaced by something it does not evaluate to", op.kind().text()));
            }
        } else if step == Step::Ranges {
            // only a checked op that the analysis proves, into its unchecked form, same operands
            let pair = matches!((op.kind(), nop.kind()), (Kind::Num(Num::IAddOvf), Kind::Num(Num::IAdd)) | (Kind::Num(Num::ISubOvf), Kind::Num(Num::ISub)) | (Kind::Num(Num::IMulOvf), Kind::Num(Num::IMul)));
            let same_operands = maps.values[op.a as usize] == nop.a && maps.values[op.b as usize] == nop.b;
            if !pair || !same_operands || !crate::ranges::proves(before, &crate::ranges::analyze(before), old) {
                return fail(before, "pass.ranges", Some(old), format!("'{}' lost its overflow check without a proof", op.kind().text()));
            }
        } else {
            return fail(before, "pass.data", Some(old), "the op changed its kind".into());
        }
    }
    // conflicting effects keep their order. Inside a block of `before` that order is the op id.
    // Across blocks merged into one it is the order `cleanup` appended them in: a block's own ops,
    // then each block it absorbed, in the order of absorption, followed by what that one had
    // absorbed before — the pre-order of the merge records. (Not the number of merges to the root:
    // a block that absorbs three in a row has three children at the same depth, and their ids
    // follow the order the lowering created them in, not the order control flow visits them.)
    let mut rank: HashMap<u32, u32> = HashMap::new();
    let mut stack: Vec<u32> = maps.merged.iter().map(|(_, p)| *p).filter(|p| !maps.merged.iter().any(|(x, _)| x == p)).collect();
    stack.sort_unstable();
    stack.dedup();
    stack.reverse();
    while let Some(b) = stack.pop() {
        rank.insert(b, rank.len() as u32);
        // (a stack: the children go in backwards, so the first absorbed comes out first)
        stack.extend(maps.merged.iter().rev().filter(|(_, p)| *p == b).map(|(x, _)| *x));
    }
    for b in &after.blocks {
        let ids: Vec<OpId> = (b.first..b.end).map(|o| origin_of[o as usize]).filter(|o| *o != NONE).collect();
        let key = |o: OpId| (rank.get(&block_of(before, o)).copied().unwrap_or(0), o);
        for (i, x) in ids.iter().enumerate() {
            let ex = effects::of(before, &before.ops[*x as usize]);
            for y in &ids[i + 1..] {
                if key(*x) > key(*y) && effects::conflicts(&ex, &effects::of(before, &before.ops[*y as usize])) {
                    return fail(before, "pass.effects", Some(*x), "two ops whose effects conflict changed their order".into());
                }
            }
        }
    }
    Ok(())
}
