# Changelog

All notable changes to Fogu. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); before 1.0 there may
be incompatible changes (spec §75).

## [Unreleased]

Maturation, not features ([docs/maturation-post-0.8.11.md](docs/maturation-post-0.8.11.md)).

### Fixed

- **`fogu test` on Linux: only the servers of the first test that received a connection were served.** On the
  default (direct) HTTP path a server started by a later test of the same file accepted its connections and never
  read them: the worker tasks of the earlier test, forgotten when that test ended, were still counted, so none was
  started; the task that enforces the timeouts had the same fault. The direct path now starts again from nothing
  when the scheduler has forgotten its tasks, checked only when a server starts. Linux x86-64, three engines; the
  path of a request is unchanged ([docs/field-reports.md](docs/field-reports.md) §3.3). Test
  `test_command_serves_a_server_started_by_each_test`.
- **Two misleading texts of `fogu:ffi`.** A callback called from a thread that did not create it was reported as
  `a closed callback was called`; it now says so. A wrong argument named the type as `I32`, not the `i32` the program
  wrote. Messages only. Test `ffi_type_message`.
- **The test `worker_done` printed four lines in the order their tasks resumed** (it threw away the result of
  `sort()`), which is not fixed: about 2% of its runs on Linux failed, more under load. A defect of the test.
- **The line of a value refused by a return annotation was not the same on every engine.** `fn f(): int` returning
  a text, or an `int8` out of range: the text of the error was the same, but the interpreter (`--no-jit`) pointed at
  the line of the call, the VM at the `return`, the JIT at the `return` once it had compiled the function. All
  three now report the `return` statement. Found by the inventory for the semantic contract
  ([docs/semantic-contract.md](docs/semantic-contract.md), D-01). Tests `return_annotation_line`,
  `return_annotation_range`.
- **A task that ended with a SQL transaction open kept the connection for ever.** An error after `db.begin()` in an
  HTTP handler or an `fg` task (a `nil.field`, a `?`), or a task that returned without `commit()` / `rollback()`:
  the connection never went back to the pool, and with a pool of two, two such requests left every later statement
  waiting until `pool timed out while waiting for an open connection`. A transaction now belongs to the task that
  began it and is rolled back when that task ends; the connection goes back to the pool (it is closed if the
  rollback fails). `fogu:orm` is covered, and so is the direct HTTP server of Linux, where one task serves many
  requests. Reported by two applications ([docs/field-reports.md](docs/field-reports.md) §3.2). Test
  `sql_tx_task_end`.
- **`fogu:protobuf` wrote and read proto2 messages without their `required` fields.** `encode`, `validate` and
  `fromJson` accepted a map without a `required` field, and `decode` / `toJson` accepted such bytes. All five now
  give an error value (`protobuf: Item: the required field 'id' is missing`), also when the incomplete message is
  inside another (a field, a list, a map); `fogu:grpc` uses the same check, so an incomplete proto2 message is refused there too. proto3 is unchanged. A program that was writing incomplete messages without noticing now gets the error. Reported by an
  application ([docs/field-reports.md](docs/field-reports.md), B2). Test `protobuf_required`.
- **`web.text(buffer)` and `http.text(buffer)` sent the buffer's description.** The body was the text
  `<buffer 4 bytes: 00 ff 80 0a>`. The buffer's bytes are now the body, as they are, with the text content type.
  Reported by an application ([docs/field-reports.md](docs/field-reports.md), B6). Test `web_text_buffer`.
- **An HTTP handler could start in the middle of another task's statement** (Windows, macOS, and Linux servers
  with TLS, static mounts, Socket.IO or `FOGU_HTTP=threads`). A queued request's handler was started at any call
  the running code made, and ran inside that call: `x = x + f()` on shared state lost updates, a later request
  was answered before an earlier one (eight requests: the reverse of the order they came), and the three engines
  did not agree, since compiled code makes calls that started nothing. Handlers now start only when the running
  task waits or ends, in the order the requests came — what the direct server of Linux always did. **Behaviour
  change:** a program that computes for a long time without waiting now holds the requests for that time on these
  servers too (move the work to a `sync.Worker`, or wait). No limit on the queue was added. With it, in
  `fogu test`, the server of a second test in a file is served (it was not: the task that serves requests was
  forgotten with the first test's tasks); on Linux's direct server that case still fails. Reported by an
  application ([docs/field-reports.md](docs/field-reports.md) §3.1, B5 and B7;
  [docs/architecture/http-handler-start.md](docs/architecture/http-handler-start.md)). Test `http_handler_start`.
- **A worker that ended kept the files it had imported.** The functions of an imported file hold the file's scope
  and the scope holds them; at a worker's end only the scope of its own file was emptied. A worker whose program
  imported a file of 184 KB left 5.6 MB behind, on every engine: 100 such workers, 590 MB — and every restart
  made by a supervisor cost that much. The scopes of the imported files are now emptied when the worker ends
  (100 workers: 59 MB on macOS, 36 MB on Linux, and no growth after the first few). Found by the fault harness
  ([docs/architecture/fault-harness.md](docs/architecture/fault-harness.md) §3.2). Test `worker_module_memory`.

### Added

- **`process.spawn(cmd, args?, { cwd, env, stdout, stderr, hidden })`**: starts a program and returns at once with a
  `Process` (`process.run` returns when the program ends, so a program could not start a server and go on). `p.pid`,
  `p.running`, `p.code`, `p.signal`; `p.wait(timeout?)` waits for the end while the other tasks run; `p.stop(grace = 5s)`
  asks it to end (`SIGTERM`; on Windows it is ended at once) and kills it after the grace time; `p.kill()` ends it at
  once. `stopped` tells an end that was asked for from one that was not. `stdout` / `stderr` are `"inherit"`,
  `"null"` or `{ file: path }`. The program is not ended when the value is dropped or the Fogu program ends. Asked
  for by two applications ([docs/field-reports.md](docs/field-reports.md)). Test `process_spawn`.

- `tests/apps/ledger` ran 30 minutes on the interpreter and on the VM as it had on the JIT (1 000 movements a second,
  a crash every 5 s: 349 and 372 crashes, none lost, applied twice or wrong; macOS, a loaded machine).
- `.github/workflows/test.yml`: the tests, the contract cases and the generated programs on Linux x86-64, Linux
  ARM64 and macOS ARM64. `docs/architecture/fault-harness.md`: the design of the fault harness.
- `docs/maturation-post-0.8.11.md`: how the cycles after 0.8.11 are governed (levels of evidence per capability,
  exit criteria, order of work, gates before the next expansion).
- `docs/semantic-contract.md` and `tests/contract`: what a program does on each engine, observed case by case
  (211 cases on the interpreter, the JIT, the VM and the VM without the JIT) before any rule is written. Open
  questions O-01 to O-22 wait for a decision.

## [0.8.12] - 2026-12-12

A correction of 0.8.11, and the routes `fogu:web` and `fogu:http` lacked. **Programs that use `sync.Worker` with
`fogu:sql` should leave 0.8.11.**

FDE M1-M3 now have a first application under load (`tests/apps/ledger`: 1 800 245 movements and 366 injected crashes
in 30 minutes, none lost, applied twice or wrong; macOS, the JIT engine). Still pending: native Linux and ARM64
hardware, a long run on the other engines, a run of hours.

### Fixed

- **Closing a worker that had a SQL transaction open could end the whole process.** The connection went back to
  its pool outside the I/O runtime, which panics: `w.done` then read `failed` for a worker that was closed or had
  exited, and with the database in a variable of one of its tasks the panic came while that task's stack was
  unwound, which aborts (0.8.11, which frees the tasks of an ended worker). The same panic stopped a program that
  closed a database inside a transaction. Found by the validation application of FDE (`tests/apps/ledger`).

### Added

- **`web.router()`**: routes, middlewares and WebSockets of a file of their own, mounted with
  `app.use("/prefix", router)`, in an app or in another router. A prefix with a parameter refuses a router that has
  middlewares (their prefix is compared as text: they would never run).
- **`app.route`**: `(method, path, ...middlewares, handler)`, `({ method, path, handler, use })` or a map of paths.
- **`http.serve({ port, routes, fetch, websocket, error, development })`**: routes by path and method in a map,
  `req.params`, WebSockets as callbacks with topics (`server.upgrade`, `ws.subscribe`, `ws.publish`,
  `server.publish`), and imported HTML pages with the files they load. `development` shows saved files in the open
  page and prints the browser's console in the terminal. `http.serve(port, handler)` is unchanged.

## [0.8.11] - 2026-12-12

A cycle with three lines, each with its own milestones, acceptance tests and maturity criteria. A design
note comes before any architectural change; nothing below is a capability until it is recorded as one in
`docs/analysis.md`, which keeps four states apart: implemented, tested, measured, validated.

Where this release stands:

- **FDE, several cores on one machine: M1, M2 and M3 are implemented and tested** (the three engines, macOS and
  a Linux VM) **and measured provisionally** (macOS x86-64, a Linux VM). None is **validated**: no real
  application has used them under load yet. A worker's tasks run between calls (M1); values cross between
  workers as exact copies, and `sync.Channel` is shared by workers (M2); how a worker ended is a value, `w.done`,
  and an ended worker frees its tasks (M3).
- **Pending, on hardware this cycle did not have:** the measurements on native x86-64 Linux, on ARM64 Linux, and
  the SMT test with pinned threads (`taskset`). The numbers below are from macOS and a VM, and say so.
- **Supervision is a library, experimental and outside this release:** `../libs/supervisor` 0.1.0 (strategies,
  restart limits, trees), built on `w.done`. The runtime does not supervise (`docs/architecture/fde-supervision.md`
  §10, decision R1).
- **Out of scope:** ending a worker in the middle of a call (decision R2: it needs a design note of its own, a
  candidate for M4); M4 itself (a pool of workers); FNI, which has its design note (`docs/architecture/fni.md` §7)
  and no implementation.

### Added

- Design notes (no runtime change): `docs/architecture/fde.md` (Fogu Distributed Execution: the model, and
  the first distance — several cores on one machine — in four milestones), `docs/architecture/fni.md` §7
  (completing FNI from the ABI and memory rules: unions, bit-fields, aggregates by value, variadic functions,
  32-bit targets) and `docs/architecture/performance-0.8.11.md` (the baseline and what is tried).
- The VM against the default engine after the three pieces below (macOS x86-64, `docs/architecture/performance-0.8.11.md`):
  `parser` 0.47, `orders` 0.31, `wordfreq` 0.55 of the default engine's time; the kernels unchanged; peak memory the
  same (1 MB more on `orders` at one size only, already there in 0.8.10 and not a cost per order or call). The site's server
  gains nothing from the VM (its time is in native code); no memory cost was shown. The VM stays opt-in: Linux
  and the network benchmarks are not measured.
- **`sync.Channel(n)`** (FDE M2, `docs/architecture/fde-m2.md`): a channel that can be given to a worker — in a
  call, its result, a list or a map, another `sync.Channel` — and that every thread uses as a `chan(n)`: send,
  receive, `for v in ch`, `select`, `close`, `len`, a buffer of `n` (0: the send waits for its receiver). Values are
  copied; a full channel makes the sender wait (1 000 values of 1 MB through a `sync.Channel(4)`: 15 MB peak). A
  task waiting on one is not reported as a deadlock. When every other thread that held it has ended, it is closed.
  About 450 000 messages a second from a worker unbuffered, 1.3 million with a buffer of 64 (macOS x86-64,
  `bench/fde/channels.fg`). `tests/spec/shared_channel.fg`, `tests/stress/shared_channels.fg`.
- **`sync.Worker(…, { queue: n })`**: at most `n` calls wait for a worker (1 024 by default); a call beyond that
  waits for room, in the order the callers came. `w.queued` is how many wait, `w.queue` the limit. Before, the
  queue had no limit. `tests/spec/worker_queue.fg`.
- **`w.done`** on a `sync.Worker` (FDE M3, `docs/architecture/fde-m3.md`): a channel that yields once how
  the worker ended — `{ reason: "closed" | "failed" | "exited", message, code }` — and is then closed. It can be
  read in a `select` with other channels and `timeout`, and after the worker ended. A call waiting when the
  worker ends, or made after, gets an error that says how it ended (`the worker stopped (failed: …)`).
  `tests/spec/worker_done.fg`.
- `bench/profile.py`: the profile of one binary — wall time, CPU time and peak memory of every program of
  `bench/` on the JIT, the interpreter and the VM, next to Go — and `bench/baselines/`, where a cycle's
  starting point is kept.

### Changed

- `--engine=vm`: a loop inside a function the VM runs is offered to the loop JIT, as the tree-walker offers
  its own (a `while` at the JIT's threshold, a long `for` over a range, a list or a sized list). The VM lends
  the loop the registers it names and takes them back. A function with one long numeric loop that the function
  JIT refuses: 1 349 ms → 165 ms on the VM (macOS x86-64); no difference detected on the programs of `bench/`.
  The VM is still opt-in. `docs/architecture/vm-loop-jit.md`, `tests/spec/vm_loop_jit*.fg`, `bench/vm_hot.fg`,
  `bench/vm_short.fg`.
- `--engine=vm`: a function that contains a function literal is compiled (it ran whole on the tree-walker).
  The locals a literal reads live in the interpreter's own scopes, ended by the same functions, so a closure
  is the same value on every engine; the other locals stay in registers. Over `bench/`, `examples/`, the
  libraries and the site the VM now refuses 94 of 3 252 functions instead of 245 (`match` is 79 of them).
  **Coverage, not speed:** on a program built on callbacks (`bench/callbacks.fg`) 330.9 → 328.7 ms, ratio 0.993
  [0.886, 1.004]; no difference detected on the programs of `bench/` (a difference below about 3% is not
  excluded). macOS x86-64 only; the site's server on the VM is not measured yet.
  `docs/architecture/vm-closures.md`, `tests/spec/vm_closures.fg`.
- `--engine=vm`: `match` and conditional expressions (`c ? a : b`, which the parser writes as a `match`) are
  compiled; a function that had one ran whole on the tree-walker. The VM now refuses 16 of 3 252 functions over
  `bench/`, `examples/`, the libraries and the site (94 before). A program built on `match`
  (`bench/dispatch.fg`): 1 121.9 → 485.3 ms on `--engine=vm`, ratio 0.433 [0.411, 0.438] — the default engine
  takes 1 111 ms on it; no regression detected on the other programs. macOS x86-64 only. The VM is still
  opt-in. `docs/architecture/vm-match.md`, `tests/spec/vm_match.fg`.
- `bench/compare.fg` measures copies of the two binaries made at the same moment, and must be run by a third
  binary: on macOS a file just written started about 3 ms slower than an older one with the same bytes, and the
  binary running the script about 4 ms faster — enough to make two identical binaries differ by 24% on `startup`.
- **`sync.Worker`: the worker's own `fg` tasks keep running between calls** (FDE M1, `docs/architecture/fde.md`;
  **in validation**). The worker's thread runs its scheduler and a call arrives as a wake-up, so a ticker, a
  listener or a queue started by the worker goes on while nobody calls it (before, they paused until the next
  call). Calls still run one at a time, in order; `close` still ends the worker after the call in progress, and
  its remaining tasks are discarded. Each thread has its own wake signal: work a thread started off-thread wakes
  that thread alone, and an operation in flight on one thread no longer hides a deadlock on another. An 8-byte
  call takes 1.65 µs instead of 5.99 on macOS x86-64 and 1.78 instead of 49.6 on Linux (a VM); a call to an idle
  worker while three others compute, 2.5 to 9 times as many in the same time. Tested on macOS and Linux, the
  three engines, 300-second stress runs and ThreadSanitizer; measured on macOS and in a Linux VM only, where
  64 KB calls cost about 5% more on macOS (not in the VM; not explained yet). `docs/analysis.md` ("0.8.11 — FDE
  M1") keeps the four states apart. `tests/spec/sync_worker_tasks.fg`, `tests/stress/worker_wakeups.fg`,
  `tests/stress/worker_lifecycle.fg`, `bench/fde/`.

- **Inside a `sync.Worker`, `process.exit(n)`, a panic of native code and a task's error under `--strict` end
  the worker, not the process** (FDE M3, decisions Q1–Q3 of `docs/architecture/fde-m3.md`). `process.exit(n)`
  ends it as `exited` with code `n`; a panic during a call answers that call with "the worker panicked" and ends
  the worker as `failed` (it used to answer and go on); `--strict` ends it as `failed`. The creator learns it on
  `w.done` and decides; a program that relied on a worker ending the whole process must now do it there.
  `tests/stress/worker_lifecycle.fg` and `worker_wakeups.fg` changed their watchdogs accordingly.

- **`w.call`'s arguments and results are copied exactly, and faster** (FDE M2): no longer through JSON text. NaN,
  the infinities, `-0.0`, a tuple inside a list, a sized list (of its kind), a duration, a range and an error's cause
  arrive as they were sent (before: a tuple inside a list arrived as a list, a sized list as a list, and a duration
  or a range was refused). A call with 1 MB of text: 3.4 ms → 0.19 ms; 64 KB: 192 → 16 µs; a list of 2 000
  small maps: 1.77 → 1.34 ms (macOS x86-64, `bench/fde/calls.fg`). What cannot cross is refused as before, by
  type. `tests/spec/worker_messages.fg`.

### Fixed

- **A thread watching many workers' `w.done` slowed down with their number** (new in 0.8.11, M3): each waiting
  `w.done` was polled, under a lock, on every pass of the scheduler, so closing N workers one by one cost about
  N². Closing 1 000 workers in reverse order took 381 ms, now 54 ms; a supervisor of 1 000 children 566 → 63 ms
  (macOS). A worker that ends now writes to one inbox of the watching thread (`docs/architecture/fde-m3.md`
  §10.2).
- **A `sync.Worker` that ended with tasks still suspended never freed them**, present in 0.8.10 and before, and
  common since M1 (a worker's tasks live between calls): each kept its stack and, through it, the worker's
  globals. `tests/stress/worker_lifecycle.fg` grew about 65 KB per worker, 469–494 MB peak in 30 s; now 12–17 MB
  on the three engines (macOS). The worker's thread now drops the tasks it still has when it ends, which unwinds
  their stacks without running Fogu code, then frees its interpreter and its globals (FDE M3, §3.5). A task
  inside a `fogu:ffi` callback is unwound too: the C code that called back runs to its end, with each later
  callback returning 0 at once. A socket a dropped task waited on is closed too: its `accept` or read, running on
  the I/O runtime, is stopped (it kept the socket open forever). `tests/spec/worker_done.fg`,
  `tests/spec/worker_end_sockets.fg`.
- **`cron.every` measured its intervals on the wall clock**, present in 0.8.10 and before: setting the system clock
  back (NTP correcting a drift, a VM resuming) made `every` jobs late by that much, and forward ran them at once.
  Intervals are now measured on the monotonic clock; `cron.schedule` keeps following the calendar. On Linux and
  macOS the time the machine spends asleep no longer counts toward an interval: on waking, an `every` job waits the
  rest of its interval instead of running at once. An idle `tick()` still looks at no job. Unit test in
  `crates/fogu-std/src/native/base/cron.rs`.
- **A `sync.Worker` that ended left its program's globals in memory**, present in 0.8.10 and before: about
  31 KB per worker, plus about 1 KB per top-level function or closure of its program, whether it was closed or
  dropped. The program's functions and its globals hold each other; the worker's thread now breaks that cycle
  when it ends, as `fogu:vm` does for an ended context. 4 000 workers: 131 MB → 8 MB (macOS).
  `tests/stress/worker_ends.fg`. A worker that ends with tasks still suspended: the first entry of this section.
- **A worker or a `fogu:vm` context whose function the JIT had compiled was not freed when it ended:** the
  JIT kept the compiled function, and with it the whole program and its globals — about 92 KB per worker with
  a program of 50 functions (37 KB plus about 1 KB per top-level function), about 27 KB per context. The JIT
  now lets go of the functions of a scope that ends: 1 000 such workers, 92 MB → 4.9 MB (macOS). About 5 KB of
  machine code per worker and 10 KB per context is still left (`docs/analysis.md`). `tests/stress/worker_ends.fg`,
  `tests/spec/jit_vm_contexts.fg`.
- **The same, when the compiled function was a function literal** (one passed to `map`, say): the literal
  holds the scope of the call that made it, inside the program's globals, and kept them all — about 61 KB per
  worker with a program of a few functions, plus about 1 KB per top-level function; 146 KB per `fogu:vm`
  context. 9 KB and 6 KB after the fix (macOS, the machine code above). `tests/stress/worker_ends.fg`,
  `tests/stress/vm_context_ends.fg`.
- **A crash of the default engine, present in 0.8.9 and 0.8.10:** a function with a `match` in which one arm
  binds a name and another does not (`n if n > 0 => …` followed by `_ => …`) stopped the program with a panic
  in `crates/fogu-fir` (`index out of bounds`, `lower.rs`) when the JIT compiled it — at its third call with the
  default thresholds. `--no-jit` gave the right result. The arms were joined over the variables each one ended
  with, the arm's own binding included; they are now joined over the variables that outlive the arm.
  `tests/spec/fir_match_bind.fg`.
- **A crash of the JIT, present in 0.8.10 and before:** a loop that carries a variable of one type, which holds
  another type for a moment before a call (`b = x1` then `b = float(b) + f(x1)`, `b` a float around the loop), was
  compiled with a frame state that gave the variable the wrong type, and the process stopped with a panic in
  Cranelift (`isa/x64/inst/mod.rs`) — with the default thresholds once the loop ran long enough, with the JIT and
  with `--engine=vm`. `--no-jit` gave the right result. Such a loop now runs on the interpreter. Found by
  `tests/stress/engines_diff.py`; `tests/spec/jit_state_types.fg`.
- `tests/stress/run.fg` stopped at its first program since 0.8.10 (it changed a list held by a `const`).
- The FIR step verifier (`pass.effects`, run with `FOGU_FIR_CHECK=1` and by the spec suite) ordered the ops of
  merged blocks by the number of merges and the op id, which is not the order they run in when a block absorbs
  several in a row: a `for` over a range with a constant-condition `if` in its body was refused ("two ops whose
  effects conflict changed their order") although nothing had moved, and a step that really swapped two such
  ops would have been accepted. The order now comes from the merge records (pre-order). Only the check
  changed; compiled code is the same. `docs/architecture/fir-verify-effects.md`,
  `tests/spec/fir_const_if_loop.fg`.

## [0.8.10] - 2026-12-08

A consolidation release: the capabilities of 0.8.9 with clearer contracts, tested under failures, and a
record of what each one has proven (`docs/analysis.md`, "Maturity"). No new language feature beyond what
those contracts need.

### Added

- **`deepClone()`** on lists, maps and sized lists, and **`clone()`** on lists (`docs/architecture/copies.md`).
  `clone()` is one level: a new container of the same elements (an element of a `const` stays frozen).
  `deepClone()` copies every list, sized list, map, struct instance, buffer and tuple inside, shares nothing
  that can change, keeps shared references (a list reached twice is copied once) and cycles, and is never
  frozen, even when it copies a `const`. Functions, errors, channels and native objects are shared. Test
  `copies`.
- **`fs.writeAtomic(path, text | buffer, { sync }?)`**: replaces a file all or nothing — a temporary file in
  the same folder, synced, renamed over the file, the folder synced. Tested by killing the writer (`SIGKILL`,
  `tests/durability/crash.py`: 40 kills, 0 torn files) and by power cuts simulated with LazyFS
  (`tests/durability/lazyfs.sh`, Linux: 25 cuts, 0 torn; the same harness finds 25 torn files of 25 with
  `writeText` without `sync`). Test `fs_atomic`.
- **`FOGU_CONST_TRACE=1`**: the error of a write to a frozen value names the `const` that froze it
  (`cannot change a value held by a const (frozen by the const at lib.fg:12)`). Off, it costs nothing.
- `import x from "fogu:scylladb"` (or another near miss) suggests the module meant: `did you mean 'fogu:scylla'?`.

### Changed

- **`fogu check` (W0007) follows a `const` into other names**: `const t = xs[i]` and `for x in xs` over a
  const, `let m = cfg.clone()` (a write below its first level), `let c = mine.tags`, and `cfg.tags.push(…)`
  are reported before the program runs, with the copy to make instead. A name assigned again stops being
  part of the const.
- **`fogu:sql` pools ping a connection idle for more than a second before using it** (as pgx does), so a
  connection the server closed meanwhile (a restart, `pg_terminate_backend`, a proxy) is replaced instead of
  failing the next statement. A busy pool pays nothing. Measured (`tests/db/restart.sh`): across a real
  PostgreSQL restart, 20 tasks see failures only while the server is down (340 ms), then every statement
  succeeds; tests `tests/db/faults.fg` (a full pool waits `connectTimeout` and says so, a terminated
  connection, 50 tasks on 3 connections).
- **`fogu:scylla` no longer waits on the interpreter thread**: connecting, preparing a statement the first
  time and `use(keyspace)` run on the runtime while other tasks go on (statements already did). One name:
  `fogu:scylla`, the ScyllaDB client (CQL).
- `types.clone` is `deepClone`: it no longer shares sized lists and tuples with the original.
- `bench/compare.fg` keeps every run and the load before each round in `compare.json`, and reads the load on macOS;
  `bench/compare_stats.py` gives the ratio of medians with a bootstrap interval. `bench/p1/` has the measurements
  of this release (PostgreSQL for a long time, the idle-connection check, file I/O and RSA next to other tasks).
  The results, with their conditions, are in `docs/analysis.md` ("Maturity").
- `tests/stress/scopes_diff.py` declares its containers with `let`: since `const` became absolute (0.8.9) every
  generated program stopped at its first write and the differential test compared almost nothing.
- `bench/net/tcp_workers.fg` (the multi-core TCP server of `bench/run_net.fg`) kept its connections in a `const`
  map: since 0.8.9 its workers failed at the first connection and the load generator waited for ever. It uses
  `let`, and its timed mode reads the workers' results again.

### Fixed

- **A function with a local closure and a big local container leaked its whole scope on every call**
  (present in 0.8.9 and before; `docs/architecture/closure-cycles.md`). The walk that decides whether a
  scope's closures are garbage spent its budget of 256 values on everything it saw and gave up on the scope
  when it ran out, so a handler with a helper function and a list, map or struct of about 255 values or more
  was never freed: 132 MB after 5000 calls with a 1000-item list, 501 MB after 20 000. The budget now covers
  only the values inside containers, and what the walk does not reach counts as nothing, which can only keep
  a scope, never free one in use. The same handler stays at 9 MB; a 5-minute PostgreSQL load (20 tasks, 734 504
  statements) levels at 20.6 MB instead of growing from 21 to 62 MB in 10 minutes. Still kept: a scope whose
  own closure sits in a local container beyond the first 256 values walked — the runtime cannot prove nothing
  else refers to it. Tests `closures_big_scope`, `tests/stress/closures_local.fg`.
- **Libraries and tests written before absolute `const`**: a `const` that takes a value another object also
  holds (`const chip = bus.attach(…)`, `const vals = this.vals`) freezes that object's state. The libraries
  of `../libs` were converted with `FOGU_CONST_TRACE` (fpga 91, robotics 368, desktop 42 tests pass, as on
  0.8.8), and four real bugs `fogu check` now sees were fixed there (`fpga` simulator, the RS-485 example,
  `desktop`'s PE writer and update manifest). `tests/cli.rs` had one such program.
- `fogu doc` shows a path relative to the current folder when one of the two is a symbolic link (macOS's
  `/var` and `/private/var`).
- **`deepClone()` / `types.clone` on deep values inside a task**: the copy walks the value with a work list
  instead of recursion, so 100 000 nested levels are copied on a task's stack (the recursive copy overflowed
  it). Test `copies_graph` (cycles through maps, tuples and structs, closures, depth in a task). Known gap,
  older than this release: freeing a list nested about a million levels deep inside a task still overflows
  the task's stack.
- **`tls.selfSigned` / `security.selfSigned` certificates are accepted by macOS**: they now declare the
  `serverAuth` and `clientAuth` key usages; without them the macOS verifier refused them ("The extended key
  usage is not valid"), so `http.get` with `{ ca }` failed against a Fogu HTTPS server (0.8.8 too).
  `tests/spec/tls.fg` waits at most 10 s for its client task instead of forever.
- **An HTTP server's error answer is no longer lost to a reset** (plain servers on macOS and Windows; on Linux
  those with static mounts or Socket.IO, or under `FOGU_HTTP=threads` — the servers built on hyper): a request refused before it was read (431 for headers
  over `maxHeaderBytes`, 400) was answered and the socket closed with request bytes still unread, so the
  kernel sent a reset and the client often saw `Connection reset by peer` instead of the answer (0 of 9 runs
  of `http_serve.fg` got the 431 on 0.8.10 before the fix, 3 of 9 on 0.8.8). The server now closes such a
  connection as nginx and Go do: a FIN after the answer, then what the client still sends is read and
  dropped, for at most a second and a megabyte. A connection that ends normally pays nothing (9 of 9).


### Changed (incompatible)

- **`const` is absolute: the value it holds cannot be changed.** Until now `const` protected the name; `cfg.port = 1`
  and `xs.push(1)` ran (`fogu check` warned, W0007). Now a list, a map, a sized list or a struct instance taken by a
  `const` — or by `const [a, b] = …` — is frozen, with everything reachable from it: a write is the runtime error
  `cannot change a value held by a const`, through that name, through another name of the same value, or in a
  function that receives it; on the three engines (a compiled loop that would write to one is left to the
  interpreter, which reports it). Reads are unchanged, and a program without such writes pays nothing: freezing is
  a shared borrow of the container that is never returned, so the test is the one every write already made
  (`docs/architecture/const-freeze.md`). Declare with `let` what the program changes, or change a copy
  (`xs.slice(0)`, `m.clone()`). Cost: none for scalars and small values; binding a large value is one walk over it
  (`const back = json.parse(…)` of 50,000 rows: about 11% more CPU on `bench/records.fg`). Not frozen: native
  objects, buffers, functions (there `const` protects the name);
  loop variables and parameters are not `const` declarations. **To convert a project:** `fogu check` lists the
  writes it can see (W0007); the rest appear when the code runs. The repository's own tests, examples, benchmarks
  and embedded Fogu code were converted; a published library that changes a `const` must be republished.
- **`int("x")` and `float("x")` of a text that is not a number return an error value** instead of stopping the
  program: `const [n, err] = int(text)`, or `int(text)?`. Numbers, bools and numeric texts convert as before.
- **`sql.open` opens up to 10 connections for a PostgreSQL or MySQL server** (it was 1, so concurrent statements
  queued: ten statements of 200 ms took 2.1 s, now 0.2 s). SQLite stays at 1; `pool: 1` keeps the old behaviour.
  What made one connection the safe default is handled: a `BEGIN` / `START TRANSACTION` given to `run`, `exec`,
  `query` or `one` opens the task's transaction like `db.begin()` (the task keeps one connection until its
  `COMMIT` / `ROLLBACK`), and a session `SET` / `RESET` (MySQL's `USE`) outside a transaction runs on every
  connection of the pool and on those opened later. `fogu:orm`'s `create_client` follows.
- **PostgreSQL `json` and `jsonb` columns come back as Fogu values** (maps, lists), not as their text.

### Added

- **PostgreSQL types in `fogu:sql`** (`docs/architecture/postgres.md`): PostgreSQL now uses sqlx's own driver.
  Parameters are sent as the type the server expects for each `$n`, so a str goes into a `uuid`, `date`,
  `timestamptz`, `numeric`, `inet` or enum column and a list into a `text[]` without a cast in the SQL. Results
  are read by type: arrays as lists (any dimensions), `uuid` and `inet` as str, dates and times as ISO 8601 text,
  `interval` as an ISO 8601 duration, `numeric` as exact text, `money` as an int. Test `tests/db/postgres.fg`
  (`sh tests/db/run.sh` starts PostgreSQL in Docker).
- **HTTP/2** (`docs/architecture/http2.md`): an HTTPS server (`http.serve`, `app.listen` with `tls`) offers `h2`
  then `http/1.1` by ALPN and serves HTTP/2 connections with the same routes and limits; `fogu:http`'s client uses
  HTTP/2 with servers that offer it. `req.version` / `ctx.req.version` and `res.version` say which
  (`"HTTP/2"`, `"HTTP/1.1"`); over HTTP/2 `headers.host` is the request's authority. Plain HTTP stays HTTP/1.1.
  Test `http2_tls`.
- **`bench/sql/`**: the same PostgreSQL work in Fogu and in Python with psycopg 3 (point `SELECT`s, `INSERT`s with
  and without a transaction, 50,000 rows, concurrent statements).
- **Pointers, addresses and C structs in `fogu:ffi`** — the whole of FNI, Fogu Native Interoperability
  (`docs/architecture/fni.md`, `FOGU_VISION.md`). The type `*T` (`*i32`, `**u8`, `*void`) in the signatures of
  `lib.func` and `ffi.callback`: a `*T` result or callback argument is a `Pointer` (`nil` for NULL).
  `ffi.new(type, count)` / `ffi.free(p)`: typed, zeroed memory, every access checked against its size, an error
  after it is freed. `ffi.ptr(value, type)`: a pointer to a Buffer (checked, and it keeps the buffer alive) or to an
  address C gave (not checked). `ffi.addr(value)`: an address as an int. A `Pointer` has `address type null size`,
  `read write add cast string bytes equals`. `ffi.struct([[name, type], …])`: the layout C gives a struct (nested
  structs, `[type, n]` arrays, pointers), with `new read write get set ptr offset`. `ffi.read` / `ffi.write` /
  `ffi.string` / `ffi.bytes` are now bounds-checked on Buffers and on memory from `ffi.new`. The language itself
  still has no pointer type: raw memory exists only behind this module.
- **`fs.sync(path)`, `{ sync: true }` on `fs.writeText` / `writeBytes` / `append`, and `WriteStream.sync()`**: the
  data is on the disk (`fsync`) when the call returns — a file, or a folder (so a rename or a new file survives a
  power cut).
- **`jwt.sign` takes `typ`** (`{ typ: "at+jwt" }`, or `header: { typ }`; default `JWT`).
- **`sql.open` takes `connectTimeout`** (default 10 s).
- **A server can be closed**: `http.serve` and `app.listen` return a `Server` (`port`, `address`, `closed`);
  `server.close()` stops new connections, answers the requests in progress, ends idle keep-alive connections,
  frees the port, and the program ends when nothing else keeps it running. `app.close()` closes every server of the app. (Before, they returned `nil` and
  a server ran until the process ended.)

### Fixed

- `fogu:sql` no longer pings the server before each statement (sqlx's `test_before_acquire`, one round trip
  each): 5000 point `SELECT`s on PostgreSQL 12.2 s → 4.0 s (psycopg 3: 3.9 s; `docs/architecture/postgres.md`).

- **File I/O no longer stops the other tasks.** `fs.readText readLines readBytes writeText writeBytes append copy
  removeAll list glob sync` run on the blocking pool while the caller waits cooperatively: `fg` tasks, timers and
  servers go on during a slow read or an `fsync`. With no other task the call runs inline, as before.
- **RSA no longer stops the other tasks**: signing with a private key (`jwt.sign` with RS/PS/ES/EdDSA keys,
  `crypto.sign`) and `crypto.generateKeyPair("rsa")` run off the interpreter thread.
- **`jwt.verify` refuses a token with a `crit` header** (RFC 7515 §4.1.11: an extension the verifier does not
  understand must be rejected); `jwt.sign` refuses to write one.
- **`sql.open` refuses an option it does not know** (a misspelt `pool` was ignored), and **a database server that
  cannot be reached fails at once** with `cannot reach the database server at host:port` instead of after about 30 s.
- **A request header sent twice keeps both values** (joined with `, `, `Cookie` with `; `, RFC 9110 §5.3) instead of
  the last one replacing the others, on both HTTP servers. **`web.queryAll(ctx)`** gives every value of every query
  parameter (`ctx.query` keeps the last), so a protocol can refuse a parameter sent twice.
- **`req.form()` reads only a form**: an error value for a body that is not `application/x-www-form-urlencoded` or
  `multipart/form-data`, for an invalid percent-encoding (`%zz`, `%4`) and for bytes that are not UTF-8 once decoded.
- **`typeof(obj.missing)` on a native object is `"nil"`**, not `"fn"`: a name that is neither a field nor one of the
  methods the object lists reads as `nil` (calls are unchanged).
- **`fogu:web` answers 405 with `Allow`** when the path has routes for other methods (it was 404).
- **A response header that cannot be sent** (a line break in a value given to `web.redirect`, `ctx.set.headers`…)
  **is a 500 with a line on stderr**, not a 200 with an empty body.

- **`fogu build --compile` now gets the smaller runtimes it asks for.** It always chose a runtime with only the
  standard library areas the program imports (`core`, `network`, …), but the site never served those files (its
  list of downloads only knew the full executables): the download failed and every program got the full runtime.
  The site (now a Fogu program, `../server`) serves them, and releases publish two more per platform —
  `network` (`fogu:http`, `fogu:web`, `fogu:websocket`, `fogu:tls`…) and `database-network-rpc` (and `fogu:sql`,
  `fogu:redis`, `fogu:kv`, `fogu:grpc`…). A program gets the smallest that has every area it uses: a web service
  is 35 MB instead of 63 MB on linux-x64. The build says which runtime it used.

### Added

- **The VS Code extension knows the types of the `Fogu` object and of every `fogu:*` module**: completion, hover and
  parameter hints after `app.` (`const app = web.app()`), `db.` (`const [db, err] = sql.open(u)`), `ctx.req.`,
  `Fogu.signal.`, `web.app().get(…).` (`editors/vscode/CHANGELOG.md`).

## [0.8.8] - 2026-12-02

### Added

- **FIR, a prototype of the Fogu intermediate representation** (`crates/fogu-fir`, `docs/architecture/fir.md`,
  `fir-prototype.md`): one SSA representation for engines to read instead of each walking the AST. Step 0 only:
  a lowering, a verifier, four passes, a specialization to numbers and a reference evaluator checked against the
  interpreter.
- **The JIT compiles from FIR, and only from FIR.** Its own compiler from the AST is removed (`jit.rs`:
  5,252 → about 2,400 lines): the language is read from the AST once, and the JIT reads that representation.
  Same programs compiled, same results and errors, same speed. How it got there:
  with `FOGU_FIR=1` (the opt-in of the first steps) the JIT asks FIR first for numeric functions (lowered, specialized with range and condition
  facts, compiled with Cranelift); what FIR does not take is compiled as before. An opt-in: without the variable
  nothing changes. The spec suite passes with it on the three engines; fib(38) takes the same time either way.
  Hot loops of numbers (`while`, `for a..b`) go through FIR too: an op that fails in one hands the iteration
  back to the interpreter, which reports the error. So do loops over lists of numbers (`xs.len()`, `xs[i]`,
  `xs.push(n)`, `for x in list`): the element type is assumed and checked at every read.
  An op of a loop's body that fails for good (an overflow, a division by zero) now stops the loop at the op:
  the unit states, per op, what the loop's variables are there (a *frame state*, checked by the verifier and by
  the pass check), so a loop that prints or pushes before such an op is compiled too.
  A list in a compiled unit is only ever the program's own object in its slot (`object.identity`); a loop that
  reassigns a list variable is no longer taken (with `FOGU_FIR=1` it left the variable `nil`).
  Texts and maps go through FIR too: a text is an expression (literals, `+`, `str`, templates, the elements of
  a list of texts) built only where it is pushed, printed or used as a key; a map in a slot is read, written and
  measured with the JIT's own helpers. `FOGU_FIR_DEBUG=1` says why FIR did not take a unit.
  List and map literals pushed or stored in a loop (`xs.push([i, i])`, `m[k] = {…}`) too: a literal makes one
  object, so it is built at the one op that takes it (`value.linear`).
  Sized lists (`list<int>`, `list<u8>` …) too: read and walked in their compact storage, a push the kind may
  refuse checked. The spec suite now holds **parity** as a test (`tests/fir_parity.txt`): what the JIT still
  compiles from the AST when FIR is asked first, per program, may only shrink.
  Bit operators, `match`, `??`, the functions of `math`, `int` / `float`, sized conversions (`int8(x)` …), type
  annotations and natives with a typed entry (`time`, FFI) go through FIR.
  A unit FIR compiles calls the code of the other functions FIR compiles (compiled once, for the argument types,
  inlined by the JIT's rule); functions that call each other in a cycle are compiled together. Runs with a
  deadline (`fogu:vm` with `timeout`) go through FIR too.
- The spec suite's run with the JIT has FIR's verifier and pass check on: a unit that does not verify fails it.
- **`fogu build --build`, first version** (`docs/architecture/native-build.md` §7): the top-level functions whose
  every parameter is declared `int`, `float` or `bool` are compiled to machine code when the program is built — by
  the pipeline the JIT uses — and stored in the executable (`crates/fogu-fir/src/aot.rs`). At run time that code is
  used only for a function whose `fir.core` unit and facts have the same fingerprint as at build time; anything else
  runs as with `--compile`, which is unchanged. The build lists what was compiled ahead and why each other candidate
  was not. Limits of this version: the code is for the machine that builds (an executable for another `--target`
  carries none); loops, functions without declared types, cycles of calls, and functions that use a text, a typed
  native or a sized annotation are not stored; a stored function is still interpreted for its first calls.

### Fixed

- **`web.bytes(…)` answered with an empty body when the context's headers were set.** With `ctx.set.headers[…] = …`
  in a middleware or in the handler, a binary answer was rebuilt as a text one and its bytes were lost
  (`content-length: 0`); a buffer returned as it is, and `app.handler()`, were not affected. Found by the new site,
  whose pages are sent gzip-compressed behind a middleware that sets the security headers.
- **Windows installer (`install.ps1`) held back by antivirus.** The script downloaded the executable into the
  temporary folder under a random name and ran it from there, and compiled a small helper to announce the PATH
  change — what droppers do. It now downloads into the install folder under a name that is not a program's,
  checks the SHA-256 published with the release (`SHA256SUMS` on GitHub, `fogu.exe.sha256` on the site),
  compiles nothing, and when Windows refuses to run `fogu.exe` says why and what to do. New: `-NoPath`
  (`FOGU_NO_PATH=1`). `fogu.exe` itself is still not code-signed.

- **`fogu build --compile --runtime <an older runtime>` made an executable that did not start** (`corrupted bundle:
  trailing characters`): 0.8.7 writes the embedded files after the JSON of the bundle, which a runtime from before
  0.8.7 does not read — every `fogu desktop build` with the prebuilt hosts of the desktop library 0.7.0 (the window
  never opened). The bundle is now written the way the runtime it is appended to reads it: raw files for a runtime
  known to read them (0.8.7 on), base64 inside the JSON — which every runtime reads — for any other.
- `fogu build --compile` no longer bundles the `fogu.json` of a package's examples and tests
  (`fogu_modules/desktop/examples/01-counter/fogu.json`…): only the package's own `fogu.json` always goes in.

### Changed

- **A `const` is a constant: what it holds is not to be changed through it.** `fogu check` warns (W0007) about
  `cfg.port = 1`, `xs[0] = 1` and `xs.push(1)` when `cfg` and `xs` are declared with `const` — an assignment to a
  field or an element at any depth, and the methods that change a list (`push pop shift unshift insert remove
  clear`) or a map (`set remove clear`) when the name is known to hold one. The program still runs: this becomes
  an error in Fogu 0.9.0, so declare with `let` what the program changes. Checked by name, before the program
  runs (no cost at run time): another name of the same value (`let b = cfg`) can still change it, and a native
  object (a server, a `WaitGroup`, a database connection) is used as before.

## [0.8.7] - 2026-11-30

The language reads better — `defer`, `c ? a : b`, statements in an `if` value, `const v, err = f()` — and the
runtime is checked harder: stress tests with flat memory, a fuzz test of the front end, contracts of the CLI. Fogu is
presented as what it has become: a general-purpose programming language with its own runtime ("One language. From
software to hardware.", `FOGU_VISION.md`). No benchmark is slower than in 0.8.6 (measured against a build of 0.8.6
made in the same path, with an A/A control: every `bench/` program within the noise).

### Added

- **`defer`**, as Go's: `defer f(x)`, `defer obj.close()`, `defer wg.done()`, `defer { … }`. The function (or the
  method's receiver) and the arguments are evaluated at the `defer`; the call runs when the function returns — at
  its end, at a `return`, when `?` propagates an error or when a runtime error stops it — last deferred, first run.
  The first error wins (a deferred call's error is reported only when the body had none). `defer` outside a
  function is an error before the program runs. It is a contextual word: `defer(x)` and `const defer = 1` still
  work. A function without `defer` pays nothing (the parser wraps only bodies that have one); functions with
  `defer` run on the tree-walker (the JIT and the VM leave them).
- **Local data cycles are freed** (`docs/architecture/memory-scopes.md`, phase 2). A container a function makes
  and keeps to itself, when something of the function was stored in it — a page and its rows that point back at
  it, a doubly linked list, a graph — is emptied when its scope ends, so reference counting frees the cycle: no
  collector, no pause, nothing scanned. 200,000 calls of such a handler end with 12 MB instead of 349 MB
  (`bench/cycles.fg`) and run 1.05–1.25× faster; every other `bench/` program is within the noise of the build
  without it. The escape analysis that proves it (`fogu check --escape` shows
  `[emptied at the end of its scope]`) runs once a program has run for 100× what the analysis costs, so starting
  a program costs what it did (a 4,000-line file: 11.1 ms, as before). Everything else is allocated, counted and
  freed as before, and a program without such structures runs exactly as it did. `FOGU_SCOPES=0` turns it off;
  `FOGU_SCOPES=load` analyzes when a file is loaded. Limits: a container whose elements go to a callback
  (`rows.map(f)`), handed to another function, or stored through a loop variable is not proved local and is left
  to reference counting — the rule "break cycles in long-lived data" stays.
- **The conditional operator** `c ? a : b` (right-associative), the same value as `if c { a } else { b }`. A `?`
  followed on its line by `expr : expr` is the conditional; any other `?` keeps propagating errors (`f()?`,
  `f()? ? a : b`).
- **Statements in the branches of an `if` used as a value**: `const d = if c { const t = f(x); t * 2 } else { 0 }`.
  The last line of a branch is its value (a `match` there too); the statements run in a scope of their own, and a
  `return`, `break`, `continue` or `defer` that would leave the branch is a syntax error. A map literal is still a value there (`if c { { a: 1 } } else { {} }`): a `{` that starts a line of a branch is
  a map when it reads as an expression that ends the line or the branch, else a block.
- **`const v, err = f()`** (and `let a, b = …`, `const _, err = …`): the same destructuring as `const [v, err] = f()`,
  which keeps working.
- **`fogu check --escape`**: for each function, the lists, maps and structs it makes and whether each one is
  `scoped` (it never leaves the function, even when an outer scope of the function keeps it) or `shared`, with the
  reason and its line; `--json` gives the same as data. It is the analysis of phase 1 of
  `docs/architecture/memory-scopes.md` (`runtime/escape.rs`): it answers a question and changes nothing in how a
  program runs or manages memory — a program that is run does not call it. On every Fogu program of the project,
  13% of the containers made in functions are provably local today.
- **`fogu:cron`: `stop`, `start`, `restart`, `reset`**, for every job (`cron.stop()` … `cron.reset()`, `cron.running()`)
  and for one: `cron.every` and `cron.schedule` now return the job (they returned `nil`), with `job.stop()`,
  `job.start()`, `job.restart()`, `job.reset()`, `job.remove()` and the fields `name running runs removed`. `stop`
  keeps the jobs registered without running them; `start` resumes without making up the runs that were missed
  (each job waits its interval, or its next date, from now); `restart` starts every wait over from now; `reset`
  leaves a job as if it had just been registered (running, `runs` 0).
- Tests: `defer_stress.fg` (300,000 calls with `defer` — a call, a block that captures its scope, an early return,
  `?`, a method — and 5,000 `fg` tasks: memory stays flat, measured where `/proc` exists), `syntax_tour.fg`
  (`examples/basics.fg` on the three engines), `errors_ports.fg`, `cron_control.fg`.
- `spec/grammar.ebnf`: the grammar alone, generated from `docs/grammar.md`; `docs/fep.md`: the FEP process.
- **`fogu audit`**: every package of `fogu.lock` must be installed and its files must still hash to the lock's
  `integrity`; every dependency of fogu.json must be locked; the license each package declares is listed; `--json`.
  Exit code 1 on a problem. It checks integrity and licenses only, and says so: Fogu has no package registry, so
  there is no list of known vulnerabilities to consult.
- **`fogu doc [files] [-o file]`**: Markdown of what the files export — functions with the parameter types, defaults
  and return type written in the source, constants, structs (public fields and methods), interfaces — each with the
  `//` comment lines right above it. Nothing is run.
- `tests/fuzz.rs`: the front end (lexer, parser, resolver, escape analysis) on thousands of damaged copies of every
  program of the repository, reproducibly; it must answer whatever the text.
- `fogu:cron`: a `tick()` with nothing due costs one comparison whatever the number of jobs (it looked at every job);
  `cron_load.fg` (10,000 jobs and 100,000 ticks, 100,000 jobs made and removed with memory back, 1,000 jobs due
  together, a job slower than its interval: no overlap, missed runs skipped).
- **`fogu:stream` with `fogu:ai` and MCP.** The answer of `client.stream(req)` is a stream: `for piece in s`,
  `stream.from(s).map(f).pipe(dest)` (a WebSocket, a chan, a `web.stream()` response), `s.close()`, `s.error`;
  `take(n)` and `close()` drop the request to the provider. `mcp.notifications()` gives what an MCP server sends
  without being asked (progress, log messages) as a stream, and `callTool(name, args, { progress: true })` asks
  for the progress of a call there (they were discarded). A tool of an `ai.mcpServer` may return a stream — the
  answer of a model, a `fogu:stream`, a readable: it is read to its end and joined as the result, each piece sent
  as `notifications/progress` to a client that asked (stdio transport). `stream.is(v)`. `ai_streams.fg`.
- **The Docker Hub image** `microaitec/fogu` (`linux/amd64`, `linux/arm64`, `linux/arm/v7`): `docker/` builds it from the
  Linux executables of a GitHub release (`docker/fetch.sh` checks them against `SHA256SUMS`), and
  `.github/workflows/docker.yml` pushes `:<version>`, `:<major>.<minor>` and `:latest` after the release workflow of
  each `v*` tag, once the amd64 image has run a program. Needs the `DOCKERHUB_USERNAME` / `DOCKERHUB_TOKEN` secrets.
- Documentation: **Runtime architecture** (`/docs/architecture`), every part of the runtime in one diagram; `defer`,
  the conditional operator and statements in an `if` value in the language sections, the grammar, the guide and the
  skill; `docs/architecture/memory-scopes.md`, the design of memory without a collector (Rust's ownership with
  Goose's scopes): phase 1, the analysis, is `fogu check --escape`; the rest is research, not implemented.
- VS Code extension: `defer`, the conditional and `const v, err` (highlighting, completion, outline, snippets).

### Removed

- `docker/Dockerfile` that cross-built the runtimes: every GitHub release has the runtimes of all platforms, and
  `fogu build --compile --target` downloads the one it needs.

### Changed

- `fogu check --escape` is stricter in three places a differential test found (`tests/stress/scopes_diff.py`:
  random programs, the same output with and without emptying): a map that may hold a function under a method's
  name (`m[key] = v`, then `m.entries()`), a list stored in itself and given to a callback, and a store through a
  name that may be a value from outside (`let a = if c { p } else { mine }`). Containers they reach are now shared.
- Examples, tests, the guide, the reference and the site's tour use `const v, err = f()`, `defer` and `c ? a : b`
  where they read better (`tests/spec/tuples.fg` keeps the bracket form, which stays valid; the published
  libraries keep it too, so they run on released versions).
- `fogu fmt` keeps the space the author wrote before `?` and `:` (`c ? a : b` stays as it is; `f()?` and
  `{ a: 1 }` are unchanged).
- `fogu build --compile`: embedded files follow the bundle's JSON as raw bytes instead of base64
  (an embedded file costs its own size, and is no longer decoded at start). Executables built by
  earlier versions are still read.
- `fogu build --compile`: an embedded folder or glob leaves out what a program does not need to
  run — tests (`*.test.fg`, `tests/`, `test/`), examples, benchmarks, hidden files (`.git`,
  `.env`…), `node_modules`, `fogu_modules`, `target`, the output folder, the sources already
  bundled and fogu.json `"exclude"`. A file named exactly is always embedded. The build prints how
  many files were left out.
- Releases ship a "core" runtime per platform (`fogu-core`, `fogu-<platform>-core`,
  `fogu-core.exe`: no optional standard library area), which `fogu build --compile` downloads for
  a program that imports none of them — about a third of the full executable.

## [0.8.6] - 2026-11-27

Socket.IO across several servers and across lost connections, and the limits the FoguOne (an IoT
platform and an SSH-tunnel desktop app) and MicroAITec projects ran into.

### Added

- **`fogu:socketio` Redis adapter**: `socketio.server({ redis: "redis://host:6379", redisPrefix })`.
  Several servers (processes, machines) share rooms and broadcasts: `io.to(room).emit` on one
  reaches the sockets of all (socketioxide-redis 0.4, Redis 6+ over RESP3). It speaks
  socketioxide's protocol, not the one of the JavaScript `@socket.io/redis-adapter`. `io.adapter`
  is `"local"` or `"redis"`; a Redis that cannot be reached is an error value.
- **`fogu:socketio` connection state recovery**: `socketio.server({ recovery: true | {
  maxDisconnection = 2m, skipMiddlewares = true } })`, as the official servers'
  `connectionStateRecovery`. A client that lost its connection and comes back in time gets its
  rooms, its `socket.data` and the broadcasts it missed; `socket.recovered` is true. Works with the
  official JavaScript client (checked with socket.io-client 4.8) and with `socketio.connect`
  (`c.recovered`, `c.id`; the offset each broadcast carries as its last argument is not passed to
  a handler with fewer parameters). socketioxide is vendored (`vendor/socketioxide`, 0.18.9) with
  one change: the CONNECT packet carries the session's `pid`.
- TLS on the standalone servers: `io.listen(port, { tls: { cert, key } })` (HTTPS and `wss://`),
  `websocket.listen(port, { tls })` (`server.url` is `wss://…`), and `websocket.connect(url, { ca })`
  to trust a certificate of the server's own.
- `\u{...}` escapes in strings and templates (`"\u{FEFF}"`, `"\u{1F600}"`).
- `map.clone()`: a shallow copy.
- `fs.readBytes(path)` → buffer, `fs.writeBytes(path, data)`.
- `"exclude"` in a package's fogu.json: files and folders (`"build.fg"`, `"tools/"`, `"*.gen.fg"`)
  left out of `fogu build --compile`.
- `fogu:ssh` tunnels: `forward(port, host, hostPort, { bind })` / `reverse(…, { bind })` (the bind
  address), `t.pid()`, `t.bind`; `reverse(0, …)` reports the port the server allocated
  (`r.port`).
- `process.run(…, { hidden: true })` and `shell` commands: no console window on Windows (also when
  the parent has none, as a desktop app).

### Changed

- `fogu build --compile` no longer embeds a package's `tests/`, `examples/`, `bench/`, `docs/` and
  `*.test.fg` files, nor what its `"exclude"` lists, unless an import reaches them.
- socketioxide 0.18.9 and socketioxide-core 0.20 (engineioxide 0.17.9).

### Fixed

- `fogu:ssh` tunnels no longer outlive the program (however it ends: `process.exit`, an error, the
  window closed): Linux `PR_SET_PDEATHSIG`, a watcher on macOS, a Job Object on Windows; `close()`
  and dropping the tunnel stop it. They no longer hold the program's stdout (`fogu x.fg | head`
  ends).
- `s.forward()` returned a tunnel when the local port was taken (ssh died a second later): it now
  returns once the port accepts connections, or an error value with ssh's message. `forward` and
  `reverse` no longer stop the other tasks while ssh connects.
- `-o` option values with spaces were cut (a known-hosts file in "Application Support").
- The "method does not exist" errors of `Ssh` and `Tunnel` list the methods.
- Windows: `shell.which("npm")` and `shell.exec("npm …")` / `process.run("npm")` found the
  extension-less bash script (os error 193): PATHEXT extensions (`npm.cmd`) are tried first.
- Windows: each `process.run` of a desktop app flashed a console window.
- `process.setEnv` did not update `Fogu.env`.
- Temporary upload files of a test run were committed (`tests/spec/*.tmp/` is ignored now).

### Known gaps

- Socket.IO recovery gives the socket a new `socket.id` (Node keeps the old one); with the Redis
  adapter only the broadcasts of the same server are replayed.
- No cycle collector, by design: a map that refers back to its parent through another map is
  never freed — per-request data must not build such cycles.
- Unknown members of native objects give a bound method until it is called.

## [0.8.5] - 2026-11-27

The limits the Fogu Chat project ran into (a backend with Keycloak, PostgreSQL, Socket.IO, Redis and
S3), and gRPC streams.

### Added

- **`fogu:grpc` streams in both directions, message by message.** The handler of a
  client-streaming or bidirectional method gets its requests as a `GrpcStream` while they arrive
  (`for m in msgs`, `msgs.next()`, `stream.from(msgs)`, `msgs.toList()`), and can answer each one
  before the next; `c.stream(method)` without requests opens the call on the client: `send(msg)`,
  `end()`, and `next()` / `for` for the responses. A `GrpcStream` is a `fogu:stream` source,
  `pipe` sends a stream or a channel into a call (`stream.from(ch).pipe(s)`, `s.pipe(call)`), and
  a server-streaming handler may return a stream. Also:
  - `srv.use(fn(call))`: interceptors run before every handler; an error fails the call
    (`grpc.status("UNAUTHENTICATED", …)`).
  - Health checking: the server answers `grpc.health.v1.Health/Check` itself (`srv.health(service,
    status)`; `grpc.server(schema, { health: false })` turns it off).
  - Server reflection with `grpc.server(schema, { reflection: true })` (`grpc.reflection.v1` and
    v1alpha): `grpcurl list`, `describe` and calls work without the `.proto` (checked with grpcurl
    1.9: unary, bidirectional, health).
  - mTLS: `listen(port, { cert, key, clientCa })` asks clients for a certificate signed by
    `clientCa`; `grpc.connect(url, schema, { cert, key })` presents one.
  - `c.close()` closes the client (it did nothing): no new calls, the connection goes when the open
    ones end; `c.closed`.
- **Public-key signatures**: `crypto.sign(alg, privateKey, data)`, `crypto.verify(alg, publicKey,
  data, signature)` and `crypto.jwk(key, { kid, alg, use })` — RS256/384/512, PS256/384/512,
  ES256/384 and EdDSA, keys as PEM (public key, PKCS#1, certificate, PKCS#8) or JWK, computed by
  `ring` (already linked through rustls; constant-time signing). RSA keys under 2048 bits are
  refused.
- **`fogu:jwt` with public keys and OpenID Connect**: `jwt.sign` with a PEM private key (`keyid`
  → `kid`), `jwt.verify` / `jwt.middleware` with a PEM key, a JWK, a JWK set (the token's `kid`
  picks the key; `use: enc` keys are skipped), `jwt.jwks(url, { ttl, minRefresh })` (fetched on
  first use, after `ttl` and on key rotation, at most once per `minRefresh`; the old keys stay if a
  refresh fails) and `jwt.oidc(issuer)` (discovery; tokens must carry `iss: issuer`). The key
  decides the algorithms: a secret accepts only HS*, a public key only those of its type, `alg:
  none` never — an HS256 token made with the public key as its secret is refused. Fetching waits
  cooperatively, in `jwt.verify` and in the middleware (`fogu:web` now lets a native middleware
  wait). Tokens made by OpenSSL (RS256, PS256) verify; a native verification takes tens of
  microseconds (a pure-Fogu RS256 took ~47 ms on the interpreter's thread).
- **`fogu:sql` pools**: `sql.open(url, { pool: n })` opens up to `n` connections, so the statements
  of different tasks run at the same time. A transaction belongs to the task that began it, on a
  connection of its own: its statements run there, other tasks use the rest of the pool (with one
  connection they wait for the commit, as before). Each task may have its own transaction; fields
  `db.pool`, `db.inTransaction`. `create_client({ ..., pool })` in `fogu:orm` too.
- `fogu:s3`: multipart uploads (`createMultipartUpload`, `uploadPart`, `completeMultipartUpload`,
  `abortMultipartUpload`; `presign(key, { method: "PUT", uploadId, partNumber })` for a part), and
  `upload(path)` of a file bigger than `partSize` (16mb) goes in parts, one in memory at a time,
  aborted on failure. `get` / `getBytes` / `download` take `{ range }` (`[start, end]`, `[-n]`,
  `"bytes=…"`); `download` writes the body to the file as it arrives. `presign` signs a
  `contentType` (a PUT must send that type); `presignPost(key | { keyPrefix }, { maxSize,
  contentType, contentTypePrefix })` makes a browser upload form whose size, type and key S3
  itself enforces.
- `fogu:http` client: `formData` (multipart/form-data, the browser's name for `multipart`) and
  `protobuf: { schema, message, value }` bodies; `res.protobuf(schema, message)` and, on the server,
  `req.protobuf(schema, message)` decode one.
- Buffers cross a `sync.Worker` as their bytes and arrive as buffers (they arrived as lists of
  ints).
- **Request bodies to disk as they arrive**: `bodyToDisk: "1mb"` on `http.serve` / `app.listen`
  writes a bigger body to a temporary file while it is received (on the direct and the hyper
  server), up to `maxDiskBody` (2 GB), in `bodyDir`: a 200 MB upload kept the server at 26 MB.
  `req.stream()`, `req.save(path)` (moves the file), `req.form({ toDisk: dir })` (multipart read
  in 64 KiB blocks, file parts written to disk, `UploadedFile.path`), `req.spooled`,
  `req.bodyPath`. Off by default: the usual path is unchanged.
- Binary answers: `http.bytes(buffer, { status, headers, type })`, `web.bytes`, and a buffer
  returned by a handler (`application/octet-stream`).
- `fogu:socketio`: `io.use(fn(socket))` / `io.of(ns).use(fn)` handshake middlewares — an error
  refuses the socket and the client gets `connect_error` with its message (also the official
  JavaScript client) — and `socket.data`.
- **Language**: `if c { a } else { b }` as a value (one expression per branch, `else` required;
  the parser writes it as a `match`, so every engine runs it); computed map keys `{ [k]: v }`;
  `_` as a loop variable (`for k, _ in m`); `error(msg, { data })` and `e.data`.
- Packages: a local package may depend on another local one (paths relative to its folder), and
  `link:../folder` uses a library in place — edits show at the next run, without `fogu update`.
- **Cookies**: `web.setCookie(ctx, name, value, opts)` (`HttpOnly` and `SameSite=Lax` by default,
  `secret` signs the value with HMAC-SHA256), `web.clearCookie`, `web.cookies(ctx, { secret })`,
  `web.cookie` / `http.cookie` (a `Set-Cookie` line), `req.cookies`, `req.signedCookies(secret)`;
  several `Set-Cookie` lines in one answer on both servers (`headers: { "set-cookie": [a, b] }`).
- **`http.client({ baseUrl, cookies, headers, bearer, … })`**: a session with defaults, one
  connection pool and a cookie jar (RFC 6265: domain, path, expiry, `Secure`), kept across the
  redirects it follows; credentials are not sent to another host. Requests take
  `cookies: { name: value }`, and `cert` / `key` for servers that ask for a client certificate
  (mTLS, checked against `openssl s_server -Verify`).
- `fogu:image`: `open`, `decode`, `resize`, `thumbnail`, `blur`, `encode`, `save` run off the
  interpreter's thread when other tasks could run meanwhile (a server making thumbnails keeps
  answering).

### Changed

- **`fogu:orm` no longer stops the program during a query.** Each query ran with `block_on` on
  the interpreter's thread, so no other task (HTTP requests, Socket.IO, timers) moved meanwhile.
  A client's and a model's methods now run with no object borrowed and wait cooperatively: other
  tasks go on, and may call the same models. ORM transactions are per task, on their own
  connection; `createMany` runs in one (or in a savepoint of the open one).
- `fogu:scylla`: `execute`, `query` and `one` run on the shared runtime while other tasks go on (a
  statement with parameters is still prepared once, on the interpreter's thread).
- The handler of a client-streaming gRPC method gets a `GrpcStream` of its requests instead of a
  list: `for m in req` works as before, `req.toList()` gives the list.
- `store.getBytes` returns a buffer (it returned a list of ints).
- **`slice` keeps its bounds in range** (as Python and JavaScript do): `s.slice(0, 99)` on a short
  text gives the text, `xs.slice(-9, 1)` the first element. An index from outside — a request's
  `?limit=` — stopped the program ("index out of bounds").
- `f()?.field` where `f` returns `value, error` propagates the error as `?` does and reads the
  value's field (it was optional chaining on the tuple: "access not applicable to 'tuple'").
- A native `fogu:web` middleware may wait cooperatively (only `jwt.middleware` does; the others
  keep the direct call).

### Fixed

- `fogu:grpc`: the last `next()` of `c.stream(...)` could wait for ever (about 1 run in 20 of
  `tests/spec/grpc.fg`): the reading task woke the scheduler before it dropped its sender, so the
  end of the stream could arrive after the scheduler looked and went back to sleep. The sender
  goes first now. (Present in 0.8.3.)
- `crypto.fromBase64` reads text without its `=` padding in the standard alphabet too
  (`"aGVsbG8"` was "Invalid padding").
- `tests/spec/grpc.fg` timed its concurrency check with `clock()`, the wall clock, which can jump
  (it went backwards on WSL); it uses `time.monotonic()`.
- `fogu:sql` / `fogu:orm` on PostgreSQL: a `nil` parameter into a TEXT, BYTEA or BOOLEAN column
  failed with "incorrect binary data format in bind parameter" (the `Any` driver binds NULL as a
  BIGINT). A NULL parameter is written as `NULL` in the statement, the later placeholders
  renumbered (quoted text, names and comments untouched).
- `fogu:s3`: `put(key, buffer)` stored the buffer as JSON (6 bytes became 20); it stores the bytes.
- `fogu:s3`: requests that may carry a body send `Content-Length`, also when it is 0
  (`createBucket`, `DELETE`): servers that check every signed header (RustFS) refused a signed
  length that was not sent ("missing signed header: content-length").
- `fogu:sql`: `commit()` / `rollback()` with no transaction open in the task is an error value.

### Known gaps

- Socket.IO connection state recovery and a Redis adapter: socketioxide 0.18 has neither; the
  recovery of the official client needs the server's CONNECT packet to carry a session offset.
- A request body is still handed to the handler once it has arrived (on disk past `bodyToDisk`):
  a handler cannot start on the first bytes of an upload.
- Not checked against a live server here: PostgreSQL (the NULL rewriting is unit-tested), S3
  services (tested against an S3 stand-in that records the requests; the signatures against the
  AWS documentation's examples) and ScyllaDB.

## [0.8.4] - 2026-11-26

Closes the findings of the third test round on 0.8.3 (five release blockers first), with the
direct HTTP server below. No benchmark of `bench/` is slower than in 0.8.3.

### Security

- **`web.file` never reads outside what the program named** (U01, CWE-22). A path with a `..`
  component is refused, and `web.file(name, { root: "www" })` takes a name that comes from a
  request (a query, a header, a body): `..`, drive letters and NUL are refused, a leading `/`
  is dropped, dotfiles are hidden unless `dotfiles: true`, and what exists of the result must
  still be under the folder once symbolic links are followed. `fs.createReadStream(name,
  { root })` checks the same way. **Changed behaviour**: `web.file("../shared/x")` now needs
  `web.file("x", { root: "../shared" })`.
- **`UploadedFile.save` with a path of its own cannot climb** (U02, CWE-22/73):
  `save("uploads/" + file.filename)` with `filename="../victim/x"` is an error value instead of
  a file written outside the folder. The name `save("uploads/")` keeps also loses trailing dots
  and spaces (U05: `a.txt.` overwrote `a.txt` on Windows) and Windows device names get a `_`
  (U04: `NUL` discarded the upload in silence).
- **`web.cors({ credentials: true })` needs the origins listed** (SEC01, CWE-942 — a regression
  of 0.8.1, which echoed any `Origin` with `Access-Control-Allow-Credentials: true`). With `*`
  or no `origin` the middleware is refused when it is made; an origin that is not on the list
  gets neither header.
- **Connection errors never show the password** (SEC03, CWE-209/532): `sql.open`, `orm`,
  `surrealdb`, `redis`, `nats`, `mqtt` and `amqp` messages show `scheme://user:***@host` and
  `password=***`.
- `fogu:path`: `isInside(base, p)`, `safeJoin(base, name)` (an error value when the name leaves
  the folder) and `real(p)`; `fs.realpath(p)` (U03). `path.join` / `normalize` are lexical and
  were never a barrier.
- `html.fromMarkdown(text, { sanitize: true })` removes raw HTML that runs (`<script>`,
  `onerror=`, `javascript:` links), as the `| markdown` template filter already did (S03).
- `fogu build --lib`: the header and the build report list the `export fn` of the entry file
  when it has any (SEC02). The host stays trusted — it can evaluate any code — and must not
  pass a function name it received from outside to `fogu_call`.

### Fixed

- **A file `web.file` cannot serve is a 404**, not a 500: a handler that ends with its error
  (missing file, a dotfile under `{ root }`, a name that leaves the root) answers `404 not found`;
  the detail still goes to the log. Before, every such request was an `internal error`.
- **`Fogu.exit()` in a `fg` task while the program is in `Fogu.signal.wait()`** ended with an
  access violation on Windows (0xC0000005, N01) and — found by the soak test of 0.8.4, with an
  HTTP server and a request still running — aborted on Linux ("panic in a destructor during
  cleanup", exit code 134). `exit` ran the thread-local destructors of the calling thread while
  the scheduler and the servers still used that state. The process now ends right after
  `cleanup` and a flush of the output (`_exit` / `TerminateProcess`), with its own exit code.
- **`web.file` and static mounts honour `Range`** (RA02): `206` with `Content-Range`, `416`
  for a range outside the file, `If-Range`, and `Accept-Ranges`, `ETag` and `Last-Modified`
  on file answers — downloads resume and media can seek. Several ranges in one request get the
  whole file.
- **`sync.Worker`: what crosses is never degraded in silence** (R01). An error value returned
  by the worker (`return nil, error("…")`) arrives as an error with its message (it was the
  text `"<error>"`), NaN and infinity arrive as themselves (they were `nil`), and a function,
  a channel or a native object is an error of the call. Values that are plain JSON take the
  same path as before.
- `fogu fmt` keeps the lines that continue an expression one level in (T01): a line that starts
  with a binary operator or follows one that ends with it; a leading `+ b` keeps its space.
- `fogu check` (and every run, before the program starts): an annotated variable assigned a
  value known to be of another type is a type error (`let a: list<int>`, `a = "text"` — C04,
  B04; values of unknown type are still only checked where they were); `map<int, V>` is
  refused, map keys are `str` (C03); a `match` arm after a catch-all arm is warning W0006
  (T03, L12); `fs.nope` on a `fogu:*` module imported by name is an error of `fogu check`
  (T02); so are the obvious mistakes of L11 — `S()` without `new`, `new f()` of a function,
  `"s".foo()` / `[1].pushh()`, arguments to a struct without a constructor, too many arguments
  to a struct method, a literal where an interface is expected, a parameter default of the
  wrong type, a `char` of two characters and `module._private`.
- `Response.body` of a `web.file` answer read by the program (through `app.handler()` in a
  test) is the file's text, and `Response.bytes()` its bytes (RA03).
- `image.rotate` with an angle that is not finite is an error value, like `image.color` (S01).
- `fogu disasm` of a file with only top-level code says so instead of printing nothing (T05).

- **Earlier rounds, fixed now**:
  - `new geo.Point()`: `new` of a struct a module exports (B09).
  - **Changed behaviour**: an int under a float annotation is that float — parameters, return
    types and `let` (`fn area(w: float, h: float)` with `area(7, 2)` is `7.0`, it was `7`; B03).
    Code that relied on the int (`const n: int = scale(2)` with `fn scale(v: float)`) now gets a
    type error. The JIT leaves such a call to the interpreter (a `float` call keeps its compiled
    code).
  - Each value of an annotated variadic parameter is checked (`fn f(...xs: int)`; L20).
  - `let c: chan<int> = chan(8)` refuses to carry another type (§6); `chan<float>` takes ints.
  - A struct with a field and a method of the same name is a type error (B20); an error in a
    field's default value is reported at the field, not at the `struct` line (L13).
  - Octal literals `0o17` (L19); a float literal beyond the 64-bit range (`1e400`) is a lexical
    error instead of infinity.
  - A template inside an interpolation may hold a string with a backtick (§20).
  - **`fogu:vm` contexts no longer leak** (P07): a function defined in a context held the
    context's scope and the scope held it, so every context stayed in memory (200 000
    `runInNewContext` calls: 266 MB; now 13 MB). A context that ends frees what nothing outside
    can reach — a function it returned or left in the program's sandbox keeps working. The JIT's
    call counts no longer pass from a freed function to a new one at the same address.
  - `fogu:vm` and `fogu test --timeout`: a sleep does not outlast the timeout (M45, for
    `time.delay` / `time.sleep` / `Fogu.sleep`).
  - `process.run(cmd, args, { timeout })` kills the child when it runs longer (`timedOut: true`;
    B35).
  - `csv.stringify` writes rows of different lengths (F03); `xml.stringify` keeps mixed content
    (`<p>Hello <b>world</b>!</p>`) on one line (F02); `fs.readText` / `readLines` drop a UTF-8
    byte order mark (F13); a JSON error in a text of several lines gives the line and column
    (§21).
  - `path.dirname("/")` is `/`; `path.isAbsolute("/etc")` is true on Windows too (B28).
  - Windows: canonical paths are never shown or stored as `\\?\C:\…` (`Fogu.asset`, messages,
    `fogu.lock`; B22, §7, §16); timers have 1 ms resolution once the program sleeps (§8: 100 ×
    `time.delay(1ms)` took 1.5 s); `Fogu.env.PATH` works whatever case the shell used (§15).
  - `fogu add ./lib-1.0.tar.gz` installs a local archive (§10); a local package changed since it
    was locked says so and suggests `fogu update` (§17); `build --compile` reports the runtime
    it really used, and why a download failed (§13).
- **Security of earlier rounds**:
  - A str a handler returns that looks like HTML is sent with `X-Content-Type-Options: nosniff`
    (S09).
  - `security.isPrivate` / `inCidr` read the IPv4 forms the C library accepts (`127.1`,
    `2130706433`, `0x7f000001`, `0177.0.0.1`), so an SSRF check is not walked around (S13).
  - `zip.gunzip(data, { maxSize })` stops at 1 GiB unless told otherwise (S19); `zip.untar`
    refuses absolute entry names, as `zip.unzip` does.
  - A package archive with an absolute or `..` entry, or a link out of the package, is refused
    (S22).

### Added

- `web.securityHeaders({ frame, referrer, coop, csp, hsts })`: `nosniff`, `X-Frame-Options:
  DENY`, `Referrer-Policy`, `Cross-Origin-Opener-Policy` on every answer, and a
  Content-Security-Policy and HSTS when given (S16).
- `fogu test --timeout 30s` (or `FOGU_TEST_TIMEOUT`): a test or hook still running code after
  that fails with "timed out" and the next one runs (T04). Off by default: a deadline is
  checked in every loop and call.
- `json.stringify(v, { strict: true })`: NaN, infinity and values JSON has no form for are an
  error value instead of `null` / `"<fn>"` (S02).
- `maxBody` and `maxHeaderBytes` take a size written out (`"10mb"`, `"512kb"`) as well as a
  number of bytes (N02).
- **`fogu:ws`**, the short name of `fogu:websocket`, and WebSockets as streams: `for m in ws`
  (every message until it closes), `for conn in server` (every client), `stream.from(ws)`, and
  `s.pipe(dest, { end })` on any stream — into a chan, a WebSocket or a writable, closing it at
  the end unless `end: false` — so a channel goes into a socket with `stream.from(ch).pipe(ws)`
  and a socket into a channel with `stream.from(ws).pipe(ch)`. `ws.upgrade(req, (ws, req) => …)`
  answers a WebSocket upgrade from an `http.serve` handler, as `app.ws` does in `fogu:web` (both
  run the same code, on the direct and the hyper server).
### Not changed, and why

- Recursion depth (C01): the JIT compiles `1 + depth(n - 1)` into a loop, so it has no depth to
  count, while the tree-walker is bound by its stack. Counting calls in compiled code would
  slow every call; the limit is a resource limit, documented in `docs/jit.md`.
- `int8(200)` wraps (R02): conversions follow Go, annotations check the range.
- `math.floor(NaN)`, `int(NaN)`, `time.sleep(NaN)` stop the program (S01): they are arithmetic
  and argument errors, like division by zero, and compiled code raises the same error.
- `typeof(obj.name)` of a native object is `"fn"` for any name (RA01): several objects answer
  methods they do not list (`redis` commands, `orm` models).
- `9007199254740993 == 9007199254740992.0` is true (L17): int and float compare as floats in
  every engine; an exact mixed comparison would add work to compiled numeric code.
- FFI arguments wider than the C type are converted as C converts them (§13), and `ffi.read`
  trusts the size it is given (S21): FFI is unsafe by nature, compiled calls pass integers as
  they are.
- `export let` is a copy taken when the module ends (B08), `embed` copies the embedded
  struct's fields (B07), struct field annotations are documentation (B05): each needs a change
  of the module or struct representation, left for a design note.

### Changed

- **`fogu:http` / `fogu:web` servers run on the interpreter's own thread** (Linux; plain HTTP
  without static mounts or Socket.IO — `native/network/http_direct.rs`,
  `docs/architecture/direct-http.md`). A connection between requests holds no task: the thread's
  `epoll` reactor says which ones have something to read (`reactor::notify_readable`) and a few
  worker tasks serve them — parse (`httparse`), call the handler inline, write the answer; one
  `recv` and one `send` per request, nothing crosses threads. Timeouts are enforced by one
  sweeper task per thread instead of a timer per request. TLS, static mounts, Socket.IO and the
  other systems keep the previous server; `FOGU_HTTP=threads` keeps it everywhere.
  - Measured against 0.8.3 (`bench/net/http.fg`, one interpreter, interleaved): 9.2k req/s on
    one connection (was 2.4k; Go 3.7k), 56–59k on 64 (was 39–40k), 46–50k on 256 (was 35–37k),
    36–41k on 1024 (was 32–33k), with 2.9 CPU s instead of 10.4. Memory with 1024 keep-alive
    connections: 16–18 MB instead of 95.
  - Known gap: `http.serve` with a trivial handler at 256 connections is 8–18% behind 0.8.3
    (one core against its I/O threads). Use a server per `sync.Worker` (below).
  - Stricter parsing: a request with both `Content-Length` and `Transfer-Encoding`, conflicting
    or non-numeric lengths, or a transfer encoding that does not end in `chunked` is refused
    (400); a response header that is not a valid header is not sent.
- **`fogu:net`: lines and frames out of a burst** — `readLine` / `readExact` on a TCP connection
  took their bytes by copying the rest of the receive buffer every time (the cost grew with what
  was buffered). The buffer now has a read position: 300k lines sent in bursts 1.5 µs → 0.6 µs
  per line, 4-byte frames 1.2 µs → 0.5 µs. A line of valid UTF-8 becomes the string without a
  second copy; an operation that completes at once allocates one closure less.
- **Streams (`fogu:fs`, `http.stream`)**: `read`, `readLine` and `for … in stream` are answered on
  the interpreter's thread when the bytes are in the stream's buffer, and also — as `rt::offload`
  already did — when no other task could run meanwhile, instead of a trip to the pool and back
  for every 64 KiB. A buffered line is made straight from the buffer (`memchr`, one allocation).
  117 MB file, 2M lines: chunks 89 → 22 ms, `read(n)` 117 → 23 ms, lines 930 → 490 ms,
  `readLine()` 1710 → 1140 ms. `WriteStream.write` passes text and buffers on without a copy.
- `fogu:web`: the dispatch of a request makes fewer maps (`fogu:topcoat`'s per-request state is
  created when first used).

### Added

- `reusePort: true` in `http.serve` and `app.listen`: several servers share a port, one per
  `sync.Worker` for a server on several cores (`bench/net/http_workers.fg`, 1024 connections:
  4 workers 111k req/s, 8 workers 146k, Go 91k on the same machine).

- **The grammar** (`docs/grammar.md`, the "Grammar" section of the documentation): an EBNF of
  what the parser accepts, derived from `lexer.rs` / `parser.rs`, with the precedence table, the
  rules that are not context-free and examples checked by `docs/tools/gen_grammar.py --check`.

### Fixed

- `fogu:net` (Linux): a read could wait for ever at the end of a stream when the peer's last
  bytes and its close arrived together — the receive that took the bytes looked like one that
  emptied the socket, and no further event announced the end. The reactor now remembers a
  hang-up (`Entry::hup`): such a socket always counts as readable. (Present in 0.8.3.)
- A server started right before `Fogu.signal.wait()` is served even when nothing else is
  called in between.

## [0.8.3] - 2026-11-25

### Added

- **Streams in `fogu:fs`, `fogu:http` and `fogu:web`**: data read and written a piece at a
  time, in constant memory (`native/io/stream.rs`, `docs/architecture/streams.md`).
  - `fs.createReadStream(path, { start, end, lines, bufferSize })` and
    `http.stream(url, opts)` are readables: `read(n)`, `readLine()`, `readAll()`,
    `readText()`, `pipe(w)`, `close()`, and `for chunk in r` (lines with `{ lines: true }`); an
    error ends the loop and stays in `r.error`.
  - `fs.createWriteStream(path, { append })` and `web.stream({ status, headers, contentType,
    highWaterMark })` are writables: `write`, `writeLine`, `end` / `close`. A `web.stream`
    response applies backpressure: `write` waits while more than 1 MiB is queued for a slow
    client. A readable returned from a handler is sent as the body.
  - `pipe` copies on the pool: the bytes never become Fogu values. Reads that would wait run
    off the interpreter thread, so the other `fg` tasks keep going.
  - Measured: 200 MB sent to a client reading at 50 MB/s, server peak 22 MB; 400 MB received
    with `http.stream` (chunks and `pipe`), client peak 26–30 MB.
- **`fogu:stream`: streams of values.** A sequence consumed a value at a time, finite or infinite:
  `stream.create({ buffer })` (written by tasks; `write` waits while the buffer is full),
  `stream.from(list | range | str | chan | readable)`, `of`, `range` (infinite without an end),
  `generate`, `interval`; operators `map`, `filter`, `take`, `skip`, `takeWhile`, `chunk`,
  `tap`, `enumerate`; terminals `toList`, `count`, `reduce`, `forEach`, `first`, `find`; `for`.
  Streams are pulled: the operators run when the consumer asks for a value, so a chain holds one
  value per stage and needs no task per stage. Errors end a stream (`for` stops, `s.error`,
  terminals return it); `cancel()` goes upstream (a writer gets an error value, a file is
  closed). 2 million values through `map` and `filter`: 11 MB peak against 214 MB with lists
  (`docs/architecture/value-streams.md`, `tests/spec/value_streams.fg`).
- **`fogu:test`: groups, hooks and parametrized tests, as in Bun.** `describe(name, fn)`
  (nested; tests named `group > test`), `beforeAll` / `afterAll` / `beforeEach` / `afterEach`
  (scoped to their group; `beforeEach` outer first, `afterEach` inner first; cleanup runs
  after failures; a failing `beforeAll` fails its group's tests), `test.each(rows)(name, fn)`
  and `describe.each` (`%s %d %i %f %j %o %#` and `$key` in names), `test.skip`, `test.only`,
  `test.todo`, `test.skipIf(cond)`, `test.if(cond)`, `describe.skip`, `describe.only`, `it`.
  A method value exposes the fields of its object (`test.each`), which is what makes `test`
  both callable and a namespace.

- **`list<int>`, `list<float>` and `list<bool>` store their elements compactly**: 8, 8 and 1
  byte per element instead of 24. A million ints pushed: 65 MB as a plain list, 32 MB as
  `list<int>`, 18 MB as `list<bool>` (peak RSS). **Changes for code that already wrote these
  annotations** (until now they documented the intent and nothing was checked): storing a value
  of another type is a type mismatch, and an int stored in a `list<float>` reads back as a
  float (`[1, 2]` prints `[1.0, 2.0]`). No program of the tests, examples, benchmarks or
  published libraries declared a variable this way.

### Performance

- **`web.file` sends the file a chunk at a time** (64 KiB) instead of reading it whole first:
  a 200 MB file served to a slow client took the server to 244 MB in 0.8.2, 22 MB now. The
  response also carries `content-length`.

- **Loops over sized lists are compiled.** `xs[i]`, `len(xs)`, `xs.push(v)` and `for x in xs`
  on `list<u8>` … `list<f64>`, `list<int>`, `list<float>` and `list<bool>` run as compiled code
  that reads and writes the compact storage (until 0.8.2 the JIT left these loops to the
  interpreter). A push the kind may refuse (a `u8` out of range) is checked before it is made;
  the error and the elements pushed before it are the interpreter's. A million elements, 40
  passes of `for x in xs`: 0.49 s on a `list<int>`, 1.10 s on a plain list; 21 passes of
  `xs[i]`: 0.26 s (several seconds before).
- **`xs[i]` on ordinary lists in compiled loops**: the element is read in place instead of
  cloned first — the same 21 passes take 174 ms where they took 285 ms.
- Measured against the build of the commit before, interleaved; the `bench/` kernels are
  unchanged. Design: `docs/architecture/sized-storage.md`.

## [0.8.2] - 2026-11-23

### Added

- **Annotations that size the storage.** A list declared with a sized element type keeps its
  numbers with that size: `let xs: list<u8> = []` holds one byte per element, `list<i32>` /
  `list<f32>` four, `list<i64>` / `list<f64>` eight, instead of a 24-byte value each. A million
  pushed elements: 52 MB above an empty program as a plain list, 5 MB as `list<u8>`, 10 MB as
  `list<i32>`, 18 MB as `list<f64>`. `list<char>` holds the characters themselves, 4 bytes
  each (a million: 54 MB as a plain list, 11 MB as `list<char>`); an element reads as a
  one-character `str`. It behaves as a list (`typeof` is `list`; indexing, `len`,
  `for`, the mutating methods, `slice`/`reverse`/`sort`, `==`, printing and JSON); `map`,
  `filter`, `join`, `concat` and `+` give ordinary lists; storing a value is checked like the
  annotation. The value of the declaration is packed when the declaration owns it; a list other
  variables reference is only checked. Native functions receive it as a list. Same results on
  the interpreter, the JIT and the bytecode VM (`tests/spec/sized_storage.fg`). Every `bench/`
  program measured against the previous code with the same build: no slower (a first version
  slowed `json.stringify`/`json.parse` by 6–8% through one extra match arm; the sized path now
  sits in a cold function). Design: `docs/architecture/sized-storage.md`.
- **Interfaces: fields, `embed` and methods that accept the arguments.** An interface may now
  require fields with their type (`name: str`) and everything other interfaces require
  (`embed Shape`). A method satisfies a requirement only when it can take the arguments the
  interface declares: `write()` no longer satisfies `write(data, n)` (the mismatch was found
  before only when the call failed) — more parameters, defaults and `...rest` do. Maps with the
  fields and functions satisfy interfaces as structs do. `any` is documented as the type of
  values of mixed types (`list<any>`, `map<str, any>`). Tests: `tests/spec/interfaces.fg`,
  `error_interface_arity.fg`, on the three engines.
- **Short names of the sized types**: `i8 i16 i32 i64 u8 u16 u32 u64 f32 f64`, the same types as
  `int8` … `float64`, in annotations, conversions (`u8(300) == 44`) and `fogu:types`.

### Performance

- **Division and remainder by a constant in small `for` loops.** A `for i in a..b` whose bounds
  are within `0..2^31` is compiled knowing the range of `i`: `i % 7` and `i / 7` become one
  multiplication and a shift (five operations before), and products of small values lose their
  overflow checks. `bench/loop.fg` (20 million iterations of `sum + (i % 7) * 3`), same machine
  and build, interleaved: 61.5 ms → 45.6 ms (Go: 50.7 ms). The other kernels are unchanged. A loop
  run with other bounds compiles its own version, as before.

## [0.8.1] - 2026-11-18

A consolidation release. Two rounds of external tests found 286 bugs in 0.8.0 (3 critical,
32 high); this release fixes the critical ones and most of the high ones, makes the three
engines (interpreter, JIT, bytecode VM) give the same results on every test, and adds
acceptance tests for memory, determinism and numbers. It adds no new direction: the
execution model, the value model and the architecture are those of 0.8.0. Readiness is
stated in `docs/production-readiness.md`: **pre-production, with positive indicators**.

Not done in this release, on purpose: the comparison campaign of performance against 0.8.0 on
a quiet machine (`bench/compare.fg` is ready; the development measurements are in the
entries below), the 72-hour soak test on a second machine (the procedure is ready), and a
cycle collector (plain data cycles are still never freed).

- Built with Rust 1.100.0 (`rust-toolchain.toml`; the build image `docker/Dockerfile` is pinned
  to `rust:1.100.0-bookworm` instead of the moving `rust:1`).

### Security

- **HTTP server and `fogu:web`: one canonical request path**, made once before static files,
  Socket.IO, middlewares and routes see it. `//api/x` no longer skips `app.use("/api", …)`
  (critical, R2 S01). Encoded `/` or `\`, a raw `\`, control characters, bad escapes and `..`
  above the root are a 400; repeated slashes collapse; `.` and `..` are resolved. A static
  file under a middleware's prefix is served only after the middlewares pass; dotfiles are
  checked on the real path. `web.file` with `%2F` / `%5C` can no longer read other files.
- **Server limits with defaults**: `maxHeaderBytes` (64 KB), `headerTimeout` (30 s),
  `readTimeout` (60 s), `handlerTimeout` (60 s, 0 = none), next to `maxBody`. A Rust panic in a
  handler gives a 500 and the server goes on; default 500s no longer show internal messages.
  Multipart with Unicode in `Content-Disposition` no longer panics.
- **JSON nested deeper than 512 levels is an error** (it overflowed the stack of the process).
- **XSS**: the Jinja `| markdown` filter is sanitized; `Templates.renderString` escapes.
  **CSRF**: topcoat procedures and shards need the runtime's `x-topcoat` header and a
  same-site origin.
- **`jwt.verify`** checks `exp` / `nbf` / `iat` given as floats and refuses other types; non
  canonical tokens are refused.
- **`fogu:shell`** runs `.bat` / `.cmd` through the standard library's escaping
  (CVE-2024-24576, "BatBadBut"; made from the code, not run on Windows).
- `security.isPrivate` / `inCidr` understand IPv4-mapped, NAT64 and 6to4 addresses; HTTP client
  redirects only to http/https; CORS with credentials echoes the origin; log lines escape
  control characters; a TLS server with `clientAuth` and no `ca` is refused.
- Dependencies: ammonia 4.2.5 (mutation XSS), surrealkv 1.4.0 (out-of-bounds read), rustix
  1.1.6 (unsound). One advisory has no fix available (RUSTSEC-2026-0459, bundled SQLite, local
  attack through crafted database files): accepted, with its exposure and closing condition in
  `.cargo/audit.toml` — do not open untrusted SQLite files with `fogu:sql` until `sqlx` updates.

### Added

- **Bytecode VM, opt-in** (`--engine=vm`, `FOGU_ENGINE=vm`): a function body is compiled to
  a register machine the first time it is called — locals are registers resolved at compile
  time, calls between compiled functions push a frame in the same loop, struct fields,
  struct methods and function calls have inline caches. The unit is the function: a body
  that uses something the compiler does not cover yet (closures, `match`, `fg`, channel
  operators, `?.`) runs on the tree-walker, which stays the default engine and the semantic
  reference. `FOGU_VM_DEBUG=1` says what is compiled and why not; `fogu disasm file.fg`
  prints the bytecode. `docs/bytecode.md` has the status and the differences from the design.
- **Program benchmarks**: `bench/parser` (a tokenizer, a recursive-descent parser and an
  evaluator), `bench/orders` (a limit order book over two heaps of structs) and
  `bench/wordfreq` (write a text file, read it, count and sort the words), each in Fogu, Go,
  Python and JavaScript with identical output. `fogu bench/run.fg programs` runs them with a
  column for the VM and writes `bench/RESULTS_PROGRAMS.md`. They measure what the kernels
  of `bench/` do not: the code the JIT does not compile. Fogu is far behind Go on them (see
  the results); they are the target of the VM work and are not yet part of the "within 1.5×
  of Go" requirement.

- **`fogu build --lib`**: a Fogu program as a shared library (`lib<name>.so`, `<name>.dll`,
  `lib<name>.dylib`) with a C header. The program is appended to the embeddable runtime; a
  host calls the new `fogu_load` (it runs the entry file once) and then `fogu_call` with JSON
  arguments. `--target` builds for other platforms from their `libfogu_rt` (found locally or
  downloaded from the server). Tested on linux-x64 by loading the library from a host
  (`tests/cli.rs`); the Windows code that finds the library's own file is type-checked for
  `x86_64-pc-windows-gnu` but was not run, and no macOS runtime library exists yet. See `docs/cli.md`.
- **Acceptance tests** in the conformance suite, on the three engines: closures that escape
  their scope in eleven ways, Mutex / Semaphore order, the text of cyclic values and floats,
  numeric representation and JSON (`numeric_serialization`, `numeric_edges`,
  `json_float_boundaries`). **Stress suite** (`tests/stress/`, 10 programs: call depth, 20 000
  tasks, channel floods, large collections, closures, errors) and **`bench/compare.fg`**, the
  protocol every performance claim follows (a quiet machine, interleaved runs, checked
  outputs, median, p95, spread).
- `docs/production-readiness.md`: what is indicative of, ready for and recommended for
  production, the evidence that exists and the evidence still missing.

### Changed

- **Breaking — `return a, b` returns a tuple, and `[v, err]` / `?` no longer read lists as pairs**
  (`docs/architecture/tuples.md`). A function that succeeded and returned a list was taken for a
  value/error pair: `const [rows, err] = db.query(…)` with two rows gave the first row and the
  second row as the "error", `json.parse("[1, 2]")` gave `1` and `2`, `json.parse("[5, null]")?`
  gave `5`, and `?` ignored the error of a function returning three values. Now `return a, b`
  builds a `tuple` (a value of its own: prints like a list, `typeof` is `"tuple"`, immutable);
  `const [a, b] = …` splits a tuple, gives `nil, err` for an `error`, splits a list written in the
  declaration itself, and takes **any other value — a list included — as one result**; `?` reacts
  only to an `error` or a tuple ending in one, of any length, and returns as many values as the
  declared return type. What breaks: `const [a, b] = xs` where `xs` is a list from elsewhere now
  gives `a = xs`, `b = nil`; index the list or return a tuple. `fogu check` warns about it (W0005).
  Tuples from `sync.Worker` functions stay tuples; through the C API a tuple ending in an error is
  the call's error and one ending in `nil` gives its value.

- **The C API reports the error of a `value, error` pair**: a function that ends with
  `return nil, error("msg")` now gives the host `{"ok":false,"error":"msg"}` instead of
  `{"ok":true,"value":[null,"<error>"]}`.
- **Struct instances are a vector over a layout shared by the type**
  (`docs/architecture/struct-layouts.md`) instead of two hash maps per instance: `new` no
  longer builds a map of field names and a function value per method, and the VM reads a
  field by its slot. Nothing a program can observe changes (`tests/spec/struct_layout.fg`).
- **Map keys are `Str`** (`docs/architecture/map-keys.md`) instead of `String`: a key of up
  to 15 bytes is stored inline and a longer one is shared, so a map literal no longer
  allocates and copies one text per key each time it is evaluated (tree-walker, VM and JIT),
  and `m[k] = v` moves the key. `bench/maps` is 20% faster and `bench/records` 10% faster
  than 0.8.0; the other programs are equal or slightly faster. Nothing a program can observe
  changes (`tests/spec/map_keys.fg`).
- The conformance suite runs every test a third time on the VM (`tests/spec.rs`).
- `fogu check` and the check before a program runs find redeclarations, assignments to
  constants, functions, imports and loop variables, `break`/`continue` outside a loop and
  calls of values that are not functions; `fogu check` also reports unknown `fogu:` modules,
  missing packages and names a module does not export. A duplicate import is an error.
- `Fogu.exit` takes 0..255; `json.stringify(2.0)` is `2.0`, and floats are written in JSON as
  `print` writes them (an exponent at >= 1e21 or < 1e-6); crypto `{ bytes }` and `randomBytes`
  return buffers; bcrypt `cost` is capped at 20; `zip.tar` returns the number of entries.
- A map key hides a built-in method only when it holds a function (`m.has(k)` works on JSON
  data with a `has` key).
- In test mode `Fogu.exit` is an error: a test file that exits fails instead of turning CI green.

### Fixed

- **Memory: a scope and the closures stored in it are freed together** when nothing else
  holds them (R2 P01, critical). A request handler with a local helper leaked about 4 KB per
  call; in the measurement, 300 000 calls stay at 8–11 MB where 0.8.0 grew to 242 MB, on
  the three engines (`docs/architecture/closure-cycles.md`). Plain data cycles are not freed.
- Values that contain themselves print as `[...]` / `{...}` / `T{...}`, compare with `==` and
  copy with `types.clone` without overflowing the stack; `json.stringify` of one returns an
  error value. `str()` of deep nesting is linear.
- Huge allocations (`bytes(n)`, `str.repeat`) stop the program with an error instead of
  aborting the process; so do NaN, ±infinity and huge values in `time.sleep`, `image` colours
  and rotations, `cli.parse` choices and argon2 / scrypt / bcrypt / pbkdf2 costs.
- `int()` and `math.floor/ceil/trunc/round` of NaN, ±infinity or a float outside
  [-2^63, 2^63) are an error in the three engines (they returned 0 or a saturated int).
  `math.round` rounds halves away from zero exactly on every platform. In compiled code the
  check costs about 0.5 ns per call (a floor-only loop of 50M iterations: +27%; no program of
  `bench/` uses it).
- **Concurrency**: tasks blocked on channels, `select`, timers and sleeps park behind gates —
  20 000 blocked senders take under a second instead of minutes (R1 runtime §1); sleeping tasks
  wake in deadline order and `time.delay(0ms)` yields. An error that ends an `fg` task is shown
  with file, line and where the task started, and fails `fogu test`. Task ids are never reused,
  so `vm.cancel()` only stops its own run (it killed unrelated tasks). Mutex and Semaphore
  serve waiters in order.
- **Data**: `Fogu.file().write` / `append`, `Fogu.hash`, `process.run` input, `fogu:sql` and
  `fogu:kv` keep buffers as bytes (they wrote their printed form); integers beyond i64 parse
  as floats in json, yaml, jwt and protobuf; JSON floats round-trip; yaml / toml no longer go
  through JSON. SQLite reads BOOLEAN, DATE, DATETIME and BLOB columns. A SQL or ORM
  transaction belongs to the task that began it (it caught other tasks' writes); ORM
  `createMany` is atomic.
- **Servers**: several HTTP / web servers run in one program (a second one turned off the
  first); Socket.IO `emitWithAck` and `disconnect` no longer panic and broadcasts stay in order;
  broker publications reach each matching subscription exactly once; WebRTC messages over
  128 KiB are an error value instead of blocking the channel.
- `regex.findAll` is linear: 800 KB with 100 000 matches, 8.6 s → 0.31 s. `fogu:cron` refuses
  impossible expressions and accepts the standard syntax (ranges with steps, names, `7`,
  `@daily`), with day of month OR day of week. `fogu:time` invalid dates are error values.
- CLI: `fogu.json` scripts and arguments with quotes or spaces on Windows (made from the code,
  not run on Windows); `fmt` / `init` reject unknown options; `--help` never runs anything; a
  malformed `fogu.json` is reported; a BOM is accepted; multi-line errors are shown whole.
- Smaller fixes of the test rounds: `;` after a block, keywords as field names after a dot, CR
  and U+2028/2029 end lines, `MIN % -1 == 0`, `-9223372036854775808` can be written, events
  `off` / `removeAll`, an import of the entry file is a cycle, a failed module is not run again.
  The list per bug, with its status, is in the re-evaluation of the test report.

## [0.8.0] - 2026-11-13

Identity, execution model and the rules Fogu evolves by. Fogu is presented as an independent
language and runtime for connecting software, systems, services and devices ("One language.
From automation to devices."), with two levels of concurrency — real threads for parallelism,
light tasks for concurrency — and a permanent rule that no change may make it slower.
Performance work of 0.7.5 is included; no benchmark is slower than in 0.7.5.

### Added

- **`sync.Worker(fn)`**: a worker made from a function. The function's *source* crosses the
  thread — never the value or the environment it captured — and `w.call(...args)` runs it. What
  it uses besides its parameters is added to the worker's program: `fogu:` modules, top-level
  functions (with what they use) and constants; a captured local variable, a mutable global or
  any other value of this thread is refused with an error that names it, before any thread
  starts. The parser notes where each function of a file is (`runtime::fnsrc`, a few words per
  definition, nothing per call); the text is read back only when a worker needs it.

### Documentation and site

- `FOGU_VISION.md` (what Fogu is for, the six domains, principles, the fundamental rule),
  `docs/architecture/engineering-principles.md` (Architectural Preservation, Performance
  Integrity, Compatibility Discipline, Reliability Evidence; the fundamentals; five questions),
  `docs/concurrency.md` (`fg` tasks and workers: affinity, communication, memory, scheduling —
  with the `strace` verification that each worker has its own scheduler and reactor) and
  `docs/roadmap.md` (what shipped, what is next).
- The site: home page with the new positioning, the six domains, the execution model and "How
  Fogu evolves"; new pages `/docs/about` and `/docs/principles`; "What's new in 0.8.0" with run
  examples. Benchmarks are technical information with their method, not a headline.
- `bench/run_net.fg`: the 1/2/4/8-core scaling matrix against Go (pinned cores, 10 interleaved
  rounds, spread, p50/p95/p99, machine load) and `FOGU_PREV` for the previous release.
- The server keeps only the latest release and the latest version of each library.

## [0.7.5] - 2026-11-12

A performance release: every benchmark of `bench/` now runs in less than 1.5× the time of the Go
program (see `bench/RESULTS.md`), and none is slower than in 0.7.4.

### Changed

- **Start-up: 4.4 ms → 2.0 ms** for `print("hello")` (Go: 1.7 ms), on Linux:
  - the interpreter runs on the main thread, on a large stack of its own, instead of on a second
    thread: no thread to create, and no sleeping thread for the kernel to wake up when the program
    ends (that wait grew with the run time: about 1 ms after a 6 ms program);
  - transparent huge pages are off while the process starts and for the first megabytes of the heap
    (with `always`, the kernel cleared a whole 2 MiB page for each of the few fresh regions a start
    touches: the allocator's tables, the first heap pages, the top of the stack). A heap that grows
    beyond that still gets huge pages, and programs started by a Fogu program are not affected;
  - the process exits as soon as the program ends, without first freeing the program's values one
    by one (`runtime::last_run()` for embedders: `runtime::run_file` frees everything unless told
    the process is about to exit).
  The same applies to the executables of `fogu build --compile`.
- **Strings of up to 15 bytes live inside the value** (no allocation, nothing to free, nothing to
  follow to read them); longer ones are reference-counted as before. `Value` is still 24 bytes.
  The `strings` benchmark (200 000 `"item" + str(i)`, join, split, sum of lengths): 57 ms → 32 ms (Go: 36);
  `records`: 113 ms → 77 ms.
- **JIT: calls to small functions are inlined**, including a function into itself (one level per
  call site, which removes most of the calls of a recursion): `fib(32)` 19 ms → 12 ms (Go: 11.5). The
  interpreter's errors and lines are kept (`tests/spec/jit_inline.fg`).
- **JIT: `/` and `%` by a constant use no division instruction** (a multiplication and shifts, or a
  shift and a mask for powers of two) and have nothing to check; the result of `x % c` and
  `x & mask` is known to be small, so arithmetic on it that cannot overflow is not checked. The
  same goes for what the conditions say: in the body of `while n < 50 { … }` (or of
  `if x <= 9 { … }`, `for i in 0..300 { … }`), `n + 1` cannot overflow until `n` is assigned
  (`tests/spec/jit_ranges.fg`).
- **JIT: loop-invariant code leaves the loops.** The generated branches made Cranelift's optimizer
  lose track of being inside a loop, so nothing was hoisted and values computed before a loop but
  used only inside were recomputed on every iteration (in `mandel`, two divisions per iteration of
  the inner loop). Branches that leave a loop now do so through their first target, which is what
  the optimizer expects: `mandel` 12 ms → 6.7 ms (Go: 5.7).
- **JIT: float code is plain SSE2** (as Go's). With AVX enabled, Cranelift mixed VEX instructions
  with legacy SSE register moves, which stalls whenever some AVX code ran earlier in the process:
  the same compiled float loop ran 2–6× slower, erratically (a 1200×1200 Mandelbrot: 375 ms →
  61 ms; Go: 61 ms).
- **JIT: `&&` / `||` in a condition are branches**, not a boolean that is built and then tested;
  `2.0 * x` is `x + x`; the IR verifier (a development aid) and unwind tables are no longer
  produced in release builds, which takes a third off every compilation.
- **Networking on the interpreter thread (Linux)**: `fogu:net` TCP connections and UDP sockets
  are read and written directly, with non-blocking system calls, and a task whose socket is not
  ready parks until the scheduler's own reactor (`epoll`) sees it ready — instead of handing every
  operation to the I/O threads and waiting for the answer, which cost two wake-ups of sleeping
  threads per read. `read`, `readText`, `readExact`, `readAll`, `readLine`, `write`, `writeLine`,
  `recv`, `recvFrom`, `send`, `sendTo` and their timeouts all work this way; TLS streams and name
  lookups still use the I/O threads. Echo servers, 64 connections: TCP 21 000 → 89 000
  messages/s (Go: 107 000), UDP 1 800 → 151 000 (Go: 168 000); with one connection Fogu
  answers in a third of Go's time.
- **`net.tcpListen(addr, { reusePort, backlog })`**: with `reusePort`, several listeners share a
  port — one per `sync.Worker` makes a TCP server use every core (`bench/net/tcp_workers.fg`).
  Echo with 256 connections: one thread 61 000 messages/s, 8 workers 471 000 (Go: 389 000).
- **Scaling on cores, measured against Go**: `bench/run_net.fg scaling` runs the TCP echo
  server on 1, 2, 4 and 8 pinned cores (Fogu: one `sync.Worker` per core; Go: `GOMAXPROCS`),
  10 interleaved rounds each, with the spread, p50/p95/p99 and the machine's load. Medians, Go
  over Fogu: 1.35× (1 core), 1.44× (2), 1.31× (4), 1.04× (8). The earlier p99 rise from 4 to 8
  workers came from the load generator sharing the server's cores; pinned apart it is gone.
- The reactor indexes its sockets by descriptor (no hashing per operation) and removes a
  socket's registration explicitly when it closes (descriptor numbers are reused);
  `close()` of a TCP connection ends both directions, so a read pending in another task
  returns `nil`. `bench/net/tcp_workers.fg` takes a duration, reports the connections each
  worker accepted and stops cleanly.
- **Scheduler**: a task waiting for I/O is resumed only when its operation has finished (it used
  to be resumed on every completion of any task, to ask); tasks waiting for sockets leave the run
  queue; before sleeping the scheduler looks a little longer for work when something arrived in
  the last millisecond; method calls on native objects skip the chain of interceptors unless
  the object's type has one (it copied the type name several times per call).
- `bench/run_net.fg` measures HTTP, WebSocket, TCP and UDP against Go, Bun and Python, and the
  previous Fogu (`FOGU_PREV`); results in `bench/RESULTS_NET.md`.
- **A smaller executable** (Linux x64: 73.9 MB → about 52 MB): the dependencies that are not on a
  hot path are compiled for size (`[profile.release.package."*"]`; the interpreter, natives, JIT,
  allocator, hashing, JSON and network stack keep `opt-level = 3`), and what is published is built
  with whole-program LTO in one codegen unit. The benchmarks are unchanged.
- **`list.sort()` of ints**: read without copying the list first, and long lists are sorted by
  their bytes (radix sort): 300 000 ints in 7.6 ms instead of 12.5.
- `fogu --jit-debug` also prints how long the JIT took to start and each function's machine code;
  `FOGU_JIT_DEBUG=3` adds the optimized IR and the machine code.
- Built with Rust 1.99 (`rust-toolchain.toml`).

### Added

- The `startup-trace` cargo feature (off by default): `FOGU_T0=<CLOCK_MONOTONIC in ns> fogu …`
  prints when each phase of the start is reached.

## [0.7.4] - 2026-11-11

### Added

- **Sized numbers, as in Go**: `int8 int16 int32 int64`, `uint8 uint16 uint32 uint64 uint uintptr`,
  `byte`, `rune`, `float32`, `float64` are type names and conversion functions. An annotation checks
  the range (`let x: uint8 = 300` is a type mismatch, reported by `fogu check` for literals); a
  conversion keeps the low bits (`uint8(300) == 44`, `int8(200) == -56`), truncates floats toward zero
  and rounds `float32` to single precision. Values stay `int` / `float` at run time; `uint64` holds
  `0..9223372036854775807`. The JIT compiles both (one compare per annotation, a truncation per
  conversion) with the interpreter's messages. The same names work in `fogu:types`
  (`types.uint8()`, `"int32"` in a spec, with coercion from text), in `fogu:ffi` signatures and as
  buffer accessors (`buf.readUint16(0)`, `buf.writeFloat32(4, x)`).
- **`char`**: one character. As a type it is a str of length 1 (`let c: char = "A"`); `char(65)`
  makes one from a code point, `char(s)` checks a text is one character long, and the new
  `s.code()` gives the code point of a text's first character. Also in `fogu:types`
  (`types.char()`, `"char"`).
- **Bit operators** on ints: `&`, `|`, `^`, `~`, `<<`, `>>` and `&= |= ^= <<= >>=`, with Go's
  precedence (`<< >> &` like `*`; `| ^` like `+`). `>>` keeps the sign; a negative shift count is an
  error; compiled natively. `|` still separates alternatives in patterns and types, and `>>` still
  closes nested type arguments (`list<list<int>>`).
- **`sync.Worker(file | code, { core })`**: a program on another OS thread with its own
  interpreter, optionally pinned to a CPU — several cores for Fogu code. `w.call(name, ...args)`
  waits cooperatively (other `fg` tasks keep running); values cross as JSON. Eight workers on eight
  cores ran a CPU-bound function 5.6× faster than one after another (4 cores: 3.2×).
- **Compiled code under a `fogu:vm` timeout**: code with a deadline is no longer interpreted. A
  watchdog thread raises the stack limit native code checks (function entries, and every loop
  iteration of code compiled for a run with a deadline), so the timeout still stops it within a
  millisecond. A 3-million-iteration loop with `{ timeout }`: 587 ms → 5 ms.
- **Compiled code calls `fogu:ffi` functions directly** when their signature is numeric (integers,
  pointers given as ints, `f64`, `bool`; results of any numeric type): a generated entry widens the
  result to its declared type, keeps `errno` for `ffi.lastError()` and raises an error of a Fogu
  callback, exactly as the interpreted call does. `abs` of libc in a hot loop: 266 ns → 9 ns per call.
- `fogu:math` bit operations: `band bor bxor bnot shl shr ushr popcount clz ctz` (total: no shift
  count is an error), called natively by compiled code.
- `crypto.generateKeyPair(algorithm, { bits })`: PEM key pairs — `ed25519`, `p256`, `p384`, `rsa`
  (2048 / 3072 / 4096).
- `fogu .` (or `fogu <folder>`) runs a project: its `start` script, or its `entry`.
- Typed native functions: a native with a `TypedNative` entry (numbers in, a number out) is called
  directly by compiled code — `time.monotonic()`, `time.now()` and the bit functions.

### Changed

- **Compiled calls are cheaper**: the stack limit is one compare of the stack pointer (no depth
  counter in memory) and the line number is written only when an error leaves native code.
  `fib(40)`: 1.25 s → 0.68 s (Go: 0.48 s; best of 7, CPU time).
- **Tasks (`fg`) scale past 32 000**: beyond 8192 live tasks, stacks come from shared mappings (one
  mapping per 64 stacks instead of two per stack, no system call per task), so the limit is memory,
  not `vm.max_map_count`. 100 000 parked tasks: an error before, 1.96 s and 5 KB each now.
- **Start-up and base memory** (Linux): the executable is linked at a fixed address (no ~160 000
  load-time relocations; `FOGU_PIE=1 cargo build` keeps a PIE), the allocator no longer asks for
  transparent huge pages, and the release is linked with OpenSSL statically (no libssl / libcrypto to
  load when the program never uses TLS; the binary no longer depends on the machine's OpenSSL
  version). `print(1)`: 9.4 ms → 5.5–6 ms and 21.8 MB → 15 MB resident on the reference machine.
- `fogu:vm`: isolated contexts share one read-only copy of the global natives —
  `vm.runInNewContext` 13.7 µs → 6.9 µs, `script.runInNewContext` 11.4 µs → 5.6 µs.
- `fogu:ffi`: no heap allocation and no name search per call.
- The HTTP / web examples and reference keep the process alive with `Fogu.signal.wait()` instead of
  a `while true { time.delay(…) }` loop.

### Fixed

- A program could stop with "deadlock: all tasks are blocked" when work off the interpreter thread
  (a database commit, a request) finished exactly between the scheduler's pass over the tasks and
  its deadlock check. The completion is now seen (`IoGuard` moves the wake generation before it
  stops counting as in flight, and the scheduler looks again when the generation moved).

- From an audit of the code that hands work between threads (the scheduler, the I/O pool, the JIT's
  watchdog, HTTP, signals, the broker, the file watcher):
  - a `fogu:vm` timeout could never fire when its deadline was armed at the instant the watchdog
    thread went to sleep;
  - two blocking jobs queued back to back could share one idle thread, the second waiting for the
    first to finish (forever, if the first was a blocking read);
  - a panic in background native work left its caller waiting; it is an error now, and the pool
    keeps its thread;
  - with a `sync.Worker` running, an HTTP request could wait for the next request (the worker's
    interpreter cleared the server's "request waiting" flag); requests whose client already left
    are no longer run;
  - a deadlock inside a worker hung the worker and its caller; it is reported to the caller;
    `sync.Worker(...)` no longer stops the other tasks while the worker's top level runs;
  - a signal that arrived between two `Fogu.signal.wait()` calls was lost;
  - two exits at once (a signal and `process.exit`) could end the process while a store was still
    being flushed;
  - the broker's key-value store could keep different values in memory and on disk after two
    concurrent writes of one key;
  - `watcher.next()` never returned when another task closed the watcher.
- The interpreter reuses the scope of a finished call and gives no scope to a block that declares
  nothing: about 10% on interpreted calls and `if` blocks (`fib(27)` without the JIT: 181 → 164 ms).

### Removed

- Unused dependencies: `ahash` (CLI and `ffi/`), `fogu-pkg` and `libc` (`fogu-std`).

## [0.7.3] - 2026-11-04

### Added

- Embedding: `runtime::vfs::install_at(folder, files)` lays in-memory sources over a real folder (a
  virtual file wins over the disk; the folder's other files stay on disk), `vfs::clear()`;
  `embed::Runtime::run_file` reads through it; `toolkit::build::embedded_in_memory()` extracts a
  bundle without writing the program's own `.fg` files (the desktop host runs apps this way).
- `fogu:types` schemas in the style of Zod: `types.object({ name: types.str().min(1), age: types.int().optional() })`,
  `types.list(item)`, `types.map(values)`, `types.enum([…])`, `types.literal(v)`, `types.union([…])`,
  `types.instance("Date")`; constraints as methods (`min max minLen maxLen length pattern email url uuid
  oneOf optional nullable default strict describe`), and `parse` (value with defaults, or the first
  problem as an error value), `safeParse` (`{ ok, value }` / `{ ok: false, errors }`), `is`, `validate`,
  `assert`, `coerce`, `spec()`. A schema is accepted wherever a spec is; specs gain `default`, `anyOf`
  (a list of specs) and `values` (the spec of a map's values).
- Dependency audit (`cargo audit`, RustSec): calamine 0.38 (OOM on malformed .xls), zstd 0.13.4 /
  zstd-safe 7.4 (stream leaks, unsound decompression), pulldown-cmark 0.13.6 (quadratic wikilinks),
  str0m 0.25 (crypto-bigint 0.7: constant-time ECDSA for `fogu:webrtc`'s DTLS), clipboard-win 5.4.3
  (yanked); serde_yaml (unmaintained) replaced by serde_norway, its maintained fork with the same API.
  Left, documented in `.cargo/audit.toml`: rsa 0.9 (Marvin) through sqlx-mysql — no patched
  release; use TLS for MySQL.
- The `wasm32-wasip1` build (the browser tour) compiles again: the bundle extraction helpers are desktop-only.
- `crypto.hashFile(algo, path, { base64 })` — the digest of a file's bytes (executables, archives).
- `crypto.encryptFile(src, dst, key)` / `crypto.decryptFile(src, dst, key)` — files (binary too), AES-256-GCM, the format of `crypto.encrypt` without base64; a wrong key writes nothing.
- Several `embed::Runtime`s in one process run in parallel, each with its own globals (tested).
- `fogu desktop ci` — writes a GitHub Actions workflow that builds a desktop app on Windows, macOS
  and Linux runners (libs/desktop `ci.fg`).
- `fogu:webrtc` (feature `network`, not on WebAssembly) — peer-to-peer data channels with other
  Fogu programs and with browsers, on str0m (sans-IO ICE/DTLS/SCTP, RustCrypto DTLS): `webrtc.peer({
  iceServers, hosts, port, disconnectTimeout })` gathers host and STUN candidates up front, so one
  `createOffer` / `acceptOffer` / `acceptAnswer` exchange connects (trickle with `on("candidate")` /
  `addCandidate` too); `peer.channel(label, { ordered, maxRetransmits, maxPacketLifeTime })` (get or
  create), `peer.accept`, `peer.wait(state, timeout)`, `peer.on(state|connected|channel|candidate|close)`;
  `DataChannel` `send(str | buffer)`, `recv(timeout?)`, `for msg in ch`, `on(open|message|close)`,
  `wait`, `close`. Signaling: `webrtc.signaling(app, path)` (WebSocket rooms on a `fogu:web` app, plus the
  browser client `FoguRTC` at `<path>/client.js`), `webrtc.signalingServer(port)`,
  `webrtc.connect(url, room)`, and one-POST `webrtc.serveHttp` / `webrtc.connectHttp`. Example
  `examples/webrtc_chat.fg`.
- More `export` forms: `export { a, b as c }` (names already declared: maps, struct types and
  instances, functions, imported names — the value at that point), `export const [a, b] = …`,
  `export default <expr>` / `export default fn f() {}` / `export default struct S {}`, and
  re-exports `export { a, default as b } from "./m.fg"`, `export * from "./m.fg"` (every public
  export but `default`; the module's own exports win) and `export * as m from "./m.fg"`.
  `import x from "./m.fg"` binds the default export when the module has one (the module object
  otherwise, as before); `import x, { a } from`, `import x, * as ns from` and
  `import { default as x } from` also work; `import * as ns` is always the module. Exporting an
  undefined name or the same name twice is an error (static, with line:column for duplicates).
- `import` loads data files by extension, relative to the importing file and cached like
  modules: `.json` (core parser), `.json5 .yaml .yml .toml .xml .csv` (the standard library's
  parsers, through the new `Host::load_data`) → the parsed value; `.txt .md .html .htm .css .svg
  .sql .js` → `str`; images (`.png .jpg .jpeg .gif .webp .bmp .ico .avif`), fonts, `.pdf .bin
  .wasm` → `buffer`. `import { name, port } from "./config.json"` picks keys of a map (a missing
  key is an error); `import * as x` and `import(path)` work too. Unknown extensions are an error
  listing the supported ones; parse errors name the file and line. `fogu build --compile`
  bundles imported data files (and follows `export … from`), and `fogu check` reports relative
  imports whose file is missing or has an unknown type (without parsing data files).

- `fogu:password` — password storage: `hash(pw, { algorithm, … })` with argon2id (default,
  OWASP m=19456 KiB t=2 p=1), argon2i/argon2d, bcrypt (cost 12), scrypt (N=2^17 r=8 p=1) and
  PBKDF2-SHA256/512 (600 000 / 210 000 iterations), always with a random salt; `verify(pw, hash)`
  detects the algorithm from the PHC/MCF string (constant-time; a malformed hash is an error
  value); `needsRehash(hash, options?)` to upgrade hashes on login; `info(hash)`; an optional
  `pepper` (`base64(HMAC-SHA256(pepper, pw))` is hashed). bcrypt refuses passwords over 72
  bytes instead of truncating them. Hashing runs off the interpreter thread, so `fg` tasks keep
  running. Also `generate(length, { upper, lower, digits, symbols, excludeAmbiguous })`
  (CSPRNG, one of each class), `passphrase(words, sep)` (built-in list of ~1150 words) and
  `strength(pw)` (zxcvbn with the `network` feature, else an entropy estimate on the same
  0..4 scale). `crypto.hashPassword`/`verifyPassword` now use it (still argon2id; `verifyPassword`
  accepts every algorithm above) and `security.passwordStrength` is `password.strength`.

- `fogu check` is much more useful: it accepts folders (recursive; skips hidden folders,
  `node_modules`, `target`, `dist`, `fogu_modules`), reports **every** error of a file, and has
  `--help`, `--json` (file, line, column, severity, code, message, help), `--strict` /
  `--deny-warnings`, `-q/--quiet` and `-w/--watch`. A conservative static type inference
  (literals, annotated or never-reassigned variables, signatures of `fn` declarations) finds
  `const n: int = "x"`, `1 + "a"`, `"a" * 2`, `-"x"`, `1 < "b"`, arguments that cannot match an
  annotated parameter, returns that cannot match the declared type, too many arguments to a
  function (defaults and `...rest` respected) and a wrong argument count to a core global
  (`len(1, 2, 3)`) — new codes E0209 (arguments) and E0210 (operators). Unknown types are never
  reported. New warnings: unused imports (W0002), unreachable code after
  `return`/`break`/`continue` (W0003), a variable shadowing another of the same function (W0004);
  unused variables are W0001. These errors also stop a program before it starts, as the other
  static errors do.

- `fogu:math`: `sin cos tan asin acos atan atan2 sinh cosh tanh asinh acosh atanh exp exp2 expm1
  log(x, base?) log2 log10 log1p cbrt hypot trunc round(x, digits?) fract sign min max clamp lerp
  degrees radians isNaN isInf isFinite gcd lcm factorial isPrime sum mean median`, a seedable
  random generator (`random randomInt uniform choice shuffle seed`, xoshiro256\*\*) and the
  constants `TAU LN2 LN10 SQRT2 EPSILON INF NAN MAX_INT MIN_INT`. The JIT compiles them in hot code
  (calling the same Rust functions, so results are identical) and inlines `floor ceil trunc round
  min max lerp` (`tests/spec/math_more.fg`).
- `fogu:ffi`: **callbacks** — `ffi.callback(fn, types, ret)` is a C function pointer that runs a
  Fogu function (`qsort` comparators, `EnumWindows`, event loops); an error inside it fails the C
  call that ran it. Every signature now gets a native stub generated with Cranelift
  (`runtime/ffi_stub.rs`): any number of arguments, `f32` arguments; the precompiled table stays as
  the fallback on 32-bit ARM. New helpers: `ffi.cstring`, `ffi.string`, `ffi.bytes`, `ffi.read`,
  `ffi.write`, `ffi.sizeof`, `ffi.lastError`, `ffi.NULL`, `ffi.native`, `Library.addr`, and on
  buffers `get(type, offset)`, `set(type, offset, value)`, `ptr(offset)`, `toBuffer()` and the
  `i8 u8 i16 u16 u64 f32` reads (`tests/spec/ffi_callback.fg`).
- `fogu:time`: time zones (the IANA database is built in) — `time.setZone(name | "local")`,
  `time.zone()`, `time.localZone()`, `time.zones()`; `time.Date(ms | text | {year, month, …}, zone?)`,
  `time.parse(text, format?, zone?)`, `time.format(date, format, zone?)`, `time.isLeapYear`,
  `time.daysInMonth`; on dates `zone offset dayOfYear week isLeapYear daysInMonth`, `setZone`,
  `in`, `iso`, `format`, `add`/`sub` with calendar units (DST-aware), `startOf`, `clone`, `before`,
  `after`, `equals`, `sameDay`, `getTimezoneOffset` (`tests/spec/time_zone.fg`). Dates stay UTC
  unless a zone is chosen.
- `fogu:types`: predicates (`isInt isStr isMap … isEmpty`), `types.of` (struct and object names),
  lenient conversions with defaults (`toInt toFloat toBool toStr toList toMap`), schemas
  (`is check validate assert coerce`: type names, `T?`, `A|B`, `[T]`, `{T}`, field maps with
  optional fields, `$type` constraints `min max minLen maxLen pattern oneOf nullable strict`),
  deep `equal` and `clone` (`tests/spec/types.fg`).
- `Fogu.execPath`: the running executable. The test runners of the libraries in `libs/` use it by
  default, so `fogu tests/run.fg` tests with the same binary.
- `fogu:tls` — TLS over TCP with rustls: `tls.connect("host:port", { verify, ca, serverName, cert,
  key, alpn, timeout })` and `tls.listen("host:port", { cert, key, ca, clientAuth, alpn, timeout })`
  give a `TlsStream` / `TlsListener` with the same methods as `fogu:net`'s `TcpStream` /
  `TcpListener` (`for conn in listener` too). Mutual TLS (`ca` on the server, `cert`/`key` on the
  client), ALPN, SNI, `verify: false` for development; handshakes of a listener run in the
  background, so a slow or failing client never blocks `accept` (`failedHandshakes`, `lastError`).
  Streams expose `protocol`, `cipher`, `alpn`, `serverName` and `peerCert` (subject, issuer,
  notAfter, sha256 fingerprint… as `parseCert`). STARTTLS: `tls.upgrade(conn, opts)` /
  `tls.upgradeServer(conn, { cert, key })` on a plain `TcpStream`. `tls.selfSigned(names)` and
  `tls.parseCert(pem)` (as in `fogu:security`). `tests/spec/tls.fg`, `examples/tls.fg`.
- HTTPS servers: `app.listen(port, { tls: { cert, key } })` (`fogu:web`) and
  `http.serve(port, handler, { tls, quiet, maxBody })` (`fogu:http`); PEM text or file paths.
- HTTP client: `ca` (a PEM certificate or its path, trusted for that request) and `insecure: true`
  (accept any certificate) options.
- `fogu:json5` — JSON5 (comments, trailing commas, unquoted keys, single-quoted and multi-line
  strings, hex numbers, `.5`/`5.`/`+1`, `Infinity`, `NaN`): `parse` (errors are values with
  `line:column`), `stringify(value, indent?)` (identifier keys unquoted), `read`, `write`. A
  hand-written parser (no new dependency); `json5::parse_value` is public for other native code
  (`tests/spec/json5.fg`).
- `fogu:markdown` — GitHub-flavoured Markdown with pulldown-cmark: `toHtml(text, { gfm, sanitize,
  headingIds, smart })` (`sanitize` escapes raw HTML and neutralizes `javascript:`-style links),
  `toText`, `parse` (a tree of block/inline nodes as maps), `headings` (with unique GitHub-style
  slugs), `toc`, `slug`, `frontmatter` (`---` YAML / `+++` TOML → `[meta, body]`; front matter
  is skipped by the other functions). Always built, also for WebAssembly: pulldown-cmark is no
  longer tied to the `network` feature (`tests/spec/markdown.fg`).

### Changed

- ffi calls are checked first in the standard library's intercept chain.

## [0.7.2] - 2026-10-30

### Added

- JIT: loops over lists, maps and texts. `for x in list`, `xs[i]`, `m[k]`, `m[k] = v`, `xs.len()`,
  `m.len()` and `s.len()` of a text element compile inside hot loops; the element or value type
  is speculated from the first one and checked on every read. A failed check (another type, a
  missing key, an index out of range) leaves native code *before any side effect of that
  iteration*, restores the loop's variables and the interpreter redoes the iteration
  (`LoopOutcome::Deopt`); guards after a side effect, or inside a nested loop with side
  effects, make the loop bail instead (`tests/spec/jit_for_list.fg`, `jit_map_index.fg`,
  `docs/jit.md`). `--jit-stats` counts the deopts.
- Docs: how to create and publish a library (`docs/packages.md`, the guide, docs.html, the docs
  site, the skill), with the GitHub example `microaitec-deploy/fogulang_module` and the project
  `examples/github_lib` that installs it with `fogu add user/repo`.

### Changed

- Interpreter: block and call scopes keep their bindings in a small vector searched linearly
  (the hash map stays for globals, modules and scopes with more than 16 names); parameters are
  bound by their interned names (`FnValue::param_syms`) and declarations no longer allocate a
  `String` per execution. Measured (1M iterations, no JIT): locals 242 → 225 ms, block scopes
  450 → 415, calls 543 → 495.
- `cargo build --profile profiling --features pprof` + `FOGU_PPROF=1`: an in-process sampling
  profiler (no root) prints the hottest functions at exit.
- `fogu add`: when `git ls-remote` fails because a repository is missing or private (git only
  says "could not read Username" / "terminal prompts disabled"), the error now says so and what
  to do (check `user/repo` and the host prefix, log in, use a token or an SSH key).

- `import(path)` expression: loads a module at run time and returns it (computed paths, plugins);
  resolved from the calling file, shared with static imports, an `error` value when the module
  cannot be loaded; `build --compile` bundles literal paths (`tests/spec/dynamic_import.fg`).
- `fogu add <name>` (and `<name>@<version>`) installs a library published on the Fogu
  server (`FOGU_SERVER` or `~/.fogu/server`): `fogu-pkg/src/registry.rs` resolves the
  version through `<server>/api/libs/<name>` and pins the archive URL in `fogu.json`.
- `fogu <package>/<file>.fg` runs a file of an installed package (`fogu desktop/build.fg .`).
- `fogu desktop <create|dev|build|update|path>` and `fogu mcu <boards|ports|build|flash|run|monitor|detect|…>`
  (`toolkit/frameworks.rs`): front-ends for libs/desktop and libs/mcu; the library is found like an
  import or installed globally from the Fogu server on first use.
- `fogu build --compile --service` (and `--service-name`, `--display-name`, `--description`,
  `--start-type`, or `"service"` in `fogu.json`): the executable becomes a service —
  `app install [--start auto|manual|delayed] [--user …] [--log …] [-- args]`, `uninstall`,
  `start`, `stop`, `status`. On Windows it runs under the service manager (`windows-service`):
  output to `<name>.log` next to the `.exe`, a stop or shutdown raises `service-stop` and
  `SIGTERM` with a grace period (`stopTimeout`, 20 s), the exit code is reported with
  SERVICE_STOPPED. On Linux `install` writes and enables a systemd unit, and the build writes
  `dist/<name>.service` (`toolkit/service.rs`, `examples/windows_service.fg`).
- `Fogu.signal`: the `service-stop` event; `exit()`, `process.exit` and `Fogu.exit` all run
  the native cleanup.

### Changed

- Performance: loop scopes are really reused between iterations (they were re-created every
  time); `Value` is 24 bytes instead of 48; calls of Fogu functions, struct methods and most
  native functions skip the standard library's interception hooks. CPU time vs 0.7.1: mandel
  2.1×, strings 1.46×, sort 1.42×, maps 1.37×, records 1.21× faster.
- Variables are looked up by interned symbols (`runtime/symbol.rs`, `ast::Name`), not by
  name text; maps of Fogu values use `ahash` (fast, seeded); the binary uses mimalloc on
  Linux and macOS.
- JIT: `xs.push(number)` in hot loops is compiled (lists become loop slots); other uses of
  the list keep the loop interpreted (`jit_list_push.fg`).
- CPU time vs 0.7.1: sort 7.9× (now faster than Bun and Go), maps 1.9× (faster than Bun),
  strings 1.9×, records 1.8×.
- JIT: `xs.push(…)` of texts (`"item" + str(i)`, templates) and of list/map literals is
  compiled (`jit_push_values.fg`): strings 3.3× and records 2× faster than 0.7.1.
- `fogu:websocket`: 2.5× more messages per second (an oversized read buffer was zero-filled
  on every read). Scheduler: timers no longer pile up while a program waits and serves;
  `fogu build --compile --target <platform>` downloads a missing runtime from the Fogu server
  (`FOGU_SERVER` or `~/.fogu/server`, written by the install scripts), checks its SHA-256
  and caches it.

### Security

- `fogu:zip`: zip 2.4 → 9.1 (GHSA-m665-v7pm-7grj / CVE-2026-115905, RUSTSEC-2026-0367/0368/0369).
  `unzip` creates symlink entries only when their target stays inside the target folder (a
  file holding the target on Windows), refuses them otherwise, never writes through a link
  that leads outside, and keeps only the rwx permission bits (no setuid/setgid/sticky);
  `untar` refuses symlinks pointing outside the target folder (`zip_safety.fg`).
- quick-xml 0.36 → 0.42, calamine 0.26 → 0.37, rust_xlsxwriter 0.79 → 0.102
  (RUSTSEC-2026-0194/0195). `xml.parse` joins text split around entity references.
- tonic 0.12 → 0.14; `rustls-pemfile` (unmaintained) replaced by the PEM API of
  `rustls-pki-types` (`fogu:grpc`, `fogu:kafka`, `fogu:security`).

## [0.7.1] - 2026-10-29

### Added

- `loop { … }` — repeats until `break` (or `return`); the same as `while true { … }`.
  `loop` is contextual: elsewhere it is still an ordinary name (`loop.fg`).
- `fogu:crypto` UUIDs: `crypto.uuidv4()`, `crypto.uuidv7()` (time-ordered, monotonic within
  the same millisecond), `crypto.uuidv5(namespace, name)` (namespaces `dns url oid x500` or a
  UUID), `crypto.uuid(version = 4, …)` and `crypto.uuidInfo(text)` → `{ version, variant,
  time }` (`uuid.fg`). `crypto` functions now also accept a `buffer` as data.
- `fogu:ffi`: `ffi.open` resolves the same name on Linux, macOS and Windows — a name without
  an extension gets the platform's prefix and suffix (`"native/x"` → `native/libx.so`,
  `native/libx.dylib`, `native/x.dll`) and another platform's extension is mapped to the
  native one; the error lists every file tried.

### Removed

- `fogu:array`, `fogu:dataframe`, `fogu:ml` — now the `datascience` lib (`libs/datascience`,
  over `fogu:ffi`): `import np from "datascience/array"`. Drops `ndarray`, `smartcore` and
  `sqlx` from the `ai` feature.
- `fogu:serial`, `fogu:modbus`, `fogu:usb`, `fogu:hdmi` and the `hardware` feature — now the
  `hardware` lib (`libs/hardware`): `import serial from "hardware/serial"`. Drops `serialport`
  and `nusb`.
- `fogu:face` — now the `face` lib (`libs/face`): `import face from "face"`. Drops
  `tract-onnx`, `rustface` and the embedded detector model.

- `buffer` — a built-in mutable byte sequence, made with the global `bytes(x, encoding =
  "utf8")` (a str in `utf8 hex base64 base64url latin1`, an int n → n zero bytes, a list of
  byte ints, or a buffer to copy). `typeof(b) == "buffer"`, `buffer` as a type annotation,
  `len(b)`, `b[i]` / `b[i] = n` (ints 0..255), `for x in b` / `for i, x in b`, `==` by content,
  printed as `<buffer 6 bytes: 68 c3 a9 6c 6c 6f>`, JSON as an array of ints. Methods: `text
  toString hex base64 toList copy clone slice get push append write concat indexOf includes
  startsWith endsWith split equals fill clear reverse`, `readU8`…`readF64` and
  `writeU8`…`writeF64` (offset, little-endian unless `bigEndian`). Binary data across the
  standard library now comes back as a buffer (`fogu:net`, `fogu:websocket`, `res.bytes()` of
  `fogu:http`, `zip`, `image`, `protobuf`, `serial`, `usb`, `kafka`); inputs still accept a str
  or a list of byte ints.

- `fogu:foguMQ-client` — client for the FlowMQ v6 wire protocol: numbered channels, pub/sub
  with `*`/`>` wildcards (`subscribe` → `next()`), `publish`/`publishSync`, RPC (`serve` →
  Request `reply`/`fail`, `request`), job queues (`registerWorker` → Job `ack`/`nack`/`extend`,
  `enqueue`), API keys, auto-reconnect. Runs on the shared tokio runtime and waits cooperatively.
- `fogu:grpc` — gRPC servers and clients from `fogu:protobuf` schemas (no code
  generation): unary, server/client streaming and bidirectional methods, metadata,
  deadlines, status codes (`grpc.status`), TLS (`listen(port, { cert, key })`, `https://`),
  `c.stream(...).next()`; each request runs as its own `fg` task (tonic framing + hyper).
- `fogu:socketio` — Socket.IO v5 servers (socketioxide) and clients (Engine.IO v4 over WebSocket),
  compatible with the official libraries: namespaces, rooms, broadcasts, acks
  (`emitWithAck`), auth, several arguments per event; standalone (`io.listen`) or on a
  `fogu:web` app's port (`app.listen(port, { socketio: io })`).
- `fogu:security` — TLS/certificate inspection, `selfSigned`, port scanning with banners,
  DNS/reverse DNS (own resolver, `{ server, timeout }`), HTTP security-header audit with a grade, password strength
  (zxcvbn), TOTP/2FA, secret scanning in text and folders, Ed25519 keys and signatures,
  constant-time comparison, CIDR helpers and a token-bucket rate limiter.
- `fogu:broker` (also `fogu:mq`) — the Fogu broker inside the runtime (KV with TTLs and
  redb persistence, channels, wildcard pub/sub, RPC, API keys), an inline client over an
  in-memory pipe (`b.client()`), clusters (`node`, `peers`, `secret`: messages, RPC routes
  and KV writes cross the nodes). Tested with the Bun, Go and Rust clients in `fogu/client/`
  and a new Python client (`fogu/client/python/fogu_client.py`).
- `fogu:kafka` — Apache Kafka/Redpanda in pure Rust (rskafka): topics, `send`/`sendBatch`
  (keys, headers, partitions, gzip/lz4/snappy/zstd), consumers with `next`/`poll`/`seek`,
  TLS and SASL (PLAIN, SCRAM). Consumer groups are not supported.
- `nats.fogu(config)` / `nc.fogu()` — KV stores on JetStream with watches, `sub`/`pub`
  with handlers, `service` (with auth) and `command`, interoperable with the same API
  written with nats.js.
- `Fogu.signal` — `wait()` keeps the program alive until SIGINT/SIGTERM (or other signals
  and events), `on`/`off`/`emit` handlers for OS signals and the program's own events.
- Embedding: `cargo ffi` (= `cargo build --release -p fogu-ffi`) builds `libfogu_rt`
  (`.so`, `.dll`, `.dylib`) with a C API (`ffi/fogu.h`: `fogu_new eval spawn run_file call
  get set emit on_host free`), `fogu::embed::Runtime` for Rust hosts, `Fogu.host.emit` for
  events to the host. Tested from `bun:ffi`.
- `fogu:ssh`: `s.shell({ pty, cwd, env })` — persistent remote shells (`run` keeps the
  directory and variables; `send`/`expect`/`read`), `s.interactive()`; `FOGU_SSH` picks
  the ssh client.
- `fogu:vm`: `vm.spawn`, `script.spawn`, `ctx.spawn` (each run in its own task), `wait`,
  `cancel`, `vm.all`; contexts run one script at a time (`ctx.mutex` is a `sync.Mutex`).
- `fogu:sync`: `Semaphore(n)`.
- `fogu:http` client: `request`, `patch`, `head`, options (`headers query json form
  multipart body timeout redirects basicAuth bearer`), file uploads (`http.file`),
  `download`, `res.ok/url/bytes()/header()/cookies()`.

- `fogu:html` — HTML parsing with CSS selectors (scraper), Jinja templates (minijinja,
  with folder loaders, `extends`/`include` and a `markdown` filter), sanitizing (ammonia),
  `escape`/`unescape`, HTML → text / Markdown and Markdown → HTML (pulldown-cmark).
- `fogu:webview` — drives Chrome/Edge/Chromium through the DevTools protocol (own client
  over tungstenite): `launch`, `render`, pages with `goto eval click type fill press
  waitFor select screenshot pdf cookies setContent`; browsers are closed at exit.
- `fogu:image` — create, transform, draw (anti-aliased, tiny-skia), text (system fonts),
  SVG (resvg) and HTML rendering, PNG/JPEG/WebP/GIF/BMP/ICO/TIFF, animated GIFs.
- `fogu:plot` — line, scatter, area, grouped bar, histogram and pie/donut charts as SVG,
  PNG, JPEG or WebP.
- `fogu:face` — face detection (embedded SeetaFace model, rustface) and recognition
  (SFace ONNX via tract, downloaded once and checksum-verified), `compare`, face database.
- `fogu:array` (NumPy-style n-d arrays, ndarray), `fogu:dataframe` (pandas-style frames:
  expressions, groupBy, joins, describe, SQL over the frame, plots) and `fogu:ml`
  (smartcore: logistic, kNN, tree, forest, naive Bayes, SVM, linear/ridge/forest
  regression, k-means, split, metrics, scalers, model files).
- `fogu:serial` (serial ports, virtual pairs), `fogu:modbus` (TCP client/server, RTU
  client/slave over serial), `fogu:usb` (nusb: control/bulk/interrupt transfers) and
  `fogu:hdmi` (HDMI-CEC through the Linux kernel API or libCEC's cec-client).
- `fogu:docker` — Docker/Podman: containers, images, networks, volumes, compose projects
  (`services`, `status`, per-service restart/stop/start), Swarm services, Dockerfile and
  compose file writing/editing; `docker.remote(ssh)` runs it all on a server.
- `fogu:service` — systemd units and `service.sh` scripts, install/deploy/control/status,
  locally or over SSH (`{ ssh }`).
- `fogu:zip` — ZIP (AES passwords), tar/tar.gz and gzip; `fogu:protobuf` — `.proto`
  files compiled in pure Rust (protox) and dynamic encode/decode (prost-reflect).
- `fogu:ssh`: `s.mount(remote, local)` (sshfs / SSHFS-Win), through a tunnel or a bastion,
  and `ssh.connect({ jump })`; `fs.remote(ssh)` gives the `fogu:fs` functions on a server.
- A native object may describe itself for `print` (`__display__` field): arrays, data
  frames, figures and models print readably.
- Logo and favicon (`docs/assets/`), used by `docs/docs.html`.

- `http.serve` and `app.listen` accept `"ip:port"` as well as a port: `"0.0.0.0:8080"`,
  `"[::1]:8080"`, `":8080"`, `"localhost:8080"` (IPv6 hosts now bind correctly).
- `./.env` is loaded at startup (`dotenvy`) into `Fogu.env` and `process.env`;
  variables already set win, bad lines are warned about, `FOGU_DOTENV=0` turns it off.
- `fogu:bullmq` — BullMQ job queues on Redis, wire-compatible with BullMQ for Node.js v5
  (on `bullmq-rs`): `queue` (add, bulk, delays, priorities, retries with backoff,
  deduplication, job schedulers, counts, clean, obliterate), `worker` (jobs handed to the
  program: `complete`, `fail`, `progress`, `log`; concurrency, rate limits) and `events`.
- `fogu:vm` — runs Fogu source at run time, like `node:vm`: `runInNewContext`,
  `createContext`/`runInContext`, `runInThisContext`, `Script`, `compileFunction`, with
  `timeout` and `filename`; errors come back as `error` values.
- `fogu:cli` — terminal interaction: prompts (`input password confirm select multiSelect`,
  plain lines without a terminal), styles and colors, terminal control, spinners and
  progress bars, tables and argument parsing (`cli.parse`, on `clap`).
- `fogu build --compile --target <platform>` (`linux-x64 linux-arm64 linux-armv7
  windows-x64 macos-x64 macos-arm64`, aliases such as `raspberry`, or `all`) and
  `fogu build --targets`; `docker/Dockerfile` builds the runtimes into `dist/`.
- `skills/fogu/` — an Agent Skill that teaches AI agents to use Fogu (`SKILL.md`, and
  `stdlib.md` generated with tested examples by `gen_reference.py`), and `llms.txt`.
- `fogu:mqtt` speaks MQTT 5 too (`connect(url, { version: 5, sessionExpiry })`): message
  properties (`contentType responseTopic correlationData messageExpiry userProperties`),
  subscription options (`noLocal retainAsPublished retainHandling`), reason codes in errors,
  `m.version`.
- `fogu:etcd` watches and lease keep-alives are streams (`w.next(timeout?)`, `close()`).

- `fogu:surrealkv` — SurrealKV, an embedded versioned LSM key-value store: MVCC
  transactions (`begin`/`commit`, write conflicts as error values), `scan` by prefix/range,
  `getAt`/`history` of every key, `batch`, checkpoints and encryption at rest (`key`,
  `keyFile`). Stores left open are flushed at exit.

- `scripts/install.sh` (Linux, macOS) and `scripts/install.ps1` (Windows): download Fogu (or
  copy a local build with `--from`/`-From`), put it in `~/.fogu/bin` /
  `%LOCALAPPDATA%\Fogu\bin` and add it to the user's PATH (`--system`/`-System`: for every
  user), with `--uninstall`.
- `Fogu.cores()` / `Fogu.cores(n)` / `Fogu.cores([cpus])`, `--cores`, `FOGU_CORES`: how many
  threads the runtime uses, and pinning to chosen CPUs (Linux, Windows).
- `time.monotonic()` (durations that the wall clock's jumps do not disturb).
- Benchmarks of servers and concurrency (`bench/run_net.fg`): HTTP throughput (with `oha`),
  WebSocket echo, memory per task, concurrent waits and channel round trips, against Python
  (stdlib, aiohttp, websockets) and Bun; the runners record the machine's load.
- MCP (Model Context Protocol) in `fogu:ai`: `ai.mcpServer({ name, version })` with tools
  (`ai.tool` values), resources and prompts, served over stdio (`serveStdio()`, for Claude
  Desktop/Code) or Streamable HTTP (`listen(port, { token })`, origin checks), and `handle()` for
  tests; a failing tool is reported (`isError`) without stopping the server. `ai.mcpClient`
  (stdio `{ command, args }` or HTTP `{ url }`, JSON or SSE answers): `listTools callTool
  listResources readResource listPrompts getPrompt`, and `tools()` gives `ai.tool` values for
  `ai.agent`. Tested with the official TypeScript SDK (server) and
  `@modelcontextprotocol/server-filesystem` (client). `system.readLine()` reads stdin lines.
- `fogu:surrealdb` — a SurrealDB client on the runtime's networking (no SurrealDB crate):
  JSON-RPC over WebSocket (sessions, live queries: `live`/`listen`, `next`, `kill`) or HTTP
  (`POST /rpc`, stateless); `query` (one value per statement, statement errors as error
  values), `select create insert insertRelation update upsert merge patch delete relate run`,
  `signin signup authenticate invalidate use set unset`, `define: true` for SurrealDB 3.
  Tested with SurrealDB 3.3.4.
- `fogu:topcoat` — server-rendered reactive pages for `fogu:web` in the model of Topcoat
  (tokio-rs): `h`/`raw`/`page`, signals (`tc.signal`, tracked server reads rerun the page or
  shard), `@event` handlers, `:attr` bindings and live text in the browser, shards
  (`tc.shard`, `render`, `app.shard`) swapped in place with a DOM morph, procedures
  (`app.procedure` + `call()` in the browser), link navigation, toasts; Topcoat's ndjson
  frame protocol. Its own ~18 KB browser runtime, no build step.
- UI kits: `tc.ui` (Topcoat UI's neutral theme as plain CSS: buttons, cards, stats, forms,
  tables, alerts, tabs, an app shell…) and `tc.shadcn` (the markup of shadcn-rs with its
  stylesheet: also tabs, dialog, accordion, dropdown, tooltip, pagination, avatar,
  breadcrumb, switch). Tailwind CSS: `page({ tailwind: true | "/app.css" })`, the theme
  tokens as utilities (`tc.tailwindTheme`).
- `tc.ui` kit: 35 icons, the Fogu logo and favicon, sparklines, stat cards with an icon, a
  tone and a trend line, empty states, a live indicator, a light/dark switch remembered per
  browser (`page({ theme })`, applied before the first paint); `ask()` confirmation dialogs and
  `copy()` in the browser; icons and a footer in `shell`, `grid({ min })`, `table({ header })`.

- `fogu:broker`: `b.admin(port, { user, password })` — a web management UI built with
  fogu:web + fogu:topcoat: a sign-in page with a session cookie (basic auth for scripts), a
  live overview with traffic per second and trend lines, channels and topics, a key-value
  editor, API keys, confirmation dialogs, light/dark themes and the Fogu logo;
  `b.inspect()` and `b.keys({ prefix })`; traffic counters.

### Changed

- The project is a Cargo workspace: `crates/fogu-core` (lexer, parser, resolver,
  interpreter, JIT, scheduler, the value model and the built-ins every program has:
  str/list/map/buffer methods, the globals, `fogu:math`, `fogu:json`, `fogu:test`, events,
  the shared tokio runtime; a `Host` trait for the standard library), `crates/fogu-std` (the
  standard library by area in `src/native/<area>`, plugged in by `fogu_std::register()`),
  `crates/fogu-pkg` (the package manager) and the root `fogu` package (the CLI, re-exporting
  them as `fogu::runtime`/`fogu::native`/`fogu::pkg`, so the C API and embedders are
  unchanged). The areas are cargo features, all on by default: `network database messaging
  ops hardware ai media rpc` (`base` and `io` are always built); `cargo build --release
  --no-default-features` builds the language with files, processes, sockets and data
  formats only. A module whose feature is off is not importable.
- `fogu:net` rewritten on the shared tokio runtime: `accept`, reads, writes, `recv` and
  `tcpConnect` wait cooperatively, so they no longer block the other `fg` tasks.
  **Breaking:** `read(n = 64 KiB)`, `readExact(n)`, `readAll()` and `recv(n)` return a
  `buffer` (they returned a lossy UTF-8 str), `read`/`readLine` return `nil` at the end of the
  stream (`readLine` returned `""`), `UdpPacket.data` is a buffer (`text` has the str, `from`
  the sender). New: `readExact`, `readText(n)`, `tcpConnect(addr, timeout?)`,
  `accept(timeout?)`, `write`/`writeLine` return the bytes written, `setTimeout(d)` takes a
  duration or int ms; fields `peer localAddr open`, listener `port`.
- `fogu:websocket` rewritten: every connection is a task on the shared tokio runtime (no OS
  thread per connection, no 2 ms polling); `next`/`accept` are woken when data arrives.
  **Breaking:** a binary message's `data` and `bytes` are buffers (`data` was a str and
  `bytes` a list of ints); `text` is always a str. `send(buffer)` sends a binary frame.
  `app.ws` routes of `fogu:web` run the WebSocket on the upgraded HTTP connection itself (no
  loopback socket bridge).
- HTTP server (`fogu:web` `app.listen`, `fogu:http` `serve`): requests are served as soon as
  they arrive, also while the program waits in `time.delay(...)` or on a channel (before: only
  between calls, so a `while true { time.delay(100ms) }` loop added up to 100 ms per request),
  and each request's handler runs in its own task, so a handler that waits (a query, an HTTP
  call, `time.delay`) does not hold the others. 64 keep-alive clients: with
  `Fogu.signal.wait()` 11.9k → 27.1k req/s (p50 4.95 → 1.46 ms); with the
  `time.delay(100ms)` loop 1.2k → 24.9k req/s (p99 112 → 15 ms). WebSocket echo (50
  connections): 15.1k → 28.8k messages/s.
- Interpreter: strings are reference-counted copy-on-write (reading a variable, passing an
  argument or iterating no longer copies the text); `s = s + x` / `s += x` appends in place;
  `s[i]` and `s.len()` are O(1) on ASCII text; loop bodies reuse their scope between
  iterations; scope lookups use FxHash; finished `fg` tasks give their stack back to a pool
  (no mmap/munmap per task or per Socket.IO event); on 32-bit targets a task reserves 2 MB of
  stack instead of 32 MB. 100k string appends 1.74 s → 0.04 s, 40k string indexing 3.36 s →
  0.03 s, iterating a 200k list ×10 3.98 s → 0.98 s, 100k `fg` spawn + finish 2.13 s → 0.18 s.
- Memory per parked `fg` task: ~9.3 KB → ~5.2 KB (100k parked tasks: 925 MB → 525 MB). The
  interpreter's `eval` / `exec` / `call_value` are small dispatchers and each kind of
  expression, statement and callee has its own non-inlined method, so a call costs ~1.8 KB
  of native stack instead of ~3 KB (`eval` 1208 → 488 bytes); recursion inside a task goes
  ~11k → ~19k levels deep. No measurable change in speed.
- Cross builds for ARM Linux from x86_64: OpenSSL is vendored for the ARM Linux targets and
  `.cargo/config.toml` sets the linkers, so `cargo build --release --target
  aarch64-unknown-linux-gnu` (or `armv7-unknown-linux-gnueabihf`) works with only
  `gcc-aarch64-linux-gnu` / `gcc-arm-linux-gnueabihf` installed.
- Memory per `fg` task: ~25 KB → ~9 KB. Task stacks opt out of transparent huge pages
  (`MADV_NOHUGEPAGE`, Linux), so a first fault no longer commits a 2 MB page, and the JIT
  answers calls of functions it already rejected before entering its compile path (which
  touched an extra stack page in every task).
- `fogu:broker` stores KV and API keys in SurrealKV (a folder) instead of redb; writes go in
  order through a background writer and are flushed when the program exits. A redb file
  from an earlier version is converted on open (kept as `<db>.redb.bak`).
- Benchmarks against Python and Bun (`bench/`: the same 8 programs in `.fg`, `.py`, `.js`,
  `fogu bench/run.fg` checks their outputs and times them; `docs/benchmarks.md` and the docs
  site page are generated from the results by `docs/tools/gen_bench.py`).
- Guides in the docs site: 13 step-by-step guides (CLI tool, REST API, Topcoat app,
  concurrency, errors, storage, realtime, broker, automation, AI, embedding, deploy); their
  programs live in `examples/guides/` and are run by `docs/tools/gen_guides.py`.
- Native modules are built on their first import instead of at startup: running a script
  went from ~50 ms to ~9 ms (Python 3.10: ~20 ms, Bun: ~19 ms on the same machine), and the
  spec suite from 26 s to 16 s.

- Dependency versions aligned so the tree no longer carries two copies of the same crates:
  `scraper` 0.29 (one html5ever with `ammonia`), `aes-gcm` 0.11 (shared with SurrealKV),
  `ndarray` 0.17 (shared with tract), `resvg` 0.48 (the image codecs of `image`): 616 → 599
  crates. Data encrypted with `crypto.encrypt` before still decrypts.
- `Fogu.signal.wait()` answers `fogu:web`/`fogu:http` requests while it waits (it used to
  leave them hanging); the HTTP server thread wakes the scheduler when a request arrives.
- Fewer dependencies (726 → 660 crates on Linux): the Socket.IO client (rust_socketio),
  DNS (hickory-resolver), etcd (etcd-client), SMTP/MIME (lettre), MQTT (rumqttc) and AMQP
  (lapin) are now Fogu's own code on the runtime's networking (`websocket::dial`, the
  shared tokio runtime, tonic + the official etcd protos). The Fogu APIs are the same;
  each was checked against a real server (socket.io 4.8, public DNS, etcd 3.5, a Python
  SMTP server with STARTTLS/TLS/AUTH, Mosquitto 2.0 with v3 and v5, RabbitMQ 3.13).
- The Socket.IO client uses the WebSocket transport only (`transport: "polling"` is an
  error); like the JavaScript client, the url's path is the namespace.

### Fixed

- `fogu:net`: `readLine` lost the data buffered after the line (two lines in one packet gave
  only the first); `read` corrupted binary data (it was decoded as UTF-8).
- WebSocket connections waited up to 15 ms to send each message (the I/O thread only sent
  between reads with a timeout) and did not wake the program when one arrived: on Unix the
  thread now sleeps in `poll()` on the socket and a wake-up pipe. Echo throughput went from
  ~1,600 to ~19,000 messages/s (50 connections).
- `fogu:web`: requests given to `app.handler()` (tests) are now the same `Request` object as
  real HTTP ones, so `ctx.req.json()`, `form()` and `bytes()` work in tests too (a map body is
  sent as JSON); a handler or middleware that does `return value, error(...)` goes to
  `onError` instead of answering `[null, "<error>"]`.
- `list.sort()` was a binary insertion sort: O(n²) element moves, so sorting 300k numbers took
  minutes. It is now a stable merge sort with the same results and comparator rules; lists of
  only integers, only strings or only numbers use the standard library's sorts.
- `json.stringify` wrote invalid JSON for control characters (`\u{1b}` instead of `\u001b`)
  and for NaN/infinity (now `null`); `json.parse` accepted any character where an object key's
  opening quote belongs and dropped `\ud83d\ude00`-style surrogate pairs. Both were rewritten:
  one output buffer, a byte parser without copying the text (JSON about 30% faster).
- `list.join()` writes into one buffer.
- Ctrl+C / SIGTERM left sshfs mounts mounted, browser processes running and the last
  SurrealKV/broker writes unflushed: once such a resource exists, the signal runs the
  cleanup before the program ends (exit 130/143); a program that handles the signal with
  `Fogu.signal` keeps control. The `Fogu.signal` exit path cleans up too.
- `ssh.mount`: `unmount()` no longer waits while holding the object (another task using it
  panicked); on Windows the local side must be a drive letter, a key other than
  `~/.ssh/id_rsa` and `readonly` are refused (SSHFS-Win would ignore them); IPv6 hosts
  without a user are bracketed. Tested with sshfs 3.7.1 against OpenSSH 8.9.
- `fogu:surrealkv`: stores left open are flushed at exit (writes were lost); commits wait
  outside `call`, so several tasks can use one store.
- `fogu:socketio` server handlers ran out of order under load (socketioxide spawns each
  one); messages are numbered when they arrive and dispatched in order.
- `fogu:etcd` `watch`/`keepAlive` returned only the first event, and the module built its
  own tokio runtime.
- `security.dns` failed for large answers (TXT of big domains): truncated UDP answers are
  retried over TCP.
- `fogu:rabbitmq`: a wrong password is reported as `ACCESS_REFUSED` instead of a reset
  connection.

- The current file and line of each `fg` task are kept across task switches: an error in
  the main program after a task yielded could be reported with the task's file and line.
- `fogu:vm` timeouts were global: a `vm` run with a timeout that yielded made every other
  task time out (and lose the JIT); deadlines are now per task.
- `http.post(url, map)` sent JSON as `text/plain`.
- `fogu:fogumq`: a forwarded RPC call whose id matched a pending request of the client was
  taken for the reply (the broker now numbers forwarded calls apart, and the client treats
  `CALL` frames as calls).

### Removed

- `fogu:desktop`, `fogu init --desktop`, `fogu desktop dev|build|doctor`, the `desktop`
  cargo feature and the wry/tao dependencies (they were never in a release).
  `fogu:webview` (the Chrome DevTools driver) stays.

## [0.7.0] — 2026-10-10

### Added

- `fogu fmt` — formats `.fg` files in a single style (indentation, spacing, blank lines);
  strings and comments are kept, and every file is verified against the lexer before it
  is written. `--check` for CI, `-` for stdin.
- `Fogu.watch(paths, { recursive, debounce })` — file system events (`create modify remove
  rename`) through `w.next(timeout?)`.
- `fogu:ffi` — calls C functions of native libraries (`ffi.open("c").func("strlen", ["str"],
  "usize")`), with buffers for out-parameters.
- `fogu:playbook` and `fogu play` — Ansible-style configuration management: inventories,
  plays, idempotent tasks (`shell command copy template file lineinfile package service
  debug set_fact fail wait_for`), `when`, `loop`, `register`, handlers, `--check`, tags,
  limits, facts; over SSH or locally (also on Windows), hosts in parallel.

## [0.6.0] — 2026-10-10

### Added

- `fogu:web` serves **static files and SPA builds** (`app.static(prefix, dir, { spa, maxAge })`:
  ETag/304, `Cache-Control`, `index.html` fallback for React/Vue/Svelte routes), **uploads**
  (`ctx.req.form()` with multipart files: `save(path)`, `text()`, `bytes()`), **downloads**
  (`web.file(path, { download })`), **Server-Sent Events** (`web.sse()`) and **WebSocket**
  routes (`app.ws(path, …middlewares, (ws, ctx) => …)`, built on `fogu:websocket`).
  `app.listen(port, { host, maxBody, quiet })`; request bodies are binary-safe.
- `fogu:websocket` — client (`ws://`, `wss://`) and standalone server.
- `fogu:mail` — SMTP (Gmail, Outlook, Yahoo, iCloud, SES… presets) and the APIs of
  Resend, SendGrid, Mailgun, Postmark, Brevo, MailerSend and Mailjet; attachments, inline
  images, a `console` provider.
- `fogu:ai` — chat, streaming, tools, agents, models and embeddings for OpenAI-compatible
  APIs (OpenAI, Groq, OpenRouter, DeepSeek, Mistral, xAI, Ollama, LM Studio…), Anthropic and
  Gemini.
- `fogu:shell` — a POSIX-style shell (pipes, redirections, `$VAR`, `$(…)`, globs) with the
  usual Linux commands built in, so scripts run the same on Windows.
- `fogu:s3` (AWS S3, MinIO, R2… with Signature V4, presigned URLs), `fogu:redis`
  (every command as a method, pipelines, transactions, pub/sub), `fogu:nats` (with
  JetStream), `fogu:rabbitmq` (AMQP 0-9-1, publisher confirms), `fogu:mqtt`.
- `fogu:regex`, `fogu:crypto` (hashes, HMAC, AES-256-GCM, argon2 passwords, random,
  base64/hex), `fogu:log` (levels, fields, child loggers, text/JSON, files).
- Data formats: `fogu:csv`, `fogu:excel` (xlsx read/write), `fogu:yaml`, `fogu:toml`,
  `fogu:xml` — text or files to Fogu values and back.
- `fogu build --compile` embeds data files (`"embed"` in fogu.json, `--embed <glob>`);
  `Fogu.asset(path)` finds them (also when running from the sources).
- `Fogu.write(...)` (print without a newline).
- `fogu:kv` stores maps.
- The standard library reference in `docs/docs.html` lists every function with its
  parameters and examples with their real output (`docs/tools/gen_reference.py`).

### Changed

- Waiting I/O no longer stops the other `fg` tasks: `http` client calls,
  `process.run`, `fogu:shell` (and its `sleep`), `ssh.run/upload/download` and `sql`
  statements run on a shared tokio runtime / thread pool while the task waits.
  Programs without `fg` run them inline, as before. The scheduler is woken by
  finished I/O instead of polling every 2 ms.
- Smaller binary and fewer dependencies: `ureq` replaced by `reqwest` (one TLS stack,
  native-tls; `rustls`/`ring` are gone), `full` features of tokio/hyper/hyper-util and
  the default features of reqwest/sqlx (macros, migrate, http2) dropped, `notify` 8.
  `[profile.release]` strips symbols and uses thin LTO (49 MB → 35 MB on linux-x64);
  `cargo build --profile dist` (fat LTO, one codegen unit) gives the smallest binary.
  Debug builds keep only line tables (faster linking).
- `fogu:fogumq` now speaks the Fogu broker protocol (17-byte header, JSON
  payloads, `fogu://token@host:port`): `kv`, channels (`join send onMessage
  members`), pub/sub, RPC (`act`/`call`) and `apikeys`. The v3 API (`fogumq://`,
  `request serve enqueue worker`, `matchTopic`) was removed.
- `time.delay`, `time.sleep` and `Fogu.sleep` let the other `fg` tasks run while they wait
  (they used to block every task).
- Dependencies are compiled with optimizations in debug builds.

### Fixed

- `http.serve` crashed on every response after the web server changes of this version.
- `fogu:nats` disconnected after 5 idle seconds on Windows (a socket timeout was set on a
  cloned handle).

## [0.5.0] — 2026-10-10

### Added

- `fogu:orm` — a native Prisma-style ORM over SQLite, PostgreSQL and MySQL:
  `create_client({ schema: { provider, url, models }, migrate: "auto", log })`;
  per model `create createMany findMany findFirst findUnique update updateMany
  upsert delete deleteMany count`; `where` (`equals not in notIn lt lte gt gte
  contains startsWith endsWith mode AND OR NOT`), `select`, `orderBy`, `take`,
  `skip`, nested `include` of one-to-many / many-to-one / one-to-one relations
  (one query per level); defaults `"now"` / `"uuid"`; `{ increment, decrement,
  multiply, divide, set }` updates; `migrate: "auto"` creates tables with
  foreign keys and adds new columns.
- `fogu:web` middleware: `use(fn)`, `use(prefix, fn)`, per-route middleware
  `get(path, mw…, handler)`, `after((ctx, res) => …)`, `onError((ctx, err) => …)`;
  a middleware returning a response stops the request; `ctx.set.status` /
  `ctx.set.headers`; `ctx.query`, `ctx.headers`, `ctx.body`; `web.cors()`,
  `web.logger()`, `web.redirect()`; `head`/`options` routes.
- `fogu:jwt` — `sign`, `verify` (`issuer audience subject algorithms leeway
  maxAge`), `decode` with HS256/HS384/HS512, and `jwt.middleware(secret)` for
  `fogu:web` (`ctx.user`, or 401).
- `fogu:ssh` — commands, scp `upload`/`download`, local (`-L`) and remote (`-R`)
  tunnels over the system OpenSSH client, with key or password authentication.
- `fogu:scylla` — ScyllaDB/Cassandra client: prepared statements with typed
  parameters, collections, UDTs, address translation for nodes behind Docker.
- `fogu:fogumq` — FoguMQ broker client (protocol v3): pub/sub with `*`/`>`
  wildcards, request/reply, job queues (`ack nack extend`), API keys.
- Native objects can implement asynchronous methods (`FoguObject::start_async`),
  polled cooperatively so other `fg` tasks keep running.
- Any keyword can be a map key: `{ select: …, default: … }`.

### Changed

- `app.get(...)` and the other `App` methods return the same app, so chained
  calls register on it (they used to modify a copy). Several apps can serve at
  once (each handler is bound to its app); `app.store` is shared between requests.
- Middleware errors are no longer ignored: they go to `onError` or become a 500.

## [0.4.0] — 2026-10-10

### Added

- `fogu:fs` — `readText readLines writeText append exists isFile isDir mkdir
  remove removeAll copy move list stat glob cwd tempDir`.
- `fogu:path` — `join dirname basename stem extname normalize isAbsolute absolute`.
- `fogu:process` — `run(cmd, args, {cwd, env, input})` → `{ok, code, stdout, stderr}`,
  `shell`, `env`, `setEnv`, `cwd`, `chdir`, `exit`, `pid`, `os`, `arch`, `args`.
- `fogu:sync` — `Mutex`, `WaitGroup`, `Once`, `Atomic`; blocking operations
  yield cooperatively to the other `fg` tasks (deadlocks are reported).
- `fogu:test` and the `fogu test` command: `*.test.fg` files, `test`, `skip`,
  `expect(v).toBe/toEqual/toContain/…`, `.not`, `-t` filter.
- The global `Fogu` object (spec §45): `file env args sleep exit hash glob run sql version os`.
- Arrow functions accept a return type: `(x): int => x * 2`.
- CLI integration tests (`tests/cli.rs`) for `init`, `test` and `build --compile`.

### Changed

- `?` keeps the declared return type: in `fn f(): error` it returns just the
  error instead of the `(nil, err)` pair.

### Fixed

- A `<-` at the start of a line is a receive that begins a new statement (it
  was parsed as a send continuing the previous line).
- `db.driver` for `sqlite::memory:` is `sqlite`.

## [0.3.0] — 2026-10-10

### Added

- **Syntax**: template strings `` `Hello, ${name}` ``; durations `500ms 2s 5m 1h 1d`
  (`duration` type); optional access `?.` short-circuiting the whole chain; arrow
  functions `(x) => x * 2`; default parameter values; variadic parameters
  `...args`; `for k, v in map` and `for i, x in list`; `export struct`.
- **Types**: annotations on parameters, return types and `let`/`const`, checked
  at runtime (`int?`, `A | B`, `(int, error)`, `list<T>`…); structural
  `interface`; generics `fn f<T>`, `struct S<T>`, `new S<int>()` (erased).
- **Semantics**: `equals(other)` on structs for `==`/`!=`; `_x` names private to
  the module (imports, `module._x`, struct fields and methods); `timeout(d)` for
  `select`.
- **Errors**: operational errors of native functions (IO, network, SQL, JSON,
  HTTP) are `error` values — they work with `?` and `const [v, err] = f()`.
- **Static checks** before running and in `fogu check`: undefined variables (with
  a "did you mean" suggestion), use before declaration, unknown types, `?` in a
  function whose return type has no `error`, non-exhaustive `match`; unused
  variables are reported as warnings by `fogu check`.
- **Diagnostics** in the spec §58 format: `error[E0201]`, `--> file:line:column`,
  excerpt with `^^^` and `= help:`.
- `fogu build --compile`: standalone executable with the program, its modules
  and its packages embedded.
- `fogu init` also creates a `.gitignore`.
- `--strict`: an error in an `fg` task terminates the process.
- `http.text/json/html` and `web.text/json/html` accept `{ status, headers }`.
- Conformance suite `tests/spec/` (`cargo test`), each test runs with and without the JIT.
- Official HTML documentation ([docs/docs.html](docs/docs.html)), `LICENSE` (MIT),
  `CONTRIBUTING.md`, this `CHANGELOG.md`.

### Changed

- The whole project (messages, CLI, documentation, examples, tests, comments) is in English.
- Redeclaring a name in the same scope is an error (the REPL still allows it).
- Constructors accept fewer arguments (the rest are `nil`/default).
- `?.` is now optional access; to propagate and then access use `(f()?).field`.
- Errors inside functions of another module point to that module's file.
- Standard Rust project layout: `src/lib.rs` + `src/main.rs`, tests in
  `tests/`, benchmarks in `benches/`, specification in `docs/spec.md`, design
  notes in `docs/design/`. The package was renamed to `fogu`.

### Fixed

- `json.stringify` writes the keys in order (deterministic output).
- `http.text("…", { status: 404 })` answered 500.
- `fogu:sql` uses a single persistent connection: transactions (`begin`/`commit`/`rollback`)
  now apply to the following statements, and `sqlite::memory:` keeps its tables.

## [0.2.0]

- Interpreter with positioned errors, `error`/`?`/`panic`, collections with
  methods, random `select`, cooperative `fg` tasks with deadlock detection.
- Cranelift JIT for numeric code (functions and OSR loops).
- Bun-style CLI, REPL and git-based package manager with `fogu.lock`.
- Modules `fogu:math json system time net cron events kv sql http web`.

Detailed history: [docs/analysis.md](docs/analysis.md).
