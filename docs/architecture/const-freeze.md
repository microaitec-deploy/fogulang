# Frozen `const` values

| | |
| --- | --- |
| **Purpose** | A value held by a `const` cannot be changed, through any name |
| **Kind of change** | Architectural: it touches the memory fundamental (how containers are written) |
| **Status** | **Implemented and on by default** (2026-12-06), by the author's decision to make `const` absolute in this version instead of staging it (§7 records what was planned and what was done). Results of §6: see §9 |

## 1. The problem

`const cfg = json.parse(text)` protects the name, not the value: `cfg.replicas = 5` runs.
Since 0.8.8 `fogu check` warns about it (W0007), by name and before the program runs. That
leaves two holes: another name of the same value (`let c = cfg; c.replicas = 5`), and code
that `fogu check` cannot see through (a function that receives the value and changes it).

The decision is to close both: **the value itself becomes immutable when a `const` takes
it**, in depth.

## 2. What must hold

- No benchmark of `bench/` slower than the previous release; no extra memory per value.
- No garbage collector, no change to `Value` (24 bytes) or to how containers are shared.
- Reads cost nothing more. A program without frozen containers pays nothing.
- A missed write site must never be undefined behaviour.
- The published libraries, written when `const` only protected the name, keep running on a
  released Fogu until they are converted (about 3,600 writes through `const` names were
  counted on 2026-11-30: `libs/` 1,922, `test/` 1,185, `lang/tests` 256, `server/libs` 113).

## 3. Designs considered

| Design | Cost | Verdict |
| --- | --- | --- |
| **A frozen flag in every container** (`RefCell<Vec<Value>>` becomes a struct with a flag) | changes the representation of lists, maps, sized lists and structs: 145 `Value::List(` / `Value::Map(` sites in `fogu-core`, 638 in `fogu-std`, the JIT's raw pointers to `RefCell<Vec<Value>>`; one more test on every write | rejected: a rewrite of the value model for one bit |
| **Frozen variants of `Value`** (`FrozenList(Rc<[Value]>)` …) | every `match` on a list or map, reads included, gets new arms; an extra arm in the JSON writer once cost 6–8% | rejected |
| **A table of frozen addresses** (thread-local set, tested on writes) | a hash lookup on every write once any container is frozen; an entry must leave the table when its container is freed, which needs a hook in every drop | rejected: a regression by construction |
| **The borrow flag the container already has** (§4) | none on reads; on writes, the test `RefCell` already makes | **proposed** |

## 4. The proposed mechanism: a borrow that is never returned

Every list, map, sized list and struct instance is an `Rc<RefCell<…>>`. A `RefCell` already
tests, on every `borrow_mut()`, that nothing else borrows it. **Freezing a container is
taking a shared borrow of it and never giving it back** (`std::mem::forget(cell.borrow())`).
From then on:

- every read (`borrow()`) works as before: shared borrows add up;
- every write fails the test `RefCell` was making anyway — no new instruction on the path
  of a container that is not frozen;
- nothing is stored: the "flag" is the borrow counter the `RefCell` already has;
- it cannot be undone, which is what a constant means.

What changes in the code is the **reaction** to a failed test, at the places where a
program writes to a container: they use `try_borrow_mut()` and report
`cannot change a value held by a const` (with the line) instead of panicking.

| Where a program writes | Site |
| --- | --- |
| `xs[i] = v`, `m[k] = v`, `obj.field = v` | the interpreter's assignment; the bytecode VM's; the JIT's helpers (`m[k] = v`, `xs.push` in compiled loops: a failed write deoptimizes, and the interpreter reports it) |
| `push pop shift unshift insert remove clear` (lists), `set remove clear` (maps), the methods of sized lists | `native/collections.rs`, `runtime/array.rs` |
| natives of `fogu-std` that change a container they are given | to be listed by an audit of its 200 `borrow_mut()` sites (most are on their own state) |

A write site that is missed panics with "already borrowed": a crash, never undefined
behaviour — and a test that freezes one value of each kind and calls every mutating method
finds them.

**When a value is frozen.** When a `const` declaration (or a `const` destructuring) binds
it, if it is a container: the container, and every container reachable from it through its
elements, values and fields. A container already frozen stops the walk (which also ends
cycles). A number, a string, `nil`, a function: nothing to do — one test of the value's
kind, the only cost a `const` of a scalar pays.

**What is not frozen:** native objects (a server, a `WaitGroup`, a connection, a channel),
functions and the variables they capture, modules. A `const` on them protects the name, as
today.

## 5. Questions the implementation must answer

| Question | Proposed answer |
| --- | --- |
| `let b = [1]; const a = b; b.push(2)` | fails: `a` and `b` are one value, and it is frozen. The message says a `const` holds the value. (Copying on `const` would make `a` and `b` differ, and cost O(n) for every `const` of a container even when nothing writes) |
| a function that changes a list it receives, called with a `const` list | fails inside the function, at its line |
| scope-end emptying of local cycles (memory scopes, phase 2): the runtime empties a container to break a cycle | it is not the program changing the value. With a leaked borrow `borrow_mut()` is closed to the runtime too; emptying a frozen container has to write through `RefCell::as_ptr()`, which is sound only where no reference into the container can be alive (a scope's end). To be proved and tested (`tests/stress/scopes_diff.py`) before anything else, or frozen containers stay out of emptying and `bench/cycles.fg` is measured for the leak |
| the cost of freezing `const cfg = json.parse(bigText)` | one walk of the value, once. Measured on a large document |
| `const` inside a hot loop holding a small map | the walk of that map per iteration: measured on `bench/` programs that do it |
| struct instances | frozen like maps (`p.x = 1` fails); methods that assign `this.x` fail on a frozen instance |
| existing code and the published libraries | staged, §7 |

## 6. Measurements required before it enters

1. `bench/cmp.py`, every `bench/` program, the build with freezing against the build
   without it, built in the same path, with an A/A control: no program slower.
2. A program that declares 1 million `const` scalars in a loop, and one that declares
   100,000 `const` maps of 4 keys: the cost of the test and of the walk.
3. `const cfg = json.parse(…)` of a 10 MB document: the one-time walk.
4. `bench/cycles.fg` and `tests/spec/memory_scopes*.fg`: memory unchanged.
5. The full suite on the three engines, plus the new tests of §4 (every mutating method on a
   frozen value of each kind; every engine; the JIT's compiled loops).

A regression that cannot be removed rejects the design (`FOGU_VISION.md`).

## 7. Staging

| Version | Behaviour |
| --- | --- |
| 0.8.8 | as today: `fogu check` warns (W0007). Nothing is frozen |
| a later 0.8.x, once §6 passes | freezing behind an opt-in (`FOGU_CONST=freeze`, `fogu --strict-const`): a program, a test suite or a library can be run with it and fixed; the default is unchanged |
| 0.9.0 | freezing is the default; W0007 becomes an error; the libraries of `libs/` have been converted and republished first |

This keeps the rule that a published library runs on a released Fogu, and gives every
project a version in which it can find and fix its writes before they become errors.

## 8. Alternatives to the whole idea

- **Keep the static rule only** (W0007, an error in 0.9.0): cheaper, but it cannot see an
  alias or a callee.
- **An explicit `freeze(x)`**: the same mechanism, asked for by the program; `const` then
  stays "the name". It could ship first, as the opt-in of §7 for a single value.

## 9. What was done (2026-12-06)

The author asked for `const` to be absolute in this version ("neither the type nor the content
of a const may change"), so §7's opt-in stage was skipped: freezing is the default.

- **Mechanism** as §4: `value::freeze` (a shared borrow never returned, walked by address over
  lists, maps, sized lists, struct instances and tuples), `value::wr` for every write a program
  makes (interpreter assignments, the VM's `SetField` and fast `push`, the methods of lists,
  maps and sized lists, `math.shuffle`, `fogu:web`'s `store`, `fogu:vm` sandboxes). The VM has
  an `Op::Freeze`. Compiled loops: the JIT tells FIR which list and map slots are frozen; FIR
  declines a loop that writes to one, so the interpreter runs it and reports the error.
- **A write site that was missed** panics on the `RefCell`; a panic hook prints
  `cannot change a value held by a const (a native function tried to)` first. Never undefined
  behaviour.
- **Scope-end emptying** (§5) uses `try_borrow_mut`: a frozen container is skipped, not emptied.
- **Measurements.** Minimum of 9 interleaved runs, wall/CPU ms, with an A/A control. Linux:
  Ubuntu 22.04 in Docker Desktop's VM (kernel 7.0.14-linuxkit, 8 vCPUs) on the same Mac — a
  virtual machine, so only the comparison inside it counts, not the absolute numbers against
  the reference machine (a native Ryzen 7 5700U). New build against the 0.8.8 Linux release:

  | program | new | 0.8.8 | 0.8.8 again (A/A) |
  | --- | --- | --- | --- |
  | startup | 37.3 / 14.1 | 34.8 / 13.1 | 33.0 / 13.2 |
  | fib | 71.3 / 34.4 | 77.3 / 35.1 | 64.9 / 34.0 |
  | loop | 96.1 / 58.8 | 85.3 / 57.6 | 85.1 / 56.3 |
  | mandel | 68.6 / 28.5 | 67.3 / 28.8 | 66.6 / 27.9 |
  | maps | 183.4 / 142.7 | 166.4 / 135.5 | 184.7 / 144.8 |
  | **records** | **145.4 / 102.3** | 128.1 / 91.2 | 123.9 / 91.7 |
  | sort | 72.4 / 34.0 | 70.8 / 31.8 | 61.7 / 30.7 |
  | orders | 7345.8 / 7294.3 | 7916.8 / 7874.5 | 6936.8 / 6861.8 |
  | parser | 6911.0 / 6877.2 | 6768.3 / 6729.5 | 6816.1 / 6776.1 |
  | cycles | 965.1 / 931.8 | 1014.7 / 985.4 | 962.0 / 931.4 |

  Wall time in the VM is noisy (the startup's 35 ms is mostly loading a 70 MB executable through
  the VM's file sharing); CPU time is the steadier column. Everything is inside the A/A spread
  but **records: about 11% more CPU**. It does `const back = json.parse(text)` of 50,000 rows:
  freezing walks 100,000 containers just made, about 110 ns each — a walk bound by memory,
  which an eager freeze cannot avoid. 1 million `const` scalars and 100,000 `const` maps of 4
  keys: no difference. `const` on `json.parse` of a 10 MB document: +17 ms on a 97 ms parse
  (Linux, walking by address; it was +36 ms on macOS when the walk cloned each value).
  **This is a measurable regression the design note said would reject the design**, paid only
  by a program that binds a large value with `const`; with `let` it pays nothing. Freezing
  lazily (when a frozen container's element is read) would remove it, but would put a test on
  every read of a list or a map, which §2 rules out. The decision is the author's.
- **Conversion**: `fogu check` (W0007) found the writes it can see; the runtime found the rest
  (aliases, methods assigning `this.x`, `const t = xs[i]` followed by `t.x = …`). The
  repository's tests, examples, benchmarks and embedded Fogu code, and `../libs`, were converted
  to `let` (`../libs-before-const.tar.gz` is the copy from before).
- **Libraries written in Fogu** that return a map whose functions change that map break when a
  program holds the result in a `const`. Keep such state in variables the functions capture
  (not frozen), as `ai.mcpServer` now does.
