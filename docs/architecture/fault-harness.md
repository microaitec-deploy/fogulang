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
| C | Request shim | a delay, a forced error, a forced fatal answer, an answer that is not JSON, a job that never ends, on any operation | `request()` in `../libs/hardware/_native.fg`, the one place every operation passes | read only; needs a test-only hook in the library, or `setLibrary()` pointing at a stub |
| D | Faulty C library | a null return, a callback from another thread, a long block, an abort or a segmentation fault (in a child process) | `ffi.open(path)` | not built; `tests/spec/ffi*.fg` only use libc and libm |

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
