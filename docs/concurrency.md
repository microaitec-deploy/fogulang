# Concurrency in Fogu: `fg` tasks and workers

Fogu has two levels of concurrency, and they are meant to be used together:

> **Threads for parallelism across cores, light tasks for concurrency at scale.**

- An **`fg` task** is a light task of the runtime: cheap to start (about 9 KB),
  scheduled cooperatively by the thread it was started on. Thousands of them
  wait on sockets, channels and timers at the same time.
- A **`sync.Worker`** is a real OS thread of the same process, running a Fogu
  program with its own interpreter. Workers run in parallel, one per core.

Each worker runs its own `fg` tasks. A server on every core is therefore a few
workers, each with many tasks:

```
process
├── main thread ── interpreter · scheduler · reactor ── fg tasks …
├── worker 1 ───── interpreter · scheduler · reactor ── fg tasks …
├── worker 2 ───── interpreter · scheduler · reactor ── fg tasks …
└── …
```

| | `fg` task | `sync.Worker` |
|---|---|---|
| What it is | a task of the runtime, on its own small stack | an OS thread with its own interpreter |
| Runs in parallel with | nothing on its thread; with the tasks of other workers | the main thread and the other workers |
| Scheduled by | the Fogu scheduler of its thread (cooperative) | the operating system (preemptive) |
| Cost to start | ~9 KB and a few µs | a thread, an interpreter and the program's top level |
| Shares Fogu values with | every task of its thread (same heap) | nothing — values cross as copies |
| Use it for | many concurrent waits: connections, requests, timers | CPU work on several cores; a server per core |

The design rule: **code may cross workers; state and execution context do not
cross implicitly.** A worker receives a program (or a function's source) and builds its own values from it; what workers exchange goes through
explicit interfaces.

## `fg` tasks

```fogu
const results = chan(3)
fg fn() {
    for i in 0..3 { results <- i * 10 }
    close(results)
}()
for v in results { print(v) }
```

- **Cooperative.** A task runs until it waits: a network or file operation,
  a channel send or receive, `select`, `time.delay`, `sync.Mutex.lock`,
  `w.call`. Then the scheduler resumes another task that is ready. A loop that
  never waits keeps the others of its thread from running — split long CPU
  work into a worker, or wait now and then.
- **Affinity.** A task stays on the thread that started it, for its whole life;
  it never moves to another core (its values are reference-counted, not
  thread-safe). Tasks started inside a worker run in that worker.
- **No data races in Fogu code.** Only one task of a thread runs at a time, so
  a variable shared by tasks changes only at waiting points. Code that reads,
  waits and then writes must still expect other tasks to run in between
  (`sync.Mutex` for that).
- **Waiting is cheap.** On Linux the scheduler waits on its sockets itself
  (an `epoll` reactor per thread): a task whose socket is not ready costs
  nothing until it is, and when no task can run the thread sleeps in the
  kernel. Elsewhere the I/O threads of the runtime wait for it.
- **Deadlocks are reported.** When every task waits on channels and nothing
  can wake them (no I/O in flight, no timer), the program stops with
  `deadlock: all tasks are blocked waiting on channels`.
- **The program ends with the main task**, as in Go: tasks still waiting are
  discarded. Wait for them with a channel or `sync.WaitGroup`.

## Workers

```fogu
import sync from "fogu:sync"

const w = sync.Worker(`
fn primes(limit) {
    let n = 0
    for i in 2..limit {
        let p = true
        for d in 2..i {
            if d * d > i { break }
            if i % d == 0 {
                p = false
                break
            }
        }
        if p { n = n + 1 }
    }
    return n
}
`, { core: 2 })?
print(w.call("primes", 100000)?)
w.close()
```

- **A thread, not a process.** Same process, same memory space, same open
  file limit — but a separate interpreter: its own heap of Fogu values, its
  own scheduler and reactor, its own JIT. Workers do not lock each other.
- **Created with a program** (a file or code). Its top level runs once, when
  the worker is created; errors there are the error of `sync.Worker(...)`.
- **`w.call(name, ...args)`** runs a global function of the worker and waits
  for the result *cooperatively*: the caller's other tasks keep running.
  Arguments and results are copied, exactly (0.8.11, FDE M2): nil, bools,
  numbers (NaN, the infinities and `-0.0` too), text, buffers, durations,
  ranges, lists, sized lists of their kind, maps, tuples, errors with their
  cause, and `sync.Channel`s. A function, a struct instance, a `chan` or a
  native object is refused, naming its type. A failure comes back as an error
  value. Calls to one worker run one at a time, in order; at most `queue`
  wait (`{ queue: n }`, 1024 by default), and a call beyond that waits for room
  in the order the callers came (`w.queued` is how many wait now).
- **`{ core: n }`** pins the worker's thread to CPU `n`.
- **Sharing.** Nothing of the Fogu heap is shared. To share state, pass it in
  calls, or keep it outside: a database or `fogu:kv` file, Redis, NATS, a
  socket. A `chan(n)` belongs to one thread and cannot be sent to a worker.
- **`sync.Channel(n)`** (0.8.11, FDE M2, `docs/architecture/fde-m2.md`) is a
  channel that can: give it to a worker in a call (or inside a list, a map, its
  result, another `sync.Channel`) and both threads use it as a `chan(n)` —
  send, receive, `for v in ch`, `select`, `close`, `len`. What is sent is
  copied as for `w.call`. A full channel makes the sender wait, so a slow
  receiver keeps memory flat (1 000 values of 1 MB through a `sync.Channel(4)`:
  15 MB). A task waiting on one is never reported as a deadlock, since another
  thread may still send: use `timeout` if a wait must end. When every other
  thread that held the channel has ended, it is closed: the values already sent
  are received, then `for v in ch` ends.
  ```fogu
  const results = sync.Channel(16)
  const w = sync.Worker("fn run(out) {\n fg fn() { for i in 0..3 { out <- i * i }\n close(out) }()\n return 1 }")?
  w.call("run", results)?
  for v in results { print(v) }   // 0 1 4
  ```
- **The worker's own tasks keep running between calls** (0.8.11, FDE M1 — in
  validation: its tests pass on macOS and Linux, 300-second stress runs and
  ThreadSanitizer included; the measurements of `docs/architecture/fde.md` §7
  are provisional, macOS and a Linux VM, until they are taken on Linux hardware;
  see `docs/analysis.md`): the worker's thread runs its
  scheduler, and a call arrives as a wake-up. A ticker, a
  listener or a queue started by the worker's top level (or by a call) goes on
  while nobody calls it. Calls still run one at a time, in order: a call starts
  after the previous one has returned, and while one waits the worker's other
  tasks run. `w.close()` (or dropping the last reference to the worker) ends
  the worker after the call in progress; its remaining tasks are discarded, as
  a program's are when its main task ends. A worker with nothing to do sleeps.
  (Before 0.8.11 the tasks paused between calls, and a worker that served did
  it inside one long call, as `bench/net/tcp_workers.fg` still does.)
- **How a worker ended is a value** (0.8.11, FDE M3, `docs/architecture/fde-m3.md`):
  `w.done` is a channel that yields `{ reason, message, code }` once, then reads
  as closed — in `select` too, and kept if the worker ended before anyone
  looked. `reason` is `"closed"` (`w.close()` or the worker dropped: the calls
  already queued run first), `"failed"` (native code panicked, in a call or in a
  task, or a task failed under `--strict`) or `"exited"` (its program called
  `process.exit(code)`, which ends the worker, not the process). A worker that
  failed or exited runs no more calls: every call queued or made after it gets an
  error saying why, so no caller is left waiting. Reading `w.done` while the worker
  lives keeps the creator from reporting a deadlock: the worker may still end.
  ```fogu
  const w = sync.Worker("./job.fg")?
  select {
      case end = <-w.done: print("worker ended:", end.reason, end.message)
      case v = <-timeout(10s): w.close()
  }
  ```
- **An ended worker gives its memory back**, the tasks it still had included
  (0.8.11): they are discarded by unwinding their stacks, so what they held is
  freed — no Fogu code of theirs runs again. Known limits (`docs/analysis.md`):
  about 5 KB of machine code per worker that compiled something stays mapped; a
  task waiting inside a `fogu:ffi` callback lets the C code that called it finish
  (the callback returns 0) before it is dropped. A socket a discarded task was
  waiting on (`accept`, a read) is closed.
- **From a function** (0.8.0): `sync.Worker(fn)` sends the function's
  *source* — a function value lives in its thread's heap with the environment
  it captured and cannot cross. `w.call(...args)` runs it with every
  argument. What the function uses besides its parameters and the builtins
  must be reproducible in the worker, and is added to the worker's program:
  `fogu:` modules (imported again), top-level functions of a file (their
  source, with what they use) and constants (written as literals). A captured
  local variable, a mutable global or any other value of this thread is an
  error that names it — checked before any thread starts. Only functions
  defined in a file qualify (code given to `-e` or `fogu:vm` has no file to
  take the source from).

  ```fogu
  import sync from "fogu:sync"
  import math from "fogu:math"

  fn work(n) {
      let total = 0
      for i in 0..n {
          total = total + math.sqrt(i)
      }
      return total
  }
  const w = sync.Worker(work)?
  print(w.call(1000000)?)
  ```

## A server on every core

`net.tcpListen(addr, { reusePort: true })` lets several listeners share a port;
the kernel spreads new connections over them. One listener per worker gives a
server on every core, each worker serving its connections with `fg` tasks —
`bench/net/tcp_workers.fg`:

| workers | messages (3 s, 256 connections) | p50 ms | p99 ms |
|---:|---:|---:|---:|
| 1 | 204 964 | 3.43 | 65.58 |
| 2 | 352 555 | 2.00 | 7.20 |
| 4 | 711 116 | 0.95 | 3.29 |
| 8 | 1 412 363 | 0.31 | 4.80 |

6.9× from 1 to 8 workers (86% of linear). The kernel does not spread
connections exactly evenly: run the example with a duration
(`fogu tcp_workers.fg PORT 8 10`) to see how many each worker accepted. On the
measuring machine (8 cores, 16 threads) the load generator ran on the same
cores; `bench/run_net.fg scaling` pins the server and the generator to
separate CPUs and measures Go on the same matrix.

### Verified: one scheduler per worker, tasks confined to their thread

In the code:

- All the scheduler's state is per thread (`thread_local!` in
  `runtime/sched.rs`: the run queue, the parked tasks, the timers, the task
  stacks, the current task) and so is the socket reactor (`runtime/reactor.rs`).
  Each worker thread therefore has its own scheduler and its own `epoll`.
- A task cannot move: a task is a `corosensei` coroutine, which is not `Send`
  (it holds a `PhantomData<*mut ()>`), and Fogu values are `Rc` — the Rust
  compiler refuses any code that would hand either to another thread.

In a run (`strace -f`, `tcp_workers.fg` with 4 workers, 64 connections):

| thread | `epoll_create1` | `recvfrom` | `sendto` | `epoll_wait` | `accept4` |
|---|---:|---:|---:|---:|---:|
| worker A | 1 (+1 tokio's) | 2 564 | 2 545 | 154 | 0 |
| worker B | 1 | 2 667 | 2 654 | 213 | 0 |
| worker C | 1 | 3 958 | 3 937 | 216 | 0 |
| worker D | 1 | 4 660 | 4 648 | 395 | 0 |
| 5 I/O threads | 0 | 0 | 0 | 77 | 68 |

Connections accepted per worker: 12, 13, 19, 20 — the kernel spreads them, not
evenly, and each worker's share of the traffic follows its share of the
connections. All the reads and writes of a connection happen on one worker
thread; the runtime's I/O threads only accept new connections (that goes
through tokio, and is rare). The main thread does no socket work.

Wake-ups (0.8.11, FDE M1 — in validation, as above): each interpreter thread
has its own wake signal (`sched::Signal`). Work a thread starts off-thread (`sched::IoGuard`: a file
read on the I/O pool, a request on the shared runtime, a call to a worker)
counts as in flight for that thread alone, and its end wakes that thread alone.
What does not know which thread waits for it (`sched::wake`: a server's
accept loop, some clients' reader threads) still wakes every sleeping thread.
Before 0.8.11 every completion did, and an operation in flight on one thread
could hide a deadlock on another. Whether this moves the p99 rise from 4 to 8
workers above is not measured yet (Linux, roadmap #12g).

Next, the servers of the standard library (`http.serve`, `web`, `websocket`,
`net`) take `{ workers }` and do this themselves (`docs/roadmap.md`, #12b).

## Choosing

- Many things waiting (connections, requests, timers, subprocesses): `fg`.
- CPU-heavy work, or a server that must use more than one core: workers,
  each with `fg` tasks inside.
- Code that must be stopped after a time: `fogu:vm` with `{ timeout }` (it
  stops compiled code too), in a task or a worker.
