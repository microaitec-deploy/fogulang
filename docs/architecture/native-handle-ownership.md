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

## 5. Preliminary positions on the open points (2026-12-13, proposals, not contract)

1. **Alternative B.** Ownership is recorded by the runtime; transfer is explicit and atomic; no
   release is tied to the lifetime of a Fogu value.
2. **`freeAll()`** releases only the caller's handles. Releasing every handle of the process,
   if wanted, is a separate operation with its own name.
3. **Order of `done`**: the worker stops running → the runtime releases what it still owns →
   results and failures are collected → `done` is published with the failures in a separate
   field. Observing `done` means the worker's resources have been through release. Release
   must not block for ever; the limit is specified only after measuring real releases (§6.6).
4. **Pending waits** are not cancelled by this change; that is a separate investigation.

## 6. The interface between the runtime and libraries (design for review, nothing built)

### 6.1 Two shapes of B

| | B1: the library records the owner | B2: the runtime records the resource |
|---|---|---|
| Where the truth is | in each library's native registry (an owner per handle) | in one table of the runtime: resource → owner |
| What a library adds | a fourth C function ("owner N ended"), an owner per handle, its own transfer and its own locking | Fogu-side calls only; its existing `*_release` is reused |
| Same rules in every library | only if every library implements them the same way | yes: one implementation |
| A C library used directly through `fogu:ffi`, with no registry of its own | cannot take part | can (`own(close_function, pointer)`) |
| Cost | none per call; one C call per library per worker end | none per call; one locked table operation when a handle is created and one when it is released |
| What the library alone knows (an operation in flight, the text of an error) | available | not available to the runtime (§6.5) |

Proposed: **B2**. It is what "ownership recorded by the runtime" means literally, the rules
are written once, and the hardware library's native part stays as it is except for §6.4.

### 6.2 Operations (in `fogu:ffi`; names are placeholders)

A resource is the pair (release function, handle): the foreign function that frees it — one
argument, `u64` or `ptr`; returns nothing, or an `i32` where non-zero means failure — and the
number or pointer it takes.

**Identification.** The table does not trust the library's number: a pointer, or a counter of
another library, can come back for a new resource. `own` returns a **token** made by the
runtime — a slot and the generation of that slot, in one integer — and every other operation
takes the token. A slot's generation changes each time it is freed, so a token kept after its
resource was released matches nothing: it cannot release, take or detach the resource that
later got the same slot or the same library number. (The hardware library's own numbers are
never given again, §2 case 8; the rule must not depend on that.)

| Operation | Effect | When the token matches no entry |
|---|---|---|
| `own(release, handle)` → token | records the resource; the owner is the worker (or main program) that calls | — |
| `release(token)` → bool | under the lock: removes the entry. Then, outside the lock, calls the function once. Any worker may call it. This is what a library's `close()` becomes | `false`; the function is not called |
| `take(token)` | the caller becomes the owner, in one step under the lock | an error value; nothing changes |
| `detach(token)` | no owner: lives until `release` or the end of the process | an error value; nothing changes |
| `owned(release)` → list of tokens | the caller's resources for that function (what `freeAll()` walks) | empty list |

- An owner is an interpreter thread: the main program or one `sync.Worker`. Its tasks and its
  `fogu:vm` contexts are the same owner. Owner numbers are never given again.
- The runtime keeps the library loaded while one of its functions is in the table.
- **The lock decides, the release runs outside it.** Every operation holds the table's lock only
  to read or change entries. No foreign function is ever called with the lock held: a release
  that blocks delays its caller, never the table, and a release function that itself uses the
  table (or another library that does) cannot deadlock on it.
- **An entry has two states only: present, with one owner or none, or absent.** Removing it is
  the decision that a release will happen; there is no "being released" entry to observe.
- **`take` fails, and leaves nothing ambiguous, when the resource is already in release or its
  owner has ended**: in both cases the entry is gone, `take` returns an error value and does
  nothing. The resource is then released exactly once, by whoever removed the entry. A `take`
  that succeeds happened wholly before any removal: the resource belongs to the taker and the
  former owner's end does not touch it.
- **Transfer** is `take`, done by the receiver: a push by the sender (`transfer(token, owner)`)
  could name an owner that has already ended and leave the resource with nobody. A sender that
  must end before the receiver is ready calls `detach` first; the resource is then unowned
  until taken (it leaks if the receiver never takes it — explicit, not accidental).

### 6.3 The end of a worker

In the worker's thread, after its calls are answered, its tasks dropped and its interpreter and
scopes freed (so nothing of the program can still use a handle), and before `done`:

1. under the lock, remove every entry whose owner is this worker, newest first (from this
   moment a `take` or `release` of any of them finds nothing);
2. with the lock released, call each release function once; a non-zero result is recorded as
   `{ function, handle, code }` and the next one is called;
3. publish `done`. `reason`, `message` and `code` are untouched. A field `released` — `{ count,
   failed: [...] }` — is present **only when** the worker still owned something; a worker that
   closed everything, or never used such a library, gives exactly today's value.

Not notified: the end of the main program; a panic the worker survives. A crash inside a
release function ends the process, as any foreign call does.

### 6.4 Concurrent release

| Race | Outcome |
|---|---|
| `release` by two workers, or `release` against the owner's end | the table is the arbiter: one removes the entry and calls the function, the other finds nothing. The function runs exactly once |
| `take` against the owner's end | either the take wins (the resource survives, owned by the taker) or the end wins (the taker gets an error value). Never both |
| An operation in flight on a released handle | the library's rule, measured in §2 case 6: it completes, later ones get an error value. The runtime does not wait for it |
| An operation still **creating** a handle when its worker ends (a `connect` on a native thread) | the handle does not exist for the table yet: `own` is only called when the result reaches Fogu code, and that code is gone. **This window is the library's responsibility**: it must drop the result of a job whose requester has ended and release what the job created. It is the one change inside a library's native part, and it disposes a result — it does not cancel the wait (position 4) |
| A release function called on a thread other than the one that created the resource (after `take`) | allowed; a C library that requires the creating thread must not offer `take` |

### 6.5 Errors

- The original end is never replaced: failures of release travel only in `released.failed`.
- The runtime sees a code, not a text: a release function has one return value. A library that
  wants a text keeps it and offers it by its own call.
- Today's `*_release` functions return nothing (`fhw_release`: the native side computes a bool
  and the C signature drops it), and closing a port, socket or child process in the native part
  reports no failure. So with the libraries as they are, `failed` would always be empty: the
  channel exists, the libraries do not yet feed it.
- "Released" means the release function returned. A resource with an operation in flight is
  closed by the library when that operation ends; the runtime cannot see this.

### 6.6 How long a release takes today (measured, to inform the limit — no limit proposed)

`close()` timed from Fogu, macOS x86-64, `a96e447`, simulated devices, one run per engine.

| Resource | n | Interpreter: median / p99 / worst | JIT | VM |
|---|---|---|---|---|
| Modbus TCP client, idle | 300 | 53 / 605 / 991 µs | 47 / 1 043 / 1 406 µs | 57 / 765 / 1 122 µs |
| Virtual serial pair (both ends) | 300 | 58 / 952 / 2 995 µs | 41 / 137 / 342 µs | 52 / 569 / 1 134 µs |
| Modbus TCP client, a read of 400 ms in flight | 20 | 24 / 53 / 53 µs | 30 / 87 / 87 µs | 29 / 106 / 106 µs |

All under 3 ms, and a release never waited for the operation in flight. These are observations
on one machine with simulated devices, not guarantees of latency. Not measured: real
serial hardware (a driver may wait to drain output), USB, child processes, servers with open
connections, Linux, Windows. A limit should wait for those.

### 6.7 Still open in this design

- The limit of §6.6 and what `done` says about a release that passes it.
- The name of the process-wide release, and whether it exists at all.
- Whether `own` should be refused in a `fogu:vm` context (same owner as its host today).
- The cost of the table under many short-lived handles: to be measured when built.

## 7. Limits

One platform and one library measured; no real device. The alternatives are designs: neither
was built, so their costs are reasoned, not measured. The probes were temporary files and are
not in the repository.
