# FDE M2 — Messages across workers

| | |
| --- | --- |
| **Purpose** | Design of FDE's milestone M2 (`fde.md` §4: "a channel that two threads can hold, carrying copies"): `sync.Channel(n)`, the form a value takes to cross threads, the limit of a worker's call queue, and the part of M3 that waited for it (`fde-m3.md` §3.7) |
| **Kind of change** | Architectural: a channel reachable from several threads, a new encoding of what crosses, a bound on `w.call` (`engineering-principles.md`: this note, acceptance tests written first, measurements before and after, the full suite) |
| **Status** | **Implemented on 2026-12-12**: tested on macOS and in a Linux VM, measured on macOS (`docs/analysis.md`, "0.8.11 — FDE M2"); `w.call` moved to messages after the measurement of §3.5. Decisions of §8 taken on 2026-12-12; E4 revised while implementing (§3.6) |
| **Builds on** | M1 (a worker runs its scheduler), M3 (a worker's end frees what its tasks held), `fde.md` §3 (invariants) and §9 (D2, D3) |

## 1. Scope

In: `sync.Channel(n)` (§3.1–§3.4); what crosses and how (§3.5); the end of a shared channel when its other
threads are gone (§3.6, M3's second bullet); the limit of a worker's call queue (§3.7). Out: struct instances
crossing (D3), overlapping calls (M4), several processes (`fde.md` §8), a deadlock detector across threads
(`fde.md` M2: a documented limit).

## 2. What exists (0.8.11 with M1 and M3)

- A channel (`ChanValue`, `runtime/value.rs`) is a value of one thread: its queue is a `RefCell<VecDeque<Value>>`,
  its waiters are gates of that thread (`sched::new_local_gate`), opened by that thread only — `open_gate`
  moves the task from `PARKED` to `OPENED`, both thread-local. Giving one to a worker is an error.
- What crosses a thread is `w.call`'s arguments and result: JSON text (`sync.rs`, `pack` / `unpack`), with
  marked maps for what JSON cannot hold (NaN, infinities, buffers, errors) and a mark for a tuple at the top.
  A tuple inside a list arrives as a list; a sized list arrives as a plain list; a `Duration` and a range
  are refused. (*Corrected on 2026-12-12:* this line first said that `-0.0` arrived as `0` and a `Duration`
  as its nanoseconds; checked on the build before M2, `-0.0` crossed exactly and a `Duration` was refused.)
- A worker's calls go through an unbounded `std::sync::mpsc` queue. Each calling task waits for its own call,
  so the queue holds at most one call per calling task: with many tasks and a slow worker, without limit.
- Waiting for another thread already exists: a task parks behind a gate that is *not* local (it stays in the run
  queue, its gate looked at in each pass), while an `IoGuard` counts the wait as work in flight (not a deadlock)
  and its drop, or `Signal::wake`, wakes that thread alone (M1).

## 3. Design

### 3.1 `sync.Channel(n)`

`sync.Channel(n)` returns a channel — `typeof` says `chan` — that can cross to a worker: as an argument of
`w.call`, in its result, inside a list or a map, and through another shared channel. On every thread it is
used as `chan(n)` is: `ch <- v`, `<-ch`, `for v in ch`, `select`, `close(ch)`, `len(ch)`, a buffer of `n`
(0: each send waits for its receiver). `chan(n)` is unchanged and still refused at a thread's border (D2).

### 3.2 One core, one handle per thread

The channel's state lives in one `SharedChan` behind an `Arc`: its queue of messages, `closed`, the counts of
sent and received values (the rendezvous), and the tasks waiting on each side, each as its gate and the
`Signal` of its thread — all under one `Mutex`. On each thread the program holds a `ChanValue` like any other,
with one more field, `shared: Option<Arc<SharedChan>>`. A thread gets one handle per shared channel (a
thread-local table from the core to a `Weak` of its handle), so `==` and `select` see the same channel
however it arrived.

`chan_send`, `chan_recv`, `select`'s readiness, `close` and `len` test `shared` first and go to the shared
path, kept out of line (`#[cold]`); a local channel pays one test of a field that is `None` (measured, §6).

### 3.3 Waiting

A task that must wait on a shared channel parks behind a non-local gate, puts `(gate, this_thread())` on the
channel's list for that side, and holds an `IoGuard` while it waits. Whoever changes the channel — on any
thread — takes one waiter off the list under the lock, sets its gate and wakes its thread (`Signal::wake`).
The same rules as a local channel decide who is woken: a value wakes one receiver, room wakes one sender, a
value taken wakes the sender of an unbuffered channel whose value it was, `close` wakes all. No change to the
scheduler.

`select` over local and shared channels parks behind one non-local gate added to every channel's list (the
local ones open it with `open_gate`, which only sets it and records it; the task, still in the run queue,
runs when its gate is set). It holds an `IoGuard` only if one of its channels is shared.

Deadlocks: a task waiting on a shared channel is waiting for another thread; it is not reported as a
deadlock while another thread holds the channel. When none does, §3.6 closes it, so the wait ends.

### 3.4 Ownership and back-pressure

A send copies the value into a message (§3.5) on the sender's thread, then queues it. A full channel parks
the sender (§3.3): memory stays bounded by `n` messages, whatever the speed of the receiver. A receive turns
the message into values of the receiver's thread. No value is ever reachable from two threads (invariant).

### 3.5 What crosses, and how

A **message** is a tree of owned nodes that are `Send`: nil, bool, int, float (its bits: NaN, infinities and
`-0.0` survive), text, buffer, `Duration`, range, list, sized list (its kind and its numbers), map (its keys
in their order), tuple (at any depth), error (its message and its cause), and a shared channel (its core). A
function, a struct instance (D3), a local channel, a native object, a module: refused at the send, by type,
as today: `a value of type 'struct' cannot cross to another thread (…)`. A value that contains itself is
refused (the same depth check as today).

Built by one walk on the sender's thread, turned into values by one walk on the receiver's: no number is
formatted or parsed, no buffer goes through base64.

`w.call` moves to messages if they are not slower than JSON on the payloads of `bench/fde/calls.fg` (8 B,
1 KB, 64 KB, 1 MB; flat and nested), measured interleaved with an A/A control (`fde.md` M2). If they are slower
on some payload, `w.call` keeps JSON and uses a message only for a value that holds a shared channel (which
JSON cannot carry). Either way a value that crosses arrives the same through `w.call` and through a channel,
and the exact round trips of §5 hold for both.

### 3.6 The end of a shared channel (M3's second bullet)

The core keeps the threads that have held a handle and have not ended, and counts the messages carrying the
channel. A thread that lets go of its handle still counts: it may get the channel again (a worker's function
that took it as an argument and returned). A thread leaves when it ends — a worker's thread does so after M3
has freed its tasks and globals, and before its reason is written. When every thread but one that held the
channel has ended, and no message carries it, the other side is gone: the channel is closed, as `close(ch)`
closes it — the remaining values are still received, then a receive gives nil and a send is the error `send on
a closed channel`. It does not close before a second thread has held it: a `sync.Channel` used on its own
thread is an ordinary channel. A creator that sees `w.done` sees the channel closed when that worker was its
last other side.

*Changed while implementing (2026-12-12):* the first version of this section closed the channel when the
threads *holding a handle* fell to one. The first test showed why not: a worker's function that took the channel
as an argument and returned let go of its handle, and the channel closed under its creator — the end of a
channel depended on when a local variable was dropped. A peer is gone when its thread is.

### 3.7 The call queue of a worker

`sync.Worker(…, { queue: n })` limits the calls waiting for a worker to `n` (default 1 024, an int ≥ 1). A call
made while `n` are waiting parks the calling task until one is taken, in the order the callers came (a
fairness the unbounded queue had by construction). A worker whose callers never exceed `n` behaves exactly as
before. `w.queued` is the number of calls waiting now; `w.queue` the limit. When the worker ends, a task
parked for room gets the same error as a call that was queued (M3). Not in M2: a timeout or a cancellation of
one call (a program that needs one sends the work through a `sync.Channel` and `select`s with `timeout`).

## 4. Compatibility

| Change | Who could notice |
| --- | --- |
| `sync.Channel` (new) | nobody |
| `w.call` arguments and results as messages (if §3.5's measurement says so) | a program that relied on today's losses: a tuple inside a list arriving as a list, a sized list as a list. Each now arrives as it was sent; a `Duration` and a range, refused before, now cross |
| the call queue's limit (default 1 024) | a program with more than 1 024 tasks calling one worker at once: the extra tasks wait to enqueue instead of enqueuing |

## 5. Acceptance tests (written before the code)

On the three engines, macOS and Linux:

- **Exact round trips** through a shared channel and through `w.call`: NaN, infinities, `-0.0`, an int beyond
  2^53 and `i64::MIN`, empty and nested lists and maps, a tuple inside a list, a sized list of each kind, a
  `Duration`, an error with a cause, text with NUL and non-ASCII, a 64 MB buffer.
- **Refused at the send, by name**: a function, a struct instance, a local channel, a native object; inside a
  list too. A value that contains itself.
- **Order per sender**: 4 workers each send 10 000 numbered values to one channel; the receiver sees each
  sender's in order.
- **`select`** over a local and a shared channel and a `timeout`, on the creator and inside a worker.
- **Back-pressure**: a worker sends 1 000 values of 1 MB to a channel of 4 that the creator drains slowly; the
  process's peak memory stays below 50 MB.
- **Close** seen by every receiver on every thread (3 workers each in `for v in ch`).
- **Unbuffered**: a send waits for the receiver on the other thread.
- **Gone**: a worker holding the channel ends (closed, failed, exited); the creator's `for v in ch` ends after
  the values sent before; a send after it is an error. A channel never shared is not closed.
- **Call queue**: `{ queue: 2 }`, 8 tasks calling a slow worker: `w.queued` never exceeds 2, every call is
  answered, in the order its caller was admitted. Closing the worker with tasks parked for room: each gets the
  error.
- **Unchanged**: the spec suite, `tests/stress`, `engines_diff.py`; a stress program with several workers
  exchanging through shared channels for `FOGU_STRESS_SECONDS` with a watchdog (a lost wake-up is a stall).

## 6. Measurements

- `chan(n)` unchanged: `tests/stress/channel_flood.fg` and `channel_waiters.fg`, and every program of `bench/`,
  three engines, against the build before M2 with an A/A control; instruction counts if a difference appears.
- A message's round trip by payload (8 B, 1 KB, 64 KB, 1 MB; flat and nested), shared channel against `w.call`
  JSON and `w.call` messages.
- Throughput of a shared channel between two workers, by buffer size (0, 1, 64).
- `w.call` under load with a limit, against without.

## 7. Order of the work

1. Messages (§3.5) and their exact round trips through `w.call`; the measurement that decides `w.call`'s
   encoding.
2. `SharedChan` and `sync.Channel` (§3.1–§3.4).
3. The end of a shared channel (§3.6).
4. The call queue (§3.7).
5. The tests of §5 and the measurements of §6, then the record in `docs/analysis.md` with the four states
   kept apart.

## 8. Decisions

Taken on 2026-12-12, as recommended when this note was written. Changing one is a change to this note first.

| | Question | Decision |
| --- | --- | --- |
| E1 | A shared channel: a new value type, or a `ChanValue` with a shared core? | A `ChanValue` with a shared core (§3.2): every channel operation, `select` and `for` keep one code path, and `typeof` is `chan` |
| E2 | Waiting across threads: a scheduler change (a per-thread inbox of opened gates) or the existing non-local gate with an `IoGuard`? | The existing mechanism (§3.3): no scheduler change; a waiting task's gate is looked at in each pass of its thread, which is what tasks waiting for I/O already cost |
| E3 | What crosses beyond `fde.md`'s list | `Duration`, range, sized list (exactly), error's cause; not its trace (positions in another program) |
| E4 | The end of a shared channel | Closed when every thread but one that held it has ended and no message carries it (§3.6), as M3 §3.7 asks ("every peer on the other side is gone"); not before a second thread has held it. Revised on 2026-12-12 from "holding a handle" (§3.6) |
| E5 | The call queue's default limit | 1 024: far above any calling pattern of the repository (the most is 8 tasks per worker), finite. An option of `sync.Worker` (`queue`) |
| E6 | Timeout and cancellation of one call | Not in M2: a `sync.Channel` with `select` covers it; revisit with M4 |

## 9. Implementation (2026-12-12)

- Messages: `crates/fogu-core/src/runtime/message.rs` (`Message::from_value`, `into_value`); `w.call` encodes its
  arguments and its result with them, and the JSON encoding of `sync.rs` was removed (§3.5's measurement:
  `docs/analysis.md`).
- The shared core: `crates/fogu-core/src/runtime/shared.rs`. A `ChanValue` with `shared: Some(core)` sends its
  operations there through cold functions of `interpreter.rs`, so a local channel's path gains one branch. A message
  carrying a channel holds an `InTransit` count; each thread keeps one handle per core (a registry of weak
  references) and the list of cores it held, which it leaves when it ends (`shared::thread_ended`, called by the
  worker before its end is published).
- Waiting: non-local gates and an `IoGuard` (E2); a woken receiver that finds the value taken by another thread
  passes the wake-up on (`pass_on`). The scheduler was not changed.
- The queue: `{ queue: n }`, tickets served in order; a call made after the worker ended says how it ended.
- Tests and measurements: `docs/analysis.md`, "0.8.11 — FDE M2". Linux hardware and ARM64 are pending.
