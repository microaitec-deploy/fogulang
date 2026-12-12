# Analysis and fixes

## Fixed

- Lexer/parser rewritten with positions (line:column) in errors; hex/bin/exp
  literals; unterminated comments/strings.
- Assignment to fields/indices and compound operators (`+= -= *= /= %=`), `??`,
  `<-` in select, precedence of `-`/`(`/`[` across line breaks.
- Checked arithmetic (overflow, division by zero, `abs(MIN)`, negative pow);
  comparisons with NaN are false.
- Structs: definition environment, inheritance of embedded fields/methods.
- Channels: VecDeque queue, unbuffered rendezvous, `close`, `len`; `select`
  with cases evaluated once.
- `fg`: cooperative tasks (corosensei) with deadlock detection and stack limits.
- Modules: the `in_progress` stack is always released; deep recursion is an
  error instead of a crash.
- Ordered (deterministic) map iteration.

## Second round

- **Positioned errors**: `file:line: runtime error: ...` (also inside the JIT).
- **`error`, `?`, `panic`** (spec §28-31): `error(msg, cause)`,
  `.message/.cause/.trace`, `return a, b` (tuple), `const [x, err] = f()`;
  `expr?` returns `(nil, err)` to the caller.
- **Collections**: `push pop shift unshift insert remove first last contains
  index_of join reverse slice concat sort map filter each find any all reduce`
  (lists); `keys values entries has get set remove merge` (maps); `split upper
  lower trim replace starts_with ends_with repeat lines chars slice` (strings) —
  as methods (`xs.push(1)`) and as functions (`push(xs, 1)`).
- **`select`** picks a random ready case (like Go).
- **JIT**: mutual recursion; variables written back on error.
- **CLI and packages**: see docs/cli.md and docs/packages.md.

## Third round (phases A and B of CHECKLIST.md)

- **Tests**: `tests/spec/` + `tests/spec.rs` (`cargo test`), each test runs
  with and without the JIT.
- **Syntax**: template strings, durations (`500ms`, `duration` type), `?.` with
  chain short-circuit, arrow functions, default parameters, `...args`,
  `for k, v in map` / `for i, x in list`.
- **Semantics**: redeclaration in the same scope is an error; `equals` on
  structs; private `_x` in module imports; `timeout(d)` (the scheduler waits for
  the deadlines instead of reporting a deadlock).
- **Fix**: `json.stringify` sorts the keys (deterministic output).

## Fourth round (phase C and leftovers)

- **Privacy** of `_x` in structs: every top-level environment knows its module
  (`Environment::module_name`), every instance keeps the struct's module.
- **Static resolver** (`src/runtime/resolver.rs`): the same scopes as the
  interpreter; inside functions it accepts outer names declared later.
- **Native errors as values**: `io_err!` marks the message and `call_value`
  turns it into an `error`. Limitation: `const [a, b] = f()` destructures lists,
  so for functions that return lists use `?`.
- **Diagnostics** (`src/toolkit/diag.rs`) with codes, excerpt and help; the
  error's file is the module where the function was defined.
- **Fix**: `http.text/json/html` accept `{status, headers}`.

## Fifth round (phase D, build, English)

- **Types**: `TypeExpr` annotations kept in the AST. Parameter annotations are a
  `Stmt::CheckType` prologue; the return annotation is a `Stmt::ReturnType`
  first statement checked by `run_body`; `let x: T` checks after evaluating.
  Tuples with a non-nil `error` in the last position skip the other checks
  (`return nil, err`). `error` also accepts `nil`.
- **Interfaces** are structural (structs, or maps of functions, with the
  methods). **Generics** are parsed and erased.
- **Resolver**: unknown types, `?` restricted by the declared return type,
  non-exhaustive `match`, unused-variable warnings.
- **JIT**: numeric annotations are checked at compile time, so annotated
  numeric code is still compiled.
- **`fogu build --compile`**: copies the `fogu` executable and appends a JSON
  bundle (entry, imported modules, packages under `fogu_modules/`) followed by
  its length and a magic trailer; at startup the bundle is extracted once to
  `<temp>/fogu-bundles/<hash>` and the entry is run from there.
- **English**: messages, CLI, comments, docs, examples and tests.

## Sixth round (phase E)

- **`fogu:fs`, `fogu:path`, `fogu:process`**: operational failures are `error`
  values (`io_err!`); a non-zero exit code of a process is not an error
  (`r.ok`, `r.code`). `fs.glob` supports `*`, `?` and `**` and skips dot files.
- **`fogu:sync`**: blocking methods declare a wait condition
  (`FoguObject::wait_for`) that the interpreter waits for cooperatively
  *before* calling the method, so no `RefCell` borrow is held while other tasks
  run. `Once.do(fn)` is intercepted by the interpreter (it calls Fogu code).
- **`fogu:test` / `fogu test`**: `test()` registers into a thread-local list;
  `runtime::run_test_file` loads the file and calls each registered function.
- **`Fogu` global**: a module value registered as a global; `glob`, `run` and
  `sql` reuse the module implementations.
- **Fixes**: `<-` at the start of a line; `?` in `fn f(): error` returns the
  error; `db.driver` for in-memory SQLite.

## Seventh round (cooperative I/O, smaller binary)

- **Scheduler wake-ups**: work running off the interpreter thread holds a
  `sched::IoGuard`; finishing it calls `sched::wake()`. The main task sleeps on
  a condvar until a wake or the next timer instead of polling every 2 ms, and
  in-flight work is not taken for a deadlock. A wake no longer drops a pending
  `timeout` deadline.
- **`native/rt.rs`**: one shared tokio runtime (sql used to build a full
  runtime per connection; scylla, bullmq and the http server had their own) and
  a reusable pool of blocking threads (`thread_poller` used to spawn a thread
  per call).
- **Blocking calls made cooperative** (other `fg` tasks run meanwhile; inline
  when there are none): `http.get/post/put/delete`, `process.run/exec`,
  `fogu:shell` programs and its builtin `sleep`, `ssh.run/upload/download`,
  `sql` statements. Inside a transaction (`begin` … `commit`/`rollback`) sql
  statements still do not yield, and `begin()` first waits for the statements
  other tasks have in flight.
- **Child processes**: `process.run({ input })` and `ssh.run` feed stdin from
  their own thread (a child writing a lot before reading could deadlock).
- **Dependencies**: `ureq` → `reqwest` (one TLS stack), trimmed features,
  release profile with strip + thin LTO, `dist` profile with fat LTO.

## Eighth round (desktop, networking, broker, embedding)

- `fogu:desktop` reviewed: one window only, bound calls ran inline (a slow call froze the
  window), any page (even a remote site navigated to) could call bound functions,
  `devtools()` was a no-op, `percent_decode` sliced UTF-8 at byte offsets (panic), `emit`
  before the page loaded was lost, `background` was ignored, `fogu desktop dev` left Vite
  running after Ctrl+C. Rewritten: a window registry, calls as `fg` tasks, trusted origins
  plus external links in the browser, queued emits, more window APIs; the CLI gained `.fg`
  restarts, Ctrl+C handling, a dev-URL probe and `doctor`.
- `fg` tasks did not keep their own current file/line: a task switch left the interpreter
  pointing at another task's position, so errors could name the wrong file (found by
  `fogu:vm` concurrency tests). The scheduler now saves/restores it per task (switch hook).
- `fogu:vm` deadlines were interpreter-wide; now per task (`Interpreter::deadline`),
  with cancellation (`VmTask.cancel`).
- `fogu:fogumq` client/broker id collision for forwarded RPC calls (found by a Python
  client); the old broker in `fogu/src` has the same issue.
- New: `fogu:grpc`, `fogu:socketio` (+ fogu:web mount), `fogu:security`, `fogu:broker`
  (embedded FoguMQ with clusters), `fogu:kafka`, `nats.fogu()`, `Fogu.signal`,
  `ssh.shell`, `vm.spawn`, `sync.Semaphore`, the richer HTTP client, and the C API
  (`ffi/`, `src/embed.rs`). Verified against real servers and official clients: Kafka 3.9
  (and its console tools), nats-server 2.10 + nats.js, socket.io 4.8 (server and client),
  Bun/Go/Rust/Python FoguMQ clients, `bun:ffi`.

## Ninth round (own protocol clients)

- Six client crates replaced by code on the runtime's networking (726 → 660 crates):
  Socket.IO client (Engine.IO v4 over `websocket::dial`), DNS (UDP + EDNS0, TCP on
  truncation; hickory failed on large TXT answers), etcd (tonic + the official protos via
  `protobuf::compile_sources`; the old watch/keepAlive stopped after the first event and a
  second tokio runtime was built), SMTP + MIME, MQTT 3.1.1/5 and AMQP 0-9-1.
- Socket.IO server: socketioxide spawns a task per message, so handlers could run out of
  order; an extractor numbers messages per socket and the interpreter reorders them.
- Gap: the Socket.IO client has no long-polling transport; BullMQ still uses the `redis`
  crate (porting it onto `fogu:redis` would save ~12 more crates).

## Tenth round (SurrealKV, Topcoat, broker admin)

- `fogu:surrealkv`: waiting for a commit inside `FoguObject::call` panicked ("already
  borrowed") when another task used the same store; commits are pollers now. Unclosed
  stores lost their last writes at exit (`native::cleanup` closes them).
- `Fogu.signal.wait()` never answered HTTP requests: they are served at `call_value`
  boundaries, and the wait idled in native code. `Interpreter::serve_http` is called from the
  wait loop and the server thread calls `sched::wake()`.
- HTML attributes from a Fogu map came out in `HashMap` order (different per run): native
  code that walks a map must sort it.
- `fogu:topcoat` reimplements Topcoat's model (the Rust crate is macro-based and cannot serve
  Fogu scripts); its browser runtime evaluates expressions with `new Function` + `with`, so a
  strict CSP without `unsafe-eval` blocks it. Tested with happy-dom, not yet in a real browser
  in CI.
- Gaps: shards have no streaming/suspense; `tc.shadcn` covers the components with CSS in
  shadcn-rs 0.1 (no calendar/command/carousel); Tailwind's browser build needs the CDN.

## `ssh.mount` review

- Works on Linux with sshfs 3.7.1 + OpenSSH 8.9 (key auth, read/write through the mount,
  `readonly`, missing remote folder as an error value, unmount, cleanup at exit). Fixed:
  unmount waited inside `call`; SIGINT/SIGTERM skipped `native::cleanup` (mounts stayed) —
  `signal::arm_cleanup` now runs it; Windows accepted paths, custom keys and `readonly` that
  SSHFS-Win cannot honour. macOS (macFUSE) and Windows (SSHFS-Win) are not tested here.
- A killed process (SIGKILL) still leaves the mount: `fusermount -u <dir>` removes it.

## Eleventh round (performance)

- Benchmarks against Python and Bun (`bench/`, `docs/benchmarks.md`). With the JIT, numeric code
  is close to Bun and 15–40× faster than CPython; the interpreter alone is slower than CPython.
- Fixed: start-up built all 70 native modules (~50 ms → ~8 ms, lazy modules); `list.sort()` was
  O(n²); JSON stringify/parse (allocations, invalid escapes); `join`.
- Gap: strings, maps and JSON are still slower than CPython. The interpreter code suggests why (to be confirmed with a profiler):
  every variable read clones the value, and `Value::Str(String)` copies the whole
  string; environments are a chain of `HashMap<String, _>` (SipHash per lookup). Next steps:
  `Rc<str>` strings, resolved variable slots, a faster hasher.

## Twelfth round (buffers, networking on the runtime, interpreter speed)

- `fogu:net`: `readLine` dropped whatever had been read past the line
  (two lines in one packet gave only the first), and `read` decoded the bytes as lossy UTF-8
  (binary data was corrupted); `readLine` gave `""` at the end of the stream, like an empty
  line. Rewritten on the shared tokio runtime with one read buffer per stream; data comes back
  as a `buffer` (new built-in type, `bytes(...)`), and the end of the stream is `nil`. Waiting
  operations no longer block the other `fg` tasks.
- `fogu:websocket` used an OS thread per connection and polled every 2 ms; connections are
  now tasks on the shared runtime that wake the scheduler, and `app.ws` runs on the upgraded
  HTTP connection instead of a loopback socket bridge. Echo: 15.1k → 28.8k messages/s.
- HTTP requests were served only between the program's calls, so the documented
  `while true { time.delay(100ms) }` loop added up to 100 ms per request (1.2k req/s); they are
  now dispatched while the program waits, each handler in its own task (24.9k req/s; 27.1k
  with `Fogu.signal.wait()`).
- The string gap of the eleventh round: strings are now `Rc` copy-on-write, `s += x` appends in
  place (was O(n) per append), `s[i]` collected every character on each call (now O(1) on
  ASCII, the char count is cached), loop bodies reuse their scope, lookups use FxHash, and
  finished tasks return their stack to a pool.
- `fogu:desktop` was removed (with `fogu init --desktop`, `fogu desktop` and the `desktop`
  cargo feature).
- Split into a workspace: `fogu-core` (language, built-ins, tokio runtime, `Host` trait),
  `fogu-std` (standard library by area, each area but `base`/`io` a cargo feature),
  `fogu-pkg` and the CLI package. A build without a feature drops its optional dependencies;
  importing one of its modules fails as an unknown module.

## Dependency audit (osv.dev, 0.7.1)

- Fixed: zip 2.4 → 9.1 (zip cloaking, SUID bits, symlinks outside the target, permissions
  through symlinks). `fogu:zip` never relied on the crate's `extract`, but its own `unzip` now
  also creates only symlinks that stay inside (checked before anything is created), refuses
  to write through links leading outside and strips setuid/setgid/sticky; `untar` checks
  symlink targets too (the `tar` crate refuses `..` names and writing through outside links,
  not creating such links). quick-xml 0.42 (calamine 0.37, rust_xlsxwriter 0.102);
  rustls-pemfile replaced by rustls-pki-types (tonic 0.14).
- Left: zstd 0.13.3 / zstd-safe 7.3.0 (RUSTSEC-2026-0391, -0395..0404) — rskafka 0.6.0 and
  surrealkv 1.1.1 (the latest) require zstd ^0.13; fixed only in zstd 0.14.3 / zstd-safe 8.2.
  rsa 0.9.10 (Marvin, no fix): only sqlx-mysql uses it, to encrypt the password with the
  server's public key (`caching_sha2_password` without TLS) — no private-key operation, so the
  timing attack does not apply. block-buffer 0.10.4: every RustCrypto 0.10 hash (sha2, sha1,
  md-5, hmac) pins it. ttf-parser (ab_glyph), unsafe-libyaml (serde_yaml) and paste
  (in the lock only, not built) are unmaintained with no drop-in replacement.

## Thirteenth round (JIT speculation, 0.7.2)

- The JIT only compiled numeric loops; `strings` and `maps` spent 60–80% of their time
  in the interpreter walking lists and maps (`for p in back { total + p.len() }`,
  `m["k" + str(i)] = i`, `sum + m[k]`). Lists, maps and text elements now live in loop
  slots as pointers; reads *speculate* the type of the first element/value and every
  helper checks it. A failed check sets `ctx.deopt`: the loop restores the variables as
  they were at the start of that iteration (committed copies in the prologue of every
  iteration of the compiled loop, a few register moves), returns the iteration index and
  the interpreter redoes it. Soundness rule: a guard may only run before any side effect
  of the iteration (push, map write, print, call), otherwise the loop bails at compile
  time; a nested loop whose body has both guards and effects bails too (its later
  iterations would guard after effects of earlier ones). A loop that deopts finishes in
  the interpreter: it is not recompiled with another speculation.
- Measured (median of 11, wall ms): maps 357 → 189 (Bun 275, Go 177), strings 88 → 68
  (Bun 52, Go 39); the other benchmarks unchanged. Of what remains in `strings`, the
  split/join and the pushes are native; in `maps` the hashing and growth of a 300k-entry
  `HashMap<String, Value>` dominate.
- The map value speculation uses the map's first value in iteration order, which is
  arbitrary for a hash map: a map with mixed value types may bail with "would change
  type" (correct, slower) depending on which value comes first.

## Fourteenth round (interpreter scopes, profile)

- Profile of a plain `while` loop and of calls (`FOGU_PPROF=1`, no JIT), self time: the
  `?` plumbing of `Result<Value, String>` 15%, `get_sym` (walk up the scopes, clone) 13%,
  `eval_binary` 12%, `eval_assign` 6%, `Value::clone` 5%, `ok_or_else` of `Expr::Ident` 5%,
  `assign_sym` 5%, `eval` dispatch 5%. Variable access is about a quarter of the time,
  the `Result` moves a fifth, dispatch a sixth: the tree-walker is near its structural
  limit (≈ 240 ns per simple loop iteration, 500 ns per call, 10× a bytecode VM).
- Small scopes in a vector and parameters bound by interned symbols: 5–9% on locals, block
  scopes and calls. The next real step is Phase 4 (the bytecode VM with slots resolved at
  compile time), not more tuning of the tree-walker.

## Fifteenth round (`fogu check`)

- `fogu check` accepts folders, reports every error of a file (the resolver recovers per
  statement; `resolver::check`, used before running, still returns the first), and has
  `--help`, `--json`, `--strict`/`--deny-warnings`, `-q`, `--watch`.
- A conservative type inference in the resolver (`Ty`, `binop` mirrors `eval_binary`): the
  messages are those of the interpreter, so a static error is exactly the error the code would
  hit when it runs. Too many arguments are an error; missing ones are not (they are `nil`).
- New warnings: unused imports, unreachable code after `return`/`break`/`continue`,
  shadowing inside the same function. Unused parameters are not reported (callbacks often
  ignore theirs).
- `tests/spec/error_type_param.fg` and `error_type_return.fg` now pass values the inference
  cannot see (`[x][0]`), so they still cover the run-time checks.

## Sixteenth round (exports and data imports, 0.7.3)

- New export forms (`ExportKind::LetList/Names/All/Default/DefaultDecl`) and
  `ImportKind::Combined`. The default export lives under the key `default` of the module's
  exports (a keyword, so no declared name collides); `import x from` binds it when present and
  the module object otherwise, so every existing `import mod from "./x.fg"` keeps working.
  `export *` is applied when the module ends (`Interpreter::export_stars`), so the module's own
  exports win. Duplicate exports are a parse error (with the line of the first one); exporting an
  undefined name is a resolver error; the interpreter has the same messages.
- `ModuleCache::resolve` returns `Imported` (a module, or a data file's value). `.json` is parsed
  by the core; `.json5 .yaml .toml .xml .csv` go through the new `Host::load_data` (fogu-std's
  `formats::load_data`), since fogu-core cannot depend on fogu-std.

## `fogu:webrtc` (0.7.3)

- Library: str0m 0.24 (sans-IO ICE/DTLS/SCTP, small, actively maintained) over webrtc-rs (a full
  async stack with many more crates). Crypto backend `rust-crypto` (dimpl DTLS on RustCrypto, no
  OpenSSL). Its self-signed DTLS certificate comes from rcgen, which `str0m-rust-crypto` builds with
  dimpl's `aws-lc-rs` feature: aws-lc-sys (C, built with `cc`; it cross-builds for
  x86_64-pc-windows-gnu here) is a new native dependency. Release binary: 72.3 MB against 65.2 MB for the previous
  release build of the main checkout (roughly +7 MB; not measured on the exact same base).
- Each peer: one tokio UDP socket per local address (default: the default-route address and
  127.0.0.1, so local peers connect offline), one reader task per socket and a driver task that
  feeds packets/timeouts to the `Rtc`. The program mutates the `Rtc` under the same mutex and
  drains `poll_output` before releasing it (str0m's single-mutation contract), then pokes the
  driver (`Notify`) since the next timeout may have moved. `on` handlers run from a pump task
  started by the intercepted `webrtc.peer` (it holds an `IoGuard` only while handlers exist).
- STUN is a small binding request of our own (str0m gathers nothing); browser mDNS candidates
  (`*.local`) are dropped from SDP and `addCandidate` — browsers are reached through
  peer-reflexive candidates. The signaling helpers are Fogu code (`webrtc.fg`, run like
  `ai_mcp.fg`); `for msg in ch` is a `DataChannel` arm in the interpreter's `for`.
- Browser interop checked with headless Windows Chrome (CDP) against a WSL process: WebSocket
  rooms with Chrome as caller and as callee, and the HTTP POST variant; text and binary echo,
  nominated pair `succeeded`; and `examples/webrtc_chat.fg` end to end (page → Fogu → page).

## Dependency audit (cargo audit, 0.7.3)

`cargo audit` on 2026-11-06, 764 dependencies, 7 advisories:

| Advisory | Crate | Fix |
| --- | --- | --- |
| RUSTSEC-2026-0436 | calamine 0.37 (OOM on a malformed CFB/OLE2 file) | 0.38.0 |
| RUSTSEC-2026-0391 | zstd 0.13.3 (data of an abandoned stream leaks into the next) | 0.13.4 |
| RUSTSEC-2026-0398, -0403 and 9 unsound warnings | zstd-safe 7.3 (Vec length past capacity, uninitialized memory, use-after-free…) | 7.4.0 |
| RUSTSEC-2026-0433 | pulldown-cmark 0.13.5 (quadratic wikilinks) | 0.13.6 |
| RUSTSEC-2026-0387 | crypto-bigint 0.5 (timing variability) via str0m → dimpl → ecdsa 0.16 | str0m 0.25 (dimpl 0.9, ecdsa 0.17, crypto-bigint 0.7); no code change |
| yanked | clipboard-win 5.4.1 (rustyline, Windows) | 5.4.3 |
| RUSTSEC-2023-0071 | rsa 0.9 (Marvin attack) via sqlx-mysql | **open**: no patched release (0.10 is a release candidate; sqlx 0.9 pins it but RustSec lists no fixed version). Exposure: a MySQL login without TLS (`caching_sha2_password` sends the password RSA-encrypted). Ignored in `.cargo/audit.toml` with the reason |

Unmaintained: `unsafe-libyaml` via serde_yaml → **replaced** by `serde_norway` 0.9 (the maintained fork: same API, parser `unsafe-libyaml-norway`; `serde-yaml-ng` and `serde_yml` still use the unmaintained one). Left as warnings, no fix available: `paste` (a proc-macro helper pinned by dependencies), `ttf-parser` (via ab_glyph for `fogu:image` text; the maintained replacement, skrifa, would need a new text renderer).

## Seventeenth round (sized numbers, runtime cost, 0.7.4)

- **Sized numbers** are ranges and conversions over `int` / `float`, not new run-time types: every
  native keeps matching `Value::Int` / `Value::Float`. `ops::Sized` holds the ranges and Go's
  wrapping; the interpreter, the resolver, the JIT, `fogu:types`, `fogu:ffi` and the buffer accessors
  share it. Arithmetic does not wrap by itself (it stays checked 64-bit): `uint8(a + b)`.
- **JIT errors with a program-specific message** (`parameter 'x' expects int8…`) go through
  `ops::custom_code` (interned, leaked once per distinct message).
- **The line of a JIT error** is a register value passed to the cold error block; `JitCtx::line` is 0
  when native code failed before its first statement, and the interpreter then keeps its own line
  (the call), exactly as when it runs the parameter checks itself.
- **Task stacks**: guarded stacks up to `GUARDED_MAX` (8192), then `sched::slab`. Slab stacks have
  no guard page — their protection is the software stack limit (`STACK_MARGIN` = 512 KB) checked by
  the interpreter and by compiled code on every call. A finished slab stack gives all its pages back
  unless it is one of the first 256 free ones.
- **Start-up**: of ~6 ms for `print(1)`, the program itself takes ~1.5 ms (0.5 ms registering the
  lazy module table and `Fogu`); the rest is process creation, page faults of the 70 MB image and,
  where transparent huge pages are set to `always`, zeroing the allocator's first 2 MB pages.

## Eighteenth round (deadlines in native code, direct ffi, workers, 0.7.4)

- **Deadlines in native code**: one mechanism for stack overflow and timeouts — the stack limit
  lives in `jit::Watch` (an `Arc` shared with a watchdog thread), read with an **atomic load**
  (a plain load was hoisted out of a nested loop by Cranelift's redundant-load elimination: the
  loop then never saw the limit change). Arming and firing hold `Watch::armed`, so a deadline
  cannot stop the native code of another run. Functions and loops compiled for a run with a
  deadline are separate specializations (`FnKey::checked`, `LoopKey::checked`): code without a
  deadline has no check in its loops.
- **Direct ffi**: while native code runs, the interpreter is marked (`NativeGuard`): a Fogu
  callback run by a C function called from compiled code finds the interpreter through
  `interpreter::native_interpreter()`, and the JIT is not re-entered until the native code returns.
- **False deadlock**: see the changelog; found because `surrealkv.fg` failed about once in 20 runs.
- **Workers**: the worker's top level runs once on its thread; calls are served one at a time
  (its own `fg` tasks only run during a call).

## Concurrency audit (0.7.4)

Three read-only reviews of every module that hands work between threads; the confirmed findings
that were fixed are in the changelog. **Found and not fixed yet** (each has its interleaving in the
review; none is new in 0.7.4):

- `fogu:net`: a `setTimeout` that fires in the middle of `readLine` / `readExact` / `readAll` drops
  the bytes already read (they live in the cancelled future); `close()` does not cancel a pending
  `accept` / `read` of another task (the port stays bound until it returns).
- `fogu:websocket`: the connection task does not read while it flushes a write — two Fogu peers
  that both send more than the socket buffers hold, without reading, block each other.
- No backpressure: WebSocket inbox / outbox, SSE `send`, the watcher, `fogumq` / `nats` / `mqtt`
  subscriptions and the broker's per-client queue grow without bound while the consumer is slow.
- `Fogu.signal`: once the program listens to SIGINT / SIGTERM, Ctrl+C only acts when the program
  waits cooperatively — a CPU-bound loop cannot be interrupted (a second signal should force the exit).
- `fogumq` / `nats` clients that are dropped without `close()` keep their reader thread and socket.
- Broker: a call whose handler never answers keeps the caller's connection open after the caller
  left; a connection accepted in the same instant as `close()` can outlive it.
- `sched::IN_FLIGHT` is process-wide: an operation in flight on one interpreter thread (a
  `sync.Worker`) can hide a deadlock on another until it finishes (the worker's own call is
  discounted with `sched::set_served`). *Changed in 0.8.11 by FDE M1, which is in validation: the count
  is per thread (`sched::Signal`) and `set_served` is gone. Its tests pass on macOS and Linux and under
  ThreadSanitizer; until M1 is measured on Linux hardware (see "0.8.11 — FDE M1" below) this stays a known gap.*

## Nineteenth round (under 1.5× of Go on every benchmark, 0.7.5)

Goal: no program of `bench/` slower than 1.5× its Go version; nothing slower than 0.7.4. How each
cost was found matters as much as the fix, because none of them showed in a profile of the
interpreter:

- **`getrusage` hides it.** User + system time of the short benchmarks was *below* Go's while the
  wall time was 1.5–2× above. `CLOCK_PROCESS_CPUTIME_ID` read inside the process agreed with the
  wall clock: only wall time was used from then on (`startup-trace` feature: `runtime::mark`).
- **Transparent huge pages (`always`) at start-up**: a program with nothing but `mimalloc` as its
  allocator reached `main` 1 ms later than the same program without it; `prctl(PR_SET_THP_DISABLE)`
  removed the difference. Each first write to a fresh region cleared a 2 MiB page. Turning them
  off for the whole process made `maps`, `records` and `sort` 10–15% slower, hence the scheme of
  `toolkit::startup`: off in a constructor that runs before the allocator, on again when the
  interpreter starts, except for 8 MiB around the first heap allocations (`MADV_NOHUGEPAGE`).
- **The second thread**: 0.2 ms to create, and at exit the kernel had to wake the main thread
  (asleep in `join`) to end it — 0.35 ms after a 1 ms run, 0.8–1.7 ms after a 6 ms one (its CPU
  had gone idle). The interpreter now runs on the main thread, on a 1 GiB `corosensei` stack.
- **Dynamic OpenSSL costs 0.5 ms of start** (measure with the release's static link: the
  `X86_64_UNKNOWN_LINUX_GNU_OPENSSL_*` variables of `server/publish-all.sh`).
- **Cranelift's loop-invariant code motion depends on branch order.** Its elaboration pass keeps a
  stack of the loops it is in and pops a loop at the first block outside of it; it visits the
  second target of a `brif` first. With `brif c, body, exit` the exit came first and the body was
  placed with no loop on the stack: no hoisting, and pure values defined before the loop were
  re-evaluated at their use inside it. Found by running the dumped IR through
  `cranelift-codegen` with `trace-log`. `jit::order_branches` rewrites every branch whose second
  target is in fewer loops than its first.
- **AVX/SSE mixing**: the compiled Mandelbrot loop took 3.8 ms per pass in Go and anything from 4
  to 50 ms in Fogu, with identical-looking machine code — except that Cranelift, with AVX on,
  emits VEX arithmetic and legacy `movdqa` moves. Found by timing each pass inside the program;
  fixed by generating SSE2 only.
- **Division by a constant** was an `idiv`; **calls** paid a frame, a stack check and an error
  check each: magic-number division (`jit::div_magic`, tested against the instruction) and
  Cranelift's inliner fed with the IR of small functions (`Inner::bodies`).
- **Strings**: each piece of a `split` was two allocations and two pointers away. Inline storage
  for ≤ 15 bytes (`fstr.rs`: an enum whose length byte is the niche, so `Str` is 16 bytes and
  `Value` stays 24) removed the allocations of the benchmark and of most keys and words.

Minimum of 120 interleaved runs (30 for the last three), wall time in ms, same machine (WSL2,
Ryzen 7 5700U), the published binaries (`bench/cmp.py`):

| benchmark | 0.7.4 | 0.7.5 | Go | 0.7.5 / Go |
|---|---:|---:|---:|---:|
| startup | 4.4 | 2.0 | 1.7 | 1.18 |
| fib | 19.1 | 12.4 | 11.5 | 1.08 |
| loop | 30.6 | 24.5 | 20.0 | 1.22 |
| mandel | 11.9 | 6.7 | 5.7 | 1.18 |
| strings | 56.6 | 32.4 | 35.6 | 0.91 |
| maps | 156.9 | 149.5 | 182.1 | 0.82 |
| records | 112.6 | 77.4 | 138.0 | 0.56 |
| sort | 28.5 | 25.4 | 36.0 | 0.71 |
| mandel 1200×1200 | 411.7 | 63.0 | 60.8 | 1.04 |

**Networking** (after the above; `bench/run_net.fg`, 64 connections): the echo servers were
idle 95% of the time — every read was handed to a tokio task and its result handed back, two
wake-ups of sleeping threads per operation, and each completion resumed every waiting task to
ask whether it was the one. In order: completion gates (only the task whose operation ended is
resumed), a reactor on the interpreter thread with direct non-blocking calls, the sockets taken
out of tokio's own epoll (it woke an I/O thread per packet: this alone was 3× on UDP),
edge-triggered permanent registration (no `epoll_ctl` per wait), a short adaptive spin before
sleeping, and no receive on a socket known to be drained. TCP 21k → 89k msg/s (Go 107k), UDP
1.8k → 151k (Go 168k), HTTP 46k → 49–54k req/s (Go 70k), WebSocket 114k → 124k msg/s (Go 80k).
One interpreter thread serves every connection, so beyond some hundred connections Go (all
cores) pulls ahead of a single-threaded Fogu server (256 connections: 61k vs 389k msg/s); with
`tcpListen(addr, { reusePort: true })` in one `sync.Worker` per core Fogu does 471k. After 0.8.3 the plain HTTP server moved to the interpreter thread too (`docs/architecture/direct-http.md`): idle connections hold no task, a few worker tasks serve the ones the reactor reports. One connection 2.4k → 9.2k req/s (Go 3.7k), 64 connections 39k → 56–59k, 1024 connections 32k → 36–41k with a quarter of the CPU and 16 MB instead of 95; with `reusePort`, 4 workers 111k and 8 workers 146k at 1024 connections (Go 91k). **Known gap**: `http.serve` with a trivial handler at 256 connections is 8–18% behind 0.8.3's I/O threads (one core) — use workers.
Buffered reads (after 0.8.3): `readLine` / `readExact` of `fogu:net` no longer copy the rest of the receive buffer per call (lines in bursts 1.5 → 0.6 µs each), streams answer from their buffer — or when nothing else could run — without a trip to the pool (117 MB in 64 KiB chunks: 89 → 22 ms; 2M lines: 930 → 490 ms). A hang at the end of a stream is fixed: a short receive that also took the peer's last bytes was read as "socket empty" although the close had already been reported; the reactor keeps the hang-up. `fogu:vm` runs the benchmarks within 0–10% of
running them directly.

**Size** (after the speed work, same benchmarks): 73.9 MB → 52.2 MB for Linux x64 (Windows
71.1 → 47.2 MB). No single crate is large — the code is spread over some 750 of them — so the
levers are global: `opt-level = "s"` for every dependency except the hot ones (−12%), and
whole-program LTO in one codegen unit for what is published (−20% more). That link needs about
6 GB: the publish script builds one executable at a time, and ARM64 (vendored OpenSSL) keeps
thin LTO (58.7 MB). Identical code folding gave 2% and was not kept; compressing the
executable would be paid at every start.

What is left of the difference in `mandel` and `loop` is the compilation itself (0.5–0.8 ms per
loop, 0.1 ms to start the JIT) and the overflow checks Go does not make.

## Known gaps

- **Not in 0.7.5**: a bytecode VM for non-numeric code (interpreted calls are still ~150–300 ns:
  the tree-walker is at its limit; `docs/bytecode.md` has the design). A single `fg` task still
  cannot be moved to another core (values are `Rc`): several cores are used through `sync.Worker`
  (separate interpreters, JSON between them). `fogu:ffi` functions that take text or buffers, or
  return nothing, are still called through the interpreter. The bundle of a standalone executable
  is parsed and hashed at every start (not measurable for small programs; it grows with embedded
  assets) — changing it needs a trailer the prebuilt desktop hosts can still read.

- Exports are values taken when the `export` runs, not live bindings: `export let n = 0` (or
  `export { n }`) followed by `n += 1` does not change what importers see. A WebAssembly bundle
  serves imported *text* data files from its in-memory file system, but binary ones (images,
  `.bin`) are assets, which a WASI runtime only gets when the host gives access to a folder.
  `fogu check` reports missing relative imports but does not check that imported names exist.

- `fogu:foguMQ-client` (FlowMQ v6) is tested against an in-process mock broker only (Rust unit
  test); it was not run against a real FlowMQ server. `apikeyGet`/`apikeyList` return the raw
  JSON text. The original draft's callbacks were no-ops; they now feed the inbox objects.

- Memory per `fg` task is ~9 KB (Python asyncio ~2 KB, Bun ~1 KB). It was ~25 KB: with
  transparent huge pages set to `always`, some task stacks got a whole 2 MB page on their first
  fault (now `madvise(MADV_NOHUGEPAGE)` on every stack), and the JIT entered its compile path on
  every call of an already-rejected function, touching a third stack page in each task (rejected
  keys are now answered before that path). What is left: 2 stack pages (a parked task sits ~3.8 KB
  deep, so the 4 KB page boundary is crossed during the call) plus ~1 KB of heap. Freeing the
  pages below the stack pointer at park time is not safe with that little room: corosensei saves
  the suspended context just below it. Each task has its own stack (`DefaultStack`), separate
  from the main thread and from the Tokio workers, which never run Fogu code. Each stack takes 2
  kernel memory maps, so with Linux's `vm.max_map_count` (65,530) a program cannot hold much more
  than ~30,000 tasks at once ("could not create the task stack"). Under 4 KB per task needs
  stackless tasks (a body that parks would be compiled into a state machine), as in Python and
  Bun, or interpreter frames small enough for a task to fit in one page.
- WebSocket connections run on the shared runtime (28.8k echo messages/s with 50
  connections), but every message is still handed to the interpreter thread and its handler
  code is interpreted.
- `const [v, err] = f()` destructures a list result itself: when `f` returns a list (e.g.
  `json.parse("[1, 2]")`), `err` is its second item, not `nil`. Check `typeof(v) == "error"` for
  functions that may return lists. Found in the MCP server (batches) and the broker admin.

- The JIT does not compile strings/lists/maps/structs.
- Generic type arguments and bounds are not checked. The static inference of the resolver
  is deliberately small: literals, annotated parameters/variables, variables never
  reassigned anywhere in the file (by name) and the signatures of `fn` declarations of the
  same file. Fields, call results of methods/modules/imports, struct types and generics are
  `Ty::Any` and never reported, so most type mismatches are still found at runtime.
- No central package registry, no signatures/`fogu audit`, no `fogu fmt`.
- `Fogu.watch` and `Fogu.serve/reply` are not implemented.
- Old dead-code warnings in native modules.
- `system.sleep_ms` blocks the thread (and with it every `fg` task); use `time.delay`.
- Connecting (`fogumq.connect`, `mqtt`, ssh tunnels) still blocks while the
  handshake runs; module functions of `fs` run inline.
- `fogu build --compile` does not embed data files the program reads at runtime.
- TLS (`fogu:tls`, HTTPS in `fogu:web`/`fogu:http`) uses rustls; the HTTP client still uses
  native-tls (OpenSSL / SChannel), so its `ca` option goes through a different stack. The
  standalone `websocket.listen` and `io.listen` (Socket.IO) servers have no TLS option yet (serve
  them through `app.listen(port, { tls })` or a proxy); HTTPS is HTTP/1.1 only. A TLS read that
  ends without the peer's `close_notify` is an error value, not `nil`.
- `fogu:webrtc` has data channels only (no audio/video tracks), no TURN relay (TURN urls in
  `iceServers` are skipped: peers behind symmetric NATs will not connect), no ICE restart or
  renegotiation (channels added after the connection need no SDP), IPv4 STUN only, and no
  `maxPacketLifeTime`/`maxRetransmits` reported back for channels the other side opened.
  `webrtc.connect` pairs two peers per room (the newcomer calls the first member).
- `fogu:kafka` has no consumer groups (rskafka does not implement the group protocol):
  consumers keep their own offsets.
- `fogu:grpc` receives every request of a bidirectional call before running the handler
  (no interleaved streaming); no server reflection.
- `fogu:broker` clusters copy KV writes made while linked (no catch-up of older keys, last
  write wins); members/channel lists are per node.
- The C API serializes calls per runtime (each waits for the previous one) and passes
  values as JSON.
- `Fogu.signal` has no `exit` event (code that runs when the program ends).
- `fogu:dataframe` group/aggregation columns come out in alphabetical order (maps are
  unordered); `fogu:array` holds float64 only.
- `fogu:face` aligns faces by their box (no landmarks): fine for frontal photos, weaker
  for tilted faces. `fogu:hdmi`, `fogu:usb` and the Swarm part of `fogu:docker` have no
  hardware/cluster in the test suite.
- `ssh.mount` uses the system `sshfs` (Linux/macOS) or SSHFS-Win (Windows); there is no
  built-in FUSE implementation.
- Binary size grew with the new modules (image, tract, smartcore…); Polars was rejected
  for `fogu:dataframe` (+70 MB on its own).

## Round 3 on 0.8.3 (fixed in 0.8.4)

The third external test round (0.8.3 on Windows; reports kept outside the repository) found
5 release blockers and 27 other new findings; `CHANGELOG.md` lists what 0.8.4 does for each.
What it showed about the code:

- **Path safety was a property of the URL, not of the file functions.** 0.8.3 canonicalized
  the route path, but `web.file` and `UploadedFile.save` took any string. The check now lives
  where the file is opened: `native::util::contained` (components, then the real path of what
  exists) behind `web.file(…, { root })`, `fs.createReadStream(…, { root })` and
  `path.safeJoin`; without `root`, `web.file` and `save` refuse `..`. Tests:
  `tests/spec/r3_file_safety.fg`.
- **A fix can be the regression**: echoing the request's origin for `credentials: true` (0.8.1,
  for S15) made a harmless misconfiguration exploitable. `web.cors` now never echoes an origin
  that is not listed (`r3_cors.fg`, `web_hardening.fg`).
- **Secrets in messages**: every message that carries a connection URL goes through
  `native::util::redact_url`. New code that formats a URL into an error must use it.
- **Silent degradation at a boundary**: the JSON writer's fallbacks (`null` for NaN, `"<fn>"`)
  are right for a web answer and wrong between a worker and its caller. The writer now notes
  them in a cold path (`json::take_lossy`), and `sync.Worker` asks: plain values cost nothing
  more, the others travel marked (`r3_worker_values.fg`).
- **Exit from a task**: `exit(3)` and `ExitProcess` run the thread-local destructors of the
  calling thread; from a task, with the scheduler and the servers still alive, a destructor
  reached a thread-local already destroyed — an access violation on Windows (msvc builds), an
  abort on Linux when an HTTP server had a request running (found by the soak test, exit code
  134). `native::exit` now ends the process with `_exit` / `TerminateProcess` after `cleanup` and
  a flush of the output. `tests/cli.rs` (`exit_in_a_task_ends_the_process_with_its_code`) covers
  both; the Windows case is still to be confirmed on the msvc release build.
- **The soak test** (`test/test_fogu/soak30/`, outside the repository) found the exit abort, and
  its numbers need care: under WSL2 the monotonic clock ran 8 % fast against UTC (durations in its
  reports are UTC), a refused SQL connection makes `sql.open` wait ~30 s for the pool (as in 0.8.3),
  and a SIGTERM stops the server without draining the requests in flight (a write may be committed
  without its answer — never the other way round). With one server process for 30 minutes of
  active time (no faults): 6.3 M requests, 0 errors, none over 1 s, every confirmed id a row in
  SQLite once, RSS 18.8 → 34.7 MB (+4.8 MB/h in the second half), descriptors 14 → 14, and the
  final `Fogu.exit()` from a task ended with code 0. The ~100 ms p99 of its SQLite routes is the
  queue of 20 writer clients behind one connection that commits (fsyncs) every INSERT (~4.8 ms
  each on that disk); a route that reads a file had a p99 of 3 ms.

### Known gaps after 0.8.4

- Annotations are checked where a value's type is known statically (`let`, parameters, returns,
  and since 0.8.4 the reassignment of an annotated variable); a value of unknown type assigned
  to an annotated variable and struct field annotations (B05) are not; `chan<T>` (§6) and variadic
  annotations are checked since 0.8.4, and the value type of `map<str, V>` is not checked at run time — that
  needs the type in the slot, a change of the value representation.
- An integer beyond the int range in JSON / YAML / TOML is read as a float (2^64 − 1 becomes
  2^64): `Value` has one 64-bit signed integer.
- `math.floor(NaN)`, `int(NaN)` and other arithmetic errors stop the program (a task or a
  request handler only loses that task or request); there is no `try`.
- `typeof(obj.name)` of a native object is `"fn"` for any name, and `fogu check` does not know
  the methods of native objects (it knows the members of `fogu:*` modules since 0.8.4).
- `fogu test --timeout` stops a test that is running code; one blocked for ever in a wait that
  is not a deadlock (a socket that never answers) is not interrupted.
- Uploads are buffered (no `ctx.req.stream()`); there is no graceful shutdown that drains
  requests, no SQL pool, no per-request cancellation.
- Still open from the earlier rounds: B05, B07, B08, L05, L17 (decisions, documented); C02 (W0005
  for `json.parse` and functions without annotations); the value type of `map<K, V>` (C03); a
  `fogu:vm` or test timeout interrupts sleeps but not waits on channels or the network (M45);
  S20, S21, S23 (documented). Fixed in 0.8.4 but to be confirmed on a Windows (msvc) release
  build: N01, the `\\?\` paths (B22, §7, §16), 1 ms timers (§8), `Fogu.env` names (§15).

## The Chat project's limits (0.8.5)

A backend in Fogu (Keycloak, PostgreSQL, Socket.IO, Redis, S3) and its reports listed what blocked it.
Fixed in 0.8.5:

- `fogu:orm` ran each query with `block_on` on the interpreter's thread: with it a read endpoint did
  230 req/s and timed out, with async `fogu:sql` 931. ORM calls are now intercepted
  (`orm::intercept`): the method runs on a copy of the model (same shared state), no object stays
  borrowed, and queries wait cooperatively (`SqlConn::run` → `rt::block_on`).
- One connection per database: `{ pool: n }` on `sql.open` and `create_client`; transactions are per
  task on a connection taken out of the pool (`sql::Txs`, `Held`). With one connection the old
  cooperative wait for another task's transaction is kept (no acquire timeout).
- PostgreSQL NULL parameters (`inline_nulls`), `fogu:s3` buffers, ranges, multipart, signed content
  types and POST policies, `Content-Length: 0` on empty requests.
- Asymmetric JWT (RS/PS/ES/EdDSA, JWKS, OIDC discovery) natively through ring: the pure-Fogu RS256 of
  `libs/oidc` took ~47 ms on the interpreter's thread per cold token.
- gRPC streams both ways; buffers across `sync.Worker`; `formData` and protobuf in the HTTP client.

Also in 0.8.5, after a second pass: request bodies to disk as they arrive (`bodyToDisk`) and binary
answers; Socket.IO `io.use`; `fogu:image` off the interpreter's thread; the language items (`if` as a
value, computed keys, `_` in `for`, `slice` bounds kept in range, `f()?.x` on a tuple, `error(msg,
{ data })`); nested local packages and `link:`.

Still open after 0.8.5: a handler cannot start on the first bytes of an upload (it gets the body
once it arrived, on disk past `bodyToDisk`); a minimal linux-x64 runtime for `--compile`.

## 0.8.6 — Socket.IO across servers, and the FoguOne / MicroAITec reports

Socket.IO:
- **Redis adapter** (`socketio.server({ redis })`, socketioxide-redis 0.4): the server code is generic
  over the adapter (`Kind`: opening a namespace, the service type). Checked with two Fogu processes
  over a RESP3 stand-in, and in `tests/spec/r4_socketio_redis.fg` (two servers, one process, a Redis
  written in fogu:net). Not compatible with the JavaScript `@socket.io/redis-adapter` (socketioxide's
  own protocol).
- **Connection state recovery** (`recovery`): socketioxide's CONNECT packet only carried `sid`, so
  `vendor/socketioxide` is 0.18.9 with one patch (`Socket::set_recovery_pid`, the `pid` in CONNECT;
  `vendor/socketioxide/FOGU.md`). The rest is ours (`Recovery` in socketio.rs): a log of broadcasts
  with offsets (the last argument, as Socket.IO does), sessions kept for `maxDisconnection` after a
  disconnection the client did not ask for (rooms read on the network side before the socket leaves
  them, `socket.data` filled in by the program's task), and the missed broadcasts replayed after the
  CONNECT. Checked with the official socket.io-client 4.8 (transport dropped mid-stream:
  `recovered=true`, no gap) and a hand-written client in `tests/spec/r4_socketio_recovery.fg`.
  Differences from Node: `socket.id` is a new one after a recovery; with the Redis adapter only the
  broadcasts of the same server are replayed. Off by default: a server without it does the same
  work as before.
- TLS for the standalone servers: `io.listen(port, { tls })`, `websocket.listen(port, { tls })`
  (`wss://`), and `websocket.connect(url, { ca })` to trust a server's own certificate.

Language and library: `\u{...}` escapes in strings and templates; `map.clone()`;
`fs.readBytes` / `fs.writeBytes`; `fogu build --compile` leaves out a package's `tests/`,
`examples/`, `bench/`, `docs/`, `*.test.fg` and what its fogu.json lists in `"exclude"`, unless an
import reaches the file (8 → 5 files for a small package; `tests/cli.rs`).

Not changed, on purpose: memory stays reference counted, without a cycle collector — a map that
refers back to its parent through another map is never freed (measured by FoguOne: 200,000 cycles
kept 147 MB); per-request data must not hold such cycles. The SQL pool stays at one connection by
default (`pool: 8` for PostgreSQL/MySQL servers: with more than one connection, a manual `BEGIN` or a
session `SET` could land on another one). Unknown members of native objects still give a bound
method until called (making the access fail needs every native type's `methods()` to be complete).

## 0.8.7 — defer, the conditional operator, statements in an `if` value

- **`defer`** (`Stmt::Defer`, `Stmt::Deferring`). The parser wraps the statements of a body that has a
  `defer` of its own in one `Deferring` (after the prologue, which the resolver, the JIT and the VM read
  in place), so a function without `defer` runs exactly as before. `exec_deferring` keeps the deferred
  calls in a list bound in the function's environment (`DEFER_LIST`, a name no program can write), so
  `fg` tasks interleaving on one thread never mix their defers; the list is empty again when the
  function ends, so a `defer { … }` closure that captures the scope leaves no cycle. On `?` the pending
  `(nil, error)` is saved around the deferred calls. The JIT and the VM refuse functions with `defer`
  (they run on the tree-walker).
- **`c ? a : b`**: `parse_ternary` between assignment and range; at a `?` after an expression,
  `ternary_ahead` parses `expr :` ahead on the same line and goes back (restoring `fn_spans`,
  `type_params`, `no_pipe`), so the postfix `?` keeps every meaning it had. Lowered to the same `match`
  as an `if` used as a value.
- **Statements in an `if` value**: `Expr::Block { body, value }` (interpreter: `eval_block_expr`, a scope
  of its own only when the body declares something; resolver: a scope; VM and JIT: bail). `escapes`
  refuses a `return`, `break`, `continue` or `defer` that would leave the branch.
- **`const v, err = f()`**: one more form of `parse_let`, the same `Stmt::LetList`.

- **Local cycles emptied at scope end** (memory-scopes phase 2; the one part of the `memory-scopes` branch that
  went to `main`). `escape::mark` sets `Stmt::Let::scoped`; `exec_let` notes a `Weak` in the scope
  (`Environment::note_scoped`), and `release` / `reset` / `Drop` empty what was noted. The analysis is deferred
  (`escape::loaded` keeps the files, `escape::undecided` runs it after the program has run 4 µs per source byte),
  because at load it added 40% to a 4,000-line file. Differential test (`tests/stress/scopes_diff.py`,
  2026-11-30): seeds 1–400, 5001–6500 found 7 differing programs — three unsound rules of the phase-1 analysis
  (hidden map method, self-containing list with a callback, store through a possibly-foreign name), fixed and
  pinned in `escape.rs` tests and `tests/spec/memory_scopes_sound.fg`; after the fixes seeds 1–1200, 5001–6500,
  10001–13000 and 20001–24000 (9,700 programs, ~116,000 functions): 0 differ.

Known limits: functions with `defer` are not compiled by the JIT or the VM; Go's `recover` and named
results changed by a deferred call do not exist.

Streams with `fogu:ai` and MCP (`ai_streams.fg`), what is and is not checked: the answer of
`client.stream` as a stream is tested against a stand-in for a provider in the same program (the OpenAI
streaming protocol); no test of the suite talks to a real provider, and the Anthropic and Gemini
streaming formats are covered only by the unit tests of their parsers. Progress piece by piece of a
tool that answers with a stream is sent over the stdio transport only: the HTTP transport of
`ai.mcpServer` answers once, with the joined result.

## FIR prototype (branch `fir-prototype`, 2026-12-01)

Step 0 of `docs/architecture/fir.md`: a crate, `crates/fogu-fir`, that is not part of the
`fogu` executable. It lowers a Fogu subset (the JIT's numeric subset, closures, tuples, `?`,
`defer`) to an SSA representation of Fogu's own, verifies it, runs four passes with a check
after each, specializes it to `fir.num` and evaluates it against the interpreter.

- Tried: one representation that engines read instead of the AST; a verifier for the whole
  structure; effects on named resources; a reference evaluator built from the interpreter's
  own functions.
- Measured (this machine, under load; minimum of many runs): building FIR, its passes and
  the conversion cost 14.7 µs for `fib`, 17.8 µs for the `loop.fg` loop and 76.1 µs for the
  `mandel.fg` loop — 1.7%, 3.7% and 11.4% of the JIT's compile time for the same code (846,
  481, 668 µs). An op is 16 bytes, a value 12, a whole unit 47–55 bytes per op.
- Tests: the evaluator gives the interpreter's output, error messages and lines on 16
  programs in 5 modes; 23 broken units are each rejected by their rule; 5 wrong passes are
  caught; both result layouts pass.
- Decided: the exit conditions are met; step 1 (the JIT from `fir.num`) may start when the
  stabilization phase allows it. Details, findings and the duplication that remains:
  `docs/architecture/fir-prototype.md` §14.
- Step 1, first part (same day): `codegen.rs` compiles `fir.num` units with Cranelift, in
  the prototype only. Same output, messages and lines as the interpreter on 18 programs in 7
  modes. Whole-process time against the runtime's JIT: fib(32) 15.9 ms vs 14.3, mandel 7.6
  vs 7.9, loop 36.6 vs 20.5. The loop is slower because the runtime's JIT divides by a
  constant with a multiply and drops overflow checks it can prove away (range facts); until
  FIR has both, the runtime's JIT stays as it is.
- Then: range facts as a pass over `fir.num` (overflow checks dropped only with a proof),
  division by a constant with the JIT's own multipliers, its inliner and its branch
  ordering. fib(38): 162 ms from FIR against 187 ms from the runtime's JIT; 400 million
  iterations of the `loop.fg` loop: 292 ms against 333 ms. Not slower — but the runtime's
  JIT also checks the stack limit and deadlines and covers lists, maps, `match` and the
  natives, which the prototype does not yet. The JIT is switched only when FIR has all of
  that and `tests/spec` and `bench/` agree (`fir-prototype.md` §15.5).
- Then inside `fogu`: with `FOGU_FIR=1` the JIT asks FIR first for numeric functions
  (a hook, `jit::set_alt_compiler`; FIR's code uses the JIT's context, stack limit and
  error protocol). The whole suite passes with it and without it; 67 functions of
  `tests/spec` go through FIR, 120 stay with the JIT; fib(38) takes 199.8 ms with it and
  199.9 ms without. Loops and the rest of the JIT's subset are next; until then the JIT's
  own front stays, and FIR is an opt-in.
- Loops through FIR inside `fogu` (stage 1 of the migration): the JIT's slot protocol, an
  op that fails deoptimizes to the start of its iteration and the interpreter reports the
  error. With the "small bounds" fact the JIT keys on, `bench/loop.fg` takes 19.0 ms with
  FIR and 19.3 without, 400 million iterations 339 and 336 ms; without that fact the loop
  was 1.5× slower. Stages left: lists/maps/texts with speculation, `match` and natives,
  calls between functions, deadlines, then the removal of the AST front of `jit.rs`.
- Lists of numbers through FIR (stage 2, first part): `xs.len()`, `xs[i]`, `xs.push(n)`,
  `for x in list`, with the JIT's own helpers. The element type is an assumption checked
  at every read; a failed one hands the iteration back to the interpreter. A read that may
  leave after a `push` or a `print` of the same iteration makes FIR decline the loop.
  The spec suite got a fourth mode (`jit+fir`) and six programs for loops and lists.
  Known gap: an arithmetic error after an effect in the same iteration needs frame states.

## 0.8.9 — FNI pointers, non-blocking file I/O, the FoguIAM report, absolute `const`, PostgreSQL types, HTTP/2

- `fogu:ffi`: `*T` types, `Pointer` (owned memory, Buffer or raw origin; bounds-checked for the
  first two, use after `ffi.free` refused), `ffi.new free ptr addr struct`
  (`docs/architecture/fni.md`). Tests `ffi_pointer`, `ffi_pointer_bounds`, `ffi_pointer_freed`.
- File I/O through `rt::offload`; `fs.sync`, `{ sync: true }`, `WriteStream.sync()` (test `fs_sync`).
- From the FoguIAM report: B1 `typ`, B2 `crit`, L3 RSA off the interpreter thread, B5 unknown
  `sql.open` options, B6 an unreachable database fails at once, B3 an unsendable header is a 500,
  L7 405 with `Allow`, L9 `int("x")` is an error value (tests `jwt_header`, `int_text`,
  `iam_report_fixes`).
- `const` freezes its value (`docs/architecture/const-freeze.md` §9; tests `const_frozen*`).

### Known gaps

- From the report, done later in this round: B4 (a native object's missing member read as a
  method value; tests `typeof_member`), L4/L5 (`web.queryAll`, repeated headers joined) and L6
  (`form()` validates; test `iam_report_http`), L10 (`server.close()`, `app.close()`; test
  `web_close`). Then L1 (PostgreSQL types: the native driver, parameters typed by the server;
  `docs/architecture/postgres.md`, `tests/db/postgres.fg`), L2 (a pool of 10 for servers, with manual
  `BEGIN` and session `SET` handled), D2 (`bench/sql/`: once the per-statement ping was removed, point `SELECT`s
  equal psycopg 3's and `INSERT`s and large results are faster; 3× faster than 0.8.8)
  and HTTP/2 (over TLS, server and client; `docs/architecture/http2.md`, test `http2_tls`).
- PostgreSQL: composite types and ranges are read as text; `numeric` is exact text (no decimal type). MySQL
  keeps the `Any` driver. No h2c.
- `const t = xs[i]` freezes the element inside a list that stays changeable: correct under the
  rule, surprising in practice; `fogu check` does not warn about it.
- A Fogu library returning a self-changing map breaks under `const`; the libraries of `../libs`
  were converted with the checker, not audited for this pattern.
- The file-I/O offload costs a thread hop per call when other tasks exist; not measured.

## 0.8.10 — consolidation: copies, atomic writes, failures, the libraries under `const`

- Copies: `clone()` (one level) and `deepClone()` (`docs/architecture/copies.md`; test `copies`);
  `types.clone` no longer shares sized lists and tuples.
- `fs.writeAtomic` (test `fs_atomic`; `tests/durability/`).
- W0007 follows a const into other names (resolver test `follows_a_const_into_other_names`);
  `FOGU_CONST_TRACE=1` names the const that froze a value.
- `fogu:sql`: idle connections pinged before use (`tests/db/faults.fg`, `tests/db/restart.sh`).
- `fogu:scylla`: connect, first prepare and `use` off the interpreter thread (R2).
- Fixed, found by the P1.1 measurement: a call scope with a local closure and a big local container was never
  freed (`docs/architecture/closure-cycles.md`; tests `closures_big_scope`, `tests/stress/closures_local.fg`).
- Measured against 0.8.9 on three engines (`bench/compare.fg`, `bench/compare_stats.py`, `bench/p1/`): below.
- From the 0.8.9 known gaps: "`const t = xs[i]` … `fogu check` does not warn" — it does now; "the
  libraries … not audited" — they were run under the new runtime: 238 tests of fpga, robotics and
  desktop failed (`const` taking state other objects hold); converted with `FOGU_CONST_TRACE`, all pass
  as on 0.8.8.

### Maturity

Four levels, kept apart. A level is claimed only with its evidence, and one level does not imply the next.

- **Implemented**: the code exists.
- **Tested**: reproducible tests pass, named here (the spec suite runs every test on three engines:
  interpreter, JIT, VM).
- **Measured**: there is a number, with the machine, the load, the engine and the number of runs.
- **Validated**: exercised in a representative scenario against a criterion written before the run (a long
  run, a real failure, a real application). Validation covers the scenarios that were run, nothing else.

Machines: **macOS** — the development machine (Intel Core i7-1068NG7, 8 threads, 32 GB), 2026-12-06 to
2026-12-08, other programs stopped but a desktop session open; **Linux** — x86_64, Ubuntu 22.04 in Docker on
that machine (8 CPUs, kernel 7.0.14-linuxkit): a virtual machine, so its numbers compare two binaries run
there and are not absolute figures. "—" means not done. No real ARM64 or constrained hardware was used.

| capability | implemented | tested | measured | validated | not shown |
|---|---|---|---|---|---|
| `const` freezes deeply | yes | `const_frozen*` (macOS, Linux); `../libs` suites (fpga 91, robotics 368, desktop 42) | cost of freezing: +4% on a map-building loop, +11 ms on a 10 MB parsed document, the same on 0.8.9 | the three libraries converted and passing | large applications (FoguDB, IAM, Chat) under it |
| W0007 across names | yes | resolver unit tests; no warning left in `../libs` | — | — | values passed through functions (seen at run time only) |
| `clone` / `deepClone` | yes | `copies`, `copies_graph` (sharing, cycles, closures, 100 000 levels in a task) | — | — | freeing a value about a million levels deep inside a task (gap below) |
| `fs.writeAtomic` | yes | `fs_atomic` | 40 `SIGKILL`s of the writer, 0 torn files (macOS); 25 LazyFS power cuts, 0 torn (Linux) | for those two failure models | real power loss on real disks and controllers; network file systems |
| `fs.sync`, `{ sync: true }` | yes | `fs_sync` | LazyFS: 25 of 25 survived with sync, 25 of 25 torn without | for that failure model | the truncate-then-write window of `writeText` is open by design |
| PostgreSQL types | yes | `tests/db/postgres.fg` (macOS, Linux; three engines) | — | — | composite types, ranges (text) |
| PostgreSQL pool and failures | yes | `tests/db/faults.fg` (macOS, Linux) | `tests/db/restart.sh`: failures only while the server is down (340 ms); P1.1 and P1.3 below | a real restart; 10 minutes of load with 0 failed statements | hours or days of load; a pool against a remote server |
| closure scopes freed (the fix below) | yes | `closures_big_scope` (three engines, macOS and Linux), `tests/stress/closures_local.fg`, `tests/stress/scopes_diff.py` | memory per call and under PostgreSQL load, below | the scenarios run: lists, maps and structs of 250 to 1000 values, the 255 / 256 / 257 / 300 boundary, a 10-minute PostgreSQL load | every pattern of closures and cycles; the residual retention (gap below) |
| HTTP/2 (TLS) | yes | `http2_tls` (macOS, Linux) | `bench/h2/abuse.py` (macOS): rapid reset answered with GOAWAY, 200 concurrent streams then refused, 1 MB headers refused, 500 idle connections leave other clients served (~32 ms); h2load on Linux, below | — | long runs; clients other than h2load, curl and the suite's |
| HTTP error answers (431, 400) | yes | `http_serve` | 200 of 200 delivered (13 to 21 of 200 on 0.8.9), macOS | — | — |
| `tls.selfSigned` certificates | yes | `tls` (macOS, Linux) | — | — | — |
| file I/O off the thread | yes | `fs_sync` (tasks alternate) | P1.4 below | — | disks under load; Linux numbers |
| RSA off the thread | yes | `iam_report_fixes` | P1.5 below | — | Linux numbers |
| tasks that compute (R4) | no automatic yield | — | `docs/architecture/cpu-tasks.md`: lateness = the longest computation between waits (366 ms JIT, 2278 ms VM, 9981 ms interpreter); 20 000 `fs.exists` in a row hold the other tasks 41 ms | — | a decision for a later version |
| `fogu:scylla` off the thread | yes | builds; statements were tested before | — | — | a test against a server |
| FNI pointers | yes | `ffi_pointer*` (macOS, Linux) | — | — | C++ / Rust libraries; raw-origin pointers are unchecked by design; the rest of FNI (ABI and memory rules) is design work for 0.8.11 |
| FDE | no | — | — | — | everything: `FOGU_VISION.md` is a design, not a capability |

**The suite for 0.8.10.** Linux: 849 runs (283 tests, three engines), 0 failed; `tests/db` passes. macOS: 283
tests; `sync_worker` fails on every engine (`{ core: 0 }` pins a CPU, which exists on Linux and Windows only; the
same on 0.8.8), everything else passes. `tests/stress/scopes_diff.py`: 2000 random programs per engine on macOS
and 1000 on Linux, 0 differences between `FOGU_SCOPES=load` and `FOGU_SCOPES=0`. That differential test had been
empty since 0.8.9: its generator declared containers with `const`, so every program stopped at its first write;
it declares them with `let` since 0.8.10 (17 of 2000 programs still end with an error, the same in both modes).

#### The scope leak (fixed) — `docs/architecture/closure-cycles.md`

Found by P1.1: the process grew under a PostgreSQL load while the driver did not. Cause, present in 0.8.9 and
before: a call scope with a local closure and a list, map or struct of about 255 values or more was never freed.

| scenario (macOS, default engine) | 0.8.9 and 0.8.10 before the fix | 0.8.10 |
|---|---|---|
| handler with a helper and a 250-item list, memory after each 5000 calls | flat, 9.1 MB | flat, 9.1 MB |
| the same, 255 or 256 items | 42 → 140 MB | flat, 9.1 MB |
| the same, 1000 items | 132 → 501 MB | flat, 9.1 MB |
| a map of 300 items | 132 → 501 MB | flat, 9.3 MB |
| a list of 300 struct instances | 238 → 931 MB | flat, 7.9 MB |
| a closure stored past the 256th value of a local list (the residual case) | 53 → 183 MB | 53 → 183 MB, kept on purpose |

Flat too with `FOGU_SCOPES=0`, `--no-jit` and `--engine=vm`. The rule that makes it safe did not change: a
cycle is broken only when the count of references to the scope accounts for every one of them, and whatever
the bounded walk does not reach can only lower that count, which keeps the scope.

#### Speed against 0.8.9 (macOS)

Method: `bench/compare.fg` (a warm-up, then runs interleaved A B B A, every output checked) and
`bench/compare_stats.py` (ratio of medians, B / A, with a 95% interval by bootstrap over whole rounds). "No
difference detected" means the interval includes 1; its width is the smallest difference the runs could have
shown. Load is the 1-minute average; runs started below 3 and the runner refuses above 4. Results taken under
load below 3 and below 4 are not the same precision and are not mixed.

Three binaries (0.8.9, 0.8.10 before the scope fix, 0.8.10), 10 programs, 9 runs per binary, load 1.9 to 3.3:

| engine | against | ratios, lowest to highest | intervals wholly above 1 |
|---|---|---|---|
| JIT | 0.8.9 | 0.915 – 1.002 | none |
| JIT | before the fix | 0.964 – 1.025 | none |
| interpreter | 0.8.9 | 0.956 – 1.011 | none |
| interpreter | before the fix | 0.978 – 1.006 | none |
| VM | 0.8.9 | 0.955 – 1.056 | none |
| VM | before the fix | 0.925 – 1.029 | `maps` 1.029 [1.002, 1.059] |

`maps` repeated with 40 runs per binary, before the fix against after, load 2.5 to 3.0: VM 1.015 [0.983, 1.052],
JIT 1.008 [0.977, 1.024], interpreter 0.993 [0.962, 1.017] — no difference detected (the control `fib`:
0.988 [0.972, 1.008] on the VM, 0.981 [0.965, 1.003] on the JIT). Before the fix, against 0.8.9, `maps` with 40
runs: JIT 0.999 [0.938, 1.019], interpreter 0.997 [0.967, 1.012] (load rose to 4.5 during this one: reduced
precision), VM 1.005 [0.987, 1.020]. With 9 runs the intervals are several percent wide: a difference under
about 3% (5% on the noisier programs) would not have been seen.

#### P1 measurements (macOS unless said)

| what | conditions | result |
|---|---|---|
| P1.1 PostgreSQL, long (`bench/p1/pg_long.fg`: 20 tasks, pool of 5, mixed statements) | PostgreSQL 16 in Docker; 600 s per version, one run each, one after the other; load below 3 at the start, 8 at the end (the test's own) | 0.8.10: 1 493 672 statements, 0 failed, p99 per 30 s window 5.7 – 10.3 ms and not growing, memory 20.3 → 24.8 MB at 60 s → 26.8 MB at 600 s (+0.05 MB in the last 90 s). 0.8.9: 1 519 124 statements, 0 failed, p99 5.2 – 8.6 ms, memory 21.4 → 66.6 MB and still growing (+3.9 MB in the last 90 s) |
| the same, before the fix against after | eight runs of 150 s, interleaved, four per binary, load 1.8 to 2.6 at each start | statements per run 369 944 – 372 381 before, 366 630 – 372 485 after (means differ by 0.3%, less than the spread of either): no difference detected. Worst-window p99 7.0 – 8.3 ms before, 7.3 – 9.2 ms after: four runs each, exploratory. Memory at 150 s: 33.9 – 38.8 MB before, 25.6 – 26.2 MB after |
| SQL after an idle second (`bench/p1/pg_ping.fg`) | the same server | a statement on a connection in use costs the same on both versions; the first one after 1.5 s idle costs about 1.4 ms more on 0.8.10 (the liveness round trip, through Docker's network) |
| P1.4 file I/O (`bench/p1/io.fg`) | 15 runs per version | `readText` 1 KB 16.1 µs (0.8.9) / 16.2 µs (0.8.10) alone, 22.8 / 23.4 with another task running; `writeText` 1 KB 146.0 / 145.0 µs; `readText` 1 MB 113.9 / 117.7 µs; `exists` 2.1 µs: no difference detected |
| P1.5 RSA-2048 signatures (`bench/p1/rsa.fg`) | one series per version | p50 617 µs (0.8.9) / 625 µs (0.8.10) alone, 663 / 672 with another task; a 1 ms ticker is late 284 / 276 µs at p99: no difference |
| HTTP, hyper path (what macOS and Windows use for plain servers), keep-alive | A B B A | requests per second, 0.8.10 / 0.8.9: 1.073 [1.010, 1.115] |
| the same, a connection per request | 20 runs, A B B A | requests per second 0.991 [0.975, 1.010], p50 0.999 [0.980, 1.015]: no difference detected, within ±2% |

#### Linux, against the 0.8.9 release (2026-12-08)

Docker on the macOS machine (8 virtual CPUs): the 0.8.10 build against the released `fogu-linux-x86_64` of 0.8.9,
both on the same copy of the benchmark programs. The load generators run in the same virtual machine, whose
1-minute load was 4.1 (median) and up to 8.3 during the runs, their own work included: **reduced precision**, good
for comparing the two binaries, not for absolute figures or for comparing with the reference machine.
SHA-256 of the binaries measured: 0.8.10 build `906e4ca86911c45cd3b27deac399cfa0f31a422882c8711fdcd5e7aec5be761a`, 0.8.9 release `fb60e40f0604fe111ddda419a9d5c04480b6559e5a10a6b5318df16c71f53fc5`.

`bench/run_net.fg`, 5 rounds, median (it runs 0.8.10 then 0.8.9 in each round, not interleaved); 0 errors everywhere:

| | 0.8.10 | 0.8.9 |
|---|---:|---:|
| HTTP, 64 keep-alive connections, requests/s (p50 / p99 ms) | 52 288 (1.06 / 4.03) | 53 493 (1.07 / 4.04) |
| WebSocket echo, 50 connections, messages/s | 93 111 | 91 611 |
| TCP echo, 64 connections, messages/s (p50 / p99 ms) | 72 950 (0.76 / 2.83) | 75 665 (0.75 / 2.64) |
| TCP echo, 256 connections, messages/s | 59 053 | 54 564 |
| TCP echo, 256 connections, 4 workers (`tcp_workers.fg`) | 232 587 (Go: 230 833) | not run |
| UDP echo, 64 sockets, messages/s (p50 / p99 ms) | 97 505 (0.59 / 2.0) | 98 074 (0.57 / 2.1) |
| scaling, TCP 256 connections, 1 / 2 / 4 cores, 10 runs each | 58 387 / 116 918 / 241 082 | 57 442 / 116 517 / 246 081 |

The 8-core row of "scaling" cannot be measured there (no CPU is left for the load generator). TCP with 64
connections was 3% lower in two such runs, so it and HTTP were measured interleaved (A B B A, 12 runs of 5 s per
binary, load 2.2 to 4.4): TCP 91 663 against 90 967 messages/s, ratio 1.008 [0.998, 1.040], p50 0.62 / 0.63 ms, p99
2.16 / 2.14 ms; HTTP 66 787 against 64 426 requests/s, ratio 1.037 [0.977, 1.127], p50 0.83 / 0.87 ms, p99 3.53 /
4.00 ms. No difference detected; the earlier 3% was the fixed order.

P1.2, HTTP/2 over TLS under h2load (`bench/h2/server.fg`, `/json`; 50 connections, 20 streams each; eight server
starts interleaved, three loads of 200 000 requests per start, load 4.0 to 4.7): every request answered 200 on both;
requests/s, median of 12 loads, 71 542 (61 959 – 78 183) on 0.8.10 and 69 224 (60 835 – 77 704) on 0.8.9; mean time
per request 7.9 – 11.0 ms and 8.3 – 10.9 ms; memory after each load 34.8 – 40.0 MB and 34.1 – 38.7 MB, not growing
from one load to the next. Three loads are not a long run.

P1.3, PostgreSQL (`bench/p1/pg_long.fg`, 300 s, one run per version, one after the other; the server in another
container, reached through the host; load 5.2 before the 0.8.10 run, 1.1 before the 0.8.9 run): 576 227 statements
on 0.8.10 and 550 448 on 0.8.9, 0 failed on both; p99 per window 9.4 – 13.6 ms and 10.0 – 12.0 ms; memory 28.2 →
31.4 MB on 0.8.10 (29.6 – 29.8 MB from 60 s to 270 s) and 28.8 → 49.3 MB, still growing, on 0.8.9. The first
statement after 1.5 s idle: p50 7.9 ms on 0.8.10, 4.9 ms on 0.8.9 (the liveness round trip, about 3 ms through
Docker's network); a statement on a connection in use: 1.34 and 1.37 ms.

### Known gaps

- R8: `%2F` in a path is refused (400) on purpose; when an encoded `/` should be accepted needs a design.
- R4 / P1.6: a task that computes without waiting does not yield; measured, options and a recommendation in
  `docs/architecture/cpu-tasks.md`; until then long computations go to a `sync.Worker` or yield by hand.
- Freeing a list nested about a million levels deep inside a task overflows the task's stack (the drop of
  `Rc` is recursive; 0.8.8 too). Copying such a value works (`deepClone` is iterative since 0.8.10).
- Under `--engine=vm`, a long loop entered once is not handed to the JIT (`cpu-tasks.md`).
- `writeAtomic` after a crash can leave `.<name>.<pid>.<n>.tmp` next to the file; nothing removes it.
- **FIR verification failure, cause to be determined** (`docs/architecture/fir-verify-effects.md`): a loop with a
  statement, then `if true { let … }`, fails the FIR verifier (`pass.effects: two ops whose effects conflict changed
  their order`). On 0.8.9 too. The verifier runs only in the spec suite and debug builds; with it off the loop is
  compiled and four order-sensitive loops give the interpreter's and the VM's results, on 0.8.9 and 0.8.10. Whether
  it is a false positive of the verifier or a pass that reorders is not known. Nothing was changed; for 0.8.11.
- **A scope kept by a closure the walk does not reach** (`docs/architecture/closure-cycles.md`): a closure of the
  scope stored in a local container beyond the first 256 values walked keeps the scope, even when the closure is
  no longer used, because the runtime cannot prove there are no further references. Deliberate: retention, never
  unsafe cleanup.
- Memory under a PostgreSQL load still drifts after it levels: about 1.4 bytes per statement between the first and
  the tenth minute (+0.05 MB in the last 90 s). Not explained; not the scope leak (the same run on 0.8.9 grows 20
  times faster). Longer runs are needed to tell a slow leak from an allocator settling.
- What the speed comparison cannot see: differences under about 3% on the compute programs (9 runs; `maps`, 40 runs,
  about 2%, 5% on the VM) and under 2% on HTTP. `fib`, `loop`, `mandel`, `records`, `parser`, `orders`, `strings`,
  `sort` and `wordfreq` have 9 runs per binary and engine only.
- The 10-minute PostgreSQL run did 1.7% fewer statements on 0.8.10 than on 0.8.9 (one run each, not interleaved).
  The interleaved runs show it does not come from the scope fix; whether the idle-connection check accounts for it
  was not isolated.
- **The published network results are those of 0.7.5** (`bench/results_net.json`, `docs/benchmarks.md`: 2026-11-12, the
  16-thread reference machine). They were not measured again for 0.8.9 or 0.8.10 on that machine, and the multi-core
  TCP cases ("256 connections", "scaling") could not have been on 0.8.9: `bench/net/tcp_workers.fg` kept its
  connections in a `const` map, which 0.8.9 froze — its workers failed at the first connection and the load generator
  waited for ever. The program is fixed in 0.8.10 (`let`); the comparison of 0.8.10 with 0.8.9 above runs both binaries
  on that same fixed program, in Docker, and says nothing about the reference machine. Test and benchmark programs are
  software too: two of them (this one and `tests/stress/scopes_diff.py`) had been broken by absolute `const` without
  anything reporting it.
- **Found in 0.8.11 about the speed comparison above:** `bench/compare.fg` compared files of different ages, and on
  macOS a binary just written starts about 3 ms slower than an older one with the same bytes
  (`docs/architecture/vm-loop-jit.md` §7). The short programs were therefore repeated on 2026-12-09 with the corrected
  runner (same-age copies, a third binary running the script; 21 runs; load 2.0–2.3; macOS x86-64), 0.8.10 / 0.8.9:

  | program | default engine | `--engine=vm` | 0.8.10 against a copy of itself |
  |---|---|---|---|
  | `startup` | 0.938 [0.793, 0.975] | 1.046 [0.958, 1.121] | 0.973 [0.929, 1.060] |
  | `fib` | 1.018 [0.979, 1.056] | 1.001 [0.932, 1.060] | 0.986 [0.941, 1.032] |
  | `loop` | 0.991 [0.982, 1.003] | 0.990 [0.961, 1.030] | 1.011 [0.959, 1.049] |
  | `mandel` | 1.008 [0.967, 1.020] | 0.989 [0.880, 1.010] | 1.001 [0.967, 1.027] |
  | `strings` | 0.995 [0.962, 1.039] | 0.986 [0.967, 1.013] | 1.003 [0.981, 1.024] |
  | `sort` | 1.014 [1.003, 1.047] | 0.999 [0.958, 1.037] | 1.005 [0.984, 1.050] |
  | `maps` | 1.010 [0.990, 1.025] | 1.001 [0.979, 1.055] | 0.997 [0.978, 1.014] |
  | `records` | 0.971 [0.934, 1.006] | 1.019 [0.972, 1.027] | 1.017 [0.952, 1.051] |

  Reading: **no difference detected between 0.8.10 and 0.8.9 on these programs**, within about 5% (the width the
  control shows for the method here). This replaces the JIT ratios of 0.915–1.002 given above for the short programs:
  the part of them below 1 is not confirmed and may come from the file-age bias (which of the two files was the newer
  one in each of those runs was not recorded). The two cells whose interval
  leaves 1 (`startup` and `sort` on the default engine) are not confirmed by the VM run of the same binaries, and
  during the default-engine run a few short test programs were run on the machine by mistake. The conclusion of
  0.8.10 — no regression — stands; "faster on short programs" does not. The interpreter runs and the long
  programs (seconds) were not repeated: 3 ms is below what they can show.
- **Found in 0.8.11, present in 0.8.9 and 0.8.10 as released:** on the default engine, a function with a
  `match` in which one arm binds a name and another does not (`n if n > 0 => …`, then `_ => …`) stops the
  program with a panic in `crates/fogu-fir` when the JIT compiles it (its third call). `--no-jit` avoids it.
  Fixed in 0.8.11 (`tests/spec/fir_match_bind.fg`); the spec suite had no such function called often enough.
- **Found in 0.8.11, present in 0.8.10, not examined yet:** the site's server on macOS (the hyper path), loaded
  with 16 keep-alive connections on its largest page (113 KB), answers 1% of the timed requests in 2 to 5 seconds;
  with 4 connections the 99th percentile is under 30 ms (`docs/architecture/performance-0.8.11.md`). Whether it
  happens on Linux is not known.
- **Found in 0.8.11 about `bench/compare.fg`:** on 30 ms programs the binary given second comes out up to
  about 2% behind an identical one, often with an interval that excludes 1 (`docs/architecture/vm-match.md`
  §7). Cause unknown. A difference of that size on a short program counts only if it survives swapping the two.
- **Found in 0.8.11, present in 0.8.10 (before FDE M1 too), fixed in 0.8.11: a `sync.Worker` that ended left its
  program's globals in memory.** The functions of the worker's program hold its global scope
  (`FnValue::closure`) and the scope holds them; nothing broke that cycle when the worker's thread ended. Measured
  on macOS, workers created and ended one after another: about 31 KB per worker for a program with one function, the
  same whether the worker was called, closed or dropped, and about 1 KB more for each top-level function or closure
  of its program (0.2 KB for each constant); the same on the binary before M1 and on the M1 candidate. The memory
  was held by live objects of the ended threads (mimalloc's pages abandoned with blocks in use), not kept by the
  allocator: purging options changed nothing. The worker's thread now drops its interpreter and calls
  `Environment::release_context` on the globals, as `fogu:vm` does for an ended context
  (`crates/fogu-std/src/native/base/sync.rs`): 4 000 workers went from 131 MB to 8 MB.
  `tests/stress/worker_ends.fg` creates and ends 3 000 workers with a program of 50 functions (about 240 MB kept
  before) and checks that memory stays flat; it fails on the binaries without the fix. With the fix the full suite
  and the worker stress programs pass on macOS and on Linux (a Lima VM), the three engines. About 1.6 KB per worker is
  still left by a program of 200 functions, not explained. A worker that still has tasks when it ends is not
  helped: they hold the globals (next entry).
- **Found in 0.8.11, present in 0.8.10 (before FDE M1 too), fixed in 0.8.11 by FDE M3 (below): the tasks still
  suspended when a worker ends are never freed.** `sched::shutdown` forgets them (`std::mem::forget`) instead of dropping them, on the
  ground that the process is about to exit — true of the main program, not of a worker's thread. Each one leaves its
  stack and what it holds, the worker's global scope included (so the fix above cannot free it). About 12 KB more per
  worker with one task waiting on a timer. With M1 a worker's tasks live between calls, so the case is common:
  `tests/stress/worker_lifecycle.fg` grows linearly, about 65 KB per worker created on both binaries (≈ 470 MB in
  30 s, 4.5 GB in 300 s). Freeing them means unwinding suspended coroutines; it is a change to the scheduler, to
  be designed with the end of a worker (FDE M3). Until then, a program that creates and ends workers continuously
  grows; a pool of long-lived workers does not. *Fixed by M3 ("0.8.11 — FDE M3", below): the same program, 30 s,
  469–494 MB → 12–17 MB on the three engines.*
- **Found in 0.8.11, fixed in 0.8.11: the fix above did not free a worker whose functions the JIT compiled,
  nor did `fogu:vm` free such a context.** Found by running the programs of `bench/`, `examples/` and
  `tests/stress/` on the interpreter, the JIT, the VM and the VM without the JIT: `tests/stress/worker_ends.fg`
  printed "flat false" when the JIT's thresholds were lowered (`FOGU_JIT_CALLS=1`). Measured on macOS, 1 000
  workers created, called and closed one after another: with the default thresholds, a worker that called a
  function once left nothing (0.4 MB in all), one that called it twice — compiled — about 92 KB, with the JIT and
  with the VM (92 MB in all); the interpreter alone, 0.4 MB. What was left grew with the size of the worker's
  program — about 37 KB, plus about 1.07 KB per top-level function (0, 50 and 200 functions: 38, 92 and 252 MB):
  the globals were not freed. The cause: FIR's per-thread session keeps each function it compiles
  (`Session::keep` in `crates/fogu-fir/src/runtime.rs`), and that clone makes the function's count 2, so
  `Environment::release_context` no longer counts it as a reference from inside the scope
  (`crates/fogu-core/src/runtime/environment.rs`, `refs_to`) and refuses to break the cycle. A `fogu:vm` context
  whose function was compiled was kept the same way (about 27 KB per context). `release_context` now asks the JIT
  to forget the scope first (`jit::forget_scope`): FIR drops the functions it keeps whose closure is that scope,
  and the entries of its caches keyed by their bodies. Once those bodies are freed their addresses can be another
  body's, so the JIT's pruning (`crates/fogu-core/src/runtime/jit.rs`, `count_new`) now drops a compiled entry
  whose body is gone, which it kept before: with that change reverted, `tests/spec/jit_vm_contexts.fg` (4 500
  contexts, each compiling its own `f`) got 362 wrong results on the JIT and on the VM. After the fix, 1 000
  workers with 0, 50 and 200 functions, the JIT's thresholds lowered: 4.8, 4.8 and 6.0 MB; with the default
  thresholds and two calls, 4.9 MB; `worker_ends.fg` has a round of 1 000 workers whose function is compiled
  at the default thresholds (it prints "flat false" on the binary before the fix, "flat true" after, with the
  JIT and with the VM). A local function compiled on each call of a worker's function does not grow (one body,
  one entry kept).
- **Found in 0.8.11, not fixed: the machine code of an ended worker or `fogu:vm` context stays mapped.** After the
  fix above, about 4.7 KB per worker that compiled something is still left, whatever the size of its program,
  and about 10 KB per `fogu:vm` context whose function was compiled (its code is in the main thread's module).
  Presumably Cranelift's: it never frees the memory of a module dropped without `free_memory` (`cranelift-jit`
  0.136.2, `memory/system.rs`), and a context's code is never released from the module that holds it. Inferred
  from the pattern, not measured directly. Until fixed, a program that creates and ends workers or contexts that
  run hot code grows by a few KB each time.
- **Found in 0.8.11, fixed in 0.8.11: with the JIT, a worker whose functions use a function literal the JIT
  compiled was not freed when it ended, nor was such a `fogu:vm` context.** Found while measuring the
  prototype of FDE M3 (`docs/architecture/fde-m3.md` §9.1). Each worker starts 4 `fg` tasks that build a list
  of 2 000 ints in a local, run one statement, print the list's length and end normally; then it is closed.
  300 workers, resident memory read 3 s after the last one, macOS x86-64, default thresholds:

  | The statement | JIT | `--engine=vm` | `--no-jit` |
  | --- | --- | --- | --- |
  | `const z = 1` | 5 KB | 5 KB | 0 |
  | `[1, 2].map(fn(x) { return x })` | 61 KB | 9 KB | 0 |
  | `[1, 2].map(fn(x) { return [x].map(fn(y) { return y }) })` (two runs) | 63 KB | 9 KB | 0 |

  One thread running the same code 20 000 times did not grow: the cost was per ended worker. It needed the
  function JIT (with `FOGU_JIT_CALLS` at a million, 5 KB), and it grew with the worker's program: 62, 111 and
  248 KB with 0, 50 and 200 more top-level functions — the pattern of a worker whose globals are not freed.
  The cause is the one of the fix above, one level down. FIR's session keeps each compiled function
  (`Session::keep`); the literal's closure is the scope of the call that made it, whose parent is the
  worker's global scope. `jit::forget_scope` let go only of the functions whose closure *is* the global
  scope, so the literal stayed, held the globals from outside through its scope, and
  `Environment::release_context` refused to break their cycle. `forget` (`crates/fogu-fir/src/runtime.rs`)
  now lets go of every function whose closure is the released scope or a scope inside it (its chain of
  parents). After the fix: 9 KB per worker (11 KB with 200 more functions: it no longer grows with the
  program); a `fogu:vm` context whose function maps with a literal, 146 KB → 6 KB per context. The VM's
  9–10 KB did not change and does not grow with the program: the machine code of the entry above.
  `tests/stress/worker_ends.fg` (a round whose worker function calls `map` with a literal; HEAD before the fix
  printed "flat false" with the JIT) and `tests/stress/vm_context_ends.fg` (new; 2 000 contexts, 293 MB
  before, 13 MB after with the JIT, 22 MB with the VM).
- **Found in 0.8.11, present in 0.8.10, fixed in 0.8.11: the JIT compiled a loop whose frame state gives a variable
  the wrong type, and the process died in Cranelift.** Found by `tests/stress/engines_diff.py` (one program in 2 000, seed
  125, with the JIT and with the VM, which uses it; the interpreter and the VM without the JIT run it). Reduced:

  ```fogu
  fn nz(x) { return x == 0 ? 1 : x }
  fn u4(a, b) {
      let x1 = b
      let k1 = 0
      while k1 < 3 {
          k1 += 1
          if (float(x1) > ((a - b) / nz(a))) { continue }
          b = x1
          b = (float(b) + nz(x1))
      }
  }
  u4(-5, 1)
  ```

  With `FOGU_JIT_CALLS=1 FOGU_JIT_LOOPS=2`, and with the default thresholds when the loop runs 1 000 times (one
  call, no variable set), the process panics in `cranelift-codegen` 0.136.2 (`isa/x64/inst/mod.rs:1380`, a move
  from an integer register to a float one; exit 101), on the current binary and on 0.8.10, macOS x86-64. FIR's
  verifier says why: `state.types: 'b' is a float, its value in the frame state (%3) a int` (line 9) — the loop is
  compiled for `b` a float, and at the call `nz(x1)`, after `b = x1`, `b` holds an int that the frame state
  records as a float. A release build does not run that verifier (`checks` in `crates/fogu-fir/src/runtime.rs`:
  only with `FOGU_FIR_CHECK`), and `tests/spec.rs` runs the JIT with it on, so there the unit is refused instead
  of compiled; its VM run has the verifier off and would have crashed, but no spec program had this pattern.
  `engines_diff.py` now runs the JIT as a release build does, and runs it a second time with the verifier to report
  every unit it refuses. Fixed in `crates/fogu-fir/src/num.rs` (`convert_in`): before a loop unit is finished, a
  frame state that holds a variable with another type than the loop's makes the loop not taken ("a variable the
  loop carries holds another type where the loop may stop"), the verifier's own rule applied always. Converting
  the value instead would change the program: if the op stopped, the interpreter would get `1.0` where it has `1`.
  Such a loop runs on the interpreter. `tests/spec/jit_state_types.fg` (in a function and at the top level): before
  the fix it crashes with the JIT as a release build runs it and in the suite's VM run. Measured: the reduced
  program, a variant with the default thresholds and the program of seed 125 run as on the interpreter (macOS;
  the reduced program also on Linux in the Lima VM, where it crashed the same way before the fix); the full suite
  as before (only `sync_worker.fg`, which pins a CPU, fails on macOS); `engines_diff.py`, 2 000 programs, none
  differs; no loop or function of `bench/` is refused by the new rule (the same units compile), and
  their times stay within the noise of two copies of one binary (2–3% on macOS); start-up, measured in the Linux
  VM — macOS varied by up to 1 ms between two copies of the same binary —: 2.34 → 2.31 ms (`bench/startup.fg`,
  minimum of 300 runs) and 2.32 → 2.39 ms (an empty program), copies of one binary 0.1 ms apart. Not measured:
  ARM64 (where the register move may not fail, and the value would have been read with the wrong type).
- **Found in 0.8.11, present in 0.8.10, fixed in 0.8.11: `cron.every` measured its intervals on the wall clock.**
  `fogu:cron` reads one clock for everything, `SystemTime` (`now_ms` in `crates/fogu-std/src/native/base/cron.rs`):
  when a job is made or restarted and at each tick. A cron expression (`cron.schedule`) needs the calendar, but
  an interval does not: when the system clock is set back, `every` jobs run late by that much, and set forward
  they run early, at once. Seen in `tests/spec/cron_load.fg` on Linux in a Lima VM during a long build: the clock
  was set back 88 ms (chrony), and ten 100 ms jobs were not due 130 ms after `cron.start()` ("due after a full
  interval: 0 0" instead of "10 10"); 60 runs on the quiet VM, the three engines, all passed, and the test passes
  on macOS and in Docker. Fixed: each job's times are kept on its own clock — monotonic for `every`, wall for
  `schedule` — with the earliest due time kept per clock, so an idle `tick()` still looks at no job and reads only
  the clocks that have jobs waiting; with both kinds waiting, the wall clock is read at most once per millisecond
  (two readings per tick had cost a tight loop of idle ticks 14%: 236 → 269 ns; now 239 → 238 ns, macOS). A unit test (`cron.rs`, `every_ignores_the_system_clock_and_schedule_follows_it`)
  sets the clock back and forward around both kinds. A consequence: on Linux and macOS the monotonic clock stops
  while the machine sleeps, so an `every` job no longer runs at once on waking; it waits the rest of its interval.
- FNI beyond pointers (ABI and memory rules) and FDE are design or research, for 0.8.11: nothing of them is a
  capability of 0.8.10.
- A const that takes a value another object holds freezes that object (the rule; `FOGU_CONST_TRACE`
  finds it). Programs written before 0.8.9 must be converted as `../libs` was.

## 0.8.11 — FDE M1: a worker runs its scheduler (in validation)

`docs/architecture/fde.md` §4. A `sync.Worker` no longer blocks in `for call in rx`: between calls it runs its
scheduler (`sched::wait_for_work`), so its own `fg` tasks advance, and a call arrives as a wake-up. Each thread
has its own wake signal (`sched::Signal`: a generation, the count of its work in flight, its condvar and, on
Linux, its reactor's eventfd); the process-wide `sched::wake()` stays for work that does not know its thread.
`IoGuard` counts against the thread that made it, and `sched::set_served` is gone. An idle worker does not spin
before sleeping: a worker that spun while its caller serialized the next call cost that caller up to 17% more
CPU on 64 KB calls (macOS; the measurements below are with this rule).

The four states of `fde.md` §7, kept apart. A is the binary before M1 (commit 1e3302e), C the candidate (the
working tree on 2026-12-11), both release builds of the same toolchain.

| State | Where it stands |
|---|---|
| implemented | `crates/fogu-core/src/runtime/sched.rs`, `reactor.rs`, `crates/fogu-std/src/native/base/sync.rs`; not committed |
| tested | yes on macOS x86-64 and on Linux x86-64 (Docker on macOS); details below |
| measured | **provisional**: macOS x86-64, and Linux x86-64 in a VM on the same Mac; not on Linux hardware, not on ARM64 |
| validated | no: no real program has used it on several cores |

**Tested.** The acceptance tests of §6 (`tests/spec/sync_worker_tasks.fg`: a ticker between calls, a consumer
fed by calls, 10 000 calls from 8 tasks to 4 workers in order, `close` during a call, a deadlock reported) pass
on the three engines. Stress, 300 s per engine, three engines, on macOS and on Linux: `tests/stress/worker_wakeups.fg`
(8 workers finishing background file reads while 8 tasks call them, a watchdog that fails on a 10 s stall) — 0
wrong answers, every worker's own tasks moved; `tests/stress/worker_lifecycle.fg` (workers closed or dropped at
random during calls, each call counted) — 0 wrong answers, every call ended with exactly one result. `cargo test
--release`: everything passes on Linux; on macOS everything but `sync_worker.fg`, which pins a worker to a CPU
(Linux only) and fails the same way on A. ThreadSanitizer (nightly, `-Zsanitizer=thread` with the standard
library instrumented, the `base` and `io` areas, the system allocator, Linux): the worker spec tests on the
three engines and both stress tests for 30 s, 0 reports; a deliberate data race built the same way is reported,
so the build detects one. Code the JIT generates is not instrumented; the coroutine stack switches are not
annotated (no report came from them).

**Measured, provisional.** macOS: Intel i7-1068NG7 (4 cores, 8 threads), 2026-12-11, load 1.1–2.2 with Spotlight
and Metal compiler services often at 50–150% of a CPU (recorded every 30 s); Linux: Ubuntu 26.10 in a Lima VM
(vz, 8 vCPUs that hide which are SMT siblings) on the same Mac, load 0.1–1.7, OpenSSL 3 linked dynamically for
both binaries. Interleaved runs (A C C A), medians.

| | macOS A | macOS C | Linux VM A | Linux VM C |
|---|---|---|---|---|
| call round trip, 8 B (µs) | 5.99 | 1.65 | 49.6 | 1.78 |
| call round trip, 64 KB (µs) | 195.7 | 206.0 (**1.05**) | 315.5 | 316.3 (1.003) |
| call round trip, 1 MB (µs) | 3241 | 3251 (±15% spread) | 3791 | 3788 |
| latency p50 / p99, one task (µs) | 5 / 8 | 1 / 7.5 | 46 / 138 | 1 / 126 |
| latency p50 / p99, 8 tasks on 4 workers (µs) | 23 / 43 | 25 (**+2**) / 34 | 245.5 / 389.5 | 246 / 391.5 |
| calls to an idle worker while 3 compute (count) | 254 k | 643 k | 38 k | 336 k |
| idle CPU, 8 sleeping workers, 3 s | ≤ 0.01 s | ≤ 0.01 s | ≤ 0.02 s | ≤ 0.02 s |
| programs of `bench/`, three engines, C / A | — | 0.966 – 1.049¹ | — | 0.967 – 1.011² |

¹ Besides `orders` without the JIT, 0.908, where A's runs spread 1.6×. ² `records` on the default engine gave
1.165 with runs spread 2.6×; repeated with 21 runs: 0.996.

Linux VM only: a CPU kernel (`fib`) split over 1, 2, 4, 8 workers runs 1.96×, 3.4× and 3.6× faster than on one,
the same on A and C (the gain stops near the 4 physical cores); TCP echo over workers (`bench/run_net.fg`
scaling, server on n vCPUs, load on the others) gives C / A = 1.05, 1.00 and 0.995 on 1, 2 and 4 vCPUs, and C
reaches 98% of Go's throughput on 4.

Open before M1 is closed:
- Two differences seen on macOS only: 64 KB calls cost C about 5% more than A, in time and user CPU, and with 8
  tasks on 4 workers C's median latency is 25 µs against 23 (12 runs each: C 24–31, A 23–24; C's p99 is
  lower). Neither appears in the Linux VM. The suspected cause is SMT: a hardware thread spinning or sleeping next to
  the caller's. It is not verified — the VM hides the topology; it needs `taskset` on Linux hardware, sibling
  against separate physical core. Decided on 2026-12-11: both are accepted provisionally, because they appear
  on one platform only, are small next to the gains above (an 8-byte call 3.6 times faster on macOS, 28 times in
  the Linux VM), and their cause is not known; they are to be confirmed or removed on Linux hardware before M1
  is called measured.
- In the Linux VM a thread woken from sleep answers about 50 µs late, on A and on C (the p95 of a single task's
  calls, the median with 8 tasks): ten times macOS. Probably the cost of waking a halted vCPU; to be checked on
  hardware.
- The measurements of §7 on Linux hardware, x86-64 and ARM64, including servers on pinned cores.
- ~~Memory: a worker that ends leaves its suspended tasks behind, and with them its globals (a known gap of
  0.8.10, above).~~ Fixed by M3 (next section). What is left: a few KB of machine code per ended worker that
  compiled something (above), and A.7's sockets (next section).

## 0.8.11 — FDE M3: the end of a worker (implemented)

`docs/architecture/fde-m3.md` (§10 has the details). A worker ends `closed`, `failed` or `exited`; its creator
learns how on `w.done`, a channel that yields the reason once and is then closed; a call waiting at the end, or
made after it, gets an error that says how it ended. A panic of native code during a call, `process.exit(n)`
and a task's error under `--strict` end the worker, not the process (decisions Q1–Q3). When the worker ends,
its thread drops the tasks it still has, which unwinds their stacks without running Fogu code, then frees its
interpreter and its globals. Before, those tasks were forgotten, and with them the worker's globals (the
known gap of 0.8.10 above). The second bullet of M3, shared channels, waits for M2's `sync.Channel` (Q6).

| State | Where it stands |
|---|---|
| implemented | `crates/fogu-core/src/runtime/sched.rs` (`discard`, end requests, sources), `interpreter.rs` (`CallEnd`), `crates/fogu-std/src/native/base/sync.rs`; `ffi.rs`, `http.rs`, `process.exit` |
| tested | macOS x86-64 and Linux x86-64 (a Lima VM), the three engines (below) |
| measured | **provisional**: macOS x86-64 and the Linux VM; not on Linux hardware, not on ARM64 |
| validated | no: no real program has supervised workers with it |

**Tested.** `tests/spec/worker_done.fg` (each reason, seen by `w.done`, by queued calls and by a call after the
end; `select` over three `done` channels with a `timeout`; 0 live worker threads at the end) passes on the
three engines on macOS and Linux. 1 000 workers whose tasks sleep, each closed and its `done` read: 0 live
threads (macOS). `cargo test --release` on macOS: everything but `sync_worker.fg` (CPU pinning, Linux only,
as before). `tests/stress`: every program on macOS, the worker programs on Linux, three engines.
`engines_diff.py`: 2 000 programs, 0 differences. A task waiting inside a `fogu:ffi` callback is dropped too:
the callback returns 0 to C while the scheduler discards, so C finishes; no abort, no Fogu statement ran after.

**Measured, provisional.** `tests/stress/worker_lifecycle.fg`, 30 s, peak memory on macOS: 469–494 MB →
12–17 MB on the three engines; 21–25 MB in the Linux VM over 20 s. Ending a worker costs 75–90 µs per
suspended task on macOS, on the worker's own thread. `bench/`, three engines, macOS, against an A/A control:
no difference beyond the control's spread except `orders`, 0.971 on the default engine and 1.025 on the VM
(20 rounds). It is not added work: callgrind counts 44.82 → 44.65 G and 13.69 → 13.33 G instructions (the
VM's run loop, compiled differently, runs 9.84 → 9.48 G), and in the Linux VM both are faster (0.984, 0.987).
A code-layout effect of that loop on that machine; accepted on 2026-12-11 on that ground, to be looked at
again if a later build keeps it.

- **Found in 0.8.11 (M3 prototype, then the implementation), fixed in 0.8.11: the socket of a task dropped
  while it waited on it stayed open.** On Linux about one listening socket in four of the discarded tasks
  stayed open (100 / 200 / 400 workers whose task waited in `accept`, closed: 30, 49 and 95 descriptors more
  than at the start, in LISTEN); with every task in `accept` before the close, all of them, on Linux and on
  macOS (the share was only the tasks that had run). An `accept` — and on macOS any network wait, TLS on both —
  runs as a future on the shared I/O runtime that holds the socket, and dropping the task never stopped it.
  The poller now stops the future when it is dropped before taking the result (`rt::spawn_cancellable`,
  `net.rs` `op`): Linux 106 → 6 descriptors (the I/O runtime's own, the same for 10 and 400 workers), macOS
  100 → 0 listeners. `tests/spec/worker_end_sockets.fg` fails before the fix and passes after
  (`fde-m3.md` §10.1). No cost detected: 20 000 TCP round trips on macOS, minimum 1.003, as an A/A control.

**Not fixed.** The machine code of an ended worker (above), a few KB.

## 0.8.11 — FDE M2: messages across workers (implemented)

`docs/architecture/fde-m2.md`. `sync.Channel(n)` is a channel that can be given to a worker and that every thread
uses as a `chan(n)`; what crosses — through it and through `w.call` — is a message, a tree of owned nodes copied
exactly, no longer JSON text; a worker's call queue has a limit (1 024 by default). The end of a shared channel
when every other thread that held it has ended is M3's second bullet (`fde-m3.md` §3.7).

| State | Where it stands |
|---|---|
| implemented | `crates/fogu-core/src/runtime/message.rs`, `shared.rs` (the channel's core, one handle per thread), `interpreter.rs` (send, receive, `select`), `value.rs`; `crates/fogu-std/src/native/base/sync.rs` (`sync.Channel`, `w.call` on messages, the queue) |
| tested | macOS x86-64 and Linux x86-64 (a Lima VM), the three engines (below) |
| measured | **provisional**: macOS x86-64; not on Linux hardware, not on ARM64 |
| validated | no: no real program has used it |

**Tested.** `tests/spec/worker_messages.fg` (NaN, the infinities, `-0.0`, ints beyond 2^53 and at the extremes,
text with NUL, nested and empty containers, a tuple inside a list, a `list<f32>` that stays one, a duration, a
range, an error and its cause, a 64 MB buffer; a function, a struct instance, a `chan`, a native object refused by
type, also inside a list), `tests/spec/shared_channel.fg` (a worker sends until `close`; order per sender with 4
workers × 10 000 values; `select` over a local and a shared channel, on the creator and in a worker; `close` seen by
receivers on 3 threads; an unbuffered send waits for its receiver on the other thread; the same handle however the
channel arrived; a channel sent through a channel; a worker that held one ends and the creator's `for` ends; a
channel never shared stays open), `tests/spec/worker_queue.fg` (`{ queue: 2 }` with 8 callers: never more than 2
waiting, every call answered; callers waiting for room when the worker fails each get the error). Each passes on
the three engines on macOS (the first two 5 times in a row) and in the Linux VM. `tests/stress/shared_channels.fg`
(4 workers, buffers drawn among 0, 1 and 64, a worker holding a channel closed while it is waited on, a watchdog
on stalls): 20 s per engine, 0 wrong rounds, 12–14 MB on macOS, 21–26 MB in the Linux VM. In the Linux VM the
stress programs of channels and workers (`run.fg channel worker`) all passed; one run of `shared_channels` on the
JIT reported 602 s of wall time with the right output and no timeout, which three repeats (20.0 s each) did not
reproduce: the VM was most likely paused while the host slept. `cargo test --release` on macOS: all but `sync_worker.fg`
(CPU pinning, as before); two expected outputs changed on purpose — the refusal's list of what crosses, and a call
made after the worker exited, which now says how it ended (`worker_done.fg`). `engines_diff.py`: 2 000 programs,
0 differences. Back-pressure: 1 000 values of 1 MB through a `sync.Channel(4)` drained by the creator, 15 MB peak on
the three engines.

**Measured, provisional** (macOS x86-64, interleaved runs):
- `w.call`, JSON against messages, one binary (the minimum of 6 runs of `bench/fde/calls.fg`, µs a call): flat text
  1 KB 9 → 2, 64 KB 192 → 16, 1 MB 3 410 → 192; a list of small maps of 1 KB 34 → 31, 64 KB 1 774 → 1 344, 1 MB
  29 904 → 27 079; 8 B within 1 µs. Messages were faster on every payload, so `w.call` moved to them (§3.5's rule)
  and the JSON path was removed.
- A shared channel (`bench/fde/channels.fg`): a round trip to a worker and back 1 µs at 8 B, 17 µs with 64 KB of
  text, 203 µs with 1 MB; from a worker into the creator about 450 000 messages a second unbuffered, 400 000 with a
  buffer of 1, 1.3 million with a buffer of 64.
- No cost without shared channels: every program of `bench/`, three engines, against the build before M2 with an
  A/A control (control 0.987–1.025 on the minimum): the build after within 0.980–1.028; `records`, `sort` and `fib`,
  just above the control, repeated with 20 runs: 0.998, 0.991, 0.987 (control 1.001–1.002). Local channels:
  `tests/stress/channel_flood.fg` 0.979–0.986, `channel_waiters.fg` 0.995–1.002 on the three engines.

**Not done.** A timeout or cancellation of one call (decision E6: a `sync.Channel` with `select` covers it). A
deadlock between workers is not detected: a task waiting on a shared channel is never reported as one; the wait
ends when the channel is closed, which happens at the latest when every other thread that held it has ended.
The measurements on Linux hardware and ARM64.

## 0.8.11 — FDE supervision library (implemented) and watching many workers (fixed)

`docs/architecture/fde-supervision.md`. `../libs/supervisor` (0.1.0, experimental) restarts workers by a
strategy (one-for-one, one-for-all, rest-for-one), with restart types, a limit of restarts per period, ordered
stops, a wait for a replacement (`sup.restarted`) and supervisors inside supervisors. It is about 400 lines of
Fogu on M3's `w.done`, with no runtime support. The runtime decision (§10): supervision stays a library in
0.8.11. The runtime owes it one primitive, an interrupt of a worker in a call, which needs a note of its own.

| State | Where it stands |
|---|---|
| implemented | `../libs/supervisor/main.fg`; in the runtime, the inbox of `w.done` (`crates/fogu-std/src/native/base/sync.rs`, `fde-m3.md` §10.2) |
| tested | macOS x86-64 and Linux x86-64 (a Lima VM), the three engines (below) |
| measured | **provisional**: macOS x86-64; not on Linux hardware, not on ARM64 |
| validated | no: no real program has used it |

**Tested.** The library's ten tests (`tests/run.fg`) each pass on the three engines, on macOS and in the Linux
VM: the three strategies with children that keep or lose their state, the restart types, the limit (with
`intensity` 0 and failures spread beyond the period), starts that fail at the start and during a restart, the
arguments, `close`, a tree whose inner supervisor gives up, a child stuck in a call (`shutdown`),
`restarted`, and a soak of random failures under the three strategies. Every test also checks that no worker is
left (`sync.testLiveWorkers`). The soak passed 20 times in a row on macOS (3.1 s each). One earlier run took
more than 120 s, while the Mac slept, and was not reproduced. The soak found one defect of the library: an end
lost under one-for-all. The tests found two others: a caller had no way to wait for a replacement, and
`sort()` returns a new list.

**The runtime defect it found.** Each waiting `w.done` was a scheduler source polled under its worker's lock
on every pass and on every look at an external channel. Closing N workers one by one cost about N² (`fde-m3.md`
§10.2). Fixed with one inbox per watching thread. 1 000 workers closed in reverse order 381 → 54 ms; a
supervisor of 1 000 children closed 566 → 63 ms. `cargo test --release` (macOS) shows only the known
`sync_worker.fg` failure (CPU pinning). The stress programs of workers and channels pass on the three engines,
on macOS and in the Linux VM; so do `worker_done.fg`, `worker_messages.fg`, `worker_queue.fg`,
`shared_channel.fg`, `worker_end_sockets.fg` and `sync_worker_tasks.fg` in the VM. No cost on `bench/`,
measured against the build before with interleaved runs (macOS). Two identical copies of a binary differ by
3–5 ms a start when one file is older (A/A: `startup` 15.0 against 19.6 ms). The comparison was therefore
made between two fresh copies: the long programs 0.998–1.010 on the minimum. The short ones were noisy at 6
rounds; with 20 rounds `fib`, `loop`, `maps`, `sort` and `vm_short` were 0.996–1.012 on the minimum and at
most 1.000 on the median.

**Measured, provisional** (macOS x86-64, `../libs/supervisor/bench/scale.fg`, two runs each, with the fix):

| children (one-for-one) | 10 | 100 | 1 000 |
|---|---|---|---|
| start | 4 ms | 33 ms | 0.34–0.37 s |
| memory per child | 330 KB | 240 KB | 231 KB (233 MB in all) |
| CPU at rest, 5 s | 0–10 ms | 0–10 ms | 0 ms (`ps`, 10 ms steps) |
| failure to the replacement answering a call (20 times) | median 0.6 ms | 0.6–0.7 ms | 0.7–0.8 ms, at most 1.9 ms |
| close (children in reverse order) | 0.4–0.6 ms | 4–6 ms | 44 ms |
| one-for-all restart of all | 3 ms | 21–24 ms | 0.27 s |

Before the fix, 1 000 children started in 0.50 s, closed in 71–89 ms after a rest (0.57–0.6 s without one) and
restarted one-for-all in 1.04–1.13 s.

**Not done.** Ending a worker in the middle of a call (a runtime primitive, decision R2). A supervisor acts
only when its thread waits. No real program has used the library. The measurements on Linux hardware and
ARM64.
