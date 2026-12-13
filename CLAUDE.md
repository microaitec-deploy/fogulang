# CLAUDE.md

Guide for working in this repository: the reference implementation (Rust) of
the **Fogu** language (`.fg`) — tree-walking interpreter + Cranelift JIT, CLI,
REPL, git-based package manager and standalone executables.

**Everything is in English**: documentation, error messages, CLI output, code
comments, examples and tests. Keep it that way (the user may talk to you in
Portuguese; the project itself is English). Author: Edmilson Soares (MIT).

## Commands

```bash
cargo build --release                 # binary in target/release/fogu(.exe)
cargo run -- examples/basics.fg       # run a file
cargo run -- --no-jit file.fg         # interpreter only (semantic reference)
cargo run -- --jit-debug file.fg      # what the JIT compiles/rejects (stderr)
cargo run -- check examples/*.fg      # syntax, names, types (+ warnings)
cargo run -- build --compile          # standalone executable in dist/
cargo run -- build --build            # the same + typed functions compiled ahead of time (docs/architecture/native-build.md §7, crates/fogu-fir/src/aot.rs)
cargo run -- build --compile --target linux-arm64   # other platforms (fogu-<target> runtimes)
sh docker/fetch.sh 0.8.8                # a release's Linux executables for the Docker Hub image (docker/, .github/workflows/docker.yml)
cargo run -- test                     # run *.test.fg files (fogu:test)
cargo run -- fmt --check              # formatting (toolkit/fmt.rs)
cargo run -- play site.yml -i inv.yml # playbooks (fogu-std native/ops/playbook.rs)
cargo ffi                             # libfogu_rt .so/.dll/.dylib (ffi/, header ffi/fogu.h)
cargo audit                           # RustSec advisories of the dependencies (.cargo/audit.toml lists the accepted ones, with reasons)
cargo run --                          # REPL
cargo test --release                  # unit tests of every crate + tests/spec (with and without JIT)
cargo build --release --no-default-features --features network   # a smaller binary (features below)
cargo build --release --target aarch64-unknown-linux-gnu        # ARM64 from x86_64 (OpenSSL vendored)
cargo build --profile profiling --features pprof && FOGU_PPROF=1 target/profiling/fogu --no-jit x.fg   # hottest functions at exit (no root)
FOGU_BLESS=1 cargo test --release     # regenerate the .out files (review the diff!)
```

**Tests**: `tests/cli.rs` covers `init`, `test` and `build --compile` on temp
projects. `tests/spec.rs` runs each `tests/spec/<name>.fg` three times — without
the JIT, with it (low thresholds, to force compilation; the JIT compiles from FIR, with FIR's verifier on: `FOGU_FIR_CHECK=1`, so a unit that does not verify fails the suite) and with `--engine=vm` —
and compares stdout with
`<name>.out`; if `<name>.err` exists the program must fail and stderr must
contain every line. `_name.fg` are helper modules; `*.tmp.*` data files are
deleted after each test. `FOGU_FIR_DEBUG=1` says why FIR did not compile a unit (it then runs in the interpreter). Every new feature gets a test here, with the expected
output written by hand (not blessed without review). Network/HTTP/web examples
(`examples/`) loop forever — run them in the background and test with a client
on `127.0.0.1`.

Environment: `FOGU_HOME` (default `~/.fogu`), `NO_COLOR`, `FOGU_JIT=0`,
`FOGU_JIT_DEBUG`, `FOGU_JIT_CALLS` (default 2), `FOGU_JIT_LOOPS` (default 200),
`FOGU_ENGINE=vm` (the bytecode VM, as `--engine=vm`), `FOGU_VM_DEBUG=1` (what it compiles),
`FOGU_DOTENV=0` (skip loading `./.env`, done by `toolkit::load_dotenv` at startup),
`FOGU_SCOPES=0` (no scope-end emptying) / `FOGU_SCOPES=load` (analyze at load: deterministic, for tests),
`FOGU_FIR_DEBUG=1` (why FIR — what the JIT compiles from, `crates/fogu-fir`, `docs/architecture/fir.md` — did not compile a unit), `FOGU_FIR_CHECK=1` (verify every unit), `FOGU_FIR_TIMES=1` (where its compile time goes).

## Architecture (Cargo workspace)

- `crates/fogu-core` — **the language**. `lib.rs` defines `io_err!` and the
  modules `runtime`, `native`, `host`.
  - `runtime/`: `lexer.rs`, `token.rs`, `parser.rs`, `ast.rs` (errors always with
    `line:column`); `resolver.rs` (static checks before running: names, types, `?`,
    `match`, a conservative type inference — `Ty::Any` is never reported —, warnings;
    `analyze` collects everything for `fogu check`, `check` returns the first error); `escape.rs` (escape analysis: which containers a function makes never
    leave it — `docs/architecture/memory-scopes.md`. `fogu check --escape` prints it; at run time `escape::loaded` keeps
    each parsed file and, once the program has run for a while, `mark` sets `Stmt::Let::scoped` on the local containers
    that can be in a cycle, which `exec_let` notes in the scope (`Environment::note_scoped`) and the scope empties when
    it ends. A wrong "local" is silent data loss: after any change run `tests/stress/scopes_diff.py`); `interpreter.rs` — **semantic reference**;
    `environment.rs` (lexical scope, FxHash, each top-level env knows its module;
    loop bodies reuse their scope via `LoopScope` unless a closure captured it);
    `value.rs` (`Value` uses `Rc<RefCell<..>>` → **not `Send`**; a struct instance is a
    `StructLayout` shared by its type plus one `Vec<Value>`: read fields with `field(name)` /
    `fields()`, never a map); `vm/` (the bytecode VM, a child module of `interpreter.rs`:
    `compiler.rs` AST → `Proto`, `exec.rs` the run loop; opt-in with `--engine=vm`, per function,
    anything it does not compile runs on the tree-walker; it calls the interpreter's own
    functions for every non-trivial operation so both engines give the same output); `fstr.rs` (`Str`, the
    string of `Value::Str`: Rc copy-on-write, O(1) clone, cached char count —
    `s = s + x` appends in place); `ops.rs` (checked arithmetic and **the error
    messages shared** by the interpreter and the JIT); `jit.rs` (Cranelift; only the
    numeric subset — int/float/bool, if/while/for a..b, match, JIT-able calls, basic
    `math.*`; see `docs/jit.md`); `sched.rs` (cooperative `fg` tasks on corosensei,
    pooled stacks — 32 MB virtual, 2 MB on 32-bit; beyond 8192 live tasks they come from shared
    mappings without guard pages (`sched::slab`) —, wake-ups from I/O threads,
    channels, deadlock detection, `timeout`, `--strict`); `module.rs` (loading/cache:
    `./x.fg`, `fogu:*`, packages).
  - `native/`: what every program has — `object.rs` (`FoguObject`, `NativeObjectRef`),
    `function.rs`, `context.rs` (`NativeContext`: the language globals `print len close
    timeout typeof str int float clock bytes`, the lazy module registry; the host adds
    the rest), `collections.rs` (list/map/str methods, `error`/`panic`), `buffer.rs`
    (the `buffer` type: `bytes(...)` and its methods), `math.rs`, `json.rs`, `test.rs`,
    `events.rs`, `rt.rs` (the shared tokio runtime), `util.rs` (`nfn_var`, `str_arg`,
    `map`, `bytes_of`…).
  - `host.rs`: the `Host` trait the standard library implements — `install` (modules and
    the `Fogu` global), `intercept` / `intercept_method` (calls that need the interpreter:
    `fogu:vm`, servers running Fogu handlers, `cron.tick`, `Agent.run`…) and
    `before_call` (the HTTP server starts its pump task). The interpreter never names
    a stdlib module.
- `crates/fogu-std` — the standard library, `src/native/<area>/`: `base` (time sync cron
  log regex crypto vm `fogu_global` signal host cli ffi + the generated `ffi_calls.rs`),
  `io` (fs path process system shell watch zip formats net `ws_client`), and the
  feature-gated areas `network` (http http_client web websocket socketio topcoat jwt
  html mail security dns), `database` (sql orm kv surrealkv surrealdb scylla redis
  etcd + `proto/`), `messaging` (nats mqtt kafka rabbitmq amqp bullmq fogumq
  `foguMQ-client.rs` broker broker_admin), `ops` (ssh ssh_mount fs_remote docker
  service playbook s3), `hardware` (serial modbus usb hdmi), `aiml` (ai ai_mcp
  mcp_client ml array dataframe plot face; feature `ai`), `media` (image webview), `rpc`
  (grpc protobuf). `native/mod.rs` re-exports every module (and the core ones), so
  paths stay `crate::native::<name>`; `host.rs` implements `Host`; `register()` installs
  it.
- `crates/fogu-pkg` — package manager: `source.rs` (git/tar/folder sources), `semver.rs`,
  `install.rs` (global store + `fogu.lock` with sha256), `net.rs` (the blocking HTTP
  client, also re-exported by `util`).
- Root package `fogu` — the CLI: `src/lib.rs` re-exports `runtime`, `native`, `pkg`,
  `host`, `register`; `main.rs` only calls `fogu::toolkit::run()` (which calls
  `register()`); `embed.rs` (the runtime of `ffi/`) registers too. `toolkit/` — Bun-style
  CLI (`mod.rs`: flags and dispatch; `commands.rs`: `run/init/add/remove/install/update/
  list/pm`; `check.rs`: `fogu check`; `build.rs`: `build --compile` and running an embedded bundle;
  `testing.rs`: `fogu test`; `diag.rs`: diagnostics; `repl.rs` with rustyline; `ui.rs`).
- Features (root, forwarded to fogu-std): `network database messaging ops hardware ai
  media rpc`, all default; `database` enables `rpc`, `ai` enables `media` and `network`.
  A gate is `#[cfg(feature = "...")]` in fogu-std; check
  `cargo check --no-default-features [--features x]` and `--target wasm32-wasip1`
  after touching registrations or cross-area calls.

## Conventions and pitfalls

- **The fundamental rule** (`FOGU_VISION.md`): no change may compromise performance, memory,
  concurrency efficiency, architecture, safety or simplicity. Accept when it improves or keeps
  performance; investigate a measurable regression; reject it if the regression cannot be
  removed. Prove it: compare against the previous version (`bench/run.fg`, `bench/run_net.fg`
  with `FOGU_PREV=<previous fogu>`) and run `cargo test --release` before committing.
- **Architecture is protected too** (`docs/architecture/engineering-principles.md`): changing a
  fundamental (scheduler, memory model, worker isolation, value representation, reactors)
  needs a design note in `docs/architecture/`, measurements before and after and the full suite.
- **Performance is a requirement** (0.7.5): every program of `bench/` stays under 1.5× its Go
  version and no change may be slower than the previous release. Compare wall time (not
  `getrusage`, which under-reports here), minimum of many interleaved runs, against the previous
  binary and the Go binary, with the release's static OpenSSL (dynamic OpenSSL adds 0.5 ms of
  start). `--features startup-trace` + `FOGU_T0` prints the phases of a start; `--jit-debug`
  the compile times; `FOGU_JIT_DEBUG=3` the optimized IR and machine code.
- On Linux the interpreter runs on the **main thread**, on its own 1 GiB stack
  (`sched::run_on_stack`), and the process exits without freeing the program's values
  (`runtime::last_run`); `toolkit::startup` handles transparent huge pages. In the JIT, a branch
  that can leave a loop must leave through its *first* target (`order_branches` does it for all
  generated code): otherwise Cranelift stops hoisting loop-invariant code.
- On Linux, `fogu:net` sockets do not go through tokio: `runtime/reactor.rs` is a per-thread
  `epoll` reactor the scheduler sleeps in, `net.rs::direct` runs non-blocking system calls and
  parks the task behind a `sched::Gate` (`offer_gate` / `wait_until_on`). A socket registered
  with tokio wakes an I/O thread for every packet — keep plain sockets out of it. Registration is
  edge-triggered and permanent: a reader may only wait after a receive found the socket empty.
  A short receive is taken as "empty" (`drained`), except after a hang-up, which the reactor
  remembers (`Entry::hup`): the end of the stream gets no second event.
  The built-in profiler (`FOGU_PPROF`) can crash when it samples a task's stack under load.
- On Linux a plain HTTP server (`http.serve` / `app.listen` without TLS, static mounts or
  Socket.IO) is served the same way (`native/network/http_direct.rs`,
  `docs/architecture/direct-http.md`): a connection between requests holds no task
  (`reactor::notify_readable` → `take_ready`); a few worker tasks parse the request, call the
  handler inline and write the answer; one sweeper task per thread enforces the timeouts.
  `spawn_task` runs the new task at once: update shared counters before calling it. The
  other servers keep the hyper path below; `FOGU_HTTP=threads` forces it for all. More cores:
  one server per `sync.Worker` with `reusePort: true`. `fogu:web`'s dispatch is the hot part of a
  request (a map made there costs ~0.2 µs): build per-request state lazily.
- **Sized lists** (`Value::Array`, `runtime/array.rs`, `docs/architecture/sized-storage.md`): a list
  declared `list<u8>` … `list<f64>` stores the numbers themselves (`list<char>`: the chars, `Elem::Char`). It must behave as a list in
  every engine (the JIT reads it through tagged list slots: `ListRef`, `LoopKind::ForArray`);
  natives get it converted (`lists_for_natives`), except the few that read it
  directly (`len print str typeof stringify`). Keep new cases out of hot matches (a cold helper):
  an extra arm in the JSON writer cost 6–8%.
- `Str` is 16 bytes: inline up to 15 bytes, else `Rc`. It dereferences to `str`; mutate with
  `push_str` / `make_mut()`.
- **The interpreter is the source of truth.** Any new JIT behaviour must produce
  exactly the same output and error messages (`file:line: runtime error: ...`).
  When in doubt, bail in the JIT.
- New AST constructs must be handled in `jit.rs` (`bail`, plus
  `expr_name`/`stmt_name`/`collect_names`) **and** in `resolver.rs`.
- Desugarings in the parser: default parameters are a `p = p ?? value` prologue;
  parameter annotations a `Stmt::CheckType` prologue; the return annotation is a
  `Stmt::ReturnType` that must be the **first** statement of the body
  (`Interpreter::run_body` checks it). Variadic params are stored as `...name`
  (`ast::rest_param`) and the JIT refuses them. Generic parameters are erased
  to `TypeExpr::Any`.
- Control sentinels travel as errors (`PROPAGATE` for `?`, `OPT_NIL` for `?.`):
  never let them reach the user.
- Declarations use `Interpreter::declare` (error if the name already exists in
  the same scope); `Environment::define` is for internal bindings (params,
  loops, imports).
- Errors are values: `return value, error(msg)`, `const [x, err] = f()`, `expr?`. `return a, b` builds a
  `Value::Tuple` (not a list): `[v, err]` splits only tuples, errors and list literals written in the
  declaration (`interpreter::destructure`), and `?` reacts only to errors and tuples ending in one
  (`propagate`, `propagated_return`); see `docs/architecture/tuples.md`. A native that must return several
  values returns `Value::tuple(...)`, never a list.
  In native functions, **operational** errors (IO, network, SQL, JSON) use
  `io_err!(...)` (becomes an `error` value); programming errors (wrong argument
  type) use `format!` and stop the program.
- Error message formats: `file: line L:C: <kind> error: msg` (kinds: lexical,
  syntax, name, type) or `file:L: runtime error: msg`; `toolkit::diag` parses
  them and adds code/excerpt/help (the code table is `diag::classify`).
- Native methods that must *block* (e.g. `Mutex.lock`) implement
  `FoguObject::wait_for`, returning a condition over shared `Rc<Cell<…>>`
  state; the interpreter waits for it cooperatively before calling the method.
  Never wait inside `call` (the object is borrowed there). Network operations
  implement `FoguObject::start_async`, returning a poller the interpreter
  calls cooperatively until it yields the result (`net.rs`: `rt::spawn` a future,
  the poller takes its `Pending`). A poller that waits for data from elsewhere
  holds a `sched::IoGuard` (it is not a deadlock; the producer calls `sched::wake()`)
  and only `add_timer`s its real deadline — no short polling timers
  (`websocket::wait_poller`).
- `rt.rs` (fogu-core): the **one shared tokio runtime** (`rt::tokio()`, used by sql,
  scylla, bullmq and the http/web server — never build another) and a pool of
  blocking threads. `util::thread_poller` runs on that pool. In *module
  functions* (no object borrowed) use `rt::offload(work)` / `rt::block_on(fut)`:
  the caller waits cooperatively, or runs inline when there is no other task.
  Work off the interpreter thread holds a `sched::IoGuard`; dropping it calls
  `sched::wake()`, so the scheduler sleeps on a condvar instead of polling.
- Since `Value` is not `Send`, modules with threads (`http`, `web`, `cron`)
  never call Fogu code off the main thread: they talk through channels. The HTTP
  server sets an atomic flag and wakes the scheduler; a pump task (`http::serve_pending`)
  starts each request's handler in its own `fg` task when the running task waits or ends, so
  requests are served while the program waits in `time.delay` or on a channel. A call is
  not a place where a handler starts (`Host::before_call` → `http::at_call` only makes sure
  the pump exists; `docs/architecture/http-handler-start.md`).
- A native function that only takes and returns numbers and cannot fail may get a typed entry:
  `util::with_typed(nfn(...), TypedNative { params, ret, entry })`, where `entry` is an
  `extern "C" fn` over `i64` / `f64` / `u8` computing exactly the same. Compiled code then calls it
  directly (`time.monotonic`, the `math` bit functions); anything with an error path stays untyped.
- Native code and the interpreter: while compiled code runs, `Interpreter::in_native` is set
  (`NativeGuard`) and `jit_gate` refuses to enter the JIT again — Fogu code reached from there (an
  ffi callback) is interpreted. Memory another thread writes for compiled code to read (the stack
  limit of `jit::Watch`) must be read with `atomic_load`, never a plain `load`.
- Sized numbers (`int8` … `float64`) live in `runtime/ops.rs` (`Sized`): ranges for annotations,
  Go's wrapping for conversions. Use it wherever a type name is read (`fogu:types`, `fogu:ffi`,
  buffers) instead of a new table.
- Release builds for Linux x64 link OpenSSL statically (`X86_64_UNKNOWN_LINUX_GNU_OPENSSL_STATIC=1`
  with `…_OPENSSL_LIB_DIR` / `…_OPENSSL_INCLUDE_DIR`, set by `../server/publish-all.sh`); a plain
  `cargo build` links the system's shared libraries. `build.rs` links the executable non-PIE on
  Linux (`FOGU_PIE=1` to keep a PIE).
- Binary data is a `buffer` (`Value::Buffer`): return `Value::buffer(vec)` /
  `util::bytes_value`, accept `util::bytes_of` (buffer, str or list of byte ints).
- Strings: `Value::Str(Str)`; build with `Value::str(x)` / `x.into()`, read through
  `Deref` (`&str`, `&String`); `.to_string()` / `.into_string()` to own a `String` (a
  `Str` is `Rc`, never move one into another thread).
- New native module: create `crates/fogu-std/src/native/<area>/<name>.rs` with
  `pub fn build() -> ModuleValue`, declare it in `<area>/mod.rs`, re-export it in
  `native/mod.rs` and register it in `install` (fogu-std `host.rs`), with the area's
  `#[cfg(feature)]` gate.
- Map iteration (and `json.stringify`) is ordered — do not break that. Native code that
  walks a `Value::Map` (a `HashMap`) itself must sort the keys (e.g. HTML attributes).
- `fogu:topcoat` (`native/network/topcoat.rs`, assets in `native/network/topcoat/`: `runtime.js`, `ui.css`,
  `shadcn.css`, `shadcn.rs`): `fogu:web` serves `/_tc/*`, runs shards/procedures and page
  reruns in `web::dispatch`; `shard.render` is intercepted in `call_value`. The broker's
  admin UI is Fogu code (`native/messaging/broker_admin.fg`, run by `broker_admin::intercept`).
- `fogu:vm` runs code on the same interpreter: its calls are intercepted at the top of
  `Interpreter::call_value` (through `Host::intercept`, `native::vm::intercept`), and `Interpreter::vm_run` sets a
  `deadline` (checked in loops and calls; native code is stopped by a watchdog when it passes).
- Packages: never run install scripts; always verify the lock checksum.
- Source files use CRLF line endings; keep them — except `scripts/*.sh` (LF: shells refuse CRLF).
- `scripts/install.sh` / `install.ps1` install Fogu and set the PATH (test install.sh with a
  temporary `HOME`; do not run install.ps1 against the real Windows PATH).
- `libs/desktop` is a **copy** of `../libs/desktop` (where the desktop library is developed and
  published from), kept here only so GitHub's macOS runners can build its macOS hosts
  (`.github/workflows/desktop-hosts.yml`, run by hand; a macOS executable needs a Mac). Do not edit
  the copy: change `../libs/desktop` and run `sh scripts/sync-desktop-lib.sh` (`--check` compares).
  It is left out of `fogu-src.tar.gz` (`.gitattributes`).
- The VS Code extension lives in `editors/vscode` (bun: `bun run gen`, `bun test`,
  `bun run package`); the release workflow packages it with the release's version.
- The official server is `../server`. Release files are built by the GitHub workflow
  (`.github/workflows/release.yml`: a `v*` tag builds every platform, the `.deb` packages,
  `fogu-src.tar.gz`, the `.vsix` and `fogu-linux-amd64` / `fogu-linux-x86_64`): do not run
  `../server/publish-all.sh` after a change. The site is a Fogu program since 2026-12-02 (the Go
  server was removed): `../server/src` (`fogu:web`; `fogu test` there), `../server/web` (React, HeroUI,
  Tailwind; `bun run check && bun run build`), `../server/content` (the home page's news as JSON);
  `sh ../server/deploy/package.sh` builds the deploy folder. See `../server/README.md`.
- Benchmarks: `bench/run.fg` (compute) and `bench/run_net.fg` (servers, concurrency) write
  `bench/results*.json`; `docs/tools/gen_bench.py` turns them into `docs/benchmarks.md`, the
  docs.html section and the docs/view page. Measure on a quiet machine (the runners record the
  load); time with `time.monotonic()`, not `clock()`.

## Documentation

- `docs/spec.md` — the language **specification** (Draft 0.4). It is
  aspirational: permissions `--allow-*`, `fogu test/fmt/audit`, the bytecode VM
  and more **do not exist yet**. The real status is in `CHECKLIST.md`; check the
  code before assuming anything.
- `docs/cli.md`, `docs/packages.md`, `docs/jit.md` — reflect the current state.
- `docs/grammar.md` — the grammar the parser really accepts (EBNF). Update it with every syntax
  change, then `python docs/tools/gen_grammar.py --check` (its examples through `fogu check`) and
  `python docs/tools/gen_grammar.py` (the "Grammar" section of `docs.html`, `/docs/grammar` on the site).
- `docs/bytecode.md` — the design of the bytecode VM (Phase 4) and its "Implementation status":
  read it before touching `runtime/vm/`. `docs/architecture/struct-layouts.md` — how struct
  instances are stored (a layout per type, a vector per instance) and the VM's inline caches.
- `docs/analysis.md` — history of fixes and **known gaps**; `CHANGELOG.md` —
  changes per version. Update both.
- `docs/docs.html` — official user documentation (HTML + Tailwind); keep its
  examples in line with what the language really does (extract and run them).
  The standard library reference inside it is **generated**: edit
  `docs/tools/reference/*.py` and run `python docs/tools/gen_reference.py` (it runs
  every example marked `run: True` and shows the real output; `--check` only runs them).
- `docs/view/` — the documentation site (Vite + React). Keep it current with every code
  change. Module sections rendered by `RefSection` come from
  `src/data/reference.generated.ts`, written by `gen_reference.py` (do not edit it);
  the other pages are hand-written TSX. Check with `bun run build`.
- `docs/design/*.md` — design notes of the native modules (may be outdated).
- `README.md` — overview for users; keep it in sync with the CLI.
- `skills/fogu/` — the skill that teaches AI agents to use Fogu: `SKILL.md` is
  written by hand (update it when the language or CLI changes and run its
  examples); `stdlib.md` is generated by `gen_reference.py`. `llms.txt` points to them.
- `CHECKLIST.md` — status of every feature of the spec and the plan by phase;
  mark `[x]` when something is implemented.
