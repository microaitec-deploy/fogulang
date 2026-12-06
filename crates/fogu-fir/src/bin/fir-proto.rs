//! The harness of the FIR prototype (docs/architecture/fir-prototype.md §2.9).
//!
//!   fir-proto print   <file.fg> [--fn name | --loop n] [--osr] [--opt] [--num --types int,float]
//!   fir-proto verify  <file.fg>
//!   fir-proto eval    <file.fg> [--osr] [--num | --native] [--no-opt]     --native: fir.num as machine code
//!   fir-proto interp  <file.fg>            the interpreter itself, without the JIT
//!   fir-proto measure <file.fg> (--fn name | --loop n) [--types int,float] [--runs 200]

use fogu_fir::eval::{Machine, Stop};
use fogu_fir::ir::{Group, Ty};
use fogu_fir::lower::{self, ModuleContext};
use fogu_fir::num::{self, Facts};
use fogu_fir::{passes, print, verify};
use std::io::Write;
use std::process::exit;
use std::time::Instant;

struct Args {
    cmd: String,
    file: String,
    func: Option<String>,
    looop: Option<usize>,
    osr: bool,
    opt: bool,
    no_opt: bool,
    num: bool,
    native: bool,
    types: Vec<Ty>,
    runs: usize,
}

fn usage() -> ! {
    eprintln!("usage: fir-proto print|verify|eval|interp|measure <file.fg> [--fn name] [--loop n] [--osr] [--opt] [--no-opt] [--num] [--types int,float,bool] [--runs n]");
    exit(64)
}

fn args() -> Args {
    let mut it = std::env::args().skip(1);
    let cmd = it.next().unwrap_or_else(|| usage());
    let mut a = Args { cmd, file: String::new(), func: None, looop: None, osr: false, opt: false, no_opt: false, num: false, native: false, types: Vec::new(), runs: 200 };
    while let Some(x) = it.next() {
        match x.as_str() {
            "--fn" => a.func = it.next(),
            "--loop" => a.looop = it.next().and_then(|n| n.parse().ok()),
            "--osr" => a.osr = true,
            "--opt" => a.opt = true,
            "--no-opt" => a.no_opt = true,
            "--num" => a.num = true,
            "--native" => {
                a.num = true;
                a.native = true;
            }
            "--runs" => a.runs = it.next().and_then(|n| n.parse().ok()).unwrap_or(200),
            "--types" => {
                a.types = it
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter(|t| !t.is_empty())
                    .map(|t| match t {
                        "int" => Ty::Int,
                        "float" => Ty::Float,
                        "bool" => Ty::Bool,
                        _ => usage(),
                    })
                    .collect()
            }
            f if a.file.is_empty() && !f.starts_with("--") => a.file = f.to_string(),
            _ => usage(),
        }
    }
    if a.file.is_empty() {
        usage();
    }
    a
}

fn die<T>(code: i32, msg: impl std::fmt::Display) -> T {
    eprintln!("fir-proto: {}", msg);
    exit(code)
}

fn main() {
    let a = args();
    if a.cmd == "interp" {
        // the reference: the tree-walking interpreter, no JIT
        unsafe { std::env::set_var("FOGU_JIT", "0") };
        // on a large stack of its own, as the `fogu` command runs it
        const MAIN_STACK: usize = 1 << 30;
        let file = a.file.clone();
        let run = move || {
            fogu_core::runtime::sched::init_main_stack(MAIN_STACK);
            fogu_core::runtime::run_file(std::path::Path::new(&file))
        };
        let r = match fogu_core::runtime::sched::run_on_stack(MAIN_STACK, run) {
            Ok(r) => r,
            Err(run) => run(),
        };
        let _ = std::io::stdout().flush();
        if let Err(e) = r {
            eprintln!("{}", e);
            exit(1);
        }
        return;
    }
    let source = std::fs::read_to_string(&a.file).unwrap_or_else(|e| die(66, format!("{}: {}", a.file, e)));
    let program = fogu_fir::parse(&source).unwrap_or_else(|e| die(65, format!("{}: {}", a.file, e)));
    // FIR receives a program the resolver accepted (fir-prototype.md §2.2)
    let builtins = fogu_core::runtime::Interpreter::new().builtin_names();
    if let Err(e) = fogu_core::runtime::resolver::check(&program, &builtins) {
        die::<()>(5, format!("the resolver rejects this program: {}", e));
    }
    let ctx = ModuleContext::of(&a.file, &program);
    let unit_group = |a: &Args| -> Option<Group> {
        if let Some(f) = &a.func {
            Some(lower::lower_function(&program, f, &ctx).unwrap_or_else(|e| die(2, e)))
        } else {
            a.looop.map(|n| lower::lower_loop(&program, n, &ctx).unwrap_or_else(|e| die(2, e)))
        }
    };
    match a.cmd.as_str() {
        "print" => {
            let mut g = match unit_group(&a) {
                Some(g) => g,
                None => lower::lower_module(&program, &ctx, a.osr).unwrap_or_else(|e| die(2, e)).group,
            };
            verify::group(&g).unwrap_or_else(|e| die(4, e));
            if a.opt {
                g = passes::optimize(&g, true).unwrap_or_else(|e| die(4, e));
            }
            if a.num {
                let facts = Facts { params: a.types.clone(), self_stable: true, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
                let u = num::specialize(&g, 0, &facts, true).unwrap_or_else(|e| die(2, e));
                g = Group { units: vec![u] };
                verify::group(&g).unwrap_or_else(|e| die(4, e));
            }
            print!("{}", print::group(&g));
        }
        "verify" => {
            let mut n = 0;
            for osr in [false, true] {
                let p = lower::lower_module(&program, &ctx, osr).unwrap_or_else(|e| die(2, e));
                verify::group(&p.group).unwrap_or_else(|e| die(4, e));
                let g = passes::optimize(&p.group, true).unwrap_or_else(|e| die(4, e));
                n += g.units.len();
            }
            println!("ok: {} units verified, at every boundary", n);
        }
        "eval" => {
            let p = lower::lower_module(&program, &ctx, a.osr).unwrap_or_else(|e| die(2, e));
            verify::group(&p.group).unwrap_or_else(|e| die(4, e));
            let g = if a.no_opt { p.group } else { passes::optimize(&p.group, true).unwrap_or_else(|e| die(4, e)) };
            let mut m = Machine::new(&g, a.num);
            if a.native {
                m.use_native().unwrap_or_else(|e| die(3, e));
            }
            let r = m.run_top(&p.top);
            let _ = std::io::stdout().flush();
            if std::env::var("FIR_STATS").is_ok() {
                eprintln!("fir-proto: {} unit runs as fir.num", m.specialized);
            }
            match r {
                Ok(()) => {}
                Err(Stop::Runtime { msg, line }) => {
                    if line > 0 {
                        eprintln!("{}:{}: runtime error: {}", a.file, line, msg);
                    } else {
                        eprintln!("{}: runtime error: {}", a.file, msg);
                    }
                    exit(1);
                }
                Err(Stop::Harness(h)) => die(3, h),
            }
        }
        "measure" => measure(&a, &program, &ctx),
        _ => usage(),
    }
}

fn stats(mut xs: Vec<f64>) -> (f64, f64) {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (xs[0], xs[xs.len() / 2])
}

fn measure(a: &Args, program: &[fogu_core::runtime::ast::Stmt], ctx: &ModuleContext) {
    let build = || -> Group {
        if let Some(f) = &a.func {
            lower::lower_function(program, f, ctx).unwrap_or_else(|e| die(2, e))
        } else if let Some(n) = a.looop {
            lower::lower_loop(program, n, ctx).unwrap_or_else(|e| die(2, e))
        } else {
            usage()
        }
    };
    let facts = Facts { params: a.types.clone(), self_stable: true, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
    let (mut t_lower, mut t_pass, mut t_num) = (Vec::new(), Vec::new(), Vec::new());
    let mut last = None;
    for i in 0..a.runs + 20 {
        let t0 = Instant::now();
        let g = build();
        let t1 = Instant::now();
        let o = passes::optimize(&g, false).unwrap_or_else(|e| die(4, e));
        let t2 = Instant::now();
        let n = num::specialize(&o, 0, &facts, false);
        let t3 = Instant::now();
        if i >= 20 {
            t_lower.push((t1 - t0).as_secs_f64() * 1e6);
            t_pass.push((t2 - t1).as_secs_f64() * 1e6);
            t_num.push((t3 - t2).as_secs_f64() * 1e6);
        }
        last = Some((g, o, n));
    }
    let (g, o, n) = last.unwrap();
    let report = |label: &str, u: &fogu_fir::ir::Unit| {
        let (ops, values, total) = u.bytes();
        println!(
            "{:<10} ops {:>4}  values {:>4}  blocks {:>3}  bytes/op {:>5.1}  bytes/value {:>5.1}  bytes/unit {:>6}  (per op, all included: {:.1})",
            label,
            u.ops.len(),
            u.values.len(),
            u.blocks.len(),
            ops as f64 / u.ops.len().max(1) as f64,
            values as f64 / u.values.len().max(1) as f64,
            total,
            total as f64 / u.ops.len().max(1) as f64
        );
    };
    println!("unit @{} of {}  ({} runs after 20 warm-ups; microseconds: minimum / median)", g.units[0].name, a.file, a.runs);
    report("fir.core", &g.units[0]);
    report("optimized", &o.units[0]);
    match &n {
        Ok(u) => report("fir.num", u),
        Err(e) => println!("fir.num    {}", e),
    }
    let (l, p, c) = (stats(t_lower), stats(t_pass), stats(t_num));
    println!("AST -> fir.core     {:>8.2} / {:>8.2}", l.0, l.1);
    println!("passes              {:>8.2} / {:>8.2}", p.0, p.1);
    println!("fir.core -> fir.num {:>8.2} / {:>8.2}", c.0, c.1);
    println!("total               {:>8.2} / {:>8.2}", l.0 + p.0 + c.0, l.1 + p.1 + c.1);
}
