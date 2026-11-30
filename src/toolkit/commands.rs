//! CLI subcommands: init, add, remove, install, update, list, pm, check, watch.

use std::collections::HashSet;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::ui;
use crate::pkg::install::{self, Options, Report};
use crate::pkg::source;
use crate::pkg::{self, Lock, Manifest, LOCKFILE, MANIFEST};

fn cwd() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn fail(msg: &str) -> i32 {
    ui::error(msg);
    1
}

// ---------------------------------------------------------------------
// project / scripts
// ---------------------------------------------------------------------

/// The project's fogu.json. A file that does not load (malformed JSON) is reported and ends the
/// command: hiding the error sent the user looking for a missing entry or script.
fn load_manifest(root: &Path) -> Option<Manifest> {
    let path = root.join(MANIFEST);
    match Manifest::load(&path) {
        Ok(m) => Some(m),
        Err(e) => {
            // the error already names the file: "invalid '<path>': <reason>"
            fail(&e.to_string());
            std::process::exit(1)
        }
    }
}

pub fn default_entry() -> Option<String> {
    let root = pkg::find_root(&cwd())?;
    let m = load_manifest(&root)?;
    let e = root.join(m.entry()?);
    Some(e.to_string_lossy().to_string())
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// One argument for a `cmd.exe` command line: quoted for the program's own parser (the MSVCRT
/// rules: `"…"`, `\"` for a quote, backslashes doubled before a quote), then the cmd
/// metacharacters that end up outside cmd's own quoting (it toggles on every `"`, escaped or
/// not) are escaped with `^`. `%VAR%` cannot be escaped inside quotes in `cmd /C`, so `%` stays.
pub(crate) fn cmd_quote(s: &str) -> String {
    let plain = !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./\\:=,+@".contains(c));
    let q = if plain {
        s.to_string()
    } else {
        let mut q = String::from("\"");
        let mut slashes = 0;
        for c in s.chars() {
            match c {
                '\\' => slashes += 1,
                '"' => {
                    q.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                    slashes = 0;
                }
                _ => {
                    q.extend(std::iter::repeat_n('\\', slashes));
                    slashes = 0;
                }
            }
            if c != '\\' {
                q.push(c);
            }
        }
        q.extend(std::iter::repeat_n('\\', slashes * 2));
        q.push('"');
        q
    };
    let mut out = String::with_capacity(q.len());
    let mut quoted = false;
    for c in q.chars() {
        if c == '"' {
            quoted = !quoted;
        } else if !quoted && "&|<>^()".contains(c) {
            out.push('^');
        }
        out.push(c);
    }
    out
}

/// Runs `fogu <name>` as a script from fogu.json. `None` if it does not exist.
pub fn try_script(name: &str, extra: &[String]) -> Option<i32> {
    let root = pkg::find_root(&cwd())?;
    let m = load_manifest(&root)?;
    let (_, cmd) = m.scripts().into_iter().find(|(k, _)| k == name)?;
    let mut line = cmd.clone();
    for a in extra {
        line.push(' ');
        // quoted for the shell that runs the line: '…' means nothing to cmd.exe
        line.push_str(&if cfg!(windows) { cmd_quote(a) } else { sh_quote(a) });
    }
    eprintln!("{} {}", ui::dim("$"), ui::dim(&line));
    #[cfg(windows)]
    let mut c = {
        // the line goes to cmd.exe untouched: `.args(["/C", line])` escaped its `"` as `\"`
        // (the MSVCRT rules), which cmd does not understand. `/S /C "<line>"`: cmd strips the
        // outer quotes and runs the rest as written.
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd");
        c.args(["/S", "/C"]).raw_arg(format!("\"{}\"", line));
        c
    };
    #[cfg(not(windows))]
    let mut c = {
        let mut c = Command::new("sh");
        c.args(["-c", &line]);
        c
    };
    // 'fogu' inside scripts is this very executable
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let mut paths = vec![dir.to_path_buf()];
            if let Some(p) = std::env::var_os("PATH") {
                paths.extend(std::env::split_paths(&p));
            }
            if let Ok(joined) = std::env::join_paths(paths) {
                c.env("PATH", joined);
            }
        }
    }
    c.env("FOGU_PROJECT", &root).current_dir(&root);
    Some(match c.status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => fail(&format!("could not run the script: {}", e)),
    })
}

// ---------------------------------------------------------------------
// init
// ---------------------------------------------------------------------

fn ask(prompt: &str, default: &str) -> String {
    print!("{} {} ", ui::bold(prompt), ui::dim(&format!("({})", default)));
    let _ = std::io::stdout().flush();
    let mut l = String::new();
    if std::io::stdin().read_line(&mut l).is_err() {
        return default.to_string();
    }
    let l = l.trim();
    if l.is_empty() { default.to_string() } else { l.to_string() }
}

pub fn init(args: &[String]) -> i32 {
    // an unknown argument (a typo) must not create a project
    if let Some(a) = args.iter().find(|a| !matches!(a.as_str(), "-y" | "--yes")) {
        ui::error(&format!("unknown option for 'fogu init': {}\n  usage: fogu init [-y]", a));
        return 2;
    }
    let yes = args.iter().any(|a| a == "-y" || a == "--yes") || !std::io::stdin().is_terminal();
    let dir = cwd();
    let path = dir.join(MANIFEST);
    if path.exists() {
        return fail(&format!("{} already exists in this directory", MANIFEST));
    }
    let dirname = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "my-app".into());
    let dirname: String = dirname
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' })
        .collect();
    let (name, entry) = if yes {
        (dirname, "main.fg".to_string())
    } else {
        (ask("package name:", &dirname), ask("entry file:", "main.fg"))
    };
    let mut m = Manifest::new(&path, &name);
    if let Some(o) = m.json.as_object_mut() {
        o.insert("entry".into(), entry.clone().into());
        let mut sc = serde_json::Map::new();
        sc.insert("start".into(), format!("fogu run {}", entry).into());
        sc.insert("dev".into(), format!("fogu --watch {}", entry).into());
        o.insert("scripts".into(), sc.into());
    }
    if let Err(e) = m.save() {
        return fail(&e);
    }
    let ep = dir.join(&entry);
    if !ep.exists() {
        if let Some(p) = ep.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::write(&ep, "print(\"Hello, Fogu!\")\n");
        println!("{} {}", ui::green("created"), entry);
    }
    println!("{} {}", ui::green("created"), MANIFEST);
    let gi = dir.join(".gitignore");
    if !gi.exists() {
        match std::fs::write(&gi, GITIGNORE) {
            Ok(()) => println!("{} .gitignore", ui::green("created")),
            Err(e) => ui::warn(&format!("could not create .gitignore: {}", e)),
        }
    }
    println!("\nNext steps:\n  {}\n  {}", ui::cyan(&format!("fogu run {}", entry)), ui::cyan("fogu add user/repo"));
    0
}

/// `.gitignore` created by `fogu init` (an existing one is never overwritten).
const GITIGNORE: &str = "\
# Fogu
# Packages live in the global store (~/.fogu); fogu.lock pins them.
# Remove the next line if you vendor packages into the project.
fogu_modules/

# local data created by fogu:kv / fogu:sql
*.redb
*.db
*.db-journal

# build output and environment
dist/
.env

# editors / OS
.vscode/
.idea/
.DS_Store
Thumbs.db
";

// ---------------------------------------------------------------------
// packages
// ---------------------------------------------------------------------

struct Project {
    root: PathBuf,
    manifest: Manifest,
    global: bool,
}

fn open_project(global: bool, create_global: bool) -> Result<Project, String> {
    if global {
        let root = pkg::home();
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let p = root.join(MANIFEST);
        let manifest = if p.is_file() {
            Manifest::load(&p)?
        } else if create_global {
            Manifest::new(&p, "global")
        } else {
            return Err("there are no global packages yet (use 'fogu add -g ...')".into());
        };
        return Ok(Project { root, manifest, global: true });
    }
    let root = pkg::find_root(&cwd())
        .ok_or_else(|| format!("no {} found; use 'fogu init' or the -g (global) option", MANIFEST))?;
    let manifest = Manifest::load(&root.join(MANIFEST))?;
    Ok(Project { root, manifest, global: false })
}

fn split_flags(args: &[String], known: &[&str]) -> Result<(Vec<String>, HashSet<String>), String> {
    let mut pos = Vec::new();
    let mut fl = HashSet::new();
    for a in args {
        if a.starts_with('-') && a.len() > 1 {
            if known.contains(&a.as_str()) {
                fl.insert(a.trim_start_matches('-').to_string());
            } else {
                return Err(format!("unknown option: {}", a));
            }
        } else {
            pos.push(a.clone());
        }
    }
    Ok((pos, fl))
}

fn has(fl: &HashSet<String>, names: &[&str]) -> bool {
    names.iter().any(|n| fl.contains(*n))
}

fn print_report(r: &Report, started: Instant, only: Option<&HashSet<String>>) {
    for w in &r.warnings {
        ui::warn(w);
    }
    let mut fresh = 0;
    let mut cached = 0;
    for p in &r.packages {
        if p.fresh {
            fresh += 1;
        } else {
            cached += 1;
        }
        let show = match only {
            Some(s) => s.contains(&p.name),
            None => p.fresh,
        };
        if show {
            let v = if p.version.is_empty() { String::new() } else { format!("@{}", p.version) };
            println!(
                "{} {}{} {}",
                ui::green("+"),
                ui::bold(&p.name),
                v,
                ui::dim(&format!("({})", &p.commit[..p.commit.len().min(8)]))
            );
        }
    }
    println!(
        "\n{} package(s) [{} new, {} cached] {}",
        r.packages.len(),
        fresh,
        cached,
        ui::dim(&format!("[{}ms]", started.elapsed().as_millis()))
    );
}

fn log(s: &str) {
    eprintln!("{}", ui::dim(&format!("  {}", s)));
}

pub fn add(args: &[String]) -> i32 {
    let (pos, fl) = match split_flags(args, &["-g", "--global"]) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    if pos.is_empty() {
        return fail("usage: fogu add <package...>   e.g.: fogu add mcu, fogu add github:user/repo");
    }
    let mut p = match open_project(has(&fl, &["g", "global"]), true) {
        Ok(p) => p,
        Err(e) => return fail(&e),
    };
    let t0 = Instant::now();
    let mut names = HashSet::new();
    for a in &pos {
        let (alias, spec) = match source::split_add_arg(a) {
            Ok(x) => x,
            Err(e) => return fail(&e),
        };
        // a bare `name[@version]` is a library of the Fogu server
        let parsed = match pkg::registry::parse_name(&spec) {
            Some((lib, version)) if !spec.contains('#') => pkg::registry::resolve(&lib, version.as_deref()).map(|(url, v)| {
                log(&format!("{} {} from {}", lib, v, url));
                (source::Source::Tarball { url }, lib)
            }),
            _ => source::parse(&spec),
        };
        let (src, def_name) = match parsed {
            Ok(x) => x,
            Err(e) => return fail(&e),
        };
        let name = alias.unwrap_or(def_name);
        if !pkg::valid_name(&name) {
            return fail(&format!("invalid package name: '{}' (use 'alias@source')", name));
        }
        // local folders are stored as absolute paths in the global manifest
        let canon = match &src {
            source::Source::Local { path } if p.global => {
                let abs = cwd().join(path);
                format!("file:{}", abs.canonicalize().map(crate::pkg::plain_path).unwrap_or(abs).display())
            }
            _ => source::canonical(&src),
        };
        p.manifest.set_dep(&name, &canon);
        names.insert(name);
    }
    let opts = Options { refresh: Some(names.clone()), frozen: false, log: &log };
    match install::install_all(&p.root, &p.manifest, &opts) {
        Ok(r) => {
            if let Err(e) = p.manifest.save() {
                return fail(&e);
            }
            print_report(&r, t0, Some(&names));
            0
        }
        Err(e) => fail(&e),
    }
}

pub fn remove(args: &[String]) -> i32 {
    let (pos, fl) = match split_flags(args, &["-g", "--global"]) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    if pos.is_empty() {
        return fail("usage: fogu remove <package...>");
    }
    let mut p = match open_project(has(&fl, &["g", "global"]), false) {
        Ok(p) => p,
        Err(e) => return fail(&e),
    };
    let t0 = Instant::now();
    for n in &pos {
        if !p.manifest.remove_dep(n) {
            return fail(&format!("'{}' is not in the dependencies", n));
        }
    }
    let opts = Options { refresh: None, frozen: false, log: &log };
    match install::install_all(&p.root, &p.manifest, &opts) {
        Ok(r) => {
            if let Err(e) = p.manifest.save() {
                return fail(&e);
            }
            for n in &pos {
                println!("{} {}", ui::yellow("-"), n);
            }
            println!("\n{}", ui::dim(&format!("[{}ms] ({} package(s) left; the global store is not cleaned)", t0.elapsed().as_millis(), r.packages.len())));
            0
        }
        Err(e) => fail(&e),
    }
}

pub fn install(args: &[String]) -> i32 {
    let (_, fl) = match split_flags(args, &["-g", "--global", "--frozen", "--ci"]) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    let p = match open_project(has(&fl, &["g", "global"]), false) {
        Ok(p) => p,
        Err(e) => return fail(&e),
    };
    let t0 = Instant::now();
    let opts = Options { refresh: None, frozen: has(&fl, &["frozen", "ci"]), log: &log };
    match install::install_all(&p.root, &p.manifest, &opts) {
        Ok(r) => {
            print_report(&r, t0, None);
            0
        }
        Err(e) => fail(&e),
    }
}

pub fn update(args: &[String]) -> i32 {
    let (pos, fl) = match split_flags(args, &["-g", "--global"]) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    let p = match open_project(has(&fl, &["g", "global"]), false) {
        Ok(p) => p,
        Err(e) => return fail(&e),
    };
    for n in &pos {
        if !p.manifest.deps().iter().any(|(d, _)| d == n) {
            return fail(&format!("'{}' is not in the dependencies", n));
        }
    }
    let t0 = Instant::now();
    let names: HashSet<String> = pos.iter().cloned().collect();
    let opts = Options { refresh: Some(names), frozen: false, log: &log };
    match install::install_all(&p.root, &p.manifest, &opts) {
        Ok(r) => {
            print_report(&r, t0, None);
            0
        }
        Err(e) => fail(&e),
    }
}

pub fn list(args: &[String]) -> i32 {
    let (_, fl) = match split_flags(args, &["-g", "--global", "--all"]) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    if has(&fl, &["all"]) {
        return pm(&["ls".to_string()]);
    }
    let p = match open_project(has(&fl, &["g", "global"]), false) {
        Ok(p) => p,
        Err(e) => return fail(&e),
    };
    let lock = Lock::load(&p.root.join(LOCKFILE));
    let name = p.manifest.str_field("name").unwrap_or_default();
    let ver = p.manifest.str_field("version").unwrap_or_default();
    println!("{} {}", ui::bold(&name), ui::dim(&format!("v{} — {}", ver, p.root.display())));
    let deps = p.manifest.deps();
    if deps.is_empty() {
        println!("{}", ui::dim("(no dependencies)"));
        return 0;
    }
    for (n, spec) in deps {
        match lock.packages.get(&n) {
            Some(e) => {
                let v = if e.version.is_empty() { String::new() } else { format!("@{}", e.version) };
                println!(
                    "├─ {}{} {} {}",
                    ui::bold(&n),
                    v,
                    ui::dim(&format!("({})", &e.commit[..e.commit.len().min(8)])),
                    ui::dim(&spec)
                );
                for (dn, _) in &e.dependencies {
                    println!("│  └─ {}", dn);
                }
            }
            None => println!("├─ {} {} {}", ui::bold(&n), ui::yellow("[not installed]"), ui::dim(&spec)),
        }
    }
    0
}

pub fn pm(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("path") | Some("bin") => {
            println!("{}", pkg::store().display());
            0
        }
        Some("ls") | Some("list") => {
            let mut rows: Vec<(String, u64)> = Vec::new();
            if let Ok(rd) = std::fs::read_dir(pkg::store()) {
                for e in rd.flatten() {
                    if e.path().is_dir() {
                        rows.push((e.file_name().to_string_lossy().to_string(), install::dir_size(&e.path())));
                    }
                }
            }
            rows.sort();
            println!("{} {}", ui::bold("store:"), pkg::store().display());
            for (n, s) in &rows {
                println!("  {} {}", n, ui::dim(&ui::human_size(*s)));
            }
            println!("{}", ui::dim(&format!("{} package(s)", rows.len())));
            0
        }
        Some("cache") => {
            let st = pkg::store();
            if matches!(args.get(1).map(|s| s.as_str()), Some("clean") | Some("rm")) {
                let n = std::fs::read_dir(&st).map(|r| r.flatten().count()).unwrap_or(0);
                let _ = std::fs::remove_dir_all(&st);
                println!("{} {} package(s) removed from the store", ui::yellow("-"), n);
                println!("{}", ui::dim("(use 'fogu install' to fetch them again)"));
            } else {
                println!("{} {}", st.display(), ui::dim(&ui::human_size(install::dir_size(&st))));
            }
            0
        }
        Some("hash") => match args.get(1) {
            Some(d) => match install::tree_hash(Path::new(d)) {
                Ok(h) => {
                    println!("{}", h);
                    0
                }
                Err(e) => fail(&e),
            },
            None => fail("usage: fogu pm hash <folder>"),
        },
        _ => fail("usage: fogu pm <path|ls|cache [clean]|hash <folder>>"),
    }
}

// ---------------------------------------------------------------------
// --watch
// ---------------------------------------------------------------------

pub(super) fn snapshot(dir: &Path) -> u64 {
    fn walk(dir: &Path, h: &mut u64) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if !matches!(name.as_str(), ".git" | "target" | "fogu_modules" | "node_modules") && !name.starts_with('.') {
                    walk(&p, h);
                }
            } else if name.ends_with(".fg") || name == MANIFEST || name == LOCKFILE {
                if let Ok(m) = e.metadata() {
                    let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos() as u64).unwrap_or(0);
                    for v in [t, m.len()] {
                        *h = (*h ^ v).wrapping_mul(0x100000001b3);
                    }
                    for b in p.to_string_lossy().bytes() {
                        *h = (*h ^ b as u64).wrapping_mul(0x100000001b3);
                    }
                }
            }
        }
    }
    let mut h = 0xcbf29ce484222325u64;
    walk(dir, &mut h);
    h
}

pub fn watch(orig: &[String]) -> i32 {
    // only Fogu's own -w/--watch (before the file or script) is removed: the arguments after
    // the file belong to the program
    let mut child_args: Vec<String> = Vec::with_capacity(orig.len());
    let mut options = true;
    let mut takes_value = false;
    for a in orig {
        if options && !takes_value && (a == "--watch" || a == "-w") {
            continue;
        }
        if options && !takes_value && (!a.starts_with('-') || a == "-") {
            options = false;
        }
        takes_value = options && !takes_value && matches!(a.as_str(), "--engine" | "--cores" | "-e" | "--eval" | "-p" | "--print");
        child_args.push(a.clone());
    }
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return fail(&e.to_string()),
    };
    let dir = pkg::find_root(&cwd()).unwrap_or_else(cwd);
    eprintln!("{} {}", ui::cyan("[watch]"), ui::dim(&format!("watching {}", dir.display())));
    let mut last = snapshot(&dir);
    loop {
        let mut child = match Command::new(&exe).args(&child_args).spawn() {
            Ok(c) => c,
            Err(e) => return fail(&format!("could not start the program: {}", e)),
        };
        let mut exited = false;
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let now = snapshot(&dir);
            if now != last {
                last = now;
                if !exited {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                eprintln!("{} {}", ui::cyan("[watch]"), "change detected — restarting");
                break;
            }
            if !exited {
                if let Ok(Some(st)) = child.try_wait() {
                    exited = true;
                    eprintln!(
                        "{} {}",
                        ui::cyan("[watch]"),
                        ui::dim(&format!("exited ({}); waiting for changes", st.code().unwrap_or(-1)))
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod cmd_quote_tests {
    use super::cmd_quote;

    #[test]
    fn quotes_for_msvcrt_and_cmd() {
        assert_eq!(cmd_quote("abc"), "abc");
        assert_eq!(cmd_quote("a b"), "\"a b\"");
        assert_eq!(cmd_quote(""), "\"\"");
        // the inner quote is \" for the program; after it cmd sees text outside quotes
        assert_eq!(cmd_quote("c\"d"), "\"c\\\"d\"");
        assert_eq!(cmd_quote("x'y"), "\"x'y\"");
        // a trailing backslash is doubled before the closing quote
        assert_eq!(cmd_quote("a b\\"), "\"a b\\\\\"");
        // `&` inside quotes is safe; after an odd quote it is escaped for cmd
        assert_eq!(cmd_quote("a&b"), "\"a&b\"");
        assert_eq!(cmd_quote("\"&calc"), "\"\\\"^&calc\"");
    }
}

/// `fogu audit`: what is installed against what `fogu.lock` says (spec §41).
///
/// Each locked package (the direct ones and those they bring) must be
/// installed and its files must still hash to the lock's `integrity`; each
/// dependency of fogu.json must be locked. The license each package declares
/// is listed. There is no package registry yet, so no list of known
/// vulnerabilities is consulted — the command says so instead of implying it.
pub fn audit(args: &[String]) -> i32 {
    let (_, fl) = match split_flags(args, &["-g", "--global", "--json", "-h", "--help"]) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    if has(&fl, &["h", "help"]) {
        println!(
            "Usage: fogu audit [-g] [--json]\n\nChecks the packages of fogu.lock: each one installed, its files unchanged since it was\nlocked (sha256 of the tree), every dependency of fogu.json locked. Lists the license\neach package declares. No list of known vulnerabilities is consulted (there is no\npackage registry yet).\n\nExit code: 0 when every package is as locked, 1 otherwise."
        );
        return 0;
    }
    let p = match open_project(has(&fl, &["g", "global"]), false) {
        Ok(p) => p,
        Err(e) => return fail(&e),
    };
    let lock = Lock::load(&p.root.join(LOCKFILE));
    let json = has(&fl, &["json"]);
    let mut rows: Vec<serde_json::Value> = Vec::new();
    let mut problems = 0usize;
    for (name, _) in p.manifest.deps() {
        if !lock.packages.contains_key(&name) {
            problems += 1;
            rows.push(serde_json::json!({ "name": name, "ok": false, "problem": format!("not in {} (run 'fogu install')", LOCKFILE) }));
        }
    }
    for (name, e) in &lock.packages {
        let vendored = p.root.join("fogu_modules").join(name);
        let dir = if vendored.is_dir() {
            vendored
        } else if e.commit == install::LINK_COMMIT {
            PathBuf::from(&e.resolved)
        } else {
            pkg::store_dir(name, &e.commit)
        };
        let license = Manifest::load(&dir.join(MANIFEST)).ok().and_then(|m| m.str_field("license"));
        let problem = if !dir.is_dir() {
            Some("not installed (run 'fogu install')".to_string())
        } else if e.commit == install::LINK_COMMIT || e.integrity.is_empty() {
            // a linked folder is edited in place: nothing to compare with
            None
        } else {
            match install::tree_hash(&dir) {
                Ok(h) if h == e.integrity => None,
                Ok(h) => Some(format!("its files changed since it was locked\n      locked    {}\n      installed {}", e.integrity, h)),
                Err(err) => Some(format!("could not be read: {}", err)),
            }
        };
        if problem.is_some() {
            problems += 1;
        }
        rows.push(serde_json::json!({
            "name": name,
            "version": e.version,
            "commit": e.commit,
            "source": e.spec,
            "license": license,
            "linked": e.commit == install::LINK_COMMIT,
            "ok": problem.is_none(),
            "problem": problem,
        }));
    }
    if json {
        let out = serde_json::json!({ "packages": rows, "problems": problems, "ok": problems == 0, "advisories": serde_json::Value::Null });
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
        return i32::from(problems > 0);
    }
    if rows.is_empty() {
        println!("{}", ui::dim("(no dependencies)"));
        return 0;
    }
    for r in &rows {
        let name = r["name"].as_str().unwrap_or_default();
        let version = r["version"].as_str().filter(|v| !v.is_empty()).map(|v| format!("@{}", v)).unwrap_or_default();
        let license = match r["license"].as_str() {
            Some(l) => l.to_string(),
            None if r["problem"].is_null() => "no license declared".to_string(),
            None => String::new(),
        };
        let note = if r["linked"] == true { " (linked folder: not compared)" } else { "" };
        match r["problem"].as_str() {
            None => println!("{} {}{}  {}", ui::green("✓"), ui::bold(name), version, ui::dim(&format!("{}{}", license, note))),
            Some(pr) => eprintln!("{} {}{}  {}", ui::red_err("✗"), ui::bold_err(name), version, pr),
        }
    }
    println!(
        "\n{} package(s), {} problem(s). {}",
        rows.len(),
        problems,
        ui::dim("Integrity and licenses only: no list of known vulnerabilities exists for Fogu packages yet.")
    );
    i32::from(problems > 0)
}
