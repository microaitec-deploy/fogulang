# CubeCL + Pliron: what they could change in Fogu's architecture

Status: **study, no decision, no code.** Written 2026-12-01, during the stabilization
phase. Nothing here changes a fundamental of
[engineering-principles.md](engineering-principles.md) by itself: every proposal below
would need its own design note, measurements and the full suite before it enters.

## Summary

- **Pliron** is an MLIR-like compiler infrastructure written in pure Rust: one extensible
  SSA intermediate representation (operations, regions, blocks, types, attributes) where
  each domain adds a *dialect*, and passes and rewrites run over all of them.
- **CubeCL** is a GPU compute language embedded in Rust (`#[cube]` functions). Since its
  0.11 series its IR is **built on Pliron**: `cubecl-ir` re-exports `pliron` 0.19. So
  "CubeCL + Pliron together" is not a combination to invent: it is how CubeCL works today.
- What Fogu can learn from the pair is **one architectural idea and one capability**:
  1. **The idea:** a shared mid-level IR between the AST and the engines, with dialects.
     Today the interpreter, the Cranelift JIT, the bytecode VM, the escape analysis, the
     resolver and the `mcu` compiler each walk the AST on their own. Every new construct
     must be taught to all of them, and one that is missed breaks a build: adding `defer`
     and `Stmt::Let::scoped` in 0.8.7 stopped `libs/mcu/tool` from compiling until it was
     patched by hand (2026-11-30).
  2. **The capability:** GPU kernels written in a Fogu subset, compiled through CubeCL, as
     a **library** (`libs/gpu`), the way `mcu` compiles a Fogu subset to firmware.
- Recommendation: **no change in `lang/` during the stabilization phase.** First a
  measured spike (Pliron's cost in build time, binary size and IR construction per
  function), then, only if the numbers hold, a small Fogu IR for the numeric subset
  shared by the JIT and `mcu`. The GPU library can be prototyped in `libs/` independently,
  since `libs/` is exempt from the pure-Rust rule for new dependencies.

## 1. CubeCL

Facts as read on 2026-12-01 from the CubeCL README, the CubeCL book (comptime chapter)
and docs.rs for `cubecl-ir` and `cubecl-runtime` 0.11.4. Where a source did not say
something, this note does not either.

**Programming model.** A kernel is a Rust function marked `#[cube]` (a helper) or
`#[cube(launch)]` (an entry point). It is launched with a grid of *cubes*
(`CubeCount`) of *units* (`CubeDim`) and a vector width `N` (`Vector<F, N>`). The
hierarchy is unit → plane (a CUDA warp, a WebGPU subgroup, a Metal SIMD-group; width 1
on the CPU) → cube → hypercube, read through constants such as `ABSOLUTE_POS`,
`UNIT_POS`, `CUBE_POS`, `CUBE_DIM`, `PLANE_DIM`. Structs and enums become kernel types
with `#[derive(CubeType)]`, and `#[cube]` traits make operations pluggable.

**Comptime.** "A way to modify the compiler IR at runtime when compiling a kernel for
the first time": a `#[comptime]` parameter is a value known when the kernel is
generated, so `if flag { … }` on it produces *separate kernels*, not a branch, and
`#[unroll]` unrolls a loop. Only the variants actually launched are generated.

**Compilation.** The `#[cube]` macro does **not** lower the function to IR directly. It
rewrites it into a Rust function *whose job is to build the IR when it is called*. The
IR is Pliron-based (`cubecl-ir`: `Scope` as the insertion point, `Type`, `ElemType`,
`Builtin`, `FastMath`, `AddressSpace`, `DeviceProperties`, and `dialect`, `rewrite`,
`interfaces`, `attributes`, `types` modules). From there:

| Target | Path | Runtime crate |
| --- | --- | --- |
| NVIDIA | LLVM → PTX | `cubecl-cuda` |
| AMD | LLVM → AMDGPU | `cubecl-hip` |
| Apple | MSL | Metal |
| Vulkan | SPIR-V | `cubecl-wgpu` |
| WebGPU | WGSL | `cubecl-wgpu` |
| CPU | LLVM → native code | `cubecl-cpu` |

The LLVM-based targets fetch a prebuilt LLVM during the build. An instruction a target
lacks (tensor cores on WGSL or the CPU) is an error when the kernel is compiled.

**Runtime.** A `Client` reaches a device, a `Handle` names memory on it, a `Server` is
what a runtime implements; pools, streams and drivers live in `cubecl-server`. Compiled
kernels are cached between runs. **Autotune** runs small benchmarks at run time to pick
a kernel and its configuration (combined with comptime, it searches specializations) and
keeps the result on the device for later runs; `cubecl::environment::bundle()` ships a
warmed-up cache.

**Maturity.** "Currently in alpha … expect breaking changes between minor versions";
used in production by Burn. Requires Rust 1.95 (this machine: 1.98.1). MIT or
Apache-2.0.

## 2. Pliron

Facts as read on 2026-12-01 from the Pliron README, its wiki (Introduction, Comparison,
Interfaces, Declarative Syntax), `Cargo.toml` and docs.rs (`pliron` 0.20.0).

**Core.** A `Context` owns arenas (`slotmap`); entities are reached through `Ptr<T>`, a
small `Copy` handle, and sit in `RefCell`s. An `Operation` holds results, operands,
attributes and regions; an `Op` is a typed view over a `Ptr<Operation>`. Regions hold
basic blocks, blocks hold operations (intrusive linked lists). Values are SSA, with
use–def and def–use chains. Types are uniqued and immutable; attributes (non-SSA data
on operations) are not uniqued. A **dialect** groups related ops, types and attributes;
the builtin dialect has `ModuleOp`, `FuncOp`, `ConstantOp`.

**Extension.** Ops, types and attributes are declared with derive macros
(`#[pliron_op]`, `#[pliron_type]`, `#[pliron_attr]`, `#[def_op]` …). **Interfaces** are
Rust traits (`#[op_interface]`, `#[type_interface]` …) with a `verify` function; super
interfaces verify first. Limitation: an op and an interface implemented for it must be in
the same crate.

**Transformations.** A `Pass` trait with a `PassManager`, nested and per-op passes,
cached `Analysis` with preservation; an `Inserter` ("in the spirit of LLVM's
IRBuilder"), a `Rewriter` (replace, erase), pattern rewrites "in the spirit of MLIR's",
and a deliberately simpler **dialect conversion** (no unrealized casts; definitions are
converted before uses).

**Text form.** `Printable` / `Parsable` traits, parsers built with `combine`, and
declarative syntax from a format string (`#[format_op("`:` type($0)")]`).

**Backends.** `pliron-llvm` (a separate crate) has the LLVM dialect and goes to and from
LLVM bitcode through `llvm-sys`; it needs **LLVM 23 installed**. It compiles bzip2 and
Lua and passes their test suites, but is "not complete". A Cranelift dialect is
"planned".

**Dependencies and status.** The core crate is **pure Rust** (`slotmap`, `combine`,
`smallvec`, `rustc_apfloat`, `awint`, `linkme` …); only `pliron-llvm` touches C++.
Version 0.20.0, edition 2024, Apache-2.0, "under active development". Known users:
CubeCL and NVIDIA's `cuda-oxide`.

## 3. How the two fit together

```text
Rust  #[cube] fn ──macro──▶ Rust fn that builds IR when called
                                   │  (comptime values fixed here: one kernel per variant)
                                   ▼
                       CubeCL dialect(s) on Pliron  ──passes / rewrites──▶
                                   │
          ┌──────────┬─────────────┼─────────────┬──────────┐
          ▼          ▼             ▼             ▼          ▼
     LLVM→PTX   LLVM→AMDGPU    SPIR-V / WGSL    MSL    LLVM→CPU
          │          │             │             │          │
        CUDA        HIP          wgpu          Metal      cpu      ◀── one Client / Handle / Server API
                                   │
                    compiled-kernel cache + autotune results kept across runs
```

The division of labour is the lesson: **Pliron owns the representation and the
machinery** (SSA, verification, passes, rewrites, conversion between dialects);
**CubeCL owns the semantics of its domain** (the GPU execution model, comptime, the
runtime, the targets). Neither knows the other's details beyond the dialect boundary.

## 4. Fogu today

One parser, one AST (`runtime/ast.rs`), and every consumer walks that AST itself:

| Consumer | What it does with the AST | Size |
| --- | --- | --- |
| `resolver.rs` | names, types, `?`, `match`, warnings | 1,926 lines |
| `escape.rs` | which containers stay local (memory scopes) | 1,784 lines |
| `interpreter.rs` | runs it: **the semantic reference** | 4,051 lines |
| `jit.rs` | Cranelift code for the numeric subset, directly from the AST | 4,951 lines |
| `vm/compiler.rs` | AST → register bytecode (`Proto`), opt-in | 823 lines |
| `libs/mcu/tool` | a Fogu subset → `no_std` Rust firmware | 13,462 lines (whole tool) |
| `libs/fpga` | a Fogu library whose calls *build* a hardware description, then simulate it or write Verilog | Fogu code |

Consequences that are already visible:

- **N places per construct.** `CLAUDE.md` says it plainly: a new AST construct must be
  handled in `jit.rs` (bail, `expr_name`, `stmt_name`, `collect_names`) **and** in
  `resolver.rs` — and in practice also in the VM compiler, `escape.rs` and the `mcu`
  compiler. The 0.8.7 `defer` and `scoped` additions are the latest example.
- **Desugaring is per engine.** Default parameters, annotations and `defer` are desugared
  in the parser, but each engine still re-derives what it needs (the JIT's own type
  inference, the VM's own slot resolution, `mcu`'s own type checker).
- **Analyses are not shared.** The resolver infers types, the JIT infers types again
  from argument specializations, `escape.rs` builds its own view of where values flow.
- **The planned Phase 5** of `docs/bytecode.md` ("the JIT will compile *from bytecode*")
  already points at the same goal: one lowered form that both fast engines share.
- **No GPU.** The `gpu` library is listed as stopped work (`PENDENTE.md` §7); the
  `datascience` arrays hold `float64` only.

Interesting parallel: `libs/fpga` already follows CubeCL's approach — *code that builds
IR when it runs* — in Fogu itself. A `fpga/hdl` module is a Fogu program whose calls
build a description, which is then simulated or turned into Verilog.

## 5. What could improve Fogu

Each proposal is checked against the five questions of the engineering principles and the
project rules (no regression, no GC, new `lang/` dependencies pure Rust, `libs/` exempt).

### 5.1 A Fogu mid-level IR with dialects (inspired by Pliron) — *architectural*

**What.** Between the AST and the fast engines, an SSA IR built per function, with:

- a `fogu` dialect close to the language (calls, closures, errors as values, `?`,
  `defer`, tasks), into which every desugaring happens **once**;
- a `fogu.num` dialect for the numeric subset the JIT compiles today (int/float/bool,
  loops, sized numbers, the list/map speculation with its deopt points);
- target dialects where they pay: `mcu` (the firmware subset) and, later, `gpu`.

The **interpreter stays the semantic reference** and keeps running the AST: a function
enters the IR only when an engine wants it (the JIT after its call or loop threshold, the
VM when it compiles, `fogu mcu build`, `fogu check --escape`), exactly as the JIT works
today. That keeps start-up untouched.

**What it would fix.** One place to teach a new construct (AST → `fogu` dialect); the
others see it through the IR or reject it with one message. The escape analysis and type
inference become passes over SSA instead of AST walks, and the JIT and the `mcu` compiler
read their results instead of recomputing them. Phase 5 (JIT from bytecode) becomes "JIT
from `fogu.num`", and the VM compiler and the JIT stop diverging.

**Use the `pliron` crate or write a small IR?**

| | `pliron` 0.20 | Own minimal IR |
| --- | --- | --- |
| Pure Rust (rule for new `lang/` dependencies) | yes (core crate) | yes |
| Verification, passes, rewrites, dialect conversion, text format | ready | to write |
| Arena + `RefCell` + `Ptr` per entity | per-entity overhead to measure | can be shaped for Fogu (flat vectors per function) |
| Interfaces must live in the op's crate | constrains splitting `fogu-core` / `fogu-std` / `libs/mcu` | no constraint |
| Stability | "under active development"; CubeCL 0.11 is on 0.19 while Pliron is on 0.20 | under Fogu's control |
| Build time and binary size | unknown: to measure | small |

Neither is chosen here. The spike in §7 measures the first column; if Pliron costs more
than the budget in §7, the IR is written in-house **with Pliron's shape** (ops, regions,
blocks, SSA values, dialects, verified passes), which is the part worth copying.

**Five questions.** (1) Execution model: unchanged — the IR is a compilation step, the
interpreter remains the reference. (2) Isolation and efficiency: per-worker, built only
for hot functions. (3) Performance: must be proven — IR construction is extra work before
compiling; the JIT's compile times (`--jit-debug`) are the baseline. (4) Complexity: large;
justified only if it *removes* the per-engine AST walks rather than adding one more.
(5) Identity: Cranelift and the IR stay implementation details, as the principles require.

### 5.2 GPU kernels in a Fogu subset, through CubeCL — *a library*

**What.** `libs/gpu`, built like `libs/mcu`: a Fogu subset (functions over sized lists
`list<f32>`, `list<i32>`, `list<u32>` …, numbers, `for`, `if`, `match`) compiled to a
kernel and run on a device. The Fogu side could read:

```fogu
import gpu from "gpu"

// a kernel: one call per element; `gpu.pos` is CubeCL's ABSOLUTE_POS
fn saxpy(a: float32, x: list<f32>, y: list<f32>, out: list<f32>) {
    const i = gpu.pos
    if i < x.len() {
        out[i] = a * x[i] + y[i]
    }
}

const dev = gpu.device()?                     // wgpu by default; cuda / hip / cpu when built in
const out = dev.run(saxpy, [2.0, xs, ys, zs], { units: xs.len() })?
```

**How it maps onto CubeCL.**

| CubeCL | Fogu |
| --- | --- |
| `#[cube]` function → Rust code that builds IR | the Fogu kernel's AST (or its `fogu.num` IR, if 5.1 exists) lowered to CubeCL's dialect at run time — the same "build IR when called" model, without the Rust macro |
| comptime parameters | arguments marked constant at `dev.run` time (sizes, flags): one kernel per variant, cached |
| `Vector<F, N>` | chosen by the library from the list length and the device |
| compiled-kernel cache, autotune results | kept under `$FOGU_HOME/gpu/` per device, like the desktop host cache |
| `Client` / `Handle` | a native object; sized lists already store raw numbers (`runtime/array.rs`), so a transfer is a copy of their buffer, not a conversion per element |

**Runtime rules it must keep.** `Value` is not `Send`: device work runs off the
interpreter thread with `rt::offload` and a `sched::IoGuard`, and the task waits
cooperatively, as every other blocking native does. Each worker opens its own device
client (isolation). Errors (no device, a kernel the target cannot compile, out of memory)
are error values, not panics.

**Dependencies.** In `libs/`, so the pure-Rust rule does not apply, but the cost still
matters to users: `cubecl-wgpu` (Vulkan / Metal / DX12 / WebGPU through the system's
drivers) needs no LLVM; `cubecl-cuda`, `cubecl-hip` and `cubecl-cpu` go through LLVM
(prebuilt, fetched at build time) and would be optional builds. Like the desktop hosts,
the library would ship prebuilt native parts so users need no Rust.

**Open risk.** Building CubeCL IR *without* its macro, from a program that only exists at
run time, depends on how public and stable `cubecl-ir`'s construction API is (`Scope`,
`ExpandValue`, the dialect modules). The sources read do not confirm that it is meant for
outside use, and the project is alpha. The alternative — Fogu → WGSL / SPIR-V text written
by the library itself — loses CubeCL's targets, autotune and optimizer, but has no such
dependency. A prototype has to decide.

### 5.3 Smaller ideas to borrow

- **Variants instead of branches (comptime).** CubeCL generates one kernel per comptime
  value. The JIT already specializes per argument type; the same could apply to a
  *constant* argument (a loop bound, a flag) when a function is called with the same one
  repeatedly. Only worth it with a benchmark of `bench/` that gains from it.
- **Dialect conversion as the shape of `fogu mcu build` and `fogu build --minimal`.** The
  `mcu` compiler's "anything outside the subset is an error with its line" is a
  conversion that fails on illegal ops. With 5.1 it becomes a legality check over the IR,
  and its type checker a pass.
- **A text form of the IR** (`fogu check --ir`, like `--escape`): what an engine received,
  for debugging the JIT and the VM, with round-trip tests in `tests/`.
- **One device/target abstraction for `mcu`, `fpga` and `gpu`.** CubeCL's
  `Client` / `Handle` / `Server` split (a program talks to a device through one API whatever
  the backend) is a useful model for the hardware libraries, which each have their own today.

## 6. What not to adopt

- **Replacing the interpreter as the semantic reference** or making every program go
  through an IR at start-up: start-up is 2.6 ms for a small script and must stay so.
- **LLVM in `lang/`.** `pliron-llvm` needs LLVM 23 installed; the CubeCL LLVM backends
  fetch one. It breaks the pure-Rust rule for `lang/`, the static single-file
  executables and the size of the core runtime (16 MB). Cranelift stays the native code
  generator of the runtime.
- **CubeCL inside `lang/`.** Alpha, breaking changes between minor versions, GPU drivers:
  it belongs in a library a program chooses to import.
- **MLIR-scale generality.** Dialects only where an engine needs them; one way to do a
  thing (the simplicity fundamental).

## 7. A plan, if it goes ahead

Nothing before the stabilization phase ends. Each step has an exit condition; failing it
stops the work and the result is written down in `docs/analysis.md`.

| Step | Work | Exit condition |
| --- | --- | --- |
| 0. Spike (outside the tree) | Represent the JIT's numeric subset (`bench/fib`, `loop`, `mandel`) in Pliron: build, verify, one pass, print | release build time +≤ 10%, binary +≤ 1 MB, IR construction ≤ 20% of the current JIT compile time of those functions; otherwise an own IR with Pliron's shape |
| 1. `fogu.num` | The JIT compiles from the IR instead of the AST, for its whole current subset | every `tests/spec` file gives the same output; no `bench/` program slower than the previous release (`bench/cmp.py`); `jit.rs` smaller than before |
| 2. `mcu` on the IR | `libs/mcu/tool` lowers from the IR | the 87 tool tests and 47 simulator tests pass; a new AST construct needs no change in the tool to be rejected cleanly |
| 3. `fogu` dialect + passes | escape analysis and resolver types as passes; VM from the IR | `tests/stress/scopes_diff.py` clean; `fogu check` output unchanged |
| GPU (independent) | `libs/gpu` prototype: `saxpy`, a reduction, a matmul on `cubecl-wgpu` and `cubecl-cpu` | same results as the Fogu code on the CPU; a measured speed-up on this machine; the IR-construction question of §5.2 answered |

## 8. Open questions

1. Can a program that exists only at run time build CubeCL IR through a supported API, or
   only through the macro?
2. What does Pliron cost per operation (arena slot + `RefCell` + linked-list links)
   compared with the JIT's current direct AST → Cranelift path?
3. Can Pliron's same-crate rule for interfaces live with Fogu's split
   (`fogu-core`, `fogu-std`, `libs/mcu`)?
4. Would CubeCL and Fogu agree on one Pliron version, or would a GPU library carry two?
5. Is the JIT's deoptimization (restore at the start of an iteration) expressible as IR
   ops cleanly, or does it stay a Cranelift-level concern?

## Sources (read 2026-12-01)

- CubeCL: <https://github.com/tracel-ai/cubecl> (README), the CubeCL book
  (<https://burn.dev/books/cubecl/>, comptime chapter), <https://docs.rs/cubecl-ir> and
  <https://docs.rs/cubecl-runtime> (0.11.4).
- Pliron: <https://github.com/pliron-org/pliron> (README, `Cargo.toml`, wiki:
  Introduction, Comparison, Interfaces, Declarative Syntax), `pliron-llvm/README.md`,
  <https://docs.rs/pliron> (0.20.0) and `pliron-derive`.
- Fogu: `docs/jit.md`, `docs/bytecode.md`, `docs/architecture/engineering-principles.md`,
  `docs/architecture/memory-scopes.md`, `libs/mcu/tool/src/compiler.rs`, `libs/fpga/README.md`.

Not read: the CubeCL book's chapters on types and vectorization (the full list of element
types), CubeCL's optimizer passes, Pliron's Context/Value/Region API pages. Statements
about those are left out rather than guessed.
