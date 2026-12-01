//! Fogu toolkit — CLI (Bun-style), REPL and package manager.

pub mod build;
pub mod check;
pub mod cli;
pub mod commands;
pub mod diag;
pub mod doc;
pub mod fmt;
pub mod frameworks;
#[cfg(not(target_family = "wasm"))]
pub mod repl;
pub mod service;
pub mod testing;
pub mod ui;
pub mod wasm_embed;

use std::env;
use std::path::Path;
use std::process;

use crate::runtime::jit::{self, JitConfig};
use crate::runtime::{sched, MAIN_STACK};

/// Stack of the WebAssembly build (`-z stack-size` in .cargo/config.toml).
#[cfg(target_family = "wasm")]
const WASM_STACK: usize = 64 * 1024 * 1024;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn help() -> String {
    format!(
        "{title} {ver} — scripting language with a JIT compiler (Cranelift)

{usage}
  fogu <file.fg> [args...]         run a file (shortcut for 'run')
  fogu <script> [args...]          run a script from fogu.json
  fogu . [args...]                 run the project in this folder (its start script, or its entry; also 'fogu <folder>')

{cmds}
  run <file|script>       run a file or a script from fogu.json
  repl                    open the interactive REPL (history, multi-line)
  init [-y]               create fogu.json, main.fg and .gitignore here
  add <package...>        add dependencies and install them
  remove <package...>     remove dependencies              (alias: rm)
  install                 install what fogu.json declares   (alias: i)
  update [package...]     update to the latest commits      (alias: up)
  list                    list the installed dependencies   (alias: ls)
  audit                   check the packages of fogu.lock (installed, unchanged) and their licenses
  doc [files]             Markdown documentation of what the files export
  pm <path|ls|cache|hash> utilities for the global package store
  check [paths] [--json]  static checks without running (--strict, --watch; see check --help)
  build --compile [file]  build a standalone executable in dist/ (--target linux-arm64,windows-x64,…|all; --targets)
  test [paths] [-t text] [--timeout 30s]  run the tests of *.test.fg files
  fmt [paths] [--check]   format .fg files (- for stdin)
  disasm <file.fg>        print the bytecode of the file's functions and methods
  play <playbook.yml>     run a playbook (-i inventory, --check, -l, -t, -e)
  desktop <create|dev|build|update>  desktop apps (Tauri + Vite); see fogu desktop help
  mcu <boards|build|flash|run|monitor|…>  microcontroller firmware; see fogu mcu help
  help | version

{opts}
  -e, --eval <code>       run code passed on the command line
  -p, --print <expr>      evaluate the expression and print the result
  -w, --watch             restart the program when a file changes
      --no-jit            disable the JIT compiler
      --jit-stats         show JIT statistics at the end
      --jit-debug         log to stderr what the JIT compiles/rejects
      --jit-dump          like --jit-debug, and print the IR (CLIF)
      --engine <tree|vm>  how function bodies run: the tree-walking interpreter (default)
                          or the bytecode VM (docs/bytecode.md)
      --strict            an error in an 'fg' task terminates the process
      --cores <n|cpus>    threads the runtime uses (4), or the CPUs to run on (0,2-3)
  -v, --version           show the version
  -h, --help              show this help

{pk}
  fogu add github:user/repo                  (or user/repo)
  fogu add user/repo@^1.2.0                  semver version (tags v1.2.3)
  fogu add gitlab:group/repo#main            branch, tag or commit
  fogu add https://server/repo.git           any git URL
  fogu add alias@github:user/repo            use 'alias' as the import name
  fogu add ./folder  |  https://x/pkg.tar.gz  local folder or archive
  Stored in {home}/fogu_modules (global, shared between projects);
  fogu.lock pins commit + checksum. Usage: import x from \"name\"

Environment: FOGU_HOME (default ~/.fogu), NO_COLOR, FOGU_JIT=0, FOGU_JIT_CALLS, FOGU_JIT_LOOPS, FOGU_ENGINE=vm, FOGU_CORES",
        title = ui::bold("Fogu"),
        ver = VERSION,
        usage = ui::bold("Usage:"),
        cmds = ui::bold("Commands:"),
        opts = ui::bold("Options:"),
        pk = ui::bold("Packages (git):"),
        home = crate::pkg::home().display(),
    )
}

#[derive(Default)]
pub struct RunFlags {
    pub watch: bool,
    pub eval: Option<String>,
    pub print: Option<String>,
    pub help: bool,
    pub version: bool,
}

/// The built-in commands (not scripts of fogu.json, not files).
fn is_command(cmd: &str) -> bool {
    matches!(
        cmd,
        "repl" | "init" | "add" | "a" | "remove" | "rm" | "uninstall" | "install" | "i" | "update" | "up" | "upgrade"
            | "list" | "ls" | "pm" | "audit" | "doc" | "check" | "build" | "test" | "fmt" | "disasm" | "play" | "desktop" | "mcu"
    )
}

/// Consumes Fogu's options at the start of `args`. Stops at the first
/// argument that is not an option (file/command).
fn take_flags(args: &mut Vec<String>, cfg: &mut JitConfig, f: &mut RunFlags) -> Result<(), String> {
    while let Some(a) = args.first().cloned() {
        if !a.starts_with('-') || a == "-" {
            break;
        }
        args.remove(0);
        match a.as_str() {
            "--no-jit" => cfg.enabled = false,
            "--jit-stats" => jit::request_stats(),
            "--jit-debug" => cfg.debug = cfg.debug.max(1),
            "--jit-dump" => cfg.debug = 2,
            "--strict" => sched::set_strict(true),
            // --engine vm · --engine=vm: function bodies on the bytecode VM
            "--engine" => {
                if args.is_empty() {
                    return Err("--engine expects tree or vm".into());
                }
                crate::runtime::vm::set_engine(&args.remove(0))?;
            }
            s if s.starts_with("--engine=") => crate::runtime::vm::set_engine(&s["--engine=".len()..])?,
            // --cores 4 (threads) · --cores 0,2-3 (pinned to those CPUs)
            "--cores" => {
                if args.is_empty() {
                    return Err("--cores expects a number or a list of CPUs (0,2-3)".into());
                }
                crate::native::rt::configure_cores(&args.remove(0))?;
            }
            "-w" | "--watch" => f.watch = true,
            "-h" | "--help" => f.help = true,
            "-v" | "-V" | "--version" => f.version = true,
            "-e" | "--eval" => {
                if args.is_empty() {
                    return Err(format!("{} expects an argument", a));
                }
                f.eval = Some(args.remove(0));
            }
            "-p" | "--print" => {
                if args.is_empty() {
                    return Err(format!("{} expects an argument", a));
                }
                f.print = Some(args.remove(0));
            }
            s => return Err(format!("unknown option: {}\n  see 'fogu --help'", s)),
        }
    }
    Ok(())
}

/// Loads `./.env` into the process environment (seen by `Fogu.env` and
/// `process.env`), like Bun. Variables already set win; `FOGU_DOTENV=0`
/// turns it off. Runs before any thread is started.
fn load_dotenv() {
    if env::var("FOGU_DOTENV").is_ok_and(|v| v == "0") {
        return;
    }
    let items = match dotenvy::from_path_iter(".env") {
        Ok(items) => items,
        Err(e) if e.not_found() => return,
        Err(e) => return ui::warn(&format!(".env: {}", e)),
    };
    // a bad line is reported and skipped; the others still load
    for item in items {
        match item {
            // SAFETY: called at startup, before any thread exists.
            Ok((k, v)) if env::var_os(&k).is_none() => unsafe { env::set_var(k, v) },
            Ok(_) => {}
            Err(e) => ui::warn(&format!(".env: {}", e)),
        }
    }
}

pub fn run() {
    #[cfg(all(target_os = "linux", feature = "startup-trace"))]
    if let Some(t0) = env::var("FOGU_T0").ok().and_then(|s| s.parse::<u64>().ok()) {
        let early = startup::EARLY_NS.load(std::sync::atomic::Ordering::Relaxed);
        eprintln!("[start] {:8.3} ms               first constructor", early.saturating_sub(t0) as f64 / 1e6);
    }
    crate::runtime::mark("main");
    crate::register();
    // FIR is what the JIT compiles from (docs/architecture/fir.md). `FOGU_FIR=0` leaves
    // the JIT its own compiler from the AST: a way back until that compiler is removed
    #[cfg(not(target_family = "wasm"))]
    if !std::env::var("FOGU_FIR").is_ok_and(|v| v == "0") {
        fogu_fir::runtime::install();
    }
    crate::runtime::sched::set_task_error_reporter(diag::report_task_error);
    // OpenSSH may run `fogu` as its SSH_ASKPASS program (fogu:ssh passwords)
    #[cfg(feature = "ops")]
    if let Some(code) = crate::native::ssh::askpass_reply() {
        process::exit(code);
    }
    load_dotenv();
    // FOGU_CORES=4 (threads) or FOGU_CORES=0,2-3 (pinned to those CPUs); --cores wins
    if let Ok(spec) = env::var("FOGU_CORES") {
        if !spec.trim().is_empty() {
            if let Err(e) = crate::native::rt::configure_cores(&spec) {
                eprintln!("FOGU_CORES: {}", e);
                process::exit(2);
            }
        }
    }
    // A standalone executable (`fogu build --compile`) runs its embedded
    // program and passes every argument to it.
    if let Some(embedded) = build::embedded() {
        let code = match embedded {
            // `fogu build --service`: install / start / stop… or run as a service
            Ok(build::Embedded { entry, service: Some(spec), .. }) => service::main(&spec, entry, env::args().skip(1).collect()),
            Ok(e) => run_embedded(e.entry, env::args().skip(1).collect(), true),
            Err(e) => {
                ui::error(&e);
                1
            }
        };
        crate::native::cleanup();
        process::exit(code);
    }

    let mut args: Vec<String> = env::args().skip(1).collect();
    let mut cfg = JitConfig::from_env();
    let mut flags = RunFlags::default();

    if let Err(e) = take_flags(&mut args, &mut cfg, &mut flags) {
        ui::error(&e);
        process::exit(2);
    }
    if flags.help {
        println!("{}", help());
        return;
    }
    if flags.version {
        println!("{}", VERSION);
        return;
    }

    // `run` also accepts options after the command.
    if args.first().map(|s| s.as_str()) == Some("run") {
        args.remove(0);
        if let Err(e) = take_flags(&mut args, &mut cfg, &mut flags) {
            ui::error(&e);
            process::exit(2);
        }
        // `fogu run --help` shows the help instead of running the entry
        if flags.help {
            println!("{}", help());
            return;
        }
        if args.is_empty() && flags.eval.is_none() && flags.print.is_none() {
            // no target: use "entry" from fogu.json
            match commands::default_entry() {
                Some(e) => args.push(e),
                None => {
                    ui::error("usage: fogu run <file|script>   (no 'entry' in fogu.json)");
                    process::exit(1);
                }
            }
        }
        args.insert(0, "\u{1}run".into()); // marker: already a run target
    }

    // Watch mode: relaunches itself as a child process.
    if flags.watch {
        let code = commands::watch(&env::args().skip(1).collect::<Vec<_>>());
        process::exit(code);
    }

    jit::configure(cfg);

    // WebAssembly has no threads: the interpreter runs right here (the stack
    // size comes from the linker, see .cargo/config.toml)
    #[cfg(target_family = "wasm")]
    {
        sched::init_main_stack(WASM_STACK);
        let code = real_main(args, flags);
        crate::native::cleanup();
        process::exit(code);
    }

    crate::runtime::mark("options read");
    // The interpreter is recursive: it needs a large stack.
    #[allow(unreachable_code)]
    let interpreter = move || -> i32 {
        crate::runtime::mark("interpreter stack");
        startup::ready();
        sched::init_main_stack(MAIN_STACK);
        crate::runtime::last_run();
        let code = real_main(args, flags);
        crate::runtime::mark("cleanup");
        // the process ends right here, without unwinding to `main`
        crate::native::cleanup();
        crate::runtime::mark("exit");
        process::exit(code)
    };

    // Linux: on this very thread, switched to a stack of its own. A second
    // thread would cost its creation at the start and, at the end, the wait
    // for the kernel to wake the sleeping main thread up just to end it.
    #[cfg(target_os = "linux")]
    let interpreter = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        sched::run_on_stack(MAIN_STACK, interpreter)
    })) {
        Ok(Ok(code)) => process::exit(code),
        // no room for the stack: the thread below reports it
        Ok(Err(f)) => f,
        // the interpreter panicked (its message is already printed)
        Err(_) => {
            crate::native::cleanup();
            process::exit(101);
        }
    };

    // elsewhere, on a thread with a large stack
    let handle = std::thread::Builder::new()
        .name("fogu-main".into())
        .stack_size(MAIN_STACK)
        .spawn(interpreter)
        .expect("could not create the main thread");

    // reached only if the interpreter thread panicked
    let code: i32 = handle.join().unwrap_or(101);
    crate::native::cleanup();
    process::exit(code);
}

/// Start-up on Linux with transparent huge pages set to `always`: the first
/// write to each fresh region of memory (the allocator's own tables, the
/// first pages of the heap, the top of the interpreter's stack) makes the
/// kernel clear a whole 2 MiB page, of which a program that starts uses a few
/// KiB: about a millisecond of every run. Huge pages are therefore off while
/// the process starts ([`early`], a constructor that runs before the
/// allocator) and back on once the interpreter thread exists ([`ready`]),
/// except for the first megabytes of the heap: a small program never pays
/// for them, and a heap that grows large still gets them.
pub mod startup {
    #[cfg(target_os = "linux")]
    use std::sync::atomic::{AtomicBool, Ordering};

    /// [`early`] turned huge pages off (they were on) and [`ready`] must
    /// turn them back on.
    #[cfg(target_os = "linux")]
    static HELD: AtomicBool = AtomicBool::new(false);

    /// When [`early`] ran (`CLOCK_MONOTONIC`, ns), for the start-up trace.
    #[cfg(all(target_os = "linux", feature = "startup-trace"))]
    pub static EARLY_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    /// Runs before `main` and before the first allocation: it may not
    /// allocate nor use anything of the Rust runtime.
    #[cfg(target_os = "linux")]
    pub extern "C" fn early() {
        #[cfg(feature = "startup-trace")]
        // SAFETY: `ts` is a valid timespec to fill
        unsafe {
            let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
            libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts);
            EARLY_NS.store(ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64, Ordering::Relaxed);
        }
        // SAFETY: plain system calls without pointers
        unsafe {
            // an explicit choice (prctl by the parent process) is respected
            if libc::prctl(libc::PR_GET_THP_DISABLE, 0, 0, 0, 0) == 0
                && libc::prctl(libc::PR_SET_THP_DISABLE, 1, 0, 0, 0) == 0
            {
                HELD.store(true, Ordering::Relaxed);
            }
        }
    }

    /// The part of the heap around its first allocations that never gets
    /// huge pages (on each side of the 2 MiB page of a first allocation).
    #[cfg(target_os = "linux")]
    const SMALL_HEAP: usize = 8 << 20;

    /// The start is over (called on the interpreter thread, whose stack is
    /// in use by now): huge pages are allowed again from here on, outside
    /// the beginning of the heap. Processes started later do not inherit the
    /// setting of the start-up.
    pub fn ready() {
        #[cfg(target_os = "linux")]
        if HELD.swap(false, Ordering::Relaxed) {
            // where the allocator is handing out memory right now
            let probe = Box::new(0u8);
            let at = (&*probe as *const u8 as usize) & !((2 << 20) - 1);
            // SAFETY: madvise only sets a flag on the mappings of the range
            // (the parts of it that are not mapped are skipped, with an
            // error that does not matter here); prctl takes no pointers
            unsafe {
                libc::madvise(
                    at.saturating_sub(SMALL_HEAP) as *mut libc::c_void,
                    2 * SMALL_HEAP,
                    libc::MADV_NOHUGEPAGE,
                );
                libc::prctl(libc::PR_SET_THP_DISABLE, 0, 0, 0, 0);
            }
        }
    }
}

/// Runs the program embedded in a standalone executable.
/// `last`: the process exits when the program ends (see `runtime::last_run`).
fn run_embedded(entry: std::path::PathBuf, args: Vec<String>, last: bool) -> i32 {
    jit::configure(JitConfig::from_env());
    #[cfg(target_family = "wasm")]
    {
        sched::init_main_stack(WASM_STACK);
        crate::native::system::set_script_args(args);
        return finish(cli::run_file(&entry.to_string_lossy()));
    }
    #[allow(unreachable_code)]
    let program = move || -> i32 {
        startup::ready();
        sched::init_main_stack(MAIN_STACK);
        if last {
            crate::runtime::last_run();
        }
        crate::native::system::set_script_args(args);
        finish(cli::run_file(&entry.to_string_lossy()))
    };
    // Linux: on this thread, on a stack of its own (see `run`)
    #[cfg(target_os = "linux")]
    let program = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        sched::run_on_stack(MAIN_STACK, program)
    })) {
        Ok(Ok(code)) => return code,
        Ok(Err(f)) => f,
        Err(_) => return 101,
    };
    let handle = std::thread::Builder::new()
        .name("fogu-main".into())
        .stack_size(MAIN_STACK)
        .spawn(program)
        .expect("could not create the main thread");
    handle.join().unwrap_or(101)
}

fn real_main(mut args: Vec<String>, flags: RunFlags) -> i32 {
    if let Some(code) = flags.eval {
        crate::native::system::set_script_args(args);
        return finish(crate::runtime::run_source(&code, "<eval>"));
    }
    if let Some(expr) = flags.print {
        crate::native::system::set_script_args(args);
        return finish(crate::runtime::run_source(&format!("print({})", expr), "<print>"));
    }

    if args.is_empty() {
        return start_repl();
    }

    let forced_run = args[0] == "\u{1}run";
    if forced_run {
        args.remove(0);
    }
    let cmd = args[0].clone();
    let rest = &args[1..];

    if !forced_run {
        // a help flag never creates files or runs code (`init --help` created a project): the
        // commands without a help of their own show the general one
        let own_help = matches!(cmd.as_str(), "check" | "fmt" | "desktop" | "mcu");
        if !own_help && is_command(&cmd) && rest.first().is_some_and(|a| a == "-h" || a == "--help") {
            println!("{}", help());
            return 0;
        }
        match cmd.as_str() {
            "repl" => return start_repl(),
            "help" => {
                println!("{}", help());
                return 0;
            }
            "version" => {
                println!("{}", VERSION);
                return 0;
            }
            "init" => return commands::init(rest),
            "add" | "a" => return commands::add(rest),
            "remove" | "rm" | "uninstall" => return commands::remove(rest),
            "install" | "i" => return commands::install(rest),
            "update" | "up" | "upgrade" => return commands::update(rest),
            "list" | "ls" => return commands::list(rest),
            "pm" => return commands::pm(rest),
            "audit" => return commands::audit(rest),
            "doc" => return doc::doc(rest),
            "check" => return check::check(rest),
            "build" => return build::build(rest),
            "test" => return testing::test(rest),
            "fmt" => return fmt::fmt(rest),
            "disasm" => return disasm(rest),
            "play" => return play(rest),
            "desktop" => return frameworks::desktop(rest),
            "mcu" => return frameworks::mcu(rest),
            _ => {}
        }
    }

    // A file? A script from fogu.json?
    if !Path::new(&cmd).is_file() {
        if let Some(code) = commands::try_script(&cmd, rest) {
            return code;
        }
        // a project folder: `fogu .` (or `fogu path/to/app`) is `fogu start` there
        if !forced_run && Path::new(&cmd).is_dir() {
            // the folder itself must be a project: find_root would climb to a parent's fogu.json
            if !Path::new(&cmd).join("fogu.json").is_file() {
                ui::error(&format!("'{}' is not a Fogu project (no fogu.json)\n  'fogu init' creates one", cmd));
                return 1;
            }
            if let Err(e) = std::env::set_current_dir(&cmd) {
                ui::error(&format!("cannot enter '{}': {}", cmd, e));
                return 1;
            }
            if let Some(code) = commands::try_script("start", rest) {
                return code;
            }
            return match commands::default_entry() {
                Some(entry) => {
                    crate::native::system::set_script_args(rest.to_vec());
                    finish(cli::run_file(&entry))
                }
                None => {
                    ui::error(&format!(
                        "'{}' has no \"start\" script and no \"entry\" in fogu.json\n  'fogu init' creates a project",
                        cmd
                    ));
                    1
                }
            };
        }
        // a file of an installed package: `fogu desktop/build.fg <app>`
        if cmd.contains('/') && !cmd.starts_with(['.', '/']) {
            let cwd = std::env::current_dir().unwrap_or_default();
            if let Ok(Some(file)) = crate::pkg::resolve_import(&cmd, &cwd) {
                crate::native::system::set_script_args(rest.to_vec());
                return finish(cli::run_file(&file.to_string_lossy()));
            }
        }
        if cmd.ends_with(".fg") || Path::new(&cmd).extension().is_some() || cmd.contains('/') {
            ui::error(&format!("file not found: {}", cmd));
        } else {
            ui::error(&format!("unknown command or script: '{}'\n  see 'fogu --help'", cmd));
        }
        return 1;
    }

    crate::native::system::set_script_args(rest.to_vec());
    finish(cli::run_file(&cmd))
}

fn finish(r: Result<(), String>) -> i32 {
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{}", diag::render(&e));
            1
        }
    }
}

fn start_repl() -> i32 {
    #[cfg(not(target_family = "wasm"))]
    return repl::start();
    #[cfg(target_family = "wasm")]
    {
        ui::error("the REPL is not available on WebAssembly");
        1
    }
}

/// `fogu disasm <file.fg>`: the bytecode the VM runs for each function and
/// method declared at the top level of the file (or why one is not compiled).
fn disasm(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        ui::error("usage: fogu disasm <file.fg>");
        return 1;
    };
    let source = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            ui::error(&format!("error reading '{}': {}", path, e));
            return 1;
        }
    };
    let program = crate::runtime::Lexer::new(&source)
        .tokenize()
        .and_then(|tokens| crate::runtime::Parser::new(tokens).parse_program());
    match program {
        Ok(program) => {
            let text = crate::runtime::vm::disasm_program(&program);
            if text.trim().is_empty() {
                // (only top-level code: the VM compiles functions and methods)
                println!("; {}: no functions or methods to disassemble (top-level code runs on the tree-walker)", path);
            } else {
                print!("{}", text);
            }
            0
        }
        Err(e) => {
            ui::error(&format!("{}: {}", path, e));
            1
        }
    }
}

fn play(args: &[String]) -> i32 {
    #[cfg(all(feature = "ops", not(target_family = "wasm")))]
    return crate::native::playbook::play_cli(args);
    #[cfg(any(not(feature = "ops"), target_family = "wasm"))]
    {
        let _ = args;
        ui::error("fogu play is not available on WebAssembly");
        1
    }
}
