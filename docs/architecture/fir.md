# FIR: the Fogu intermediate representation

| | |
| --- | --- |
| **Purpose** | Control the representation of the language and feed the engines |
| **Kind of change** | Architectural (a new fundamental between the parser and the engines) |
| **Status** | Step 1 done (2026-12-03): the JIT compiles from FIR, and its own compiler from the AST is removed (`jit.rs`: 5,252 → about 2,400 lines — what is left is the runtime's side: the context, the helpers, the slots of a loop, the caches, the deadline watchdog). The report of how it got there, stage by stage, is [fir-prototype.md](fir-prototype.md) §16. The bytecode VM and the other engines still read the AST: the next steps of §11 |
| **Written** | 2026-12-01, revised after three reviews the same day |

Three conditions hold through every step:

1. **The interpreter stays the semantic reference.**
2. **FIR is built only when needed**: start-up pays nothing.
3. **No engine counts as migrated** until it shows the same behaviour and no relevant
   regression.

**The governing principle: FIR removes redundancy; it is not one more layer.** FIR
centralizes the representation and the analyses the engines have in common, so that each
responsibility exists in one place — unless a duplication is technically justified and
measured. A structure, analysis or transformation that FIR adds must show that it replaces
or centralizes work that exists today; if it only adds one more representation, it is not
doing its job. Where something is already centralized well (the parser, the resolver, the
interpreter's own arithmetic), FIR reuses it instead of rebuilding it. Success is measured
by less duplicated code, less repeated work between engines, fewer competing representations
— with no relevant regression of speed or behaviour.

The scope of this note is fixed. What remains open (the exact op set, the encoding, the
text grammar) belongs to the technical specification of the prototype:
[fir-prototype.md](fir-prototype.md).

Before it enters, FIR needs what the engineering principles ask of an architectural
change ([engineering-principles.md](engineering-principles.md)): this note, measurements
before and after, the compatibility impact and the full suite.

The design learns from two Rust projects, **Pliron** (an MLIR-like compiler framework) and
**CubeCL** (a compiler whose kernels are built at run time), but **neither becomes a
dependency**. Their ideas are redesigned for Fogu's constraints: no new non-Rust
dependencies in `lang/`, no performance regression, fast start-up, no garbage collector,
the interpreter as the semantic reference.

## 1. The problem

Every engine learns the language directly from the AST (`runtime/ast.rs`):

| Consumer of the AST | What it does | Size |
| --- | --- | --- |
| `resolver.rs` | names, types, `?`, `match`, warnings | 1,926 lines |
| `escape.rs` | which containers stay local (memory scopes) | 1,784 lines |
| `interpreter.rs` | runs it: **the semantic reference** | 4,051 lines |
| `jit.rs` | Cranelift code for the numeric subset, directly from the AST | 4,951 lines |
| `vm/compiler.rs` | AST → register bytecode (`Proto`), opt-in | 823 lines |
| `libs/mcu/tool` | a Fogu subset → `no_std` Rust firmware | 13,462 lines (whole tool) |

Consequences:

- **N places per construct.** A new construct must be taught to `jit.rs` (bail,
  `expr_name`, `stmt_name`, `collect_names`), `resolver.rs`, the VM compiler, `escape.rs`
  and the `mcu` compiler. A missed one breaks a build: adding `defer` and
  `Stmt::Let::scoped` in 0.8.7 stopped `libs/mcu/tool` from compiling until it was patched
  by hand (2026-11-30).
- **Repeated analyses.** Types are inferred by the resolver, again by the JIT from argument
  specializations, again by `mcu`; `escape.rs` builds its own view of where values flow.
- **Engines that drift.** The VM and the JIT lower the AST each their own way;
  `docs/bytecode.md` already plans "the JIT compiles from bytecode" (Phase 5) to stop it.

## 2. The decision proposed

A representation that **Fogu controls**, between the AST and the engines that compile.
Engines stop learning the language from the AST; they consume FIR. Fogu then grows not
only by adding engines, each with its own copy of the language, but by building shared
infrastructure on which a new engine costs less.

The gain is not fewer lines: it is **fewer places where the semantics of the language can
be implemented wrongly**. Once FIR is consolidated, a new back end does not learn the whole
language; it understands the dialects it supports and implements their conversions.

The path of a new construct of the language becomes:

1. the parser and the lowering AST → `fir.core`;
2. its representation in `fir.core`;
3. its properties and effects (§5);
4. the verifier accepts it (§6);
5. each engine compiles it or rejects it by name — the JIT and the VM hand the function
   back to the interpreter, `mcu` reports it with its line.

This does not make an engine simple to write; it reduces how much of the language each
engine has to reproduce.

```text
          source ─▶ parser ─▶ AST ─────────────────▶ interpreter (the reference; unchanged)
                               │
               only when an engine asks for a function
                               ▼
                           fir.core      the language: calls, closures, errors as values, ?, defer, tasks
              ┌────────────────┼──────────────────┬──────────────────┐
              ▼                ▼                  ▼                  ▼
         bytecode VM       fir.num            analyses            fir.mcu
                           numbers, loops,    types, escape,      the firmware subset
                           speculation        effects, deopt           │
                               │                                       ▼
                          Cranelift JIT                          no_std Rust
```

### A contract between the language and its back ends

FIR represents what Fogu means, not what one code generator needs: it is not a copy of
Cranelift's IR, nor of LLVM's. That keeps Fogu free to choose how and where it runs — the
Cranelift JIT today, the bytecode VM, the `mcu` compiler, and any back end later — each
translating the same FIR to its own model. A new back end is then a translator from the
dialects it supports, not a new reading of the language. (This note adds no back end, and
the rule that `lang/` takes no non-Rust dependency stands.)

It serves the five pillars of Fogu rather than changing its identity:

| Pillar | What FIR contributes |
| --- | --- |
| Easy | engines stop reinventing the reading of the language |
| Fast | analyses and preparation done once, not per engine |
| Safe | a verifiable representation, explicit contracts between stages |
| Predictable | every engine receives the same representation of the same semantics |
| Efficient | analyses, structures and transformations reused |

FIR stays as simple as it can be while representing Fogu correctly: no generality that no
engine needs.

### Responsibilities: the AST stays the language as written

FIR does not replace the AST; it is the representation the engines receive. Diagnostics
about the code the programmer wrote stay on the AST, where they can be explained in
Fogu's own terms:

| Component | Responsibility |
| --- | --- |
| **AST + resolver** | diagnostics about the written code: names, declarations, scopes, types, language constructs (`fogu check`, the errors before a program runs) |
| **FIR** | structural validity of what the engines receive: SSA, dominance, effects, consistency of each transformation |
| **Engines** | what each one supports and its execution limits: an op it cannot compile is handed back to the interpreter (JIT, VM) or reported with its line (`mcu`) |

`fogu check` keeps running the resolver on the AST. It may add FIR checks where they
help (`--ir`, `--escape`), but a user never receives a diagnostic about an internal
representation when the problem can be explained in the language itself. If FIR later
concentrates analyses that several engines share, a responsibility may move to it
gradually; the AST stays available for diagnostics with syntactic context. This keeps
FIR from becoming a second AST.

## 3. What is learned, and what is not taken

### From Pliron: how a compiler is organized

| Pliron | Kept in FIR |
| --- | --- |
| one SSA IR split into **dialects**, passes and rewrites over any mix | yes: `fir.core`, `fir.num`, `fir.mcu` |
| behaviour through **interfaces** (pure, terminator, effects, foldable) | yes, as functions over op kinds (§5) |
| **verification** as part of the IR, at each pass boundary | yes (§6) |
| passes, cached analyses, **dialect conversion** that fails on an op it cannot lower | yes: lowering `fir.core` → `fir.num` / `fir.mcu` |
| a **text form** for tests and debugging | yes: `fogu check --ir` |
| an arena with `Ptr` handles, `RefCell` per entity, intrusive linked lists, uniqued types, an open op registry | **no**: they pay for long-lived, freely edited IR; FIR lives for one compilation of one function (§4) |

### From CubeCL: compiling on demand

| CubeCL | Kept in FIR |
| --- | --- |
| IR is **built when the code is about to run**, not ahead of time | yes: FIR is built only for functions an engine asks for (§7) |
| **constant values create variants** instead of branches | as a later idea for the JIT: a variant per constant argument, only with a benchmark that gains (§10) |
| compiled variants **cached** | the JIT already caches per argument types; FIR adds a stable hash per function to key it |

## 4. Layout: short-lived, per function, contiguous

| Choice | FIR | Why |
| --- | --- | --- |
| Operations | one `Vec<Op>` per function, referred to by `u32` index | contiguous, no per-entity allocation, freed in one drop |
| Values | a separate **value table** (§5), `u32` indices | results, block arguments, parameters and captures are different things |
| Blocks | ranges of the op vector; block arguments in place of φ | in-order, cache-friendly walks |
| Mutation | `&mut Func`, one owner | no `RefCell`, no borrow checks at run time |
| Editing | passes **rebuild** into a new vector (worklist rewrite) | simpler; each pass leaves a compacted function |
| Op kinds | one `enum` per dialect, `match` dispatch | no indirection; the compiler checks every case |
| Types | a small `Copy` enum (int, float, bool, sized, list-of, tuple, opaque) | nothing to intern |
| Source positions | a side table indexed by op (§6) | the op record stays small |

**A hypothesis to measure, not a rule.** For `fir.num`, an op record of 16 bytes on
average (kind, result type, two inline operands; more operands in a side vector).
`fir.core` is not forced into that size: closures, captures, tasks and ops with several
results get the representation they need. A slightly larger layout is better if it saves
passes, allocations or complexity.

The budget covers **the whole FIR function**, not only `Op`: a small op record can hide a
heavy value table. The prototype measures each part separately:

| Metric | What it shows |
| --- | --- |
| bytes per op (average and distribution, per dialect) | how compact the op records are |
| bytes per value | the cost of the value table |
| bytes per function (ops, values, blocks, side tables) | the real memory of FIR |
| time AST → FIR | the cost of building it |
| time of each pass | the cost of analysis and transformation |
| time FIR → Cranelift, and the speed of the compiled code | the cost of code generation, and that nothing is lost |

## 5. Values and effects

### Values are not op indices

Each value has its own identity, independent of where it is stored:

| Field | Meaning |
| --- | --- |
| id | unique within the function (`%n`) |
| type | the value's FIR type |
| origin | op result, block argument, function parameter or captured value |
| producer | the op that defines it, for an op result |
| index | which result of the producer, which argument of the block, parameter or capture |
| uses | kept in a side table only when a pass needs them |

| Origin | Example in Fogu |
| --- | --- |
| op result *n* | `const v, err = f()`: the call has one result (a tuple, as the interpreter returns one value); `unpack` gives two (the value and the error) |
| block argument *n* | the variables a loop carries between iterations; the merge of `if` branches |
| function parameter *n* | `fn f(a, b)` |
| captured value *n* | a closure's upvalue; a method's `this` |

The results of an op are **references to that op's results** in the value table, not new
ops: nothing is added to extract them. Which ops have several results follows the
interpreter: a call returns one value (`return a, b` is one tuple), and `const v, err = f()`
destructures it with `unpack`, an op with the semantics of `destructure`:

```text
%3 = call %f()             // one result: the tuple
%4, %5 = unpack %3, 2      // one op, two results: the value (%4) and the error (%5)
```

The implementation may reserve consecutive entries for the results of one op; that is a
layout choice, not part of the model — nothing may rely on it.

### Every op declares its effects, and on what

An effect is not an absolute barrier: two reads of different containers may be
reordered, and two writes to different containers are independent. So an effect names
the **resource** it touches:

| Effect | Extra information | Examples | What a pass may do |
| --- | --- | --- | --- |
| pure | — | arithmetic, comparisons, building a tuple | remove if unused; move freely |
| read | the region or resource read | `xs[i]`, `m[k]`, a field | reorder with anything that does not write the same region |
| write | the region or resource changed | `xs.push`, `m[k] = v`, a field store | never remove; keep the order with reads and writes of the same region |
| allocation | the kind, and whether it can fail | building a list, map, closure | remove only if unused and it cannot fail |
| may fail | the failure condition and what is observable (the error message, the line) | checked arithmetic, `?`, a type guard, a deopt point | never remove; never move before an effect it must follow |
| synchronization | the domain (a channel, the scheduler, a worker) | channel send/receive, `fg`, `await` | never remove; nothing of the same domain moves across it |
| I/O | the external resource (a file, a socket, the console) | `print`, a native call | never remove; keep the order with other I/O |

Effects are checked twice: each op's declared effects must match its kind, and **a pass
must not change the order of two ops whose effects conflict** (a write and a read or write
of the same region, two ops of the same synchronization domain or the same I/O resource).
In debug builds and tests, the verifier compares the order of conflicting pairs before and
after each pass.

The prototype may use coarse regions — one per container value, plus "unknown" for
anything that may alias — with no alias analysis. The structure must not prevent a finer
analysis later. An unknown native call is I/O on an unknown resource, and reads and writes
"unknown".

**`defer` is not an effect.** Registering a deferred action is a construct of the
language (FIR records *what* runs and *when*: at every exit of the function, last
registered first); the action itself, when it runs, has the effects of its own ops. FIR
keeps the two apart.

The same information answers "is this op a terminator", "can it be folded", "can it
deoptimize" — Pliron's interfaces, as functions over op kinds.

## 6. What FIR guarantees

- **A complete verifier.** Dominance shows a definition is available before a use; it is
  not enough. The verifier checks, introduced step by step but defined from the start:

  | Check | |
  | --- | --- |
  | single definition | every value has exactly one definition |
  | dominance | every use of a value is dominated by its definition |
  | uses across blocks | a value defined in one block may be used in another only if its definition dominates that block; a value that flows around a loop or into a merge goes through a block argument, never directly |
  | existing values | no use of a value that does not exist in the function |
  | reachable blocks | every block is reachable from the entry; the verifier detects and rejects an unreachable block, it never removes one — a defined clean-up pass does, before the next verification |
  | terminators | every block ends with exactly one valid terminator, and has none before its end |
  | branch targets | every target of a branch exists |
  | block arguments | a branch passes as many arguments as the target block declares, of the declared types |
  | results | every op has the number and types of results its kind declares |
  | returns | every return matches the function's signature (including several results) |
  | effects | each op's declared effects match its kind; a pass keeps the order of conflicting effects (§5) |
  | source positions | every op has a file, line and column |
- **Source positions.** Every op keeps its file, line and column. Errors raised by any
  engine compiled from FIR point to the original Fogu source with the **same message** as
  the interpreter — today's rule for the JIT, extended to every FIR consumer.
- **Verification** between passes in debug builds and in the test suite; off in release
  builds.
- **A text form.** `fogu check --ir file.fg` prints each function's FIR, as `--escape`
  prints the escape analysis; the spec suite can pin it.

## 7. When it is built

Never at start-up. A function enters FIR only when an engine wants it: the JIT after its
call or loop threshold (as today), the VM when it compiles, `fogu mcu build`, `fogu check
--escape` / `--ir`. A cold function never pays for it, so start-up (2.6 ms for a small
script) is untouched.

## 8. Dialects

| Dialect | Responsibility |
| --- | --- |
| `fir.core` | the semantics of the language; every desugaring happens here, once: default parameters, annotations, `defer`, `?`, `c ? a : b`, `const v, err = f()` |
| `fir.num` | numeric operations for the JIT: int, float, bool, sized numbers, loops, the list/map speculation with its deoptimization points as explicit ops |
| `fir.mcu` | the firmware subset: pins, peripherals, what fits a microcontroller |

Engines share one representation **without each supporting every op**: an engine accepts
the dialects it compiles, and a conversion that meets an op it cannot lower rejects it by
name, with its line. A new dialect is added only when an engine needs it.

## 9. What it fixes

| Today | With FIR |
| --- | --- |
| a construct is taught to 5–6 AST walkers | lowered once, AST → `fir.core`; the engines accept it or reject it by name |
| the JIT and the VM lower the AST each their own way | both start from FIR (the goal of Phase 5) |
| types inferred again by the JIT and by `mcu`, each its own way | one type pass on FIR that the engines read (the resolver keeps its own, on the AST, for diagnostics) |
| the escape analysis walks the AST | a pass over SSA, where "where does this value go" is the use list |
| JIT deopt points implicit in code generation | explicit ops with declared effects, verified, visible in `--ir` |
| `mcu`'s subset checks spread over its compiler | a legality check in the `fir.core` → `fir.mcu` conversion |

### The five questions

1. **Execution model**: unchanged; FIR is a compilation step and the interpreter stays the
   reference.
2. **Isolation and efficiency**: per worker, per function, only for hot code.
3. **Performance**: to prove; building FIR is work before Cranelift and must stay within the
   budget of §11, with no `bench/` program slower.
4. **Complexity**: large, justified only because it **removes** per-engine AST walks;
   `jit.rs` must shrink.
5. **Identity**: an implementation detail, like Cranelift.

## 10. Later, only with evidence

- **Variants per constant argument in the JIT**: a function called again and again with the
  same loop bound or flag gets a variant with it folded in — only with a `bench/` program
  that gains from it.
- **Libraries that build their own IR** (`libs/fpga` builds a hardware description when its
  code runs): once FIR has a verifier and a text form, the same discipline — verify after
  each step, print for tests — is documented for them.
- **Native executables ahead of time.** Cranelift can write object files as well as JIT
  code, so `fir.num` — and later more of FIR — could be compiled when `fogu build` runs
  instead of when the program runs.

  What `fogu build --compile` does **today** (`src/toolkit/build.rs`): it copies the Fogu
  runtime executable and appends a *bundle* — the program's sources as text, the packages it
  uses and its embedded files. When the executable starts, it finds the bundle and runs the
  entry file with the interpreter and the JIT, exactly as `fogu file.fg` would. So it is a
  self-contained executable, but not a compiled program: no machine code of the program is
  produced at build time.

  What compiling FIR ahead of time would and would not change:

  | | Today (`fogu build --compile`) | With FIR compiled ahead of time |
  | --- | --- | --- |
  | Fogu installed on the user's machine | not needed: the executable carries the runtime | not needed |
  | The interpreter inside the executable | yes: it runs the program | only for what FIR does not cover yet |
  | The runtime inside the executable (values, scheduler, I/O, the standard library) | yes | yes: compiled code calls it for everything that is not plain numbers |
  | Hot numeric code | compiled by the JIT while the program runs | already native at start: no warm-up, no JIT in the executable |

  So the gain is start-up and size for programs that are mostly covered, not the removal of
  the runtime. It needs FIR to cover far more than the numeric subset, a stable calling
  convention between compiled code and the runtime, and an object writer and a linker step in
  `fogu build` (a new pure-Rust dependency, to be measured like any other). It comes after
  step 1, with its own design note.

## 11. Plan

Nothing before the stabilization phase ends. Each step has an exit condition; failing it
stops the work, and what was tried is written in `docs/analysis.md`.

| Step | Work | Exit condition |
| --- | --- | --- |
| 0. Prototype | `fir.core` + `fir.num` for the functions of `bench/fib`, `loop`, `mandel` and a function with a closure, a tuple return and `?`: lower, verify (dominance, effects), print, measure (§4) | building FIR ≤ 20% of today's JIT compile time for those functions; the 16-byte hypothesis for `fir.num` confirmed or a measured layout chosen instead; captures, multiple results, error propagation, block arguments with control flow, and source positions represented **as FIR, not as opaque ops** that carry an AST fragment along (otherwise the prototype only moves the AST into another structure); the verifier of §6 passes; no new dependency |
| 1. JIT from FIR | the JIT compiles `fir.num` instead of the AST, for its whole current subset | every `tests/spec` file gives the same output and the same error messages on the three engines `tests/spec.rs` already runs — the tree-walking interpreter without the JIT, with the JIT (low thresholds, to force compilation) and the bytecode VM (`--engine=vm`); no `bench/` program slower than the previous release (`bench/cmp.py`), measured as the **total** cost of a function that goes through the JIT — building FIR + passes + Cranelift + running it — so that faster compiled code does not hide a slower start for functions run only a few times; `jit.rs` smaller than before |
| 2. `mcu` from FIR | `libs/mcu/tool` lowers from `fir.mcu` | its 87 tool tests and 47 simulator tests pass; a new language construct needs no change in the tool to be rejected cleanly |
| 3. Passes and the VM | the engines' type inference and the escape analysis as FIR passes; the VM compiles from FIR; the resolver stays on the AST | `tests/stress/scopes_diff.py` clean; `fogu check` output unchanged |

## 12. Open questions

1. Is 16 bytes per op enough for `fir.core` (closures, captures, tasks), or does it need a
   wider layout than `fir.num`?
2. Can the JIT's deoptimization (restore an iteration and hand it back to the interpreter)
   be expressed as FIR ops without losing Cranelift's loop optimizations (the "leave
   through the first target" rule of `CLAUDE.md`)?
3. Should the bytecode VM compile from FIR, or stay a direct AST compiler until it runs
   every construct?
4. Which analyses, once on FIR, are worth sharing with the resolver later — and how is a
   finding then reported in terms of the written code?

## Left to the technical specification of the prototype

Not part of this note's scope; recorded so the specification starts from them:

| Area | What to specify | Importance |
| --- | --- | --- |
| Effects | comparing the order of conflicting effects does not prove a pass keeps the semantics: each transformation must also keep data dependences, the conditions under which an op runs and how many times it runs — through the SSA and control-flow rules and a contract per pass | high |
| Blocks | the formal policy for unreachable blocks: which pass may create them, which removes them | medium |
| Diagnostics | tests that the error messages stay the interpreter's when the error comes after a FIR transformation, from a deoptimization, or while a deferred action runs | high |

## Sources (read 2026-12-01)

- Pliron: <https://github.com/pliron-org/pliron> (README, `Cargo.toml`, wiki:
  Introduction, Comparison, Interfaces, Declarative Syntax), docs.rs `pliron` 0.20.0 and
  `pliron-derive`.
- CubeCL: <https://github.com/tracel-ai/cubecl> (README), the CubeCL book
  (<https://burn.dev/books/cubecl/>, comptime chapter), docs.rs `cubecl-ir` 0.11.4.
- Fogu: `docs/jit.md`, `docs/bytecode.md`, `docs/architecture/engineering-principles.md`,
  `docs/architecture/memory-scopes.md`, `libs/mcu/tool/src/compiler.rs`.
