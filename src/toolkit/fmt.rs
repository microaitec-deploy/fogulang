//! `fogu fmt` — formats `.fg` files in a single style (no configuration).
//!
//! The formatter works on tokens and keeps the program's line breaks:
//! indentation is 4 spaces per open `{ [ (`, spacing around commas, colons,
//! binary operators and braces is normalized, runs of blank lines become
//! one, trailing whitespace goes away. Strings, templates and comments are
//! kept exactly.
//!
//! Safety net: the formatted text is tokenized again with the real lexer and
//! must give the same tokens (and the same tokens starting a line) and the
//! same comments; otherwise the file is left untouched.
//!
//! ```text
//! fogu fmt                 every .fg file under the current folder
//! fogu fmt src main.fg     the given files and folders
//! fogu fmt --check         lists the files that are not formatted (exit 1)
//! fogu fmt -               formats stdin to stdout
//! ```

use std::path::{Path, PathBuf};

use super::ui;
use crate::runtime::token::{Spanned, Token, TplPart};
use crate::runtime::Lexer;

const KEYWORDS: &[&str] = &[
    "let", "const", "fn", "return", "if", "else", "while", "for", "in", "break", "continue", "true", "false", "nil",
    "import", "export", "from", "as", "struct", "interface", "embed", "match", "case", "default", "fg", "chan",
    "select",
];

/// Operators, longest first.
const OPS: &[&str] = &[
    "...", "**=", "<<=", ">>=", "==", "!=", "<=", ">=", "&&", "||", "=>", "??", "?.", "..", "**", "+=", "-=", "*=",
    "/=", "%=", "&=", "|=", "^=", "<-", "->", "<<", ">>", "::", "+", "-", "*", "/", "%", "=", "<", ">", "!", "?", ".", ",", ":", ";",
    "(", ")", "[", "]", "{", "}", "&", "|", "^", "~", "@", "#", "$",
];

/// Binary operators that get a space on both sides.
const BINARY: &[&str] = &[
    "=", "==", "!=", "<=", ">=", "&&", "||", "=>", "??", "**", "+=", "-=", "*=", "/=", "%=", "**=", "*", "/", "%",
    "<<", ">>", "<<=", ">>=", "&=", "|=", "^=", "|", "&", "^", "->",
];

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Word,    // identifier or keyword
    Number,  // 1, 2.5, 0xff, 500ms
    Str,     // "…", '…', `…` (verbatim)
    Comment, // // … or /* … */ (verbatim)
    Op,
    Newline,
}

#[derive(Clone, Debug)]
struct Piece {
    kind: Kind,
    text: String,
    /// whitespace before it in the source (on the same line)
    space_before: bool,
    /// how much whitespace (to keep the alignment of trailing comments)
    gap: usize,
}

fn scan(src: &str) -> Vec<Piece> {
    let c: Vec<char> = src.chars().collect();
    let mut out: Vec<Piece> = Vec::new();
    let mut i = 0;
    let mut space = false;
    let mut gap = 0usize;
    let push = |out: &mut Vec<Piece>, kind: Kind, text: String, space: &mut bool, gap: &mut usize| {
        out.push(Piece { kind, text, space_before: *space, gap: *gap });
        *space = false;
        *gap = 0;
    };
    while i < c.len() {
        let ch = c[i];
        // a lone CR and U+2028/2029 end a line for the lexer too (CR LF is one break)
        let lone_cr = ch == '\r' && c.get(i + 1) != Some(&'\n');
        if ch == '\n' || lone_cr || ch == '\u{2028}' || ch == '\u{2029}' {
            push(&mut out, Kind::Newline, "\n".into(), &mut space, &mut gap);
            i += 1;
            continue;
        }
        if ch == ' ' || ch == '\t' || ch == '\r' || ch == '\u{feff}' {
            space = true;
            if ch == ' ' || ch == '\t' {
                gap += 1;
            }
            i += 1;
            continue;
        }
        let start = i;
        if ch == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && !matches!(c[i], '\n' | '\r' | '\u{2028}' | '\u{2029}') {
                i += 1;
            }
            let text: String = c[start..i].iter().collect();
            push(&mut out, Kind::Comment, text.trim_end().to_string(), &mut space, &mut gap);
            continue;
        }
        if ch == '/' && c.get(i + 1) == Some(&'*') {
            i += 2;
            while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) {
                i += 1;
            }
            i = (i + 2).min(c.len());
            push(&mut out, Kind::Comment, c[start..i].iter().collect(), &mut space, &mut gap);
            continue;
        }
        if ch == '"' || ch == '\'' {
            i += 1;
            while i < c.len() && c[i] != ch {
                if c[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(c.len());
            push(&mut out, Kind::Str, c[start..i].iter().collect(), &mut space, &mut gap);
            continue;
        }
        if ch == '`' {
            // a template: `${…}` may hold strings, templates and braces
            i += 1;
            let mut depth = 0usize;
            let mut stack: Vec<char> = Vec::new();
            while i < c.len() {
                if let Some(&q) = stack.last() {
                    if c[i] == '\\' {
                        i += 2;
                        continue;
                    }
                    if c[i] == q {
                        stack.pop();
                    }
                    i += 1;
                    continue;
                }
                if depth == 0 {
                    if c[i] == '\\' {
                        i += 2;
                        continue;
                    }
                    if c[i] == '`' {
                        break;
                    }
                    if c[i] == '$' && c.get(i + 1) == Some(&'{') {
                        depth = 1;
                        i += 2;
                        continue;
                    }
                    i += 1;
                    continue;
                }
                match c[i] {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    '"' | '\'' | '`' => stack.push(c[i]),
                    _ => {}
                }
                i += 1;
            }
            i = (i + 1).min(c.len());
            push(&mut out, Kind::Str, c[start..i].iter().collect(), &mut space, &mut gap);
            continue;
        }
        if ch.is_ascii_digit() {
            let hex = ch == '0' && matches!(c.get(i + 1), Some('x' | 'X' | 'b' | 'B'));
            while i < c.len()
                && (c[i].is_ascii_alphanumeric()
                    || c[i] == '_'
                    || (c[i] == '.' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit()))
                    // the sign of an exponent: 2.5e-1
                    || (!hex && matches!(c[i], '+' | '-') && matches!(c[i - 1], 'e' | 'E') && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())))
            {
                i += 1;
            }
            push(&mut out, Kind::Number, c[start..i].iter().collect(), &mut space, &mut gap);
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            push(&mut out, Kind::Word, c[start..i].iter().collect(), &mut space, &mut gap);
            continue;
        }
        let rest: String = c[i..(i + 3).min(c.len())].iter().collect();
        let op = OPS.iter().find(|o| rest.starts_with(**o)).map(|o| o.to_string()).unwrap_or_else(|| ch.to_string());
        i += op.chars().count();
        push(&mut out, Kind::Op, op, &mut space, &mut gap);
    }
    out
}

fn is_keyword(p: &Piece) -> bool {
    p.kind == Kind::Word && KEYWORDS.contains(&p.text.as_str())
}

/// Ends an operand: after it, `-` is binary, `(` is a call, `[` an index.
fn ends_value(p: &Piece) -> bool {
    match p.kind {
        Kind::Word => !is_keyword(p) || matches!(p.text.as_str(), "true" | "false" | "nil"),
        Kind::Number | Kind::Str => true,
        Kind::Op => matches!(p.text.as_str(), ")" | "]" | "}" | "?"),
        _ => false,
    }
}

/// Is there a space between `prev` and `cur` (both on the same line)?
fn spaced(prev: &Piece, cur: &Piece, prev2: Option<&Piece>) -> bool {
    let (p, t) = (prev.text.as_str(), cur.text.as_str());
    if cur.kind == Kind::Comment {
        return true;
    }
    // what never has a space before
    if cur.kind == Kind::Op && matches!(t, "," | ";" | ")" | "]" | "." | "?." | "..") {
        return false;
    }
    // `c ? a : b` is written with spaces, the postfix `?` and the `:` of maps,
    // types and `case` without: what the author wrote before them is kept
    if cur.kind == Kind::Op && t == ":" {
        return cur.space_before;
    }
    if cur.kind == Kind::Op && t == "?" && ends_value(prev) {
        return cur.space_before;
    }
    // what never has a space after
    if prev.kind == Kind::Op && matches!(p, "(" | "[" | "." | "?." | ".." | "...") {
        return false;
    }
    if prev.kind == Kind::Op && matches!(p, "!" | "~") {
        return false;
    }
    // unary minus/plus: after an operator, a keyword or the line start
    if prev.kind == Kind::Op && matches!(p, "-" | "+") && !prev2.is_some_and(ends_value) {
        return false;
    }
    // what always has a space after
    if prev.kind == Kind::Op && matches!(p, "," | ":" | ";") {
        return true;
    }
    // braces: `{ x }`, but `{}`
    if prev.kind == Kind::Op && p == "{" {
        return t != "}";
    }
    if cur.kind == Kind::Op && t == "}" {
        return true;
    }
    if cur.kind == Kind::Op && t == "{" {
        return !(prev.kind == Kind::Op && matches!(p, "(" | "[" | "$"));
    }
    // `>>` shifts, but it also closes two type argument lists (`list<list<int>>`):
    // written without a space before it, it stays that way (like `<` and `>`)
    if cur.kind == Kind::Op && t == ">>" && !cur.space_before {
        return false;
    }
    if prev.kind == Kind::Op && p == ">>" && !prev.space_before && !(cur.kind == Kind::Op && BINARY.contains(&t)) {
        return cur.space_before;
    }
    // binary operators
    if cur.kind == Kind::Op && (BINARY.contains(&t) || (matches!(t, "-" | "+") && ends_value(prev))) {
        return true;
    }
    if prev.kind == Kind::Op && (BINARY.contains(&p) || matches!(p, "-" | "+")) {
        return true;
    }
    // calls and indexes stick to their operand; `fn(` too
    if cur.kind == Kind::Op && matches!(t, "(" | "[") {
        if ends_value(prev) || (prev.kind == Kind::Word && p == "fn") {
            return false;
        }
        if is_keyword(prev) {
            return true;
        }
    }
    // words, numbers and strings next to each other
    if matches!(prev.kind, Kind::Word | Kind::Number | Kind::Str) && matches!(cur.kind, Kind::Word | Kind::Number | Kind::Str) {
        return true;
    }
    // anything else (`<`, `>`, `<-`, `@`…): keep what the author wrote
    cur.space_before
}

/// Formats a source text.
pub fn format_source(src: &str) -> String {
    let pieces = scan(src);
    let mut lines: Vec<Vec<Piece>> = vec![Vec::new()];
    for p in pieces {
        if p.kind == Kind::Newline {
            lines.push(Vec::new());
        } else {
            lines.last_mut().unwrap().push(p);
        }
    }
    let mut out = String::new();
    // indentation of the line where each open bracket was opened
    let mut open: Vec<usize> = Vec::new();
    let mut blank_run = 0;
    let mut wrote_any = false;
    // the previous line ended with a binary operator
    let mut pending = false;
    for line in &lines {
        if line.is_empty() {
            blank_run += 1;
            continue;
        }
        // one level inside the innermost open bracket; a line that starts by
        // closing goes back to the level of the line that opened it
        let leading_close = line
            .iter()
            .take_while(|p| p.kind == Kind::Op && matches!(p.text.as_str(), "}" | "]" | ")"))
            .count();
        let base = if leading_close > 0 {
            let at = open.len().saturating_sub(leading_close);
            open.get(at).copied().unwrap_or(0)
        } else {
            open.last().map_or(0, |level| level + 1)
        };
        // the rest of an expression goes one level in: a line that starts with `.` or a
        // binary operator (a leading `-` is a new statement: unary), or follows a line
        // that ends with one
        let leads = line[0].kind == Kind::Op && (matches!(line[0].text.as_str(), "." | "?." | "+") || BINARY.contains(&line[0].text.as_str()));
        let continuation = leads || std::mem::take(&mut pending);
        let indent = base + usize::from(continuation);
        pending = line.iter().rev().find(|p| p.kind != Kind::Comment).is_some_and(|last| {
            last.kind == Kind::Op && (matches!(last.text.as_str(), "+" | "-") || BINARY.contains(&last.text.as_str()))
        });
        if wrote_any && blank_run > 0 {
            out.push('\n');
        }
        blank_run = 0;
        // a multi-line comment or template is one piece: its inner lines are kept
        out.push_str(&"    ".repeat(indent));
        for (i, p) in line.iter().enumerate() {
            if i > 0 && p.kind == Kind::Comment {
                // a trailing comment keeps its alignment (at least one space)
                out.push_str(&" ".repeat(p.gap.max(1)));
            } else if i > 0 && spaced(&line[i - 1], p, if i > 1 { Some(&line[i - 2]) } else { None }) {
                out.push(' ');
            } else if i == 1 && line[0].kind == Kind::Op && line[0].text == "+" && p.kind != Kind::Op {
                // a `+` that starts a line continues the one before: binary, never a sign
                out.push(' ');
            }
            out.push_str(&p.text);
            if p.kind == Kind::Op {
                match p.text.as_str() {
                    "{" | "[" | "(" => open.push(indent),
                    "}" | "]" | ")" => {
                        open.pop();
                    }
                    _ => {}
                }
            }
        }
        out.push('\n');
        wrote_any = true;
    }
    out
}

// ---------------------------------------------------------------------
// Verification
// ---------------------------------------------------------------------

fn strip_tok(t: &Token) -> Token {
    match t {
        Token::Template(parts) => Token::Template(
            parts
                .iter()
                .map(|p| match p {
                    TplPart::Code(toks) => TplPart::Code(toks.iter().map(|s| Spanned { tok: strip_tok(&s.tok), line: 0, col: 0 }).collect()),
                    other => other.clone(),
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Tokens with "starts a line" flags — what the parser may depend on.
fn shape(src: &str) -> Result<Vec<(Token, bool)>, String> {
    let toks = Lexer::new(src).tokenize()?;
    let mut prev_line = 0;
    Ok(toks
        .iter()
        .filter(|s| s.tok != Token::Eof)
        .map(|s| {
            let new_line = s.line != prev_line;
            prev_line = s.line;
            (strip_tok(&s.tok), new_line)
        })
        .collect())
}

fn comments(src: &str) -> Vec<String> {
    scan(src).into_iter().filter(|p| p.kind == Kind::Comment).map(|p| p.text).collect()
}

/// The formatted text, or why the file was left alone.
pub fn format_checked(src: &str) -> Result<String, String> {
    let before = shape(src).map_err(|e| format!("syntax error: {}", e))?;
    // the lexer alone accepted `let a =`: code that does not parse is left as it is
    {
        let tokens = crate::runtime::lexer::Lexer::new(src).tokenize().map_err(|e| format!("syntax error: {}", e))?;
        crate::runtime::parser::Parser::new(tokens).parse_program().map_err(|e| format!("syntax error: {}", e))?;
    }
    let out = format_source(src);
    let after = shape(&out).map_err(|e| format!("internal error (please report): the formatted text does not parse: {}", e))?;
    if before != after || comments(src) != comments(&out) {
        let at = before.iter().zip(&after).position(|(a, b)| a != b).unwrap_or(before.len().min(after.len()));
        let show = |v: &[(Token, bool)]| v.get(at).map(|(t, nl)| format!("{:?}{}", t, if *nl { " (new line)" } else { "" })).unwrap_or_else(|| "end".into());
        return Err(format!(
            "internal error (please report): formatting would change the program at token #{} ({} -> {}); file left as is",
            at,
            show(&before),
            show(&after)
        ));
    }
    Ok(out)
}

// ---------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------

fn collect(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        let Ok(rd) = std::fs::read_dir(path) else { return };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if p.is_dir() && (name.starts_with('.') || matches!(name.as_str(), "target" | "dist" | "node_modules" | "fogu_modules")) {
                continue;
            }
            collect(&p, out);
        }
    } else if path.extension().is_some_and(|e| e == "fg") {
        out.push(path.to_path_buf());
    }
}

const HELP: &str = "fogu fmt [--check] [files or folders | -]

Formats .fg files in place (every .fg file under the current folder by default).
  --check     list the files that need formatting and exit with 1, write nothing
  -           format stdin to stdout
  -h, --help  show this help";

pub fn fmt(args: &[String]) -> i32 {
    let mut check = false;
    let mut targets: Vec<&String> = Vec::new();
    for a in args {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{}", HELP);
                return 0;
            }
            "--check" => check = true,
            // an unknown option (a typo like --chek) must not rewrite the files
            s if s.starts_with('-') && s != "-" => {
                ui::error(&format!("unknown option for 'fogu fmt': {}\n  see 'fogu fmt --help'", s));
                return 2;
            }
            _ => targets.push(a),
        }
    }
    if targets.iter().any(|t| t.as_str() == "-") {
        use std::io::Read;
        let mut src = String::new();
        if std::io::stdin().read_to_string(&mut src).is_err() {
            ui::error("cannot read stdin");
            return 1;
        }
        return match format_checked(&src) {
            Ok(out) => {
                print!("{}", out);
                0
            }
            Err(e) => {
                ui::error(&e);
                1
            }
        };
    }
    let mut files = Vec::new();
    if targets.is_empty() {
        collect(Path::new("."), &mut files);
    } else {
        for t in &targets {
            let p = Path::new(t.as_str());
            if !p.exists() {
                ui::error(&format!("{}: no such file or folder", t));
                return 1;
            }
            collect(p, &mut files);
        }
    }
    let (mut changed, mut failed) = (0, 0);
    for f in &files {
        let shown = f.to_string_lossy().replace('\\', "/");
        let shown = shown.strip_prefix("./").unwrap_or(&shown).to_string();
        let raw = match std::fs::read_to_string(f) {
            Ok(s) => s,
            Err(e) => {
                ui::error(&format!("{}: {}", shown, e));
                failed += 1;
                continue;
            }
        };
        // keep the file's line endings
        let crlf = raw.contains("\r\n");
        let src = raw.replace("\r\n", "\n");
        match format_checked(&src) {
            Ok(out) => {
                if out == src {
                    continue;
                }
                changed += 1;
                if check {
                    println!("{}", shown);
                } else {
                    let data = if crlf { out.replace('\n', "\r\n") } else { out };
                    if let Err(e) = std::fs::write(f, data) {
                        ui::error(&format!("{}: {}", shown, e));
                        failed += 1;
                        continue;
                    }
                    println!("{} {}", ui::green("formatted"), shown);
                }
            }
            Err(e) => {
                ui::error(&format!("{}: {}", shown, e));
                failed += 1;
            }
        }
    }
    // a file that could not be read or parsed is neither formatted nor "already formatted"
    let failed_note = if failed > 0 { format!(", {} failed", failed) } else { String::new() };
    if check {
        if changed > 0 {
            println!("{}", ui::dim(&format!("{} of {} file(s) need formatting{}", changed, files.len(), failed_note)));
            return 1;
        }
        println!("{}", ui::dim(&format!("{} file(s) already formatted{}", files.len() - failed, failed_note)));
    } else if changed == 0 {
        println!("{}", ui::dim(&format!("{} file(s) already formatted{}", files.len() - failed, failed_note)));
    }
    i32::from(failed > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(s: &str) -> String {
        format_checked(s).unwrap()
    }

    #[test]
    fn spacing() {
        assert_eq!(f("let x=1+2*3\n"), "let x = 1 + 2 * 3\n");
        assert_eq!(f("print( a ,b )\n"), "print(a, b)\n");
        assert_eq!(f("const m={a:1,b:[1,2]}\n"), "const m = { a: 1, b: [1, 2] }\n");
        assert_eq!(f("const e = {}\nconst n = -1\nconst d = a - -b\n"), "const e = {}\nconst n = -1\nconst d = a - -b\n");
        assert_eq!(f("const r = f(x)?.y ?? 0\nfor i in 0..10 { g(i) }\n"), "const r = f(x)?.y ?? 0\nfor i in 0..10 { g(i) }\n");
        assert_eq!(f("const g = (a, b) => a+b\nconst h = fn(x) { return !x }\n"), "const g = (a, b) => a + b\nconst h = fn(x) { return !x }\n");
        // the conditional keeps its spaces; the postfix `?` and `:` of maps stay tight
        assert_eq!(f("const k = n > 10 ? \"big\" : f(x)?\n"), "const k = n > 10 ? \"big\" : f(x)?\n");
        assert_eq!(f("const v, err = g()\ndefer wg.done()\n"), "const v, err = g()\ndefer wg.done()\n");
    }

    #[test]
    fn continuation_lines_are_indented() {
        let src = "const total = 1 +\n    2 +\n    3\n\nfn compute(a, b) {\n    let result = a\n        + b\n        * 2\n    return result\n}\n";
        let want = "const total = 1 +\n    2 +\n    3\n\nfn compute(a, b) {\n    let result = a\n        + b\n        * 2\n    return result\n}\n";
        assert_eq!(format_source(src), want);
        // idempotent, and a leading `-` is a statement of its own
        assert_eq!(format_source(want), want);
        assert_eq!(format_source("let x = 1\n-2\n"), "let x = 1\n-2\n");
        assert_eq!(format_source("let ok = a &&\nb\nprint(ok)\n"), "let ok = a &&\n    b\nprint(ok)\n");
    }

    #[test]
    fn indentation_and_blank_lines() {
        let src = "fn f(x) {\nif x {\n  return [\n1,\n2,\n  ]\n}\n\n\n\n  return nil   \n}\n\n\n";
        assert_eq!(f(src), "fn f(x) {\n    if x {\n        return [\n            1,\n            2,\n        ]\n    }\n\n    return nil\n}\n");
        assert_eq!(f("app\n.get(\"/\")\n.listen(80)\n"), "app\n    .get(\"/\")\n    .listen(80)\n");
        // two brackets opened on one line indent once
        assert_eq!(
            f("app.get(\"/\", fn(ctx) {\nreturn web.json({\nok: true\n})\n})\n"),
            "app.get(\"/\", fn(ctx) {\n    return web.json({\n        ok: true\n    })\n})\n"
        );
    }

    #[test]
    fn strings_and_comments_are_kept() {
        let src = "const s = \"a  ,b\"   // keep  this\nconst t = `x ${ a+b } y`\n/* block\n   comment */\n";
        assert_eq!(f(src), "const s = \"a  ,b\"   // keep  this\nconst t = `x ${ a+b } y`\n/* block\n   comment */\n");
        assert_eq!(f(&f(src)), f(src));
    }

    #[test]
    fn lone_cr_and_unicode_separators_end_lines() {
        // the lexer ends lines there too: the formatter must agree with it
        assert_eq!(f("let   x = 1\rprint( x )\r"), "let x = 1\nprint(x)\n");
        assert_eq!(f("let x = 1 // c\rprint(x)\u{2028}print(x)\u{2029}"), "let x = 1 // c\nprint(x)\nprint(x)\n");
    }
}
