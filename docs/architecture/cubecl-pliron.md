# Learning from CubeCL and Pliron: Fogu's own IR and kernels

Status: **study, no decision, no code.** Written 2026-12-01, during the stabilization
phase. Every proposal below would need its own design note, measurements and the full
suite before it enters ([engineering-principles.md](engineering-principles.md)).

**Neither CubeCL nor Pliron becomes a dependency of Fogu.** This note reads their
architecture, keeps the ideas that would make Fogu better, and redesigns them for
Fogu's own constraints: no new non-Rust dependencies in `lang/`, no performance
regression, fast start-up, no garbage collector, the interpreter as the semantic
reference.

## Summary

- **Pliron** (an MLIR-like compiler framework in Rust) teaches *how to organize a
  compiler*: one SSA intermediate representation, split into **dialects**, with
  verification, passes and rewrites that work on all of them.
- **CubeCL** (a GPU language embedded in Rust, whose IR is built on Pliron) teaches *how
  to compile a small language subset for many devices*: code that **builds IR when it
  runs**, **compile-time values that create variants** instead of branches, a cache of
  compiled variants and **autotuning**, and one client API whatever the device.
- What this gives Fogu, built by Fogu:
  1. **FIR, a Fogu intermediate representation** between the AST and the engines. Today
     the resolver, the escape analysis, the interpreter, the Cranelift JIT, the bytecode
     VM and the `mcu` compiler each walk the AST on their own; every new construct must
     be taught to all of them, and a missed one breaks a build (`defer` and
     `Stmt::Let::scoped` in 0.8.7 stopped `libs/mcu/tool` from compiling until it was
     patched by hand on 2026-11-30). With FIR a construct is lowered **once**.
  2. **Kernels**: a Fogu subset compiled for a GPU by Fogu's own code generator (FIR →
     WGSL / SPIR-V text), with CubeCL's variants, cache and autotuning re-done in a
     library, and a CPU fallback on the existing JIT so it is testable without a GPU.
- FIR is designed to be **cheaper than Pliron's general model**: flat vectors per
  function, `u32` indices, no `RefCell`, no linked lists, built only for hot functions
  and dropped after compiling.

## 1. What the two projects do (the parts worth learning)

Read on 2026-12-01 (sources at the end). Only what bears on Fogu is kept.

### Pliron: the organization of a compiler

- **One IR, many dialects.** An `Operation` has operands, results, attributes and
  regions; regions hold blocks, blocks hold operations. Values are SSA with use–def
  chains. A *dialect* groups the ops, types and attributes of one domain; passes and
  rewrites work on any mix of dialects.
- **Behaviour through interfaces.** What an op *is* (pure, a terminator, has a side
  effect, can be folded) is a Rust trait the op implements, each with a verifier.
- **Verification is part of the IR.** Every op, type and interface can check itself; a
  pass that produces invalid IR is caught at its boundary, not three passes later.
- **Passes, analyses, rewrites, dialect conversion.** A pass manager, cached analyses
  that a pass declares it preserves, a rewriter (replace, erase, insert), pattern
  rewrites, and a conversion that lowers one dialect into another and fails on an op it
  cannot lower.
- **A text form** derived from a declarative format, for tests and debugging.
- Its general-purpose choices (an arena with `Ptr` handles, `RefCell` per entity,
  intrusive linked lists, uniqued types) pay for *long-lived, freely edited* IR — the
  case of an optimizing compiler. Fogu's case is different (§3).

### CubeCL: compiling a subset for many devices

- **Code that builds IR when it runs.** A `#[cube]` function is rewritten into a Rust
  function whose job is to *build* the kernel's IR when called. The kernel is generated
  at run time, on the device that will run it.
- **Compile-time values create variants.** A `#[comptime]` argument is fixed when the
  kernel is generated: `if flag { … }` on it gives two kernels, not a branch, and loops on
  it can be unrolled. Only the variants actually launched are generated.
- **A cache and autotuning.** Compiled kernels are kept between runs; autotune runs small
  benchmarks to pick a kernel and its configuration and remembers the choice per device.
- **One execution model, named once.** Unit → plane (warp / subgroup / SIMD-group; width
  1 on the CPU) → cube → hypercube, read through constants (`ABSOLUTE_POS`, `CUBE_DIM`…).
- **One client API for every device.** A client reaches a device, a handle names memory
  on it, a server is what each backend implements; the program does not change per
  backend.
- **A CPU backend** with plane width 1, so kernels run in `cargo test` without a GPU.

## 2. Where Fogu stands

One parser, one AST (`runtime/ast.rs`), and every consumer walks it itself:

| Consumer | What it does with the AST | Size |
| --- | --- | --- |
| `resolver.rs` | names, types, `?`, `match`, warnings | 1,926 lines |
| `escape.rs` | which containers stay local (memory scopes) | 1,784 lines |
| `interpreter.rs` | runs it: **the semantic reference** | 4,051 lines |
| `jit.rs` | Cranelift code for the numeric subset, directly from the AST | 4,951 lines |
| `vm/compiler.rs` | AST → register bytecode (`Proto`), opt-in | 823 lines |
| `libs/mcu/tool` | a Fogu subset → `no_std` Rust firmware | 13,462 lines (whole tool) |
| `libs/fpga` | a Fogu library whose calls *build* a hardware description, then simulate it or write Verilog | Fogu code |

- **N places per construct**: `jit.rs` (bail, `expr_name`, `stmt_name`, `collect_names`),
  `resolver.rs`, the VM compiler, `escape.rs`, the `mcu` compiler.
- **Analyses are repeated**: the resolver infers types, the JIT infers them again from
  argument specializations, `escape.rs` builds its own view of where values flow, the
  `mcu` compiler has its own type checker.
- **The engines drift**: the VM and the JIT each lower the AST their own way;
  `docs/bytecode.md` already plans "the JIT compiles from bytecode" (Phase 5) to stop it.
- **No GPU**: the `gpu` library is stopped work; `datascience` arrays hold `float64` only.
- `libs/fpga` already uses CubeCL's central idea — *code that builds IR when it runs* —
  in Fogu itself, which shows the pattern fits the language.

## 3. FIR: Fogu's own intermediate representation

### What it is

An SSA representation per function, between the AST and the engines that compile:

```text
                 source ─▶ parser ─▶ AST ─────────────▶ interpreter (the reference; unchanged)
                                      │
                      only when an engine asks for a function
                                      ▼
                             fir.core   (the language: calls, closures, errors as values, ?, defer, tasks)
                     ┌────────────────┼──────────────────┬──────────────────┐
                     ▼                ▼                  ▼                  ▼
                bytecode VM      fir.num            analyses          fir.mcu / fir.gpu
                                 (int, float, bool,  (types, escape,   (subsets with their
                                  sized numbers,      purity, deopt     own legality rules)
                                  speculation)        points)                │
                                      │                                      ▼
                                 Cranelift JIT                     no_std Rust / WGSL, SPIR-V
```

- **`fir.core`** is close to the language. Every desugaring happens here, once: default
  parameters, annotations, `defer`, `?`, `c ? a : b`, `const v, err = f()`.
- **`fir.num`** is what the JIT compiles today: numbers, sized numbers, loops, and the
  list/map speculation with its deoptimization points made explicit as ops.
- **Target dialects** (`fir.mcu`, `fir.gpu`) hold what only that target has (pins and
  peripherals; positions, workgroups, shared memory) and declare what they accept.

### Built for Fogu's case: short-lived, per function, cheap

Pliron's IR lives long and is edited freely, so it pays for arenas, `RefCell` handles and
linked lists. FIR lives for one compilation of one function and is then dropped. That
allows a cheaper layout:

| Choice | Pliron (general) | FIR (Fogu) | Why |
| --- | --- | --- | --- |
| Storage | arena of entities, `Ptr` handles | one `Vec<Op>` per function, ops referred to by `u32` index | contiguous, no per-entity allocation, freed in one drop |
| Values | SSA values with use–def chains | an op's result *is* its index; uses counted in a side vector when a pass needs them | no list maintenance on every edit |
| Blocks | linked lists of ops | ranges of the op vector; block arguments for φ | cache-friendly walks in order |
| Mutation | `RefCell` per entity | `&mut Func`, one owner | no borrow checks at run time |
| Editing | in-place insert / erase | passes **rebuild** into a new vector (a worklist rewrite) | simpler, and each pass leaves a compacted function |
| Op kinds | open set, trait objects, registries (`linkme`) | one `enum` per dialect, `match` dispatch | no indirection; the compiler checks every case |
| Interfaces | traits with registered casters | `fn` tables over op kinds (`is_pure`, `is_terminator`, `effects`) | same information, resolved at compile time |
| Types | uniqued in a context | a small `Copy` enum (int, float, bool, sized, list-of, opaque) | nothing to intern |

A target of **16 bytes per op** (kind, type, two inline operands, the rest in a side
operand vector) is reasonable for the numeric subset; it is a budget to measure, not a
promise.

**When it is built.** Never at start-up. A function enters FIR only when an engine wants
it: the JIT after its call or loop threshold (as today), the VM when it compiles, `fogu
mcu build`, `fogu check --escape`. A cold function never pays for it, so start-up (2.6 ms
for a small script) is untouched.

**Verification.** Each dialect has a verifier run between passes in debug builds and in
the test suite (`tests/spec` with a verify flag), off in release builds.

**Text form.** `fogu check --ir file.fg` prints the FIR of each function, as
`--escape` prints the escape analysis; the spec suite can pin it for regression tests.

### What it fixes

| Today | With FIR |
| --- | --- |
| A construct is taught to 5–6 AST walkers | it is lowered once, AST → `fir.core`; an engine that does not support an op rejects it by name, with its line |
| The JIT and the VM lower the AST each their own way | both start from FIR (the goal of Phase 5) |
| Types inferred by the resolver, again by the JIT, again by `mcu` | one type pass; the others read it |
| Escape analysis walks the AST | a pass over SSA, where "where does this value go" is the use list |
| JIT deopt points implicit in code generation | explicit ops, verified, visible in `--ir` |
| `mcu`'s "outside the subset" checks spread over its compiler | a legality pass: `fir.core` → `fir.mcu` fails on an op it cannot lower |

### The five questions

1. **Execution model**: unchanged; FIR is a compilation step and the interpreter stays the
   reference.
2. **Isolation and efficiency**: per worker, per function, only for hot code.
3. **Performance**: to prove. Building FIR is work before Cranelift; it must stay within
   the budget of §6 and make no `bench/` program slower.
4. **Complexity**: large, justified only because it **removes** per-engine AST walks;
   `jit.rs` must shrink, not grow.
5. **Identity**: an implementation detail, like Cranelift.

## 4. Kernels: a Fogu subset on the GPU, with Fogu's own code generator

### The idea

A library (`libs/gpu`), built like `libs/mcu`: a function written in a Fogu subset
(numbers, sized lists such as `list<f32>`, `for`, `if`, `match`) becomes a kernel.

```fogu
import gpu from "gpu"

// one call per element; gpu.pos is the element's index
fn saxpy(a: float32, x: list<f32>, y: list<f32>, out: list<f32>) {
    const i = gpu.pos
    if i < x.len() {
        out[i] = a * x[i] + y[i]
    }
}

const dev = gpu.device()?                          // a GPU, or the CPU fallback
dev.run(saxpy, [2.0, xs, ys, zs], { units: xs.len() })?
```

### What is taken from CubeCL, and how Fogu does it itself

| CubeCL idea | Fogu's version |
| --- | --- |
| a function that builds IR when called | the kernel's AST is lowered to `fir.gpu` the first time it is run on a device (the pattern `libs/fpga` already uses) |
| backends per device | Fogu writes **WGSL** text first (one portable target), **SPIR-V** later; both are text/binary Fogu generates itself — no external compiler |
| `#[comptime]` variants | arguments marked constant in `dev.run` (`{ constant: ["n"] }`): one kernel per value, a branch on them removed, a loop on them unrolled — the JIT's specialization applied to kernels |
| compiled-kernel cache | kept under `$FOGU_HOME/gpu/<device>/`, keyed by the kernel's FIR hash and its constants |
| autotune | a few timed runs of the workgroup sizes the device allows, the fastest remembered per device and kernel; off unless asked (`{ tune: true }`) |
| unit / plane / cube | `gpu.pos`, `gpu.group`, `gpu.local`, `gpu.groupSize`: one name per concept |
| CPU backend with plane width 1 | the **same `fir.gpu`** lowered to `fir.num` and run by the existing JIT over the elements, split across `sync.Worker`s: kernels are tested in `cargo test` and `fogu test` on any machine, and a program without a GPU still runs |
| one client API | one `gpu.device()` object whatever the backend |

### Running it

Generating the kernel is Fogu's code. *Submitting* it to a GPU needs the operating
system's graphics API (Vulkan, Metal, DirectX), which only a driver interface can do;
that part lives in the library's native code, never in `lang/`. The first version targets
one portable path (WGSL through a WebGPU implementation in the library's native part, or
Vulkan + SPIR-V), chosen by a prototype; CUDA and ROCm are not targets.

### Runtime rules it keeps

- `Value` is not `Send`: device work runs off the interpreter thread with `rt::offload`
  and a `sched::IoGuard`; the task waits cooperatively, like every other blocking native.
- Sized lists already store raw numbers (`runtime/array.rs`): a transfer copies their
  buffer, with no conversion per element.
- Each worker has its own device client (isolation).
- No device, a kernel the device cannot run, out of memory: error values, not panics.

## 5. Smaller ideas

- **Specialize on constant arguments in the JIT**, as kernels do: a function called again
  and again with the same loop bound or flag gets a variant with it folded in. Only with a
  `bench/` program that gains from it.
- **One device abstraction for `mcu`, `fpga` and `gpu`**: a device object, memory handles,
  a run call — CubeCL's client / handle / server split — instead of three shapes.
- **A builder for libraries**: `libs/fpga` builds its hardware IR by hand; once FIR has a
  text form and a verifier, the same discipline (verify after each step, print for tests)
  can be documented as the way a library builds its own IR.

## 6. Plan, if it goes ahead

Nothing before the stabilization phase ends. Each step has an exit condition; failing it
stops the work, and what was tried is written in `docs/analysis.md`.

| Step | Work | Exit condition |
| --- | --- | --- |
| 0. Prototype | `fir.core` + `fir.num` for the functions of `bench/fib`, `loop`, `mandel`: lower, verify, print, measure | building FIR ≤ 20% of today's JIT compile time of those functions; ≤ 16 bytes per op on average; no new dependency |
| 1. JIT from FIR | the JIT compiles `fir.num` instead of the AST, for its whole current subset | every `tests/spec` file gives the same output on the three engines; no `bench/` program slower than the previous release (`bench/cmp.py`); `jit.rs` smaller than before |
| 2. `mcu` from FIR | `libs/mcu/tool` lowers from `fir.mcu` | its 87 tool tests and 47 simulator tests pass; a new language construct needs no change in the tool to be rejected cleanly |
| 3. Passes and the VM | type and escape analyses as FIR passes; the VM compiles from FIR | `tests/stress/scopes_diff.py` clean; `fogu check` output unchanged |
| 4. Kernels | `libs/gpu`: `fir.gpu`, the CPU fallback first, then WGSL or SPIR-V on one device | `saxpy`, a reduction and a matrix multiply give the CPU fallback's results; a measured speed-up on this machine; the cache and variants tested |

## 7. Open questions

1. Is 16 bytes per op enough for `fir.core` (closures, captured values, tasks), or does it
   need a wider layout than `fir.num`?
2. Can the JIT's deoptimization (restore the variables of an iteration and hand it back to
   the interpreter) be expressed as FIR ops without losing Cranelift's loop optimizations
   (the "leave through the first target" rule of `CLAUDE.md`)?
3. Should the bytecode VM compile from FIR, or stay a direct AST compiler until it runs
   every construct?
4. Which single GPU path first: WGSL through a WebGPU implementation, or Vulkan with
   SPIR-V — measured by what users can install, not by preference.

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
