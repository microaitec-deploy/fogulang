# ledger — the validation application of FDE M1–M3

A small service built the way a program would be, not a test of one mechanism: movements of
accounts arrive over TCP, a dispatcher worker checks them and gives each to the shard of its
account, two shard workers commit them in batches to a SQLite file of their own, and the answers
go back — all over `sync.Channel`, every worker restarted by the `supervisor` library.

```sh
fogu install
FOGU_BIN=../../../target/release/fogu fogu run.fg              # 5 s on each engine, a crash every 0.5 s
fogu run.fg --engine=jit --seconds=1800 --rate=1000 --chaos=5 --sample=10
```

Every run prints its seed and keeps it in `out/<engine>/seed`. `--seed=N` draws the same crashes again (which
worker, which kind, the pauses between them: the `inject` lines of `service.log`) and the same movements; when
each one lands still depends on the machine, so two runs with one seed are the same plan, not the same run.

| file | |
|---|---|
| `main.fg` | the service: connections, what is in flight, supervision, `--chaos` (ends a random worker: an exit or a native panic) |
| `dispatcher.fg`, `shard.fg` | the workers |
| `load.fg` | the clients, in a process of their own; each account's client knows the balance its next answer must carry |
| `run.fg` | runs both on each engine and compares what the clients were told with what the files hold |

A run fails unless every movement is answered once with the right balance, the files hold
exactly what was answered, nothing is left or stuck, every crash was followed by a restart, and the
workers are gone at the end. `out/<engine>/` keeps the log, the files and `samples.csv` (queues,
restarts, memory and CPU over time).

| | exercised by |
|---|---|
| M1, tasks between calls | a shard's batches and its clean-up run in its own tasks while `stats`, `route` and `crash` are called |
| M2, messages and channels | every movement and answer; full queues hold the clients back |
| M3, `w.done` | each restart; what was in flight is sent again and applied once |

## What it taught

- **A worker that ended with a SQL transaction open could end the process** (0.8.11; fixed after it,
  `tests/spec/worker_end_transaction.fg`).
- **A send on a closed channel ends the task that sends, and cannot be handled.** A `sync.Channel`
  closes by itself when the worker at its other end is gone, so a peer's failure reaches whoever feeds
  it. Here each dispatcher has a feeding task of its own that may end (`feed` in `main.fg`). A send that
  can fail as a value is worth a design note.
- **A channel the program holds too does not close when its worker ends**: a sender in a third thread must be
  told (`gone` in `dispatcher.fg`).

## Results

| date | where | run | result |
|---|---|---|---|
| 2026-12-12 | macOS x86-64, 8 logical CPUs, in ordinary use (other programs busy) | published 0.8.11, 5 s on each engine, a crash every 0.5 s | all promises held: about 26 000 movements and 8–9 crashes an engine |
| 2026-12-12 | the same | published 0.8.11, 1 000/s, a crash every 5 s, JIT | **the process aborted within the first minute** (the transaction defect) |
| 2026-12-12 | the same | with the fix, 1 800 s, 1 000/s, a crash every 5 s, JIT | all promises held: 1 800 245 movements, 366 crashes, 366 restarts, 3 554 sent again, 1 110 answered twice and applied once; 17–20 MB from the first minutes to the end; CPU 119% of one core; ms p50 2.5, p99 81, p99.9 202, max 366 |
| 2026-12-12 | the same, while a release build and other tests ran | 0.8.12 (commit 402c23d, built here), **interpreter**, 1 800 s, 1 000/s, a crash every 5 s | all promises held: 1 800 238 movements, 349 crashes, 349 restarts, 2 991 sent again, 696 answered twice and applied once; peak 22 MB; CPU 110% of one core; ms p50 1.3, p99 66, p99.9 149, max 338 |
| 2026-12-12 | the same | 0.8.12 (the same build), **VM**, 1 800 s, 1 000/s, a crash every 5 s | all promises held: 1 800 263 movements, 372 crashes, 372 restarts, 3 640 sent again, 1 294 answered twice and applied once; peak 20 MB; CPU 109% of one core; ms p50 1.7, p99 75, p99.9 170, max 618 |

The latencies are not a reference: the machine was loaded, and pauses of the same kind appeared without any
crash and with SQLite's syncs off. **Not done:** native Linux, ARM64, a server of its own, a run of hours.
