# Performance in 0.8.11: the starting point and what is tried

| | |
| --- | --- |
| **Purpose** | Say where 0.8.10 stands, per program and per engine, and which improvements are worth trying |
| **Kind of change** | Each candidate below that touches an engine is an architectural change of its own, with its own design, measurements and suite (`engineering-principles.md`). This note changes nothing |
| **Status** | Baseline measured on one machine (macOS x86-64). Candidates are hypotheses: none is profiled, designed or started |

## 1. The target, and what it is not

**Twice as fast is an experimental target per program and per engine.** It is tried where the baseline says
there is room, reported per case with its conditions, and never summed into "Fogu is 2× faster". A case that
reaches 1.3× is reported as 1.3×. A case that cannot move is reported as such.

Measured with every candidate, not after it: peak memory, CPU time, start-up, and — for anything that can
touch servers or tasks — throughput and p50 / p95 / p99 under concurrency (`bench/run_net.fg`, `bench/h2`,
`bench/p1`). A gain in time that costs memory or tail latency is stated as a trade, and the fundamental rule
decides (no regression without a justification that is written down).

## 2. Baseline: Fogu 0.8.10 (macOS x86-64)

`python3 bench/profile.py --runs 9` → `bench/baselines/0.8.10-macos-x64.json`. Binary: the local release
build of the tagged source, SHA-256 `77be1bc63144179b06848c37c840085e2b147d37e16245fe38df47e0e64682bd`. Machine: Intel Core i7-1068NG7, 8 logical
CPUs, macOS-26.7.3-x86_64-i386-64bit-Mach-O, 2026-12-08 23:50. Nine rounds, every program on every engine once per round, order reversed
every other round; one warm-up; **0 runs rejected** (every engine printed the same as the first).
1-minute load before each round: 3.0, 2.8, 2.4, 2.5, 2.6, 2.8, 3.2, 3.8, 4.2. The start threshold (1- and 5-minute load under 3) was met; **the
load rose above 3 during rounds 7–9** on a machine in interactive use. The spread within each case stayed
small (the JSON has every run), and the conclusions drawn below are about factors of 2 to 160, not about
percentages; a comparison at the level of a few percent must not use this file.

Median wall time in ms (and the ratio to the Go program); peak memory in MB as JIT / interpreter / VM / Go:

| program | Go | JIT (default) | interpreter (`--no-jit`) | VM (`--engine=vm`) | peak MB |
|---|---:|---:|---:|---:|---|
| `startup` | 7.8 | 22.5 (2.87×) | 20.7 (2.6×) | 22.4 (2.86×) | 6.8 / 6.8 / 6.8 / 2.3 |
| `fib` | 19.9 | 35.1 (1.76×) | 1761.3 (88.6×) | 35.9 (1.80×) | 9.4 / 7.0 / 9.5 / 2.3 |
| `loop` | 34.1 | 56.2 (1.65×) | 2412.9 (70.9×) | 55.0 (1.62×) | 9.1 / 6.9 / 9.1 / 2.3 |
| `mandel` | 13.5 | 31.3 (2.33×) | 940.1 (69.7×) | 29.4 (2.18×) | 9.4 / 7.0 / 9.4 / 2.3 |
| `strings` | 46.2 | 65.1 (1.41×) | 119.9 (2.6×) | 64.2 (1.39×) | 35.8 / 32.4 / 35.8 / 19.0 |
| `maps` | 168.7 | 140.2 (0.83×) | 253.9 (1.5×) | 144.2 (0.85×) | 52.3 / 47.4 / 52.3 / 29.0 |
| `records` | 164.6 | 130.4 (0.79×) | 148.2 (0.9×) | 130.0 (0.79×) | 78.6 / 76.3 / 78.5 / 36.2 |
| `sort` | 56.1 | 52.4 (0.93×) | 112.3 (2.0×) | 52.2 (0.93×) | 38.8 / 31.0 / 38.7 / 4.8 |
| `parser` | 118.2 | 4707.0 (39.82×) | 4692.6 (39.7×) | 2300.4 (19.46×) | 8.2 / 7.6 / 8.2 / 9.2 |
| `orders` | 32.0 | 5143.0 (160.55×) | 5074.8 (158.4×) | 1610.6 (50.28×) | 15.2 / 15.6 / 16.3 / 6.7 |
| `wordfreq` | 153.1 | 1671.4 (10.92×) | 1618.6 (10.6×) | 928.9 (6.07×) | 38.5 / 36.2 / 38.4 / 40.6 |

`--engine=vm` still hands hot numeric loops to the JIT, which is why the kernels are the same in both columns.

Not in this baseline, and needed before the matching candidate starts: Linux x86-64 on real hardware (the
project's rule of 1.5× of Go is defined on the reference machine, not here), ARM64 Linux, the network
programs, and anything about concurrency.

## 3. What the baseline says

1. **Kernels on the JIT are near Go already** (0.79× to 2.33×). `maps`, `records` and `sort` are faster than
   the Go programs here; `mandel` (2.3×), `fib` (1.8×) and `loop` (1.7×) are above the 1.5× rule *on this
   machine* — to be checked on the reference machine before it is called a finding. There is no 2× to look
   for in this column, and it is not a target.
2. **The whole programs are where the time is.** `parser`, `orders` and `wordfreq` run at 40×, 160× and 11× of
   Go by default, and **the JIT changes nothing for them** (default = interpreter within the spread): what
   they are made of — structs and methods, field access, calls with values that are not numbers, `for` over a
   list or a map, text — is outside what the JIT compiles. From `--jit-debug` / `FOGU_FIR_DEBUG=1` on these
   three programs:

   | reason given | where |
   |---|---|
   | `unsupported: struct` | parser (the main loop) |
   | `unsupported: field access` | orders (`submit`) |
   | `a call of a function compiled code cannot call with these arguments` | orders, wordfreq (loops) |
   | `a result whose type is not known` | `rnd`, `gen` in all three |
   | `a variable whose type is not known where paths meet` | parser |
   | `'for' over anything but a range` | wordfreq |
   | `a read of something that is not a list slot with a known element type` | wordfreq |

3. **The VM already gives 2× to 3× on exactly those programs** (parser 2.0×, orders 3.2×, wordfreq 1.7× over
   the default) with the same memory, and it is opt-in. It compiles every function of `parser` and `orders`;
   in `wordfreq` one function is refused (`closure`).
4. **The interpreter alone is 70× to 90× of Go on the numeric kernels.** That is the cost of everything the JIT
   refuses, and the cost of a platform without a JIT backend (32-bit ARM, WebAssembly).
5. **Start-up is 2.6× to 2.9× of Go** (about 21 ms against 8 ms here; this build links OpenSSL dynamically,
   which `CLAUDE.md` says adds about 0.5 ms — the release binary must be measured, not this one).
6. **Memory**: 7–9 MB for a small program against Go's 2.3 MB; `sort` 39 MB against 4.8 MB, `records` 79 MB
   against 36 MB, `maps` 52 MB against 29 MB. The JIT adds about 2.4 MB to a numeric kernel.

## 4. Candidates

Each is a hypothesis. Before any code: a profile that shows where the time goes (`--profile profiling`,
`FOGU_PPROF`), a design note if a fundamental is touched, and the acceptance criteria below.

| | Candidate | Programs it could move | First step | Main risk |
|---|---|---|---|---|
| P1 | **The VM as the default engine for what the JIT does not take** | parser, orders, wordfreq (measured: 1.7–3.2× today, opt-in) | list what stops it being the default: `docs/bytecode.md` "Implementation status", the spec suite on `--engine=vm` (it passes today), start-up cost of compiling to bytecode, memory, every `bench/` program and the network ones | a different engine by default is the largest behavioural surface there is; the interpreter stays the reference |
| P2 | **The VM's own speed** on calls, field access, method dispatch | the same three | profile `orders` and `parser` under the VM | complexity in the run loop; inline caches already exist (`struct-layouts.md`) |
| P3 | **FIR / JIT coverage**: struct fields, methods, non-numeric calls, `for` over lists | the same three, and real programs | count, over `bench/`, `examples/` and `../libs`, how many units each "unsupported" reason refuses; the verifier must be trustworthy first (`fir-verify-effects.md`) | the JIT's rule is "when in doubt, bail"; every extension is a new place to disagree with the interpreter |
| P4 | **The tree-walking interpreter** on numeric code | fib, loop, mandel without the JIT; 32-bit ARM, wasm | profile `loop --no-jit`; compare with the VM without the JIT handing loops over | it is the semantic reference: changes there are the most expensive to get wrong |
| P5 | **Start-up** | every short script, `fogu test`, CLI tools | `--features startup-trace` on the release binary, on Linux | little to gain in absolute terms (about 13 ms here) |
| P6 | **Memory of containers** (`sort`, `records`, `maps`) | memory, not time | what the 39 MB of `sort` are made of | `Value` is 24 bytes by design; sized lists exist for this |
| P7 | memory-scopes phases 3–4 (`memory-scopes.md`) | allocation-heavy code | **conditional**: only with the safety proofs that note asks for and measurements that justify it | a wrong "local" is silent data loss |

### P1, first finding (2026-12-09): the VM does not hand a hot loop to the JIT

`docs/bytecode.md` gives this as the reason the VM is not the default, in a status written for 0.8.1. It is
still true in 0.8.10. A function the function JIT refuses (it builds a map and a text) with a numeric loop of
30 million iterations inside, three runs each, macOS x86-64:

| engine | wall time | `--jit-debug` |
|---|---|---|
| default (tree-walker + loop JIT) | 0.17 – 0.27 s | `loop #1 compiled` |
| `--engine=vm` | 1.44 – 1.64 s | no loop compiled |
| `--no-jit` | 4.00 – 4.15 s | — |

(The machine was loaded when this was run — the test suite had just finished — so only the order of magnitude
counts: the VM is about 8× slower than the default on this shape, and about 2.7× faster than the tree-walker.)

So making the VM the default as it is would trade a 2–3× gain on programs like `parser` for an 8× loss on a
numeric loop inside any function the function JIT does not take. That is a regression the fundamental rule
forbids. P1 therefore starts with one precise piece of work: **a loop running in the VM must be able to enter
the loop JIT** (the VM's registers handed over as the loop's slots and taken back, as the tree-walker does
with its scope). It changes how two engines meet, so it gets a design note of its own before code. The kernels
of the baseline do not show this because their loops are at the top level, which the tree-walker always runs.

**Done (2026-12-09):** the VM lends a hot loop to the loop JIT — the case above went from 1.35 s to 0.17 s on
`--engine=vm`, with no difference detected on the other programs (`vm-loop-jit.md` §7; macOS only). The design is `vm-loop-jit.md`, which also has the count of what the VM does not compile: 245 of 3 251 named
functions over `bench/`, `examples/`, `../libs` and `../server/src` (closures 161, `match` 70). **Done (2026-12-09):** functions
that make closures run on the VM (`vm-closures.md` §8): 94 of 3 252 refused now (`match` 79); no speed-up on a
program built on callbacks (0.993 [0.886, 1.004]) and no difference detected elsewhere — coverage, not speed;
macOS only. **Done (2026-12-09):** `match` and conditional expressions run on the VM (`vm-match.md` §7): 16 of
3 252 refused now; a program built on `match` takes 0.433 [0.411, 0.438] of the time on `--engine=vm` (1 122 →
485 ms; the default engine: 1 111 ms); no regression detected elsewhere; macOS only. Still to do in
the inventory: start-up and memory with the VM on for every program; the network benchmarks.

Order proposed: P1's inventory first (it is the only candidate whose gain is already measured), then the
profiles of P2 and P4, then a decision. P3 waits for the verifier. P7 stays conditional.

### P1, where the VM stands against the default engine (2026-12-09, macOS x86-64)

After the loop bridge, closures and `match`, the VM refuses 16 of 3 252 functions. The profile of the build of
commit `dc92f9c` (`bench/profile.py`, 9 rounds, 0 runs rejected, load 1.8 to 2.4 at the start of the rounds;
`bench/baselines/0.8.11-dev-dc92f9c-macos-x64.json`), medians:

| Program | default, ms | `--engine=vm`, ms | vm / default | default × Go | vm × Go | peak MB default | peak MB vm |
|---|---|---|---|---|---|---|---|
| `startup` | 20.7 | 21.8 | 1.05 | 2.61 | 2.75 | 6.9 | 6.9 |
| `fib` | 33.1 | 35.1 | 1.06 | 1.71 | 1.81 | 9.5 | 9.6 |
| `loop` | 55.5 | 54.6 | 0.98 | 1.67 | 1.64 | 9.2 | 9.2 |
| `mandel` | 30.2 | 28.9 | 0.96 | 2.29 | 2.19 | 9.4 | 9.5 |
| `strings` | 61.8 | 62.3 | 1.01 | 1.48 | 1.49 | 35.9 | 35.9 |
| `maps` | 134.1 | 135.6 | 1.01 | 0.88 | 0.89 | 52.4 | 52.4 |
| `records` | 122.7 | 122.7 | 1.00 | 0.77 | 0.77 | 78.6 | 78.6 |
| `sort` | 49.6 | 48.7 | 0.98 | 0.94 | 0.92 | 38.8 | 38.8 |
| `parser` | 4 814.0 | 2 270.7 | **0.47** | 43.9 | 20.7 | 8.3 | 8.4 |
| `orders` | 5 185.9 | 1 592.7 | **0.31** | 172.7 | 53.1 | 15.3 | 16.4 |
| `wordfreq` | 1 675.3 | 929.1 | **0.55** | 11.5 | 6.4 | 38.6 | 38.6 |
| `vm_hot` | 173.3 | 173.7 | 1.00 | | | 9.4 | 9.5 |
| `vm_short` | 406.3 | 183.3 | **0.45** | | | 9.5 | 9.6 |
| `callbacks` | 566.1 | 343.1 | **0.61** | | | 9.9 | 9.9 |
| `dispatch` | 1 130.3 | 493.8 | **0.44** | | | 7.9 | 8.0 |

Reading:

- **The 2× target is met by the VM on the programs it was set for** — `parser`, `orders`, `vm_short`,
  `dispatch` take less than half the time of the default engine, `wordfreq` and `callbacks` 0.55 and 0.61 —
  on this machine, opt-in. It is the first candidate with such a result; nothing else in §4 has been measured
  to give one.
- **The kernels do not change** (0.96 to 1.06): their time is native code and start-up on both engines.
  `startup` and `fib` read 5 and 6% slower here; the minima of `startup` are equal (19.4 and 19.5 ms), and
  `fib` timed again apart, alternating the engines, gave 32.0 against 31.9 ms and, with `fib(38)`, 225.3
  against 225.3. Not a difference these runs can show — and the profile is not an A B B A comparison.
- **Memory: the same, with one reading that is not a cost.** `orders` peaks at 14.6 MB on the default engine
  and 15.6 MB on the VM, in every run (15.3 and 16.4 inside the profile's harness); the other programs differ
  by 0.1 MB or nothing. Examined: the megabyte was already there in 0.8.10 (14.55 against 15.52), and it does
  not follow the work — with 50 000 orders instead of 200 000 the two engines peak at 9.68 and 9.75 MB, with
  800 000 at 35.55 and 35.68, and the VM without the JIT is the lowest of all at 200 000 (14.13) while the
  tree-walker without the JIT goes from lowest (50 000, 800 000) to second highest (200 000). It is where the
  allocator's high-water mark falls at that one size, not memory the VM holds per order or per call.
- Against Go the three programs stay far (6 to 53 times on the VM): what the VM halves is the distance, and
  the rest is P2 and P4.

**What making the VM the default still needs** (it changes which engine every program runs on: a decision of
its own, not taken here):

1. ~~the 1 MB of `orders` explained~~ — done above: not a cost of the VM;
2. the same profile on Linux x86-64, and the network benchmarks (`bench/run_net.fg`, Linux only) on both engines;
3. the site's server under load on both engines — measured on macOS below (no gain, no cost shown); Linux,
   where the production path runs, is still to do;
4. the stress suite, `scopes_diff.py` and the PostgreSQL long run with the VM as the engine — the first two
   pass today with `--engine=vm`;
5. the 16 functions still refused keep running on the tree-walker: nothing to do, but `fg` with a literal and
   `?.` are the next two if coverage is wanted complete.

### P1, the site's server on both engines (2026-12-09, macOS x86-64)

`../server` (the build of `dc92f9c`) on `127.0.0.1`, loaded by `bench/.bin/netbench load-http` with 16
keep-alive connections for 5 s per URL; the engines interleaved (default, vm, vm, default, then the reverse);
5 starts on the default engine and 6 on the VM (the twelfth did not start: the machine's load stayed above
the gate). The client runs on the same machine and takes its share of the cores; the 1-minute load during
the runs was 2.1 to 5.4. On macOS the server is the hyper path, not the direct one of Linux.

| URL (size) | default, req/s median [min, max] | vm, req/s median [min, max] | p50 ms default · vm | p95 ms default · vm |
|---|---|---|---|---|
| `/` (28 KB) | 3 017 [2 959, 3 052] | 2 822 [2 666, 3 023] | 0.72 · 0.80 | 8.0 · 8.4 |
| `/guide` (18 KB) | 4 297 [4 137, 4 544] | 4 254 [4 041, 4 400] | 0.49 · 0.51 | 3.9 · 3.9 |
| `/api/page?path=/guide` (16 KB) | 17 781 [17 208, 18 239] | 17 916 [17 710, 18 087] | 0.17 · 0.17 | 0.40 · 0.41 |
| `/new` (113 KB) | 1 276 [1 226, 1 322] | 1 239 [1 193, 1 268] | 1.58 · 1.61 | 22.3 · 24.6 |
| `/install.sh` (7 KB) | 32 589 [30 642, 33 108] | 30 932 [28 476, 34 999] | 0.45 · 0.47 | 0.82 · 0.87 |

| | default | vm |
|---|---|---|
| building the site at start (307 pages), s | 0.63, 0.63, 0.63, 0.64, 0.75 | 0.61, 0.62, 0.62, 0.63, 0.63, 0.67 |
| resident memory after the build, MB | 25.4 (every start) | 26.5 to 26.6 |
| resident memory after the five loads, MB | 31.9 to 32.3 | 33.3 to 34.3 |

Reading:

- **No gain on the site.** Its pages are built once and served from memory, so a request runs little Fogu
  code, and the build is the same 0.63 s on both engines. Throughput on the VM is between 1% above and 6%
  below the default engine's, the ranges overlapping on every URL; with five and six starts and the client on
  the same cores, this cannot show a difference of that size either way.
- **Memory: 1.1 MB more after the build and 1.4 to 2 MB more after the loads in these runs — not established
  as a cost of the VM.** Examined afterwards: (a) everything the VM adds for the site's own code is small — 4 186
  instructions over `../server/src`, 8 bytes each and one 40-byte cache cell each, about 0.2 MB; (b) a build
  that frees register vectors grown past 256 registers instead of pooling them changed nothing (25.2 and 26.6
  MB, as before) and was discarded; (c) the same binary on the *same* engine reads 25.2 MB after the build when
  started through `env` and 26.8 MB when started directly from the shell, four times each — and started
  directly, the default engine and the VM both read 26.8. A step of 1.4 to 1.6 MB that appears and disappears
  with the way the process is started is not a property of the engine; as with `orders`, where the allocator's
  regions fall is the likely reason, and that is not verified. What can be said: no memory cost of the VM
  larger than these steps was seen on the site.
- **The validation case does not argue for the VM as the default, nor against it:** programs whose time is in
  Fogu code gain two to three times; a server whose time is in native code gains nothing.
- **Found, on both engines and in 0.8.10 as released:** on `/new`, the largest page, the 99th percentile was 2
  to 5 seconds with 16 connections (23 to 28 ms with 4, under 2 ms with 1; `/guide` with 16: 19 to 29 ms). Not
  caused by this cycle; seen only on macOS so far, where it is the hyper path — the one production uses with
  TLS. To be examined on Linux before anything is said about it.

## 5. Accepting a result

- Compared with the 0.8.10 binary by `bench/compare.fg` and `bench/compare_stats.py` (interleaved, bootstrap
  over rounds), on a quiet machine, on Linux x86-64 as well as here; ARM64 before it is called general.
- **Every** program of `bench/` on the three engines, and the network benchmarks, not only the one targeted:
  no case slower beyond what the method can detect, or the regression is named and decided.
- Peak memory, CPU time and start-up reported next to the time, for the same runs.
- The spec suite on the three engines, `tests/stress`, `tests/stress/scopes_diff.py`.
- Recorded in `docs/analysis.md` as implemented / tested / measured / validated, with the machine, the load
  and the number of runs; "validated" needs a real program (the site of `../server`, a library of `../libs`).
