# Design note: copies — `clone()` and `deepClone()`

Status: implemented (0.8.10) · `crates/fogu-core/src/native/collections.rs` (`deep_clone`, the
`clone` / `deepClone` methods) · `fogu check` W0007 (`runtime/resolver.rs`) · test
`tests/spec/copies.fg`, `tests/spec/copies_graph.fg`.

## Problem

`const` freezes everything it holds (0.8.9, `const-freeze.md`). The way out is a copy, and the
copy Fogu had was `map.clone()`: one level. Its nested lists and maps are the *same* values,
still frozen, so this fails when it runs:

```fogu
const cfg = { port: 8080, tags: ["web"] }
let mine = cfg.clone()
mine.port = 9090          // fine: the copy's own key
mine.tags.push("api")     // error: cannot change a value held by a const
```

Lists had no `clone()` at all (`slice()` was the idiom), and the one deep copy,
`types.clone` in `fogu:types`, shared sized lists (`list<u8>`…) and tuples with the original.

## The contract

| | `x.clone()` | `x.deepClone()` / `types.clone(x)` |
|---|---|---|
| receiver | map, list, sized list | map, list, sized list (`types.clone`: any value) |
| depth | one level: a new container of the same elements | every level |
| frozen? | the new container is not; elements keep their state (an element of a const is still frozen) | nothing in the copy is frozen |
| shared references | — (elements are the originals) | kept: a list reached twice is copied once, and both places hold that one copy |
| cycles | — | kept: a value that contains itself is copied as such, in finite time |
| str, numbers, bool, nil, duration, range | shared (they cannot change) | shared |
| buffers | shared | copied |
| struct instances | shared | copied (same struct type, every field deep-copied) |
| tuples | shared | a new tuple of deep copies (a tuple cannot change, but it can hold a list that can) |
| functions, closures, errors, channels, modules | shared | shared: a closure keeps the variables it captured |
| native objects (a connection, a file, a server, an image…) | shared | shared: a handle to something outside the program has no copy. Copy one with its own method when it has one (`image.clone()`, `date.clone()`) |

Rules behind it:

- **A copy is yours.** No container a copy makes is frozen, whatever the original was. This is
  what makes `const` usable: keep the constant, change a copy.
- **`clone()` stays shallow.** It is the cheap copy and the one programs already use; making it
  deep would silently copy large trees on every call. A shallow copy of a `const` is changeable
  at its first level only — `fogu check` says so when a program writes deeper (below).
- **Identity inside the copied value is preserved, not identity with the outside.** The deep
  copy is a graph copy: the shape of references (sharing, cycles) is the same, none of it points
  back into the original.
- **Native values are not copied.** They are not Fogu data: a socket or a database pool has no
  meaningful copy, and an implicit one would be a resource leak.
- Struct methods: a struct has no `deepClone()` of its own (`types.clone(x)` copies one), and it may
  declare a `clone` or `deepClone` method: called on the instance, the struct's method wins (it is
  called like any method). Reached *inside* another value being deep-copied, an instance is copied
  field by field, without calling it: the copy is a graph copy, and running Fogu code in the
  middle of one could change the graph it is copying. A struct whose method allocates something
  outside the program (a file, a connection) should say so in its own documentation.

## `fogu check`

W0007 ("const … is changed") warned about writes through the const's own name. It now follows
the value into other names, so the cases that surprised in 0.8.9 are reported before the program
runs:

- `const t = xs[i]`, `const c = cfg.db`, `for x in xs` over a const: `t`, `c`, `x` are parts of
  the const; a write through them is reported.
- `let mine = cfg.clone()`: a write at the first level of `mine` is fine; a write below it
  (`mine.tags.push(…)`, `mine.db.port = …`) is reported, with the hint to use `deepClone()`.
- `cfg.tags.push(…)` on a const map or list (before: only `cfg.push(…)`).
- A name assigned again (`t = []`) stops being a part of the const.

The check is conservative in the usual way: a value it cannot follow (returned by a function,
passed as an argument) is not reported, and the runtime error remains the guarantee.

## Depth and failure

The copy walks the value with its own work list, not with recursion: a list nested a million
levels deep is copied on a task's 32 MB stack too (`copies_graph.fg` copies 100 000 levels inside
a task). Only tuples inside tuples recurse, a nesting a program writes by hand.

The copy is built before it is returned: a program never sees a half-made copy. If memory runs
out on the way, the process stops, as with any other allocation in Fogu; there is no partial
result to observe.

Known gap, older than this note: *freeing* a list nested about a million levels deep inside a
task overflows the task's stack (0.8.8 too), with or without a copy; the main thread, with its
own large stack, is not affected.

## Cost

`clone()` and `deepClone()` cost what they copy; neither touches any other operation. The deep
copy keeps a table of the containers copied so far (one entry per container), which is what
sharing and cycles need.
