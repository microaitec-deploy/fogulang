//! The JIT on WebAssembly: Cranelift cannot generate code there, so every
//! function and loop runs in the interpreter (same API as `jit.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use super::ast::{Expr, Stmt};
use super::environment::Environment;
use super::value::{FnValue, Value};

#[derive(Clone, Debug)]
pub struct JitConfig {
    pub enabled: bool,
    pub debug: u8,
    pub call_threshold: u32,
    pub loop_threshold: u32,
}

impl JitConfig {
    pub fn from_env() -> Self {
        JitConfig { enabled: false, debug: 0, call_threshold: u32::MAX, loop_threshold: u32::MAX }
    }
}

pub fn request_stats() {}

pub fn stats_requested() -> bool {
    false
}

pub fn configure(_cfg: JitConfig) {}

/// A global scope is being released: nothing is compiled here, nothing is kept.
pub fn forget_scope(_env: &Rc<RefCell<Environment>>) {}

/// The names a loop mentions, for the VM to lend to the loop JIT: there is no loop
/// JIT here, so it is lent nothing.
pub(crate) fn loop_names(_cond: Option<&Expr>, _body: &Stmt) -> std::collections::HashSet<String> {
    std::collections::HashSet::new()
}

#[allow(dead_code)]
pub enum LoopKind<'a> {
    While { cond: &'a Expr, body: &'a Stmt },
    For { var: &'a str, body: &'a Stmt, lo: i64, hi: i64 },
    ForList { var: &'a str, body: &'a Stmt, items: &'a [Value] },
    ForArray { var: &'a str, body: &'a Stmt, items: &'a super::array::TypedArray },
}

#[allow(dead_code)]
pub enum LoopOutcome {
    Skip,
    Done,
    Deopt(i64),
    Err(String),
}

/// A deadline as native code would be armed with it (there is none here).
pub fn deadline_ns(_at: std::time::Instant) -> u64 {
    0
}

pub struct Jit;

impl Default for Jit {
    fn default() -> Self {
        Jit
    }
}

impl Jit {
    pub fn new() -> Self {
        Jit
    }

    pub fn enabled(&self) -> bool {
        false
    }

    pub fn compiled(&self, _body: usize) -> bool {
        false
    }

    pub fn call_threshold(&self) -> u32 {
        u32::MAX
    }

    pub fn loop_threshold(&self) -> u32 {
        u32::MAX
    }

    pub fn last_line(&self) -> u32 {
        0
    }

    pub fn call_fn(&mut self, _f: &Rc<FnValue>, _args: &[Value], _deadline: Option<u64>) -> Option<Result<Value, String>> {
        None
    }

    pub fn run_loop(&mut self, _id: u32, _kind: LoopKind, _env: &Rc<RefCell<Environment>>, _deadline: Option<u64>) -> LoopOutcome {
        LoopOutcome::Skip
    }

    pub fn report(&self) -> String {
        "[jit] not available on WebAssembly".into()
    }
}
