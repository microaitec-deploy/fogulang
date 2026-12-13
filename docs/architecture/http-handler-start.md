# Where a queued HTTP handler starts

Status: implemented in the working tree, 2026-12-12; the wording for the semantic contract
is a **proposal** ([`semantic-contract.md`](../semantic-contract.md), O-23). Measurements:
[`field-reports.md`](../field-reports.md) §3.1.

## The two server paths

- **Direct** (Linux by default, [`direct-http.md`](direct-http.md)): worker tasks of the
  interpreter thread read the request and call the handler inline. Not changed here.
- **Threaded** (Windows, macOS; Linux with TLS, static mounts, Socket.IO or
  `FOGU_HTTP=threads`): I/O threads read the request and queue it; the interpreter thread
  starts the handler, each in its own task.

## What it did

On the threaded path the queue was looked at in two places: by a pump task, which the
scheduler runs when the running task waits, and by `Host::before_call`, at **every call**
the interpreter made. A new task runs at once until it first waits, so a handler started
at a call ran *inside* that call, in the middle of whatever statement made it:

- `x = x + f()` on shared state lost updates (the left side was read before the call);
- a second request was answered before the first, which stayed held in its call; eight
  requests were answered in the reverse of the order they came, eight handlers open;
- the engines disagreed: compiled code (JIT, VM) makes calls that do not pass through
  `before_call`, so the same handler let another request in on the interpreter and not on
  the others;
- the two paths disagreed: the direct path never did any of this.

## What it does

A call is not a place where another task starts. `Host::before_call` only makes sure the
pump task exists (`http::at_call`); the handlers are started by the pump — when the running
task waits or ends — and by `Fogu.signal.wait`, in the order the requests were queued
(`http::serve_pending`). The pump gives its first turn back (`sched::yield_now`), so
starting it inside a call starts nothing else there.

Consequences, all measured:

- between two waits a handler is not interrupted, as any other task
  (`semantic-contract.md` §4.6 already said so for tasks);
- handlers that do not wait run one at a time, in the order they came; handlers that wait
  are open together, as before;
- a program whose running task computes for a long time without waiting holds the requests
  for that time (before: they were served at its calls). This is what the direct path
  always did. The way out is the same as for any other task: `sync.Worker`, or a wait.
- no time-based preemption is added or promised.

## What it does not change

The direct path; the queue (no limit was added: a request that waits longer than the
server's timeout still gets `504`); WebSocket and SSE; the scheduler's order of ready tasks.

## The pump and `sched::shutdown`

`fogu test` forgets every task after each test (`sched::shutdown`). The pump's "running"
flag stayed set, so a server started by a later test had no pump (field report B7); calls
hid part of it, because they served requests. With calls no longer serving, the flag had to
be right: it now holds the scheduler's epoch (`sched::epoch()`, a counter `shutdown`
advances), and a pump of an earlier epoch counts as not running. This is the one change
outside `fogu-std`: a thread-local counter, read when a pump is started.

On the direct path the second server of a test file still fails (its accept and worker
tasks are forgotten the same way); not changed here.

## Validation

`tests/spec/http_handler_start` (three engines): the seven forms, no handler started inside
another, computing handlers one at a time, waiting handlers together, a computing task
holds the request. Results per engine and platform: `field-reports.md` §3.1.
