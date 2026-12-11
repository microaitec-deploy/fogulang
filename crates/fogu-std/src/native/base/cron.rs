//! `fogu:cron` module — task scheduling.
//!
//! Usage:
//!
//!   - `cron.every(duration, fn)`  — runs every N ms/s/m/h
//!   - `cron.schedule("*/5 * * * *", fn)` — standard cron expression (5 fields)
//!   - `cron.tick()` — runs the ready jobs; returns how many ran
//!   - `cron.stop()` / `cron.start()` — suspends and resumes every job;
//!     `cron.restart()` — resumes, every wait starting over from now;
//!     `cron.reset()` — every job as if it had just been registered
//!   - `every` and `schedule` return the job: `job.stop()`, `job.start()`,
//!     `job.restart()`, `job.reset()`, `job.remove()`, fields `name running runs`
//!
//! A job that takes longer than its interval: `tick()` runs the jobs one
//! after the other and returns when they have ended, so two runs of a job
//! never overlap, and the runs it missed meanwhile are skipped, not queued
//! (an `every` job keeps its cadence: its next run is the next multiple of
//! the interval that is still ahead). A `tick()` with nothing due costs one
//! comparison, whatever the number of jobs.
//!
//! Clocks: an interval (`every`) is measured on the monotonic clock, so setting
//! the system clock (NTP correcting a drift, a VM resuming) does not make
//! `every` jobs late or early; on Linux and macOS the time the machine spends
//! asleep does not count toward an interval either. A cron expression
//! (`schedule`) names times of the calendar and follows the wall clock.
//!
//! Since the runtime is synchronous and `Value` is not `Send`, the scheduler
//! does **not** run in the background on its own: the Fogu program must call
//! `cron.tick()` periodically (e.g. inside `while true { cron.tick(); time.delay(100ms) }`).
//!
//! A ready-made loop:
//!
//! ```fogu
//! import cron from "fogu:cron"
//! import time from "fogu:time"
//!
//! cron.every(2s, fn() { print("ping") })
//!
//! while true {
//!     cron.tick()
//!     time.delay(100ms)
//! }
//! ```

use std::cell::RefCell;
use ahash::AHashMap as HashMap;
use std::rc::Rc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::runtime::value::{ModuleValue, Value};

use crate::native::math::nfn;
use crate::native::object::{FoguObject, NativeObjectRef};

// ---------- Global registry (one instance per process) ----------

thread_local! {
    static JOBS: RefCell<Vec<Job>> = RefCell::new(Vec::new());
    static JOBS_PTR: RefCell<Option<Rc<RefCell<Vec<Job>>>>> = RefCell::new(None);
    /// `cron.stop()`: no job runs until `cron.start()`.
    static STOPPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static NEXT_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
    /// When the first running `every` job is due (monotonic clock) and the
    /// first running `schedule` job (wall clock), so that a `tick()` before
    /// them costs one comparison whatever the number of jobs. `UNKNOWN` after
    /// anything that may have changed them: the next `tick()` looks at every job.
    static EARLIEST_MONO: std::cell::Cell<i64> = const { std::cell::Cell::new(UNKNOWN) };
    static EARLIEST_WALL: std::cell::Cell<i64> = const { std::cell::Cell::new(UNKNOWN) };
}

const UNKNOWN: i64 = i64::MIN;

/// A job was added, removed, stopped, started or given another time.
fn changed() {
    EARLIEST_MONO.with(|e| e.set(UNKNOWN));
    EARLIEST_WALL.with(|e| e.set(UNKNOWN));
}

/// The two clocks, in milliseconds: an `every` job's times are on `mono`, a
/// `schedule` job's on `wall` (see the module's documentation).
#[derive(Clone, Copy)]
struct Now {
    wall: i64,
    mono: i64,
}

impl Now {
    fn read() -> Now {
        Now { wall: wall_ms(), mono: mono_ms() }
    }

    /// The clock `kind`'s times are on.
    fn of(self, kind: &JobKind) -> i64 {
        match kind {
            JobKind::Every { .. } => self.mono,
            JobKind::Schedule { .. } => self.wall,
        }
    }
}

pub struct Job {
    pub kind: JobKind,
    pub func: Value,           // Value::Fn or Value::NativeFn
    /// on the job's clock: monotonic for `every`, wall for `schedule` (`Now::of`)
    pub next_run_ms: i64,
    pub name: String,
    /// what the handle `every` / `schedule` returned refers to
    pub id: u64,
    /// `job.stop()`: registered, but it does not run
    pub running: bool,
    /// how many times it ran (since it was registered or `reset()`)
    pub runs: i64,
}

fn new_id() -> u64 {
    NEXT_ID.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

/// When a job that starts waiting now runs for the first time.
fn first_run(kind: &JobKind, now: Now) -> i64 {
    match kind {
        JobKind::Every { interval_ms } => now.mono.saturating_add(*interval_ms),
        JobKind::Schedule { fields } => next_run_after(fields, now.wall).unwrap_or(i64::MAX),
    }
}

/// What `stop`, `start`, `restart` and `reset` do to a job.
#[derive(Clone, Copy, PartialEq)]
enum Control {
    Stop,
    Start,
    Restart,
    Reset,
}

impl Control {
    fn of(name: &str) -> Option<Control> {
        Some(match name {
            "stop" => Control::Stop,
            "start" => Control::Start,
            "restart" => Control::Restart,
            "reset" => Control::Reset,
            _ => return None,
        })
    }

    /// `start` only changes a job that is stopped: one that is running keeps
    /// its cadence. `restart` and `reset` start the wait over from now.
    fn apply(self, job: &mut Job, now: Now) {
        match self {
            Control::Stop => job.running = false,
            Control::Start => {
                if !job.running {
                    job.running = true;
                    job.next_run_ms = first_run(&job.kind, now);
                }
            }
            Control::Restart => {
                job.running = true;
                job.next_run_ms = first_run(&job.kind, now);
            }
            Control::Reset => {
                job.running = true;
                job.runs = 0;
                job.next_run_ms = first_run(&job.kind, now);
            }
        }
    }
}

/// `cron.stop()` … `cron.reset()`: the scheduler and every job.
fn control_all(c: Control) {
    changed();
    let now = Now::read();
    let was_stopped = STOPPED.with(|s| s.replace(c == Control::Stop));
    JOBS.with(|jobs| {
        for job in jobs.borrow_mut().iter_mut() {
            match c {
                // the jobs keep their own state: `start()` brings back those
                // that were running, without the runs missed meanwhile
                Control::Stop => {}
                Control::Start => {
                    if was_stopped && job.running {
                        job.next_run_ms = first_run(&job.kind, now);
                    }
                }
                Control::Restart => {
                    if job.running {
                        job.next_run_ms = first_run(&job.kind, now);
                    }
                }
                Control::Reset => c.apply(job, now),
            }
        }
    });
}

fn control(c: Control) -> Result<Value, String> {
    control_all(c);
    Ok(Value::Nil)
}

/// The job `every` / `schedule` returned.
struct JobHandle {
    id: u64,
    name: String,
}

impl JobHandle {
    fn with<T>(&self, f: impl FnOnce(&mut Job) -> T) -> Option<T> {
        JOBS.with(|jobs| jobs.borrow_mut().iter_mut().find(|j| j.id == self.id).map(f))
    }
}

impl FoguObject for JobHandle {
    fn name(&self) -> &str {
        "CronJob"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "name" => Some(Value::str(self.name.as_str())),
            // a removed job is not running
            "running" => Some(Value::Bool(self.with(|j| j.running).unwrap_or(false) && !STOPPED.with(|s| s.get()))),
            "runs" => Some(Value::Int(self.with(|j| j.runs).unwrap_or(0))),
            "removed" => Some(Value::Bool(self.with(|_| ()).is_none())),
            _ => None,
        }
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        if !args.is_empty() {
            return Err(format!("CronJob.{}() takes no arguments", method));
        }
        if method == "remove" {
            let id = self.id;
            changed();
            let before = JOBS.with(|jobs| {
                let mut v = jobs.borrow_mut();
                let n = v.len();
                v.retain(|j| j.id != id);
                n != v.len()
            });
            return Ok(Value::Bool(before));
        }
        let Some(c) = Control::of(method) else {
            return Err(format!("method '{}' does not exist on CronJob", method));
        };
        changed();
        let now = Now::read();
        match self.with(|j| c.apply(j, now)) {
            Some(()) => Ok(Value::Nil),
            None => Err(format!("CronJob.{}(): the job '{}' was removed", method, self.name)),
        }
    }
}

fn handle(id: u64, name: &str) -> Value {
    NativeObjectRef::new(JobHandle { id, name: name.to_string() }).to_value()
}

pub enum JobKind {
    /// Simple repetition: fixed interval in ms.
    Every { interval_ms: i64 },
    /// 5-field cron expression.
    Schedule { fields: CronFields },
}

/// A parsed 5-field expression: one bit per allowed value of each field.
#[derive(Clone, Copy)]
pub struct CronFields {
    minute: u64,
    hour: u64,
    day: u64,
    month: u64,
    weekday: u64,
    /// The day-of-month / day-of-week field starts with `*`: as in Vixie cron, when both are
    /// restricted a day matches if EITHER does; when one is `*`, both must.
    day_star: bool,
    weekday_star: bool,
}

// ---------- Module ----------

pub fn build() -> ModuleValue {
    let mut exports = HashMap::new();

    exports.insert(
        "every".into(),
        nfn("every", 2, |args| {
            let ms = as_ms(&args[0])?;
            let func = args[1].clone();
            ensure_callable(&func)?;
            let now = mono_ms();
            let name = format!("every({}ms)", ms);
            let id = new_id();
            let job = handle(id, &name);
            changed();
            JOBS.with(|jobs| {
                jobs.borrow_mut().push(Job {
                    kind: JobKind::Every { interval_ms: ms },
                    func,
                    next_run_ms: now.saturating_add(ms),
                    name,
                    id,
                    running: true,
                    runs: 0,
                })
            });
            Ok(job)
        }),
    );

    exports.insert(
        "schedule".into(),
        nfn("schedule", 2, |args| {
            let expr = match &args[0] {
                Value::Str(s) => s.clone(),
                other => {
                    return Err(format!(
                        "schedule(expr, fn): expr must be str, got '{}'",
                        other.type_name()
                    ))
                }
            };
            let func = args[1].clone();
            ensure_callable(&func)?;
            let fields = parse_cron(&expr)?;
            let now = wall_ms();
            let next = next_run_after(&fields, now).ok_or_else(|| format!("the cron expression '{}' never matches a date", expr))?;
            let name = format!("schedule({})", expr);
            let id = new_id();
            let job = handle(id, &name);
            changed();
            JOBS.with(|jobs| {
                jobs.borrow_mut().push(Job {
                    kind: JobKind::Schedule { fields },
                    func,
                    next_run_ms: next,
                    name,
                    id,
                    running: true,
                    runs: 0,
                })
            });
            Ok(job)
        }),
    );

    // tick() — runs the ready jobs. Running a `Value::Fn` needs the
    // interpreter, so it intercepts `cron.tick()` and runs what
    // `take_ready_jobs` gives it; called without it, this only counts and
    // reschedules them.
    exports.insert("tick".into(), nfn("tick", 0, |_args| Ok(Value::Int(take_ready_jobs().len() as i64))));

    // stop() / start() / restart() / reset() — every job at once.
    exports.insert("stop".into(), nfn("stop", 0, |_args| control(Control::Stop)));
    exports.insert("start".into(), nfn("start", 0, |_args| control(Control::Start)));
    exports.insert("restart".into(), nfn("restart", 0, |_args| control(Control::Restart)));
    exports.insert("reset".into(), nfn("reset", 0, |_args| control(Control::Reset)));

    // running() — false between `cron.stop()` and `cron.start()`.
    exports.insert("running".into(), nfn("running", 0, |_args| Ok(Value::Bool(!STOPPED.with(|s| s.get())))));

    exports.insert(
        "list".into(),
        nfn("list", 0, |_args| {
            let names: Vec<Value> = JOBS.with(|jobs| {
                jobs.borrow()
                    .iter()
                    .map(|j| Value::Str(j.name.clone().into()))
                    .collect()
            });
            Ok(Value::List(Rc::new(RefCell::new(names))))
        }),
    );

    exports.insert(
        "clear".into(),
        nfn("clear", 0, |_args| {
            changed();
            JOBS.with(|jobs| jobs.borrow_mut().clear());
            Ok(Value::Nil)
        }),
    );

    ModuleValue {
        name: "fogu:cron".into(),
        exports: RefCell::new(exports),
    }
}

// ---------- Internal API for the Interpreter ----------

/// Returns (in order) the jobs that are ready right now.
/// Reschedules them immediately for the next cycle.
///
/// The `Interpreter` calls this when it intercepts `cron.tick()`, so that it
/// can run the Fogu functions itself (natives cannot call Fogu code).
///
pub fn take_ready_jobs() -> Vec<Value> {
    // `cron.stop()`: nothing runs, and nothing is rescheduled
    if STOPPED.with(|s| s.get()) {
        return Vec::new();
    }
    // nothing is due yet: no job is looked at, and a clock is read only while a
    // job on it waits
    let (mono_due, wall_due) = (EARLIEST_MONO.with(|e| e.get()), EARLIEST_WALL.with(|e| e.get()));
    if mono_due != UNKNOWN {
        let idle = if mono_due == i64::MAX {
            wall_due == i64::MAX || wall_ms() < wall_due
        } else {
            let mono = mono_ms();
            // with both kinds waiting, the wall clock is read once per millisecond:
            // a cron expression names minutes, and two clock reads per tick cost a
            // tight loop of ticks 14% (macOS)
            mono < mono_due && (wall_due == i64::MAX || wall_within_ms(mono) < wall_due)
        };
        if idle {
            return Vec::new();
        }
    }
    take_ready_at(Now::read())
}

/// The wall clock, read again only when the monotonic clock has moved on to
/// another millisecond since the last reading.
fn wall_within_ms(mono: i64) -> i64 {
    thread_local! {
        static SEEN: std::cell::Cell<(i64, i64)> = const { std::cell::Cell::new((i64::MIN, 0)) };
    }
    SEEN.with(|seen| {
        let (at, wall) = seen.get();
        if at == mono {
            return wall;
        }
        let wall = wall_ms();
        seen.set((mono, wall));
        wall
    })
}

/// The jobs due at `now`, rescheduled: what `take_ready_jobs` does once it
/// has read the clocks (the tests give it their own).
fn take_ready_at(now: Now) -> Vec<Value> {
    let mut ready_funcs = Vec::new();
    let (mut next_mono, mut next_wall) = (i64::MAX, i64::MAX);
    JOBS.with(|jobs| {
        for job in jobs.borrow_mut().iter_mut() {
            if !job.running {
                continue;
            }
            let t = now.of(&job.kind);
            if job.next_run_ms <= t {
                ready_funcs.push(job.func.clone());
                job.next_run_ms = next_after(job, t);
                job.runs += 1;
            }
            match job.kind {
                JobKind::Every { .. } => next_mono = next_mono.min(job.next_run_ms),
                JobKind::Schedule { .. } => next_wall = next_wall.min(job.next_run_ms),
            }
        }
    });
    EARLIEST_MONO.with(|e| e.set(next_mono));
    EARLIEST_WALL.with(|e| e.set(next_wall));
    ready_funcs
}

/// Registers a job from the interpreter (when `cron.every` is called from
/// Fogu, this native function already handles it).
pub fn _unused_marker() {}

// ---------- Helpers ----------

/// The calendar's time: what a cron expression is matched against.
fn wall_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Milliseconds on the monotonic clock since its first reading in the
/// process: what intervals are measured on.
fn mono_ms() -> i64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as i64
}

/// Parses a duration: accepts `Value::Duration`, `Value::Int` (ms) or a
/// `Value::str` such as "2s", "500ms", "5m", "1h".
fn as_ms(v: &Value) -> Result<i64, String> {
    let ms = match v {
        Value::Int(n) => *n,
        Value::Duration(ns) => *ns / 1_000_000,
        Value::Str(s) => parse_duration(s)?,
        other => {
            return Err(format!(
                "expected a duration (2s, int ms or a str like \"2s\"; minimum 1ms), got '{}'",
                other.type_name()
            ))
        }
    };
    if ms < 1 {
        return Err(format!("the interval must be at least 1ms, got {}", v.to_display_string()));
    }
    Ok(ms)
}

/// When a job that just ran runs next. An `every` job keeps its cadence (the
/// next run is counted from the previous one, not from when `tick()` came),
/// skipping the runs it missed.
fn next_after(job: &Job, now: i64) -> i64 {
    match &job.kind {
        JobKind::Every { interval_ms } => {
            let iv = *interval_ms;
            let mut next = job.next_run_ms.saturating_add(iv);
            if next <= now {
                next = next.saturating_add(((now - next) / iv).saturating_add(1).saturating_mul(iv));
            }
            next
        }
        // an expression that matched once matches again within years
        JobKind::Schedule { fields } => next_run_after(fields, now).unwrap_or(i64::MAX),
    }
}

fn parse_duration(s: &str) -> Result<i64, String> {
    let s = s.trim();
    if let Some(num) = s.strip_suffix("ms") {
        return num
            .trim()
            .parse::<i64>()
            .map_err(|e| format!("invalid duration '{}': {}", s, e));
    }
    if let Some(num) = s.strip_suffix('s') {
        return num
            .trim()
            .parse::<i64>()
            .map(|n| n * 1000)
            .map_err(|e| format!("invalid duration '{}': {}", s, e));
    }
    if let Some(num) = s.strip_suffix('m') {
        return num
            .trim()
            .parse::<i64>()
            .map(|n| n * 60_000)
            .map_err(|e| format!("invalid duration '{}': {}", s, e));
    }
    if let Some(num) = s.strip_suffix('h') {
        return num
            .trim()
            .parse::<i64>()
            .map(|n| n * 3_600_000)
            .map_err(|e| format!("invalid duration '{}': {}", s, e));
    }
    s.parse::<i64>()
        .map_err(|e| format!("invalid duration '{}': {}", s, e))
}

fn ensure_callable(v: &Value) -> Result<(), String> {
    match v {
        Value::Fn(_) | Value::NativeFn(_) | Value::BoundMethod(_) => Ok(()),
        other => Err(format!(
            "expected a function, got '{}'",
            other.type_name()
        )),
    }
}

// ---------- Cron parser ----------

fn parse_cron(expr: &str) -> Result<CronFields, String> {
    let expr = expr.trim();
    let expanded = match expr.to_ascii_lowercase().as_str() {
        "@yearly" | "@annually" => "0 0 1 1 *",
        "@monthly" => "0 0 1 * *",
        "@weekly" => "0 0 * * 0",
        "@daily" | "@midnight" => "0 0 * * *",
        "@hourly" => "0 * * * *",
        m if m.starts_with('@') => return Err(format!("unknown cron macro '{}' (use @yearly @monthly @weekly @daily @hourly)", expr)),
        _ => expr,
    };
    let parts: Vec<&str> = expanded.split_whitespace().collect();
    if parts.len() != 5 {
        return Err(format!(
            "a cron expression must have 5 fields (min hour day month weekday), it has {}",
            parts.len()
        ));
    }
    const MONTHS: &[&str] = &["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    const DAYS: &[&str] = &["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
    let mut weekday = parse_field(parts[4], 0, 7, DAYS, 0)?;
    // 7 is Sunday too
    if weekday & (1 << 7) != 0 {
        weekday = (weekday & !(1 << 7)) | 1;
    }
    let f = CronFields {
        minute: parse_field(parts[0], 0, 59, &[], 0)?,
        hour: parse_field(parts[1], 0, 23, &[], 0)?,
        day: parse_field(parts[2], 1, 31, &[], 0)?,
        month: parse_field(parts[3], 1, 12, MONTHS, 1)?,
        weekday,
        day_star: parts[2].starts_with('*'),
        weekday_star: parts[4].starts_with('*'),
    };
    // an expression that never fires (`0 0 31 2 *`) is a mistake, not a job that waits forever
    if !f.day_star && f.weekday_star {
        const LONGEST: [u32; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let possible = (1..=12).any(|m| f.month & (1 << m) != 0 && (1..=LONGEST[m as usize - 1]).any(|d| f.day & (1 << d) != 0));
        if !possible {
            return Err(format!("the cron expression '{}' never matches a date", expr));
        }
    }
    Ok(f)
}

/// One field as a bit set: a list of `*`, `n`, `a-b` or a name, each with an optional `/step`.
/// `names[i]` stands for the value `i + base`.
fn parse_field(s: &str, min: u32, max: u32, names: &[&str], base: u32) -> Result<u64, String> {
    let value = |t: &str| -> Result<u32, String> {
        let lower = t.to_ascii_lowercase();
        if let Some(i) = names.iter().position(|n| *n == lower) {
            return Ok(i as u32 + base);
        }
        if t.contains(['L', 'W', '#', 'l', 'w', '?']) {
            return Err(format!("'{}' in '{}': L, W, # and ? are not supported", t, s));
        }
        let v: u32 = t.parse().map_err(|_| format!("invalid value '{}' in '{}'", t, s))?;
        if v < min || v > max {
            return Err(format!("value {} out of the range {}-{} in '{}'", v, min, max, s));
        }
        Ok(v)
    };
    let mut bits = 0u64;
    for item in s.split(',') {
        let (range, step) = match item.split_once('/') {
            Some((r, st)) => {
                let st: u32 = st.parse().map_err(|_| format!("invalid step '{}' in '{}'", st, s))?;
                if st == 0 {
                    return Err(format!("invalid step 0 in '{}'", s));
                }
                (r, Some(st))
            }
            None => (item, None),
        };
        let (lo, hi) = if range == "*" {
            (min, max)
        } else if let Some((a, b)) = range.split_once('-') {
            let (a, b) = (value(a)?, value(b)?);
            if a > b {
                return Err(format!("invalid range '{}' in '{}'", range, s));
            }
            (a, b)
        } else {
            // `5/15`: from 5 to the end, every 15
            let a = value(range)?;
            (a, if step.is_some() { max } else { a })
        };
        let mut v = lo;
        while v <= hi {
            bits |= 1 << v;
            v += step.unwrap_or(1);
        }
    }
    Ok(bits)
}

/// Determines the next instant (in ms, UTC) at which the cron expression should fire, starting
/// from `after_ms` (exclusive). `None` when no date in the next 28 years matches (the
/// weekday/leap-year cycle: such an expression never fires).
fn next_run_after(f: &CronFields, after_ms: i64) -> Option<i64> {
    let start_minute = after_ms.div_euclid(60_000) + 1;
    let first_day = start_minute.div_euclid(1440);
    let has = |mask: u64, v: u32| mask & (1 << v) != 0;
    for day in first_day..first_day + 366 * 28 + 1 {
        let (_, month, mday) = civil_from_days(day);
        let weekday = (day + 4).rem_euclid(7) as u32; // 1970-01-01 = Thursday (4)
        let (d, w) = (has(f.day, mday), has(f.weekday, weekday));
        let day_ok = if !f.day_star && !f.weekday_star { d || w } else { d && w };
        if !has(f.month, month) || !day_ok {
            continue;
        }
        let from = if day == first_day { start_minute.rem_euclid(1440) as u32 } else { 0 };
        for m in from..1440 {
            if has(f.hour, m / 60) && has(f.minute, m % 60) {
                return Some((day * 1440 + m as i64) * 60_000);
            }
        }
    }
    None
}

// ---------- Civil date ----------

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

// ---------- CronInfo object (optional, for inspection) ----------

pub struct CronInfo;

impl FoguObject for CronInfo {
    fn name(&self) -> &str {
        "CronInfo"
    }

    fn call(&mut self, method: &str, _args: &[Value]) -> Result<Value, String> {
        match method {
            "count" => {
                let n = JOBS.with(|j| j.borrow().len() as i64);
                Ok(Value::Int(n))
            }
            other => Err(format!("method '{}' does not exist", other)),
        }
    }
}

// Avoids an unused warning for NativeObjectRef (only used if CronInfo is
// exposed). The marker is kept.
#[allow(dead_code)]
fn _unused(_: NativeObjectRef) {}

#[cfg(test)]
mod tests {
    use super::{changed, first_run, next_run_after, parse_cron, take_ready_at, Job, JobKind, Now, JOBS};
    use crate::runtime::value::Value;

    const DAY: i64 = 86_400_000;

    #[test]
    fn day_of_month_or_day_of_week() {
        // 1970-01-01 was a Thursday: "the 13th or a Friday" fires on Friday the 2nd
        let f = parse_cron("0 0 13 * 5").unwrap();
        assert_eq!(next_run_after(&f, 0), Some(DAY));
        // with `*` in one of them both must match: Friday the 13th is 1970-02-13
        let f = parse_cron("0 0 */1 * 5").unwrap();
        assert_eq!(next_run_after(&f, 0), Some(DAY));
        let f = parse_cron("0 0 13 * *").unwrap();
        assert_eq!(next_run_after(&f, 0), Some(12 * DAY));
    }

    #[test]
    fn syntax_and_validation() {
        let f = parse_cron("1-10/3 * * * *").unwrap();
        assert_eq!(f.minute, (1 << 1) | (1 << 4) | (1 << 7) | (1 << 10));
        assert_eq!(parse_cron("0 0 * * 7").unwrap().weekday, 1);
        assert_eq!(parse_cron("0 0 * * SUN").unwrap().weekday, 1);
        assert_eq!(parse_cron("0 0 * DEC *").unwrap().month, 1 << 12);
        assert!(parse_cron("0 25-30 * * *").is_err());
        assert!(parse_cron("0 0 31 2 *").is_err());
        assert!(parse_cron("0 0 30 2 *").is_err());
        assert!(parse_cron("0 0 29 2 *").is_ok());
        assert!(parse_cron("0 0 L * *").is_err());
        assert!(parse_cron("@reboot").is_err());
        assert!(parse_cron("*/0 * * * *").is_err());
        // 29 February: the next one after 1970 is in 1972
        let f = parse_cron("0 0 29 2 *").unwrap();
        assert_eq!(next_run_after(&f, 0), Some((365 + 365 + 31 + 28) * DAY));
        // the next minute, not the current one
        let f = parse_cron("* * * * *").unwrap();
        assert_eq!(next_run_after(&f, 59_999), Some(60_000));
        assert_eq!(next_run_after(&f, 60_000), Some(120_000));
    }

    fn job(kind: JobKind, tag: i64, now: Now) -> Job {
        let next_run_ms = first_run(&kind, now);
        Job { kind, func: Value::Int(tag), next_run_ms, name: String::new(), id: tag as u64, running: true, runs: 0 }
    }

    fn tags(v: Vec<Value>) -> Vec<i64> {
        v.into_iter().map(|f| if let Value::Int(n) = f { n } else { -1 }).collect()
    }

    #[test]
    fn every_ignores_the_system_clock_and_schedule_follows_it() {
        // 2026-12-12 12:00:00 UTC on the wall clock; the monotonic clock at 0
        let start = Now { wall: 1_797_076_800_000, mono: 0 };
        JOBS.with(|j| {
            let mut j = j.borrow_mut();
            j.clear();
            j.push(job(JobKind::Every { interval_ms: 100 }, 1, start));
            j.push(job(JobKind::Schedule { fields: parse_cron("0 * * * *").unwrap() }, 2, start));
        });
        changed();
        // the system clock is set back 88 ms while 130 ms pass: the interval is due
        assert_eq!(tags(take_ready_at(Now { wall: start.wall - 88 + 130, mono: 130 })), vec![1]);
        // set forward an hour while 50 ms pass: the expression's hour has come, the interval's has not
        assert_eq!(tags(take_ready_at(Now { wall: start.wall + 3_600_000, mono: 180 })), vec![2]);
        // the interval keeps its cadence on its own clock: 200, then 300
        assert_eq!(tags(take_ready_at(Now { wall: start.wall - 7_200_000, mono: 200 })), vec![1]);
        assert_eq!(tags(take_ready_at(Now { wall: start.wall - 7_200_000, mono: 299 })), Vec::<i64>::new());
        assert_eq!(tags(take_ready_at(Now { wall: start.wall - 7_200_000, mono: 300 })), vec![1]);
        JOBS.with(|j| j.borrow_mut().clear());
    }
}
