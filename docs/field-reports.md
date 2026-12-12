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
| A call inside `x = x + f()` loses updates in HTTP handlers | GTFS-RT B5 | cause identified (the threaded server path starts handlers at calls); no fix, a decision first | see §3.1 |
| A task that computes stops the others for as long as it runs | FoguDB R4, FoguIAM L3c, GTFS-RT L1 | measured | the cooperative model as documented: a 156 ms computation pauses the others 156 ms (JIT), 3 641 ms on the interpreter. `sync.Worker` is the answer today |
| Two tasks that hand the turn to each other through a channel keep a third one out | FoguDB C2 (second report, 0.8.11, Windows 11) | not reproduced here | nine shapes on 0.8.12, macOS x86-64 (interpreter, JIT, VM) and Linux x86-64 (JIT): buffered and unbuffered channels, 200 000–300 000 rounds; a third task on a 1 ms timer, on a channel, yielding with `Fogu.sleep(0ms)`, reading a file, making an HTTP request. The third task always advanced (on a 1 ms timer: once a millisecond, longest pause 1–3 ms; one pause of 41 ms on a desktop in use). The report's own program (`inventario/vez.fg`) was not available; Windows was not tried. Open: is it Windows only, 0.8.11 only, or a shape not tried |
| `f()?.method()` does not open the `(value, error)` pair | GTFS-RT B9 | reproduced | `pair()?.k` gives `1`, `pair()?.has("k")` stops with `access '.has' not applicable to 'tuple'`; the same on the three engines; `(pair()?).has("k")` works. The application's second report found the rule (`inventario/par.fg`): `f()?.field` and `f()?["field"]` open the pair, no `f()?.method()` does, on maps, lists and text. In the code the rule exists for fields only: `?.` is the optional-access token, and `eval_opt_access` opens a tuple (the `?` of its error, then the field); the optional method call has no such case. Belongs to the semantic contract (errors); completing the rule is a proposal, not done |
| Loops over bytes cost 96 ns per byte | GTFS-RT L2 | not reproduced here | |
| Maps print in key order, not insertion order | GTFS-RT L8 | reproduced | documented behaviour (`CLAUDE.md`: map iteration is ordered); a limit, not a defect |

### 2.2 Standard library

| Item | From | Status | What was seen |
|---|---|---|---|
| An error after `begin()` keeps the connection for ever | FoguIAM L11, Parking 1 | cause identified, fix implemented; validation in progress | see §3.2 |
| `web.text(buffer)` sends the buffer's description | GTFS-RT B6 | reproduced | status 200 with the 29 characters `<buffer 4 bytes: 00 ff 80 0a>`; `web.bytes` sends the 4 bytes |
| A JSON integer beyond `int` is read as a float | Parking 6 | reproduced | `json.parse("9223372036854775808")` gives the float `9223372036854775808.0`, no error; three engines. Belongs to the semantic contract (numeric limits) |
| `text()` replaces invalid bytes silently | GTFS-RT L5 | reproduced | `bytes([255, 65]).text()` gives U+FFFD and `A`; no strict form |
| `fogu:protobuf` drops unknown fields | GTFS-RT B1 | reproduced (three engines, same output) | `08011007` decoded with a schema that knows field 1 only and encoded again gives `0801` |
| `fogu:protobuf` does not enforce `required` | GTFS-RT B2 | reproduced (three engines, same output) | a `proto2` message without its `required string id`: `encode` writes it, `decode` reads it, `validate` answers `true` |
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
| In `fogu test`, the second test's server does not answer | GTFS-RT B7 | reproduced | the first test passes, the second fails, on the three engines. Hypothesis from reading the code, not confirmed by a fix: `sched::shutdown()` after each test drops the HTTP request pump, and `http::start_pump` still says it runs |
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

Nothing was changed. Still to do before any proposal: a minimal test in the
repository; decide whether the concurrency contract allows a switch at a call or
this is a defect of the threaded path (`Host::before_call` has one use, this one);
measure what a server whose main program computes would lose if handlers started
only at waits.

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
