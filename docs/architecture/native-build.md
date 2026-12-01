# `fogu build --build`: programs compiled ahead of time

| | |
| --- | --- |
| **Purpose** | Compile a Fogu program to machine code when it is built, instead of when it runs |
| **Kind of change** | Architectural: a new way a program reaches the processor |
| **Status** | Design note, asked for on 2026-12-01. **Not implemented**. Its first building block exists in the prototype: machine code from `fir.num` ([fir-prototype.md](fir-prototype.md) §15) |
| **Rule** | `fogu build --compile` stays exactly as it is |

## 1. What exists today

| Command | What it produces | How the program runs |
| --- | --- | --- |
| `fogu file.fg` | nothing | the interpreter; hot numeric functions and loops compiled by the JIT (Cranelift) while it runs |
| `fogu build --compile` | the runtime executable with a bundle appended (sources as text, packages, embedded files) | the same: interpreter + JIT, from the bundle. No machine code of the program is made at build time |

So Cranelift is in Fogu only as a JIT, and nothing translates FIR to Cranelift yet: the
prototype of FIR ([fir-prototype.md](fir-prototype.md)) lowers, verifies, specializes and
*evaluates* units; it generates no machine code.

## 2. What `--build` would be

`fogu build --build` produces an executable in which the part of the program that FIR covers
is already machine code:

```text
source ─▶ parser ─▶ resolver ─▶ FIR (fir.core) ─▶ passes ─▶ fir.num ─▶ Cranelift ─▶ object code
                                                                                        │
                                              the Fogu runtime (values, scheduler, I/O, ─┴─▶ executable
                                              standard library, the interpreter for the rest)
```

| | `--compile` (unchanged) | `--build` |
| --- | --- | --- |
| Fogu installed on the user's machine | not needed | not needed |
| The runtime in the executable | yes | yes: compiled code calls it for everything that is not plain numbers |
| The interpreter in the executable | yes | yes, until FIR covers the whole language; it runs what was not compiled |
| Hot numeric code | compiled while the program runs | native from the first instruction: no warm-up |
| The JIT (Cranelift) in the executable | yes | not needed for what was compiled ahead; removable when everything hot is |
| The program's sources in the executable | yes, as text | only for the parts still interpreted |

What it does **not** do, and must not be described as doing: remove the runtime. A program
that uses strings, lists, maps, closures, tasks or I/O needs the runtime's functions whether
its code is interpreted or compiled.

### The size of the executable: what already exists

`fogu build --compile` already chooses the runtime by what the program imports
(`src/toolkit/build.rs`): the standard library is split into areas (`network`, `database`,
`messaging`, `ops`, `hardware`, `ai`, `media`, `rpc`), and a program that imports none of
them gets the `core` runtime — 16 MB instead of 61 MB on Linux x64 — downloaded from the
release or, with `--minimal`, compiled for exactly the areas it uses. The analysis is by
`import`, transitive over the program's files and packages, and conservative (`fogu:vm` can
import anything at run time, so it keeps the full runtime).

What FIR could add to that, later and only with measurements: a finer grain than a whole
area (which natives are reachable), and leaving the JIT — or the interpreter — out of an
executable whose code was all compiled ahead of time. Reducing the runtime and compiling
ahead of time are two independent gains; neither needs the other.

## 3. What it needs, in order

| Step | Work | Depends on |
| --- | --- | --- |
| 1 | **FIR → Cranelift for `fir.num`**, in the JIT: the same output and error messages as today's JIT on every `tests/spec` file, no `bench/` program slower (fir.md §11, step 1) | the prototype (done) |
| 2 | **Types known at build time.** The JIT specializes on the argument types it sees at run time; ahead of time there are none. A unit is compiled for the types the resolver and the FIR inference can prove, with a guard at its entry that falls back to the interpreter otherwise | step 1 |
| 3 | **A calling convention between compiled code and the runtime**: errors (the `JitCtx` of today), the stack limit, calls back into the interpreter, the values of module bindings (the redefinition epoch becomes "the binding was never reassigned", proved or guarded) | step 1 |
| 4 | **Object code and linking**: Cranelift writes relocatable object code (its object back end, a new pure-Rust dependency to measure); the build links it with the runtime. Linking needs a linker on the build machine, or the runtime must load the code itself — to decide by measurement and by what users have installed | steps 2–3 |
| 5 | **`fogu build --build`**: the command, the fallbacks, the report of what was compiled and what stays interpreted | step 4 |
| later | `fir.core` compiled too (values, closures, `?`, `defer`), so less and less is interpreted | its own note |

## 4. Rules it must keep

- `--compile` is not touched: same command, same output, same tests.
- The interpreter stays the semantic reference: a program built with `--build` gives what
  `fogu --no-jit` gives, checked on `tests/spec` like the other engines.
- No new non-Rust dependency in `lang/`; a new pure-Rust one is measured (build time, binary
  size) before it enters.
- No benchmark slower than with `--compile`, and start-up not slower either.
- Cross-compilation keeps working (`--target`), or `--build` says clearly which targets it
  supports.

## 5. The first thing to build

Step 1. Until FIR units can be turned into Cranelift code, there is nothing for `--build` to
write into an executable. Step 1 is also the step that proves FIR removes work from the JIT
instead of adding to it (`jit.rs` must get smaller).

## 6. Open questions

1. The flag's name: `fogu build --build` repeats the word; `--native` or `--aot` say what it
   does. To be chosen before step 5.
2. Link at build time (a linker on the build machine) or load at start (the runtime maps the
   code itself)?
3. What a `--build` executable does for a function it could not compile: interpret it (the
   sources stay inside) or refuse the build?
