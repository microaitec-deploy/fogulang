//! Cooperative scheduler of tasks (`fg`) based on coroutines with their
//! own stack (corosensei).
//!
//! Fogu values use `Rc`, so they cannot cross OS threads. Tasks are
//! therefore coroutines on the same thread:
//!
//! * `fg f()` creates the coroutine and runs it **immediately** until it
//!   finishes or blocks (receiving from an empty channel, sending to a full one…).
//! * When it blocks, the task is queued and resumed whenever the main task
//!   (or another one) also blocks — see [`wait_until`].
//! * If a full pass over all tasks makes no progress, a deadlock is
//!   reported instead of hanging.
//! * Work running off this thread (I/O on the worker pool or the tokio
//!   runtime, see `native::rt`) counts as pending: the main task sleeps until
//!   it calls [`wake`] (or the next timer) instead of polling.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use corosensei::stack::DefaultStack;
use corosensei::{Coroutine, CoroutineResult, Yielder};

/// (Virtual) stack size of each task. Only the pages a task touches use
/// memory; on 32-bit targets the address space itself is scarce, so the
/// reservation is smaller there (a shallower recursion limit in tasks).
#[cfg(target_pointer_width = "64")]
pub const TASK_STACK: usize = 32 * 1024 * 1024;
#[cfg(not(target_pointer_width = "64"))]
pub const TASK_STACK: usize = 2 * 1024 * 1024;
/// Finished tasks give their stack back for the next `fg`: creating one is
/// an mmap + mprotect + page faults, destroying it an munmap.
const POOL_MAX: usize = 256;
/// What stays resident in a pooled stack (its top: where the next task
/// starts); deeper pages are returned to the system.
#[cfg_attr(not(unix), allow(dead_code))]
const POOL_KEEP: usize = 64 * 1024;
/// Safety margin before the end of the stack.
const STACK_MARGIN: usize = 512 * 1024;

type Task = Coroutine<(), (), Result<(), String>, TaskStack>;

/// Set (from any thread) when the one thing a parked task waits for has
/// happened. The scheduler does not resume a task whose gate is still closed:
/// with many tasks waiting for I/O, each completion then costs one look at
/// each gate instead of a switch into every task to ask it.
pub type Gate = std::sync::Arc<std::sync::atomic::AtomicBool>;

/// An operation that is starting (a native method called by the interpreter)
/// says what its completion sets; [`take_offered_gate`] collects it.
pub fn offer_gate(gate: Gate) {
    OFFERED.with(|o| *o.borrow_mut() = Some(gate));
}

pub fn take_offered_gate() -> Option<Gate> {
    OFFERED.with(|o| o.borrow_mut().take())
}

/// A gate that this thread will open, calling [`gate_opened`] when it does
/// (the reactor's): a task parked behind it leaves the run queue meanwhile.
pub fn local_gate(gate: &Gate) {
    LOCAL_GATES.with(|l| l.borrow_mut().insert(std::sync::Arc::as_ptr(gate) as usize));
}

/// A [`local_gate`] was opened: its task runs in the next pass.
pub fn gate_opened(gate: Gate) {
    LOCAL_GATES.with(|l| l.borrow_mut().remove(&(std::sync::Arc::as_ptr(&gate) as usize)));
    OPENED.with(|o| o.borrow_mut().push(gate));
}

/// A new gate that this thread opens (see [`local_gate`]): what a task parks
/// behind while it waits for a channel, a timer or a lock of this thread.
pub fn new_local_gate() -> Gate {
    let g = Gate::default();
    local_gate(&g);
    g
}

/// Opens a [`local_gate`]: its task runs in the next pass. False if it was
/// already open (its task was woken by something else).
pub fn open_gate(gate: &Gate) -> bool {
    if gate.swap(true, Ordering::AcqRel) {
        return false;
    }
    gate_opened(Gate::clone(gate));
    true
}

/// Opens `gate` (a [`local_gate`]) when `deadline` passes. The returned key
/// withdraws it ([`cancel_open_at`]) when the wait ends earlier.
pub fn open_at(deadline: Instant, gate: &Gate) -> (Instant, u64) {
    let key = (deadline, GATE_SEQ.with(|s| s.replace(s.get() + 1)));
    GATE_TIMERS.with(|t| t.borrow_mut().insert(key, Gate::clone(gate)));
    add_timer(deadline);
    key
}

pub fn cancel_open_at(key: (Instant, u64)) {
    GATE_TIMERS.with(|t| t.borrow_mut().remove(&key));
}

/// Opens the gates whose deadline passed, earliest first (so the tasks
/// sleeping on them resume in that order).
fn open_expired_gates() {
    let now = Instant::now();
    loop {
        let g = GATE_TIMERS.with(|t| {
            let mut t = t.borrow_mut();
            match t.first_key_value() {
                Some((k, _)) if k.0 <= now => t.pop_first().map(|(_, g)| g),
                _ => None,
            }
        });
        match g {
            Some(g) => {
                open_gate(&g);
            }
            None => return,
        }
    }
}

/// Are there enough tasks waiting that resuming each one to ask its
/// condition (every pass) costs more than parking it behind a gate?
pub fn crowded() -> bool {
    QUEUE.with(|q| q.borrow().len()) + PARKED.with(|p| p.borrow().len()) >= 16
}

/// Lets the other tasks run once (`time.delay(0)`, `Fogu.sleep(0)`): a
/// task goes to the back of the run queue; the main program runs one pass.
pub fn yield_now() -> Result<(), String> {
    note_progress();
    let mut first = true;
    wait_until(|| !std::mem::replace(&mut first, false))
}

/// Puts a task that suspended back where the scheduler finds it: parked
/// behind its gate when this thread is the one that opens it, queued otherwise.
fn requeue(task: Task) {
    let gate = PARK_GATE.with(|g| g.borrow_mut().take());
    if let Some(g) = &gate {
        let key = std::sync::Arc::as_ptr(g) as usize;
        let local = !g.load(Ordering::Acquire) && LOCAL_GATES.with(|l| l.borrow().contains(&key));
        if local && PARKED.with(|p| !p.borrow().contains_key(&key)) {
            PARKED.with(|p| p.borrow_mut().insert(key, task));
            return;
        }
    }
    QUEUE.with(|q| q.borrow_mut().push_back((task, gate)));
}

/// Tasks alive on stacks of their own mapping (with a guard page) before the
/// next ones share big mappings. Each guarded stack costs the process two
/// memory mappings and Linux allows 65530 of them (`vm.max_map_count`): a
/// program with tens of thousands of tasks would run out of mappings — for its
/// stacks and for everything else (the heap, threads).
#[cfg(unix)]
const GUARDED_MAX: usize = 8192;

/// The stack of a task.
pub enum TaskStack {
    /// Its own mapping, ending in a guard page.
    Guarded(DefaultStack),
    /// A slice of a mapping shared with other tasks ([`slab`]).
    #[cfg(unix)]
    Slab(slab::SlabStack),
}

// SAFETY: `Guarded` is corosensei's own stack. A `Slab` stack is `TASK_STACK`
// bytes of mapped memory below `base`; it has no guard page, so its overflow
// protection is the stack limit the interpreter and compiled code check on
// every call (`stack_ok`, `STACK_MARGIN` before the end).
unsafe impl corosensei::stack::Stack for TaskStack {
    fn base(&self) -> corosensei::stack::StackPointer {
        match self {
            TaskStack::Guarded(s) => s.base(),
            #[cfg(unix)]
            TaskStack::Slab(s) => s.base(),
        }
    }

    fn limit(&self) -> corosensei::stack::StackPointer {
        match self {
            TaskStack::Guarded(s) => s.limit(),
            #[cfg(unix)]
            TaskStack::Slab(s) => s.limit(),
        }
    }

    #[cfg(windows)]
    fn teb_fields(&self) -> corosensei::stack::StackTebFields {
        match self {
            TaskStack::Guarded(s) => s.teb_fields(),
        }
    }

    #[cfg(windows)]
    fn update_teb_fields(&mut self, stack_limit: usize, guaranteed_stack_bytes: usize) {
        match self {
            TaskStack::Guarded(s) => s.update_teb_fields(stack_limit, guaranteed_stack_bytes),
        }
    }
}

/// Task stacks carved out of big mappings: no system call to create one, and
/// one memory mapping per [`CHUNK`] stacks instead of two per stack, so the
/// number of tasks is bounded by memory, not by `vm.max_map_count`.
#[cfg(unix)]
mod slab {
    use super::TASK_STACK;
    use corosensei::stack::StackPointer;
    use std::cell::RefCell;

    /// Stacks per mapping.
    const CHUNK: usize = 64;

    thread_local! {
        /// Bases (highest addresses) of the free stacks of this thread.
        static FREE: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    }

    pub struct SlabStack {
        base: usize,
    }

    impl SlabStack {
        pub fn base(&self) -> StackPointer {
            StackPointer::new(self.base).expect("a mapped stack")
        }

        pub fn limit(&self) -> StackPointer {
            StackPointer::new(self.base - TASK_STACK).expect("a mapped stack")
        }

        /// Gives the pages below the top `keep` bytes back to the system.
        pub fn trim(&self, keep: usize) {
            // SAFETY: the range is inside this stack's own slice of the mapping.
            unsafe {
                libc::madvise((self.base - TASK_STACK) as *mut libc::c_void, TASK_STACK - keep, libc::MADV_DONTNEED);
            }
        }
    }

    impl Drop for SlabStack {
        fn drop(&mut self) {
            // the mapping stays; the slice is free for the next task
            let _ = FREE.try_with(|f| f.borrow_mut().push(self.base));
        }
    }

    /// Free stacks waiting for a task.
    pub fn free() -> usize {
        FREE.with(|f| f.borrow().len())
    }

    pub fn take() -> Result<SlabStack, String> {
        FREE.with(|f| {
            let mut f = f.borrow_mut();
            if let Some(base) = f.pop() {
                return Ok(SlabStack { base });
            }
            let len = CHUNK * TASK_STACK;
            // SAFETY: a fresh anonymous mapping; only the pages a task touches use memory.
            let p = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    len,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE,
                    -1,
                    0,
                )
            };
            if p == libc::MAP_FAILED {
                return Err(format!("could not create the task stack: {}", std::io::Error::last_os_error()));
            }
            // no transparent huge pages (see `take_stack`)
            #[cfg(target_os = "linux")]
            // SAFETY: the mapping just created.
            unsafe {
                libc::madvise(p, len, libc::MADV_NOHUGEPAGE);
            }
            let start = p as usize;
            for i in (1..CHUNK).rev() {
                f.push(start + (i + 1) * TASK_STACK);
            }
            Ok(SlabStack { base: start + TASK_STACK })
        })
    }
}

#[derive(Clone, Copy)]
struct Ctx {
    yielder: *const Yielder<(), ()>,
    stack_limit: usize,
    /// [`task_id`]: unique for the whole run (a yielder's address is not: a
    /// pooled stack gives the next task the same one).
    id: usize,
}

thread_local! {
    static QUEUE: RefCell<VecDeque<(Task, Option<Gate>)>> = const { RefCell::new(VecDeque::new()) };
    /// When this thread last saw something arrive while it had nothing to run.
    static LAST_EVENT: Cell<Option<Instant>> = const { Cell::new(None) };
    /// The gate of the task that just suspended (see [`wait_until_on`]).
    static PARK_GATE: RefCell<Option<Gate>> = const { RefCell::new(None) };
    /// A gate offered by the operation being started (see [`offer_gate`]).
    static OFFERED: RefCell<Option<Gate>> = const { RefCell::new(None) };
    /// Tasks waiting behind a gate that only this thread opens (a socket of
    /// its reactor), by the address of the gate: they are not in `QUEUE`, so
    /// a pass costs nothing for them, and [`gate_opened`] brings each back.
    static PARKED: RefCell<rustc_hash::FxHashMap<usize, Task>> = RefCell::new(rustc_hash::FxHashMap::default());
    /// Gates this thread opened since the last pass.
    static OPENED: RefCell<Vec<Gate>> = const { RefCell::new(Vec::new()) };
    /// Gates that are opened on this thread, and announced with [`gate_opened`].
    static LOCAL_GATES: RefCell<rustc_hash::FxHashSet<usize>> = RefCell::new(rustc_hash::FxHashSet::default());
    static CTX: Cell<Ctx> = const { Cell::new(Ctx { yielder: std::ptr::null(), stack_limit: 0, id: 0 }) };
    /// The id of the next task (0 is the main program).
    static NEXT_TASK_ID: Cell<usize> = const { Cell::new(1) };
    /// Gates to open at a deadline (sleeping tasks, `timeout` channels), by
    /// deadline and then by arrival.
    static GATE_TIMERS: RefCell<std::collections::BTreeMap<(Instant, u64), Gate>> = const { RefCell::new(std::collections::BTreeMap::new()) };
    static GATE_SEQ: Cell<u64> = const { Cell::new(0) };
    static PROGRESS: Cell<u64> = const { Cell::new(0) };
    /// Pending deadlines of `timeout(d)` channels.
    /// Pending deadlines, ordered and without duplicates: waiters re-add theirs
    /// every time they are checked (each wake-up), so equal ones must collapse.
    static TIMERS: RefCell<std::collections::BTreeSet<Instant>> = const { RefCell::new(std::collections::BTreeSet::new()) };
    static STACKS: RefCell<Vec<DefaultStack>> = const { RefCell::new(Vec::new()) };
    /// Guarded stacks in use by tasks of this thread.
    static GUARDED: Cell<usize> = const { Cell::new(0) };
}

/// A task stack: a pooled one, or a new one.
fn take_stack() -> Result<TaskStack, String> {
    #[cfg(unix)]
    if GUARDED.with(|g| g.get()) >= GUARDED_MAX {
        return slab::take().map(TaskStack::Slab);
    }
    GUARDED.with(|g| g.set(g.get() + 1));
    if let Some(s) = STACKS.with(|p| p.borrow_mut().pop()) {
        return Ok(TaskStack::Guarded(s));
    }
    let stack = match DefaultStack::new(TASK_STACK) {
        Ok(s) => s,
        Err(e) => {
            GUARDED.with(|g| g.set(g.get() - 1));
            // out of mappings before the threshold (other code uses them too)
            #[cfg(unix)]
            return slab::take().map(TaskStack::Slab).map_err(|_| format!("could not create the task stack: {}", e));
            #[cfg(not(unix))]
            return Err(format!("could not create the task stack: {}", e));
        }
    };
    // no transparent huge pages: the kernel would otherwise give some stacks a whole 2 MB page
    // on their first fault, and a parked task only needs a few 4 KB pages
    #[cfg(target_os = "linux")]
    unsafe {
        let top = { use corosensei::stack::Stack; stack.base().get() };
        libc::madvise((top - TASK_STACK) as *mut libc::c_void, TASK_STACK, libc::MADV_NOHUGEPAGE);
    }
    Ok(TaskStack::Guarded(stack))
}

/// Gives the stack of a finished task back to the pool.
fn recycle(task: Task) {
    if task.started() && !task.done() {
        return; // still holds frames: never reused
    }
    let stack = match task.into_stack() {
        TaskStack::Guarded(s) => s,
        #[cfg(unix)]
        TaskStack::Slab(s) => {
            // back to its slab (on drop). The first free ones keep their top
            // pages for the next task; the rest give every page back, or a
            // burst of tasks would leave its stacks resident forever (a slab
            // is never unmapped)
            s.trim(if slab::free() < POOL_MAX { POOL_KEEP } else { 0 });
            return;
        }
    };
    GUARDED.with(|g| g.set(g.get().saturating_sub(1)));
    STACKS.with(|p| {
        let mut p = p.borrow_mut();
        if p.len() >= POOL_MAX {
            return; // dropped: unmapped
        }
        // a deep recursion left pages behind: give them back (they read as zeros again)
        #[cfg(target_os = "linux")]
        unsafe {
            let top = { use corosensei::stack::Stack; stack.base().get() };
            libc::madvise((top - TASK_STACK) as *mut libc::c_void, TASK_STACK - POOL_KEEP, libc::MADV_DONTNEED);
        }
        p.push(stack);
    });
}

static STRICT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// How the error that ended an `fg` task is shown (the CLI renders it as a
/// diagnostic, with its code and source line).
static TASK_ERROR_REPORTER: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();

/// Installs the reporter of task errors (once; later calls are ignored).
pub fn set_task_error_reporter(f: fn(&str)) {
    let _ = TASK_ERROR_REPORTER.set(f);
}

thread_local! {
    /// Tasks of this thread that ended with an error, and the last error.
    static TASK_FAILURES: Cell<u64> = const { Cell::new(0) };
    static LAST_TASK_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// How many `fg` tasks of this thread ended with an error, and the last one
/// (`fogu test` fails a test during which one did).
pub fn task_failures() -> (u64, Option<String>) {
    (TASK_FAILURES.with(|c| c.get()), LAST_TASK_ERROR.with(|l| l.borrow().clone()))
}

fn report_task_error(e: &str) {
    TASK_FAILURES.with(|c| c.set(c.get() + 1));
    LAST_TASK_ERROR.with(|l| *l.borrow_mut() = Some(e.to_string()));
    match TASK_ERROR_REPORTER.get() {
        Some(report) => report(e),
        None => eprintln!("error in task (fg): {}", e),
    }
}

/// `--strict`: an error in an `fg` task terminates the process (spec §31).
/// By default the error is reported and the other tasks keep running.
pub fn set_strict(on: bool) {
    STRICT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Registers the deadline of a `timeout(d)` channel: while there are pending
/// deadlines, making no progress is not a deadlock — we wait for the deadline.
pub fn add_timer(deadline: Instant) {
    TIMERS.with(|t| t.borrow_mut().insert(deadline));
}

/// Bumped by [`wake`], the wake-up of every thread (for work that does not
/// know which thread waits for it). A thread's own wake-ups are its
/// [`Signal`]'s; a sleeper watches both (see [`stamp`]).
static WAKE_GEN: AtomicU64 = AtomicU64::new(0);
/// How many threads sleep on their condition variable; [`wake`] only looks
/// for them (in `CV_ASLEEP`) when one does, so the common case (the
/// interpreter is busy, e.g. a message per WebSocket frame) costs two atomics,
/// not a lock and a futex call.
static CV_SLEEPERS: AtomicUsize = AtomicUsize::new(0);
/// The signals of the threads asleep on their condition variable, for [`wake`].
static CV_ASLEEP: Mutex<Vec<std::sync::Arc<Signal>>> = Mutex::new(Vec::new());

/// The wake-up of one interpreter thread (the main one, each `sync.Worker`):
/// what another thread holds to wake *this* one only (FDE M1,
/// `docs/architecture/fde.md`). Work started by a thread ([`IoGuard`]) counts
/// as in flight for that thread alone, and its end wakes that thread alone.
pub struct Signal {
    /// Bumped by [`Signal::wake`].
    generation: AtomicU64,
    /// [`IoGuard`]s made on this thread and not yet dropped: while one exists,
    /// making no progress is waiting, not a deadlock.
    in_flight: AtomicUsize,
    /// The thread waits on `cv` (under `lock`).
    cv_asleep: AtomicBool,
    lock: Mutex<()>,
    cv: Condvar,
    /// The thread sleeps in its reactor's `epoll_wait` (set by the reactor).
    #[cfg(target_os = "linux")]
    pub(crate) epoll_asleep: std::sync::Arc<AtomicBool>,
    /// The reactor's eventfd, -1 when it has none (or it is gone).
    #[cfg(target_os = "linux")]
    pub(crate) epoll_event: Mutex<i32>,
}

impl Signal {
    fn new() -> Signal {
        Signal {
            generation: AtomicU64::new(0),
            in_flight: AtomicUsize::new(0),
            cv_asleep: AtomicBool::new(false),
            lock: Mutex::new(()),
            cv: Condvar::new(),
            #[cfg(target_os = "linux")]
            epoll_asleep: std::sync::Arc::new(AtomicBool::new(false)),
            #[cfg(target_os = "linux")]
            epoll_event: Mutex::new(-1),
        }
    }

    /// Wakes this thread (callable from any thread). No wake-up is lost: the
    /// sleeper marks itself asleep *before* it reads the generation, and this
    /// bumps the generation *before* it reads the marks (all `SeqCst`); the
    /// notification is sent under the sleeper's lock, so after it waits.
    pub fn wake(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        #[cfg(target_os = "linux")]
        if self.epoll_asleep.load(Ordering::SeqCst) {
            let fd = self.epoll_event.lock().unwrap_or_else(|p| p.into_inner());
            if *fd >= 0 {
                let one = 1u64;
                // SAFETY: the reactor's own eventfd, kept open while `fd` is held
                unsafe { libc::write(*fd, &one as *const u64 as *const libc::c_void, 8) };
            }
        }
        if self.cv_asleep.load(Ordering::SeqCst) {
            let _g = self.lock.lock().unwrap_or_else(|p| p.into_inner());
            self.cv.notify_all();
        }
    }
}

thread_local! {
    static SIGNAL: std::sync::Arc<Signal> = std::sync::Arc::new(Signal::new());
}

/// This thread's [`Signal`]: give it to whoever must wake this thread.
pub fn this_thread() -> std::sync::Arc<Signal> {
    SIGNAL.with(std::sync::Arc::clone)
}

/// What a sleeper compares to know whether it was woken since it looked:
/// both counters only grow, so their sum changes when either does.
fn stamp() -> u64 {
    WAKE_GEN.load(Ordering::SeqCst).wrapping_add(SIGNAL.with(|s| s.generation.load(Ordering::SeqCst)))
}

/// Wakes every interpreter thread: something one of them may be waiting for
/// is ready. For work that knows its thread, [`Signal::wake`] wakes only that
/// one. Callable from any thread.
pub fn wake() {
    WAKE_GEN.fetch_add(1, Ordering::SeqCst);
    #[cfg(target_os = "linux")]
    super::reactor::notify();
    if CV_SLEEPERS.load(Ordering::SeqCst) > 0 {
        for s in CV_ASLEEP.lock().unwrap_or_else(|p| p.into_inner()).iter() {
            let _g = s.lock.lock().unwrap_or_else(|p| p.into_inner());
            s.cv.notify_all();
        }
    }
}

/// Marks an operation running off this thread: while one exists, making no
/// progress is not a deadlock. Dropping it (on any thread) wakes the thread
/// that made it.
pub struct IoGuard(std::sync::Arc<Signal>);

impl IoGuard {
    pub fn new() -> IoGuard {
        let s = this_thread();
        s.in_flight.fetch_add(1, Ordering::SeqCst);
        IoGuard(s)
    }
}

impl Default for IoGuard {
    fn default() -> Self {
        IoGuard::new()
    }
}

impl Drop for IoGuard {
    fn drop(&mut self) {
        // The order matters to the deadlock check of `wait_until`, which reads
        // the wake stamp, runs the tasks and then reads the in-flight count:
        // the generation moves *before* the operation stops counting as in
        // flight (so a scheduler that polled the tasks too early sees a new
        // stamp and looks again instead of reporting a deadlock), and the real
        // wake-up comes *after* (so a scheduler that went to sleep because the
        // operation was still in flight is woken).
        self.0.generation.fetch_add(1, Ordering::SeqCst);
        self.0.in_flight.fetch_sub(1, Ordering::SeqCst);
        self.0.wake();
    }
}

/// Operations of this thread still running elsewhere.
fn in_flight() -> usize {
    SIGNAL.with(|s| s.in_flight.load(Ordering::SeqCst))
}

/// Sleeps until [`wake`] is called after `since` was read, or `deadline`.
/// `idle`: the thread waits for work from another thread (a `sync.Worker`
/// between calls, [`wait_for_work`]) rather than for an answer: it does not
/// spin first. A worker spinning while its caller serializes the next call's
/// arguments cost that caller up to 17% more CPU on 64 KB calls (FDE M1,
/// `docs/architecture/fde.md`): on a core shared by two hardware threads the
/// spin takes the caller's execution units. Without the spin a worker still
/// takes a call that arrives while it finishes the previous one.
fn sleep_until_woken(since: u64, deadline: Option<Instant>, idle: bool) {
    // An answer that is about to arrive (a request–reply exchange with a
    // peer on this machine, an I/O thread finishing) is cheaper to wait for
    // awake than asleep: going to sleep and being woken costs tens of
    // microseconds, more on a virtual machine. So look a little longer first:
    // 20 µs, or 200 µs when something arrived in the last millisecond (a
    // server under load would otherwise sleep between every batch of
    // requests). An idle program pays this once and then sleeps for good.
    let started = Instant::now();
    let hot = LAST_EVENT.with(|l| l.get()).is_some_and(|t| started.saturating_duration_since(t) < std::time::Duration::from_millis(1));
    let spin_until = started + std::time::Duration::from_micros(if idle { 0 } else if hot { 200 } else { 20 });
    loop {
        for _ in 0..32 {
            if stamp() != since {
                LAST_EVENT.with(|l| l.set(Some(Instant::now())));
                return;
            }
            std::hint::spin_loop();
        }
        // a socket this thread's tasks wait for may be what arrives
        #[cfg(target_os = "linux")]
        if super::reactor::poll_now() {
            LAST_EVENT.with(|l| l.set(Some(Instant::now())));
            return;
        }
        let now = Instant::now();
        if now >= spin_until || deadline.is_some_and(|d| d <= now) {
            break;
        }
    }
    // tasks of this thread wait for sockets: sleep on them (a wake-up from
    // another thread interrupts it through the reactor's eventfd)
    #[cfg(target_os = "linux")]
    if super::reactor::waiting() {
        let timeout = deadline.map(|d| d.saturating_duration_since(Instant::now()));
        if super::reactor::sleep(timeout, || stamp() != since) {
            return;
        }
    }
    let me = this_thread();
    // listed before taking its own lock: `wake` takes the list's lock, then
    // each sleeper's — never the other way round
    CV_ASLEEP.lock().unwrap_or_else(|p| p.into_inner()).push(std::sync::Arc::clone(&me));
    let mut g = me.lock.lock().unwrap_or_else(|p| p.into_inner());
    me.cv_asleep.store(true, Ordering::SeqCst);
    CV_SLEEPERS.fetch_add(1, Ordering::SeqCst);
    while stamp() == since {
        match deadline {
            None => g = me.cv.wait(g).unwrap_or_else(|p| p.into_inner()),
            Some(d) => {
                let now = Instant::now();
                if d <= now {
                    break;
                }
                g = me.cv.wait_timeout(g, d - now).unwrap_or_else(|p| p.into_inner()).0;
            }
        }
    }
    CV_SLEEPERS.fetch_sub(1, Ordering::SeqCst);
    me.cv_asleep.store(false, Ordering::SeqCst);
    drop(g);
    let mut asleep = CV_ASLEEP.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(i) = asleep.iter().position(|s| std::sync::Arc::ptr_eq(s, &me)) {
        asleep.swap_remove(i);
    }
}

/// Restores what [`set_switch_hook`]'s capture saw.
pub type Restore = Box<dyn FnOnce()>;

thread_local! {
    /// Saves per-task interpreter state (the current file and line) when a
    /// task gives up the thread, and restores it when it gets it back.
    static SWITCH_HOOK: RefCell<Option<(usize, Rc<dyn Fn() -> Restore>)>> = const { RefCell::new(None) };
}

/// Installs the hook (`owner` identifies who installed it).
pub fn set_switch_hook(owner: usize, hook: Rc<dyn Fn() -> Restore>) {
    SWITCH_HOOK.with(|h| *h.borrow_mut() = Some((owner, hook)));
}

/// Removes the hook if `owner` installed it.
pub fn clear_switch_hook(owner: usize) {
    SWITCH_HOOK.with(|h| {
        let mut h = h.borrow_mut();
        if h.as_ref().is_some_and(|(o, _)| *o == owner) {
            *h = None;
        }
    });
}

fn capture() -> Option<Restore> {
    let hook = SWITCH_HOOK.with(|h| h.borrow().as_ref().map(|(_, f)| Rc::clone(f)));
    hook.map(|f| f())
}

/// The id of the running task (0 for the main program): never given to
/// another task of the same run, so state keyed by it (a `fogu:vm`
/// cancellation, a lock's owner) cannot reach a later task.
pub fn task_id() -> usize {
    CTX.with(|c| c.get().id)
}

/// Is the current code running inside an `fg` task?
pub fn in_task() -> bool {
    !CTX.with(|c| c.get()).yielder.is_null()
}

/// Removes the nearest pending deadline.
/// The earliest pending deadline. Deadlines already passed are all dropped at
/// once (the waiters that still need one re-add it when they are checked).
fn take_next_timer() -> Option<Instant> {
    TIMERS.with(|t| {
        let mut t = t.borrow_mut();
        let first = *t.first()?;
        let now = Instant::now();
        if first <= now {
            *t = t.split_off(&now);
        } else {
            t.pop_first();
        }
        Some(first)
    })
}

#[inline(always)]
fn sp() -> usize {
    let x = 0u8;
    std::hint::black_box(&x) as *const u8 as usize
}

/// Sets the stack limit of the current thread (called when the interpreter's
/// main thread starts, with the size of its stack).
/// Runs `f` on this thread, on a fresh stack of `size` bytes (virtual memory,
/// used only as far as the recursion goes), and returns what it returns;
/// `Err(f)` if the stack could not be reserved. This is how the interpreter
/// gets its large stack without a thread of its own: `f` calls
/// [`init_main_stack`] first, like the thread would.
#[cfg(not(target_family = "wasm"))]
pub fn run_on_stack<R: 'static, F: FnOnce() -> R + 'static>(size: usize, f: F) -> Result<R, F> {
    let Ok(stack) = DefaultStack::new(size) else {
        return Err(f);
    };
    let mut run = Coroutine::with_stack(stack, move |_: &Yielder<(), ()>, ()| f());
    match run.resume(()) {
        CoroutineResult::Return(r) => Ok(r),
        CoroutineResult::Yield(()) => unreachable!("the main stack never yields"),
    }
}

pub fn init_main_stack(size: usize) {
    let limit = sp().saturating_sub(size.saturating_sub(STACK_MARGIN));
    CTX.with(|c| {
        let mut v = c.get();
        v.stack_limit = limit;
        c.set(v);
    });
}

/// Is there enough stack left for one more level of recursion?
#[inline]
pub fn stack_ok() -> bool {
    sp() > CTX.with(|c| c.get().stack_limit)
}

/// The lowest address the stack of the running thread / task may reach
/// (0 if unknown).
pub fn stack_limit() -> usize {
    CTX.with(|c| c.get().stack_limit)
}

/// Bytes of stack still available (0 if unknown/exhausted).
pub fn stack_remaining() -> usize {
    sp().saturating_sub(CTX.with(|c| c.get().stack_limit))
}

/// Records that something progressed (send/receive completed, task finished).
pub fn note_progress() {
    PROGRESS.with(|p| p.set(p.get().wrapping_add(1)));
}

fn progress() -> u64 {
    PROGRESS.with(|p| p.get())
}

/// What must not outlive the task that took it (a SQL transaction's connection), by task.
type TaskEnds = rustc_hash::FxHashMap<usize, Vec<(usize, Box<dyn FnOnce()>)>>;

thread_local! {
    static TASK_ENDS: RefCell<TaskEnds> = RefCell::new(TaskEnds::default());
}

/// How many tasks, on any thread, have something in `TASK_ENDS`. The end of a task reads
/// only this (a plain load: a thread-local read costs several times more, on every task).
static TASK_ENDS_LEN: AtomicUsize = AtomicUsize::new(0);

/// Runs `f` when the running task ends, however it ends (returned, failed) — or at
/// [`end_task_scope`]. One `f` per `key` and task: asking again while it waits does nothing.
/// The main program is no task: nothing is kept for it (the process ends with it).
pub fn at_task_end(key: usize, f: impl FnOnce() + 'static) {
    if !in_task() {
        return;
    }
    let id = task_id();
    TASK_ENDS.with(|t| {
        let mut t = t.borrow_mut();
        let ends = t.entry(id).or_insert_with(|| {
            TASK_ENDS_LEN.fetch_add(1, Ordering::Relaxed);
            Vec::new()
        });
        if ends.iter().all(|(k, _)| *k != key) {
            ends.push((key, Box::new(f)));
        }
    });
}

/// The running task finished one unit of work for somebody else: what [`at_task_end`] kept
/// for it runs now. For a task that serves many requests (the direct HTTP server calls each
/// handler inline), so that a request ends like a task of its own would.
pub fn end_task_scope() {
    if TASK_ENDS_LEN.load(Ordering::Relaxed) == 0 {
        return;
    }
    run_task_ends();
}

#[cold]
fn run_task_ends() {
    let id = task_id();
    let ends = TASK_ENDS.with(|t| t.borrow_mut().remove(&id));
    if ends.is_some() {
        TASK_ENDS_LEN.fetch_sub(1, Ordering::Relaxed);
    }
    for (_, f) in ends.into_iter().flatten() {
        f();
    }
}

/// Creates a task and runs it right away until it blocks/finishes.
pub fn spawn(f: Box<dyn FnOnce() -> Result<(), String>>) -> Result<(), String> {
    let stack = take_stack()?;
    let id = NEXT_TASK_ID.with(|n| n.replace(n.get() + 1));
    let mut task: Task = Coroutine::with_stack(stack, move |yielder, ()| {
        let limit = sp().saturating_sub(TASK_STACK - STACK_MARGIN);
        let mine = Ctx {
            yielder: yielder as *const _,
            stack_limit: limit,
            id,
        };
        CTX.with(|c| c.set(mine));
        let r = f();
        end_task_scope();
        r
    });
    note_progress();
    let finished = step(&mut task);
    if finished {
        recycle(task);
    } else {
        requeue(task);
    }
    Ok(())
}

/// Resumes a task once. Returns `true` if it finished.
fn step(task: &mut Task) -> bool {
    let prev = CTX.with(|c| c.get());
    let r = task.resume(());
    CTX.with(|c| c.set(prev));
    match r {
        CoroutineResult::Yield(()) => false,
        CoroutineResult::Return(res) => {
            note_progress();
            if let Err(e) = res {
                task_failed(e);
            }
            true
        }
    }
}

/// Runs one round over all queued tasks.
fn run_pass() {
    if HAS_SOURCES.with(|h| h.get()) {
        poll_sources();
    }
    open_expired_gates();
    // tasks whose socket (channel, timer…) became ready
    let opened = OPENED.with(|o| std::mem::take(&mut *o.borrow_mut()));
    for g in opened {
        let key = std::sync::Arc::as_ptr(&g) as usize;
        if let Some(task) = PARKED.with(|p| p.borrow_mut().remove(&key)) {
            QUEUE.with(|q| q.borrow_mut().push_back((task, None)));
        }
    }
    let n = QUEUE.with(|q| q.borrow().len());
    for _ in 0..n {
        let task = QUEUE.with(|q| q.borrow_mut().pop_front());
        let Some((mut task, gate)) = task else { break };
        // still waiting for its operation: not worth a switch into it
        if gate.as_ref().is_some_and(|g| !g.load(Ordering::Acquire)) {
            QUEUE.with(|q| q.borrow_mut().push_back((task, gate)));
            continue;
        }
        if step(&mut task) {
            recycle(task);
        } else {
            requeue(task);
        }
    }
}

/// Blocks the current task until `ready()` is true, yielding control to
/// the other tasks. Returns an error on deadlock.
pub fn wait_until(ready: impl FnMut() -> bool) -> Result<(), String> {
    wait_until_on(None, ready)
}

/// [`wait_until`] for a condition that can only become true after `gate` is
/// set: a task waiting this way is not resumed (to ask `ready`) before that.
pub fn wait_until_on(gate: Option<&Gate>, ready: impl FnMut() -> bool) -> Result<(), String> {
    wait_inner(gate, true, false, ready)
}

/// [`wait_until`] for a thread that serves others (a `sync.Worker` waiting
/// for its next call): its tasks run meanwhile, and when none can run it
/// sleeps until woken instead of reporting a deadlock — the work it waits
/// for comes from another thread, which wakes it through [`this_thread`].
pub fn wait_for_work(ready: impl FnMut() -> bool) -> Result<(), String> {
    wait_inner(None, true, true, ready)
}

/// [`wait_until_on`] for a caller that restores the interpreter's position
/// itself after the wait (`Interpreter::poll_async`): the scheduler's
/// capture of it at every switch would only repeat that work.
pub fn wait_until_on_restored(gate: Option<&Gate>, ready: impl FnMut() -> bool) -> Result<(), String> {
    wait_inner(gate, false, false, ready)
}

fn wait_inner(gate: Option<&Gate>, keep: bool, idle: bool, mut ready: impl FnMut() -> bool) -> Result<(), String> {
    let capture = || if keep { capture() } else { None };
    loop {
        if ready() {
            return Ok(());
        }
        if DISCARDING.with(|d| d.get()) {
            return Err(ENDED.into());
        }
        let ctx = CTX.with(|c| c.get());
        if !ctx.yielder.is_null() {
            // Inside a task: yield to the resumer.
            if let Some(g) = gate {
                PARK_GATE.with(|p| *p.borrow_mut() = Some(Gate::clone(g)));
            }
            let state = capture();
            unsafe { (*ctx.yielder).suspend(()) };
            CTX.with(|c| c.set(ctx));
            if let Some(restore) = state {
                restore();
            }
            continue;
        }
        // Main task: run the others.
        let woken = stamp();
        let before = progress();
        let state = capture();
        // sockets that became ready while tasks were running
        #[cfg(target_os = "linux")]
        if super::reactor::poll_now() {
            note_progress();
        }
        run_pass();
        if let Some(restore) = state {
            restore();
        }
        if ready() {
            return Ok(());
        }
        if progress() == before {
            // work this thread started that is still running elsewhere
            let busy = idle || in_flight() > 0;
            // a task waiting for a socket is waiting for the outside world
            #[cfg(target_os = "linux")]
            let busy = busy || super::reactor::waiting();
            if let Some(deadline) = take_next_timer() {
                // a completion (wake) ends the sleep early; the deadline
                // stays pending until it passes
                sleep_until_woken(woken, Some(deadline), idle);
                if Instant::now() < deadline {
                    add_timer(deadline);
                }
                continue;
            }
            if busy {
                sleep_until_woken(woken, None, idle);
                continue;
            }
            // Work off this thread that finished *during* the pass above is no
            // longer in flight, and the task waiting for it was polled before
            // its result arrived: nothing progressed, yet it is not a
            // deadlock. Every completion bumps the wake generation, so a new
            // generation means "look again".
            if stamp() != woken {
                continue;
            }
            return Err(
                "deadlock: all tasks are blocked waiting on channels".into(),
            );
        }
    }
}

/// Ends the main program: discards pending tasks (like Go).
pub fn shutdown() {
    EPOCH.with(|e| e.set(e.get() + 1));
    QUEUE.with(|q| {
        // We do not drop suspended coroutines (that would require unwinding
        // their stacks); the process is about to exit anyway.
        for (t, _) in q.borrow_mut().drain(..) {
            std::mem::forget(t);
        }
        PARKED.with(|p| {
            for (_, t) in p.borrow_mut().drain() {
                std::mem::forget(t);
            }
        });
    });
}

thread_local! {
    static EPOCH: Cell<usize> = const { Cell::new(0) };
}

/// How many times this thread's tasks were all forgotten (`shutdown`): a module that
/// remembers "my task is running" compares it, since a forgotten task never says it ended.
pub fn epoch() -> usize {
    EPOCH.with(|e| e.get())
}

/// A task ended with an error: reported, and under `--strict` the end of the process —
/// or, on a worker's thread, of the worker (FDE M3, `docs/architecture/fde-m3.md` §3.4).
/// A worker's program that asked to end (`process.exit`) is not an error.
#[cold]
fn task_failed(e: String) {
    if e.contains(WORKER_EXIT) {
        return;
    }
    report_task_error(&e);
    if STRICT.load(std::sync::atomic::Ordering::Relaxed) {
        if is_worker_thread() {
            request_end(EndRequest::Failed(e));
            return;
        }
        eprintln!("--strict: terminating the process");
        std::process::exit(1);
    }
}

/// The error a worker's `process.exit` raises to unwind the call or task that made it:
/// never shown, the worker ends with [`EndRequest::Exited`] (FDE M3).
pub const WORKER_EXIT: &str = "\u{1}the worker's program asked to end";

/// What a wait answers while a worker's tasks are being dropped (FDE M3).
pub const ENDED: &str = "the worker ended";

/// Why a worker's thread must end before its `Worker` value is closed (FDE M3).
#[derive(Clone, Debug)]
pub enum EndRequest {
    /// `--strict` and one of its tasks failed.
    Failed(String),
    /// Its program called `process.exit(code)` (or `Fogu.exit`).
    Exited(i32),
}

thread_local! {
    /// This thread runs a `sync.Worker`.
    static WORKER_THREAD: Cell<bool> = const { Cell::new(false) };
    /// The worker must end (the first request wins).
    static END_REQUEST: RefCell<Option<EndRequest>> = const { RefCell::new(None) };
    /// The worker's tasks are being dropped ([`discard`]): no wait may suspend.
    static DISCARDING: Cell<bool> = const { Cell::new(false) };
    /// Things another thread finishes, looked at on every pass ([`add_source`]).
    static SOURCES: RefCell<Vec<Box<dyn FnMut() -> bool>>> = const { RefCell::new(Vec::new()) };
    static HAS_SOURCES: Cell<bool> = const { Cell::new(false) };
}

/// This thread runs a `sync.Worker` (set once, when it starts).
pub fn mark_worker_thread() {
    WORKER_THREAD.with(|w| w.set(true));
}

pub fn is_worker_thread() -> bool {
    WORKER_THREAD.with(|w| w.get())
}

/// Asks this worker's thread to end after the step it is in.
pub fn request_end(r: EndRequest) {
    END_REQUEST.with(|e| {
        let mut e = e.borrow_mut();
        if e.is_none() {
            *e = Some(r);
        }
    });
    note_progress();
}

pub fn end_requested() -> bool {
    END_REQUEST.with(|e| e.borrow().is_some())
}

pub fn take_end_request() -> Option<EndRequest> {
    END_REQUEST.with(|e| e.borrow_mut().take())
}

/// Polls `f` on every pass of this thread's scheduler until it returns true: how this
/// thread learns of something another thread finished (that thread wakes it, with an
/// [`IoGuard`] it drops). `w.done` is delivered this way.
pub fn add_source(f: Box<dyn FnMut() -> bool>) {
    SOURCES.with(|s| s.borrow_mut().push(f));
    HAS_SOURCES.with(|h| h.set(true));
}

/// Polls the sources now (a channel fed by one is being looked at).
pub fn poll_sources_now() {
    if HAS_SOURCES.with(|h| h.get()) {
        poll_sources();
    }
}

#[cold]
fn poll_sources() {
    let mut list = SOURCES.with(|s| std::mem::take(&mut *s.borrow_mut()));
    let before = list.len();
    list.retain_mut(|f| !f());
    if list.len() != before {
        note_progress();
    }
    SOURCES.with(|s| {
        let mut s = s.borrow_mut();
        // sources added while these ran come after them
        list.append(&mut s);
        *s = list;
        HAS_SOURCES.with(|h| h.set(!s.is_empty()));
    });
}

/// The worker's tasks are being dropped: a callback from C or a handler that caught
/// the unwind must not run Fogu code, nor catch it (FDE M3, §3.5 A.1–A.2).
pub fn discarding() -> bool {
    DISCARDING.with(|d| d.get())
}

/// Ends a worker's thread (not the process's): drops its pending tasks, which unwinds
/// their stacks and frees what they hold, instead of forgetting them as [`shutdown`]
/// does (FDE M3, `docs/architecture/fde-m3.md` §3.5 A). Meanwhile no wait suspends: it
/// fails with [`ENDED`]. Parked tasks first, then queued ones. Returns how many.
pub fn discard() -> usize {
    DISCARDING.with(|d| d.set(true));
    let mut tasks: Vec<Task> = PARKED.with(|p| p.borrow_mut().drain().map(|(_, t)| t).collect());
    tasks.extend(QUEUE.with(|q| q.borrow_mut().drain(..).map(|(t, _)| t).collect::<Vec<_>>()));
    let n = tasks.len();
    for t in tasks {
        drop(t);
    }
    // a task that ran on while unwinding (a callback's C caller) may have queued more
    let more = QUEUE.with(|q| q.borrow_mut().drain(..).map(|(t, _)| t).collect::<Vec<_>>());
    let n = n + more.len();
    drop(more);
    DISCARDING.with(|d| d.set(false));
    n
}

/// Number of tasks still queued (diagnostics/tests).
#[allow(dead_code)]
pub fn pending_tasks() -> usize {
    QUEUE.with(|q| q.borrow().len()) + PARKED.with(|p| p.borrow().len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_ids_are_never_reused() {
        // a finished task's stack goes back to the pool and the next task
        // gets it: its id must still be new (state keyed by it, such as a
        // `fogu:vm` cancellation, must not reach the next task)
        let ids = Rc::new(RefCell::new(Vec::new()));
        for _ in 0..3 {
            let ids = Rc::clone(&ids);
            spawn(Box::new(move || {
                ids.borrow_mut().push(task_id());
                Ok(())
            }))
            .unwrap();
        }
        let ids = ids.borrow();
        assert_eq!(ids.len(), 3);
        assert!(ids.iter().all(|&i| i != 0));
        assert!(ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2]);
    }

    #[test]
    fn a_parked_task_wakes_when_its_gate_opens() {
        let woke = Rc::new(Cell::new(false));
        let gate = Rc::new(RefCell::new(None::<Gate>));
        {
            let (woke, gate) = (Rc::clone(&woke), Rc::clone(&gate));
            spawn(Box::new(move || {
                let g = new_local_gate();
                *gate.borrow_mut() = Some(Gate::clone(&g));
                wait_until_on(Some(&g), || g.load(Ordering::Acquire))?;
                woke.set(true);
                Ok(())
            }))
            .unwrap();
        }
        assert!(!woke.get());
        // parked: a pass does not resume it
        run_pass();
        assert!(!woke.get());
        let g = gate.borrow_mut().take().unwrap();
        assert!(open_gate(&g));
        assert!(!open_gate(&g));
        let w = Rc::clone(&woke);
        wait_until(move || w.get()).unwrap();
        assert!(woke.get());
    }
}
