# FDE — Fogu Distributed Execution

| | |
| --- | --- |
| **Purpose** | One model for running a Fogu program on more than one thread of control: several cores, then several processes, then several machines |
| **Kind of change** | Architectural: it touches the scheduler's wake-up, the worker thread's loop and what crosses threads (`engineering-principles.md`: a design note, measurements before and after, the full suite) |
| **Status** | **Design. Nothing in this note is implemented.** What exists today is listed in §2 and is not FDE. The decisions of §9 were taken on 2026-12-10 |
| **Cycle** | 0.8.11 takes the first distance only (§4). The other two are named so that the first does not close them (§8) |

## 1. The model

FDE is not a framework beside the language. It is the language's own concurrency, further away:

| Thing | On one thread (today) | Across cores | Across processes | Across machines |
| --- | --- | --- | --- | --- |
| **Task** | `fg f()` | a task of a worker | a task of another process | a task of another host |
| **Message** | a value on a `chan` | a value **copied** to another heap | the same value, as bytes on a pipe or socket | the same bytes, on the network |
| **Error value** | `value, error(msg)` | the same, plus "the worker stopped" | plus "the process ended" | plus "unreachable", "timed out" |

Three rules follow, and every milestone is checked against them:

1. **Nothing is shared implicitly.** A value that crosses is a copy. Code may cross; state and execution
   context do not (`docs/concurrency.md`).
2. **A failure is an error value at the point that waited for the answer**, never a crash of the peer that
   asked and never silence. What is new at each distance is *which* failures exist, not how they are seen.
3. **Distance costs, and the cost is written down.** A message to another core is a copy; to another process,
   a copy and a system call; to another machine, also a network. A program chooses the distance; the runtime
   never moves work further away on its own.

What FDE is **not**: shared memory between tasks, tasks that migrate between threads, a transparent cluster,
or automatic parallelism of a loop. Several cores working is one step of FDE, not FDE.

## 2. What exists in 0.8.10

| Piece | What it does | Limit |
| --- | --- | --- |
| `fg` tasks (`runtime/sched.rs`) | cooperative tasks, one scheduler per thread | a task that computes keeps its thread (`cpu-tasks.md`) |
| `sync.Worker(program \| fn)` | an OS thread with its own interpreter, heap, scheduler, reactor, JIT | below |
| `w.call(name, ...args)` | runs a global function of the worker; the caller waits cooperatively | calls run **one at a time, in order** |
| what crosses | numbers, text, bools, nil, lists, maps, buffers, errors, tuples | encoded as **JSON text** and parsed again (buffers as base64); a struct instance, a function, a channel, a native object do not cross |
| the worker's own tasks | run while a call is in progress | **stopped between calls**: the thread blocks on the call queue (roadmap #12e) |
| channels | belong to one thread | cannot be sent to or shared with a worker (#12f) |
| a worker's failure | reported by the call that hit it (`the worker panicked`) | invisible without a call |
| `sched::wake` | wakes a scheduler when off-thread work finishes | **process-wide**: one completion wakes every sleeping worker (#12g) |
| `reusePort` | one listener per worker, the kernel spreads connections | written by hand in each program (`bench/net/tcp_workers.fg`); #12b |

Measured, and how far the measurement goes: the TCP scaling matrix of `docs/concurrency.md` (1 → 8 workers,
6.9×) is from Fogu 0.7.5 on the 16-thread reference machine. In Docker on an 8-CPU VM, 0.8.10 gave
58 387 / 116 918 / 241 082 messages per second on 1 / 2 / 4 pinned cores (`docs/analysis.md`, reduced precision).
Nothing measures the cost of a call or of a message by size, a worker's memory, or behaviour when a worker fails.

## 3. Invariants (what no milestone may change)

- `Value` stays `Rc`, not `Send`; no value is reachable from two threads. No lock is added to a value, a map
  or a channel used on one thread.
- One scheduler and one reactor per thread; a task never moves.
- **A program that starts no worker pays nothing**: every program of `bench/` on the three engines, against
  0.8.10, with an A/A control, before any milestone is accepted.
- The interpreter is the semantic reference: what crosses, and the error when something cannot, is the same
  on the three engines.
- `sync.Worker` programs written for 0.8.10 keep their meaning (§5 lists the one place where this is a decision).

## 4. First distance: several cores on one machine (0.8.11)

Four milestones, in this order. Each is usable and measurable alone; a later one is not started until the
earlier one has its acceptance tests and measurements.

### M1 — A worker is a scheduler, not a call loop (#12e, #12g)

Today the worker thread blocks in `for call in rx`. Instead it runs its scheduler; a call arrives as a wake-up
and runs as a task of the worker.

- The worker's own `fg` tasks advance between calls (a listener, a ticker, a background queue).
- **Calls still run one at a time, in order**, by default: 0.8.10 programs rely on it (a worker's globals are
  not protected against two calls interleaving at a wait). Calls that overlap are M4's subject, as an option.
- Each thread gets its own wake signal (`sched::wake_thread(id)`); the process-wide condvar stays only for
  work that does not know its thread. The guard of off-thread work (`IoGuard`) remembers the thread it was
  made on.
- `w.close()` ends the worker after the call in progress, as today; its remaining tasks are discarded, as a
  program's are when its main task ends.

Risks: the wake-up path is the hot path of every server (`sched.rs`, `reactor.rs`); a lost wake-up is a hang
that tests rarely catch. This milestone therefore carries a stress test before any other feature is built on it.

### M2 — Messages across workers (#12f)

A channel that two threads can hold, carrying copies.

- **A shared channel is visible where it is made** (decision D2, §9). `chan(n)` keeps its meaning and its
  cost on one thread, and giving one to a worker stays an error. `sync.Channel(n)` makes a channel that can be
  given to a worker (an argument of `sync.Worker` or of `w.call`); what the program does with it — send,
  receive, `close`, `for v in ch`, `select`, the buffer size — is what it does with `chan(n)`. Merging the two
  later stays possible; splitting one type later would not be.
- **What crosses** is what crosses today, defined once (`portable`): nil, bool, int, float, text, buffer,
  list, map, tuple, error. A function, a native object, a pointer of `fogu:ffi` do not: sending one is a
  programming error that names the type and stops the program, exactly as `w.call` does today (verified on
  0.8.10: `a value of type 'struct' cannot cross to another thread`) — never a printed form, never a silent
  nil. Struct instances do not cross in M2 (decision D3): the program converts one to a map explicitly; this
  is revisited with the process distance.
- **How it crosses**: not JSON text. A tree of owned, thread-safe nodes built by the sender and turned into
  values by the receiver (no formatting of numbers, no parsing, no base64 for buffers). JSON stays the
  reference the new encoding is measured against, and `w.call` moves to the same encoding only if the
  measurement says so.
- **Back-pressure**: a full shared channel parks the sending task, as a local one does. No unbounded queue.
- **The call queue of a worker gets an explicit capacity policy.** Today `w.call` puts the call on an
  unbounded queue; what keeps it small is that each calling task waits for its own call, so it grows to the
  number of tasks calling at once — with many tasks and a slow worker, without limit. M2 must not leave this
  implicit. Decided: the queue has a limit on pending calls, and while it is full the calling task parks,
  as on a full channel. Still to design: the limit itself (an option of `sync.Worker`, its default);
  closing a worker with calls pending; timeout and cancellation of a call; the ordering guarantees; and
  the measures of the queue (occupancy, time waited). Measured under load before and after.
- **Deadlocks**: a task parked on a shared channel is waiting for another thread, which the per-thread
  detector cannot judge. It is not reported as a deadlock; a deadlock between workers is not detected. This
  is a documented limit, with `timeout` as the tool — not a promise.

### M3 — Failure is a value, also when nobody is calling

- A worker that ends (its program failed, native code panicked, it was closed) is observable by its creator
  without a call: `w.done` (a channel that yields the reason once), usable in `select`. Its guarantees, each
  with a test, since supervision is built on them: the reason is delivered exactly once; a worker that ended
  *before* anyone looked at `w.done` still delivers it (the end is kept, not missed); `w.done` works in
  `select` beside local and shared channels; the reason tells a normal end, a failure and a requested close
  (`w.close()`) apart; and no end goes unreported.
- A shared channel whose every peer on the other side is gone: receive ends like a closed channel, send
  returns an error. "Gone" is defined by counting holders per thread, not by a timeout.
- A call queued for a worker that then stops gets the error; none is left waiting.
- Not in this milestone: restarting a worker (supervision). The program does it with `w.done` and a loop;
  whether the runtime should is decided after programs have used M3.
- **Supervision comes first as an experimental library on M3**, written in Fogu, once M3 is implemented
  and validated: a loop over `select` on the workers' `w.done`, with the strategies one-for-one,
  one-for-all and rest-for-one, and a limit on restarts per interval. It supervises workers, not `fg`
  tasks: restarting must discard the failed unit's state, and only a worker has state of its own (an `fg`
  task shares its thread's heap). What a restart does about external resources, half-done operations and
  side effects is defined with it. Three ideas stay apart: a *worker* is an isolated unit of execution, a
  *monitor* (`w.done`) observes its life, a *supervisor* is a recovery policy built on both.
- **How large a supervised tree can be is measured, not assumed.** A worker is an OS thread with its own
  interpreter (start about 0.4 ms, about 0.25 MB idle, measured in M1 on macOS, with 1–8 workers). One
  thread per worker suggests a structural limit, unlike processes that are not threads, but no limit is
  fixed before the results are written down: 10, 100 and 1 000
  workers — total and incremental memory, time to create and to close, the cost of watching them, and
  simultaneous restarts. What programs learn from the library decides whether the runtime offers
  supervision.
  Decided on 2026-12-12 (`fde-supervision.md` §10): not in 0.8.11; the library stays a library, and the
  runtime owes it one primitive, an interrupt of a worker in a call, designed apart.

### M4 — Several workers as one thing

- `sync.Pool(fn | program, { workers: n | "auto" })`: `pool.call(...)` goes to a free worker; results in
  completion order or in call order (`pool.map(list)`); a worker of the pool that stops is an error for the
  call it was running and the pool goes on with the others.
- Overlapping calls on one worker (`{ concurrent: n }`), for workers that mostly wait.
- Servers on every core without writing the workers (`{ workers }` on `net.tcpListen`, `http.serve`,
  `app.listen`, `websocket.listen`; roadmap #12b) is built **on** M1–M3 and is not in 0.8.11 (decision D1).
- A call to one worker still waits for the previous one by default (decision D4); overlapping is only the
  `{ concurrent: n }` option above.

### Tasks that compute

A computing task still blocks its own thread (`cpu-tasks.md`). FDE gives the program the tool that already
fits the model — send the computation to another core — and M4 makes it one line. Automatic yielding
(option 2 of that note) is a separate investigation with its own measurements; it is not required by any
milestone here and is not promised by this cycle.

## 5. Compatibility

| Change | Who could notice |
| --- | --- |
| a worker's tasks run between calls (M1) | a program that relied on them *not* running; none known, and `docs/concurrency.md` describes the pause as a limit to be removed |
| a wake-up per thread (M1) | nobody, if correct |
| `w.call` encoding (M2, only if measured faster) | a program that relied on JSON's losses (a NaN, an integer key): the rich marks of `sync.rs` exist to avoid exactly these, and `tests/spec` covers them |
| `sync.Channel(n)` accepted by workers (M2; `chan(n)` still refused) | nobody: a new constructor |

## 6. Acceptance tests

Per milestone, written before the code, on the three engines where the language is involved:

- **M1**: a worker with a ticker task counts ticks while no call is made; 10 000 calls from 8 tasks to 4
  workers all answered in order per worker; `close` during a call; a stress run of wake-ups (many workers,
  each finishing off-thread work at random moments, for minutes) with a watchdog that fails on a stall.
- **M2**: every portable type round-trips unchanged (including NaN, infinities, −0.0, an integer beyond 2^53,
  empty and nested containers, a 64 MB buffer, text with NUL); a non-portable value is refused at the send, by name;
  ordering per sender; `select` over a local and a shared channel; a slow receiver keeps the sender's memory flat;
  close seen by every receiver.
- **M3**: each way a worker can end, observed by `w.done`, by a pending call, by a pending receive and a
  pending send; no thread left running after the program ends (counted).
- **M4**: `pool.map` equals the sequential result; a pool survives a worker's panic.
- Throughout: the spec suite unchanged, `tests/stress`, and `ThreadSanitizer` on the runtime's own shared
  state where the toolchain allows it (the wake signal, the shared channel).

## 7. Measurements and maturity

Measured before M1 (the baseline) and after each milestone, on x86-64 Linux and on a real ARM64 Linux machine,
with the protocol of `bench/compare.fg` (interleaved, load recorded, rejected runs reported):

| Quantity | Why |
| --- | --- |
| every program of `bench/`, three engines, against 0.8.10 | the invariant: no cost without workers |
| a call's round trip, and a message's, by payload (8 B, 1 KB, 64 KB, 1 MB; flat and nested) | the cost of the distance, JSON against the tree |
| throughput and p50 / p95 / p99 of `tcp_workers` and of an HTTP server on 1, 2, 4, … cores, pinned, generator on other cores | scaling; the wake-up change (#12g) |
| memory of a process with 1, 2, 4, 8 idle workers; start time of a worker | what a core costs |
| a CPU kernel (`mandel`, `fib`) split over n workers, against n | speed-up of plain computation, and where it stops |
| idle CPU of a process with 8 sleeping workers | spurious wake-ups |

A milestone is recorded in `docs/analysis.md` with the four states kept apart: **implemented** (the code is
there), **tested** (its acceptance tests pass on the three engines, macOS and Linux), **measured** (the table
above, with the conditions), **validated** (a real program used it: the server of `../server` on several cores,
or one of the `bench/net` servers under a long load). Scaling numbers are stated for the machine they were
taken on. FDE is not called implemented when M1–M4 are: only its first distance is.

## 8. The next distances (not designed here)

Named only to keep the first distance from closing them:

- **Processes.** The message tree of M2 must have a byte form (it is a tree of plain data: this is a
  serializer, not a redesign). A worker's identity must not be a thread handle in the program's hands
  (`w` is an object; what is behind it can change). New failures: the process is killed, the pipe is full.
- **Machines.** New failures: unreachable, slow, answered twice, partitions; and a question FDE has not
  asked yet — who is allowed to send code or messages to whom. Brokers (`fogu:nats`, `fogumq`) already carry
  messages between hosts; whether FDE uses them or a transport of its own is open.
- For both: code crosses as source today (`sync.Worker(fn)`); a remote peer of another version of Fogu, or of
  another architecture, makes "the same program" a question of its own.

## 9. Decisions

Taken on 2026-12-10, as recommended when this note was written. Changing one is a change to this note first.

| | Question | Decision |
| --- | --- | --- |
| D1 | Scope of 0.8.11 for FDE | M1, M2, M3 complete (implemented, tested, measured); M4's pool if they are; servers `{ workers }` in the following version |
| D2 | Shared channel: `chan(n)` that becomes shared when given to a worker, or a visible `sync.Channel(n)`? | A visible constructor first: the cost is where the program can see it, and the local `chan` cannot regress. Merging later is compatible; splitting later is not |
| D3 | Do struct instances cross? | Not in M2: the worker would need the same type, and "the same" needs a definition (name? layout? source?). They cross as maps by an explicit conversion; revisit with the process distance |
| D4 | Calls to one worker: keep "one at a time" as the default? | Yes (compatibility); overlapping is an option in M4 |
| D5 | Hardware for the scaling measurements | x86-64 Linux natively (not Docker on macOS) and an ARM64 Linux machine with at least 4 cores; what each must prove is the table of §7 |
