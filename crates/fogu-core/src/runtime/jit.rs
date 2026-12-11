//! The runtime's side of the JIT: when a function or a loop is hot, what it
//! is given to compile, how its code is entered and left, and what that code
//! calls back.
//!
//! The interpreter remains the semantic reference. The code itself is made
//! from FIR (`crates/fogu-fir`, `docs/architecture/fir.md`), by the compiler
//! installed with [`set_alt_compiler`] and [`set_alt_loop_compiler`]: this
//! module reads no AST to generate code (until 0.8.8 it had its own compiler
//! from the AST). What it does not take stays in the interpreter.
//!
//! Here: the context compiled code reports through ([`JitCtx`]), the helpers
//! it calls (lists, maps, texts, `math`), the slots of a loop, the caches, the
//! deadline watchdog, and the rules the compiler shares with it (how a callee
//! is inlined, how an annotation is decided).
//!
//! Two entry points:
//!
//! * [`Jit::call_fn`] — functions called with int/float/bool arguments.
//!   They are specialized by argument types; the return type is inferred
//!   (int, float or bool).
//! * [`Jit::run_loop`] — hot `while` / `for a..b` loops. The free numeric
//!   variables are loaded from the environment into a slot vector, the loop
//!   runs natively and the modified variables are written back. It works
//!   as on-stack replacement (OSR).
//!
//! Preserved semantics: integer overflow, division by zero, `**` with a
//! negative exponent and non-exhaustive `match` produce the same errors as
//! the interpreter (see `ops.rs`).

use std::cell::RefCell;
use std::collections::HashSet;
use ahash::AHashMap as HashMap;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Instant;

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{self, types, FuncRef, InstBuilder};
use cranelift_codegen::Context;

use super::ast::*;
use super::environment::{redefine_epoch, Environment};
use super::ops;
use super::sched;
use super::value::{display_float, FnValue, Str, Value};

// ======================================================================
// Configuration
// ======================================================================

#[derive(Clone, Debug)]
pub struct JitConfig {
    pub enabled: bool,
    /// 0 = silent, 1 = log compilations/bails, 2 = + CLIF.
    pub debug: u8,
    /// Number of interpreted calls before trying to compile a function.
    pub call_threshold: u32,
    /// Number of interpreted iterations before trying to compile a loop.
    pub loop_threshold: u32,
}

impl JitConfig {
    pub fn from_env() -> Self {
        let get = |k: &str| std::env::var(k).ok();
        // a value that is not a number is said, not silently replaced by the default
        let num = |k: &str, default: u32| match get(k) {
            Some(v) => v.trim().parse().unwrap_or_else(|_| {
                eprintln!("{}: '{}' is not a number; using {}", k, v, default);
                default
            }),
            None => default,
        };
        JitConfig {
            enabled: get("FOGU_JIT").map_or(true, |v| v != "0"),
            debug: get("FOGU_JIT_DEBUG").and_then(|v| v.parse().ok()).unwrap_or(0),
            call_threshold: num("FOGU_JIT_CALLS", 2),
            loop_threshold: num("FOGU_JIT_LOOPS", 200),
        }
    }
}

static CONFIG: OnceLock<JitConfig> = OnceLock::new();
static STATS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Requests a JIT report at the end of the run (`--jit-stats`).
pub fn request_stats() {
    STATS.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn stats_requested() -> bool {
    STATS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Sets the global configuration (CLI flags). Only the first call counts.
pub fn configure(cfg: JitConfig) {
    let _ = CONFIG.set(cfg);
}

fn config() -> JitConfig {
    CONFIG.get().cloned().unwrap_or_else(JitConfig::from_env)
}

// ======================================================================
// Types
// ======================================================================

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Ty {
    Int,
    Float,
    Bool,
    /// Result of `print(...)` (nil). Never stored in variables.
    Unit,
    /// A list held by a loop variable (a pointer to its `RefCell<Vec<Value>>`,
    /// kept alive by the environment): `xs.push(…)`, `xs.len()` and, with a
    /// speculated element type, `xs[i]`. The variable can't be reassigned.
    List,
    /// A map held by a loop variable (a pointer to its `RefCell<HashMap>`):
    /// `m[k] = v`, `m.len()` and, with a speculated value type, `m[k]`.
    Map,
    /// A text that native code only reads: a pointer to a `Value::Str` owned
    /// by the list a `for x in list` loop walks (a snapshot, never modified).
    Str,
}

impl Ty {
    fn code(self) -> u64 {
        match self {
            Ty::Int => 1,
            Ty::Float => 2,
            Ty::Bool => 3,
            // never part of a function key: these only live in loop slots
            Ty::Unit | Ty::List | Ty::Map | Ty::Str => 0,
        }
    }
    fn from_code(c: u64) -> Ty {
        match c {
            1 => Ty::Int,
            2 => Ty::Float,
            3 => Ty::Bool,
            _ => Ty::Unit,
        }
    }
    fn of_value(v: &Value) -> Option<Ty> {
        match v {
            Value::Int(_) => Some(Ty::Int),
            Value::Float(_) => Some(Ty::Float),
            Value::Bool(_) => Some(Ty::Bool),
            _ => None,
        }
    }
}

// ======================================================================
// Execution context shared with native code
// ======================================================================

#[repr(C)]
struct JitCtx {
    err: i64,
    /// (unused: kept so the offsets below stay as they are)
    _reserved: i64,
    /// Lowest address the stack pointer may reach (0 = unknown: no limit).
    stack_limit: i64,
    /// Line of the error that left the native code (0 = the caller's line).
    line: i64,
    /// Set by a helper whose speculation failed (wrong type, missing key,
    /// index out of range): the loop leaves and the interpreter redoes the
    /// iteration (`LoopOutcome::Deopt`).
    deopt: i64,
    /// Where the interpreter resumes: the index of the iteration being redone.
    resume: i64,
}
const OFF_LINE: i32 = 24;
/// The offset of the line of an error in the context compiled code reports
/// through (for a compiler outside this module).
#[doc(hidden)]
pub const OFF_LINE_PUB: i32 = OFF_LINE;
const OFF_DEOPT: i32 = 32;
const OFF_RESUME: i32 = 40;

// ---------- helpers called by native code ----------

extern "C" fn h_ipow(ctx: *mut JitCtx, a: i64, b: i64) -> i64 {
    match ops::int_pow(a, b) {
        Ok(v) => v,
        Err(c) => {
            unsafe { (*ctx).err = c };
            0
        }
    }
}
extern "C" fn h_fpow(a: f64, b: f64) -> f64 {
    a.powf(b)
}
extern "C" fn h_fmod(a: f64, b: f64) -> f64 {
    a % b
}

/// The `fogu:math` functions the JIT compiles (see `gen_math`).
const JIT_MATH: &[&str] = &[
    "sqrt", "abs", "floor", "ceil", "trunc", "round", "pow", "min", "max", "lerp", "random", "cbrt", "sin", "cos",
    "tan", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "exp", "exp2", "expm1",
    "log", "log2", "log10", "log1p", "hypot", "fract", "degrees", "radians",
];

macro_rules! math_fns {
    ($($f:ident => $e:expr),* $(,)?) => {$(
        extern "C" fn $f(x: f64) -> f64 {
            ($e)(x)
        }
    )*};
}

math_fns!(
    m_cbrt => f64::cbrt, m_sin => f64::sin, m_cos => f64::cos, m_tan => f64::tan, m_asin => f64::asin,
    m_acos => f64::acos, m_atan => f64::atan, m_sinh => f64::sinh, m_cosh => f64::cosh, m_tanh => f64::tanh,
    m_asinh => f64::asinh, m_acosh => f64::acosh, m_atanh => f64::atanh, m_exp => f64::exp, m_exp2 => f64::exp2,
    m_expm1 => f64::exp_m1, m_ln => f64::ln, m_log2 => f64::log2, m_log10 => f64::log10, m_log1p => f64::ln_1p,
    m_fract => f64::fract, m_degrees => f64::to_degrees, m_radians => f64::to_radians, m_round => crate::runtime::ops::round_half_away,
);

extern "C" fn m_pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}
extern "C" fn m_atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}
extern "C" fn m_hypot(x: f64, y: f64) -> f64 {
    x.hypot(y)
}
extern "C" fn m_logb(x: f64, b: f64) -> f64 {
    x.log(b)
}
extern "C" fn m_random() -> f64 {
    crate::native::math::next_f64()
}

/// The `fogu:math` function a native is, by the address of its function — as
/// this JIT recognizes it (`Inner::math_fns`): for a compiler outside this
/// module (`crates/fogu-fir`). Two functions the linker folded into one
/// address cannot be told apart, and are not recognized.
#[doc(hidden)]
pub fn math_name(func: usize) -> Option<&'static str> {
    thread_local! {
        static NAMES: HashMap<usize, &'static str> = {
            let mut names = HashMap::new();
            let m = crate::native::math::build();
            let mut seen = HashSet::new();
            for &name in JIT_MATH {
                if let Some(Value::NativeFn(nf)) = m.exports.borrow().get(name) {
                    if !seen.insert(nf.func as usize) {
                        names.remove(&(nf.func as usize));
                        continue;
                    }
                    names.insert(nf.func as usize, name);
                }
            }
            names
        };
    }
    NAMES.with(|n| n.get(&func).copied())
}

/// The address of the float function behind `math.<name>` called with `n`
/// floats (`n` 1 or 2), when it is one of those this JIT calls directly.
#[doc(hidden)]
pub fn math_addr(name: &str, n: usize) -> Option<usize> {
    match n {
        1 => math_unary(name, 1).map(|f| f as usize),
        2 => math_binary(name).map(|f| f as usize),
        _ => None,
    }
}

/// The float functions of `math` compiled code calls, each under a name that
/// stored code can refer to (`fogu build --build`): name, address, how many floats.
#[doc(hidden)]
pub fn math_symbols() -> Vec<(String, usize, usize)> {
    let mut out = vec![("fogu_math_round".to_string(), math_round_addr(), 1), ("fogu_math_random".to_string(), math_random_addr(), 0)];
    for name in JIT_MATH {
        for n in [1, 2] {
            if let Some(addr) = math_addr(name, n) {
                out.push((format!("fogu_math{}_{}", n, name), addr, n));
            }
        }
    }
    out
}

/// `math.round` of a float (halves away from zero) and `math.random`.
#[doc(hidden)]
pub fn math_round_addr() -> usize {
    m_round as extern "C" fn(f64) -> f64 as usize
}
#[doc(hidden)]
pub fn math_random_addr() -> usize {
    m_random as extern "C" fn() -> f64 as usize
}

/// The one-float math function `name` called with `n` arguments.
fn math_unary(name: &str, n: usize) -> Option<extern "C" fn(f64) -> f64> {
    Some(match name {
        "cbrt" => m_cbrt,
        "sin" => m_sin,
        "cos" => m_cos,
        "tan" => m_tan,
        "asin" => m_asin,
        "acos" => m_acos,
        "atan" => m_atan,
        "sinh" => m_sinh,
        "cosh" => m_cosh,
        "tanh" => m_tanh,
        "asinh" => m_asinh,
        "acosh" => m_acosh,
        "atanh" => m_atanh,
        "exp" => m_exp,
        "exp2" => m_exp2,
        "expm1" => m_expm1,
        "log" if n == 1 => m_ln,
        "log2" => m_log2,
        "log10" => m_log10,
        "log1p" => m_log1p,
        "fract" => m_fract,
        "degrees" => m_degrees,
        "radians" => m_radians,
        _ => return None,
    })
}

fn math_binary(name: &str) -> Option<extern "C" fn(f64, f64) -> f64> {
    Some(match name {
        "pow" => m_pow,
        "atan2" => m_atan2,
        "hypot" => m_hypot,
        "log" => m_logb,
        _ => return None,
    })
}
extern "C" fn h_print_i64(v: i64) {
    print!("{}", v);
}
extern "C" fn h_print_f64(v: f64) {
    print!("{}", display_float(v));
}
extern "C" fn h_print_bool(v: i64) {
    print!("{}", v != 0);
}
extern "C" fn h_print_str(p: *const u8, n: i64) {
    let s = unsafe { std::slice::from_raw_parts(p, n as usize) };
    print!("{}", String::from_utf8_lossy(s));
}
extern "C" fn h_print_sep() {
    print!(" ");
}
/// A list a loop slot points to: an ordinary list, or a sized one
/// (`list<int>`, `list<u8>` … — `runtime/array.rs`). The slot holds the
/// address of the list's `RefCell`; bit 0 (free: the cell is 8-aligned) says
/// which of the two it is, so the code the JIT generates is the same for both
/// and only these helpers tell them apart.
enum ListRef<'a> {
    Plain(&'a RefCell<Vec<Value>>),
    Packed(&'a RefCell<super::array::TypedArray>),
}
const PACKED_TAG: i64 = 1;
#[inline]
fn list_ref<'a>(list: i64) -> ListRef<'a> {
    // SAFETY: the pointer was taken from a list the environment keeps alive
    // for the whole loop, and native code holds no borrow of it
    if list & PACKED_TAG != 0 {
        ListRef::Packed(unsafe { &*((list & !PACKED_TAG) as *const RefCell<super::array::TypedArray>) })
    } else {
        ListRef::Plain(unsafe { &*(list as *const RefCell<Vec<Value>>) })
    }
}
/// `xs.push(v)` from native loop code; `list` comes from a loop slot. A sized
/// list only gets here with a value its kind always holds (`list_push`
/// refuses to compile the others).
extern "C" fn h_list_push_i64(list: i64, v: i64) {
    match list_ref(list) {
        ListRef::Plain(l) => l.borrow_mut().push(Value::Int(v)),
        ListRef::Packed(a) => a.borrow_mut().push_i64(v),
    }
}
extern "C" fn h_list_push_f64(list: i64, v: f64) {
    match list_ref(list) {
        ListRef::Plain(l) => l.borrow_mut().push(Value::Float(v)),
        ListRef::Packed(a) => a.borrow_mut().push_f64(v),
    }
}
/// A push to a sized list that its kind may refuse (an int out of the range
/// of a `u8`, a float into a list of ints): nothing is pushed then, and the
/// loop leaves so that the interpreter redoes the iteration and reports it.
extern "C" fn h_list_push_chk_i64(ctx: *mut JitCtx, list: i64, v: i64) {
    match list_ref(list) {
        ListRef::Plain(l) => l.borrow_mut().push(Value::Int(v)),
        ListRef::Packed(a) => {
            if a.borrow_mut().push(&Value::Int(v)).is_err() {
                deopt(ctx);
            }
        }
    }
}
extern "C" fn h_list_push_chk_f64(ctx: *mut JitCtx, list: i64, v: f64) {
    match list_ref(list) {
        ListRef::Plain(l) => l.borrow_mut().push(Value::Float(v)),
        ListRef::Packed(a) => {
            if a.borrow_mut().push(&Value::Float(v)).is_err() {
                deopt(ctx);
            }
        }
    }
}
extern "C" fn h_list_push_bool(list: i64, v: i64) {
    match list_ref(list) {
        ListRef::Plain(l) => l.borrow_mut().push(Value::Bool(v & 0xff != 0)),
        ListRef::Packed(a) => a.borrow_mut().push_bool(v & 0xff != 0),
    }
}
// Text built by native code for `xs.push(<string expression>)`: a `String`
// behind a raw pointer, created by `h_sb_new` and consumed by `h_list_push_sb`.
extern "C" fn h_sb_new() -> i64 {
    Box::into_raw(Box::new(String::with_capacity(16))) as i64
}
fn sb<'a>(p: i64) -> &'a mut String {
    // SAFETY: `p` comes from `h_sb_new` and is used by one builder at a time
    unsafe { &mut *(p as *mut String) }
}
/// Takes the text of a builder made by `fogu_sb_new`: for a consumer outside
/// this module (`crates/fogu-fir`, which hands the text to `print`).
#[doc(hidden)]
pub fn sb_take(b: i64) -> String {
    // SAFETY: `b` comes from `h_sb_new` and is consumed exactly once here
    *unsafe { Box::from_raw(b as *mut String) }
}
extern "C" fn h_sb_bytes(b: i64, p: i64, n: i64) {
    // SAFETY: (p, n) is a string literal interned for the life of the program
    let s = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(p as *const u8, n as usize)) };
    sb(b).push_str(s);
}
extern "C" fn h_sb_i64(b: i64, v: i64) {
    use std::fmt::Write;
    let _ = write!(sb(b), "{}", v);
}
extern "C" fn h_sb_f64(b: i64, v: f64) {
    sb(b).push_str(&display_float(v));
}
extern "C" fn h_sb_bool(b: i64, v: i64) {
    sb(b).push_str(if v & 0xff != 0 { "true" } else { "false" });
}
extern "C" fn h_list_push_sb(list: i64, b: i64) {
    // SAFETY: `b` comes from `h_sb_new` and is consumed exactly once here
    let text = unsafe { Box::from_raw(b as *mut String) };
    // never a sized list: `list_push` does not compile a text pushed to one
    if let ListRef::Plain(l) = list_ref(list) {
        l.borrow_mut().push(Value::Str((*text).into()));
    }
}
// Values built by native code for `xs.push({ … })` / `xs.push([ … ])`: each one
// is a boxed `Value` (raw pointer) handed to exactly one consumer, which takes it.
fn vbox(v: Value) -> i64 {
    Box::into_raw(Box::new(v)) as i64
}
fn vtake(p: i64) -> Value {
    // SAFETY: `p` comes from `vbox` and is taken exactly once
    *unsafe { Box::from_raw(p as *mut Value) }
}
extern "C" fn h_v_int(v: i64) -> i64 {
    vbox(Value::Int(v))
}
extern "C" fn h_v_float(v: f64) -> i64 {
    vbox(Value::Float(v))
}
extern "C" fn h_v_bool(v: i64) -> i64 {
    vbox(Value::Bool(v & 0xff != 0))
}
extern "C" fn h_v_str(b: i64) -> i64 {
    // SAFETY: `b` comes from `h_sb_new` and is consumed exactly once here
    let text = unsafe { Box::from_raw(b as *mut String) };
    vbox(Value::Str((*text).into()))
}
extern "C" fn h_v_list(cap: i64) -> i64 {
    vbox(Value::List(Rc::new(RefCell::new(Vec::with_capacity(cap as usize)))))
}
extern "C" fn h_v_list_add(l: i64, v: i64) {
    // SAFETY: `l` is a boxed list from `h_v_list`, still owned by native code
    if let Value::List(x) = unsafe { &*(l as *const Value) } {
        x.borrow_mut().push(vtake(v));
    }
}
extern "C" fn h_v_map(cap: i64) -> i64 {
    vbox(Value::Map(Rc::new(RefCell::new(HashMap::with_capacity(cap as usize)))))
}
extern "C" fn h_v_map_set(m: i64, kp: i64, kn: i64, v: i64) {
    // SAFETY: (kp, kn) is a key interned for the life of the program; `m` is a
    // boxed map from `h_v_map`, still owned by native code
    let key = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(kp as *const u8, kn as usize)) };
    if let Value::Map(x) = unsafe { &*(m as *const Value) } {
        x.borrow_mut().insert(key.into(), vtake(v));
    }
}
extern "C" fn h_list_push_v(list: i64, v: i64) {
    let v = vtake(v);
    // never a sized list: `list_push` does not compile a list or map pushed to one
    if let ListRef::Plain(l) = list_ref(list) {
        l.borrow_mut().push(v);
    }
}
extern "C" fn h_print_nl() {
    println!();
}

// ---- speculation: lists, maps and texts inside loops ----
//
// A helper that reads a value the loop assumed a type for checks it; when the
// assumption fails it sets `ctx.deopt` and the loop leaves before any side
// effect of the iteration, so the interpreter redoes that iteration exactly.

fn deopt(ctx: *mut JitCtx) {
    unsafe { (*ctx).deopt = 1 };
}
fn sval<'a>(p: i64) -> &'a Value {
    // SAFETY: `p` points into a list snapshot owned by the loop (never modified)
    unsafe { &*(p as *const Value) }
}
/// Appends the text of a `Ty::Str` value to a builder.
extern "C" fn h_sb_str(b: i64, p: i64) {
    if let Value::Str(s) = sval(p) {
        sb(b).push_str(s.as_str());
    }
}
extern "C" fn h_print_sv(p: i64) {
    if let Value::Str(s) = sval(p) {
        print!("{}", s.as_str());
    }
}
extern "C" fn h_str_len(p: i64) -> i64 {
    match sval(p) {
        Value::Str(s) => s.char_len() as i64,
        _ => 0,
    }
}
extern "C" fn h_list_len(list: i64) -> i64 {
    match list_ref(list) {
        ListRef::Plain(l) => l.borrow().len() as i64,
        ListRef::Packed(a) => a.borrow().len() as i64,
    }
}
extern "C" fn h_map_len(ctx: *mut JitCtx, map: i64) -> i64 {
    let m = unsafe { &*(map as *const RefCell<HashMap<Str, Value>>) };
    // a function stored under "len" is what `m.len()` calls: the interpreter does it
    if super::interpreter::map_key_is_method(m, "len") {
        deopt(ctx);
        return 0;
    }
    m.borrow().len() as i64
}
/// Element `idx` of the snapshot `items` (a `*const Value` array), typed.
fn elem<'a>(items: i64, idx: i64) -> &'a Value {
    // SAFETY: the loop runs 0..len over a snapshot the caller keeps alive
    unsafe { &*(items as *const Value).add(idx as usize) }
}
extern "C" fn h_elem_i64(ctx: *mut JitCtx, items: i64, idx: i64) -> i64 {
    match elem(items, idx) {
        Value::Int(n) => *n,
        _ => {
            deopt(ctx);
            0
        }
    }
}
extern "C" fn h_elem_f64(ctx: *mut JitCtx, items: i64, idx: i64) -> f64 {
    match elem(items, idx) {
        Value::Float(x) => *x,
        _ => {
            deopt(ctx);
            0.0
        }
    }
}
extern "C" fn h_elem_bool(ctx: *mut JitCtx, items: i64, idx: i64) -> i64 {
    match elem(items, idx) {
        Value::Bool(b) => *b as i64,
        _ => {
            deopt(ctx);
            0
        }
    }
}
/// The snapshot of a sized list a `for` walks (`LoopKind::ForArray`): the
/// loop is compiled with these helpers instead of the ones above.
#[inline]
fn packed_items<'a>(items: i64) -> &'a super::array::TypedArray {
    // SAFETY: the loop runs 0..len over a snapshot the caller keeps alive
    unsafe { &*(items as *const super::array::TypedArray) }
}
extern "C" fn h_elem_pk_i64(ctx: *mut JitCtx, items: i64, idx: i64) -> i64 {
    match packed_items(items).int_at(idx as usize) {
        Some(n) => n,
        None => {
            deopt(ctx);
            0
        }
    }
}
extern "C" fn h_elem_pk_f64(ctx: *mut JitCtx, items: i64, idx: i64) -> f64 {
    match packed_items(items).float_at(idx as usize) {
        Some(x) => x,
        None => {
            deopt(ctx);
            0.0
        }
    }
}
extern "C" fn h_elem_pk_bool(ctx: *mut JitCtx, items: i64, idx: i64) -> i64 {
    match packed_items(items).get(idx as usize) {
        Value::Bool(b) => b as i64,
        _ => {
            deopt(ctx);
            0
        }
    }
}
extern "C" fn h_elem_str(ctx: *mut JitCtx, items: i64, idx: i64) -> i64 {
    let v = elem(items, idx);
    match v {
        Value::Str(_) => v as *const Value as i64,
        _ => {
            deopt(ctx);
            0
        }
    }
}
/// `xs[i]` with the interpreter's index rules; anything unexpected deopts
/// (the interpreter then raises its own error or returns the real value).
fn list_at(list: i64, i: i64) -> Option<Value> {
    match list_ref(list) {
        ListRef::Plain(l) => {
            let v = l.borrow();
            let len = v.len() as i64;
            let idx = if i < 0 { i + len } else { i };
            if idx < 0 || idx >= len {
                return None;
            }
            Some(v[idx as usize].clone())
        }
        ListRef::Packed(a) => {
            let a = a.borrow();
            let len = a.len() as i64;
            let idx = if i < 0 { i + len } else { i };
            if idx < 0 || idx >= len {
                return None;
            }
            Some(a.get(idx as usize))
        }
    }
}
/// Element `i` of a sized list as an int, without building a `Value`.
#[inline]
fn packed_i64(a: &RefCell<super::array::TypedArray>, i: i64) -> Option<i64> {
    let a = a.borrow();
    let len = a.len() as i64;
    let idx = if i < 0 { i + len } else { i };
    if idx < 0 || idx >= len {
        return None;
    }
    a.int_at(idx as usize)
}
#[inline]
fn packed_f64(a: &RefCell<super::array::TypedArray>, i: i64) -> Option<f64> {
    let a = a.borrow();
    let len = a.len() as i64;
    let idx = if i < 0 { i + len } else { i };
    if idx < 0 || idx >= len {
        return None;
    }
    a.float_at(idx as usize)
}
/// Element `i` of an ordinary list (the hot case, kept apart from the sized
/// one): the interpreter's index rules, the element read in place.
#[inline(always)]
fn plain_at<T>(list: i64, i: i64, pick: impl FnOnce(&Value) -> Option<T>) -> Option<T> {
    // SAFETY: see `list_ref`; the tag bit is clear
    let l = unsafe { &*(list as *const RefCell<Vec<Value>>) };
    let v = l.borrow();
    let len = v.len() as i64;
    let idx = if i < 0 { i + len } else { i };
    if idx < 0 || idx >= len {
        return None;
    }
    pick(&v[idx as usize])
}
extern "C" fn h_list_get_i64(ctx: *mut JitCtx, list: i64, i: i64) -> i64 {
    let got = if list & PACKED_TAG == 0 {
        plain_at(list, i, |v| match v {
            Value::Int(n) => Some(*n),
            _ => None,
        })
    } else {
        // SAFETY: see `list_ref`
        packed_i64(unsafe { &*((list & !PACKED_TAG) as *const RefCell<super::array::TypedArray>) }, i)
    };
    match got {
        Some(n) => n,
        None => {
            deopt(ctx);
            0
        }
    }
}
extern "C" fn h_list_get_f64(ctx: *mut JitCtx, list: i64, i: i64) -> f64 {
    let got = if list & PACKED_TAG == 0 {
        plain_at(list, i, |v| match v {
            Value::Float(x) => Some(*x),
            _ => None,
        })
    } else {
        // SAFETY: see `list_ref`
        packed_f64(unsafe { &*((list & !PACKED_TAG) as *const RefCell<super::array::TypedArray>) }, i)
    };
    match got {
        Some(x) => x,
        None => {
            deopt(ctx);
            0.0
        }
    }
}
extern "C" fn h_list_get_bool(ctx: *mut JitCtx, list: i64, i: i64) -> i64 {
    let got = if list & PACKED_TAG == 0 {
        plain_at(list, i, |v| match v {
            Value::Bool(b) => Some(*b as i64),
            _ => None,
        })
    } else {
        match list_at(list, i) {
            Some(Value::Bool(b)) => Some(b as i64),
            _ => None,
        }
    };
    match got {
        Some(b) => b,
        None => {
            deopt(ctx);
            0
        }
    }
}
/// `m[key]`: the key is a builder (consumed); a missing key or another type deopts.
fn map_at(map: i64, b: i64) -> Option<Value> {
    // SAFETY: `b` comes from `h_sb_new` and is consumed exactly once here
    let key = unsafe { Box::from_raw(b as *mut String) };
    let m = unsafe { &*(map as *const RefCell<HashMap<Str, Value>>) };
    let r = m.borrow().get(key.as_str()).cloned();
    r
}
extern "C" fn h_map_get_i64(ctx: *mut JitCtx, map: i64, b: i64) -> i64 {
    match map_at(map, b) {
        Some(Value::Int(n)) => n,
        _ => {
            deopt(ctx);
            0
        }
    }
}
extern "C" fn h_map_get_f64(ctx: *mut JitCtx, map: i64, b: i64) -> f64 {
    match map_at(map, b) {
        Some(Value::Float(x)) => x,
        _ => {
            deopt(ctx);
            0.0
        }
    }
}
extern "C" fn h_map_get_bool(ctx: *mut JitCtx, map: i64, b: i64) -> i64 {
    match map_at(map, b) {
        Some(Value::Bool(x)) => x as i64,
        _ => {
            deopt(ctx);
            0
        }
    }
}
/// `m[key] = v`: the key is a builder (consumed).
fn map_set(map: i64, b: i64, v: Value) {
    // SAFETY: `b` comes from `h_sb_new` and is consumed exactly once here
    let key = unsafe { Box::from_raw(b as *mut String) };
    let m = unsafe { &*(map as *const RefCell<HashMap<Str, Value>>) };
    m.borrow_mut().insert(Str::from(*key), v);
}
extern "C" fn h_map_set_i64(map: i64, b: i64, v: i64) {
    map_set(map, b, Value::Int(v));
}
extern "C" fn h_map_set_f64(map: i64, b: i64, v: f64) {
    map_set(map, b, Value::Float(v));
}
extern "C" fn h_map_set_bool(map: i64, b: i64, v: i64) {
    map_set(map, b, Value::Bool(v & 0xff != 0));
}
extern "C" fn h_map_set_sb(map: i64, b: i64, text: i64) {
    // SAFETY: `text` comes from `h_sb_new` and is consumed exactly once here
    let t = unsafe { Box::from_raw(text as *mut String) };
    map_set(map, b, Value::Str((*t).into()));
}
extern "C" fn h_map_set_v(map: i64, b: i64, v: i64) {
    map_set(map, b, vtake(v));
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Helper {
    Ipow,
    Fpow,
    Fmod,
    PrintI64,
    PrintF64,
    PrintBool,
    PrintStr,
    PrintSep,
    PrintNl,
    ListPushI64,
    ListPushF64,
    ListPushBool,
    ListPushChkI64,
    ListPushChkF64,
    SbNew,
    SbBytes,
    SbI64,
    SbF64,
    SbBool,
    ListPushSb,
    VInt,
    VFloat,
    VBool,
    VStr,
    VList,
    VListAdd,
    VMap,
    VMapSet,
    ListPushV,
    SbStr,
    PrintSv,
    StrLen,
    ListLen,
    MapLen,
    ElemI64,
    ElemF64,
    ElemBool,
    ElemPkI64,
    ElemPkF64,
    ElemPkBool,
    ElemStr,
    ListGetI64,
    ListGetF64,
    ListGetBool,
    MapGetI64,
    MapGetF64,
    MapGetBool,
    MapSetI64,
    MapSetF64,
    MapSetBool,
    MapSetSb,
    MapSetV,
}

impl Helper {
    const ALL: &[Helper] = &[
        Helper::Ipow,
        Helper::Fpow,
        Helper::Fmod,
        Helper::PrintI64,
        Helper::PrintF64,
        Helper::PrintBool,
        Helper::PrintStr,
        Helper::PrintSep,
        Helper::PrintNl,
        Helper::ListPushI64,
        Helper::ListPushF64,
        Helper::ListPushBool,
        Helper::ListPushChkI64,
        Helper::ListPushChkF64,
        Helper::SbNew,
        Helper::SbBytes,
        Helper::SbI64,
        Helper::SbF64,
        Helper::SbBool,
        Helper::ListPushSb,
        Helper::VInt,
        Helper::VFloat,
        Helper::VBool,
        Helper::VStr,
        Helper::VList,
        Helper::VListAdd,
        Helper::VMap,
        Helper::VMapSet,
        Helper::ListPushV,
        Helper::SbStr,
        Helper::PrintSv,
        Helper::StrLen,
        Helper::ListLen,
        Helper::MapLen,
        Helper::ElemI64,
        Helper::ElemF64,
        Helper::ElemBool,
        Helper::ElemPkI64,
        Helper::ElemPkF64,
        Helper::ElemPkBool,
        Helper::ElemStr,
        Helper::ListGetI64,
        Helper::ListGetF64,
        Helper::ListGetBool,
        Helper::MapGetI64,
        Helper::MapGetF64,
        Helper::MapGetBool,
        Helper::MapSetI64,
        Helper::MapSetF64,
        Helper::MapSetBool,
        Helper::MapSetSb,
        Helper::MapSetV,
    ];
    fn name(self) -> &'static str {
        match self {
            Helper::Ipow => "fogu_ipow",
            Helper::Fpow => "fogu_fpow",
            Helper::Fmod => "fogu_fmod",
            Helper::PrintI64 => "fogu_print_i64",
            Helper::PrintF64 => "fogu_print_f64",
            Helper::PrintBool => "fogu_print_bool",
            Helper::PrintStr => "fogu_print_str",
            Helper::PrintSep => "fogu_print_sep",
            Helper::PrintNl => "fogu_print_nl",
            Helper::ListPushI64 => "fogu_list_push_i64",
            Helper::ListPushF64 => "fogu_list_push_f64",
            Helper::ListPushBool => "fogu_list_push_bool",
            Helper::ListPushChkI64 => "fogu_list_push_chk_i64",
            Helper::ListPushChkF64 => "fogu_list_push_chk_f64",
            Helper::SbNew => "fogu_sb_new",
            Helper::SbBytes => "fogu_sb_bytes",
            Helper::SbI64 => "fogu_sb_i64",
            Helper::SbF64 => "fogu_sb_f64",
            Helper::SbBool => "fogu_sb_bool",
            Helper::ListPushSb => "fogu_list_push_sb",
            Helper::VInt => "fogu_v_int",
            Helper::VFloat => "fogu_v_float",
            Helper::VBool => "fogu_v_bool",
            Helper::VStr => "fogu_v_str",
            Helper::VList => "fogu_v_list",
            Helper::VListAdd => "fogu_v_list_add",
            Helper::VMap => "fogu_v_map",
            Helper::VMapSet => "fogu_v_map_set",
            Helper::ListPushV => "fogu_list_push_v",
            Helper::SbStr => "fogu_sb_str",
            Helper::PrintSv => "fogu_print_sv",
            Helper::StrLen => "fogu_str_len",
            Helper::ListLen => "fogu_list_len",
            Helper::MapLen => "fogu_map_len",
            Helper::ElemI64 => "fogu_elem_i64",
            Helper::ElemF64 => "fogu_elem_f64",
            Helper::ElemBool => "fogu_elem_bool",
            Helper::ElemPkI64 => "fogu_elem_pk_i64",
            Helper::ElemPkF64 => "fogu_elem_pk_f64",
            Helper::ElemPkBool => "fogu_elem_pk_bool",
            Helper::ElemStr => "fogu_elem_str",
            Helper::ListGetI64 => "fogu_list_get_i64",
            Helper::ListGetF64 => "fogu_list_get_f64",
            Helper::ListGetBool => "fogu_list_get_bool",
            Helper::MapGetI64 => "fogu_map_get_i64",
            Helper::MapGetF64 => "fogu_map_get_f64",
            Helper::MapGetBool => "fogu_map_get_bool",
            Helper::MapSetI64 => "fogu_map_set_i64",
            Helper::MapSetF64 => "fogu_map_set_f64",
            Helper::MapSetBool => "fogu_map_set_bool",
            Helper::MapSetSb => "fogu_map_set_sb",
            Helper::MapSetV => "fogu_map_set_v",
        }
    }
    fn addr(self) -> *const u8 {
        match self {
            Helper::Ipow => h_ipow as *const u8,
            Helper::Fpow => h_fpow as *const u8,
            Helper::Fmod => h_fmod as *const u8,
            Helper::PrintI64 => h_print_i64 as *const u8,
            Helper::PrintF64 => h_print_f64 as *const u8,
            Helper::PrintBool => h_print_bool as *const u8,
            Helper::PrintStr => h_print_str as *const u8,
            Helper::PrintSep => h_print_sep as *const u8,
            Helper::PrintNl => h_print_nl as *const u8,
            Helper::ListPushI64 => h_list_push_i64 as *const u8,
            Helper::ListPushF64 => h_list_push_f64 as *const u8,
            Helper::ListPushBool => h_list_push_bool as *const u8,
            Helper::ListPushChkI64 => h_list_push_chk_i64 as *const u8,
            Helper::ListPushChkF64 => h_list_push_chk_f64 as *const u8,
            Helper::SbNew => h_sb_new as *const u8,
            Helper::SbBytes => h_sb_bytes as *const u8,
            Helper::SbI64 => h_sb_i64 as *const u8,
            Helper::SbF64 => h_sb_f64 as *const u8,
            Helper::SbBool => h_sb_bool as *const u8,
            Helper::ListPushSb => h_list_push_sb as *const u8,
            Helper::VInt => h_v_int as *const u8,
            Helper::VFloat => h_v_float as *const u8,
            Helper::VBool => h_v_bool as *const u8,
            Helper::VStr => h_v_str as *const u8,
            Helper::VList => h_v_list as *const u8,
            Helper::VListAdd => h_v_list_add as *const u8,
            Helper::VMap => h_v_map as *const u8,
            Helper::VMapSet => h_v_map_set as *const u8,
            Helper::ListPushV => h_list_push_v as *const u8,
            Helper::SbStr => h_sb_str as *const u8,
            Helper::PrintSv => h_print_sv as *const u8,
            Helper::StrLen => h_str_len as *const u8,
            Helper::ListLen => h_list_len as *const u8,
            Helper::MapLen => h_map_len as *const u8,
            Helper::ElemI64 => h_elem_i64 as *const u8,
            Helper::ElemF64 => h_elem_f64 as *const u8,
            Helper::ElemBool => h_elem_bool as *const u8,
            Helper::ElemPkI64 => h_elem_pk_i64 as *const u8,
            Helper::ElemPkF64 => h_elem_pk_f64 as *const u8,
            Helper::ElemPkBool => h_elem_pk_bool as *const u8,
            Helper::ElemStr => h_elem_str as *const u8,
            Helper::ListGetI64 => h_list_get_i64 as *const u8,
            Helper::ListGetF64 => h_list_get_f64 as *const u8,
            Helper::ListGetBool => h_list_get_bool as *const u8,
            Helper::MapGetI64 => h_map_get_i64 as *const u8,
            Helper::MapGetF64 => h_map_get_f64 as *const u8,
            Helper::MapGetBool => h_map_get_bool as *const u8,
            Helper::MapSetI64 => h_map_set_i64 as *const u8,
            Helper::MapSetF64 => h_map_set_f64 as *const u8,
            Helper::MapSetBool => h_map_set_bool as *const u8,
            Helper::MapSetSb => h_map_set_sb as *const u8,
            Helper::MapSetV => h_map_set_v as *const u8,
        }
    }
    fn params_ret(self) -> (Vec<ir::Type>, Option<ir::Type>) {
        use types::{F64, I64};
        match self {
            Helper::Ipow => (vec![I64, I64, I64], Some(I64)),
            Helper::Fpow | Helper::Fmod => (vec![F64, F64], Some(F64)),
            Helper::PrintI64 | Helper::PrintBool => (vec![I64], None),
            Helper::PrintF64 => (vec![F64], None),
            Helper::PrintStr => (vec![I64, I64], None),
            Helper::PrintSep | Helper::PrintNl => (vec![], None),
            Helper::ListPushI64 | Helper::ListPushBool => (vec![I64, I64], None),
            Helper::ListPushChkI64 => (vec![I64, I64, I64], None),
            Helper::ListPushChkF64 => (vec![I64, I64, F64], None),
            Helper::ListPushF64 => (vec![I64, F64], None),
            Helper::SbNew => (vec![], Some(I64)),
            Helper::SbBytes => (vec![I64, I64, I64], None),
            Helper::SbI64 | Helper::SbBool | Helper::ListPushSb => (vec![I64, I64], None),
            Helper::SbF64 => (vec![I64, F64], None),
            Helper::VInt | Helper::VBool | Helper::VStr | Helper::VList | Helper::VMap => (vec![I64], Some(I64)),
            Helper::VFloat => (vec![F64], Some(I64)),
            Helper::VListAdd | Helper::ListPushV => (vec![I64, I64], None),
            Helper::VMapSet => (vec![I64, I64, I64, I64], None),
            Helper::SbStr => (vec![I64, I64], None),
            Helper::PrintSv => (vec![I64], None),
            Helper::StrLen | Helper::ListLen => (vec![I64], Some(I64)),
            Helper::MapLen => (vec![I64, I64], Some(I64)),
            Helper::ElemI64 | Helper::ElemBool | Helper::ElemStr | Helper::ElemPkI64 | Helper::ElemPkBool => (vec![I64, I64, I64], Some(I64)),
            Helper::ElemF64 | Helper::ElemPkF64 => (vec![I64, I64, I64], Some(F64)),
            Helper::ListGetI64 | Helper::ListGetBool | Helper::MapGetI64 | Helper::MapGetBool => (vec![I64, I64, I64], Some(I64)),
            Helper::ListGetF64 | Helper::MapGetF64 => (vec![I64, I64, I64], Some(F64)),
            Helper::MapSetI64 | Helper::MapSetBool | Helper::MapSetSb | Helper::MapSetV => (vec![I64, I64, I64], None),
            Helper::MapSetF64 => (vec![I64, I64, F64], None),
        }
    }
}

// ======================================================================
// Keys and cache entries
// ======================================================================

// ======================================================================
// Deadlines (`fogu:vm` timeouts) in native code
// ======================================================================
//
// Native code does not return to the interpreter between statements, so it
// cannot look at the clock the way the interpreter does. Instead every
// compiled function compares the stack pointer with a limit on entry (its
// stack-overflow check), and code compiled for a run with a deadline does
// the same at every loop iteration. When the deadline of the running native
// code passes, a watchdog thread raises that limit above any address: the
// next check fails, the native code unwinds through its error path and the
// interpreter reports the timeout. Code that runs without a deadline pays
// nothing for this.

/// After a fallible typed native ([`super::value::TypedNative`]): its error,
/// if it left one, becomes the error of the native code.
extern "C" fn typed_check(ctx: *mut JitCtx) {
    if let Some(msg) = crate::native::util::take_typed_error() {
        // SAFETY: called by compiled code with its own context; the
        // interpreter that runs this native code is below us on the stack.
        unsafe {
            (*ctx).err = ops::custom_code(&msg);
            // the error was raised by Fogu code the native function ran (a
            // callback): its line is the line of the error
            if let Some(it) = super::interpreter::native_interpreter() {
                (*ctx).line = (*it).current_line() as i64;
            }
        }
    }
}

/// The stack limit of one JIT, and the deadline of the native code running
/// on it (if it has one).
pub struct Watch {
    /// The deadline (see [`deadline_ns`]) while native code with a deadline
    /// runs. The watchdog raises the limit holding this lock, and the
    /// interpreter arms / disarms holding it: a deadline can never stop the
    /// native code of another run.
    armed: std::sync::Mutex<Option<u64>>,
    /// Lowest address the stack pointer may reach (-1: stop now).
    limit: std::sync::atomic::AtomicI64,
}

/// "Stop now": above every address when compared unsigned.
const LIMIT_STOP: i64 = -1;

struct Watchdog {
    watches: std::sync::Mutex<Vec<std::sync::Weak<Watch>>>,
    /// The thread sleeps here while no deadline is armed.
    parked: std::sync::Mutex<bool>,
    wake: std::sync::Condvar,
}

fn watchdog() -> &'static Watchdog {
    static W: OnceLock<Watchdog> = OnceLock::new();
    W.get_or_init(|| Watchdog {
        watches: std::sync::Mutex::new(Vec::new()),
        parked: std::sync::Mutex::new(false),
        wake: std::sync::Condvar::new(),
    })
}

fn clock_base() -> Instant {
    static BASE: OnceLock<Instant> = OnceLock::new();
    *BASE.get_or_init(Instant::now)
}

/// A deadline as native code is armed with it: nanoseconds on the JIT's clock.
pub fn deadline_ns(at: Instant) -> u64 {
    (at.saturating_duration_since(clock_base()).as_nanos() as u64).max(1)
}

/// Registers a JIT with the watchdog (starting its thread the first time).
fn watch_register(w: &std::sync::Arc<Watch>) {
    let wd = watchdog();
    wd.watches.lock().unwrap_or_else(|p| p.into_inner()).push(std::sync::Arc::downgrade(w));
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        let _ = std::thread::Builder::new().name("fogu-jit-watchdog".into()).spawn(watchdog_loop);
    });
}

/// Wakes the watchdog if it is parked (a deadline was armed).
fn watch_wake() {
    let wd = watchdog();
    let mut parked = wd.parked.lock().unwrap_or_else(|p| p.into_inner());
    if *parked {
        *parked = false;
        wd.wake.notify_all();
    }
}

fn watchdog_loop() {
    let wd = watchdog();
    let mut idle = 0u32;
    loop {
        let mut any = false;
        {
            let mut ws = wd.watches.lock().unwrap_or_else(|p| p.into_inner());
            ws.retain(|w| w.strong_count() > 0);
            let now = clock_base().elapsed().as_nanos() as u64;
            for w in ws.iter().filter_map(std::sync::Weak::upgrade) {
                let armed = w.armed.lock().unwrap_or_else(|p| p.into_inner());
                if let Some(d) = *armed {
                    any = true;
                    if now >= d {
                        w.limit.store(LIMIT_STOP, std::sync::atomic::Ordering::SeqCst);
                    }
                }
            }
        }
        if any {
            idle = 0;
            std::thread::sleep(std::time::Duration::from_micros(500));
            continue;
        }
        idle += 1;
        if idle < 200 {
            std::thread::sleep(std::time::Duration::from_millis(1));
            continue;
        }
        // nothing armed for a while: sleep until the next deadline is armed.
        // The decision is taken holding `parked`: a deadline armed since the
        // scan above either is seen by the scan below, or finds `parked` set
        // (its `watch_wake` waits for this lock) and wakes this thread.
        idle = 0;
        let mut parked = wd.parked.lock().unwrap_or_else(|p| p.into_inner());
        *parked = true;
        let armed_now = {
            let ws = wd.watches.lock().unwrap_or_else(|p| p.into_inner());
            ws.iter().filter_map(std::sync::Weak::upgrade).any(|w| w.armed.lock().unwrap_or_else(|p| p.into_inner()).is_some())
        };
        if armed_now {
            *parked = false;
            continue;
        }
        while *parked {
            parked = wd.wake.wait(parked).unwrap_or_else(|p| p.into_inner());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct FnKey {
    ptr: usize,
    mask: u64,
    n: u8,
    /// Compiled for a run with a deadline: its loops check the limit too.
    checked: bool,
}

impl FnKey {
    fn tys(&self) -> Vec<Ty> {
        (0..self.n as usize)
            .map(|i| Ty::from_code((self.mask >> (2 * i)) & 3))
            .collect()
    }
}

const MAX_ARGS: usize = 24;

/// The largest end of a `for a..b` compiled as "small" (see [`LoopKey::small`]).
const SMALL_BOUND: i64 = 1 << 31;

#[derive(Clone, PartialEq, Eq, Hash)]
struct LoopKey {
    id: u32,
    /// 0 `while`, 1 `for a..b`, 2 `for x in list`
    kind: u8,
    slots: Vec<(String, Ty, bool)>,
    /// Speculated element type of each list slot / value type of each map slot.
    spec: Vec<(String, Ty)>,
    /// The list slots that hold a sized list, with what compiled code may
    /// store into each (`TypedArray::store_class`).
    packed: Vec<(String, u8)>,
    /// The list and map slots a `const` holds (`value::freeze`): a loop that
    /// writes to one is not compiled, the interpreter reports the write.
    frozen: Vec<String>,
    /// Speculated element type of the list a `for x in list` loop walks.
    elem: Option<Ty>,
    /// That list is a sized one (`LoopKind::ForArray`): its elements are read
    /// from the compact snapshot.
    elem_packed: bool,
    /// Compiled for a run with a deadline (see [`Watch`]).
    checked: bool,
    /// A `for a..b` whose bounds were in `0..=2^31` when it was compiled: the
    /// code may rely on the loop variable being in that range (cheaper
    /// divisions by constants, no overflow checks on small products). A run
    /// with other bounds compiles its own version.
    small: bool,
}

enum LoopEntry {
    Done { addr: usize, assigned: Vec<bool> },
    Failed,
}

#[derive(Default)]
struct Stats {
    fns_compiled: u32,
    loops_compiled: u32,
    bails: Vec<String>,
    compile_time_us: u128,
    native_calls: u64,
    native_loops: u64,
    /// Loops that left early because a speculation failed.
    deopts: u64,
}

// ======================================================================
// Compiler state
// ======================================================================

/// A function of at most this many IR instructions may be inlined.
const INLINE_MAX_INSTS: usize = 120;
/// Instructions one function may receive from inlined callees.
const INLINE_BUDGET: usize = 480;

/// Tells Cranelift which calls to inline: the direct calls to functions whose
/// body is in `bodies`, while the budget lasts.
struct Inliner<'a> {
    bodies: &'a HashMap<u32, ir::Function>,
    budget: usize,
}

impl cranelift_codegen::inline::Inline for Inliner<'_> {
    fn inline(
        &mut self,
        caller: &ir::Function,
        _inst: ir::Inst,
        opcode: ir::Opcode,
        callee: FuncRef,
        _args: &[ir::Value],
    ) -> cranelift_codegen::inline::InlineCommand<'_> {
        use cranelift_codegen::inline::InlineCommand;
        if opcode != ir::Opcode::Call {
            return InlineCommand::KeepCall;
        }
        let ir::ExternalName::User(name) = caller.dfg.ext_funcs[callee].name else {
            return InlineCommand::KeepCall;
        };
        let name = &caller.params.user_named_funcs()[name];
        if name.namespace != 0 {
            return InlineCommand::KeepCall;
        }
        match self.bodies.get(&name.index) {
            Some(f) if f.dfg.num_insts() <= self.budget => {
                self.budget -= f.dfg.num_insts();
                InlineCommand::Inline { callee: std::borrow::Cow::Borrowed(f), visit_callee: false }
            }
            _ => InlineCommand::KeepCall,
        }
    }
}

/// Another compiler of numeric functions, tried before this one when it is
/// installed (`crates/fogu-fir`, with `FOGU_FIR=1`): the function, the types
/// of its arguments (1 int, 2 float, 3 bool), the address of the stack limit
/// and the offset of the line in the context; it gives the address of an entry
/// `(ctx, args*, out*)` — the shape of this JIT's own thunks — and the type it
/// returns, or `None` to leave the function to this JIT. The code it gives
/// must report errors as this JIT does: the code in `ctx.err`, the line at the
/// offset given (0: the caller's line stands).
pub type AltFnCompiler = fn(f: &Rc<FnValue>, tys: &[u8], limit_addr: usize, line_offset: i32, checked: bool) -> Option<(usize, u8)>;

static ALT: OnceLock<AltFnCompiler> = OnceLock::new();

thread_local! {
    /// Why the compiler did not take the last unit it was asked for.
    static REFUSAL: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The compiler says why it does not take a unit: `--jit-debug` and the JIT's
/// report show it.
#[doc(hidden)]
pub fn note_refusal(why: String) {
    REFUSAL.with(|r| *r.borrow_mut() = Some(why));
}

fn take_refusal() -> String {
    REFUSAL.with(|r| r.borrow_mut().take()).unwrap_or_else(|| "not a unit the compiler takes".to_string())
}

/// What the alternative compiler is given of a hot loop.
pub struct AltLoop<'a> {
    pub kind: &'a LoopKind<'a>,
    pub env: &'a Rc<RefCell<Environment>>,
    /// the slots: name, type (1 int, 2 float, 3 bool, 4 list, 5 map, 6 text), mutable
    pub slots: &'a [(String, u8, bool)],
    /// the element type speculated for a list slot (1 int, 2 float, 3 bool)
    pub spec: &'a [(String, u8)],
    /// `for x in list`: the element type of the snapshot (0: not such a loop)
    pub elem: u8,
    /// the list slots that hold a sized list, with what compiled code may
    /// store into each without a check (`TypedArray::store_class`)
    pub packed: &'a [(String, u8)],
    /// the list and map slots that cannot be written to (a `const` holds them)
    pub frozen: &'a [String],
    /// the snapshot a `for x in list` walks is a sized list's
    pub elem_packed: bool,
    /// a run with a deadline: the code checks the limit at every turn of a loop
    pub checked: bool,
    pub limit_addr: usize,
    /// offsets in the context: the line of an error, the iteration to resume
    /// at, the flag a helper sets when a speculation fails
    pub line_offset: i32,
    pub resume_offset: i32,
    pub deopt_offset: i32,
}

/// The same for a loop (`while`, `for a..b`, `for x in list`): it gives the
/// address of a loop function of this JIT's shape — `(ctx, slots*) -> i64`,
/// the slots read at entry (after them, a `for`'s bounds, or the snapshot and
/// its length), written back before it returns, 0 when the loop ended and 1
/// with `ctx.resume` set when the interpreter must go on from that iteration —
/// and which slots it assigns.
pub type AltLoopCompiler = fn(&AltLoop) -> Option<(usize, Vec<bool>)>;

static ALT_LOOP: OnceLock<AltLoopCompiler> = OnceLock::new();

/// Installs the alternative loop compiler (once, before any program runs).
pub fn set_alt_loop_compiler(c: AltLoopCompiler) {
    let _ = ALT_LOOP.set(c);
}

/// Installs the alternative compiler (once, before any program runs).
pub fn set_alt_compiler(c: AltFnCompiler) {
    let _ = ALT.set(c);
}

/// What the alternative compiler is told when a global scope is released.
pub type AltForget = fn(*const RefCell<Environment>);

static ALT_FORGET: OnceLock<AltForget> = OnceLock::new();

/// Installs what the alternative compiler does when a global scope is released
/// (once, before any program runs).
pub fn set_alt_forget(c: AltForget) {
    let _ = ALT_FORGET.set(c);
}

/// The global scope of an ended `sync.Worker` or of a dropped `fogu:vm` context is
/// being released (`Environment::release_context`): the alternative compiler lets go
/// of the functions defined in it, which it keeps alive while it may call their code.
/// Held there, they are not the scope's alone, and the scope's cycle is not broken.
pub fn forget_scope(env: &Rc<RefCell<Environment>>) {
    if let Some(f) = ALT_FORGET.get() {
        f(Rc::as_ptr(env));
    }
}

/// The helpers compiled code calls (lists, maps, texts, printing): the name it
/// is linked by, its address, its parameters and what it returns. For a code
/// generator outside this module, so that it calls the very same functions.
#[doc(hidden)]
pub fn helper_table() -> Vec<(&'static str, usize, Vec<ir::Type>, Option<ir::Type>)> {
    Helper::ALL
        .iter()
        .map(|h| {
            let (params, ret) = h.params_ret();
            (h.name(), h.addr() as usize, params, ret)
        })
        .collect()
}

/// The table of bodies [`inline_into`] reads and fills.
#[doc(hidden)]
pub type Bodies = HashMap<u32, ir::Function>;

/// [`Inner::inline_calls`] for a code generator outside this module
/// (`crates/fogu-fir`), with its own table of bodies: the direct calls of
/// `ctx` to functions whose body is in `bodies` are replaced by that body, one
/// level deep, while the budget lasts; a function (`me`) small enough is added
/// to the table first — so it is inlined into itself and into its callers.
#[doc(hidden)]
pub fn inline_into(ctx: &mut Context, bodies: &mut Bodies, me: Option<u32>) -> Result<(), String> {
    if let Some(id) = me {
        if ctx.func.dfg.num_insts() <= INLINE_MAX_INSTS {
            bodies.insert(id, ctx.func.clone());
        }
    }
    if bodies.is_empty() {
        return Ok(());
    }
    let mut inl = Inliner { bodies, budget: INLINE_BUDGET };
    ctx.inline(&mut inl).map(|_| ()).map_err(|e| format!("{:?}", e))
}

/// Makes every conditional branch that can leave a loop do so through its
/// first target (`brif c, body, exit` becomes `brif c == 0, exit, body`).
///
/// Cranelift's optimizer walks the blocks in an order that follows the
/// second target of a branch first, and it only knows it is inside a loop
/// until it meets a block outside of it: with the exit as second target, the
/// rest of the loop body was optimized as if it were outside any loop. Then
/// nothing loop-invariant was moved out, and values computed before the loop
/// but used only inside it were computed again on every iteration instead.
#[doc(hidden)]
pub fn order_branches(func: &mut ir::Function) {
    use cranelift_codegen::cursor::{Cursor, FuncCursor};
    use cranelift_codegen::dominator_tree::DominatorTree;
    use cranelift_codegen::ir::condcodes::CondCode;
    use cranelift_codegen::flowgraph::ControlFlowGraph;
    use cranelift_codegen::loop_analysis::LoopAnalysis;

    let cfg = ControlFlowGraph::with_function(func);
    let domtree = DominatorTree::with_function(func, &cfg);
    let mut loops = LoopAnalysis::new();
    loops.compute(func, &cfg, &domtree);
    if loops.loops().next().is_none() {
        return;
    }
    let mut leaving = Vec::new();
    for block in func.layout.blocks() {
        let Some(inst) = func.layout.last_inst(block) else { continue };
        if let ir::InstructionData::Brif { arg, blocks, .. } = &func.dfg.insts[inst] {
            let then_b = blocks[0].block(&func.dfg.value_lists);
            let else_b = blocks[1].block(&func.dfg.value_lists);
            if loops.loop_level(else_b).level() < loops.loop_level(then_b).level() {
                leaving.push((inst, *arg));
            }
        }
    }
    for (inst, cond) in leaving {
        // the opposite comparison when the condition is one (so the branch
        // still tests the flags directly), `cond == 0` otherwise
        let compare = match func.dfg.value_def(cond) {
            ir::ValueDef::Result(def, _) => match func.dfg.insts[def] {
                ir::InstructionData::IntCompare { cond: cc, args, .. } => Some((Ok(cc.complement()), args)),
                ir::InstructionData::FloatCompare { cond: cc, args, .. } => Some((Err(cc.complement()), args)),
                _ => None,
            },
            _ => None,
        };
        let mut cur = FuncCursor::new(func).at_inst(inst);
        let not = match compare {
            Some((Ok(cc), [a, b])) => cur.ins().icmp(cc, a, b),
            Some((Err(cc), [a, b])) => cur.ins().fcmp(cc, a, b),
            None => cur.ins().icmp_imm_s(IntCC::Equal, cond, 0),
        };
        if let ir::InstructionData::Brif { arg, blocks, .. } = &mut cur.func.dfg.insts[inst] {
            *arg = not;
            blocks.swap(0, 1);
        }
    }
}

/// For a dividend in `0..=hi` and a divisor `d > 1`: a multiplier `m` and a
/// shift `s` with `n / d == (n * m) >> s` for every such `n`, the product
/// fitting 63 bits — or `None` when the range is too wide for that.
/// With `m = ceil(2^s / d)` and `e = m*d - 2^s`, the quotient is exact while
/// `hi * e < 2^s`.
#[doc(hidden)]
pub fn small_magic(d: u64, hi: u64) -> Option<(u64, u32)> {
    if d < 2 || hi >= 1 << 40 {
        return None;
    }
    for s in 1..63u32 {
        let two = 1u128 << s;
        let m = two.div_ceil(d as u128);
        let e = m * d as u128 - two;
        if (hi as u128) * m >= 1u128 << 63 {
            return None;
        }
        if (hi as u128) * e < two {
            return Some((m as u64, s));
        }
    }
    None
}

/// The multiplier and shift that turn a signed division by the constant `d`
/// (not 0, 1, -1 or a power of two) into a multiplication (Hacker's Delight,
/// 10-1): `q = mulhi(n, m)`, corrected by `n` when the signs of `d` and `m`
/// differ, shifted right by the shift, plus its own sign bit.
#[doc(hidden)]
pub fn div_magic(d: i64) -> (i64, u32) {
    const TWO63: u64 = 1 << 63;
    let ad = d.unsigned_abs();
    let t = TWO63 + ((d as u64) >> 63);
    let anc = t - 1 - t % ad;
    let mut p = 63u32;
    let mut q1 = TWO63 / anc;
    let mut r1 = TWO63 - q1 * anc;
    let mut q2 = TWO63 / ad;
    let mut r2 = TWO63 - q2 * ad;
    loop {
        p += 1;
        q1 = q1.wrapping_mul(2);
        r1 = r1.wrapping_mul(2);
        if r1 >= anc {
            q1 = q1.wrapping_add(1);
            r1 = r1.wrapping_sub(anc);
        }
        q2 = q2.wrapping_mul(2);
        r2 = r2.wrapping_mul(2);
        if r2 >= ad {
            q2 = q2.wrapping_add(1);
            r2 = r2.wrapping_sub(ad);
        }
        let delta = ad - r2;
        if !(q1 < delta || (q1 == delta && r1 == 0)) {
            break;
        }
    }
    let m = q2.wrapping_add(1) as i64;
    (if d < 0 { m.wrapping_neg() } else { m }, p - 64)
}

struct Inner {
    /// Address of the stack limit native code checks ([`Watch::limit`]).
    limit_addr: usize,
    loops: HashMap<LoopKey, LoopEntry>,
    ctx: Box<JitCtx>,
    /// The runtime's count of redefined global bindings when this was made.
    epoch: u64,
    debug: u8,
    stats: Stats,
    /// What the compiler ([`set_alt_compiler`]) answered, per specialization.
    alt: HashMap<FnKey, Option<(usize, Ty)>>,
}

impl Inner {
    /// The state of compiled code on this thread: the context it reports
    /// through, its caches. The code itself is made by the compiler installed
    /// with [`set_alt_compiler`] / [`set_alt_loop_compiler`] (`crates/fogu-fir`),
    /// which owns the code generator.
    fn new(debug: u8, limit_addr: usize) -> Result<Inner, String> {
        Ok(Inner {
            loops: HashMap::new(),
            // (`stack_limit`: where the limit is, for code compiled ahead of time — it cannot
            // carry the address, which is this thread's)
            ctx: Box::new(JitCtx { err: 0, _reserved: 0, stack_limit: limit_addr as i64, line: 0, deopt: 0, resume: 0 }),
            limit_addr,
            epoch: redefine_epoch(),
            debug,
            stats: Stats::default(),
            alt: HashMap::new(),
        })
    }

    /// The entry and return type the alternative compiler gives for this
    /// specialization, if one is installed and takes the function (asked once
    /// per specialization; forgotten with everything else when a global
    /// binding is redefined).
    fn alt_spec(&mut self, f: &Rc<FnValue>, key: FnKey) -> Option<(usize, Ty)> {
        let compile = ALT.get()?;
        if let Some(known) = self.alt.get(&key) {
            return *known;
        }
        let tys: Vec<u8> = key.tys().iter().map(|t| t.code() as u8).collect();
        // (`checked`: a run with a deadline — the code checks the limit at every turn of a loop)
        let t0 = Instant::now();
        REFUSAL.with(|r| *r.borrow_mut() = None);
        let got = compile(f, &tys, self.limit_addr, OFF_LINE, key.checked).map(|(addr, ret)| (addr, Ty::from_code(ret as u64)));
        let us = t0.elapsed().as_micros();
        self.stats.compile_time_us += us;
        match got {
            Some(_) => {
                self.stats.fns_compiled += 1;
                self.log(format!("function '{}' compiled in {}µs", f.name, us));
            }
            None => {
                let why = take_refusal();
                self.log(format!("function '{}' not compiled: {}", f.name, why));
                self.stats.bails.push(format!("fn {}: {}", f.name, why));
            }
        }
        self.alt.insert(key, got);
        got
    }

    fn log(&self, msg: impl AsRef<str>) {
        if self.debug >= 1 {
            eprintln!("[jit] {}", msg.as_ref());
        }
    }

    // ------------------------------------------------------------------
    // Functions
    // ------------------------------------------------------------------

    // ------------------------------------------------------------------
    // Loops
    // ------------------------------------------------------------------

}

// ======================================================================
// Auxiliary syntactic analyses
// ======================================================================

/// Does a numeric JIT type satisfy a type annotation?
fn annotation_ok(ty: &TypeExpr, t: Ty) -> bool {
    matches!(annotation_check(ty, t), Ann::Ok)
}

/// What a type annotation asks of a value of a numeric JIT type.
enum Ann {
    /// Always satisfied.
    Ok,
    /// Never (or not decidable here): the interpreter runs it and reports.
    No,
    /// A sized integer (`int8`…): satisfied when the int is in `lo..=hi`.
    Range(i64, i64, String, ops::Sized),
}

fn annotation_check(ty: &TypeExpr, t: Ty) -> Ann {
    match ty {
        TypeExpr::Any => Ann::Ok,
        TypeExpr::Named(n) => match (n.as_str(), t, ops::Sized::from_name(n)) {
            ("int", Ty::Int, _) | ("float", Ty::Float | Ty::Int, _) | ("bool", Ty::Bool, _) => Ann::Ok,
            (_, Ty::Float | Ty::Int, Some(k)) if k.is_float() => Ann::Ok,
            (_, Ty::Int, Some(ops::Sized::I64)) => Ann::Ok,
            (_, Ty::Int, Some(k)) => match k.range() {
                Some((lo, hi)) => Ann::Range(lo, hi, n.clone(), k),
                None => Ann::No,
            },
            _ => Ann::No,
        },
        // numbers are never nil
        TypeExpr::Optional(inner) => annotation_check(inner, t),
        TypeExpr::Union(ts) if ts.iter().any(|x| annotation_ok(x, t)) => Ann::Ok,
        _ => Ann::No,
    }
}

/// Where an annotation stands: a declaration, a parameter, the result of a
/// function (with the name each message gives).
#[doc(hidden)]
pub enum AnnSite<'a> {
    Let(&'a str),
    Param(&'a str),
    Return(&'a str),
}

/// What an annotation asks of a number of a known type, as this JIT decides it.
#[doc(hidden)]
pub enum AnnOut {
    /// nothing: the value always satisfies it
    Ok,
    /// the int becomes the float the annotation asks for (a declaration only)
    IntAsFloat,
    /// never, or not decidable here: the interpreter runs it and reports
    No,
    /// a sized integer: satisfied when the int is in `lo..=hi`; else this message
    Range { lo: i64, hi: i64, message: String },
}

/// [`annotation_check`] and the rules around it (an int under a float
/// annotation, the text of each error), for a compiler outside this module
/// (`crates/fogu-fir`). `value`: 1 int, 2 float, 3 bool.
#[doc(hidden)]
pub fn annotation_for(ty: &TypeExpr, value: u8, site: &AnnSite) -> AnnOut {
    let mut t = match value {
        1 => Ty::Int,
        2 => Ty::Float,
        3 => Ty::Bool,
        _ => return AnnOut::No,
    };
    let mut as_float = false;
    if t == Ty::Int {
        match (site, super::interpreter::float_annotation(ty)) {
            // an int under a float annotation is that float (`interpreter::as_annotated`)
            (AnnSite::Let(_), Some(false)) => {
                t = Ty::Float;
                as_float = true;
            }
            // (float32, a parameter, a result: this specialization is left to the interpreter)
            (_, Some(_)) => return AnnOut::No,
            _ => {}
        }
    }
    match annotation_check(ty, t) {
        Ann::Ok if as_float => AnnOut::IntAsFloat,
        Ann::Ok => AnnOut::Ok,
        Ann::No => AnnOut::No,
        Ann::Range(lo, hi, n, k) => {
            let got = ops::out_of_range(&n, k);
            let message = match site {
                AnnSite::Let(name) => format!("type mismatch: variable '{}' is declared as {}, got {}", name, ty, got),
                AnnSite::Param(name) => format!("type mismatch: parameter '{}' expects {}, got {}", name, ty, got),
                AnnSite::Return(name) => format!("type mismatch: function '{}' must return {}, got {}", name, ty, got),
            };
            AnnOut::Range { lo, hi, message }
        }
    }
}

/// The function compiled code calls after a fallible typed native (`typed_check`).
#[doc(hidden)]
pub fn typed_check_addr() -> usize {
    typed_check as *const () as usize
}

/// The names a loop mentions (`cond`: of a `while`), as [`Jit::run_loop`] looks them up:
/// what the bytecode VM must lend it from its registers (`vm::LoopSite`).
pub(crate) fn loop_names(cond: Option<&Expr>, body: &Stmt) -> HashSet<String> {
    let mut set = HashSet::new();
    if let Some(c) = cond {
        collect_names(&mut set, &Stmt::Expr(c.clone()));
    }
    collect_names(&mut set, body);
    set
}

/// All mentioned identifiers (over-approximation of a loop's free
/// variables).
fn collect_names(out: &mut HashSet<String>, s: &Stmt) {
    fn ex(out: &mut HashSet<String>, e: &Expr) {
        match e {
            Expr::Ident(n) => {
                out.insert(n.text.clone());
            }
            Expr::List(v) | Expr::Tuple(v) => v.iter().for_each(|x| ex(out, x)),
            Expr::Map(v) => v.iter().for_each(|(_, x)| ex(out, x)),
            Expr::Unary { right, .. } => ex(out, right),
            Expr::Binary { left, right, .. } | Expr::Logical { left, right, .. } => {
                ex(out, left);
                ex(out, right);
            }
            Expr::Range { start, end } => {
                ex(out, start);
                ex(out, end);
            }
            Expr::Index { target, index } => {
                ex(out, target);
                ex(out, index);
            }
            Expr::Access { target, .. } | Expr::OptAccess { target, .. } => ex(out, target),
            Expr::Template(parts) => parts.iter().for_each(|x| ex(out, x)),
            Expr::DynImport(spec) => ex(out, spec),
            Expr::OptChain(inner) => ex(out, inner),
            Expr::Call { callee, args } => {
                ex(out, callee);
                args.iter().for_each(|x| ex(out, x));
            }
            Expr::Assign { target, value, .. } => {
                ex(out, target);
                ex(out, value);
            }
            Expr::New { args, .. } => args.iter().for_each(|x| ex(out, x)),
            Expr::Fg { call } => ex(out, call),
            Expr::Chan { buffer } => {
                if let Some(b) = buffer {
                    ex(out, b)
                }
            }
            Expr::Recv { chan } => ex(out, chan),
            Expr::Match { subject, arms } => {
                ex(out, subject);
                for a in arms {
                    pat(out, &a.pattern);
                    ex(out, &a.body);
                }
            }
            Expr::Try { expr } => ex(out, expr),
            Expr::Block { body, value } => {
                for s in body.iter() {
                    collect_names(out, s);
                }
                ex(out, value);
            }
            _ => {}
        }
    }
    fn pat(out: &mut HashSet<String>, p: &Pattern) {
        match p {
            Pattern::Literal(e) => ex(out, e),
            Pattern::IdentBind { guard: Some(g), .. } => ex(out, g),
            Pattern::Or(v) => v.iter().for_each(|x| pat(out, x)),
            _ => {}
        }
    }
    match s {
        Stmt::Let { init, .. } => ex(out, init),
        Stmt::CheckType { name, .. } => {
            out.insert(name.clone());
        }
        Stmt::Expr(e) => ex(out, e),
        Stmt::Block(b) => b.iter().for_each(|x| collect_names(out, x)),
        Stmt::If { cond, then_branch, else_branch } => {
            ex(out, cond);
            collect_names(out, then_branch);
            if let Some(e) = else_branch {
                collect_names(out, e);
            }
        }
        Stmt::While { cond, body, .. } => {
            ex(out, cond);
            collect_names(out, body);
        }
        Stmt::For { iter, body, .. } => {
            ex(out, iter);
            collect_names(out, body);
        }
        Stmt::Return(Some(e)) => ex(out, e),
        Stmt::MatchStmt { subject, arms } => {
            ex(out, subject);
            for a in arms {
                pat(out, &a.pattern);
                ex(out, &a.body);
            }
        }
        _ => {}
    }
}

// ======================================================================
// Code generator
// ======================================================================

// ======================================================================
// Public API
// ======================================================================

pub enum LoopKind<'a> {
    While { cond: &'a Expr, body: &'a Stmt },
    For { var: &'a str, body: &'a Stmt, lo: i64, hi: i64 },
    /// `for var in list`, over the interpreter's snapshot of the list.
    ForList { var: &'a str, body: &'a Stmt, items: &'a [Value] },
    /// `for var in list`, over the interpreter's snapshot of a sized list
    /// (`runtime/array.rs`): the same compiled loop, reading the elements
    /// from the compact storage.
    ForArray { var: &'a str, body: &'a Stmt, items: &'a super::array::TypedArray },
}

pub enum LoopOutcome {
    /// Not compilable (or JIT disabled): continue in the interpreter.
    Skip,
    /// The loop ran to completion in native code.
    Done,
    /// A speculation failed before any side effect of iteration `n` (the
    /// range value or the list index; 0 for `while`): the variables are
    /// written back and the interpreter continues from that iteration.
    Deopt(i64),
    Err(String),
}

pub struct Jit {
    cfg: JitConfig,
    inner: Option<Inner>,
    init_failed: bool,
    /// Calls of each function body so far. The `Weak` keeps the body's address
    /// from being given to another body while the count exists (a `fogu:vm` context
    /// that ended frees its functions, P07): a new function never inherits the
    /// count — nor a failed compilation — of a dead one at the same address.
    counts: HashMap<usize, (u32, std::rc::Weak<Vec<Stmt>>)>,
    /// `counts.len()` at which the counts of dead bodies are dropped.
    prune_at: usize,
    loop_names: HashMap<u32, Rc<Vec<String>>>,
    /// The stack limit of the native code, shared with the watchdog.
    watch: std::sync::Arc<Watch>,
    /// The watchdog knows `watch` (from the first run with a deadline on).
    watched: bool,
}

impl Jit {
    /// The count of a body called for the first time (cold: once per function).
    #[cold]
    #[inline(never)]
    fn count_new(&mut self, f: &FnValue) -> &mut u32 {
        if self.counts.len() >= self.prune_at {
            // bodies that no longer exist: their counts and their specializations. A
            // compiled one goes too: the alternative compiler keeps the bodies it compiled
            // alive, except those of a released scope (`forget_scope`), and once the
            // count's weak reference is gone the address may be another body's
            self.counts.retain(|_, (_, body)| body.strong_count() > 0);
            if let Some(inner) = self.inner.as_mut() {
                let alive = &self.counts;
                inner.alt.retain(|k, _| alive.contains_key(&k.ptr));
            }
            self.prune_at = (self.counts.len() * 2).max(4096);
        }
        let ptr = Rc::as_ptr(&f.body) as usize;
        &mut self.counts.entry(ptr).or_insert_with(|| (0, Rc::downgrade(&f.body))).0
    }

    pub fn new() -> Self {
        Jit {
            cfg: config(),
            inner: None,
            init_failed: false,
            counts: HashMap::new(),
            prune_at: 4096,
            loop_names: HashMap::new(),
            watch: std::sync::Arc::new(Watch {
                armed: std::sync::Mutex::new(None),
                limit: std::sync::atomic::AtomicI64::new(0),
            }),
            watched: false,
        }
    }

    /// Before native code runs: its stack limit and, with a deadline, the
    /// watchdog that will stop it.
    fn enter(&mut self, deadline: Option<u64>) {
        // native frames may go down to the limit of this thread / task (it
        // already leaves a margin for the helpers and the error path)
        self.watch.limit.store(sched::stack_limit() as i64, std::sync::atomic::Ordering::Relaxed);
        if let Some(d) = deadline {
            if !self.watched {
                self.watched = true;
                watch_register(&self.watch);
            }
            *self.watch.armed.lock().unwrap_or_else(|p| p.into_inner()) = Some(d);
            watch_wake();
        }
    }

    /// After native code ran: was it stopped by its deadline?
    fn leave(&mut self, deadline: Option<u64>) -> bool {
        if deadline.is_none() {
            return false;
        }
        *self.watch.armed.lock().unwrap_or_else(|p| p.into_inner()) = None;
        self.watch.limit.load(std::sync::atomic::Ordering::SeqCst) == LIMIT_STOP
    }

    pub fn enabled(&self) -> bool {
        self.cfg.enabled
    }

    pub fn loop_threshold(&self) -> u32 {
        self.cfg.loop_threshold.max(1)
    }

    fn inner(&mut self) -> Option<&mut Inner> {
        if self.init_failed {
            return None;
        }
        if let Some(i) = &self.inner {
            if i.epoch != redefine_epoch() {
                // A global binding was redefined: compiled code may have
                // assumed the old value. Start from scratch.
                let dbg = i.debug;
                if dbg >= 1 {
                    eprintln!("[jit] global binding redefined: cache invalidated");
                }
                self.inner = None;
            }
        }
        if self.inner.is_none() {
            let t0 = Instant::now();
            match Inner::new(self.cfg.debug, &self.watch.limit as *const _ as usize) {
                Ok(i) => {
                    if self.cfg.debug >= 1 {
                        eprintln!("[jit] ready in {}µs", t0.elapsed().as_micros());
                    }
                    self.inner = Some(i)
                }
                Err(e) => {
                    if self.cfg.debug >= 1 {
                        eprintln!("[jit] unavailable on this system: {}", e);
                    }
                    self.init_failed = true;
                    return None;
                }
            }
        }
        self.inner.as_mut()
    }

    fn set_limits(inner: &mut Inner) {
        inner.ctx.err = 0;
        inner.ctx.deopt = 0;
        inner.ctx.resume = 0;
        inner.ctx.line = 0;
    }

    /// Last line recorded by native code (for error messages).
    pub fn last_line(&self) -> u32 {
        self.inner.as_ref().map(|i| i.ctx.line as u32).unwrap_or(0)
    }

    /// Has the body at `body` (the address of its `Block`) native code for some
    /// argument types? The VM asks once per function, after its first calls.
    pub fn compiled(&self, body: usize) -> bool {
        self.inner.as_ref().is_some_and(|i| i.alt.iter().any(|(k, code)| k.ptr == body && code.is_some()))
    }

    /// Number of interpreted calls before a function is compiled.
    pub fn call_threshold(&self) -> u32 {
        self.cfg.call_threshold
    }

    /// Tries to run the function natively. `None` = use the interpreter.
    ///
    /// `deadline` ([`deadline_ns`]) is the deadline of the running `fogu:vm`
    /// code, if it has one: the native code is stopped when it passes (the
    /// error is then [`ops::ERR_CANCEL`]).
    pub fn call_fn(&mut self, f: &Rc<FnValue>, args: &[Value], deadline: Option<u64>) -> Option<Result<Value, String>> {
        if !self.cfg.enabled
            || args.len() != f.params.len()
            || args.len() > MAX_ARGS
            || rest_param(&f.params).is_some()
        {
            return None;
        }
        let mut mask = 0u64;
        for (i, a) in args.iter().enumerate() {
            mask |= Ty::of_value(a)?.code() << (2 * i);
        }
        let key = FnKey { ptr: Rc::as_ptr(&f.body) as usize, mask, n: args.len() as u8, checked: deadline.is_some() };

        // Only compile after a few interpreted calls.
        let c = match self.counts.get_mut(&key.ptr) {
            Some(c) => &mut c.0,
            None => self.count_new(f),
        };
        *c += 1;
        if *c < self.cfg.call_threshold {
            return None;
        }

        // Already rejected: answer before entering the (stack-hungry)
        // compile path, so tasks calling it keep a small stack.
        if let Some(i) = &self.inner {
            if i.epoch == redefine_epoch() && matches!(i.alt.get(&key), Some(None)) {
                return None;
            }
        }
        let inner = self.inner()?;
        let (addr, ret) = inner.alt_spec(f, key)?;

        let mut argbuf = [0u64; MAX_ARGS];
        for (i, a) in args.iter().enumerate() {
            argbuf[i] = match a {
                Value::Int(n) => *n as u64,
                Value::Float(x) => x.to_bits(),
                Value::Bool(b) => *b as u64,
                _ => return None,
            };
        }
        let mut out: u64 = 0;
        Self::set_limits(inner);
        inner.stats.native_calls += 1;
        let ctx: *mut JitCtx = &mut *inner.ctx;
        self.enter(deadline);
        let thunk: extern "C" fn(*mut JitCtx, *const u64, *mut u64) =
            unsafe { std::mem::transmute(addr) };
        thunk(ctx, argbuf.as_ptr(), &mut out);
        let stopped = self.leave(deadline);

        // SAFETY: `ctx` is the context of `self.inner`, which `enter` / `leave` do not touch.
        let err = unsafe { (*ctx).err };
        if err != 0 {
            if stopped && err == ops::CODE_STACK {
                return Some(Err(ops::ERR_CANCEL.to_string()));
            }
            return Some(Err(ops::code_message(err).to_string()));
        }
        Some(Ok(match ret {
            Ty::Int => Value::Int(out as i64),
            Ty::Float => Value::Float(f64::from_bits(out)),
            Ty::Bool => Value::Bool(out & 0xff != 0),
            // functions never return lists, maps or texts (they are only loop slots)
            Ty::Unit | Ty::List | Ty::Map | Ty::Str => Value::Nil,
        }))
    }

    /// Tries to compile and run the loop from the current state of `env`.
    pub fn run_loop(
        &mut self,
        id: u32,
        kind: LoopKind,
        env: &Rc<RefCell<Environment>>,
        deadline: Option<u64>,
    ) -> LoopOutcome {
        if !self.cfg.enabled {
            return LoopOutcome::Skip;
        }
        let names = match self.loop_names.get(&id) {
            Some(n) => Rc::clone(n),
            None => {
                let mut set = HashSet::new();
                match &kind {
                    LoopKind::While { cond, body } => {
                        let tmp = Stmt::Expr((*cond).clone());
                        collect_names(&mut set, &tmp);
                        collect_names(&mut set, body);
                    }
                    LoopKind::For { body, .. } | LoopKind::ForList { body, .. } | LoopKind::ForArray { body, .. } => collect_names(&mut set, body),
                }
                let mut v: Vec<String> = set.into_iter().collect();
                v.sort();
                let rc = Rc::new(v);
                self.loop_names.insert(id, Rc::clone(&rc));
                rc
            }
        };

        // free numeric variables that must go through slots
        let mut slots: Vec<(String, Ty, bool)> = Vec::new();
        let mut init: Vec<u64> = Vec::new();
        let mut spec: Vec<(String, Ty)> = Vec::new();
        let mut packed: Vec<(String, u8)> = Vec::new();
        let mut frozen: Vec<String> = Vec::new();
        for n in names.iter() {
            if let Some(b) = env.borrow().lookup(n) {
                // a list or map: its pointer (the environment keeps it alive); the
                // type of its first element/value is what the loop speculates
                if let Value::List(l) = &b.value {
                    if super::value::is_frozen(l) {
                        frozen.push(n.clone());
                    }
                    slots.push((n.clone(), Ty::List, false));
                    init.push(Rc::as_ptr(l) as u64);
                    if let Some(t) = l.borrow().first().and_then(Ty::of_value) {
                        spec.push((n.clone(), t));
                    }
                    continue;
                }
                // a sized list: the same slot, its address tagged (`list_ref`);
                // the element type is the one of its kind, not a guess
                if let Value::Array(a) = &b.value {
                    use super::array::Elem;
                    let held = super::value::is_frozen(a);
                    let arr = a.borrow();
                    let t = match arr.kind() {
                        Elem::Char => None,
                        Elem::Bool => Some(Ty::Bool),
                        Elem::Float => Some(Ty::Float),
                        Elem::Int => Some(Ty::Int),
                        Elem::Num(k) => Some(if k.is_float() { Ty::Float } else { Ty::Int }),
                    };
                    // a list of chars has no numeric elements: not a slot
                    if let Some(t) = t {
                        if held {
                            frozen.push(n.clone());
                        }
                        slots.push((n.clone(), Ty::List, false));
                        init.push(Rc::as_ptr(a) as u64 | PACKED_TAG as u64);
                        spec.push((n.clone(), t));
                        packed.push((n.clone(), arr.store_class()));
                    }
                    continue;
                }
                if let Value::Map(m) = &b.value {
                    if super::value::is_frozen(m) {
                        frozen.push(n.clone());
                    }
                    slots.push((n.clone(), Ty::Map, false));
                    init.push(Rc::as_ptr(m) as u64);
                    if let Some(t) = m.borrow().values().next().and_then(Ty::of_value) {
                        spec.push((n.clone(), t));
                    }
                    continue;
                }
                if let Some(t) = Ty::of_value(&b.value) {
                    if b.mutable || !b.stable {
                        slots.push((n.clone(), t, b.mutable));
                        init.push(match &b.value {
                            Value::Int(x) => *x as u64,
                            Value::Float(x) => x.to_bits(),
                            Value::Bool(x) => *x as u64,
                            _ => 0,
                        });
                    }
                }
            }
        }
        let mut elem = None;
        match &kind {
            LoopKind::For { lo, hi, .. } => {
                init.push(*lo as u64);
                init.push(*hi as u64);
            }
            LoopKind::ForList { items, .. } => {
                elem = match items.first() {
                    Some(Value::Str(_)) => Some(Ty::Str),
                    Some(v) => Ty::of_value(v),
                    None => None,
                };
                if elem.is_none() {
                    return LoopOutcome::Skip;
                }
                init.push(items.as_ptr() as u64);
                init.push(items.len() as u64);
            }
            LoopKind::ForArray { items, .. } => {
                use super::array::Elem;
                // the element type is the one of the list's kind
                elem = match items.kind() {
                    Elem::Char => None,
                    Elem::Bool => Some(Ty::Bool),
                    Elem::Float => Some(Ty::Float),
                    Elem::Int => Some(Ty::Int),
                    Elem::Num(k) => Some(if k.is_float() { Ty::Float } else { Ty::Int }),
                };
                if elem.is_none() {
                    return LoopOutcome::Skip;
                }
                // the snapshot itself: the loop is compiled with the helpers that read it
                init.push(*items as *const super::array::TypedArray as u64);
                init.push(items.len() as u64);
            }
            LoopKind::While { .. } => {}
        }

        let key = LoopKey {
            id,
            kind: match kind {
                LoopKind::While { .. } => 0,
                LoopKind::For { .. } => 1,
                LoopKind::ForList { .. } | LoopKind::ForArray { .. } => 2,
            },
            slots: slots.clone(),
            spec,
            packed,
            frozen,
            elem,
            elem_packed: matches!(kind, LoopKind::ForArray { .. }),
            checked: deadline.is_some(),
            small: matches!(kind, LoopKind::For { lo, hi, .. } if lo >= 0 && hi <= SMALL_BOUND),
        };

        let Some(inner) = self.inner() else {
            return LoopOutcome::Skip;
        };

        if !inner.loops.contains_key(&key) {
            let t0 = Instant::now();
            // the alternative compiler first: a loop of numbers only, without a deadline
            let alt = match ALT_LOOP.get() {
                Some(compile) => {
                    let code = |t: &Ty| match t {
                        Ty::Int => 1u8,
                        Ty::Float => 2,
                        Ty::Bool => 3,
                        Ty::List => 4,
                        Ty::Map => 5,
                        Ty::Str => 6,
                        Ty::Unit => 0,
                    };
                    let coded: Vec<(String, u8, bool)> = slots.iter().map(|(n, t, m)| (n.clone(), code(t), *m)).collect();
                    let spec: Vec<(String, u8)> = key.spec.iter().map(|(n, t)| (n.clone(), code(t))).collect();
                    compile(&AltLoop {
                        kind: &kind,
                        env,
                        slots: &coded,
                        spec: &spec,
                        elem: key.elem.as_ref().map(code).unwrap_or(0),
                        packed: &key.packed,
                        frozen: &key.frozen,
                        elem_packed: key.elem_packed,
                        checked: key.checked,
                        limit_addr: inner.limit_addr,
                        line_offset: OFF_LINE,
                        resume_offset: OFF_RESUME,
                        deopt_offset: OFF_DEOPT,
                    })
                }
                _ => None,
            };
            let entry = match alt {
                Some((addr, assigned)) => {
                    inner.stats.loops_compiled += 1;
                    let us = t0.elapsed().as_micros();
                    inner.stats.compile_time_us += us;
                    inner.log(format!("loop #{} compiled in {}µs ({} variables)", id, us, slots.len()));
                    LoopEntry::Done { addr, assigned }
                }
                None => {
                    let why = take_refusal();
                    inner.log(format!("loop #{} not compiled: {}", id, why));
                    inner.stats.bails.push(format!("loop #{}: {}", id, why));
                    LoopEntry::Failed
                }
            };
            inner.loops.insert(key.clone(), entry);
        }

        let (addr, assigned) = match inner.loops.get(&key) {
            Some(LoopEntry::Done { addr, assigned }) => (*addr, assigned.clone()),
            _ => return LoopOutcome::Skip,
        };

        Self::set_limits(inner);
        inner.stats.native_loops += 1;
        let ctx: *mut JitCtx = &mut *inner.ctx;
        self.enter(deadline);
        let f: extern "C" fn(*mut JitCtx, *mut u64) -> i64 = unsafe { std::mem::transmute(addr) };
        let rc = f(ctx, init.as_mut_ptr());
        let stopped = self.leave(deadline);
        let Some(inner) = self.inner.as_mut() else {
            return LoopOutcome::Skip;
        };

        // On error (and on deopt) the modified variables are also written back
        // (the native code already wrote them to the slots before leaving).
        let failed = (inner.ctx.err != 0).then(|| {
            if stopped && inner.ctx.err == ops::CODE_STACK {
                ops::ERR_CANCEL.to_string()
            } else {
                ops::code_message(inner.ctx.err).to_string()
            }
        });
        for (i, (name, ty, _)) in slots.iter().enumerate() {
            if assigned[i] {
                let v = match ty {
                    Ty::Int => Value::Int(init[i] as i64),
                    Ty::Float => Value::Float(f64::from_bits(init[i])),
                    Ty::Bool => Value::Bool(init[i] & 0xff != 0),
                    // list/map slots are never assigned (they can't be reassigned in the loop)
                    Ty::Unit | Ty::List | Ty::Map | Ty::Str => Value::Nil,
                };
                if let Err(e) = env.borrow_mut().assign(name, v) {
                    return LoopOutcome::Err(e);
                }
            }
        }
        if let Some(e) = failed {
            return LoopOutcome::Err(e);
        }
        if rc == 1 {
            let at = inner.ctx.resume;
            inner.stats.deopts += 1;
            inner.log(format!("loop #{} left native code at iteration {} (speculation failed)", id, at));
            return LoopOutcome::Deopt(at);
        }
        LoopOutcome::Done
    }

    pub fn report(&self) -> String {
        if !self.cfg.enabled {
            return "[jit] disabled (--no-jit / FOGU_JIT=0)".into();
        }
        let Some(i) = &self.inner else {
            return "[jit] no compilation was needed".into();
        };
        let s = &i.stats;
        let mut out = format!(
            "[jit] compiled functions: {} | compiled loops: {} | native calls: {} | native loops: {} | deopts: {} | compile time: {:.2} ms",
            s.fns_compiled,
            s.loops_compiled,
            s.native_calls,
            s.native_loops,
            s.deopts,
            s.compile_time_us as f64 / 1000.0
        );
        let mut seen = HashSet::new();
        for b in &s.bails {
            if seen.insert(b.clone()) {
                out.push_str(&format!("\n[jit]   gave up: {}", b));
            }
        }
        out
    }
}

impl Default for Jit {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod div_magic_tests {
    use super::div_magic;

    /// What the code `div_const` emits computes, for a divisor that is not a
    /// power of two.
    fn div(n: i64, d: i64) -> i64 {
        let (m, s) = div_magic(d);
        let mut q = ((n as i128 * m as i128) >> 64) as i64;
        if d > 0 && m < 0 {
            q = q.wrapping_add(n);
        } else if d < 0 && m > 0 {
            q = q.wrapping_sub(n);
        }
        q >>= s;
        q.wrapping_add(((q as u64) >> 63) as i64)
    }

    #[test]
    fn matches_the_division_instruction() {
        let mut divisors: Vec<i64> = vec![3, 5, 6, 7, 9, 10, 11, 12, 25, 100, 125, 641, 1000, 65537, 1_000_000_007];
        divisors.extend([i64::MAX, i64::MAX - 1, (1 << 62) + 1, (1 << 62) - 1, (1 << 33) + 3]);
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as i64
        };
        for _ in 0..200 {
            let d = next() >> (next() & 63);
            if d != 0 && d != -1 && d != i64::MIN && !d.unsigned_abs().is_power_of_two() {
                divisors.push(d);
            }
        }
        let mut values: Vec<i64> = vec![0, 1, -1, 2, -2, i64::MAX, i64::MIN, i64::MAX - 1, i64::MIN + 1];
        for _ in 0..2000 {
            values.push(next() >> (next() & 63));
        }
        for &d in divisors.iter().chain(divisors.iter().map(|d| -*d).collect::<Vec<_>>().iter()) {
            for &n in &values {
                for n in [n, n.wrapping_mul(d), n.wrapping_mul(d).wrapping_add(1), n.wrapping_mul(d).wrapping_sub(1)] {
                    assert_eq!(div(n, d), n.wrapping_div(d), "{} / {}", n, d);
                }
            }
        }
    }
}

#[cfg(test)]
mod small_magic_tests {
    use super::small_magic;

    #[test]
    fn exact_over_the_range() {
        for d in [3u64, 5, 6, 7, 9, 10, 11, 12, 13, 100, 641, 1000, 65537, 1_000_003] {
            for hi in [1u64, 6, 7, 255, 65535, 1_000_000, 20_000_000, 4_294_967_295, (1 << 40) - 1] {
                let Some((m, s)) = small_magic(d, hi) else { continue };
                let check = |n: u64| assert_eq!((n * m) >> s, n / d, "n={} d={} hi={}", n, d, hi);
                for n in 0..=hi.min(200_000) {
                    check(n);
                }
                // around every multiple near the top, where the error is largest
                let top = hi / d * d;
                for k in 0..2000u64 {
                    let base = top.saturating_sub(k * d);
                    for n in [base.saturating_sub(1), base, base + 1] {
                        if n <= hi {
                            check(n);
                        }
                    }
                }
                check(hi);
            }
        }
        assert!(small_magic(7, 20_000_000).is_some());
        assert!(small_magic(7, u64::MAX >> 1).is_none());
    }
}
