# FIR prototype: technical specification

| | |
| --- | --- |
| **Implements** | step 0 of [fir.md](fir.md) (§11) |
| **Status** | Specification in progress. No code until the stabilization phase ends |
| **Sections** | §1–§2 written; §3–§13 drafts, refined one at a time |
| **Written** | 2026-12-01 |

## How to read this document

Three levels, kept apart:

| Level | Where | Changes when |
| --- | --- | --- |
| **Architecture** | [fir.md](fir.md): the problem, the principles, the scope, the success criteria | only through a new review of the proposal |
| **Specification** | this document: the contracts the prototype must respect — components and their boundaries, identities and relations, op semantics, invariants, acceptance criteria | when a contract is found wrong, with the reason written here |
| **Implementation** | the code, and the notes marked *Implementation note* here: Rust types, table layouts, algorithms, sizes | freely, as long as the contracts hold; sizes and speeds are **hypotheses to measure**, never requirements before measuring |

A statement in this document is a contract unless it is marked *Implementation note*.

## 1. Objective and scope

The prototype demonstrates one thing: **FIR can represent the parts of Fogu the JIT needs —
and closures, tuples, `?` and `defer` — as a real intermediate representation, built on
demand, cheaply enough.** It generates no machine code: code generation from FIR is step 1
of [fir.md](fir.md).

**Inputs:**

| Input | What it exercises |
| --- | --- |
| `bench/fib.fg` — the function `fib` | direct recursion, a call through a global, checked arithmetic |
| `bench/loop.fg` — the top-level `for` loop | a loop compiled by on-stack replacement (OSR), a carried variable |
| `bench/mandel.fg` — the nested `for` loops and the inner `while` | floats, mixed int/float arithmetic, `&&` as control flow, nested loops |
| `tests/fir/closure.fg` (new) | a captured variable the closure changes |
| `tests/fir/tuple_try.fg` (new) | `return a, b`, `const v, err = f()`, `f()?` |
| `tests/fir/defer.fg` (new) | `defer f(x)`, several defers, a `return`, an error |

**Excluded:** structs, `match`, strings beyond literals given to `print`, lists and maps,
`fg` tasks, channels, `select`, imports, sized numbers and type annotations, default
parameters that are used, variadic parameters. A unit using any of them is **rejected**
(§2.4) — the outcome an engine gives today for code it does not compile.

## 2. Internal architecture and component boundaries

This section fixes how FIR is born, who builds it, who validates it and how it reaches its
consumers. The rest of the specification fills in what each component does.

### 2.1 The pipeline

```text
             parser ──▶ AST ──▶ resolver ──▶ (program accepted)        interpreter runs the AST
                         │                                              (never reads FIR)
                         │
   requester (an engine) │ asks for one unit, with the facts it knows
   ──────────────────────┼───────────────────────────────────────────────────────────────────
                         ▼
                   ┌───────────┐   Unsupported(construct, position)  ──▶ requester falls back
                   │ lowering  │──────────────────────────────────────────────────────────────
                   └─────┬─────┘
                         │ fir.core unit
                         ▼
                   ┌───────────┐
                   │ verifier  │   (debug builds and tests)
                   └─────┬─────┘
                         ▼
                   ┌───────────┐   each pass followed by the verifier and its pass check
                   │  passes   │   (debug builds and tests)
                   └─────┬─────┘
                         ▼
                   ┌───────────┐   facts: parameter types, stable bindings
                   │ conversion│──── Unsupported ──▶ requester falls back
                   └─────┬─────┘
                         │ fir.num unit (or fir.core, for a consumer of fir.core)
                         ▼
                   ┌───────────┐
                   │ verifier  │
                   └─────┬─────┘
                         ▼
                     consumer            the JIT (step 1), the VM, the mcu compiler (later),
                                         the printer, the reference evaluator (prototype only)
```

### 2.2 Components and their responsibilities

| Component | Responsible for | Input | Output | Must not |
| --- | --- | --- | --- | --- |
| **Parser** | the syntax; the AST | source | AST | — (unchanged by FIR) |
| **Resolver** | diagnostics about the written program | AST | errors and warnings for `fogu check` and before a run | — (unchanged; stays on the AST, fir.md §2) |
| **Requester** | deciding *which* unit and *when* (thresholds, hotness) | its own state | a request: unit + facts | build FIR itself; read FIR it did not ask for |
| **Lowering** | the only translation AST → `fir.core` | unit reference + static module context | a `fir.core` unit, or `Unsupported` | produce user diagnostics; evaluate code; read run-time values; put AST nodes or pointers into the unit |
| **Verifier** | checking the invariants of §9 | a unit (and, for a pass check, the unit before the pass) | ok, or a `VerifyError` | change the unit; repair anything |
| **Passes** | transforming a unit within their contracts (§9.3) | a unit | a unit | move an op to another block (prototype); break a contract |
| **Conversion** | lowering one dialect into another (`fir.core` → `fir.num`) | a unit + facts | a unit of the target dialect, or `Unsupported` | keep an op of the source dialect |
| **Consumer** | using a unit (compile it, print it, evaluate it) | a verified unit + the facts | its own product | read the AST of the unit it received (no side channel: everything it needs is in the unit and the facts) |
| **Printer** | the text form (§10) | a unit | text | change the unit |
| **Reference evaluator** | proving the unit carries the program's meaning (§12) | a unit + arguments | output, error, written-back values | ship in any release |

Two boundaries matter most:

- **The lowering is the only reader of the AST on the engines' side.** Everything an engine
  learns about a unit, it learns from FIR. A consumer that reaches back into the AST is a
  defect — it is how FIR would turn into "the AST moved into another structure".
- **The resolver and FIR do not overlap.** The resolver judges the written program and talks
  to the programmer. FIR receives a program the resolver already accepted and talks only to
  engines. FIR repeats no diagnostic.

### 2.3 Static and dynamic information

| | `fir.core` | `fir.num` (and other target dialects) |
| --- | --- | --- |
| Built from | the AST and the static module context only | a `fir.core` unit + **facts** from the requester |
| Depends on run-time values | no | yes, only through the facts |
| May be cached | yes, per unit (§2.6) | yes, per unit and facts |

**Static module context** (given to the lowering): the file, the names bound at module level,
which native globals are not shadowed.

**Facts** (given to the conversion): the parameter types of the specialization (`int`,
`float`, `bool`), which global bindings are stable and what they hold, and the redefinition
epoch under which those facts were read (`REDEFINE_EPOCH`). A unit built under one epoch is
not used under another — the JIT's rule today.

Keeping the two apart makes the lowering a pure function of the AST: the same unit gives the
same `fir.core`, whatever the program has done so far.

### 2.4 The three error channels

| Channel | Meaning | Who handles it | Visible to the user |
| --- | --- | --- | --- |
| **`Unsupported { construct, position }`** | the unit uses something the lowering or a conversion does not represent (yet) | the requester: it falls back, as the JIT bails today (`--jit-debug` names the construct and line) | no, except in the debugging output engines already have |
| **`VerifyError { rule, op, position }`** | a component produced invalid FIR: a **bug** | debug builds and tests fail on it; release builds do not run the verifier | no — never a diagnostic about user code |
| **Run-time errors** of the program | the program fails while compiled code runs | the engine raises the interpreter's message, with the op's file and line | yes, exactly as the interpreter shows it |

FIR never produces a user-facing error **while it is being built**. A program that the
interpreter would run either gets a unit or gets `Unsupported`; it never gets a new message.

### 2.5 Interfaces between components

The contracts, independent of the exact Rust signatures:

```text
lower(unit: UnitRef, module: &ModuleContext)          -> Result<Unit<Core>, Unsupported>
verify(unit: &Unit<D>)                                -> Result<(), VerifyError>
check_pass(before: &Unit<D>, after: &Unit<D>, pass)   -> Result<(), VerifyError>
run(unit: Unit<D>, pipeline: &[Pass])                 -> Unit<D>
convert_num(unit: &Unit<Core>, facts: &Facts)         -> Result<Unit<Num>, Unsupported>
print(unit: &Unit<D>)                                 -> String
```

- `UnitRef` names a function body or a loop statement **inside an AST the caller keeps
  alive**; the unit built from it holds no reference to it (§2.2).
- A `Unit` is a self-contained value: it can be printed, verified, evaluated or compiled with
  nothing but itself and the facts.
- Every interface is deterministic: the same inputs give the same unit, op for op, value for
  value — so golden tests (§12) are stable.

### 2.6 Lifetime, ownership and caching

- A unit is **owned by the requester** and lives for one request; it is dropped as a whole
  when the consumer is done.
- **Caching** is allowed and optional: a `fir.core` unit per body, a target unit per body and
  facts. A cache entry must not outlive the AST body it came from — the JIT's existing rule
  (a `Weak` to the body, so a new body at the same address never inherits an old entry).
  Whether caching pays is measured (§12), not assumed.
- *Implementation note:* the prototype may skip caching entirely; its measurements build each
  unit from scratch.

### 2.7 Threads and isolation

- FIR is built, verified and consumed **on the thread of the worker that asked for it**.
  Units are never shared between workers; nothing requires them to be `Send`.
- There is no global mutable state; a cache, if any, is per thread — the isolation
  fundamental of the engineering principles.

### 2.8 When FIR is built

Only when a requester asks (fir.md §7). In the prototype, the requester is the `fir-proto`
harness, which asks for the units of §1 exactly as the JIT would choose them: a function
after its call threshold, a loop when the JIT would enter it by OSR. Start-up and cold code
never build FIR. §11 specifies the experimental link to the JIT.

### 2.9 Where the code lives

- A workspace crate **`crates/fogu-fir`**, depending only on `fogu-core` and `std`. It is
  **not a dependency of the `fogu` binary**: the release executable is unchanged by the
  prototype.
- The harness binary `fir-proto` in that crate:

  ```text
  fir-proto print   <file.fg> [--fn name] [--dialect core|num] [--types int,float]
  fir-proto verify  <file.fg>                  # every unit, at every boundary
  fir-proto eval    <file.fg>                  # the reference evaluator
  fir-proto measure <file.fg> [--runs 200]     # §12
  ```

- The only change to `fogu-core`: `#[doc(hidden)] pub` on the functions the reference
  evaluator reuses to give the interpreter's results and messages
  (`interpreter::eval_binary`, `interpreter::destructure`; `Value::is_truthy` and `ops.rs`
  are already public).

### 2.10 What this section decides, and what it leaves

| Decided here (specification) | Left to later sections | Left to implementation |
| --- | --- | --- |
| the components, their responsibilities and what each must not do | the data model (§3) | Rust signatures and module layout |
| the lowering as the only AST reader on the engines' side | the op sets (§4, §5) | caching or not, and its keys |
| static context vs facts | SSA construction (§6, §8) | how facts are represented |
| the three error channels | the verifier's rules (§9) | how `Unsupported` is surfaced in `--jit-debug` |
| units are self-contained, owned by the requester, per thread | the text form (§10) | |

---

*§3–§13 below are drafts carried over from the first version of this specification. Each will
be refined in its turn, with the same separation between contracts and implementation notes.*

## 3. Data model *(draft)*

**Contracts:**

- A unit has blocks, ops and values. Identifiers (`ValueId`, `BlockId`, `OpId`) are unique
  within their unit and mean nothing outside it.
- Every value has: an id, a type, an origin (op result, block argument, parameter, capture),
  its producer (the op or the block) and its index (which result, argument, parameter or
  capture). Its identity does not depend on where it is stored (fir.md §5).
- An op has a kind (dialect + opcode), operands (values), zero or more results, successors if
  it is a terminator, and a source position (file, line, column).
- A block has arguments (values) and a list of ops whose last one is its only terminator.
- Uses are derivable from the ops; a component that needs them computes them.

*Implementation note* (a hypothesis to measure, §12):

```rust
#[repr(C)]
pub struct Op {            // 16 bytes
    pub kind: u16,         // dialect (4 bits) | opcode (12 bits)
    pub ty: Ty,            // u8: type of the first result
    pub nres: u8,          // number of results
    pub a: u32,            // operand 0 — or start in a side `operands` vector for wide ops
    pub b: u32,            // operand 1 — or count, or an immediate
    pub res: u32,          // ValueId of the first result
}

#[repr(C)]
pub struct ValueInfo {     // 12 bytes
    pub ty: Ty, pub origin: Origin, pub _pad: u16,
    pub producer: u32,     // OpId or BlockId
    pub index: u32,
}
```

Ops of a unit in one vector, block by block; blocks as ranges; positions in a side vector
indexed by op; one Rust `enum` of opcodes per dialect, decoded with `match`.

Types: `any`, `nil`, `bool`, `int`, `float`, `str`, `tuple`, `fn`, `error`, `cell`.

## 4. `fir.core` *(draft)*

Control flow, shared by every dialect:

| Op | Meaning |
| --- | --- |
| `br ^b(args)` | jump, passing block arguments |
| `cond_br %c, ^t(args), ^f(args)` | branch on a `bool` (never on `any`) |
| `ret %v…` | return; in a loop unit, leave and write back the live-outs |
| `try %v, ^ok(%x), ^err(%e)` | `expr?`, with the semantics of `Interpreter::propagate` (§8.3) |

`fir.core` ops:

| Op | Interpreter equivalent |
| --- | --- |
| `const.int` `const.float` `const.bool` `const.nil` `const.str` | literals |
| `add sub mul div rem pow`, `eq ne lt le gt ge`, `band bor bxor shl shr`, `neg`, `not` | `eval_binary` / unary operators on any values |
| `truthy` | `Value::is_truthy` (every condition) |
| `global.get @name` / `global.set @name` | a module-level binding |
| `cell.new` / `cell.get` / `cell.set` | a captured local that is assigned (§8.4) |
| `closure @unit [captures]` | `Expr::Fn`, a nested `FnDecl` |
| `call %f(args)` / `call.native @name(args)` | a call through a value / to a native global not shadowed |
| `tuple.make` | `return a, b` |
| `unpack %v, n` → n results | `const a, b = v` (`destructure`) |
| `error.trace %e` | the `file:line` added to an error that `?` propagates |
| `defer.push %f(args)` | `defer f(x)`: callee and arguments evaluated now (§8.5) |

## 5. `fir.num` *(draft)*

| Op | Meaning |
| --- | --- |
| `i.const` `f.const` `b.const` | typed literals |
| `i.add.ovf` `i.sub.ovf` `i.mul.ovf` | checked: fail with `integer overflow` |
| `i.div` `i.rem` `i.pow` | the errors of `ops.rs` (`division by zero`, `integer overflow`) |
| `f.add` … `f.pow` | float arithmetic |
| `i.cmp.*` `f.cmp.*` | comparisons → `bool` |
| `i.to_f` | an int operand of a mixed operation, as `eval_binary` promotes it |
| `b.not` | boolean not |
| `call.self(args)`, `call.direct @unit(args)`, `call.native @print(args)` | calls |
| step 1 only: `i.add` (unchecked, proven in range), `guard.type`, `deopt` | the JIT's range facts and speculation |

Conversion `fir.core` → `fir.num`: forward type inference from the facts' parameter types;
each op takes its typed form when its operand types are known; an op left with unknown
operand types, or without a typed form, gives `Unsupported` with its name and position. No
`fir.core` op survives.

## 6. SSA and control flow *(draft)*

- Each value has exactly one definition; every use is dominated by it.
- A value used in another block must dominate that block; a value that flows around a loop
  or into a merge goes through a block argument.
- Loops: a header block whose arguments are the variables the loop carries; `break` and
  `continue` jump to the exit and the header with the current values.
- `&&` and `||` are control flow with a merge argument.
- Every block is reachable; every block ends with exactly one terminator.
- Units: a **function** unit (parameters, then captures; results: its return values) or a
  **loop** unit (parameters: the live-in variables; results: the live-out variables written
  back) — the JIT's slot array made explicit.

## 7. Effect system *(draft)*

Effects: `Read`, `Write`, `Alloc`, `MayFail`, `Sync`, `Io`, each on a resource: a value (a
cell, a container), a global, the console, the scheduler, or `Unknown`.

| Op | Effects |
| --- | --- |
| constants, typed arithmetic that cannot fail, comparisons, `truthy` | pure |
| `tuple.make`, `closure`, `unpack`, `error.trace` | `Alloc` (cannot fail) |
| `add` … on `any` | `MayFail`, `Alloc` (string `+`) |
| `i.add.ovf` … `i.pow` | `MayFail` |
| `global.get` / `global.set` | `Read` / `Write` of that global |
| `cell.get` / `cell.set` | `Read` / `Write` of that cell |
| `call`, `call.direct`, `call.self` | `Read(Unknown)`, `Write(Unknown)`, `Io(Unknown)`, `MayFail` (no summaries in the prototype) |
| `call.native @print` | `Io(Console)`, `MayFail` |
| `defer.push` | none: registration is a construct (fir.md §5) |

Conflicts: a `Write` with a `Read` or `Write` of a resource that may be the same (equal, or
either `Unknown`); two `Io` on the same or an unknown resource; two `Sync`; `MayFail` with
every non-pure effect.

## 8. Lowering *(draft)*

One walk per unit, building SSA directly (variables tracked per block; a variable read in a
block with several predecessors becomes a block argument). Every op takes the position of the
AST node it comes from.

| AST | `fir.core` |
| --- | --- |
| `Let`, `const`, `Assign` to a local | a new SSA value; no op |
| `If` | `truthy` + `cond_br`, a merge block with arguments |
| `While` | header with arguments, `truthy` + `cond_br` |
| `For` over `a..b` | bounds evaluated once, a header with the counter and carried variables; exact rules as `exec_for`, checked by the evaluator |
| `Break` / `Continue` | `br` to exit / header |
| `&&` / `\|\|` | short-circuit blocks, merge argument |
| `Return(e)`; `return a, b` | `ret`; `tuple.make` + `ret` |
| module binding | `global.get` |
| `Call` | `call` or `call.native` |
| `LetList` | `unpack` |
| `Try` | `try` (§8.3) |
| `Expr::Fn`, nested `FnDecl` | a new unit + `closure` (§8.4) |
| `Defer` | `defer.push` (§8.5) |

**8.2 Calls through globals.** `fib` calls itself through the global `fib`: `global.get` +
`call` in `fir.core`; `call.self` in `fir.num` only when the facts say the global is stable
and holds this function.

**8.3 `?`.** `try` sends an `error`, or a tuple ending in an `error`, to `^err` with that
error; a 2-tuple ending in `nil` to `^ok` with its first value; a longer tuple ending in `nil`
to `^ok` with a tuple of the others; anything else to `^ok` as it is. `^err` does
`error.trace` and returns what `propagated_return` builds.

**8.4 Closures.** A captured local only read after capture is passed by value; one assigned
after capture lives in a cell (`cell.new` / `cell.get` / `cell.set`, in both units). The inner
unit receives its captures after its parameters; `closure @inner [%c…]` lists them in order —
the VM's upvalue model, as FIR.

**8.5 `defer`.** `defer.push` records what runs (callee and arguments evaluated now). A unit
with deferred actions runs them at every exit — each `ret`, the `^err` path of a `try`, and a
run-time error — last first; the first error wins. `fir.num` rejects such a unit, as the JIT
and the VM leave `defer` to the tree-walker today.

## 9. Verifier *(draft)*

**9.1 Invariants** (fir.md §6): single definition; dominance; uses across blocks through
dominance or block arguments; existing values; reachable blocks (detected and rejected,
never repaired); one terminator per block, at its end; existing branch targets; block
arguments matching in number and type; result counts and types per op kind; returns matching
the signature; declared effects matching the op kind; a position on every op.

**9.2 Pass check** (debug builds and tests), with each op linked to the op it came from:
conflicting effects keep their order; data dependences are kept (a use refers to the value
the same producer now defines, or an equal constant); every surviving op stays in the block
corresponding to its original one; every removed op is one the pass may remove.

**9.3 Passes of the prototype and their contracts.** None moves an op between blocks.

| Pass | May | Must not |
| --- | --- | --- |
| cleanup | remove unreachable blocks; merge a block into its single predecessor with a single successor | change any op |
| dce | remove an op whose effects are pure or `Alloc` and whose results are unused | remove `MayFail`, `Write`, `Io`, `Sync` |
| fold | replace a pure op on constants by a constant at its position; a `MayFail` op only if it does not fail | fold away an operation that would fail |
| to-num | the conversion of §5 | keep a `fir.core` op |

## 10. Text form *(draft)*

The format `fogu check --ir` will print; in the prototype, `fir-proto print`. Printing only;
tests build units through the API.

```ebnf
unit      = ("func" | "loop") "@" name "(" [ param { "," param } ] ")" "->" types
            [ "//" dialect ] NL { block } ;
param     = [ "capture" ] value ":" type ;
block     = "^b" INT [ "(" value ":" type { "," value ":" type } ")" ] ":" NL { op NL } ;
op        = [ value { "," value } "=" ] opname [ operands ] [ succs ] [ "@" INT ":" INT ] ;
operand   = value | "@" name | literal | "[" [ value { "," value } ] "]" ;
succ      = "^b" INT [ "(" [ value { "," value } ] ")" ] ;
value     = "%" INT ;
```

```text
func @fib(%0: int) -> int                       // fir.num
^b0:
  %1 = i.const 2                  @3:12
  %2 = i.cmp.lt %0, %1            @3:8
  cond_br %2, ^b1, ^b2            @3:5
^b1:
  ret %0                          @3:19
^b2:
  %3 = i.const 1                  @4:18
  %4 = i.sub.ovf %0, %3           @4:16
  %5 = call.self(%4)              @4:12
  %6 = i.const 2                  @4:29
  %7 = i.sub.ovf %0, %6           @4:27
  %8 = call.self(%7)              @4:23
  %9 = i.add.ovf %5, %8           @4:21
  ret %9                          @4:5
```

## 11. Experimental integration *(draft)*

- **On-demand construction:** the harness requests units with the JIT's own choices (§2.8);
  no other component of Fogu requests FIR in the prototype.
- **Initial link to the JIT:** none in step 0 — the JIT keeps compiling from the AST. The
  interface it will call in step 1 is `lower` + `run` + `convert_num` (§2.5); the prototype
  exercises exactly that path, so step 1 starts from a tested entry point.

## 12. Tests and benchmarks *(draft)*

| Test | What it proves |
| --- | --- |
| golden FIR for each input of §1 | the lowering and passes are stable |
| reference evaluator vs `fogu --no-jit` on each input (output, error message and line, written-back values) | the unit carries the program's meaning; an opaque op wrapping an AST fragment would have nothing to evaluate |
| one negative test per verifier rule | each rule is checked |
| a deliberately wrong pass per pass check | the checks catch it |
| `fold` on an overflowing constant operation, a division by a constant zero, an error inside a deferred action | errors are not folded away; messages and lines stay the interpreter's |
| units with a struct, a `match`, an `fg` | `Unsupported` with the construct and line, no panic |

**Measurements** (release build, verifier off), per unit: bytes per op (average and
distribution), bytes per value, bytes per unit, time AST → `fir.core`, time of each pass,
time `fir.core` → `fir.num`, and the JIT's compile time today for the same function or loop
(`fogu --jit-debug`). Each unit built 200 times after 20 warm-ups; minimum and median; machine
load recorded.

## 13. Acceptance criteria *(draft)*

The prototype is **accepted** (step 1 may start) when all hold:

1. building + passes + conversion ≤ 20% of the JIT's compile time today, for `fib`, the
   `loop.fg` loop and the `mandel.fg` loop;
2. the size hypothesis for `fir.num` confirmed, or a measured layout written down instead;
3. the evaluator agrees with the interpreter on every input of §1;
4. the verifier passes at every boundary, and every negative test fails as expected;
5. no AST node or pointer inside any unit; no consumer reads the AST (§2.2);
6. no new dependency; the `fogu` binary unchanged.

It is **reworked** when the representation holds but the budget does not (the report says
which part costs too much), and **rejected** when closures, tuples, `?` or `defer` cannot be
represented without opaque ops. Either way the result goes into `docs/analysis.md`.
