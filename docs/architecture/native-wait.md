# A library wait that does not block the interpreter thread

Status: **investigation and proposal, 2026-12-13. Nothing is adopted and nothing was changed.**
Follows the fault harness ([`fault-harness.md`](fault-harness.md) §3.1, scenario 4). Separate
from [`native-handle-ownership.md`](native-handle-ownership.md): cancelling a pending wait is
not designed here.

Measured with: `fogu` 0.8.12 built from the tree of `88c6c8d`, macOS x86-64, the hardware
library of `libs` at `eda2884`, virtual serial pairs. **The machine was heavily loaded** (1-minute
load average 52–93); a `time.delay(2ms)` with no waiter still measured 2.2–2.9 ms. Not measured:
Linux, Windows, a real UART or USB device. Marks: **[measured]**, **[read]** (from the code — not
evidence of behaviour), **[reasoned]**.

## 1. How the wait works today

- `libs/hardware/_objects.fg`: `SLICE = 10`. `run()` sends `{"op":…,"wait":10}`; while the answer
  is `{"job": id}` it loops `time.delay(1ms)` then `job.wait [id, 10]`. **[read]**
- `job.wait` is a foreign call made on the interpreter thread; on the native side it is a
  condition variable waited on for up to 10 ms (`native/src/lib.rs`, `wait_job`). That is where
  the interpreter thread sleeps. A `str` signature has no compiled entry, so the three engines
  take the same path. **[read]**
- One native thread per job in flight (the library's own pool, unbounded). **[read, measured]**
- `anydoc` has the same job/slice loop. `datascience` and `face` have no job at all: their
  `*_call` runs to the end on the interpreter thread — the same limitation in a larger form. **[read]**

Median of `time.delay(2ms)` in another task, N tasks (+1) waiting on reads nobody answers **[measured]**:

| Waiters (+1) | JIT | Interpreter | VM | Threads |
|---|---|---|---|---|
| 1 | 11.1 ms | 10.8 ms | 10.8 ms | 2 → 5 |
| 10 | 112.9 ms | 112.4 ms | 112.0 ms | 2 → 14 |
| 30 | 336 ms | 338 ms | 340 ms | 2 → 34 |
| 60 | 673 ms | 673 ms | 708 ms | 2 → 64 |
| 100 | 1 405 ms | – | – | 2 → 104 |

About 11 ms per waiting task on every engine (the earlier run: 121 / 361 / 715 ms). The
device operations are delayed too: from the peer's write to the read returning, median 68 ms
with 10 waiters, 547 ms with 60, 913 ms with 100 (JIT) — a ready result is only seen at the
task's next turn.

## 2. Alternatives

### (a) Library only: poll without blocking, with back-off — tried as a probe

A probe (not an implementation; no file of the library changed) ran its own loop over
`_native.fg`: request with `"wait":0`, then `time.sleep(d)` and `job.wait [id, 0]`. JIT, one
run per row **[measured]**:

| Variant | Waiters (+1) | `delay(2ms)` | Write→read, median | A quick write | Idle CPU (one core) |
|---|---|---|---|---|---|
| today | 10 | 113 ms | 68 ms | 0.20 ms | 1.6 % |
| today | 100 | 1 405 ms | 913 ms | 0.26 ms | 4.6 % |
| fixed 1 ms | 10 | 2.2 ms | 1.3 ms | 1.3 ms | 16 % |
| fixed 1 ms | 100 | 2.1 ms | 0.9 ms | 1.1 ms | 42 % |
| adaptive, cap 8 ms | 1 | 2.3 ms | 5.8 ms | 0.50 ms | 1.6 % |
| adaptive, cap 8 ms | 10 | 2.4 ms | 5.3 ms | 0.54 ms | 3.0 % |
| adaptive, cap 8 ms | 100 | 2.4 ms | 5.5 ms | 0.56 ms | 16 % |
| adaptive, cap 8 ms, first request `"wait":1` | 10 | 2.7 ms | 5.6 ms | 0.17 ms | 3.0 % |

Interpreter and VM gave the same picture for 1 / 10 / 100. The blocking is gone; what is left
is a trade between latency (up to the cap) and processor time (a timer per waiting task). No
runtime change; a few lines in `hardware` and `anydoc`; nothing for `datascience` and `face`.
It goes against the runtime's own rule for pollers ("no short polling timers", `CLAUDE.md`).

### (b) A waker the native side signals **[reasoned, nothing built]**

`fogu:ffi` gains an event: a value a task waits on cooperatively, and one exported C function
`(token)` that any thread may call to open it. The library sends the token with the request;
the job's completion calls the function; the task wakes and fetches the result. It is the
mechanism the runtime already uses for its own I/O (`sched::Gate`, `Signal::wake`, `IoGuard`):
no value and no Fogu callback crosses a thread, only an integer.

- Latency: one wake-up of the interpreter thread. Processor time while waiting: none.
- Runtime: one object and one C entry in `ffi.rs`, a token table (slot and generation, so a late
  signal matches nothing). No scheduler change foreseen — to be proven, not assumed.
- Libraries: `hardware` and `anydoc` change on both sides; `datascience` and `face` need a job
  thread first. An external author calls one function once.
- Risks: a signal before the wait (must be remembered); a library that never signals (the wait
  needs a deadline); `--strict` and deadlock detection.

### (c) `fogu:ffi` runs a declared-blocking call off the interpreter thread **[reasoned, nothing built]**

`lib.func(…, { blocking: true })`: arguments converted on the interpreter thread, the C call
run through `rt::offload`, the task waits cooperatively.

- The widest reach: `datascience` and `face` become cooperative with one line and no native change.
- The runtime's blocking pool has 64 threads, shared with files, SSH, mail and others: 65 long
  device reads would starve them all. Long waits need a pool of their own.
- Risks: buffers and pointers read by another thread while tasks can change them; callbacks
  cannot run; the call lands on an arbitrary thread; the `str` result of these libraries lives
  in a thread-local and must be copied on that thread.

| | (a) poll | (b) waker | (c) blocking call |
|---|---|---|---|
| Runtime change | none | small, in `fogu:ffi` | in `fogu:ffi`, plus a pool decision |
| Interpreter blocked | no | no | no |
| Cost while waiting | a timer per task | none | a pool thread per call |
| Added latency | up to the cap (8 ms) | one wake-up | one thread hop |
| `datascience`, `face` | no gain | after a native change | one line |
| Lets a wait be cancelled later | only by the task itself | the runtime knows the event of an ended task | needs an interrupt function from the library |

## 3. Recommendation (a proposal; the decision is open)

**(b) as the target**: the only one that removes both costs and adds no thread, it reuses what
the runtime already does for its own I/O, and it gives the later cancellation question a clear
place. **(c) as a complement**, decided after (b) is measured, for the libraries that block
for a whole operation — with its own pool. **(a) only as a stopgap** if something must ship
before a runtime change: adaptive, cap 8 ms, first request `"wait":1`; fixed 1 ms polling is
rejected for its processor cost.

(b) and (c) add surface to `fogu:ffi`: under the rule of this phase that needs the need shown
by an application. The need here is measured (a program with 60 device waits answers every
0.7 s), but whether that is a real application's load is the owner's call.

To measure before and after, on a quiet machine, three engines, against the previous binary:
the table of §1 up to 1 000 waiters; write→read and quick-operation latency; idle processor,
threads, memory; the library's single-task throughput; an ffi call micro-benchmark; the fault
harness scenarios 3 to 5; Linux and Windows; a real device.

## 4. Open questions

1. Is new `fogu:ffi` surface acceptable in a maturation cycle, or does (a) ship first?
2. For (a): which cap (2 ms costs processor, 8 ms costs latency)?
3. One native thread per job, or one thread for many ports later (only (b) allows it)?
4. For (c): a pool of its own, and are buffer arguments refused or copied?
5. Are `datascience` and `face` part of this limitation or a separate one?
6. Does the event belong to the task or to the worker? It decides what cancellation can see.
