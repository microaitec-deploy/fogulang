//! `fogu check`: the static checks of the resolver on .fg files, without
//! running them — every error and warning of each file, as text or JSON.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value as Json};

use super::{diag, ui};

const HELP: &str = "Usage: fogu check [options] [files or folders...]

Checks .fg files without running them: syntax, undefined names, use before
declaration, unknown types, '?' misuse, non-exhaustive match, and type errors
the code would hit when it runs (operators on incompatible types, values that
cannot match an annotation, wrong number of arguments). Folders are searched
recursively (skipping hidden folders, node_modules, target, dist and
fogu_modules); without paths, every .fg file under the current folder.

Warnings: unused variables and imports, unreachable code, shadowed variables,
a const whose content is changed through it (an error from Fogu 0.9.0)
(prefix a name with '_' to silence the warnings about it).

Options:
      --json             machine-readable output (file, line, column,
                         severity, code, message, help of each diagnostic)
      --escape           also list, per function, the lists, maps and structs it
                         makes: 'scoped' when the value never leaves the
                         function, else 'shared' and why (the analysis of
                         docs/architecture/memory-scopes.md; it changes nothing
                         in how the program runs)
      --strict           warnings also make the exit code 1
      --deny-warnings    same as --strict
  -q, --quiet            only print the problems
  -w, --watch            check again whenever a .fg file changes
  -h, --help             show this help

Exit code: 0 when there are no errors (and no warnings with --strict), 1 otherwise.";

#[derive(Default)]
struct Opts {
    json: bool,
    strict: bool,
    quiet: bool,
    watch: bool,
    escape: bool,
    paths: Vec<String>,
}

/// Folders never searched: hidden ones (`.git`, `.fogu`…) and build/dependency output.
fn skip_dir(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "target" | "node_modules" | "dist" | "fogu_modules")
}

fn collect_fg(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut found = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if !skip_dir(&name) {
                collect_fg(&p, &mut found);
            }
        } else if name.ends_with(".fg") {
            found.push(p);
        }
    }
    found.sort();
    out.extend(found);
}

/// The files to check, or an error for each path that does not exist.
fn files_of(paths: &[String]) -> (Vec<PathBuf>, Vec<String>) {
    let mut files = Vec::new();
    let mut missing = Vec::new();
    if paths.is_empty() {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let mut found = Vec::new();
        collect_fg(&cwd, &mut found);
        // shown relative to the current folder
        files.extend(found.into_iter().map(|p| p.strip_prefix(&cwd).map(Path::to_path_buf).unwrap_or(p)));
    }
    for p in paths {
        let path = PathBuf::from(p);
        if path.is_dir() {
            collect_fg(&path, &mut files);
        } else if path.is_file() {
            files.push(path);
        } else {
            missing.push(p.clone());
        }
    }
    let mut seen = HashSet::new();
    files.retain(|f| seen.insert(f.clone()));
    (files, missing)
}

/// Every error and warning of one file (each prefixed with the file name).
/// The members of the built-in module `name` (`fs` for `fogu:fs`).
fn module_exports(name: &str) -> Option<HashSet<String>> {
    thread_local! {
        static NATIVES: crate::native::NativeContext = crate::native::NativeContext::new();
    }
    NATIVES.with(|n| n.get_module(name).map(|m| m.exports.borrow().keys().map(|k| k.to_string()).collect()))
}

/// The errors and the warnings of a file and, with `escape`, where the
/// containers its functions make live (`runtime::escape`).
type Checked = (Vec<String>, Vec<String>, Vec<crate::runtime::escape::Function>);

fn check_file(f: &Path, builtins: &HashSet<String>, natives: &crate::native::NativeContext, escape: bool) -> Checked {
    let name = f.display().to_string();
    let src = match std::fs::read_to_string(f) {
        Ok(s) => s,
        Err(e) => return (vec![format!("{}: {}", name, e)], Vec::new(), Vec::new()),
    };
    let parsed = crate::runtime::Lexer::new(&src)
        .tokenize()
        .and_then(|t| crate::runtime::Parser::new(t).parse_program());
    let program = match parsed {
        Ok(p) => p,
        Err(e) => return (vec![format!("{}: {}", name, e)], Vec::new(), Vec::new()),
    };
    let escapes = if escape { crate::runtime::escape::analyze(&program) } else { Vec::new() };
    let mut r = crate::runtime::resolver::analyze(&program, builtins);
    r.errors.extend(missing_imports(f, &program, natives));
    let mut warnings: Vec<(u32, String)> = r
        .warnings
        .into_iter()
        .map(|w| (diag::parse(&w).line.unwrap_or(0), format!("{}: {}", name, w)))
        .collect();
    warnings.sort_by_key(|(l, _)| *l);
    let errors = r.errors.into_iter().map(|e| format!("{}: {}", name, e)).collect();
    (errors, warnings.into_iter().map(|(_, w)| w).collect(), escapes)
}

/// `--escape`: the containers of each function of a file, as text.
fn print_escapes(funcs: &[crate::runtime::escape::Function]) {
    for f in funcs {
        println!("  {} {}", ui::dim("fn"), f.name);
        let width = f.locals.iter().map(|l| l.name.chars().count()).max().unwrap_or(0);
        for l in &f.locals {
            let pad = " ".repeat(width - l.name.chars().count());
            match &l.escape {
                None => {
                    let kept = match l.kept_by.as_deref() {
                        Some("") => ui::dim("  — kept until the scope around its block ends"),
                        Some(k) => ui::dim(&format!("  — kept until the scope of '{}' ends", k)),
                        None => String::new(),
                    };
                    let emptied = if l.emptied { ui::dim("  [emptied at the end of its scope]") } else { String::new() };
                    println!("    {}  {}{}  {:<6} line {}{}{}", ui::green("scoped"), l.name, pad, l.kind.name(), l.line, kept, emptied);
                }
                Some(e) => println!(
                    "    {}  {}{}  {:<6} line {}  {}",
                    ui::dim("shared"),
                    l.name,
                    pad,
                    l.kind.name(),
                    l.line,
                    ui::dim(&format!("— {} (line {})", e.why, e.line))
                ),
            }
        }
    }
}

/// `--escape --json`: one entry per container.
fn escapes_json(file: &Path, funcs: &[crate::runtime::escape::Function]) -> Vec<Json> {
    let mut out = Vec::new();
    for f in funcs {
        for l in &f.locals {
            out.push(json!({
                "file": file.display().to_string(),
                "function": f.name,
                "name": l.name,
                "kind": l.kind.name(),
                "line": l.line,
                "tier": if l.escape.is_none() { "scoped" } else { "shared" },
                "reason": l.escape.as_ref().map(|e| e.why.clone()),
                "reasonLine": l.escape.as_ref().map(|e| e.line),
                "keptBy": l.kept_by,
                "emptied": l.emptied,
            }));
        }
    }
    out
}

/// Imports the program would fail to load: a `fogu:` module that does not
/// exist, a package that is not installed, a relative file (`./x.fg`,
/// `./config.json`) that does not exist or has an unknown type, and a name
/// (`import { x } from "./m.fg"`) that the module does not export. Data files
/// are not parsed; a Fogu module only for its `export` lines.
fn missing_imports(f: &Path, program: &[crate::runtime::ast::Stmt], natives: &crate::native::NativeContext) -> Vec<String> {
    use crate::runtime::ast::{ExportKind, ImportKind, Stmt};
    fn members(kind: &ImportKind, out: &mut Vec<String>) {
        match kind {
            ImportKind::Members { members } => out.extend(members.iter().map(|(orig, _)| orig.clone())),
            ImportKind::Combined { rest, .. } => members(rest, out),
            ImportKind::Named { .. } | ImportKind::Namespace { .. } => {}
        }
    }
    let dir = f.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut line = 0;
    let mut out = Vec::new();
    for s in program {
        let mut names = Vec::new();
        let spec = match s {
            Stmt::Line(n) => {
                line = *n;
                continue;
            }
            Stmt::Import { path, kind } => {
                members(kind, &mut names);
                path
            }
            Stmt::Export(e) => match &**e {
                ExportKind::Names { from: Some(path), names: list } => {
                    names.extend(list.iter().map(|(orig, _)| orig.clone()));
                    path
                }
                ExportKind::All { from: path, .. } => path,
                _ => continue,
            },
            _ => continue,
        };
        let mut fail = |msg: String| out.push(format!("line {}: name error: {}", line, msg));
        if let Some(name) = spec.strip_prefix("fogu:") {
            if !natives.has_module(name) {
                fail(format!("unknown built-in module: 'fogu:{}'", name));
            } else if !names.is_empty() {
                if let Some(m) = natives.get_module(name) {
                    let exports = m.exports.borrow();
                    for n in names.iter().filter(|n| *n != "default" && !exports.contains_key(n.as_str())) {
                        fail(format!("'{}' is not exported by 'fogu:{}'", n, name));
                    }
                }
            }
            continue;
        }
        let relative = spec.starts_with("./") || spec.starts_with("../");
        let bare = !(spec.starts_with('.') || spec.starts_with('/') || spec.contains(":\\"));
        let target = if bare {
            match crate::pkg::resolve_import(spec, &dir) {
                Ok(Some(p)) => p,
                Ok(None) => match crate::runtime::module::resolve_path(spec, &dir) {
                    Ok(p) if p.is_file() => p,
                    _ => {
                        fail(format!("cannot find the package '{}' (install it with `fogu add {}`)", spec, spec));
                        continue;
                    }
                },
                Err(e) => {
                    fail(e);
                    continue;
                }
            }
        } else if relative {
            let Ok(target) = crate::runtime::module::resolve_path(spec, &dir) else { continue };
            if let Some(e) = crate::runtime::module::unknown_type(&target) {
                fail(e);
                continue;
            } else if !target.is_file() {
                fail(format!("cannot find '{}' (imported from this file)", spec));
                continue;
            }
            target
        } else {
            continue;
        };
        if names.is_empty() || target.extension().is_none_or(|e| e != "fg") {
            continue;
        }
        let Some(exported) = exported_names(&target) else { continue };
        for n in &names {
            if n.starts_with('_') {
                fail(format!("'{}' is private to module '{}' (names starting with '_')", n, spec));
            } else if !exported.contains(n.as_str()) {
                fail(format!("'{}' is not exported by '{}'", n, spec));
            }
        }
    }
    out
}

/// The names a Fogu module exports, from its `export` lines; `None` when
/// they cannot be known without loading it (`export * from …`, a parse error).
fn exported_names(path: &Path) -> Option<HashSet<String>> {
    use crate::runtime::ast::{ExportKind, Stmt};
    let src = std::fs::read_to_string(path).ok()?;
    let tokens = crate::runtime::Lexer::new(&src).tokenize().ok()?;
    let program = crate::runtime::Parser::new(tokens).parse_program().ok()?;
    let mut out = HashSet::new();
    for s in &program {
        let Stmt::Export(e) = s else { continue };
        match &**e {
            ExportKind::Fn { name, .. } | ExportKind::Let { name, .. } => {
                out.insert(name.clone());
            }
            ExportKind::Struct(d) => {
                out.insert(d.name.clone());
            }
            ExportKind::Interface(d) => {
                out.insert(d.name.clone());
            }
            ExportKind::LetList { names, .. } => out.extend(names.iter().filter(|n| *n != "_").cloned()),
            ExportKind::Names { names, .. } => out.extend(names.iter().map(|(_, alias)| alias.clone())),
            ExportKind::All { alias: Some(a), .. } => {
                out.insert(a.clone());
            }
            ExportKind::All { alias: None, .. } => return None,
            ExportKind::Default(_) | ExportKind::DefaultDecl(_) => {
                out.insert("default".into());
            }
        }
    }
    Some(out)
}

fn finding_json(text: &str, warning: bool) -> Json {
    let f = diag::finding(text, warning);
    json!({
        "file": f.file,
        "line": f.line,
        "column": f.col,
        "severity": f.severity,
        "code": f.code,
        "message": f.msg,
        "help": f.help,
    })
}

/// Checks once; returns the exit code.
fn run(o: &Opts) -> i32 {
    let (files, missing) = files_of(&o.paths);
    let natives = crate::native::NativeContext::new();
    let builtins: HashSet<String> = natives.globals().into_iter().map(|(name, _)| name).collect();
    // the members of `fogu:*` modules, for `fs.nope` (T02)
    crate::runtime::resolver::set_module_exports(module_exports);

    let (mut n_err, mut n_warn, mut bad) = (0usize, 0usize, 0usize);
    let mut diags: Vec<Json> = Vec::new();
    let mut escapes: Vec<Json> = Vec::new();
    let (mut n_scoped, mut n_shared) = (0usize, 0usize);
    for m in &missing {
        n_err += 1;
        bad += 1;
        if o.json {
            diags.push(json!({
                "file": m, "line": null, "column": null, "severity": "error", "code": null,
                "message": "file or folder not found", "help": [],
            }));
        } else {
            eprintln!("{} {}: file or folder not found", ui::red_err("✗"), m);
        }
    }
    for f in &files {
        let (errors, warnings, funcs) = check_file(f, &builtins, &natives, o.escape);
        for l in funcs.iter().flat_map(|f| &f.locals) {
            if l.escape.is_none() {
                n_scoped += 1;
            } else {
                n_shared += 1;
            }
        }
        n_err += errors.len();
        n_warn += warnings.len();
        if !errors.is_empty() {
            bad += 1;
        }
        if o.json {
            diags.extend(errors.iter().map(|e| finding_json(e, false)));
            diags.extend(warnings.iter().map(|w| finding_json(w, true)));
            escapes.extend(escapes_json(f, &funcs));
            continue;
        }
        if errors.is_empty() && (!o.quiet || !warnings.is_empty() || !funcs.is_empty()) {
            println!("{} {}", ui::green("✓"), f.display());
        }
        print_escapes(&funcs);
        for e in &errors {
            eprintln!("{} {}", ui::red_err("✗"), diag::render(e));
        }
        for w in &warnings {
            println!("  {}", diag::render_warning(w).replace('\n', "\n  "));
        }
    }

    let failed = n_err > 0 || (o.strict && n_warn > 0);
    if o.json {
        let mut out = json!({
            "files": files.len() + missing.len(),
            "errors": n_err,
            "warnings": n_warn,
            "ok": !failed,
            "diagnostics": diags,
        });
        if o.escape {
            out["escape"] = json!({ "scoped": n_scoped, "shared": n_shared, "locals": escapes });
        }
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    } else if files.is_empty() && missing.is_empty() {
        println!("{}", ui::dim("no .fg files found"));
    } else if !o.quiet || n_err > 0 || n_warn > 0 {
        println!(
            "\n{} file(s), {} with errors, {} error(s), {} warning(s)",
            files.len() + missing.len(),
            bad,
            n_err,
            n_warn
        );
        if o.escape {
            println!("{} container(s) made by functions: {} scoped, {} shared", n_scoped + n_shared, n_scoped, n_shared);
        }
    }
    i32::from(failed)
}

/// A hash of the .fg files under the checked paths (for `--watch`).
fn snapshot(paths: &[String]) -> u64 {
    let (files, _) = files_of(paths);
    let mut h = 0xcbf29ce484222325u64;
    for f in files {
        let meta = std::fs::metadata(&f).ok();
        let t = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        for v in [t, meta.map(|m| m.len()).unwrap_or(0)] {
            h = (h ^ v).wrapping_mul(0x100000001b3);
        }
        for b in f.to_string_lossy().bytes() {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
    }
    h
}

pub fn check(args: &[String]) -> i32 {
    let mut o = Opts::default();
    for a in args {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{}", HELP);
                return 0;
            }
            "--json" => o.json = true,
            "--strict" | "--deny-warnings" => o.strict = true,
            "-q" | "--quiet" => o.quiet = true,
            "-w" | "--watch" => o.watch = true,
            "--escape" => o.escape = true,
            s if s.starts_with('-') && s != "-" => {
                ui::error(&format!("unknown option for 'fogu check': {}\n  see 'fogu check --help'", s));
                return 2;
            }
            _ => o.paths.push(a.clone()),
        }
    }
    if !o.watch {
        return run(&o);
    }
    loop {
        run(&o);
        eprintln!("{}", ui::dim("[watch] waiting for changes (Ctrl+C to stop)"));
        let last = snapshot(&o.paths);
        while snapshot(&o.paths) == last {
            std::thread::sleep(Duration::from_millis(300));
        }
        eprintln!("\n{}", ui::cyan("[watch] change detected — checking again"));
    }
}
