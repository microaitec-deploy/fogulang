# Functions that create closures, on the VM

| | |
| --- | --- |
| **Purpose** | Let the bytecode VM run a function that contains a function literal. Today such a function runs whole on the tree-walker |
| **Kind of change** | Architectural: where a function's variables live and how its scopes end — the part of the runtime the 0.8.10 scope leak was in (`closure-cycles.md`). Design note, measurements, the full suite |
| **Status** | **Built, tested and measured on macOS x86-64 (2026-12-09): coverage, no speed-up — §8.** Not measured on Linux; not validated on the site's server |
| **Belongs to** | `performance-0.8.11.md`, candidate P1; follows `vm-loop-jit.md` |

## 1. Why this piece

Of 3 251 named functions over `bench/`, `examples/`, `../libs` and `../server/src`, the VM refuses 245; 161 of
them because they contain a function literal (`vm-loop-jit.md` §1). In the site's server it is 27 of 84, and
they are the functions that set up routes and handlers. Idiomatic Fogu passes function literals to `map`,
`filter`, `sort`, route tables, `fg` and callbacks, so the refused functions are not a corner.

The gain is not known. The VM is 1.7× to 3.2× faster than the tree-walker on the programs measured, but a
function that creates closures spends part of its time in exactly what this design keeps as it is (variables
looked up in a scope). Nothing here is promised; §7 says what is measured before the design is called a gain.

## 2. What a closure is today

A function value is `FnValue { body, closure: Option<Rc<RefCell<Environment>>>, … }`: its code and **the scope
it was created in**. The tree-walker gives every call a scope (`Environment::call_scope`), every block that
declares something a child scope, and every loop iteration a scope it reuses when nothing kept the previous
one (`LoopScope`). A literal captures the scope current at that moment, whole, by reference: that is why two
closures made in two iterations see two different loop variables, and why a closure can change a local of the
function that made it after that function returned.

A scope held by a closure that the scope itself holds is a cycle. The tree-walker ends each scope through
`ScopeEnd` / `LoopScope` / `Environment::release`, which call `Environment::break_cycles`: the code corrected
in 0.8.10, with the rule "never undo a cycle on an incomplete count of the references to the scope".

The VM has none of this: a frame's locals are registers. It can already *run* a closure (a compiled body
reads any name that is not its own local from `f.closure`), but it cannot *make* one, because there is no
scope to capture.

## 3. Options

| | Option | For | Against |
|---|---|---|---|
| A | **Captured locals live in real scopes.** In a function that contains a literal, the locals a literal may name are kept in `Environment`s made and ended by the tree-walker's own functions; every other local stays a register. A closure is the same `FnValue` as today | one representation of a closure for both engines, so a closure made by one runs on the other; the scope-end code is shared, not written twice; small | a captured local costs a lookup by name, as on the tree-walker; no speed-up for code that only touches captured variables |
| B | **Upvalue cells** (`docs/bytecode.md`): each captured local is an `Rc<RefCell<Value>>`; a closure carries the cells it uses | captured access is one indirection; no scope objects | a second representation of closures beside `Environment` (the tree-walker, `fogu:vm`, `sync.Worker(fn)`'s source extraction, the JIT's bridge all read `FnValue.closure`); a second implementation of cycle breaking, for cells; much larger |
| C | Leave them on the tree-walker | no risk | 161 of 245 refusals stay |

**Proposed: A.** It moves the non-captured part of these functions to registers and bytecode with the least
new semantics, and leaves B open: cells can replace the scopes later, behind the same instructions, if a
profile shows captured access is what costs.

## 4. Design (option A)

**Which locals are captured.** Decided by the compiler, by name and on purpose too wide: a local is captured
if its name is mentioned anywhere inside any function literal of the function (`this` included). Too wide is
slower, never wrong; too narrow would be silent data loss, so the analysis has no clever cases. A name can
only reach a local lexically — there is no access to a function's scope by a computed name (to be confirmed
for `fogu:vm` contexts and the REPL, which work on module scopes).

**Where they live.** A frame of such a function has a stack of scopes (as it has iterators today):

- at entry: `Environment::call_scope(defining environment)`, with the captured parameters declared in it;
- a block that declares a captured local: a child scope while the block runs;
- a loop whose variable or body declares a captured local: a scope per iteration, reused exactly as
  `LoopScope::recycle` decides (only when nothing kept the previous one);
- a declaration of a captured local declares it in the current scope; reads and writes of it — and of every
  name that is not a register — are looked up from the **current** scope, which finds captured locals first
  and falls through to the defining environment. These are the instructions the VM already has for names it
  reads from an environment, pointed at the frame's current scope instead of the function's defining one.

**Making the closure.** A literal becomes `FnValue { closure: the current scope, … }`, as
`eval_fn_literal` builds it. Its body is compiled when it is first called, as any function's.

**Ending a scope.** On every way out — the end of the block, `break`, `continue`, `return`, a `?` that
propagates, an error — each scope the frame opened is ended innermost first by the **same functions** the
tree-walker uses (`ScopeEnd`'s check and `break_cycles`, `LoopScope`'s recycle, `Environment::release` for
the call scope). No new rule about when a scope may be emptied is written for the VM. Jumps out of nested
scopes pop them as they clear registers today; a frame discarded by an error pops what it still holds.

**The loop bridge.** `exec::lend` (`vm-loop-jit.md`) makes its scope a child of the frame's current scope
instead of the defining environment: a captured local the loop names is then found where it lives, and only
registers are moved.

**What stays refused:** `fg` with a literal, `defer`, `match`, functions and structs declared inside a
function, and a function with a container the escape analysis empties at scope end (`Stmt::Let::scoped`).

## 5. What must stay true

| | Kept by |
|---|---|
| a closure made on the VM is indistinguishable from one made by the tree-walker | the same `FnValue`, the same kind of scope |
| each iteration's closure sees its own variables | a scope per iteration, with the tree-walker's reuse rule |
| a closure changes the maker's local, and the maker sees it | one home for a captured local: the scope, never also a register |
| the memory behaviour of 0.8.10 (no leak per call; conservative retention when the walk cannot prove) | the same functions end the scopes; `tests/spec/closures_*.fg`, `tests/stress/closures_local.fg`, `scopes_diff.py`, the PostgreSQL long run |
| a function without a literal pays nothing | it has no scope stack: the compiler emits none of this for it; measured on `bench/` |
| error messages and lines | names are resolved by the interpreter's own lookup |

## 6. Acceptance tests (before the code, three engines, expected output written by hand)

- counters and accumulators (a closure changes a captured local after the maker returned); two closures
  sharing one variable; three levels of nesting; a closure that calls itself through a captured name;
- capture of a parameter, of `this` in a method, of a loop variable (`for` over a range, a list, a map with
  two variables; `while` with a local of the body): each closure its own value;
- a captured name shadowed in an inner block, and an inner local shadowing a captured global;
- closures made in a loop left by `break`, `continue`, `return` and `?`; an error raised with scopes open;
- closures passed to natives (`map`, `filter`, `sort`), stored in a list, a map, a struct field, returned;
- a lent loop (`vm-loop-jit.md`) that reads and writes a captured local;
- memory: the leak shapes of `closure-cycles.md` (a closure held only by its own scope, in a local and inside
  a container) run 100 000 times on `--engine=vm` with flat memory; the retention case stays retention;
- the existing `closures_*.fg` and every spec test, which then run these paths on the VM run.

## 7. Measurements

Against the build before this change, `bench/compare.fg` (same-age copies, a third binary as runner, an A/A
control alongside), on this Mac and on Linux x86-64:

| | Must show |
|---|---|
| every program of `bench/` on `--engine=vm` and on the default engine | no difference: functions without literals are untouched |
| a new program built on callbacks (`map` / `filter` / `sort` with literals, a counter factory, a route-table shape), default engine against `--engine=vm`, before and after | the gain or the absence of one, stated as it is |
| peak memory of the above; the 100 000-call leak shapes | flat, and not above the tree-walker's |
| the site's server (`../server`) under load on `--engine=vm`, before and after | throughput and p50 / p95 / p99: the validation case |

If the callback program shows no gain, the piece is recorded as "coverage, no speed-up" and option B is what
P1 needs next — or the VM stays opt-in.

## 8. Built, tested, measured (2026-12-09, macOS x86-64)

**Built** as §4, with these differences:

- *Which locals are captured* is narrower than "any name a literal mentions", and still never too narrow:
  a local is captured when a literal of the function reads the name from outside itself. The compiler finds
  the set by compiling until it stops growing — each literal is compiled as its own function, and the names
  it left to its environment are the ones that reach out, literals inside literals included. A literal the VM
  cannot compile falls back to the wide rule (every name it mentions).
- *A scope per iteration* is a new scope each time (`Environment::with_parent`), not `LoopScope`'s recycled
  one. Only loops whose variable or body declares a captured local have one.
- The frame keeps one pointer (the innermost open scope) and no count: the call's own scope is the one
  `Environment::is_call` says. With a count the frame grew from 64 to 80 bytes and a recursion to the stack
  limit peaked at 77 MB instead of 66 MB; with the pointer alone, and two indices narrowed to 32 bits, the
  frame is 64 bytes again and the peak is 66 MB.
- New instructions: `ScopePush`, `ScopePop`, `Declare`, `MakeFn` (`docs/bytecode.md`).

**Tested.** `tests/spec/vm_closures.fg` (the list of §6, expected output written by hand, three engines);
the spec suite: 288 tests, the 6 known failures of `sync_worker` on macOS and no other; unit tests of every
crate; `tests/stress/*` on the three engines by hand (`run.fg` needs GNU `time`); `scopes_diff.py`, 1 000
programs, 0 differ, on the VM and on the default engine. The leak shapes of `closure-cycles.md` run 20 000
and 200 000 times on `--engine=vm` peak at 9.1 MB both — by hand, not a suite test;
`tests/stress/closures_local.fg` peaks at 10 MB on the VM as on the default engine.

**Coverage.** Over `bench/`, `examples/`, `../libs` and `../server/src` (3 252 named functions) the VM
refused 245 and now refuses 94: the 161 refused for a closure are compiled or now stop at something else
(`match` 79, `fg` 5, channel operators 4, `?.` 3, others 3).

**Measured** against the build before this change (`bench/compare.fg`: same-age copies, a third binary as
runner, old-against-old alongside), ratio new / old of the medians with a 95% interval:

| | `--engine=vm` | default engine | old against old (vm · default) |
|---|---|---|---|
| `callbacks` (new: literals to `map` / `filter`, a counter factory, a table of handlers), 9 runs | 330.9 → 328.7 ms, 0.993 [0.886, 1.004] | 537.4 → 538.2 ms, 1.001 [0.985, 1.052] | 1.003 [0.982, 1.009] · 0.980 [0.857, 1.005] |
| the ten programs of `bench/`, `vm_hot`, 9 runs | 0.987 to 1.032, every interval includes 1 | 0.976 to 1.029, every interval includes 1 except `mandel` | up to 1.027 [1.010, 1.038] (`wordfreq`) and 0.978 [0.964, 0.997] (`orders`) between identical binaries |
| `mandel`, 25 runs | 1.025 [0.997, 1.047] | 1.010 [0.979, 1.045]; order swapped 1.000 | 1.000 [0.968, 1.026] · 1.006 [0.984, 1.025] |
| `startup`, 25 runs | 0.998 [0.982, 1.013] | 1.017 [0.970, 1.059]; order swapped 1.000 | 1.010 [0.987, 1.019] · 1.019 [1.002, 1.048] |
| `vm_short`, 25 runs | 1.007 [0.989, 1.018] | 0.994 [0.985, 1.012]; order swapped 0.994 | 1.003 [0.995, 1.020] · 0.998 [0.983, 1.023] |
| peak memory of `callbacks` | 9.5 → 9.4 MB | 9.3 → 9.4 MB | |

Reading:

- **No speed-up on the callback program.** The VM was already 1.6 times faster than the default engine on it
  before this change (330.9 against 537.4 ms), because the closures themselves were compiled; the functions
  that *make* them run few instructions, and moving those to the VM changes nothing that the runs can show.
  By §7 the piece is recorded as **coverage, no speed-up**.
- **No regression detected**, with this limit: in the 9-run round `mandel`, `startup` and `vm_short` came out
  2 to 4% slower with intervals above 1, and so did two programs between identical binaries. Repeated with 25
  runs, every interval of the three includes 1. A difference below about 3% is not excluded by these runs.
- Load: the rounds started with the 1-minute and 5-minute load below 3; the 1-minute load passed 3 (up to
  3.36) at the end of five of the nine comparisons, the last programs of each. The 15-minute load was 4.6 to 9
  throughout (builds and test runs before).

**Not done.** Linux x86-64; the site's server under load on `--engine=vm`; the PostgreSQL long run; a suite
test for the 100 000-call leak shapes on the VM. Until these, the state is *measured* on one machine, not
*validated*.

**What it means for P1.** Coverage was the obstacle to making the VM the default, not the source of its
speed: with closures in, `match` is what keeps most of the remaining functions on the tree-walker (79 of 94).
