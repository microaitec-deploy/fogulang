//! Readable diagnostics (spec §58): error code, position, source excerpt
//! with a marker and a suggestion when one is known.
//!
//! ```text
//! error[E0201]: division by zero
//!   --> main.fg:3:12
//!    |
//!  3 |     return a / b
//!    |     ^^^^^^^^^^^^
//!    = help: check the divisor before dividing
//! ```

use super::ui;

/// An error split into its parts.
#[derive(Debug, PartialEq)]
pub struct Diag {
    pub file: Option<String>,
    pub line: Option<u32>,
    pub col: Option<u32>,
    pub msg: String,
    /// `syntax`, `lexical`, `name`, `type` or `runtime`.
    pub kind: Option<&'static str>,
    pub help: Vec<String>,
    /// Context lines (`note: ...`), e.g. the `fg` task an error ended.
    pub notes: Vec<String>,
}

/// Splits the messages produced by the lexer, parser, resolver and
/// interpreter:
///
/// * `file: line L:C: syntax error: msg`
/// * `file: line L: name error: msg\n  help: ...`
/// * `file:L: runtime error: msg`
pub fn parse(err: &str) -> Diag {
    let mut lines = err.lines();
    let mut message = lines.next().unwrap_or("").trim_end().to_string();
    let mut help: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for l in lines {
        if let Some(h) = l.trim().strip_prefix("help:") {
            help.push(h.trim().to_string());
        } else if let Some(n) = l.trim().strip_prefix("note:") {
            notes.push(n.trim().to_string());
        } else if help.is_empty() && !l.trim().is_empty() {
            // a message of several lines (an OS error text with a line break, error("a\nb"))
            // is kept whole, on one line, instead of being cut at the first one
            message.push(' ');
            message.push_str(l.trim());
        }
    }
    let first = message.as_str();

    let mut d = Diag {
        file: None,
        line: None,
        col: None,
        msg: first.to_string(),
        kind: None,
        help,
        notes,
    };

    // runtime errors first: their message may itself contain ": line "
    if let Some(idx) = first.find(": runtime error: ") {
        let loc = &first[..idx];
        d.msg = first[idx + ": runtime error: ".len()..].to_string();
        d.kind = Some("runtime");
        match loc.rsplit_once(':') {
            Some((file, l)) if l.parse::<u32>().is_ok() => {
                d.file = real_file(file);
                d.line = l.parse().ok().filter(|&n| n > 0);
            }
            _ => d.file = real_file(loc),
        }
    } else if let Some(idx) = first.find(": line ") {
        // file: line L[:C]: <kind>: msg
        let file = &first[..idx];
        let rest = &first[idx + ": line ".len()..];
        let (pos, after) = rest.split_once(": ").unwrap_or((rest, ""));
        let mut nums = pos.split(':').map(|n| n.parse::<u32>().ok());
        d.line = nums.next().flatten();
        d.col = nums.next().flatten();
        (d.kind, d.msg) = split_kind(after);
        d.file = real_file(file);
    } else if let Some(rest) = first.strip_prefix("line ") {
        // without a file (e.g. an error inside a module that already has a prefix)
        let (pos, after) = rest.split_once(": ").unwrap_or((rest, ""));
        let mut nums = pos.split(':').map(|n| n.parse::<u32>().ok());
        d.line = nums.next().flatten();
        d.col = nums.next().flatten();
        (d.kind, d.msg) = split_kind(after);
    }
    d
}

/// `syntax error: msg` → (`syntax`, `msg`).
fn split_kind(s: &str) -> (Option<&'static str>, String) {
    for (prefix, kind) in [
        ("lexical error: ", "lexical"),
        ("syntax error: ", "syntax"),
        ("name error: ", "name"),
        ("type error: ", "type"),
    ] {
        if let Some(m) = s.strip_prefix(prefix) {
            return (Some(kind), m.to_string());
        }
    }
    (None, s.to_string())
}

/// The file of a message. `<eval>`, `<print>` and `<repl>` are kept (the
/// position is still shown) but have no source to quote.
fn real_file(f: &str) -> Option<String> {
    let f = f.trim();
    if f.is_empty() {
        None
    } else {
        Some(f.to_string())
    }
}

/// Code and suggestion for the known messages.
fn classify(msg: &str, kind: Option<&str>) -> (Option<&'static str>, Option<&'static str>) {
    const TABLE: &[(&str, &str, Option<&str>)] = &[
        ("used before its declaration", "E0101", None),
        ("is not defined", "E0100", None),
        ("is already declared in this scope", "E0102", Some("use another name, or a { } block to create a new scope")),
        ("const binding", "E0103", Some("declare it with 'let' if the value has to change")),
        ("is private", "E0104", Some("names starting with '_' are only accessible in the module where they are declared")),
        ("integer overflow", "E0200", Some("ints are 64-bit; use float for larger values")),
        ("division by zero", "E0201", Some("check the divisor before dividing")),
        ("out of bounds", "E0202", Some("use len(...) to check the length, or negative indices from the end")),
        ("non-exhaustive match", "E0203", Some("add a '_ => ...' arm for the remaining values")),
        ("is not callable", "E0204", None),
        ("stack overflow", "E0205", Some("the recursion is too deep; use a loop")),
        ("'defer' outside a function", "E0002", Some("'defer' runs a call when its function returns: at the top level, call it where it should run")),
        ("outside a function", "E0206", Some("'?' returns the error to the caller; at the top level handle it with 'const [v, err] = ...'")),
        ("type mismatch", "E0207", Some("the value does not match the type annotation")),
        ("unknown type", "E0208", None),
        ("has no error", "E0206", None),
        ("arguments, got", "E0209", Some("check the number of arguments the function takes")),
        ("operator not applicable", "E0210", Some("convert one side first, e.g. str(n) or int(s)")),
        ("operator '-' not applicable", "E0210", None),
        ("operator '~' not applicable", "E0210", None),
        ("operator '!' not applicable", "E0210", None),
        ("negative shift count", "E0211", Some("shift by 0 or more bits")),
        ("negative integer exponent", "E0211", Some("an int raised to a negative power is a fraction: use a float base")),
        ("cannot convert the float to int", "E0211", Some("check math.isNaN(x) / math.isFinite(x) first")),
        ("does not exist on", "E0212", Some("declare the field in the struct (fields cannot be added to an instance)")),
        ("cannot compare", "E0210", Some("only numbers, strings and durations can be ordered")),
        ("deadlock", "E0300", Some("some channel never receives or sends; use close(), a buffer, or select with default/timeout")),
    ];
    for (needle, code, help) in TABLE {
        if msg.contains(needle) {
            return (Some(code), *help);
        }
    }
    match kind {
        Some("lexical") => (Some("E0001"), None),
        Some("syntax") => (Some("E0002"), None),
        _ => (None, None),
    }
}

/// Position (start, length) to underline in a line of code.
fn underline(src_line: &str, col: Option<u32>, msg: &str) -> (usize, usize) {
    let chars: Vec<char> = src_line.chars().collect();
    if let Some(c) = col {
        let start = (c as usize).saturating_sub(1).min(chars.len());
        let len = chars[start..]
            .iter()
            .take_while(|c| c.is_alphanumeric() || **c == '_')
            .count()
            .max(1);
        return (start, len);
    }
    // without a column, only the code is marked: never the text of a `//` comment
    let code_len = code_end(&chars);
    let chars = &chars[..code_len];
    // quoted name in the message (e.g. variable 'x') present in the line
    if let Some(name) = msg.split('\'').nth(1).filter(|n| !n.is_empty()) {
        let name: Vec<char> = name.chars().collect();
        let is_word = |c: &char| c.is_alphanumeric() || *c == '_';
        // only as a whole word: `n` must not match inside `print`
        for start in 0..(chars.len() + 1).saturating_sub(name.len()) {
            let end = start + name.len();
            if chars[start..end] == name[..]
                && (start == 0 || !is_word(&chars[start - 1]))
                && (end == chars.len() || !is_word(&chars[end]))
            {
                return (start, name.len());
            }
        }
    }
    let start = chars.iter().take_while(|c| c.is_whitespace()).count();
    let end = chars.len() - chars.iter().rev().take_while(|c| c.is_whitespace()).count();
    (start, end.saturating_sub(start).max(1))
}

/// Where a trailing `//` comment starts (outside string literals), or the line's length.
fn code_end(chars: &[char]) -> usize {
    let mut quote: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match quote {
            Some(_) if c == '\\' => i += 1,
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' || c == '`' => quote = Some(c),
            None if c == '/' && chars.get(i + 1) == Some(&'/') => return i,
            None => {}
        }
        i += 1;
    }
    chars.len()
}

/// Code and help of a warning of the resolver (`line N: msg`).
fn classify_warning(msg: &str) -> (&'static str, Option<&'static str>) {
    const TABLE: &[(&str, &str, Option<&str>)] = &[
        ("unused variable", "W0001", None),
        ("unused import", "W0002", Some("remove the import, or prefix its name with '_'")),
        ("unreachable code", "W0003", Some("remove it, or move it before the statement that ends the block")),
        ("shadows the one declared", "W0004", Some("rename one of them (or prefix it with '_' to silence this)")),
        ("unreachable match arm", "W0006", Some("move the catch-all arm to the end, or remove the arms after it")),
        ("destructuring a list", "W0005", Some("index the list (xs[0], xs[1]), or return the values as a tuple: return a, b")),
        ("is changed:", "W0007", Some("declare it with 'let', or change a copy; a const is not to be changed, nor what it holds")),
    ];
    for (needle, code, help) in TABLE {
        if msg.contains(needle) {
            return (code, *help);
        }
    }
    ("W0000", None)
}

/// A diagnostic with every part resolved (`fogu check --json`).
#[derive(Debug, PartialEq)]
pub struct Finding {
    pub file: Option<String>,
    pub line: Option<u32>,
    pub col: Option<u32>,
    /// `error` or `warning`.
    pub severity: &'static str,
    pub code: Option<&'static str>,
    pub msg: String,
    pub help: Vec<String>,
}

/// Splits an error (`warning == false`) or a warning prefixed with its file
/// (`file: line N: msg`), finding the column in the source when the message
/// has none.
pub fn finding(text: &str, warning: bool) -> Finding {
    let d = parse(text);
    let (code, known_help) = if warning {
        let (c, h) = classify_warning(&d.msg);
        (Some(c), h)
    } else {
        classify(&d.msg, d.kind)
    };
    let mut help = d.help.clone();
    if help.is_empty() {
        help.extend(known_help.map(str::to_string));
    }
    let col = d.col.or_else(|| {
        let src = source_line(d.file.as_deref()?, d.line?)?;
        Some(underline(&src, None, &d.msg).0 as u32 + 1)
    });
    Finding {
        file: d.file,
        line: d.line,
        col,
        severity: if warning { "warning" } else { "error" },
        code,
        msg: d.msg,
        help,
    }
}

/// Line `line` (1-based) of a file, tabs expanded.
fn source_line(file: &str, line: u32) -> Option<String> {
    std::fs::read_to_string(file)
        .ok()?
        .lines()
        .nth((line as usize).checked_sub(1)?)
        .map(|s| s.replace('\t', "    "))
}

/// A warning of the resolver, prefixed with its file (`file: line N: msg`),
/// in the same layout as an error. Written to stdout.
pub fn render_warning(text: &str) -> String {
    let f = finding(text, true);
    let head = format!("warning[{}]:", f.code.unwrap_or("W0000"));
    let mut out = format!("{} {}", ui::yellow(&head), ui::bold(&f.msg));
    if let Some(file) = &f.file {
        let pos = match f.line {
            Some(l) => format!("{}:{}", file, l),
            None => file.clone(),
        };
        out.push_str(&format!("\n  {} {}", ui::cyan("-->"), pos));
    }
    for h in f.help {
        out.push_str(&format!("\n   {} {}", ui::cyan("= help:"), h));
    }
    out
}

/// Full message, ready to write to stderr.
pub fn render(err: &str) -> String {
    let d = parse(err);
    let (code, known_help) = classify(&d.msg, d.kind);
    let head = match code {
        Some(c) => format!("error[{}]", c),
        None => "error".to_string(),
    };
    let mut out = format!("{} {}", ui::red_err(&format!("{}:", head)), ui::bold_err(&d.msg));

    if let Some(file) = &d.file {
        let pos = match (d.line, d.col) {
            (Some(l), Some(c)) => format!("{}:{}:{}", file, l, c),
            (Some(l), None) => format!("{}:{}", file, l),
            _ => file.clone(),
        };
        out.push_str(&format!("\n  {} {}", ui::cyan_err("-->"), pos));

        let src_line = d.line.filter(|_| !file.starts_with('<')).and_then(|l| source_line(file, l));
        if let (Some(l), Some(src)) = (d.line, src_line) {
            let num = l.to_string();
            let pad = " ".repeat(num.len());
            let (start, len) = underline(&src, d.col, &d.msg);
            out.push_str(&format!("\n {} {}", pad, ui::cyan_err("|")));
            out.push_str(&format!("\n {} {} {}", ui::cyan_err(&num), ui::cyan_err("|"), src));
            out.push_str(&format!(
                "\n {} {} {}{}",
                pad,
                ui::cyan_err("|"),
                " ".repeat(start),
                ui::red_err(&"^".repeat(len))
            ));
        }
    }

    let mut helps = d.help.clone();
    if helps.is_empty() {
        helps.extend(known_help.map(str::to_string));
    }
    for h in helps {
        out.push_str(&format!("\n   {} {}", ui::cyan_err("= help:"), h));
    }
    for n in &d.notes {
        out.push_str(&format!("\n   {} {}", ui::cyan_err("= note:"), n));
    }
    out
}

/// Shows the error that ended an `fg` task (installed as the scheduler's
/// reporter): the same diagnostic as an error of the main program.
pub fn report_task_error(err: &str) {
    eprintln!("{}", render(err));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_syntax_error() {
        let d = parse("main.fg: line 3:7: syntax error: expected ')'");
        assert_eq!(d.file.as_deref(), Some("main.fg"));
        assert_eq!((d.line, d.col), (Some(3), Some(7)));
        assert_eq!(d.msg, "expected ')'");
        assert_eq!(d.kind, Some("syntax"));
    }

    #[test]
    fn splits_a_runtime_error_with_help() {
        let d = parse("a\\b.fg:12: runtime error: division by zero");
        assert_eq!(d.file.as_deref(), Some("a\\b.fg"));
        assert_eq!(d.line, Some(12));
        assert_eq!(d.msg, "division by zero");
        let d = parse("x.fg: line 2: name error: variable 'y' is not defined\n  help: did you mean 'z'?");
        assert_eq!(d.help, vec!["did you mean 'z'?".to_string()]);
    }

    #[test]
    fn underlines_the_quoted_name() {
        assert_eq!(underline("print(usr.name)", None, "variable 'usr' is not defined"), (6, 3));
        assert_eq!(underline("  return a / b", None, "division by zero"), (2, 12));
        assert_eq!(underline("let x = (1 +", Some(9), ""), (8, 1));
        assert_eq!(underline("print(n.x)", None, "parameter 'n' expects"), (6, 1));
        // a name that is only in the comment is not underlined there
        assert_eq!(underline("print(total + \"a\")   // 'int' with 'str'", None, "operator not applicable between 'int' and 'str'"), (0, 18));
        assert_eq!(underline("print(\"// not a comment\", x)", None, "variable 'x' is not defined"), (26, 1));
    }

    #[test]
    fn classifies_the_static_type_errors_and_warnings() {
        let f = finding("x.fg: line 2: type error: operator not applicable between 'int' and 'str'", false);
        assert_eq!((f.code, f.line, f.severity), (Some("E0210"), Some(2), "error"));
        let f = finding("x.fg: line 1: type error: native function 'len' expects 1 arguments, got 3", false);
        assert_eq!(f.code, Some("E0209"));
        let f = finding("x.fg: line 4: unused import 'json'", true);
        assert_eq!((f.code, f.severity, f.msg.as_str()), (Some("W0002"), "warning", "unused import 'json'"));
        assert_eq!(f.file.as_deref(), Some("x.fg"));
    }
}
