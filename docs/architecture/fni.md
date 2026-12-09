# FNI — Fogu Native Interoperability

| | |
| --- | --- |
| **Purpose** | One model for everything Fogu shares with native code: functions, callbacks, pointers, addresses, struct layouts |
| **Kind of change** | A library boundary (`fogu:ffi`). No change to the language, to `Value` or to the engines |
| **Status** | Implemented in `crates/fogu-std/src/native/base/ffi.rs` and `ffi_ptr.rs`; tests `tests/spec/ffi*.fg`. §1–§6 describe what exists; **§7 is a design for 0.8.11 and is not implemented** |

## 1. The rule

Low-level access enters Fogu through `fogu:ffi` and nowhere else. The language has no
pointer type, no address-of operator and no manual memory: a pointer is a **native
object** made by the module, like a socket or a file. A program that does not import
`fogu:ffi` cannot read or write raw memory.

This is how the capability is added without fragmenting the language
(`FOGU_VISION.md`, "Growing without fragmenting"): a script, a server and a binding to
a C library are written in the same Fogu; only the binding names types of C.

## 2. Types

One table of type names for the whole module (`Ty`, sized numbers from `ops::Sized`):

| Name | Meaning |
| --- | --- |
| `i8 i16 i32 i64 u8 u16 u32 u64 isize usize bool f32 f64` | numbers of that size |
| `ptr` | an untyped address (an int, `nil` for NULL, a Buffer, a Callback, a Pointer) |
| `*T` | a pointer to a `T`: `*i32`, `**u8`, `*void` (up to 8 levels) |
| `str` | a NUL-terminated copy going in; a C string read coming out |
| `buffer` | the address of a Buffer's bytes |
| `void` | no result |

`*T` is accepted wherever a type is: arguments and results of `lib.func`, arguments of a
callback, `ffi.read` / `ffi.write`, struct fields. As a result, `*T` gives a `Pointer`
(`nil` for NULL) instead of an int.

## 3. Pointers and addresses

A `Pointer` is an address, the type it points to, and **where the memory came from**:

| Origin | Made by | Checks |
| --- | --- | --- |
| owned | `ffi.new(type, count = 1)`, `Struct.new()` | every read and write is inside the block; use after `ffi.free` is an error; freed when nothing holds it |
| a Buffer | `ffi.ptr(buffer)` | inside the buffer; the pointer keeps the buffer alive |
| raw | `ffi.ptr(address, type)`, a `*T` result, a callback argument, `lib.addr` | none: Fogu cannot know the size of memory it did not make |

`p.address` is the address as an int; `ffi.addr(x)` gives the address of a Pointer, a
Buffer or a Callback as an int (`lib.addr(symbol)` that of a function or a global). `p.add(n)` moves by `n` elements and keeps the
origin, so arithmetic on memory Fogu made stays checked. `p.cast(type)` changes the type
only. `p.read(i)` / `p.write(v, i)` index like C (`p[i]`).

The checks are what "Safe" means at this boundary: memory Fogu allocated cannot be
overrun or used after it is freed by a Fogu program. Memory C handed over is C's
contract, and the reference says so.

## 4. Structs

`ffi.struct([[name, type], …])` computes a C layout (natural alignment, trailing
padding): fields are scalars, `*T`, `[type, n]` arrays or other structs. `S.new(count = 1)`
gives a Pointer to zeroed instances; `S.read(p, i = 0)` / `S.write(p, map, i = 0)` read and
write a whole instance as a map, `S.get(p, field, i = 0)` / `S.set(p, field, v, i = 0)` one
field; `S.ptr(p, field, i = 0)` is a Pointer to a field; `S.size`, `S.align`, `S.fields`,
`S.offset(field)`. A struct can also live in a Buffer (`ffi.alloc(S.size)`).
The layout is data: nothing is generated or compiled.

## 5. What it costs

- Nothing for a program that does not use it: `Pointer` and `Struct` are objects of the
  module; `Value` is unchanged (24 bytes); no engine knows about them.
- A function whose signature has no `*T` keeps its direct entry for compiled code. A
  `*T` result goes through the general call (one object is made for the result).
- A checked read is one comparison against the block's size.

## 6. Not done

- Passing structs **by value** to C functions (only by pointer).
- Unions and bit-fields (use `[u8, n]` and read the bytes).
- Variadic C functions beyond what the stub's fixed signature expresses.
- 32-bit ARM uses the precompiled call table: no `f32` arguments, no callbacks.

## 7. Completing FNI: ABI and memory rules (design for 0.8.11 — nothing below is implemented)

§6 lists four gaps. They are one problem: `fogu:ffi` knows how a *scalar* travels (an integer register or a
float register, `ffi_stub::Kind`) and nothing about how an *aggregate* does. Closing them starts from the
rules, not from the stubs: what a C type is in memory, who owns it, and how each platform passes it.

### 7.1 The platforms and what generates their calls

| Target (released) | C ABI | Calls made by |
| --- | --- | --- |
| Linux x86-64, macOS x86-64 | System V AMD64 | Cranelift stub |
| Windows x86-64 | Microsoft x64 | Cranelift stub |
| Linux ARM64 | AAPCS64 | Cranelift stub |
| macOS ARM64 | AAPCS64 with Apple's differences (variadic arguments on the stack; stack arguments packed to their size) | Cranelift stub |
| Linux ARMv7 | AAPCS32, hard-float (VFP) | precompiled table `ffi_calls.rs` |
| Windows x86 (32-bit) | cdecl / stdcall | to be confirmed: the code falls back to the table wherever `cranelift_native` has no backend, and nothing tests it |

Cranelift lowers a *signature of scalars* to an ABI. It does not know C aggregates: classifying a struct
into registers or memory is the caller's work on every platform. That classifier is the centre of this
part of the cycle.

### 7.2 Representation and layout

A C aggregate in Fogu stays what it is today: bytes in a block (`S.new()`, a Buffer, memory C gave), read
and written through a layout that is data. Three additions, all in the layout, none in the call path:

- **Unions**: `ffi.union([[name, type], …])`: size = the largest member rounded up to the alignment,
  alignment = the strictest member's; every field at offset 0. `U.read` cannot know which member is live:
  it reads the member asked for (`U.get(p, field)`), and reading the whole union as a map is refused.
- **Bit-fields**: a field `[name, type, bits]`. Allocation follows the platform's C compiler: the Itanium
  rules (GCC / Clang: a bit-field goes in the current unit of its declared type if it fits, with the
  `:0` and alignment special cases) and Microsoft's (a new unit when the declared type changes size) differ,
  so the layout takes the platform's rule and accepts `{ abi: "gcc" | "msvc" }` to describe a library built
  with the other compiler. A bit-field is read and written by shift and mask of its unit; `S.ptr(p, field)`
  of a bit-field is an error (it has no address).
- **Packing and alignment**: `{ pack: n }` (`#pragma pack`, `__attribute__((packed))`) on a struct.
  Alignment above 16 and `long double`, `_Complex`, vector types (`__m128`) and flexible array members by
  value are refused at declaration with a message that says so — not approximated.

The layout is verified against a C compiler, not against expectations written by hand (§7.6).

### 7.3 Structs and unions by value

Declared by using the layout as a type: `lib.func("area", [Rect], "f64")`, `lib.func("make", ["i32"], Rect)`.

| Direction | What the program passes or gets | Ownership |
| --- | --- | --- |
| argument | a Pointer to an instance, or a map (written to a temporary) | the bytes are **copied** at the call; C cannot keep them |
| result | a new owned Pointer to a copy of what C returned | Fogu's; checked like any `S.new()` block |
| callback argument | a raw Pointer valid **only while the callback runs** | C's; `S.read` to keep the values |
| callback result | a Pointer or a map, copied out | — |

How the copy travels is the classifier's result, per ABI (the rules are the published ABIs; the prototype's
first job is to reproduce them and to be checked against a compiler):

- **System V AMD64**: up to 16 bytes, classified eightbyte by eightbyte (INTEGER or SSE; a union merges its
  members' classes) and passed in those registers; larger, or unaligned fields, in MEMORY (a copy on the
  stack as an argument; a hidden pointer for a result).
- **Microsoft x64**: sizes 1, 2, 4, 8 in one integer register; anything else by a pointer to a caller's
  copy; results the same through a hidden pointer.
- **AAPCS64**: a homogeneous float aggregate (1–4 members of one float type) in vector registers; other
  aggregates up to 16 bytes in integer registers; larger by a pointer to a caller's copy; large results
  through `x8`. Apple's variant where it differs.
- **AAPCS32 (VFP)**: homogeneous float aggregates in VFP registers; others in `r0–r3` and the stack; results
  larger than 4 bytes through a hidden pointer.

Questions the prototype answers before the design is fixed:

1. What Cranelift 0.136 offers for each case (`ArgumentPurpose::StructReturn`, `StructArgument`, the
   per-platform `CallConv`), verified by generated code on each target — not assumed from its documentation.
2. Whether a function with a by-value aggregate can keep the direct entry for compiled code (§5) or always
   takes the general call. The default answer is the general call; the cost is measured.
3. The cost for programs that pass no aggregate: none is acceptable (the stub cache key grows; the scalar
   path must generate the same code as today — compared).

### 7.4 Variadic C functions

`lib.func("printf", ["str", "...", "i32", "f64"], "i32")`: the types after `...` are what **this binding**
passes; another combination is another binding of the same symbol. Explicit, one stub per combination, no
types guessed from Fogu values at the call (an int could be `int`, `long` or `size_t`).

- C's default promotions are applied to the declared variadic types and reported: `f32` after `...` is an
  error that says "a float is passed as f64 to a variadic function"; integers narrower than `int` likewise.
- Per ABI: System V needs the number of vector registers used in `al`; Microsoft x64 passes a variadic float
  in both the float and the integer register; Apple ARM64 passes every variadic argument on the stack;
  AAPCS64 on Linux passes them as named ones. Whether Cranelift can express each (and how) is prototype
  question 4; where it cannot, the stub is not generated and the declaration is an error — never a call that
  might work.
- Aggregates as variadic arguments: refused in this cycle.

### 7.5 32-bit targets without a code generator

The table of `ffi_calls.rs` cannot grow to `f32` and to callbacks: it is combinatorial, and a callback needs
an address per closure. The proposal:

- **Calls**: one hand-written routine per 32-bit ABI (`global_asm!`), driven by a descriptor — values for
  the core registers, for the VFP registers, and for the stack. The same classifier as §7.3 fills the
  descriptor, so the rules live in one place.
- **Callbacks**: a fixed pool of precompiled entry points (each knows its index and jumps to the common
  dispatcher). No memory is made executable at run time; the pool's size is a documented limit
  (`ffi.callback` returns an error when it is exhausted, and a freed callback returns its slot).
- The table stays until the routine passes the same tests on real hardware.

### 7.6 Acceptance tests

- A C file of the repository (`tests/ffi/abi.c`) compiled by the platform's compiler during the tests
  (skipped with a visible notice where there is none — never silently). It exports, for every case, a
  function that takes or returns the aggregate and a table of `sizeof`, `alignof` and `offsetof` — and, for
  bit-fields, the bytes of a struct after each field is set — computed **by the compiler**.
- Layout: `S.size`, `S.align`, `S.offset(f)` and the bit-field bytes equal the compiler's, for generated
  structs as well as the hand-written ones (a generator of random field lists, as `tests/stress/scopes_diff.py`
  does for scopes: differences are counted, not sampled by eye).
- By value: every size from 1 to 33 bytes, all-int, all-float, mixed in each eightbyte, nested, with arrays,
  homogeneous float aggregates of 1–4 members, unions; as argument in each position 1–10 (to cross from
  registers to the stack), as result, through a callback in both directions.
- Variadic: integer and float counts across the register limits, each compared with what C received.
- Memory: a by-value result is checked and freed like any owned block; a callback's argument used after the
  callback returned is documented as undefined (it is C's memory) and not tested as if it were safe.
- Each on every released target. A target where the tests have not run is listed as **not tested** in the
  maturity matrix; "it compiles" is not a state.

### 7.7 Order and maturity

| | Milestone | Depends on |
| --- | --- | --- |
| F1 | layout: unions, bit-fields, packing; the compiler-checked layout tests | — |
| F2 | aggregates by value on x86-64 (System V, then Microsoft) | F1, prototype questions 1–3 |
| F3 | aggregates by value on ARM64 (Linux, then Apple) | F2; a real ARM64 Linux machine |
| F4 | variadic functions | F2 |
| F5 | 32-bit ARM: `f32`, callbacks, aggregates | F2's classifier; ARMv7 hardware or an emulator, stated which |

Each is recorded as implemented / tested / measured / validated separately and per target. "Validated"
needs a real library used through it (candidates: SQLite's C API for callbacks and pointers; a library with
by-value structs such as raylib's `Vector2` / `Color` or the Win32 `POINT` / `RECT` calls).
