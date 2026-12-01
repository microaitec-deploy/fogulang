# FIR prototype: technical specification

| | |
| --- | --- |
| **Implements** | step 0 of [fir.md](fir.md) (§11) |
| **Status** | Specification. No code until the stabilization phase ends |
| **Written** | 2026-12-01 |

The prototype answers one question: **can FIR represent the parts of Fogu the JIT needs —
and closures, tuples, `?` and `defer` — as a real intermediate representation, cheaply
enough?** It does not compile anything to machine code. Code generation from FIR is step 1.

## 1. Scope

**In:**

| Input | Why |
| --- | --- |
| `bench/fib.fg` — the function `fib` | direct recursion, calls through a global, checked arithmetic |
| `bench/loop.fg` — the top-level `for` loop | a loop compiled by on-stack replacement (OSR), a carried variable |
| `bench/mandel.fg` — the two nested `for` loops and the inner `while` | floats, mixed int/float arithmetic, `&&` as control flow, nested loops |
| `tests/fir/closure.fg` (new) | a captured variable that the closure changes |
| `tests/fir/tuple_try.fg` (new) | `return a, b`, `const v, err = f()`, `f()?` |
| `tests/fir/defer.fg` (new) | `defer f(x)`, several defers, a `return` and an error |

**Out:** structs, `match`, strings beyond literals passed to `print`, lists and maps (the
JIT's speculation ops are specified in §5.3 but built in step 1), `fg` tasks, channels,
`select`, imports, default parameters that are used, variadic parameters. A function using
any of them is **rejected** by the lowering with the construct's name and line — the same
outcome an engine gives for an op it does not support.

**Deliverables:** the crate of §2, the lowering, the verifier, the passes, the printer, the
reference evaluator (§9), the tests (§11) and the measurement report (§10).

## 2. Where the code lives

- A workspace crate **`crates/fogu-fir`**, depending only on `fogu-core` and `std`. It is
  **not a dependency of the `fogu` binary**: the release executable is byte-for-byte
  unaffected by the prototype.
- A harness binary `fir-proto` in that crate:

  ```text
  fir-proto print   <file.fg> [--fn name] [--dialect core|num] [--types int,float]
  fir-proto verify  <file.fg>                  # every unit, every pass boundary
  fir-proto eval    <file.fg>                  # the reference evaluator of §9
  fir-proto measure <file.fg> [--runs 200]     # §10
  ```

- The only change to `fogu-core`: `#[doc(hidden)] pub` on the functions the evaluator
  reuses so that it gives the interpreter's results and messages — `interpreter::eval_binary`
  and `interpreter::destructure` (`Value::is_truthy` and `ops.rs` are already public).
  Nothing else in `fogu-core` changes.

## 3. Compilation units

A **unit** is what an engine asks for. Two kinds, matching what the JIT compiles today:

| Unit | Built from | Parameters | Results |
| --- | --- | --- | --- |
| **function** | a `fn` body (`FnDecl` or `Expr::Fn`) | its parameters, then its captures (§6.4) | its return values |
| **loop** | one `while` or `for` statement (OSR) | the variables the loop reads that are defined outside it (*live-in*) | the outer variables it assigns (*live-out*), written back when it ends |

A loop unit is exactly the JIT's slot array made explicit: live-ins are parameters, live-outs
are the results of its exit. Nested loops inside a unit are ordinary blocks of that unit.

`fir.core` is built **once per unit**, untyped (values are `any` unless a literal says
otherwise). `fir.num` is a **specialization** of it for given parameter types
(`int`, `float`, `bool`), as the JIT specializes per argument types today: the same
`fir.core` unit can give several `fir.num` units.

## 4. Data structures

```rust
pub type ValueId = u32;   // %n
pub type BlockId = u32;   // ^bn
pub type OpId    = u32;

pub struct Func {
    pub name: Sym,
    pub kind: UnitKind,                 // Function | Loop
    pub dialect: Dialect,               // Core | Num
    pub file: FileId,
    pub sig: Sig,                       // parameter and result types
    pub params: Vec<ValueId>,           // parameters, then captures
    pub blocks: Vec<Block>,             // blocks[0] is the entry
    pub ops: Vec<Op>,                   // all ops, block by block, in order
    pub values: Vec<ValueInfo>,         // indexed by ValueId
    pub operands: Vec<ValueId>,         // operands beyond two, successor arguments
    pub succs: Vec<Succ>,               // successors of terminators
    pub consts: Vec<Const>,             // literals too wide for an op
    pub pos: Vec<Pos>,                  // indexed by OpId: source position
    pub origin: Vec<OpId>,              // debug/tests only: the op each op came from (§8)
    pub defers: bool,                   // the unit registers deferred actions (§6.5)
}

#[repr(C)]
pub struct Op {            // 16 bytes
    pub kind: u16,         // dialect (4 bits) | opcode (12 bits)
    pub ty: Ty,            // u8: type of the first result
    pub nres: u8,          // number of results
    pub a: u32,            // operand 0 — or start in `operands` for wide ops
    pub b: u32,            // operand 1 — or count for wide ops, or an immediate
    pub res: u32,          // ValueId of the first result (layout choice, fir.md §5)
}

#[repr(C)]
pub struct ValueInfo {     // 12 bytes
    pub ty: Ty,
    pub origin: Origin,    // u8: Result | BlockArg | Param | Capture
    pub _pad: u16,
    pub producer: u32,     // OpId (Result), BlockId (BlockArg), unused otherwise
    pub index: u32,        // result / argument / parameter / capture number
}

pub struct Block { pub first: OpId, pub end: OpId, pub args: u32, pub nargs: u16 }
pub struct Succ  { pub block: BlockId, pub args: u32, pub nargs: u16 }
pub struct Pos   { pub line: u32, pub col: u32 }

#[repr(u8)]
pub enum Ty { Any, Nil, Bool, Int, Float, Str, Tuple, Fn, Error, Cell /* sized: §5.2 */ }
```

- Opcodes are one Rust `enum` per dialect (`CoreOp`, `NumOp`), `#[repr(u16)]`, decoded from
  `Op::kind` with a `match`; the dialect bits say which enum. No trait objects, no registry.
- A block's ops are `ops[first..end]`; its last op is its terminator.
- Uses are not stored. A pass that needs them computes a use table (`Vec<u32>` counts and a
  flat list) and drops it.
- `Func` owns everything; it is dropped in one go after the engine has used it.
- `origin` and the debug checks exist only with `cfg(debug_assertions)` or the `verify`
  feature; release-mode measurements (§10) exclude them.

## 5. Op sets

Every op has: a fixed number of operands (or "wide"), a number of results, result types (or a
rule), effects (§7) and a position. The tables below are the prototype's complete op set.

### 5.1 Control flow (shared by every dialect)

| Op | Operands → results | Meaning |
| --- | --- | --- |
| `br ^b(args)` | — | jump, passing block arguments |
| `cond_br %c, ^t(args), ^f(args)` | `bool` | branch on a `bool` (never on `any`) |
| `ret %v…` | the unit's results | return; in a loop unit, leave and write back the live-outs |
| `try %v, ^ok(%x), ^err(%e)` | `any` | `expr?` (§6.3): `^ok` receives the value, `^err` the error |

### 5.2 `fir.core`

| Op | Operands → results | Interpreter equivalent |
| --- | --- | --- |
| `const.int` `const.float` `const.bool` `const.nil` `const.str` | — → 1 | literals (`const.str` refers to `consts`) |
| `add sub mul div rem pow` | 2 `any` → 1 `any` | `eval_binary` with that operator |
| `eq ne lt le gt ge` | 2 → 1 `bool` | `eval_binary` |
| `band bor bxor shl shr` | 2 → 1 | `eval_binary` |
| `neg` `not` | 1 → 1 | unary operators |
| `truthy` | 1 `any` → 1 `bool` | `Value::is_truthy` (every `if` / `while` / `&&` / `\|\|` condition) |
| `global.get @name` `global.set @name` | 0 / 1 | a module-level binding |
| `cell.new` `cell.get` `cell.set` | 1 / 1 / 2 | a captured local (§6.4) |
| `closure @unit [captures]` | wide → 1 `fn` | `Expr::Fn` / a nested `FnDecl` |
| `call %f(args)` | wide → 1 `any` | a call through a value |
| `call.native @name(args)` | wide → 1 | a native global (`print`, `len`, `error`, `int`, `float`) |
| `tuple.make` | wide → 1 `tuple` | `return a, b` |
| `unpack %v, n` | 1 → n | `const a, b = v` (`destructure`, with its literal flag in `b`) |
| `error.trace %e` | 1 `error` → 1 `error` | adds `file:line` to the error's trace when `?` propagates it |
| `defer.push %f(args)` | wide → 0 | `defer f(x)`: the callee and arguments evaluated now (§6.5) |

Sized numbers (`int8` … `float32`) and type annotations (`Stmt::CheckType`,
`Stmt::ReturnType`) are out of the prototype; a unit that uses them is rejected (§1).

### 5.3 `fir.num`

| Op | Meaning |
| --- | --- |
| `i.const` `f.const` `b.const` | typed literals |
| `i.add.ovf` `i.sub.ovf` `i.mul.ovf` | checked: fail with `integer overflow` (`ops::ERR_OVERFLOW`) |
| `i.div` `i.rem` | fail with `division by zero` or `integer overflow`, as `ops.rs` |
| `i.pow` | `ops::int_pow` and its errors |
| `f.add` `f.sub` `f.mul` `f.div` `f.rem` `f.pow` | float arithmetic, Fogu's rules |
| `i.cmp.{eq,ne,lt,le,gt,ge}` `f.cmp.…` | comparisons → `bool` |
| `i.to_f` | an int operand of a mixed int/float operation, as `eval_binary` promotes it |
| `b.not` | boolean not |
| `call.self(args)` | direct recursion (`fib`), §6.2 |
| `call.direct @unit(args)` | a call to another specialized unit |
| `call.native @print(args)` | `print` of scalars |
| step 1 only: `i.add` (unchecked, proven in range), `guard.type`, `deopt` | the JIT's range facts and list/map speculation |

### 5.4 Conversion `fir.core` → `fir.num`

Given parameter types, a forward type inference over the unit's SSA (one pass in reverse
post-order, block arguments joined; loops iterate until no type changes) assigns each value
`int`, `float`, `bool` or `unknown`. Each `fir.core` op becomes its `fir.num` form when its
operand types are known and the form exists (`add int int` → `i.add.ovf`; `mul int float` →
`i.to_f` + `f.mul`; `truthy bool` → nothing). **Any op left with `unknown` operands, or one
with no `fir.num` form, rejects the specialization** with the op's name and position — the
JIT's bail, made explicit. No `fir.core` op survives in a `fir.num` unit.

## 6. Lowering AST → `fir.core`

One walk per unit over the AST, building blocks directly in SSA form (variables tracked per
block with the standard "sealed blocks" construction: a variable read in a block with several
predecessors becomes a block argument). Every op records the position of the AST node it
comes from (`Stmt::Line` gives the line; the column is the node's).

### 6.1 Statements and expressions

| AST | `fir.core` |
| --- | --- |
| `Let` / `const` / `Assign` to a local | a new SSA value for the variable; no op |
| `If` | `truthy` + `cond_br` to then/else blocks, a merge block with arguments for the variables assigned in either branch |
| `While` | header block (arguments: the variables the loop assigns), `truthy` + `cond_br` to body / exit |
| `For` over `a..b` | evaluate `a` and `b` once, then a header with the counter and the assigned variables as arguments; the exact rules (exclusive end, a fresh binding per iteration) follow `exec_for`, checked by the evaluator (§9) |
| `Break` / `Continue` | `br` to the exit / the header with the current variables |
| `Logical` `&&` `\|\|` | control flow: short-circuit blocks and a merge argument with the value |
| `Return(e)` | `ret`; `return a, b` → `tuple.make` + `ret` |
| `Expr::Ident` of a module binding | `global.get` |
| `Call` | `call` (through the callee's value) or `call.native` for a native global not shadowed |
| `LetList` (`const v, err = f()`) | `unpack %t, 2` → two results |
| `Expr::Try` | `try` (§6.3) |
| `Expr::Fn`, nested `FnDecl` | a new function unit + `closure` (§6.4) |
| `Defer` | `defer.push` (§6.5) |

### 6.2 Calls through globals

`fib` calls itself through the global `fib`. In `fir.core` that is `global.get @fib` +
`call`. The `fir.num` conversion turns it into `call.self` only when the global is a
*stable* binding that holds this very function — the JIT's rule today, guarded by the
redefinition epoch (`REDEFINE_EPOCH`): a unit built under one epoch is not used under
another.

### 6.3 `?`

`try %v, ^ok(%x), ^err(%e)` has the semantics of `Interpreter::propagate`:

| `%v` is | goes to | with |
| --- | --- | --- |
| an `error` | `^err` | the error |
| a tuple whose last value is an `error` | `^err` | that error |
| a tuple of 2 ending in `nil` | `^ok` | its first value |
| a tuple of more ending in `nil` | `^ok` | a tuple of the others |
| anything else | `^ok` | `%v` itself |

The `^err` block does `error.trace %e` (the propagation's `file:line`) and returns what
`propagated_return` builds for the function. Both paths are ordinary blocks: the verifier,
the passes and the evaluator see the control flow.

### 6.4 Closures and captures

A local that a nested function reads or assigns is **captured**. A captured local that is
only read after the closure is made is passed by value; one that is assigned anywhere after
capture lives in a **cell**: `cell.new` where it is declared, `cell.get` / `cell.set` at
each use, in the outer and the inner unit alike. The inner unit receives its captures as
parameters after its own (`Origin::Capture`); `closure @inner [%c…]` lists them in order.
This is the VM's upvalue model (`docs/bytecode.md`), written as FIR.

```text
// tests/fir/closure.fg
fn counter() {
    let n = 0
    return fn() { n = n + 1; return n }
}
```

```text
func @counter() -> any                          // fir.core
^b0:
  %0 = const.int 0                @2:13
  %1 = cell.new %0                @2:5
  %2 = closure @counter.0 [%1]    @3:12
  ret %2                          @3:5

func @counter.0(capture %0: cell) -> any        // fir.core
^b0:
  %1 = cell.get %0                @3:23
  %2 = const.int 1                @3:27
  %3 = add %1, %2                 @3:25
  cell.set %0, %3                 @3:19
  %4 = cell.get %0                @3:37
  ret %4                          @3:30
```

### 6.5 `defer`

`defer.push %f(args)` records *what* runs: the callee and arguments are evaluated at the
`defer` (Go's rule, as the interpreter does). *When* is a property of the unit: in a unit
with `defers = true`, every exit — each `ret`, the `^err` path of a `try`, and a runtime
error raised by any op — runs the registered actions, last first, and the first error wins.
The prototype represents and verifies this; it does not lower it further. `fir.num` rejects
a unit with `defers = true`, as the JIT and the VM leave such functions to the tree-walker
today.

## 7. Effects

```rust
pub enum EffectKind { Read, Write, Alloc, MayFail, Sync, Io }
pub enum Resource {
    None,
    Value(ValueId),   // a cell or a container
    Global(Sym),      // a module binding
    Console,          // print
    Scheduler,        // tasks; reserved
    Unknown,          // may alias anything
}
pub struct Effect { pub kind: EffectKind, pub res: Resource }
```

`effects(func, op) -> SmallVec<[Effect; 2]>` is a function of the op's kind and operands:

| Op | Effects |
| --- | --- |
| `const.*`, `i.*` / `f.*` without failure, `cmp`, `truthy`, `tuple.make`, `closure` | pure (allocation of a tuple or closure: `Alloc`, cannot fail) |
| `add` … `pow`, `neg`, `band` … on `any` (core) | `MayFail` (incompatible types), `Alloc` (string `+`) |
| `i.add.ovf` `i.sub.ovf` `i.mul.ovf` `i.div` `i.rem` `i.pow` | `MayFail` |
| `global.get @g` / `global.set @g` | `Read(Global g)` / `Write(Global g)` |
| `cell.get %c` / `cell.set %c` | `Read(Value c)` / `Write(Value c)` |
| `call`, `call.direct` (no summary in the prototype) | `Read(Unknown)`, `Write(Unknown)`, `Io(Unknown)`, `MayFail` |
| `call.self` | the same as `call` — the prototype computes no summaries |
| `call.native @print` | `Io(Console)` (and `MayFail` for a value it cannot print) |
| `unpack`, `error.trace` | `Alloc` |
| `defer.push` | none: registration is a construct (fir.md §5); its arguments' effects are on their own ops |

**Conflict:** two effects conflict when one is a `Write` and the other a `Read` or `Write`
of resources that may be the same (equal, or either `Unknown`); or both are `Io` on the same
or an unknown resource; or both are `Sync`. `MayFail` conflicts with every effect that is
not pure (an error must happen after the effects before it and before the ones after it).

## 8. Passes and their contracts

The prototype has five passes. **None moves an op from one block to another**, so the
conditions under which an op runs and how many times it runs are preserved by construction;
the contracts below say what else each one may do.

| Pass | May | Must not |
| --- | --- | --- |
| **cleanup** | remove unreachable blocks; merge a block into its single predecessor when that one has a single successor | change any op |
| **dce** | remove an op whose effects are all pure or `Alloc` and whose results have no use | remove an op with `MayFail`, `Write`, `Io`, `Sync` |
| **fold** | replace a pure op with constant operands by a constant at the same position; replace a `MayFail` op by a constant **only if it does not fail** for those operands | fold an operation that would fail (it stays, and fails at run time with the interpreter's message and line) |
| **to-num** | the conversion of §5.4 | keep any `fir.core` op |
| **print** | — | — |

**Checking a pass** (debug builds and tests): the verifier runs before and after it, and
`origin` pairs each surviving op with the op it came from. It then checks:

1. **conflicting effects** keep their relative order (fir.md §5);
2. **data dependences**: if a surviving op used a value defined by a surviving op before the
   pass, it uses the value that op now defines (or a constant equal to it, after `fold`);
3. **placement**: every surviving op is in the block that corresponds to its original block
   (cleanup's merges are recorded as a block mapping);
4. **removals**: every removed op is one the pass's contract allows it to remove.

## 9. The reference evaluator

`fir-proto eval` runs `fir.core` and `fir.num` units on Fogu `Value`s, one op at a time,
reusing the interpreter's own functions (`eval_binary`, `destructure`, `is_truthy`,
`ops.rs`). For every input program it compares, against `fogu --no-jit`:

- the printed output;
- the error message and its `file:line` when the program fails;
- the values written back by a loop unit.

It is **slow on purpose** and never shipped: its role is to prove that the FIR of a unit
carries the program's meaning. An opaque op that wrapped an AST fragment would have nothing
for the evaluator to run, so this is the test that the prototype is a real representation
(fir.md §11, step 0). Calls from an evaluated unit to a function that has no unit run on the
interpreter.

## 10. Measurement

**What** (fir.md §4), per unit, release build of `fir-proto` without the debug checks:

| Metric | How |
| --- | --- |
| bytes per op — average, and distribution (per opcode) | `size_of::<Op>()` × ops, plus the side vectors attributed to the ops that use them |
| bytes per value | `size_of::<ValueInfo>()` × values |
| bytes per unit | every vector's `capacity × element size` |
| time AST → `fir.core` | wall time of the lowering |
| time of each pass, and of the verifier (reported apart) | wall time |
| time `fir.core` → `fir.num` | wall time of `to-num` |
| JIT compile time today, for the same function or loop | `fogu --jit-debug` (its compile times), same machine |

**How:** each unit built and dropped 200 times in a loop, after 20 warm-up runs; minimum
and median reported; machine load recorded (as `bench/run.fg` does); `time.monotonic`-class
clocks (`std::time::Instant`). The JIT figure is the minimum of 20 runs of the program.

**Report:** `docs/analysis.md` gets a section with the table below, filled in, and the
decision.

| Unit | ops | values | bytes/op | bytes/unit | AST→core | passes | core→num | JIT today | ratio |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `fib` | | | | | | | | | |
| `loop.fg` loop | | | | | | | | | |
| `mandel.fg` outer loop | | | | | | | | | |

**Exit conditions** (from fir.md §11): (AST→core + passes + core→num) ≤ 20% of the JIT's
compile time for each of the three; the 16-byte hypothesis for `fir.num` confirmed, or the
measured layout written down instead; the evaluator agrees with the interpreter on every
input of §1; the verifier passes at every pass boundary; no new dependency.

## 11. Tests

| Test | What it proves |
| --- | --- |
| **Golden FIR** — `tests/fir/*.core.txt`, `*.num.txt` printed for each input of §1 | the lowering and the passes are stable; a change shows as a diff |
| **Evaluator vs interpreter** — every input of §1 | the representation carries the meaning (§9) |
| **Verifier, one negative test per rule** — a unit built with the builder API that breaks exactly one rule of fir.md §6 (two definitions, a use not dominated, a loop value used without a block argument, an unreachable block, a missing terminator, a branch to a missing block, wrong block-argument count or type, wrong result count, a return that does not match the signature, an op without a position) | each rule is checked and reports itself |
| **Pass contracts** — a deliberately wrong pass for each check of §8 (reorders two writes of one cell; rewires a use; moves an op to another block; removes a `MayFail` op) | the pass checks catch it |
| **Diagnostics after a transformation** — `fold` on `9223372036854775807 + 1` with constant operands; a division by a constant zero; an error in a deferred action | the error is not folded away, and the evaluator gives the interpreter's message and line (fir.md, "left to the specification") |
| **Rejections** — a function with a struct, a `match`, an `fg` | rejected with the construct's name and line, no panic |

## 12. Text form

Printing is required; parsing is not part of the prototype (tests build units with the
builder API).

```ebnf
unit      = ("func" | "loop") "@" name "(" [ param { "," param } ] ")" "->" types
            [ "//" dialect ] NL { block } ;
param     = [ "capture" ] value ":" type ;
block     = "^b" INT [ "(" value ":" type { "," value ":" type } ")" ] ":" NL { op NL } ;
op        = [ value { "," value } "=" ] opname [ operands ] [ succs ] [ "@" INT ":" INT ] ;
operands  = operand { "," operand } ;
operand   = value | "@" name | literal | "[" [ value { "," value } ] "]" ;
succs     = succ { "," succ } ;
succ      = "^b" INT [ "(" [ value { "," value } ] ")" ] ;
value     = "%" INT ;
```

Example — `fib` in `fir.core`, then specialized for `n: int`:

```text
func @fib(%0: any) -> any                       // fir.core
^b0:
  %1 = const.int 2                @3:12
  %2 = lt %0, %1                  @3:8
  %3 = truthy %2                  @3:8
  cond_br %3, ^b1, ^b2            @3:5
^b1:
  ret %0                          @3:19
^b2:
  %4 = const.int 1                @4:18
  %5 = sub %0, %4                 @4:16
  %6 = global.get @fib            @4:12
  %7 = call %6(%5)                @4:12
  %8 = const.int 2                @4:29
  %9 = sub %0, %8                 @4:27
  %10 = global.get @fib           @4:23
  %11 = call %10(%9)              @4:23
  %12 = add %7, %11               @4:21
  ret %12                         @4:5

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

The loop of `bench/loop.fg` as a loop unit (live-in and live-out: `sum`):

```text
loop @loop.fg:3(%0: any) -> any                 // fir.core
^b0:
  %1 = const.int 0                @3:15
  %2 = const.int 20000000         @3:18
  br ^b1(%1, %0)                  @3:1
^b1(%3: any, %4: any):                          // i, sum
  %5 = lt %3, %2                  @3:1
  %6 = truthy %5                  @3:1
  cond_br %6, ^b2, ^b3            @3:1
^b2:
  %7 = const.int 7                @4:20
  %8 = rem %3, %7                 @4:18
  %9 = const.int 3                @4:26
  %10 = mul %8, %9                @4:24
  %11 = add %4, %10               @4:15
  %12 = const.int 1               @3:1
  %13 = add %3, %12               @3:1
  br ^b1(%13, %11)                @3:1
^b3:
  ret %4                          @3:1
```

(Columns above are illustrative; the printer writes the parser's.)

## 13. What is decided after the prototype

The report in `docs/analysis.md` ends with one of:

- **Go on to step 1** (JIT from `fir.num`): every exit condition of §10 met.
- **Change the layout and measure again**: the representation works but the budget is not
  met; the report says which part (ops, values, side tables) costs too much.
- **Stop**: the representation cannot carry closures, tuples, `?` or `defer` without opaque
  ops, or the cost cannot be brought within budget. FIR is then dropped and the reasons are
  kept, as the engineering principles ask.
