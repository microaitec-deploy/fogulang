# Who owns a native handle when a worker ends

Status: **investigation and proposal, 2026-12-13. Nothing is adopted and nothing was changed**
(no runtime, library or semantic-contract change). Follows the fault harness
([`fault-harness.md`](fault-harness.md) §3.1: 10 of 10 handles left when a worker ends).

Measured with: `fogu` built from `a96e447`, macOS x86-64, interpreter (`FOGU_JIT=0`), JIT
(default) and VM (`FOGU_ENGINE=vm`), the hardware library of `libs` at `eda2884` with its
native part, against a Modbus TCP device simulated in the same program.
**Not measured**: Linux (the library's native part is not built in the VM), Windows, a real
device, and the other libraries of the same pattern (`datascience`, `anydoc`, `face` were
read, not run).

## 1. How it works today

Libraries built on `fogu:ffi` share one pattern: three C functions (`*_call(json)`,
`*_release(handle)`, `*_count()`) and, on the native side, **one registry for the whole
process** (`libs/hardware/native/src/lib.rs`: `REG`, a map from a number to the object; numbers
come from a counter that only grows). A Fogu struct (`SerialPort`, `ModbusClient`…) keeps the
number in `_h`; `close()` calls `*_release` and sets `_h` to 0.

Two kinds of resource end differently:

| Resource | Who holds it | Ends when |
|---|---|---|
| A runtime object (`fogu:net` socket, file, mutex…) | the value itself, inside one interpreter | the last reference goes away, or the worker's interpreter is dropped |
| A library handle | the process-wide registry of the library | someone calls `*_release` with its number, or the process ends |

The runtime does not know that a number is a handle: `fogu:ffi` has no finalizer for a value
and no notification when a worker ends.

## 2. What was observed

Same result on the three engines unless noted.

| # | Case | Result |
|---|---|---|
| 1 | Ten clients dropped without `close()`, one program, no worker | 10 handles left; the device saw 0 connections closed. `freeAll()` → 0 handles, 10 closed |
| 2 | `close()` twice | no error, 0 handles |
| 3 | A worker's handle used from the main program by its number | works: `[7, 9]` |
| 4 | The worker that opened it ends (`close()`, `done` received) | handle still counted; a read by number from the main program still works; `release(number)` from the main program frees it |
| 5 | Two workers connected; one calls `freeAll()` | 0 handles; the **other** worker's next read: `modbus: the client is closed` |
| 6 | Released from another worker 100 ms into a read of 400 ms | the count drops at once; the read in flight **completes with its value** after 400 ms; the next read: `the client is closed` |
| 7 | `release` of a number that is not a handle, or of 0 | nothing, no error (the C function returns a bool the Fogu side does not read) |
| 8 | A number after its release | not given again (a later handle got a different number) |
| 9 | A worker holding a `fogu:net` socket: `close()`, or the worker value dropped | the other side sees the end |
| 10 | The same, `Fogu.exit(3)` in the worker | the other side sees the end within 10 ms; the caller gets `the worker exited with code 3` |
| 11 | The same, `panic` inside a `Worker.call` | the caller gets the panic as an error; **the worker stays alive** (the next call answers) and keeps its socket until it is closed |
| 12 | A worker with a library connection ended by close / panic / exit (earlier run, 10 each) | 10 handles left each time, still there after 10 s |

Answers to the six questions, as things are:

1. **Ownership.** The library's registry — in practice the process. Neither the worker nor the
   task nor the Fogu struct owns the handle: the struct is a copy of a number (cases 1, 3, 4).
2. **Normal end** (`return`, `close()`): runtime objects are closed (9); library handles stay (12).
3. **Abnormal end.** `Fogu.exit` in a worker: runtime objects closed (10), library handles stay.
   A panic inside a call does not end the worker (11), so nothing is released and nothing
   should be. A crash in native code ends the process.
4. **`close()` and release.** `close()` is the only release; it is idempotent (2, 7, 8). There is
   no automatic release to interact with.
5. **Another worker using the resource.** Any worker can use or release any handle by number
   (3, 4, 5). An operation in flight keeps the object alive and completes (6); later
   operations fail with an error value. `freeAll()` releases the handles of every worker (5).
6. **Errors of release.** None is reported today: `*_release` returns nothing the caller reads,
   and `done` is `{ reason, message, code }` with no place for it.

Unintended sharing is already possible (5); intended transfer already works (3, 4) — but only
because nothing is ever released automatically.

## 3. Alternatives

**A — the worker that created a resource owns it, through the value.** `fogu:ffi` gains a
guard value (a number plus the C release function); when the last reference to the guard goes
away it calls the function. The library's structs hold a guard instead of a bare number. A
worker's end drops its interpreter and its scopes, so its guards release their handles. To
hand a resource over, the program detaches it (`detach()` → the bare number, no longer
guarded) and the receiver adopts it.

**B — the runtime keeps the owner; libraries are told when an owner ends.** Each worker (and
the main program) has an owner number the library can read. The library passes it when it
creates a handle and its native registry stores it. A library registers one C function with
the runtime ("owner N ended"); the runtime calls it once when a worker ends, whatever the
cause, after the worker's interpreter is gone. The native side then releases what N still
owns. A handle changes owner with an explicit operation (`transfer(handle, owner)`), or leaves
ownership altogether (`detach` → owned by the process, as every handle is today).

| | A: guard value | B: owner + end notification |
|---|---|---|
| **Compatibility** | Changes when a resource ends for existing programs: a struct dropped while its number is still used (cases 3, 4) now closes the resource. Risk in every program that passes `handle()` around | A library that does not register is unchanged. For one that does, only the worker-end case changes (12). Passing a number to another worker and then ending the first one breaks unless the program transfers it — the one incompatibility, and it is the rule being asked for |
| **Double release** | Safe only with one guard per handle per interpreter. `_objects.fg` rebuilds a struct from `{"$h": n}` wherever a handle comes back: two structs for one number would release twice — harmless in the native registry (7, 8), but the second struct dies with the first | Safe by construction: release is a removal from the registry, idempotent (2, 7, 8); `close()` before the end leaves nothing for the notification |
| **Shared resources** | Ownership follows the value's lifetime, which the program does not see (cycles, closures, module globals; the three engines must agree on when a value dies). Transfer is two steps with an unowned gap | Ownership is a recorded fact; the end of a worker is an observable event. Transfer is one atomic native operation. An operation in flight on a released handle completes (6) |
| **Cost per operation** | None on calls (the guard carries the number). One release call per dropped struct | None on calls: the owner is passed only by operations that create a handle. One C call per registered library per worker end |
| **External libraries** | Fogu-side change only (reuse the existing `*_release`), but each library must make sure it builds one guard per handle | Needs a fourth C function and an owner field in the native registry; libraries that do nothing keep today's behaviour |
| **Fixes case 1** (dropped without `close()`, no worker) | Yes | No — stays the program's duty, as today |
| **Error of release** | Runs inside a drop: nowhere to report, and a release that blocks holds the worker's end | The notification returns a result the runtime can attach to `done` |

A variant of B that notifies **Fogu code** in the worker (an "on end" callback) was set aside:
after `Fogu.exit` or a failed start there is no sound interpreter to run it in.

## 4. Proposed contract (not adopted)

Recommendation: **B**. It ties release to an event every engine sees the same way (the worker
ended) instead of to the lifetime of a value, it cannot destroy a resource that was handed
over, and a library that does not take part is untouched.

1. A native handle is owned by the worker (or the main program) that created it, from creation
   until it is released, transferred or detached.
2. When a worker ends — `close()`, the end of its program, `Fogu.exit`, a failed start — the
   handles it still owns are released. A panic that the worker survives releases nothing.
3. `close()` on a handle is always allowed, by any worker that has the number, and is
   idempotent. Automatic release only takes what was not closed.
4. A handle transferred to another owner, or detached, is **not** released when its creator
   ends. A detached handle lives until `close()` or the end of the process.
5. Release does not interrupt an operation in flight: the operation completes or fails by its
   own rules; operations started later get an error value.
6. `done` keeps `reason`, `message` and `code` exactly as they are. Failures of release are
   reported beside them (a separate field), never in their place; release goes on to the next
   handle after a failure.
7. The end of the main program notifies nobody: the operating system closes what is left.

Open points, to decide with the contract:

- Should `freeAll()` release only the caller's handles? Today it takes everyone's (case 5);
  changing it is a library behaviour change.
- Is `done` delivered before or after release, and what bounds a release that blocks?
- A wait left open by an ended worker (fault harness, scenario 4: one native thread per wait):
  should the notification also cancel the owner's pending jobs?
- Whether case 1 (dropped without `close()` in a long-lived program) is wanted at all; it is
  the only thing A gives that B does not, and the two can coexist later.

## 5. Limits

One platform and one library measured; no real device. The alternatives are designs: neither
was built, so their costs are reasoned, not measured. The probes were temporary files and are
not in the repository.
