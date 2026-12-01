//! FIR inside the runtime (docs/architecture/fir-prototype.md §15): the
//! compiler the runtime's JIT asks first for a numeric function, when
//! `FOGU_FIR=1` installed it. The function is lowered to `fir.core`, run
//! through the passes, specialized to `fir.num` for the argument types and
//! compiled; anything FIR does not take is left to the runtime's JIT.

use crate::codegen::Native;
use crate::ir::Ty;
use crate::lower::{self, ModuleContext, NATIVES};
use crate::num::{self, Facts};
use crate::passes;
use fogu_core::runtime::value::{FnValue, Value};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

thread_local! {
    /// One generator per interpreter thread (and per stack-limit address).
    static NATIVE: RefCell<Option<(usize, Native)>> = const { RefCell::new(None) };
}

/// Why FIR did not take a unit, on stderr when `FOGU_FIR_DEBUG` is set (the
/// runtime's JIT then compiles it as before, and says so with `--jit-debug`).
fn why<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Option<T> {
    match r {
        Ok(v) => Some(v),
        Err(e) => {
            if std::env::var_os("FOGU_FIR_DEBUG").is_some() {
                eprintln!("[fir] {} not taken: {}", what, e);
            }
            None
        }
    }
}

/// Installs FIR as the first compiler of the runtime's JIT.
pub fn install() {
    fogu_core::runtime::jit::set_alt_compiler(compile);
    fogu_core::runtime::jit::set_alt_loop_compiler(compile_loop);
}

/// The natives a unit calls by name that are not the natives in this environment.
fn shadowed(env: &Rc<RefCell<fogu_core::runtime::environment::Environment>>) -> HashSet<String> {
    let mut names = HashSet::new();
    for n in NATIVES {
        if !matches!(env.borrow().get(n), Some(Value::NativeFn(f)) if f.name == n) {
            names.insert(n.to_string());
        }
    }
    names
}

/// What the names a unit reads from the environment are bound to, for the
/// calls FIR has a form for — resolved as the runtime's JIT resolves a callee:
/// through a binding that cannot change (`stable`, not mutable), a native by
/// what it is, a member of a module through the module's exports.
fn natives_of(u: &crate::ir::Unit, env: &Rc<RefCell<fogu_core::runtime::environment::Environment>>) -> Vec<(String, num::Known)> {
    use crate::ir::{Core, Kind, Origin};
    use fogu_core::runtime::jit::math_name;
    let native = |v: &Value, via_module: bool| -> Option<num::Known> {
        let Value::NativeFn(nf) = v else { return None };
        if let Some(n) = math_name(nf.func as usize) {
            return Some(num::Known::Math(n));
        }
        if let Some(t) = nf.typed {
            use fogu_core::runtime::value::Num as N;
            let ty = |n: &N| match n {
                N::Int => Ty::Int,
                N::Float => Ty::Float,
                N::Bool => Ty::Bool,
            };
            return Some(num::Known::Typed { key: String::new(), entry: t.entry, params: t.params.iter().map(ty).collect(), ret: ty(&t.ret), fallible: t.fallible });
        }
        match (via_module, nf.name.as_str(), nf.arity, nf.variadic) {
            (false, "int", 1, false) => Some(num::Known::ToInt),
            (false, "float", 1, false) => Some(num::Known::ToFloat),
            (false, n, 1, false) => fogu_core::runtime::ops::SIZED_NAMES.iter().find(|s| **s == n).map(|s| num::Known::Sized(s)),
            _ => None,
        }
    };
    // (a typed native is named, in the unit, by the name it is called by)
    let keyed = |k: num::Known, key: &str| match k {
        num::Known::Typed { entry, params, ret, fallible, .. } => num::Known::Typed { key: key.to_string(), entry, params, ret, fallible },
        other => other,
    };
    let mut out: Vec<(String, num::Known)> = Vec::new();
    for op in &u.ops {
        if op.kind() != Kind::Core(Core::GlobalGet) {
            continue;
        }
        let name = u.name_of(op.a);
        let Some(b) = env.borrow().lookup(name) else { continue };
        if !b.stable || b.mutable {
            continue;
        }
        match &b.value {
            Value::Module(m) => {
                // the members the unit calls on it
                let me = u.result(op, 0);
                for call in &u.ops {
                    if call.kind() != Kind::Core(Core::CallMethod) || u.wide(call)[1] != me {
                        continue;
                    }
                    let field = u.name_of(u.wide(call)[0]);
                    let key = format!("{}.{}", name, field);
                    if out.iter().any(|(k, _)| *k == key) {
                        continue;
                    }
                    if let Some(k) = m.exports.borrow().get(field).and_then(|v| native(v, true)) {
                        let k = keyed(k, &key);
                        out.push((key, k));
                    }
                }
            }
            v => {
                if let (Some(k), false) = (native(v, false), out.iter().any(|(k, _)| k == name)) {
                    out.push((name.to_string(), keyed(k, name)));
                }
            }
        }
        let _ = Origin::Result;
    }
    out
}

fn ty_of(code: u8) -> Option<Ty> {
    match code {
        1 => Some(Ty::Int),
        2 => Some(Ty::Float),
        3 => Some(Ty::Bool),
        _ => None,
    }
}

/// May an op of this kind hand the iteration back to the interpreter: an op
/// that may fail, or a read that speculates a type?
pub fn may_leave(kind: crate::ir::Kind) -> bool {
    use crate::ir::{Cf, Kind, Num};
    matches!(
        kind,
        Kind::Cf(Cf::NoMatch) | Kind::Num(
            Num::IAddOvf
                | Num::ISubOvf
                | Num::IMulOvf
                | Num::INegOvf
                | Num::IDiv
                | Num::IRem
                | Num::IPow
                | Num::IShl
                | Num::IShr
                | Num::IAbs
                | Num::FToI
                | Num::IRange
                | Num::IConv
                | Num::CallTyped
                | Num::ListGetI
                | Num::ListGetF
                | Num::ListGetB
                | Num::SnapGetI
                | Num::SnapGetF
                | Num::SnapGetB
                | Num::SnapGetS
                | Num::SnapPkGetI
                | Num::SnapPkGetF
                | Num::SnapPkGetB
                | Num::ListPushChkI
                | Num::ListPushChkF
                | Num::MapLen
                | Num::MapGetI
                | Num::MapGetF
                | Num::MapGetB
        )
    )
}

/// Something an iteration does that redoing it would do again.
fn visible(kind: crate::ir::Kind) -> bool {
    use crate::ir::{Kind, Num};
    matches!(kind, Kind::Num(Num::CallNative | Num::CallTyped | Num::FRandom | Num::ListPushChkI | Num::ListPushChkF | Num::ListPushI | Num::ListPushF | Num::ListPushB | Num::ListPushS | Num::ListPushV | Num::MapSetI | Num::MapSetF | Num::MapSetB | Num::MapSetS | Num::MapSetV))
}

/// Can an op that restarts the iteration run after a visible effect of the
/// same iteration of the loop whose header is `header`? Then the loop cannot
/// be handed back to the interpreter soundly: it would do the effect twice.
/// (An op with a frame state does not restart: it stops, at the op.)
fn leaves_after_effect(u: &crate::ir::Unit, header: u32) -> bool {
    let n = u.blocks.len();
    let mut preds: Vec<Vec<u32>> = vec![Vec::new(); n];
    for b in 0..n as u32 {
        for s in u.op_succs(u.terminator(b)) {
            preds[s.block as usize].push(b);
        }
    }
    // out[b]: an effect may have happened in this iteration when b ends
    let mut out = vec![false; n];
    loop {
        let mut changed = false;
        for b in 0..n {
            // a new iteration starts clean at the header
            let mut state = b as u32 != header && preds[b].iter().any(|p| out[*p as usize]);
            let blk = u.blocks[b];
            for oi in blk.first..blk.end {
                let k = u.ops[oi as usize].kind();
                if state && may_leave(k) && !u.stops(oi) {
                    return true;
                }
                state |= visible(k);
            }
            if state != out[b] {
                out[b] = state;
                changed = true;
            }
        }
        if !changed {
            return false;
        }
    }
}

/// A hot loop: `while`, `for a..b`, `for x in list`, over slots that are
/// numbers or lists of numbers.
fn compile_loop(a: &fogu_core::runtime::jit::AltLoop) -> Option<(usize, Vec<bool>)> {
    use crate::lower::{Outer, RuntimeLoop};
    use fogu_core::runtime::jit::LoopKind;
    let (rt, counter) = match a.kind {
        LoopKind::While { cond, body } => (RuntimeLoop::While { cond, body }, false),
        LoopKind::For { var, body, .. } => (RuntimeLoop::For { var, body }, true),
        LoopKind::ForList { var, body, .. } | LoopKind::ForArray { var, body, .. } => (RuntimeLoop::ForList { var, body }, true),
    };
    let names: Vec<String> = a.slots.iter().map(|s| s.0.clone()).collect();
    let slot_ty = |code: u8| match code {
        4 => Some(Ty::List),
        5 => Some(Ty::Map),
        c => ty_of(c),
    };
    let Some(mut params) = a.slots.iter().map(|s| slot_ty(s.1)).collect::<Option<Vec<Ty>>>() else {
        return why("loop", Err("a slot that is not a number, a bool, a list or a map"));
    };
    // the element type the loop speculates for each list slot
    let mut elems: Vec<Option<Ty>> = a.slots.iter().map(|s| a.spec.iter().find(|(n, _)| *n == s.0).and_then(|(_, t)| ty_of(*t))).collect();
    let mut ranges: Vec<Option<(i64, i64)>> = vec![None; params.len()];
    // the slots that hold a sized list
    let mut packed: Vec<Option<u8>> = a.slots.iter().map(|s| a.packed.iter().find(|(n, _)| *n == s.0).map(|(_, c)| *c)).collect();
    match a.kind {
        // bounds that are small and not negative: the fact the JIT keys such a loop on (`LoopKey::small`)
        LoopKind::For { lo, hi, .. } => {
            params.extend([Ty::Int, Ty::Int]);
            let small = (*lo >= 0 && *hi <= 1 << 31).then_some((0, 1 << 31));
            ranges.extend([small, small]);
            elems.extend([None, None]);
            packed.extend([None, None]);
        }
        // the snapshot and its length
        LoopKind::ForList { .. } | LoopKind::ForArray { .. } => {
            // (a sized list's snapshot is its compact storage: nothing is stored into it)
            packed.extend([a.elem_packed.then_some(0), None]);
            params.extend([Ty::List, Ty::Int]);
            ranges.extend([None, Some((0, i64::MAX))]);
            // (a walk over texts: each element is a text of the snapshot)
            let Some(elem) = (if a.elem == 6 { Some(Ty::Str) } else { ty_of(a.elem) }) else {
                return why("loop", Err("a walk over elements that are not numbers, bools or texts"));
            };
            elems.extend([Some(elem), None]);
        }
        _ => {}
    }
    // what the loop reads from outside and is not a slot: a number that cannot change
    let body = match a.kind {
        LoopKind::While { body, .. } | LoopKind::For { body, .. } | LoopKind::ForList { body, .. } | LoopKind::ForArray { body, .. } => *body,
    };
    let (mut free, _) = crate::scan::free_names(&[], std::slice::from_ref(body));
    if let LoopKind::While { cond, .. } = a.kind {
        crate::scan::expr(cond, &mut |ev| {
            if let crate::scan::Ev::Use(n) = ev {
                free.push(n.to_string());
            }
        });
    }
    let mut consts: Vec<(String, Outer)> = Vec::new();
    for n in free {
        if names.contains(&n) || consts.iter().any(|(c, _)| *c == n) {
            continue;
        }
        if let Some(b) = a.env.borrow().lookup(&n) {
            if !b.mutable && b.stable {
                match b.value {
                    Value::Int(x) => consts.push((n, Outer::Int(x))),
                    Value::Float(x) => consts.push((n, Outer::Float(x))),
                    Value::Bool(x) => consts.push((n, Outer::Bool(x))),
                    _ => {}
                }
            }
        }
    }
    let ctx = ModuleContext { file: "<loop>".to_string(), names: shadowed(a.env) };
    let group = why("loop", lower::lower_runtime_loop(&rt, &names, &consts, &ctx))?;
    let check = cfg!(debug_assertions);
    if check {
        crate::verify::group(&group).ok()?;
    }
    let group = passes::optimize(&group, check).ok()?;
    let natives = natives_of(&group.units[0], a.env);
    let unit = why("loop", num::specialize(&group, 0, &Facts { params, self_stable: false, ranges, elems, packed, natives }, check))?;
    let t = unit.terminator(0);
    if t.kind() != crate::ir::Kind::Cf(crate::ir::Cf::Br) {
        return why("loop", Err("a loop that does not start with its header"));
    }
    // an op that restarts hands the iteration back to the interpreter, which redoes
    // it: nothing the iteration did before may be visible (a `print`, a `push`)
    if leaves_after_effect(&unit, unit.op_succs(t)[0].block) {
        return why("loop", Err("an op that restarts the iteration after a visible effect of it"));
    }
    let out_index: Vec<u32> = unit.live_out.iter().map(|n| names.iter().position(|s| s == unit.name_of(*n)).map(|i| i as u32)).collect::<Option<_>>()?;
    let assigned: Vec<bool> = (0..names.len() as u32).map(|i| out_index.contains(&i)).collect();
    NATIVE.with(|n| {
        let mut n = n.borrow_mut();
        if !matches!(&*n, Some((at, _)) if *at == a.limit_addr) {
            *n = Some((a.limit_addr, Native::for_runtime(a.limit_addr, a.line_offset).ok()?));
        }
        let addr = n.as_mut()?.1.compile_runtime_loop(&unit, &out_index, counter, a.resume_offset, a.deopt_offset).map_err(|e| why::<(), _>("loop", Err(e))).ok()?;
        Some((addr, assigned))
    })
}

/// A hot function called with numbers.
fn compile(f: &Rc<FnValue>, tys: &[u8], limit_addr: usize, line_offset: i32) -> Option<(usize, u8)> {
    let Some(env) = f.closure.as_ref() else {
        return why(&f.name, Err("a function without an environment"));
    };
    // a call of the function through its own name is a call of itself only
    // while that binding holds it (the JIT forgets everything when it changes)
    let self_stable = matches!(env.borrow().get(&f.name), Some(Value::Fn(g)) if Rc::ptr_eq(&g, f));
    let file = f.module.as_deref().unwrap_or("<fn>").to_string();
    // (the natives a unit calls by name must be the natives: a program that
    // redefines `print` makes the name its own)
    let ctx = ModuleContext { file, names: shadowed(env) };
    let group = why(&f.name, lower::lower_body(&f.name, &f.params, &f.body, &ctx))?;
    let check = cfg!(debug_assertions);
    if check {
        crate::verify::group(&group).ok()?;
    }
    let group = passes::optimize(&group, check).ok()?;
    let Some(params) = tys.iter().map(|t| ty_of(*t)).collect::<Option<Vec<Ty>>>() else {
        return why(&f.name, Err("an argument that is not a number or a bool"));
    };
    let natives = natives_of(&group.units[0], env);
    let unit = why(&f.name, num::specialize(&group, 0, &Facts { params, self_stable, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), natives }, check))?;
    let ret = match unit.results.first()? {
        Ty::Int => 1,
        Ty::Float => 2,
        Ty::Bool => 3,
        other => return why(&f.name, Err(format!("a function whose result is a {}", other.name()))),
    };
    NATIVE.with(|n| {
        let mut n = n.borrow_mut();
        if !matches!(&*n, Some((at, _)) if *at == limit_addr) {
            *n = Some((limit_addr, Native::for_runtime(limit_addr, line_offset).ok()?));
        }
        let code = n.as_mut()?.1.compile(&unit).ok()?;
        Some((code.addr, ret))
    })
}
