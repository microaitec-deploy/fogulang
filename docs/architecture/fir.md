# FIR: the Fogu intermediate representation

| | |
| --- | --- |
| **Purpose** | Control the representation of the language and feed the engines |
| **Kind of change** | Architectural (a new fundamental between the parser and the engines) |
| **Status** | Proposal: no decision, no code until the stabilization phase ends |
| **Written** | 2026-12-01, revised after review the same day |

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
average (kind, result type, two inline operands; more operands in a side vector), plus one
value-table entry per value. `fir.core` is not forced into that size: closures, captures,
tasks and ops with several results get the representation they need. A slightly larger
layout is better if it saves passes, allocations or complexity. The prototype measures:

- the average size of an op and the distribution of sizes, per dialect;
- the total memory per function;
- the cost of the conversion AST → FIR;
- the time to build FIR and to run each pass;
- the effect on the JIT's compile time and on the speed of the compiled code.

## 5. Values and effects

### Values are not op indices

| Value kind | Example in Fogu |
| --- | --- |
| op result *n* | `const v, err = f()`: one call, two results (the value and the error) |
| block argument *n* | the variables a loop carries between iterations; the merge of `if` branches |
| function parameter *n* | `fn f(a, b)` |
| captured value *n* | a closure's upvalue; a method's `this` |

An op with several results (a call returning a tuple, `?` producing a value and a
propagation edge) owns several consecutive entries.

### Every op declares its effects

| Effect | Examples | May a pass remove or reorder it? |
| --- | --- | --- |
| pure | arithmetic, comparisons, building a tuple | removed if unused; moved freely |
| read | `xs[i]`, `m[k]`, a field | not across a write to the same container |
| write | `xs.push`, `m[k] = v`, a field store | never removed; order kept |
| may fail | checked arithmetic, `?`, a type guard, a deopt point | never removed (it reports an error) |
| I/O | `print`, a native call | never removed or reordered |
| synchronization | channel send/receive, `fg`, `await`, `defer` boundaries | never removed; nothing moves across it |
| allocation | building a list, map, closure | removed only if unused and its constructor cannot fail |

Unknown native calls are I/O by default. The same information answers "is this op a
terminator", "can it be folded", "can it deoptimize" — Pliron's interfaces, as functions
over op kinds.

## 6. What FIR guarantees

- **SSA dominance.** Every use of a value is dominated by its definition; the verifier
  computes dominators per function and checks each use, including in loop blocks and after
  merges.
- **Effects respected** by every pass, as in §5.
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

## 11. Plan

Nothing before the stabilization phase ends. Each step has an exit condition; failing it
stops the work, and what was tried is written in `docs/analysis.md`.

| Step | Work | Exit condition |
| --- | --- | --- |
| 0. Prototype | `fir.core` + `fir.num` for the functions of `bench/fib`, `loop`, `mandel` and a function with a closure, a tuple return and `?`: lower, verify (dominance, effects), print, measure (§4) | building FIR ≤ 20% of today's JIT compile time for those functions; the 16-byte hypothesis for `fir.num` confirmed or a measured layout chosen instead; multiple results, block arguments and captures represented; every op carries file, line and column; no new dependency |
| 1. JIT from FIR | the JIT compiles `fir.num` instead of the AST, for its whole current subset | every `tests/spec` file gives the same output and the same error messages on the three engines; no `bench/` program slower than the previous release (`bench/cmp.py`); `jit.rs` smaller than before |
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

## Sources (read 2026-12-01)

- Pliron: <https://github.com/pliron-org/pliron> (README, `Cargo.toml`, wiki:
  Introduction, Comparison, Interfaces, Declarative Syntax), docs.rs `pliron` 0.20.0 and
  `pliron-derive`.
- CubeCL: <https://github.com/tracel-ai/cubecl> (README), the CubeCL book
  (<https://burn.dev/books/cubecl/>, comptime chapter), docs.rs `cubecl-ir` 0.11.4.
- Fogu: `docs/jit.md`, `docs/bytecode.md`, `docs/architecture/engineering-principles.md`,
  `docs/architecture/memory-scopes.md`, `libs/mcu/tool/src/compiler.rs`.
