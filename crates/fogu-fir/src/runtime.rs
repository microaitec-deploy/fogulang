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
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// What this thread has compiled: the generator, and the functions that
/// other units call.
struct Session {
    limit_addr: usize,
    /// the runtime's count of redefined global bindings when this was made: a
    /// function is known by the binding that held it, so a redefinition
    /// forgets everything here — as the runtime's JIT forgets its own code
    epoch: u64,
    native: Native,
    /// a function compiled for these argument types: the name of its code for
    /// its callers and the type of its result (`None`: not one compiled code calls)
    fns: HashMap<(usize, Vec<Ty>), Option<(u32, Ty)>>,
    /// the functions being compiled now, outermost first (a cycle of calls is not taken)
    building: Vec<(usize, Vec<Ty>)>,
    /// the functions `fns` is keyed by, kept alive: the address of a body is never another function's
    keep: Vec<Rc<FnValue>>,
    /// a function being compiled was called again from below (a cycle of calls):
    /// the outermost such function, where the cycle is compiled as a whole
    cycle: Option<(usize, Vec<Ty>)>,
    /// code was left half made (an internal failure): the session is not kept
    broken: bool,
    /// what is being compiled is for a run with a deadline (its own code: the
    /// same function without one is another entry of `fns`)
    checked: bool,
    /// `fogu build --build`: the code is being made to be stored. The full
    /// fingerprint of each function compiled so, and what the set will list
    storing: bool,
    prints: HashMap<(usize, Vec<Ty>), u128>,
    entries: Vec<crate::aot::Entry>,
    /// the code this executable carries ([`crate::aot`]), read once; the name
    /// here of each of its blobs that was loaded; what was found for a function
    stored: Option<Option<crate::aot::Set>>,
    loaded: Vec<Option<u32>>,
    matched: HashMap<(usize, Vec<Ty>), Option<(usize, u128)>>,
}

impl Session {
    fn new(limit_addr: usize, epoch: u64, native: Native) -> Session {
        Session {
            limit_addr,
            epoch,
            native,
            fns: HashMap::new(),
            building: Vec::new(),
            keep: Vec::new(),
            cycle: None,
            broken: false,
            checked: false,
            storing: false,
            prints: HashMap::new(),
            entries: Vec::new(),
            stored: None,
            loaded: Vec::new(),
            matched: HashMap::new(),
        }
    }
}

thread_local! {
    /// Why the last unit was not taken (the report of `fogu build --build`).
    static LAST_WHY: RefCell<Option<String>> = const { RefCell::new(None) };
}

thread_local! {
    /// One session per interpreter thread (and per stack-limit address).
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

/// Runs `f` with this thread's session (a new one after a redefinition).
fn with_session<T>(limit_addr: usize, line_offset: i32, checked: bool, f: impl FnOnce(&mut Session) -> Option<T>) -> Option<T> {
    let epoch = fogu_core::runtime::environment::redefine_epoch();
    let mut s = SESSION.with(|s| s.borrow_mut().take());
    if !matches!(&s, Some(x) if x.limit_addr == limit_addr && x.epoch == epoch) {
        s = Some(Session::new(limit_addr, epoch, Native::for_runtime(limit_addr, line_offset).ok()?));
    }
    let mut sess = s?;
    sess.checked = checked;
    let r = f(&mut sess);
    sess.building.clear();
    sess.cycle = None;
    if !sess.broken {
        SESSION.with(|s| *s.borrow_mut() = Some(sess));
    }
    r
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
            // (what `--jit-debug` and the JIT's report show)
            fogu_core::runtime::jit::note_refusal(e.to_string());
            LAST_WHY.with(|w| *w.borrow_mut() = Some(e.to_string()));
            None
        }
    }
}

/// Are the verifier and the pass check run on every unit? In debug builds
/// always; in a release build when `FOGU_FIR_CHECK` is set (the spec suite is
/// run that way before a release: a unit that does not verify is not taken, and
/// says why with `FOGU_FIR_DEBUG`).
fn checks() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| cfg!(debug_assertions) || std::env::var_os("FOGU_FIR_CHECK").is_some())
}

/// Installs FIR as the first compiler of the runtime's JIT.
pub fn install() {
    fogu_core::runtime::jit::set_alt_compiler(compile);
    fogu_core::runtime::jit::set_alt_loop_compiler(compile_loop);
    fogu_core::runtime::jit::set_alt_forget(forget);
}

/// The global scope `env` is being released (an ended `sync.Worker`, a dropped
/// `fogu:vm` context): this thread's session lets go of the functions defined in
/// it, or in a scope inside it (a function literal of one of its functions), which
/// `keep` held — else they are not the scope's alone, or hold it from a scope of
/// their own, and its cycle is not broken —, and of every entry keyed by their
/// bodies, whose addresses may then be other bodies'. Their code stays in the module
/// (other code of theirs may call it), unreachable once nothing names it. A session
/// taken out for a compile is left as it is.
fn forget(env: *const RefCell<fogu_core::runtime::environment::Environment>) {
    SESSION.with(|s| {
        let Ok(mut s) = s.try_borrow_mut() else { return };
        let Some(sess) = s.as_mut() else { return };
        let mut gone = HashSet::new();
        sess.keep.retain(|f| {
            let here = f.closure.as_ref().is_some_and(|c| inside(c, env));
            if here {
                gone.insert(Rc::as_ptr(&f.body) as usize);
            }
            !here
        });
        if gone.is_empty() {
            return;
        }
        // (a key is the body's address, with its lowest bit telling a run with a deadline)
        let dead = |k: &(usize, Vec<Ty>)| gone.contains(&(k.0 & !1));
        sess.fns.retain(|k, _| !dead(k));
        sess.prints.retain(|k, _| !dead(k));
        sess.matched.retain(|k, _| !dead(k));
    });
}

/// Is `scope` the scope `env`, or one inside it (`env` among its parents)?
fn inside(scope: &Rc<RefCell<fogu_core::runtime::environment::Environment>>, env: *const RefCell<fogu_core::runtime::environment::Environment>) -> bool {
    let mut cur = Some(Rc::clone(scope));
    while let Some(s) = cur {
        if Rc::as_ptr(&s) == env {
            return true;
        }
        cur = match s.try_borrow() {
            Ok(e) => e.parent(),
            Err(_) => return false,
        };
    }
    false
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
fn natives_of(u: &crate::ir::Unit, env: &Rc<RefCell<fogu_core::runtime::environment::Environment>>, me: Option<&Rc<FnValue>>, callees: &mut Vec<Rc<FnValue>>) -> Vec<(String, num::Known)> {
    use crate::ir::{Core, Kind, Origin};
    use fogu_core::runtime::jit::math_name;
    let mut native = |v: &Value, via_module: bool| -> Option<num::Known> {
        // another function of the program (the unit's own is a call of itself:
        // `Facts::self_stable`); not one that takes any number of arguments
        if let Value::Fn(g) = v {
            if me.is_some_and(|m| Rc::ptr_eq(m, g)) || g.params.iter().any(|p| p.starts_with("...")) {
                return None;
            }
            let i = match callees.iter().position(|c| Rc::ptr_eq(c, g)) {
                Some(i) => i,
                None => {
                    callees.push(Rc::clone(g));
                    callees.len() - 1
                }
            };
            return Some(num::Known::Fn(i as u32));
        }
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
                | Num::CallFn
                | Num::CancelPoint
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
    matches!(kind, Kind::Num(Num::CallNative | Num::CallTyped | Num::CallFn | Num::FRandom | Num::ListPushChkI | Num::ListPushChkF | Num::ListPushI | Num::ListPushF | Num::ListPushB | Num::ListPushS | Num::ListPushV | Num::MapSetI | Num::MapSetF | Num::MapSetB | Num::MapSetS | Num::MapSetV))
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
                // a call does what it does before it fails: without a frame state
                // (in a loop's condition) its failure would restart, and do it again
                if matches!(k, crate::ir::Kind::Num(crate::ir::Num::CallFn | crate::ir::Num::CallTyped)) && !u.stops(oi) {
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
    // the slots a const holds: nothing compiled writes to them (the other
    // parameters, added below, are not containers a program writes to)
    let frozen: Vec<bool> = a.slots.iter().map(|s| a.frozen.contains(&s.0)).collect();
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
    let ctx = ModuleContext { file: "<loop>".to_string(), names: shadowed(a.env), checked: a.checked };
    let t0 = std::time::Instant::now();
    let timing = std::env::var_os("FOGU_FIR_TIMES").is_some();
    let group = why("loop", lower::lower_runtime_loop(&rt, &names, &consts, &ctx))?;
    let t_lower = t0.elapsed();
    // a list or a map is the program's own object in its slot: a loop that gives the
    // variable another one is not compiled (it is said by name: what the reader looks for)
    if let Some(n) = group.units[0].live_out.iter().map(|n| group.units[0].name_of(*n)).find(|n| a.slots.iter().any(|s| s.0 == *n && matches!(s.1, 4 | 5))) {
        return why("loop", Err(format!("assignment to '{}', which compiled code only reads", n)));
    }
    let check = checks();
    if check {
        why("unit", crate::verify::group(&group))?;
    }
    let group = why("unit", passes::optimize(&group, check))?;
    let mut callees = Vec::new();
    let natives = natives_of(&group.units[0], a.env, None, &mut callees);
    let facts = Facts { params, self_stable: false, ranges, elems, packed, frozen, natives };
    with_session(a.limit_addr, a.line_offset, a.checked, |sess| {
        // (the functions the loop calls are compiled first, for the types it calls them with)
        let t_opt = t0.elapsed();
        if timing {
            eprintln!("[fir] loop: before fir.num {:?}", t_opt);
        }
        let unit = why("loop", num::specialize_with(&group, 0, &facts, check, &mut |f, tys| function(sess, &callees[f as usize], tys).map(|(s, t)| (s, num::L::of(t)))))?;
        let t_num = t0.elapsed();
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
        let addr = sess.native.compile_runtime_loop(&unit, &out_index, counter, a.resume_offset, a.deopt_offset).map_err(|e| why::<(), _>("loop", Err(e))).ok()?;
        if timing {
            eprintln!("[fir] loop: lower {:?}, passes+facts {:?}, fir.num {:?}, code {:?} ({} ops)", t_lower, t_opt - t_lower, t_num - t_opt, t0.elapsed() - t_num, unit.ops.len());
        }
        Some((addr, assigned))
    })
}

/// A hot function called with numbers: its code for these argument types, and its entry.
fn compile(f: &Rc<FnValue>, tys: &[u8], limit_addr: usize, line_offset: i32, checked: bool) -> Option<(usize, u8)> {
    let Some(tys) = tys.iter().map(|t| ty_of(*t)).collect::<Option<Vec<Ty>>>() else {
        return why(&f.name, Err("an argument that is not a number or a bool"));
    };
    with_session(limit_addr, line_offset, checked, |sess| {
        // code this executable carries for the function, if what it was made from is
        // what the function is now; else it is compiled, as always
        let (spec, ret) = match stored_code(sess, f, &tys) {
            Some(code) => code,
            None => function(sess, f, &tys)?,
        };
        let addr = sess.native.entry(spec).ok()?;
        let ret = match ret {
            Ty::Int => 1,
            Ty::Float => 2,
            _ => 3,
        };
        Some((addr, ret))
    })
}

/// A function of the program compiled for these argument types — asked for by
/// the runtime, or by a unit that calls it. Compiled once. Functions that
/// call each other in a cycle are compiled together, at the outermost of them.
fn function(sess: &mut Session, f: &Rc<FnValue>, tys: &[Ty]) -> Option<(u32, Ty)> {
    let key = (Rc::as_ptr(&f.body) as usize | sess.checked as usize, tys.to_vec());
    if let Some(known) = sess.fns.get(&key) {
        return *known;
    }
    if let Some(at) = sess.building.iter().position(|k| *k == key) {
        // a cycle: it is decided where its outermost function is being compiled
        let outer = sess.cycle.as_ref().and_then(|c| sess.building.iter().position(|k| k == c));
        if outer.is_none_or(|o| at < o) {
            sess.cycle = Some(key);
        }
        return None;
    }
    sess.building.push(key.clone());
    let mut got = build(sess, f, tys);
    sess.building.pop();
    match &sess.cycle {
        Some(root) if *root == key => {
            sess.cycle = None;
            got = cycle(sess, f, tys);
        }
        // (inside a cycle: nothing is known of this function until the cycle is compiled)
        Some(_) => return None,
        None => {}
    }
    if got.is_none() && sess.fns.contains_key(&key) {
        return sess.fns[&key];
    }
    sess.fns.insert(key, got);
    sess.keep.push(Rc::clone(f));
    got
}

/// One function of a cycle of calls being compiled together.
struct Member {
    f: Rc<FnValue>,
    tys: Vec<Ty>,
    group: crate::ir::Group,
    facts: Facts,
    callees: Vec<Rc<FnValue>>,
    /// the type of its result, as far as the functions of the cycle say so far
    ret: num::L,
    spec: u32,
}

/// The functions of a cycle of calls (and what they call that is not compiled
/// yet), compiled together, from the outermost. In three steps, so that
/// nothing is left half made: (1) the types of their results, each depending
/// on the others', by inference alone until nothing changes; (2) every unit
/// converted, calling the others by names declared for those types; (3) the
/// code of each. A function that cannot be converted makes none of them compiled.
fn cycle(sess: &mut Session, f: &Rc<FnValue>, tys: &[Ty]) -> Option<(u32, Ty)> {
    fn member(members: &mut Vec<Member>, f: &Rc<FnValue>, tys: &[Ty], checked: bool) -> Option<usize> {
        if let Some(i) = members.iter().position(|m| Rc::ptr_eq(&m.f.body, &f.body) && m.tys == tys) {
            return Some(i);
        }
        let (group, facts, callees) = prepare(f, tys, checked)?;
        members.push(Member { f: Rc::clone(f), tys: tys.to_vec(), group, facts, callees, ret: num::L::Bot, spec: 0 });
        Some(members.len() - 1)
    }
    // (1) what the result of member `i` is, with what is known of the others so far
    fn infer(sess: &Session, members: &mut Vec<Member>, i: usize, seen: &mut Vec<usize>, changed: &mut bool) -> num::L {
        if seen.contains(&i) {
            return members[i].ret;
        }
        seen.push(i);
        let (group, facts, callees) = (members[i].group.clone(), members[i].facts.clone(), members[i].callees.clone());
        let ret = num::results_of(&group, 0, &facts, &mut |g, tys| {
            let callee = &callees[g as usize];
            let key = (Rc::as_ptr(&callee.body) as usize | sess.checked as usize, tys.to_vec());
            if let Some(known) = sess.fns.get(&key) {
                return known.map(|(s, t)| (s, num::L::of(t)));
            }
            let j = member(members, callee, tys, sess.checked)?;
            Some((0, infer(sess, members, j, seen, changed)))
        });
        let new = match ret.as_deref() {
            Some([r]) => members[i].ret.join(*r),
            _ => num::L::Top,
        };
        if new != members[i].ret {
            members[i].ret = new;
            *changed = true;
        }
        new
    }
    let mut members: Vec<Member> = Vec::new();
    let root = member(&mut members, f, tys, sess.checked)?;
    for _ in 0..16 {
        let (mut seen, mut changed) = (Vec::new(), false);
        infer(sess, &mut members, root, &mut seen, &mut changed);
        if !changed {
            break;
        }
    }
    let ty = |l: num::L| match l {
        num::L::Int => Some(Ty::Int),
        num::L::Float => Some(Ty::Float),
        num::L::Bool => Some(Ty::Bool),
        _ => None,
    };
    if members.iter().any(|m| ty(m.ret).is_none()) {
        return why(&f.name, Err("a cycle of calls in which a function's result is not a number or a bool"));
    }
    // (2) every unit, calling the others by the names declared for them
    for m in &mut members {
        m.spec = sess.native.declare(&m.tys, ty(m.ret)?).ok()?;
    }
    let check = checks();
    let mut units = Vec::new();
    for i in 0..members.len() {
        let m = &members[i];
        let unit = num::specialize_with(&m.group, 0, &m.facts, check, &mut |g, tys| {
            let callee = &m.callees[g as usize];
            let key = (Rc::as_ptr(&callee.body) as usize | sess.checked as usize, tys.to_vec());
            if let Some(known) = sess.fns.get(&key) {
                return known.map(|(s, t)| (s, num::L::of(t)));
            }
            members.iter().find(|x| Rc::ptr_eq(&x.f.body, &callee.body) && x.tys == tys).map(|x| (x.spec, x.ret))
        });
        let unit = why(&m.f.name, unit)?;
        if unit.results.first().copied() != ty(m.ret) {
            return why(&m.f.name, Err("a cycle of calls whose result types do not settle"));
        }
        units.push(unit);
    }
    // (3) the code of each: from here a failure leaves names without code
    for (m, unit) in members.iter().zip(&units) {
        if let Err(e) = sess.native.define(m.spec, unit) {
            sess.broken = true;
            return why(&m.f.name, Err(e));
        }
    }
    for m in &members {
        sess.fns.insert((Rc::as_ptr(&m.f.body) as usize | sess.checked as usize, m.tys.clone()), Some((m.spec, ty(m.ret)?)));
        sess.keep.push(Rc::clone(&m.f));
    }
    Some((members[root].spec, ty(members[root].ret)?))
}

/// A function lowered for these argument types: its unit, the facts of the
/// requester, the functions it calls.
fn prepare(f: &Rc<FnValue>, tys: &[Ty], checked: bool) -> Option<(crate::ir::Group, Facts, Vec<Rc<FnValue>>)> {
    if f.params.len() != tys.len() {
        return why(&f.name, Err("a call with another number of arguments"));
    }
    let Some(env) = f.closure.as_ref() else {
        return why(&f.name, Err("a function without an environment"));
    };
    // a call of the function through its own name is a call of itself only
    // while that binding holds it (a redefinition forgets everything compiled)
    let self_stable = matches!(env.borrow().get(&f.name), Some(Value::Fn(g)) if Rc::ptr_eq(&g, f));
    let file = f.module.as_deref().unwrap_or("<fn>").to_string();
    // (the natives a unit calls by name must be the natives: a program that
    // redefines `print` makes the name its own)
    let ctx = ModuleContext { file, names: shadowed(env), checked };
    // what the function reads from outside that is a number and cannot change
    let (free, assigned) = crate::scan::free_names(&f.params, &f.body);
    let mut consts: Vec<(String, lower::Outer)> = Vec::new();
    for n in free {
        if assigned.contains(&n) || consts.iter().any(|(c, _)| *c == n) {
            continue;
        }
        if let Some(b) = env.borrow().lookup(&n) {
            if !b.mutable && b.stable {
                match b.value {
                    Value::Int(x) => consts.push((n, lower::Outer::Int(x))),
                    Value::Float(x) => consts.push((n, lower::Outer::Float(x))),
                    Value::Bool(x) => consts.push((n, lower::Outer::Bool(x))),
                    _ => {}
                }
            }
        }
    }
    let group = why(&f.name, lower::lower_body_with(&f.name, &f.params, &f.body, &ctx, &consts))?;
    let check = checks();
    if check {
        why("unit", crate::verify::group(&group))?;
    }
    let group = why("unit", passes::optimize(&group, check))?;
    let mut callees = Vec::new();
    let natives = natives_of(&group.units[0], env, Some(f), &mut callees);
    let facts = Facts { params: tys.to_vec(), self_stable, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives };
    Some((group, facts, callees))
}

fn build(sess: &mut Session, f: &Rc<FnValue>, tys: &[Ty]) -> Option<(u32, Ty)> {
    let (group, facts, callees) = prepare(f, tys, sess.checked)?;
    let check = checks();
    // (when the code is to be stored: which functions it calls, with which types)
    let mut calls: Vec<(u32, Vec<Ty>, Option<u128>)> = Vec::new();
    let unit = why(
        &f.name,
        num::specialize_with(&group, 0, &facts, check, &mut |g, tys| {
            let callee = &callees[g as usize];
            let got = function(sess, callee, tys);
            if sess.storing && got.is_some() && !calls.iter().any(|(h, t, _)| *h == g && t == tys) {
                let print = sess.prints.get(&(Rc::as_ptr(&callee.body) as usize, tys.to_vec())).copied();
                calls.push((g, tys.to_vec(), print));
            }
            got.map(|(s, t)| (s, num::L::of(t)))
        }),
    )?;
    let ret = match unit.results.first()? {
        t @ (Ty::Int | Ty::Float | Ty::Bool) => *t,
        other => return why(&f.name, Err(format!("a function whose result is a {}", other.name()))),
    };
    let spec = why(&f.name, sess.native.add_callee(&unit))?;
    // listed in the set only when everything it calls is: a function of a cycle,
    // compiled as a whole, has no fingerprint of its own
    if sess.storing {
        if let Some(calls) = calls.into_iter().map(|(g, t, p)| p.map(|p| (g, t, p))).collect::<Option<Vec<_>>>() {
            let own = crate::aot::fingerprint(&group, &facts, sess.checked);
            let full = crate::aot::full_fingerprint(own, &calls);
            sess.prints.insert((Rc::as_ptr(&f.body) as usize, tys.to_vec()), full);
            sess.entries.push(crate::aot::Entry { own, calls, full, blob: spec, name: f.name.clone() });
        }
    }
    Some((spec, ret))
}

/// `fogu build --build`: these functions, for these argument types, compiled
/// to be stored — the set, and for each function whether it is in it (or why not).
pub fn compile_ahead(fns: &[(Rc<FnValue>, Vec<Ty>)]) -> (crate::aot::Set, Vec<(String, Result<(), String>)>) {
    let mut report = Vec::new();
    let Ok(native) = Native::for_aot(fogu_core::runtime::jit::OFF_LINE_PUB) else {
        return (crate::aot::Set::default(), fns.iter().map(|(f, _)| (f.name.clone(), Err("no code generator on this machine".to_string()))).collect());
    };
    let mut sess = Session::new(0, fogu_core::runtime::environment::redefine_epoch(), native);
    sess.storing = true;
    for (f, tys) in fns {
        LAST_WHY.with(|w| *w.borrow_mut() = None);
        let key = (Rc::as_ptr(&f.body) as usize, tys.clone());
        let got = function(&mut sess, f, tys);
        report.push((
            f.name.clone(),
            match (got, sess.prints.contains_key(&key)) {
                (Some(_), true) => Ok(()),
                (Some(_), false) => Err("it is part of a cycle of calls (compiled when the program runs)".to_string()),
                (None, _) => Err(LAST_WHY.with(|w| w.borrow_mut().take()).unwrap_or_else(|| "not a function compiled code is made for".to_string())),
            },
        ));
    }
    let (blobs, places) = sess.native.export();
    let mut set = crate::aot::Set { blobs, entries: Vec::new() };
    for mut e in std::mem::take(&mut sess.entries) {
        if let Some(Some(at)) = places.get(e.blob as usize) {
            e.blob = *at;
            set.entries.push(e);
        }
    }
    (set, report)
}

/// The code this executable carries for the function, loaded: the function is
/// lowered and its facts found as for a compilation, and the stored code is
/// used when its fingerprint — and the fingerprints of the functions it calls —
/// are the ones it was made from.
fn stored_code(sess: &mut Session, f: &Rc<FnValue>, tys: &[Ty]) -> Option<(u32, Ty)> {
    if sess.checked {
        return None;
    }
    if sess.stored.is_none() {
        sess.stored = Some(crate::aot::installed());
    }
    sess.stored.as_ref()?.as_ref()?;
    let (at, _) = stored_match(sess, f, tys)?;
    let set = sess.stored.take()??;
    let blob = set.entries[at].blob;
    let got = sess.native.load(&set, blob, &mut sess.loaded);
    let ret = set.blobs[blob as usize].ret;
    sess.stored = Some(Some(set));
    match got {
        Ok(spec) => {
            if std::env::var_os("FOGU_FIR_DEBUG").is_some() {
                eprintln!("[fir] {}: code compiled ahead of time", f.name);
            }
            Some((spec, ret))
        }
        Err(e) => why(&f.name, Err(e)),
    }
}

/// The entry of the stored set made from what this function is now, and its
/// full fingerprint.
fn stored_match(sess: &mut Session, f: &Rc<FnValue>, tys: &[Ty]) -> Option<(usize, u128)> {
    let key = (Rc::as_ptr(&f.body) as usize, tys.to_vec());
    if let Some(known) = sess.matched.get(&key) {
        return *known;
    }
    // (a cycle of calls is never in a set: stop a walk that comes back)
    sess.matched.insert(key.clone(), None);
    let found = (|| {
        let (group, facts, callees) = prepare(f, tys, false)?;
        let own = crate::aot::fingerprint(&group, &facts, false);
        let candidates: Vec<(usize, Vec<(u32, Vec<Ty>, u128)>, u128)> =
            sess.stored.as_ref()?.as_ref()?.entries.iter().enumerate().filter(|(_, e)| e.own == own).map(|(i, e)| (i, e.calls.clone(), e.full)).collect();
        for (i, calls, full) in candidates {
            let same = calls.iter().all(|(g, t, want)| callees.get(*g as usize).and_then(|c| stored_match(sess, c, t)).is_some_and(|(_, got)| got == *want));
            if same {
                return Some((i, full));
            }
        }
        None
    })();
    sess.matched.insert(key, found);
    found
}
