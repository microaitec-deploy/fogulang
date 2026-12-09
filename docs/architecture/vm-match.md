# `match` and conditional expressions, on the VM

| | |
| --- | --- |
| **Purpose** | Let the bytecode VM run a function that contains a `match` — or a conditional expression (`c ? a : b`), which the parser turns into one |
| **Kind of change** | Not architectural: one more construct compiled by the opt-in VM, with the scopes `vm-closures.md` introduced. Acceptance tests, the full suite, measurements |
| **Status** | **Built, tested and measured on macOS x86-64 (2026-12-09): §7.** Not measured on Linux; not validated on the site's server |
| **Belongs to** | `performance-0.8.11.md`, candidate P1; follows `vm-closures.md` |

## 1. Why this piece

After `vm-closures.md` the VM refuses 94 of 3 252 functions over `bench/`, `examples/`, `../libs` and
`../server/src`; 79 of them for a `match`. Part of those have no `match` in their source: `c ? a : b` is
desugared by the parser into `match !!(c) { true => a, _ => b }` (`parser.rs`, `conditional`), so one
conditional expression sends its whole function to the tree-walker.

## 2. What `match` is today (`Interpreter::eval_match`, the reference)

- the subject is evaluated once;
- the arms are tried in order. `_` matches. A literal pattern is an expression, evaluated when its arm is
  tried and compared with `values_equal` — structural for lists, maps and tuples, identity for the rest, and
  **not** a struct's `equals` method, which `==` does ask. A name matches anything and binds the subject to
  it, immutable; with `if guard` the guard is evaluated with the name bound and the arm matches when it is
  truthy. `a | b` matches when one alternative does, tried in order;
- the body of the arm that matched is an expression, evaluated in a scope of its own that holds the binding;
- no arm: the run-time error `non-exhaustive match: no arm matched`, at the statement's line.

## 3. Design

Compiled as a chain of tests and jumps, the subject in a register (a copy, unless it is a local that nothing
in the arms can assign):

| Pattern | Code |
|---|---|
| `_` | nothing |
| literal | the expression into a temporary, `Same T K S` (new: `R[T] = values_equal(R[K], R[S])`), `JmpF` to the next arm |
| name | a register of the arm's scope, `Move` from the subject; immutable |
| name `if` guard | the same, then the guard and `JmpF` to the next arm (which clears the register) |
| `a \| b` | each alternative's test; one that matches jumps to the body |
| after the last arm | `NoMatch` (new): the error above |

`Same` is a new instruction because `Eq` asks a struct's `equals` and a pattern must not.

**The binding and closures.** A name the arm binds is a register like any local — unless a function literal
of the function reads that name, and then it lives in a scope (`vm-closures.md`): the arm opens one
(`ScopePush`), declares the name in it (`Declare`, as a parameter is) and ends it after the body or after a
guard that failed (`ScopePop`). An arm of its own scope cannot overwrite a captured local of the same name.
The tree-walker makes one scope for the guard and another for the body; here it is one. The binding is
immutable and holds the same value in both, so no program can tell them apart.

**Conditional expressions.** The exact shape the parser produces — subject `!!(c)`, arms `true => a` and
`_ => b` — is compiled as `c`, `JmpF`, `a`, `Jmp`, `b`: `!!(c) == true` is what `JmpF` tests. Nothing else is
special-cased.

**Refused:** a `|` with a name among its alternatives (the alternatives could bind different names, and
which name the body sees would depend on the run), and an arm whose body is a block expression
(`{ let t = f(x); t * 2 }`), which the VM does not compile anywhere yet.

## 4. What must stay true

| | Kept by |
|---|---|
| the same arm is chosen as on the tree-walker | the same order, `values_equal` itself, the same truthiness |
| the subject is evaluated once, and an arm that assigns the subject's variable does not change what is matched | the subject is a copy when an arm can assign |
| a pattern does not call `equals` | `Same`, not `Eq` |
| the error and its line when no arm matches | `ops::ERR_MATCH`, raised as any VM error; `tests/spec/error_match.fg` |
| closures made in an arm see the binding of their own evaluation | the arm's scope |
| a function without `match` pays nothing | no change to any other instruction; measured on `bench/` |

## 5. Acceptance tests (before the code, three engines, expected output written by hand)

`tests/spec/vm_match.fg`: every kind of pattern (number, text, `true`, `nil`, a list, a field of a map, `|`,
`_`, a name, guards that fail and fall through); a subject with a side effect, counted; a statement `match`
in a loop; nested `match`; conditional expressions, nested, on values that are truthy without being `true`;
an arm that assigns the subject's variable; a binding that shadows a parameter, and one that has the name of
a captured local; closures made in arms inside a loop; `?` inside an arm; a struct with `equals` as subject
and pattern; a `match` in a loop long enough to be lent to the loop JIT. `tests/spec/error_match.fg` already
covers the error on the three engines.

## 6. Measurements

As `vm-closures.md` §7: against the build before, `bench/compare.fg` with same-age copies, a third binary as
runner and old-against-old alongside; every program of `bench/` on both engines (no difference expected), and
a program built on `match` and conditional expressions, default engine against `--engine=vm`, before and
after. Then the count of what the VM still refuses.

## 7. Built, tested, measured (2026-12-09, macOS x86-64)

**Built** as §3. Two instructions were added, `Same` and `NoMatch`; the rest is `Move`, `JmpF`, `JmpT`, `Jmp`,
`Clear` and the scope instructions of `vm-closures.md`.

**Found on the way, and fixed apart:** `tests/spec/vm_match.fg`, run with the JIT's low thresholds, stopped
with a panic in `crates/fogu-fir/src/lower.rs` — on the default engine too, and in 0.8.9 and 0.8.10 as
released: a `match` in which one arm binds a name and another does not, in a function the JIT compiles
(`CHANGELOG.md`, `tests/spec/fir_match_bind.fg`). It was not in the VM.

**Tested.** `tests/spec/vm_match.fg` (§5; expected output written by hand, the same on the three engines
with default and low thresholds); `tests/spec/error_match.fg`; the spec suite: 290 tests, the 6 known
failures of `sync_worker` on macOS and no other; unit tests of every crate; `tests/stress/*` on the three
engines; `scopes_diff.py`, 1 000 programs, 0 differ, on the VM and on the default engine.

**Coverage.** Over `bench/`, `examples/`, `../libs` and `../server/src` (3 252 named functions) the VM now
refuses 16: `fg` 6, channel operators 4, `?.` 3, `import()` 1, a function declared in a function 1, `defer`
1. It refused 94 before this piece and 245 before `vm-closures.md`.

**Measured** against the build before this change (the one of `vm-closures.md`; `bench/compare.fg`, same-age
copies, a third binary as runner, old-against-old alongside), ratio new / old of the medians, 95% interval:

| | `--engine=vm` | default engine | old against old (vm · default) |
|---|---|---|---|
| `dispatch` (new: a classifier, a state machine and an instruction list, all `match` and `c ? a : b`), 9 runs | **1 121.9 → 485.3 ms, 0.433 [0.411, 0.438]** | 1 121.0 → 1 111.0 ms, 0.991 [0.974, 1.000] | 1.024 [0.861, 1.083] · 0.999 [0.943, 1.003] |
| `callbacks`, 9 runs | 345.1 → 340.2 ms, 0.986 [0.981, 0.993] | 0.998 [0.929, 1.037] | 1.002 [0.997, 1.022] · 0.983 [0.899, 1.013] |
| the ten programs of `bench/`, `startup`, `vm_hot`, `vm_short`, 9 runs | 0.964 to 1.035 | 0.985 to 1.032 | 0.955 to 1.022 · 0.956 to 1.015 |
| `fib`, 25 runs | 1.030 [1.012, 1.042]; the binaries swapped: 0.995 [0.969, 1.019] and 1.019 [0.990, 1.031] | 1.001 [0.984, 1.016] | 0.999 [0.980, 1.033] and 1.017 [0.986, 1.035] · 1.018 [0.992, 1.037] |
| `mandel`, 25 runs | 1.019 [0.970, 1.079] | 1.009 [0.992, 1.034] | 1.020 [1.001, 1.043] · 0.983 [0.954, 1.018] |
| `vm_hot`, 25 runs | 1.005 [1.000, 1.010] | | 1.009 [1.003, 1.020] |
| `parser`, 15 runs | | 1.012 [0.998, 1.027] | (9 runs) 1.007 [1.005, 1.023] |
| peak memory of `dispatch` | 7.6 → 7.6 MB | 7.4 → 7.5 MB | |

Reading:

- **A speed-up where the code is `match`:** on `dispatch` the VM takes 0.43 of the time it took, and 0.44 of
  the default engine's (485 against 1 111 ms). Before, every function of that program ran on the tree-walker
  on both engines.
- **No regression detected.** Four programs of the 9-run round were 2 to 3.5% slower with intervals above 1
  (`fib` and `vm_hot` on the VM, `mandel` and `parser` on the default engine). `fib` on the VM repeated it with
  25 runs (1.030), so it was taken as a probable regression and examined: the bytecode of `fib` is the same in
  both builds, its JIT compile time is the same, 120 interleaved runs of each binary timed outside the tool
  gave 1.005 with equal minima — and with the two binaries swapped in the tool, the *old* one came out 1.9%
  slower in one run and 0.5% faster in another, as two copies of the old one differ by 1.7%. The difference
  follows the tool's second place, not the build. The other three are inside what identical binaries show.
- **The tool, found here:** on 30 ms programs `bench/compare.fg` puts the binary given second up to about 2%
  behind an identical one, often with an interval that excludes 1. A difference of that size on a short
  program is not evidence until it survives swapping the two. The cause is not known.
- Load: every comparison started with the 1-minute and 5-minute load below 3; the 1-minute load passed 3 (up to
  3.65) at the end of three of them. The machine slept between the rounds.

**Not done.** Linux x86-64; the site's server under load on `--engine=vm`; block expressions as arm bodies.
The state is *measured* on one machine, not *validated*.

**What it means for P1.** With 16 of 3 252 functions left to the tree-walker, coverage no longer stands
between the VM and being the default engine. What stands is measurement: the VM against the default engine on
every program, on Linux as well, start-up and memory included, and the site's server — `performance-0.8.11.md`.
