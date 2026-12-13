# Canonical semantic contract (inventory)

Given a Fogu program, which behaviours are guaranteed whatever engine runs it, and which
depend on the runtime or the platform? This page answers with what was observed, not with
what is wished: it is the inventory that comes before the rules
([maturation-post-0.8.11.md](maturation-post-0.8.11.md) §3.1, §6 step 1). Nothing here is
normative yet. A behaviour becomes a rule only when its decision is confirmed below.

State: started on 2026-12-12 with Fogu 0.8.12. The seven domains have a first inventory (211 cases). An inventory is not a proof: §8 lists what no case exercises.

## 1. Purpose, scope, authority

- **Scope:** the observable behaviour of a program: what it prints, the errors it ends
  with (kind, text, file and line), its exit code, and the state later code can see.
  Time, memory and speed are not part of it.
- **Authority, in order:** a decision recorded in §9; then `docs/spec.md` where it says
  something that is implemented; then what the interpreter does. Where the last two
  disagree, or only the interpreter speaks, the behaviour is listed as open, not as a rule.
- **Not evidence of equivalence:** engines agreeing on the cases below shows those cases
  agree. What was not exercised is listed in §8 as not exercised.

## 2. The engines

| Engine | Flag | Runs |
|---|---|---|
| Interpreter | `--no-jit` | everything; the semantic reference |
| JIT | default | the interpreter, plus compiled code for the numeric subset (`docs/jit.md`); anything else falls back to the interpreter |
| VM | `--engine=vm` | bytecode per function; what it does not compile runs on the interpreter; with or without the JIT |

No engine may silently change the observable behaviour of a program to run it faster.

## 3. Categories

| Category | Means |
|---|---|
| Language | guaranteed by the language, whatever runs it |
| Runtime | guaranteed by the official implementation |
| Platform | depends on the system or the hardware |
| Unspecified | no decision yet |

The category printed beside each case in `tests/contract/*.observed.md` is a **proposal**
made while writing the case. It becomes the classification when §9 records it.

## 4. Domains

| # | Domain | Inventory | Cases | Engines differ on |
|---|---|---|---|---|
| 1 | Values, types, conversions | done | 54 (`tests/contract/01_values.fg`) | none |
| 2 | Numeric limits | done | 34 (`tests/contract/02_numeric_limits.fg`) | none since D-01 was fixed (§7) |
| 3 | Errors and propagation | done | 37 (`tests/contract/03_errors.fg`) | none |
| 4 | Panics and the end of execution | done | 21 (`tests/contract/04_end_of_execution.fg`) | none |
| 5 | Mutability and `const` | done | 31 (`tests/contract/05_const.fg`) | none |
| 6 | Concurrency and workers | done, only what does not depend on timing | 22 (`tests/contract/06_concurrency.fg`) | none |
| 7 | JIT and fallback | done | 12 (`tests/contract/07_jit_fallback.fg`) | none |

How the inventory is made: `python3 tests/contract/run.py target/release/fogu --write`
runs every case as a program of its own on the interpreter, the JIT (thresholds of
`tests/spec.rs`, so functions and loops are compiled), the VM and the VM without the JIT,
compares stdout, stderr and the exit code, and writes what the interpreter did to
`tests/contract/<domain>.observed.md`. A case is never changed to hide a difference.

### 4.1 Values, types and conversions: what was observed

Full table: [`tests/contract/01_values.observed.md`](../tests/contract/01_values.observed.md).
Where it is implemented: `runtime/value.rs`, `runtime/ops.rs` (`Sized`, the shared error
texts), `native/context.rs` (`int float str typeof`), `interpreter.rs` (`type_matches`,
`destructure`); the VM calls the interpreter's functions for these operations
(`runtime/vm/exec.rs`); the JIT compiles only int/float/bool code and leaves the rest.

Agreed by the spec, the interpreter and the three engines:

- `typeof` names: `nil bool int float str duration list map fn struct error chan tuple buffer`.
- No implicit conversion: `"10" + 2`, `true + 1`, `1 < "2"`, `nil < 1` end the program
  (`operator not applicable between …`, `cannot compare …`). `==` across types is `false`.
- `int + float` is a float; `int / int` is an int truncated toward zero; `%` takes the sign
  of the dividend.
- Only `false` and `nil` are falsy.
- Lists and maps compare by structure; structs by identity unless `equals` is defined.
- `int("x")`, `float("x")`, `int("")`, `int("1.5")`, `int("9223372036854775808")` are error
  values, not the end of the program. `int(3.9)` is 3, `int(-3.9)` is -3.
- Sized conversions wrap (`int8(128)` is -128); a sized **annotation** refuses a value out
  of range.
- A missing map key reads `nil`; an index out of bounds ends the program; negative indices
  count from the end; maps keep their keys sorted when printed (`{z: 1, a: 2}` prints
  `{a: 2, …}`).
- Text is counted and indexed in characters.

Observed, the same on the three engines, **not decided** (the spec is silent or says otherwise):

| # | Behaviour observed | Question |
|---|---|---|
| O-01 | `int(" 10 ")`, `float("  2 ")` and `int("0x10")` are error values | Is surrounding space refused on purpose? Are prefixed literals accepted only in source? |
| O-02 | `int(true)` is 1, `int(false)` is 0; `int(nil)` ends the program | Is a bool convertible when `true + 1` is refused? |
| O-03 | `1 == 1.0` is true; an int is compared with a float as a float: `9007199254740993 == 9007199254740992.0` and `9223372036854775807 == 9223372036854775807.0` are true, `9223372036854775807 < 9223372036854775808.0` is false | Exact comparison, or the float one as now? |
| O-04 | An int literal beyond 64 bits is a lexical error; `-9223372036854775808` is accepted | language rule to write down |
| O-05 | `int()` of NaN, infinity or a float out of range ends the program (it is not an error value, unlike `int("x")`) | Should both fail the same way? |
| O-06 | `let x: uint8 = 255` then `x = x + 1` prints 256: the annotation of a local is checked when it is declared, not when it is assigned | Is a local's annotation a check of the first value only? |
| O-07 | `2s + 1` is refused; `2s * 2` is 4s | which duration arithmetic exists |
| O-08 | A map prints, and gives its keys, sorted by key, not in the order they were inserted; the spec (§8.3) does not say which | write the rule |
| O-09 | How floats print (`1e21`, `1e-7`, `100000000000000000000.0`, `-0.0`, `NaN`, `inf`) | Runtime or language? Programs compare printed output |

### 4.2 Numeric limits: what was observed

Full table: [`tests/contract/02_numeric_limits.observed.md`](../tests/contract/02_numeric_limits.observed.md).
Where: `runtime/ops.rs` (checked arithmetic and the error texts shared by the interpreter
and the JIT: `integer overflow`, `division by zero`, `negative shift count`, `negative
integer exponent in '**' (use float)`), `runtime/jit.rs` (overflow checks in compiled
code), `runtime/vm/exec.rs`.

Agreed on the three engines, each function compiled before the limit was reached:

- `+ - * ** unary -` and `+=` on ints beyond 64 bits end the program with `integer
  overflow`; so do `MIN / -1`, `math.abs(MIN)`, a duration beyond its range and a loop
  counter. Nothing wraps silently.
- `/` and `%` by an int zero end the program with `division by zero`. `MIN % -1` is 0.
- Floats never end the program: `1.0 / 0.0` is `inf`, `0.0 / 0.0` is `NaN`, `1.0 % 0.0`
  is `NaN`, a product beyond the range is `inf`, an underflow is `0.0`.
- `<<` by 64 or more is 0, `>>` keeps the sign, a negative count ends the program.
- `int ** negative int` ends the program; `0 ** 0` is 1; `**` is right-associative.
- Recursion without end ends the program with `stack overflow (recursion too deep)`.
- `float(int)` above 2**53 loses precision without an error.

Observed, not decided:

| # | Behaviour observed | Question |
|---|---|---|
| O-10 | `math.round(2.5)` is 3, `math.round(-2.5)` is -3 (half away from zero) | language rule to write down |
| O-11 | A runtime error inside an `fg` task (an overflow, a division by zero) ends that task, is printed with `in the fg task started at …`, and the program goes on and exits with 0 | Should the exit code say a task failed? (domain 4) |

### 4.3 Errors and propagation: what was observed

Full table: [`tests/contract/03_errors.observed.md`](../tests/contract/03_errors.observed.md).
Where: `interpreter.rs` (`propagate`, `propagated_return`, `destructure`, `run_body`),
`runtime/vm/exec.rs` (the same functions, called from the VM), `native/collections.rs`
(`error`, `panic`), `toolkit/diag.rs` (how an error is shown). Spec §28 to §31.

Agreed by the spec, the interpreter and the three engines:

- An error is a value (`typeof` is `error`; `.message`, `.cause`); one that is neither
  handled nor propagated changes nothing.
- `?` stops the function for an error or a tuple ending in one, and gives the other
  values of a tuple ending in `nil`; any other value, a list included, passes as it is.
  The function then returns `(nil, error)`, or as many `nil`s as its declared tuple, or
  the error alone when it declares `: error`. In a closure it returns from the closure.
  At the top level it ends the program (`propagated by '?' outside a function`).
- `const [v, err] = error("e")` gives `nil` and the error; missing values are `nil`.
- `defer` runs in reverse order when the function returns, when `?` propagates, when a
  runtime error ends the program and on `panic`.
- `panic(x)` ends the program with `panic: <x as text>` and exit code 1.
- A programming error ends the program: an operation on `nil`, a value that is not
  callable, an unknown method or field, too many arguments, a wrong argument type to a
  native function, a `match` with no arm. An operational error of a native function (a
  missing file, bad JSON) is an error value.
- A name that does not exist is refused before the program runs: nothing is printed.

Observed, not decided:

| # | Behaviour observed | Question |
|---|---|---|
| O-12 | `error("a") == error("a")` is false: errors compare by identity | spec §12 is silent; how should a program compare errors: by `.message`? |
| O-13 | A call with **fewer** arguments than parameters runs with `nil` for the missing ones (`fn f(a, b)`, `f(1)` is accepted); one with **more** ends the program | Is the asymmetry meant? |
| O-14 | `error(42).message` is the text `42` (`typeof` is `str`); `panic({ code: 7 })` prints the map | write down that a message is always text |
| O-15 | `e.trace` exists and is a list; what it holds was not inventoried | spec §29 names it; contract or diagnostics? |
| O-16 | The spec (§30) says `?` "can only be used in a function whose return type contains `error`". Observed: it is refused before the program runs in a function annotated with a type without `error` (`: int`), and accepted in a function without a return annotation and at the top level | fix the spec to what is implemented |

### 4.4 Mutability and `const`: what was observed

Full table: [`tests/contract/05_const.observed.md`](../tests/contract/05_const.observed.md).
Where: `docs/architecture/const-freeze.md`; `interpreter.rs` (`declare`, the freeze on
`const`), `value.rs` (a frozen container is a shared borrow never returned, so every
engine's write meets the same test); the JIT leaves a loop that would write to a frozen
value to the interpreter. Spec §13.

Agreed by the spec, the interpreter and the three engines:

- A `const` name cannot be assigned or compound-assigned (`cannot assign to 'x' because it
  is a const binding`), nor a name declared twice in a scope; an inner scope may shadow it.
- A list, a map or a struct instance taken by a `const` (or by `const [a, b] = …`) is
  frozen with everything reachable from it: a write through that name, another name, a
  function, a method on `this`, a closure or a compiled loop ends the program with `cannot
  change a value held by a const`. Reads are unchanged; `sort()` and `reverse()` return new
  lists.
- A copy is a new value (`slice(0)` one level, `deepClone()` all of them).
- Not frozen: channels, buffers, functions, native objects; loop variables and parameters
  are not `const` declarations.

Observed, not decided:

| # | Behaviour observed | Question |
|---|---|---|
| O-17 | Freezing is for the life of the **value**, not of the `const`: a list a function binds to a local `const` stays frozen for its caller after the function returned; a frozen value given to a `let`, or received from a channel, stays frozen | It follows from the design (`const-freeze.md`), and it is what broke five libraries of `../libs` (a handle whose methods change it, held by a `const` anywhere). Is "frozen for ever, everywhere" the rule to write, and should library handles keep their changing state out of the struct (as `supervisor` does) so that `const led = gpio.output(17)` works, as it does for a native object? |

### 4.5 Panics and the end of execution: what was observed

Full table: [`tests/contract/04_end_of_execution.observed.md`](../tests/contract/04_end_of_execution.observed.md).
Where: `toolkit/mod.rs` and `toolkit/diag.rs` (exit codes, how the error is shown),
`runtime/sched.rs` (tasks, deadlock detection, `--strict`), `interpreter.rs` (`defer`).
Spec §31 to §34, §54.

Agreed on the three engines:

- A program that ends normally exits with 0; a runtime error or a panic at the top level
  exits with 1 after printing the error; what was printed before it is kept, in order.
  `Fogu.exit(n)` exits with `n`.
- The program ends when its top level ends: a task still sleeping or blocked is not waited
  for; a task that is ready when the top level ends runs first.
- A panic, a runtime error, a stack overflow or a send on a closed channel **inside an `fg`
  task** ends that task, is printed with `in the fg task started at …`, and the program
  goes on. With `--strict` the program ends there with exit code 1.
- When every task is blocked on channels the program ends with `deadlock: all tasks are
  blocked waiting on channels`.
- A receive from a closed channel gives what is left, then `nil`; closing twice is accepted.

Observed, not decided:

| # | Behaviour observed | Question |
|---|---|---|
| O-11 | (from §4.2) after a task failed, the program still exits with 0 | Should the exit code say a task failed? |
| O-18 | `Fogu.exit(n)` does not run pending `defer`s; when the top level ends or panics, the `defer`s of tasks still alive do not run | Is `defer` a guarantee only for a function that returns or fails? A file or a lock released in a `defer` is not released on these paths |
| O-19 | A send on a closed channel ends the sending task and cannot be handled as a value (also found by the ledger) | a design note: a send that can fail as a value |
| O-20 | `defer` at the top level is refused (`'defer' outside a function`) | language rule to write down |

### 4.6 Concurrency and workers: what was observed

Full table: [`tests/contract/06_concurrency.observed.md`](../tests/contract/06_concurrency.observed.md).
Where: `runtime/sched.rs` (tasks, channels, `select`, deadlock), `native/base/sync.rs`
(`Worker`, `Channel`, `Mutex`, `WaitGroup`), `docs/architecture/fde.md`, `fde-m2.md`,
`fde-m3.md`. The tests of `tests/spec` for the same area (`sync_worker*`, `worker_*`,
`task_*`, `concurrency`) run on the three engines too.

Agreed on the three engines:

- A new `fg` task runs at once, until it first waits; then its starter goes on. Tasks made
  ready in an order run in that order. One thread runs a program's tasks: between two
  waits a task is not interrupted.
- An unbuffered send waits for its receiver; a buffered channel keeps order and blocks
  when full; `for v in ch` ends when the channel is closed; `select` takes a ready case,
  `default` when none is.
- A value sent on a `chan` is the same value (not a copy). What goes to a `sync.Worker`
  or through a `sync.Channel` is a copy; the worker has its own globals.
- A `Mutex` serves its waiters in the order they asked; one worker serves its calls one
  at a time, in the order they were made.
- A runtime error inside a worker call, a function the worker does not have and a call to
  a closed worker are the call's error value. `w.done` gives `{ reason, message, code }`
  once, then reads as closed.

Observed, not decided:

| # | Behaviour observed | Question |
|---|---|---|
| O-21 | A struct instance or a function given to `w.call` **ends the program** (`cannot cross to another thread`), while every other failure of a call is an error value | programming error (as now) or error value? |
| O-22 | "A new task runs at once until it first waits" and "ready tasks run in the order they became ready" are what programs see (their output depends on it) | Language guarantees, or only what this scheduler does (Runtime)? A program must not depend on what is not guaranteed |
| O-23 | Until 2026-12-12 an HTTP handler of the threaded server path (Windows, macOS) could start inside a call of the running task, and whether it did depended on the engine (`docs/field-reports.md` §3.1). The working tree starts handlers only where a task waits or ends (`docs/architecture/http-handler-start.md`) | Adopt the proposal below as contract? |

**Proposal for O-23 (not adopted):** entering an ordinary call is not, by itself, a point
where execution passes to another task. Execution passes at the suspension points the
runtime recognises, where other ready tasks may advance. Execution is not preempted by
time. Every supported execution path keeps this, whatever the engine and the platform.
Still open with it: the list of suspension points, and the order guaranteed when several
tasks are ready (O-22).

Not inventoried here because it depends on timing or on the machine: fairness under load,
the order between a worker's answer and a timer, what `timeout` interrupts, how many cores
run workers. Those belong to the validation runs (`tests/apps/ledger`, `tests/stress`).

### 4.7 The JIT and its fallback: what was observed

Full table: [`tests/contract/07_jit_fallback.observed.md`](../tests/contract/07_jit_fallback.observed.md).
Where: `runtime/jit.rs`, `crates/fogu-fir`, `docs/jit.md`; `tests/stress/engines_diff.py`
generates programs for the same question.

Agreed with the interpreter, the function or the loop compiled first:

- A function compiled for ints and then called with floats, texts or `nil` gives the
  interpreter's result or its error, text and line.
- A loop whose values change type half way, or that meets a value it cannot add, goes on
  in the interpreter: the iterations before it happened once, in order, and their side
  effects are kept.
- An overflow, a division by zero or endless recursion in compiled code ends with the
  same error at the same line.
- A variable a compiled function reads, changed to another type, changes the result as in
  the interpreter.

## 5. Equivalence between engines

Draft, drawn from what was observed; it becomes a rule with §9.

1. For a program that does not read the clock, randomness, the system or the order of
   events outside it, the three engines give the same stdout, the same stderr (kind, text,
   file and line of the error) and the same exit code.
2. Where they differ, the interpreter is right unless §9 records another decision, and the
   difference is a defect listed in §7 until it is fixed.
3. Time, memory and the number of threads are not part of the comparison.

## 6. Fallback of the JIT

Draft:

1. What the JIT does not compile runs on the interpreter, with nothing to see from the
   program but the time it takes.
2. Compiled code that meets a value or a condition it was not compiled for leaves to the
   interpreter at a point where every effect before it has happened exactly once and none
   after it has.
3. An error raised by compiled code has the text and the line the interpreter gives.

## 7. Known differences between engines

| # | Found | Difference | State |
|---|---|---|---|
| D-01 | 2026-12-12, cases N-26, N-26b | A value refused by a **return annotation**: the text of the error is the same, the line is not. The interpreter reports the line of the call (in fact the last line it recorded: a `return` statement records none); the VM reports the line of the `return`; the JIT, when it compiled the function, the line of the function. `fogu x.fg` and `fogu --no-jit x.fg` can so point at different lines for the same program. | **fixed** after 0.8.12: the interpreter keeps the line of the `return`, as the VM does (`run_body`); tests `return_annotation_line`, `return_annotation_range`. Decision taken by recommendation: the line of the `return` statement on every engine. |

## 8. Differential test matrix

| Source | Covers | Does not cover |
|---|---|---|
| `tests/spec` (306 programs × 3 engines) | every feature has a program; stdout, and stderr where an `.err` exists (each expected line must appear, so the reported line is compared only where the `.err` names it) | exit codes; lines of errors without an `.err` |
| `tests/stress/engines_diff.py` (generated programs × 5 runs) | numeric code, loops, recursion, strings, lists, maps, structs, closures, errors; stdout, stderr, exit code | tasks, channels, workers, the clock, I/O; return annotations that fail (D-01 was not found by it) |
| `tests/contract` (211 cases × 4 runs) | the seven domains, one behaviour a case | anything that depends on timing; modules of the standard library beyond `int float str json fs sync time math`; `--strict`; Linux and ARM64 |

Platforms: the 211 cases were run on macOS x86-64 and on Linux x86-64 (Ubuntu in a virtual
machine, the code of 0.8.12): what the interpreter prints and how each case ends are the
same on both, case by case; the only difference there was D-01, which that build still had.
`engines_diff.py`, seeds 1 to 300 on macOS with the fix: 0 programs differ.

Not exercised anywhere yet, as far as this inventory knows: the contract cases on ARM64
and on Windows; a differential comparison of programs
with tasks, channels and workers generated at random; error lines of every kind of error
(D-01 was found by the first case that looked at one).

### 7.1 Where the spec and the implementation disagree

Found by the review of 2026-12-12, each checked by running it. None is a difference
between engines.

| # | `docs/spec.md` says | Observed |
|---|---|---|
| S-01 | §33: `fg` schedules the task and returns immediately | the new task runs first, until it waits |
| S-02 | §9: annotations are checked at runtime when needed | the annotation of a local or a parameter is checked once: `let s: str = "a"` then `s = id(5)` holds 5, a `v: uint8` parameter can become 301; `fogu check` refuses `s = 5` written directly, so the checker and the runtime disagree (O-06) |
| S-03 | §34: `chan<int>` | the element type is not checked: `c <- "text"` is accepted |
| S-04 | §13: change a copy, `m.clone()` | `clone()` copies one level: an inner list is still frozen |
| S-05 | §8.2 points to §7 for freezing | it is §13 |
| S-06 | §35 (transfer of ownership), §57 (M:N scheduler, `FOGU_THREADS`) | text only, not run: one thread runs a program's tasks, and a value sent on a `chan` is the same value |

## 9. Decisions and known exceptions

| # | Date | Decision |
|---|---|---|
| D-01 | 2026-12-12 | A value refused by a return annotation is reported at the line of the `return` statement, on every engine. |

The questions O-01 to O-22 wait for a decision. **Recommended** (an independent
language-design review, 2026-12-12; what it ran is marked in its notes, the rest is
judgment). None is adopted until confirmed here.

| # | Recommended | Category | Code change |
|---|---|---|---|
| O-01 | keep: `int`/`float` take exactly a decimal literal, no spaces, no prefixes | Language | no |
| O-02 | keep `int(bool)`; `float(true)` is refused; `int(nil)` is a programming error | Language | no |
| O-03 | guarantee int/float comparison for ints within ±2**53, where it is exact; leave larger ints unspecified on purpose (today: compared as floats, so `==` is not transitive there) | Language / Unspecified | no |
| O-04 | keep | Language | no |
| O-05 | keep: a text that is not a number is operational (error value), `int(NaN)` a programming error | Language | no |
| O-06 | **change**: check an annotation at every assignment, as `fogu check` already assumes | Language | yes; breaks only programs that break their own annotation; needs a measurement first |
| O-07 | keep: duration ± duration, duration × ÷ number, duration ÷ duration is a float; duration ± number refused | Language | no |
| O-08 | keep: keys sorted when printing, in `keys()` and in `for k, v` | Language | no |
| O-09 | guarantee the shortest digits that read back the same, and that a float prints as a float; leave the exponent thresholds to the implementation | Runtime | no |
| O-10 | keep half away from zero | Language | no |
| O-11 | keep: the exit code says how the top level ended; `--strict` is for batch and CI (a server with one failed handler must not exit non-zero on a clean shutdown) | Language | no; add `--strict` cases to `tests/contract` |
| O-12 | keep identity; document comparing `.message` | Language | no |
| O-13 | keep: a missing argument is `nil` (default parameters rest on it); too many is always a mistake | Language | no; optionally a `fogu check` warning |
| O-14 | a message is always text | Language | no |
| O-15 | `trace` exists and is a list; its content is diagnostics | Runtime | no |
| O-16 | fix the spec | Language | no |
| O-17 | keep "frozen for the life of the value, everywhere", and make it a rule for libraries that a handle keeps its changing state out of the frozen struct (closures, or a native object in a field), so `const led = gpio.output(17)` works as it does for native objects. A marker that exempts a struct from `const` is a new feature and ends the invariant: rejected unless a real library cannot do without | Language | none in `lang`; the libraries |
| O-18 | keep, as Go: `defer` belongs to a function that returns or fails; document `Fogu.exit(main())` | Language | no |
| O-19 | keep; a send that fails as a value is a new feature: a design note when an application needs it | Language | no |
| O-20 | keep | Language | no |
| O-21 | keep: a value that cannot be copied is a programming error, as a wrong argument type | Language | no |
| O-22 | Language: a task is not interrupted between two waits, a program's tasks never run in parallel, channels and `Mutex` are first in, first out. Runtime: a new task runs at once and ready tasks run in order (engines must agree; a portable program synchronises) | Language + Runtime | no |
