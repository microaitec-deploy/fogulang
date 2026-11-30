//! Fuzzing of the front end (spec §71), in a form `cargo test` runs: every
//! program of `tests/spec`, `examples` and `bench` is damaged in thousands of
//! reproducible ways (bytes removed, repeated, swapped, replaced by the
//! characters the grammar is made of) and given to the lexer, the parser, the
//! resolver and the escape analysis. Whatever the text, they must answer — a
//! program or an error — and never panic, overflow the stack or hang.
//!
//! The seed is fixed, so a failure names the file, the round and the text that
//! caused it and happens again on the next run. `FOGU_FUZZ_ROUNDS` changes the
//! number of damaged copies per file (default 40).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use fogu::runtime::{escape, resolver, Lexer, Parser};

/// xorshift64*: small, fast, reproducible.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545F4914F6CDD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// What the grammar is made of: the pieces most likely to reach a corner.
const PIECES: &[&str] = &[
    "(", ")", "[", "]", "{", "}", ",", ";", ":", ".", "..", "...", "?", "?.", "??", "=", "==", "=>", "->", "<-", "<", ">", ">>", "<<", "+", "-", "*", "**", "/",
    "%", "!", "~", "&", "|", "^", "&&", "||", "+=", "\"", "`", "${", "'", "\\", "//", "/*", "*/", "\n", " ", "0", "9223372036854775808", "1.5", "5ms", "_",
    "fn", "let", "const", "if", "else", "while", "for", "in", "loop", "break", "continue", "return", "defer", "match", "case", "default", "select", "fg", "chan",
    "struct", "interface", "embed", "new", "this", "import", "export", "from", "as", "nil", "true", "false", "é", "\u{1F600}", "\u{FEFF}", "\0",
];

fn damage(src: &str, rng: &mut Rng) -> String {
    let mut chars: Vec<char> = src.chars().collect();
    for _ in 0..1 + rng.below(4) {
        if chars.is_empty() {
            break;
        }
        let at = rng.below(chars.len());
        match rng.below(6) {
            // remove a run
            0 => {
                let n = 1 + rng.below(12).min(chars.len() - at - 1);
                chars.drain(at..(at + n).min(chars.len()));
            }
            // repeat a run
            1 => {
                let n = (1 + rng.below(20)).min(chars.len() - at);
                let run: Vec<char> = chars[at..at + n].to_vec();
                chars.splice(at..at, run);
            }
            // swap two characters
            2 => {
                let other = rng.below(chars.len());
                chars.swap(at, other);
            }
            // cut the text short
            3 => chars.truncate(at),
            // nest: the same opening piece many times
            4 => {
                let piece = ["(", "[", "{", "fn() {", "if x {", "-", "!", "match x { _ => "][rng.below(8)];
                let deep: String = piece.repeat(1 + rng.below(60));
                chars.splice(at..at, deep.chars());
            }
            // a piece of the grammar, in place of what was there or beside it
            _ => {
                let piece = PIECES[rng.below(PIECES.len())];
                let end = if rng.below(2) == 0 { at } else { (at + 1).min(chars.len()) };
                chars.splice(at..end, piece.chars());
            }
        }
    }
    chars.into_iter().collect()
}

/// The whole front end on one text: an answer, whatever it is.
fn front_end(src: &str, builtins: &HashSet<String>) {
    let Ok(tokens) = Lexer::new(src).tokenize() else { return };
    let Ok(program) = Parser::new(tokens).parse_program() else { return };
    let _ = resolver::analyze(&program, builtins);
    let _ = escape::analyze(&program);
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|e| e == "fg") {
            out.push(p);
        }
    }
}

#[test]
fn the_front_end_answers_whatever_the_text() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for folder in ["tests/spec", "examples", "bench"] {
        sources(&root.join(folder), &mut files);
    }
    assert!(files.len() > 200, "the programs of the repository: {}", files.len());
    let rounds: usize = std::env::var("FOGU_FUZZ_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    let builtins: HashSet<String> = ["print", "len", "str", "int", "float", "typeof", "error", "panic", "bytes", "close", "timeout", "clock", "Fogu"]
        .iter()
        .map(|s| s.to_string())
        .collect();

    // deep nesting needs room: the same stack a program gets is not there in a test thread
    let handle = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let mut rng = Rng(0x9E3779B97F4A7C15);
            let mut texts = 0usize;
            for file in &files {
                let Ok(src) = std::fs::read_to_string(file) else { continue };
                // the text as it is, then damaged copies of it
                front_end(&src, &builtins);
                for round in 0..rounds {
                    let text = damage(&src, &mut rng);
                    let shown = file.display().to_string();
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| front_end(&text, &builtins)));
                    if result.is_err() {
                        let path = std::env::temp_dir().join("fogu-fuzz-failure.fg");
                        let _ = std::fs::write(&path, &text);
                        panic!("the front end panicked on a damaged copy of {} (round {}): the text is in {}", shown, round, path.display());
                    }
                    texts += 1;
                }
            }
            texts
        })
        .unwrap();
    let texts = handle.join().expect("the front end must not panic");
    assert!(texts > 5000, "damaged texts tried: {}", texts);
}
