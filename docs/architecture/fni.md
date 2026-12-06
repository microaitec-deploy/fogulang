# FNI — Fogu Native Interoperability

| | |
| --- | --- |
| **Purpose** | One model for everything Fogu shares with native code: functions, callbacks, pointers, addresses, struct layouts |
| **Kind of change** | A library boundary (`fogu:ffi`). No change to the language, to `Value` or to the engines |
| **Status** | Implemented in `crates/fogu-std/src/native/base/ffi.rs` and `ffi_ptr.rs`; tests `tests/spec/ffi*.fg` |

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
