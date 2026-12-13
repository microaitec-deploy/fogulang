//! `fogu:sync` module — synchronization between `fg` tasks (spec §37).
//!
//! ```fogu
//! import sync from "fogu:sync"
//!
//! const mu = sync.Mutex()
//! const wg = sync.WaitGroup()
//! let total = 0
//! for i in 0..3 {
//!     wg.add(1)
//!     fg fn() {
//!         mu.lock()
//!         total += 1
//!         mu.unlock()
//!         wg.done()
//!     }()
//! }
//! wg.wait()
//!
//! const sem = sync.Semaphore(2)        // at most two tasks inside at a time
//! fg fn() { sem.acquire(); work(); sem.release() }()
//! ```
//!
//! `fg` tasks share one thread (values are not thread-safe). To use other
//! cores, a **worker** runs a program of its own, with its own interpreter,
//! on another OS thread — on the CPU you choose:
//!
//! ```fogu
//! const w = sync.Worker("./prime.fg", { core: 2 })?   // or code: sync.Worker("fn sq(n) { return n * n }")
//! print(w.call("countPrimes", 2000000)?)            // runs on CPU 2; other tasks keep running meanwhile
//! w.close()
//! ```
//!
//! Arguments and results cross as copies (`runtime::message`: numbers, text, bools,
//! nil, buffers, lists, maps, tuples, errors), and a `sync.Channel(n)` can be given to
//! a worker: the two programs share nothing else.
//!
//! Tasks are cooperative, so blocking operations (`lock`, `wait`) wait by
//! yielding to the other tasks: the interpreter asks the object for its wait
//! condition (`FoguObject::wait_for`) and only then calls the method. Waiting
//! forever is reported as a deadlock.

use std::cell::Cell;
use ahash::AHashMap as HashMap;
use std::rc::Rc;

use crate::runtime::sched;
use crate::runtime::value::{ModuleValue, Value};

use crate::native::math::nfn;
use crate::native::object::{FoguObject, NativeObjectRef};
use crate::native::util::{max_args, nfn_var};

pub fn build() -> ModuleValue {
    let mut e: HashMap<String, Value> = HashMap::new();
    e.insert("Mutex".into(), nfn("Mutex", 0, |_| {
        Ok(NativeObjectRef::new(MutexValue { locked: Rc::new(Cell::new(false)), turns: Turns::default() }).to_value())
    }));
    e.insert("WaitGroup".into(), nfn("WaitGroup", 0, |_| {
        Ok(NativeObjectRef::new(WaitGroupValue { count: Rc::new(Cell::new(0)) }).to_value())
    }));
    // Semaphore(n): n permits; acquire() waits for one
    e.insert("Semaphore".into(), nfn_var("Semaphore", 1, |a| {
        max_args(a, 1, "sync.Semaphore")?;
        let n = match a[0] {
            Value::Int(n) if n >= 1 => n,
            ref other => return Err(format!("sync.Semaphore(n) expects an int >= 1, got {}", other.to_display_string())),
        };
        Ok(NativeObjectRef::new(SemaphoreValue { permits: Rc::new(Cell::new(n)), size: n, turns: Turns::default() }).to_value())
    }));
    e.insert("Once".into(), nfn("Once", 0, |_| Ok(NativeObjectRef::new(OnceValue { done: false }).to_value())));
    e.insert("Atomic".into(), nfn_var("Atomic", 0, |a| {
        max_args(a, 1, "sync.Atomic")?;
        Ok(NativeObjectRef::new(AtomicValue { value: a.first().cloned().unwrap_or(Value::Int(0)) }).to_value())
    }));
    // Worker(file | code, { core }): its own interpreter on its own OS thread
    #[cfg(not(target_family = "wasm"))]
    e.insert("Worker".into(), nfn_var("Worker", 1, worker::new));
    // Channel(n): a channel that can be given to a worker (FDE M2, docs/architecture/fde-m2.md)
    #[cfg(not(target_family = "wasm"))]
    e.insert("Channel".into(), nfn_var("Channel", 0, |a| {
        max_args(a, 1, "sync.Channel")?;
        let n = match a.first() {
            None => 0,
            Some(Value::Int(n)) if *n >= 0 => *n as usize,
            Some(other) => return Err(format!("sync.Channel(n) expects an int >= 0, got {}", other.to_display_string())),
        };
        Ok(fogu_core::runtime::shared::new_channel(n))
    }));
    // what only the test suite reaches (FDE M3, decision Q5): a native panic, and the
    // count of worker threads still running
    #[cfg(not(target_family = "wasm"))]
    if std::env::var("FOGU_TEST_HOOKS").is_ok_and(|v| v == "1") {
        e.insert("testPanic".into(), nfn_var("testPanic", 0, |a| -> Result<Value, String> {
            panic!("{}", a.first().map(|v| v.to_display_string()).unwrap_or_else(|| "a test panic".into()))
        }));
        e.insert("testLiveWorkers".into(), nfn("testLiveWorkers", 0, |_| Ok(Value::Int(worker::live() as i64))));
    }
    ModuleValue {
        name: "fogu:sync".into(),
        exports: std::cell::RefCell::new(e),
    }
}

fn no_args(args: &[Value], what: &str) -> Result<(), String> {
    if !args.is_empty() {
        return Err(format!("{} expects no arguments", what));
    }
    Ok(())
}

// ---------- Mutex ----------

/// First come, first served: each waiter takes a ticket and goes when its
/// number is served, so a task that releases a lock and asks for it again
/// queues behind the ones already waiting instead of taking it back at once.
#[derive(Clone, Default)]
struct Turns(Rc<(Cell<u64>, Cell<u64>)>);

impl Turns {
    /// A ticket for a new waiter.
    fn take(&self) -> u64 {
        let t = self.0 .0.get();
        self.0 .0.set(t + 1);
        t
    }

    fn is_turn(&self, ticket: u64) -> bool {
        self.0 .1.get() == ticket
    }

    /// The waiter whose turn it was got what it waited for (a call that did
    /// not wait for a turn leaves the queue as it is).
    fn served(&self) {
        if self.0 .1.get() < self.0 .0.get() {
            self.0 .1.set(self.0 .1.get() + 1);
        }
    }

    /// Nobody is waiting (`tryLock` may take it without jumping the queue).
    fn idle(&self) -> bool {
        self.0 .0.get() == self.0 .1.get()
    }
}

pub struct MutexValue {
    locked: Rc<Cell<bool>>,
    turns: Turns,
}

impl FoguObject for MutexValue {
    fn name(&self) -> &str {
        "Mutex"
    }
    fn get(&self, field: &str) -> Option<Value> {
        (field == "locked").then(|| Value::Bool(self.locked.get()))
    }
    fn wait_for(&self, method: &str) -> Option<Box<dyn Fn() -> bool>> {
        if method != "lock" {
            return None;
        }
        let (locked, turns) = (Rc::clone(&self.locked), self.turns.clone());
        let ticket = turns.take();
        Some(Box::new(move || !locked.get() && turns.is_turn(ticket)))
    }
    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            // the interpreter already waited until the mutex was free and it was this caller's turn
            "lock" => {
                no_args(args, "lock()")?;
                self.locked.set(true);
                self.turns.served();
                Ok(Value::Nil)
            }
            "tryLock" => {
                no_args(args, "tryLock()")?;
                if self.locked.get() || !self.turns.idle() {
                    return Ok(Value::Bool(false));
                }
                self.locked.set(true);
                Ok(Value::Bool(true))
            }
            "unlock" => {
                no_args(args, "unlock()")?;
                if !self.locked.get() {
                    return Err("unlock of a mutex that is not locked".into());
                }
                self.locked.set(false);
                sched::note_progress();
                Ok(Value::Nil)
            }
            other => Err(format!("method '{}' does not exist on Mutex", other)),
        }
    }
    fn methods(&self) -> Vec<&'static str> {
        vec!["lock", "tryLock", "unlock"]
    }
}

/// A `sync.Mutex` over an existing flag (`fogu:vm` contexts expose theirs).
pub(crate) fn mutex_over(locked: Rc<Cell<bool>>) -> Value {
    NativeObjectRef::new(MutexValue { locked, turns: Turns::default() }).to_value()
}

// ---------- Semaphore ----------

pub struct SemaphoreValue {
    permits: Rc<Cell<i64>>,
    size: i64,
    turns: Turns,
}

/// The permits counter of a `sync.Semaphore` value (for `fogu:vm`).
pub(crate) fn semaphore_permits(v: &Value) -> Option<Rc<Cell<i64>>> {
    match v {
        Value::Object(o) => o.inner().borrow().as_any().downcast_ref::<SemaphoreValue>().map(|s| Rc::clone(&s.permits)),
        _ => None,
    }
}

impl FoguObject for SemaphoreValue {
    fn name(&self) -> &str {
        "Semaphore"
    }
    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "available" => Some(Value::Int(self.permits.get())),
            "size" => Some(Value::Int(self.size)),
            _ => None,
        }
    }
    fn wait_for(&self, method: &str) -> Option<Box<dyn Fn() -> bool>> {
        if method != "acquire" {
            return None;
        }
        let (permits, turns) = (Rc::clone(&self.permits), self.turns.clone());
        let ticket = turns.take();
        Some(Box::new(move || permits.get() > 0 && turns.is_turn(ticket)))
    }
    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            // the interpreter already waited for a free permit
            "acquire" => {
                no_args(args, "acquire()")?;
                self.permits.set(self.permits.get() - 1);
                self.turns.served();
                Ok(Value::Nil)
            }
            "tryAcquire" => {
                no_args(args, "tryAcquire()")?;
                if self.permits.get() <= 0 || !self.turns.idle() {
                    return Ok(Value::Bool(false));
                }
                self.permits.set(self.permits.get() - 1);
                Ok(Value::Bool(true))
            }
            "release" => {
                no_args(args, "release()")?;
                if self.permits.get() >= self.size {
                    return Err("release of a semaphore with no permit taken".into());
                }
                self.permits.set(self.permits.get() + 1);
                sched::note_progress();
                Ok(Value::Nil)
            }
            other => Err(format!("method '{}' does not exist on Semaphore", other)),
        }
    }
    fn methods(&self) -> Vec<&'static str> {
        vec!["acquire", "tryAcquire", "release"]
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

// ---------- WaitGroup ----------

pub struct WaitGroupValue {
    count: Rc<Cell<i64>>,
}

impl FoguObject for WaitGroupValue {
    fn name(&self) -> &str {
        "WaitGroup"
    }
    fn get(&self, field: &str) -> Option<Value> {
        (field == "count").then(|| Value::Int(self.count.get()))
    }
    fn wait_for(&self, method: &str) -> Option<Box<dyn Fn() -> bool>> {
        let count = Rc::clone(&self.count);
        (method == "wait").then(|| Box::new(move || count.get() <= 0) as Box<dyn Fn() -> bool>)
    }
    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            "add" => {
                let n = match args.first() {
                    None => 1,
                    Some(Value::Int(n)) => *n,
                    Some(other) => return Err(format!("add expects int, got '{}'", other.type_name())),
                };
                let c = self.count.get() + n;
                if c < 0 {
                    return Err("WaitGroup counter would become negative".into());
                }
                self.count.set(c);
                sched::note_progress();
                Ok(Value::Nil)
            }
            "done" => {
                no_args(args, "done()")?;
                let c = self.count.get() - 1;
                if c < 0 {
                    return Err("WaitGroup.done() called more times than add()".into());
                }
                self.count.set(c);
                sched::note_progress();
                Ok(Value::Nil)
            }
            // the interpreter already waited until the counter reached zero
            "wait" => {
                no_args(args, "wait()")?;
                Ok(Value::Nil)
            }
            other => Err(format!("method '{}' does not exist on WaitGroup", other)),
        }
    }
    fn methods(&self) -> Vec<&'static str> {
        vec!["add", "done", "wait"]
    }
}

// ---------- Once ----------

/// `once.do(fn)` runs `fn` only the first time. Calling the function needs the
/// interpreter, which intercepts `do` and asks the object with `claim()`.
pub struct OnceValue {
    done: bool,
}

impl FoguObject for OnceValue {
    fn name(&self) -> &str {
        "Once"
    }
    fn get(&self, field: &str) -> Option<Value> {
        (field == "done").then(|| Value::Bool(self.done))
    }
    fn call(&mut self, method: &str, _args: &[Value]) -> Result<Value, String> {
        match method {
            // true only the first time
            "claim" => {
                let first = !self.done;
                self.done = true;
                Ok(Value::Bool(first))
            }
            "do" => Err("Once.do must be handled by the interpreter — please report a bug".into()),
            other => Err(format!("method '{}' does not exist on Once", other)),
        }
    }
    fn methods(&self) -> Vec<&'static str> {
        vec!["do"]
    }
}

// ---------- Atomic ----------

pub struct AtomicValue {
    value: Value,
}

impl FoguObject for AtomicValue {
    fn name(&self) -> &str {
        "Atomic"
    }
    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            "get" | "load" => Ok(self.value.clone()),
            "set" | "store" => {
                self.value = args.first().cloned().unwrap_or(Value::Nil);
                sched::note_progress();
                Ok(Value::Nil)
            }
            "add" => {
                let n = match args.first() {
                    None => 1,
                    Some(Value::Int(n)) => *n,
                    Some(other) => return Err(format!("add expects int, got '{}'", other.type_name())),
                };
                let cur = match &self.value {
                    Value::Int(c) => *c,
                    other => return Err(format!("add needs an int Atomic, it holds '{}'", other.type_name())),
                };
                let v = cur.checked_add(n).ok_or(crate::runtime::ops::ERR_OVERFLOW)?;
                self.value = Value::Int(v);
                sched::note_progress();
                Ok(Value::Int(v))
            }
            "compareAndSwap" => {
                if args.len() != 2 {
                    return Err("compareAndSwap(old, new) expects 2 arguments".into());
                }
                if crate::runtime::interpreter::values_equal(&self.value, &args[0]) {
                    self.value = args[1].clone();
                    sched::note_progress();
                    Ok(Value::Bool(true))
                } else {
                    Ok(Value::Bool(false))
                }
            }
            other => Err(format!("method '{}' does not exist on Atomic", other)),
        }
    }
    fn methods(&self) -> Vec<&'static str> {
        vec!["get", "set", "add", "compareAndSwap"]
    }
}

// ---------- Worker ----------

/// `sync.Worker`: a Fogu program on another OS thread, with its own
/// interpreter (so its own globals, modules and `fg` tasks). The caller's
/// values never cross the thread: a call sends its arguments as JSON text and
/// gets the result back the same way.
#[cfg(not(target_family = "wasm"))]
mod worker {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::Ordering;

    use ahash::AHashMap as HashMap;
    use std::rc::Rc;
    use std::sync::mpsc::{channel, Sender};
    use std::sync::{Arc, Mutex};

    use crate::native::object::{FoguObject, NativeObjectRef, Poller};
    use crate::native::util::max_args;
    use crate::runtime::sched::{self, IoGuard};
    use crate::runtime::value::{Value, ERR_VALUE_PREFIX};
    use crate::runtime::{Interpreter, Lexer, Parser, MAIN_STACK};

    use fogu_core::runtime::message::Message;

    /// The calls that may wait for one worker unless `sync.Worker(…, { queue })` says
    /// otherwise (FDE M2, decision E5).
    const QUEUE_LIMIT: usize = 1024;

    type Slot = Arc<Mutex<Option<Result<Message, String>>>>;

    /// A call: the function, its arguments, where the result goes and the
    /// guard that wakes the caller's scheduler when it is there.
    struct Call {
        name: String,
        /// The arguments, as they cross (FDE M2, `docs/architecture/fde-m2.md` §3.5).
        args: Message,
        slot: Slot,
        #[allow(dead_code)] // held: dropping it wakes the caller, after the answer
        guard: IoGuard,
    }

    impl Call {
        fn answer(self, out: Result<Message, String>) {
            *self.slot.lock().unwrap_or_else(|p| p.into_inner()) = Some(out);
        }
    }

    impl Drop for Call {
        /// No caller is left waiting (FDE M3, §3.3): a call dropped unanswered — its
        /// worker ended, on any path — is answered so; then the guard wakes the caller.
        fn drop(&mut self) {
            let mut slot = self.slot.lock().unwrap_or_else(|p| p.into_inner());
            if slot.is_none() {
                *slot = Some(Err("the worker stopped".into()));
            }
        }
    }

    /// How a worker ended (FDE M3, `docs/architecture/fde-m3.md` §3.1): `closed`,
    /// `failed` or `exited`, written once by its thread as its last act.
    #[derive(Clone)]
    struct End {
        reason: &'static str,
        message: String,
        code: i64,
    }

    impl End {
        fn closed() -> End {
            End { reason: "closed", message: String::new(), code: 0 }
        }

        fn failed(message: String) -> End {
            End { reason: "failed", message, code: 0 }
        }

        fn exited(code: i32) -> End {
            End { reason: "exited", message: format!("the worker exited with code {}", code), code: code as i64 }
        }

        fn from_request(r: sched::EndRequest) -> End {
            match r {
                sched::EndRequest::Failed(m) => End::failed(m),
                sched::EndRequest::Exited(c) => End::exited(c),
            }
        }

        /// For a call that could not run, or ran into the end.
        fn describe(&self) -> String {
            match self.reason {
                "exited" => format!("exited with code {}", self.code),
                "failed" => format!("failed: {}", self.message),
                other => other.to_string(),
            }
        }

        /// `w.done`'s value: `{ reason, message, code }` (decision Q4).
        fn value(&self) -> Value {
            crate::native::util::map(vec![
                ("reason", Value::str(self.reason)),
                ("message", Value::str(self.message.as_str())),
                ("code", Value::Int(self.code)),
            ])
        }
    }

    /// What the worker's thread and its `Worker` value share about its end.
    #[derive(Default)]
    struct Watch {
        end: Option<End>,
        /// While `w.done` waits for the end: the creator's thread counts it as work in
        /// flight (no deadlock is reported) and is woken when the worker drops it.
        guard: Option<IoGuard>,
        /// Where to say that it ended: the watching thread's inbox and this watch's id.
        notify: Option<(Arc<Inbox>, u64)>,
    }

    /// The ends of the workers a thread watches (`w.done`), written by the workers'
    /// threads: one per watching thread, read by one scheduler source. Before, every
    /// `w.done` was a source that locked its worker's state on every pass of the
    /// scheduler and on every look at an external channel, so each wake-up of a thread
    /// watching N workers cost N locks (closing a supervised tree of 1 000 one by one
    /// took 0.6 s instead of 0.06 s).
    #[derive(Default)]
    struct Inbox {
        pending: std::sync::atomic::AtomicBool,
        ended: Mutex<Vec<u64>>,
    }

    /// The `w.done` channels this thread waits on, by watch id.
    struct Watched {
        inbox: Arc<Inbox>,
        chans: HashMap<u64, (Rc<crate::runtime::value::ChanValue>, Ending)>,
        /// The source that reads the inbox is registered.
        polling: bool,
    }

    thread_local! {
        static WATCHED: RefCell<Option<Watched>> = const { RefCell::new(None) };
    }

    static NEXT_WATCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

    /// Waits on `ch` for the end that `ending` will hold.
    fn watch(ch: &Rc<crate::runtime::value::ChanValue>, ending: &Ending, w: &mut Watch) {
        let id = NEXT_WATCH.fetch_add(1, Ordering::Relaxed);
        let (inbox, start) = WATCHED.with(|cell| {
            let mut cell = cell.borrow_mut();
            let watched = cell.get_or_insert_with(|| Watched {
                inbox: Arc::new(Inbox::default()),
                chans: HashMap::default(),
                polling: false,
            });
            watched.chans.insert(id, (Rc::clone(ch), Arc::clone(ending)));
            let start = !watched.polling;
            watched.polling = true;
            (Arc::clone(&watched.inbox), start)
        });
        w.notify = Some((Arc::clone(&inbox), id));
        if start {
            sched::add_source(Box::new(move || read_inbox(&inbox)));
        }
    }

    /// The source: delivers the ends written to the inbox; ends once nothing is watched.
    fn read_inbox(inbox: &Inbox) -> bool {
        if !inbox.pending.load(Ordering::Acquire) {
            return false;
        }
        inbox.pending.store(false, Ordering::Release);
        let ids = std::mem::take(&mut *inbox.ended.lock().unwrap_or_else(|p| p.into_inner()));
        let mut ready = Vec::with_capacity(ids.len());
        let done = WATCHED.with(|cell| {
            let mut cell = cell.borrow_mut();
            let Some(watched) = cell.as_mut() else { return true };
            for id in ids {
                if let Some(entry) = watched.chans.remove(&id) {
                    ready.push(entry);
                }
            }
            if watched.chans.is_empty() {
                watched.polling = false;
                return true;
            }
            false
        });
        // delivered outside the borrow: closing a channel wakes its receivers
        for (ch, ending) in ready {
            let w = ending.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(end) = &w.end {
                deliver(&ch, end);
            }
        }
        done
    }

    type Ending = Arc<Mutex<Watch>>;

    /// Worker threads started and not ended yet (for tests, decision Q5).
    static LIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    pub fn live() -> usize {
        LIVE.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
        p.downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| p.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown".into())
    }

    /// The last act of a worker's thread: its end is written, the creator woken.
    fn finish(ending: &Ending, end: End) {
        LIVE.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        let (guard, notify) = {
            let mut w = ending.lock().unwrap_or_else(|p| p.into_inner());
            w.end = Some(end);
            (w.guard.take(), w.notify.take())
        };
        // the inbox before the wake-up (the guard's drop): woken, the thread finds it
        if let Some((inbox, id)) = notify {
            inbox.ended.lock().unwrap_or_else(|p| p.into_inner()).push(id);
            inbox.pending.store(true, Ordering::Release);
        }
        drop(guard);
    }

    /// Puts the end in `w.done` (once) and closes it.
    fn deliver(ch: &crate::runtime::value::ChanValue, end: &End) {
        ch.queue.borrow_mut().push_back(end.value());
        ch.sent.set(ch.sent.get() + 1);
        ch.close();
    }

    /// The calls waiting for a worker, and the callers waiting for room (FDE M2,
    /// `docs/architecture/fde-m2.md` §3.7): at most `limit` calls wait; a caller beyond
    /// that takes a ticket and is admitted in its turn.
    struct Queue {
        limit: usize,
        st: Mutex<QueueState>,
    }

    #[derive(Default)]
    struct QueueState {
        queued: usize,
        waiting: std::collections::VecDeque<(u64, Arc<sched::Signal>)>,
        next: u64,
        /// The worker ended: how, for the callers still waiting.
        ended: Option<String>,
    }

    impl Queue {
        fn lock(&self) -> std::sync::MutexGuard<'_, QueueState> {
            self.st.lock().unwrap_or_else(|p| p.into_inner())
        }

        /// The worker took a call: room for the first caller waiting.
        fn taken(&self) {
            let mut s = self.lock();
            s.queued = s.queued.saturating_sub(1);
            if let Some((_, t)) = s.waiting.front() {
                t.wake();
            }
        }

        /// The worker ended: every caller still waiting learns it.
        fn end(&self, how: String) {
            let mut s = self.lock();
            s.ended = Some(how);
            for (_, t) in s.waiting.iter() {
                t.wake();
            }
        }
    }

    /// A caller's place in the line; given up if its task goes away first.
    struct Ticket {
        queue: Arc<Queue>,
        number: u64,
        admitted: bool,
    }

    impl Drop for Ticket {
        fn drop(&mut self) {
            if self.admitted {
                return;
            }
            let mut s = self.queue.lock();
            let first = s.waiting.front().is_some_and(|(n, _)| *n == self.number);
            s.waiting.retain(|(n, _)| *n != self.number);
            if first {
                if let Some((_, t)) = s.waiting.front() {
                    t.wake();
                }
            }
        }
    }

    pub struct WorkerValue {
        tx: Option<Sender<Call>>,
        queue: Arc<Queue>,
        ending: Ending,
        done: std::cell::RefCell<Option<Rc<crate::runtime::value::ChanValue>>>,
        /// The worker thread's wake-up: a call, a close or this value's drop
        /// wakes it, as its own tasks may have it asleep (FDE M1).
        signal: Arc<sched::Signal>,
        core: Option<usize>,
        source: String,
        /// Made from a function (`sync.Worker(fn)`): the global of the worker
        /// that `call(...args)` runs.
        entry: Option<String>,
    }

    /// The global names a program can use without declaring them (this
    /// thread's, computed once: a fresh interpreter has the same ones).
    fn builtin_names() -> Rc<std::collections::HashSet<String>> {
        thread_local! {
            static NAMES: std::cell::OnceCell<Rc<std::collections::HashSet<String>>> = const { std::cell::OnceCell::new() };
        }
        NAMES.with(|n| Rc::clone(n.get_or_init(|| Rc::new(Interpreter::new().builtin_names()))))
    }

    /// `fn name(` with exactly this name: the text is a declaration.
    fn declares(src: &str, name: &str) -> bool {
        let Some(rest) = src.strip_prefix("fn") else { return false };
        let rest = rest.trim_start();
        !name.is_empty() && rest.len() > name.len() && rest.starts_with(name) && {
            let next = rest[name.len()..].chars().next().unwrap_or(' ');
            !(next.is_alphanumeric() || next == '_')
        } && rest.len() < src.len()
    }

    /// The source of `name` as a top-level declaration of the worker.
    fn as_global(name: &str, src: &str) -> String {
        if declares(src, name) {
            src.to_string()
        } else {
            format!("const {} = {}", name, src)
        }
    }

    /// The text of a constant as Fogu source.
    fn literal(v: &Value) -> Option<String> {
        Some(match v {
            Value::Nil => "nil".into(),
            Value::Bool(b) => b.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Float(f) if f.is_finite() => crate::runtime::value::display_float(*f),
            Value::Str(s) => {
                let mut out = String::with_capacity(s.len() + 2);
                out.push('"');
                for c in s.chars() {
                    match c {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        '\n' => out.push_str("\\n"),
                        '\r' => out.push_str("\\r"),
                        '\t' => out.push_str("\\t"),
                        '\0' => out.push_str("\\0"),
                        c => out.push(c),
                    }
                }
                out.push('"');
                out
            }
            _ => return None,
        })
    }

    /// The name a resolver error says is not defined.
    fn undefined_name(e: &str) -> Option<String> {
        let i = e.find("variable '")? + "variable '".len();
        let j = e[i..].find("' is not defined")?;
        Some(e[i..i + j].to_string())
    }

    /// `sync.Worker(fn)`: the worker's program, built from the function's
    /// source — what crosses threads is code, never the function value or
    /// the environment it captured. Whatever the function uses besides its
    /// parameters and the builtins must be reproducible in the worker: a
    /// `fogu:` module (imported again there), a top-level function of a file
    /// (its source is added, with what it uses), a constant of a top-level
    /// scope (written as a literal). A local variable it captures, or any
    /// other value of this thread, is an error that names it — checked here,
    /// before any thread starts. Returns (program, the global to call).
    fn from_function(f: &crate::runtime::value::FnValue) -> Result<(String, String), String> {
        let what = if f.name == "<anonymous>" { "the function".to_string() } else { format!("'{}'", f.name) };
        let fail = |msg: String| io_err!("sync.Worker({}): {}", if f.name == "<anonymous>" { "fn" } else { &f.name }, msg);
        let src = crate::runtime::fnsrc::source(&f.body).ok_or_else(|| {
            fail(format!(
                "the source of {} is not available: only functions defined in a file can start a worker (or pass a file or code)",
                what
            ))
        })?;
        let entry = if declares(&src, &f.name) { f.name.clone() } else { "__worker_main".to_string() };
        let main = as_global(&entry, &src);
        let builtins = builtin_names();
        // what the function needs, dependencies first (a declaration must
        // come before the code that runs it)
        let mut deps: Vec<String> = Vec::new();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        loop {
            let mut code = deps.join("\n");
            code.push('\n');
            code.push_str(&main);
            code.push('\n');
            let program = Lexer::new(&code)
                .tokenize()
                .and_then(|t| Parser::new(t).parse_program())
                .map_err(|e| fail(format!("its source does not parse on its own: {}", e)))?;
            let err = match crate::runtime::resolver::check(&program, &builtins) {
                Ok(_) => return Ok((code, entry)),
                Err(e) => e,
            };
            let Some(name) = undefined_name(&err) else {
                return Err(fail(err));
            };
            if !seen.insert(name.clone()) {
                return Err(fail(format!("cannot make '{}' available in the worker", name)));
            }
            let found = f.closure.as_ref().and_then(|env| env.borrow().lookup_scoped(&name));
            let line = match found {
                None => return Err(fail(format!("it uses '{}', which is not defined", name))),
                Some((_, _, false)) => {
                    return Err(fail(format!(
                        "it captures the local variable '{}' of this thread, which cannot cross threads: pass it as an argument (w.call(..., {}))",
                        name, name
                    )))
                }
                Some((Value::Module(m), _, true)) if m.name.starts_with("fogu:") => {
                    format!("import {} from \"{}\"", name, m.name)
                }
                Some((Value::Fn(g), _, true)) => match crate::runtime::fnsrc::source(&g.body) {
                    Some(gsrc) => as_global(&name, &gsrc),
                    None => return Err(fail(format!("it calls '{}', whose source is not available", name))),
                },
                Some((_, true, true)) => {
                    return Err(fail(format!(
                        "it uses the variable '{}' of this thread, which can change: pass it as an argument",
                        name
                    )))
                }
                Some((v, false, true)) => match literal(&v) {
                    Some(text) => format!("const {} = {}", name, text),
                    None => {
                        return Err(fail(format!(
                            "it uses '{}' (a {}) from this thread: pass what it needs as arguments, or import it in the worker",
                            name,
                            v.type_name()
                        )))
                    }
                },
            };
            deps.insert(0, line);
        }
    }

    fn plain(e: String) -> String {
        e.strip_prefix(ERR_VALUE_PREFIX).map(str::to_string).unwrap_or(e)
    }

    /// `sync.Worker(file | code | fn, { core })`.
    pub fn new(a: &[Value]) -> Result<Value, String> {
        max_args(a, 2, "sync.Worker")?;
        // from a function: its program is built (and checked) before the thread starts
        let built;
        let mut entry = None;
        let mut fn_dir = None;
        let src: &str = match &a[0] {
            Value::Str(s) => s,
            Value::Fn(f) => {
                let (code, name) = from_function(f)?;
                entry = Some(name);
                fn_dir = crate::runtime::fnsrc::file(&f.body).and_then(|p| p.parent().map(Path::to_path_buf));
                built = code;
                &built
            }
            Value::NativeFn(f) => {
                return Err(format!(
                    "sync.Worker: '{}' is a built-in function, which has no source to send: call it from a function of a file",
                    f.name
                ))
            }
            other => return Err(format!("sync.Worker(file | code | fn, opts) expects a str or a function, got '{}'", other.type_name())),
        };
        let (core, limit) = match a.get(1) {
            None | Some(Value::Nil) => (None, QUEUE_LIMIT),
            Some(Value::Map(m)) => {
                let m = m.borrow();
                let core = match m.get("core") {
                    None | Some(Value::Nil) => None,
                    Some(Value::Int(n)) if *n >= 0 => Some(*n as usize),
                    Some(other) => return Err(format!("sync.Worker: 'core' must be an int >= 0, got {}", other.to_display_string())),
                };
                let limit = match m.get("queue") {
                    None | Some(Value::Nil) => QUEUE_LIMIT,
                    Some(Value::Int(n)) if *n >= 1 => *n as usize,
                    Some(other) => return Err(format!("sync.Worker: 'queue' must be an int >= 1, got {}", other.to_display_string())),
                };
                (core, limit)
            }
            Some(other) => return Err(format!("sync.Worker: options must be a map, got '{}'", other.type_name())),
        };
        if let Some(c) = core {
            let n = crate::native::rt::machine_cores();
            if c >= n {
                return Err(io_err!("sync.Worker: core {} does not exist (this machine has {}: 0..{})", c, n, n - 1));
            }
        }
        // a path to a .fg file, or the code itself
        let (code, file, dir) = if let Some(name) = &entry {
            (src.to_string(), format!("<worker fn {}>", name), fn_dir)
        } else if src.ends_with(".fg") && !src.contains('\n') {
            let path = PathBuf::from(src);
            let text = match crate::runtime::vfs::read(&path) {
                Some(t) => t,
                None => std::fs::read_to_string(&path).map_err(|e| io_err!("sync.Worker: {}: {}", src, e))?,
            };
            let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).map(Path::to_path_buf);
            (text, src.to_string(), dir)
        } else {
            (src.to_string(), "<worker>".to_string(), None)
        };
        let dir = dir.unwrap_or_else(|| std::env::current_dir().unwrap_or_default());

        let (tx, rx) = channel::<Call>();
        let queue = Arc::new(Queue { limit, st: Mutex::new(QueueState::default()) });
        let queue_w = Arc::clone(&queue);
        let (ready_tx, ready_rx) = channel::<Result<Arc<sched::Signal>, String>>();
        // until it has started the worker is an operation in flight (it wakes this thread)
        let starting = IoGuard::new();
        let name = file.clone();
        let ending: Ending = Arc::default();
        let ending_w = Arc::clone(&ending);
        LIVE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let spawned = std::thread::Builder::new()
            .name("fogu-worker".into())
            .stack_size(MAIN_STACK)
            .spawn(move || {
                sched::init_main_stack(MAIN_STACK);
                sched::mark_worker_thread();
                // no end goes unreported (FDE M3, §3.2): a panic anywhere is `failed`
                let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_worker(core, dir, name, code, rx, &queue_w, ready_tx, starting)))
                    .unwrap_or_else(|p| End::failed(format!("the worker panicked: {}", panic_text(&*p))));
                queue_w.end(end.describe());
                // its shared channels learn it is gone before its creator does (FDE M2 §3.6)
                fogu_core::runtime::shared::thread_ended();
                finish(&ending_w, end);
            });
        if let Err(e) = spawned {
            LIVE.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            return Err(io_err!("sync.Worker: cannot start the thread: {}", e));
        }
        // the worker's top level may take a while (or need something this
        // program serves): wait for it without stopping the other tasks
        let mut started = None;
        sched::wait_until(|| {
            if started.is_none() {
                started = match ready_rx.try_recv() {
                    Ok(r) => Some(r),
                    Err(std::sync::mpsc::TryRecvError::Empty) => None,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err("the worker thread stopped while starting".to_string())),
                };
            }
            started.is_some()
        })?;
        let signal = match started {
            Some(Ok(signal)) => signal,
            Some(Err(e)) => return Err(io_err!("sync.Worker: {}", e)),
            None => return Err(io_err!("sync.Worker: the worker thread stopped while starting")),
        };
        Ok(NativeObjectRef::new(WorkerValue { tx: Some(tx), queue, ending, done: Default::default(), signal, core, source: file, entry }).to_value())
    }

    /// The life of a worker's thread (FDE M1, M3): its program's top level, then its
    /// scheduler — its own tasks run while no call is made, a call arrives as a
    /// wake-up — until it is closed (`closed`), its program asks to end (`exited`) or
    /// something fails (`failed`). Then the calls it will not run are answered, its
    /// tasks are dropped and its program is freed. Returns how it ended.
    fn run_worker(
        core: Option<usize>,
        dir: PathBuf,
        name: String,
        code: String,
        rx: std::sync::mpsc::Receiver<Call>,
        queue: &Queue,
        ready_tx: Sender<Result<Arc<sched::Signal>, String>>,
        starting: IoGuard,
    ) -> End {
        if let Some(c) = core {
            if let Err(e) = crate::native::rt::pin_current_thread(c) {
                let _ = ready_tx.send(Err(e.clone()));
                drop(starting);
                return End::failed(e);
            }
        }
        let interp = Interpreter::new();
        interp.set_base_dir(&dir);
        interp.set_main_file(&name);
        // the program: its top level runs once, here
        let loaded = Lexer::new(&code)
            .tokenize()
            .and_then(|t| Parser::new(t).parse_program())
            .map_err(|e| format!("{}: {}", name, e))
            .and_then(|p| {
                // a worker is a program of its own: its containers too
                let p = crate::runtime::escape::loaded(p, code.len());
                interp.embed_eval(&p).map(|_| ()).map_err(|e| {
                    if let Some(r) = sched::take_end_request() {
                        return format!("{}: the worker {} while starting", name, End::from_request(r).describe());
                    }
                    let (f, line) = interp.error_location();
                    format!("{}:{}: {}", f, line, plain(e))
                })
            });
        let failed_start = loaded.as_ref().err().cloned();
        let _ = ready_tx.send(loaded.map(|_| sched::this_thread()));
        drop(starting); // wakes the creator, after the answer is there
        if let Some(e) = failed_start {
            sched::shutdown();
            return End::failed(e);
        }
        let globals = interp.globals_env();
        let mut end = None;
        loop {
            let mut next: Option<Option<Call>> = None;
            let waited = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                sched::wait_for_work(|| {
                    if next.is_none() {
                        next = match rx.try_recv() {
                            Ok(call) => {
                                queue.taken();
                                Some(Some(call))
                            }
                            Err(std::sync::mpsc::TryRecvError::Empty) => None,
                            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
                        };
                    }
                    next.is_some() || sched::end_requested()
                })
            }));
            // a panic of native code in one of its tasks (decision Q1)
            if let Err(p) = waited {
                end = Some(End::failed(format!("the worker panicked: {}", panic_text(&*p))));
                if let Some(Some(call)) = next.take() {
                    call.answer(Err(format!("the worker stopped ({})", end.as_ref().map(End::describe).unwrap_or_default())));
                }
                break;
            }
            // `--strict` and a task failed, or a task called `process.exit` (Q2, Q3)
            if let Some(r) = sched::take_end_request() {
                let e = End::from_request(r);
                if let Some(Some(call)) = next.take() {
                    call.answer(Err(format!("the worker stopped ({})", e.describe())));
                }
                end = Some(e);
                break;
            }
            let Some(Some(mut call)) = next else { break };
            let run = std::panic::AssertUnwindSafe(|| {
                let f = interp.global(&call.name).ok_or_else(|| format!("the worker has no function '{}'", call.name))?;
                let args = match std::mem::replace(&mut call.args, Message::Nil) {
                    Message::List(items) => items.into_iter().map(Message::into_value).collect(),
                    _ => Vec::new(),
                };
                match interp.call_value(f, args, Rc::clone(&globals)) {
                    Ok(Value::Error(e)) => Err(e.message.clone()),
                    // a tuple (`return a, b`) stays a tuple
                    Ok(v) => Message::from_value(&v).map_err(|e| format!("result: {}", e)),
                    Err(e) => Err(plain(e)),
                }
            });
            match std::panic::catch_unwind(run) {
                // the call asked the worker to end, or a task did while it ran
                Ok(out) if sched::end_requested() => {
                    let e = End::from_request(sched::take_end_request().expect("an end request"));
                    call.answer(match out {
                        Err(m) if m.contains(sched::WORKER_EXIT) => Err(format!("the worker {}", e.describe())),
                        other => other,
                    });
                    end = Some(e);
                    break;
                }
                Ok(out) => call.answer(out),
                // a panic in native code: answered, and the worker ends (Q1): the state
                // the panic interrupted cannot be trusted
                Err(p) => {
                    let text = panic_text(&*p);
                    call.answer(Err("the worker panicked".to_string()));
                    end = Some(End::failed(format!("the worker panicked: {}", text)));
                    break;
                }
            }
        }
        let end = end.unwrap_or_else(End::closed);
        queue.end(end.describe());
        // the calls it will not run: answered now, and the queue closed (a call made
        // after this is answered when its value is dropped)
        while let Ok(call) = rx.try_recv() {
            call.answer(Err(format!("the worker stopped ({})", end.describe())));
        }
        drop(rx);
        // its tasks: dropped, unwinding their stacks (FDE M3, §3.5 A); if that fails,
        // forgotten as before
        if std::panic::catch_unwind(sched::discard).is_err() {
            sched::shutdown();
        }
        // The program's functions hold its globals and the globals hold them: with
        // the interpreter gone nothing else can reach them, so the cycle is broken here,
        // as `fogu:vm` frees an ended context.
        // Every imported file has a scope with the same cycle: emptied too, or the file
        // (its functions, its constants, its parsed code) stayed for ever with each
        // ended worker. Nothing outside this thread holds them: values cross as copies.
        let files = interp.take_module_scopes();
        let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || drop(interp)));
        if dropped.is_ok() {
            use crate::runtime::environment::Environment;
            for scope in &files {
                Environment::end_scope(scope);
            }
            drop(files);
            // (a function of a file bound in the globals keeps that file's scope, which
            // holds the globals: the count `release_context` checks is then not met)
            if !Environment::release_context(&globals, 1) {
                Environment::end_scope(&globals);
            }
        }
        end
    }

    impl WorkerValue {
        /// `w.done` (FDE M3, §3.2): a channel of this thread that yields how the worker
        /// ended, once, then reads as closed. Made the first time it is read; a worker
        /// that ended before that still delivers.
        fn done_channel(&self) -> Value {
            if let Some(c) = self.done.borrow().as_ref() {
                return Value::Chan(Rc::clone(c));
            }
            let mut ch = crate::runtime::value::ChanValue::new(1);
            ch.name = "done".into();
            ch.external.set(true);
            let ch = Rc::new(ch);
            {
                let mut w = self.ending.lock().unwrap_or_else(|p| p.into_inner());
                match &w.end {
                    Some(end) => deliver(&ch, end),
                    None => {
                        w.guard = Some(IoGuard::new());
                        watch(&ch, &self.ending, &mut w);
                    }
                }
            }
            *self.done.borrow_mut() = Some(Rc::clone(&ch));
            Value::Chan(ch)
        }
    }

    impl Drop for WorkerValue {
        /// No caller is left: the worker ends after the call it is running.
        fn drop(&mut self) {
            if self.tx.take().is_some() {
                self.signal.wake();
            }
        }
    }

    impl FoguObject for WorkerValue {
        fn name(&self) -> &str {
            "Worker"
        }

        fn get(&self, field: &str) -> Option<Value> {
            match field {
                "core" => Some(self.core.map(|c| Value::Int(c as i64)).unwrap_or(Value::Nil)),
                "source" => Some(Value::Str(self.source.clone().into())),
                "closed" => Some(Value::Bool(self.tx.is_none())),
                "queued" => Some(Value::Int(self.queue.lock().queued as i64)),
                "queue" => Some(Value::Int(self.queue.limit as i64)),
                "done" => Some(self.done_channel()),
                _ => None,
            }
        }

        fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
            match method {
                // close(): the worker ends after the call it is running
                "close" => {
                    max_args(args, 0, "close")?;
                    if self.tx.take().is_some() {
                        self.signal.wake();
                    }
                    Ok(Value::Nil)
                }
                other => Err(format!("method '{}' does not exist on Worker (call close)", other)),
            }
        }

        /// `call(name, ...args)`: the caller waits without holding the
        /// object, so its other tasks (and other calls) keep running.
        fn start_async(&mut self, method: &str, args: &[Value]) -> Option<Result<Poller, String>> {
            if method != "call" {
                return None;
            }
            let r = (|| {
                // a worker made from a function runs it with every argument
                let (name, rest) = match (&self.entry, args.first()) {
                    (Some(entry), _) => (entry.clone(), args),
                    (None, Some(Value::Str(s))) => (s.to_string(), &args[1..]),
                    (None, _) => return Err("Worker.call(name, ...args) expects the name of a function of the worker".to_string()),
                };
                let tx = self.tx.as_ref().ok_or_else(|| io_err!("Worker.call: the worker is closed"))?;
                let slot: Slot = Arc::new(Mutex::new(None));
                let call = Call {
                    name: name.clone(),
                    args: rest
                        .iter()
                        .map(Message::from_value)
                        .collect::<Result<Vec<_>, _>>()
                        .map(Message::List)
                        .map_err(|e| format!("Worker.call {}: argument: {}", name, e))?,
                    slot: Arc::clone(&slot),
                    guard: IoGuard::new(),
                };
                // room in the queue (FDE M2 §3.7): sent now; else a ticket, and sent in its turn
                let queue = Arc::clone(&self.queue);
                let mut ticket = {
                    let mut s = queue.lock();
                    if let Some(how) = &s.ended {
                        return Err(io_err!("Worker.call {}: the worker stopped ({})", name, how));
                    }
                    if s.queued < queue.limit && s.waiting.is_empty() {
                        s.queued += 1;
                        None
                    } else {
                        let number = s.next;
                        s.next += 1;
                        s.waiting.push_back((number, sched::this_thread()));
                        Some(Ticket { queue: Arc::clone(&queue), number, admitted: false })
                    }
                };
                let mut pending = Some((call, tx.clone(), Arc::clone(&self.signal)));
                if ticket.is_none() {
                    let (call, tx, signal) = pending.take().expect("a call");
                    tx.send(call).map_err(|_| io_err!("Worker.call: the worker stopped"))?;
                    signal.wake();
                }
                Ok(Box::new(move || {
                    if let Some(t) = &mut ticket {
                        let mut s = t.queue.lock();
                        if let Some(how) = s.ended.clone() {
                            drop(s);
                            pending = None;
                            return Some(Err(io_err!("Worker.call {}: the worker stopped ({})", name, how)));
                        }
                        let first = s.waiting.front().is_some_and(|(n, _)| *n == t.number);
                        if !first || s.queued >= t.queue.limit {
                            return None;
                        }
                        s.waiting.pop_front();
                        s.queued += 1;
                        // room for the next one too: let it look
                        if s.queued < t.queue.limit {
                            if let Some((_, th)) = s.waiting.front() {
                                th.wake();
                            }
                        }
                        drop(s);
                        t.admitted = true;
                        let (call, tx, signal) = pending.take().expect("a call");
                        if tx.send(call).is_err() {
                            return Some(Err(io_err!("Worker.call {}: the worker stopped", name)));
                        }
                        signal.wake();
                        ticket = None;
                        return None;
                    }
                    let out = slot.lock().unwrap_or_else(|p| p.into_inner()).take()?;
                    Some(match out {
                        Ok(m) => Ok(m.into_value()),
                        Err(e) => Err(io_err!("Worker.call {}: {}", name, e)),
                    })
                }) as Poller)
            })();
            Some(r)
        }

        fn methods(&self) -> Vec<&'static str> {
            vec!["call", "close"]
        }
    }
}
