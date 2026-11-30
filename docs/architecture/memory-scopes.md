# Memory without a collector: Rust's ownership with Goose's scopes

Status: **design, not implemented** (2026-11-29). It changes a fundamental (the memory model), so
by `engineering-principles.md` nothing of it lands without the measurements and the full suite
each phase below names. No garbage collector or cycle collector is part of it, now or later.

## The problem

Fogu values are reference counted (`Rc<RefCell<…>>`, `value.rs`). That gives Rust's guarantees and
frees a value the moment its last reference goes, with no pauses. It costs two things:

1. **Reference-count traffic.** Every read of a variable clones its `Value`
   (`Environment::get_sym` → `v.clone()`): an increment now, a decrement when the temporary dies.
   A loop that reads a list ten million times does twenty million count updates that change
   nothing.
2. **Cycles leak.** A value that refers back to itself is never freed. The closure case is
   handled (`ScopeEnd` / `Environment::break_cycles`, `closure-cycles.md`); a map that refers back
   to its parent through another map is not (FoguOne measured 200,000 such cycles keeping
   147 MB). Today it is a documented usage rule.

## What the two models bring

**Rust** (what Fogu already has): ownership. A value has one owner; a *move* hands it over
without touching a count; a *borrow* reads it without owning it; `Rc` is the exception for what
really is shared.

**Goose** (Wouter van Oortmerssen, https://aardappel.github.io/goose/): no heap, no GC, no
reference counting. Every value lives inline, owned by a variable, on data stacks the compiler
manages; *memory is freed when its scope ends* — a million nested elements in one store. Each
reference has a static *root*, the variable that bounds its target's lifetime, and the compiler
infers it, so the programmer writes no annotations. The price: no escaping closures, no shared
mutable data across threads, recursive functions cannot keep growing data across a call, and
the programmer chooses array kinds that encode growth.

Fogu cannot take Goose whole: it has escaping closures, `fg` tasks that capture values, channels,
maps shared by handlers, `fogu:vm` and dynamic types. It can take Goose's central idea — **most
values never leave the scope that made them, and the compiler can know which** — and use Rust's
reference counting only for the rest. Go's escape analysis is the same question asked for the
same reason (stack instead of heap); here the answer decides *ownership* instead.

## The design: three tiers, chosen by the compiler

| Tier | What | Who decides | Cost |
| --- | --- | --- | --- |
| **0 — inline** | `nil bool int float duration`, strings up to 15 bytes, `list<u8>`…`list<f64>`, the number fields of a struct layout | the value's type (already today) | no allocation, no count |
| **1 — scoped** (Goose) | a list, map, buffer, struct or string a function makes and that never leaves it | escape analysis in the resolver | reads borrow (no count); at scope end it is cleared, so a cycle inside it cannot survive |
| **2 — shared** (Rust `Rc`) | everything else: returned, stored in something that outlives the scope, captured, sent, or not provable | the default | today's reference counting, with moves on the last use |

A value is Tier 2 unless it is proven Tier 1. An analysis that knows nothing about a program
leaves it exactly as it runs today: **the design can only remove work, never add it.**

### Escape analysis (resolver, per function)

A local `x` that holds a container made in this function **escapes** — becomes Tier 2 — when any
of these happens to it, or to a local it was copied into:

- it is returned, or is part of a returned value or tuple;
- it is stored into a field, an index or a map entry of a value that is not itself a Tier 1 local
  of the same scope (or of an inner one);
- it is captured by a function literal, an arrow function, `fg`, or `defer` (whose arguments live
  until the function ends);
- it is sent on a channel, given to a `sync.Worker`, or stored in a module-level variable;
- it is passed to a Fogu function whose parameter is not known to stay inside that function
  (phase 4 adds per-function summaries; until then every call to Fogu code makes its arguments
  escape);
- it is passed to a native function not on a list of **non-retaining** natives (`print len str
  typeof json.stringify`, string and list methods that return new values…; each entry written next
  to the native with a test);
- the function uses `fogu:vm` `eval`, or anything the resolver cannot see through: then nothing in
  that function is Tier 1.

The analysis is conservative on purpose: a missed Tier 1 value costs what it costs today.

### Scope end (Goose's "freed when its scope ends")

At the end of the scope that owns a Tier 1 value, the runtime **clears** it (`Vec::clear`,
`HashMap::clear`, the fields of a struct set to `nil`) before dropping its binding. Its children
are dropped with it; a child that is itself shared (Tier 2, its count above one) just loses one
reference. Any cycle that ran through the cleared value is broken there, deterministically, in
time proportional to that value — not a collector, which would search the heap for unreachable
values; this only empties what the compiler proved nobody else can see.

This is how the `ScopeEnd` closure case already works (`closure-cycles.md`); the design widens it
from closures to every proven-local container. The FoguOne pattern (a request handler that builds
a map of maps with back-links and answers with a string) becomes freed per request.

Memory safety does not rest on the analysis: Tier 1 values are still `Rc` inside (Rust's
guarantees hold whatever the analysis says). A wrong "does not escape" could only empty a value
that someone else still reads — a wrong result, never a dangling pointer. Two nets catch it:

- `FOGU_ESCAPE_CHECK=1` (always on in `cargo test`): before clearing, a Tier 1 value must have a
  count of exactly what its owner and the in-scope cycles explain; otherwise the run stops with
  "escape analysis: '<name>' escaped at line N" — a compiler bug with its place.
- `fogu check --escape` lists, per function, which locals are Tier 1 and why the others escaped:
  the analysis is reviewable, and the tests pin its answers.

### Moves on the last use (Rust's move)

The resolver already knows every read of a local. It marks the **last use** of a local in a
straight-line path (not inside a loop that reads it again, not in a branch with a later read). The
interpreter and the VM then *take* the value out of its slot instead of cloning it: no increment,
no decrement. `xs = xs.push(v)`-like updates, values passed on to a call and returned locals stop
touching counts. A JIT already keeps numbers unboxed and gains nothing here.

### Borrowed arguments

A Tier 1 value, or any local, passed to a non-retaining native is passed as a borrow (`&Value`)
instead of a clone. Native functions already take `&[Value]`; the change is in how the
interpreter builds the argument list for those calls.

## What is not taken from Goose, and why

- **No heap at all / data stacks with bump pointers.** Fogu's containers grow and are shared by
  tasks; a bump region would need its own list and map types (Rust's `allocator_api` is not
  stable). Kept as a measured research step (phase 5), only if the profile after phases 1–4 shows
  allocation, not counting, dominates.
- **Root-specialized functions.** Goose compiles one copy of a function per root combination.
  Fogu starts in milliseconds and runs from source; summaries per parameter (phase 4) give the
  same information without copies.
- **No aliasing rules.** Fogu already allows aliasing through `Rc`/`RefCell`; nothing changes
  for the programmer. No annotations, no new syntax, no new error the program can hit: a value
  the compiler cannot prove local simply stays shared.

## Phases, each measured against the previous release

Each phase is its own commit series, with `bench/cmp.py` on every program of `bench/` (interleaved
runs, minimum wall time; stays ≤ 1.5× Go and never slower than before), peak memory, and the full
suite on the three engines.

1. **Analysis only.** Escape analysis in the resolver, `fogu check --escape`, tests that pin its
   answers on `tests/spec` and `bench/`. No runtime change. Measure: `fogu check` time and
   start-up (the analysis runs before every program: it must not slow `bench/startup.fg`).
2. **Scope-end clearing of Tier 1 values** in the interpreter, with `FOGU_ESCAPE_CHECK`. Measure:
   a new `bench/cycles.fg` (the FoguOne back-link pattern, 200,000 requests: today 147 MB kept,
   target ~0), and no change on the others.
3. **Moves on the last use** in the interpreter and the VM. Measure: count updates per run (a
   counter under `--features startup-trace`), `bench/records.fg`, `maps.fg`, `orders.fg`,
   `wordfreq.fg`.
4. **Per-function parameter summaries and borrowed arguments**: more values stay Tier 1 across
   calls to Fogu functions; non-retaining natives get borrows.
5. **Research, only if 1–4 leave allocation as the hot spot:** a per-task region for the backing
   storage of Tier 1 containers, reset in one store at scope end (Goose's data stacks).

A phase whose regression cannot be removed is not merged; the documentation (`docs.html`
"Runtime architecture", `closure-cycles.md`) changes only with what has landed.

## Open questions

- Where exactly a loop body's Tier 1 values are cleared: at every iteration (the `LoopScope`
  reuse of `environment.rs` must still reuse scopes) or at the end of the loop.
- `fg` tasks: a value captured by a task is Tier 2 today by the rules above; a summary saying "the
  task finishes before the scope ends" (a `sync.WaitGroup` waited on in the same scope) could keep
  it Tier 1 later.
- Struct methods: `this` is a parameter like the others; methods that store `this` somewhere make
  it escape.
