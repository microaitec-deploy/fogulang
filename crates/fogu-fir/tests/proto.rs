//! The tests of the FIR prototype (docs/architecture/fir-prototype.md §12).

use fogu_fir::ir::*;
use fogu_fir::lower::{self, ModuleContext};
use fogu_fir::num::{self, Facts, L};
use fogu_fir::passes::{self, Step};
use fogu_fir::{print, verify};
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn programs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(root().join("tests/fir")).unwrap().filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "fg")).collect();
    out.push(root().join("../../bench/mandel.fg"));
    out.push(root().join("tests/fir/bench/fib25.fg"));
    out.push(root().join("tests/fir/bench/loop.fg"));
    out.push(root().join("tests/fir/bench/div.fg"));
    out.sort();
    out
}

fn run(args: &[&str], file: &Path) -> (String, String, i32) {
    // (the file by its name, from its folder: the same text in every message)
    let o = Command::new(env!("CARGO_BIN_EXE_fir-proto")).arg(args[0]).arg(file.file_name().unwrap()).args(&args[1..]).current_dir(file.parent().unwrap()).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string(), o.status.code().unwrap_or(-1))
}

fn lower_file(name: &str) -> (Vec<fogu_core::runtime::ast::Stmt>, ModuleContext) {
    let path = if name.starts_with("bench/") { root().join("../..").join(name) } else { root().join("tests/fir").join(name) };
    let program = fogu_fir::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let ctx = ModuleContext::of(path.file_name().unwrap().to_str().unwrap(), &program);
    (program, ctx)
}

/// The reference evaluator gives what the interpreter gives: output, error
/// message with its line, exit code — on `fir.core`, with loop units, as
/// `fir.num`, and without the passes.
#[test]
fn evaluator_agrees_with_the_interpreter() {
    for f in programs() {
        let want = run(&["interp"], &f);
        // (--native: the fir.num units as machine code made by Cranelift)
        for mode in [&[][..], &["--osr"], &["--num"], &["--osr", "--num"], &["--no-opt"], &["--native"], &["--osr", "--native"]] {
            let mut args = vec!["eval"];
            args.extend_from_slice(mode);
            let got = run(&args, &f);
            assert_eq!(got, want, "{} {:?}", f.display(), mode);
        }
    }
}

/// Compiled code checks the stack: a recursion without an end stops with the
/// interpreter's own error (the reference evaluator has no such limit, so this
/// is compared in the native mode only).
#[test]
fn native_code_checks_the_stack() {
    let f = root().join("tests/fir/native/stack.fg");
    let want = run(&["interp"], &f);
    assert!(want.1.contains("stack overflow (recursion too deep)"), "{:?}", want);
    assert_eq!(run(&["eval", "--native"], &f), want);
}

/// Every unit of every program verifies after the lowering and after every step.
#[test]
fn every_boundary_verifies() {
    for f in programs() {
        let (out, err, code) = run(&["verify"], &f);
        assert_eq!(code, 0, "{}: {}{}", f.display(), out, err);
    }
}

/// `fib` and the loops really run as `fir.num` when asked.
#[test]
fn hot_units_are_specialized() {
    let path = root().join("../../bench/mandel.fg");
    let o = Command::new(env!("CARGO_BIN_EXE_fir-proto")).arg("eval").arg(&path).args(["--osr", "--num"]).env("FIR_STATS", "1").output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("1 unit runs as fir.num"), "{}", err);
    let (program, ctx) = lower_file("bench/fib.fg");
    let g = lower::lower_function(&program, "fib", &ctx).unwrap();
    let n = num::convert(&g, 0, &Facts { params: vec![Ty::Int], self_stable: true, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() }).unwrap();
    assert_eq!(n.results, vec![Ty::Int]);
    assert!(n.ops.iter().all(|o| !matches!(o.kind(), Kind::Core(_))), "a fir.core op survived");
    // without a stable binding, or for a float, the call through the global cannot be a self call
    assert!(num::convert(&g, 0, &Facts { params: vec![Ty::Int], self_stable: false, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() }).is_err());
    // the fir.core unit is untouched by a conversion, failed or not
    assert_eq!(print::group(&g), print::group(&lower::lower_function(&program, "fib", &ctx).unwrap()));
}

/// The printed FIR of the reference inputs is pinned (layout A; layout B
/// numbers the results of one op the other way round).
#[cfg(not(feature = "results-table"))]
#[test]
fn golden_fir() {
    let cases: Vec<(&str, Box<dyn Fn() -> String>)> = vec![
        ("fib.core", Box::new(|| {
            let (p, c) = lower_file("bench/fib.fg");
            print::group(&lower::lower_function(&p, "fib", &c).unwrap())
        })),
        ("fib.num", Box::new(|| {
            let (p, c) = lower_file("bench/fib.fg");
            let g = passes::optimize(&lower::lower_function(&p, "fib", &c).unwrap(), true).unwrap();
            print::group(&Group { units: vec![num::convert(&g, 0, &Facts { params: vec![Ty::Int], self_stable: true, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() }).unwrap()] })
        })),
        ("loop.core", Box::new(|| {
            let (p, c) = lower_file("bench/loop.fg");
            print::group(&lower::lower_loop(&p, 0, &c).unwrap())
        })),
        ("loop.num", Box::new(|| {
            let (p, c) = lower_file("bench/loop.fg");
            let g = passes::optimize(&lower::lower_loop(&p, 0, &c).unwrap(), true).unwrap();
            print::group(&Group { units: vec![num::convert(&g, 0, &Facts { params: vec![Ty::Int], self_stable: false, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() }).unwrap()] })
        })),
        ("mandel.num", Box::new(|| {
            let (p, c) = lower_file("bench/mandel.fg");
            let g = passes::optimize(&lower::lower_loop(&p, 0, &c).unwrap(), true).unwrap();
            print::group(&Group { units: vec![num::convert(&g, 0, &Facts { params: vec![Ty::Int], self_stable: false, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() }).unwrap()] })
        })),
        ("closure.core", Box::new(|| {
            let (p, c) = lower_file("closure.fg");
            print::group(&lower::lower_function(&p, "counter", &c).unwrap())
        })),
        ("tuple_try.core", Box::new(|| {
            let (p, c) = lower_file("tuple_try.fg");
            print::group(&lower::lower_function(&p, "twice", &c).unwrap())
        })),
        ("defer.core", Box::new(|| {
            let (p, c) = lower_file("defer.fg");
            print::group(&lower::lower_function(&p, "early", &c).unwrap())
        })),
        ("fold.opt", Box::new(|| {
            let (p, c) = lower_file("fold.fg");
            print::group(&passes::optimize(&lower::lower_function(&p, "consts", &c).unwrap(), true).unwrap())
        })),
    ];
    let bless = std::env::var("FIR_BLESS").is_ok();
    for (name, make) in cases {
        let got = make();
        let path = root().join("tests/fir/golden").join(format!("{}.txt", name));
        if bless {
            std::fs::write(&path, &got).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
        assert_eq!(got, want, "{} (FIR_BLESS=1 writes it; review the diff)", name);
    }
}

/// What is outside the prototype is `Unsupported`, with its line, and no panic.
#[test]
fn outside_the_subset_is_unsupported() {
    for (src, what) in [
        ("struct P { x: int }\n", "struct"),
        ("fn f() { return 1 }\nfg f()\n", "fg"),
        ("return 1\n", "'return' outside a function"),
    ] {
        let program = fogu_fir::parse(src).unwrap();
        let ctx = ModuleContext::of("t.fg", &program);
        let e = lower::lower_module(&program, &ctx, false).err().unwrap_or_else(|| panic!("'{}' was lowered", src));
        assert!(e.construct.contains(what), "{:?} for {}", e, src);
        assert!(e.line >= 1, "{:?}", e);
    }
}

// ---------- the verifier: one negative test per rule ----------

fn fib_unit() -> Group {
    let (p, c) = lower_file("bench/fib.fg");
    lower::lower_function(&p, "fib", &c).unwrap()
}

/// Rebuilds the unit after `edit` changed its draft, and gives the rule that rejects it.
fn broken(g: &Group, edit: impl FnOnce(&mut Draft)) -> &'static str {
    let mut d = Draft::from_unit(&g.units[0]);
    edit(&mut d);
    let (u, _) = d.finish();
    let g2 = Group { units: vec![u] };
    match verify::group(&g2) {
        Ok(()) => "accepted",
        Err(e) => e.rule,
    }
}

fn tampered(g: &Group, edit: impl FnOnce(&mut Unit)) -> &'static str {
    let mut u = g.units[0].clone();
    edit(&mut u);
    match verify::group(&Group { units: vec![u] }) {
        Ok(()) => "accepted",
        Err(e) => e.rule,
    }
}

#[test]
fn the_verifier_rejects_each_broken_rule() {
    let g = fib_unit();
    assert!(verify::group(&g).is_ok());
    // a block that does not end with a terminator
    assert_eq!(broken(&g, |d| { d.blocks[1].ops.pop(); }), "cf.terminator");
    // a terminator in the middle of a block
    assert_eq!(broken(&g, |d| { let t = d.blocks[1].ops[0].clone(); d.blocks[2].ops.insert(0, t); }), "cf.terminator");
    // a branch to a block that is not there
    assert_eq!(tampered(&g, |u| u.succs[0].block = 99), "cf.targets");
    // a block nothing reaches
    assert_eq!(broken(&g, |d| { let b = d.block(); let v = d.params[0]; let mut r = DOp::new(Kind::Cf(Cf::Ret), 1); r.wide = vec![v]; d.blocks[b].ops.push(r); }), "cf.reachable");
    // a branch that passes a value to a block without arguments
    assert_eq!(broken(&g, |d| { let v = d.params[0]; d.blocks[0].ops.last_mut().unwrap().succs[0].args.push(v); }), "cf.block_args");
    // a function that returns two values
    assert_eq!(broken(&g, |d| { let v = d.params[0]; d.blocks[1].ops[0].wide.push(v); }), "cf.returns");
    // a use before its definition, in the same block
    assert_eq!(
        broken(&g, |d| {
            let add = d.blocks[2].ops.iter().find(|o| o.kind == Kind::Core(Core::Add)).unwrap().res[0];
            let sub = d.blocks[2].ops.iter().position(|o| o.kind == Kind::Core(Core::Sub)).unwrap();
            d.blocks[2].ops[sub].b = add;
        }),
        "ssa.dominance"
    );
    // a use of a value defined in a block that does not dominate
    assert_eq!(broken(&g, |d| { let v = d.blocks[2].ops[1].res[0]; d.blocks[1].ops[0].wide = vec![v]; }), "ssa.cross_block");
    // a value that is not in the unit
    assert_eq!(tampered(&g, |u| { let i = u.ops.iter().position(|o| o.kind() == Kind::Core(Core::Lt)).unwrap(); u.ops[i].a = 999; }), "value.exists");
    // a condition that is not a bool
    assert_eq!(broken(&g, |d| { let v = d.params[0]; d.blocks[0].ops.last_mut().unwrap().a = v; }), "op.operands");
    // a constant of the wrong type
    assert_eq!(tampered(&g, |u| { u.consts[0] = Const::Float(2.0); }), "op.immediates");
    // an op without a line
    assert_eq!(tampered(&g, |u| u.lines[0] = 0), "op.position");
    // a name that is not in the table
    assert_eq!(tampered(&g, |u| { let i = u.ops.iter().position(|o| o.kind() == Kind::Core(Core::GlobalGet)).unwrap(); u.ops[i].a = 99; }), "unit.names");
    // an op of another dialect
    assert_eq!(tampered(&g, |u| { let i = u.ops.iter().position(|o| o.kind() == Kind::Core(Core::Add)).unwrap(); u.ops[i].kind = Kind::Num(Num::IAddOvf).encode(); }), "unit.dialect");
    // a result count that is not the kind's
    assert_eq!(tampered(&g, |u| { let i = u.ops.iter().position(|o| o.kind() == Kind::Core(Core::Add)).unwrap(); u.ops[i].nres = 0; }), "value.single_def");
    // the cached type differs from the value's
    assert_eq!(tampered(&g, |u| { let i = u.ops.iter().position(|o| o.kind() == Kind::Core(Core::Lt)).unwrap(); u.ops[i].ty = Ty::Int; }), "value.type_cache");
    // a value whose origin points elsewhere
    assert_eq!(tampered(&g, |u| { let v = u.params[0] as usize; u.values[v].index = 3; }), "unit.params");
    assert_eq!(tampered(&g, |u| { let i = u.ops.iter().position(|o| o.kind() == Kind::Core(Core::Lt)).unwrap(); let r = u.result(&u.ops[i], 0) as usize; u.values[r].index = 1; }), "value.origin");
    // a function with two result types; the entry block with an argument
    assert_eq!(tampered(&g, |u| u.results.push(Ty::Any)), "unit.kind");
    assert_eq!(tampered(&g, |u| { u.n_params = 0; }), "unit.params");
    // a deferred action in a unit that is not marked
    let (p, c) = lower_file("defer.fg");
    let dg = lower::lower_function(&p, "two", &c).unwrap();
    assert_eq!(tampered(&dg, |u| u.defers = false), "op.effects");
    // a closure with a capture given twice, and of a unit outside the group
    let (p, c) = lower_file("closure.fg");
    let cg = lower::lower_function(&p, "pair", &c).unwrap();
    let rule = {
        let mut g2 = cg.clone();
        let u = &mut g2.units[0];
        let i = u.ops.iter().position(|o| o.kind() == Kind::Core(Core::Closure)).unwrap();
        let at = u.ops[i].a as usize;
        u.operands[at] = 77;
        verify::group(&g2).err().map(|e| e.rule)
    };
    assert_eq!(rule, Some("group.refs"));
    let rule = {
        let mut g2 = cg.clone();
        let u = &mut g2.units[0];
        let i = u.ops.iter().position(|o| o.kind() == Kind::Core(Core::Closure)).unwrap();
        u.ops[i].b += 1; // one capture too many: it takes the next operand
        verify::group(&g2).err().map(|e| e.rule)
    };
    assert_eq!(rule, Some("closure.captures"));
}

// ---------- the pass check: a wrong pass is caught ----------

fn rule_of(r: Result<(), verify::VerifyError>) -> &'static str {
    r.err().map(|e| e.rule).unwrap_or("accepted")
}

#[test]
fn a_wrong_pass_is_caught() {
    let g = fib_unit();
    let before = &g.units[0];
    // the real steps pass
    let (after, maps) = passes::dce(before);
    assert_eq!(rule_of(passes::check_step(before, &after, &maps, Step::Dce)), "accepted");
    let (after, maps) = passes::fold_cleanup(before);
    assert_eq!(rule_of(passes::check_step(before, &after, &maps, Step::FoldCleanup)), "accepted");

    // "dce" that removes an op that may fail (the subtraction)
    let mut d = Draft::from_unit(before);
    let i = d.blocks[2].ops.iter().position(|o| o.kind == Kind::Core(Core::Sub)).unwrap();
    let dead = d.blocks[2].ops.remove(i);
    let keep = d.params[0];
    for o in &mut d.blocks[2].ops {
        o.for_each_use(|v| if *v == dead.res[0] { *v = keep });
    }
    let (after, maps) = d.finish();
    assert_eq!(rule_of(passes::check_step(before, &after, &maps, Step::Dce)), "pass.removal");

    // a pass that rewires a use to another value
    let mut d = Draft::from_unit(before);
    let p = d.params[0];
    let add = d.blocks[2].ops.iter().position(|o| o.kind == Kind::Core(Core::Add)).unwrap();
    d.blocks[2].ops[add].a = p;
    let (after, maps) = d.finish();
    assert_eq!(rule_of(passes::check_step(before, &after, &maps, Step::Dce)), "pass.data");

    // a pass that moves an op to another block
    let mut d = Draft::from_unit(before);
    let c = d.blocks[2].ops.iter().position(|o| o.kind == Kind::Core(Core::ConstInt)).unwrap();
    let moved = d.blocks[2].ops.remove(c);
    d.blocks[0].ops.insert(0, moved);
    let (after, maps) = d.finish();
    assert_eq!(rule_of(passes::check_step(before, &after, &maps, Step::Dce)), "pass.placement");

    // a pass that swaps two calls (their effects conflict)
    let mut d = Draft::from_unit(before);
    let calls: Vec<usize> = d.blocks[2].ops.iter().enumerate().filter(|(_, o)| o.kind == Kind::Core(Core::Call)).map(|(i, _)| i).collect();
    // move the second call, and what it needs, before the first
    let second: Vec<DOp> = d.blocks[2].ops.drain(calls[0] + 1..=calls[1]).collect();
    for (k, o) in second.into_iter().enumerate() {
        d.blocks[2].ops.insert(calls[0] - 2 + k, o);
    }
    let (after, maps) = d.finish();
    assert_eq!(rule_of(passes::check_step(before, &after, &maps, Step::Dce)), "pass.effects");

    // a "fold" that writes the wrong constant
    let (p, c) = lower_file("fold.fg");
    let fg = lower::lower_function(&p, "consts", &c).unwrap();
    let before = &fg.units[0];
    let (mut after, maps) = passes::fold_cleanup(before);
    let k = after.ops.iter().position(|o| o.kind() == Kind::Core(Core::ConstInt) && matches!(after.consts[o.a as usize], Const::Int(12))).unwrap();
    let at = after.ops[k].a as usize;
    after.consts[at] = Const::Int(13);
    assert_eq!(rule_of(passes::check_step(before, &after, &maps, Step::FoldCleanup)), "pass.fold");
}

/// The range pass drops an overflow check only with a proof, and the check
/// of the step refuses a check dropped without one.
#[test]
fn range_facts_are_proved() {
    use fogu_fir::ranges;
    let (p, c) = lower_file("bench/loop.fg");
    let g = passes::optimize(&lower::lower_loop(&p, 0, &c).unwrap(), true).unwrap();
    let before = num::convert(&g, 0, &Facts { params: vec![Ty::Int], self_stable: false, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() }).unwrap();
    let (after, maps) = ranges::run(&before);
    assert_eq!(rule_of(passes::check_step(&before, &after, &maps, Step::Ranges)), "accepted");
    let count = |u: &Unit, k: Num| u.ops.iter().filter(|o| o.kind() == Kind::Num(k)).count();
    // `(i % 7) * 3` and the counter's `+ 1` are proved; `sum + …` is not: it stays checked
    assert_eq!((count(&after, Num::IMul), count(&after, Num::IAdd), count(&after, Num::IAddOvf)), (1, 1, 1));
    // a pass that drops the check of `sum + …` too
    let mut d = Draft::from_unit(&before);
    for b in &mut d.blocks {
        for o in &mut b.ops {
            if o.kind == Kind::Num(Num::IAddOvf) {
                o.kind = Kind::Num(Num::IAdd);
            }
        }
    }
    let (wrong, maps) = d.finish();
    assert_eq!(rule_of(passes::check_step(&before, &wrong, &maps, Step::Ranges)), "pass.ranges");
    // the counter of a loop: its range at the header, and the tighter one in the body
    let r = ranges::analyze(&before);
    let counter = before.args_of(1)[0];
    assert_eq!(r.of(counter, 1), Some((0, 20000000)));
    assert_eq!(r.of(counter, 2), Some((0, 19999999)));
}

#[test]
fn the_lattice_joins_without_widening() {
    assert_eq!(L::Bot.join(L::Int), L::Int);
    assert_eq!(L::Int.join(L::Int), L::Int);
    assert_eq!(L::Int.join(L::Float), L::Top);
    assert_eq!(L::Bool.join(L::Int), L::Top);
    assert_eq!(L::Top.join(L::Float), L::Top);
}

/// An op record is 16 bytes and a value 12 (the hypothesis of fir.md §4).
#[test]
fn record_sizes() {
    assert_eq!(std::mem::size_of::<Op>(), 16);
    assert_eq!(std::mem::size_of::<ValueInfo>(), 12);
}

// ---------- frame states (§16.5): what a loop hands over when an op stops ----------

fn state_loop() -> Group {
    use fogu_core::runtime::ast::Stmt;
    let src = "let a = 0\nlet b = 0\nlet d = 9\nwhile a < 100 {\n    a = a + 1\n    b = b + 100 / d\n}\n";
    let program = fogu_fir::parse(src).unwrap();
    let ctx = ModuleContext::of("state.fg", &program);
    let Some(Stmt::While { cond, body, .. }) = program.iter().find(|s| matches!(s, Stmt::While { .. })) else { panic!("no loop") };
    let slots: Vec<String> = ["a", "b", "d"].iter().map(|s| s.to_string()).collect();
    lower::lower_runtime_loop(&lower::RuntimeLoop::While { cond, body }, &slots, &[], &ctx).unwrap()
}

/// A loop the runtime would hand over, from its source and its slots.
fn runtime_while(src: &str, slots: &[&str]) -> Group {
    use fogu_core::runtime::ast::Stmt;
    let program = fogu_fir::parse(src).unwrap();
    let ctx = ModuleContext::of("loop.fg", &program);
    let Some(Stmt::While { cond, body, .. }) = program.iter().find(|s| matches!(s, Stmt::While { .. })) else { panic!("no loop") };
    let slots: Vec<String> = slots.iter().map(|s| s.to_string()).collect();
    lower::lower_runtime_loop(&lower::RuntimeLoop::While { cond, body }, &slots, &[], &ctx).unwrap()
}

/// Identity (§16.5, contract 2): a list in `fir.num` is a slot of the unit, nothing else.
#[test]
fn a_list_is_only_ever_a_slot() {
    let facts = |tys: &[Ty]| Facts { params: tys.to_vec(), self_stable: false, ranges: vec![None; tys.len()], elems: vec![None; tys.len()], packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
    // a variable that changes list is not a slot any more: not taken
    let g = runtime_while("let k = 0\nwhile k < 9 {\n    k = k + 1\n    cur = ys\n}\n", &["cur", "k", "ys"]);
    let g = passes::optimize(&g, true).unwrap();
    let e = num::specialize(&g, 0, &facts(&[Ty::List, Ty::Int, Ty::List]), true).unwrap_err();
    assert!(e.construct.contains("not one of the loop's own slots"), "{}", e.construct);
    // a name made in the body for a slot is the slot itself
    let g = runtime_while("let k = 0\nwhile k < 9 {\n    let same = xs\n    same.push(k)\n    k = k + xs.len()\n}\n", &["k", "xs"]);
    let g = passes::optimize(&g, true).unwrap();
    let n = Group { units: vec![num::specialize(&g, 0, &facts(&[Ty::Int, Ty::List]), true).unwrap()] };
    let u = &n.units[0];
    let list = u.params[1];
    let push = &u.ops[op_at(u, Kind::Num(Num::ListPushI)) as usize];
    let len = &u.ops[op_at(u, Kind::Num(Num::ListLen)) as usize];
    assert_eq!((push.a, len.a), (list, list));
    // the verifier refuses a list that an op makes
    assert_eq!(broken(&n, |_| {}), "accepted");
    assert_eq!(
        broken(&n, |d| {
            for b in &d.blocks {
                for o in &b.ops {
                    if o.kind == Kind::Num(Num::ListLen) {
                        d.values[o.res[0] as usize].ty = Ty::List;
                    }
                }
            }
        }),
        "object.identity"
    );
}

fn op_at(u: &Unit, kind: Kind) -> OpId {
    u.ops.iter().position(|o| o.kind() == kind).unwrap() as OpId
}

#[test]
fn frame_states_say_what_an_op_hands_over() {
    let g = state_loop();
    verify::group(&g).unwrap();
    let u = &g.units[0];
    // the variables the loop carries: `a` and `b` (`d` is only read)
    assert_eq!(u.live_out.iter().map(|n| u.name_of(*n)).collect::<Vec<_>>(), ["a", "b"]);
    // the three ops of the body that may fail have a state; the condition has none
    assert_eq!(u.states.len(), 3);
    assert!(!u.stops(op_at(u, Kind::Core(Core::Lt))));
    assert!(print::group(&g).contains(" state [%"));
    // at the division `a` is already the new `a`, and `b` still the one the iteration began with
    let header = u.args_of(1).to_vec();
    let first_add = op_at(u, Kind::Core(Core::Add));
    let new_a = u.result(&u.ops[first_add as usize], 0);
    assert_eq!(u.state_of(first_add), &header[..]);
    assert_eq!(u.state_of(op_at(u, Kind::Core(Core::Div))), &[new_a, header[1]]);

    // the passes keep them, the conversion maps them, and an op proved not to fail loses its own
    let g = passes::optimize(&g, true).unwrap();
    let facts = Facts { params: vec![Ty::Int; 3], self_stable: false, ranges: vec![None; 3], elems: vec![None; 3], packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
    let n = num::specialize(&g, 0, &facts, true).unwrap();
    assert!(!n.stops(op_at(&n, Kind::Num(Num::IAdd))), "`a + 1` cannot overflow under `a < 100`");
    for kind in [Num::IDiv, Num::IAddOvf] {
        let st = n.state_of(op_at(&n, Kind::Num(kind)));
        assert_eq!(st.len(), 2);
        assert!(st.iter().all(|v| n.values[*v as usize].ty == Ty::Int));
    }
}

#[test]
fn a_broken_frame_state_is_rejected() {
    let g = state_loop();
    let at = |d: &Draft, kind: Core| -> (usize, usize) {
        for (bi, b) in d.blocks.iter().enumerate() {
            if let Some(i) = b.ops.iter().position(|o| o.kind == Kind::Core(kind)) {
                return (bi, i);
            }
        }
        panic!("no such op")
    };
    assert_eq!(broken(&g, |_| {}), "accepted");
    // a state on an op that cannot stop
    assert_eq!(
        broken(&g, |d| {
            let (b, i) = at(d, Core::Div);
            let st = d.blocks[b].ops[i].state.clone();
            let (b, i) = at(d, Core::Lt);
            d.blocks[b].ops[i].stops = true;
            d.blocks[b].ops[i].state = st;
        }),
        "state.op"
    );
    // a state that misses a variable
    assert_eq!(
        broken(&g, |d| {
            let (b, i) = at(d, Core::Div);
            d.blocks[b].ops[i].state.pop();
        }),
        "state.complete"
    );
    // a state that reads a value made after the op
    assert_eq!(
        broken(&g, |d| {
            let (b, i) = at(d, Core::Div);
            let later = d.blocks[b].ops[i + 1].res[0];
            d.blocks[b].ops[i].state[1] = later;
        }),
        "ssa.dominance"
    );
    // fir.num: a value of another type for a variable
    let g = passes::optimize(&g, true).unwrap();
    let facts = Facts { params: vec![Ty::Int; 3], self_stable: false, ranges: vec![None; 3], elems: vec![None; 3], packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
    let n = Group { units: vec![num::specialize(&g, 0, &facts, true).unwrap()] };
    let cond = n.units[0].result(&n.units[0].ops[op_at(&n.units[0], Kind::Num(Num::ICmpLt)) as usize], 0);
    let edit = |d: &mut Draft, f: &dyn Fn(&mut DOp)| {
        for b in &mut d.blocks {
            for o in &mut b.ops {
                if o.kind == Kind::Num(Num::IDiv) {
                    f(o);
                }
            }
        }
    };
    assert_eq!(broken(&n, |d| edit(d, &|o| o.state[0] = cond)), "state.types");

    // a pass that forgets a state, and one that hands over a stale variable
    let before = &n.units[0];
    let mut d = Draft::from_unit(before);
    edit(&mut d, &|o| {
        o.stops = false;
        o.state.clear();
    });
    let (after, maps) = d.finish();
    assert_eq!(rule_of(passes::check_step(before, &after, &maps, Step::Dce)), "pass.state");
    let stale = before.args_of(1)[0];
    let mut d = Draft::from_unit(before);
    edit(&mut d, &|o| o.state[0] = stale);
    let (after, maps) = d.finish();
    assert_eq!(rule_of(passes::check_step(before, &after, &maps, Step::Dce)), "pass.state");
}

// ---------- texts and maps (§16.6) ----------

/// A text is an expression: it has ops, no storage, and exists where an op consumes it.
#[test]
fn a_text_is_an_expression() {
    let facts = |tys: &[Ty]| Facts { params: tys.to_vec(), self_stable: false, ranges: vec![None; tys.len()], elems: vec![None; tys.len()], packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
    let src = "let k = 0\nwhile k < 9 {\n    let key = \"k\" + str(k)\n    xs.push(key)\n    m[key + `-${k}`] = k\n    k = k + m.len()\n}\n";
    let g = runtime_while(src, &["k", "m", "xs"]);
    let g = passes::optimize(&g, true).unwrap();
    let n = Group { units: vec![num::specialize(&g, 0, &facts(&[Ty::Int, Ty::Map, Ty::List]), true).unwrap()] };
    let u = &n.units[0];
    let text = print::group(&n);
    for want in ["s.const", "s.from.i", "s.cat", "list.push.s", "map.set.i", "map.len"] {
        assert!(text.contains(want), "no {} in:\n{}", want, text);
    }
    // one text, two consumers: both read the same expression
    let push = &u.ops[op_at(u, Kind::Num(Num::ListPushS)) as usize];
    let first_cat = u.result(&u.ops[op_at(u, Kind::Num(Num::SCat)) as usize], 0);
    assert_eq!(push.b, first_cat);
    assert_eq!(broken(&n, |_| {}), "accepted");
    // a text that goes around the loop is not an expression any more
    assert_eq!(
        broken(&n, |d| {
            let v = d.block_arg(1, Ty::Str);
            let _ = v;
            for b in &mut d.blocks {
                for o in &mut b.ops {
                    for s in &mut o.succs {
                        if s.block == 1 {
                            s.args.push(first_cat);
                        }
                    }
                }
            }
        }),
        "text.expression"
    );
    // a map that an op would make
    assert_eq!(
        broken(&n, |d| {
            for b in &d.blocks {
                for o in &b.ops {
                    if o.kind == Kind::Num(Num::MapLen) {
                        d.values[o.res[0] as usize].ty = Ty::Map;
                    }
                }
            }
        }),
        "object.identity"
    );

    // not taken: a text carried by a variable, a text joined with a number, a slot printed
    let declined = |src: &str, slots: &[&str], tys: &[Ty]| -> String {
        let g = passes::optimize(&runtime_while(src, slots), true).unwrap();
        num::specialize(&g, 0, &facts(tys), true).unwrap_err().construct
    };
    let e = declined("let k = 0\nlet s = \"\"\nwhile k < 9 {\n    k = k + 1\n    s = \"a\" + str(k)\n    xs.push(s)\n}\n", &["k", "s", "xs"], &[Ty::Int, Ty::Str, Ty::List]);
    assert!(e.contains("a text held by a variable"), "{}", e);
    let e = declined("let k = 0\nwhile k < 9 {\n    k = k + 1\n    xs.push(\"a\" + k)\n}\n", &["k", "xs"], &[Ty::Int, Ty::List]);
    assert!(e.contains("whose types are not known"), "{}", e);
    let e = declined("let k = 0\nwhile k < 9 {\n    k = k + 1\n    print(xs)\n}\n", &["k", "xs"], &[Ty::Int, Ty::List]);
    assert!(e.contains("a print of something"), "{}", e);
}

/// A literal makes one object: one taker, in the block that makes it (§16.7).
#[test]
fn a_literal_is_taken_once() {
    let facts = |tys: &[Ty]| Facts { params: tys.to_vec(), self_stable: false, ranges: vec![None; tys.len()], elems: vec![None; tys.len()], packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
    let src = "let k = 0\nwhile k < 9 {\n    xs.push([k, \"a\", [k]])\n    m[\"k\"] = {\"v\": k, \"w\": [1.5]}\n    k = k + 1\n}\n";
    let g = passes::optimize(&runtime_while(src, &["k", "m", "xs"]), true).unwrap();
    let n = Group { units: vec![num::specialize(&g, 0, &facts(&[Ty::Int, Ty::Map, Ty::List]), true).unwrap()] };
    let text = print::group(&n);
    for want in ["v.list", "v.map", "list.push.v", "map.set.v"] {
        assert!(text.contains(want), "no {} in:\n{}", want, text);
    }
    assert_eq!(broken(&n, |_| {}), "accepted");
    // the same literal taken by two pushes would be two objects
    assert_eq!(
        broken(&n, |d| {
            for b in &mut d.blocks {
                if let Some(i) = b.ops.iter().position(|o| o.kind == Kind::Num(Num::ListPushV)) {
                    let again = b.ops[i].clone();
                    b.ops.insert(i, again);
                }
            }
        }),
        "value.linear"
    );
    // not taken: one literal stored twice, one stored on every turn of an inner loop
    let declined = |src: &str| -> String {
        let g = passes::optimize(&runtime_while(src, &["k", "xs"]), true).unwrap();
        num::specialize(&g, 0, &facts(&[Ty::Int, Ty::List]), true).unwrap_err().construct
    };
    let e = declined("let k = 0\nwhile k < 9 {\n    let p = [k]\n    xs.push(p)\n    xs.push(p)\n    k = k + 1\n}\n");
    assert!(e.contains("not taken exactly once"), "{}", e);
    let e = declined("let k = 0\nwhile k < 9 {\n    let p = [k]\n    let j = 0\n    while j < 2 {\n        xs.push(p)\n        j = j + 1\n    }\n    k = k + 1\n}\n");
    assert!(e.contains("not taken exactly once"), "{}", e);
}

/// Sized lists (§16.8): the same slot, read with the same ops; a push the
/// kind may refuse is a checked one, and the snapshot is the compact storage.
#[test]
fn a_sized_list_is_pushed_to_by_its_kind() {
    use fogu_core::runtime::array::{STORE_FLOAT, STORE_INT, STORE_NONE};
    let src = "let k = 0\nwhile k < 9 {\n    xs.push(k)\n    k = k + xs.len() + xs[0]\n}\n";
    let unit = |class: Option<u8>| {
        let g = passes::optimize(&runtime_while(src, &["k", "xs"]), true).unwrap();
        let facts = Facts { params: vec![Ty::Int, Ty::List], self_stable: false, ranges: vec![None; 2], elems: vec![None, Some(Ty::Int)], packed: vec![None, class], frozen: Vec::new(), natives: Vec::new() };
        print::group(&Group { units: vec![num::specialize(&g, 0, &facts, true).unwrap()] })
    };
    // an ordinary list, a list<int>, a list<float>: the plain push
    for class in [None, Some(STORE_INT), Some(STORE_FLOAT)] {
        let text = unit(class);
        assert!(text.contains("list.push.i") && !text.contains("list.push.chk"), "{:?}:\n{}", class, text);
    }
    // a list<u8>: the int may be out of range
    let text = unit(Some(STORE_NONE));
    assert!(text.contains("list.push.chk.i") && text.contains("list.len") && text.contains("list.get.i"), "{}", text);
    // a text is never pushed to a sized list by compiled code
    let g = passes::optimize(&runtime_while("let k = 0\nwhile k < 9 {\n    xs.push(\"a\")\n    k = k + 1\n}\n", &["k", "xs"]), true).unwrap();
    let facts = Facts { params: vec![Ty::Int, Ty::List], self_stable: false, ranges: vec![None; 2], elems: vec![None, Some(Ty::Int)], packed: vec![None, Some(STORE_INT)], frozen: Vec::new(), natives: Vec::new() };
    let e = num::specialize(&g, 0, &facts, true).unwrap_err().construct;
    assert!(e.contains("a value its kind does not hold"), "{}", e);
}

// ---------- more of the language (§16.10) ----------

fn int_facts(n: usize) -> Facts {
    Facts { params: vec![Ty::Int; n], self_stable: false, ranges: vec![None; n], elems: vec![None; n], packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() }
}

/// Bits: `& | ^ ~` cannot fail; a shift can (a negative count) and stops with its state.
#[test]
fn bit_operators_have_their_own_ops() {
    let src = "let k = 0\nlet h = 7\nwhile k < 9 {\n    h = ((h ^ k) & 255) | (~k >> 1)\n    h = h << k\n    k = k + 1\n}\n";
    let g = passes::optimize(&runtime_while(src, &["h", "k"]), true).unwrap();
    let u = num::specialize(&g, 0, &int_facts(2), true).unwrap();
    let text = print::group(&Group { units: vec![u.clone()] });
    for want in ["i.xor", "i.and", "i.or", "i.not", "i.shr", "i.shl"] {
        assert!(text.contains(want), "no {} in:\n{}", want, text);
    }
    assert!(u.stops(op_at(&u, Kind::Num(Num::IShl))) && u.stops(op_at(&u, Kind::Num(Num::IShr))));
    assert!(!u.stops(op_at(&u, Kind::Num(Num::IAnd))));
}

/// `match`: tests with the ops of the language; a variable an arm assigns goes around the loop.
#[test]
fn match_is_control_flow() {
    let src = "let k = 0\nlet big = 0\nlet small = 0\nwhile k < 9 {\n    match k % 3 {\n        0 => big = big + k\n        v if v > 1 => small = small + v\n        _ => k = k + 0\n    }\n    k = k + 1\n}\n";
    let g = runtime_while(src, &["big", "k", "small"]);
    verify::group(&g).unwrap();
    let u0 = &g.units[0];
    let mut carried: Vec<&str> = u0.live_out.iter().map(|n| u0.name_of(*n)).collect();
    carried.sort();
    assert_eq!(carried, ["big", "k", "small"], "what an arm assigns is carried by the loop");
    // every arm is covered: no `no_match`
    assert!(!print::group(&g).contains("no_match"));
    let g = passes::optimize(&g, true).unwrap();
    num::specialize(&g, 0, &int_facts(3), true).unwrap();
    // without a last arm for everything, the unit ends with the error
    let open = runtime_while("let k = 0\nwhile k < 9 {\n    k = k + match k { 0 => 1, 1 => 2 }\n}\n", &["k"]);
    verify::group(&open).unwrap();
    let text = print::group(&open);
    assert!(text.contains("no_match() state ["), "{}", text);
}

/// `a ?? b` with `a` never nil is `a`: the other side is not in the unit.
#[test]
fn coalesce_of_a_number_is_the_number() {
    let src = "let k = 0\nwhile k < 9 {\n    k = k + (k ?? \"none\") + 1\n}\n";
    let g = runtime_while(src, &["k"]);
    assert!(print::group(&g).contains("is_nil"));
    let g = passes::optimize(&g, true).unwrap();
    let u = num::specialize(&g, 0, &int_facts(1), true).unwrap();
    let text = print::group(&Group { units: vec![u] });
    assert!(!text.contains("s.const") && !text.contains("b.const"), "{}", text);
}

/// A name the unit calls is a fact of the requester: with it, `math.floor(x)`
/// is two ops; without it, the unit is not taken.
#[test]
fn a_native_is_known_by_a_fact() {
    use fogu_fir::num::Known;
    let src = "let k = 0\nlet s = 0.0\nwhile k < 9 {\n    s = s + math.sqrt(k) + math.sin(s)\n    k = k + math.floor(s) + int(s) + math.abs(k)\n}\n";
    let g = passes::optimize(&runtime_while(src, &["k", "s"]), true).unwrap();
    let mut facts = Facts { params: vec![Ty::Int, Ty::Float], self_stable: false, ranges: vec![None; 2], elems: vec![None; 2], packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
    let e = num::specialize(&g, 0, &facts, true).unwrap_err().construct;
    assert!(e.contains("whose type is not known") || e.contains("not a function FIR knows"), "{}", e);
    for (name, k) in [("math.sqrt", Known::Math("sqrt")), ("math.sin", Known::Math("sin")), ("math.floor", Known::Math("floor")), ("math.abs", Known::Math("abs")), ("int", Known::ToInt)] {
        facts.natives.push((name.to_string(), k));
    }
    let u = num::specialize(&g, 0, &facts, true).unwrap();
    let text = print::group(&Group { units: vec![u.clone()] });
    for want in ["f.sqrt", "f.call1 @sin", "f.floor", "f.to_i", "i.abs"] {
        assert!(text.contains(want), "no {} in:\n{}", want, text);
    }
    // what may fail stops with the loop's variables; what cannot has no state
    assert!(u.stops(op_at(&u, Kind::Num(Num::FToI))) && u.stops(op_at(&u, Kind::Num(Num::IAbs))));
    assert!(!u.stops(op_at(&u, Kind::Num(Num::FSqrt))) && !u.stops(op_at(&u, Kind::Num(Num::FCall1))));
}

/// An annotation is an op of the unit; what it asks of a number is decided as
/// the runtime's JIT decides it: nothing, a float, a range to check.
#[test]
fn an_annotation_is_an_op() {
    let src = "let k = 0\nlet s = 0.0\nwhile k < 9 {\n    let a: int = k\n    let f: float = k\n    let b: int8 = k * 3\n    s = s + f\n    k = k + a + b\n}\n";
    let g = runtime_while(src, &["k", "s"]);
    verify::group(&g).unwrap();
    let text = print::group(&g);
    assert!(text.contains("annot @a: int,") && text.contains("annot @b: int8,"), "{}", text);
    assert_eq!(g.units[0].side.len(), 3);
    let g = passes::optimize(&g, true).unwrap();
    let facts = Facts { params: vec![Ty::Int, Ty::Float], self_stable: false, ranges: vec![None; 2], elems: vec![None; 2], packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
    let u = num::specialize(&g, 0, &facts, true).unwrap();
    let text = print::group(&Group { units: vec![u.clone()] });
    // `int` of an int: nothing; `float` of an int: a conversion; `int8`: a range, which may stop
    assert!(!text.contains("annot"), "{}", text);
    assert!(text.contains("i.to_f") && text.contains("i.range @b: int8,"), "{}", text);
    assert!(u.stops(op_at(&u, Kind::Num(Num::IRange))));
}

/// Sized conversions and typed natives are natives known by a fact, too.
#[test]
fn sized_conversions_and_typed_natives() {
    use fogu_fir::num::Known;
    let src = "let k = 0\nlet s = 0.0\nwhile k < 9 {\n    k = k + uint8(k) + int8(s) + int64(k) + uint64(k)\n    s = s + float32(s) + clock()\n}\n";
    let g = passes::optimize(&runtime_while(src, &["k", "s"]), true).unwrap();
    let mut natives: Vec<(String, Known)> = ["uint8", "int8", "int64", "uint64", "float32"].iter().map(|n| (n.to_string(), Known::Sized(n))).collect();
    natives.push(("clock".to_string(), Known::Typed { key: "clock".to_string(), entry: 0x1000, params: Vec::new(), ret: Ty::Float, fallible: false }));
    let facts = Facts { params: vec![Ty::Int, Ty::Float], self_stable: false, ranges: vec![None; 2], elems: vec![None; 2], packed: Vec::new(), frozen: Vec::new(), natives };
    let u = num::specialize(&g, 0, &facts, true).unwrap();
    let text = print::group(&Group { units: vec![u.clone()] });
    for want in ["i.conv @uint8,", "f.to_i.sat", "i.conv @int8,", "i.conv @uint64,", "f.f32", "call.typed @clock()"] {
        assert!(text.contains(want), "no {} in:\n{}", want, text);
    }
    // `int64` of an int is the int: no op
    assert!(!text.contains("@int64"), "{}", text);
    assert!(matches!(u.side_of(u.names.iter().position(|n| &**n == "clock").unwrap() as u32), Some(Side::Typed { entry: 0x1000, .. })));
}

// ---------- calls between functions (§16.11) ----------

/// A call of another function is a fact (which function) and a question to the
/// requester (its code for these argument types, the type of its result).
#[test]
fn a_call_asks_the_requester_for_the_callee() {
    use fogu_fir::num::Known;
    let src = "let k = 0\nwhile k < 9 {\n    k = k + f(k, 2) + g(1.5)\n}\n";
    let g = passes::optimize(&runtime_while(src, &["k"]), true).unwrap();
    let facts = Facts { params: vec![Ty::Int], self_stable: false, ranges: vec![None], elems: vec![None], packed: Vec::new(), frozen: Vec::new(), natives: vec![("f".to_string(), Known::Fn(0)), ("g".to_string(), Known::Fn(1))] };
    // the requester cannot compile them: the unit is not taken
    let e = num::specialize(&g, 0, &facts, true).unwrap_err().construct;
    assert!(e.contains("whose type is not known") || e.contains("cannot call"), "{}", e);
    // it can: each call names the code compiled for its argument types
    let mut asked: Vec<(u32, Vec<Ty>)> = Vec::new();
    let u = num::specialize_with(&g, 0, &facts, true, &mut |f, tys| {
        if !asked.contains(&(f, tys.to_vec())) {
            asked.push((f, tys.to_vec()));
        }
        Some((40 + f, L::Int))
    })
    .unwrap();
    assert_eq!(asked, [(0, vec![Ty::Int, Ty::Int]), (1, vec![Ty::Float])]);
    let n = Group { units: vec![u.clone()] };
    let text = print::group(&n);
    assert!(text.contains("call.fn @f(int, int)(") && text.contains("call.fn @g(float)("), "{}", text);
    let call = op_at(&u, Kind::Num(Num::CallFn));
    assert!(matches!(u.side_of(u.wide(&u.ops[call as usize])[0]), Some(Side::Fn { spec: 40, .. })));
    // a call may fail: in a loop it stops with the loop's variables
    assert!(u.stops(call));
    assert_eq!(broken(&n, |_| {}), "accepted");
    // called with other types than its code was compiled for
    assert_eq!(
        broken(&n, |d| {
            for (_, s) in &mut d.side {
                if let Side::Fn { params, .. } = s {
                    params[0] = Ty::Bool;
                }
            }
        }),
        "call.signature"
    );
}

/// The result of a function of a cycle is typed before anything is converted:
/// what the other function gives is not known yet, and the paths that do not
/// go through it say enough.
#[test]
fn a_cycle_is_typed_by_inference_alone() {
    use fogu_fir::num::Known;
    let program = fogu_fir::parse("fn even_p(n) {\n    if n == 0 { return true }\n    return odd_p(n - 1)\n}\n").unwrap();
    let ctx = ModuleContext::of("cycle.fg", &program);
    let g = passes::optimize(&lower::lower_function(&program, "even_p", &ctx).unwrap(), true).unwrap();
    let facts = Facts { params: vec![Ty::Int], self_stable: true, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: vec![("odd_p".to_string(), Known::Fn(0))] };
    // nothing known of `odd_p`: the result is what `return true` says
    assert_eq!(num::results_of(&g, 0, &facts, &mut |_, _| Some((0, L::Bot))), Some(vec![L::Bool]));
    // `odd_p` gives a bool too: the same; an int: no type that holds both
    assert_eq!(num::results_of(&g, 0, &facts, &mut |_, _| Some((0, L::Bool))), Some(vec![L::Bool]));
    assert_eq!(num::results_of(&g, 0, &facts, &mut |_, _| Some((0, L::Int))), Some(vec![L::Top]));
    // converted once the cycle is typed, it calls the other by its declared name
    let u = num::specialize_with(&g, 0, &facts, true, &mut |_, tys| Some((9, if tys == [Ty::Int] { L::Bool } else { L::Top }))).unwrap();
    assert_eq!(u.results, [Ty::Bool]);
    assert!(print::group(&Group { units: vec![u] }).contains("call.fn @odd_p(int)("));
}

/// An int compared with a float is compared as a float (the interpreter's rule).
#[test]
fn an_int_and_a_float_compare_as_floats() {
    let src = "let k = 0\nlet x = 0.5\nwhile k < 9 {\n    if x < k { x = x + 1.5 }\n    if k == x { x = x + 1 }\n    k = k + 1\n}\n";
    let g = passes::optimize(&runtime_while(src, &["k", "x"]), true).unwrap();
    let facts = Facts { params: vec![Ty::Int, Ty::Float], self_stable: false, ranges: vec![None; 2], elems: vec![None; 2], packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
    let text = print::group(&Group { units: vec![num::specialize(&g, 0, &facts, true).unwrap()] });
    assert!(text.contains("f.cmp.lt") && text.contains("f.cmp.eq") && text.contains("i.to_f"), "{}", text);
}

// ---------- code compiled ahead of time (docs/architecture/native-build.md) ----------

/// A function compiled to be stored is bytes and relocations by name; read
/// back in another generator it is the same function.
#[test]
fn stored_code_runs_where_it_is_loaded() {
    use fogu_core::runtime::value::Value;
    use fogu_fir::aot::Set;
    use fogu_fir::codegen::Native;
    let (p, c) = lower_file("bench/fib.fg");
    let g = passes::optimize(&lower::lower_function(&p, "fib", &c).unwrap(), true).unwrap();
    let facts = Facts { params: vec![Ty::Int], self_stable: true, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
    let unit = num::specialize(&g, 0, &facts, true).unwrap();
    // made to be stored (the harness's context: the line of an error at 8)
    let mut maker = Native::for_aot(8).unwrap();
    let spec = maker.add_callee(&unit).unwrap();
    let (blobs, places) = maker.export();
    let at = places[spec as usize].unwrap();
    assert!(!blobs[at as usize].code.is_empty());
    // (it calls itself: a relocation to its own blob, or none when its body was put in place)
    let set = Set { blobs, entries: Vec::new() };
    let bytes = set.to_bytes();
    assert_eq!(Set::from_bytes(&bytes), Some(set.clone()));
    assert_eq!(Set::from_bytes(&bytes[..bytes.len() - 3]), None, "a damaged set is no set");
    // loaded into a generator that never compiled it
    let mut loader = Native::new().unwrap();
    let mut loaded = Vec::new();
    let here = loader.load(&Set::from_bytes(&bytes).unwrap(), at, &mut loaded).unwrap();
    let code = loader.code(here).unwrap();
    assert!(matches!(code.call(&[Value::Int(20)]).unwrap()[..], [Value::Int(6765)]));
    // and the code the maker itself runs is that stored code
    let own = maker.code(spec).unwrap();
    assert!(matches!(own.call(&[Value::Int(15)]).unwrap()[..], [Value::Int(610)]));
}

/// Stored code reads the stack limit through the context: a recursion too deep
/// is the interpreter's error, not a crash.
#[test]
fn stored_code_checks_the_stack() {
    use fogu_core::runtime::value::Value;
    use fogu_fir::aot::Set;
    use fogu_fir::codegen::Native;
    // (the limit leaves compiled code 4 MiB: more than a test thread has)
    let run = std::thread::Builder::new().stack_size(64 << 20).spawn(|| {
        let program = fogu_fir::parse("fn down(n) {\n    if n == 0 { return 0 }\n    return down(n - 1) + 1\n}\n").unwrap();
        let ctx = ModuleContext::of("down.fg", &program);
        let g = passes::optimize(&lower::lower_function(&program, "down", &ctx).unwrap(), true).unwrap();
        let facts = Facts { params: vec![Ty::Int], self_stable: true, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
        let unit = num::specialize(&g, 0, &facts, true).unwrap();
        let mut maker = Native::for_aot(8).unwrap();
        let spec = maker.add_callee(&unit).unwrap();
        let (blobs, places) = maker.export();
        let set = Set { blobs, entries: Vec::new() };
        let mut loader = Native::new().unwrap();
        let here = loader.load(&set, places[spec as usize].unwrap(), &mut Vec::new()).unwrap();
        let code = loader.code(here).unwrap();
        assert!(matches!(code.call(&[Value::Int(1000)]).unwrap()[..], [Value::Int(1000)]));
        code.call(&[Value::Int(100000000)]).unwrap_err().0
    });
    let msg = run.unwrap().join().unwrap();
    assert!(msg.contains("stack overflow"), "{}", msg);
}

/// Stored code is used only for the same pipeline input: another unit, other
/// facts, another checking mode or another callee is another fingerprint.
#[test]
fn stored_code_is_keyed_by_what_the_pipeline_is_given() {
    use fogu_fir::aot::{self, Blob, BlobReloc, BlobTarget, Entry, Set};
    let unit = |src: &str| {
        let program = fogu_fir::parse(src).unwrap();
        let ctx = ModuleContext::of("f.fg", &program);
        passes::optimize(&lower::lower_function(&program, "f", &ctx).unwrap(), true).unwrap()
    };
    let facts = |t: Ty| Facts { params: vec![t], self_stable: true, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
    let a = unit("fn f(x) {\n    return x + 1\n}\n");
    let b = unit("fn f(x) {\n    return x + 2\n}\n");
    let fp = aot::fingerprint(&a, &facts(Ty::Int), true);
    assert_eq!(fp, aot::fingerprint(&unit("fn f(x) {\n    return x + 1\n}\n"), &facts(Ty::Int), true));
    assert_ne!(fp, aot::fingerprint(&b, &facts(Ty::Int), true), "another body");
    assert_ne!(fp, aot::fingerprint(&a, &facts(Ty::Float), true), "other argument types");
    assert_ne!(fp, aot::fingerprint(&a, &facts(Ty::Int), false), "another checking mode");
    // a callee is part of it: its number, its types, its own fingerprint
    let full = aot::full_fingerprint(fp, &[(0, vec![Ty::Int], 7)]);
    assert_ne!(full, aot::full_fingerprint(fp, &[]));
    assert_ne!(full, aot::full_fingerprint(fp, &[(0, vec![Ty::Int], 8)]));
    assert_ne!(full, aot::full_fingerprint(fp, &[(0, vec![Ty::Float], 7)]));

    // sets joined (one per file): the blob numbers of the second move
    let blob = |target| Blob { params: vec![Ty::Int], ret: Ty::Int, align: 16, code: vec![0xc3], relocs: vec![BlobReloc { offset: 0, kind: 1, addend: 0, target }] };
    let entry = |blob, name: &str| Entry { own: 1, calls: Vec::new(), full: 1, blob, name: name.to_string() };
    let mut one = Set { blobs: vec![blob(BlobTarget::Import("h".into()))], entries: vec![entry(0, "a")] };
    one.append(Set { blobs: vec![blob(BlobTarget::Blob(1)), blob(BlobTarget::Own(4))], entries: vec![entry(1, "b")] });
    assert_eq!(one.entries[1].blob, 2);
    assert_eq!(one.blobs[1].relocs[0].target, BlobTarget::Blob(2));
    assert_eq!(one.blobs[2].relocs[0].target, BlobTarget::Own(4));
    assert_eq!(Set::from_bytes(&one.to_bytes()), Some(one));
    // hex, as the bundle carries it
    assert_eq!(aot::from_hex(&aot::to_hex(&[0, 9, 0xab, 0xff])), Some(vec![0, 9, 0xab, 0xff]));
    assert_eq!(aot::from_hex("abc"), None);
}

// ---------- pass.effects across merged blocks (docs/architecture/fir-verify-effects.md) ----------

/// A `for` over a range with a constant-true `if` in its body: fold turns the `cond_br` into a `br`
/// and the body absorbs the taken branch, the join and the latch, one after the other.
fn const_if_loop() -> Group {
    let src = "fn f(n) {\n    let out = 0\n    for round in 0..n {\n        out += round\n        if true {\n            let more = round * 2\n            out += more\n        }\n    }\n    return out\n}\n";
    let program = fogu_fir::parse(src).unwrap();
    let ctx = ModuleContext::of("constif.fg", &program);
    lower::lower_function(&program, "f", &ctx).unwrap()
}

fn block_in(u: &Unit, op: OpId) -> u32 {
    u.blocks.iter().position(|b| b.first <= op && op < b.end).unwrap() as u32
}

#[test]
fn effects_keep_their_order_across_merged_blocks() {
    let g = const_if_loop();
    let (before, _) = passes::dce(&g.units[0]);
    let (after, maps) = passes::fold_cleanup(&before);
    // the shape: several blocks absorbed by the same one, and not in the order of their numbers
    // (the latch was created before the blocks of the `if`, and is absorbed after them)
    let root = maps.merged[0].1;
    let into_root: Vec<u32> = maps.merged.iter().filter(|(_, p)| *p == root).map(|(b, _)| *b).collect();
    assert!(into_root.len() >= 3, "merge records: {:?}", maps.merged);
    assert!(into_root.windows(2).any(|w| w[1] < w[0]), "merge records: {:?}", maps.merged);
    // 1. the real step did not move anything: it is accepted
    let real = rule_of(passes::check_step(&before, &after, &maps, Step::FoldCleanup));

    // 2. a wrong step: in the merged block, an op of a block absorbed later goes before an op of a
    // block absorbed earlier whose effects conflict with its own
    let mut origin = vec![NONE; after.ops.len()];
    for (old, new) in maps.ops.iter().enumerate() {
        if *new != NONE {
            origin[*new as usize] = old as u32;
        }
    }
    let rank = |b: u32| into_root.iter().position(|x| *x == b);
    let mut d = Draft::from_unit(&after);
    let bi = maps.blocks[root as usize] as usize;
    let ops = &d.blocks[bi].ops;
    // the op that goes first, with the constants it reads (they have no effects)
    let mut pair = None;
    'find: for i in 0..ops.len() {
        for j in i + 1..ops.len() {
            let (oi, oj) = (origin[ops[i].origin as usize], origin[ops[j].origin as usize]);
            let (Some(ri), Some(rj)) = (rank(block_in(&before, oi)), rank(block_in(&before, oj))) else { continue };
            if ri >= rj || ops[j].kind.is_terminator() {
                continue;
            }
            if !fogu_fir::effects::conflicts(&fogu_fir::effects::of(&before, &before.ops[oi as usize]), &fogu_fir::effects::of(&before, &before.ops[oj as usize])) {
                continue;
            }
            let mut with: Vec<usize> = Vec::new();
            let mut ok = true;
            ops[j].clone().for_each_use(|v| {
                if let Some(k) = (i..j).find(|k| ops[*k].res.contains(v)) {
                    ok &= fogu_fir::effects::of(&before, &before.ops[origin[ops[k].origin as usize] as usize]).is_empty();
                    with.push(k);
                }
            });
            if ok {
                with.sort();
                with.dedup();
                with.push(j);
                pair = Some((i, with));
                break 'find;
            }
        }
    }
    let (i, group) = pair.expect("two conflicting ops of different merged blocks");
    let moved: Vec<DOp> = group.iter().rev().map(|k| d.blocks[bi].ops.remove(*k)).collect();
    for o in moved {
        d.blocks[bi].ops.insert(i, o);
    }
    let (swapped, m2) = d.finish();
    let through = |first: &Vec<u32>, then: &Vec<u32>| -> Vec<u32> { first.iter().map(|x| if *x == NONE { NONE } else { then[*x as usize] }).collect() };
    let both = Maps { values: through(&maps.values, &m2.values), blocks: through(&maps.blocks, &m2.blocks), ops: through(&maps.ops, &m2.ops), merged: maps.merged.clone() };
    let wrong = rule_of(passes::check_step(&before, &swapped, &both, Step::FoldCleanup));
    assert_eq!((real, wrong), ("accepted", "pass.effects"), "merge records: {:?}", maps.merged);
}
