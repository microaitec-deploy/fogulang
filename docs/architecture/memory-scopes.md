# Memory without a collector: Rust's ownership with Goose's scopes

Status (2026-11-30): **phases 1 and 2 are implemented.** Phase 1 is the analysis
(`fogu check --escape`, `runtime/escape.rs`). Phase 2 uses it at run time for one thing only:
a container the analysis proves local to its function *and* able to be part of a cycle is
**emptied when its scope ends**, so the cycle is freed by reference counting — no collector, no
pause, nothing scanned. Every other value is allocated, counted and freed exactly as before, and
`FOGU_SCOPES=0` turns phase 2 off. Phases 3–5 are **research on hold**; they change a fundamental
(the memory model), so by `engineering-principles.md` none of them lands without the acceptance
criteria below, the measurements and the full suite. No garbage collector or cycle collector is
part of it, now or later.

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
| **1 — scoped** (Goose) | a list, a map or a struct a function makes and that never leaves it (buffers and strings: later) | escape analysis (`runtime/escape.rs`) | at scope end it is cleared, so a cycle inside it cannot survive (implemented, phase 2); reads that borrow without a count are the goal of phases 3–4, not implemented |
| **2 — shared** (Rust `Rc`) | everything else: returned, stored in something that outlives the scope, captured, sent, or not provable | the default | today's reference counting, with moves on the last use |

A value is Tier 2 unless it is proven Tier 1. An analysis that knows nothing about a program
leaves it exactly as it runs today: **the design can only remove work, never add it.**

The table is the model the phases aim at, not what runs today. Today (phase 2) a Tier 1 container
is counted like any other value; what it gains is to be emptied when its scope ends. Reads still
clone their value (an increment and a decrement): removing that traffic is phases 3 and 4.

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

Two readings. The share that is provably local *today* is small, so the runtime phases alone would touch
little of real code: the case for them rests on the leak they remove (the back-link shape below is
scoped), not on speed. And most of what is missed is missed for lack of **per-function summaries**
(structs of other modules, constructors, arguments of Fogu functions: 586 of 931): if this research
goes on, summaries (phase 3) come before any runtime change. Cost of the analysis: not measurable
on 322 files (0.07 s for `fogu check` with and without `--escape`); a program that is run pays
nothing, the analysis is not called.

### Scope end (Goose's "freed when its scope ends")

*(Phase 2 — implemented: see "Phase 2" below for what landed and how.)* At the end of the scope that owns a Tier 1 value, the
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

*(Phase 4 — research, not implemented; after the summaries.)* The resolver already knows every read of a local. It marks the **last use** of a local in a
straight-line path (not inside a loop that reads it again, not in a branch with a later read). The
interpreter and the VM then *take* the value out of its slot instead of cloning it: no increment,
no decrement. `xs = xs.push(v)`-like updates, values passed on to a call and returned locals stop
touching counts. A JIT already keeps numbers unboxed and gains nothing here.

### Borrowed arguments

*(Phase 3, with the summaries — research, not implemented.)* A Tier 1 value, or any local, passed to a non-retaining native is passed as a borrow (`&Value`)
instead of a clone. Native functions already take `&[Value]`; the change is in how the
interpreter builds the argument list for those calls.

## What is not taken from Goose, and why

- **No heap at all / data stacks with bump pointers.** Fogu's containers grow and are shared by
  tasks; a bump region would need its own list and map types (Rust's `allocator_api` is not
  stable). Kept as a measured research step (phase 5), only if the profile after phases 1–4 shows
  allocation, not counting, dominates.
- **Root-specialized functions.** Goose compiles one copy of a function per root combination.
  Fogu starts in milliseconds and runs from source; summaries per parameter (phase 3) give the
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
2. **Scope-end emptying of Tier 1 containers that can be in a cycle — done** (interpreter; see
   "Phase 2" below). Measured with `bench/cycles.fg` (the FoguOne back-link pattern, 200,000
   requests): 349 MB kept → 12 MB, and no change on the others.
3. *(on hold; first, if the research goes on)* **Per-function summaries**: which parameters, and
   `this`, a function keeps. Analysis only, like phase 1: more values stay Tier 1 across calls,
   constructors and methods. Then borrowed arguments for non-retaining natives.
4. *(on hold; after the summaries)* **Moves on the last use** in the interpreter and the VM. Measure: count updates per
   run, `bench/records.fg`, `maps.fg`, `orders.fg`, `wordfreq.fg`.
5. *(research)* A per-task region for the backing storage of Tier 1 containers, reset in one store
   at scope end (Goose's data stacks) — only if 2–4 leave allocation as the hot spot.

A phase whose regression cannot be removed is not merged; the user documentation changes only with
what has landed.

## Phase 2: emptying at the end of the scope (in `main` since 2026-11-30)

Of the prototype measured on the branch `memory-scopes`, one part went to `main`: the one that
frees memory. It is described here as it is in the code.

**What it does.** The analysis marks (`Stmt::Let::scoped`, `escape::mark`) the declarations whose
container is scoped *and* can be part of a cycle — something of the function was stored in it, or
in a value that holds it. A container nothing was stored in is left alone: reference counting
frees it. When a marked declaration runs, the interpreter notes a **weak** reference to its
container in its scope (or, when an outer scope of the function keeps it, in the scope of the
function call; `Environment::note_scoped`). The notes live in a table beside the scopes, keyed by
the scope (`environment::NOTED`), and a scope only carries a flag: a first version kept the list in
`Environment`, which made every scope 24 bytes bigger and `bench/orders.fg` 2.5–3% slower with
nothing to empty — not acceptable, removed. When that scope ends — a block, a turn of a loop, the
call — the containers noted there are **emptied**, shallowly, which breaks every cycle that ran
through them. Nothing is kept alive by being noted, and what the container held is only dropped,
never emptied itself: a value read out of it and returned, or a caller's value stored in it, is
untouched.

**When the analysis runs.** Not when a file is loaded — that cost ~1 µs per source line, 40% of
the load of a 4,000-line program. A declaration of a container literal starts *undecided*
(`escape::UNDECIDED`, set by the parser); the files of a program wait (`escape::loaded`), and they
are analyzed once the program has **run for 100 times what the analysis costs** (4 µs per byte of
source, checked every 256 undecided declarations that run; `escape::undecided`). So the analysis
is under 1% of the time the program had already run, a short script never pays it, and a server
pays it once in its first moments. Until then nothing is emptied, which is always correct. A file
loaded after that is analyzed when it loads. `FOGU_SCOPES=load` analyzes at load (what the tests
use, so that every run is the same); `FOGU_SCOPES=0` never does.

**Engines.** The tree-walker empties. The bytecode VM (`--engine=vm`) asks for the marks when it
compiles a function with an undecided declaration, and leaves a function with a marked one to the
tree-walker. The JIT does the same for a marked declaration; a function it compiled before the
marks existed is not emptied (it compiles numeric code, which builds no such structure).

| | `FOGU_SCOPES=0` (as before) | default |
| --- | --- | --- |
| `bench/cycles.fg`: 200,000 calls of a handler whose page and rows refer to each other — memory at the end | 349 MB | **12 MB** (29× less) |
| the same — time | 0.86–1.05 s (0.8.7 without this: 0.83–0.96 s) | 0.79–0.85 s (1.05–1.25× faster) |
| `memory_scopes_flat.fg`: 100,000 calls, maps and structs — memory growth | 201 MB | **under 16 MB**, on the three engines |
| loading a 4,000-line program with 1,200 containers | 11.0 ms | 11.1–11.3 ms (0.8.7 without this: 11.2 ms) |
| loading a small script (`bench/startup.fg`) | 2.6 ms | 2.6 ms |
| `fib loop mandel strings maps records sort orders parser wordfreq` | — | within the A/A noise of the build without it (two copies of it differ by more) |

So the memory of structures a function links together is 20–30× lower, that code runs faster, and
a program without such structures runs exactly as before. It is **not** a general 2×.

**Checked.**

- `tests/spec/memory_scopes.fg`: 18 emptied declarations across lists, maps, structs, loops, early
  returns, `?`, `defer`, tasks, values read out and returned, and the ways out that must be left
  alone (returned, captured, stored outside, sent).
- `tests/stress/scopes_diff.py`, a **differential test**: random functions that make containers,
  link them and let some out through every way the generator knows; the output with
  `FOGU_SCOPES=load` must be that of `FOGU_SCOPES=0`. It found three unsound rules in the phase-1
  analysis before this landed — each is now a unit test of `escape.rs` and a case of
  `tests/spec/memory_scopes_sound.fg`:
  1. a map that may hold a function under a method's name (`m[key] = v`): `m.entries()` was taken
     as a call of that function only; it may be the method, whose result holds the map's values;
  2. a list stored in itself, alone in its class, was not seen as reaching the callback of
     `xs.each(f)`;
  3. a name that is a container of the function *or* a value from outside
     (`let a = if c { p } else { mine }`): a store through it was taken as a store into the local.
     Now a store of one of the function's containers through anything but a name that only ever
     names declared containers (or `nil`) makes it shared.
  After the fixes: 0 differences in the runs recorded in `docs/analysis.md`.
- `tests/cli.rs` runs both spec files with `load`, `0` and the default on the three engines.
- The whole suite passes with `FOGU_SCOPES=load`.

**How far it reaches.** Over the Fogu programs of the repository, no declaration is emptied except
in the benchmark and the tests written for this: that code builds no linked structure inside a
function. The leak this removes is real where it happens (FoguOne: 147 MB), but it is a particular
shape. What it does not catch, in the order it matters:

1. **A callback over the container** (`rows.map((r) => …)`): the elements reach a function the
   analysis does not look into, so the whole structure is taken as shared. It needs the
   per-function summaries of phase 3, at least for a function literal written at the call.
2. **A store through a loop variable or a value read out** (`for row in rows { row.page = page }`):
   rule 3 above takes `row` as possibly foreign. Knowing that a container only ever held values of
   the function would lift it.
3. **Cycles among containers that are not declared** (`nodes[name] = { edges: [] }`, then edges
   both ways): the literals have no declaration to mark.
4. Until the analysis has run (the first moments of a program) nothing is emptied.

The rule of the user documentation stays: break cycles in long-lived data. This only frees the
ones the analysis can prove local.

## Open questions

- The cost of emptying: `Vec::clear`, `HashMap::clear` and dropping what they held is synchronous
  work proportional to the container, done when the scope ends. A request that builds a very large
  linked structure pays it at its end. Measured in total time (`bench/cycles.fg`), not yet as the
  p99 / p99.9 latency of a server whose handlers build such structures.
- The first moments of a server: the analysis runs once the program has run 100 times its cost;
  until then nothing is emptied. Correct by construction, but the transition is not yet measured in
  a long-running application (memory before and after the analysis runs).
- Very deep values: dropping a list nested about a million levels deep inside a task overflows the
  task's stack (the drop of `Rc` is recursive), with or without this phase. Copying such a value is
  iterative since 0.8.10 (`copies.md`); breaking cycles here is shallow and does not recurse; the
  drop itself remains a known gap (`docs/analysis.md`).
- The differential test (`tests/stress/scopes_diff.py`) shows equivalence on the programs it
  generates, not for every aliasing pattern: it stays a permanent tool, and each shape it learns to
  generate widens what is checked.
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
