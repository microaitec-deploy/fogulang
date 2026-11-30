# Memory without a collector: Rust's ownership with Goose's scopes

Status (2026-11-30): **phase 1 — the analysis — is implemented; nothing else is.** Phase 1 only
answers a question (`fogu check --escape`, `runtime/escape.rs`): no program runs it, and how values
are allocated, counted and freed is exactly what it was. Phases 2–5 are **research on hold**: Fogu is
stabilizing its memory use, and no structural change to the memory system is made in that period.
They change a fundamental (the memory model), so by `engineering-principles.md` none of them lands
without the acceptance criteria below, the measurements and the full suite. No garbage collector or
cycle collector is part of it, now or later.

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
| **1 — scoped** (Goose) | a list, a map or a struct a function makes and that never leaves it (buffers and strings: later) | escape analysis (`runtime/escape.rs`) | reads borrow (no count); at scope end it is cleared, so a cycle inside it cannot survive |
| **2 — shared** (Rust `Rc`) | everything else: returned, stored in something that outlives the scope, captured, sent, or not provable | the default | today's reference counting, with moves on the last use |

A value is Tier 2 unless it is proven Tier 1. An analysis that knows nothing about a program
leaves it exactly as it runs today: **the design can only remove work, never add it.**

### Escape analysis (`runtime/escape.rs`, phase 1 — implemented)

A **candidate** is a local declared with a list literal, a map literal, or `new T()` of a struct
declared once in the file, without a constructor and without `embed`. It **escapes** — is shared,
Tier 2 — when any of these happens to it, or to a value that holds it or that it holds:

- it is returned, or is part of a returned value or tuple; it is exported;
- it is stored into something the function did not make (a parameter, `this`, a module-level
  variable), or assigned to a variable declared outside the function;
- a nested function mentions its name (a function literal, an arrow function, a declared function, a
  struct method): captured — also when the variable gets the value after the function was written;
- it is given to `fg`, sent on a channel, or is the receiver or an argument of a `defer`;
- it is passed to any Fogu function, to a constructor, or to a native not listed as **non-retaining**
  (`print len str typeof int float`, `json.stringify`: the list is `GLOBALS` / `NON_RETAINING` in
  `escape.rs`, and a name only counts as the global or the module when nothing in the file declares
  that name — a closure runs with whatever its scope holds *when it runs*);
- a method is called on it that is not a list or map method: a struct method gets it as `this`;
- its variable is assigned again; it is a module-level variable (the top level never ends);
- code runs on it that no call shows: `==`, `contains` and `index_of` run a struct's `equals`
  method; a list method with a callback (`map filter each find any all reduce sort`) hands every
  element to that function; a map that may hold a function under the name of a map method
  (`m.set = f`) calls it instead of the method. Each of these makes the values involved shared.

What does **not** make it escape:

- being stored in a container of an *outer scope of the same function*, or assigned to a variable of
  one — the row a loop body makes and pushes to a list of the function. It has not left the function:
  it is scoped and **kept** until that outer scope ends (`kept_by` in the answer). Phase 2 must then
  clear it with that scope, not with its own (see "Scope end").
- being read. A read gives one of the function's containers only if one was stored where the read
  looks: `page.title` is not `page.rows`. The analysis knows three places — an element of a list, a
  computed key, each key written in the source — and a read with a written key only finds what was
  stored under that key or under a computed one.

How it is computed: values that may hold one another share one fate (a union-find class); the
analysis does not follow the order statements run in, so every fact is noted on the class and
checked whenever a class changes, and the file is analyzed again with what the previous pass found
until a pass finds nothing new. It is conservative on purpose: a missed Tier 1 value costs what it
costs today. `fogu:vm` needs no rule of its own: code run there sees no local of its caller, only
the arguments it is given.

### What the analysis found (2026-11-30)

`fogu check --escape` over every Fogu program of the project (`tests/spec`, `examples`, `bench`,
`libs/`, the site's examples): 1,592 containers, 1,071 of them made inside functions.

| | Containers made in functions |
| --- | --- |
| **scoped** (Tier 1 with today's rules) | 140 (13%) |
| a struct declared in another module | 450 |
| returned | 160 |
| passed to a Fogu function | 106 |
| captured by a function | 70 |
| a constructor that may keep `this` | 30 |
| everything else | 115 |

Two readings. The share that is provably local *today* is small, so phases 2–3 alone would touch
little of real code: the case for them rests on the leak they remove (the back-link shape below is
scoped), not on speed. And most of what is missed is missed for lack of **per-function summaries**
(structs of other modules, constructors, arguments of Fogu functions: 586 of 931): if this research
goes on, summaries (phase 4) come before any runtime change. Cost of the analysis: not measurable
on 322 files (0.07 s for `fogu check` with and without `--escape`); a program that is run pays
nothing, the analysis is not called.

### Scope end (Goose's "freed when its scope ends")

*(Phase 2 — research, not implemented.)* At the end of the scope that owns a Tier 1 value, the
runtime **clears** it (`Vec::clear`, `HashMap::clear`, the fields of a struct set to `nil`) before
dropping its binding. A value *kept* by an outer scope is registered with that scope when it is
made and cleared with it: clearing only the outer list would leave two kept rows that refer to
each other alive. Its children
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
- `fogu check --escape` (phase 1, implemented) lists, per function, which locals are Tier 1 and why
  the others escaped: the analysis is reviewable, and the tests pin its answers.

### Moves on the last use (Rust's move)

*(Phase 3 — research, not implemented.)* The resolver already knows every read of a local. It marks the **last use** of a local in a
straight-line path (not inside a loop that reads it again, not in a branch with a later read). The
interpreter and the VM then *take* the value out of its slot instead of cloning it: no increment,
no decrement. `xs = xs.push(v)`-like updates, values passed on to a call and returned locals stop
touching counts. A JIT already keeps numbers unboxed and gains nothing here.

### Borrowed arguments

*(Phase 4 — research, not implemented.)* A Tier 1 value, or any local, passed to a non-retaining native is passed as a borrow (`&Value`)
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

## Acceptance criteria (every phase after the first)

A phase is merged only when all five hold, and each phase can be reverted on its own (one commit
series, behind its own switch until the next release):

1. **Escape analysis is right**: every rule has a test in `runtime/escape.rs`, including closures,
   returns, structures and indirect references (a value read back out of a container).
2. **Safety**: nothing is freed or emptied while a reference to it can still be used. Tier 1 values
   stay `Rc` inside, and `FOGU_ESCAPE_CHECK` (below) runs in the whole suite.
3. **Cycles**: a cycle is broken only when every value in it is inside the controlled scope — the
   class of values the analysis proved local, never a value that is shared.
4. **Three engines**: the interpreter, the JIT and the VM print the same for every test of
   `tests/spec`.
5. **Performance and memory**: no program of `bench/` slower than the previous release (A/A noise
   measured in the same run), and memory use flat on the long-running tests.

## Phases

1. **Analysis only — done.** `runtime/escape.rs`, `fogu check --escape` (text and `--json`), 13 unit
   tests that pin each rule, `tests/escape/handler.fg` pinned by `tests/cli.rs`, and the analysis
   run over every program of the repository. No runtime change; a program that runs does not call it.
2. *(prototype on the branch `memory-scopes`, measured below; not in `main`)* **Scope-end clearing of Tier 1 values** in the interpreter.
   Measure: a new `bench/cycles.fg` (the FoguOne back-link pattern, 200,000 requests: today 147 MB
   kept, target ~0), and no change on the others.
3. *(on hold)* **Moves on the last use** in the interpreter and the VM. Measure: count updates per
   run, `bench/records.fg`, `maps.fg`, `orders.fg`, `wordfreq.fg`.
4. *(on hold; first, if the research goes on)* **Per-function summaries**: which parameters, and
   `this`, a function keeps. Analysis only, like phase 1: more values stay Tier 1 across calls,
   constructors and methods. Then borrowed arguments for non-retaining natives.
5. *(research)* A per-task region for the backing storage of Tier 1 containers, reset in one store
   at scope end (Goose's data stacks) — only if 2–4 leave allocation as the hot spot.

A phase whose regression cannot be removed is not merged; the user documentation changes only with
what has landed.

## Phase 2 prototype: what it measured (branch `memory-scopes`, 2026-11-30)

**Experimental, on its own branch; `main` does not have it.** `FOGU_SCOPES=0` turns it off in the
same binary, which is how the numbers below were taken.

What it does. When a program is loaded, the analysis marks (`Stmt::Let::scoped`) the declarations
whose container is scoped *and* can be part of a cycle — something of the function was stored in
it, or in a value that holds it. A container nothing was stored in is left alone: reference
counting frees it. At run time a marked declaration notes a **weak** reference to its container in
its scope (or, when an outer scope of the function keeps it, in the scope of the function call);
when that scope ends — a block, a turn of a loop, the call — the containers noted there are
**emptied**, shallowly, which breaks every cycle that ran through them. Nothing is kept alive by
being noted, and what the container held is only dropped, never emptied itself: a value read out of
it and returned, or a caller's value stored in it, is untouched.

| | off (as `main`) | on |
| --- | --- | --- |
| `bench/cycles.fg`: 200,000 calls of a handler whose page and rows refer to each other — memory at the end | 349 MB | **11 MB** (32× less) |
| the same — time | 0.84–1.23 s | 0.74–0.88 s (1.1–1.4× faster) |
| `memory_scopes_flat.fg`: 100,000 calls, maps and structs — peak memory | 256 MB | **13 MB** (19× less) |
| `fib loop mandel strings maps records sort startup` | — | within the A/A noise of `main` built in the same path |
| loading a 4,000-line program with 1,200 containers | 10.7 ms | 14.2 ms (the analysis: +3.5 ms) |
| loading a small script (`bench/startup.fg`) | 2.8 ms | 2.7 ms |

So the goal of "at least 2× more efficient" is met where the design aims — the memory of
structures a function links together: 19–32× less — and that code also runs faster. It is **not**
a general 2×: a program without such structures runs exactly as before (which is also why nothing
is slower).

How far it reaches today. Over every Fogu program of the repository (`tests/spec`, `examples`,
`bench`, `libs/`: 1,567 containers), **no declaration is emptied** except in the benchmark and the
tests written for this: that code builds no linked structure inside a function. The leak this
removes is real where it happens (FoguOne: 147 MB), but it is a particular shape.

Checked. `tests/spec/memory_scopes.fg`: 16 emptied declarations across lists, maps, structs, loops,
early returns, `?`, `defer`, tasks, values read out and returned, and the ways out that must be
left alone (returned, captured, stored outside, sent) — the same output with it on and off on the
three engines (`tests/cli.rs`). The whole suite passes with it on.

What it does not catch yet, in the order it matters:

1. **A callback over the container** (`rows.map((r) => …)`): the elements reach a function the
   analysis does not look into, so the whole structure is taken as shared. This is the common case
   in real handlers, and it needs the per-function summaries of phase 4 — at least for a function
   literal written at the call.
2. **Cycles among containers that are not declared** (`nodes[name] = { edges: [] }`, then edges
   both ways): the literals have no declaration to mark. They would need a mark of their own.
3. **The VM and the JIT** leave a function with a marked declaration to the tree-walker.
4. The analysis runs on every file that is loaded; it could run per function, the first time one
   with containers is called.

Before this could be proposed for `main`: (1) and (2), so that it reaches real code; a soak test
of a long-running server with it on; and the acceptance criteria above.

## Open questions

- Where exactly a loop body's Tier 1 values are cleared: at every iteration (the `LoopScope`
  reuse of `environment.rs` must still reuse scopes) or at the end of the loop.
- Values that hold each other have one fate, in both directions: a row that only *holds* a value
  of an outer scope is reported as kept by it, later than it could go. Telling "holds" from "is
  held by" would free such rows at each iteration.
- The top level of a file is not analyzed as a scope that ends (its variables are shared), but a
  block of the top level is.
- `fg` tasks: a value captured by a task is Tier 2 today by the rules above; a summary saying "the
  task finishes before the scope ends" (a `sync.WaitGroup` waited on in the same scope) could keep
  it Tier 1 later.
- Struct methods: `this` is a parameter like the others; methods that store `this` somewhere make
  it escape.
