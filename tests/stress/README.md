# Stress suite

Programs that push one limit each, run on the three engines (interpreter, JIT,
bytecode VM):

| program | what it pushes |
| --- | --- |
| `recursion_deep` | 50 000 nested calls |
| `recursion_infinite` | unbounded recursion: must end with `stack overflow`, never a crash |
| `tasks_many` | 20 000 `fg` tasks alive at once |
| `channel_flood` | one million messages through a 16-slot channel, four producers |
| `collections_big` | a list of 3 million items, a map of 300 000 keys, a text of 20 MB |
| `structs_many` | one million struct instances created, linked and dropped |
| `errors_storm` | half a million errors propagated with `?` through three calls |
| `arithmetic_limits` | integer overflow in a function every engine has compiled |
| `channel_waiters` | 20 000 tasks blocked on one channel at once (senders, receivers, `select`): wake-ups stay linear |
| `closures_local` | 200 000 calls of a handler with local helpers and closures kept in its scope, then 10 000 calls each with a local list and map of 250, 260, 300 and 1000 items next to a helper: memory stays flat (the big ones grew by hundreds of MB before 0.8.10) |
| `worker_wakeups` | 8 workers whose own tasks finish off-thread work at random moments, called by 8 tasks for `FOGU_STRESS_SECONDS` (20 by default; minutes for an FDE acceptance run): a watchdog worker ends the process with `STALL` if the slowest task stops moving for 10 s (a lost wake-up) |
| `worker_lifecycle` | rounds of a worker called by 4 tasks and closed or dropped at a random moment (during a call, with calls queued, with its own tasks waiting on timers), 4 rounds at a time for `FOGU_STRESS_SECONDS`: every call must end exactly once, with its value or the "closed" error, and a watchdog ends the process with `STALL` if nothing ends for 10 s. Memory stays flat since FDE M3 frees the tasks an ended worker still had: 12–17 MB peak in 30 s (it grew about 65 KB per worker before, about 4.5 GB in 300 s) |
| `shared_channels` | 4 workers whose tasks take numbers from a `sync.Channel` and answer on another while 2 tasks of the program send, buffers drawn among 0, 1 and 64 each round, plus a worker holding a channel closed while it is waited on (the channel must end, not hang), for `FOGU_STRESS_SECONDS`: every round's sum must be right, and a watchdog ends the process with `STALL` after 10 s without progress (FDE M2) |
| `worker_ends` | 5 000 workers created and ended one after another (closed, dropped, called or not, with a function or a function literal the JIT compiled or not), each with a program of 50 functions: memory stays flat (about 420 MB were kept before 0.8.11) |
| `vm_context_ends` | 2 000 `fogu:vm` contexts created and dropped, each with 100 functions, a list and a function literal the JIT compiles: memory stays bounded (about 290 MB were kept before 0.8.11; about 10 KB a context of machine code is still left) |

`scopes_diff.py` is apart: a differential test of scope-end emptying (random programs, the same
output with `FOGU_SCOPES=load` and `FOGU_SCOPES=0`), to run after any change to `runtime/escape.rs`:
`python3 tests/stress/scopes_diff.py target/release/fogu 1 2000`.

`engines_diff.py` is apart too: a differential test of the engines (random deterministic programs —
numbers, strings, lists, maps, structs, closures, errors, `defer`, `match` — the same stdout, stderr
and exit code on the interpreter, the JIT, the VM and the VM without the JIT), to run after any change
to the JIT, FIR, the VM or the interpreter's semantics:
`python3 tests/stress/engines_diff.py target/release/fogu 1 2000`.

```bash
target/release/fogu tests/stress/run.fg          # all of them
target/release/fogu tests/stress/run.fg tasks    # the ones whose name has "tasks"
```

A program passes when it prints `<name>.out`, fails the way `<name>.err` says
(when there is one) and is never killed by a signal or by the 300 s limit. The
runner prints the wall time and the peak memory of each run (Linux,
`/usr/bin/time`).

## Results (0.8.1, 2026-11-16, Ryzen 7 5700U, WSL2)

Every program passes on the three engines. Peak memory: 10–14 MB for the
programs that only compute, 115 MB for 20 000 parked tasks (5.8 KB each),
190–220 MB for `collections_big`, 45 MB for `structs_many` (the million
instances are freed as each chain of 200 000 is dropped).

Known limit: `recursion_infinite` touches about 1 GB of stack before the
`stack overflow` error (the interpreter runs on a 1 GiB stack and the limit
is the stack itself). The error is clean, but on a machine with less free
memory than that the kernel may stop the process first.

Timing note: a single run is not a measurement. On WSL2 any process — Go and
Python binaries too — is occasionally kept off the CPU for about 3 s (1 run in
100 to 300); compare minimums of several runs.
