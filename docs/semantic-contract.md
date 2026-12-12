# Canonical semantic contract (inventory)

Given a Fogu program, which behaviours are guaranteed whatever engine runs it, and which
depend on the runtime or the platform? This page answers with what was observed, not with
what is wished: it is the inventory that comes before the rules
([maturation-post-0.8.11.md](maturation-post-0.8.11.md) §3.1, §6 step 1). Nothing here is
normative yet. A behaviour becomes a rule only when its decision is confirmed below.

State: started on 2026-12-12 with Fogu 0.8.12. Domains 1 and 2 are inventoried; 3 to 7 are not.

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
| 2 | Numeric limits | done | 34 (`tests/contract/02_numeric_limits.fg`) | 2 (the line of one error, §7 D-01) |
| 3 | Errors and propagation | not started | | |
| 4 | Panics and the end of execution | not started | | |
| 5 | Mutability and `const` | not started | | |
| 6 | Concurrency and workers | not started | | |
| 7 | JIT and fallback | not started | | |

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
| O-08 | Spec §8.3 says maps print in insertion order nowhere; they print sorted by key | write the rule (`CLAUDE.md`: "map iteration is ordered") |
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

## 5. Equivalence between engines

Not written yet. It will be drawn from the decisions of §9 once domains 3 to 7 are inventoried.

## 6. Fallback of the JIT

Not written yet (domain 7).

## 7. Known differences between engines

| # | Found | Difference | State |
|---|---|---|---|
| D-01 | 2026-12-12, cases N-26, N-26b | A value refused by a **return annotation**: the text of the error is the same, the line is not. The interpreter reports the line of the call (in fact the last line it recorded: a `return` statement records none); the VM reports the line of the `return`; the JIT, when it compiled the function, the line of the function. `fogu x.fg` and `fogu --no-jit x.fg` can so point at different lines for the same program. | open. Recommended: the line of the `return` statement on every engine (the place to fix), with a test in `tests/spec`. |

## 8. Differential test matrix

| Source | Covers | Does not cover |
|---|---|---|
| `tests/spec` (306 programs × 3 engines) | every feature has a program; stdout, and stderr where an `.err` exists (each expected line must appear, so the reported line is compared only where the `.err` names it) | exit codes; lines of errors without an `.err` |
| `tests/stress/engines_diff.py` (generated programs × 5 runs) | numeric code, loops, recursion, strings, lists, maps, structs, closures, errors; stdout, stderr, exit code | tasks, channels, workers, the clock, I/O; return annotations that fail (D-01 was not found by it) |
| `tests/contract` (88 cases × 4 runs) | domains 1 and 2, one behaviour a case | domains 3 to 7 |

Not exercised anywhere yet, as far as this inventory knows: the behaviours of domains 3
to 7 as contract cases; the same cases on Linux and ARM64 (the runs above were on macOS
x86-64).

## 9. Decisions and known exceptions

None recorded yet. The questions O-01 to O-11 and the difference D-01 wait for a decision.
