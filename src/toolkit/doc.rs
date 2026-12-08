//! `fogu doc`: Markdown documentation of what .fg files export.
//!
//! For each file, every exported function, constant, variable, struct and
//! interface with its signature — parameters with the types and defaults
//! written in the source, the return type — and the `//` comment lines right
//! above the declaration. Nothing is run: the file is only parsed.

use std::path::{Path, PathBuf};

use super::ui;
use crate::runtime::ast::*;

const HELP: &str = "Usage: fogu doc [options] [files or folders...]

Writes Markdown documentation of what the .fg files export: functions (their
parameters, types, defaults and return type), constants, structs (fields and
methods) and interfaces, each with the // comment lines right above it.
Folders are searched recursively (tests, examples, hidden folders, fogu_modules,
node_modules, target and dist are skipped); without paths, the project's entry
file (fogu.json \"entry\"), or every .fg file under the current folder.

Options:
  -o, --out <file>   write to a file instead of the terminal
  -h, --help         show this help";

pub fn doc(args: &[String]) -> i32 {
    let mut out: Option<PathBuf> = None;
    let mut paths: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!("{}", HELP);
                return 0;
            }
            "-o" | "--out" => {
                i += 1;
                match args.get(i) {
                    Some(p) => out = Some(PathBuf::from(p)),
                    None => {
                        ui::error("fogu doc: -o needs a file");
                        return 2;
                    }
                }
            }
            s if s.starts_with('-') => {
                ui::error(&format!("unknown option for 'fogu doc': {}\n  see 'fogu doc --help'", s));
                return 2;
            }
            _ => paths.push(args[i].clone()),
        }
        i += 1;
    }
    let files = match files_of(&paths) {
        Ok(f) => f,
        Err(e) => {
            ui::error(&e);
            return 1;
        }
    };
    let mut text = String::new();
    let mut documented = 0usize;
    for f in &files {
        match document(f) {
            Ok(Some(section)) => {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&section);
                documented += 1;
            }
            Ok(None) => {}
            Err(e) => {
                ui::error(&format!("{}: {}", f.display(), e));
                return 1;
            }
        }
    }
    if documented == 0 {
        ui::error("fogu doc: no file exports anything");
        return 1;
    }
    match out {
        Some(p) => {
            if let Err(e) = std::fs::write(&p, &text) {
                ui::error(&format!("{}: {}", p.display(), e));
                return 1;
            }
            println!("wrote {} ({} file(s))", p.display(), documented);
        }
        None => print!("{}", text),
    }
    0
}

fn skip_dir(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "node_modules" | "target" | "dist" | "fogu_modules" | "tests" | "test" | "examples" | "bench")
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if p.is_dir() {
            if !skip_dir(&name) {
                collect(&p, out);
            }
        } else if name.ends_with(".fg") && !name.ends_with(".test.fg") {
            out.push(p);
        }
    }
}

fn files_of(paths: &[String]) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    if paths.is_empty() {
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
        let entry = crate::pkg::find_root(&cwd)
            .and_then(|r| crate::pkg::Manifest::load(&r.join(crate::pkg::MANIFEST)).ok().and_then(|m| m.entry()).map(|e| r.join(e)))
            .filter(|p| p.is_file());
        match entry {
            Some(e) => out.push(e),
            None => collect(&cwd, &mut out),
        }
    }
    for p in paths {
        let path = PathBuf::from(p);
        if path.is_dir() {
            collect(&path, &mut out);
        } else if path.is_file() {
            out.push(path);
        } else {
            return Err(format!("{}: file or folder not found", p));
        }
    }
    if out.is_empty() {
        return Err("fogu doc: no .fg files found".into());
    }
    Ok(out)
}

/// The Markdown of one file, or `None` when it exports nothing.
fn document(file: &Path) -> Result<Option<String>, String> {
    let src = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    let program = crate::runtime::Lexer::new(&src).tokenize().and_then(|t| crate::runtime::Parser::new(t).parse_program())?;
    let lines: Vec<&str> = src.lines().collect();
    let mut items: Vec<String> = Vec::new();
    let mut line = 0u32;
    for s in &program {
        match s {
            Stmt::Line(n) => line = *n,
            Stmt::Export(e) => {
                if let Some(item) = export(e, &lines, line) {
                    items.push(item);
                }
            }
            _ => {}
        }
    }
    if items.is_empty() {
        return Ok(None);
    }
    // as the reader would write it: relative to the current folder
    // (both canonical too: macOS's /var is /private/var, so a path given one way and the folder the other still match)
    let shown = std::env::current_dir()
        .ok()
        .and_then(|c| {
            file.strip_prefix(&c).ok().map(Path::to_path_buf).or_else(|| {
                let (f, c) = (std::fs::canonicalize(file).ok()?, std::fs::canonicalize(&c).ok()?);
                f.strip_prefix(&c).ok().map(Path::to_path_buf)
            })
        })
        .unwrap_or_else(|| file.to_path_buf());
    let mut out = format!("# {}\n", shown.display().to_string().replace('\\', "/"));
    // the comment at the top of the file, when it is not the one of its first declaration
    let head = comment_block(&lines, 0);
    if !head.is_empty() {
        out.push('\n');
        out.push_str(&head);
        out.push('\n');
    }
    for item in items {
        out.push('\n');
        out.push_str(&item);
    }
    Ok(Some(out))
}

/// The `//` lines that start at line `at` (0-based) and go down.
fn comment_block(lines: &[&str], at: usize) -> String {
    let mut out = Vec::new();
    for l in lines.iter().skip(at) {
        match l.trim().strip_prefix("//") {
            Some(text) => out.push(text.strip_prefix(' ').unwrap_or(text).trim_end().to_string()),
            None => break,
        }
    }
    // the first blank line or declaration must follow: a comment glued to code is that code's
    let next = lines.get(at + out.len()).map(|l| l.trim()).unwrap_or("");
    if next.is_empty() {
        out.join("\n")
    } else {
        String::new()
    }
}

/// The `//` lines right above line `line` (1-based).
fn comment_above(lines: &[&str], line: u32) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = line as usize;
    while i >= 2 {
        match lines.get(i - 2).map(|l| l.trim()).and_then(|l| l.strip_prefix("//")) {
            Some(text) => out.push(text.strip_prefix(' ').unwrap_or(text).trim_end().to_string()),
            None => break,
        }
        i -= 1;
    }
    out.reverse();
    out.join("\n")
}

fn entry(heading: &str, signature: &str, comment: &str) -> String {
    let mut out = format!("## {}\n\n```fogu\n{}\n```\n", heading, signature);
    if !comment.is_empty() {
        out.push('\n');
        out.push_str(comment);
        out.push('\n');
    }
    out
}

fn export(e: &ExportKind, lines: &[&str], line: u32) -> Option<String> {
    let comment = comment_above(lines, line);
    Some(match e {
        ExportKind::Fn { name, params, body } => entry(&format!("fn {}", name), &format!("fn {}{}", name, signature(params, body)), &comment),
        ExportKind::Let { name, mutable, init, ty } => {
            if let Expr::Fn { params, body } = init {
                return Some(entry(&format!("fn {}", name), &format!("{} {} = {}{}", if *mutable { "let" } else { "const" }, name, "fn", signature(params, body)), &comment));
            }
            let kw = if *mutable { "let" } else { "const" };
            let ty = ty.as_ref().map(|t| format!(": {}", t)).unwrap_or_default();
            entry(&format!("{} {}", kw, name), &format!("{} {}{}{}", kw, name, ty, literal(init).map(|v| format!(" = {}", v)).unwrap_or_default()), &comment)
        }
        ExportKind::LetList { names, mutable, .. } => {
            let kw = if *mutable { "let" } else { "const" };
            entry(&format!("{} {}", kw, names.join(", ")), &format!("{} {}", kw, names.join(", ")), &comment)
        }
        ExportKind::Struct(d) => structure(d, &comment),
        ExportKind::Interface(d) => {
            let mut sig = format!("interface {} {{\n", d.name);
            for e in &d.embeds {
                sig.push_str(&format!("    embed {}\n", e));
            }
            for (f, t) in &d.fields {
                sig.push_str(&format!("    {}: {}\n", f, t));
            }
            for (m, n) in &d.methods {
                let params: Vec<String> = (0..*n).map(|i| format!("a{}", i + 1)).collect();
                sig.push_str(&format!("    {}({})\n", m, params.join(", ")));
            }
            sig.push('}');
            entry(&format!("interface {}", d.name), &sig, &comment)
        }
        ExportKind::DefaultDecl(s) => match &**s {
            Stmt::FnDecl { name, params, body } => entry(&format!("default fn {}", name), &format!("export default fn {}{}", name, signature(params, body)), &comment),
            Stmt::Struct(d) => structure(d, &comment),
            _ => return None,
        },
        ExportKind::Default(Expr::Fn { params, body }) => entry("default", &format!("export default fn{}", signature(params, body)), &comment),
        ExportKind::Default(_) => entry("default", "export default <value>", &comment),
        ExportKind::Names { names, from } => {
            let list: Vec<String> = names.iter().map(|(n, a)| if n == a { n.clone() } else { format!("{} as {}", n, a) }).collect();
            let from = from.as_ref().map(|f| format!(" from \"{}\"", f)).unwrap_or_default();
            // names of this module are documented where they are declared
            if from.is_empty() {
                return None;
            }
            entry(&format!("re-exports{}", from), &format!("export {{ {} }}{}", list.join(", "), from), &comment)
        }
        ExportKind::All { from, alias } => {
            let alias = alias.as_ref().map(|a| format!(" as {}", a)).unwrap_or_default();
            entry(&format!("re-exports from \"{}\"", from), &format!("export *{} from \"{}\"", alias, from), &comment)
        }
    })
}

fn structure(d: &StructDecl, comment: &str) -> String {
    let mut sig = format!("struct {} {{\n", d.name);
    for e in &d.embeds {
        sig.push_str(&format!("    embed {}\n", e));
    }
    for f in d.fields.iter().filter(|f| !f.name.starts_with('_')) {
        let default = f.default.as_ref().and_then(literal).map(|v| format!(" = {}", v)).unwrap_or_default();
        sig.push_str(&format!("    {}{}\n", f.name, default));
    }
    if let Some((params, body)) = &d.constructor {
        sig.push_str(&format!("    new{}\n", signature(params, body)));
    }
    for (name, params, body) in d.methods.iter().filter(|(n, _, _)| !n.starts_with('_')) {
        sig.push_str(&format!("    fn {}{}\n", name, signature(params, body)));
    }
    sig.push('}');
    entry(&format!("struct {}", d.name), &sig, comment)
}

/// `(a: int, b = 1, ...rest): T`, from the prologue the parser wrote at the
/// start of the body (`parse_param_list`, `parse_fn_tail`).
fn signature(params: &[String], body: &[Stmt]) -> String {
    let mut ret = None;
    let mut types: Vec<(&str, String)> = Vec::new();
    let mut defaults: Vec<(&str, Option<String>)> = Vec::new();
    for s in body {
        match s {
            Stmt::ReturnType(t) => ret = Some(t.to_string()),
            Stmt::Line(_) => {}
            Stmt::CheckType { name, ty } => types.push((name, ty.to_string())),
            Stmt::Expr(Expr::Assign { target, op: None, value }) => match (&**target, &**value) {
                (Expr::Ident(p), Expr::Logical { left, op: LogicalOp::Coalesce, right }) if matches!(&**left, Expr::Ident(q) if q == p) => {
                    defaults.push((&p.text, literal(right)));
                }
                _ => break,
            },
            _ => break,
        }
    }
    let parts: Vec<String> = params
        .iter()
        .map(|p| {
            let name = p.strip_prefix(REST_PREFIX).unwrap_or(p);
            let mut out = p.clone();
            if let Some((_, t)) = types.iter().find(|(n, _)| *n == name) {
                out.push_str(&format!(": {}", t));
            }
            if let Some((_, d)) = defaults.iter().find(|(n, _)| *n == name) {
                out.push_str(&format!(" = {}", d.as_deref().unwrap_or("…")));
            }
            out
        })
        .collect();
    format!("({}){}", parts.join(", "), ret.map(|r| format!(": {}", r)).unwrap_or_default())
}

/// A value as it is written, when it is a short literal.
fn literal(e: &Expr) -> Option<String> {
    Some(match e {
        Expr::Int(n) => n.to_string(),
        Expr::Float(f) => {
            let s = f.to_string();
            if s.contains('.') || s.contains('e') {
                s
            } else {
                format!("{}.0", s)
            }
        }
        Expr::Str(s) => format!("{:?}", &**s),
        Expr::Bool(b) => b.to_string(),
        Expr::Nil => "nil".into(),
        Expr::List(v) if v.is_empty() => "[]".into(),
        Expr::Map(v) if v.is_empty() => "{}".into(),
        Expr::List(v) if v.len() <= 6 => format!("[{}]", v.iter().map(literal).collect::<Option<Vec<_>>>()?.join(", ")),
        Expr::Unary { op: UnaryOp::Neg, right } => format!("-{}", literal(right)?),
        _ => return None,
    })
}
