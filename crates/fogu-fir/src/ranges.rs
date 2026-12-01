//! Range facts over `fir.num` (docs/architecture/fir-prototype.md §15): the
//! interval every int value lies in, where one can be proved, and the pass
//! that turns a checked `+ - *` whose result provably fits into an unchecked
//! one. What the runtime's JIT keeps inside its code generator (`Gen::ranges`,
//! `Gen::facts`), as an analysis any engine can read.

use crate::ir::*;

pub type Range = (i64, i64);

pub struct Ranges {
    /// the range of each value, wherever it is used
    global: Vec<Option<Range>>,
    /// what a condition says about a value in the blocks dominated by one of its
    /// branches (`if n < 2 { return n }`: `n >= 2` after it; a counter in its loop's body)
    facts: Vec<Vec<(BlockId, Range)>>,
    dom: Vec<Vec<bool>>,
}

impl Ranges {
    /// The range of `v` when used in `block`.
    pub fn of(&self, v: ValueId, block: BlockId) -> Option<Range> {
        let (mut lo, mut hi) = self.global[v as usize].unwrap_or((i64::MIN, i64::MAX));
        for (t, (l, h)) in &self.facts[v as usize] {
            if self.dom[block as usize][*t as usize] {
                lo = lo.max(*l);
                hi = hi.min(*h);
            }
        }
        ((lo, hi) != (i64::MIN, i64::MAX) && lo <= hi).then_some((lo, hi))
    }
}

fn fits(lo: i128, hi: i128) -> Option<Range> {
    (lo >= i64::MIN as i128 && hi <= i64::MAX as i128).then_some((lo as i64, hi as i64))
}

fn const_int(u: &Unit, v: ValueId) -> Option<i64> {
    let info = &u.values[v as usize];
    if info.origin != Origin::Result {
        return None;
    }
    let op = &u.ops[info.producer as usize];
    match (op.kind(), u.consts.get(op.a as usize)) {
        (Kind::Num(Num::IConst), Some(Const::Int(n))) => Some(*n),
        _ => None,
    }
}

/// The range of the result of an int op from the ranges of its operands
/// (`None`: not known, or it may not fit).
fn result(u: &Unit, op: &Op, a: Option<Range>, b: Option<Range>) -> Option<Range> {
    let Kind::Num(o) = op.kind() else { return None };
    match o {
        Num::IConst => match &u.consts[op.a as usize] {
            Const::Int(n) => Some((*n, *n)),
            _ => None,
        },
        Num::IAdd | Num::IAddOvf => {
            let ((al, ah), (bl, bh)) = (a?, b?);
            fits(al as i128 + bl as i128, ah as i128 + bh as i128)
        }
        Num::ISub | Num::ISubOvf => {
            let ((al, ah), (bl, bh)) = (a?, b?);
            fits(al as i128 - bh as i128, ah as i128 - bl as i128)
        }
        Num::IMul | Num::IMulOvf => {
            let ((al, ah), (bl, bh)) = (a?, b?);
            let p = [al as i128 * bl as i128, al as i128 * bh as i128, ah as i128 * bl as i128, ah as i128 * bh as i128];
            fits(*p.iter().min().unwrap(), *p.iter().max().unwrap())
        }
        Num::INegOvf => {
            let (al, ah) = a?;
            fits(-(ah as i128), -(al as i128))
        }
        // a remainder by a constant: smaller than the divisor, with the sign of the dividend
        Num::IRem => {
            let d = const_int(u, op.b)?;
            if d == 0 || d == i64::MIN {
                return None;
            }
            let m = d.abs() - 1;
            match a {
                Some((al, ah)) if al >= 0 => Some((0, ah.min(m))),
                _ => Some((-m, m)),
            }
        }
        Num::BToI => Some((0, 1)),
        // a sized integer: the range of its type
        Num::IConv => fogu_core::runtime::ops::Sized::from_name(u.name_of(op.a)).and_then(|k| k.range()),
        Num::IAbs => a.and_then(|(l, h)| fits(0, (l as i128).abs().max((h as i128).abs()))),
        Num::IMin => {
            let ((al, ah), (bl, bh)) = (a?, b?);
            Some((al.min(bl), ah.min(bh)))
        }
        Num::IMax => {
            let ((al, ah), (bl, bh)) = (a?, b?);
            Some((al.max(bl), ah.max(bh)))
        }
        // a length is never negative
        Num::ListLen => Some((0, i64::MAX)),
        // `x & m` with `m` not negative is in `0 ..= m` (whatever `x` is)
        Num::IAnd => [a, b].iter().flatten().filter(|(l, _)| *l >= 0).map(|(_, h)| (0, *h)).min_by_key(|r| r.1),
        // a value that is not negative, shifted right, is not negative and not larger
        Num::IShr => match a {
            Some((al, ah)) if al >= 0 => Some((0, ah)),
            _ => None,
        },
        Num::IDiv => {
            let d = const_int(u, op.b)?;
            let (al, ah) = a?;
            (d > 0).then(|| (al / d, ah / d))
        }
        _ => None,
    }
}

pub fn analyze(u: &Unit) -> Ranges {
    let dom = u.dominators();
    let def = u.def_blocks();
    let order = u.rpo();
    let mut r = Ranges { global: vec![None; u.values.len()], facts: vec![Vec::new(); u.values.len()], dom };
    let mut preds: Vec<Vec<(BlockId, Vec<ValueId>)>> = vec![Vec::new(); u.blocks.len()];
    for b in 0..u.blocks.len() as u32 {
        for s in u.op_succs(u.terminator(b)) {
            preds[s.block as usize].push((b, u.succ_values(s).to_vec()));
        }
    }
    // what the requester knows of the parameters
    for (p, known) in u.params.iter().zip(&u.param_ranges) {
        r.global[*p as usize] = *known;
    }
    // a few rounds: a bound found in one round is the limit of a counter in the next
    for _ in 0..3 {
        // loop counters: a block argument `c` with a guard `c < h` (or `<=`) whose true
        // branch dominates every `c + k` that comes back to the block
        for h in 0..u.blocks.len() as u32 {
            for (ai, c) in u.args_of(h).iter().enumerate() {
                if u.values[*c as usize].ty != Ty::Int {
                    continue;
                }
                'guards: for b in 0..u.blocks.len() as u32 {
                    if !r.dom[b as usize][h as usize] {
                        continue;
                    }
                    let t = u.terminator(b);
                    if t.kind() != Kind::Cf(Cf::CondBr) {
                        continue;
                    }
                    let ci = &u.values[t.a as usize];
                    if ci.origin != Origin::Result {
                        continue;
                    }
                    let cmp = &u.ops[ci.producer as usize];
                    let le = match cmp.kind() {
                        Kind::Num(Num::ICmpLt) => false,
                        Kind::Num(Num::ICmpLe) => true,
                        _ => continue,
                    };
                    if cmp.a != *c {
                        continue;
                    }
                    let Some((_, hmax)) = r.of(cmp.b, b) else { continue };
                    let body = u.op_succs(t)[0].block;
                    if preds[body as usize].len() != 1 {
                        continue;
                    }
                    let top = if le { hmax as i128 } else { hmax as i128 - 1 };
                    let (mut lo, mut hi, mut step) = (i128::MAX, i128::MIN, 0i128);
                    for (_, passed) in &preds[h as usize] {
                        let v = passed[ai];
                        let info = &u.values[v as usize];
                        let stepped = info.origin == Origin::Result && {
                            let add = &u.ops[info.producer as usize];
                            matches!(add.kind(), Kind::Num(Num::IAddOvf | Num::IAdd)) && add.a == *c && r.dom[def[v as usize] as usize][body as usize] && match const_int(u, add.b) {
                                Some(k) if k > 0 => {
                                    step = step.max(k as i128);
                                    true
                                }
                                _ => false,
                            }
                        };
                        if stepped {
                            continue;
                        }
                        // from outside the loop: a value that does not depend on it
                        if r.dom[def[v as usize] as usize][h as usize] && def[v as usize] != h || v == *c {
                            continue 'guards;
                        }
                        let Some((l, x)) = r.global[v as usize] else { continue 'guards };
                        lo = lo.min(l as i128);
                        hi = hi.max(x as i128);
                    }
                    if lo == i128::MAX {
                        continue;
                    }
                    // (in the body the guard's own fact, below, makes it `..= top`)
                    if let Some(g) = fits(lo, hi.max(top + step)) {
                        r.global[*c as usize] = Some(g);
                    }
                    break;
                }
            }
        }
        // what each condition says on the side of each of its branches
        for f in &mut r.facts {
            f.clear();
        }
        for b in 0..u.blocks.len() as u32 {
            let t = u.terminator(b);
            if t.kind() != Kind::Cf(Cf::CondBr) {
                continue;
            }
            let ci = &u.values[t.a as usize];
            if ci.origin != Origin::Result {
                continue;
            }
            let cmp = &u.ops[ci.producer as usize];
            let Kind::Num(k) = cmp.kind() else { continue };
            if !matches!(k, Num::ICmpLt | Num::ICmpLe | Num::ICmpGt | Num::ICmpGe | Num::ICmpEq) {
                continue;
            }
            let ss = u.op_succs(t);
            // `x op y` true and false, as bounds of x from y and of y from x
            for (x, y, flip) in [(cmp.a, cmp.b, false), (cmp.b, cmp.a, true)] {
                // (nothing known of `y`: still, `x < y` says `x` is not the largest int — so `x + 1` fits)
                let (ymin, ymax) = r.of(y, b).unwrap_or((i64::MIN, i64::MAX));
                let k = match (k, flip) {
                    (Num::ICmpLt, true) => Num::ICmpGt,
                    (Num::ICmpLe, true) => Num::ICmpGe,
                    (Num::ICmpGt, true) => Num::ICmpLt,
                    (Num::ICmpGe, true) => Num::ICmpLe,
                    (k, _) => k,
                };
                let full = (i64::MIN, i64::MAX);
                let (on_true, on_false): (Range, Range) = match k {
                    Num::ICmpLt => ((i64::MIN, ymax.saturating_sub(1)), (ymin, i64::MAX)),
                    Num::ICmpLe => ((i64::MIN, ymax), (ymin.saturating_add(1), i64::MAX)),
                    Num::ICmpGt => ((ymin.saturating_add(1), i64::MAX), (i64::MIN, ymax)),
                    Num::ICmpGe => ((ymin, i64::MAX), (i64::MIN, ymax.saturating_sub(1))),
                    _ => ((ymin, ymax), full),
                };
                // (`a < MIN` is never true: a fact there would be wrong, not just useless)
                let never = (k == Num::ICmpLt && ymax == i64::MIN) || (k == Num::ICmpGt && ymin == i64::MAX);
                for (s, fact) in [(&ss[0], on_true), (&ss[1], on_false)] {
                    if fact != full && !never && preds[s.block as usize].len() == 1 && ss[0].block != ss[1].block {
                        r.facts[x as usize].push((s.block, fact));
                    }
                }
            }
        }
        // forward, in reverse post-order
        for b in &order {
            let blk = u.blocks[*b as usize];
            for (ai, a) in u.args_of(*b).iter().enumerate() {
                if r.global[*a as usize].is_some() || u.values[*a as usize].ty != Ty::Int {
                    continue;
                }
                // a merge: the hull of what comes in, when all of it is known
                let mut hull: Option<Range> = None;
                let mut all = !preds[*b as usize].is_empty();
                for (p, passed) in &preds[*b as usize] {
                    match r.of(passed[ai], *p) {
                        Some((l, h)) => hull = Some(hull.map_or((l, h), |(a, b)| (a.min(l), b.max(h)))),
                        None => all = false,
                    }
                }
                if all {
                    r.global[*a as usize] = hull;
                }
            }
            for oi in blk.first..blk.end {
                let op = &u.ops[oi as usize];
                if op.nres != 1 || u.values[u.result(op, 0) as usize].ty != Ty::Int {
                    continue;
                }
                let (a, bb) = match op.kind().shape() {
                    Shape::Fixed(1) => (r.of(op.a, *b), None),
                    Shape::Fixed(_) => (r.of(op.a, *b), r.of(op.b, *b)),
                    _ => (None, None),
                };
                if let Some(x) = result(u, op, a, bb) {
                    r.global[u.result(op, 0) as usize] = Some(x);
                }
            }
        }
    }
    r
}

/// Does the analysis prove that this checked op cannot overflow?
pub fn proves(u: &Unit, r: &Ranges, op_id: OpId) -> bool {
    let op = &u.ops[op_id as usize];
    matches!(op.kind(), Kind::Num(Num::IAddOvf | Num::ISubOvf | Num::IMulOvf)) && r.global[u.result(op, 0) as usize].is_some()
}

/// The pass: a checked `+ - *` whose result provably fits becomes unchecked.
pub fn run(u: &Unit) -> (Unit, Maps) {
    let r = analyze(u);
    let mut d = Draft::from_unit(u);
    for b in &mut d.blocks {
        for o in &mut b.ops {
            if proves(u, &r, o.origin) {
                o.kind = match o.kind {
                    Kind::Num(Num::IAddOvf) => Kind::Num(Num::IAdd),
                    Kind::Num(Num::ISubOvf) => Kind::Num(Num::ISub),
                    _ => Kind::Num(Num::IMul),
                };
                // it cannot stop any more: no state to hand over
                o.stops = false;
                o.state.clear();
            }
        }
    }
    d.finish()
}
