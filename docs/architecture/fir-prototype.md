# FIR prototype: technical specification

| | |
| --- | --- |
| **Implements** | step 0 of [fir.md](fir.md) (§11) |
| **Status** | Implemented on the branch `fir-prototype` (`crates/fogu-fir`), 2026-12-01; results in §14. Not part of the `fogu` executable |
| **Sections** | §1–§3, §5, §7, §9 and §10 written; §4, §6, §8, §11–§13 drafts; §14: what the implementation found and measured; §15: step 1 in the prototype (machine code from `fir.num`); §16: FIR inside `fogu`, as an opt-in |
| **Written** | 2026-12-01 |

## How to read this document

Three levels, kept apart:

| Level | Where | Changes when |
| --- | --- | --- |
| **Architecture** | [fir.md](fir.md): the problem, the principles, the scope, the success criteria | only through a new review of the proposal |
| **Specification** | this document: the contracts the prototype must respect — components and their boundaries, identities and relations, op semantics, invariants, acceptance criteria | when a contract is found wrong, with the reason written here |
| **Implementation** | the code, and the notes marked *Implementation note* here: Rust types, table layouts, algorithms, sizes | freely, as long as the contracts hold; sizes and speeds are **hypotheses to measure**, never requirements before measuring |

A statement in this document is a contract unless it is marked *Implementation note*.

## The principle the implementation follows

FIR removes redundancy; it is not one more layer ([fir.md](fir.md)). In the prototype that
means: the parser, the resolver, `eval_binary`, `destructure`, `ops.rs`, `Value::is_truthy`,
the native functions and the method dispatch of `fogu-core` are **used**, never rewritten;
the fold pass, its check and the evaluator share one module of semantics (`sem.rs`) that only
calls them. Every duplication that remains is listed in §14.4 with its reason.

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

### 2.5 Interfaces, and what a consumer may depend on

A unit is **self-sufficient with respect to the AST**, not with respect to the running program.
Two kinds of dependency are kept apart:

| | Structural (the unit itself) | Run-time context (given to a consumer that executes) |
| --- | --- | --- |
| What | every op, value, block, type, position; the names it refers to as text (§3.1); the units of its group | the module's environment (the current values of globals), the registry of native functions, the facts (§2.3), and — for the evaluator — the interpreter, to run functions that have no unit |
| Needed by | printing, verifying, passes, conversion | evaluating, compiling |
| Contains AST | **never** | **never**: the context holds run-time objects only |

So `global.get @g` names the global `g` as text inside the unit; *which value* it reads is a
question for the run-time context, at run time. `call.native @print` names the native; the
registry resolves it. `closure @counter.0` names a unit **of the same group** (§3.1), never
something outside it.

The contracts, independent of the exact Rust signatures:

```text
lower(unit: UnitRef, module: &ModuleContext)            -> Result<Group<Core>, Unsupported>
verify(group: &Group<D>)                                -> Result<(), VerifyError>
check_pass(before: &Group<D>, after: &Group<D>, maps)   -> Result<(), VerifyError>
run(group: Group<D>, pipeline: &[Step])                 -> (Group<D>, maps)
convert_num(group: &Group<Core>, facts: &Facts)         -> Result<Group<Num>, Unsupported>
print(group: &Group<D>)                                 -> String
evaluate(group: &Group<D>, ctx: &RuntimeContext, args)  -> Result<Outcome, RuntimeError>
compile(group: &Group<Num>, ctx: &RuntimeContext)       -> engine code          (step 1)
```

- `UnitRef` names a function body or a loop statement **inside an AST the caller keeps
  alive**; the group built from it holds no reference to it (§2.2).
- `print` and `verify` need nothing but the group. `evaluate` and `compile` need the group, the
  facts and a run-time context — and nothing else.
- Every interface is deterministic: the same inputs give the same group, op for op, value for
  value — so golden tests (§12) are stable.
- `maps` are the identity maps a pass produces (old op, block and value → new), used by the
  pass check (§9.2).

### 2.6 Lifetime, ownership and caching

- A unit is **owned by the requester** and lives for one request; it is dropped as a whole
  when the consumer is done.
- **Caching** is allowed and optional. A cache entry must not outlive the AST body it came
  from — the JIT's existing rule (a `Weak` to the body, so a new body at the same address
  never inherits an old entry). Whether caching pays is measured (§12), not assumed.
- **Cache keys.** The key holds everything the cached unit depends on:

  | Unit | Depends on | Key |
  | --- | --- | --- |
  | `fir.core` | the body, and the static module context (§2.3) | the body's identity — valid because the static module context is, by contract, a function of the module's own AST (its top-level declarations) and of the runtime's set of native globals, both fixed for the life of that AST |
  | target dialect | the `fir.core` unit and the facts | the body's identity + the facts, including the redefinition epoch |

  If the static module context ever comes to depend on anything else, that thing joins the
  key. The set of native globals is fixed for the life of the process: the `NativeContext`
  globals plus what the host installs at start-up, never changed afterwards.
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

## 3. Data model

This section fixes the identities and relations of a unit. How they are stored is an
implementation choice (§3.7), measured in §12.

### 3.1 A unit

A unit (§2) contains:

| Part | What it is |
| --- | --- |
| **kind** | `Function` or `Loop` (§2, §6) |
| **parameters** | values with origin `Param`, then values with origin `Capture`, in order |
| **signature** | the types of the parameters and captures, and of the results — by kind (§3.5): a `Function` has **exactly one** result (which may be a tuple); a `Loop` has **zero or more**, one per live-out variable |
| **blocks** | the first is the entry; the order of the others is the printing order and nothing more |
| **ops** | each in exactly one block |
| **values** | each defined exactly once (§3.3) |
| **positions** | the unit's file, **as text**, and a line and column per op |
| **names** | a table of the names the unit refers to (globals, natives, method names), as text, indexed by the unit |
| **flags** | `defers`: the unit registers deferred actions (§8.5) |

A **group** is the unit asked for plus the units of the functions nested in it (closures),
built together by one `lower`. Units of a group refer to each other by their index in the
group; a `closure` op can only name a unit of its own group. The group is what components
pass around (§2.5).

Identifiers — `ValueId` (`%n`), `BlockId` (`^bn`), `OpId` — are unique within their unit and
mean nothing outside it. They are dense (`0..n`), so a component can keep side tables
indexed by them. **A pass that rebuilds a unit renumbers them** (densely again) and returns the
maps from old to new ids (§9.2); no identifier is stable across a pass, and nothing outside the
pass check may keep one across a pass.

### 3.2 Blocks

A block has:

- its **arguments**: an ordered list of values, each with origin `BlockArg`, defined by the
  block itself (they are the φ of the block);
- its **ops**, in order; the last is its only terminator.

The **entry block has no arguments**: the unit's parameters and captures are not block
arguments; they are values of origin `Param` / `Capture`, available in every block they
dominate (all of them).

A **successor** is a pair: a target block and the ordered list of values passed to it. The
values passed by a branch are **uses**; the target's arguments are **definitions**. A branch
passes exactly as many values as the target has arguments, of matching types (§9).

| | Defined by | Stored as |
| --- | --- | --- |
| a block's arguments | the block | the block's argument list |
| the values a branch passes | (uses) | the successor's argument list |

### 3.3 Values

Every value has:

| Field | Meaning |
| --- | --- |
| id | its `ValueId` |
| type | its type (§3.6) |
| origin | `Result`, `BlockArg`, `Param` or `Capture` |
| producer | the op (for `Result`) or the block (for `BlockArg`); none for `Param` / `Capture` |
| index | which result of the op, which argument of the block, which parameter or capture |

The mapping is total and reversible: from a value, its producer and index; from an op or a
block, its values (§3.4). **Nothing else identifies a value** — not its position in a table,
not its neighbours. The value's own type is **the** type of that value: a copy kept anywhere
else (§3.7, `Op::ty`) is a cache that must equal it, and the verifier checks that it does.

### 3.4 Results of an op

An op has an ordered list of zero or more results. The contract is the accessor:

```text
results(op) -> ordered list of ValueId
```

Every component reads results through it. **No component computes a result's id by
arithmetic** (`first + i`), and none assumes that the results of one op have neighbouring ids.
§3.7 gives two layouts that satisfy this; the prototype builds both and measures them
(§3.8, decision 5).

Which ops have several results follows the interpreter's semantics, not the IR's convenience:

| Op | Results | Why |
| --- | --- | --- |
| `unpack %v, n` | `n` | `const a, b = v` binds several names from one value (`destructure`) |
| every other op of the prototype | 0 or 1 | a call returns one value; `return a, b` returns one tuple (§3.5) |

**Limit:** an op has at most **255** results in the prototype. `const a, b, … = v` with more
names gives `Unsupported` (§2.4). The limit is part of this specification, not of the layout:
a later version may raise it with a wider count.

### 3.5 What a unit returns

By kind:

| Kind | Results | `ret` |
| --- | --- | --- |
| `Function` | exactly one value, as the interpreter returns one `Value` | `ret %v` |
| `Loop` | zero or more: its live-out variables, in the order of its signature | `ret %a, %b, …` (or `ret` with none) |

For a `Function`:

- `return x` → `ret %x`;
- `return a, b` → `%t = tuple.make %a, %b` and `ret %t` — the interpreter builds a
  `Value::Tuple` (spec §8.4);
- `return` → `ret` of `nil`;
- a `ret` with several values appears only in a `Loop` unit.

So a call has one result, and `const v, err = f()` is `%t = call …` followed by
`%v, %err = unpack %t, 2` — `unpack` is a real operation with the semantics of
`destructure` (a tuple gives its items, an `error` gives `nil` and the error, a list only when
written as a literal in the declaration, anything else itself; missing values are `nil`; it
never fails). Returning several values directly between specialized units, without a tuple,
is a possible optimization of step 1, not part of this model.

**Parameters and captures.** A `Function` unit's parameters are its explicit parameters, in
order, then its captures, in the order its `closure` op lists them. A `call` passes only the
explicit parameters; the captures come from the function value, bound when `closure` made it.
The arity a call is checked against counts explicit parameters only. A `Loop` unit has no
captures: everything it reads from outside is a live-in parameter.

### 3.6 Types

The types of the prototype form a small finite set:

`any`, `nil`, `bool`, `int`, `float`, `str`, `tuple`, `fn`, `error`, `cell`.

In `fir.core` most values are `any`; literals and some ops give a precise type (`const.int`
→ `int`, `truthy` → `bool`, `cell.new` → `cell`, `closure` → `fn`). `fir.num` uses only
`int`, `float` and `bool` for values, plus `fn` for the callee of a call. The order of these
types and the inference over them are §5.

### 3.7 Storage

*Implementation note* — two layouts, both satisfying §3.2–§3.4:

| | Layout A — consecutive results | Layout B — results table |
| --- | --- | --- |
| an op's results | ids `res .. res + nres` in the value table | `results[res .. res + nres]`, any ids |
| cost | nothing extra | one `u32` per result |
| `results(op)` | a range of ids | a slice of a side vector |

Common to both:

```rust
pub struct Unit {
    pub params: Vec<ValueId>,          // Param values, then Capture values
    pub blocks: Vec<Block>,            // blocks[0] is the entry
    pub ops: Vec<Op>,                  // block by block, in order
    pub values: Vec<ValueInfo>,        // indexed by ValueId
    pub operands: Vec<ValueId>,        // operands beyond two ("wide" ops)
    pub block_args: Vec<ValueId>,      // the arguments of every block, block by block
    pub succs: Vec<Succ>,              // the successors of every terminator
    pub succ_args: Vec<ValueId>,       // the values every successor passes
    pub results: Vec<ValueId>,         // layout B only
    pub consts: Vec<Const>,            // literals too wide for an op
    pub pos: Vec<Pos>,                 // indexed by OpId
    pub names: Vec<Box<str>>,          // globals, natives, method names, as text (§3.1)
    pub file: Box<str>,                // the source file, as text
    // kind, signature, flags …
}

pub struct Block { pub first: OpId, pub end: OpId, pub args: u32, pub nargs: u32 } // args: start in block_args
pub struct Succ  { pub block: BlockId, pub args: u32, pub nargs: u32 }              // args: start in succ_args

#[repr(C)]
pub struct Op {            // 16 bytes
    pub kind: u16,         // dialect (4 bits) | opcode (12 bits)
    pub ty: Ty,            // u8: cache of the first result's type (ValueInfo.ty is the truth)
    pub nres: u8,          // number of results (≤ 255, §3.4)
    pub a: u32,            // operand 0 — or start in `operands` (wide), or start in `succs` (terminator)
    pub b: u32,            // operand 1 — or count, or an immediate
    pub res: u32,          // layout A: first result id; layout B: start in `results`
}

#[repr(C)]
pub struct ValueInfo { pub ty: Ty, pub origin: Origin, pub _pad: u16, pub producer: u32, pub index: u32 } // 12 bytes
```

One Rust `enum` of opcodes per dialect, decoded from `Op::kind` with a `match`. Uses are not
stored; a pass that needs them computes them and drops them.

### 3.8 Decisions taken before implementation

| # | Question | Decision | Where |
| --- | --- | --- | --- |
| 1 | how block arguments are stored and told apart from the values a branch passes | a block's arguments are definitions (origin `BlockArg`) in its own list; a successor's values are uses in the successor's list; the entry block has none | §3.2 |
| 2 | several return values, or one tuple | **one value**, as the interpreter: `return a, b` is a tuple; `unpack` gives several results; only a loop unit's `ret` writes back several live-outs | §3.5 |
| 3 | `defer` and errors | the interpreter's rules, written out | §8.5 |
| 4 | missing effects; aliasing | every op of §4 has its effects; only cells have a known identity; everything else that may alias is `Unknown` | §7 |
| 5 | consecutive result ids, or a results table | the contract is `results(op)`; **both layouts are built** behind a build option, the whole test suite runs on both, and the cheaper is kept by measurement | §3.4, §3.7, §12 |
| 6 | one result, or the live-outs of a loop | the signature depends on the kind: `Function` one result, `Loop` zero or more | §3.1, §3.5 |
| 7 | how many results an op may have | at most 255 in the prototype; more is `Unsupported` | §3.4 |
| 8 | where a value's type lives | in the value; copies are caches the verifier checks | §3.3 |
| 9 | parameters and captures | explicit parameters, then captures; calls pass explicit ones only | §3.5 |
| 10 | unreachable blocks | never produced by the lowering; a pass that may orphan blocks forms one step with `cleanup`; the verifier rejects them at every boundary | §8.1, §9.3 |
| 11 | effects of deferred actions | conservative call effects at every exit of a unit with `defers` | §7 |
| 12 | the cache key of `fir.core` | the body, since the static context is a function of the module's AST and the native set | §2.6 |
| 13 | self-sufficient, with respect to what | to the AST: structure, names and positions as text; execution takes an explicit run-time context, which never holds AST | §2.5 |
| 14 | how a `closure` names its unit | by index in its **group** (the unit and its nested functions, built together) | §3.1 |
| 15 | identifiers across passes | renumbered by every rebuilding pass; the pass returns old → new maps | §3.1, §9.2 |
| 16 | the type lattice and convergence | four levels, no widening at merges, bounded iterations | §5 |
| 17 | the method name of `defer.push.method` | an entry of the unit's name table: structure, not a Fogu string value | §4 |

## 4. `fir.core` *(draft)*

Control flow, shared by every dialect:

| Op | Meaning |
| --- | --- |
| `br ^b(args)` | jump, passing block arguments |
| `cond_br %c, ^t(args), ^f(args)` | branch on a `bool` (never on `any`) |
| `ret %v` / `ret %v…` | return one value (§3.5); only a loop unit's `ret` lists its live-outs |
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
| `call %f(args)` / `call.native @name(args)` | a call through a value / to `print`, `error` or `len` when not shadowed (any other native goes through `call`) |
| `tuple.make` | `return a, b` |
| `unpack %v, n` → n results | `const a, b = v` (`destructure`) |
| `error.trace %e` | the `file:line` added to an error that `?` propagates |
| `defer.push %f(args)` / `defer.push.method %recv, @name(args)` | `defer f(x)` / `defer obj.m(x)`: callee (or receiver) and arguments evaluated now (§8.5); `@name` is an entry of the unit's name table — part of the structure, not a Fogu string value |

## 5. `fir.num`

### 5.1 Ops

| Op | Meaning |
| --- | --- |
| `i.const` `f.const` `b.const` | typed literals |
| `i.add.ovf` `i.sub.ovf` `i.mul.ovf` | checked: fail with `integer overflow` |
| `i.div` `i.rem` `i.pow` | integer division and remainder (`7 / 2` is `3`), power; the errors of `ops.rs` (`division by zero`, `integer overflow`) |
| `f.add` … `f.pow` | float arithmetic |
| `i.cmp.*` `f.cmp.*` | comparisons → `bool` |
| `i.to_f` | an int operand of a mixed operation, as `eval_binary` promotes it (`3 + 1.5` is a `float`) |
| `b.not` | boolean not |
| `call.self(args)`, `call.direct @unit(args)`, `call.native @print(args)` | calls |
| step 1 only: `i.add` (unchecked, proven in range), `guard.type`, `deopt` | the JIT's range facts and speculation |

### 5.2 The type lattice

The inference works on four levels:

```text
                 ⊤          unknown: any type, or different types on different paths
             ┌───┼───┐
           bool int float   one known type
             └───┼───┘
                 ⊥          no information yet
```

| Join `a ⊔ b` | Result |
| --- | --- |
| `⊥ ⊔ x` | `x` |
| `x ⊔ x` | `x` |
| two different known types (`int ⊔ float`, `bool ⊔ int` …) | `⊤` — **no widening**: a variable that is an `int` on one path and a `float` on another keeps different run-time types, so it is not specializable |
| `⊤ ⊔ x` | `⊤` |

`fir.core`'s `any` and every type outside `bool`, `int`, `float` (`nil`, `str`, `tuple`, `fn`,
`error`, `cell`) enter the inference as `⊤`.

### 5.3 Transfer rules

| `fir.core` op | Operand types | Result | `fir.num` form |
| --- | --- | --- | --- |
| constants | — | their type | `i.const` / `f.const` / `b.const` |
| `add sub mul` | `int, int` | `int` | `i.add.ovf` … |
| | `int, float` / `float, int` / `float, float` | `float` | `i.to_f` on the int side, then `f.add` … |
| `div rem pow` | `int, int` | `int` | `i.div`, `i.rem`, `i.pow` |
| | with a `float` | `float` | `i.to_f` + `f.div` … |
| `lt le gt ge eq ne` | two numbers (`int`/`float`) | `bool` | `i.cmp.*`, or `i.to_f` + `f.cmp.*` |
| `eq ne` | `bool, bool` | `bool` | `i.cmp.eq/ne` on the booleans |
| `not` | `bool` | `bool` | `b.not` |
| `truthy` | `bool` | `bool` | nothing: the operand itself |
| | `int` or `float` | `bool` (always true: only `false` and `nil` are falsy) | `b.const true` |
| `call.self` | — | the unit's result variable `R` (§5.4) | `call.self` |
| `global.get`, `call`, `call.native @len` … | — | `⊤` | — |
| any rule with an operand `⊥` | | `⊥` | |
| any other combination, or an operand `⊤` | | `⊤` | — |

### 5.4 The fixpoint

- **Start:** parameters take the facts' types; every other value, and the unit's result
  variable `R`, start at `⊥`.
- **Iterate** over the blocks in reverse post-order, applying §5.3 to every op; a block
  argument is the join of the values every predecessor passes; `R` is the join of every
  `ret`'s operand (of a `Function`; a `Loop`'s results are its live-out values). Repeat until
  nothing changes.
- **Termination:** every value only moves up the lattice (the rules are monotone), and the
  lattice has height 2, so each value changes at most twice; the number of rounds is bounded by
  `2 × (number of values) + 1`. An implementation may assert that bound.
- **Recursion:** `call.self` reads `R`, so `fib`'s two calls start at `⊥`, its `ret %0` gives
  `int`, and the second round gives `int` everywhere — the JIT's "assume the return type of a
  function being compiled" made explicit.

### 5.5 Conversion

After the fixpoint, each `fir.core` op takes its `fir.num` form from §5.3. The specialization
gives `Unsupported`, with the op's name and position, when any value used by an op is `⊤` or
`⊥`, or when an op has no `fir.num` form (`closure`, `cell.*`, `tuple.make`, `unpack`, `try`,
`global.*`, `call` through a value, `defer.push*`), or when the unit has `defers`. The
conversion builds a new group; the `fir.core` group it reads is unchanged either way, so a
failed specialization never affects the unit it came from. No `fir.core` op survives in a
`fir.num` unit.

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

## 7. Effect system

Effects: `Read`, `Write`, `Alloc`, `MayFail`, `Sync`, `Io`, each on a resource.

**Resources and aliasing.** A resource is one of:

| Resource | Identity is known when |
| --- | --- |
| `Cell(%c)` | `%c` is the result of a `cell.new` in this unit, or a capture parameter of type `cell`. Two such values are **different cells**: each captured variable has its own cell, and a `closure` lists each capture once (the verifier checks it) |
| `Global(name)` | always: a module binding is named (the binding, not the value it holds) |
| `Console` | always |
| `Scheduler` | always (reserved: no op of the prototype uses it) |
| `Unknown` | anything else that may alias: containers, values returned by calls, values read from globals |

Every op of §4 and §5:

| Op | Effects |
| --- | --- |
| `const.*`, `i.const` … `b.const` | pure |
| `eq ne lt le gt ge`, `truthy`, `not` (core) | `MayFail` (a comparison of incompatible values) except `truthy`, which is pure |
| `add sub mul div rem pow`, `neg`, `band` … `shr` (core) | `MayFail`, `Alloc` (string `+`) |
| `i.add.ovf` `i.sub.ovf` `i.mul.ovf` `i.div` `i.rem` `i.pow` | `MayFail` |
| `f.*`, `i.cmp.*`, `f.cmp.*`, `i.to_f`, `b.not` | pure |
| `global.get @g` / `global.set @g` | `Read(Global g)` / `Write(Global g)`, and `MayFail`: the resolver rejects most uses of a binding before its declaration (E0101), but cannot prove every case, so a binding may not exist yet when the op runs |
| `cell.new` | `Alloc` (cannot fail) |
| `cell.get %c` / `cell.set %c` | `Read(Cell c)` / `Write(Cell c)` |
| `closure`, `tuple.make` | `Alloc` (cannot fail) |
| `unpack` | pure: `destructure` neither fails nor changes its operand (it copies references) |
| `error.trace` | `Alloc`: it builds a **new** error value with the longer trace; the original is unchanged (as `propagate` does) |
| `call`, `call.direct`, `call.self` | `Read(Unknown)`, `Write(Unknown)`, `Io(Unknown)`, `MayFail` — no summaries in the prototype |
| `call.native @print` | `Io(Console)`; returns `nil` |
| `call.native @error` | `Alloc`, `MayFail` (a wrong argument stops the program, as natives do) |
| `call.native @len` | `Read(Unknown)`, `MayFail` (a value without a length) |
| `br`, `cond_br`, `ret` | control only |
| `try` | control only: it inspects its operand and branches; the effects of propagation are those of the ops in `^err` (`error.trace`, `tuple.make`) |
| `defer.push`, `defer.push.method` | none: registration is a construct (fir.md §5); evaluating the callee and arguments is done by the ops before it |

**Deferred actions.** Registering an action has no effect of its own; running it does. In a
unit with `defers`, the actions run at every exit, so every exit carries their effects:

| Exit | Carries |
| --- | --- |
| each `ret` | the **exit effects** of the unit |
| the `^err` path of a `try` (it ends in a `ret`) | the exit effects, through that `ret` |
| the failure of an op with `MayFail` (a run-time error leaves the unit) | the exit effects, on its failure path |

The **exit effects** of a unit with `defers` are those of a call — `Read(Unknown)`,
`Write(Unknown)`, `Io(Unknown)`, `MayFail` — since the prototype knows nothing of what the
actions do. A unit without `defers` has no exit effects. The order in which the actions run
(last first) and which error is reported are semantics (§8.5), not effects.

**Conflicts:** two effects conflict when one is a `Write` and the other a `Read` or `Write` of
resources that may be the same (equal, or either `Unknown`); or both are `Io` on the same or an
unknown resource; or both are `Sync`. `MayFail` conflicts with every effect that is not pure:
an error must happen after the effects before it and before the ones after it. **Exit effects
take part in conflicts like any other**: in a unit with `defers`, an op whose effects conflict
with them stays before every `ret` and every failing op that follows it, as it already must.

## 8. Lowering *(draft)*

One walk per unit, building SSA directly (variables tracked per block; a variable read in a
block with several predecessors becomes a block argument). Every op takes the position of the
AST node it comes from.

**8.1 No unreachable blocks.** Once the current block ends with a terminator (`return`,
`break`, `continue`, a `?` whose both paths are already closed), the lowering emits nothing
for the statements that follow it in the same block: they can never run (the resolver already
warns about them, W0003). So the lowering never produces an unreachable block, and the
verifier can reject one at every boundary.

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
`error.trace` and returns what `propagated_return` builds; with no return annotation (they are
outside the prototype) that is the tuple `(nil, error)`: `tuple.make` of `const.nil` and the
traced error, then `ret`.

**8.4 Closures.** A captured local only read after capture is passed by value; one assigned
after capture lives in a cell (`cell.new` / `cell.get` / `cell.set`, in both units). The inner
unit receives its captures after its parameters; `closure @inner [%c…]` lists them in order —
the VM's upvalue model, as FIR.

**8.5 `defer`.** The rules of `exec_defer` and `exec_deferring`, written out:

| Moment | Rule |
| --- | --- |
| registration | `defer f(x)`: the callee, then the arguments left to right, are evaluated by ordinary ops; `defer.push` takes their values. `defer obj.m(x)`: the receiver and the method's **name** are taken (`defer.push.method`); the method is looked up when the action runs |
| a failed registration | if evaluating the callee, the receiver or an argument fails, that error leaves the function as any run-time error, and **the action is not registered** (`defer.push` is never reached) |
| when actions run | at every exit of the unit: each `ret`, the `^err` path of a `try`, and a run-time error raised by any op |
| order | last registered, first run; **every** registered action runs, even after one of them fails |
| the result | if the body ended with an error — a run-time error or a `?` propagation — that outcome stands, and errors of the actions are not reported; if the body ended normally, the **first action that fails** (in running order) makes the function end with that error, and later failures are not reported; the values the actions return are discarded |
| the line | the current line after the actions is the line where the body ended |

`fir.core` records registrations (`defer.push`) and the unit's `defers` flag; the exit rules
above are part of the semantics of every exit of such a unit, and the reference evaluator
implements them. `fir.num` rejects a unit with `defers`, as the JIT and the VM leave `defer`
to the tree-walker today.

## 9. Verifier

### 9.1 Invariants

The verifier checks the **whole structure** of a group, not only its control flow. Each rule
has a name, used in `VerifyError` and in the negative tests (§12).

| Area | Rule | Checks |
| --- | --- | --- |
| Group | `group.refs` | every `closure @u` names a unit of the same group |
| Unit | `unit.kind` | a `Function` has exactly one result type; a `Loop` has no captures |
| | `unit.params` | the parameters are the `Param` values in order, then the `Capture` values in order, and match the signature's types |
| | `unit.dialect` | every opcode belongs to the unit's dialect (or to the shared control-flow set) |
| | `unit.names` | every `@name` operand is an index into the unit's name table |
| Values | `value.single_def` | every value has exactly one definition |
| | `value.origin` | a `Result` value's producer is an op and its index is below that op's result count; a `BlockArg`'s producer is a block and its index below that block's argument count; a `Param` / `Capture` is in the parameter list at its index |
| | `value.exists` | every operand, successor argument and `ret` operand is a value of the unit |
| | `value.type_cache` | every copy of a value's type (`Op::ty`) equals the value's type |
| Ops | `op.results` | `results(op)` has exactly the number of results the op kind declares (for `unpack %v, n`: `n`, at most 255), each value's origin points back to this op at its index |
| | `op.operands` | each op has the number of operands its kind declares, of the types it accepts (`cond_br` a `bool`, `cell.get` a `cell` …) |
| | `op.immediates` | immediates are in range: the `n` of `unpack` ≥ 1; constants of the declared type; table indices valid |
| | `op.effects` | the effects declared for the op are those of its kind (§7) |
| | `op.position` | every op has a line and a column |
| Control flow | `cf.terminator` | every block ends with exactly one terminator and has none before its end |
| | `cf.targets` | every successor names a block of the unit |
| | `cf.block_args` | every successor passes as many values as its target has arguments, of the target's types; the entry block has no arguments and no predecessor |
| | `cf.reachable` | every block is reachable from the entry |
| | `cf.returns` | a `Function`'s `ret` has one operand of its result type; a `Loop`'s `ret` has one per live-out, in order, of their types |
| SSA | `ssa.dominance` | every use is dominated by its definition (a block argument is defined at the start of its block; a parameter everywhere) |
| | `ssa.cross_block` | a value used in a block other than its own is defined in a block that dominates it; values reach merges and loop headers only through block arguments |
| Closures | `closure.captures` | a `closure` gives as many values as the target unit has captures, of the matching types (two names that hold one value give it twice) |
| Frame states (§16.5) | `state.shape` | the table of frame states is ordered by op and stays inside the unit |
| | `state.op` | only an op that may stop (an arithmetic op that can overflow or divide by zero) carries a state |
| | `state.complete` | a state is in a loop unit and has one value per variable the loop carries |
| | `state.types` | in `fir.num`, each value of a state has the type of its variable |
| | (`ssa.dominance`, `ssa.cross_block`, `value.exists`) | the values of a state are uses of the op: defined before it, in a block that dominates it |
| Objects (§16.5) | `object.identity` | in `fir.num`, a list or a map is a parameter of the unit: no op makes one, no block receives one, the unit hands none back |
| Texts (§16.6) | `text.expression` | in `fir.num`, a text is the result of an op of texts (`s.const`, `s.cat`, `s.from.*`, `snap.get.s`): never a parameter or a block argument |
| | `text.reference` | `s.len` reads an element of the snapshot (`snap.get.s`) |
| Calls (§16.11) | `call.signature` | a `call.fn` names a function the unit describes (`Unit::side`), with the arguments of the types its code was compiled for and its result's type |
| Literals (§16.7) | `value.linear` | in `fir.num`, the list or map a literal makes (`v.list`, `v.map`) is taken exactly once, in the block that makes it, by an op that stores it (`list.push.v`, `map.set.v`, an enclosing literal) |

### 9.2 Pass check

Every rebuilding pass returns maps from old to new ids, for ops, blocks and values; the pass
check (debug builds and tests) uses them — never id equality — to follow identities:

- **conflicting effects** keep their relative order (§7);
- **data dependences**: if an op used value `v` before the pass and survives, it now uses
  `map(v)`, or a constant equal to `v` after `fold`, or — after a `cleanup` merge — the value
  the predecessor passed for that block argument;
- **placement**: every surviving op is in the block that `map` gives for its original block;
- **removals**: every op absent from the map is one the pass may remove (§9.3);
- **frame states** (`pass.state`, §16.5): a surviving op of the same kind has the same state,
  value by value through the maps; a state disappears only together with the op's ability
  to stop (a fold to a constant, an overflow check removed with a proof), and none appears;
- and the pass-specific checks of §9.3.

### 9.3 Passes of the prototype and their contracts

**Steps and boundaries.** The pipeline is a sequence of *steps*; the verifier (§9.1) and the
pass check (§9.2) run at the boundary after each step. A step is one pass, or a pass that may
leave blocks unreachable followed at once by `cleanup` — so no boundary ever sees an
unreachable block.

| Step | Pass(es) |
| --- | --- |
| 1 | `dce` |
| 2 | `fold` + `cleanup` (fold may turn a `cond_br` on a constant into a `br`) |
| 3 | `to-num` (when a target unit is asked for) |

**`cleanup`** — the only edits it may make:

1. **Delete an unreachable block**, with all its ops.
2. **Merge a block `B` into a block `P`** when all of these hold: `P ≠ B`; `P` ends with an
   unconditional `br ^B(%x₀ … %xₙ)`; `P` is the **only** predecessor of `B`; `B` is not the
   entry. The merge:
   - removes that `br`;
   - replaces every use of `B`'s argument *i* by `%xᵢ`, everywhere in the unit;
   - appends `B`'s ops to `P` in their order, keeping each op's position and origin; `P`'s
     terminator becomes `B`'s;
   - deletes `B` (and its arguments), records `B → P` in the block map, and renumbers ids
     densely (§3.1).

Nothing else changes. `B`'s ops run exactly when `P`'s did (an unconditional branch, a single
predecessor), so the conditions and the number of times each op runs are unchanged. The order
of the remaining blocks is kept.

**The other passes:**

| Pass | May | Must not |
| --- | --- | --- |
| `dce` | remove an op whose effects are pure or `Alloc` and whose results are unused | remove an op with `MayFail`, `Write`, `Io`, `Sync`; remove a terminator |
| `fold` | replace a pure op whose operands are constants by a constant at its position; replace a `MayFail` op by a constant **only if it does not fail** for those operands; replace `cond_br` on a constant condition by a `br` to the taken successor, with its arguments | fold away an operation that would fail (it stays, and fails at run time with the interpreter's message and line) |
| `to-num` | the conversion of §5, producing a new group; the `fir.core` group it reads is unchanged, whether the conversion succeeds or gives `Unsupported` | keep a `fir.core` op |

**What the pass check validates for each** (beyond §9.2):

| Pass | Check |
| --- | --- |
| `cleanup` | every op of the result is an op of the input with the same kind and operands, except uses of a merged block's arguments, now the values its predecessor passed; the removed ops are exactly the merged `br`s and the ops of deleted unreachable blocks; the block map accounts for every block |
| `dce` | every removed op had only pure or `Alloc` effects and no used result |
| `fold` | every new constant **equals the result of evaluating the original op on its constant operands** with the interpreter's own functions (`eval_binary`, `ops.rs`) — the origin link alone proves nothing; every op that would fail is still there; every rewritten `cond_br` took the successor its constant selects |

## 10. Text form

The format `fogu check --ir` will print; in the prototype, `fir-proto print`. Printing only:
tests build units through the API. The format must show, without ambiguity, everything a unit
holds.

```ebnf
unit       = header NL { block } ;
header     = kind "@" name "(" [ param { "," param } ] ")" "->" results [ "//" dialect ] ;
kind       = "func" | "loop" ;
name       = NAMECHAR { NAMECHAR } ;                 (* no space and no "(": "fib", "counter.0", "loop.fg:3" *)
param      = [ "capture" ] value ":" type ;
results    = type                                    (* a func: exactly one *)
           | "(" [ type { "," type } ] ")" ;         (* a loop: zero or more *)
dialect    = "fir.core" | "fir.num" ;

block      = blockref [ "(" value ":" type { "," value ":" type } ")" ] ":" NL { "  " op NL } ;

op         = plain_op | call_op | defer_op | closure_op | terminator ;

(* ordinary ops: a fixed list of operands *)
plain_op   = [ defs "=" ] opname [ operand { "," operand } ] pos ;
defs       = value { "," value } ;                   (* "%4, %5 = unpack %3, 2" *)
operand    = value | "@" name | literal ;            (* "@g": a global or native, by name *)

(* calls: the callee, then the arguments in parentheses *)
call_op    = [ value "=" ] ( "call" value | "call.native" "@" name
                           | "call.self" | "call.direct" "@" name ) call_args pos ;
defer_op   = "defer.push" value call_args pos
           | "defer.push.method" value "," "@" name call_args pos ;
call_args  = "(" [ value { "," value } ] ")" ;

closure_op = value "=" "closure" "@" name "[" [ value { "," value } ] "]" pos ;

(* terminators: operands, then successors *)
terminator = "br" succ pos
           | "cond_br" value "," succ "," succ pos
           | "try" value "," succ "," succ pos
           | "ret" [ value { "," value } ] pos ;
succ       = blockref [ "(" [ value { "," value } ] ")" ] ;

pos        = "@" INT ":" INT ;                        (* line:column; every op has one *)

blockref   = "^b" INT ;
value      = "%" INT ;
literal    = INT | FLOAT | "true" | "false" | "nil" | STRING ;
type       = "any" | "nil" | "bool" | "int" | "float" | "str" | "tuple" | "fn" | "error" | "cell" ;
```

Rules the printer follows:

| Construct | Printed as |
| --- | --- |
| an op with no result | no `defs`: `cell.set %0, %3 @3:19` |
| an op with several results | all of them, in order: `%4, %5 = unpack %3, 2 @5:11` |
| an immediate (the `n` of `unpack`, a constant's value) | a literal operand: `%1 = i.const 2` |
| wide operands (stored apart) | printed in place, like any operand |
| a call | the callee, then `call_args`: `%7 = call %6(%5)`, `%5 = call.self(%4)`, `call.native @print(%9)`; a call whose result is unused is printed without `defs` |
| a terminator | its operands, then its successors with their arguments: `cond_br %3, ^b1, ^b2(%4)`, `br ^b1(%13, %11)`, `try %7, ^b2(%8), ^b3(%9)`, `ret %4`, `ret %a, %b` |
| a block's arguments | after its name: `^b1(%3: any, %4: any):` |
| a constant too wide for an op | its value, as a literal |
| positions | every op ends with `@line:column` |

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

loop @loop.fg:3(%0: any) -> (any)               // fir.core
^b0:
  %1 = const.int 0                @3:15
  %2 = const.int 20000000         @3:18
  br ^b1(%1, %0)                  @3:1
^b1(%3: any, %4: any):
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

(The columns are illustrative; the printer writes the parser's.)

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
| `defer`, each against `fogu --no-jit`: (1) body ends normally, one action fails; (2) body ends normally, two actions fail; (3) body fails and an action fails; (4) body ends through `?`; (5) evaluating an argument of a `defer` fails; (6) the method of `defer obj.m()` is replaced between registration and exit; (7) an action that itself uses `defer` | §8.5 is the interpreter's behaviour, case by case — (7) was checked by hand on 2026-12-01: the deferred function has its own list, its action runs when it returns |
| closures: a capture only read; a capture assigned; one cell shared by two closures that both change it | captures by value and by cell, and cell identity across closures |
| `?` on an `error`, on `(v, nil)`, on `(nil, err)`, on `(a, b, nil)`, on a plain value | every row of §8.3 |
| arithmetic: overflow of `+ - *`, division and remainder by zero, `int / int`, `int` with `float` | the messages and lines of `ops.rs`; the promotion rules of §5.3 |
| loops: `break`, `continue`, a nested loop, live-outs written back | loop units and block arguments |
| recursion: `fib`, a function that calls itself through a global that is then redefined | `call.self` only under a stable binding; a redefinition falls back to `call` |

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

## 14. Implementation report (2026-12-01)

The prototype is `crates/fogu-fir` on the branch `fir-prototype`: 11 source files, about
4,000 lines, no dependency but `fogu-core`, and not linked into `fogu`. The only change to
`fogu-core` is `pub` on `interpreter::eval_binary` and `interpreter::destructure`.

### 14.1 What the implementation found (and how the contracts above read in the code)

| Topic | Finding |
| --- | --- |
| Positions | the AST carries **lines only** (`Stmt::Line`), no columns. A position is a line; the text form prints `@line`. Columns need the parser to record them — a change to the AST, left for step 1 |
| `try` | its two targets have exactly one argument each, **defined by the `try` itself**; it passes no values (`try %2, ^b1, ^b2`), and it is their only predecessor. The verifier checks this instead of the argument count of a branch |
| A propagation exit | whether an exit is a `?` propagation is a property of the **path**: a `ret` reached through the `^err` edge of a `try`. The evaluator needs it for §8.5 (a deferred action's error does not replace a propagation) |
| `for a..b` | a new op, `range.bounds %a, %b` → two results (the bounds as ints, or the interpreter's error `range '..' requires integers`); the second op with several results, with `unpack`. The loop is a header (the counter and the carried variables), a body with a fresh binding of the variable, and a latch that adds 1 |
| Loop units | only a loop written at **module level** that calls nothing but `print` / `error` / `len`, makes no function and defers nothing: then the module variables it uses are parameters and those it assigns are results. A loop that calls a function keeps `global.get` / `global.set` (a callee could see the variable) |
| `&&` / `\|\|` | their value is an operand, not a `bool` (`a && b` is `a` when it is falsy); lowered as a branch and a merge argument, through one forwarding block |
| Passes | the pipeline is `dce`, `fold + cleanup`, `fold + cleanup`, `dce` (fold does not cascade within one run). **An op without results is never removed**: it is there for what it does (`global.set`, `cell.set`, `defer.push`). The pass check found two mistakes of its own while it was written (chains of merges), none in the passes |
| The editable form | a pass turns a unit into a `Draft` (per-block vectors), edits it and rebuilds the flat unit, which renumbers every id and gives the maps of §9.2. Two forms of one unit: see §14.4 |
| The harness | `fir-proto eval` runs the resolver first and refuses a program it rejects (FIR only receives accepted programs, §2.2). The whole module is lowered as segments of top-level code (`@main`, `@main.1` …) and, with `--osr`, its loop units |
| Not tested | `defer obj.m()` with the method replaced before the exit (case 6 of §12) needs a map or a struct, outside the subset; a function calling itself through a binding that is later redefined cannot be written (a function binding cannot be assigned) |

### 14.2 Tests

`cargo test --release -p fogu-fir` — 9 tests, and the same 8 (all but the golden files) with
`--features results-table` (layout B):

| Test | Result |
| --- | --- |
| evaluator against the interpreter (`fir-proto interp`, no JIT): 16 programs × 5 modes (`fir.core`; loop units; `fir.num`; both; no passes) — output, error message, line, exit code | identical |
| the verifier and the pass check at every boundary of every unit | pass |
| one negative test per verifier rule (23 broken units) | each rejected by its rule |
| five deliberately wrong passes (removes an op that may fail; rewires a use; moves an op to another block; swaps two calls; folds to the wrong constant) | each caught (`pass.removal`, `pass.data`, `pass.placement`, `pass.effects`, `pass.fold`) |
| constants that would fail (`9223372036854775807 + 1`, `1 / 0`) | not folded; the interpreter's message and line at run time |
| `defer`: order, values taken at the `defer`, every exit, `?`, an action that fails, two that fail, a body that fails, an argument that fails (not registered), a `defer` inside an action, a method | as the interpreter |
| closures by value and by cell, a cell shared by two closures, closures in closures; every row of `?`; `break` / `continue` / nested loops | as the interpreter |
| golden FIR of `fib` (core, num), the `loop.fg` and `mandel.fg` loops (num), a closure, `?`, `defer`, a folded function | pinned in `tests/fir/golden/` |
| structs, `fg`, a top-level `return` | `Unsupported`, with the line |

`cargo test --release` at the root (the language's own suite) passes unchanged.

### 14.3 Measurements

Release build, verifier and checks off, this machine under load (load average ≈ 5), FIR and
JIT measured in the same minutes; microseconds, minimum of 500 runs (FIR) and of 12 runs
(`fogu --jit-debug`).

| Unit | ops | values | blocks | bytes/op | bytes/value | bytes/unit | AST → core | passes | core → num | **FIR total** | JIT compile today | ratio |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `fib` | 14 | 12 | 3 | 16 | 12 | 659 | 2.5 | 8.4 | 3.3 | **14.7** | 846 | **1.7%** |
| `loop.fg` loop | 16 | 16 | 5 | 16 | 12 | 879 | 3.5 | 10.2 | 3.2 | **17.8** | 481 | **3.7%** |
| `mandel.fg` loop | 66 | 62 | 18 | 16 | 12 | 3,474 | 16.0 | 42.6 | 15.9 | **76.1** | 668 | **11.4%** |

- The 16-byte op record and the 12-byte value hold for `fir.core` and `fir.num` alike. The
  **whole unit** costs 47–55 bytes per op once the value table, the side tables, the names and
  the constants are counted — the figure that matters (fir.md §4).
- Layout B (a results table) costs 4 bytes per result more and no measurable time; layout A
  is kept. Nothing depends on neighbouring ids: the suite passes on B, which numbers the
  results of an op in reverse.
- The passes are the largest part (each step copies the unit into a draft and back). They are
  within budget; making a step edit in place is the obvious saving if step 1 needs it.

### 14.4 Duplication that remains, and why

| Duplication | Reason | Removed by |
| --- | --- | --- |
| `sem::neg` repeats the int / float arms of `Interpreter::eval_unary` (8 lines) | `eval_unary` takes an expression; splitting it touches the interpreter's hot path, which the prototype must not change | step 1: one shared function, measured |
| `propagate` (the rules of `?`) is written again in the evaluator | the interpreter's version returns through its own control sentinel | step 1, or it stays in the evaluator only (a test tool) |
| two forms of a unit (`Draft` and the flat `Unit`) | the flat form is what engines read and what is measured; the draft is what a pass edits | kept if measurements stay within budget; otherwise passes edit in place |
| AST and FIR of the same function exist together | the interpreter remains the reference and runs the AST; FIR lives for one compilation | by design (fir.md §7) |

What the prototype does **not** duplicate: lexing, parsing, name and type diagnostics,
arithmetic and comparisons, destructuring, truthiness, the natives, method dispatch.

### 14.5 Acceptance (§13)

| Criterion | Result |
| --- | --- |
| 1. building + passes + conversion ≤ 20% of the JIT's compile time | 1.7%, 3.7%, 11.4% — **met** |
| 2. the size hypothesis | 16-byte op, 12-byte value confirmed; 47–55 bytes per op for the whole unit recorded — **met** |
| 3. the evaluator agrees with the interpreter on every input | **met** (16 programs, 5 modes) |
| 4. the verifier passes at every boundary; every negative test fails as expected | **met** |
| 5. no AST node or pointer in a unit; no consumer reads the AST | **met**: a unit holds numbers and text only; the evaluator and the printer take a group |
| 6. no new dependency; the `fogu` binary unchanged | **met**: `fogu-fir` depends on `fogu-core` only and is not a default member of the workspace |

**Decision: go on to step 1** (the JIT compiles from `fir.num`) when the stabilization phase
allows it. What step 1 has to settle first: columns in the AST; deoptimization and the JIT's
range facts as `fir.num` ops (§5.1); sharing `neg` and `propagate` with the interpreter;
and whether the passes edit in place.

## 15. Step 1, first part: machine code from `fir.num` (2026-12-01)

`crates/fogu-fir/src/codegen.rs` (about 600 lines) turns a `fir.num` unit into machine code
with Cranelift, at the versions and with the settings of the runtime's JIT. **The runtime's
JIT is not changed**: this is the code generator step 1 needs, built and measured in the
prototype first. `fir-proto eval --native` runs a module with its `fir.num` units as machine
code and everything else on the reference evaluator.

### 15.1 How a unit becomes code

| FIR | Cranelift |
| --- | --- |
| a unit | one function `(ctx, [out,] params…) -> [result]`, and an entry `(ctx, args*, out*)` that loads the arguments, calls it and stores the result |
| a block and its arguments | a block and its parameters; blocks are emitted in reverse post-order, so a definition is compiled before its uses |
| `int` / `float` / `bool` | `i64` / `f64` / `i8` |
| `i.add.ovf` `i.sub.ovf` `i.mul.ovf` `i.neg.ovf` | the overflow instructions, and a branch to a cold block that stores the interpreter's error code and the op's line in the context |
| `i.div` `i.rem` by a constant that is not 0 or −1 | the instruction itself (it cannot fail) |
| other `i.div` `i.rem`, `i.pow` | a call of `ops::int_div` / `int_rem` / `int_pow` — the interpreter's own functions — then a test of the context |
| `f.*`, comparisons, `i.to_f`, `b.not` | the instructions (`f.rem`, `f.pow`: a call, as the runtime's JIT does) |
| `call.self` | a direct call of the function, then a test of the context (the callee's error and line stand) |
| `call.native @print` | the arguments handed to the native `print` itself, so the text is the interpreter's |
| a loop unit's `ret` | the live-out values stored through `out` |

Errors are reported exactly as the interpreter reports them, because the code and the line
come from the same `ops.rs` codes and the op's own line.

### 15.2 Tests

The evaluator-against-interpreter test now runs 19 programs in 7 modes, and a runaway
recursion is compared in the native mode (same error, same line): the 5 of §14.2 plus
`--native` and `--osr --native`. Two programs were added for the code generator: recursion
with an overflow raised inside it (`fib25.fg`), and loops with ints, floats and a division
by zero raised in a compiled loop (`bench/loop.fg` of the tests), and divisions by constants
of every kind (`bench/div.fg`). Output, messages, lines and
exit codes are identical in every mode, on both result layouts.

### 15.3 Range facts, constant division, inlining, branch order

After the first measurement (fib 1.11×, mandel 0.96×, loop 1.79× the runtime's JIT), the four
things the runtime's JIT did and this generator did not were added — each **reused** from
`jit.rs`, or moved to where FIR is meant to hold it:

| What | Where it is now |
| --- | --- |
| range facts: `x % 7`, constants and a loop's counter lie in a range, so a `+ - *` on them needs no overflow check | **a pass over `fir.num`** (`ranges.rs`): `i.add.ovf` → `i.add` (and `sub`, `mul`) when the result provably fits. The counter of a loop is recognized from the IR itself: a block argument guarded by `c < h` whose `c + k` comes back under that guard. The step is checked like the others (`pass.ranges`: only with a proof, same operands), and the evaluator still computes the unchecked ops checked, so a wrong proof shows as a failure |
| conditions as facts: after `if n < 2 { return n }`, `n >= 2`, so `n - 1` cannot overflow | the same analysis: each branch of a comparison bounds its operands in the blocks it dominates (the JIT's `Gen::facts`) |
| the stack-limit check: a recursion too deep ends with `stack overflow (recursion too deep)` at the caller's line | the generator, as `Gen::limit_check`: one compare of the stack pointer where a function starts |
| division and remainder by a constant as a multiplication | the generator, with the JIT's own `div_magic` and `small_magic` (made `pub`), and the dividend's range from the same analysis |
| a function that calls itself gets its body at its call sites | the JIT's inliner, through a small `jit::inline_self` |
| a branch that leaves a loop leaves through its first target | the JIT's own `order_branches` (made `pub`), run on the generated function |

In `jit.rs` these facts live inside the code generator (`Gen::ranges`, `Gen::facts`); here the
range analysis is one module that the pass, its check and the code generator all read.

### 15.4 Speed of the code, against the runtime's JIT

Minimum wall time of interleaved runs (`bench/cmp.py`), this machine. The harness starts
faster than `fogu` (1.4 ms against 2.8 ms for `print(1)`), so the long runs are the ones to
read:

| Program | `fogu` (the runtime's JIT) | `fir-proto eval --native` | ratio |
| --- | --- | --- | --- |
| fib(38) | 182.4 ms | 178.1 ms | **0.98×** |
| the loop of `loop.fg`, 400 million iterations | 328.6 ms | 299.6 ms | **0.91×** |
| `bench/mandel.fg` (start-up included) | 8.0 ms | 6.9 ms | 0.86× |

(Stack-limit check included. Before the condition facts, fib(38) was 1.07×: the two
subtractions of `fib` were still checked.)

Code generated from FIR is **not slower** than the runtime's JIT on these programs. It is
not a fair win yet: the runtime's JIT also does things this generator does not, and they
cost something —

| The runtime's JIT has, the prototype does not | Why it matters |
| --- | --- |
| deadlines (`fogu:vm` timeouts) checked in loops and calls | a run with a time limit must stop |
| lists, maps and texts in loops, with speculation and deoptimization | most real loops |
| `match`, `math.*`, typed natives, `fogu:ffi`, sized numbers and annotations, mutual recursion | the rest of the JIT's subset |
| calls between different compiled functions | only a function calling itself is compiled here |

### 15.5 What "FIR working in Fogu" still needs

The runtime's JIT is switched to FIR — the objective set for 0.8.8 — when all of this holds:

1. the generator has the deadline check and uses the JIT's context (`JitCtx`) instead of its
   own (the stack-limit check is done);
2. FIR covers the JIT's whole subset: calls between functions, `match`, the `math` and typed
   natives, sized numbers, and the list / map / text speculation with deoptimization
   (`guard` and `deopt` ops, §5.1);
3. the FIR code lives where the interpreter can call it (inside `fogu-core`, or behind a
   hook the runtime registers), first as an opt-in next to the current JIT;
4. `tests/spec` gives the same output and error messages on the three engines with it, and
   `bench/cmp.py` shows no `bench/` program slower than the previous release;
5. then the AST-walking front of `jit.rs` is removed — the point of the whole work.

### 15.6 `fogu build --build`

Not started ([native-build.md](native-build.md)): it needs this generator to write object
code instead of code in memory, types proved at build time, and the calling convention with
the runtime. The generator of this section is its first building block.

## 16. FIR inside `fogu`: the opt-in (2026-12-01)

`FOGU_FIR=1 fogu program.fg` makes the runtime's JIT ask FIR **first** for every numeric
function it is about to compile. What FIR takes runs as code generated from `fir.num`; what
it does not take is compiled by the JIT as before. Without the variable nothing changes.

### 16.1 How it is connected

| Piece | Where |
| --- | --- |
| a hook in the JIT: `jit::set_alt_compiler` — the function, the types of its arguments, the address of the stack limit and the offset of the line in the JIT's context; it answers with an entry of the same shape as the JIT's own thunks `(ctx, args*, out*)` and the return type, or `None` | `fogu-core`, `runtime/jit.rs`. Asked once per specialization and forgotten with the rest of the JIT's state when a global binding is redefined; not asked for a run with a deadline |
| the compiler behind the hook: lower the function's body to `fir.core`, the passes, `fir.num` for the argument types (with range and condition facts), Cranelift | `crates/fogu-fir/src/runtime.rs` |
| the switch | the `fogu` command installs the hook when `FOGU_FIR` is set (`src/toolkit/mod.rs`); `fogu-fir` is a dependency of the executable on every target but WebAssembly |

`fogu-core` cannot depend on `fogu-fir` (which depends on it), so the JIT knows FIR only as
a function pointer: the dependency points from FIR to the runtime, never back.

What makes it safe to plug in: the code FIR generates reports errors exactly as the JIT's
does — the interpreter's code in `ctx.err`, the line at the JIT's own offset, no line when a
function fails before its first statement (the caller's stands) — reads the JIT's own stack
limit, and a call of the function through its name is a self call only while the binding
holds that function.

### 16.2 What it was checked against

| Check | Result |
| --- | --- |
| `cargo test --release` with `FOGU_FIR=1` in the environment: every `tests/spec` program on the three engines, the CLI tests, the rest | passes, with the same expected outputs |
| the same without the variable | passes |
| how much of `tests/spec` goes through FIR (functions) | 67 functions compiled from FIR, 120 left to the JIT (lists, maps, texts, `match`, natives, sized numbers: §15.4) |
| `fogu` with and without `FOGU_FIR=1`: fib(38) | 199.8 ms and 199.9 ms |
| the same: `bench/fib.fg`, `bench/startup.fg` | 14.5 and 14.8 ms; 3.3 and 3.3 ms |
| the size of the executable | 65.70 MB, 0.44 MB more than before (0.7%) |
| errors through FIR code inside `fogu`: an overflow in a recursion, a recursion too deep | the interpreter's message and line, rendered as usual |

### 16.3 Loops (stage 1 of the migration)

A hot `while` or `for a..b` whose slots are all numbers goes to FIR too
(`jit::set_alt_loop_compiler`), with the JIT's own loop protocol: one function
`(ctx, slots*) -> i64` that reads the variables from the slots (a `for`: its bounds after
them), writes the ones it assigns before it returns 0, and is cached by the JIT under the
same key as its own loops.

| Question | Answer |
| --- | --- |
| the unit | the loop lowered with the slots as parameters (`lower_runtime_loop`); the variables its header carries are its results, in that order |
| a binding the loop reads that is not a slot | a number that cannot change (not mutable, in a stable environment) becomes a constant of the unit; anything else (a function, a list) makes FIR decline the loop |
| an op of the body that fails (an overflow, a division by zero) | **the loop stops at the op** (§16.5, contract 1): it writes to the slots the variables as they are at that op — the op's frame state — stores the interpreter's error code and the op's line in the context and returns. The error is the loop's result, as with the JIT's own code |
| an op of a loop's condition or step that fails | the loop does not report it: it writes the slots as they were when the current iteration began — the arguments of the loop's header — sets the iteration to resume at and returns 1 (the JIT's deoptimization). The interpreter redoes the iteration and reports the error itself. The line the interpreter gives for a condition evaluated again is the last line the body ran, which the unit does not know; so such an op has no frame state |
| why a restart is sound | the iteration has done nothing visible before the op that restarts: a loop where such an op can follow a visible effect is declined (§16.5, contract 3). An op without a state outside the loop (before it starts) is declined too |
| facts | the types of the slots; for a `for` whose bounds are small and not negative, that fact (the JIT's `LoopKey::small`), kept in the unit as the range of its bound parameters — without it the counter has no range and the loop is 1.5× slower than the JIT's |

Checked: the spec suite with `FOGU_FIR=1` on the three engines; loops that fail midway give
the interpreter's output and error. Inside `fogu`, with and without FIR: `bench/loop.fg`
19.0 and 19.3 ms; 400 million iterations 339 and 336 ms; `bench/mandel.fg` 7.8 and 7.5 ms
(machine under heavy load: differences within the noise).

### 16.4 Lists of numbers (stage 2, first part)

A loop whose slots include lists goes to FIR when what it does with them is: `xs.len()`,
`xs[i]`, `xs.push(number)`, and `for x in list` over a list of numbers.

| Layer | What was added |
| --- | --- |
| `fir.core` | `index %xs, %i`, `call.method %recv, @name(args)`, `elem %items, %i` (the element of the snapshot a `for x in list` walks). They say what the program does, with no assumption |
| facts | a slot that is a list, and the element type the loop **speculates** for it (the type of its first element, as the JIT takes it) |
| `fir.num` | `list.len`, `list.get.{i,f,b}`, `list.push.{i,f,b}`, `snap.get.{i,f,b}`. Only for a value that **is** a list slot of the unit: a list that went through anything else is not known to be one, and the loop is declined |
| code | the JIT's own helpers, called by name (`jit::helper_table`): the reads, the pushes and the length are the very same functions the JIT's code calls |

**What FIR knows, and what it only assumes.** The two are kept apart, and treated
differently:

| | Example | In the unit | At run time |
| --- | --- | --- | --- |
| **proved** | a loop's counter is in `0 ..= hi - 1`; `i % 7` is in `0 ..= 6` | a range (`ranges.rs`), checked by the pass check | not checked: the check was removed because it cannot fail |
| **assumed** | the elements of `xs` are ints; `xs[i]` is in range | a typed read (`list.get.i`) | **checked at every read**, by the helper: another type or an index out of range sets the JIT's deoptimization flag, and the iteration goes back to the interpreter |

So a speculation can stop being true at any time — an element of another type, a list
that shrank — and nothing wrong happens: the read that finds it leaves, the slots are put
back as they were when the iteration began, and the interpreter redoes the iteration with
the list as it is.

**Effects are never repeated.** A read that may leave must not come after something the
iteration already did that redoing would do again (a `push`, a `print`). FIR computes, over
the unit's blocks, whether an op that may leave is reachable after a visible effect of the
same iteration (`runtime::leaves_after_effect`; an inner loop's back edge counts); if it is,
FIR declines the loop and the JIT compiles it as before.

**Tests.** The spec suite now runs every program a **fourth** time, with `FOGU_FIR=1`
(`tests/spec.rs`, the mode `jit+fir`), and new programs pin this stage:

| Program | What it pins |
| --- | --- |
| `fir_lists.fg` | `push`, `len`, index, `for x in list` over ints, floats and bools; a `while` over a list |
| `fir_lists_deopt.fg` | an element of another type and a text in the middle of a list; the list unchanged afterwards; the same loop called with lists of ints and of floats in turn; an index out of range reported at its line |
| `fir_loop_effect_then_fail.fg` | a `print` then a division by zero in one iteration: 250 lines, each once |
| `fir_loop_overflow_late.fg` | an overflow after 99,000 iterations |
| `fir_loop_successive.fg` | one loop entered several times, one of the runs failing |
| `fir_loop_shared.fg` | loops that call a function or a closure: declined by FIR, same result |

### 16.5 Three contracts for leaving compiled code

Every structure FIR compiles from here on (lists of texts, maps, texts, whatever follows)
rests on the same three contracts. They are fixed here so that each new op only has to say
which case it is.

**Contract 1 — the state an exit hands over.** Compiled code leaves a unit early in exactly
two ways, and each says what the interpreter finds:

| Exit | When | What is handed over | Who reports |
| --- | --- | --- | --- |
| **restart** — back to the start of the iteration | a speculation fails: an element of another type, an index out of range, a missing key | the loop's variables **as they were when the iteration began** (the header's arguments), and the iteration to resume at. The interpreter redoes the iteration | the interpreter, if redoing it fails |
| **stop** — out at the op | an op fails for good: an overflow, a division by zero | the loop's variables **as they are at that op** (its *frame state*), the interpreter's error code and the op's line | compiled code: the error is the result of the loop |

A *frame state* is part of the IR: an op that may fail in a loop unit carries, as extra
operands, the current value of every variable the loop carries. They are uses like any
other — verified for dominance, renamed by passes, kept alive by `dce` — so no pass can
lose them. This is what the JIT does today when it "writes the variables back even on
error"; in FIR it is stated per op instead of being a property of the code generator.

How it is built, and what keeps it true:

| Step | What happens to a state |
| --- | --- |
| lowering (`lower_runtime_loop`) | when an arithmetic op is emitted in the body of the unit's loop, the current value of each variable the loop carries is read from the variable map — **before** the op's result exists — in the order of the header's arguments (`Unit::live_out`). One place decides which variables: the same list that makes the header's arguments. An op of a loop's condition or step gets none: it restarts |
| in the unit | `Unit::states` / `state_vals`, a side table by op (the 16-byte op is unchanged; a unit without states pays nothing). Printed after the op: `%9 = div %7, %3 state [%6, %2]`. An op that stops in a loop that carries no variable has an entry with no values (`state []`): stopping is the entry, not the values |
| passes | the values of a state are uses (`DOp::for_each_use`): kept alive by `dce`, renamed by `cleanup`. The pass check has its own rule, `pass.state` (§9.2) |
| `fir.num` | the state follows the op when its typed form may still stop (`i.add.ovf`, `i.div` …); a float form, or an op `ranges` proves cannot overflow, has none |
| verifier | `state.shape`, `state.op`, `state.complete`, `state.types`, and dominance of the state's values (§9.1) |
| code | one cold block per kind of failure, whose parameters are the line and the state: it stores them to the slots, the error and the line to the context, and returns. An op without a state branches to the restart block instead |

What the verifier cannot see is that a state holds the *right version* of each variable:
that is decided once, by the lowering, and from there on `pass.state` forbids any change of
it. It is pinned from outside by the programs of the table below, which show the variables
after the error (a `defer` prints them) on every engine.

Two results of one op (`unpack`, the bounds of a `for`) are produced together or not at
all, so a state never has to describe half an op. The line of an op that is on the loop's
own line (a body written on one line) is not known to the unit: it is marked
(`LINE_OUTER`), and the code stores no line, so the one the runtime is on stands.

| Program | What it pins |
| --- | --- |
| `fir_state_div.fg` | a `push` and two assignments, then a division by zero: the variables at the op, the list pushed once per iteration, the line |
| `fir_state_overflow.fg` | an overflow late in a `for` after a `print`; an int, a float and a bool carried; a variable of the loop hidden by one of the body |
| `fir_state_nested.fg` | the failing op in an inner loop and in a branch; a `for x in list` that pushes before it fails; a negation that overflows; tasks that fail while the program goes on |
| `fir_state_line.fg` | a loop written on one line: the error at the loop's own line |

Before this step these loops were declined by FIR (an op that may fail after a visible
effect); now FIR compiles them, with the interpreter's output, state and error.

**Contract 2 — identity.** A list or a map that a unit touches is the program's own object,
reached through its slot: compiled code never copies one, never makes a private version and
never holds one across a call back into the interpreter. So whatever compiled code did to
it before leaving is in the very object the interpreter then sees — nothing to write back,
nothing to reconcile — and whatever the interpreter does next is on the same object. The
only values written back are the numbers in slots. A snapshot (`for x in list`) is the
interpreter's own snapshot, kept alive by it for the whole loop.

In the IR this is one rule: **in `fir.num` a list is a parameter of the unit, and nothing
else.** The conversion declines a unit where a list would be anything more — a variable
that changes list (`cur = ys`), a list chosen where two paths meet — and the verifier
refuses one (`object.identity`, §9.1). From that rule the four properties follow:

| Property | Why it holds |
| --- | --- |
| identity | the slot holds the address of the program's object, and a list value of the unit can only be that slot: there is no other list to confuse it with |
| references | two names of one object are two slots with the same address (`f(xs, xs)`, `let alias = items`), or one slot under two names (`let same = xs` in the body is the same SSA value). The helpers read the object itself at every call: nothing about it — its length, its storage — is kept in the compiled code across ops |
| mutation | a `push` is the helper acting on that object: the next read through any name finds it |
| leaving | a restart or a stop writes numbers to slots and nothing else; the interpreter goes on with the objects where the loop left them. No list is ever written back |

The rule was made explicit after this stage's first probe found a loop that broke it: a
loop that only reassigned a list variable was compiled, the variable came out of it as a
result of the unit, and the runtime wrote `nil` over it (lists are never written back).
Such a loop is declined now, and the JIT declines it too.

| Program | What it pins |
| --- | --- |
| `fir_identity.fg` | read through one name and `push` through the other; the same list given twice to a function; a name made in the body; a loop that leaves for the interpreter midway (an element of another type) after 60 pushes, the list then used through the other name; a list walked while it grows; a variable that changes list; an error at an op after pushes through two names; two names of one map; a list inside a map |

Maps are not taken by FIR yet (a map slot makes it decline): the map cases of the program
run on the JIT behind it, and are there so that the stage that brings maps starts from a
pinned behaviour. When calls are compiled (stage 4) the rule gains its second half: no
list address is kept in a register across a call that can run program code.

**Contract 3 — effects.** Every op is one of four kinds, and the kind decides what may
follow it:

| Kind | Examples | Rule |
| --- | --- | --- |
| **repeatable** | arithmetic, comparisons, `list.len`, a read that did not leave | doing it again gives the same: free |
| **may restart** | `list.get`, `snap.get`, `map.get`, `map.len` | allowed only where no *visible* op of the same iteration can have run before it; otherwise FIR declines the loop (the iteration would be done twice) |
| **may stop** | `i.add.ovf`, `i.div`, `i.pow` | with a frame state: allowed anywhere, it leaves at the op. Without one (a loop's condition or step): it is a *may restart* op |
| **visible** | `list.push`, `map.set`, `print` | done exactly once: after it, the iteration may no longer restart |

An effect is not a third way out: it is what both exits must respect. A stop leaves what
was done as done; a restart is allowed only where nothing was.

`runtime::leaves_after_effect` enforces the second row over the unit's blocks. A call of
unknown code is visible and may stop; until calls are compiled (stage 4) it makes FIR
decline.

### 16.6 Texts and maps (stage 2, second part)

**A text is an expression, not an object.** In `fir.num` a text has ops and no storage:

| Op | The text it is |
| --- | --- |
| `s.const "…"` | a literal |
| `s.from.i %n`, `s.from.f`, `s.from.b` | the text of a number or a bool, as `str` and a template show it |
| `s.cat %a, %b` | two texts joined (`a + b`, the parts of a template in order, `str(text)`) |
| `snap.get.s %items, %i` | the one text that exists: an element of the snapshot a `for` walks (a reference; another type there restarts the iteration) |

The ops that make a text generate no code. A text is built where an op **consumes** it —
`list.push.s`, the key of `map.get.*` / `map.set.*`, the value of `map.set.s`, an argument
of `print` — by walking its expression into one of the JIT's own builders (`fogu_sb_new`,
`fogu_sb_bytes`, `fogu_sb_i64` …), which the consuming helper takes. `s.len` reads the
length of an element of the snapshot (in characters), the only text with a length to read.

| Property | Why it holds |
| --- | --- |
| order of evaluation | the numbers a text is made of are values of their own ops, computed (and failing, if they fail) where the program wrote them; the text only reads them |
| built only when needed | a text nobody consumes costs nothing; one consumed twice is built twice, from the same values |
| nothing left behind | a builder is created and handed over inside the code of one consuming op, from values that already exist: there is no exit between the two, so no restart or stop can leave a builder alive |
| no effect twice | making a text has no effect; the consumer is the effect, and follows contract 3 like a `push` of a number |
| one behaviour | the text of a number is the helper the JIT uses; what `print` prints goes through the native `print` itself |

What makes a text something else is declined by the conversion and refused by the verifier
(`text.expression`): a text held by a variable that goes around the loop (`acc = acc + s`),
a text chosen where two paths meet. A text and a number joined with `+` has no `fir.num`
form: the interpreter reports it.

**Maps** follow contract 2 exactly as lists do — a map is the program's own object in its
slot (`object.identity` covers both) — with texts as keys:

| Op | What it does | Leaving |
| --- | --- | --- |
| `map.get.{i,f,b} %m, %key` | the value under the key, of the type the loop speculates (the type of the map's first value when the loop was compiled) | a missing key or another type: restart, and the interpreter gives its own answer or error |
| `map.set.{i,f,b,s} %m, %key, %v` | writes; a new key, or over the old value | never; a visible effect |
| `map.len %m` | the number of keys | a function stored under the key `len` is what `m.len()` calls: restart |

In `fir.core` these are `index`, `index.set` (new: `target[index] = value`; a compound
`m[k] += v` is not lowered) and `call.method @len`; a template is `template`, and `str` is
one of the natives a unit calls by name.

| Program | What it pins |
| --- | --- |
| `fir_texts.fg` | literals, `+`, `str`, templates with ints, floats and bools; empty texts; accents, `€`, CJK (lengths in characters); texts printed with numbers; a walk over texts that copies them; one text consumed by several ops; a walk that meets an int and a float after 30 texts were pushed; a text carried by a variable, chosen in a branch, a list printed (declined, same result); `"n" + i` reported at its line after 71 pushes |
| `fir_maps.fg` | two names of one map; keys made in the loop; values of each kind; a key written twice; a missing key after 50 writes; a value that changes type under the loop; `m.len()` with a function, then a number, under the key `len`; a division by zero after writes through two names; a map and a list filled by a walk over texts |
| `fir_identity.fg` | the map cases of contract 2, now compiled by FIR where the JIT compiled them |

`FOGU_FIR_DEBUG=1` prints on stderr why FIR did not take a unit (the JIT then compiles it,
or says with `--jit-debug` why it does not either).

A `print` of a list or a map slot is declined. Reading the code showed that the conversion
would have let it through and the generated code would have printed the slot's address as a
number; this was **not reproduced** before it was closed — a possible fault found by
analysis, with a test (`fir_texts.fg`) that pins the refusal.

Not in this step, and still compiled by the JIT: `xs[i] = v`, sized lists, lists of
texts read by index.

### 16.7 List and map literals as values (stage 2, third part)

`xs.push([i, i * 2])`, `m[key] = {"id": i, "tags": ["a", str(i)]}`: a literal of numbers,
bools, texts and other literals, pushed to a list slot or written to a map slot.

A literal looks like a text — an expression built where it is consumed — and differs in
the one thing that matters: **it makes an object, and an object has an identity.** A text
consumed twice may be built twice; a list stored twice must be the same list in both
places (`let pair = [i, i]; xs.push(pair); ys.push(pair)`, then `xs[3].push(7)` shows in
`ys[3]`). So the literal has its own rule, which is contract 2 for objects the unit makes:

| | |
| --- | --- |
| in `fir.core` | `list.make(items…)`, `map.make(key, value, …)` (the keys are the program's texts, as `const.str`): a new object, with no assumption |
| in `fir.num` | `v.list`, `v.map` → a value of type `val`; the takers are `list.push.v %xs, %val` and `map.set.v %m, %key, %val`, or an enclosing `v.list` / `v.map` |
| the rule (`value.linear`) | a `val` is taken **exactly once**, by an op of **the block that makes it**. Taken twice it would be two objects; taken in a loop the literal is outside of, one object per turn where the program has one. Both are declined by the conversion (`num::linear`, the same function the verifier calls) |
| code | the literal is built at its taker with the JIT's own constructors (`fogu_v_list`, `fogu_v_list_add`, `fogu_v_map`, `fogu_v_map_set`, `fogu_v_int` …, a text through its builder and `fogu_v_str`) and handed to the taker's helper, which takes it. Its items are values that already exist: nothing can leave midway, nothing is left behind |
| why building it late is not seen | until it is stored nothing else can reach the new object, and what it holds are numbers and texts, which do not change. The store is the effect (contract 3) |

| Program | What it pins |
| --- | --- |
| `fir_literals.fg` | lists and maps of every kind of item, nested, empty; each iteration's objects are its own (changing one changes no other); literals written to a map, a key written again; **one literal stored in two lists** and **one literal stored on every turn of an inner loop** (one object: declined by FIR, same result); a walk over texts that stores literals and meets an int midway; a division by zero after literals were stored |

### 16.8 Sized lists (stage 2, fourth part)

`list<int>`, `list<float>`, `list<bool>`, `list<u8>`, `list<i32>`, `list<f32>` …: a list
in compact storage (`runtime/array.rs`). The slot holds the address of the list with one
bit set, and the JIT's helpers tell the two kinds of list apart — so in `fir.num` a sized
list is **the same `list` slot**, read with `list.get.*`, measured with `list.len`, under
the same contract 2. Two things differ, and each is one fact given with the unit
(`Facts::packed`: what may be stored into the list without a check):

| | Ordinary list | Sized list |
| --- | --- | --- |
| the element type | speculated (the type of the first element) | the one of the list's kind: not a guess, though the read still checks the index |
| `xs.push(v)`, `v` what the kind always holds (an int into `list<int>` or `list<float>`, a float into `list<float>`, a bool into `list<bool>`) | `list.push.*` | `list.push.*` |
| `xs.push(v)`, `v` what the kind may refuse (an int into `list<u8>`, a float into `list<int>`) | — | `list.push.chk.{i,f}`: refused, it pushes **nothing** and the iteration restarts, so the interpreter reports the value. Like every op that restarts, not allowed after a visible effect of the iteration; when it does push, it is one |
| `xs.push(text)`, a literal, a bool into a list of numbers | `list.push.s` / `.v` | declined: the interpreter's |
| `for x in xs` | `snap.get.*` over the interpreter's snapshot | `snap.pk.get.*` over the compact snapshot |

**`xs[i] = v` is not part of this migration.** The JIT does not compile an assignment to an
element (`assignment to a field/index is not supported`): such a loop runs in the
interpreter with or without FIR, so nothing is lost by FIR declining it too. Compiling it
would be a new capability (a helper with the interpreter's index rules and the kinds'
range checks), to be proposed on its own, not a step of removing the AST front.

| Program | What it pins |
| --- | --- |
| `fir_sized.fg` | pushes of what each kind holds; reads by index (negative too) through two names; a sized list walked while it grows; checked pushes into `list<u8>` that fit; a walk over one sized list that fills two others; a division by zero after pushes; an index out of range at iteration 100; an int out of the range of `u8` at iteration 256, nothing pushed, reported by the interpreter |
| `sized_loops.fg`, `sized_storage.fg` | the JIT's own programs for sized lists: every loop the JIT compiled there is now compiled by FIR |

### 16.9 Parity: what is left, as a test

> This test existed while the JIT had two compilers (2026-12-01 to 2026-12-03). It was
> removed with the old one (§16.14): the section is the record of how the migration was
> measured. The verification of every unit, below, stays in the suite.

The spec suite's run with FIR (`tests/spec.rs`, the mode `jit+fir`) is made with
`FOGU_FIR_DEBUG=1 --jit-debug`, and its log is read: every function and loop that the JIT
compiled **from the AST although FIR was asked first** is counted, per program, with what
FIR said. `tests/fir_parity.txt` holds those counts.

| Rule | |
| --- | --- |
| it may only shrink | a program with more units left to the old JIT than the file lists fails the suite — even though it still gives the right output, because the old path caught it. The failure names the units and FIR's reasons |
| it is kept exact | a program with fewer fails too, asking for the file to be rewritten (`FOGU_FIR_PARITY=bless cargo test --release --test spec`) and committed: the history of the file is the history of the migration |
| what it counts | compilations that happened (`compiled in …µs`), not the absence of a refusal |
| the end | the file lists no program on the day the AST front of `jit.rs` can be removed (stage 6) |

**Every unit verifies.** The same run sets `FOGU_FIR_CHECK=1`: the verifier and the pass
check, which a release build skips, run on every unit FIR builds for the 264 programs, and
a unit that does not verify fails the suite. The first such run (2026-12-03) found three
faults that the release path had let through, in 23 programs: ops emitted before the first
statement of a function had no line (they now carry the mark of the caller's line,
`LINE_OUTER`); a function whose result is a text reached the verifier instead of being
declined by the conversion; and the rule `closure.captures` refused two names that hold
one value, which is legal.

On 2026-12-01, after sized lists: **56 functions and 32 loops** in 30 programs of
`tests/spec`. By reason: 37 functions and 7 loops never offered to FIR (a callee compiled
with its caller, a run with a deadline); 25 units whose result type FIR does not know (bit
operators, `math`, the result of another function); 6 with type annotations; 5 loops that
read a global (`math`, another function); 3 pushes to something that is not a slot; 3 with
`??`; 2 with `match`. The file itself carries this table, rewritten at every bless.

On 2026-12-03, after stages 3 to 5: **one function**, in `sync_worker_fn.fg` — and it is a
counting artifact, not code FIR lacks: the JIT compiles a callee (`square`) while trying,
and failing, to compile its caller, which returns a list. Every function and loop of
`bench/` that the JIT compiles is compiled by FIR too (measured by hand: `bench/` is not
part of the suite's run).

The count is of compilations in `tests/spec`, a sample: it says what is left of *this*
suite, not what share of the language FIR covers.

### 16.10 More of the language (stage 3), by family

Each family has its own program in `tests/spec` and its own check in `tests/proto.rs`.

**Bit operators** (`& | ^ ~ << >>`).

| | |
| --- | --- |
| `fir.core` | `band`, `bor`, `bxor`, `shl`, `shr` were there; `bnot` is new. Their meaning is the interpreter's (`eval_binary`; `~` as `eval_unary`) |
| `fir.num` | `i.and`, `i.or`, `i.xor`, `i.not`: ints only, cannot fail. `i.shl`, `i.shr`: a negative count is the interpreter's error (`negative shift count`), so they may stop and carry a frame state in a loop; 64 or more gives 0 (`>>`: the sign), written as the JIT writes it |
| ranges | `x & m` with `m` not negative is in `0 ..= m`; a value that is not negative stays so under `>>` — the facts the JIT took from masks, now in `ranges.rs` |
| not ints | no `fir.num` form: the interpreter reports `operator not applicable …` |
| `fir_bits.fg` | a hash mixed with every operator; masks as indexes and divisors; shifts by 0 to 69 of positive and negative values; a negative count after pushes, reported at its line with the variables as they were; `\|` with a float |

**`match`** is not an op: it is control flow made of the ops the language already has.

| | |
| --- | --- |
| the subject | evaluated once |
| a literal, `a \| b \| c` | `eq %pattern, %subject` and a `cond_br`, in order; each pattern is evaluated when it is tried |
| a name, a name with a guard | the name is the subject's value in the arm's scope; the guard is a condition |
| `_`, a name without a guard | always matches: the arms after it are not lowered |
| the value | the arms meet as the branches of an `if` do: a block argument |
| no arm | a terminator, `no_match`: the unit fails with the interpreter's error. Like every op that fails for good it carries a frame state in a loop (`no_match() state [..]`). `fogu check` refuses a `match` that does not cover everything before the program runs (E0203), so this is the lowering being faithful, not a path a checked program takes |
| `fir_match.fg` | literals, alternatives, guards and the wildcard, as a value and as a statement; an arm that is an `if` used as a value; arms that push and assign; bools and floats as subjects; a subject with an effect, evaluated once |

Lowering `match` showed a fault in the scans that run before the lowering (`scan.rs`): they
did not look inside the arms, so a variable assigned in an arm was not carried by its loop
and its value was lost. `fir_match.fg` caught it (`tally`); the scans now walk arms, map
literals, indexes and block expressions, and a prototype test pins what a loop carries.
**A construct added to the lowering must be added to the scans**: both read the AST.

**`a ?? b`**: `a` unless it is nil, then `b` — which is not evaluated otherwise.

| | |
| --- | --- |
| `fir.core` | `is_nil %a` and a `cond_br`, like `&&` and `\|\|` |
| a value of a known type | a number, a bool, a text or a slot is never nil. The conversion writes the test as `false`, folds the branch and drops the other side, then converts again: `b` — which may be of another type, may fail, may have effects — is not part of the unit, because it is never run |
| the inference | follows the side that replaces a nil `a` only once `a` may be nil (it tracks which blocks a path can reach). Without that, a `b` of another type would decide the type of the variable the loop carries, although it never runs |
| a value that may be nil | (a missing key of a map) is a read that restarts: the interpreter evaluates `??` |
| `fir_coalesce.fg` | ints, floats, bools, map and list reads on the left; a right side that would divide by zero, or join a number with a text, never run; a right side of another type; missing keys; a function called with numbers, with nil and with a text |

**`math`, `int`, `float`: natives known by a fact.** `math.sqrt(x)` is, in `fir.core`,
what the program says: a method call on a name read from the environment
(`call.method @sqrt(%math, %x)`, `%math = global.get @math`). What that name is bound to is
not in the unit: it is a **fact the requester gives** (`Facts::natives`: `"math.sqrt"` is
the `sqrt` of `fogu:math`, `"int"` is the built-in), resolved as the JIT resolves a callee —
through a binding that cannot change, a native recognized by what it is (the address of its
function), a member of a module through the module's exports. A program that rebinds the
name, or passes its own `math`, gives no fact, and the unit is not taken.

| Native | `fir.num` | Fails |
| --- | --- | --- |
| `sqrt`, `abs` of a float | `f.sqrt`, `f.abs` | no |
| `abs` of an int | `i.abs` | the smallest int: overflow |
| `floor`, `ceil`, `trunc`, `round` of a float | `f.floor` / `f.ceil` / `f.trunc` / `f.round`, then `f.to_i` | NaN, infinity, out of the range of an int |
| the same of an int; `int` of an int; `float` of a float | nothing: the value itself | no |
| `int` of a float, of a bool | `f.to_i`, `b.to_i` | as above; no |
| `float` of an int | `i.to_f` | no |
| `min`, `max` of two ints | `i.min`, `i.max` | no |
| `lerp(x, y, t)` | `f.sub`, `f.mul`, `f.add` | no |
| `sin`, `cos`, `exp`, `log` … (23 functions of one float), `pow`, `atan2`, `hypot`, `log(x, b)` | `f.call1 @name`, `f.call2 @name`: the very function the JIT calls (`jit::math_addr`) | no |
| `random` | `f.random`: a visible effect (the generator moves) | no |

What may fail stops at the op with its frame state; a call in `fir.core` carries the
state, and of the ops it becomes only the one that may fail keeps it. `i.abs`, `i.min`,
`i.max` and `b.to_i` give ranges. `fir_math.fg`: every function against the interpreter's
result to the last bit of the float; rounding of halves; `min` and `abs` as indexes; a
float too large and a NaN as an int, and the smallest int in `abs`, each reported at its
line with what the iteration had done.

**Sized conversions** (`int8(x)` … `uint64(x)`, `byte`, `rune`, `float32`, `float64` and
their short names) are natives known by a fact like `int` and `float`.

| Conversion | `fir.num` | Fails |
| --- | --- | --- |
| to a sized integer, of an int | `i.conv @int8, %x`: the low bits, sign- or zero-extended (Go's rule) | `uint64` (`uint`) of a negative int |
| the same of a float, of a bool | `f.to_i.sat` (toward zero, no error) or `b.to_i`, then `i.conv` | as above |
| `int64` of an int, `float64` of a float | nothing: the value itself | no |
| `float32` | `f.f32`: the float rounded to 32 bits | no |
| `float64` of an int | `i.to_f` | no |

`i.conv` gives the range of its type (an index or a divisor made of `uint8(i)` needs no
check). `fir_sized_numbers.fg`: every conversion of ints, floats and bools; a 32-bit hash;
conversions as indexes and divisors; a negative int as `uint64`, after pushes.

**Type annotations** (`let x: int8 = …`, `fn f(x: int): float`).

| | |
| --- | --- |
| `fir.core` | `annot @label, %v`: the value under the annotation. What the label stands for — the type, whether it is a declaration, a parameter or a result, the name an error gives — is kept beside the unit's names (`Unit::side`). A `return` of a function with a declared result goes through one |
| what it asks of a number | decided as the JIT decides it (`jit::annotation_for`, which wraps the JIT's own `annotation_check`): **nothing** (`int` of an int, `float` of a float, a union or an optional a number satisfies) — the value itself; **a float** (an int declared `float`) — `i.to_f`; **a range** (a sized integer) — `i.range @label, %v`, one unsigned comparison, which stops with the interpreter's message (`type mismatch: variable 'v' is declared as int8, got int out of range (int8 is -128..127)`); **not decidable here** (an int for a `float` parameter or result, `float32`, a type that is not a number) — the unit is not taken |
| the reference evaluator | does not run `annot` (it has no access to the interpreter's check): annotations are tested inside `fogu` |
| `fir_annotations.fg` | declarations, parameters and results of functions FIR compiles on their own; declarations of every kind in a loop, an optional and a union; a value out of the range of its declared type after pushes; a parameter out of the range of its type |

An engines' difference found while writing that program, older than FIR and not touched: a
result out of the range of its declared type is reported by the interpreter at the **line
of the call**, by the JIT and the bytecode VM at the **line of the `return`**. The program
does not include that case; which line is right is a decision of the language.

**Natives with a typed entry** (`runtime::value::TypedNative`: `time.monotonic`,
`time.now`, the bit functions of `math`, C functions through `fogu:ffi`) are known by a
fact that carries the entry: `call.typed @name(args)`, with the entry, its types and
whether it may fail kept in `Unit::side`. Compiled code calls the entry directly, as the
JIT does; an int is converted where the entry takes a float. It is a visible effect of the
iteration (a clock moves, a C function does what it does); an entry that may fail is
followed by the runtime's check, and its error — with the line of the Fogu code a callback
ran, when there is one — stops the unit. `fir_typed_natives.fg`: the clock in loops, the
bit functions, C functions of ints and floats; `ffi_direct.fg` (the JIT's own program)
covers errno and an error raised inside a callback.

With this, stage 3 is done: what is left to the old JIT is calls between functions
(stage 4) and runs with a deadline (stage 5) — see `tests/fir_parity.txt`.

### 16.11 Calls between functions (stage 4)

Until here a unit was alone. A call makes units depend on each other, and has its own
contracts:

| Contract | What holds | How |
| --- | --- | --- |
| which function | the function the name held when the unit was compiled, and still holds | a name is resolved only through a binding that cannot change (a `fn`, a `const`: the runtime refuses to give it another value); a name that may change (`let f = fn …`), a local function, a function received as an argument are **not** resolved, and the unit is not taken. If the runtime ever redefines a global binding (the REPL, `fogu:vm`), its count of redefinitions changes and everything FIR compiled on that thread is forgotten (`runtime.rs`, `Session::epoch`), as the JIT forgets its own code |
| arguments | the same values, in order, of their own types | the callee is compiled **for the types of the arguments** (an int stays an int: `twice(3)` and `twice(1.5)` are two codes); nothing is converted at the call |
| result | the value and its type | the type is what the conversion of the callee infers — not guessed and retried |
| errors | the callee's message and line; the line of the call when it failed before its first statement (a parameter's annotation) | the callee stores its error; the caller checks after the call and leaves with it |
| state | the caller's variables and objects as they were at the call | in a loop the call is an op that may stop: it carries a frame state |
| effects | what the callee did, it did once | a call is a visible effect: no restart after it. A call without a frame state (in a loop's condition) could only restart: such a loop is declined |

**In the IR.** `fir.core` says what the program says: `call %f(args)`, `%f = global.get @f`.
That `@f` is a function of the program is a fact (`Known::Fn`); what its code is for given
argument types is **asked of the requester while the unit is converted**
(`num::Resolve`: function and argument types in, the name of its code and the type of its
result out). In `fir.num` the call is `call.fn @f(int, float)(args)`, and the name stands
for that code in `Unit::side` (`Side::Fn`), which the verifier checks the call against
(`call.signature`).

**In the runtime** (`runtime.rs`). One *session* per interpreter thread holds the code
generator and the functions compiled so far, by body and argument types. A function is
compiled once — whether the runtime asked for it (it became hot) or a unit that calls it
did — and its callers call that code directly; a body small enough is put where it is
called, by the JIT's own rule and budget (`jit::inline_into`). A function that cannot be
compiled makes its caller not compiled either: that is decided when the caller is
compiled, before anything runs — compiled code never enters the interpreter in the middle
of a call (the JIT does not either; it would be a new capability, not part of this
migration).

| Phase | What | State |
| --- | --- | --- |
| 1 | calls without recursion between functions FIR compiles, from functions and from loops; chains of calls | done |
| 2 | a function that calls itself (`call.self`, since step 1 of the prototype), called from another unit | done |
| 3 | functions that call each other in a cycle | done (below) |

**A cycle of calls** (`even_p` calls `odd_p`, which calls `even_p`). The type of each
function's result depends on the others', and a function cannot be converted before the
ones it calls have a type. The JIT guesses a result type and tries again; FIR does not
guess. When a function being compiled is asked for again from below, the cycle is compiled
as a whole at its outermost function (`runtime::cycle`), in three steps, so that nothing
is ever left half made:

1. **types** — the result of each function by inference alone (`num::results_of`), taking
   what is known so far of the others (nothing, at first: `Bot`), repeated until nothing
   changes. The paths that do not go through the cycle (`if n == 0 { return true }`) say
   enough; a cycle with no such path has no type and is not taken;
2. **units** — a name is declared for each function with its types (`Native::declare`),
   and every unit is converted, calling the others by those names. If one cannot be
   converted, or its result is not the type found in step 1, none is compiled — and
   nothing refers to the names, which are never given code;
3. **code** — each unit's code under its name (`Native::define`). A failure here (an
   internal one) would leave names without code: the session is thrown away.

What the cycle calls that is not compiled yet is compiled with it. `fir_calls_mutual.fg`:
two and three functions in a cycle, with a function outside it; the cycle entered from
each of its functions; one cycle with ints and with floats; an error inside the cycle, at
its line, after pushes of the caller; a cycle that goes too deep (the interpreter's error;
the line it gives depends on which function's frame reaches the limit, and is not
pinned); a cycle one function of which makes a text (none of it is compiled).

That program also showed that FIR did not compare an int with a float (`x < 1` with a
float `x`), which the JIT compiles: both are numbers, compared as floats, as the
interpreter does (`f.cmp.*` after `i.to_f`).

| Program | What it pins |
| --- | --- |
| `fir_calls.fg` | arguments in order, of each type; results of each type; one function with ints, floats and a text; a chain of calls with natives inside and a function that calls itself; a callee that prints and then divides by zero after 250 pushes of its caller; an error two calls deep, at its line; a parameter's annotation that fails, at the line of the call; a callee that makes a text and one that takes any number of arguments (the caller is not compiled); two functions that call each other |
| `fir_calls_identity.fg` | a `fn` name; a name that may change, given another function midway; one function under two names; a function given as an argument; a local function that hides a global one |

The forgetting on a redefinition is not exercised by a program of the suite: a script
cannot redefine a `fn` (E0102, E0103).

### 16.12 Deadlines (stage 5), and what was left

A run with a time limit (`fogu:vm` with `timeout`) cannot look at the clock from compiled
code. The runtime's watchdog raises the stack limit above any address when the time is
over, and the code compares the stack pointer with it. A function does that where it
starts (it always did: the stack check). In a run with a deadline every **turn of a loop**
does too:

| | |
| --- | --- |
| `fir.core` / `fir.num` | `cancel.point`, emitted at the start of each loop body when the unit is lowered for a run with a deadline (`ModuleContext::checked`). It may stop, so in a loop of a runtime unit it carries the frame state: the run is stopped with the loop's variables as they are |
| code | the comparison the JIT writes (`Gen::limit_check`); the error is the runtime's (`cancelled` when the watchdog fired) |
| the same function with and without a deadline | two codes: the session keys a function by its body, its argument types and whether it is checked, as the JIT's own keys do |

Three smaller things the parity list still held, closed with it:

- **a counter needs no overflow check even when its bound is not known.** `c < h` alone
  says `c` is not the largest int, so `c + 1` fits (`ranges.rs`: a comparison with a value
  of unknown range still gives a fact). Before, a `for` whose bounds were not small kept a
  checked `c + 1` in its step, which made a loop with an effect in its body be declined;
- **`xs.push(a, b, c)`** is one push per value, in order;
- **a function reads the numbers of the outside that cannot change as constants**
  (`const LIMIT = 50` at module level), as a loop already did;
- **a loop that never ends** (`while true`, stopped by its deadline or an error) hands
  nothing back: its results have the types of the variables it would hand back. A function
  that never returns is typed as an int, as the JIT takes it.

### 16.13 The stages of the migration

The work for 0.8.8 is done when one understanding of the language feeds the engines: FIR
takes everything the JIT compiles, and the part of `jit.rs` that walks the AST is removed.

| Stage | What | State |
| --- | --- | --- |
| functions of numbers | lowering, facts, code, the hook | done (§16.1) |
| 1. loops | `while`, `for a..b` over number slots | done (§16.3) |
| 2. dynamic structures | lists of numbers: done (§16.4); errors after an effect (frame states, contract 1) and identity of objects (contract 2): done (§16.5); texts and maps: done (§16.6); list and map literals as values: done (§16.7); sized lists: done (§16.8). Not needed for parity: `xs[i] = v` and lists of texts read by index (the JIT compiles neither) | done |
| 3. more of the language | bit operators, `match`, `??`, `math`, `int` / `float`, sized conversions, annotations, typed natives (§16.10) | done |
| 4. calls | between different compiled functions, a function that calls itself, functions that call each other in a cycle (§16.11) | done |
| 5. deadlines | the checks of a run with a time limit (`fogu:vm`): `cancel.point` (§16.12) | done |
| 6. consolidation | FIR the default; the AST front of `jit.rs` removed; everything validated again (§16.14) | done |

**Nothing the JIT supports may disappear silently.** Before stage 6, for every program of
`tests/spec`, `bench/` and `examples/`, what `--jit-debug` reports as compiled without FIR
must be compiled with FIR too (by FIR or, until then, by the JIT behind it); the comparison
is a test, not an impression: §16.9.

### 16.14 Consolidation (stage 6): the JIT has one compiler

Done on 2026-12-03, in this order, each step verified before the next:

1. **every unit the suite builds is verified** (`FOGU_FIR_CHECK=1` in the suite's run, §16.9);
2. **FIR the default**, the old compiler one environment variable away (`FOGU_FIR=0`), and
   the two compared: FIR compiles a unit in the time the old compiler took (about 1 ms for
   the loop of `bench/mandel.fg` in both — `FOGU_FIR_TIMES=1` prints where the time goes:
   lowering 0.05 ms, passes and facts 0.11 ms, `fir.num` 0.06 ms, Cranelift 0.54 ms);
3. **the old compiler removed.** `jit.rs` lost its code generator from the AST (`Gen`, 2,150
   lines), the specialization by guessed result types with its provisional entries, its own
   Cranelift module, its thunks and its inlining table: 5,252 lines → about 2,400. What it
   keeps is the runtime's side of compiled code — the context errors are reported through,
   the helpers (lists, maps, texts, `math`), how a loop's variables go to slots and back,
   the caches by key, the deadline watchdog — and the rules FIR shares with it
   (`annotation_for`, `inline_into`, `order_branches`, `div_magic`). `FOGU_FIR=0` and the
   parity file went with it: there is nothing left to compare with. The spec suite runs
   each program three times again (no JIT, JIT, bytecode VM), the JIT's run with the
   verifier on.

So the redundancy this note set out to remove (fir.md, the governing principle) is removed
for the JIT: the language is read from the AST once, by `lower.rs`; the JIT reads FIR.

### 16.15 What it does not do yet

- **The other engines still read the AST**: the bytecode VM, the resolver, the escape
  analysis, the microcontroller back end. FIR was written for them too (fir.md §11); none is
  migrated.
- **`fir.core` is not compiled**: closures, `?`, `defer`, tuples, values of unknown type
  stay in the interpreter, as they did with the old JIT.
- **Compiled code does not call the interpreter**: a function that cannot be compiled makes
  its callers not compiled (§16.11).
