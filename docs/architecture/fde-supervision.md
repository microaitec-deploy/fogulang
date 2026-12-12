# FDE: the supervision library (experimental)

| | |
|---|---|
| **Status** | **Design.** Decisions of §8 taken on 2026-12-12 |
| **Part of** | `docs/architecture/fde.md`, M3 ("Supervision comes first as an experimental library on M3") |
| **Builds on** | M3 (`fde-m3.md`: `w.done`, discarding an ended worker's tasks), M2 (`fde-m2.md`: `sync.Channel`, the call queue) |
| **Where** | `../libs/supervisor`, a package written in Fogu; no change to the runtime |

## 1. Scope

A supervisor starts a list of workers, watches their ends through `w.done`, and restarts them by a strategy,
within a limit of restarts per interval. It is a library so that programs can show what supervision must do
before the runtime is asked to do any of it (`fde.md`: "What programs learn from the library decides whether
the runtime offers supervision").

In: the strategies one-for-one, one-for-all and rest-for-one; restart types per child; the restart limit; an
orderly stop; supervisors inside supervisors; what a restart does and does not do (§4); the measurements at 10,
100 and 1 000 workers that `fde.md` asks for (§6).

Out: supervising `fg` tasks (they share their thread's heap, so a restart could not discard their state);
dynamic children (added after the start); restarting a worker that does not end (a hang is not an end: the
program's own `timeout` decides that); any change to the runtime.

## 2. What exists

- `w.done` yields `{ reason, message, code }` once, then reads as closed. `reason` is `"closed"` (`w.close()` or
  the worker dropped), `"failed"` (native code panicked, or a task failed under `--strict`) or `"exited"`
  (`process.exit(code)` in the worker). A Fogu error in a call does not end the worker: it is the call's result.
- `w.close()` ends the worker after the call in progress; the calls already queued run first. There is no way
  to end a worker in the middle of a call.
- An ended worker's tasks are discarded, its memory is freed, the sockets they waited on are closed (M3, A.7).
- A `sync.Channel` is closed when every other thread that held it has ended (M2, E4).
- `select` has fixed cases: waiting on a number of `w.done` known only at run time needs a task per worker.
- A call cannot spread a list into arguments (`f(...xs)` is not Fogu).

## 3. Design

### 3.1 The surface

```fogu
import supervisor from "supervisor"
import sync from "fogu:sync"

const sup = supervisor.start([
    { name: "store", start: fn() { return sync.Worker("./store.fg") } },
    { name: "api", start: fn() { return sync.Worker("./api.fg") }, restart: "transient" },
], { strategy: "restForOne", intensity: 3, period: 5s })?

const [v, err] = sup.worker("store").call("get", "k")   // the worker running now
select {
    case end = <-sup.done: print("supervisor ended:", end.reason, end.message)
    case t = <-timeout(60s): sup.close()
}
```

- `supervisor.start(children, options?)` → `Supervisor` · error. Starts the children in order; if one fails to
  start, the ones already started are closed in reverse order and the error is returned.
- A child is a map: `name` (unique text), `start` (a function returning a child, or a child and an error) and
  `restart`: `"permanent"` (default: restarted whatever the end), `"transient"` (restarted when it failed or
  exited with a code other than 0) or `"temporary"` (never restarted).
- A *child* is any value with a `done` channel that yields `{ reason, message, code }` once and a `close()`
  method: a `sync.Worker`, or a `Supervisor` (§3.5).
- Options: `strategy` (`"oneForOne"` default, `"oneForAll"`, `"restForOne"`), `intensity` (3) and `period`
  (5 s): more than `intensity` restarts within `period` and the supervisor gives up; `shutdown` (5 s, §3.4);
  `onEvent` (a function given each event, for logs and tests).
- `Supervisor`: `worker(name)` (the child running now, nil while it is being restarted), `restarts` (how many so
  far), `children()` (a list of `{ name, running, restarts }`), `done` (a channel like `w.done`), `close()`.

No `sup.call(name, f, ...args)`: without spread it could only be written for a fixed number of arguments, and
a call through the supervisor would hide that the worker answering can change between two calls.

### 3.2 The loop

One `fg` task per running child waits on its `done` and sends `{ child, generation, end }` to the
supervisor's local `events` channel; one `fg` task, the supervisor's loop, receives from `events` and acts.
Everything is on the creator's thread, so the supervisor's state needs no lock. A generation number per child
drops the end of a child that was already replaced. A child the supervisor is closing itself is marked first,
so its end (`"closed"`) is expected and not treated as a failure.

### 3.3 Strategies

When a child ends and its restart type says it must be restarted:

- **oneForOne**: start that child again.
- **oneForAll**: close every other running child, in reverse order of the list, wait for each end (§3.4),
  then start all of them in order.
- **restForOne**: the same for the children after the one that ended in the list.

A child that ended and is not to be restarted (a temporary one, a transient one that ended normally, a child
closed by someone else's `w.close()`, which reads as `"closed"`) is left stopped; the others go on. A
restart counts once, whatever the number of children it restarts. A start that fails during a restart counts
as a failure of that child: it is retried, within the limit.

### 3.4 Stopping

Closing a child is `close()` and then waiting for its `done`, at most `shutdown`. A worker in the middle of a
long call does not end before the call returns, and nothing can end it sooner. After `shutdown` the supervisor
goes on without it: the old worker ends on its own after its call, and for that time the old and the new run
at once. The event says so (`"stuck"`). This is the library's finding for the runtime decision (§7).

`sup.close()` closes the children in reverse order, then `sup.done` yields `{ reason: "closed" }`. Giving up
(the limit) closes them the same way and yields `{ reason: "failed", message: "too many restarts: …" }`.

### 3.5 Trees

A `Supervisor` is a child: its `done` and `close()` have a worker's meaning. A supervisor that gives up ends
as `"failed"`, so its parent restarts it, which starts its children again. Every supervisor runs on its
creator's thread; the workers are threads.

## 4. What a restart does and does not do

- The old worker's state is gone: its heap is freed and its tasks are discarded (M3); the sockets its tasks
  waited on are closed (A.7).
- The new worker is a new thread made by `start`: it runs its program's top level again. Whatever it builds
  there (a listener, a ticker) is built again; `start` must be safe to run more than once.
- Calls in flight to the old worker get its error (`the worker stopped (…)`); they are not retried. Calls made
  through a reference kept from before get the same error: take `sup.worker(name)` for each call.
- A `sync.Channel` the old worker held is closed if no other thread holds it still (E4). A child that is given
  channels must be given them by its `start`, so the restarted worker gets new ones; channels shared with the
  children that keep running stay open.
- What the old worker did outside (a row written, a message published, a file half written) stays as it was: a
  restart is not a rollback. A call that was cut short may have done part of its work.

## 5. Acceptance tests (written before the code)

In `../libs/supervisor/tests`, run by `fogu tests/run.fg` against a given `fogu` (FOGU_BIN):

1. one-for-one: a child that fails (a panic through `FOGU_TEST_HOOKS`, or `process.exit(1)`) is restarted; its
   siblings keep their state (a counter they hold).
2. one-for-all: every child is restarted, in order, after the others were closed in reverse order.
3. rest-for-one: only the children after the one that ended are restarted.
4. Restart types: temporary is not restarted; transient is not restarted after `process.exit(0)` and is after a
   failure; permanent is restarted after an exit 0.
5. The limit: a child that fails at once every time makes the supervisor give up after `intensity` restarts;
   `sup.done` yields `"failed"`; no worker is left alive (`sync.testLiveWorkers`).
6. A start that fails at `supervisor.start`: the error is returned and the children already started are
   closed.
7. `sup.close()`: every child closed in reverse order, `sup.done` yields `"closed"` once; no worker left.
8. A tree: a supervisor child of a supervisor; the inner one gives up, the outer restarts it.
9. Shutdown: a child stuck in a long call is left after `shutdown`, with the `"stuck"` event.
10. A soak: random failures of children of each strategy for `FOGU_STRESS_SECONDS`, the counts of starts and
    ends must match, and the live-worker count returns to 0.

## 6. Measurements

On macOS x86-64 now, in the Linux VM; Linux hardware and ARM64 pending (`fde.md` D5). For 10, 100 and 1 000
children (one-for-one): the time to start the tree and to close it; the memory of the process after the start,
total and per child; the time from a child's failure to its replacement answering a call; the time of a
one-for-all restart of all of them; the CPU of a supervised tree at rest (watching must cost nothing between
events).

## 7. What this decides

The runtime-supervision decision that follows reads this library's results: whether the runtime needs to
offer supervision itself, or one primitive the library could not build. One is already visible in §3.4: a
worker cannot be ended in the middle of a call.

## 8. Decisions

Taken on 2026-12-12, as recommended when this note was written. Changing one is a change to this note first.

| | Question | Decision |
| --- | --- | --- |
| S1 | Where the library lives | `../libs/supervisor`, a package of Fogu code: no runtime change, and it is used as any program would |
| S2 | Names of the strategies and options | `oneForOne`, `oneForAll`, `restForOne`; `permanent`, `transient`, `temporary`; `intensity` and `period` (3 in 5 s by default, as Elixir's): the names Erlang/OTP gave these ideas, in Fogu's camel case |
| S3 | Waiting on a varying number of workers | One `fg` task per child forwarding its end to one local channel (§3.2): `select` has fixed cases |
| S4 | A child stuck in a call when it must be closed | Wait at most `shutdown` (5 s), then go on and report it (§3.4); no new runtime primitive in this library |
| S5 | `sup.call` | Not offered (§3.1) |
| S6 | Retrying calls cut by a restart | No: at most once; the caller sees the error (§4) |
