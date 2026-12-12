# FDE M3 — The end of a worker

| | |
| --- | --- |
| **Purpose** | Design of FDE's milestone M3 (`fde.md` §4: "failure is a value, also when nobody is calling"), and of the end of a worker it rests on: what ends a worker, how its creator learns it, what happens to calls still waiting and to the tasks the worker still had |
| **Kind of change** | Architectural: the worker's thread loop, the end of a thread's scheduler, a channel fed from another thread (`engineering-principles.md`: this note, acceptance tests written first, measurements before and after, the full suite) |
| **Status** | **Implemented on 2026-12-11** (§10), except §3.7, which waits for M2 (Q6). The decisions of §8 were taken on 2026-12-11. A prototype of §3.5 A was measured first (§9) |
| **Builds on** | M1 (a worker runs its scheduler; its tasks live between calls), `fde.md` §3 (invariants) |

## 1. Scope

In: the ways a worker ends (§3.1); `w.done` (§3.2); calls that were waiting when it ended (§3.3); what a
failure inside the worker does to it (§3.4); freeing the tasks a worker still has when it ends (§3.5), the
known gap of `docs/analysis.md` that M1 made common; the worker's thread after the end (§3.6).

Out: restarting a worker (the supervision library, after M3); a shared channel whose peers are gone — the
second bullet of M3 in `fde.md` — needs M2's `sync.Channel`, which does not exist yet (§3.7, decision Q6).

## 2. What happens today (0.8.11 with M1)

From `crates/fogu-std/src/native/base/sync.rs` and `crates/fogu-core/src/runtime/sched.rs`; the rows marked
*run* were reproduced on macOS with the current build, the others are read from the code.

| What happens | What the creator sees | The worker afterwards |
| --- | --- | --- |
| `w.close()`, or the `Worker` value dropped | nothing (`w.closed` is true after `close`) | runs the calls already queued, then ends; its remaining tasks are forgotten (`sched::shutdown`, `std::mem::forget`): their stacks and everything they hold stay, the program's globals included — about 65 KB per worker in `tests/stress/worker_lifecycle.fg` |
| its top level fails | `sync.Worker(...)` returns the error | never started |
| a called function returns an error or raises one | that call's error | goes on (correct: a call's error is not the worker's) |
| native code panics during a call | that call: "the worker panicked" | **goes on**, with whatever state the panic left half-changed |
| one of its `fg` tasks fails between calls (*run*) | nothing: the error goes to stderr, from the worker's thread | goes on |
| the same under `--strict` (*run*) | the **whole process** ends (exit 1) | — |
| it calls `process.exit(n)` (*run*) | the **whole process** ends with `n` | — |
| native code panics in one of its tasks, between calls | nothing | the panic leaves the scheduler (corosensei passes a coroutine's panic to its resumer) and ends the thread; the calls queued are dropped unanswered, so a caller waiting for one is never answered — it waits, or the deadlock check reports it if nothing else can wake its thread. Read from the code, not reproduced |
| the program's main task ends | — | the thread is detached (its handle is dropped at creation); the process exit ends it wherever it is |

Two things in this table go against `fde.md` §1 rule 2, the reason M3 exists. A failure the creator was not
calling for cannot be seen. Two failures inside a worker end the peer that asked, the whole process.

## 3. Design

### 3.1 How a worker ends

A worker ends in exactly one of three ways, and the way is its **reason**:

| Reason | When |
| --- | --- |
| `closed` | `w.close()`, or the last `Worker` value dropped: the calls already queued run, then it ends (as today) |
| `failed` | native code panicked (in a call or in a task); an `fg` task of the worker failed under `--strict` (Q3); its scheduler could not go on |
| `exited` | the worker's program asked to end: `process.exit(n)` inside a worker ends that worker, with `n`, not the process (Q2) |

A failure ends the worker. Today a panic in a call answers that call and the worker goes on (§2), but the
state the panic interrupted — a global half-updated, a `RefCell` left borrowed — cannot be trusted. Ending
is the only answer that does not guess (Q1). An ordinary error in a call, or a task's error without
`--strict`, is not a failure of the worker: the first goes to its caller, the second to stderr, as today.

The reason is kept in a slot both threads see (`Arc`), written once by the worker's thread as its last act,
after the steps of §3.5 and before the thread ends.

### 3.2 `w.done`

`w.done` is a channel of the creator's thread, the same `Value::Chan` that `select` and `for v in ch`
already take. It yields the reason once, then reads as closed. The guarantees are the ones `fde.md` lists,
each with a test (§5):

- **Exactly once.** One value, then closed: a second receive returns what a closed channel returns.
- **Kept, not missed.** A worker that ended before anyone looked still delivers: the reason waits in the
  slot until the channel is read.
- **In `select`** beside local channels (and, with M2, shared ones), and with `timeout(d)`.
- **The reason tells `closed`, `failed` and `exited` apart** (its form: Q4).
- **No end goes unreported.** Every path that ends the thread writes the slot, a panic that escapes the
  scheduler included (the thread's body runs inside one `catch_unwind`, whose handler writes `failed`).

Delivery works like `timeout(d)`, whose value is delivered when the channel is looked at
(`ChanValue::poll_timer`). The channel holds the slot; a receive, or a `select`, looks at it first. The
worker's thread, after writing the slot, wakes the creator's thread through that thread's `Signal`, so a task
parked on `w.done` is woken by its gate.

`w.done` is made the first time it is read: a worker nobody watches pays for one `Arc` slot, nothing else.

Waiting on `w.done` is waiting for another thread, so it is not a deadlock while the worker lives. While a
`w.done` is being waited on, it counts as work in flight, as an `IoGuard` does, and the creator's deadlock
check sleeps instead of reporting.

### 3.3 Calls that were waiting

- A call queued before `close` still runs (compatibility with M1).
- A call queued when the worker **fails or exits** is not run. Its caller gets
  `Worker.call <name>: the worker stopped (<reason>)`.
- A call made after the end gets the same error at once: the queue's receiver is gone.
- No caller is left waiting: `Call` gets a `Drop` that answers its slot with that error if nothing answered
  it, so a call dropped on any path (the thread unwinding, the queue dropped) is still answered.

### 3.4 Failures inside the worker

- A panic of native code in a call ends the worker as `failed` (Q1). The call that hit it gets "the worker
  panicked", as today; the calls behind it get §3.3's error.
- A panic of native code in a task: the same, through the `catch_unwind` of §3.2.
- `--strict` in a worker ends the worker (`failed`), not the process (Q3). In the main program it still
  ends the process.
- `process.exit(n)` in a worker ends the worker (`exited`, `n`), not the process (Q2). `process.exit` in the
  main program is unchanged.

### 3.5 Freeing the tasks a worker still has

`sched::shutdown` forgets each suspended task because dropping one means unwinding its stack, and for the main
program the process is about to exit anyway. A worker's thread is not about to exit the process: what the
task holds stays forever. Three ways out:

**A. Unwind them (recommended; the prototype of §9 supports it, with A.5 and A.6 added).** Dropping a corosensei `Coroutine` unwinds its
stack (the `unwind` feature, on by default in 0.3.4; Fogu builds with `panic = unwind`). The coroutine is
resumed with a forced-unwind panic, every frame's `Drop` runs, and no Fogu code runs: the tasks are
*discarded*, as M1 says and as a program's tasks are at its end. What must hold, each checked by the
prototype and by a test:

1. **Every kind of frame a suspended task can have is unwindable.** The prototype unwound the interpreter's,
   the VM's, the JIT's (thresholds lowered), native Rust frames (`map` calling back, `select`, a lock, a
   socket's `accept`) and a `fogu:vm` script: no abort (§9). A callback of `fogu:ffi` is the exception.
   It is entered from C, and `ffi.rs` catches every unwind at that boundary (unwinding into C would abort),
   so the forced unwind is caught there and the C code goes on: in the prototype `qsort` returned normally
   after the discard. Fogu code can then run, if C calls back again. ~~So a task enters a marked state
   while a `fogu:ffi` callback is on its stack (a counter around the entry). A marked task is forgotten,
   as today, and counted (§6), never unwound.~~ *Implemented otherwise (§10):* while the scheduler
   discards, a callback returns 0 to C at once without running Fogu code, and a wait fails at once
   instead of suspending, so the C code runs to its end and the task's stack is still unwound and freed.
2. **No `catch_unwind` swallows the forced unwind.** Three sites can run inside a task: `ffi.rs` (callbacks),
   `http.rs` (handlers) and `rt.rs` (jobs). `http.rs` and `rt.rs` must recognise it and `resume_unwind` it.
   `ffi.rs` cannot (A.1): it lets C finish, as A.1 says (§10).
3. **No `Drop` waits or panics.** A `Drop` that parks on the scheduler, or panics, during the unwind aborts
   the process (a panic while panicking). Any `Drop` reached this way must not call the scheduler. The
   scheduler is put in an "ending" state, and a wait asked for in it panics with a clear message in debug
   builds.
4. **The order is the reverse of the scheduler's.** Parked tasks first, then queued ones, one at a time,
   each on its own stack. The values a task held are freed while the globals still exist; the globals go
   last, by `release_context`, as today.
5. **The cycles of the unwound frames are broken too.** A call's scope that a closure of its own holds (a
   local `fn`, a function literal passed down) is freed by `Environment::release` on the normal return, which
   breaks that cycle. An unwind drops the scope without that step, and the cycle stays: in the prototype a
   task with a local closure left its scope behind (248 KB per worker against 6 KB without the closure, §9).
   Blocks, loops and the VM already end their scopes in a `Drop` (`ScopeEnd`, `LoopScope`, the VM's
   `Scopes`), which runs during an unwind. Only the tree-walker's call scope (`call_fn`, `call_struct_fn`)
   is released by a statement after `run_body`. The guard moves that release into a `Drop` (`CallEnd`,
   holding the scope in a `ManuallyDrop`). Prototyped (§9): it closes the leak on the three engines and
   costs no instructions on `bench/`.
6. **Ending costs time, on the worker's thread.** Unwinding is slow: on macOS, about 0.13 ms per suspended
   task with a shallow stack, and about 30 µs more per interpreter frame on it (25 ms for 4 tasks 200 calls
   deep, §9). It runs on the worker's own thread after its last call, so no caller waits for it. But a
   creator that starts and ends workers faster than that has more threads alive than it thinks, each
   holding its memory until it has finished. `w.done` is written after this step (§3.1), so a program that
   waits for it waits for the memory to be freed too. On Linux the unwind is about five times faster per
   frame than on macOS (§9).
7. **What a task holds outside memory is released too.** On Linux, after the drop, about one listening
   socket in seven of the dropped tasks stayed open (§9); without the drop every one stays open. Why is not
   known. A resource held by a task (a socket, a file, a child process) must be released by its value's
   `Drop` when the task is dropped, and a test counts the process's descriptors. *Found and fixed (§10.1):
   the `accept` ran as a future on the shared I/O runtime that nothing stopped, and it held the listener.*

**B. Cancel them cooperatively.** Every wait of every task returns an error ("the worker ended"), and the
scheduler runs until each task returns. Fogu code then runs after the end — error handlers, a loop that
retries its receive — and the end of the worker would print one error per task. Bounding it needs a budget,
and a task still alive past it is forgotten anyway. Rejected as the default: "discarded" would mean "run a
little more".

**C. Keep forgetting.** The gap stays, and grows with M1: about 65 KB per worker that had a waiting task.
Not acceptable for supervision, which restarts workers.

The main program's end is not changed: its tasks are still forgotten (the process exits).

### 3.6 The thread

- ~~The worker keeps its thread's `JoinHandle`. `close` does not join (it never blocked, and must not start
  to): the handle is joined by the next creation or by the end of the program, whichever comes first, once
  the reason has been written.~~ *Implemented otherwise (§10):* the thread is not joined. A count of
  live worker threads goes up before the thread starts and down as the thread's last act, after its tasks,
  its interpreter and its globals are freed and just before the reason is written; joining would add
  nothing to that and would make `close` or a creation wait.
- At the main program's end the process still exits without waiting for a worker in the middle of a call
  (as now, as Go). A worker whose end was asked for (`closed`) and whose reason is written has no thread
  left.
- A count of live worker threads is kept for tests (`fde.md` §6: "no thread left running after the program
  ends (counted)"). How it is read is Q5.

### 3.7 Shared channels (with M2)

The second bullet of M3: a shared channel whose every peer on the other side is gone — a receive ends as on a
closed channel, a send returns an error, "gone" counted per thread. It needs `sync.Channel` (M2). This note
fixes only what M2 must keep: a worker that ends releases its holds on shared channels in §3.5's step, and
the reason is written after, so a creator that sees `w.done` can rely on the peers' count being final.

## 4. Compatibility

| Change | Who could notice |
| --- | --- |
| a panic in a call ends the worker (Q1) | a program that went on calling a worker after "the worker panicked": its next calls get §3.3's error |
| `process.exit` in a worker ends the worker (Q2) | a program that used a worker's `process.exit` to end the whole process |
| `--strict` in a worker ends the worker (Q3) | a program run with `--strict` that relied on a worker's task error ending the process |
| tasks unwound at the end (§3.5 A) | nobody, if correct: their `Drop`s run where they never ran; memory stops growing |
| `w.done` (new field), `Worker.call` error after an end | nobody: new |

## 5. Acceptance tests (written before the code)

On the three engines (the interpreter, the JIT, `--engine=vm`), macOS and Linux:

- **Each way to end, each way to see it.** `closed` (close, drop), `failed` (a panic in a call, in a task —
  through a test-only native that panics, Q5 —; `--strict`), `exited` (`process.exit(n)`). Each one is
  observed by `w.done`, by a call pending at the end, and by a call made after it.
- **`w.done` guarantees.** Exactly once (a second receive is closed); read after the end (the worker ended,
  then the creator waited 100 ms, then read); in `select` with a local channel and with `timeout`; three
  workers ending in an order the test chooses, read through one `select` loop, every reason once.
- **No caller left waiting.** 8 tasks with calls queued on a worker that fails: each gets the error.
- **Memory.** `tests/stress/worker_lifecycle.fg` — today about 65 KB per worker, linear — flat on the three
  engines, with tasks waiting on a timer, on a channel, on a lock and on I/O at the end. The same with tasks
  inside a JIT-compiled function and inside a VM function. `worker_ends.fg` unchanged.
- **Frames that cannot unwind.** A task waiting inside a `fogu:ffi` callback when its worker ends: the
  process does not abort, the task is forgotten and counted.
- **Threads.** After 1 000 workers created, closed and their `w.done` read: zero live worker threads.
- **Unchanged.** The spec suite, `tests/stress`, `engines_diff.py`.

## 6. Measurements

- Every program of `bench/`, three engines, against the build before M3, with an A/A control (`fde.md` §3: a
  program without workers pays nothing). The hot paths are not touched by the design, so a difference must be
  explained (instruction counts if it is a layout effect).
- The time to end a worker with 0, 10, 1 000 and 100 000 suspended tasks, and its memory after.
- Memory of `worker_lifecycle.fg` over 300 s (before: 4.5 GB).
- The cost of a worker nobody watches, and of one whose `w.done` is waited on in a `select` with 1, 10, 100
  workers.
- Tasks forgotten instead of unwound (§3.5 A.1): counted, and reported in `docs/analysis.md` with what held
  them.

## 7. Order of the work

1. **Prototype of §3.5 A, measured** — done on macOS and Linux, with A.5's guard (§9); A is kept, with
   A.5, A.6 and A.7 (A.7's sockets: §10.1).
2. §3.3 (calls are always answered): small, independent, testable alone. Done (§10).
3. §3.1, §3.2 and §3.4 (reason, `w.done`, failures end the worker), with the decisions of §8. Done (§10).
4. §3.6 (thread joined and counted). Counted, not joined (§10).
5. The tests of §5 and the measurements of §6, then the record in `docs/analysis.md` with the four states
   kept apart. Done on macOS and in a Linux VM (§10); Linux hardware and ARM64 pending.

## 8. Decisions

Taken on 2026-12-11, as recommended when this note was written. Changing one is a change to this note first.

| | Question | Decision |
| --- | --- | --- |
| Q1 | A panic of native code in a call: end the worker, or answer the call and go on (today)? | End it: its state cannot be trusted after a panic |
| Q2 | `process.exit(n)` in a worker: end the worker, or the process (today)? | The worker (`exited`, `n`): a worker is an isolated unit; ending the process is the creator's choice, which it can make on `w.done`. One program of this repository relies on today's behaviour: the watchdog of `tests/stress/worker_lifecycle.fg` ends the process from a worker with `process.exit`; it would wait on `w.done` instead |
| Q3 | `--strict` in a worker: end the worker, or the process (today)? | The worker (`failed`): the creator decides, as for Q2 |
| Q4 | The form of the reason `w.done` yields | A map `{ reason: "closed" \| "failed" \| "exited", message: str, code: int }`: a program can match on `reason`; an error value would make "closed" look like a failure |
| Q5 | How tests reach what a program should not: a native that panics, the count of live worker threads | Behind an environment variable that only the test suite sets (as `FOGU_FIR_CHECK`), not in `fogu:sync` |
| Q6 | M3's second bullet needs M2's `sync.Channel` | Deliver it with M2, and record M3 as implemented without it, saying so |

## 9. Prototype of §3.5 A (2026-12-11, macOS x86-64, not kept in the code)

At a worker's end, `sched::discard()` dropped the worker's suspended tasks instead of forgetting them, behind
an environment variable, so that one binary ran both ways. The patch and the programs are outside the repository.
Each case: 500 workers (300 or 150 for some), each starting 4 tasks that hold a list of 2 000 ints and
wait, then closed; resident memory per worker, measured after the last worker.

| The tasks wait on | Forgotten (today) | Dropped |
| --- | --- | --- |
| a timer, a channel receive, a full channel, a lock, `select` | 350–359 KB | 5–8 KB |
| a socket's `accept` | 366 KB | 12 KB |
| a `fogu:vm` script waiting on a timer | 402 KB | 9 KB |
| a channel, after a 200-call recursion that returned | 1 412 KB | 4 KB |
| a channel, 200 calls deep (after 3 s, see A.6) | 1 642 KB | 48 KB |
| a channel, after a local closure that captures the task's scope (A.5) | 281 KB | 248 KB |

- The same cases with the JIT's thresholds lowered and with `--engine=vm`: every task of every worker
  dropped (150 workers × 4 tasks per case), no abort, the same memory within a few KB.
- Frames 20 calls deep, each holding its own list of 2 000 ints: 4 492 KB forgotten, 5 KB dropped. The
  locals of the unwound frames are freed; only the cycles of A.5 are not.
- Time of the drop (median over 70 workers): 0.5 ms for 4 tasks 0 calls deep, 5 ms 50 deep, 25 ms 200 deep,
  55 ms 400 deep. Measured right after the last worker, memory 200 deep read 308 KB per worker: about 20
  worker threads were still unwinding (mimalloc's statistics at exit: 19 threads alive). After 3 s, 48 KB.
  What is left then is not explained.
- A task waiting inside a `fogu:ffi` callback (`qsort` calling a Fogu comparator): no abort, but `ffi.rs`
  caught the unwind and `qsort` went on (A.1).
- The macOS `leaks` tool sees none of this: Fogu allocates with mimalloc, whose memory `vmmap` labels by
  its tag (`IOAccelerator` here), not as `MALLOC`.

### 9.1 Linux and the guard of A.5 (2026-12-11)

Linux x86-64 in a Lima VM (4 vCPUs), the same programs; the binaries built in the VM from the same tree,
with the guard of A.5 and the drop. Resident memory per worker after 3 s, 300 workers, the interpreter:

| The tasks wait on | Forgotten (today) | Dropped, with the guard |
| --- | --- | --- |
| a timer, a channel receive, a lock | 277 KB | 4–5 KB |
| a `fogu:vm` script waiting on a timer | 318 KB | 3 KB |
| a channel, after a local closure that captures the task's scope | 279 KB | 4 KB |
| a channel, inside `map` calling closures | 295 KB | 3 KB |
| a channel, 200 calls deep | 1 634 KB | 17 KB |

- On macOS, with the guard, the local-closure case went from 248 KB to 3–8 KB per worker on the three
  engines.
- Time of the drop on Linux (median over 70 workers): 0.44 ms for 4 tasks 0 calls deep, 1.5 ms 50 deep,
  5 ms 200 deep, 10 ms 400 deep: about 6 µs per interpreter frame, against about 30 µs on macOS.
- Sockets: 100 / 200 / 400 workers whose task waited in `accept`, then closed. The process kept 15–22, 24 and
  51–55 more descriptors than at the start with the drop (two runs where two are given) (the same after 10 s), and 106 for 100 workers without
  it. With 300 workers of 4 such tasks, the run without the drop stopped at the limit of 1 024 descriptors.
  The run with it stopped there too, so on Linux that case was not measured (A.7).
- Cost of the guard, instructions counted with callgrind, the build before against the build with the
  guard: `callbacks` +0.002% (−0.12% without the JIT), `fib` without the JIT +281 instructions of 15.75 G,
  `records`, `dispatch`, `sort`, `strings` within 0.01%; the outputs identical. On macOS, interleaved wall
  time over every program of `bench/`, three engines: within the noise of that run, `callbacks` +2.1% on
  the minimum, which the instruction count does not show.
- The remainder 200 calls deep is not a leak of the drop. On macOS it ranged from 47 to 292 KB per worker
  between identical runs. It followed the most worker threads alive at once (11 to 46, in mimalloc's
  statistics at exit), and the memory mimalloc kept committed followed them (63 to 191 MB). Each of those
  threads was still unwinding (A.6).
- Found on the way, not part of M3: with the JIT, a worker whose tasks call `map` with a function literal
  leaks about 61 KB (63 KB with a second `map` nested in the literal), also when the tasks end normally.
  With the VM it leaks 9 KB, without the JIT nothing. It reproduces on the build before the prototype;
  recorded in `docs/analysis.md`.

## 10. Implementation (2026-12-11)

What was built, where it differs from §3, and what it measured. macOS x86-64 (the machine of §9) and Linux
x86-64 in the Lima VM of §9.1.

**Where.** `crates/fogu-core/src/runtime/sched.rs`: `discard` (drops the parked tasks, then the queued ones,
then any a task queued meanwhile; while it runs a wait fails with "the worker ended" instead of suspending),
the end request of a worker's thread (`request_end`, first request wins), and the sources polled by the
scheduler (`add_source`), which is how `w.done` learns the end from another thread. `interpreter.rs`: the
`CallEnd` guard of A.5. `crates/fogu-std/src/native/base/sync.rs`: the worker's thread (`run_worker`), the
reason (`End`), `w.done`, the calls answered at the end, the count of live worker threads. `fogu:ffi`,
`http.rs` and `fogu-std`'s `process.exit` know about the discard or the end request (A.1, A.2, Q2).

**Different from §3.**

- A.1: a task inside a `fogu:ffi` callback is not forgotten: it is dropped like the others. While the
  scheduler discards, a callback returns 0 to C at once, so C runs to its end, and the task's stack is
  unwound and freed. Checked with `qsort` calling a comparator that waits on a channel, on the three
  engines: no abort, 0 live worker threads after, and no Fogu statement ran after the callback (a file write
  and an endless loop placed after `qsort` did not run). Why the code after `qsort` does not run was not
  traced; the test is what is relied on.
- §3.6: the thread is not joined; the count of live worker threads stands for it (§3.6 above).
- `w.done` is a channel of the creator's thread with room for one value, marked as fed from outside: a
  receive or `select` on it polls the scheduler's sources first, so a `select` over several `done` channels
  does not spin on the JIT and the VM (it did before that mark, since a closed channel is always ready).
- Q5: the hooks are `sync.testPanic(msg)` and `sync.testLiveWorkers()`, present only when `FOGU_TEST_HOOKS=1`
  (set by `tests/spec.rs`).

**Tests (§5).** `tests/spec/worker_done.fg`: each reason seen by `w.done`, by a call pending at the end
(three queued calls answered "the worker stopped (failed: …)") and by a call made after; `w.done` read after
the end, once, then closed; a `select` over three workers' `done` with a `timeout`; a live worker's `done` in
a `select` with `timeout(50ms)`; 0 live worker threads at the end. It passes on the three engines, on macOS
and on Linux. 1 000 workers whose two tasks sleep, each closed and its `w.done` read: 1 000 `closed`, 0 live
threads, 8–10 MB peak (macOS, three engines). `cargo test --release` passes on macOS except
`sync_worker.fg`, which pins a worker to a CPU (Linux only), as before M3. `tests/stress` passes on macOS
(every program, three engines) and the worker programs on Linux. `engines_diff.py`: 2 000 programs, 0
differences. The two stress programs whose watchdog ended the process with `process.exit` from a worker now
kill the process (Q2).

**Measurements (§6).**

| | Before (a69771a) | M3 |
| --- | --- | --- |
| `worker_lifecycle.fg`, 30 s, peak, macOS, three engines | 469–494 MB | 12–17 MB |
| `worker_lifecycle.fg`, 20 s, peak, Linux VM, three engines | — | 21–25 MB |
| sockets left by 100 / 200 / 400 workers whose task waited in `accept` (Linux) | 106 / 206 / 406 | 30 / 49 / 95 |

- Time to end a worker on macOS, by its tasks waiting on a channel (minimum of 3): 0 tasks 0.06 ms, 10 tasks
  0.7–1.0 ms, 1 000 tasks 74–93 ms, 100 000 tasks 7.4–8.6 s: linear, 75–90 µs a task (measured while a
  build ran in the Linux VM on the same machine). It runs on the
  worker's thread; no caller waits for it, and `w.done` comes after it.
- Watching costs nothing measured at rest: 100 idle workers, 2 s, 0.03 s user CPU with or without their
  `done` channels taken and one waited on in a `select`.
- `bench/`, every program, three engines, macOS, interleaved, 10 rounds, against an A/A control of the
  binary before: within the control's spread (0.989–1.015 on the minimum) except two, repeated with 20
  rounds: `orders` 0.971 (faster) and `orders` on `--engine=vm` 1.025 (slower); the control 1.001 and 0.998.
  `orders` starts no task, so only `CallEnd` is on its path. Instructions (callgrind, Linux VM): 44.82 →
  44.65 G on the default engine, 13.69 → 13.33 G on the VM, nearly all of it in the VM's run loop
  (9.84 → 9.48 G), which the compiler built differently. Wall time in the Linux VM, 12 interleaved runs:
  0.984 and 0.987. So the VM's 2.5% on macOS is fewer instructions running slower, a code-layout effect of
  that one function on that machine, not work added. Accepted, recorded in `docs/analysis.md`.

**Open.** §3.7 waits for M2 (Q6). The measurements on Linux hardware and ARM64.

### 10.1 A.7: the sockets of dropped tasks

With the implementation above, on Linux about one listening socket in four of the discarded tasks stayed open
(the table above; 15 of the 18 sockets left by 100 workers were in LISTEN, the count did not move in 10 s, nor
without the JIT). The share was timing: a task still queued when its worker ended had never listened. With the
creator waiting 20 ms after each start, so that every task reached `accept`, all 100 stayed open, on M3 as
before it, and on macOS too (100 in LISTEN, `lsof`).

The cause: `accept` (and on macOS every network wait, and TLS on both systems) runs as a future on the shared
I/O runtime (`net.rs`, `op`), holding a clone of the listener; the task's poller only takes its result. Dropping
the task dropped the poller, never the future, and an `accept` nobody connects to never ends. Fix:
`rt::spawn_cancellable` (`crates/fogu-core/src/native/rt.rs`) also returns a `Cancel`, which `op`'s poller
holds and disarms once it has the result; dropped before that, it aborts the future. A result nobody would
take is all that is lost, and it was already thrown away when it came.

| 100 workers whose task waited in `accept`, closed | M3 | M3 with the fix |
| --- | --- | --- |
| Linux, descriptors more than at the start | 106 | 6 (also with 10 and 400 workers: the I/O runtime's own) |
| macOS, sockets in LISTEN | 100 | 0 |

`tests/spec/worker_end_sockets.fg`: a worker's task waits in `accept`, the worker is closed, and the creator
binds the same port again (retrying for up to 2 s: the runtime drops the future on its own thread). It fails
on the build before the fix and passes after, three engines, macOS and Linux.

Cost: on macOS every network wait goes through `op`. 20 000 TCP round trips of 8 bytes over loopback, 10
interleaved runs each: the minimum 46.71 → 46.87 µs a round trip (1.003), and an A/A control of the build
before, 1.003. The medians spread 11% between identical binaries, so they do not tell. The full suite, the
unit tests of every crate and `tests/spec/worker_end_sockets.fg` pass (macOS; the new test also on Linux).

### 10.2 Watching many workers: one inbox per thread (2026-12-12)

Found by the supervision library (`fde-supervision.md`): closing a supervised tree of 1 000 workers one by one
took 0.57 s, and each close cost in proportion to the workers still running (from about 1.5 ms down to 33 µs).
Without the library: 1 000 workers, each closed and its `w.done` waited for, took 69 ms in the order they were
made and 381 ms in reverse.

The cause: each `w.done` waiting for its end was a scheduler source (`sched::add_source`) that locked its
worker's state. Sources are polled on every pass of the scheduler and on every look at an external channel
(`ChanValue::poll_timer`), so each wake-up of a thread that watches N workers cost N locks, and closing N
workers about N² (profiled: 269 of 278 samples of the program's thread were in that polling). Fix, in `sync.rs` only: a thread that
watches workers has one inbox, which a worker's thread writes its watch's id to when it ends, before the
wake-up it already gave; one source per thread reads it (an atomic load when nothing ended) and delivers to
those channels only. The scheduler is unchanged.

| 1 000 workers, closed one by one | before | after |
| --- | --- | --- |
| in reverse order of creation, `w.done` read by a task each | 381 ms | 54 ms |
| in the order of creation | 69 ms | 78 ms |
| by the supervisor (`sup.close()`) | 566 ms | 63 ms |

macOS x86-64, one run each (the gap is a factor of 7–9, far above the run-to-run spread). `tests/spec`
(`worker_done.fg` among them: an end delivered exactly once, also when it came before anyone looked, in
`select` over several workers), the stress programs of workers and channels and the library's tests pass on
the three engines, on macOS and in the Linux VM. No cost on `bench/`: interleaved against the build before,
between two fresh copies of the binaries (an older file starts 3–5 ms faster), at most 1.012 on the minimum
(`docs/analysis.md`, "FDE supervision library").
