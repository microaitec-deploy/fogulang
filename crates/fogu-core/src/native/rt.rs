//! Shared machinery for native I/O: one tokio runtime for every async
//! client/server, and a pool of reusable threads for blocking work.
//!
//! Fogu code itself stays on the interpreter thread (`Value` is not `Send`);
//! what runs here is plain Rust work. While it runs, the calling `fg` task
//! waits cooperatively ([`offload`], [`block_on`]) and the other tasks keep
//! going; completion wakes the scheduler ([`sched::IoGuard`]) instead of it
//! polling.
//!
//! With no other task to run, [`offload`] and [`block_on`] just do the work
//! inline: a program without `fg` pays nothing.

use std::collections::VecDeque;
use std::future::Future;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use crate::runtime::sched::{self, IoGuard};

/// The shared multi-threaded tokio runtime (`sql`, `scylla`, `bullmq`,
/// the `http`/`web` server, …).
// ---------------------------------------------------------------------
// cores (Fogu.cores, --cores, FOGU_CORES)
// ---------------------------------------------------------------------

/// Threads the runtime may use (0: decided from the machine).
static CORES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Logical CPUs of the machine (or of the affinity mask the process has).
pub fn machine_cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// The cores the runtime uses: the configured number, else the machine's.
pub fn cores() -> usize {
    match CORES.load(std::sync::atomic::Ordering::SeqCst) {
        0 => machine_cores(),
        n => n,
    }
}

/// Sets how many threads the I/O runtime and the worker pool use. It must
/// happen before they start (the first network call, timer or blocking job).
pub fn set_cores(n: usize) -> Result<(), String> {
    if n == 0 {
        return Err("Fogu.cores: the number of cores must be at least 1".into());
    }
    if STARTED.load(std::sync::atomic::Ordering::SeqCst) {
        return Err("Fogu.cores: the runtime has already started; set it at the top of the program, with --cores or FOGU_CORES".into());
    }
    CORES.store(n, std::sync::atomic::Ordering::SeqCst);
    Ok(())
}

/// Pins the whole process to the given CPUs (0-based). Threads started later
/// inherit it.
pub fn pin_cores(cpus: &[usize]) -> Result<(), String> {
    if cpus.is_empty() {
        return Err("Fogu.cores: give at least one CPU".into());
    }
    let max = cpus.iter().max().copied().unwrap_or(0);
    #[cfg(target_os = "linux")]
    {
        if max >= libc::CPU_SETSIZE as usize {
            return Err(format!("Fogu.cores: CPU {} is out of range", max));
        }
        let mut set: libc::cpu_set_t = unsafe { std::mem::zeroed() };
        for &c in cpus {
            unsafe { libc::CPU_SET(c, &mut set) };
        }
        // every thread of the process (the main one, the runtime's), then new ones inherit it
        let tids: Vec<libc::pid_t> = std::fs::read_dir("/proc/self/task")
            .map(|d| d.filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok()).collect())
            .unwrap_or_default();
        for tid in if tids.is_empty() { vec![0] } else { tids } {
            let r = unsafe { libc::sched_setaffinity(tid, std::mem::size_of::<libc::cpu_set_t>(), &set) };
            if r != 0 {
                return Err(format!("Fogu.cores: cannot use CPUs {:?}: {}", cpus, std::io::Error::last_os_error()));
            }
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> isize;
            fn SetProcessAffinityMask(process: isize, mask: usize) -> i32;
        }
        if max >= usize::BITS as usize {
            return Err(format!("Fogu.cores: CPU {} is out of range", max));
        }
        let mask = cpus.iter().fold(0usize, |m, &c| m | (1usize << c));
        if unsafe { SetProcessAffinityMask(GetCurrentProcess(), mask) } == 0 {
            return Err(format!("Fogu.cores: cannot use CPUs {:?}: {}", cpus, std::io::Error::last_os_error()));
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = max;
        Err("Fogu.cores: choosing CPUs is not supported on this system (a number of cores is)".into())
    }
}

/// Pins the calling thread to one CPU (a `sync.Worker` with a `core`).
pub fn pin_current_thread(cpu: usize) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        if cpu >= libc::CPU_SETSIZE as usize {
            return Err(format!("CPU {} is out of range", cpu));
        }
        // SAFETY: a zeroed set with one CPU, applied to this thread (0).
        let r = unsafe {
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            libc::CPU_SET(cpu, &mut set);
            libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set)
        };
        if r != 0 {
            return Err(format!("cannot use CPU {}: {}", cpu, std::io::Error::last_os_error()));
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentThread() -> isize;
            fn SetThreadAffinityMask(thread: isize, mask: usize) -> usize;
        }
        if cpu >= usize::BITS as usize {
            return Err(format!("CPU {} is out of range", cpu));
        }
        // SAFETY: the pseudo-handle of this thread and a one-bit mask.
        if unsafe { SetThreadAffinityMask(GetCurrentThread(), 1usize << cpu) } == 0 {
            return Err(format!("cannot use CPU {}: {}", cpu, std::io::Error::last_os_error()));
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = cpu;
        Err("choosing a CPU is not supported on this system".into())
    }
}

/// `--cores` / FOGU_CORES: "4" (a number) or "0,2,3" (CPUs to use).
pub fn configure_cores(spec: &str) -> Result<(), String> {
    let spec = spec.trim();
    if spec.contains(',') || spec.contains('-') {
        let mut cpus = Vec::new();
        for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            match part.split_once('-') {
                Some((a, b)) => {
                    let (a, b): (usize, usize) = (a.trim().parse().map_err(|_| bad(spec))?, b.trim().parse().map_err(|_| bad(spec))?);
                    cpus.extend(a..=b);
                }
                None => cpus.push(part.parse().map_err(|_| bad(spec))?),
            }
        }
        pin_cores(&cpus)?;
        return set_cores(cpus.len());
    }
    set_cores(spec.parse().map_err(|_| bad(spec))?)
}

fn bad(spec: &str) -> String {
    format!("cores: expected a number or a list of CPUs like 0,2-3, got '{}'", spec)
}

pub fn tokio() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        STARTED.store(true, std::sync::atomic::Ordering::SeqCst);
        let workers = match CORES.load(std::sync::atomic::Ordering::SeqCst) {
            0 => machine_cores().clamp(2, 8),
            n => n,
        };
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(workers)
            .thread_name("fogu-io")
            .enable_all()
            .build()
            .expect("cannot start the I/O runtime")
    })
}

// ---------------------------------------------------------------------
// Blocking pool
// ---------------------------------------------------------------------

type Job = Box<dyn FnOnce() + Send>;

/// Threads outside tokio (the work may block, or `block_on` a runtime).
/// Grows on demand up to `MAX_THREADS`; idle threads exit after a while.
struct Pool {
    queue: Mutex<(VecDeque<Job>, usize /* idle */, usize /* threads */)>,
    cv: Condvar,
}

const MAX_THREADS: usize = 64;
const IDLE_EXIT: Duration = Duration::from_secs(30);

fn pool() -> &'static Arc<Pool> {
    static POOL: OnceLock<Arc<Pool>> = OnceLock::new();
    POOL.get_or_init(|| Arc::new(Pool { queue: Mutex::new((VecDeque::new(), 0, 0)), cv: Condvar::new() }))
}

fn pool_spawn(job: Job) {
    let p = pool();
    let mut q = p.queue.lock().unwrap_or_else(|e| e.into_inner());
    q.0.push_back(job);
    // an idle thread per queued job: one of them takes this one. (Counting
    // only "is anyone idle" would let two jobs queued back to back share the
    // one idle thread: the second would wait for the first to finish, which a
    // blocking job may never do.)
    if q.1 >= q.0.len() {
        p.cv.notify_one();
        return;
    }
    p.cv.notify_one();
    // with Fogu.cores set: at most 4 blocking threads per core
    let max = match CORES.load(std::sync::atomic::Ordering::SeqCst) {
        0 => MAX_THREADS,
        n => (n * 4).clamp(2, MAX_THREADS),
    };
    STARTED.store(true, std::sync::atomic::Ordering::SeqCst);
    if q.2 >= max {
        return; // a busy thread takes it when done
    }
    q.2 += 1;
    drop(q);
    let p = Arc::clone(p);
    let spawned = std::thread::Builder::new().name("fogu-blocking".into()).spawn(move || worker(&p));
    if spawned.is_err() {
        let p = pool();
        let mut q = p.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.2 -= 1;
        // no thread: run what is queued right here
        let jobs: Vec<Job> = q.0.drain(..).collect();
        drop(q);
        jobs.into_iter().for_each(|j| j());
    }
}

fn worker(p: &Pool) {
    let mut q = p.queue.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some(job) = q.0.pop_front() {
            drop(q);
            // a job that panics must not take the thread (and its place in the
            // pool's count) with it; its `Pending` reports the lost result
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            q = p.queue.lock().unwrap_or_else(|e| e.into_inner());
            continue;
        }
        q.1 += 1;
        let (g, t) = p.cv.wait_timeout(q, IDLE_EXIT).unwrap_or_else(|e| e.into_inner());
        q = g;
        q.1 -= 1;
        if t.timed_out() && q.0.is_empty() {
            q.2 -= 1;
            return;
        }
    }
}

// ---------------------------------------------------------------------
// Pending results
// ---------------------------------------------------------------------

/// The result of work running elsewhere; taken once it is ready.
pub struct Pending<T> {
    slot: Arc<Mutex<Option<T>>>,
    /// Set when the work ended, with or without a result.
    done: sched::Gate,
}

/// Sets the gate of a [`Pending`] when the work ends — also when it panics
/// or is dropped before finishing, so nothing waits for it forever.
struct Finished(sched::Gate);

impl Drop for Finished {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Release);
    }
}

impl<T> Pending<T> {
    pub fn try_take(&self) -> Option<T> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    /// What is set when the work ends (see [`sched::Gate`]).
    pub fn gate(&self) -> sched::Gate {
        sched::Gate::clone(&self.done)
    }

    /// Did the work end without leaving a result (it panicked, or its task
    /// was dropped)? Nothing will ever arrive then.
    pub fn abandoned(&self) -> bool {
        Arc::strong_count(&self.slot) == 1 && self.slot.lock().unwrap_or_else(|e| e.into_inner()).is_none()
    }
}

/// Runs blocking `work` on the pool.
pub fn spawn_blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Pending<T> {
    let slot = Arc::new(Mutex::new(None));
    let out = Arc::clone(&slot);
    let done = sched::Gate::default();
    let guard = IoGuard::new();
    // declared after the guard: set before the guard wakes the scheduler
    let finished = Finished(sched::Gate::clone(&done));
    pool_spawn(Box::new(move || {
        let r = work();
        *out.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
        drop(finished);
        drop(guard); // wakes the scheduler, after the result is in place
    }));
    Pending { slot, done }
}

/// Runs `fut` on the shared runtime.
pub fn spawn<F>(fut: F) -> Pending<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    let slot = Arc::new(Mutex::new(None));
    let out = Arc::clone(&slot);
    let done = sched::Gate::default();
    let guard = IoGuard::new();
    let finished = Finished(sched::Gate::clone(&done));
    tokio().spawn(async move {
        let r = fut.await;
        *out.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
        drop(finished);
        drop(guard);
    });
    Pending { slot, done }
}

/// Stops the work of [`spawn_cancellable`] when dropped, unless it was [`disarm`](Cancel::disarm)ed.
pub struct Cancel(Option<tokio::task::AbortHandle>);

impl Cancel {
    /// The work's result was taken: nothing to stop.
    pub fn disarm(&mut self) {
        self.0 = None;
    }
}

impl Drop for Cancel {
    fn drop(&mut self) {
        if let Some(h) = self.0.take() {
            h.abort();
        }
    }
}

/// [`spawn`], for work whose result nobody wants once its waiter is gone (an `accept`,
/// a read): dropping the [`Cancel`] stops it, and with it what it holds — a socket kept
/// open by an `accept` that would never end otherwise (a task dropped when its worker
/// ended, FDE M3, `docs/architecture/fde-m3.md` §3.5 A.7). Its gate is set then too.
pub fn spawn_cancellable<F>(fut: F) -> (Pending<F::Output>, Cancel)
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    let slot = Arc::new(Mutex::new(None));
    let out = Arc::clone(&slot);
    let done = sched::Gate::default();
    let guard = IoGuard::new();
    let finished = Finished(sched::Gate::clone(&done));
    let task = tokio().spawn(async move {
        // moved in whole: an abort drops them, which sets the gate and lets the thread go
        let (finished, guard) = (finished, guard);
        let r = fut.await;
        *out.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
        drop(finished);
        drop(guard);
    });
    (Pending { slot, done }, Cancel(Some(task.abort_handle())))
}

/// Is there another task that could run while this one waits?
pub fn concurrent() -> bool {
    sched::in_task() || sched::pending_tasks() > 0
}

/// Waits cooperatively for `p`.
pub fn wait<T>(p: Pending<T>) -> Result<T, String> {
    let mut out = None;
    let mut lost = false;
    let gate = p.gate();
    sched::wait_until_on(Some(&gate), || {
        if out.is_none() {
            out = p.try_take();
            // checked after the take: the producer fills the slot before it lets go of it
            lost = out.is_none() && p.abandoned();
        }
        out.is_some() || lost
    })?;
    out.ok_or_else(|| "background work stopped without a result (it panicked)".to_string())
}

/// Runs blocking `work` (a network call, a child process…) without stopping
/// the other `fg` tasks. Inline when there are none.
pub fn offload<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    if !concurrent() {
        return Ok(work());
    }
    wait(spawn_blocking(work))
}

/// Runs `fut` on the shared runtime without stopping the other `fg` tasks.
/// With none, it simply blocks on it.
pub fn block_on<F>(fut: F) -> Result<F::Output, String>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    if !concurrent() {
        return Ok(tokio().block_on(fut));
    }
    wait(spawn(fut))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_and_runtime() {
        let ps: Vec<_> = (0..20).map(|i| spawn_blocking(move || i * 2)).collect();
        let mut sum = 0;
        for p in ps {
            loop {
                if let Some(v) = p.try_take() {
                    sum += v;
                    break;
                }
                std::thread::yield_now();
            }
        }
        assert_eq!(sum, (0..20).map(|i| i * 2).sum::<i32>());
        assert_eq!(block_on(async { 41 + 1 }).unwrap(), 42);
        assert_eq!(offload(|| "inline").unwrap(), "inline");
    }
}
