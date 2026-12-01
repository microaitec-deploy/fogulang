# FIR and Fogu GPU: lessons from CubeCL and Pliron

Status: **study, no decision, no code** until the stabilization phase ends. Written
2026-12-01, revised the same day after review. Each part below would need its own design
note, measurements and the full suite before it enters
([engineering-principles.md](engineering-principles.md)).

**Neither CubeCL nor Pliron becomes a dependency of Fogu.** This note reads their
architecture and redesigns what is worth keeping for Fogu's constraints: no new non-Rust
dependencies in `lang/`, no performance regression, fast start-up, no garbage collector,
the interpreter as the semantic reference.

## Summary

Two independent lines of work come out of the study:

| | **FIR — compiler infrastructure** | **Fogu GPU — a hardware capability** |
| --- | --- | --- |
| What | a Fogu intermediate representation between the AST and the engines | a Fogu subset compiled to GPU kernels by Fogu's own code generator |
| Learned from | Pliron: one SSA IR, dialects, verification, passes | CubeCL: IR built at run time, variants from constant values, kernel cache, autotune, one device API |
| Where | `lang/` (`fogu-core`) | a library (`libs/gpu`); nothing in `lang/` |
| Priority | **architectural priority**: it removes duplication | **independent research**: it adds a capability |

The change of perspective is the point of FIR: today every engine learns the language
directly from the AST; with FIR there is one representation Fogu controls, which engines
consume. Fogu stops growing only by adding engines, each with its own copy of the
language, and starts building shared infrastructure on which new engines cost less.

Evidence that this is needed: the resolver, the escape analysis, the interpreter, the
Cranelift JIT, the bytecode VM and the `mcu` compiler each walk the AST on their own.
Adding `defer` and `Stmt::Let::scoped` in 0.8.7 stopped `libs/mcu/tool` from compiling
until it was patched by hand (2026-11-30).

## 1. What the two projects teach

Read on 2026-12-01 (sources at the end). Only what bears on Fogu is kept.

### Pliron: how a compiler is organized

- **One IR, many dialects.** An operation has operands, results, attributes and regions;
  regions hold blocks, blocks hold operations; values are SSA with use–def chains. A
  dialect groups the ops, types and attributes of one domain, and passes and rewrites work
  on any mix of them.
- **Behaviour through interfaces** (pure, terminator, side effects, foldable), each with a
  verifier.
- **Verification is part of the IR**: invalid IR is caught at the pass that produced it.
- **Passes, cached analyses, rewrites and dialect conversion** (lowering one dialect into
  another, failing on an op that cannot be lowered).
- **A text form** for tests and debugging.
- Its general choices (an arena with `Ptr` handles, `RefCell` per entity, intrusive linked
  lists, uniqued types) pay for long-lived, freely edited IR. Fogu's case is different.

### CubeCL: how a subset is compiled for many devices

- **Code that builds IR when it runs**: a `#[cube]` function is rewritten into a function
  that builds the kernel's IR when called, on the device that will run it.
- **Constant values create variants**: a `#[comptime]` argument is fixed when the kernel is
  generated; a branch on it gives separate kernels, a loop on it can be unrolled; only the
  variants launched are generated.
- **A kernel cache and autotune**: compiled kernels are kept between runs; small timed runs
  pick a kernel and configuration, remembered per device.
- **One execution model, named once**: unit → plane → cube → hypercube; plane width 1 on the
  CPU.
- **One device API**: a client reaches a device, a handle names memory on it, each backend
  implements a server.
- **A CPU backend**, so kernels run in tests without a GPU.

## 2. Where Fogu stands

| Consumer of the AST | What it does | Size |
| --- | --- | --- |
| `resolver.rs` | names, types, `?`, `match`, warnings | 1,926 lines |
| `escape.rs` | which containers stay local (memory scopes) | 1,784 lines |
| `interpreter.rs` | runs it: **the semantic reference** | 4,051 lines |
| `jit.rs` | Cranelift code for the numeric subset, directly from the AST | 4,951 lines |
| `vm/compiler.rs` | AST → register bytecode (`Proto`), opt-in | 823 lines |
| `libs/mcu/tool` | a Fogu subset → `no_std` Rust firmware | 13,462 lines (whole tool) |
| `libs/fpga` | a Fogu library whose calls build a hardware description, then simulate it or write Verilog | Fogu code |

- **N places per construct**: `jit.rs` (bail, `expr_name`, `stmt_name`, `collect_names`),
  `resolver.rs`, the VM compiler, `escape.rs`, the `mcu` compiler.
- **Repeated analyses**: types are inferred by the resolver, again by the JIT, again by
  `mcu`; `escape.rs` builds its own view of where values flow.
- **Engines that drift**: the VM and the JIT lower the AST each their own way;
  `docs/bytecode.md` already plans "the JIT compiles from bytecode" (Phase 5) to stop it.
- **No GPU**: the `gpu` library is stopped work; `datascience` arrays hold `float64` only.
- `libs/fpga` already uses CubeCL's central idea — code that builds IR when it runs — in
  Fogu itself.

## 3. FIR: the Fogu intermediate representation

### 3.1 Where it sits

```text
          source ─▶ parser ─▶ AST ─────────────────▶ interpreter (the reference; unchanged)
                               │
               only when an engine asks for a function
                               ▼
                           fir.core      the language: calls, closures, errors as values, ?, defer, tasks
              ┌────────────────┼──────────────────┬────────────────────┐
              ▼                ▼                  ▼                    ▼
         bytecode VM       fir.num            analyses            fir.mcu / fir.gpu
                           numbers, loops,    types, escape,      subsets with their
                           speculation        effects, deopt      own legality rules
                               │                                       │
                          Cranelift JIT                     no_std Rust / WGSL, SPIR-V
```

| Dialect | Responsibility |
| --- | --- |
| `fir.core` | the semantics of the language; every desugaring happens here, once (default parameters, annotations, `defer`, `?`, `c ? a : b`, `const v, err = f()`) |
| `fir.num` | numeric operations for the JIT: int, float, bool, sized numbers, loops, the list/map speculation with its deoptimization points as explicit ops |
| `fir.mcu` | the firmware subset: pins, peripherals, what fits a microcontroller |
| `fir.gpu` | parallel execution on a GPU: positions, workgroups, memory spaces, barriers |

Engines share one representation **without each having to support every op**: an engine
accepts the dialects it compiles, and a conversion that meets an op it cannot lower
rejects it by name, with its line.

### 3.2 Layout: short-lived, per function, contiguous

FIR lives for one compilation of one function and is then dropped. That allows a layout
cheaper than Pliron's general model:

| Choice | Pliron (general) | FIR | Why |
| --- | --- | --- | --- |
| Operations | arena entities behind `Ptr` handles | one `Vec<Op>` per function, referred to by `u32` index | contiguous, no per-entity allocation, freed in one drop |
| Values | SSA values with use–def chains | a separate **value table** (§3.3), `u32` indices | results, block arguments and captures are different things |
| Blocks | linked lists of ops | ranges of the op vector, with block arguments in place of φ | in-order, cache-friendly walks |
| Mutation | `RefCell` per entity | `&mut Func`, one owner | no borrow checks at run time |
| Editing | in-place insert / erase | passes **rebuild** into a new vector (worklist rewrite) | simpler; each pass leaves a compacted function |
| Op kinds | open set, trait objects, registries | one `enum` per dialect, `match` dispatch | no indirection; the compiler checks every case |
| Interfaces | traits with registered casters | functions over op kinds (`effects`, `is_terminator`, `fold`) | the same information, resolved at compile time |
| Types | uniqued in a context | a small `Copy` enum (int, float, bool, sized, list-of, tuple, opaque) | nothing to intern |

**Budget, to measure:** an op record of 16 bytes on average (kind, result type, two inline
operands; more operands in a side vector), plus one value-table entry per value. The
prototype checks it on real functions before the layout is fixed.

### 3.3 Values are not op indices

An op index cannot always stand for its result. FIR keeps a **value table** whose entries
say where each value comes from:

| Value kind | Example in Fogu |
| --- | --- |
| op result *n* | `const v, err = f()`: one call, two results (the value and the error) |
| block argument *n* | the variables a loop carries from one iteration to the next; the merge of `if` branches |
| function parameter *n* | `fn f(a, b)` |
| captured value *n* | a closure's upvalue; a method's `this` |

An op with several results (calls returning a tuple, `?` producing a value and a
propagation edge) owns several consecutive entries.

### 3.4 What FIR must guarantee

These are part of the validation of the prototype, not later refinements, because FIR is
meant to carry the whole compilation infrastructure, not only numbers:

- **SSA dominance.** Every use of a value is dominated by its definition; the verifier
  computes dominators per function and checks each use, including uses in the blocks of a
  loop and after a merge.
- **Effects.** Each op declares what it may do, and passes respect it:

  | Effect | Examples | May a pass remove or reorder it? |
  | --- | --- | --- |
  | pure | arithmetic, comparisons, building a tuple | removed if unused; moved freely |
  | read | `xs[i]`, `m[k]`, a field | not across a write to the same container |
  | write | `xs.push`, `m[k] = v`, a field store | never removed; order kept |
  | may fail | checked arithmetic, `?`, a type guard, a deopt point | never removed (it reports an error) |
  | I/O | `print`, a native call | never removed or reordered |
  | synchronization | channel send/receive, `fg`, `await`, `defer` boundaries, GPU barriers | never removed; nothing moves across it |
  | allocation | building a list, map, closure | removed only if unused and its constructor cannot fail |

  Unknown native calls are I/O by default.
- **Debug information.** Every op keeps its file, line and column (a side table indexed by
  op, so the op record stays small). Errors raised by any engine compiled from FIR must
  point to the original Fogu source with the **same message** as the interpreter — today's
  rule for the JIT, extended to every FIR consumer.
- **Verification** between passes in debug builds and in the test suite; off in release
  builds.
- **A text form**: `fogu check --ir file.fg` prints each function's FIR, as `--escape`
  prints the escape analysis; the spec suite can pin it.

### 3.5 When it is built

Never at start-up. A function enters FIR only when an engine wants it: the JIT after its
call or loop threshold (as today), the VM when it compiles, `fogu mcu build`, `fogu check
--escape` / `--ir`. A cold function never pays for it, so start-up (2.6 ms for a small
script) is untouched.

### 3.6 What it fixes

| Today | With FIR |
| --- | --- |
| a construct is taught to 5–6 AST walkers | lowered once, AST → `fir.core`; other engines accept it or reject it by name |
| the JIT and the VM lower the AST each their own way | both start from FIR (the goal of Phase 5) |
| types inferred by the resolver, the JIT and `mcu` separately | one type pass; the others read it |
| the escape analysis walks the AST | a pass over SSA, where "where does this value go" is the use list |
| JIT deopt points implicit in code generation | explicit ops with declared effects, verified, visible in `--ir` |
| `mcu`'s subset checks spread over its compiler | a legality check in the `fir.core` → `fir.mcu` conversion |

### 3.7 The five questions

1. **Execution model**: unchanged; FIR is a compilation step and the interpreter stays the
   reference.
2. **Isolation and efficiency**: per worker, per function, only for hot code.
3. **Performance**: to prove; building FIR is work before Cranelift and must stay within the
   budget of §6, with no `bench/` program slower.
4. **Complexity**: large, justified only because it **removes** per-engine AST walks;
   `jit.rs` must shrink.
5. **Identity**: an implementation detail, like Cranelift.

## 4. Fogu GPU: a Fogu subset on the GPU

### 4.1 The idea

A library (`libs/gpu`), built like `libs/mcu`: a function in a Fogu subset (numbers, sized
lists such as `list<f32>`, `for`, `if`, `match`) becomes a kernel.

```fogu
import gpu from "gpu"

// one invocation per element; gpu.pos is the element's index
fn saxpy(a: float32, x: list<f32>, y: list<f32>, out: list<f32>) {
    const i = gpu.pos
    if i < x.len() {
        out[i] = a * x[i] + y[i]
    }
}

const dev = gpu.device()?                          // a GPU, or the CPU fallback
dev.run(saxpy, [2.0, xs, ys, zs], { units: xs.len() })?
```

### 4.2 What is taken from CubeCL, done by Fogu

| CubeCL idea | Fogu's version |
| --- | --- |
| a function that builds IR when called | the kernel's AST is lowered to `fir.gpu` the first time it runs on a device (the pattern `libs/fpga` already uses) |
| a backend per device | Fogu **generates** WGSL text first, SPIR-V later — no external compiler to produce them |
| `#[comptime]` variants | arguments marked constant in `dev.run` (`{ constant: ["n"] }`): one kernel per value, a branch on them removed, a loop on them unrolled |
| kernel cache | under `$FOGU_HOME/gpu/<device>/`, keyed by the FIR hash and the constants |
| autotune | §4.5 |
| unit / plane / cube | `gpu.pos`, `gpu.group`, `gpu.local`, `gpu.groupSize`: one name per concept |
| CPU backend | the same `fir.gpu`, run on the CPU under the rules of §4.3 |
| one device API | one `gpu.device()` object whatever the backend |

### 4.3 The semantics of `fir.gpu` come first

Running `fir.gpu` on the CPU through the JIT does **not** give equivalence by itself. The
dialect needs precise rules, written before any backend, that both the GPU and the CPU
paths implement:

- **Parallelism**: invocations of a kernel are unordered; a program whose result depends on
  their order is wrong, and the CPU fallback runs them in an order that exposes it in tests
  (shuffled groups, not only in sequence).
- **Memory spaces**: per-invocation values, workgroup-shared memory, device buffers; which
  ops may touch which space.
- **Synchronization**: a workgroup barrier and what it guarantees (all writes to shared
  memory before it are visible after it to the whole group); a barrier in divergent control
  flow is an error at compile time.
- **Atomics**: the operations allowed (add, min, max, exchange, compare-exchange on 32-bit
  integers to start) and their ordering; no other cross-invocation writes to the same
  element.
- **Numbers**: integer overflow and division by zero follow Fogu's rules or are declared
  different for kernels, explicitly; float precision is that of `float32`, on both paths.

The first version may leave shared memory and atomics out (element-wise kernels and
reductions through repeated launches) and add them only with these rules and their tests.

### 4.4 Generating code is not running it

Generating WGSL or SPIR-V is Fogu's own code. **Running** it needs a WebGPU (for WGSL) or
Vulkan (for SPIR-V) implementation and the system's GPU drivers. That part is the
library's native code, never `lang/`; which single path comes first is decided by a
prototype, by what users can install. CUDA and ROCm are not targets.

### 4.5 Costs to measure, not assume

- **Transfers**: sized lists are contiguous (`runtime/array.rs`), so a transfer copies their
  buffer with no conversion per element — but the copy to and from the device, the
  synchronization and the device allocation still cost. Every benchmark reports them
  separately from the kernel time, and the library keeps buffers on the device between
  launches when the program asks for it.
- **Autotune**: off by default. It runs only when the expected gain over the kernel's runs
  exceeds the cost of measuring (and of compiling the variants it tries); the decision and
  the measured gain are recorded with the cached choice.
- **Compilation**: the first launch of a variant compiles it; the cache makes later runs
  pay nothing. Measured cold and warm.

### 4.6 Runtime rules it keeps

- `Value` is not `Send`: device work runs off the interpreter thread with `rt::offload` and
  a `sched::IoGuard`; the task waits cooperatively.
- Each worker has its own device client (isolation).
- No device, a kernel the device cannot run, out of memory: error values, not panics.

## 5. Smaller ideas

- **Specialize on constant arguments in the JIT**, as kernels do — only with a `bench/`
  program that gains from it.
- **One device abstraction for `mcu`, `fpga` and `gpu`**: a device object, memory handles, a
  run call, instead of three shapes.
- **One discipline for libraries that build their own IR** (`libs/fpga`, `libs/gpu`): verify
  after each step, print a text form for tests.

## 6. Plan, if it goes ahead

Nothing before the stabilization phase ends. Each step has an exit condition; failing it
stops the work, and what was tried is written in `docs/analysis.md`. The two lines are
independent: Fogu GPU can start before FIR (lowering the kernel AST directly) and move onto
`fir.gpu` later.

**FIR**

| Step | Work | Exit condition |
| --- | --- | --- |
| 0. Prototype | `fir.core` + `fir.num` for the functions of `bench/fib`, `loop`, `mandel` and a function with a closure, a tuple return and `?`: lower, verify (dominance, effects), print, measure | building FIR ≤ 20% of today's JIT compile time for those functions; op records ≤ 16 bytes on average; multiple results, block arguments and captures represented; every op carries file, line and column; no new dependency |
| 1. JIT from FIR | the JIT compiles `fir.num` instead of the AST, for its whole current subset | every `tests/spec` file gives the same output and the same error messages on the three engines; no `bench/` program slower than the previous release (`bench/cmp.py`); `jit.rs` smaller than before |
| 2. `mcu` from FIR | `libs/mcu/tool` lowers from `fir.mcu` | its 87 tool tests and 47 simulator tests pass; a new language construct needs no change in the tool to be rejected cleanly |
| 3. Passes and the VM | type and escape analyses as FIR passes; the VM compiles from FIR | `tests/stress/scopes_diff.py` clean; `fogu check` output unchanged |

**Fogu GPU**

| Step | Work | Exit condition |
| --- | --- | --- |
| 0. Semantics | the rules of §4.3 written, with tests that a wrong program (order-dependent, divergent barrier) fails | reviewed before any backend |
| 1. CPU fallback | element-wise kernels run on the CPU across workers, invocations shuffled | `saxpy` and a map/reduce give the same results as plain Fogu code |
| 2. One GPU path | WGSL or SPIR-V generated, run on one device | same results as the CPU fallback; transfer, compile and kernel time reported separately; a measured speed-up on this machine for sizes where it applies |
| 3. Variants, cache, autotune | constants, the cache, autotune with its cost rule | cold and warm timings; autotune skipped when it would not pay |

## 7. Open questions

1. Is 16 bytes per op enough for `fir.core` (closures, captures, tasks), or does it need a
   wider layout than `fir.num`?
2. Can the JIT's deoptimization (restore an iteration and hand it back to the interpreter)
   be expressed as FIR ops without losing Cranelift's loop optimizations (the "leave
   through the first target" rule of `CLAUDE.md`)?
3. Should the bytecode VM compile from FIR, or stay a direct AST compiler until it runs
   every construct?
4. Which GPU path first — WebGPU with WGSL or Vulkan with SPIR-V — decided by what users can
   install.
5. Do kernels keep Fogu's checked integer arithmetic (an error on overflow), or declare
   wrapping arithmetic, as GPUs do natively?

## Sources (read 2026-12-01)

- CubeCL: <https://github.com/tracel-ai/cubecl> (README), the CubeCL book
  (<https://burn.dev/books/cubecl/>, comptime chapter), docs.rs `cubecl-ir` and
  `cubecl-runtime` 0.11.4.
- Pliron: <https://github.com/pliron-org/pliron> (README, `Cargo.toml`, wiki:
  Introduction, Comparison, Interfaces, Declarative Syntax), `pliron-llvm/README.md`,
  docs.rs `pliron` 0.20.0 and `pliron-derive`.
- Fogu: `docs/jit.md`, `docs/bytecode.md`, `docs/architecture/engineering-principles.md`,
  `docs/architecture/memory-scopes.md`, `libs/mcu/tool/src/compiler.rs`,
  `libs/fpga/README.md`.
