# Fault harness

Design note for step 3 of [../maturation-post-0.8.11.md](../maturation-post-0.8.11.md):
how failures of devices and of the native boundary are made repeatable, and how every run
records the same things. Written on 2026-12-12 from a review of what exists; what was run
and what was only read is said for each point. Nothing here adds to the language.

## 1. Injectors

All four can be written in Fogu today.

| | Injector | Simulates | Plugs in | State |
|---|---|---|---|---|
| A | Scripted RTU device | silence, a truncated frame, a wrong CRC, a wrong function code, late or duplicate answers, garbage, the peer closing, a peer that never reads | a task on one end of `serial.pair()`, the other end given to `modbus.rtu` | run; first cases are `../libs/hardware/tests/faults.test.fg` |
| B | Scripted TCP device | the same, a refused connection, a close in the middle of a frame, a length of 65535, a stall | a `net.tcpListen` task and `modbus.connect` | run; six cases in `faults.test.fg` and the soak `../libs/hardware/tests/soak_tcp.fg` (both written, not yet committed in `libs`) |
| C | Request shim | a delay, a forced error, a forced fatal answer, an answer that is not JSON, a job that never ends, on any operation | `request()` in `../libs/hardware/_native.fg`, the one place every operation passes | not built (it needs a test-only hook in the library, or `setLibrary()` pointing at a stub). Scenario 4 was run without it: a read of 30 s on a virtual port nobody writes to is a job that does not end |
| D | Faulty C library | a null return, a callback from another thread, a long block, an abort or a segmentation fault (in a child process) | `ffi.open(path)` | built and run: `tests/faults/faulty.c`, `ffi_case.fg`, `ffi_faults.fg` (needs `cc`) |

Later, because it needs native code: faults inside the built-in `modbus.server` and
`rtuServer`, which answer from tables. A and B make it unnecessary at first.

## 2. The record

One JSON line per event, appended to `out/<run>/events.jsonl`:

`t_ms run engine scenario seed src kind op fault outcome err lat_us rss_kb cpu_s handles workers`

`kind`: `inject op error restart sample verdict`. `outcome`: `ok err fatal hang`.

| Field | Comes from |
|---|---|
| `t_ms`, `lat_us` | `time.monotonic()` |
| `rss_kb`, `cpu_s` | `ps`, as `usage()` in `tests/apps/ledger/main.fg` (Unix only) |
| `handles` | `serial.handles()` |
| `workers` | `sync.testLiveWorkers` (test hooks) |
| `restart` | the supervisor's `onEvent` |
| `err` | the message of the error value |
| `seed` | `math.seed(n)`; the ledger has `--seed` since 2026-12-12 (printed, kept in `out/<engine>/seed`; the same seed gives the same plan of crashes, checked on two runs: 17 injections alike). The timing of each still depends on the machine |

## 3. First scenarios

In the order of what they are expected to find. Each passes on something a script checks.

1. **RTU fault matrix** (A, three engines): every call returns within its timeout plus
   200 ms, the error has the expected text, the output is the same on the three engines,
   `handles` goes back to where it was, nothing hangs under a 5 s watchdog.
   Started: `faults.test.fg`, 6 cases, 28 of 28 on each engine (macOS).
2. **TCP disconnect and reconnect soak** (B, 10 minutes, the device killed every N
   seconds): every fault is an error value, a new `connect` succeeds within a stated time,
   memory and `handles` are flat between the first and the last quarter. The library has
   no reconnect: the application owns it.
   Run on 2026-12-12 (`soak_tcp.fg 600`, seed 20261212, macOS, the JIT): 5 502 connections,
   3 949 faulty polls each an error value in time, 4 710 healthy polls each answered, no
   connection slower than a second, 0 handles left, memory 13.3 MB in the first quarter and
   13.9 MB in the last. One run, one machine, one engine.
3. **A poller worker under a supervisor**, with the faults of A and B and crashes of the
   worker: restarts equal crashes, no worker left at the end, `handles` where it was, no
   call stuck.
4. **A task that ends while it waits** (C, a job that never ends), 1 000 times: the
   process exits with 0, threads and memory stay bounded. By reading
   `../libs/hardware/native/src/lib.rs`, a job whose waiter is gone stays in the job table
   and its thread keeps the port's lock: not run yet.
5. **Negative tests of the native boundary** (D, each in a child process): an error value
   or a documented exit code, never a signal in the parent; the same text and line on the
   three engines.

## 3.1 Results of scenarios 3, 4 and 5 (2026-12-13)

Tree of `71e62a9` (0.8.12 plus the local commits); macOS x86-64 unless said. The scripts
and their output files say what was injected; each row below is what a script printed.
Nothing in the runtime or in the libraries was changed for these runs.
The verdict lines are kept in `tests/faults/results/2026-12-13.jsonl`.

### Scenario 3: a supervised poller (`../libs/hardware/tests/soak_supervised.fg`, `_poller.fg`)

Expected: every poll of a healthy device answers, every faulty one is an error value in
time, no call is stuck, one restart per crash, no worker and no native handle left, memory
flat. Injected: on the device, after 0–12 good answers a connection fails in one of five
ways (closed, half a header, a length of 65 535, garbage, a stall of 2 s); the worker is
ended every 0.3–2.3 s by a panic or by `process.exit` (test hooks). Seed 20261213.

| Run | Polls | Device faults | Wrong | Stuck | Crashes | Restarts | Workers left | Handles left | Memory, first → last quarter |
|---|---|---|---|---|---|---|---|---|---|
| interpreter, 120 s | 7 219 | 996 | 0 | 0 | 95 | 95 | 0 | 2 | 19.4 → 50.4 MB |
| JIT, 120 s | 7 174 | 994 | 0 | 0 | 93 | 93 | 0 | 2 | 20.9 → 52.2 MB |
| VM, 120 s | 7 303 | 1 004 | 0 | 0 | 93 | 93 | 0 | 1 | 21.1 → 52.8 MB |
| control, no crashes (JIT) | 7 347 | 1 015 | 0 | 0 | 0 | 0 | 0 | 0 | 15.0 → 15.6 MB |
| control, no device faults (JIT) | 885 565 | 0 | 0 | 0 | 91 | 91 | 0 | 92 | 20.3 → 57.4 MB |
| control, neither (JIT) | 916 715 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 14.5 → 14.7 MB |

Ten minutes on the JIT, same seed: 35 236 polls, 4 931 device faults, 0 wrong, 0 stuck, 477
crashes and 477 restarts, no worker left, 14 handles left, memory 38.8 MB in the first
quarter and 189.3 MB in the last. It does not pass, for the two reasons below.

- **Held:** every fault of the device was an error value in time (five texts, the same on
  the three engines: `invalid response length 65535`, `the connection was closed`, `timed
  out waiting for the response`); no call lasted 3 s; the supervisor made exactly one
  restart per crash and ended as `closed`; no worker was left.
- **Not held, and where it comes from** (the controls separate it): memory and handles grow
  with the *ends of the worker*, not with the faults of the device.
  - **A native handle is left by every worker that ends with a connection open** — ended by
    a panic, by `process.exit` or by `close()`: 10 of 10 in each case in a separate check,
    still there 10 s later. The library's handle table belongs to the process; nothing
    releases what an ended worker held. (The full runs leave only 1–2 because the poller is
    mostly between connections when it is ended; without device faults it is 92 of 91
    crashes plus the last worker.) Layer: the library, with a question for the runtime —
    a worker has no "when I end" hook a library could use.
  - **A worker that ends does not give back the memory of the files it imported.** Without
    any library: 100 workers whose program imports one file of 2 000 small functions
    (184 KB of source) left 5.6 MB each — 590 MB — on the interpreter, the JIT and the VM,
    on macOS and on Linux x86-64, and on the released 0.8.12. The same functions written in
    the worker's own file: about flat (41 KB per worker on macOS, none on Linux). Importing
    only `fogu:` modules: flat. So what is not freed is the imported file modules, in
    proportion to their size (about 370 KB per worker for the hardware library, the growth
    seen above). Layer: runtime. `docs/architecture/fde-supervision.md` says an ended
    worker's heap is freed; for imported files that does not hold. The cause was not looked
    for in the code.
  - Smaller, measured on the way: each foreign function a worker declares leaves about
    8 KB when the worker ends (200 workers, one function: macOS and Linux).

Limits: one device on the loopback, one worker, one seed; the order of the device's draws
and the chaos draws depends on timing, so the seed repeats the plan of crashes but not
which poll meets which fault. Not run on Linux (the library's native part is not built
there) nor on Windows.

### Scenario 4: waits nobody will satisfy (`../libs/hardware/tests/abandoned.fg`)

Fogu has no way to cancel one task from outside, so "a task that ends while it waits" was
run as the two cases that exist: the owner closes the port under the waiting task, or the
program reaches its end with tasks still waiting. Injected: a task reads for 30 s from one
end of `serial.pair()` whose other end never writes.

| Mode | Rounds | Tasks that returned | With | Slowest return | Handles left | Threads start → peak → end | Memory start → end | Exit |
|---|---|---|---|---|---|---|---|---|
| ports closed 2 ms later — interpreter | 1 000 | 1 000 | `serial: read failed: Broken pipe` | 101 ms | 0 | 2 → 4 → 4 | 9.7 → 10.5 MB | 0, at once |
| the same — JIT | 1 000 | 1 000 | the same | 108 ms | 0 | 2 → 5 → 5 | 9.7 → 10.9 MB | 0, at once |
| the same — VM | 1 000 | 1 000 | the same | 116 ms | 0 | 2 → 4 → 4 | 9.9 → 11.2 MB | 0, at once |
| nothing closed — JIT | 100 | 62 (their 30 s passed during the run) | an empty read | 30.6 s | 200 | 2 → 68 → 68 | 9.6 → 13.2 MB | 0, at once, 38 still waiting |

- **Held:** closing the port ends the wait within about 0.1 s with an error value, 1 000
  times, with no handle, thread or memory left; the process ends with 0 with waits open.
  What the note of 2026-12-12 expected from reading the native code (a job left in the
  table, its thread keeping the port's lock) did not happen on the virtual pair.
- **Found: every task waiting on the device holds the interpreter thread 10 ms at a
  time.** With waits left open, a `time.delay(2ms)` of another task took 121 ms with 10
  tasks waiting, 361 ms with 30, 715 ms with 60 — about 12 ms per waiting task — and each
  wait keeps one native thread. The library waits "cooperatively" by blocking in the
  native call for a slice of 10 ms and then yielding (`_objects.fg`, `SLICE`); it has no
  way to park a task until a native thread wakes it. Layer: the library; what it lacks is
  an FNI way to wait without blocking (a question for the native interface, not a defect
  of the scheduler). One slow device is unnoticed; tens of them are not.

Limits: a pseudo-terminal is not a UART (§4): whether closing a real port ends a read is
not shown. macOS only.

### Scenario 5: the native boundary used wrongly (`tests/faults/ffi_faults.fg`)

Each case in a child process, on each engine; the three engines agreed in every case, on
macOS x86-64 and on Linux x86-64 (same outcomes; only the system's text for a missing
symbol differs).

| Case | Outcome (child) |
|---|---|
| a C function returns NULL as `str` / as `*i32`; `ffi.string(nil)` | `nil`; exit 0 |
| `ffi.read(nil, "i32")` | stops: `ffi.read: NULL pointer`; exit 1 |
| a symbol the library does not have | error value naming the file and the symbol; exit 0 |
| a library that does not exist | error value; exit 0 |
| a text where `i32` is declared | stops: `add: argument 1 must be I32, got 'str'`; exit 1 |
| one argument missing | stops: `add expects 2 arguments, got 1`; exit 1 |
| `int32` as a type name | accepted (the sized names are aliases) |
| a callback on the caller's thread | 42; exit 0 |
| an error inside a callback | the C call fails with it: `division by zero`; exit 1 |
| a callback called from another thread | C gets 0, the Fogu function does not run, one line on stderr; exit 0 |
| a callback called after `close()` | C gets 0, one line on stderr; exit 0 |
| a C call that blocks for 1 s | no other task runs meanwhile; exit 0 |
| `abort()` in C | the child ends by signal 6 |
| a read of address 0 in C | the child ends by signal 11 |

- **Held:** wrong use is an error value or a programming error with the same text on the
  three engines; nothing but the two faults *inside C* ends the process by a signal.
- **Found, small:** the line reported for a callback called from another thread is the one
  of a closed callback (`ffi: a closed callback was called (returning 0)`): the callback
  was open. The type in `must be I32` is the internal spelling, not the `i32` the program
  wrote. Layer: standard library (messages). **Fixed 2026-12-13** (validated on macOS, three
  engines, by this harness and `tests/spec/ffi_type_message`): a slot the calling thread never
  had is reported as `a callback was called on a thread that did not create it`, an emptied
  one as closed, and the type is written `i32`. No behaviour changed: the callback still
  returns 0. Three neighbouring texts (`cannot read a 'Buffer'`, `cannot write … as I32`)
  still use the internal spelling: seen, not changed.
- **As documented, now measured:** a foreign call that blocks holds every task of the
  thread; a crash in C is the end of the process — the reason to keep such a library in a
  `sync.Worker` or a child process (`process.spawn`).

Not covered: a callback kept and called after the program moved on from another thread
under load; a C function that writes past a buffer; Windows.

### Read across the three scenarios

| Finding | Kind | Layer | Evidence |
|---|---|---|---|
| Device faults are error values in time, the same on the three engines | held | library | scenario 3, 2 994 faults in the three 120 s runs; scenarios 1–2 before |
| Supervision: one restart per crash, no worker left | held | library (supervisor) on the runtime | scenario 3, 281 crashes in the three 120 s runs |
| An ended worker keeps the memory of the files it imported | implementation defect | runtime | 5.6 MB per worker for 184 KB of source; three engines, macOS and Linux, also 0.8.12 |
| An ended worker's native handles stay | undefined contract (who releases what a worker held) | library and runtime | 10 of 10, three ways of ending |
| A task waiting on a device holds the thread 10 ms per turn | known limit of the library's design, not measured before | library; needs an FNI answer | 12 ms per waiting task on every other task |
| A foreign call that blocks holds every task | documented limit | standard library (`fogu:ffi`) | scenario 5 |
| Two misleading texts on the native boundary | defect, small | standard library | scenario 5 |
| Closing a port ends the waits on it | held on a virtual pair | library | scenario 4, 1 000 of 1 000 |

What this says for a supervised process that restarts workers for days: the supervisor
does its part, and each restart costs memory that never comes back (in proportion to the
worker's imported code) plus whatever handles the worker held. That is the first thing to
fix before a long soak can pass; it is a runtime change and was not made here.

## 3.2 Why an ended worker keeps its imported files (cause, 2026-12-13)

No code was changed. Three more runs of the same measurement (100 workers closed normally,
macOS x86-64, default engine), the imported file varied:

| The imported file holds | Left per worker |
|---|---|
| 2 000 exported constants (lists and maps), no function | 63 KB |
| the same constants and **one** exported function | 1 770 KB |
| 2 000 functions, none exported, and one constant | 5 435 KB |

One function is enough to keep the whole file; whether it is exported does not matter.

What the code does (`sync.rs`, the end of a worker's thread): the interpreter is dropped,
then `Environment::release_context` is called for the worker's **global scope only** — it
empties that scope, because "the program's functions hold its globals and the globals hold
them". Every imported file has a scope of its own (`module.rs`, `Environment::new_module`),
and the functions defined in it hold that scope in the same way. Nothing empties those
scopes: once the interpreter is gone, each is an island that holds itself — its functions,
its constants, and the parsed code the functions point to. A file with no function has no
such cycle and is freed, which is what the first row shows. The match between this reading
and the three rows is the evidence; no allocation was traced.

Also kept per loaded file, on the worker's thread and so freed with it (not part of the
growth): the table of function positions (`fnsrc`), the files waiting for scope analysis
(`escape`). The compiled code of a file's functions is let go only for the global scope
(`jit::forget_scope` is called from `release_context`): for imported files it is not, which
is consistent with the JIT leaving slightly more than the interpreter (5 654 against
5 615 KB) and was not separated further.

**Proposed fix, not made:** the module cache remembers the scope of every file it loads;
at a worker's end, after its tasks are discarded and its interpreter dropped, each of those
scopes is released as the global scope is (compiled functions forgotten first), then the
global scope. A value cannot leave a worker except as a copy, so nothing outside can hold
them. The same list would serve a `fogu:vm` context that imports files, to be measured.
To validate it: the same 100 workers before and after on the three engines, macOS and
Linux; memory read again after a pause; a regression test with `fogu:` modules, an
imported file, a file imported by two files, and a cycle of imports; live workers that
share nothing still load and use the same file correctly while others end.

### The fix in the working tree (not committed)

The module cache keeps the scope of every file it loads (`ModuleCache::scopes`). At the
end of a worker's thread, after its tasks are discarded and its interpreter dropped, each
of those scopes is emptied (`Environment::end_scope`, compiled functions forgotten first),
then the global scope — emptied the same way when the counting release refuses it, which
it does when a function of an imported file is bound in the globals. Every worker has its
own interpreter and its own module cache: no scope is shared between workers, so one
worker's end cannot touch a file another is using. Imports, what crosses to a worker and
`fogu:vm` are not changed.

100 workers closed normally, resident memory at the start and after the last one:

| The worker's program | macOS before | macOS after | Linux before | Linux after |
|---|---|---|---|---|
| only `fogu:` modules | 7 → 8 MB | 7 → 8 MB | 10 → 15 MB | 11 → 16 MB |
| imports a file of 2 000 functions | 7 → 588 MB | 7 → 59 MB | 10 → 590 MB | 11 → 36 MB |
| imports two of its functions by name | 7 → 568 MB | 7 → 60 MB | 10 → 573 MB | 11 → 49 MB |
| two files that import the same file | 7 → 597 MB | 7 → 56 MB | 10 → 598 MB | 11 → 44 MB |
| closures, a struct and a task in the imported file | 7 → 569 MB | 7 → 58 MB | 10 → 573 MB | 11 → 41 MB |
| the same functions in its own file | 7 → 50 MB | 7 → 52 MB | 10 → 40 MB | 11 → 46 MB |
| a file of constants only | 7 → 35 MB | 7 → 34 MB | 10 → 34 MB | 11 → 36 MB |

After the change the figure is reached within the first 20–40 workers and stays there (the
size of one or two loaded copies, which the allocator keeps); before, it grew by 5.4–5.6 MB
with every worker. 500 workers on macOS: before, 7 MB → 2 841 MB (JIT, closed); after,
51–59 MB on the interpreter, the JIT and the VM, whether the worker was closed, panicked or
called `process.exit` (0–9 KB per worker over the last 300). 300 workers on Linux, the
three engines and the three ways of ending: 41–46 MB at the end.

- A worker whose start fails on a cycle of imports (an error, as before): flat before and
  after (58 and 59 MB after 100).
- `fogu:vm`: 200 contexts that import the same file stay at 21 MB before and after — the
  file is loaded once, by the program. Contexts were not affected and are not changed.
- Compiled code: on macOS the JIT and the VM end within 1–2 MB of the interpreter after 500
  workers; what part of that is compiled code was not separated.
- Not removed by this: about 8 KB per foreign function a worker declared, and whatever a
  library holds outside the worker (the native handles below).

Scenario 3 again, same seed, 120 s (the device and the crashes as before):

| Run | Crashes / restarts | Wrong | Stuck | Workers left | Handles left | Memory before the change | Memory with it |
|---|---|---|---|---|---|---|---|
| interpreter | 91 / 91 | 0 | 0 | 0 | 7 | 19.4 → 50.4 MB | 15.9 → 19.4 MB |
| JIT | 95 / 95 | 0 | 0 | 0 | 7 | 20.9 → 52.2 MB | 17.4 → 14.9 MB |
| VM | 89 / 89 | 0 | 0 | 0 | 5 | 21.1 → 52.8 MB | 17.0 → 21.1 MB |
| control, no crashes (JIT) | 0 / 0 | 0 | 0 | 0 | 1 | 15.0 → 15.6 MB | 14.8 → 15.2 MB |
| control, no device faults (JIT) | 91 / 91 | 0 | 0 | 0 | 92 | 20.3 → 57.4 MB | 16.7 → 26.5 MB |

The soak still does not pass, now for the handles alone; with a connection held at every
crash (the last row) about 0.1 MB per restart is still added, which goes with the 92
handles and was not separated further. (A Linux build ran on the same machine during these
runs: the number of polls is not comparable with the first runs.)

Tests: `tests/spec/worker_module_memory` (a file used by two live workers, one of them
ending; what a worker returned read after its end; a file imported by two files; a cycle of
imports; 60 ended workers under 40 MB) — same output on the three engines on macOS and
Linux, and its memory line fails on the build before. Full suites with the change: macOS,
314 programs, only `sync_worker` fails (known); Linux x86-64, 936 runs, 1 bad:
`worker_done` on the VM. That test is intermittent on Linux with and without the change
(30 runs per engine: 2 of 90 bad with it, 2 of 90 without), so it is not caused by it; why
it fails was not looked into.

**`worker_done`, later (2026-12-13): a defect of the test, not of the runtime.** The test
collects four lines from four tasks, calls `lines.sort()` and prints them. `sort()` returns a
sorted copy and leaves the list as it was (read in `collections.rs`, and run on the three
engines), so the lines were printed in the order the four tasks resumed — one call that
panicked and three queued behind it, all answered by the worker's end. That order is not
fixed: the same block run alone prints the lines out of order on macOS too, with the released
0.8.12 and with the current build (default JIT), so it is not new and not specific to Linux or
to the VM. Under load on Linux: 42 bad of 450 (150 runs per engine; 41 on the VM, 1 on the
interpreter), every one the same lines in another order, nothing missing and nothing wrong in
them. With `lines = lines.sort()`: 0 bad of 450 in the same conditions, and the suite on macOS
unchanged. Not established: which rule decides the order tasks resume in when several were
made ready by another thread at once; the scheduler was not changed. A statement that throws
away the result of `sort()` draws no warning from `fogu check`; no other file of the
repositories has one.

Not validated on Windows. Not run: the ledger under chaos, a long soak.

## 4. What a simulated run does not show

Not to be claimed from a virtual pair or the loopback: unplugging and the device coming
back under another name, the errors of a wrong baud rate, parity or framing, RS-485
turnaround and the silence between frames, what a real driver buffers and how it applies
flow control, any latency figure, anything about `usb` or HDMI CEC. The virtual pair is
not a UART: the hang of §5 may or may not happen on a real one.

With the devices on the developer's machine (an STM32 NUCLEO-F401RE on its ST-Link, a USB
drive), without flashing or writing to them:

1. `serial.list()` and `usb.list()` in a loop while the cable is pulled and put back by
   hand: what appears, what changes, how long it takes.
2. The virtual COM port opened and only read; the cable pulled during a read: the text of
   the error, how long the call takes to return, `handles` after `close()`.
3. A file of the USB drive, mounted read-only, read while the drive is pulled: the error,
   and the process still alive.

Done on 2026-12-12 (macOS x86-64): the ST-Link opened with `usb.open`, its four interfaces
and eight endpoints read, closed, 0 handles left; the virtual COM port listed, opened,
read with a timeout, written (newlines only) and closed. Both need a person at the cable
for the three experiments above.

## 5. Found while preparing it

| | Found | State |
|---|---|---|
| 1 | `modbus.rtu(...).readHolding` with a 300 ms timeout never returned when the other end did not read: the wait for the written bytes (`tcdrain`) had no limit. So did `port.write` and `flush` | fixed in `../libs/hardware` (the wait takes the operation's timeout; an error value) |
| 2 | Five libraries stopped under absolute `const` (0.8.9): `gpio`, `mqtt-broker`, `hardware`, `desktop`, `mcu` | their own code and tests fixed; `const [c, e] = modbus.connect(…)` then `c.close()` in a user's program still stops: [../semantic-contract.md](../semantic-contract.md) O-17 |
| 3 | The RTU server waits without limit for the rest of a frame cut after two bytes, so the next request completes it and the stream can lose its place | read only, not run |
| 4 | The ledger's `--chaos` ends a worker at a call boundary only. It injects no I/O fault, no slow or hung worker, no blocking native call, no client that disconnects, no disk error, no memory pressure; it measures latency at the client only | to widen with scenario 3 |
| 5 | `tests/stress/run.fg` records peak memory on Linux only; `tests/durability` covers a killed process, not a lost device | open |
