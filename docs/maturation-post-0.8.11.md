# Maturation after 0.8.11

How Fogu's work is governed from 0.8.12 on: what a capability must show before it is
called validated or mature, in what order the evidence is produced, and when the project
may go from consolidation back to expansion. Decided on 2026-12-12.

This page changes nothing in 0.8.11, which stays as the closed baseline, and nothing in
[architecture/fde.md](architecture/fde.md). It sits beside
[production-readiness.md](production-readiness.md), which classifies Fogu as a whole for
production use; this page classifies each capability and orders the work.

## 1. Principle

**The cycles after 0.8.11 are measured by the technical uncertainty they remove, not by the
features they add.** The question is no longer "can this be implemented?" but:

- does it work on the three engines?
- does it keep its behaviour under long load?
- is it predictable when something fails?
- does it work on the platforms Fogu names?
- can a real application use it without special workarounds?
- is there evidence for what is claimed?

Every capability has a contract, an implementation, tests and evidence of use. None is
presented at a level of maturity above the one demonstrated. The ambition (one language,
from software to hardware; easy, fast, safe, predictable, efficient) is kept as it is; what
rises is the level of evidence.

A new feature enters a maturation cycle only when a real application shows the need for it.
Priorities come from the problems real applications find.

## 2. Levels of evidence

| Level | Name | Means |
|---|---|---|
| **N1** | Implementation proven | It exists and passes the tests defined for it. |
| **N2** | Behaviour validated | It was tested in representative conditions, load and failures included. |
| **N3** | Operational maturity shown | Real use, reproducible results and enough history to support what is promised. |

Rules:

- A level is given to **one concrete capability**, and where it matters to one platform or
  one engine, with evidence that can be pointed at (a test, a run, a document). Never to an
  area as a whole: an application may use M1 and M2 all day and never make M3 work.
- Tests alone do not move a capability from N1 to N2.
- N3 does not mean "no regression ever". It means operational evidence with its incidents
  known, its limits written down and its behaviour reproducible.
- The levels named as targets below are targets, not classifications already reached.

## 3. Principles added for this phase

### 3.1 Three engines are a permanent cost

Keeping the interpreter, the VM and the JIT means keeping one semantic contract in three
places.

1. The interpreter defines the reference semantics.
2. The VM and the JIT respect it on the paths they support.
3. When the JIT does not support an operation, the fallback keeps every observable effect:
   output, errors, their text and line, and state.
4. **No engine may silently change the observable behaviour of a program to run it faster.**
5. The JIT gains support only for what can be shown equivalent, not to keep up with the VM.

The contract is written and tested around: values, types and conversions; numeric limits
and overflow; errors and their propagation; panics and the end of execution; mutability and
`const`; concurrency, termination and cancellation; what the JIT does with what it does not
support. Each behaviour is classified as one of:

| Category | Means |
|---|---|
| Language | Guaranteed by the language, whatever runs it. |
| Runtime | Guaranteed by the official implementation. |
| Platform | Depends on the system or the hardware. |
| Unspecified | No decision has been taken yet. |

The last category matters: equivalence is not invented where no decision exists. That the
interpreter is the reference does not make all of its present behaviour specified. The
contract is its own piece of work ([§6](#6-order-of-work), step 1) and starts as an
inventory of what the implementation does, not as rules written from what is wished.

### 3.2 Hardware and native boundaries are tested by failure, not only by speed

An interface can pass every functional test and still break on what really happens. For
the `hardware` library (`serial`, `modbus`, `usb`, HDMI CEC) and `fogu:ffi` the criterion is not only that the
program talks to the device or the library, but that it recovers from adverse situations
without harming the runtime: unexpected disconnections, timeouts, incomplete answers,
malformed data, reconnections, a device that stops answering, and resources released after
each failure.

## 4. Preparation: the fault harness

Before the integration campaigns, a harness that makes failures repeatable and automatic:

- simulated devices; mocks of serial and Modbus;
- disconnections and timeouts on demand;
- malformed payloads;
- failures at the FNI boundary;
- one uniform record of events, errors, memory and latencies.

It does not replace tests on physical hardware. It lets a reference application exercise
concurrency and the containment of failures at the same time, and keeps a fault found late
in an interface from forcing the M1–M3 runs to be repeated.

## 5. Exit criteria

| Area | Accepted when | Evidence | Target |
|---|---|---|---|
| Interpreter, VM, JIT | the same meaning on the supported paths | differential tests | N2 |
| Runtime | no regression and no known leak in the covered scenarios | stress tests, memory over time | N2 |
| FDE (M1, M2) | predictable life cycle and communication | long runs with induced failures | N2 |
| Supervision (M3, the `supervisor` library) | controlled restarts and endings | recovery tests, p99 of recovery | N2 |
| FNI | native boundaries under control | negative tests, fuzzing | N2 |
| Hardware interfaces | recovery when a device fails | soak tests, disconnections | N2 |
| Portability | reproducible behaviour on the named targets | automated builds and tests | N2 |
| Libraries | compatible with the present semantics | their tests, integration tests | N2 |

These criteria have no numbers yet, on purpose: an acceptance value is not invented before
the loads and the requirements of the applications are known. Each gets its baseline from
the first measured run, recorded with where and how it was measured.

## 6. Order of work

1. **Canonical semantic contract.** The expected behaviour of the language and the engines:
   first the inventory (what exists, where it is implemented in each engine, which tests
   show it, its category, the differences and the open questions), then the rules.
2. **Differential suite.** Interpreter against VM and JIT, in CI.
3. **Fault harness** ([§4](#4-preparation-the-fault-harness)).
4. **M1, life cycle of workers**, in a real reference application.
5. **M3, termination and supervision**: observation, failures, recovery.
6. **M2, communication and backpressure**: channels, contention, queues, blocking.
7. **Libraries**: fix the incompatibilities, check the contracts.
8. **FNI and hardware**: campaigns of simulated and physical failures.
9. **Portability**: native Linux, ARM64 and the other priority targets.

Runtime stability runs beside all of them. A defect a step finds is fixed in a commit of
its own.

## 7. Gates for the next expansion

Distributed execution (several processes, several machines) is outside this first phase.
Three separate gates, so that permission to study a solution is not taken for permission to
build it or to call it mature:

| Gate | Opens when |
|---|---|
| **Design** | the semantic contract, local concurrency and the failure mechanisms are consolidated enough to design on |
| **Implementation** | maturation criteria are defined for the capabilities distributed execution will use, and those capabilities meet them |
| **Declaring maturity** | the implemented architecture has been validated in operation |

No area unrelated to a capability blocks it: the hardware interfaces need not be at N2 for
the design of distribution to begin. The same three gates apply to any other expansion
(R2, interrupting a worker during a call, included: it needs a demonstrated need and a
design note of its own).

### 7.1 Candidates recorded, not started

Asked for and written down so they are not lost. Being on this list opens no gate: each one
still needs a demonstrated need and a design note of its own.

| Candidate | Asked | What exists today | Before the design gate |
|---|---|---|---|
| **Post-quantum cryptography** (key exchange and signatures: ML-KEM, ML-DSA and the hybrid TLS groups) | 2026-12-13 | nothing: `fogu:crypto` has the classical algorithms only (Ed25519, ECDSA P-256/P-384, RSA; SHA-2, HMAC), and TLS is built on rustls with the `ring` provider, which offers no post-quantum group. Not checked: what the linked OpenSSL version offers | which application needs it and for what (TLS to peers that already use hybrid groups, signatures, stored data); which implementation can be trusted and audited; cost in binary size and handshake time on the three platforms |

Post-quantum cryptography, position of 2026-12-13: **prepare, do not implement.** No algorithm
is written in Rust or Fogu by this project; when the time comes, an audited implementation is
integrated. `fogu:crypto` already exists: the question is how it evolves, not a new library.
First candidates: ML-KEM-768 and ML-DSA-65 (then SLH-DSA). The preparation is to
know where the runtime is tied to classical public-key algorithms (read from the code at
`7ce7b00`, not tested):

| Where | Tied to | Note |
|---|---|---|
| `fogu:crypto` `generateKeyPair` / `sign` / `verify` / `jwk` (`base/crypto.rs`, `network/keys.rs`) | Ed25519, ECDSA P-256/P-384, RSA, by name | the algorithm is already a string argument: a new name fits the interface. That says nothing about the backend: the crates behind it (`ring`, `rsa`, `ed25519-dalek`, `rcgen`) implement none of the new algorithms |
| `fogu:jwt` (`network/jwt.rs`) | RS256/384/512, PS256, ES256/384, EdDSA (and HMAC) | bound by the JOSE registry: needs a standard identifier before anything else |
| TLS of the servers, `fogu:net`, gRPC, Kafka (`network/tls.rs`, `security.rs`, `rpc/grpc.rs`, `messaging/kafka.rs`) | rustls 0.23 with the `ring` provider, built in four places | no post-quantum group in `ring`; the provider is chosen in code, not configuration. One shared provider function would make it one place to change |
| HTTP client, package manager (`reqwest` with `native-tls`) | the platform's TLS (vendored OpenSSL 3.6 on Linux) | what it negotiates depends on the platform; not checked |
| `fogu:ssh`, WebRTC (`str0m`), SQL drivers | their own libraries' key exchange | follows upstream |
| `crypto.encrypt` (AES-256-GCM, argon2id), hashes, HMAC, package checksums (SHA-256) | symmetric and hash only | not the part at risk |

`aws-lc-rs` 1.19 is already in `Cargo.lock` through a dependency; whether it is linked into the
binary, and what it would cost to make it the TLS provider, is not checked.

Three questions, kept apart — an answer to one is not an answer to another:

1. signatures and key management in `fogu:crypto`;
2. the algorithms of JWT/JOSE;
3. key establishment and negotiation in TLS. Adding ML-KEM to `fogu:crypto` does not protect a
   TLS connection: that is decided by the TLS provider and by what the peer offers.

Scope, position of 2026-12-13: start from needs shown by FoguIAM, FoguDB and the future
distributed execution, not from a general cryptographic library without concrete
requirements. No implementation is authorised by this entry.

## 8. Where each capability stands

Only what has evidence that can be pointed at. This table is updated when evidence changes.

| Capability | Level | Evidence | Missing for the next level |
|---|---|---|---|
| Engines agree on the conformance suite | N1 | `tests/spec`: every program on the three engines (308 programs; Linux x86-64 and macOS) | a workflow that runs it on every push (`.github/workflows/test.yml`, written, not yet run) |
| Engines agree on the contract cases | N1 | `tests/contract`: 211 cases, four runs each, the same on macOS and Linux x86-64; one difference found and fixed (D-01) | ARM64, Windows; the decisions of `semantic-contract.md` §9 |
| Engines agree on generated programs | N1 | `tests/stress/engines_diff.py` (deterministic programs; no tasks, clock or I/O) | concurrency and I/O in the comparison; a recorded campaign per release |
| M1 tasks between calls, M2 channels, M3 `w.done`, `supervisor` 0.1.0 | N1, with one N2 run on each engine | `tests/spec`, `tests/stress`; `tests/apps/ledger`: 30 min, 1 000 movements/s, a crash every 5 s, nothing lost or applied twice, on the JIT (366 crashes), the interpreter (349) and the VM (372), macOS, a loaded machine | hours; native Linux and ARM64; latency on a quiet machine; I/O faults and hung workers ([architecture/fault-harness.md](architecture/fault-harness.md) §5) |
| Send on a channel whose peer is gone | Unspecified | ends the sending task and cannot be handled (found by the ledger) | a decision and a design note |
| FNI (pointers, addresses, C structs by pointer) | N1 | `tests/spec` (libc and libm only) | negative tests and fuzzing at the boundary; real C libraries |
| `hardware` library: `serial`, `modbus` | N1 | its tests (virtual serial pairs, a Modbus simulator), six fault cases on the three engines; a real virtual COM port opened, read and written on macOS | the fault scenarios 2 to 4; a device that answers; unplugging |
| `hardware` library: `usb` | N1 | a real device listed, opened, its interfaces and endpoints read, closed (ST-Link, macOS) | transfers; unplugging; Linux |
| `hardware` library: HDMI CEC | N1 | its tests against a fake `cec-client` | a real adapter |
| Libraries `gpio`, `mqtt-broker`, `desktop`, `mcu`, `fpga`, `robotics` | N1 each, by its own tests | all pass on 0.8.12 after the fixes for absolute `const` (the first five had failing tests) | use in real applications; `mqtt-broker` against Paho and mosquitto (skipped: not installed) |
| Libraries `anydoc`, `datascience`, `face` | not classified on macOS | no native library for macOS in the package: their tests cannot run here | a macOS build, or runs on Linux |
| Linux x86-64 | N1 | the test workflow on a GitHub runner (2026-12-12, commit 628e80e): `cargo test`, the 211 contract cases and 400 generated programs all pass | a machine of our own; long runs |
| Linux ARM64 | N1 | the same workflow on a GitHub ARM64 runner (commit 628e80e, second attempt): `cargo test`, the 211 contract cases and 400 generated programs all pass. The first attempt stopped at `tests/cli.rs` (`build_build_stores_native_code_the_executable_uses`) with `Text file busy`, which did not repeat | the cause of the `Text file busy`; hardware of our own |
| macOS ARM64 (GitHub runner) | not classified | the job shows as cancelled within a second, before any step ran, after the rerun too (cause not known; nothing of the tests ran) | a complete run. The same suite passes on a local macOS x86-64 machine, except `sync_worker` |
| Applications in the field | evidence, not a level | four applications reported on 0.8.11 (`docs/field-reports.md`): one defect with a fix implemented and validated on macOS and Linux, not on Windows (a SQL transaction left open by its task); one with its cause identified and no fix (lost updates in HTTP handlers on the threaded server path); the others reproduced on 0.8.12 and open, except one not reproduced (FoguDB C2) | the open items of that page; the same applications on 0.8.12 and on Linux |
