//! `fogu:process` module — external processes and the current process (spec §52).
//!
//! ```fogu
//! import process from "fogu:process"
//!
//! const r = process.run("git", ["status", "--short"])?
//! if r.ok { print(r.stdout) } else { print("exit code", r.code, r.stderr) }
//! print(process.shell("echo hello").stdout)
//! ```
//!
//! A non-zero exit code is *not* an error: check `r.ok` / `r.code`. Failing to
//! start the program (not found, no permission) is an operational error.
//!
//! `process.run` returns when the program ends. `process.spawn` returns at once
//! with a `Process`: its `pid`, whether it is still `running`, `wait()`, `stop()`
//! and `kill()`.
//!
//! ```fogu
//! const server = process.spawn("my-server", ["--port", "8080"])?
//! print(server.pid, server.running)
//! const end = server.stop()          // asks it to end, kills it after 5 s
//! print(end.code, end.stopped)
//! ```

use ahash::AHashMap as HashMap;
use std::io::Write;
use std::process::{Command, Stdio};

use crate::runtime::value::Str;
use crate::runtime::value::{ModuleValue, Value};

use crate::native::math::nfn;
use crate::native::object::{FoguObject, NativeObjectRef, Poller};
use crate::native::util::{map, max_args, nfn_var, opt_arg, str_arg, str_list};
use crate::runtime::sched;

pub fn build() -> ModuleValue {
    let mut e: HashMap<String, Value> = HashMap::new();

    e.insert("run".into(), nfn_var("run", 1, run));
    e.insert("spawn".into(), nfn_var("spawn", 1, spawn));
    e.insert("shell".into(), nfn_var("shell", 1, |a| {
        max_args(a, 2, "process.shell")?;
        let line = str_arg(a, 0, "process.shell")?;
        let (prog, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
        let args = vec![
            Value::Str(prog.into()),
            crate::native::util::str_list([flag.to_string(), line]),
            a.get(1).cloned().unwrap_or(Value::Nil),
        ];
        run(&args)
    }));
    e.insert("env".into(), nfn_var("env", 0, |a| {
        max_args(a, 1, "process.env")?;
        match opt_arg(a, 0) {
            None => Ok(env_map()),
            Some(_) => {
                let k = str_arg(a, 0, "process.env")?;
                Ok(std::env::var(&k).map(Value::str).unwrap_or(Value::Nil))
            }
        }
    }));
    e.insert("setEnv".into(), nfn("setEnv", 2, |a| {
        let k = str_arg(a, 0, "process.setEnv")?;
        let v = str_arg(a, 1, "process.setEnv")?;
        // SAFETY: Fogu programs run on a single interpreter thread.
        unsafe { std::env::set_var(&k, &v) };
        // `Fogu.env` follows (it is a map made at startup)
        ENV_MAPS.with(|maps| {
            maps.borrow_mut().retain(|w| match w.upgrade() {
                Some(m) => {
                    // (`const env = Fogu.env` holds the map: it stays as it was)
                    let Ok(mut m) = m.try_borrow_mut() else { return true };
                    if cfg!(windows) && k.to_ascii_uppercase() != k {
                        m.insert(Str::from(k.to_ascii_uppercase()), Value::Str(v.clone().into()));
                    }
                    m.insert(Str::from(k.clone()), Value::Str(v.clone().into()));
                    true
                }
                None => false,
            })
        });
        Ok(Value::Nil)
    }));
    e.insert("cwd".into(), nfn("cwd", 0, |_| {
        std::env::current_dir()
            .map(|p| Value::Str(crate::native::util::path_str(&p).into()))
            .map_err(|err| io_err!("process.cwd: {}", err))
    }));
    e.insert("chdir".into(), nfn("chdir", 1, |a| {
        let p = str_arg(a, 0, "process.chdir")?;
        std::env::set_current_dir(&p)
            .map(|_| Value::Nil)
            .map_err(|err| io_err!("process.chdir: {}: {}", p, err))
    }));
    e.insert("exit".into(), nfn_var("exit", 0, |a| {
        let code = match opt_arg(a, 0) {
            None => 0,
            Some(Value::Int(n)) => *n as i32,
            Some(other) => return Err(format!("process.exit expects int, got '{}'", other.type_name())),
        };
        crate::native::exit_program(code)
    }));
    e.insert("pid".into(), Value::Int(crate::native::util::pid() as i64));
    e.insert("os".into(), Value::Str(std::env::consts::OS.into()));
    e.insert("arch".into(), Value::Str(std::env::consts::ARCH.into()));
    e.insert("args".into(), str_list(crate::native::system::script_args()));

    ModuleValue {
        name: "fogu:process".into(),
        exports: std::cell::RefCell::new(e),
    }
}

/// Windows: whether this process has no console of its own (a GUI program, the
/// desktop host). Console programs started from it would each open a window.
#[cfg(windows)]
fn without_console() -> bool {
    static NONE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *NONE.get_or_init(|| {
        unsafe extern "system" {
            fn GetConsoleWindow() -> *mut std::ffi::c_void;
        }
        // SAFETY: a kernel32 call without arguments
        unsafe { GetConsoleWindow().is_null() }
    })
}

/// Windows: starts the child without a console window (`CREATE_NO_WINDOW`) when
/// `hidden` is asked for or this process has no console; elsewhere nothing.
pub(crate) fn hide_window(c: &mut Command, hidden: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if hidden || without_console() {
            c.creation_flags(CREATE_NO_WINDOW);
        }
    }
    #[cfg(not(windows))]
    let _ = (c, hidden);
}

/// The program `process.run` starts. On Windows a name without an extension is
/// looked up with `PATHEXT` (`npm` → `npm.cmd`), as cmd.exe does; `Command`
/// alone only tries `.exe`, and an extension-less file found first (the
/// `npm` shell script next to `npm.cmd`) fails with "%1 is not a valid Win32
/// application" (os error 193). A `.cmd`/`.bat` is then run by `Command`
/// through cmd.exe with its arguments escaped for cmd. Elsewhere: unchanged.
fn program_for(cmd: &str, opts: Option<&Value>) -> std::ffi::OsString {
    #[cfg(windows)]
    {
        if std::path::Path::new(cmd).extension().is_none() {
            let mut env: std::collections::BTreeMap<String, String> = std::env::vars().collect();
            if let Some(Value::Map(m)) = opts {
                if let Some(Value::Map(e)) = m.borrow().get("env") {
                    for (k, v) in e.borrow().iter() {
                        env.retain(|name, _| !name.eq_ignore_ascii_case(k));
                        env.insert(k.to_string(), v.to_display_string());
                    }
                }
            }
            if let Some(p) = crate::native::shell::find_program_in(cmd, &env) {
                return p.into_os_string();
            }
        }
    }
    let _ = opts;
    cmd.into()
}

/// Asks the process `pid` to end (`SIGTERM`), so that it can clean up. Windows has
/// no such request for a process without a window: there it is ended at once.
fn term_pid(pid: u32) {
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        // SAFETY: a plain system call on the pid of our own child (SIGTERM = 15)
        unsafe {
            kill(pid as i32, 15);
        }
    }
    #[cfg(not(unix))]
    kill_pid(pid);
}

/// Ends the process `pid` (the child of `process.run` that ran out of time).
fn kill_pid(pid: u32) {
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        // SAFETY: a plain system call on the pid of our own child (SIGKILL = 9)
        unsafe {
            kill(pid as i32, 9);
        }
    }
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut std::ffi::c_void;
            fn TerminateProcess(process: *mut std::ffi::c_void, code: u32) -> i32;
            fn CloseHandle(h: *mut std::ffi::c_void) -> i32;
        }
        // SAFETY: kernel32 calls on the pid of our own child (PROCESS_TERMINATE = 1)
        unsafe {
            let h = OpenProcess(1, 0, pid);
            if !h.is_null() {
                TerminateProcess(h, 1);
                CloseHandle(h);
            }
        }
    }
    #[cfg(not(any(unix, windows)))]
    let _ = pid;
}

thread_local! {
    /// The `Fogu.env` maps made on this thread: `process.setEnv` updates them too.
    static ENV_MAPS: std::cell::RefCell<Vec<std::rc::Weak<std::cell::RefCell<HashMap<Str, Value>>>>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn env_map() -> Value {
    let mut pairs: Vec<(String, Value)> = std::env::vars().map(|(k, v)| (k, Value::Str(v.into()))).collect();
    // Windows names variables without case (`Path` is `PATH`): the upper-case name is
    // there too, so `Fogu.env.PATH` works whatever the shell called it
    if cfg!(windows) {
        let have: std::collections::HashSet<String> = pairs.iter().map(|(k, _)| k.clone()).collect();
        let upper: Vec<(String, Value)> = pairs
            .iter()
            .filter(|(k, _)| k.to_ascii_uppercase() != *k && !have.contains(&k.to_ascii_uppercase()))
            .map(|(k, v)| (k.to_ascii_uppercase(), v.clone()))
            .collect();
        pairs.extend(upper);
    }
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    let m: HashMap<Str, Value> = pairs.into_iter().map(|(k, v)| (Str::from(k), v)).collect();
    let m = std::rc::Rc::new(std::cell::RefCell::new(m));
    ENV_MAPS.with(|maps| maps.borrow_mut().push(std::rc::Rc::downgrade(&m)));
    Value::Map(m)
}

/// `run(cmd, args = [], options = {cwd, env, input, timeout})` →
/// `{ ok, code, stdout, stderr, timedOut }`.
pub fn run(a: &[Value]) -> Result<Value, String> {
    max_args(a, 3, "process.run")?;
    let cmd = str_arg(a, 0, "process.run")?;
    let mut c = Command::new(program_for(&cmd, opt_arg(a, 2)));
    match opt_arg(a, 1) {
        None => {}
        Some(Value::List(l)) => {
            for v in l.borrow().iter() {
                c.arg(match v {
                    Value::Str(s) => s.clone(),
                    other => other.to_display_string().into(),
                });
            }
        }
        Some(other) => {
            return Err(format!("process.run: args must be a list, got '{}'", other.type_name()))
        }
    }
    let mut input: Option<Vec<u8>> = None;
    let mut timeout: Option<std::time::Duration> = None;
    let mut hidden = false;
    match opt_arg(a, 2) {
        None => {}
        Some(Value::Map(m)) => {
            let m = m.borrow();
            // an unknown option (`timeout`, a typo) stops the program instead of being ignored
            let mut keys: Vec<&str> = m.keys().map(|k| &**k).collect();
            keys.sort_unstable();
            if let Some(k) = keys.into_iter().find(|k| !matches!(*k, "cwd" | "env" | "input" | "timeout" | "hidden")) {
                return Err(format!("process.run: unknown option '{}' (expected cwd, env, input, timeout, hidden)", k));
            }
            // hidden: no console window on Windows (automatic when this process has no console)
            hidden = m.get("hidden").is_some_and(Value::is_truthy);
            // timeout: the child is killed when it runs longer (`timedOut: true`, `ok: false`)
            match m.get("timeout") {
                None | Some(Value::Nil) => {}
                Some(v) => timeout = Some(crate::native::util::duration_arg(v, "process.run: timeout")?),
            }
            match m.get("cwd") {
                None | Some(Value::Nil) => {}
                Some(Value::Str(dir)) => {
                    // checked here: the spawn error would name the program, not the folder
                    if !std::path::Path::new(&**dir).is_dir() {
                        return Err(io_err!("process.run: cwd {}: not a directory", dir));
                    }
                    c.current_dir(&**dir);
                }
                Some(other) => return Err(format!("process.run: 'cwd' must be a str, got '{}'", other.type_name())),
            }
            match m.get("env") {
                None | Some(Value::Nil) => {}
                Some(Value::Map(env)) => {
                    for (k, v) in env.borrow().iter() {
                        c.env(&**k, v.to_display_string());
                    }
                }
                Some(other) => return Err(format!("process.run: 'env' must be a map, got '{}'", other.type_name())),
            }
            match m.get("input") {
                None | Some(Value::Nil) => {}
                // a str as UTF-8, a buffer as its bytes
                Some(v) => input = Some(crate::native::util::bytes_of(v, "process.run: input")?),
            }
        }
        Some(other) => {
            return Err(format!(
                "process.run: options must be a map {{cwd, env, input, timeout, hidden}}, got '{}'",
                other.type_name()
            ))
        }
    }
    hide_window(&mut c, hidden);
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // the child runs off the interpreter thread: other `fg` tasks keep going
    let out = crate::native::rt::offload(move || {
        let mut child = c.spawn().map_err(|err| io_err!("process.run: {}: {}", cmd, err))?;
        // stdin is fed from its own thread, so a child that writes a lot
        // before reading everything cannot deadlock us
        let feeder = match (input, child.stdin.take()) {
            (Some(data), Some(mut stdin)) => Some(std::thread::spawn(move || {
                let _ = stdin.write_all(&data);
            })),
            _ => None,
        };
        // with a timeout a watcher kills the child when it is still running then;
        // the pipes close and the wait below returns what was written so far
        let done = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let killed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let watcher = timeout.map(|t| {
            let (done, killed, pid) = (std::sync::Arc::clone(&done), std::sync::Arc::clone(&killed), child.id());
            std::thread::spawn(move || {
                let (lock, cv) = &*done;
                let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                let (guard, waited) = cv.wait_timeout_while(guard, t, |finished| !*finished).unwrap_or_else(|e| e.into_inner());
                if waited.timed_out() && !*guard {
                    killed.store(true, std::sync::atomic::Ordering::SeqCst);
                    kill_pid(pid);
                }
            })
        });
        let out = child.wait_with_output().map_err(|err| io_err!("process.run: {}: {}", cmd, err));
        {
            let (lock, cv) = &*done;
            *lock.lock().unwrap_or_else(|e| e.into_inner()) = true;
            cv.notify_all();
        }
        if let Some(w) = watcher {
            let _ = w.join();
        }
        if let Some(f) = feeder {
            let _ = f.join();
        }
        out.map(|o| (o, killed.load(std::sync::atomic::Ordering::SeqCst)))
    })??;
    let (out, timed_out) = out;
    let code = out.status.code().unwrap_or(-1);
    Ok(map(vec![
        ("ok", Value::Bool(out.status.success() && !timed_out)),
        ("code", Value::Int(code as i64)),
        ("stdout", Value::Str(String::from_utf8_lossy(&out.stdout).to_string().into())),
        ("stderr", Value::Str(String::from_utf8_lossy(&out.stderr).to_string().into())),
        ("timedOut", Value::Bool(timed_out)),
    ]))
}

/// How a child of `process.spawn` ended.
#[derive(Clone, Copy)]
struct Ended {
    /// Its exit code; `None` when a signal ended it.
    code: Option<i32>,
    /// The signal that ended it (Unix).
    signal: Option<i32>,
}

/// What the thread that waits for the child shares with the `Process` value.
struct Child {
    /// `None` while it runs. A signal is only sent with this locked and `None`: the
    /// waiting thread stores the end before it lets go of the child, so the pid still
    /// names our child (on Windows its handle is open until then).
    ended: std::sync::Mutex<Option<Ended>>,
    /// `stop()` or `kill()` was called while it ran: its end was asked for.
    asked: std::sync::atomic::AtomicBool,
}

impl Child {
    fn ended(&self) -> Option<Ended> {
        *self.ended.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Sends a signal if the child still runs; the end is then one that was asked for.
    fn signal(&self, pid: u32, send: fn(u32)) {
        let ended = self.ended.lock().unwrap_or_else(|e| e.into_inner());
        if ended.is_none() {
            self.asked.store(true, std::sync::atomic::Ordering::SeqCst);
            send(pid);
        }
    }

    fn stopped(&self) -> bool {
        self.asked.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// `{ ok, code, signal, stopped, timedOut }`: what `wait()` and `stop()` answer.
    fn outcome(&self) -> Value {
        let ended = self.ended();
        let int = |n: Option<i32>| n.map_or(Value::Nil, |n| Value::Int(n as i64));
        map(vec![
            ("ok", Value::Bool(ended.is_some_and(|e| e.code == Some(0)))),
            ("code", int(ended.and_then(|e| e.code))),
            ("signal", int(ended.and_then(|e| e.signal))),
            ("stopped", Value::Bool(ended.is_some() && self.stopped())),
            ("timedOut", Value::Bool(ended.is_none())),
        ])
    }
}

/// The value `process.spawn` returns.
struct ProcessValue {
    pid: u32,
    child: std::sync::Arc<Child>,
}

/// `stdout` / `stderr` of `process.spawn`: `"inherit"` (the default), `"null"` or
/// `{ file: path }` (appended to, created when missing).
fn output_to(v: Option<&Value>, name: &str) -> Result<Stdio, String> {
    let bad = || format!("process.spawn: '{}' must be \"inherit\", \"null\" or {{ file: path }}", name);
    match v {
        None | Some(Value::Nil) => Ok(Stdio::inherit()),
        Some(Value::Str(s)) => match &**s {
            "inherit" => Ok(Stdio::inherit()),
            "null" => Ok(Stdio::null()),
            _ => Err(bad()),
        },
        Some(Value::Map(m)) => {
            let m = m.borrow();
            match (m.len(), m.get("file")) {
                (1, Some(Value::Str(path))) => std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&**path)
                    .map(Stdio::from)
                    .map_err(|err| io_err!("process.spawn: {} {}: {}", name, path, err)),
                _ => Err(bad()),
            }
        }
        Some(_) => Err(bad()),
    }
}

/// `spawn(cmd, args = [], options = {cwd, env, stdout, stderr, hidden})` → `Process`.
/// The program runs on its own: this returns as soon as it started, and it is not
/// ended when the `Process` value is dropped or this program ends.
pub fn spawn(a: &[Value]) -> Result<Value, String> {
    max_args(a, 3, "process.spawn")?;
    let cmd = str_arg(a, 0, "process.spawn")?;
    let mut c = Command::new(program_for(&cmd, opt_arg(a, 2)));
    match opt_arg(a, 1) {
        None => {}
        Some(Value::List(l)) => {
            for v in l.borrow().iter() {
                c.arg(match v {
                    Value::Str(s) => s.to_string(),
                    other => other.to_display_string(),
                });
            }
        }
        Some(other) => return Err(format!("process.spawn: args must be a list, got '{}'", other.type_name())),
    }
    let mut hidden = false;
    let (mut stdout, mut stderr) = (Stdio::inherit(), Stdio::inherit());
    match opt_arg(a, 2) {
        None => {}
        Some(Value::Map(m)) => {
            let m = m.borrow();
            let mut keys: Vec<&str> = m.keys().map(|k| &**k).collect();
            keys.sort_unstable();
            if let Some(k) = keys.into_iter().find(|k| !matches!(*k, "cwd" | "env" | "stdout" | "stderr" | "hidden")) {
                return Err(format!("process.spawn: unknown option '{}' (expected cwd, env, stdout, stderr, hidden)", k));
            }
            hidden = m.get("hidden").is_some_and(Value::is_truthy);
            match m.get("cwd") {
                None | Some(Value::Nil) => {}
                Some(Value::Str(dir)) => {
                    if !std::path::Path::new(&**dir).is_dir() {
                        return Err(io_err!("process.spawn: cwd {}: not a directory", dir));
                    }
                    c.current_dir(&**dir);
                }
                Some(other) => return Err(format!("process.spawn: 'cwd' must be a str, got '{}'", other.type_name())),
            }
            match m.get("env") {
                None | Some(Value::Nil) => {}
                Some(Value::Map(env)) => {
                    for (k, v) in env.borrow().iter() {
                        c.env(&**k, v.to_display_string());
                    }
                }
                Some(other) => return Err(format!("process.spawn: 'env' must be a map, got '{}'", other.type_name())),
            }
            stdout = output_to(m.get("stdout"), "stdout")?;
            stderr = output_to(m.get("stderr"), "stderr")?;
        }
        Some(other) => {
            return Err(format!(
                "process.spawn: options must be a map {{cwd, env, stdout, stderr, hidden}}, got '{}'",
                other.type_name()
            ))
        }
    }
    hide_window(&mut c, hidden);
    c.stdin(Stdio::null()).stdout(stdout).stderr(stderr);
    let mut running = c.spawn().map_err(|err| io_err!("process.spawn: {}: {}", cmd, err))?;
    let pid = running.id();
    let child = std::sync::Arc::new(Child { ended: std::sync::Mutex::new(None), asked: std::sync::atomic::AtomicBool::new(false) });
    let shared = std::sync::Arc::clone(&child);
    // one thread waits for the child (which also reaps it) and wakes whoever waits here
    let waiter = std::thread::Builder::new().name("fogu-child".into()).spawn(move || {
        let ended = match running.wait() {
            Ok(status) => {
                #[cfg(unix)]
                let signal = std::os::unix::process::ExitStatusExt::signal(&status);
                #[cfg(not(unix))]
                let signal = None;
                Ended { code: status.code(), signal }
            }
            Err(_) => Ended { code: None, signal: None },
        };
        *shared.ended.lock().unwrap_or_else(|e| e.into_inner()) = Some(ended);
        drop(running);
        sched::wake();
    });
    if let Err(err) = waiter {
        kill_pid(pid);
        return Err(io_err!("process.spawn: {}: {}", cmd, err));
    }
    Ok(NativeObjectRef::new(ProcessValue { pid, child }).to_value())
}

impl FoguObject for ProcessValue {
    fn name(&self) -> &str {
        "Process"
    }

    fn get(&self, field: &str) -> Option<Value> {
        let ended = self.child.ended();
        let int = |n: Option<i32>| n.map_or(Value::Nil, |n| Value::Int(n as i64));
        Some(match field {
            "pid" => Value::Int(self.pid as i64),
            "running" => Value::Bool(ended.is_none()),
            "code" => int(ended.and_then(|e| e.code)),
            "signal" => int(ended.and_then(|e| e.signal)),
            "stopped" => Value::Bool(ended.is_some() && self.child.stopped()),
            _ => return None,
        })
    }

    /// `wait(timeout?)` and `stop(grace = 5s)` wait for the end without stopping the
    /// other tasks: the waiting thread wakes the scheduler, a timer ends the wait.
    fn start_async(&mut self, method: &str, args: &[Value]) -> Option<Result<Poller, String>> {
        let what = match method {
            "wait" => "Process.wait",
            "stop" => "Process.stop",
            _ => return None,
        };
        if args.len() > 1 {
            return Some(Err(format!("{} expects at most 1 argument, got {}", what, args.len())));
        }
        let limit = match args.first() {
            None | Some(Value::Nil) => None,
            Some(v) => match crate::native::util::duration_arg(v, what) {
                Ok(d) => Some(d),
                Err(e) => return Some(Err(e)),
            },
        };
        let stop = method == "stop";
        let limit = if stop { Some(limit.unwrap_or(std::time::Duration::from_secs(5))) } else { limit };
        let (child, pid) = (std::sync::Arc::clone(&self.child), self.pid);
        if stop {
            child.signal(pid, term_pid);
        }
        let mut deadline = limit.map(|d| std::time::Instant::now() + d);
        let mut guard = Some(sched::IoGuard::new());
        Some(Ok(Box::new(move || {
            if child.ended().is_some() {
                guard.take();
                return Some(Ok(child.outcome()));
            }
            match deadline {
                Some(d) if std::time::Instant::now() >= d => {
                    if stop {
                        // it did not end when asked: ended now, and that cannot be refused
                        child.signal(pid, kill_pid);
                        deadline = None;
                        None
                    } else {
                        guard.take();
                        Some(Ok(child.outcome()))
                    }
                }
                Some(d) => {
                    sched::add_timer(d);
                    None
                }
                None => None,
            }
        })))
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            "kill" => {
                max_args(args, 0, "Process.kill")?;
                self.child.signal(self.pid, kill_pid);
                Ok(Value::Nil)
            }
            _ => Err(format!("method '{}' does not exist on Process", method)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["wait", "stop", "kill"]
    }
}
