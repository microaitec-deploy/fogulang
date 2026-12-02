# `fogu build --build`: programs compiled ahead of time

| | |
| --- | --- |
| **Purpose** | Compile a Fogu program to machine code when it is built, instead of when it runs |
| **Kind of change** | Architectural: a new way a program reaches the processor |
| **Status** | **First version implemented (0.8.8, 2026-12-02): §7.** Functions whose parameter types are declared are compiled when the program is built and stored in the executable; everything else runs as with `--compile`. The rest of this note is the design it grew from; §7 says what was decided and what is still open |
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

## 7. The first version (`fogu build --build`, 2026-12-02)

What steps 2 to 5 became, once FIR was what the JIT compiles from.

### 7.1 The principle: the same pipeline, run earlier

Code compiled ahead of time is made by the pipeline the JIT uses — lowering, passes,
facts, `fir.num`, Cranelift — run when the program is built. It is used at run time for a
function **only if the pipeline's input is the same**: its `fir.core` unit and its facts
are fingerprinted when the code is made, and again, from the real bindings, when the
function is first needed (`fogu_fir::aot::fingerprint`). So nothing here is a second
reading of the language, and stored code that does not match the program is not a wrong
result: it is simply not used, and the function is compiled as always.

### 7.2 What is decided

| Question of §3 and §6 | Decision |
| --- | --- |
| types known at build time (step 2) | a function whose every parameter is declared `int`, `float` or `bool` is compiled for those types. No guessing, no profile run: a build must not run the program |
| what the names are bound to | the program is not run, so each file's bindings are mirrored from its text: the built-ins, `import … from "fogu:math"`, the functions declared at the top of the file, the constants declared there with a number or a bool (`toolkit/build.rs`, `native_set`). The mirror may be wrong — a name redefined at run time, a constant computed — and it does not matter: the fingerprint is taken from the real bindings |
| the calling convention (step 3) | the JIT's: the context (`JitCtx`), the helpers by name. Stored code holds no address of the process that made it — the stack limit is read through the context (`JitCtx::stack_limit`), a helper or a function of `math` is a relocation by name (`jit::math_symbols`). What would need such an address is not compiled ahead yet: a text of the program, a native with a typed entry, the error of a sized annotation |
| link or load (step 4, question 2) | **load.** A function is stored as its bytes and its relocations by name (`aot::Blob`), in the bundle; at run time Cranelift's own module defines it from those bytes (`define_function_bytes`) and fills in the addresses. No linker on the build machine, no object files, no new dependency |
| a function that could not be compiled (question 3) | it runs as with `--compile` (interpreted, then compiled when hot). The build lists what was compiled ahead and why each other candidate was not |
| the functions a function calls | compiled with it, into the same set; an entry records which callees, with which types and fingerprints, and they are checked too |
| another platform (`--target`) | the code is for the machine that builds: an executable for another platform carries none, and runs as with `--compile` |
| the flag's name (question 1) | `--build`, as asked for; it implies `--compile` |

### 7.3 What it gives, and what it does not

- A function in the set is native **without Cranelift running for it**: the cost that is
  left is lowering it and fingerprinting it (the check that the stored code is its code).
  How much of a compilation that saves is not measured yet.
- It still becomes native after the interpreter has called it the usual few times: the
  runtime asks for its code when it is hot, as before. Starting native from the first call
  needs the runtime to ask earlier — a change of `jit.rs`, to measure.
- Loops are not in the set (their variables' types come from the running program), nor
  functions without declared parameter types, nor functions of a cycle of calls.
- The JIT and the interpreter are still in the executable: nothing is removed from the
  runtime (§2 "what already exists" still stands).

### 7.4 Tests

`crates/fogu-fir/tests/proto.rs`: stored code loaded into a generator that never compiled
it gives the same results; a damaged set is no set; stored code checks the stack through
the context; the fingerprint changes with the body, the argument types, the checking mode
and each callee; sets joined keep their references. `tests/cli.rs`
(`build_build_stores_native_code_the_executable_uses`): the build reports what it compiled
ahead and why not the rest; the executable gives the interpreter's output and uses the
stored code for the declared functions; the same program built with `--compile` stores
none.

The same test then changes the built executable in place and runs it again: with another
body for one function (the source inside the bundle, same length) that function's stored
code is refused and the output is the changed program's, while an unchanged function still
uses its own; with the set's version altered there is no set at all and the output is the
original's.
