//! Conformance suite (spec §70).
//!
//! Each `tests/spec/<name>.fg` runs four times — with `--no-jit`, with the JIT,
//! on the bytecode VM (`--engine=vm`) and with the JIT asking FIR first
//! (`FOGU_FIR=1`) — and every run must produce:
//!
//! * `<name>.out` — the expected stdout (required);
//! * `<name>.err` — if present, the program must fail and stderr must
//!   contain every non-empty line of this file.
//!
//! Files starting with `_` are helper modules (not tests).
//! Data files with `.tmp.` in their name are deleted after each test.
//!
//! The run with FIR also feeds the parity check (`check_parity`): what this JIT
//! still compiles from the AST may only shrink (`tests/fir_parity.txt`).
//!
//! `FOGU_BLESS=1 cargo test` (re)writes the `.out` files from the output
//! with `--no-jit` (the interpreter is the semantic reference).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn spec_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("spec")
}

struct Run {
    ok: bool,
    stdout: String,
    stderr: String,
}

/// `fir`: with `FOGU_FIR=1`, the JIT asks FIR first (`crates/fogu-fir`).
fn run(file: &Path, jit: bool, vm: bool, fir: bool) -> Run {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fogu"));
    if !jit {
        cmd.arg("--no-jit");
    }
    if vm {
        cmd.arg("--engine=vm");
    }
    if fir {
        // (with what each compiler took, and why FIR left a unit: the parity check reads it)
        // and with the verifier and the pass check on every unit FIR builds (`FOGU_FIR_CHECK`)
        cmd.env("FOGU_FIR", "1").env("FOGU_FIR_DEBUG", "1").env("FOGU_FIR_CHECK", "1").arg("--jit-debug");
    } else {
        // the JIT's own compiler from the AST (FIR is the default since 0.8.8)
        cmd.env("FOGU_FIR", "0");
    }
    let out = cmd
        .arg(file.file_name().unwrap())
        .current_dir(file.parent().unwrap())
        .env("NO_COLOR", "1")
        .env_remove("FOGU_JIT")
        .env_remove("FOGU_ENGINE")
        // low thresholds: force the JIT to compile even in small tests
        .env("FOGU_JIT_CALLS", "1")
        .env("FOGU_JIT_LOOPS", "2")
        .output()
        .expect("could not run the fogu binary");
    Run {
        ok: out.status.success(),
        stdout: normalize(&String::from_utf8_lossy(&out.stdout)),
        stderr: normalize(&String::from_utf8_lossy(&out.stderr)),
    }
}

fn normalize(s: &str) -> String {
    s.replace("\r\n", "\n")
}

/// Deletes the `*.tmp.*` files and folders created by the tests (kv, sql, fs…).
fn remove_tmp_files(dir: &Path) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().contains(".tmp.") {
            let p = e.path();
            let _ = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
        }
    }
}

/// A unit that this JIT compiled from the AST although FIR was asked first:
/// what is left of the migration to FIR (docs/architecture/fir-prototype.md
/// §16). `kind`: "fn" or "loop"; `why`: what FIR said, without numbers.
struct Left {
    kind: &'static str,
    why: String,
}

/// Reads the log of a run with `FOGU_FIR=1 FOGU_FIR_DEBUG=1 --jit-debug`.
fn left_to_the_old_jit(stderr: &str) -> Vec<Left> {
    const SILENT: &str = "never offered to FIR (a deadline, a callee compiled with its caller)";
    let clean = |w: &str| -> String {
        // no line numbers, no value ids: the same reason reads the same everywhere
        let mut out = String::new();
        let mut chars = w.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '%' {
                out.push_str("%N");
                while chars.peek().is_some_and(|d| d.is_ascii_digit()) {
                    chars.next();
                }
            } else {
                out.push(c);
            }
        }
        match out.find(" (line ") {
            Some(i) => out[..i].to_string(),
            None => out,
        }
    };
    let mut fn_why: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut loop_why: Option<String> = None;
    let mut left = Vec::new();
    for l in stderr.lines() {
        if let Some(rest) = l.strip_prefix("[fir] ") {
            if let Some((name, why)) = rest.split_once(" not taken: ") {
                if name == "loop" {
                    loop_why = Some(clean(why));
                } else {
                    fn_why.insert(name.to_string(), clean(why));
                }
            }
            continue;
        }
        let Some(rest) = l.strip_prefix("[jit] ") else { continue };
        if rest.starts_with("loop #") {
            if rest.contains(" compiled in ") {
                left.push(Left { kind: "loop", why: loop_why.take().unwrap_or_else(|| SILENT.to_string()) });
            } else if rest.contains("not compiled") {
                loop_why = None;
            }
        } else if let Some(rest) = rest.strip_prefix("function '") {
            if rest.contains(" compiled in ") {
                let name = rest.split('\'').next().unwrap_or("");
                left.push(Left { kind: "fn", why: fn_why.get(name).cloned().unwrap_or_else(|| SILENT.to_string()) });
            }
        }
    }
    left
}

fn check_one(file: &Path, bless: bool, left: &mut Vec<(String, Left)>) -> Vec<String> {
    let mut errors = Vec::new();
    let name = file.file_name().unwrap().to_string_lossy().to_string();
    let out_path = file.with_extension("out");
    let err_path = file.with_extension("err");
    let expected_err = fs::read_to_string(&err_path).ok().map(|s| normalize(&s));

    let interp = run(file, false, false, false);
    remove_tmp_files(file.parent().unwrap());
    if bless {
        fs::write(&out_path, &interp.stdout).unwrap();
    }
    let expected_out = match fs::read_to_string(&out_path) {
        Ok(s) => normalize(&s),
        Err(_) => {
            errors.push(format!("{}: missing {}", name, out_path.display()));
            return errors;
        }
    };

    let jit = run(file, true, false, false);
    remove_tmp_files(file.parent().unwrap());
    let vm = run(file, true, true, false);
    remove_tmp_files(file.parent().unwrap());
    // the JIT with FIR in front of it: what FIR takes and what it leaves give the same
    let fir = run(file, true, false, true);
    remove_tmp_files(file.parent().unwrap());
    left.extend(left_to_the_old_jit(&fir.stderr).into_iter().map(|l| (name.clone(), l)));
    // every unit FIR builds verifies: one that does not is a fault of FIR, even
    // though the program still runs right (the unit is not taken, the old path is)
    for line in fir.stderr.lines().filter(|l| l.starts_with("[fir] ") && l.contains("fir verify:")) {
        errors.push(format!("{} [jit+fir]: a unit that does not verify\n{}", name, line));
    }
    for (label, r) in [("interpreter", &interp), ("jit", &jit), ("vm", &vm), ("jit+fir", &fir)] {
        if r.stdout != expected_out {
            errors.push(format!(
                "{} [{}]: different stdout\n--- expected\n{}--- got\n{}--- stderr\n{}",
                name, label, expected_out, r.stdout, r.stderr
            ));
        }
        match &expected_err {
            None if !r.ok => errors.push(format!(
                "{} [{}]: unexpected error:\n{}",
                name, label, r.stderr
            )),
            Some(_) if r.ok => errors.push(format!(
                "{} [{}]: should have failed, but succeeded",
                name, label
            )),
            Some(exp) => {
                for line in exp.lines().map(str::trim).filter(|l| !l.is_empty()) {
                    if !r.stderr.contains(line) {
                        errors.push(format!(
                            "{} [{}]: stderr does not contain '{}'\n--- stderr\n{}",
                            name, label, line, r.stderr
                        ));
                    }
                }
            }
            None => {}
        }
    }
    errors
}

#[test]
fn spec_tests() {
    let bless = std::env::var("FOGU_BLESS").is_ok_and(|v| v == "1");
    let mut files: Vec<PathBuf> = fs::read_dir(spec_dir())
        .expect("tests/spec folder is missing")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "fg"))
        // `_name.fg` are helper modules imported by the tests
        .filter(|p| !p.file_name().unwrap().to_string_lossy().starts_with('_'))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no tests in tests/spec");

    let mut failures = Vec::new();
    let mut left = Vec::new();
    for f in &files {
        failures.extend(check_one(f, bless, &mut left));
    }
    failures.extend(check_parity(&left));
    if !failures.is_empty() {
        panic!(
            "{} of {} tests failed:\n\n{}",
            failures.len(),
            files.len(),
            failures.join("\n\n")
        );
    }
}

/// **Parity with FIR.** `tests/fir_parity.txt` lists, per program, how many
/// functions and loops this JIT still compiles from the AST when FIR is asked
/// first, and why. The list may only shrink: a unit FIR took and no longer
/// takes fails here even though the program still runs right (the old path
/// caught it). When FIR takes more, the file is rewritten with
/// `FOGU_FIR_PARITY=bless cargo test --release --test spec` and committed —
/// it is empty the day the AST front of the JIT can be removed.
fn check_parity(left: &[(String, Left)]) -> Vec<String> {
    use std::collections::BTreeMap;
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fir_parity.txt");
    let mut per_file: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    let mut per_why: BTreeMap<(&str, &str), (u32, &str)> = BTreeMap::new();
    for (file, l) in left {
        let e = per_file.entry(file).or_default();
        if l.kind == "fn" {
            e.0 += 1;
        } else {
            e.1 += 1;
        }
        let w = per_why.entry((l.kind, &l.why)).or_insert((0, file));
        w.0 += 1;
    }
    let (fns, loops) = per_file.values().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let mut text = String::new();
    text.push_str("# What this JIT still compiles from the AST when FIR is asked first (tests/spec.rs,\n");
    text.push_str("# `check_parity`). Written by `FOGU_FIR_PARITY=bless cargo test --release --test spec`.\n");
    text.push_str(&format!("# total: {} functions, {} loops\n#\n# by reason (count, kind, reason, a program that has it):\n", fns, loops));
    let mut reasons: Vec<_> = per_why.iter().collect();
    reasons.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0)));
    for ((kind, why), (n, example)) in reasons {
        text.push_str(&format!("# {:4}  {:4}  {}  [{}]\n", n, kind, why, example));
    }
    text.push_str("#\n# program  functions  loops   (then, as comments, each unit's reason)\n");
    for (file, (f, l)) in &per_file {
        text.push_str(&format!("{} {} {}\n", file, f, l));
        let mut why: BTreeMap<(&str, &str), u32> = BTreeMap::new();
        for (_, unit) in left.iter().filter(|(x, _)| x == file) {
            *why.entry((unit.kind, &unit.why)).or_default() += 1;
        }
        for ((kind, reason), n) in why {
            text.push_str(&format!("#     {} x {}: {}\n", n, kind, reason));
        }
    }
    if std::env::var("FOGU_FIR_PARITY").is_ok_and(|v| v == "bless") {
        fs::write(&path, &text).unwrap();
        return Vec::new();
    }
    let known = fs::read_to_string(&path).unwrap_or_default();
    let mut want: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for line in normalize(&known).lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let mut it = line.split_whitespace();
        if let (Some(file), Some(f), Some(l)) = (it.next(), it.next(), it.next()) {
            want.insert(file.to_string(), (f.parse().unwrap_or(0), l.parse().unwrap_or(0)));
        }
    }
    let mut errors = Vec::new();
    let files: std::collections::BTreeSet<&str> = per_file.keys().copied().chain(want.keys().map(|s| s.as_str())).collect();
    for file in files {
        let got = per_file.get(file).copied().unwrap_or((0, 0));
        let was = want.get(file).copied().unwrap_or((0, 0));
        if got.0 > was.0 || got.1 > was.1 {
            let why: Vec<String> = left.iter().filter(|(f, _)| f == file).map(|(_, l)| format!("    {}: {}", l.kind, l.why)).collect();
            errors.push(format!(
                "{} [fir parity]: FIR takes less than it did — {} functions and {} loops left to the old JIT, {} and {} in tests/fir_parity.txt\n{}",
                file,
                got.0,
                got.1,
                was.0,
                was.1,
                why.join("\n")
            ));
        } else if got != was {
            errors.push(format!(
                "{} [fir parity]: FIR takes more than tests/fir_parity.txt says ({} functions and {} loops left, {} and {} listed): rewrite it with FOGU_FIR_PARITY=bless",
                file, got.0, got.1, was.0, was.1
            ));
        }
    }
    errors
}
