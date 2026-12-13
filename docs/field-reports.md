# Field reports: what four applications found

Four applications written in Fogu reported bugs and limits on 2026-12-12. This page
keeps each report as a separate reference and groups every item by the layer that
answers for it, so that one defect is not fixed four times and a library gap is not
turned into a change of the language.

It follows `docs/maturation-post-0.8.11.md`: nothing here is presumed. Each item
says what was reproduced, where, and with which build. "Not reproduced here" means
nobody ran it on this side yet, not that the report is wrong.

## 1. The reports

| Application | What it is | Reported on | Tests of its own |
|---|---|---|---|
| FoguDB | distributed store over Scylla/CQL | 0.8.11, Windows 11 (two reports the same day; the second after it gained `fsync`) | 12, then 19, three engines |
| FoguIAM | OIDC service, PostgreSQL | 0.8.11, Windows 11 (two reports the same day) | 26, then 36, three engines |
| GTFS-RT | real-time transit feeds, Protobuf, workers | 0.8.11, Windows 11 | 14, three engines |
| Fogu Parking | HTTP, WebSocket, SQLite and PostgreSQL | 0.8.11, Windows 11 | 8, three engines |

None of the four ran on 0.8.12. The checks below ran on this side with the 0.8.12
code (macOS, and Linux x86-64 in a virtual machine where it says so), on the
interpreter, the JIT and the VM.

## 2. Items by layer

An item moves through five stages, and the tables name the one it reached, never
a bare "fixed":

1. **reproduced**: seen on this side, with a program kept as the test;
2. **cause identified**: the layer and the mechanism, shown by an experiment (a
   cause read in the code and not yet shown is a *hypothesis*);
3. **fix implemented**: in the working tree or a local commit;
4. **fix validated**: the full suite, the platforms it touches, its cost measured;
5. **fix published**: in a release.

**measured** is for a limit that is behaviour as documented; **not reproduced here**
means nobody ran it on this side.

### 2.1 Runtime and scheduler

| Item | From | Status | What was seen |
|---|---|---|---|
| A call inside `x = x + f()` loses updates in HTTP handlers | GTFS-RT B5 | fix implemented in the working tree (handlers start only where a task waits or ends); validated on macOS and Linux x86-64, three engines; not committed, not published, not validated on Windows | see §3.1 |
| A task that computes stops the others for as long as it runs | FoguDB R4, FoguIAM L3c, GTFS-RT L1 | measured | the cooperative model as documented: a 156 ms computation pauses the others 156 ms (JIT), 3 641 ms on the interpreter. `sync.Worker` is the answer today |
| Two tasks that hand the turn to each other through a channel keep a third one out | FoguDB C2 (second report, 0.8.11, Windows 11) | not reproduced here | nine shapes on 0.8.12, macOS x86-64 (interpreter, JIT, VM) and Linux x86-64 (JIT): buffered and unbuffered channels, 200 000–300 000 rounds; a third task on a 1 ms timer, on a channel, yielding with `Fogu.sleep(0ms)`, reading a file, making an HTTP request. The third task always advanced (on a 1 ms timer: once a millisecond, longest pause 1–3 ms; one pause of 41 ms on a desktop in use). The report's own program (`inventario/vez.fg`) was not available; Windows was not tried. Open: is it Windows only, 0.8.11 only, or a shape not tried |
| `f()?.method()` does not open the `(value, error)` pair | GTFS-RT B9 | reproduced | `pair()?.k` gives `1`, `pair()?.has("k")` stops with `access '.has' not applicable to 'tuple'`; the same on the three engines; `(pair()?).has("k")` works. The application's second report found the rule (`inventario/par.fg`): `f()?.field` and `f()?["field"]` open the pair, no `f()?.method()` does, on maps, lists and text. In the code the rule exists for fields only: `?.` is the optional-access token, and `eval_opt_access` opens a tuple (the `?` of its error, then the field); the optional method call has no such case. Belongs to the semantic contract (errors); completing the rule is a proposal, not done |
| Loops over bytes cost 96 ns per byte | GTFS-RT L2 | not reproduced here | |
| Maps print in key order, not insertion order | GTFS-RT L8 | reproduced | documented behaviour (`CLAUDE.md`: map iteration is ordered); a limit, not a defect |

### 2.2 Standard library

| Item | From | Status | What was seen |
|---|---|---|---|
| An error after `begin()` keeps the connection for ever | FoguIAM L11, Parking 1 | cause identified, fix implemented; validation in progress | see §3.2 |
| `web.text(buffer)` sends the buffer's description | GTFS-RT B6 | fix implemented, validated on macOS (three engines); not published | status 200 with the 29 characters `<buffer 4 bytes: 00 ff 80 0a>`; `web.bytes` sends the 4 bytes. Fix in the working tree: the buffer's bytes are the body, with the text content type (`http.text` too); test `web_text_buffer` |
| A JSON integer beyond `int` is read as a float | Parking 6 | reproduced | `json.parse("9223372036854775808")` gives the float `9223372036854775808.0`, no error; three engines. Belongs to the semantic contract (numeric limits) |
| `text()` replaces invalid bytes silently | GTFS-RT L5 | reproduced | `bytes([255, 65]).text()` gives U+FFFD and `A`; no strict form |
| `fogu:protobuf` drops unknown fields | GTFS-RT B1 | reproduced (three engines, same output); needs a decision | `08011007` decoded with a schema that knows field 1 only and encoded again gives `0801`. Not a plain fix: a decoded message is a map, which has no place for fields the schema does not know; keeping them needs a rule |
| `fogu:protobuf` does not enforce `required` | GTFS-RT B2 | fix implemented, validated on macOS (three engines); not published | a `proto2` message without its `required string id`: `encode` writes it, `decode` reads it, `validate` answers `true`. Fix in the working tree: `encode`, `validate`, `fromJson`, `decode` and `toJson` give an error value, also for a message inside another; test `protobuf_required` |
| `fogu:protobuf` damages large `uint64` | GTFS-RT B3 | reproduced (three engines, same output) | 9223372036854775809 is decoded as the float `9223372036854775808.0` and encoded as 9223372036854775808. The same question as the JSON integer below: what a number beyond `int` becomes |
| A float NaN changes on a round trip | GTFS-RT B4 | reproduced (three engines, same output) | the `float` bytes `0100807f` come back as `0000c07f` (the payload of the NaN is not kept) |
| A WebSocket client that never reads fills memory | Parking 2 | reproduced | 20 000 sends of 10 KB to a client that completed the handshake and never read (0.8.12, macOS, JIT): every `send` returned nil at once (the slowest under 1 ms), all 20 000 were accepted, memory went from 7 MB to 205 MB. No limit, no wait, no error. The policy (a limit in bytes; then wait, fail or close) is a decision; the case goes to the fault harness |
| `scylla.connect` to a server that accepts and stays silent | FoguDB R2 | measured | returns an error after 60 s; the longest pause of another task meanwhile was 128 ms. A refused port answers in 1 ms |
| Reading a 12 MB file with `readLines` pauses other tasks | FoguDB (blocking file operations, R13 area) | measured | 32–35 ms; `stream.write` 6–7 ms; `writeText` 8–11 ms; `readText` and `copy` at most 1 ms |
| `%2F` in a path answers 400 | FoguDB R8 | by design | `http.rs::canonical_path`: a segment never carries a separator |
| No `process.spawn` | FoguDB R6, Parking 8 | implemented at the author's request (working tree); validation in progress | `process.spawn` returns a `Process`: `pid`, `running`, `wait(timeout?)`, `stop(grace)`, `kill()`, and `stopped` to tell an end that was asked for from a crash. Test `tests/spec/process_spawn.fg`, same output on the three engines (macOS). Not yet run on Linux or Windows |
| No Unicode normalisation (L13); no URL encoding in the library (L14) | FoguIAM L13, L14 | library gaps, nothing to reproduce | L13 needs a decision first (which form, and what to do with passwords that exist). L14 is covered in the application by its own `params.fg`, which is about parameters, not a whole URL library |
| 3 000 token verifications in a row pause the other tasks | FoguIAM L3c | measured by the application | 127 ms in a row; 4 ms yielding every 50; 3 ms in a `sync.Worker`. The cooperative model as documented; no change asked |

### 2.3 Tools

| Item | From | Status | What was seen |
|---|---|---|---|
| `fogu test --timeout` does not stop a stuck test | GTFS-RT B8 | reproduced | a test waiting on a channel, with another task alive, was still running 14 s after a 2 s limit. The limit is checked in loops and calls (`Interpreter::set_deadline`); a parked task checks nothing |
| In `fogu test`, the second test's server does not answer | GTFS-RT B7 | threaded path: fix implemented in the working tree with B5's, validated on macOS and Linux (`FOGU_HTTP=threads`), not committed. Direct path (Linux default): still fails, cause read from the code, not instrumented | §3.3 |
| `fogu check` does not see a `const` that is later changed through another name | Parking | not reproduced here | `const` stays as it is (decision of 2026-12-12); a question for the checker |

### 2.4 Applications

Items the reports themselves place in the application (FoguDB F1–F10; the Parking
loop that tested only `nil` from `ws.next()`; `const park = parks[...]`) stay there.

## 3. What was investigated

### 3.1 Lost updates in HTTP handlers (B5)

4 000 requests, 40 at a time; each adds 1 to five counters in five ways.

| Where | `x + 1` | `x + len()` | `x + own()` | `x + json.parse()` | `n = f()` then `x + n` |
|---|---|---|---|---|---|
| macOS, interpreter | 4000 | 3556 | 3741 | 3668 | 4000 |
| macOS, JIT | 4000 | 3255 | 3754 | 3514 | 4000 |
| macOS, VM | 4000 | 3392 | 3827 | 3547 | 4000 |
| Linux x86-64, three engines | 4000 | 4000 | 4000 | 4000 | 4000 |
| Linux x86-64, `FOGU_HTTP=threads` | 4000 | 3085 | 3731 | 3370 | 4000 |

What the table shows: the engines agree, the two server paths do not.

A second experiment shows where the other request gets in. Each handler logs `A`
at its start, `F` inside the function it calls in `x = x + inside(id)`, and `B`
after the assignment (4 000 requests, 40 at a time, macOS):

| Engine | `x` | another request started between `A` and `F` | between `F` and `B` |
|---|---|---|---|
| interpreter | 2664 | 1793 | 0 |
| JIT | 2919 | 1400 | 0 |
| VM | 3110 | 1123 | 0 |

The switch is always at a call, before the called function's body runs, and never
after it. The same shape without HTTP (40 tasks woken by a channel, `y = y + one()`
4 000 times) loses nothing: `y` is 4000 on the three engines. This agrees with the
mechanism read in the code:

The application's second report separates seven forms (`inventario/somas.fg`, 0.8.11,
Windows). The same forms here, 4 000 rounds each, 0.8.12, macOS, JIT (the
interpreter and the VM agree on which forms lose):

| Form | in `fg` tasks | in HTTP requests |
|---|---|---|
| `x = x + 1` | 4000 | 4000 |
| `x = x + f()`, `f` returns 1 | 4000 | 3336 |
| `x += f()` | 4000 | 3590 |
| `x = f() + x` | 4000 | 4000 |
| `n = f()` then `x = x + n` | 4000 | 4000 |
| `x = x + f()`, `f` yields | 3961 | 1419 |
| the same under a `sync.Mutex` | 4000 | 4000 |

Losing updates when `f` yields is the cooperative model. Losing them when `f` does
not yield happens only in HTTP requests, and only when `x` is read before the
call: both reports and the mark experiment above say the same.

A server on the I/O threads (every server on Windows and
macOS; on Linux the ones with TLS, static mounts or Socket.IO) queues its requests,
and `Host::before_call` starts the queued handlers at **every call** the running code
makes. A new task runs at once, so the call in the middle of `x = x + f()` lets
another request read and write `x` after this one read it. The direct server of
Linux starts handlers only when a task waits, and loses nothing.

So the same program gives different results on different platforms. No engine
differs from another.

#### What starting handlers only at waits would cost

An experiment, not in the repository: a switch that keeps `Host::before_call` from
starting queued handlers, so that only the pump task starts them, when the running
code waits. With it the seven forms above give 4000 wherever `f` does not yield, on
the three engines, and the mark experiment finds no other request between `A` and
`B` (0 of 4 000).

The cost was measured with the client in another process (macOS x86-64, a desktop
under load: load average 41 at the start, 10 at the end; runs interleaved).

The main program only waits (`Fogu.signal.wait()`), 40 clients, 250 requests each,
median of 5 runs:

| Engine | Handlers start | Requests a second | p50 | p99 |
|---|---|---|---|---|
| JIT | at calls (today) | 21 444 | 1.57 ms | 4.91 ms |
| JIT | at waits | 24 632 | 1.54 ms | 2.98 ms |
| interpreter | at calls (today) | 9 371 | 0.34 ms | 11.57 ms |
| interpreter | at waits | 8 908 | 4.42 ms | 9.48 ms |
| VM | at calls (today) | 26 930 | 1.39 ms | 2.89 ms |
| VM | at waits | 23 514 | 1.52 ms | 4.41 ms |

No direction holds across the engines; on this machine the two are not told apart.

The main program computes in bursts and waits 1 ms between them, JIT, one client,
median of 3 runs:

| Burst | Handlers start | Requests a second | p50 | p99 |
|---|---|---|---|---|
| 10 ms | at calls (today) | 6 820 | 0.13 ms | 0.35 ms |
| 10 ms | at waits | 251 | 0.44 ms | 10.68 ms |
| 100 ms | at calls (today) | 5 565 | 0.15 ms | 0.40 ms |
| 100 ms | at waits | 23 | 0.53 ms | 100.94 ms |
| 1 000 ms | at calls (today) | 4 188 | 0.18 ms | 0.37 ms |
| 1 000 ms | at waits | 2 | 0.51 ms | 1 000.51 ms |

A request then waits for the end of the burst, as any other task does. That is the
whole cost, and it is what starting handlers at calls was made to avoid.

Linux already pays it. The same server and client on Linux x86-64 (virtual machine,
0.8.12 tree, nothing changed), one client:

| Burst | Server path | Requests a second | p50 |
|---|---|---|---|
| 100 ms | direct (the default) | 11 | 101.1 ms |
| 100 ms | `FOGU_HTTP=threads` | 1 328 | 0.67 ms |
| 1 000 ms | direct (the default) | 1 | 1 001.2 ms |
| 1 000 ms | `FOGU_HTTP=threads` | 1 225 | 0.78 ms |

So the two server paths differ twice over: the threaded one answers while the main
program computes and can lose updates in `x = x + f()`; the direct one does neither.
A program written on Windows or macOS and deployed on Linux changes in both ways
today.

The decision that remains is which of the two is the contract:

- handlers start only when the running code waits (what Linux does by default): the
  same on every platform, nothing lost without a yield; a main program that computes
  for long holds its requests, like any task, and `sync.Worker` is the way out;
- a call is a point where another request may start (what the threaded path does):
  it would have to hold on Linux too and be written in the contract, and
  `x = x + f()` on shared state would need a `sync.Mutex` everywhere.

Nothing was changed in the repository.

#### A handler that itself computes for a long time

Nothing was changed for this measurement (tree of `24192ac`). One handler computes for
about a second without waiting (the number of rounds is calibrated per engine); a client in
another process sends one request, and 200 ms later a second one. Three loop bodies:
arithmetic only, a call to a function of the program, a call to a native (`len`). The main
program waits in `Fogu.signal.wait()`. macOS x86-64 and Linux x86-64 (VM), one run per row.

Threaded path (macOS; Linux with `FOGU_HTTP=threads`), the same shape on the three engines:

| Loop body | Handler 2 starts | Handler 1 meanwhile | First request | Second request |
|---|---|---|---|---|
| arithmetic only | when handler 1 makes its first call after the loop (957–1 022 ms) | held in that call until handler 2 ends | 1 907–2 186 ms | 1 702–1 984 ms |
| calls a function | 200–204 ms, with handler 1 at 19–21% of its loop | does not advance (0%) until handler 2 ends | 1 920–2 077 ms | 936–1 039 ms |
| calls a native | 200–204 ms, with handler 1 at 19–21% | does not advance (0%) until handler 2 ends | 1 868–2 195 ms | 936–1 127 ms |

A request alone took 948–1 292 ms. So on this path a second handler starts *inside* the
first one, at the first call the first one makes; the first is not interrupted by time (a
loop without calls is never cut) and does not run again until the second ends or waits.
The later request is answered first, and the earlier one pays for both — even when its own
work was already done (first row).

Direct path (Linux by default), three engines: handler 2 always started after handler 1
ended (912–1 046 ms after it started); first request 913–1 047 ms, second 1 508–2 073 ms.
(One row, VM with the function loop, was calibrated to 0.4 s instead of 1 s; same order.)

Eight requests, one every 50 ms, each handler computing about 0.4 s with the function loop
(default engine):

| Path | Latency by order of arrival (ms) | Answered in order | Handlers open when each started |
|---|---|---|---|
| macOS (threaded) | 3184 2787 2391 1992 1596 1204 808 407 | 8 7 6 5 4 3 2 1 | 1 2 3 4 5 6 7 8 |
| Linux `FOGU_HTTP=threads` | 3299 2894 2484 2093 1615 1213 806 392 | 8 7 6 5 4 3 2 1 | 1 2 3 4 5 6 7 8 |
| Linux direct | 392 745 1320 1684 2027 2369 2718 3128 | 1 2 3 4 5 6 7 8 | 1 1 1 1 1 1 1 1 |

On macOS the interpreter and the VM gave the same order and depths (8 … 1; 1 … 8). The
total time is the same on both paths (one thread does all the work); what differs is who
waits: on the threaded path the last to arrive is the first served and the first to arrive
waits for everyone, with every earlier handler open at once.

Many requests at once (macOS x86-64, tree of `24192ac`, one run per row). A simpler
handler — a top-level function called in a loop, nothing else — and a client in another
process that sends every request at the same moment:

| Engine | Handler | Requests | Deepest stack of handlers | Answers | Latency min / median / max (ms) | Server memory |
|---|---|---|---|---|---|---|
| interpreter | ≈20 ms | 100 | 44 | 100 × 200 | 23 / 814 / 1 598 | 8 → 12 MB |
| interpreter | ≈20 ms | 1 000 | 39 | 1 000 × 200 | 23 / 9 110 / 17 988 | 8 → 12 MB |
| interpreter | ≈20 ms | 4 000 | 89–103 (two runs) | 3 938–3 939 × 200, 61–62 × `504 timeout` | 55 / 31 694 / 63 867 | 8 → 13 MB |
| JIT | ≈17 ms | 1 000 | 1 | 1 000 × 200 | 37 / 8 761 / 17 439 | 8 → 15 MB |
| VM | ≈17 ms | 300 | 1 | 300 × 200 | 39 / 3 099 / 5 264 | 8 → 15 MB |

- With this handler the engines do **not** agree: on the interpreter every call in the loop
  can start another handler (about a hundred open at once); on the JIT and the VM the loop
  was compiled, its calls start nothing, and one handler runs at a time. (In the measurement
  above the three engines agreed: that handler's loop wrote to a shared list.) So whether a
  call lets another request in depends today on what the engine compiled.
- The depth seen here was bounded by how fast the client's requests arrived, not by a limit
  of the server; no limit was looked for beyond 103.
- A request that waited more than about a minute got `504 timeout` from the server: that is
  the only bound on the queue seen in this test. Memory stayed flat at this size.

Not measured: Windows; a queue of more than 4 000 requests.

#### After the change (working tree, not committed)

Handlers start only where a task waits or ends
([`architecture/http-handler-start.md`](architecture/http-handler-start.md)). Same programs
as above, the build of the working tree against the build before it (tree of `e2fad89`).
macOS x86-64 and Linux x86-64 (VM); the machine was loaded during the macOS runs (load
average 10.8 at the start, 9.6 at the end; a Linux build ran in the VM).

Behaviour, threaded path, three engines (interpreter, JIT, VM) on both platforms:

| Check | Before | After |
|---|---|---|
| seven forms, 4 000 requests (macOS) | `x = x + f()` 3 336, `x += f()` 3 590 | 4 000 in every form where `f` does not wait; `f` waits: 1 196–1 537, with `sync.Mutex` 4 000 |
| two requests, handler computes ≈1 s | second starts inside the first (at 19–21%, or at its first call after the loop) | second starts after the first ended, in all nine rows of each platform |
| first / second latency, same case | 1 868–2 195 / 936–1 984 ms | macOS 986–1 165 / 1 741–2 004 ms; Linux threads 935–1 155 / 1 653–2 058 ms |
| eight requests, one every 50 ms | answered 8 … 1, handlers open 1 … 8 | answered 1 … 8, one open at a time (macOS three engines; Linux threads three engines) |
| 1 000 requests at once, interpreter, ≈20 ms handler | 39 handlers open at most | 1 |
| the same on JIT and VM | 1 | 1 |

(Two rows were calibrated short and are left out of the latency ranges: macOS, JIT with
the native loop, 0.5 s; Linux, interpreter with the arithmetic loop, 0.4 s. Same order.)
The three engines now give the same observable behaviour in these programs.

`tests/spec/http_handler_start`: same output on the three engines — macOS (24 runs), Linux
direct and Linux `FOGU_HTTP=threads`. On the build before the change it differs on every
engine (lost updates, 329–551 handlers started inside another, a handler started during the
calls of a computing task).

Throughput and latency, macOS, client in another process, 40 clients × 250 requests, the
main program waiting; five interleaved runs each (median of the five):

| Engine | Build | Requests per second | p50 | p99 | Worst request of the five runs |
|---|---|---|---|---|---|
| JIT | before | 17 296 | 1.94 ms | 6.04 ms | 69 ms |
| JIT | after | 18 987 | 1.96 ms | 4.46 ms | 14 ms |
| interpreter | before | 6 488 | 0.60 ms | 75.3 ms | 1 528 ms |
| interpreter | after | 6 486 | 5.92 ms | 10.3 ms | 90 ms |
| VM | before | 18 795 | 1.99 ms | 4.68 ms | 43 ms |
| VM | after | 19 105 | 1.93 ms | 4.18 ms | 80 ms |

No consistent difference in throughput on any engine. On the interpreter the *shape*
changes: before, the newest request was served first (a low median and a tail of up to
1.5 s); after, requests are served in order (a higher median, the tail gone).

The cost that was expected, measured again (JIT, one client, the main program computing in
bursts with 1 ms between them, three runs each):

| Burst | Build | Requests per second | p50 | p99 |
|---|---|---|---|---|
| 10 ms | before | 2 777–3 256 | 0.27–0.31 ms | 0.72–1.13 ms |
| 10 ms | after | 248–253 | 0.39–0.43 ms | 10.7–10.8 ms |
| 100 ms | before | 2 447–3 555 | 0.23–0.32 ms | 0.51–0.95 ms |
| 100 ms | after | 23–26 | 0.41–0.48 ms | 100.7–103.0 ms |

A request now waits for the burst to end, as on Linux's direct path.

Full suites with the change: macOS, 313 programs on three engines, only `sync_worker` fails
(known: CPU pinning is not supported on macOS), unit and CLI tests pass; Linux x86-64, 933
runs, 0 bad.

Not validated: Windows. Not measured: a queue of more than 4 000 requests.

### 3.2 A transaction left open by its task (L11, Parking 1)

Reproduced on the three engines with 0.8.12: two tasks fail after `begin()` on a
pool of two; the next query waits 30 s and returns `pool timed out while waiting
for an open connection`.

`fogu:sql` keeps the open transactions of a database by task. Nothing removed the
entry when the task ended without `commit()` or `rollback()`, so the connection
never went back to the pool. The pool and the scheduler did what they should; the
missing part was the end of the task.

Fix implemented (working tree, not committed): the scheduler runs what a task registered for its end (`sched::at_task_end`),
however the task ends, and `fogu:sql` registers the rollback. The connection goes
back to the pool, or is closed when the rollback fails. The direct HTTP server of
Linux serves many requests on one task and ends the scope after each handler
(`sched::end_task_scope`), so a request behaves the same on both server paths.
`fogu:orm` uses the same transactions and is covered.

The contract this sets: **a transaction belongs to the task that began it and is
rolled back when that task ends.** The task's own error is reported as before.

Test: `tests/spec/sql_tx_task_end.fg` (failed tasks, `?` errors, a task that forgets
to commit, an HTTP handler, a pool of one, the ORM). It fails on the released 0.8.12
with `pool timed out`.

Also run by hand against PostgreSQL 17, as FoguIAM reported it (pool of two, four
requests failing after `begin()`): the released 0.8.12 answers `pool timed out`
after 10 s; with the fix the next query answers at once and `pg_stat_activity`
shows no connection left `idle in transaction`, on the three engines (macOS).

Validated so far: the test on Linux x86-64 (virtual machine), same output on the
three engines, on the direct HTTP path and with `FOGU_HTTP=threads`; the whole of
`tests/spec` there with the change, 921 runs, none bad.

The full suite on macOS passes except `sync_worker`, which fails there without
this change too (one earlier run, under heavy load, had `worker_done` on the JIT
print its lines in another order; 25 runs of that test alone and a second run of
the suite gave the expected output).

Validation still open: Windows;
cancellation of a task in the middle of a statement.

The five cases of FoguIAM's second report (pool of two, three tasks a case, SQLite,
by hand, three engines, macOS): a task that fails after `begin()`, one that ends
without `commit()` or `rollback()`, one that gets an SQL error and does not roll
back, one that fails with `defer db.rollback()`, one that commits. After each, the
next query answers at once; only the committed rows are there. The report found
the first three holding the connection on 0.8.11.

A rollback that fails, by hand against PostgreSQL 17: the server ended the two
connections that held transactions (`pg_terminate_backend`) before their tasks
failed. Six queries afterwards answered at once, a new transaction committed, no
connection was left `idle in transaction`; three engines.

The cost for tasks that never open a transaction, against a build of the same
tree without the change (macOS x86-64, JIT, runs interleaved and alternating which
build goes first; a desktop in use, load average 8.8 at the start and 4.0 at the
end; the build with the change also carries `process.spawn`):

| Load | Build | Runs | Minimum | First quartile | Median | Third quartile | Maximum |
|---|---|---|---|---|---|---|---|
| 1 000 000 tasks that end at once | without | 40 | 363.3 ms | 396.0 | 453.1 | 513.8 | 828.9 |
| | with | 40 | 372.0 ms | 432.7 | 455.0 | 527.0 | 822.5 |
| 300 000 tasks that wait once | without | 24 | 1612.7 ms | 1685.4 | 1751.9 | 1862.1 | 2955.8 |
| | with | 24 | 1602.8 ms | 1665.2 | 1792.4 | 1921.6 | 2340.5 |

Between the build without and the build with the changes, the minimum of the load
of tasks that end at once differs by about 9 ns a task (8.7 ms in a million, 2.4%;
two earlier series of 12 and 15 runs gave +9 ms each); the median differs by 0.4%,
far inside the spread between runs. No consistent difference was seen for tasks
that wait. The measurement does not isolate the cost of this fix, because the
build with the changes also carries `process.spawn`. Where the difference comes
from is not explained; the check at a task's end is one load of a global counter.
The difference was accepted on 2026-12-12 as not blocking the fix.

### 3.3 The second server of a test file (B7)

Reproduced on the tree of `e2fad89` (0.8.12 plus the local commits), macOS x86-64, with
`FOGU_JIT=0`, the default and `FOGU_ENGINE=vm`. Four test files, three servers each, every
server on its own port; they differ in one thing only:

| File | What the test does | Result on the three engines |
|---|---|---|
| waits | starts a server, waits in `http.get` | first passes, second and third fail (`http.get` gives up after 3 s) |
| calls | the client is another task; the test task calls a function and waits 1 ms, in a loop | 3 of 3 pass |
| one | the three servers inside a single test | passes |
| closed | each test closes its server and waits 50 ms before it ends | 3 of 3 pass |

What this shows: the servers of the later tests are alive and their handlers run when the
program makes a call (`Host::before_call`), so only the serving *while every task waits* is
gone, and only across a test boundary. Closing the server lets the pump task end by itself,
which clears its "running" flag; a test that ends with a live server leaves the flag set
while `sched::shutdown()` (run after each test) forgets the pump task, so the next server
never starts another. That is the path the code describes (`http::start_pump`,
`http::serve_pending`); the flag itself was not instrumented.

On Linux x86-64 the waits file fails in the same way on the default (direct) path and with
`FOGU_HTTP=threads`. The direct path has no pump: its worker tasks are the likely
counterpart, read in the code and not tested separately.

Nothing was changed at that point. Later, the change of §3.1 (handlers start only where a
task waits) needed the pump's "running" flag to be right, and made it so: the flag holds
the scheduler's epoch, which `sched::shutdown()` advances. With it, in the working tree:
the four files pass on the three engines on macOS (waits 3 of 3), and waits and calls pass
on Linux with `FOGU_HTTP=threads`. That the fix works where the flag was the suspect
supports the mechanism; the flag was still not instrumented on the old build.

On Linux's direct path waits and calls fail the same way before and after the change (1 of
3 pass, both builds run side by side): not caused by it, not fixed by it. What a test leaves running
when it ends, in general, is the same question as B8.

**The direct path, later (2026-12-13).** Cause identified, fix implemented and validated on
Linux x86-64 (VM); not published.

- *Reproduced*, three runs per cell, the same every time, on the three engines: waits, calls
  and closed give 1 of 3 on the direct path and 3 of 3 with `FOGU_HTTP=threads`. (Closed passes
  on macOS, above; on Linux's direct path closing the server does not help.) A file whose first
  test starts a server and makes no request fails only at its third test: the failure begins
  after the first test in which a connection was accepted, not at "the second server".
- *Cause, confirmed by a system-call trace of a passing and a failing test*: in a failing test
  the new server accepts the connection and registers it, the kernel reports it readable, and
  no task is started and nothing reads it. The direct path starts a worker task only when its
  count of workers is zero (`http_direct.rs`, `accept_loop`); the count is per thread and only
  a worker's own exit lowers it; `sched::shutdown()`, run after each test, forgets the workers
  without running that exit. The count's value was not read on the old build (stripped
  binary): what was seen is the effect, and the count is the only condition in the code that
  gives it. The sweeper's "running" flag had the same fault, hidden by the first.
- *Fix*: `start_queued` compares the scheduler's epoch with the one the thread's state belongs
  to, only when a server is being started; if it changed, the counts and the flag are reset
  and the connections the forgotten tasks left between requests are closed. Nothing on the
  path of a request changed, and nothing in the scheduler.
- *Validated on Linux x86-64*, builds before and after side by side, three engines, three runs
  each: seven files (waits, calls, closed, one, the two "no request first" files and the new
  test's file with four servers) — before, every file with more than one test fails on the
  direct path; after, all pass on both paths. A silent client is dropped after `headerTimeout`
  by the second and third servers (before: still open after 3 s). Test:
  `test_command_serves_a_server_started_by_each_test` in `tests/cli.rs` (run on macOS, where it
  exercises the threaded path; on Linux its file was run by hand, `cargo test` is not run in
  the VM).
- *The rest on Linux x86-64 with the change*: `tests/spec`, 945 runs on the three engines,
  none bad. Requests per second on the direct path, the same client against the build before
  and after, six interleaved runs of 20 000 requests (40 tasks), default engine, in the VM:
  before 1 579–2 160 (median 1 685), after 1 651–2 348 (median 1 812). The runs vary more than
  the builds differ: no regression seen, and this is a check, not a benchmark (`bench/run_net.fg`
  was not run).
- *The first two versions of this fix were wrong, and the first was pushed (`5acfa7c`).* With
  them `fogu test` passed its tests on Linux and then aborted while the process ended
  (`thread local panicked on drop`, exit 134): the reset used the thread's tables before their
  first normal use, which changed the order they are destroyed in, and a connection still
  between requests is closed with a table that is already gone. It was missed because the
  validation above read the count of tests passed and not the exit status or stderr; the test
  in `tests/cli.rs` checks the status but had only run on macOS, where this path does not
  exist. The GitHub workflow caught it (Linux x64 and ARM64). The second version skipped the
  reset before the first server of a thread; an independent review of the code found the case
  it left (a server that never received a connection, then another), and a run confirmed it.
  The third does the reset in the order a normal program first uses those tables (the reactor,
  the table of connections, then the queues), and a connection's drop tolerates a table
  already destroyed.
- *The four builds side by side* on Linux x86-64: nine files, three engines, both paths, three
  runs each — 162 runs per build; a run is bad if a test fails, the exit status is not zero or
  stderr is not empty. Every bad run is on the direct path and the three runs of a cell always
  agree.

  | Build | Bad of 162 | Which |
  |---|---|---|
  | before the fix | 72 | eight files: tests fail (exit 1); the process ends normally |
  | first version (`5acfa7c`) | 63 | seven files: tests pass, then abort at exit (134) |
  | second version | 18 | the two files whose first test gets no request: tests pass, then abort at exit |
  | third version | 0 | — |

  This shows the fault fixed in the cases the matrix has; it does not show that no other
  life-cycle fault exists.
- *Not done, not resolved*: Windows (no direct path there). The third version was not run on
  macOS: the suite there ran with the second, and the two differ only in a file that is not
  compiled on macOS. A corner the review named and nothing tested: if the earlier server never
  reached the reactor (an `accept` failing for lack of descriptors) the reactor could still be
  first used after the queues; closing it needs a change in `reactor.rs`, which was left
  alone. Leaks older than this change, seen and not fixed: the listeners of earlier tests keep
  their ports until the process ends, and a connection a forgotten task was serving stays
  open until then. The other callers of `sched::shutdown()` were read by the review (the REPL
  can reach the same reset; an ended worker's thread cannot), not run.

### 3.4 A client that never reads: three ways of sending (Parking 2)

The same program sends 20 000 pieces of 10 KB (200 MB) to a client that connects and never
reads. Tree of `e2fad89`, default engine; macOS x86-64 and Linux x86-64 (VM).

| Way of sending | Pieces accepted | What the call does | Memory, macOS | Memory, Linux |
|---|---|---|---|---|
| `ws.send` (WebSocket) | 20 000 | returns `nil` at once, every time | 7 → 205 MB | 12 → 217 MB |
| `sse.send` (`web.sse`) | 20 000 | returns `nil` at once, every time | 7 → 246 MB | 13 → 257 MB |
| `stream.write` (`web.stream`) | 242–260 in 10–75 s (macOS), 371 in 20 s (Linux) | waits once about 1 MiB is queued | 7 → 10 MB | 13 → 22 MB |

- `web.stream` holds its memory: the writer waits, and the other tasks keep running (a task
  on a 10 ms timer ran 5 199 times in 75 s).
- It has no end either: after 75 s the writer was still waiting, with no error. A client
  that never reads again keeps that task, and what it holds, until the connection drops.
- WebSocket and SSE queue without limit, as `docs/analysis.md` already lists.

So the 1 MiB wait shows that holding the sender back works, and the endless wait shows that
a limit on memory does not by itself deal with a client that stopped reading: how long to
wait for it is a second question, which the HTTP stream does not answer today. No policy
was chosen and nothing was changed.

## 4. Patterns across the four

- **SQL resources**: two applications, one defect (§3.2).
- **Something stops the other tasks**: R4, L3c, L1 are the cooperative model; R2 and
  R13 are short pauses that were measured; B5 is different, a switch where none
  should be.
- **Data changed without notice**: B5 (shared state), B1 B3 B4 (Protobuf), Parking 6
  (JSON), B6 (HTTP body), L5 (text). Each has its own layer.
- **Tools**: B7 and B8 affect every project that tests servers or can hang.
- **Portability**: every report is from Windows 11; B5 shows a difference between
  platforms that no test of the repository catches.
