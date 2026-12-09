# A loop running in the VM enters the loop JIT

| | |
| --- | --- |
| **Purpose** | Remove what makes the bytecode VM unusable as a default engine: a hot loop inside a function it runs never reaches native code |
| **Kind of change** | Architectural: how two engines meet (`engineering-principles.md`). Design note, measurements before and after, the full suite |
| **Status** | **Implemented, tested and measured on macOS x86-64 (0.8.11, 2026-12-09); not measured on Linux, not validated on a real program.** §1–§6 are the design as written before the code; §7 is what was built and measured |
| **Belongs to** | `performance-0.8.11.md`, candidate P1 |

## 1. The problem, measured

The tree-walker hands a loop to the JIT when it gets hot (`interpreter.rs`: a `while` after
`FOGU_JIT_LOOPS` iterations, a `for` over a range or a list long enough at once), through
`Jit::run_loop(id, kind, env, deadline)`. The VM compiles a function's loops to its own instructions
(`JmpBack`, `IterInit` / `IterNext`) and never calls it.

A function the function JIT refuses (it builds a map and a text) with a numeric loop of 30 million iterations
(macOS x86-64, three runs, a loaded machine — orders of magnitude only):

| engine | wall time |
|---|---|
| default (tree-walker + loop JIT) | 0.17 – 0.27 s |
| `--engine=vm` | 1.44 – 1.64 s |
| `--no-jit` | 4.00 – 4.15 s |

On the whole programs the VM is 1.7× to 3.2× faster than the default (`performance-0.8.11.md` §2). So today
each engine loses badly on what the other is good at, and the choice is the user's, by a flag.

How much code the VM takes at all (`fogu disasm`, static count of named functions, 2026-12-09):

| | files | functions | not compiled | why |
|---|---:|---:|---:|---|
| `bench/` | 30 | 45 | 6 | closure 5, `fg` 1 |
| `examples/` | 56 | 37 | 6 | `match` 3, closure 2, `defer` 1 |
| `../libs` | 540 | 3 085 | 206 | closure 127, `match` 67, `fg` 4, channel 4, other 4 |
| `../server/src` | 11 | 84 | 27 | closure 27 |
| total | 637 | 3 251 | 245 (7.5%) | closure 161, `match` 70 |

A count of functions, not of time: one refused function can be where a program spends its life (27 of the
site's 84 — its request handlers are closures). And the top level of a module always runs on the tree-walker.
This note is about the loops; closures and `match` in the VM are the other two pieces of P1 and get their
own designs.

## 2. What `run_loop` needs, and what the VM has

`run_loop` reads the loop's free variables **by name from an `Environment`** (numbers into slots, lists and
maps as pointers), runs native code, and writes the numbers back to that environment. It returns `Done`,
`Skip` (not compilable), `Deopt(n)` (a speculation failed before any effect of iteration `n`; the variables
are as they were at the start of it) or `Err`. The switch is exact because all the state is in the environment.

A VM frame has no environment: locals are registers, known by name only to the compiler; anything else is
read from the function's defining environment (`exec.rs`: `f.closure` or the globals). A function that
creates a closure is not compiled by the VM, so **no register is shared with a closure** — the fact the
design below leans on.

## 3. Options

| | Option | For | Against |
|---|---|---|---|
| A | **A bridge environment.** At the hand-over the VM builds a scope whose parent is the function's defining environment, *moves* into it the registers the loop names, calls `run_loop` unchanged, and moves them back | the JIT, its cache keys and its write-back are untouched: the interface that 284 spec tests exercise three ways; small; reversible | a cost per hand-over proportional to the loop's variables (not per iteration); one more place that must agree on names |
| B | **Registers as slots.** `run_loop` takes an abstraction over "where the variables live" instead of an `Environment`; the VM implements it over its registers | no copy; the shape the VM-first future wants | touches every read and write-back path of `jit.rs`, for both engines, before anything is measured |
| C | **The JIT compiles from bytecode** (`docs/bytecode.md`, Phase 5) | the end state that document describes | a new compiler front end; far beyond this cycle's evidence |
| D | Leave the VM opt-in and document the trade | no risk | the measured 1.7–3.2× stays behind a flag most programs never set |

**Proposed: A**, measured, with B as the follow-up only if the hand-over cost shows in a benchmark.

## 4. Design (option A)

**Compiler** (`vm/compiler.rs`). For each `while` and each `for` of a function, a *loop site* in the `Proto`:
the loop's id (the AST already numbers loops), pointers to its condition and body (the `Proto` keeps the
function's body alive), and the locals in scope at the loop that the loop names — `(name, register, mutable)`.
One instruction per loop marks where the hand-over can happen:

- `for`: after the iterable is evaluated, before `IterInit`. Nothing is added inside the loop.
- `while`: at the loop's top, counting entries of the back-edge in the site (as the tree-walker counts
  iterations), handing over at the threshold.

**Run loop** (`vm/exec.rs`), at a site that qualifies — the same conditions as the tree-walker: `jit_gate()`
allows it, and for a `for` the range or list is at least `FOGU_JIT_LOOPS` long:

1. build the bridge scope (parent: the function's defining environment) and **move** the named registers into
   it, leaving `nil` behind — moved, not cloned, so no value gains a reference (text that appends in place
   when it is the only holder keeps doing so);
2. `run_loop(id, kind, &bridge, deadline)` under `NativeGuard`, exactly as the tree-walker calls it;
3. move every binding back to its register;
4. `Done` → jump past the loop; `Deopt(n)` → continue in bytecode from iteration `n` (for a `for`, the
   iterator starts at `n`; a `while` simply goes on); `Skip` → the site remembers it and does not ask again
   for that shape; `Err` → the error, with the line the JIT recorded (`sync_jit_line`, `jit_error`).

**What must hold, and how each is kept:**

| Requirement | How |
|---|---|
| the same results and messages as the tree-walker | `run_loop` is the same call with the same arguments; only where the values wait differs |
| a name resolves to the same thing | a local shadows a global in the bridge because the bridge is the inner scope; names that are not locals fall through to the defining environment, as in bytecode |
| mutability | the binding's `mutable` comes from the compiler's `Local`; a constant binding is never written back by the JIT |
| a frozen container (`const`, 0.8.9) | the JIT reads it from the value itself (`is_frozen`), not from the binding |
| locals declared inside the loop's body | they live inside the compiled loop; after a `Deopt` the bytecode of the iteration declares them again from its start |
| nested loops | the inner site hands over while the outer runs in bytecode, or the outer is taken whole; a site inside native code is not reached |
| `this` in a method | a local like the others |
| `fogu:vm` deadlines and cancellation | the same `deadline` is passed |
| no closure sees a register | true while the VM refuses functions that create closures. **When upvalues are added to the VM this design must be revisited**: a captured local is a cell, and the bridge must share the cell, not move the value |
| registers left `nil` during native code | nothing reads them: the VM frame is suspended, and Fogu code reached from native code (an ffi callback) runs on the interpreter with its own frames |

**Cost when nothing gets hot:** a `for` pays one length comparison per loop entry; a `while` one counter per
iteration until the threshold, then nothing. To be measured (§6), not assumed.

## 5. What this does not do

- It does not make the VM the default. That needs this, then closures and `match` in the VM (or a measured
  argument that the remaining 7.5% may stay on the tree-walker), then the whole of `bench/`, start-up, memory
  and the network benchmarks with the VM on.
- It does not make the loop JIT take more loops: a loop the JIT refuses under the tree-walker is refused here.
- The top level of a module stays on the tree-walker.

## 6. Acceptance

Tests, written before the code, each on the three engines with the expected output written by hand:

- a hot `while`, a `for` over a range, over a list and over a sized list, each inside a function the VM runs
  and the function JIT refuses; with `break`, `continue`, nested both ways;
- every deoptimization inside such a function: an element of another type, a missing key, an index out of
  range — before and after an effect in the iteration, on the first, a middle and the last iteration;
- an error raised inside the compiled loop: the same message and `file:line` as `--no-jit`;
- locals of the function read after the loop (written back), locals declared in the body, a local shadowing a
  global, a constant container, `this`;
- a loop under a `fogu:vm` timeout is stopped;
- the spec suite's VM run, which already sets `FOGU_JIT_LOOPS=2`: once the bridge exists, every loop of every
  test in a VM-run function crosses it — the 284 programs become its differential test; `tests/stress`.

Measurements, against the 0.8.10 binary, `bench/compare.fg` protocol, Linux x86-64 and this Mac:

| | Must show |
|---|---|
| the function-with-a-hot-loop case of §1 on `--engine=vm` | close to the default engine (the hand-over is one event), stated as a ratio |
| `parser`, `orders`, `wordfreq` on `--engine=vm` | no regression (the cost of the site instruction) |
| every program of `bench/` on the default engine | unchanged: the default engine's code is not touched |
| a loop entered many times with few iterations (below and just above the threshold) | the hand-over cost per entry, the worst case of option A; this is the number that decides whether B is needed |
| peak memory of the above | unchanged |

Recorded in `docs/analysis.md` as implemented / tested / measured / validated separately.

## 7. What was built, and what it measured (2026-12-09)

**Built** (`crates/fogu-core/src/runtime/vm/`, and `jit::loop_names`): option A as designed, with two
differences from §4.

- A `for` has `IterJit` after `IterInit`; what native code did not run stays in the iterator (`Done`: nothing;
  `Deopt(n)`: from `n`), so the bytecode of the loop is unchanged.
- A `while` counts its iterations in a register of its own and its back edge is `LoopBack(counter, distance)`.
  The first version carried the site's number and read the jump target from the site at every iteration; it
  was replaced by a relative jump, with the site looked up only at the hand-over. A `while` longer than 65 535
  instructions keeps the plain back edge and is never offered.
- A site that the JIT refuses three times in a row is not offered again (the tree-walker asks every time; the
  JIT answers from its own cache). This differs from the tree-walker only in speed, for a loop whose variables
  change type after three refusals.

**Tested.** `tests/spec/vm_loop_jit.fg` (written first; its expected output checked against an independent
computation): `while`, `for` over a range, a list, a list with an element of another type in the middle
(the deoptimization), a sized list, `break` / `continue`, nesting, a global and a local that shadows one,
short loops entered many times, a loop the JIT refuses, floats, a method. `tests/spec/vm_loop_jit_err.fg`: an
overflow inside native code gives the interpreter's message and line. The spec suite: 286 tests on three
engines, the 6 known `sync_worker` failures on macOS and nothing else — and since its VM run sets
`FOGU_JIT_LOOPS=2`, every loop of every test in a VM-run function now crosses the bridge.
`tests/stress/scopes_diff.py` with `--no-jit --engine=vm`: 1 000 programs, 0 differ. The eight stress programs
on `--engine=vm` with low thresholds: expected output.

`tests/spec/vm_loop_jit_deopt.fg` (added after the first measurement): a map key missing half way with an
effect before the read in every iteration, a constant list read by index, a list whose elements change type
under a `while`, and an endless loop in a function stopped by a `fogu:vm` timeout — the same on the three engines.

Not tested, of the list in §6: an index out of range inside a lent loop (the error path is covered by the
overflow test only), and each deoptimization on the first and on the last iteration.

**Measured** against 0.8.10 rebuilt from its tag (SHA-256 `7b7145d6…`; the bridge build `126d5fa8…`), macOS
x86-64 (Intel i7-1068NG7), `bench/compare.fg` run by a third binary, `bench/compare_stats.py`; load 1.4–2.6
during the runs. Ratios are new / 0.8.10, with the 95% interval.

| program, `--engine=vm` | 0.8.10 | bridge | ratio | runs |
|---|---:|---:|---|---:|
| `vm_hot` (one long loop in a VM-run function) | 1 349 ms | 165 ms | 0.123 [0.122, 0.123] | 15 |
| `vm_short` (40 000 entries into short loops, the bridge's worst case) | 482 ms | 174 ms | 0.360 [0.348, 0.363] | 15 |
| `parser` | 2 099 ms | 2 119 ms | 1.010 [0.988, 1.026] | 15 |
| `strings` | 55.5 ms | 56.0 ms | 1.009 [0.999, 1.022] | 15 |
| `records` | 110.6 ms | 110.7 ms | 1.001 [0.973, 1.016] | 15 |
| `sort` | 44.2 ms | 42.8 ms | 0.970 [0.941, 0.991] | 15 |
| `orders` | 1 464 ms | 1 460 ms | 0.998 [0.967, 1.036] | 15 |
| `wordfreq` | 856 ms | 853 ms | 0.997 [0.982, 1.014] | 15 |

| program, default engine | ratio | runs |
|---|---|---:|
| `startup` | 1.002 [0.978, 1.022] | 21 |
| `fib` | 1.000 [0.955, 1.026] | 21 |

The control: 0.8.10 against a byte-identical copy of itself, same runs, gave `parser` 1.017 [0.994, 1.033],
`sort` 1.019 [1.002, 1.029], `strings` 1.003, `records` 1.005, `startup` 1.001, `fib` 1.007. So the method
cannot tell differences under about 3% on these programs here, and it once called two identical binaries
different on `sort`. Read with that: **the two bridge programs are 8× and 2.8× faster; no difference is
detected on the others**; a cost of the `while` counter below 3% on `parser` is not excluded.

`vm_short` on the default engine takes 383 ms: on that shape the VM with the bridge (174 ms) is now ahead of
the default engine, which runs the short `while` in the tree-walker.

Not measured: Linux, ARM64, peak memory, `loop` / `mandel` / `maps` after the back edge was changed (measured
before it: no difference), the network benchmarks.

**A fault in the method, found here.** The first three attempts were discarded. A binary that had just been
copied started about 3 ms slower than an older file with the same bytes (0.8.10 against a fresh copy of
itself: `startup` 1.24 [1.21, 1.26], `fib` 1.12 [1.11, 1.13]); and the binary that runs `compare.fg`, being
in memory already, started about 4 ms faster than the other when it was one of the two. With copies made at
the same moment and a third binary running the script, the same pair gives 1.00. `bench/compare.fg` now copies
both binaries before it measures and says the runner must be a third one. The cause on macOS was not
investigated. Comparisons of 0.8.10 with 0.8.9 were made between files of different ages, and their short
programs (`fib`, `loop`, `mandel`, `sort`, `strings`: tens of milliseconds) may carry up to about 3 ms of
this; they were not repeated.
