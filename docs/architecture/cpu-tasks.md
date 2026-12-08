# Investigation: tasks that compute (R4, P1.6 of 0.8.10)

Status: measured, not changed. A decision for a later version.

## The problem

`fg` tasks are cooperative (`runtime/sched.rs`): a task gives the thread back only when it waits
(I/O, a channel, a timer, `time.delay`). A task that computes without waiting keeps the thread for
the whole computation, and every other task of the program — a server's requests, a ticker, a
heartbeat — waits for it.

## Measurement (2026-12-06, macOS, Intel, 0.8.10 development build)

A task wants to run every 10 ms; the main task computes a loop of 30 million iterations
(`s = (s + i * 7) % 1000003`).

| engine | compute | ticker runs | worst lateness |
|---|---|---|---|
| JIT | 369 ms | 5 (before the loop) | 366 ms |
| VM | 2286 ms | 5 | 2278 ms |
| interpreter | 9987 ms | 5 | 9981 ms |

The same loop in chunks of one million iterations with `time.delay(0ms)` between them:

| engine | compute | ticker runs | worst lateness |
|---|---|---|---|
| JIT | 305 ms | 24 | 21 ms |
| VM | 233 ms | 21 | 28 ms |

The interpreter was not measured in chunks. The chunked VM run (233 ms) is not a tenfold speed-up
of the VM: under `--engine=vm` the chunked inner `for` is entered 30 times and is JIT-compiled from
one of its first entries (`--jit-debug`: `loop #2 compiled`), while the long loop is entered once
and the VM does not hand a loop that is already running to the JIT, so all of it runs in the VM.
That is a limit of its own (a long loop entered once is not compiled under the VM), noted here and
not changed. Only the lateness columns compare.

So: the lateness of every other task equals the length of the longest computation between two
waits. Yielding by hand works and costs nothing measurable here; nothing yields automatically.

## Options

1. **Document and keep** (today): long computations go to a `sync.Worker` (another thread: real
   parallelism, values copied) or yield with `time.delay(0ms)` in chunks. Zero cost, but it is the
   programmer's job, and a library that computes blocks its caller's server.
2. **A budget at loop back-edges and calls** in the interpreter and the VM: a counter decremented
   per iteration; at zero, `sched::yield_now()` if other tasks are ready. The JIT would need the
   same poll in compiled loops (a load, a decrement and a branch per iteration, which can stop
   Cranelift hoisting code out of the loop — the hot path the benchmarks measure). Must be measured
   against `bench/` before it is accepted (the fundamental rule: no regression).
3. **Preemption by signal or timer** (Go since 1.14): the scheduler interrupts a task at a safe
   point. Needs safe points in compiled code and in native calls; a large change to the scheduler,
   which `engineering-principles.md` protects (a design note, measurements, the full suite).

## Recommendation

Option 2, limited to the interpreter and the VM first (where a counter is cheap next to the
dispatch), measured on `bench/` with an A/A control; the JIT only if its loops show no regression.
Until then, option 1 is the rule, and the documentation of `fg` should say it plainly.

Questions the prototype must answer, each with a measurement:

- the budget: how many back-edges between checks, and is it reset after every yield (yes, or a
  task that just woke would yield at once);
- nested loops and recursion: the counter is per thread, decremented at every back-edge and every
  call, so depth does not matter;
- no other task ready: no yield at all (a load and a compare), so a program with one task pays only
  the counter;
- native calls: a long native function (a regex over megabytes, a large sort, `crypto` on a big
  buffer) cannot yield in the middle; list the slow ones and move them to `rt::offload`;
- the server case, not only the ticker: p99 and p99.9 latency of HTTP requests while a task
  computes, before and after;
- `bench/`: every program, with an A/A control, on the three engines.
