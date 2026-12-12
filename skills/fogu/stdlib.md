# Fogu standard library

Generated from `docs/tools/reference/*.py` by `docs/tools/gen_reference.py` — do not edit.
Outputs marked `output` were produced by running the example. Signatures read
`call(args) → result — notes`; `value · error` means the call returns an `error`
value on operational failures (use `?` or `const [v, err] = …`).

- [Overview](#overview)
- [Global functions](#global-functions)
- [Strings, lists, maps and buffers](#strings-lists-maps-and-buffers)
- [The Fogu object](#the-fogu-object)
- [fogu:math](#fogumath)
- [fogu:json](#fogujson)
- [fogu:types](#fogutypes)
- [fogu:time](#fogutime)
- [fogu:system](#fogusystem)
- [fogu:fs](#fogufs)
- [fogu:path](#fogupath)
- [fogu:process](#foguprocess)
- [fogu:sync](#fogusync)
- [fogu:test](#fogutest)
- [fogu:stream](#fogustream)
- [fogu:log](#fogulog)
- [fogu:regex](#foguregex)
- [fogu:crypto](#fogucrypto)
- [fogu:password](#fogupassword)
- [fogu:csv](#fogucsv)
- [fogu:excel](#foguexcel)
- [fogu:yaml](#foguyaml)
- [fogu:toml](#fogutoml)
- [fogu:xml](#foguxml)
- [fogu:json5](#fogujson5)
- [fogu:markdown](#fogumarkdown)
- [fogu:kv](#fogukv)
- [fogu:sql](#fogusql)
- [fogu:orm](#foguorm)
- [fogu:surrealkv](#fogusurrealkv)
- [fogu:redis](#foguredis)
- [fogu:s3](#fogus3)
- [fogu:scylla](#foguscylla)
- [fogu:surrealdb](#fogusurrealdb)
- [fogu:etcd](#foguetcd)
- [fogu:http](#foguhttp)
- [fogu:web](#foguweb)
- [fogu:topcoat](#fogutopcoat)
- [fogu:jwt](#fogujwt)
- [fogu:socketio](#fogusocketio)
- [fogu:grpc](#fogugrpc)
- [fogu:security](#fogusecurity)
- [fogu:websocket](#foguwebsocket)
- [fogu:webrtc](#foguwebrtc)
- [fogu:net](#fogunet)
- [fogu:tls](#fogutls)
- [fogu:events](#foguevents)
- [fogu:cron](#fogucron)
- [fogu:nats](#fogunats)
- [fogu:rabbitmq](#fogurabbitmq)
- [fogu:mqtt](#fogumqtt)
- [fogu:broker](#fogubroker)
- [fogu:kafka](#fogukafka)
- [fogu:fogumq](#fogufogumq)
- [fogu:foguMQ-client](#fogufogumq-client)
- [fogu:bullmq](#fogubullmq)
- [fogu:mail](#fogumail)
- [fogu:ai](#foguai)
- [fogu:ssh](#fogussh)
- [fogu:shell](#fogushell)
- [fogu:ffi](#foguffi)
- [fogu:playbook](#foguplaybook)
- [Embedding Fogu (C API, .so / .dll)](#embedding-fogu-c-api-so--dll)
- [fogu:vm](#foguvm)
- [fogu:cli](#fogucli)
- [fogu:html](#foguhtml)
- [fogu:webview](#foguwebview)
- [fogu:image](#foguimage)
- [fogu:plot](#foguplot)
- [fogu:docker](#fogudocker)
- [fogu:service](#foguservice)
- [fogu:zip](#foguzip)
- [fogu:protobuf](#foguprotobuf)

## Overview

Modules are imported with `import name from "fogu:name"` (or by name: `import { parse } from "fogu:json"`). Each section below lists every function with its parameters and return value, and shows an example with its **real output** (the examples are run when this page is generated). Core [`fogu:math`](#fogumath) [`fogu:json`](#fogujson) [`fogu:time`](#fogutime) [`fogu:types`](#fogutypes) [`fogu:system`](#fogusystem) [`fogu:fs`](#fogufs) [`fogu:path`](#fogupath) [`fogu:process`](#foguprocess) [`fogu:sync`](#fogusync) [`fogu:stream`](#fogustream) [`fogu:test`](#fogutest) [`fogu:log`](#fogulog) [`fogu:regex`](#foguregex) [`fogu:crypto`](#fogucrypto) [`fogu:password`](#fogupassword)
Data formats [`fogu:csv`](#fogucsv) [`fogu:excel`](#foguexcel) [`fogu:yaml`](#foguyaml) [`fogu:toml`](#fogutoml) [`fogu:xml`](#foguxml)
Storage [`fogu:kv`](#fogukv) [`fogu:surrealkv`](#fogusurrealkv) [`fogu:surrealdb`](#fogusurrealdb) [`fogu:sql`](#fogusql) [`fogu:orm`](#foguorm) [`fogu:redis`](#foguredis) [`fogu:s3`](#fogus3) [`fogu:scylla`](#foguscylla) [`fogu:etcd`](#foguetcd)
Web & network [`fogu:http`](#foguhttp) [`fogu:web`](#foguweb) [`fogu:jwt`](#fogujwt) [`fogu:topcoat`](#fogutopcoat) [`fogu:websocket`](#foguwebsocket) [`fogu:socketio`](#fogusocketio) [`fogu:grpc`](#fogugrpc) [`fogu:net`](#fogunet) [`fogu:tls`](#fogutls) [`fogu:security`](#fogusecurity)
Messaging & events [`fogu:nats`](#fogunats) [`fogu:kafka`](#fogukafka) [`fogu:rabbitmq`](#fogurabbitmq) [`fogu:mqtt`](#fogumqtt) [`fogu:broker`](#fogubroker) [`fogu:fogumq`](#fogufogumq) [`fogu:foguMQ-client`](#fogufoguMQ-client) [`fogu:events`](#foguevents) [`fogu:cron`](#fogucron)
Integrations [`fogu:mail`](#fogumail) [`fogu:ai`](#foguai) [`fogu:ssh`](#fogussh) [`fogu:shell`](#fogushell) [`fogu:ffi`](#foguffi) [`fogu:playbook`](#foguplaybook)

### Conventions

**Errors are values.** Operational failures — a missing file, a refused connection, a server error, malformed input — come back as an `error` value: handle them with `?` (propagate) or `const value, err = f()`. Programming mistakes — a wrong argument type, an unknown option — stop the program with a message. **Options** are passed as a last map argument: `f(x, { timeout: 5s })`. **Durations** accept a duration literal (`500ms`, `2s`, `1h`) or an int number of milliseconds; a duration has the fields `ns us ms` (int) and `seconds minutes hours` (float). Network operations wait cooperatively: other `fg` tasks keep running while one waits.

```fogu
import json from "fogu:json"

const cfg, err = json.parse("{ broken")      // an error value, not a crash
if err != nil {
    print("invalid config:", err.message)
}

fn load(text: str): error {
    const data = json.parse(text)?              // ? returns the error to the caller
    print("name:", data.name)
    return nil
}
print(load("{\"name\": \"fogu\"}"), load("nope") != nil)
```

output:

```text
invalid config: json.parse: invalid JSON at position 2: 'b'
name: fogu
nil true
```

## Global functions

Available everywhere, without an import.

- `print(...values)` → nil — Writes the values separated by spaces and a newline (`Fogu.write` writes without them).
- `len(x)` → int — Length of a `str` (characters), `list`, `map`, `buffer` (bytes) or `chan` (queued items).
- `typeof(x)` → str — `int float str bool nil list map buffer fn duration chan error struct …`
- `str(x)` → str — Text form of any value (the same text `print` shows).
- `int(x)` → int · error — From a float (truncates), a numeric str or a bool. A text that is not a number gives an error value: `const [n, err] = int(text)`, or `int(text)?`.
- `float(x)` → float — From an int or a numeric str.
- `bytes(x, encoding = "utf8")` → buffer — A new [buffer](#values): from a str (encodings `utf8 hex base64 base64url latin1`), an int `n` (n zero bytes), a list of byte ints, or a buffer (a copy).
- `clock()` → float — Seconds since the UNIX epoch, with fractions — use differences to measure time.
- `error(message, cause?)` → error — A new error value; `err.message`, `err.cause`.
- `panic(...values)` → — — Stops the program with a message (for impossible situations).
- `timeout(d)` → chan — A channel that receives once after `d` (use with `select`).
- `close(ch)` → nil — Closes a channel: receivers get `nil` once it is empty.

```fogu
print(len("olá"), len([1, 2, 3]), len({ a: 1 }))
print(typeof(1), typeof(1.5), typeof("x"), typeof(nil), typeof([]), typeof({}), typeof(2s), typeof(bytes(2)))
print(str(42) + "!", int("17") + 1, int(3.9), float("2.5") * 2)
const e = error("disk full")
print(typeof(e), e.message)
const t0 = clock()
print(clock() - t0 < 1)
```

output:

```text
3 3 1
int float str nil list map duration buffer
42! 18 3 5.0
error disk full
true
```

## Strings, lists, maps and buffers

Methods of the built-in values. Indexes start at 0; negative indexes count from the end in `slice`.

### str

- `s.len()` → int — Number of characters.
- `s.upper() · s.lower()` → str — Case conversion.
- `s.trim()` → str — Without leading and trailing whitespace.
- `s.split(sep)` → list — Parts between `sep`.
- `s.lines() · s.chars()` → list — Lines (without line endings) · single characters.
- `s.contains(t) · s.starts_with(t) · s.ends_with(t)` → bool — Substring tests.
- `s.index_of(t)` → int — Character index of the first `t`, or `-1`.
- `s.replace(old, new)` → str — Every `old` replaced.
- `s.repeat(n)` → str — `s` repeated `n` times.
- `s.slice(start, end?)` → str — Characters from `start` up to (not including) `end`.

```fogu
const s = "  Fogu, fast & small  "
print(s.trim().upper(), s.trim().split(", "))
print("a-b-c".replace("-", "+"), "ab".repeat(3), "olá mundo".slice(4))
print("main.fg".ends_with(".fg"), "fogu".index_of("g"), "x\ny".lines(), "abc".chars())
print(`template: ${1 + 1} items`)
```

output:

```text
FOGU, FAST & SMALL [Fogu, fast & small]
a+b+c ababab mundo
true 2 [x, y] [a, b, c]
template: 2 items
```

### list

- `l.push(x...) · l.pop()` → list · value — Add to / remove from the end. `push` returns the list itself (chainable: `xs.push(1).push(2)`).
- `l.unshift(x) · l.shift()` → nil · value — Add to / remove from the start.
- `l.insert(i, x) · l.remove(i)` → nil · value — At an index.
- `l.first() · l.last()` → value — `nil` when empty.
- `l.contains(x) · l.index_of(x)` → bool · int — Search by value.
- `l.join(sep)` → str — Items as text joined with `sep`.
- `l.reverse() · l.sort(fn?)` → list — New list; `sort` takes an optional comparator `(a, b) => int`.
- `l.slice(start, end?) · l.concat(other)` → list — Copies.
- `l.map(fn) · l.filter(fn) · l.find(fn)` → list · list · value — Functional helpers.
- `l.any(fn) · l.all(fn) · l.each(fn)` → bool · bool · nil
- `l.reduce(fn, initial)` → value — `fn(acc, item)` over the items.
- `l.clone() · l.deepClone()` → list — Copies. `clone`: a new list of the same items (shared). `deepClone`: every list, map, struct, buffer and tuple inside copied too, nothing shared that can change; a value reached twice is copied once and cycles are kept. A copy is never frozen, even of a `const`.
- `l.clear() · l.len()` → nil · int

```fogu
let nums = [5, 3, 8, 1]
nums.push(10)
print(nums, nums.sort(), nums.sort((a, b) => b - a))
print(nums.map((n) => n * 2), nums.filter((n) => n > 4), nums.find((n) => n > 6))
print(nums.reduce((acc, n) => acc + n, 0), nums.any((n) => n > 9), nums.all((n) => n > 0))
print(nums.slice(1, 3), nums.first(), nums.last(), nums.join(" | "))
```

output:

```text
[5, 3, 8, 1, 10] [1, 3, 5, 8, 10] [10, 8, 5, 3, 1]
[10, 6, 16, 2, 20] [5, 8, 10] 8
27 true true
[3, 8] 5 10 5 | 3 | 8 | 1 | 10
```

### map

- `m.keys() · m.values() · m.entries()` → list — Entries are `[key, value]` pairs.
- `m.has(key)` → bool
- `m.get(key, default?)` → value — The value, or `default` (nil).
- `m.set(key, value) · m[key] = value` → map — `set` returns the map itself (chainable).
- `m.remove(key)` → value — Removes and returns the value.
- `m.merge(other)` → map — A new map; `other` wins on equal keys.
- `m.clone() · m.deepClone()` → map — `clone`: a new map with the same entries (a shallow copy: the values inside are shared, and stay frozen when they belong to a `const`). `deepClone`: a copy that shares nothing that can change, as for lists. Functions and native objects (connections, files) are shared by both.
- `m.len() · m.clear()` → int · nil

```fogu
let user = { name: "Ana", age: 30 }
user.city = "Lisboa"
print(user.keys(), user.has("age"), user.get("email", "none"))
print(user.merge({ age: 31, admin: true }))
for entry in user.entries() { print(entry[0], "=", entry[1]) }
```

output:

```text
[age, city, name] true none
{admin: true, age: 31, city: Lisboa, name: Ana}
age = 30
city = Lisboa
name = Ana
```

### buffer

A mutable sequence of bytes, for binary data: files, network packets, protocols. Built with `bytes(...)`; `typeof` gives `"buffer"` and `buffer` works as a type annotation. `b[i]` reads an int 0..255 and `b[i] = n` writes one (any other value stops the program); `for x in b` and `for i, x in b` walk the bytes; `==` compares the bytes; `print` shows the first 32 bytes in hex and `json.stringify` writes an array of ints. The network modules (`fogu:net`, `fogu:websocket`, `res.bytes()` of `fogu:http`) and `zip image protobuf serial usb kafka` return binary data as buffers; their inputs also accept a str or a list of byte ints.

- `b.len() · b.isEmpty()` → int · bool
- `b.text(enc = "utf8") · b.toString(enc)` → str — Decoded (`utf8 hex base64 base64url latin1`; invalid UTF-8 becomes U+FFFD).
- `b.hex() · b.base64() · b.toList()` → str · str · list
- `b.get(i)` → int · nil — The byte, or `nil` out of range.
- `b.push(byte...) · b.append(x...) · b.write(x...)` → buffer — Add to the end, in place, and return the buffer (chainable); `append`/`write` take a str, a buffer, a list or byte ints.
- `b.concat(x...)` → buffer — A new buffer: `b` followed by the arguments.
- `b.slice(start, end?) · b.copy() · b.clone()` → buffer — Copies; negative indexes count from the end.
- `b.indexOf(needle, from = 0) · b.includes(needle)` → int · bool — `needle`: a byte, a str or a buffer; `-1` when missing.
- `b.startsWith(x) · b.endsWith(x) · b.equals(x)` → bool
- `b.split(sep)` → list — Buffers between `sep`.
- `b.fill(byte, start?, end?) · b.reverse() · b.clear()` → buffer · buffer · nil — In place.
- `b.readU8 · readI8 · readU16 · readI16 · readU32 · readI32 · readI64 · readF32 · readF64 (offset, bigEndian = false)` → int · float — A number at `offset`, little-endian unless `bigEndian`.
- `b.writeU8 … b.writeF64(offset, value, bigEndian = false)` — Writes a number at `offset`.

```fogu
const b = bytes("héllo")
print(typeof(b), len(b), b[0], b.text(), b.hex(), b.base64())
print(b)
print(bytes("cafe", "hex").toList(), bytes(3), bytes([104, 105]).text())

const msg = bytes(0)
msg.push(1).append("ok").append(bytes([0, 255]))
print(msg.hex(), msg.indexOf("ok"), msg.slice(1, 3).text(), msg.startsWith(bytes([1])))
print(bytes("a,b,c").split(",").map((p) => p.text()))

const header = bytes(8)
header.writeU16(0, 513)                 // little-endian by default
header.writeU32(2, 3000000000, true)    // big-endian
print(header.readU16(0), header.readU16(0, true), header.readU32(2, true), header.hex())

fn checksum(data: buffer): int {
    let sum = 0
    for x in data { sum = (sum + x) % 256 }
    return sum
}
print(checksum(bytes("abc")), bytes("x") == bytes("x"))
```

output:

```text
buffer 6 104 héllo 68c3a96c6c6f aMOpbGxv
<buffer 6 bytes: 68 c3 a9 6c 6c 6f>
[202, 254] <buffer 3 bytes: 00 00 00> hi
016f6b00ff 1 ok true
[a, b, c]
513 258 3000000000 0102b2d05e000000
38 true
```

## The Fogu object

Runtime helpers available everywhere, without an import.

- `Fogu.version · Fogu.os` → str — Fogu's version · `windows`, `linux`, `macos`…
- `Fogu.cores() · Fogu.cores(n) · Fogu.cores([cpus])` → int · list · error — How many threads the runtime uses for networking and blocking work (default: the machine's CPUs) · use `n` · run only on those CPUs (Linux, Windows). Set it at the top of the program — once the runtime has started it is an error value. Also `--cores 4`, `--cores 0,2-3`, `$FOGU_CORES`.
- `Fogu.env` → map — Environment variables.
- `Fogu.args` → list — Arguments after the script name (`fogu run app.fg a b`).
- `Fogu.file(path)` → File — `text() lines() json() write(data) append(data) exists() size() remove()`, fields `path name ext dir`. `data` is a str (UTF-8) or a buffer (its bytes); another type stops the program.
- `Fogu.asset(path)` → str — A project file: relative to the project root — and inside `fogu build --compile` executables, the extracted embedded files.
- `Fogu.run(cmd, args?, opts?)` → map · error — Runs a program → `{ ok, code, stdout, stderr }` (see [fogu:process](#foguprocess)).
- `Fogu.glob(pattern)` → list — Files matching `*`, `?` and `**`.
- `Fogu.hash(data, algo?)` → str — Hex digest, `sha256` (default) or `sha512`.
- `Fogu.sql(url)` → Database — Same as `sql.open(url)`.
- `Fogu.sleep(d)` → nil — Waits (other tasks keep running).
- `Fogu.signal.wait(names = ["SIGINT", "SIGTERM"], { timeout })` → str · nil — Keeps the program alive (servers — fogu:web/http requests are answered while it waits — and `fg` tasks keep running) until one of the signals or events happens; returns its name, `nil` after `timeout`.
- `Fogu.signal.on(name, fn(data)) · off(name) · emit(name, data?) · last · names` — Handlers for OS signals (`SIGINT SIGTERM SIGHUP SIGQUIT SIGUSR1 SIGUSR2`; Windows: `SIGINT SIGBREAK SIGTERM`) or the program's own events; they run as `fg` tasks. With no handler and nobody waiting, SIGINT/SIGTERM still end the program (exit code 130/143) — after releasing sshfs mounts, browsers and SurrealKV/broker stores. `emit` also simulates a signal.
- `Fogu.host.embedded · Fogu.host.emit(name, data)` → bool — When the runtime is embedded through the C API ([libfogu_rt](#embed)): calls the host's callback; `false` without one.
- `Fogu.write(...values)` → nil — Like `print`, without spaces or newline (streaming output).
- `Fogu.watch(path | [paths], { recursive = true, debounce = 50ms })` → Watcher · error — File system events: `w.next(timeout?)` → `{ kind, path, paths }` (`create modify remove rename`; absolute paths, written with `/`), `tryNext()`, `close()`.
- `Fogu.exit(code?)` → — — Ends the program.

```fogu
Fogu.file("notes.txt").write("one\ntwo")?
const f = Fogu.file("notes.txt")
print(f.name, f.ext, f.exists(), f.size(), f.lines()?)
print(Fogu.hash("abc"))
print(typeof(Fogu.env), typeof(Fogu.args), Fogu.asset("data/logo.png").ends_with("data/logo.png"))
Fogu.write("no newline: ", 1, 2)
print()
```

output:

```text
notes.txt .txt true 7 [one, two]
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
map list true
no newline: 12
```

Signals and the program's events (`emit` stands in for a real Ctrl+C here):

```fogu
let seen = []
Fogu.signal.on("job.done", fn(d) { seen.push(d.id) })
Fogu.signal.emit("job.done", { id: 7 })
fg fn() {
    Fogu.sleep(10ms)
    Fogu.signal.emit("SIGINT")          // a real one comes from Ctrl+C / kill -INT
}()
print("stopping on", Fogu.signal.wait())
print(seen, Fogu.signal.wait("never", { timeout: 20ms }))
```

output:

```text
stopping on SIGINT
[7] nil
```

Watching files — rebuild on every change:

```fogu
const w = Fogu.watch("src")?
while true {
    const ev = w.next()?
    print(ev.kind, ev.path)
    Fogu.run("fogu", ["test"])
}
```

output:

```text
modify /home/ana/app/src/app.fg
create /home/ana/app/src/new.fg
remove /home/ana/app/src/old.fg
```

## fogu:math

```fogu
import math from "fogu:math"
```

Numbers. Rounding to an int (`floor ceil trunc round`) keeps ints as they are; a float with no int value (NaN, ±inf, beyond ±2^63) stops the program instead of becoming 0 or MAX_INT; the other functions return floats. The JIT compiles these calls inside hot code with the same results.

- `math.PI · E · TAU · LN2 · LN10 · SQRT2 · EPSILON · INF · NAN` → float — Constants.
- `math.MAX_INT · math.MIN_INT` → int — The int range (64-bit).
- `math.abs(x) · math.sign(x)` → number — Ints stay ints; `sign` is -1, 0 or 1.
- `math.sqrt(x) · cbrt(x) · pow(base, exp) · hypot(x, y)` → float
- `math.floor(x) · ceil(x) · trunc(x) · round(x)` → int — `round` takes halves away from zero.
- `math.round(x, digits) · math.fract(x)` → float — Rounded to `digits` decimals; the fractional part.
- `math.sin cos tan asin acos atan (x) · atan2(y, x)` → float — Radians.
- `math.sinh cosh tanh asinh acosh atanh (x)` → float — Hyperbolic.
- `math.exp(x) · exp2 · expm1 · log(x, base?) · log2 · log10 · log1p` → float — `log(x)` is the natural logarithm.
- `math.degrees(rad) · math.radians(deg)` → float
- `math.min(...) · math.max(...)` → number — Of the arguments or of one list; keeps the winner's type.
- `math.clamp(x, lo, hi) · math.lerp(a, b, t)` → number · float — `clamp` of ints is an int.
- `math.isNaN(x) · isInf(x) · isFinite(x)` → bool
- `math.gcd(a, b) · lcm(a, b) · factorial(n) · isPrime(n)` → int · bool — Ints; overflow is an error.
- `math.band(a, b) · bor(a, b) · bxor(a, b) · bnot(a)` → int — Bit operations on ints (64-bit two's complement): and, or, exclusive or, complement.
- `math.shl(a, n) · shr(a, n) · ushr(a, n)` → int — Shifts: left, right keeping the sign, right filling with zeros. 64 or more shifts everything out; a negative `n` shifts the other way. With the sized conversions: `uint32(math.shl(x, 8))`.
- `math.popcount(a) · clz(a) · ctz(a)` → int — Bits set, leading zeros, trailing zeros (64 for 0). Compiled code calls every bit function natively.
- `math.sum(list) · mean(list) · median(list)` → number · float — `sum` of ints is an int.
- `math.random() · randomInt(min, max) · uniform(lo, hi)` → float · int · float — `[0, 1)`; both ends included; `[lo, hi)`. Not for secrets: use `crypto`.
- `math.choice(list) · math.shuffle(list) · math.seed(n)` → value · list · nil — A random element (`nil` if empty); shuffles in place and returns the list; a repeatable sequence.

```fogu
import math from "fogu:math"
print(math.abs(-4), math.sqrt(16), math.pow(2, 10), math.floor(2.7), math.ceil(2.1))
print(math.round(math.sin(math.PI / 2), 6), math.atan2(1, 1) == math.PI / 4, math.hypot(3, 4))
print(math.log(math.E), math.log(8, 2), math.round(2.5), math.round(3.14159, 2))
print(math.min(3, 1, 2), math.max([4, 9, 2]), math.clamp(15, 0, 10), math.lerp(0, 10, 0.25))
print(math.gcd(12, 18), math.factorial(10), math.mean([1, 2, 3, 4]), math.median([5, 1, 3]))
math.seed(7)
const a = math.randomInt(1, 6)
math.seed(7)
print(a == math.randomInt(1, 6), math.random() < 1)
```

output:

```text
4 4.0 1024.0 2 3
1.0 true 5.0
1.0 3.0 3 3.14
1 9 10 2.5
6 3628800 2.5 3.0
true true
```

## fogu:json

```fogu
import json from "fogu:json"
```

- `json.parse(text)` → value · error — JSON text → maps, lists, str, int, float, bool, nil. Invalid JSON is an error value.
- `json.stringify(value, { strict })` → str · error — Compact JSON (map keys in order). NaN and infinity are written `null` and a value JSON has no form for as its type name; with `strict: true` they are an error instead.

```fogu
import json from "fogu:json"
const data = json.parse("{\"name\": \"Ana\", \"tags\": [\"a\", \"b\"], \"age\": 30}")?
print(data.name, data.tags, typeof(data.age))
print(json.stringify({ ok: true, list: [1, 2.5, nil] }))
```

output:

```text
Ana [a, b] int
{"list":[1,2.5,null],"ok":true}
```

## fogu:types

```fogu
import types from "fogu:types"
```

Runtime type checks, lenient conversions and schemas for data that comes from outside (JSON bodies, query strings, environment variables, files).

- `types.isInt isFloat isNumber isStr isBool isNil isList isMap isBuffer isFn isError isDuration isRange isStruct isObject isChan (v)` → bool
- `types.isEmpty(v)` → bool — `nil`, `""`, `[]`, `{}`, an empty buffer or range.
- `types.of(v)` → str — Like `typeof`, but the name of a struct or native object (`"User"`, `"Date"`).
- `types.toInt toFloat toBool toStr toList toMap (v, default?)` → value · error — Lenient conversions: `" 0x1F "` → 31, `"1_000"` → 1000, `"yes"/"off"` → bool, a struct → map, pairs → map. When it can't convert: `default`, or an error value.
- `types.is(v, spec)` → bool — Whether `v` matches the spec.
- `types.check(v, spec)` → value · error — `v`, or an error value naming the first problem with its path (`tags[1]: expected str, got int 2`).
- `types.validate(v, spec)` → list — Every problem (empty when valid).
- `types.assert(v, spec)` → value — Like `check`, but a mismatch stops the program.
- `types.coerce(v, spec)` → value · error — A copy where texts become the ints, floats and bools the spec asks for (query strings, forms, env vars), then checked.
- `types.equal(a, b) · types.clone(v)` → bool · value — Deep equality (structs by fields); a deep copy.
- `spec` — A type name (`any nil bool int float number str list map buffer fn error duration range struct object chan`, or a struct/object name); `"T?"` also nil, `"A|B"`, `"[T]"` a list of T, `"{T}"` a map of T; `[spec]`; `{ field: spec, "opt?": spec }`; or `{ "$type": spec, min, max, minLen, maxLen, pattern, oneOf, nullable, fields, items, strict }`.
- `types.str() int() float() number() bool() any() duration() buffer()` → Schema — Schemas in the style of Zod: a spec with methods. Every method returns a new schema.
- `types.object({ field: schema | spec, … }, { strict }) · types.list(item) · types.map(values)` → Schema — A map with those fields (a field made with `.optional()` may be missing or nil; `strict` refuses unknown fields); a list of `item`; a map whose values match `values`.
- `types.enum([values]) · types.literal(v) · types.union([schemas]) · types.instance("Date") · types.schema(spec)` → Schema — One of the values; exactly `v`; a value that matches one of the schemas; a struct or native object by name; a plain spec as a schema.
- `schema.min(n) max(n) minLen(n) maxLen(n) length(n) pattern(re) email() url() uuid() oneOf([…]) optional() nullable() default(v) strict() describe(text)` → Schema — The constraints of the spec table (`min`/`max` are the value of a number or the length of a text, list or map); `default(v)` fills a missing field in `parse` and `coerce`.
- `schema.parse(v)` → value · error — `v` with its defaults, or an error value with the first problem (`const u, err = User.parse(body)`).
- `schema.safeParse(v)` → map — `{ ok: true, value }`, or `{ ok: false, errors: [every problem] }`.
- `schema.is(v) · validate(v) · assert(v) · coerce(v) · spec()` → bool · list · value · value · error · map — As the module functions, for this schema; `spec()` is the plain spec it stands for (usable anywhere a spec is).

```fogu
import types from "fogu:types"
print(types.isInt(3), types.of([]), types.toInt("0x1F"), types.toBool("yes"), types.toInt("x", 0))
const User = { name: { "$type": "str", minLen: 1 }, "age?": { "$type": "int", min: 0 }, tags: "[str]" }
print(types.is({ name: "Ana", tags: [] }, User))
for p in types.validate({ name: "", age: -1, tags: [1] }, User) { print(p) }
print(types.coerce({ page: "2", debug: "true" }, { page: "int", debug: "bool" })?)
const Signup = types.object({
    name: types.str().min(1).max(40),
    email: types.str().email(),
    age: types.int().min(13).optional(),
    role: types.enum(["admin", "user"]).default("user"),
})
print(Signup.parse({ name: "Ana", email: "ana@x.io" })?)
print(Signup.safeParse({ name: "", email: "nope", age: 9 }))
```

output:

```text
true list 31 true 0
true
age: must be >= 0, got -1
name: length must be >= 1, got 0
tags[0]: expected str, got int 1
{debug: true, page: 2}
{email: ana@x.io, name: Ana, role: user}
{errors: [age: must be >= 13, got 9, email: does not match /[^\s@]+@[^\s@]+\.[^\s@]+/, name: length must be >= 1, got 0], ok: false}
```

## fogu:time

```fogu
import time from "fogu:time"
```

Clocks, waits and dates. A Date is an instant plus a time zone (UTC unless you choose another); its fields and `format` use that zone. The IANA time zone database is built in.

- `time.now()` → int — Milliseconds since the UNIX epoch.
- `time.monotonic()` → float — Seconds from a fixed point; never goes backwards (the wall clock can jump): measure durations with it.
- `time.Date(at?, zone?)` → Date · error — The current instant; or `at` = milliseconds, a text (as `time.parse`) or a map `{ year, month, day, hour, minute, second, millis, zone }`.
- `time.zone() · time.setZone(name)` → str · nil · error — The default zone of new dates ("UTC" at start): an IANA name (`"America/Sao_Paulo"`), `"UTC"` or `"local"` (the system's zone). An unknown name is an error value.
- `time.localZone() · time.zones()` → str · list — The system's zone (`TZ`, then the OS); every IANA name.
- `time.parse(text, format?, zone?)` → Date · error — RFC 3339 / ISO 8601, RFC 2822, `YYYY-MM-DD[ HH:MM[:SS]]`, or a strftime `format`. Texts without an offset are read in `zone` (default: the default zone).
- `time.format(date | ms, format, zone?)` → str — strftime: `%Y %m %d %H %M %S %3f %A %a %B %b %j %U %Z %z %s`…
- `time.isLeapYear(y) · time.daysInMonth(y, m)` → bool · int
- `time.delay(d) · time.sleep(seconds)` → nil — Waits; other `fg` tasks keep running.

### Date

- `d.year · d.month · d.day` → int — Month 1–12.
- `d.hour · d.minute · d.second · d.millis · d.weekday` → int — Weekday 0 = Sunday.
- `d.zone · d.offset` → str · int — The zone name; minutes east of UTC (São Paulo: -180).
- `d.dayOfYear · d.week · d.isLeapYear · d.daysInMonth` → int · bool — `week` is the ISO week.
- `d.getTime()` → int — Milliseconds since the epoch (also `d.ms`).
- `d.toISOString() · d.iso()` → str — UTC (`2026-10-10T12:00:00.000Z`); RFC 3339 with the zone's offset.
- `d.toString() · d.format(fmt)` → str — Human readable; strftime.
- `d.setZone(name) · d.in(name)` → nil · Date — The same instant in another zone: in place, or a copy.
- `d.add(units) · d.sub(units)` → Date — A new Date. `units`: a duration (`90m`), ms, or `{ years, months, weeks, days, hours, minutes, seconds, millis }` — calendar units follow the zone's clock (a day can be 23 or 25 hours; Jan 31 + 1 month = Feb 28).
- `d.startOf(unit) · d.clone()` → Date — `year month week day hour minute second` (weeks start on Monday).
- `d.addMs(ms)` → nil — Moves the date by `ms` (in place).
- `d.diff(other) · before · after · equals · sameDay` → int · bool — Milliseconds between the dates; comparisons (a Date or ms).
- `getFullYear() getMonth() getDate() getDay() getHours() getMinutes() getSeconds() getMilliseconds() getTimezoneOffset()` → int — JavaScript-style getters (month 0–11).

```fogu
import time from "fogu:time"
const start = time.now()
time.delay(20ms)
print(time.now() - start >= 20)
const d = time.Date(1793793600000)
print(d.toISOString(), d.in("America/Sao_Paulo").format("%d/%m/%Y %H:%M %Z"))
time.setZone("America/New_York")
const x = time.Date({ year: 2026, month: 1, day: 31, hour: 9 })
print(x.iso(), x.add({ months: 1 }).iso(), x.startOf("month").format("%A"))
print(time.parse("04/11/2026 08:05", "%d/%m/%Y %H:%M", "Europe/Lisbon").toISOString())
time.setZone("UTC")
```

output:

```text
true
2026-11-04T12:00:00.000Z 04/11/2026 09:00 -03
2026-01-31T09:00:00.000-05:00 2026-02-28T09:00:00.000-05:00 Thursday
2026-11-04T08:05:00.000Z
```

## fogu:system

```fogu
import system from "fogu:system"
```

- `system.args` → list — Script arguments (`fogu run app.fg a b` → `[a, b]`).
- `system.time()` → float — Seconds since the epoch.
- `system.readLine()` → str · nil — The next line of stdin without its ending; `nil` at the end. Other `fg` tasks keep running while it waits.
- `system.exit(code)` → — — Ends the program.
- `system.info.os · .arch · .family` → str — `windows`/`linux`/`macos` · `x86_64`/`aarch64` · `windows`/`unix`.
- `system.info.cores · .pid` → int — Logical CPUs · process id.
- `system.info.env(name)` → str · nil — An environment variable.
- `system.info.sleep_ms(ms)` → nil — Blocks the whole program (prefer `time.delay`).

```fogu
import system from "fogu:system"
const info = system.info
print(typeof(info.os), info.cores > 0, typeof(info.pid), system.args)
print(info.env("FOGU_DOES_NOT_EXIST"), system.time() > 0)
```

output:

```text
str true int []
nil true
```

## fogu:fs

```fogu
import fs from "fogu:fs"
```

Files and folders. Failures (missing file, permission) are error values.

- `fs.readText(path)` → str · error — Whole file as UTF-8 text.
- `fs.readLines(path)` → list · error — Lines without line endings.
- `fs.writeText(path, text, { sync }?)` → nil · error — Creates or replaces. `sync: true` (also on `writeBytes` and `append`): the data is on the disk (`fsync`) when the call returns. File calls never stop the other tasks: the caller waits, `fg` tasks and servers go on.
- `fs.writeAtomic(path, text | buffer, { sync }?)` → nil · error — Replaces the file all or nothing: after a crash or a power cut it holds the old content or the new one, never a mix. The data goes to a temporary file in the same folder (so the rename never crosses file systems), is synced, renamed over the file and the folder synced. `sync: false` skips the two syncs: still all or nothing for other programs, not across a power cut. A crash before the rename can leave `. . . .tmp` in the folder. Replaces a symbolic link by the file; keeps the permissions of the file it replaces (Unix). Use it for files a program must never find half written (state, configuration, indexes).
- `fs.sync(path)` → nil · error — `fsync` of a file, or of a folder (after a rename or a new file, so the entry survives a power cut).
- `fs.readBytes(path) · fs.writeBytes(path, data)` → buffer · nil · error — Binary files (an `.ico`, an image…): the whole file as a `buffer`; `writeBytes` takes a buffer, a str or a list of byte ints and creates or replaces.
- `fs.append(path, text)` → nil · error — Adds to the end (creates the file).
- `fs.exists(path) · fs.isFile(path) · fs.isDir(path)` → bool
- `fs.mkdir(path)` → nil · error — Creates the folder and its parents.
- `fs.list(path)` → list · error — Names inside a folder, sorted.
- `fs.stat(path)` → map · error — `{ size, isFile, isDir, modified }` (modified: ms since the epoch).
- `fs.copy(from, to) · fs.move(from, to)` → nil · error
- `fs.remove(path)` → nil · error — A file or an empty folder.
- `fs.removeAll(path)` → nil · error — A folder and everything inside.
- `fs.glob(pattern)` → list — Paths matching `*`, `?`, `**`, sorted.
- `fs.cwd() · fs.tempDir()` → str — Working folder · system temp folder.
- `fs.createReadStream(path, { start, end, lines, bufferSize, root })` → ReadStream · error — The file read a piece at a time, in constant memory. With `root` the path is a name from outside the program, kept under that folder (as `web.file`). `end` is inclusive; `lines: true` makes `for` give lines (str) instead of buffers.
- `r.read(n = 64 KiB) · r.readLine() · r.readAll() · r.readText()` → buffer · str · nil · error — `nil` at the end. Reads that would wait run off the interpreter thread: other `fg` tasks keep going.
- `for chunk in r` — Every chunk (or line) until the end. An error ends the loop and stays in `r.error`.
- `r.pipe(w)` → int · error — Copies the rest into a `WriteStream` or a `web.stream()` response, off the interpreter thread (the bytes never become values); returns the bytes copied.
- `r.close() · r.bytesRead · r.open · r.path`
- `fs.createWriteStream(path, { append })` → WriteStream · error — `w.write(data) · w.writeLine(data)` → bytes · error (buffered, 64 KiB), `w.flush()`, `w.sync()` (flush, then `fsync`), `w.close()` / `w.end(data?)`, `w.bytesWritten`.
- `fs.remote(ssh | "user@host", { sudo })` → RemoteFs — The same functions on a server through [fogu:ssh](#fogussh) (plus `upload(local, remote)` and `download(remote, local)`); every call is an SSH command.

```fogu
import fs from "fogu:fs"
fs.mkdir("data/logs")?
fs.writeText("data/a.txt", "hello")?
fs.append("data/a.txt", "\nworld")?
print(fs.readLines("data/a.txt")?, fs.stat("data/a.txt")?.size)
fs.copy("data/a.txt", "data/logs/b.txt")?
print(fs.list("data")?, fs.glob("data/**/*.txt"))
const _, err = fs.readText("missing.txt")
print(err != nil)
fs.removeAll("data")?
print(fs.exists("data"))
```

output:

```text
[hello, world] 11
[a.txt, logs] [data/a.txt, data/logs/b.txt]
true
false
```

### Streams

A file of any size, a piece at a time: memory stays the size of one chunk.

```fogu
import fs from "fogu:fs"
const out = fs.createWriteStream("log.txt")?
for i in 0..1000 { out.writeLine(`event ${i} ${i % 7 == 0}`)? }
out.close()

// the lines that matter, one at a time
let hits = 0
for line in fs.createReadStream("log.txt", { lines: true })? {
    if line.ends_with("true") { hits = hits + 1 }
}
print(hits, out.bytesWritten)

// a copy that never holds the file in memory
const copy = fs.createWriteStream("copy.txt")?
print(fs.createReadStream("log.txt")?.pipe(copy)?)
copy.close()
fs.remove("log.txt")?
fs.remove("copy.txt")?
```

output:

```text
143 15747
15747
```

## fogu:path

```fogu
import path from "fogu:path"
```

- `path.join(...parts)` → str — Joined with `/` and normalized.
- `path.dirname(p) · path.basename(p)` → str — Folder · last component.
- `path.stem(p) · path.extname(p)` → str — Name without extension · extension with the dot.
- `path.normalize(p)` → str — Resolves `.` and `..` by name only: the result may start with `..` — neither it nor `join` keeps a path inside a folder.
- `path.safeJoin(base, name)` → str · error — The path of a name that comes from outside the program under `base`: an error when it has `..`, a drive letter, or leaves the folder through a symbolic link.
- `path.isInside(base, p)` → bool — Is `p` the folder `base` or under it, with `..` and symbolic links resolved?
- `path.real(p) · fs.realpath(p)` → str · error — The absolute path with every symbolic link resolved (the file must exist).
- `path.isAbsolute(p)` → bool
- `path.absolute(p)` → str — Absolute path from the working folder.
- `path.sep` → str — The system separator.

```fogu
import path from "fogu:path"
print(path.join("src", "lib", "../main.fg"))
print(path.dirname("a/b/c.txt"), path.basename("a/b/c.txt"), path.stem("a/b/c.tar.gz"), path.extname("a/b/c.txt"))
print(path.normalize("a/./b/../c"), path.isAbsolute("/etc"), path.isAbsolute("etc"))
```

output:

```text
src/main.fg
a/b c.txt c.tar .txt
a/c true false
```

## fogu:process

```fogu
import process from "fogu:process"
```

A program that exits with a non-zero code is not an error: check `ok` and `code`. Not being able to start it is an error value. For pipes and Linux commands see [fogu:shell](#fogushell).

- `process.run(cmd, args?, { cwd, env, input, timeout, hidden })` → map · error — `{ ok, code, stdout, stderr, timedOut }`. `input` is a str or a buffer; `timeout` kills the program when it runs longer (`timedOut: true`); a missing `cwd` folder or a program that cannot start → error value; an unknown option stops the program. On Windows a name without an extension is looked up with `PATHEXT` (`npm` → `npm.cmd`, run through cmd.exe with escaped arguments), and the program starts without a console window when this program has none (a GUI, the desktop host) or with `hidden: true`.
- `process.shell(command)` → map — Through `sh -c` / `cmd /C`.
- `process.spawn(cmd, args?, { cwd, env, stdout, stderr, hidden })` → Process · error — Starts a program and returns at once (`process.run` returns when it ends). `stdout` / `stderr`: `"inherit"` (the default), `"null"` or `{ file: path }` (appended). The program is not ended when the value is dropped or this program ends.
- `p.pid · p.running · p.code · p.signal · p.stopped` — `code` is nil while it runs and when a signal ended it; `stopped` is true when it ended after `stop()` or `kill()` — an end that was asked for, not a crash.
- `p.wait(timeout?) · p.stop(grace = 5s) · p.kill()` → map — `{ ok, code, signal, stopped, timedOut }`. `wait` lets the other tasks run; with a timeout, `timedOut: true` means it still runs. `stop` asks it to end (`SIGTERM`) and kills it after `grace`; on Windows it is ended at once. `kill` ends it at once and returns nil.
- `process.env(name) · process.setEnv(name, value)` → str · nil
- `process.cwd() · process.chdir(path)` → str · nil
- `process.pid · process.os · process.arch · process.args`
- `process.exit(code)` → —

```fogu
import process from "fogu:process"
const r = process.run("git", ["--version"])?
print(r.ok, r.code, r.stdout.starts_with("git version"))
const _, err = process.run("no-such-program-xyz")
print(err != nil)
const p = process.spawn("git", ["--version"], { stdout: "null" })?
const end = p.wait(10s)
print(p.pid > 0, end.ok, end.code, end.stopped, p.running)
```

output:

```text
true 0 true
true
true true 0 false false
```

## fogu:sync

```fogu
import sync from "fogu:sync"
```

Coordination of `fg` tasks. Waiting operations yield to the other tasks; waiting forever is reported as a deadlock.

- `sync.Mutex()` → Mutex — `lock()` `unlock()` `tryLock()` → bool, field `locked`.
- `sync.WaitGroup()` → WaitGroup — `add(n = 1)` `done()` `wait()`, field `count`.
- `sync.Once()` → Once — `do(fn)` runs `fn` only the first time.
- `sync.Atomic(value)` → Atomic — `get()` `set(v)` `add(n = 1)` → new value, `compareAndSwap(old, new)` → bool.
- `sync.Semaphore(n)` → Semaphore — `acquire()` (waits for a permit) `tryAcquire()` → bool `release()`, fields `available size`. Also limits [fogu:vm](#foguvm) tasks (`{ semaphore }`).
- `sync.Worker(file | code | fn, { core, queue }?)` → Worker · error — From a function: its source is sent (never the value), `w.call(...args)` runs it; what it uses must be a `fogu:` module, a top-level function or a constant — a captured local is an error naming it. A program of its own on another OS thread, with its own interpreter — on CPU `core` if given: the way to use several cores (`fg` tasks share one thread). `w.call(name, ...args)` calls a global function of the worker and waits without stopping the other tasks; arguments and results cross as copies, exactly (0.8.11, FDE M2): nil, bools, numbers (NaN, infinities and `-0.0` too), text, buffers, durations, ranges, lists, sized lists of their own kind, maps, tuples at any depth, errors with their cause, and `sync.Channel`s; a function, a struct instance, a `chan` or a native object is refused, naming its type. Nothing else is shared. A failure of the call comes back as an error value. Each worker is a thread of the same process, not a separate process: its own interpreter, heap of Fogu values, task scheduler and socket reactor, so workers scale over cores without locks. With `net.tcpListen(addr, { reusePort: true })` in each, a TCP server uses every core (`bench/net/tcp_workers.fg`). The worker's own `fg` tasks keep running between calls (a ticker, a listener; 0.8.11, in validation — see `docs/analysis.md`); calls run one at a time, in order. At most `queue` calls wait (1024 by default): a call beyond that waits for room, in the order the callers came. `w.close()` ends it after the calls already queued; its remaining tasks are discarded and what they held is freed. `w.done` (0.8.11, FDE M3) is a channel that yields how the worker ended, once, then reads as closed — usable in `select`, and kept if the worker ended before anyone looked: `{ reason, message, code }`, `reason` being `"closed"`, `"failed"` (native code panicked, or a task failed under `--strict`) or `"exited"` (its program called `process.exit(code)`, which ends the worker, not the process). A worker that failed or exited runs no more calls: each one queued or made after gets an error saying why. Fields `core source closed done queued queue` (`queued`: the calls waiting now).
- `sync.Channel(n = 0)` → chan — A channel that can be given to a worker (0.8.11, FDE M2): as an argument of `w.call`, in its result, inside a list or a map, or through another `sync.Channel`. Every thread uses it as a `chan(n)`: `ch <- v`, `<-ch`, `for v in ch`, `select`, `close`, `len`, a buffer of `n` (0: a send waits for its receiver). What is sent is copied, as for `w.call`; a full channel makes the sender wait, so a slow receiver keeps memory flat. Each thread gets one handle, so `==` holds however the channel arrived. A task waiting on one is not reported as a deadlock: another thread may still send. When every other thread that held it has ended, the channel is closed — the values already sent are still received, then the receives end. A `chan(n)` still cannot cross: `sync.Channel` is the one that does.

```fogu
import sync from "fogu:sync"
const wg = sync.WaitGroup()
const total = sync.Atomic(0)
const once = sync.Once()
for i in 1..5 {
    wg.add(1)
    fg fn() {
        once.do(() => print("first task"))
        total.add(i)
        wg.done()
    }()
}
wg.wait()
print(total.get())

// at most two tasks inside at a time
const sem = sync.Semaphore(2)
let inside = 0
let peak = 0
const done = sync.WaitGroup()
for i in 0..5 {
    done.add(1)
    fg fn() {
        sem.acquire()
        inside += 1
        if inside > peak { peak = inside }
        Fogu.sleep(5ms)
        inside -= 1
        sem.release()
        done.done()
    }()
}
done.wait()
print("peak", peak, "free", sem.available)
```

output:

```text
first task
10
peak 2 free 2
```

## fogu:test

```fogu
import { test, describe, expect, beforeAll, afterAll, beforeEach, afterEach } from "fogu:test"
```

Used in `*.test.fg` files, run with `fogu test`. A test fails when an expectation fails, when it raises an error or returns an error value. The API follows Bun's `bun:test`: groups, hooks and parametrized tests.

- `test(name, fn) · it(name, fn)` → nil — Declares a test.
- `test.skip(name, fn) · test.todo(name) · test.only(name, fn)` → nil — Reported but not run · a test still to write · with any `only` in the file, only those run. `skip(name, fn)` is `test.skip`.
- `test.skipIf(cond)(name, fn) · test.if(cond)(name, fn)` → nil — Skipped when `cond` is true · run only when it is.
- `test.each(rows)(name, fn)` → nil — One test per row: a list row gives its values as the arguments, any other row is the argument. In the name, `%s %d %i %f %j %o` take the row's values in order, `%#` is the index, `$key` a field of a map row.
- `describe(name, fn) · describe.skip · describe.only · describe.each(rows)(name, fn)` → nil — A group: its tests are named `group > test`; groups nest.
- `beforeAll(fn) · afterAll(fn) · beforeEach(fn) · afterEach(fn)` → nil — Hooks of the group they are declared in (the file at the top level). A group's `beforeAll` runs before its first test, its `afterAll` after its last; the `beforeEach` of the outer groups first, the `afterEach` of the inner groups first. Cleanup always runs: `afterEach` after a failed test or a failed `beforeEach`, `afterAll` after failures. A failing `beforeAll` fails the tests of its group.
- `expect(value)` → Expectation — Then a matcher; `.not` negates it.
- `toBe(x) · toEqual(x)` — Equality (`toEqual` compares lists and maps deeply).
- `toBeTruthy() · toBeFalsy() · toBeNil() · toBeError()`
- `toBeType("int") · toContain(x) · toHaveLength(n)`
- `toBeGreaterThan(n) · toBeLessThan(n) · toBeCloseTo(x, eps?)`

```fogu
import { test, expect } from "fogu:test"

test("math", () => {
    expect(1 + 2).toBe(3)
    expect([1, 2]).toContain(2)
    expect("abc").not.toHaveLength(2)
    expect(0.1 + 0.2).toBeCloseTo(0.3)
})
```

fogu test:

```text
$ fogu test
math.test.fg
  ✓ math (0ms)

1 passed — 1 file(s) [1ms]
```

### Groups, hooks and parametrized tests

```fogu
import { test, describe, expect, beforeAll, afterAll, beforeEach } from "fogu:test"
import fs from "fogu:fs"

describe("settings file", () => {
    let path = ""
    beforeAll(() => { path = fs.tempDir() + "/fogu-settings.json" })
    beforeEach(() => fs.writeText(path, "{}"))
    afterAll(() => fs.remove(path))

    test("starts empty", () => expect(fs.readText(path)?).toBe("{}"))
})

test.each([
    [2, 3, 5],
    [10, 20, 30],
])("add(%d, %d) = %d", (a, b, expected) => {
    expect(a + b).toBe(expected)
})

test.each([
    { input: "123", expected: 123 },
    { input: "0", expected: 0 },
])("int($input)", (row) => expect(int(row.input)).toBe(row.expected))
```

fogu test:

```text
$ fogu test
settings.test.fg
  ✓ settings file > starts empty (0ms)
  ✓ add(2, 3) = 5 (0ms)
  ✓ add(10, 20) = 30 (0ms)
  ✓ int(123) (0ms)
  ✓ int(0) (0ms)

5 passed — 1 file(s) [0ms]
```

## fogu:stream

```fogu
import stream from "fogu:stream"
```

Streams of values: a sequence consumed a value at a time, finite or infinite. Streams are **pulled**: the operators work when the consumer asks for the next value, so a chain holds one value per stage and the consumer sets the pace (backpressure). The only buffer is the one of `stream.create`, where tasks push values. Design: `docs/architecture/value-streams.md`.

- `stream.create({ buffer = 16 })` → Stream — Written by tasks, read by a consumer: `s.write(v)` → nil · error waits while `buffer` values are unread; `s.close()` ends it after the values written; `s.fail(err)` ends it with an error.
- `stream.from(list | range | str | chan | readable | WebSocket | AiStream | McpNotifications | stream) · stream.of(...values) · stream.is(v)` → Stream · bool — A readable of `fs` / `http` gives its chunks (or lines); a [WebSocket](#foguwebsocket) its messages until it closes; a chan its values until it is closed; the answer of [ai](#foguai)'s `client.stream` its pieces of text; the `notifications()` of an MCP client its messages. `stream.is(v)`: whether `v` is a stream or something read a piece at a time.
- `stream.range(start, end?, step = 1) · stream.generate(fn(i)) · stream.interval(d)` → Stream — No `end`: infinite · `fn(0), fn(1)…` until it returns `nil` · 0, 1, 2… one every `d`.
- `s.map(fn) · s.filter(fn) · s.take(n) · s.skip(n) · s.takeWhile(fn) · s.chunk(n) · s.tap(fn) · s.enumerate()` → Stream — A new stream; nothing runs yet. `chunk`: lists of `n`; `enumerate`: `(index, value)`.
- `for v in s · s.next()` → value · nil · error — One value at a time; `nil` at the end. An error ends a `for` and stays in `s.error`.
- `s.toList() · s.count() · s.reduce(fn, init) · s.forEach(fn) · s.first() · s.find(fn)` → value · error — Consume the stream; an error it ended with is their error.
- `s.pipe(dest, { end = true })` → int · error — Every value into `dest`: a chan (`ch <- v`, waiting when it is full), a WebSocket (`send`) or a writable stream (`write`); then `dest` is closed, unless `end: false`. Returns how many values went; an error of `dest` ends the stream with it.
- `s.cancel()` → nil — Stops the stream and everything upstream: a writer gets an error value, a file is closed. `take`, `takeWhile`, `first` and `find` cancel upstream once they are done.
- `s.done · s.cancelled · s.error · s.buffered`

```fogu
import stream from "fogu:stream"

// infinite, lazy: only what take(5) needs is computed
print(stream.range(0).map((x) => x * 2).filter((x) => x > 10).take(5).toList()?)

// a producer task and a consumer: at most 4 values wait in between
const readings = stream.create({ buffer: 4 })
fg fn() {
    for i in 0..10 { readings.write({ sensor: "t1", value: 20 + i % 3 })? }
    readings.close()
}()
const avg = readings.map((r) => r.value).chunk(5).map((b) => b.reduce((a, x) => a + x, 0) / len(b))
for v in avg { print("average", v) }

// an error value from a function ends the stream; the terminal returns it
const _, err = stream.of(1, 2, 0, 4).map((x) => {
    if x == 0 { return nil, error("division by zero") }
    return 12 / x
}).toList()
print(err)
```

output:

```text
[12, 14, 16, 18, 20]
average 20
average 21
error: division by zero
```

## fogu:log

```fogu
import log from "fogu:log"
```

Structured logs to stderr (default), stdout or a file. The level comes from `FOGU_LOG` (default `info`).

- `log.trace/debug/info/warn/error(message, fields?)` → nil — `fields`: a map added as `key=value` (or JSON keys).
- `log.setLevel(level)` → nil — `trace debug info warn error off`.
- `log.level()` → str — Current level.
- `log.setFormat("text" | "json")` → nil — One line per entry.
- `log.setOutput("stderr" | "stdout" | path)` → nil · error — A file is appended to.
- `log.setTime(bool)` → nil — Show the time stamp (default true).
- `log.child(fields)` → Logger — A logger that adds `fields` to every line; same methods + `child`.

```fogu
import log from "fogu:log"
log.setOutput("stdout")
log.setTime(false)
log.info("server started", { port: 3000 })
log.debug("not shown at the info level")
const db = log.child({ module: "db" })
db.warn("slow query", { ms: 812, sql: "select *" })
log.setFormat("json")
log.error("failed", { code: 23 })
```

output:

```text
INFO  server started port=3000
WARN  slow query module=db ms=812 sql="select *"
{"level":"error","msg":"failed","code":23}
```

## fogu:regex

```fogu
import regex from "fogu:regex"
```

Rust `regex` syntax (linear time, no backtracking). Positions are character indexes. In Fogu strings write `\\d` for `\d`. An invalid pattern is an error value.

- `regex.compile(pattern, { ignoreCase, multiline, dotAll, verbose })` → Regex · error
- `re.test(text)` → bool — Matches somewhere.
- `re.matches(text)` → bool — The whole text matches.
- `re.find(text)` → map · nil — `{ text, start, end, groups, named }`.
- `re.findAll(text)` → list — Every match.
- `re.replace(text, repl) · re.replaceAll(text, repl)` → str — `$1`, `${name}`, `$$` in `repl`.
- `re.split(text, limit?)` → list
- `re.source · re.groups · re.names` — Pattern · group count · group names.
- `regex.test/find/findAll/replace/replaceAll/split/matches(text, pattern, …, opts?)` — One-off shortcuts; a trailing map is the options of `compile`. In a replacement, `$1x` is the group named `1x`: write `${1}x`.
- `regex.escape(text)` → str — A literal pattern.

```fogu
import regex from "fogu:regex"
const email = regex.compile("(?P<user>[\\w.]+)@(?P<host>[\\w.]+)")?
print(email.test("write to ana@fogu.dev"))
const m = email.find("contact: ana@fogu.dev")
print(m.text, m.start, m.named.host, m.groups)
print(email.replaceAll("a@x.io, b@y.io", "${user} (at ${host})"))
print(regex.split("one, two;three", "\\s*[,;]\\s*"))
print(regex.findAll("v1.2 and v3.10", "\\d+\\.\\d+").map((x) => x.text))
```

output:

```text
true
ana@fogu.dev 9 fogu.dev [ana, fogu.dev]
a (at x.io), b (at y.io)
[one, two, three]
[1.2, 3.10]
```

## fogu:crypto

```fogu
import crypto from "fogu:crypto"
```

- `crypto.hash(algo, data, { base64 })` → str — `md5 sha1 sha256 sha384 sha512`; hex by default.
- `crypto.encryptFile(src, dst, key) · crypto.decryptFile(src, dst, key)` → int · error — Any file, binary too: AES-256-GCM with a key derived from `key` (the format of `encrypt`, without base64); returns the bytes written. A wrong key or an altered file is an error value and nothing is written.
- `crypto.hashFile(algo, path, { base64 })` → str · error — The digest of a file's bytes (executables, archives: files `fs.readText` cannot read). Missing file → error value.
- `crypto.hmac(algo, key, data, { base64 })` → str
- `crypto.encrypt(data, key)` → str — AES-256-GCM; `key` is a password (argon2id) or 64 hex chars. Base64 output with salt and nonce.
- `crypto.decrypt(box, key, { bytes })` → str · buffer · error — Wrong key or altered data → error value. `{ bytes: true }` returns a buffer; without it, data that is not UTF-8 text is an error value.
- `crypto.hashPassword(password)` → str — argon2id PHC string (OWASP parameters), for storing passwords. [`fogu:password`](#fogupassword) adds bcrypt, scrypt, PBKDF2, peppers and rehash checks.
- `crypto.verifyPassword(password, hash)` → bool · error — Any hash `password.verify` understands; a malformed hash → error value.
- `crypto.randomBytes(n) · crypto.randomHex(n)` → buffer · str — Secure random.
- `crypto.generateKeyPair(algorithm = "ed25519", { bits }?)` → { algorithm, bits, privateKey, publicKey } — A new key pair as PEM text (private: PKCS#8, public: SPKI — what OpenSSL, JWT libraries and `fogu:tls` read). Algorithms: `ed25519`, `p256` (ECDSA, also `es256`), `p384` (`es384`) and `rsa` with `bits` 2048 (default), 3072 or 4096 (also written `"rsa-4096"`; big RSA keys take a moment). Certificates: `tls.selfSigned`.
- `crypto.sign(alg, privateKey, data)` → buffer · error — A signature with a PEM private key (PKCS#8 or `RSA PRIVATE KEY`): `RS256 RS384 RS512` (RSA PKCS#1 v1.5), `PS256 PS384 PS512` (RSA-PSS), `ES256 ES384` (ECDSA, as `r || s`), `EdDSA` (Ed25519). Constant-time (ring).
- `crypto.verify(alg, publicKey, data, signature)` → bool · error — `publicKey`: PEM (`PUBLIC KEY`, `RSA PUBLIC KEY`, a certificate, or a private key's public half) or a JWK map. `signature`: a buffer or base64 / base64url text; ECDSA as `r || s` or DER. A key of another type, or RSA under 2048 bits, is an error value.
- `crypto.jwk(key, { kid, alg, use })` → map · error — The public JWK of a key (PEM or JWK): `{ kty, n, e }`, `{ kty: EC, crv, x, y }`, `{ kty: OKP, crv: Ed25519, x }` — to publish a JWK set.
- `crypto.randomInt(min, max)` → int — Inclusive, unbiased.
- `crypto.uuid(version = 4, namespace?, name?)` → str — `uuid()` / `uuid(4)` random, `uuid(7)` time-ordered, `uuid(5, namespace, name)` name-based.
- `crypto.uuidv4() · crypto.uuidv7()` → str — v4: random. v7: the creation time in milliseconds followed by random bits — sorts by creation time (also within the same millisecond), good for database keys.
- `crypto.uuidv5(namespace, name)` → str — SHA-1 of a namespace and a name: the same inputs always give the same UUID. `namespace`: `"dns"`, `"url"`, `"oid"`, `"x500"` or a UUID; `name`: str or bytes.
- `crypto.uuidInfo(text)` → map · error — `{ version, variant, time }`; `time` is the creation time in ms since the epoch for v1/v6/v7, else nil. Text that is not a UUID → error value.
- `crypto.base64(data, { url }) · crypto.fromBase64(text, { bytes })` → str — `data`: str or list of bytes. `fromBase64` reads both alphabets, with or without `=` padding.
- `crypto.hex(data) · crypto.fromHex(text, { bytes })` → str
- `crypto.equal(a, b)` → bool — Constant-time comparison.

```fogu
import crypto from "fogu:crypto"
print(crypto.hash("sha256", "abc"))
print(crypto.hmac("sha256", "key", "The quick brown fox jumps over the lazy dog"))
const box = crypto.encrypt("card 4242", "my secret")
print(crypto.decrypt(box, "my secret")?)
const _, err = crypto.decrypt(box, "wrong")
print(err)
const h = crypto.hashPassword("hunter2")
print(crypto.verifyPassword("hunter2", h), crypto.verifyPassword("hunter3", h))
print(crypto.base64("olá"), crypto.fromBase64("b2zDoQ=="), crypto.hex("hi"), len(crypto.uuid()))
print(crypto.uuidv5("dns", "example.com"), crypto.uuidv5("url", "https://fogu.dev") == crypto.uuid(5, "url", "https://fogu.dev"))
const a = crypto.uuidv7()
const b = crypto.uuidv7()
print(a < b, crypto.uuidInfo(a)?.version, crypto.uuidInfo(crypto.uuidv4())?.time, crypto.uuidInfo(a)?.time > 0)
print(crypto.uuidInfo("not-a-uuid"))
const k = crypto.generateKeyPair("p256")
const sig = crypto.sign("ES256", k.privateKey, "pay 10 to ana")?
print(crypto.verify("ES256", k.publicKey, "pay 10 to ana", sig)?, crypto.verify("ES256", k.publicKey, "pay 99 to ana", sig)?)
print(crypto.verify("ES256", crypto.jwk(k.publicKey), "pay 10 to ana", sig)?, crypto.jwk(k.publicKey).crv)
```

output:

```text
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8
card 4242
error: crypto.decrypt: wrong key or corrupted data
true false
b2zDoQ== olá 6869 36
cfbff0d1-9375-5685-968c-48ce8b15ae17 true
true 7 nil true
error: uuidInfo: 'not-a-uuid' is not a UUID: invalid character: found `n` at 0
true false
true P-256
```

## fogu:password

```fogu
import password from "fogu:password"
```

Password storage. `hash` and `verify` are slow on purpose and run off the interpreter thread, so other `fg` tasks keep running. The salt is always random (16 bytes). Defaults follow the OWASP Password Storage Cheat Sheet: argon2id m=19456 KiB t=2 p=1 · bcrypt cost 12 · scrypt N=2 17 r=8 p=1 · PBKDF2-SHA256 600 000 / PBKDF2-SHA512 210 000 iterations.

- `password.hash(pw, { algorithm, memory, time, parallelism, cost, n, r, p, iterations, pepper })` → str · error — `algorithm`: `argon2id` (default), `argon2i`, `argon2d`, `bcrypt`, `scrypt`, `pbkdf2-sha256`, `pbkdf2-sha512`. argon2: `memory` (KiB), `time`, `parallelism`; bcrypt: `cost` 4..20; scrypt: `n` (power of two), `r`, `p`; PBKDF2: `iterations`. Costs beyond any recommended setting are refused, for new and stored hashes alike: argon2 memory above 2 GiB or memory × time above 8 GiB, scrypt above 2 GiB of memory or 8 GiB of work, bcrypt cost above 20, more than 20 000 000 PBKDF2 iterations. Returns a PHC string (`$argon2id$…`, `$scrypt$…`, `$pbkdf2-sha256$…`) or bcrypt's `$2b$…`. Unknown options stop the program.
- `password.verify(pw, hash, { pepper })` → bool · error — Detects the algorithm from the hash (`$argon2id$`, `$2a$`/`$2b$`/`$2y$`, `$scrypt$`, `$pbkdf2-sha256$`…); constant-time comparison. A malformed or unsupported hash, or one whose parameters are too large (a hash with `m=4294967295` would abort the process) → error value. Accepts the same options map as `hash`.
- `password.needsRehash(hash, options?)` → bool · error — True when the hash uses another algorithm or weaker parameters than `options` (default: argon2id with the defaults), or bcrypt `$2a$`. Check it after a successful login and store a new hash.
- `password.info(hash)` → map · error — `{ algorithm, version, … }` without salt or hash: argon2 `memory time parallelism length`, bcrypt `cost`, scrypt `n r p length`, PBKDF2 `iterations length`.
- `password.generate(length = 16, { upper, lower, digits, symbols, excludeAmbiguous })` → str — From the OS CSPRNG, unbiased, with at least one character of every class chosen (all on by default). `symbols`: a bool or the set of symbols to use; `excludeAmbiguous` drops `Il1O0o`.
- `password.passphrase(words = 5, sep = "-")` → str — Words from a built-in list of ~1150 (≈10 bits each: 5 words ≈ 50 bits).
- `password.strength(pw, [user inputs])` → map — `{ score 0..4, guesses, bits, crackTime, crackTimeOnline, warning, suggestions, estimator }`: zxcvbn when built with the `network` feature, else an entropy estimate on the same scale (`estimator` says which). Same as `security.passwordStrength`.
- `password.algorithms` → list — The algorithm names `hash` accepts.

```fogu
import password from "fogu:password"
const h = password.hash("hunter2")
print(h.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"), password.verify("hunter2", h), password.verify("hunter3", h))
const b = password.hash("hunter2", { algorithm: "bcrypt", cost: 10 })
print(password.info(b), password.needsRehash(b))
const secret = { pepper: "kept outside the database" }
const p = password.hash("hunter2", { algorithm: "scrypt", n: 16384, pepper: secret.pepper })
print(password.verify("hunter2", p, secret), password.verify("hunter2", p))
const _, err = password.verify("hunter2", "not a hash")
print(err)
print(len(password.generate()), len(password.generate(24, { symbols: false })), password.passphrase(4).split("-").len())
print(password.strength("password").score, password.strength("correct horse battery staple 9!").score)
```

output:

```text
true true false
{algorithm: bcrypt, cost: 10, version: 2b} true
true false
error: password.verify: not a valid password hash (password hash string missing field)
16 24 4
0 4
```

> Pepper : with `{ pepper }` the hashed secret is `base64(HMAC-SHA256(pepper, password))`. Keep the pepper outside the database (environment, secret store) and pass the same one to `verify`; losing it makes every peppered hash unverifiable. bcrypt only reads 72 bytes: longer passwords are refused (`hash` → error value, `verify` → false) instead of silently truncated — use argon2id, or a pepper (which pre-hashes the password to 44 bytes).

## fogu:csv

```fogu
import csv from "fogu:csv"
```

Rows with a header become maps; cells are typed (`42` → int, `3.5` → float, `true` → bool, empty → nil; codes like `007` stay text). The delimiter is guessed (`, ; tab |`).

- `csv.parse(text, { header = true, delimiter, types = true, trim })` → list · error — Maps (or lists without header).
- `csv.stringify(rows, { header = true, delimiter = ",", columns })` → str — Rows: maps (a header line is written) or lists.
- `csv.read(path, options?) · csv.write(path, rows, options?)` → list · nil — The same, from/to a file.

```fogu
import csv from "fogu:csv"
const people = csv.parse("name;age;code;city\nAna;30;007;Lisboa\nBob;25.5;12;\n")?
print(people[0])
print(people[1].age, people[1].city)
print(csv.stringify([{ name: "Ana", note: "says \"hi\", ok" }, { name: "Bob", age: 3 }]))
csv.write("out.csv", people, { columns: ["name", "age"] })?
print(csv.read("out.csv")?)
```

output:

```text
{age: 30, city: Lisboa, code: 007, name: Ana}
25.5 nil
name,note,age
Ana,"says ""hi"", ok",
Bob,,3

[{age: 30, name: Ana}, {age: 25.5, name: Bob}]
```

## fogu:excel

```fogu
import excel from "fogu:excel"
```

Reads `.xlsx .xlsm .xls .xlsb .ods`; writes `.xlsx` (bold, frozen header row, column widths fitted). Dates become ISO text.

- `excel.read(path, { sheet, header = true })` → list · map · error — The first sheet (or `sheet`: name or index) as rows; `sheet: "*"` → `{ name: rows }`.
- `excel.sheets(path)` → list · error — Sheet names.
- `excel.write(path, rows | { Sheet: rows }, { header = true, columns })` → nil · error — One sheet per map key, in the alphabetical order of the keys (the first sheet is the first key); the parent folders are created. NaN, ±inf and buffers are an error value; an int beyond 2^53 is written as text (an Excel number is a double).

```fogu
import excel from "fogu:excel"
const products = [
    { id: 1, name: "Café", price: 4.5, stock: true },
    { id: 2, name: "Pão", price: 0.8, stock: false },
]
excel.write("shop.xlsx", { Products: products, Notes: [["checked", true]] })?
print(excel.sheets("shop.xlsx")?)
print(excel.read("shop.xlsx", { sheet: "Products" })?)
print(excel.read("shop.xlsx", { sheet: "Notes", header: false })?)
```

output:

```text
[Notes, Products]
[{id: 1, name: Café, price: 4.5, stock: true}, {id: 2, name: Pão, price: 0.8, stock: false}]
[[checked, true]]
```

## fogu:yaml

```fogu
import yaml from "fogu:yaml"
```

- `yaml.parse(text)` → value · error
- `yaml.parseAll(text)` → list · error — Every document of a `---` stream.
- `yaml.stringify(value)` → str
- `yaml.read(path) · yaml.write(path, value)` → value · nil

```fogu
import yaml from "fogu:yaml"
const cfg = yaml.parse("server:\n  host: 0.0.0.0\n  ports: [80, 443]\ndebug: false\n")?
print(cfg.server.ports, cfg.debug)
print(yaml.stringify({ app: "fogu", tags: ["web", "cli"] }))
```

output:

```text
[80, 443] false
app: fogu
tags:
- web
- cli
```

## fogu:toml

```fogu
import toml from "fogu:toml"
```

Dates become text. TOML has no null: `nil` values are left out when writing; the top level must be a map.

- `toml.parse(text)` → map · error
- `toml.stringify(map)` → str
- `toml.read(path) · toml.write(path, map)` → map · nil

```fogu
import toml from "fogu:toml"
const t = toml.parse("title = \"app\"\n[db]\nurl = \"sqlite://x.db\"\npool = 5\n[[users]]\nname = \"ana\"\n")?
print(t.title, t.db.pool, t.users[0].name)
print(toml.stringify({ name: "fogu", version: 5, server: { port: 8080 } }))
```

output:

```text
app 5 ana
name = "fogu"
version = 5

[server]
port = 8080
```

## fogu:xml

```fogu
import xml from "fogu:xml"
```

An element is `{ name, attrs, children, text }`; `children` holds elements (maps) and text (str); `text` joins the element's own text.

- `xml.parse(text, { whitespace })` → map · error — The root element.
- `xml.stringify(element, { pretty = true, declaration = true })` → str
- `xml.read(path) · xml.write(path, element, options?)` → map · nil

```fogu
import xml from "fogu:xml"
const feed = xml.parse("<feed lang=\"pt\"><item id=\"1\">Olá &amp; adeus</item><item id=\"2\"/></feed>")?
print(feed.name, feed.attrs.lang, feed.children.map((c) => c.attrs.id), feed.children[0].text)
print(xml.stringify({ name: "note", attrs: { to: "Ana" }, children: [{ name: "body", text: "1 < 2" }] }))
```

output:

```text
feed pt [1, 2] Olá & adeus
<?xml version="1.0" encoding="UTF-8"?>
<note to="Ana">
  <body>1 &lt; 2</body>
</note>
```

## fogu:json5

```fogu
import json5 from "fogu:json5"
```

[JSON5](https://json5.org), JSON for humans: `//` and `/* */` comments, trailing commas, unquoted keys, single-quoted and multi-line strings (`\` at the end of a line), hex numbers, `.5` / `5.` / `+1`, `Infinity` and `NaN`. Invalid input is an error value whose message has the `line:column`. Map keys are written sorted.

- `json5.parse(text)` → value · error — JSON5 (or plain JSON) → maps, lists, str, int, float, bool, nil.
- `json5.stringify(value, indent?)` → str — JSON5: identifier keys unquoted, `NaN`/`Infinity` kept; `indent` is a number of spaces or a string (compact without it).
- `json5.read(path) · json5.write(path, value, indent = 2)` → value · nil — The same, from/to a file.

```fogu
import json5 from "fogu:json5"
const cfg = json5.parse("{\n  // the server\n  host: 'localhost',\n  port: 0x1F90,\n  tags: ['web', 'api',],\n}")?
print(cfg.host, cfg.port, cfg.tags)
print(json5.stringify({ name: "fogu", "dash-key": 1, ratio: 0.5 }))
const _, err = json5.parse("{ a: 1,\n  b: }")
print(err.message)
```

output:

```text
localhost 8080 [web, api]
{"dash-key":1,name:"fogu",ratio:0.5}
json5.parse: line 2:6: unexpected character '}'
```

## fogu:markdown

```fogu
import markdown from "fogu:markdown"
```

CommonMark plus the GitHub extensions (tables, strikethrough, task lists, footnotes, `> [!NOTE]` alerts), with pulldown-cmark. Front matter (`---` YAML or `+++` TOML on the first line) is skipped by every function; `frontmatter` returns it.

- `markdown.toHtml(text, { gfm = true, sanitize = false, headingIds = false, smart = false })` → str — HTML. `sanitize` escapes raw HTML and turns `javascript:`/`vbscript:`/`file:`/non-image `data:` links into `#` (for untrusted text); `headingIds` gives headings their slug as `id`; `smart`: curly quotes and dashes.
- `markdown.toText(text)` → str — Plain text: no markup, blocks separated by blank lines, list items with `- ` / `1. `, table cells joined by ` | `.
- `markdown.parse(text)` → list — The block nodes as maps `{ type, … }`: `heading` (level, id), `paragraph`, `list` (ordered, start) of `item` (checked), `codeBlock` (lang, text), `blockquote` (kind), `table` (align) of `row` (header) of `cell`, `html`, `rule`, `footnote` (label); inline: `text`, `code`, `emphasis`, `strong`, `strikethrough`, `link` (url, title), `image` (url, title, alt), `footnoteRef`, `break`. Containers have `children`.
- `markdown.headings(text)` → list — `{ level, text, id }` for every heading; `id` is a unique GitHub-style slug.
- `markdown.toc(text, { minLevel = 1, maxLevel = 6 })` → str — A table of contents: a nested Markdown list of links to the headings.
- `markdown.slug(text)` → str — GitHub-style anchor: `"Hello, World!"` → `hello-world`.
- `markdown.frontmatter(text)` → tuple · error — `[meta, body]`; `meta` is `{}` without front matter. Invalid YAML/TOML is an error value.

```fogu
import markdown from "fogu:markdown"
const src = "---\ntitle: Notes\n---\n# Intro\n\nSome *text* and a [link](https://fogu.dev).\n\n## Tasks\n\n- [x] parse\n- [ ] render\n"
const meta, body = markdown.frontmatter(src)?
print(meta.title)
print(markdown.toHtml(body, { headingIds: true }))
print(markdown.toc(src))
print(markdown.toText(src))
print(markdown.parse("Hi **there**")[0])
```

output:

```text
Notes
<h1 id="intro">Intro</h1>
<p>Some <em>text</em> and a <a href="https://fogu.dev">link</a>.</p>
<h2 id="tasks">Tasks</h2>
<ul>
<li><input disabled="" type="checkbox" checked=""/>
parse</li>
<li><input disabled="" type="checkbox"/>
render</li>
</ul>

- [Intro](#intro)
  - [Tasks](#tasks)
Intro

Some text and a link.

Tasks

- [x] parse
- [ ] render
{children: [{text: Hi , type: text}, {children: [{text: there, type: text}], type: strong}], type: paragraph}
```

## fogu:kv

```fogu
import kv from "fogu:kv"
```

An embedded key-value store in a single file (redb, ACID). Values are nil, bools, numbers, strs, buffers, durations, lists and maps (stored as JSON); they read back with their type.

- `kv.open(path)` → Store · error — Creates the file if needed.
- `store.set(key, value) · store.get(key)` → nil · value — `get` → nil when missing.
- `store.has(key) · store.delete(key)` → bool — `delete`: whether the key existed.
- `store.keys() · store.len() · store.clear()` → list · int · nil
- `store.path · store.close()` → str · nil

```fogu
import kv from "fogu:kv"
const db = kv.open("app.db")?
db.set("user:1", { name: "Ana", roles: ["admin"] })
db.set("visits", 41)
db.set("visits", db.get("visits") + 1)
print(db.get("user:1").name, db.get("visits"), db.has("nope"), db.keys(), db.len())
db.close()
```

output:

```text
Ana 42 false [user:1, visits] 2
```

## fogu:sql

```fogu
import sql from "fogu:sql"
```

SQLite, PostgreSQL and MySQL/MariaDB by URL: `sqlite://app.db`, `sqlite::memory:`, `postgres://user:pass@host/db`, `mysql://user:pass@host/db`. Parameters: `?` (SQLite/MySQL) or `$1` (PostgreSQL).

- `sql.open(url, { pool, connectTimeout = 10s })` → Database · error — `pool`: up to that many connections, so statements of different tasks run at the same time — 10 for a PostgreSQL/MySQL server, 1 for SQLite (one writer; an in-memory database is always one). A `BEGIN` given to `run`/`exec` opens the task's transaction like `begin()` (the task keeps one connection until `COMMIT`/`ROLLBACK`), and a session `SET`/`RESET` outside a transaction reaches every connection. A server that cannot be reached is an error at once (`cannot reach the database server at host:port`); an unknown option stops the program.
- `PostgreSQL types` — Parameters are sent as the type the server expects for each `$n`: a str fits a `uuid`, `date`, `timestamptz`, `numeric`, `inet`, enum or `text` column, a map or list a `json`/`jsonb` one, a list a `text[]`/`int[]` one, nil any. Results: `json`/`jsonb` → map or list; arrays → lists; `uuid`, `inet` → str; `date`, `timestamp`, `timestamptz` (UTC, `…Z`), `time`, `interval` → ISO 8601 str; `numeric` → exact str (`"12.500"`); `money` → int (minor units).
- `db.run(sql, params?)` → int · error — One statement with parameters; returns the affected rows (alias `execute`).
- `db.query(sql, params?)` → list · error — Rows as maps.
- `db.one(sql, params?)` → map · nil · error — The first row.
- `db.exec(sql)` → nil · error — Raw SQL without parameters — may hold several statements (migrations).
- `db.begin() · db.commit() · db.rollback()` → nil · error — Transactions. A transaction belongs to the task that began it, on a connection of its own: its statements run there, while the statements of other tasks use the rest of the pool (with `pool: 1` they wait for its commit or rollback). Each task may have one open; `db.run("BEGIN")` … `db.run("COMMIT")` does the same.
- `db.driver · db.url · db.pool · db.inTransaction · db.close()` — `inTransaction`: whether the calling task has one open.

```fogu
import sql from "fogu:sql"
const db = sql.open("sqlite::memory:")?
db.exec("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT, age INT)")?
const n = db.run("INSERT INTO users (name, age) VALUES (?, ?)", ["Ana", 30])?
db.run("INSERT INTO users (name, age) VALUES (?, ?)", ["Bob", 25])?
print("inserted:", n)
print(db.query("SELECT * FROM users WHERE age > ? ORDER BY name", [20])?)
print(db.one("SELECT COUNT(*) AS n FROM users")?.n, db.driver)
const _, err = db.query("SELECT * FROM nope")
print(err != nil)
```

output:

```text
inserted: 1
[{age: 30, id: 1, name: Ana}, {age: 25, id: 2, name: Bob}]
2 sqlite
true
```

## fogu:orm

```fogu
import { create_client } from "fogu:orm"
```

A Prisma-style ORM for SQLite, PostgreSQL and MySQL. Models are described in a map; `migrate: "auto"` creates tables (with foreign keys) and adds new columns. Each model is reached as `db. `. Relations load with one query per level. A query waits cooperatively: other tasks (HTTP requests, timers) go on meanwhile, and may call the same models.

### Client and schema

- `create_client({ schema, migrate, log, pool })` → Client · error — `schema: { provider, url, models }`; `log: true` prints every SQL statement; `pool`: connections, as in `sql.open` (10 for a server, 1 for SQLite).
- `field: { type, primary, autoincrement, required, unique, defaultValue }` — Types `Int BigInt String Bool Float DateTime Json`; defaults `"now"`, `"uuid"` or a value.
- `relation: { model, kind, foreignKey, references }` — `one-to-many`, `many-to-one`, `one-to-one`.
- `db.query(sql, params?) · db.execute(sql, params?)` → list · int — Raw SQL.
- `db.begin() · db.commit() · db.rollback() · db.migrate() · db.disconnect()` — A transaction is the calling task's, on its own connection; `createMany` runs in one (or in a savepoint of the open one).

### Model methods

`where`: `{ field: value }`, `{ field: { equals, not, in, notIn, lt, lte, gt, gte, contains, startsWith, endsWith, mode: "insensitive" } }`, `AND`/`OR`/`NOT`, and `nil` for IS NULL. `orderBy`: `{ field: "asc" | "desc" }` or a list of them.

- `create({ data, include, select })` → map — Missing required fields stop the program; a duplicate is an error value.
- `createMany({ data: [...] })` → { count }
- `findMany({ where, select, include, orderBy, take, skip })` → list
- `findFirst(opts) · findUnique(opts)` → map · nil
- `update({ where, data })` → map · error — `data` values may be `{ increment, decrement, multiply, divide, set }`.
- `updateMany({ where, data }) · deleteMany({ where })` → { count }
- `upsert({ where, create, update })` → map
- `delete({ where })` → map · error — The deleted record.
- `count({ where })` → int

```fogu
import { create_client } from "fogu:orm"

const db = create_client({
    schema: {
        provider: "sqlite",
        url: "sqlite::memory:",
        models: {
            User: {
                fields: {
                    id:    { type: "Int", primary: true, autoincrement: true },
                    email: { type: "String", required: true, unique: true },
                    role:  { type: "String", defaultValue: "user" },
                },
                relations: { posts: { model: "Post", kind: "one-to-many", foreignKey: "authorId" } }
            },
            Post: {
                fields: {
                    id:       { type: "Int", primary: true, autoincrement: true },
                    title:    { type: "String", required: true },
                    authorId: { type: "Int", required: true },
                },
                relations: { author: { model: "User", kind: "many-to-one", foreignKey: "authorId" } }
            }
        }
    },
    migrate: "auto",
})?

const ana = db.user.create({ data: { email: "ana@x.com" } })?
db.post.createMany({ data: [{ title: "Hello", authorId: ana.id }, { title: "Fogu", authorId: ana.id }] })?
print(ana)
const users = db.user.findMany({ include: { posts: { select: { title: true } } } })?
print(users[0].posts)
print(db.post.findFirst({ where: { title: { startsWith: "Fo" } }, include: { author: true } })?.author.email)
print(db.user.update({ where: { id: ana.id }, data: { role: "admin" } })?.role, db.post.count()?)
```

output:

```text
{email: ana@x.com, id: 1, role: user}
[{title: Hello}, {title: Fogu}]
ana@x.com
admin 2
```

## fogu:surrealkv

```fogu
import surrealkv from "fogu:surrealkv"
```

SurrealKV: an embedded, versioned LSM key-value store in a folder, with MVCC transactions (snapshot isolation, write conflicts as error values), the history of every key, checkpoints and encryption at rest (AES-256-GCM). Keys are strings, values any Fogu value (stored as JSON); times are ms since the epoch, like `time.now()`. Stores left open are flushed when the program exits.

- `surrealkv.open(dir, { versions, retention, sync, key, keyFile, vlog })` → SurrealKV · error — `versions` keeps every version (for `retention`, a duration; 0 = forever); `sync` waits for fsync on each commit; `key` (64 hex digits) or `keyFile` encrypt the store. A folder already open is an error.
- `db.get(key) · db.has(key) · db.set(key, value, { at })` → value · nil · bool — `at` writes a version for a past time (versioned stores).
- `db.delete(key) · db.purge(key) · db.deleteRange(start, end) · db.deletePrefix(prefix)` → nil · error — In a versioned store `delete` leaves a tombstone in the history; `purge` erases every version.
- `db.scan({ prefix, start, end, limit, reverse, keys })` → list — `[{ key, value }]` in key order (`end` excluded); `keys: true` → only the keys.
- `db.keys(prefix?) · db.count(prefix?)` → list · int
- `db.getAt(key, at) · db.history(key, { limit, deleted })` → value · list — Versioned stores. `history` → `[{ value, at, deleted }]`, newest first.
- `db.batch({ set: { key: value }, delete: [keys] })` → nil · error — One atomic commit.
- `db.begin({ readOnly }) → tx · tx.get/set/delete/scan/keys/count/getAt/history · tx.commit() · tx.rollback()` → Txn — Reads see a snapshot plus the transaction's own writes; `commit` → error value on a write conflict.
- `db.checkpoint(dir) · db.restore(dir) · db.flush() · db.path · db.closed · db.close()`

```fogu
import surrealkv from "fogu:surrealkv"
const db = surrealkv.open("shop.db", { versions: true })?
db.set("user:1", { name: "Ana" })?
db.set("user:2", { name: "Bia" })?
print(db.scan({ prefix: "user:" }))
db.set("price", 10, { at: 1000 })?
db.set("price", 12, { at: 2000 })?
print(db.getAt("price", 1500), db.get("price"), db.history("price").len())

const t1 = db.begin()
const t2 = db.begin()
t1.set("stock", 5)
t2.set("stock", 7)
t1.commit()?
const _, err = t2.commit()
print(err != nil, db.get("stock"))
db.close()
```

output:

```text
[{key: user:1, value: {name: Ana}}, {key: user:2, value: {name: Bia}}]
10 12 2
true 5
```

## fogu:redis

```fogu
import redis from "fogu:redis"
```

Redis, Valkey and KeyDB. **Every Redis command is a method** (`r.lpush(…)`, `r.xadd(…)`) or goes through `r.command("CMD", …)`; maps become `field value` pairs. Redis errors (`WRONGTYPE`, `NOAUTH`) are error values.

- `redis.connect(url | { host, port, username, password, db, tls, timeout, name })` → Redis · error — `redis://[user:pass@]host[:port][/db]`, `rediss://` for TLS, default `$REDIS_URL`.
- `r.set(key, value, { ex, px, exat, nx, xx, keepTtl, get })` → bool · value — `false` when `nx`/`xx` prevented it.
- `r.get(key) · r.del(keys) · r.incr(key) · r.expire(key, s) · r.ttl(key)`
- `r.hset(key, map) · r.hget(key, f) · r.hgetall(key)` → int · str · map
- `r.zrange(key, start, stop, { withScores, rev, byScore })` → list — With scores: `[{ member, score }]`.
- `r.setJson(key, value, opts?) · r.getJson(key)` → bool · value — JSON values.
- `r.pipeline([[cmd, …args], …])` → list — One round trip; a failed command is an error value in its place.
- `r.transaction([...])` → list · error — `MULTI … EXEC`.
- `r.subscribe(...channels) · r.psubscribe(...patterns)` → Subscription — Its own connection: `next(timeout?)` → `{ channel, message, pattern? }`, `tryNext()`, `close()`.
- `r.publish(channel, message)` → int — Receivers.
- `r.close()` → nil

```fogu
import redis from "fogu:redis"
const r = redis.connect("redis://127.0.0.1:6379/3")?
print(r.set("name", "Ana", { ex: 60 })?, r.get("name")?, r.ttl("name")?)
print(r.set("name", "x", { nx: true })?)              // exists: not set
r.hset("user:1", { name: "Ana", age: 30 })?
print(r.hgetall("user:1")?)
r.zadd("rank", [10, "ana", 25, "bob"])?
print(r.zrange("rank", 0, -1, { withScores: true, rev: true })?)
print(r.pipeline([["INCR", "n"], ["INCR", "n"], ["GET", "n"]])?)
const sub = r.subscribe("news")?
r.publish("news", "hello")?
print(sub.next(1s)?)
```

output (with a Redis server):

```text
true Ana 60
false
{age: 30, name: Ana}
[{member: bob, score: 25.0}, {member: ana, score: 10.0}]
[1, 2, 2]
{channel: news, message: hello}
```

## fogu:s3

```fogu
import s3 from "fogu:s3"
```

AWS S3 and compatible storage (MinIO, Cloudflare R2, Backblaze B2, DigitalOcean Spaces, Wasabi) with AWS Signature V4. Credentials default to `$AWS_ACCESS_KEY_ID`, `$AWS_SECRET_ACCESS_KEY`, `$AWS_REGION`, `$AWS_ENDPOINT_URL`.

Every method also takes `{ bucket }` in its options.

- `s3.connect({ endpoint, region, accessKey, secretKey, sessionToken, bucket, pathStyle, timeout })` → S3 — Path-style URLs when an `endpoint` is given.
- `store.put(key, body, { contentType, metadata, cacheControl, acl })` → { etag } · error — `body`: str, a buffer or list of bytes (stored as those bytes), or any other value (JSON).
- `store.upload(path, key?, { partSize = 16mb, … })` → { etag, parts? } · error — A local file. Bigger than `partSize` (at least 5mb), it goes as a multipart upload, one part in memory at a time; a failure aborts the upload.
- `store.get(key, { range }) · store.getBytes(key, { range }) · store.download(key, path, { range })` → str · buffer · nil — `range`: `[start, end]` (inclusive), `[start]`, `[-lastBytes]` or `"bytes=…"`. `download` writes the body to the file as it arrives.
- `store.createMultipartUpload(key, opts) · uploadPart(key, uploadId, n, body) · completeMultipartUpload(key, uploadId, parts) · abortMultipartUpload(key, uploadId)` → str · { partNumber, etag } · { etag } — Multipart uploads step by step: a resumable upload keeps the parts done; a browser can PUT each part to `presign(key, { method: "PUT", uploadId, partNumber })`.
- `store.head(key) · store.exists(key)` → map · nil · bool — `{ size, etag, contentType, lastModified, metadata }`.
- `store.list(prefix?, { delimiter, max })` → list — `{ key, size, etag, lastModified }`; folders `{ key, dir: true }`.
- `store.copy(from, to, { fromBucket }) · store.delete(key | keys)`
- `store.presign(key, { method = "GET", expires = 1h, contentType, uploadId, partNumber })` → str — A temporary URL that needs no credentials. With `contentType` the type is signed: a PUT must send exactly it.
- `store.presignPost(key | { keyPrefix }, { expires = 1h, maxSize, minSize, contentType, contentTypePrefix })` → { url, fields } — A browser form upload (POST policy): S3 itself refuses a file over `maxSize`, of another type or under another key. Post the `fields`, then `file`.
- `store.url(key) · store.withBucket(name)` → str · S3
- `store.createBucket(name?) · store.deleteBucket(name?) · store.listBuckets()`

```fogu
import s3 from "fogu:s3"
const store = s3.connect({ endpoint: "http://127.0.0.1:9000", accessKey: "fogu", secretKey: "secret", bucket: "docs" })?
store.put("notes/hello.txt", "Olá, S3!", { metadata: { author: "ana" } })?
print(store.get("notes/hello.txt")?)
print(store.head("notes/hello.txt")?.metadata, store.exists("nope")?)
print(store.list("notes/")?.map((o) => o.key))
print(store.presign("notes/hello.txt", { expires: 15m }).contains("X-Amz-Signature="))
```

output (with an S3 server):

```text
Olá, S3!
{author: ana}
false
[notes/hello.txt]
true
```

## fogu:scylla

```fogu
import scylla from "fogu:scylla"
```

The ScyllaDB client: one module, `fogu:scylla`, that connects to a ScyllaDB cluster (and to anything that speaks CQL, such as Apache Cassandra) — a client only, not a database. Statements with parameters are prepared once and cached; parameters are converted to the column types (collections, UDTs, uuid, timestamp…). Connecting, preparing and every statement run off the interpreter thread: other tasks go on meanwhile.

- `scylla.connect("host:port" | { hosts, keyspace, user, password, singleNode, addressMap })` → Scylla · error — `addressMap` translates addresses of nodes behind Docker/NAT.
- `db.execute(cql, params?)` → nil · error
- `db.query(cql, params?)` → list · error — Rows as maps.
- `db.one(cql, params?)` → map · nil · error
- `db.use(keyspace) · db.close()`

```fogu
import scylla from "fogu:scylla"
const db = scylla.connect({ hosts: ["127.0.0.1:9042"] })?
db.execute("CREATE KEYSPACE IF NOT EXISTS shop WITH replication = {'class': 'SimpleStrategy', 'replication_factor': 1}")?
db.use("shop")?
db.execute("CREATE TABLE IF NOT EXISTS users (id int PRIMARY KEY, name text, tags set<text>)")?
db.execute("INSERT INTO users (id, name, tags) VALUES (?, ?, ?)", [1, "Ana", ["admin"]])?
print(db.one("SELECT * FROM users WHERE id = ?", [1])?)
```

output (with a ScyllaDB server):

```text
{id: 1, name: Ana, tags: [admin]}
```

## fogu:surrealdb

```fogu
import surrealdb from "fogu:surrealdb"
```

A SurrealDB client written on the runtime's networking (no SurrealDB crate): its JSON-RPC protocol over WebSocket (`ws://`, `wss://`: a session, live queries) or HTTP (`http://`, `https://`: `POST /rpc`, the session kept by the client). Tested with SurrealDB 3.3. Record ids are strings (`"person:ana"`); dates come back as ISO strings.

- `surrealdb.connect(url?, { namespace, database, user, pass, auth, token, define, timeout = 10s })` → SurrealDB · error — Default `$SURREAL_URL` or `ws://127.0.0.1:8000` (`/rpc` is added); also `$SURREAL_NS $SURREAL_DB $SURREAL_USER $SURREAL_PASS`. `user`/`pass` sign in as a root user; `auth` is passed to `signin` as it is (`{ ns, db, ac, … }` for other levels and record access). `define: true` creates the namespace and database if needed (SurrealDB 3).
- `db.query(sql, vars?) · db.queryRaw(sql, vars?)` → list · error — One value per statement; a failed statement is an error value (`statement 2: …`). `queryRaw` keeps `{ status, result, time }`.
- `db.select(thing) · create(thing, data?) · insert(table, data) · insertRelation(table, data) · update(thing, data?) · upsert(thing, data?) · merge(thing, data) · patch(thing, ops, diff?) · delete(thing)` → value · error — `thing`: a table (`"person"`) or a record (`"person:ana"`).
- `db.relate(from, relation, to, data?) · db.run(fn, args?)` → value · error — `run("fn::total", [1, 2])` or a built-in (`"string::uppercase"`).
- `db.live(table, { diff }) → live · db.listen(id) · live.next(timeout?) · live.tryNext() · live.kill() · live.id · live.done` → Live — WebSocket only. Events `{ action: CREATE | UPDATE | DELETE | KILLED, record, result }`, one at a time; `nil` after the timeout. `listen` follows a `LIVE SELECT` run with `query`.
- `db.use(ns, db) · signin(params) · signup(params) · authenticate(token) · invalidate() · set(name, value) · unset(name)` — `signin`/`signup` return the token and use it from then on; `set` defines a `$name` session variable.
- `db.info() · db.version() · db.ping() · db.close() · db.url · db.transport · db.namespace · db.database · db.token · db.closed`

```fogu
import surrealdb from "fogu:surrealdb"
const db = surrealdb.connect("ws://127.0.0.1:8000", { namespace: "shop", database: "main", user: "root", pass: "root", define: true })?
db.create("person:ana", { name: "Ana", age: 30 })?
db.insert("person", [{ id: "bia", name: "Bia", age: 17 }, { id: "caio", name: "Caio", age: 41 }])?
const results = db.query("SELECT name FROM person WHERE age >= $min ORDER BY name; RETURN count(SELECT * FROM person)", { min: 18 })?
print(results[0], results[1])
const live = db.live("person")?
db.merge("person:bia", { age: 18 })?
const ev = live.next(2s)?
print(ev.action, ev.record, ev.result.age)
```

output (with a SurrealDB server):

```text
[{name: Ana}, {name: Caio}] 3
UPDATE person:bia 18
```

## fogu:etcd

```fogu
import etcd from "fogu:etcd"
```

etcd v3 over gRPC (the official protos, no code generation): keys, ranges by prefix, leases, transactions, watches and cluster status. Calls go to every endpoint in turn; with `user` the token is renewed when it expires.

- `etcd.defaultEndpoints()` → list — The endpoints `connect()` uses without arguments (`$ETCDCTL_ENDPOINTS` or `http://127.0.0.1:2379`).
- `etcd.connect(url? | { endpoints, user, password, tls, timeout = 15s, connectTimeout = 5s })` → Etcd · error — Default `$ETCDCTL_ENDPOINTS` or `http://127.0.0.1:2379`; `user` may be `"name:pass"` (also `$ETCDCTL_USER`/`$ETCDCTL_PASSWORD`).
- `db.get(key, { prefix, rangeEnd, limit, revision, keysOnly, countOnly, serializable, sort, sortTarget })` → { kvs, count, more, revision } — `kvs`: `[{ key, value, version, createRevision, modRevision, lease }]`.
- `db.put(key, value, { lease, prevKv, ignoreValue, ignoreLease }) · db.delete(key, { prefix, rangeEnd, prevKv })` → { revision, prevKv } · { deleted, prevKvs }
- `db.grant(ttl) · db.revoke(id) · db.ttl(id) · db.keepAlive(id)` → { id, ttl } · … · Stream — `keepAlive` refreshes the lease until `close()`; `next(timeout?)` gives `{ id, ttl }`.
- `db.txn({ compare: [{ key, op, field, value }], success: [ops], failure: [ops] })` → { succeeded, responses, revision } — `field`: `value version createRevision modRevision lease`; ops `{ type: put | get | delete, key, … }`.
- `db.watch(key, { prefix, rangeEnd, prevKv, revision, progressNotify })` → Watch — `w.next(timeout?)` → `{ type: put | delete, kv, prevKv }`, one event at a time · `w.close()`.
- `db.status() · db.memberList() · db.compact(revision) · db.endpoints · db.close()`

```fogu
import etcd from "fogu:etcd"
const db = etcd.connect("http://127.0.0.1:2379")?
db.put("/app/a", "1")?
db.put("/app/b", "2")?
print(db.get("/app/", { prefix: true })?.count)
const w = db.watch("/app/", { prefix: true })?
db.put("/app/a", "3")?
const ev = w.next(2s)?
print(ev.type, ev.kv.key, ev.kv.value)
w.close()
print(db.delete("/app/", { prefix: true })?.deleted)
```

output (with an etcd server):

```text
2
put /app/a 3
2
```

## fogu:http

```fogu
import http from "fogu:http"
```

An HTTP server — one handler for every request, or a map of routes, WebSocket callbacks and HTML pages — and an HTTP client. For middleware, folders of static files, uploads and SSE use [fogu:web](#foguweb).

### Client

- `http.get(url, opts?) · http.delete(url, opts?) · http.head(url, opts?)` → Response · error — Network failures are error values; HTTP 4xx/5xx are normal responses (`res.ok` is false).
- `http.post(url, body?, opts?) · http.put(…) · http.patch(…)` → Response · error — `body`: a str (text/plain), a map or list (JSON), bytes (octet-stream).
- `http.request({ method, url, ...opts })` → Response · error
- `opts: { headers, query, json, form, multipart | formData, protobuf, body, timeout, redirects = true, basicAuth: [user, pass], bearer, cookies, ca, insecure, cert, key }` — `cookies: { name: value }` goes in the `Cookie` header; `cert`/`key`: a client certificate for servers that ask for one (mTLS; PEM text or paths, the key PKCS#8). `ca`: a PEM certificate (or its path) trusted for HTTPS, e.g. a self-signed one; `insecure: true` accepts any certificate (development only). `form`: urlencoded fields. `multipart` (or `formData`): a map of fields — text values, `http.file(path)` (streamed from disk), `{ data, filename, type }` bytes, or a list (a repeated field). Map keys are sent in alphabetical order. `protobuf: { schema, message, value }`: the message encoded with a [fogu:protobuf](#foguprotobuf) schema (`application/x-protobuf`).
- `http.file(path, { filename, type })` → HttpFile · error — A file to upload; the type comes from the extension.
- `http.client({ baseUrl, cookies = true, headers, bearer, basicAuth, timeout, ca, insecure, cert, key, redirects })` → HttpClient — A session: `get post put patch delete head request` as in `http`, paths relative to `baseUrl`, the options as defaults (`headers`, `query`, `cookies` merge key by key), one connection pool, and a cookie jar — the cookies servers set are kept per domain and path (with `Max-Age`, `Expires`, `Secure`) and sent back where they apply, also across the redirects it follows; credentials are not sent to another host. `c.cookies` (a map), `c.cookie(name)`, `c.setCookie(name, value, { url })`, `c.clearCookies()`; `cookies: false` keeps none, a map starts with those.
- `http.download(url, path, opts?)` → int · error — Streams the body to a file; returns the bytes written (non-2xx is an error).
- `http.stream(url, { method, body, headers, lines, … })` → HttpStream · error — The response with its body read a piece at a time (a stream of [fogu:fs](#fogufs): `read readLine readAll readText pipe close`, `for chunk in s`), and `s.status · s.ok · s.headers · s.url`. Any status is a stream; a network failure is an error value. `lines: true`: `for` gives lines.
- `res.status · res.ok · res.url · res.headers · res.body · res.version` — `headers`: the first value of each (lower case). `version`: `"HTTP/2"` when an HTTPS server agreed to it (offered by ALPN), else `"HTTP/1.1"`.
- `res.json() · res.bytes() · res.protobuf(schema, message) · res.header(name) · res.cookies()` — `bytes()`: the body as a [buffer](#values); `protobuf`: the body decoded as that message; `header` joins repeated values.

### Server

- `http.serve(port | "ip:port", fn(req), { tls: { cert, key }, quiet, reusePort, maxBody, maxHeaderBytes, headerTimeout, readTimeout, handlerTimeout, bodyToDisk, maxDiskBody, bodyDir }?)` → Server · error — Returns the `Server`: `server.close()` stops new connections (requests in progress are answered), frees the port, and lets the program end when nothing else keeps it running; fields `port address closed`. `bodyToDisk: "1mb"`: a request body bigger than that is written to a temporary file as it arrives (memory stays at that size; a 200 MB upload kept the server at 26 MB), up to `maxDiskBody` (2 GB by default, 413 beyond it), in `bodyDir` (the system's temporary folder). Read it with `req.stream()`, `req.save(path)` or `req.form({ toDisk })`; `req.body` still works but reads the file into memory. The file goes with the request unless saved. `tls` serves HTTPS (see [fogu:tls](#fogutls)). `reusePort: true` lets several servers share the port: one per `sync.Worker` serves on several cores (the kernel spreads the connections). On Linux a plain HTTP server runs on the interpreter's own thread, one `fg` task per connection. The handler returns a response (`http.text/json/html/bytes`), a str (text), a buffer (bytes, `application/octet-stream`), any other value (JSON), nil (404) or an `error` (logged; the client gets a 500). Limits (defaults): `maxBody` (10 MB, 413), `maxHeaderBytes` (64 KB for the request line and headers, 431), `headerTimeout` (30s to send the headers; also closes idle keep-alive connections), `readTimeout` (60s for the body, 408), `handlerTimeout` (60s for the program's answer, 504; `0` = none). The request path is made canonical once, before static files, middlewares and routes see it: decoded once (`+` stays `+`), repeated slashes collapsed, `.`/`..` resolved; an encoded `/` or `\`, a raw `\`, a control character or a `..` above the root is a 400. A Rust panic in a handler answers that request with a 500 and the server goes on. Several servers may run in one program. Requests are answered as soon as they arrive while the program is alive — waiting in `Fogu.signal.wait()`, `time.delay`, on a channel… — and each handler runs in its own task, so one that waits does not hold the others. The address is an int port (on 127.0.0.1) or `"0.0.0.0:8080"`, `"[::1]:8080"`, `":8080"`. `maxBody` (10 MB, 413 beyond it) and `maxHeaderBytes` are a number of bytes or a size written out: `"512kb"`, `"10mb"`, `"1gb"`.
- `req.method · req.path · req.query · req.headers · req.body · req.version` — `query` is the raw query string. `version`: `"HTTP/2"` or `"HTTP/1.1"`. With `tls` the server offers HTTP/2 then HTTP/1.1 by ALPN (`tls.alpn` changes it); plain HTTP is HTTP/1.1. Over HTTP/2, `headers.host` is the request's authority.
- `req.cookies · req.signedCookies(secret) · http.cookie(name, value, opts)` → map · str — The request's cookies (values decoded); `signedCookies` keeps only those signed with `secret` (see `web.setCookie`). `http.cookie` makes a `Set-Cookie` line; several go out as a list: `headers: { "set-cookie": [a, b] }`.
- `req.header(name) · req.json() · req.form({ toDisk }) · req.bytes() · req.protobuf(schema, message)` — `form()`: urlencoded and multipart bodies. `form({ toDisk: dir })` — and any body that went to disk — reads a multipart body in 64 KiB blocks and writes each file part into `dir` as it is read (an `UploadedFile` with `path`; `save` moves it); text fields stay in memory (1 MiB each).
- `req.stream({ lines }) · req.save(path) · req.size · req.spooled · req.bodyPath` → ReadStream · str — The body as a stream (`for chunk in req.stream()`, `read`, `pipe`), or into a file (a body on disk is moved there). `spooled`: whether it went to disk (`bodyToDisk`).
- `http.text(body, opts?) · http.json(value, opts?) · http.html(body, opts?) · http.bytes(buffer, opts?)` → Response — `opts: { status, headers }`; `bytes` also takes `type` (the content type, `application/octet-stream` by default) and sends the bytes as they are. `text(buffer)` sends the buffer's bytes as the text (so does `web.text`).

```fogu
import http from "fogu:http"

http.serve(8080, (req) => {
    if req.path == "/hello" {
        return http.json({ hello: "world", method: req.method })
    }
    return http.text("not found", { status: 404 })
})
Fogu.signal.wait()    // serves requests until Ctrl+C / SIGTERM
```

```fogu
import http from "fogu:http"
const r = http.get("http://127.0.0.1:8080/hello")?
print(r.status, r.headers["content-type"], r.json())
print(http.get("http://127.0.0.1:8080/nope")?.status)
const _, err = http.get("http://127.0.0.1:1/")
print(err != nil)
```

output:

```text
200 application/json {hello: world, method: GET}
404
true
```

Forms, file uploads, headers and downloads (here against a [fogu:web](#foguweb) app in the same program):

```fogu
import http from "fogu:http"
import web from "fogu:web"
import fs from "fogu:fs"

fs.writeText("report.txt", "hello file\n")?
const app = web.app()
app.post("/echo", (ctx) => ({ type: ctx.headers["content-type"].split(";")[0], body: ctx.body }))
app.post("/upload", (ctx) => {
    const f = ctx.req.form()?
    return { title: f.title, tags: f.tags, file: f.file.filename, text: f.file.text(), avatar: f.avatar.bytes().len() }
})
app.listen(18471, { quiet: true })

let done = false
fg fn() {
    const base = "http://127.0.0.1:18471"
    print(http.post(base + "/echo", { name: "Ana" }, { query: { page: 2 } })?.json())
    print(http.post(base + "/echo", nil, { form: { user: "ana", pass: "a b&c" } })?.json())
    const up = http.post(base + "/upload", nil, { multipart: {
        title: "report", tags: ["a", "b"],
        file: http.file("report.txt"),
        avatar: { data: [1, 2, 3, 4], filename: "a.png" },
    } })?
    print(up.ok, up.json())
    done = true
}()
while !done { Fogu.sleep(10ms) }
```

output:

```text
{body: {"name":"Ana"}, type: application/json}
{body: pass=a+b%26c&user=ana, type: application/x-www-form-urlencoded}
true {avatar: 4, file: report.txt, tags: [a, b], text: hello file
, title: report}
```

### Routes, WebSockets and pages in one map

- `http.serve({ port = 3000, host = "127.0.0.1", routes, fetch, websocket, error, development, … })` → Server · error — The other options are those of `serve(port, handler, options)`. `port: 0` takes a free one (`server.port`). Since 0.8.12.
- `routes: { "/path": answer }` — `answer`: a handler `(req) => …` or `(req, server) => …`; a response or any other value, sent as a handler's result is; `{ GET: …, POST: … }` by method (405 with `Allow` for the others); or an imported HTML page. `/users/:id` gives `req.params.id`, `*` matches the rest. The most exact path wins, whatever the order: `/users/me`, then `/users/:id`, then `/users/*`.
- `fetch: (req, server) => response` — What no route answers. Without it: 404.
- `error: (err) => response` — When a handler fails or returns an `error` (also written to the log). Without it: a 500 `internal error`.
- `server.upgrade(req, { data })` → bool — Makes the request a WebSocket, if it asks for one: return after a `true`. `data` is what the callbacks find in `ws.data`.
- `websocket: { open(ws), message(ws, data), close(ws, code, reason), protocols }` — `data` is a str, or a buffer for a binary message. The callbacks of one connection run one at a time, in order; one that fails is logged and the connection goes on. Code 1006: the connection was cut.
- `ws.send(data) · ws.close(code, reason) · ws.ping() · ws.data · ws.open · ws.remote` — As a [WebSocket](#foguwebsocket)'s.
- `ws.subscribe(topic) · ws.unsubscribe(topic) · ws.isSubscribed(topic) · ws.topics` — A topic exists while someone is subscribed; a connection that ends leaves its topics.
- `ws.publish(topic, data) · server.publish(topic, data)` → int — To everyone subscribed but `ws` · to everyone; returns to how many. The topics are the server's own: with a server per `sync.Worker` each has its own.
- `server.subscriberCount(topic)` → int
- `import page from "./index.html"` → str — As a route, the page is served with the files it names (`src`, `href`, and those its styles and scripts name with `url()`, `@import`, `import`): nothing else of its folder. They are sent as they are: Fogu does not bundle, and refuses a page that loads `.ts`, `.tsx` or `.jsx` (build it first, and load the result or use `app.static`).
- `development: true | { hmr, console }` — Both on by default. `hmr`: a saved stylesheet is replaced in the open page, any other file reloads it (a script's state is not kept: it is not module-by-module replacement). `console`: the page's `console.*` and uncaught errors print in this terminal. Not for a public server.

```fogu
import http from "fogu:http"
import websocket from "fogu:websocket"

const server = http.serve({
    port: 0,
    quiet: true,
    routes: {
        "/": http.text("Welcome to Fogu"),
        "/api/users/:id": (req) => http.json({ id: req.params.id }),
        "/api/posts": {
            GET: () => ["first"],
            POST: (req) => http.json(req.json()?, { status: 201 }),
        },
    },
    fetch: (req, server) => {
        if server.upgrade(req, { data: { room: "lobby" } }) { return }
        return http.text("Expected a WebSocket", { status: 400 })
    },
    websocket: {
        open: (ws) => {
            ws.subscribe(ws.data.room)
            ws.send("welcome")
        },
        message: (ws, message) => { ws.publish(ws.data.room, message) },
    },
})?

const base = "http://127.0.0.1:" + str(server.port)
print(http.get(base + "/")?.body)
print(http.get(base + "/api/users/42")?.json())
print(http.post(base + "/api/posts", { title: "new" })?.status, http.delete(base + "/api/posts")?.status)
print(http.get(base + "/chat")?.status)

const ana = websocket.connect("ws://127.0.0.1:" + str(server.port) + "/chat")?
const rui = websocket.connect("ws://127.0.0.1:" + str(server.port) + "/chat")?
print(ana.next(2s)?.data, rui.next(2s)?.data)
ana.send("hello, room")
print("rui got:", rui.next(2s)?.data)
server.close()
```

output:

```text
Welcome to Fogu
{id: 42}
201 405
400
welcome welcome
rui got: hello, room
```

A page, its styles and its scripts, shown again as they are saved:

```fogu
import http from "fogu:http"
import homepage from "./index.html"
import dashboard from "./dashboard.html"

http.serve({
    routes: {
        "/": homepage,
        "/dashboard": dashboard,
        "/api/health": () => http.json({ ok: true }),
    },
    development: {
        hmr: true,      // saved files show in the open page
        console: true,  // the browser's console prints in this terminal
    },
})?
Fogu.signal.wait()
```

## fogu:web

```fogu
import web from "fogu:web"
```

A web framework: routes with parameters, middleware, static files and SPA builds, uploads, downloads, Server-Sent Events and WebSocket — on one port. Requests are served as soon as they arrive while the program waits (`Fogu.signal.wait()`, `time.delay`, a channel), each in its own task: a handler that waits on a query or an HTTP call does not hold the others.

### App

- `web.app()` → App — Methods return the app, so calls can be chained.
- `app.get/post/put/patch/delete/head/options/all(path, ...middlewares, handler)` → App — `/users/:id` parameters, `*` wildcard. A path that has routes, but none for the request's method, answers 405 with `Allow`; 404 is for a path no route matches.
- `app.route(method, path, ...middlewares, handler) · app.route({ method = "GET", path, handler, use }) · app.route({ "/path": handler, "/other": { GET: …, POST: … } })` → App — The method as a value: any name, `"all"`, or (in the object) a list of them. `use`: a middleware or a list. In the map, a path with a handler alone answers every method. Since 0.8.12.
- `app.use(fn) · app.use(prefix, fn)` → App — Middleware for every request, or under a path prefix.
- `web.router() · app.use(prefix, router) · app.use(router)` → Router · App — Routes of a file of their own: a router has the app's `get … all`, `route`, `ws`, `use` and `routes`, and is served once mounted, under the prefix. What is added to it later is served too; a router can be mounted in another, or in several apps. Its middlewares run for the paths under the prefix (a prefix with `:param` takes only a router without them). Since 0.8.12.
- `router.get/post/put/patch/delete/head/options/all(path, ...middlewares, handler) · router.route(method, path, ...middlewares, handler) · router.ws(path, ...middlewares, handler) · router.use(fn) · router.use(prefix, fn)` → Router — As the app's.
- `router.routes()` → list
- `app.after((ctx, res) => …)` → App — After the handler; returning a value replaces the response.
- `app.onError((ctx, err) => response)` → App — For runtime errors and returned `error` values (default: a 500 `internal error`; the message goes to the log, never to the client).
- `app.static(dir) · app.static(prefix, dir, { spa, index, maxAge, dotfiles })` → App — Files served by the server thread: ETag/304, `Cache-Control`; a file under the prefix of an `app.use` middleware is served only after the middlewares let the request through; `spa: true` serves `index.html` for unknown HTML routes (React, Vue, Svelte builds).
- `app.ws(path, ...middlewares, (ws, ctx) => …, { protocols })` → App — WebSocket routes; the handler runs in its own task with a [WebSocket](#foguwebsocket) on the upgraded HTTP connection.
- `app.set(key, value) · app.store` → App · map — Shared state (`ctx.store`).
- `app.listen(port | "ip:port", { host = "127.0.0.1", maxBody = "10mb", maxHeaderBytes, headerTimeout, readTimeout, handlerTimeout, quiet, reusePort, bodyToDisk, maxDiskBody, bodyDir, tls: { cert, key } })` → Server · error — Returns the `Server`: `server.close()` stops new connections (requests in progress are answered), frees the port, and lets the program end when nothing else keeps it running; fields `port address closed`. Limits, `reusePort`, bodies on disk and the canonical path as in `http.serve`; an unknown option stops the program. `tls` serves HTTPS: PEM text or file paths (`tls.selfSigned(["localhost"])` for development; options as `tls.listen`). `app.listen("0.0.0.0:3000")` (or `host: "0.0.0.0"`) accepts other machines; IPv6 as `"[::1]:3000"`. A host in the string wins over `host`.
- `app.handler()` → fn — Calls the app without a network (tests): `h({ method, path, headers, body })` → Response.
- `app.routes()` → list

### Context and responses

- `ctx.method · ctx.path · ctx.params · ctx.query · ctx.headers · ctx.body` — `query` is a map (a parameter sent twice keeps its last value: see `web.queryAll`); header names are lower case, and a header sent twice keeps every value, joined with `, ` (`cookie` with `; `), as RFC 9110 says.
- `web.queryAll(ctx | queryString)` → map — Every value of every query parameter, in order: `{ client_id: ["a", "b"] }`. For a protocol that must refuse a parameter sent twice (OAuth 2.0, OIDC).
- `ctx.req.json() · ctx.req.form() · ctx.req.bytes() · ctx.req.version` — `form()`: fields as str (a field sent twice: a list), files as `UploadedFile`. An error value when the body is not `application/x-www-form-urlencoded` or `multipart/form-data`, has an invalid percent-encoding (`%zz`) or is not UTF-8 once decoded.
- `ctx.set.status · ctx.set.headers` — Adjust the final response from middleware or handlers.
- `ctx.store` → map — The app's shared map.
- `handler result` — A str (text or HTML), any value (JSON), a response, or nil (204).
- `web.setCookie(ctx, name, value, { path = "/", domain, maxAge, expires, secure, httpOnly = true, sameSite = "Lax", partitioned, secret }) · web.clearCookie(ctx, name, opts) · web.cookies(ctx, { secret }) · web.cookie(name, value, opts)` → nil · map · str — Cookies on the answer (several cookies, several `Set-Cookie` lines) and from the request. `secret` signs the value (HMAC-SHA256 over the name and the value): `web.cookies(ctx, { secret })` returns only the cookies whose signature holds, unsigned — a session id the client cannot forge. `sameSite: "None"` sets `Secure`, as browsers require. Values are percent-encoded.
- `web.json/text/html(body, { status, headers }) · web.bytes(buffer, { status, headers, type })` → Response — A handler may also return a buffer (sent as `application/octet-stream`). With `bodyToDisk` on `app.listen`, a body that went to disk is empty in `ctx.body`: read it with `ctx.req.stream()`, `ctx.req.save(path)` or `ctx.req.form({ toDisk })`.
- `web.redirect(url, status = 302)` → Response
- `web.file(path, { root, dotfiles, download, contentType, status })` → Response · error — Sent by the server thread, a chunk at a time (binary safe; a large file does not have to fit in memory). A path with `..` is refused. A name that comes from the request (a query, a header, a body) goes with `root`: `web.file(ctx.query.f, { root: "www" })` never leaves that folder (`..`, drive letters and symbolic links out of it are an error; dotfiles are hidden unless `dotfiles: true`). Answers `Range` requests (206, `Accept-Ranges`, `ETag`, `Last-Modified`): downloads resume and media can seek. `download: true` uses the file's name, `download: "name"` another (non-ASCII names as RFC 6266 `filename*`).
- `web.stream({ status, headers, contentType, highWaterMark })` → ResponseStream — Return it from the handler and write the body a piece at a time from a task: `s.write(data)` · `s.writeLine(data)` → bytes · error, `s.end(data?)` / `s.close()`. Backpressure: `write` waits while more than `highWaterMark` bytes (1 MiB) are queued for a slow client. A readable (`fs.createReadStream`, `http.stream`) returned from a handler, or `pipe`d into the stream, is sent the same way.
- `web.sse({ retry, headers })` → SseStream — Return it from the handler; `send(data, { event, id })`, `comment(text)`, `close()`, field `open`.
- `web.cors({ origin, methods, headers, credentials, maxAge })` → middleware — Answers preflight requests, also as a route's own middleware. `credentials: true` needs the origins listed (`origin: ["https://app.example"]`): with `*` the program stops when the middleware is made, and an origin that is not on the list gets no CORS header.
- `web.logger()` → middleware — `GET /path 200 0.4ms`.
- `UploadedFile: filename, contentType, size, text(), bytes(), json(), save(path)` — `save("uploads/")` keeps a sanitized file name (no folders, no leading dot, no trailing dot or space, no Windows device name). A path written out (`save("uploads/" + name)`) is the program's own: it is refused when it has a `..`, but its name is not sanitized — never build it from `filename`.

```fogu
import web from "fogu:web"
import fs from "fogu:fs"
import time from "fogu:time"

const app = web.app()
app.use(web.logger())
app.use("/api", (ctx) => {
    if ctx.headers["x-key"] != "secret" { return web.json({ error: "forbidden" }, { status: 403 }) }
})
app.get("/api/users/:id", (ctx) => ({ id: ctx.params.id, page: ctx.query.page ?? "1" }))
app.post("/api/upload", (ctx) => {
    const form = ctx.req.form()?
    return { saved: form.file.save("uploads/")?, size: form.file.size }
})
app.get("/events", (ctx) => {
    const stream = web.sse()
    fg fn() {
        for i in 1..4 { stream.send({ n: i }, { event: "tick" }); time.delay(1s) }
        stream.close()
    }()
    return stream
})
// a large body, written a piece at a time (write waits for a slow client)
app.get("/export.csv", (ctx) => {
    const out = web.stream({ contentType: "text/csv" })
    fg fn() {
        for i in 0..1000000 { out.writeLine(`${i},${i * i}`)? }
        out.end()
    }()
    return out
})
// a file as a stream: constant memory, whatever its size
app.get("/logs", (ctx) => fs.createReadStream("app.log")?)
app.ws("/chat", (ws, ctx) => {
    while true {
        const m = ws.next()?
        if m == nil { break }
        ws.send(`echo: ${m.data}`)
    }
})
app.static("/", "dist", { spa: true, maxAge: 1d })
app.listen(3000)?
Fogu.signal.wait()    // serves requests until Ctrl+C / SIGTERM
```

Routes in a file of their own, with `router()`:

```fogu
import { app, router } from "fogu:web"

// visits.fg would end with: export { visits }, and main.fg import it
const visits = router()
visits.get("/", (ctx) => ["Ana", "Rui"])
visits.get("/:id", (ctx) => "visit " + ctx.params.id)

const server = app()
server.use("/visits", visits)
server.route("GET", "/health", (ctx) => "ok")
server.route({ method: ["PUT", "PATCH"], path: "/visits/:id", handler: (ctx) => ctx.method + " " + ctx.params.id })

const h = server.handler()
for path in ["/visits", "/visits/7", "/health"] { print(path, h({ method: "GET", path: path }).body) }
print(h({ method: "PUT", path: "/visits/7" }).body)
print(server.routes())
```

output:

```text
/visits ["Ana","Rui"]
/visits/7 visit 7
/health ok
PUT 7
[GET /visits, GET /visits/:id, GET /health, PUT /visits/:id, PATCH /visits/:id]
```

Without a network, through `app.handler()`:

```fogu
import web from "fogu:web"
const app = web.app()
app.use((ctx) => { ctx.set.headers["x-served-by"] = "fogu" })
app.get("/users/:id", (ctx) => ({ id: ctx.params.id, sort: ctx.query.sort }))
app.get("/old", (ctx) => web.redirect("/new"))
app.get("/fail", (ctx) => error("boom"))
app.onError((ctx, err) => web.json({ error: err.message }, { status: 500 }))
const h = app.handler()
const show = (path) => {
    const r = h({ method: "GET", path: path })
    print(r.status, r.body, r.headers["x-served-by"], r.headers["location"])
}
show("/users/7?sort=name")
show("/old")
show("/fail")
show("/missing")
```

output:

```text
200 {"id":"7","sort":"name"} fogu nil
302  fogu /new
500 {"error":"boom"} fogu nil
404 not found fogu nil
```

## fogu:topcoat

```fogu
import tc from "fogu:topcoat"
```

Server-rendered reactive pages for [fogu:web](#foguweb), in the model of [Topcoat](https://github.com/tokio-rs/topcoat): HTML is built on the server; signals hold browser state; `@event` handlers, `:attr` bindings and live text update in the browser without a round-trip; shards re-render on the server when their inputs change and are swapped in place (keeping focus and input state); procedures are server functions called from the browser. The browser runtime (~18 KB, no build step) and the stylesheets are served by every fogu:web app under `/_tc/`. Two UI kits: `tc.ui` (the look of Topcoat UI) and `tc.shadcn` (the components of [shadcn-rs](https://github.com/hughdbrown/shadcn-rs)), plus Tailwind CSS.

### Pages and markup

- `tc.h(tag, attrs?, ...children)` → Html — Children: strings (escaped), `Html`, lists, numbers, signals and expressions (live text); `nil`/`false` render nothing. Attributes: `true` → bare, `false`/`nil` → left out, `class` may be a list or a `{ name: on }` map, `style` a map.
- `@event: "js" · :attr: "js" | signal` — `@click` runs JavaScript statements (`e` is the event, signals are in scope by name, `await` works); modifiers `.prevent .stop .once .self .enter .escape .debounce[.ms]`. `:value`, `:hidden`, `:class`, `:disabled`… follow an expression. Written as `tc-on:click` / `tc-bind:hidden` in raw HTML.
- `tc.page({ title, head, body, lang = "en", theme = "light" | "dark" | "system", ui = true | "shadcn" | false, tailwind, icon, bodyClass })` → Html — A whole document with the runtime, the stylesheet and the Fogu favicon (`icon`: another URL, or `false`). The theme the user picked with `ui.themeToggle()` is applied before the first paint. Return an `Html` from a handler: it is sent as HTML with the page's signals.
- `tc.raw(html) · tc.fragment(...children) · tc.escape(str) · html.html` → Html · str
- `tc.script() · tc.styles() · tc.tailwind(true | href)` → Html — For documents written by hand.

### Signals, shards and procedures

- `tc.signal(ctx, name, initial)` → Signal — Browser state named `name` (a JS identifier). `s.value` / `s.get()` read it on the server and make it tracked : a change in the browser renders the page (or the shard that read it) again with the new value. `s.peek()` reads without tracking. Values sent by the browser are user input: validate them.
- `in the browser: s.get() · set(v) · update(f) · increment(n) · decrement(n) · toggle() · push(x)` — Plus `call(name, ...args)`, `navigate(url)`, `toast(title, { description, type, duration })`, `await ask(message, { title, confirm, cancel, danger })` (a confirmation dialog → bool), `copy(text, label)`, `toggleTheme()` and `tc.signals`.
- `tc.expr(js, initial?)` → Expr — A browser expression: live text, an `:attr` value or a shard prop.
- `tc.shard(name, fn(ctx, props)) · shard.render(ctx, props) · app.shard(shard)` → Shard · Html — Props are fixed values or signals/expressions; when one changes, `POST /_tc/s/ ` renders it again and the browser morphs it in. The first page that renders a shard registers it; `app.shard` does it up front. Check access inside the shard: page middleware scoped to a path does not run for it.
- `app.procedure(name, fn(ctx, ...args))` → App — `await call(name, ...args)` in the browser; an `error` value (or `return nil, error(…)`) rejects the call with its message.
- `ui.link(children, href) · <a tc-link>` → Html — Navigation without a full reload (prefetched on hover, history kept).
- `protocol` — Topcoat's frames, one JSON object per line (`application/x-ndjson`): `snapshot` (a rerun: `POST` of the signals to the page URL with `x-topcoat: rerun`), `swap`, `redirect`, `error`. `ctx.tc`: `{ signals, input, rerun, page }`.

### UI kits and Tailwind

- `tc.ui.button(children, { variant, size, href }) · badge · card(content, { title, description, footer, action }) · stat(label, value, { hint })` → Html — Topcoat UI's look (its neutral theme tokens, plain CSS: `/_tc/ui.css`). Variants `secondary outline ghost destructive link`; badges also `success warning`; sizes `sm lg icon`. Extra options become attributes (`@click`, `class`…).
- `tc.ui.icon(name, { size = 16 }) · logo({ size, text }) · sparkline(values, { width, height, area }) · empty(title, { description, icon, action }) · live(text) · themeToggle()` → Html — 35 built-in stroke icons (`activity alert arrow-right check chevron-right clock copy database edit eye flame hash home key layers lock logout message moon network plus radio refresh search send server settings shield sun terminal trash users x zap`); `stat(label, value, { icon, tone, trend: [numbers], hint })` draws a trend line; tones `primary success warning destructive info`. `shell` nav items take an `icon`, and `footer` goes under the nav; `grid(children, { min })`, `table(…, { header: false })`.
- `tc.ui.input · textarea · select(options, { value }) · checkbox · switch · label · field(label, control, { description, error })` → Html
- `tc.ui.table(columns, rows, { empty, caption }) · alert(title, text, { variant }) · progress(value) · skeleton · spinner · separator · kbd · tabs · link · shell({ brand, nav, title, actions }, content) · row · stack · grid · container` → Html — `columns`: names or `{ key, label, align }`; rows: maps or lists; cells may be `Html`.
- `tc.shadcn.button · badge · card · stat · alert · input · textarea · select · checkbox · switch(signal) · label · field · table` → Html — The markup and class names of shadcn-rs, styled by its stylesheet (`page({ ui: "shadcn" })`). Button variants `default primary secondary destructive outline ghost link`, sizes `xs sm md lg xl`.
- `tc.shadcn.tabs(signal, [{ value, label, content }]) · dialog(signal, { title, description, footer, trigger }, content) · accordion([{ title, content, open }], { multiple }) · dropdown(trigger, items) · tooltip(trigger, text) · pagination(page, pages, { href }) · progress · skeleton · separator · avatar · kbd · breadcrumb · shell · toaster` → Html — Interactive parts run in the browser: tabs and dialogs follow a signal; `pagination` takes a signal or an `href` with `{page}`.
- `tc.page({ tailwind: true }) · tc.page({ tailwind: "/app.css" }) · tc.tailwindTheme` — `true` loads Tailwind v4's browser build (development) with the theme tokens as utilities (`bg-primary`, `text-muted-foreground`, `border-border`, `dark:`); for production build a stylesheet with the Tailwind CLI (`@import "tailwindcss"; @source "./**/*.fg";` plus `tc.tailwindTheme`) and pass its URL.

```fogu
import web from "fogu:web"
import tc from "fogu:topcoat"
import json from "fogu:json"
const h = tc.h
const ui = tc.ui

const results = tc.shard("results", fn(ctx, props) {
    const found = ["apple", "banana", "mango"].filter(fn(f) { return f.contains(props.query ?? "") })
    return ui.table(["fruit"], found.map(fn(f) { return { fruit: f } }), { empty: "Nothing found" })
})
const app = web.app()
app.procedure("double", fn(ctx, n) { return n * 2 })
app.get("/", fn(ctx) {
    const count = tc.signal(ctx, "count", 0)
    const query = tc.signal(ctx, "query", "")
    return tc.page({ title: "Demo", body: ui.container([
        h("p", nil, "Count: ", count),
        ui.button("+1", { "@click": "count.increment()" }),
        ui.button("double on the server", { variant: "outline", "@click": "count.set(await call('double', count.get()))" }),
        ui.input({ placeholder: "Search", ":value": query, "@input": "query.set(e.target.value)" }),
        results.render(ctx, { query: tc.expr("query.get()", query.peek()) }),
    ])})
})

// what the browser does, without a network:
const call = app.handler()
print(call({ method: "GET", path: "/" }).body.contains("data-tc-text=\"count.get()\""))
// the runtime sends x-topcoat with every call: requests without it are refused (CSRF)
const swap = json.parse(call({ method: "POST", path: "/_tc/s/results", headers: { "x-topcoat": "shard" }, body: "{\"props\":{\"query\":\"an\"}}" }).body)
print(swap.t, swap.html.contains("banana"), swap.html.contains("apple"))
print(call({ method: "POST", path: "/_tc/p/double", headers: { "x-topcoat": "procedure" }, body: "[21]" }).body)
// app.listen(3000) and Fogu.signal.wait() to serve it
```

output:

```text
true
swap true false
{"ok":42}
```

## fogu:jwt

```fogu
import jwt from "fogu:jwt"
```

JSON Web Tokens signed with HMAC (HS256/HS384/HS512) or a public key (RS256/384/512, PS256/384/512, ES256/384, EdDSA), with JWK sets fetched from a URL or found by OpenID Connect discovery (Keycloak, Auth0, Entra ID, Google…). A token that fails verification is an error value. The key decides the algorithms: a secret accepts only HS*, a public key only those of its type (and a JWK's own `alg`); `alg: none` is never accepted.

- `jwt.sign(payload, key, { algorithm, keyid, typ, expiresIn, notBefore, issuer, audience, subject, jwtid, header, noTimestamp })` → str — `typ`: the header's type (`JWT` by default; `at+jwt` for an access token of RFC 9068). A `crit` header is refused by `sign` and by `verify`. `key`: a secret (HS256 by default) or a PEM private key (its own algorithm by default: RS256, ES256, ES384 or EdDSA). `keyid` goes in the header as `kid`. `iat` is added; durations or seconds for times.
- `jwt.verify(token, key, { algorithms, issuer, audience, subject, leeway, maxAge, ignoreExpiration })` → map · error — The claims. `key`: a secret, a PEM public key or certificate, a JWK, a JWK set (`{ keys }` or a list: the token's `kid` picks the key; `use: enc` keys are skipped), or `jwt.jwks` / `jwt.oidc`.
- `jwt.jwks(url, { ttl = 10m, minRefresh = 30s, timeout = 5s, issuer })` → Jwks — Keys fetched on first use (waiting cooperatively: other tasks go on), again after `ttl`, and when a token names a key id they lack (key rotation) — at most once per `minRefresh`. If a refresh fails the old keys stay in use. Fields: `url issuer kids size error`.
- `jwt.oidc(issuer, opts)` → Jwks · error — OpenID Connect discovery: reads `issuer/.well-known/openid-configuration`, then its `jwks_uri`. Tokens must also carry `iss: issuer`.
- `jwt.decode(token)` → map · error — `{ header, payload }` without verifying.
- `jwt.middleware(key, { property = "user", optional, …verify options })` → middleware — For `fogu:web`: `Authorization: Bearer` → `ctx.user`, otherwise 401. Any `key` `verify` takes; with `jwt.jwks` the request waits for the keys without holding up the server.

```fogu
import jwt from "fogu:jwt"
const token = jwt.sign({ sub: "42", role: "admin" }, "s3cret", { expiresIn: 1h, issuer: "fogu" })
const claims = jwt.verify(token, "s3cret", { issuer: "fogu" })?
print(claims.sub, claims.role, claims.exp - claims.iat)
print(jwt.decode(token)?.header)
const _, e1 = jwt.verify(token, "wrong")
const _, e2 = jwt.verify(jwt.sign({ a: 1 }, "s3cret", { expiresIn: -10 }), "s3cret")
print(e1, e2)
```

output:

```text
42 admin 3600
{alg: HS256, typ: JWT}
error: jwt: invalid signature error: jwt: token expired
```

### Public keys and key sets

```fogu
import jwt from "fogu:jwt"
import crypto from "fogu:crypto"
const k = crypto.generateKeyPair("p256")
const token = jwt.sign({ sub: "alice", aud: "chat" }, k.privateKey, { keyid: "k1", expiresIn: 5m })
print(jwt.decode(token)?.header)
print(jwt.verify(token, k.publicKey, { audience: "chat" })?.sub)
const set = { keys: [crypto.jwk(k.publicKey, { kid: "k1", use: "sig" })] }
print(jwt.verify(token, set)?.sub)
// an HMAC token never passes a public key (no algorithm confusion)
print(jwt.verify(jwt.sign({ sub: "mallory" }, "a guessed secret"), k.publicKey))
```

output:

```text
{alg: ES256, kid: k1, typ: JWT}
alice
alice
error: jwt: an HS256 token cannot be verified with a public key
```

## fogu:socketio

```fogu
import socketio from "fogu:socketio"
```

Socket.IO (protocol v5) servers and clients, compatible with the official JavaScript, Python and Go libraries. The server is socketioxide (WebSocket and long polling); the client speaks Engine.IO v4 over WebSocket; it runs standalone or on the port of a [fogu:web](#foguweb) app. Handlers run as `fg` tasks in the order the messages arrived; keep the program alive meanwhile (`Fogu.signal.wait()`, a loop…).

### Server

- `socketio.server({ path = "/socket.io", pingInterval, pingTimeout, ackTimeout, maxPayload, recovery, redis, redisPrefix })` → SocketIoServer · error — `redis: "redis://host:6379"`: the Redis adapter — several servers (processes, machines) share rooms and broadcasts: `io.to(room).emit` on one reaches the sockets of every server (`redisPrefix` names the channels, default `"socket.io"`; Redis 6 or later, RESP3). It speaks socketioxide's protocol, not the one of the JavaScript `@socket.io/redis-adapter`: do not mix with Node servers. A Redis that cannot be reached is an error value. `io.adapter`: `"local"` or `"redis"`.
- `socketio.server({ recovery: true | { maxDisconnection = 2m, skipMiddlewares = true } })` → SocketIoServer — Connection state recovery, as the official servers' `connectionStateRecovery`: a client that lost its connection (network, transport closed, ping timeout) and comes back within `maxDisconnection` gets its rooms, its `socket.data` and the broadcasts it missed, and `socket.recovered` is true (the middlewares are skipped unless `skipMiddlewares: false`). Each broadcast then carries an offset as its last argument (the official clients and `socketio.connect` keep it; a handler with fewer parameters does not get it). `socket.id` is a new one. A client that left on purpose (`disconnect()`) starts over. Broadcasts are kept for `maxDisconnection`; with the Redis adapter, the broadcasts of the same server.
- `io.on("connection", fn(socket)) · io.of("/ns").on("connection", fn)` → nil — Namespaces.
- `io.use(fn(socket)) · io.of("/ns").use(fn)` → nil — Handshake middlewares, in order, before `connection`: check `socket.auth` (a token…) and keep what you found in `socket.data`. Returning an error refuses the socket: the client gets `connect_error` with its message (also the official JavaScript client). Without middlewares no connection waits for the program.
- `io.listen(port | "host:port", { tls: { cert, key } }) · app.listen(port, { socketio: io, tls })` → int · nil — Standalone, or on a fogu:web app (same port). An int port listens on 127.0.0.1; `"0.0.0.0:port"` for other machines. `tls` serves HTTPS and `wss://` (both ways).
- `io.emit(event, ...args) · io.to(room).emit(…) · io.except(room) · io.of(ns).emit(…) · io.close()` — Several arguments travel as several arguments.
- `socket.on(event, fn(...args, ack?)) · socket.on("disconnect", fn(reason)) · socket.off(event)` → nil — `ack` is passed when the client asked for one: `ack(value)`.
- `socket.emit(event, ...args) · socket.emitWithAck(event, data, { timeout })` → nil · value
- `socket.join(room) · leave(room) · to(room).emit(…) · broadcast.emit(…) · disconnect()` — `to`/`broadcast` exclude the socket itself.
- `socket.id · ns · rooms · auth · data · handshake · connected · recovered` — `recovered`: the session came back (`recovery`). `auth`: what the client sent; `data`: a map the program keeps for the socket (from `use` on); `handshake`: headers and query.

### Client

- `socketio.connect(url, { namespace, auth, headers, path = "/socket.io", reconnect = true, timeout = 10s })` → SocketIoClient · error — Returns once connected. Like the JavaScript client, the url's path is the namespace (`http://host:3000/admin`). A refused connection (auth middleware) is an error value.
- `c.on(event, fn(...args)) · c.on("connect" | "disconnect" | "error", fn) · c.off(event)` → nil — Handlers registered right after `connect` see the first messages.
- `c.emit(event, ...args) · c.emitWithAck(event, data, { timeout = 5s }) · c.disconnect()`
- `c.id · c.connected · c.recovered` → str · bool · bool — After a reconnection to a server with `recovery`, `c.recovered` says whether the session came back (the missed broadcasts arrive before the next ones).

```fogu
import socketio from "fogu:socketio"
let log = []
const io = socketio.server()
io.on("connection", fn(socket) {
    socket.join("lobby")
    socket.on("chat", fn(msg, ack) {
        io.to("lobby").emit("chat", "echo:" + msg)
        if ack != nil { ack({ ok: true }) }
    })
    socket.on("disconnect", fn(reason) { log.push("bye") })
})
const port = io.listen("127.0.0.1:0")

let got = []
const c = socketio.connect("http://127.0.0.1:" + str(port), { auth: { token: "t1" } })?
c.on("chat", fn(m) { got.push(m) })
c.emit("chat", "hi")
print(c.emitWithAck("chat", "ack me", { timeout: 2s })?)
Fogu.sleep(200ms)
c.disconnect()
Fogu.sleep(200ms)
print(got, log)
io.close()
```

output:

```text
{ok: true}
[echo:hi, echo:ack me] [bye]
```

## fogu:grpc

```fogu
import grpc from "fogu:grpc"
```

gRPC servers and clients without code generation: the messages are described by a [fogu:protobuf](#foguprotobuf) schema (`.proto` compiled at run time) and travel as maps. Unary, server streaming, client streaming and bidirectional methods, with each message handled as it arrives; a stream of messages is a [fogu:stream](#fogustream) source and `pipe` sends into one. Each request runs as its own `fg` task. The server answers health checks (`grpc.health.v1`) and, when asked, server reflection, so `grpcurl` works without the `.proto`.

- `grpc.server(schema, { health = true, reflection = false })` → GrpcServer — `health`: answer `grpc.health.v1.Health/Check`; `reflection`: serve `grpc.reflection.v1` (and v1alpha).
- `srv.handle(method, fn(req, call)) · srv.handle({ method: fn }) · srv.service("pkg.Service", { Method: fn })` → nil — Methods: `"pkg.Service/Method"`, `"pkg.Service.Method"` or a unique `"Method"`. Client streaming and bidirectional: `req` is a `GrpcStream` of the requests as they arrive (`for m in req`, `req.next()`, `stream.from(req)`, `req.toList()`).
- `call.send(msg) · call.end() · call.metadata · call.peer · call.method · call.cancelled` — `send` for server streaming (or return a list or a stream; `s.pipe(call)` works too).
- `srv.use(fn(call))` → nil — Runs before every handler, in order; returning an error (`grpc.status("UNAUTHENTICATED", …)`) fails the call.
- `srv.health(service, "SERVING" | "NOT_SERVING" | "UNKNOWN")` → nil — What health checks answer for `service` (`""`: the whole server). By default: `SERVING` for the server and every service with a handler, `NOT_FOUND` for others.
- `srv.listen(port | "host:port", { cert, key, clientCa })` → int · error — The port (an int port listens on 127.0.0.1; `"0.0.0.0:port"` for other machines). `cert`/`key`: PEM files for TLS; `clientCa`: clients must present a certificate it signed (mTLS).
- `srv.serve() · srv.close() · srv.port · srv.address · srv.methods` — `serve` runs until `close` (start it with `fg`).
- `return nil, grpc.status("NOT_FOUND", "msg")` — Fails the call with that code (any other error is `UNKNOWN`); `grpc.codes` lists them.
- `grpc.connect(url, schema, { timeout, metadata, ca, domain, cert, key })` → GrpcClient — `https://` uses TLS (system roots or `ca`; `cert`/`key`: a client certificate). Connects on the first call.
- `c.call(method, req, { timeout, metadata })` → value · error — A list for server streaming; a list of requests for client streaming. Failures: `grpc: NOT_FOUND: msg`, `grpc: DEADLINE_EXCEEDED: …`.
- `c.stream(method, req, opts) → s.next() · for m in s · s.toList() · s.close() · s.done · s.received · s.error` → GrpcStream — The responses one at a time (`nil` at the end); a `fogu:stream` source. An error that ends the stream is `s.error` after a `for` loop.
- `c.stream(method) → s.send(msg) · s.end() · s.sent` → GrpcStream — A client-streaming or bidirectional call opened without requests: each `send` goes out at once, `end()` says there are no more, and the responses arrive meanwhile. `stream.from(ch).pipe(s)` sends a channel.
- `c.close() · c.closed` — No new calls; the connection closes once the open ones end.

```fogu
import grpc from "fogu:grpc"
import protobuf from "fogu:protobuf"
const schema = protobuf.parse("syntax = \"proto3\"; package demo;
message HelloRequest { string name = 1; }
message HelloReply { string message = 1; }
message Num { int32 n = 1; }
service Greeter {
  rpc SayHello (HelloRequest) returns (HelloReply);
  rpc Count (Num) returns (stream Num);
}")?
const srv = grpc.server(schema)
srv.handle("demo.Greeter/SayHello", fn(req, call) {
    if req.name == "" { return nil, grpc.status("INVALID_ARGUMENT", "name is required") }
    return { message: "Hello, " + req.name }
})
srv.handle("Count", fn(req, call) { for i in 0..req.n { call.send({ n: i }) } })
const port = srv.listen("127.0.0.1:0")?
fg srv.serve()

const c = grpc.connect("127.0.0.1:" + str(port), schema)?
print(c.call("SayHello", { name: "Ana" })?)
print(c.call("SayHello", { name: "" }))
print(c.call("Count", { n: 3 })?)
srv.close()
```

output:

```text
{message: Hello, Ana}
error: grpc: INVALID_ARGUMENT: name is required
[{n: 0}, {n: 1}, {n: 2}]
```

### Streams in both directions

A bidirectional handler reads each request as it arrives and can answer before the next one; the client sends with `send` and reads with `next` or `for`. Interceptors and health checks need no schema of their own.

```fogu
import grpc from "fogu:grpc"
import protobuf from "fogu:protobuf"
import stream from "fogu:stream"
const schema = protobuf.parse("syntax = \"proto3\"; package demo;
message Num { int32 n = 1; }
service Calc { rpc Running (stream Num) returns (stream Num); }")?
const srv = grpc.server(schema)
srv.use(fn(call) {
    if call.metadata["token"] != "s3cret" { return nil, grpc.status("UNAUTHENTICATED", "bad token") }
})
srv.handle("Running", fn(nums, call) {
    let total = 0
    for x in nums {
        total = total + x.n
        call.send({ n: total })                 // goes out before the next request
    }
})
const port = srv.listen("127.0.0.1:0")?
fg srv.serve()

const c = grpc.connect("127.0.0.1:" + str(port), schema, { metadata: { token: "s3cret" } })?
const s = c.stream("Running")?
for n in [5, 10, 20] {
    s.send({ n: n })
    print("total", s.next()?.n)
}
s.end()

// a stream of requests, piped in; the responses as a stream
const s2 = c.stream("Running")?
stream.range(1, 5).map(fn(i) { return { n: i } }).pipe(s2)
print(stream.from(s2).map(fn(m) { return m.n }).toList())
srv.close()
```

output:

```text
total 5
total 15
total 35
[1, 3, 6, 10]
```

## fogu:security

```fogu
import security from "fogu:security"
```

Security and network auditing: TLS and certificates (rustls, x509-parser, rcgen), port scanning, DNS (own resolver: UDP with EDNS0, TCP fallback), HTTP security headers, password strength (zxcvbn), TOTP two-factor codes, secret scanning, Ed25519 signatures, IP ranges (ipnet) and rate limiting. Scan only hosts you are allowed to test.

- `security.tls(host, { port = 443, sni, ca, alpn, timeout = 5s })` → map · error — `{ valid, error, protocol, cipher, alpn, daysLeft, handshakeMs, chain }` — the chain is inspected even when it is not trusted.
- `security.parseCert(pem | der) · security.selfSigned(names, { days = 365 })` → map · { cert, key } — `subject commonName issuer names serial notBefore notAfter daysLeft expired selfSigned ca signature keyType keyBits sha256`.
- `security.scan(host, ports = "common", { timeout = 500ms, concurrency = 200, banner = false })` → list · error — TCP connect scan. Ports: an int, a list, a range (`1..1025`, end excluded), `"22,80,8000-8100"` (ends included) or `"common"` (about 50 well-known ports). `timeout`: per connection attempt (a duration or int ms); `concurrency`: attempts at a time (1–2000). A name with IPv4 and IPv6 addresses is scanned on IPv4. → only the open ports, ascending: `[{ port, service, banner }]` — `service` is the well-known name or nil, `banner` nil unless `banner: true` and the server sent something within 400 ms (first 256 bytes, trimmed). A name that does not resolve is an error value; closed or filtered ports are just left out.
- `security.dns(name, type = "A", { server, timeout = 3s }) · security.reverseDns(ip, opts?)` → list · error — `A AAAA MX TXT NS CNAME SOA CAA SRV PTR…` → `[{ type, value, ttl }]`. Servers: `server`, `$FOGU_DNS`, the system's, then 1.1.1.1/8.8.8.8.
- `security.headers(url, { timeout })` → map · error — HSTS, CSP, X-Content-Type-Options, X-Frame-Options, Referrer-Policy, Permissions-Policy → `{ grade, score, present, missing, warnings }` (leaky `server`, unsafe CSP, cookies without Secure/HttpOnly/SameSite…).
- `security.passwordStrength(pw, [userInputs])` → map — `{ score 0..4, guesses, bits, crackTime, crackTimeOnline, warning, suggestions, estimator }` (zxcvbn). The same as [`password.strength`](#fogupassword).
- `security.totpSecret() · totp(secret, opts) · verifyTotp(secret, code, { window = 1 }) · otpauthUrl(secret, account, { issuer })` — RFC 6238 (SHA-1, 6 digits, 30 s); the URL goes into a QR code for authenticator apps.
- `security.scanSecrets(text) · security.scanFiles(path)` → list — AWS keys, GitHub/GitLab/Slack/Stripe/OpenAI/Anthropic tokens, private keys, JWTs, passwords in URLs, `password = "…"` → `[{ file?, rule, line, column, match }]` (redacted).
- `security.keypair() · sign(privateKey, msg) · verify(publicKey, msg, sig)` — Ed25519, base64 keys and signatures.
- `security.constantTimeEq(a, b)` → bool
- `security.cidr(c) · inCidr(ip, c | [c]) · isPrivate(ip) · hosts(c, { limit })`
- `security.rateLimiter(ratePerSecond, burst) → allow(key?, cost?) · remaining(key) · reset(key?)` → RateLimiter — A token bucket per key (e.g. the client IP).

```fogu
import security from "fogu:security"
const pair = security.selfSigned(["localhost", "127.0.0.1"], { days: 30 })
const cert = security.parseCert(pair.cert)?
print(cert.commonName, cert.names, cert.daysLeft, cert.selfSigned)
print(security.passwordStrength("password123").score, security.passwordStrength("correct horse battery staple 9!").score)
const secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
print(security.totp(secret, { time: 59, digits: 8 }), security.verifyTotp(secret, "287082", { time: 59 }))
for s in security.scanSecrets("aws_key = \"AKIAIOSFODNN7EXAMPLE\"") { print(s) }
const k = security.keypair()
print(security.verify(k.publicKey, "hello", security.sign(k.privateKey, "hello")))
print(security.cidr("192.168.1.77/24").network, security.inCidr("10.1.2.3", "10.0.0.0/8"), security.isPrivate("8.8.8.8"))
const rl = security.rateLimiter(1, 2)
print(rl.allow("ip"), rl.allow("ip"), rl.allow("ip"))
```

output:

```text
localhost [localhost, 127.0.0.1] 29 true
0 4
94287082 true
{column: 12, line: 1, match: AKIA…LE, rule: aws-access-key}
true
192.168.1.0 true false
true true false
```

```fogu
import security from "fogu:security"
const t = security.tls("example.com")?
print(t.valid, t.protocol, t.daysLeft > 0, t.chain[0].issuer)
print(security.scan("127.0.0.1", "22,80,443,5432")?)
print(security.dns("gmail.com", "MX")?[0].type)
const h = security.headers("https://github.com")?
print(h.grade, h.missing.map(fn(m) { return m.header }))
```

output (with network access):

```text
true TLSv1.3 true C=US, O=SSL Corporation, CN=Cloudflare TLS Issuing ECC CA 3\n[{banner: nil, port: 22, service: ssh}]\nMX\nB [permissions-policy]
```

## fogu:websocket

```fogu
import websocket from "fogu:websocket"
```

WebSocket client (`ws://`, `wss://`) and a standalone server; `fogu:ws` is the short name of the same module. The same connection object is used by `app.ws` in `fogu:web` and by `ws.upgrade` in an `http.serve` handler. Each connection runs on the shared runtime (no thread per connection): `next` and `accept` wait cooperatively and wake up when a message or a client arrives. A connection is a stream of its messages: `for m in ws`, `stream.from(ws)`, and `s.pipe(ws)` sends a [stream](#fogustream) or a channel into it.

- `import ws from "fogu:ws"` — The short name of this module: the same functions and connections (`ws.connect`, `ws.listen`, `ws.upgrade`).
- `websocket.connect(url, { headers, protocols, timeout, ca })` → WebSocket · error — A rejected handshake (401, 404…) is an error value. `ca`: a certificate (PEM text or file) to trust for `wss://`, besides the system's (a self-signed server).
- `websocket.listen(port, { host, tls: { cert, key } })` → Server · error — `port 0` picks a free port; `server.accept(timeout?)` → WebSocket, fields `port url`. `tls` serves `wss://` (PEM text or files; `tls.selfSigned(["localhost"])` for development).
- `ws.send(data)` → nil · error — str → text frame, [buffer](#values) or list of bytes → binary frame, other values → JSON text.
- `ws.next(timeout?)` → Message · nil — `{ type: "text" | "binary", data, text, bytes, size, json() }`: `data` is a str for text frames and a buffer for binary ones, `text` always a str, `bytes` always a buffer. nil on timeout or when closed.
- `for m in ws · for conn in server` — Every message until the connection closes (a network error ends the loop and stays in `ws.error`) · every client, as `accept()`.
- `websocket.upgrade(req, (ws, req) => …, { protocols })` → response · error — In an [http.serve](#foguhttp) handler: return it to answer a request with `req.upgrade` (101); the function runs in its own task with the connection. `protocols`: the subprotocols accepted (default: the first the client offers). An error value when the request does not ask for a WebSocket.
- `ws.tryNext() · ws.ping() · ws.close(code = 1000, reason)` — `tryNext`: a queued message or nil, without waiting.
- `ws.open · ws.closeCode · ws.closeReason · ws.path · ws.url · ws.headers · ws.protocol · ws.pending · ws.error` — `pending`: messages queued; `error`: why the connection failed, or nil.

```fogu
import websocket from "fogu:websocket"
const server = websocket.listen(0)?
fg fn() {
    const conn = server.accept()?
    while true {
        const m = conn.next()?
        if m == nil { break }
        if m.type == "binary" {
            conn.send(m.data)                   // a buffer: echoed as a binary frame
        } else {
            conn.send(`echo ${conn.path}: ${m.data}`)
        }
    }
}()
const ws = websocket.connect(server.url + "/room?x=1")?
ws.send("hello")
print(ws.next(2s)?.data)
ws.send({ kind: "json" })
print(ws.next(2s)?.data)
ws.send(bytes([1, 2, 255]))
const m = ws.next(2s)?
print(m.type, m.data, m.size, typeof(m.text))
ws.close()
```

output:

```text
echo /room?x=1: hello
echo /room?x=1: {"kind":"json"}
binary <buffer 3 bytes: 01 02 ff> 3 str
```

### Streams, channels and http.serve

```fogu
import ws from "fogu:ws"
import http from "fogu:http"
import stream from "fogu:stream"

// http.serve: answer the upgrade, the handler runs in its own task
http.serve(18471, (req) => {
    if !req.upgrade { return http.text("a WebSocket endpoint") }
    // each message, upper-cased, straight back: the socket is a stream
    return ws.upgrade(req, (conn, r) => stream.from(conn).map((m) => m.data.upper()).pipe(conn))
}, { quiet: true })?

const conn = ws.connect("ws://127.0.0.1:18471/shout")?
// a channel written by a task goes into the socket...
const lines = chan(8)
fg fn() {
    for w in ["hello", "streams", "and channels"] { lines <- w }
    close(lines)
}()
print("sent", stream.from(lines).pipe(conn, { end: false })?)
// ...and the answers come out of it as a stream
for text in stream.from(conn).map((m) => m.data).take(3) { print(text) }
```

output:

```text
sent 3
HELLO
STREAMS
AND CHANNELS
```

## fogu:webrtc

```fogu
import webrtc from "fogu:webrtc"
```

Peer-to-peer data channels (WebRTC) with other Fogu programs and with browsers, built on [str0m](https://github.com/algesten/str0m) (ICE, DTLS, SCTP; no media tracks). Each peer is a task on the shared runtime with one UDP socket per local address; `recv`, `accept` and `wait` wait cooperatively. Candidates are gathered before an offer or answer is made (host addresses, plus a STUN server-reflexive one), so one offer/answer exchange is enough; trickling with `on("candidate")` / `addCandidate` works too. Signaling goes over [fogu:web](#foguweb) / [fogu:websocket](#foguwebsocket) (rooms) or one HTTP POST. Not available on WebAssembly.

### Peers and channels

- `webrtc.peer({ iceServers, hosts, port, disconnectTimeout = 15s })` → Peer · error — `iceServers: [{ urls, username?, credential? }]` (default `stun:stun.l.google.com:19302`; `[]` for none — offline; TURN relays are not supported). `hosts`: local IPs to use (default: the default-route address and 127.0.0.1).
- `peer.channel(label, { ordered = true, maxRetransmits, maxPacketLifeTime, protocol, id })` → DataChannel · error — Gets the open channel with that label, or creates one (before the offer, it goes into it; after the connection, it opens directly).
- `peer.createOffer() · peer.acceptOffer(sdp) · peer.acceptAnswer(sdp)` → str · error — SDP text (a browser's `{ type, sdp }` is accepted too). An offer with no channel asked for opens one named `"data"`. Browser mDNS candidates (`*.local`) are skipped.
- `peer.addCandidate(c) · peer.on("candidate", fn(c))` → bool — Trickle ICE: `c` is `"candidate:…"` or `{ candidate }`.
- `peer.wait(state = "connected", timeout?)` → true · error — States: `new connecting connected disconnected closed`; an error on timeout or when the peer closes first.
- `peer.accept(timeout?)` → DataChannel · nil — A channel the other side opened (nil on timeout or close).
- `peer.on(event, fn)` — `state(s)`, `connected()`, `channel(ch)`, `candidate(c)`, `close()` — each call in its own task.
- `peer.state · peer.connected · peer.closed · peer.candidates · peer.addresses · peer.channels · peer.error · peer.close()` — A peer whose connection stays lost for `disconnectTimeout` closes.
- `ch.send(str | buffer)` → nil · error — str → text message, buffer / list of bytes → binary; queued until the channel opens. At most 128 KB per message (larger: an error value; split it).
- `ch.recv(timeout?) · for msg in ch · ch.tryRecv()` → str · buffer · nil — nil on timeout or when the channel closes (which ends the `for`).
- `ch.on("open" | "message" | "close", fn) · ch.wait(timeout?) · ch.close()` — With a `message` handler, messages go to it instead of `recv`.
- `ch.label · ch.open · ch.closed · ch.ordered · ch.protocol · ch.pending · ch.buffered`

```fogu
import webrtc from "fogu:webrtc"
const opts = { iceServers: [], hosts: ["127.0.0.1"] }
const a = webrtc.peer(opts)?
const b = webrtc.peer(opts)?
const ch = a.channel("chat")
a.acceptAnswer(b.acceptOffer(a.createOffer()?)?)?
a.wait("connected", 5s)?
const other = b.accept(5s)
ch.send("hello")
print(other.label, other.recv(5s))
other.send(bytes([1, 2, 3]))
print(ch.recv(5s))
a.close()
b.close()
```

output:

```text
chat hello
<buffer 3 bytes: 01 02 03>
```

### Signaling

- `webrtc.signaling(app, path = "/rtc")` → App — A room-based signaling endpoint on a `fogu:web` app: a WebSocket at `path` relaying JSON `offer`/`answer`/`candidate` messages between the members of a room, and the browser client at `path/client.js`.
- `webrtc.signalingServer(port, { host, path })` → App · error — The same on its own app and port.
- `webrtc.connect(signalUrl, room, opts?)` → Peer · error — Joins the room and returns a connected peer whose first channel (`opts.label`, default `"data"`) is open: `peer.channel("data")`. The first peer in a room waits (`opts.timeout`, default forever), the second calls. Also takes the `webrtc.peer` options, `channel` and `connectTimeout`.
- `webrtc.serveHttp(app, path, fn(peer), opts?) · webrtc.connectHttp(url, opts?)` → App · Peer — Signaling with one HTTP POST (offer in, answer out, `application/sdp`), like WHIP.
- `webrtc.clientJs` → str — The browser client: `FoguRTC.connect(url, room, { label, iceServers, channel })` and `FoguRTC.connectHttp(url)` resolve to `{ pc, channel, send, close }`.

```fogu
import webrtc from "fogu:webrtc"
import web from "fogu:web"

const app = web.app()
webrtc.signaling(app, "/rtc")           // the room endpoint + /rtc/client.js
app.listen(3000)?

// a Fogu peer waiting in room "chat"; a browser page joins with
//   <script src="/rtc/client.js"></script>
//   const conn = await FoguRTC.connect("/rtc", "chat")
//   conn.channel.onmessage = (e) => console.log(e.data); conn.send("hi")
const peer = webrtc.connect("ws://127.0.0.1:3000/rtc", "chat")?
const ch = peer.channel("data")
for msg in ch { ch.send(str(msg).upper()) }
```

## fogu:net

```fogu
import net from "fogu:net"
```

TCP and UDP sockets on the shared runtime: an operation that waits (`accept`, reads, writes, `recv`, `tcpConnect`) lets the other `fg` tasks run. Data is read as a [buffer](#values) (`read readExact readAll recv`) or as text (`readLine readText`); writes take a str, a buffer or a list of byte ints. Network failures are error values. Timeouts are durations or int milliseconds.

- `net.tcpListen("host:port", opts?)` → TcpListener · error — Port 0 picks a free one. Options: `reusePort: true` (Linux, macOS, BSD) lets several listeners share the port — one per `sync.Worker` for a server on several cores, the kernel spreads the connections; `backlog` (default 1024). `accept(timeout?)` → TcpStream, `for conn in listener`, `setTimeout(d)`, `close()`; fields `addr localAddr port`.
- `net.tcpConnect("host:port", timeout?)` → TcpStream · error
- `stream.read(n = 64 KiB)` → buffer · nil · error — What arrived (up to `n` bytes); `nil` at the end of the stream.
- `stream.readExact(n) · stream.readAll()` → buffer · error — Exactly `n` bytes · everything up to the end of the stream.
- `stream.readLine() · stream.readText(n)` → str · nil · error — A line without `\n`/`\r\n` · up to `n` bytes as text; `nil` at the end of the stream.
- `stream.write(data) · stream.writeLine(data)` → int · error — Bytes written.
- `stream.setTimeout(d) · stream.close()` — `setTimeout` bounds every later operation (a timeout is an error value).
- `stream.peer · stream.localAddr · stream.open`
- `net.udpBind("host:port")` → UdpSocket · error — `sendTo(addr, data)`, `recvFrom(n?)` → `{ data, text, from, len }` (`data` is a buffer), `connect(addr)`, `send(data)`, `recv(n?)` → buffer, `setTimeout(d)`, `close()`; field `addr`.
- `net.resolve(host)` → list · error — IP addresses.

```fogu
import net from "fogu:net"
const server = net.tcpListen("127.0.0.1:0")?
fg fn() {
    while true {
        const conn = server.accept()?
        fg fn() {                               // one task per connection
            while true {
                const data = conn.read()?       // a buffer · nil at end of stream
                if data == nil { break }
                conn.write(data)?
            }
            conn.close()
        }()
    }
}()

const c = net.tcpConnect(server.addr, 2s)?
c.setTimeout(2s)                                // bounds every later operation
c.write("one\ntwo\n")?
print(c.readLine()?, "|", c.readLine()?)
c.write(bytes([0, 255, 10]))?
const raw = c.readExact(3)?
print(typeof(raw), raw.hex(), raw[1])
c.close()

const a = net.udpBind("127.0.0.1:0")?
const b = net.udpBind("127.0.0.1:0")?
a.sendTo(b.addr, "hello udp")?
const p = b.recvFrom()?
print(p.text, p.len, typeof(p.data), p.from == a.addr)
```

output:

```text
one | two
buffer 00ff0a 255
hello udp 9 buffer true
```

## fogu:tls

```fogu
import tls from "fogu:tls"
```

TLS over TCP (rustls): encrypted clients and servers with the same API as [fogu:net](#fogunet) — a `TlsStream` has every method of a `TcpStream` and a `TlsListener` works like a `TcpListener` (including `for conn in listener`). Certificates and keys are PEM text, a buffer or the path of a PEM file. HTTPS servers take the same `{ cert, key }` as the `tls` option of `app.listen` / `http.serve`.

- `tls.connect("host:port", { verify = true, ca, serverName, cert, key, alpn, timeout = 30s })` → TlsStream · error — `ca`: the trusted certificates (default: the system's); `verify: false` accepts any (development only); `serverName` (alias `sni`): the name sent and checked (default: the host); `cert` + `key`: a client certificate (mutual TLS); `alpn`: a str or a list.
- `tls.listen("host:port", { cert, key, ca, clientAuth = "require", alpn, timeout = 10s })` → TlsListener · error — `ca` asks clients for a certificate signed by it (`clientAuth: "optional"` lets clients without one in). Handshakes run in the background (bounded by `timeout`): `accept(timeout?)` returns finished connections only; fields `addr port failedHandshakes lastError`.
- `stream.protocol · stream.cipher · stream.alpn · stream.serverName · stream.peerCert` — `TLSv1.3`, the cipher suite, the negotiated protocol, the SNI name, and the peer's certificate as `tls.parseCert` describes it (nil when there is none).
- `tls.upgrade(conn, clientOptions?) · tls.upgradeServer(conn, { cert, key, ... })` → TlsStream · error — STARTTLS: starts TLS on a plain `TcpStream` (which is closed afterwards); data received but not read yet is an error.
- `tls.selfSigned(names, { days = 365 })` → { cert, key } · error — A self-signed certificate (PEM) for development; names are DNS names or IPs.
- `tls.parseCert(pem | der)` → map · error — `subject commonName issuer names serial notBefore notAfter daysLeft expired selfSigned ca signature keyType keyBits sha256`.

```fogu
import tls from "fogu:tls"
const pair = tls.selfSigned(["localhost", "127.0.0.1"])?
const server = tls.listen("127.0.0.1:0", { cert: pair.cert, key: pair.key })?
fg fn() {
    for conn in server {
        conn.writeLine("hello " + conn.readLine()?)?
        conn.close()
    }
}()
const c = tls.connect(server.addr, { ca: pair.cert, serverName: "localhost" })?
c.writeLine("tls")?
print(c.readLine()?, c.protocol, c.peerCert.commonName)
c.close()
const _, err = tls.connect(server.addr)       // the system roots do not trust it
print(typeof(err))
```

output:

```text
hello tls TLSv1.3 localhost
error
```

## fogu:events

```fogu
import events from "fogu:events"
```

- `events.EventEmitter()` → Emitter
- `e.on(event, fn) · e.once(event, fn)` → nil — Listeners receive every emitted argument (declare them all).
- `e.off(event, fn?) · e.removeAll(event?)` → nil
- `e.emit(event, ...args)` → bool — `true` when someone listened.
- `e.listeners(event) · e.eventNames() · e.hasListeners(event)` → int · list · bool — `listeners` is the number of listeners of the event (Node's `listenerCount`).

```fogu
import events from "fogu:events"
const bus = events.EventEmitter()
bus.on("order", (id, total) => print("order", id, "total", total))
bus.once("order", (id, total) => print("first order only:", id))
print(bus.emit("order", 1, 9.9))
print(bus.emit("order", 2, 15))
print(bus.emit("nobody-listens"), bus.eventNames())
```

output:

```text
order 1 total 9.9
first order only: 1
true
order 2 total 15
true
false [order]
```

## fogu:cron

```fogu
import cron from "fogu:cron"
```

Jobs run when the program calls `cron.tick()` (typically in its main loop). `tick()` runs the jobs that are due one after the other and returns when they have ended: two runs of a job never overlap, and a job slower than its interval skips the runs it missed instead of queuing them. A `tick()` with nothing due costs one comparison, whatever the number of jobs.

- `cron.every(interval, fn)` → CronJob — A job every `interval` (duration, ms or a str like `"2s"`; at least 1 ms). The interval is measured on the monotonic clock: setting the system clock does not make the job late or early, and on Linux and macOS time the machine spends asleep does not count (a `schedule` job follows the calendar instead). Returns the job (below).
- `cron.schedule(expression, fn)` → CronJob — 5-field cron expression (`"*/5 * * * *"`), evaluated in UTC : each field is a list of `*`, `n` or `a-b`, each with an optional `/step`; month and weekday names (`JAN`, `MON-FRI`); weekday 7 is Sunday; the macros `@yearly @monthly @weekly @daily @hourly`. When both day of month and day of week are restricted, a day matches either (as in Vixie cron). An invalid expression, one that never matches a date (`0 0 31 2 *`) or `L W # ?` stops the program.
- `cron.tick()` → int — Runs the jobs that are due; returns how many ran.
- `cron.list()` → list — Job names (`every(10ms)`, the cron expression…).
- `cron.clear()` → nil — Removes every job.
- `cron.stop()` → nil — Suspends every job: `tick()` runs nothing until `cron.start()`. The jobs stay registered.
- `cron.start()` → nil — Resumes after `stop()`. The runs missed meanwhile are not made up: each job waits its interval (or its next date) from now.
- `cron.restart()` → nil — Resumes, and every running job starts its wait over from now.
- `cron.reset()` → nil — Every job as if it had just been registered: running (also those stopped one by one), its wait starting now, `runs` back to 0.
- `cron.running()` → bool — False between `cron.stop()` and `cron.start()`.
- `job.stop() · job.start() · job.restart() · job.reset()` → nil — The same for one job: `stop` keeps it registered without running it; `start` runs it again, waiting from now (a job that is running keeps its cadence); `restart` starts its wait over from now; `reset` also puts `runs` back to 0. On a removed job they stop the program.
- `job.remove()` → bool — Removes the job; false when it was removed already. Fields: `job.name`, `job.running` (false while it or the scheduler is stopped), `job.runs` (how many times it ran), `job.removed`.

```fogu
import cron from "fogu:cron"
import time from "fogu:time"
let beats = 0
cron.every(10ms, () => { beats = beats + 1 })
cron.schedule("0 3 * * *", () => print("nightly backup"))
for i in 0..6 {
    cron.tick()
    time.delay(10ms)
}
print(beats >= 3, cron.list())

const job = cron.every(10ms, () => { beats = beats + 100 })
job.stop()                               // registered, but it does not run
time.delay(15ms)
cron.tick()
print(beats < 100, job.running, job.runs)
job.start()                              // waits its interval from now
time.delay(15ms)
cron.tick()
print(beats >= 100, job.runs)
cron.stop()                              // every job
print(cron.running(), job.running)
cron.clear()
```

output:

```text
true [every(10ms), schedule(0 3 * * *)]
true false 0
true 1
false false
```

## fogu:nats

```fogu
import nats from "fogu:nats"
```

NATS core protocol plus JetStream (streams, acknowledged publishing, pull consumers).

- `nats.connect(url | { url, user, pass, token, name, timeout })` → Nats · error — `nats://[user:pass@|token@]host:4222`, default `$NATS_URL`.
- `nc.publish(subject, data?, { headers, reply })` → nil · error — `data`: str, or any value as JSON.
- `nc.subscribe(subject, { queue, max })` → Subscription — Wildcards `*` and `>`; queue groups split the messages.
- `sub.next(timeout?) · sub.tryNext() · sub.unsubscribe()` → Message · nil
- `nc.request(subject, data?, { timeout, headers })` → Message · error — No responders → error value.
- `nc.flush() · nc.close() · nc.connected · nc.server`
- `msg.subject · .data · .headers · .reply · .json() · .respond(data)`

### JetStream

- `nc.jetstream({ prefix, timeout })` → JetStream
- `js.addStream({ name, subjects, storage, max_msgs, max_age, … })` → map · error — NATS stream config (snake_case keys).
- `js.updateStream(cfg) · js.streamInfo(name) · js.deleteStream(name) · js.purgeStream(name)`
- `js.publish(subject, data, { msgId, headers, timeout })` → { stream, seq, duplicate } — `msgId` deduplicates.
- `js.consumer(stream, { durable, filter, ackWait, deliver, maxDeliver })` → Consumer · error — A durable pull consumer.
- `consumer.fetch(batch = 1, expires = 5s)` → list — Up to `batch` messages.
- `msg.ack() · msg.nak(delay?) · msg.term() · msg.inProgress()` → nil — `msg.seq`, `msg.delivered`, `msg.stream`.

```fogu
import nats from "fogu:nats"
const nc = nats.connect("nats://127.0.0.1:4222")?
const sub = nc.subscribe("orders.*")
nc.publish("orders.created", { id: 1 })
print(sub.next(1s)?.json())

const svc = nc.subscribe("math.double")
fg fn() { const req = svc.next()?; req.respond(str(int(req.data) * 2)) }()
print(nc.request("math.double", "21")?.data)

const js = nc.jetstream()
js.addStream({ name: "TASKS", subjects: ["tasks.>"] })?
print(js.publish("tasks.email", { to: "ana@x.com" }, { msgId: "t1" })?)
const c = js.consumer("TASKS", { durable: "workers" })?
for msg in c.fetch(10, 1s)? { print(msg.subject, msg.seq); msg.ack() }
```

output (with a NATS server, -js):

```text
{id: 1}
42
{duplicate: false, seq: 1, stream: TASKS}
tasks.email 1
```

### fogu() — the high-level layer

The same API as the usual `nats.js` wrapper (KV stores, `sub`/`pub` with handlers, services with auth, commands); it interoperates with it — same KV buckets, same `service: ` subjects and error payloads. Data: nil is sent empty, a string as is, the rest as JSON; received data is parsed as JSON when it can be. Handlers run as `fg` tasks.

- `nats.fogu(url | config) · nc.fogu()` → NatsFogu · error — Connects (or wraps an open connection).
- `f.store.createKV(name, fn?(entry), { history = 5, ttl })` → NatsKv · error — A JetStream KV bucket (`KV_name`). With `fn`: a watch — the last value of each key, then every change: `{ bucket, key, value, operation: PUT|DEL|PURGE, revision }`; returning `false` stops it.
- `f.store.kv(name) → create(key, data) · set · get · del · keys` — `create` → false when the key exists. Using a store before `createKV` is an error value.
- `f.sub({ topic }, fn(data), { queue }) · f.pub({ topic }, data)` → nil
- `f.service(name, fn(input), auth?(headers), { queue })` → nil — On `service:name`. `headers.get(n) · has(n)`. A falsy auth answers `{ error: "unauthorized", data: nil }`; a failing handler `{ error: "internal_error", data: nil }`; `nil` answers `{}`.
- `f.command(name, data = {}, headers = {}, { timeout = 5000 ms })` → value · error — No service → error value.
- `f.connect(newConfig?) · f.close() · f.connection` — `connection` is the underlying `Nats`.

```fogu
import nats from "fogu:nats"
const f = nats.fogu("nats://127.0.0.1:4222")?
f.store.createKV("config", fn(e) { print("watch", e.operation, e.key, e.value) })?
const kv = f.store.kv("config")
kv.set("theme", { dark: true })?
print(kv.get("theme")?, kv.create("theme", 1)?, kv.keys()?)
f.sub({ topic: "orders.*" }, fn(data) { print("order", data) })
f.pub({ topic: "orders.new" }, { id: 1 })
f.service("math.double", fn(x) { return x * 2 }, fn(h) { return h.get("token") == "s3cret" })
print(f.command("math.double", 21, { token: "s3cret" })?)
print(f.command("math.double", 21)?)
```

output (with nats-server -js):

```text
watch PUT theme {dark: true}
{dark: true} false [theme]
order {id: 1}
42
{data: nil, error: unauthorized}
```

## fogu:rabbitmq

```fogu
import rabbitmq from "fogu:rabbitmq"
```

RabbitMQ (AMQP 0-9-1, own client on the runtime's networking; `amqps://` uses TLS). Publishing waits for the broker's confirmation. A channel closed by an error (for example declaring a queue with other options) is reopened on the next call.

- `rabbitmq.connect(url?)` → RabbitMQ · error — `amqp://user:pass@host:5672/vhost`, default `$AMQP_URL`.
- `mq.exchange(name, kind = "direct", { durable, autoDelete, internal, arguments })` → nil · error — `direct fanout topic headers`.
- `mq.queue(name = "", { durable, exclusive, autoDelete, ttl, maxLength, deadLetter, passive })` → { name, messages, consumers } — "" gives a server-named queue.
- `mq.bind(queue, exchange, key = "") · mq.unbind(…)` → nil · error
- `mq.publish(exchange, key, data, { persistent, headers, contentType, correlationId, replyTo, messageId, expiration, priority, mandatory })` → nil · error — Maps are sent as JSON.
- `mq.send(queue, data, opts?)` → nil · error — Through the default exchange.
- `mq.get(queue, { noAck })` → Message · nil
- `mq.consume(queue, { prefetch = 10, noAck, exclusive, tag })` → Consumer — `next(timeout?)`, `tryNext()`, `cancel()`.
- `msg.data · .json() · .routingKey · .exchange · .headers · .redelivered · …` — Properties: `contentType correlationId replyTo messageId type persistent`.
- `msg.ack() · msg.nack({ requeue = true }) · msg.reject({ requeue })` → nil
- `mq.purge(queue) · mq.deleteQueue(name) · mq.deleteExchange(name) · mq.close()`

```fogu
import rabbitmq from "fogu:rabbitmq"
const mq = rabbitmq.connect("amqp://guest:guest@127.0.0.1:5672/%2f")?
mq.exchange("shop", "topic", { durable: true })?
mq.queue("emails", { durable: true })?
mq.bind("emails", "shop", "order.*")?
mq.publish("shop", "order.created", { id: 7 }, { persistent: true })?
const worker = mq.consume("emails", { prefetch: 5 })?
const msg = worker.next(2s)?
print(msg.routingKey, msg.json(), msg.persistent)
msg.ack()
```

output (with RabbitMQ):

```text
order.created {id: 7} true
```

## fogu:mqtt

```fogu
import mqtt from "fogu:mqtt"
```

MQTT 3.1.1 and 5 (own client on the runtime's networking) with automatic reconnection (subscriptions are restored). QoS 0/1/2, retained messages, wills; with `version: 5` also message properties, subscription options and reason codes.

- `mqtt.connect(url?, { clientId, username, password, keepAlive, clean = true, will, timeout, version = 3, sessionExpiry })` → Mqtt · error — `mqtt://` or `mqtts://`; `will: { topic, payload, qos, retain }`; `version: 5` speaks MQTT 5. A refused connection is an error with the broker's reason.
- `m.publish(topic, data, { qos = 0, retain })` → nil · error — QoS 1/2 wait for the broker's acknowledgement.
- `MQTT 5 publish options: { contentType, responseTopic, correlationData, messageExpiry, userProperties }` — Ignored on 3.1.1.
- `m.subscribe(filter | [filters], { qos, noLocal, retainAsPublished, retainHandling }) · m.unsubscribe(…)` → nil · error — `+` one level, `#` the rest; the last three are MQTT 5.
- `m.next(timeout?) · m.tryNext()` → Message · nil — `{ topic, data, qos, retain, json(), matches(filter) }`; MQTT 5 adds `contentType responseTopic correlationData messageExpiry userProperties`.
- `m.connected · m.clientId · m.version · m.subscriptions · m.close()`
- `mqtt.matches(filter, topic)` → bool

```fogu
import mqtt from "fogu:mqtt"
const m = mqtt.connect("mqtt://127.0.0.1:1883", { clientId: "monitor" })?
m.subscribe("home/+/temperature", { qos: 1 })?
m.publish("home/kitchen/temperature", "21.5", { qos: 1, retain: true })?
const msg = m.next(2s)?
print(msg.topic, msg.data, msg.qos, msg.matches("home/#"))
print(mqtt.matches("a/+/c", "a/b/c"))
```

output (with an MQTT broker):

```text
home/kitchen/temperature 21.5 1 true
true
```

## fogu:broker

```fogu
import broker from "fogu:broker"   // also "fogu:mq"
```

The Fogu broker inside the runtime: key/value store with TTLs, channels, pub/sub with wildcard topics (`chat.*`, `chat.**`), RPC (`act`/`call`), API keys with scoped permissions, persistence (SurrealKV), clusters and a web management UI (`b.admin`). It speaks the FoguMQ wire protocol, so the Bun, Go, Rust and Python clients (`fogu/client/`) and [fogu:fogumq](#fogufogumq) talk to it. The inline client has the same API as a fogumq client, over an in-memory pipe.

- `broker.start(addr = "127.0.0.1:7222", { token, db, node, peers, secret, log, purgeEvery = 60s })` → Broker · error — `token`: the root token (default `$FOGU_ROOT_TOKEN` or a random one). `db`: a SurrealKV folder (KV and API keys survive restarts, written in order by a background writer); in memory without it. A redb file of an earlier version is converted (kept as ` .redb.bak`). Also `broker.broker(…)` / `mq.broker(…)`.
- `b.client({ token, requestTimeout })` → FoguMQ — The inline client (root by default): `kv`, `channel(n).join/send/onMessage/sub/pub/act/call`, `apikeys`.
- `b.admin(port | "host:port", { user = "admin", password = b.token, host, title, theme })` → { url, port } · error — The management UI (fogu:web + [fogu:topcoat](#fogutopcoat)): a sign-in page (session cookie; HTTP basic auth also works for scripts), a live overview with traffic per second and trend lines, channels with their members, a key-value browser/editor and API keys (create, copy the token once, revoke), light/dark themes. `theme`: `system` (default), `light`, `dark`. Keep the program alive with `Fogu.signal.wait()`.
- `b.inspect() · b.keys({ prefix, limit = 200 })` → map · list — `inspect`: `{ node, address, started, clients, channels: [{ name, members }], topics: [{ pattern, subscribers }], actions, remoteActions: [{ method, node }], peers, keys, apiKeys, messages, publications, calls, pendingCalls, persistent }`. `keys` → `[{ key, value, ttl }]` (ttl in seconds).
- `b.stats() · b.close() · b.url · b.address · b.port · b.node · b.token` — `stats()`: `{ node, clients, channels, topics, actions, remoteActions, peers, keys }`. `close()` ends every connection and releases the db.
- `broker.connect(url, opts)` → FoguMQ · error — A remote broker (same as `fogumq.connect`).
- `cluster: { node, peers: [addr…], secret }` — Nodes link to the `peers` they are given (one side is enough) and authenticate with `secret` (default: the token). Channel messages and publications reach every node; `call` goes to the node that registered the method; KV writes made while the nodes are linked are copied to every node (last write wins; `incr` is atomic per node; there is no catch-up of older keys).

```fogu
import broker from "fogu:broker"
const b = broker.start("127.0.0.1:0", { token: "root1", node: "n1" })?
const c = b.client()
c.kv.set("visits", 10)?
print(c.kv.incr("visits")?)
const room = c.channel("chat")
const svc = room.act("add")?
fg fn() {
    while true {
        const r, err = svc.next()
        if err != nil { break }          // the broker closed
        r.reply(r.params.a + r.params.b)
    }
}()
print(room.call("add", { a: 1, b: 2 })?)
const sub = room.sub("news")?
room.pub("news", { id: 1 })?
print(sub.next(1s))

// a second node: RPC, publications and KV writes cross the link
const n2 = broker.start("127.0.0.1:0", { token: "root1", node: "n2", peers: [b.address] })?
Fogu.sleep(300ms)
const c2 = n2.client()
c.kv.set("shared", "from n1")?          // written while the nodes are linked
Fogu.sleep(100ms)
print(c2.channel("chat").call("add", { a: 20, b: 22 })?, c2.kv.get("shared")?)
print(n2.stats().remoteActions)
n2.close()
b.close()
```

output:

```text
11
3
{data: {id: 1}, topic: chat/news}
42 from n1
[chat/add]
```

## fogu:kafka

```fogu
import kafka from "fogu:kafka"
```

Apache Kafka (and Redpanda) in pure Rust (rskafka): topics, producing and consuming, compression, TLS and SASL. Values: a string is sent as UTF-8, other values as JSON; received records have `value` as text. Without a `partition`, records with a key go to `hash(key) % partitions` (same key, same order), the others round-robin. Consumers keep their own offsets — Kafka consumer groups (coordinated rebalancing, offsets stored in Kafka) are not supported.

- `kafka.connect(brokers, { clientId, tls: true | { ca }, sasl: { mechanism, username, password }, timeout = 10s })` → Kafka · error — `brokers`: a list or `"h1:9092,h2:9092"`. SASL: `PLAIN SCRAM-SHA-256 SCRAM-SHA-512`.
- `k.topics() · k.createTopic(name, { partitions = 1, replication = 1 }) · k.deleteTopic(name) · k.offsets(topic)` — `createTopic` → false if it existed; `offsets` → `{ partition: { earliest, latest } }`.
- `k.send(topic, value, { key, headers, partition, compression })` → { partition, offset } · error — `compression`: `none gzip lz4 snappy zstd`.
- `k.sendBatch(topic, [value | { value, key, headers }], { partition, compression })` → list · error
- `k.consumer(topic, { from = "latest" | "earliest" | offset, partitions, maxWait = 500ms, maxBytes })` → KafkaConsumer · error
- `c.next(timeout = 1s) · c.poll(timeout = 1s) · c.seek(partition, offset) · c.offsets · c.close()` — `next` → a record or nil; `poll` → the records that arrived.
- `record.topic · partition · offset · key · value · headers · timestamp · json() · bytes()`

```fogu
import kafka from "fogu:kafka"
const k = kafka.connect(["localhost:9092"])?
k.createTopic("orders", { partitions: 3 })?
const c = k.consumer("orders", { from: "earliest" })?
print(k.send("orders", { id: 1, total: 9.5 }, { key: "client-7", headers: { source: "fogu" } })?)
const r = c.next(3s)?
print(r.key, r.json(), r.headers)
```

output (with Kafka 3.9):

```text
{offset: 0, partition: 2}\nclient-7 {id: 1, total: 9.5} {source: fogu}
```

## fogu:fogumq

```fogu
import fogumq from "fogu:fogumq"
```

Client of the Fogu broker (binary protocol, JSON payloads): key/value store, channels, pub/sub, RPC and API keys. Methods that wait for the server let the other `fg` tasks run.

- `fogumq.connect("fogu://token@host:port", { timeout, requestTimeout })` → FoguMQ · error — Fields `connected authenticated isRoot url`; `ping() close()`.
- `mq.kv.get(key) · set(key, value, ttl?) · del(key) · exists(key) · incr(key, n?) · decr(key, n?)` → value · error — `get` gives nil for a missing key.
- `mq.channel(name)` → Channel — `join(alias?) leave() send(data) members() list()`.
- `channel.onMessage()` → Listener — `next(timeout?)` → `{ channel, data, ... }`; `tryNext() close()`.
- `channel.subscribe(topic) · channel.publish(topic, data)` → Subscription · error — Topics live under the channel: `name/topic`. Short forms: `sub`, `pub`.
- `channel.act(method)` → Service · error — `next()` → Request with `method params reply(result) fail(msg)`.
- `channel.call(method, params?, timeout?)` → value · error
- `mq.apikeys.create(name, { channels, kv, topics, rpc }) · delete(id) · get(id) · list()` → value · error — Root token only.

```fogu
import fogumq from "fogu:fogumq"
const mq = fogumq.connect(Fogu.env.FOGUMQ_URL)?
mq.kv.set("visits", 1)?
print(mq.kv.incr("visits")?)
const room = mq.channel("calc")
const svc = room.act("sum")?
fg fn() { const r = svc.next(); r.reply(r.params.reduce((a, n) => a + n, 0)) }()
print(room.call("sum", [1, 2, 3])?)
```

output (with a Fogu broker):

```text
2
6
```

## fogu:foguMQ-client

```fogu
import mqc from "fogu:foguMQ-client"
```

Client of the FlowMQ v6 wire protocol (length-prefixed binary frames): numbered channels, pub/sub with wildcard topics (`*` one token, `>` the rest), RPC, job queues and API keys. Each method sends exactly one protocol frame. The socket runs on the shared I/O runtime; methods that wait for the broker let the other `fg` tasks run, so one task can answer the requests another makes. Messages, requests and jobs are queued in `Subscription` / `Service` / `Worker` objects. Network and broker failures are `error` values. Payloads: a str is sent as is, any other value as JSON; received payloads are strs (use `json.parse`). `FLOWMQ_DEBUG=1` prints protocol errors to stderr.

### Connection and channels

- `mqc.connect("flowmq://token@host:7222?namespace=…", { timeout, requestTimeout, clientId, autoReconnect })` → FoguMQClient · error — URL query: `clientId namespace requestTimeout connectTimeout reconnectBackoff` (ms) `maxFrame maxChannels autoReconnect`. Defaults: port 7222, timeouts 5s. With `autoReconnect` the client reconnects and re-opens its channels, subscriptions, services and workers.
- `mq.connected · namespace · authMode · keyId · sessionId · url` — From the broker's HELLO_OK. `authMode`: `master`, an API key mode, or `unknown`.
- `mq.channelOpen(ch) · mq.channelClose(ch)` → nil · error — Channels are ints 1..65535 and must be open before use; opening one twice is an error.
- `mq.close()` → nil — Sends CLOSE and ends the connection.

### Pub/sub

- `mq.subscribe(ch, pattern, group?)` → Subscription · error — `next(timeout?)` → `{ topic, group, data }` (nil after the timeout); `tryNext()`; fields `pattern group channel pending`; `close()` unsubscribes.
- `mq.unsubscribe(ch, pattern, group?)` → nil · error
- `mq.publish(ch, topic, data)` → nil · error — Fire and forget.
- `mq.publishSync(ch, topic, data)` → nil · error — Waits for the broker's ACK.

### RPC

- `mq.serve(ch, service, topic)` → Service · error — `next(timeout?)` → Request with `service topic data answered` and `reply(data) fail(msg)`. A request dropped without an answer fails on the caller's side. `close()` unserves.
- `mq.unserve(ch, service, topic)` → nil · error
- `mq.request(ch, service, topic, data)` → str · error — The reply payload; a `fail` or a missing handler is a broker error.

### Job queues

- `mq.registerWorker(ch, queue, { filter = ">", prefetch = 1, visibility = 30s })` → Worker · error — `next(timeout?)` → Job with `id attempt deadline queue type data channel done`. `close()` sends WORKER_OFF.
- `job.ack() · job.nack({ requeue = true, delay, reason }) · job.extend(duration)` → nil — A job dropped without an answer is nacked and requeued.
- `mq.workerOff(ch, queue)` → nil · error
- `mq.enqueue(ch, queue, type, data, { jobId, priority, delay, retries, ttl })` → { jobId, seq } · error — `delay` and `ttl`: durations or ms.

### API keys

- `mq.apikeyCreate(ch, name, permissions, labels?)` → { id, token, permissions } · error — `permissions` is sent as JSON, e.g. `{ channels, services, queues, publish, subscribe, worker, enqueue }`; the key is created in the client's namespace.
- `mq.apikeyRevoke(ch, id) · mq.apikeyGet(ch, id) · mq.apikeyList(ch)` → nil · str · str · error — `get`/`list` return the broker's JSON text. All API key operations need a master token.

```fogu
import mqc from "fogu:foguMQ-client"
import json from "fogu:json"
const mq = mqc.connect(Fogu.env.FLOWMQ_URL)?
mq.channelOpen(1)?
mq.channelOpen(2)?
const sub = mq.subscribe(2, "orders.>")?
mq.publishSync(1, "orders.created", { id: 42 })?
print(json.parse(sub.next(2s).data))
const svc = mq.serve(2, "users", "get")?
fg fn() { const r = svc.next(); r.reply("user " + r.data) }()
print(mq.request(1, "users", "get", "42")?)
const jobs = mq.registerWorker(2, "emails")?
mq.enqueue(1, "emails", "welcome", "ana@example.com")?
const job = jobs.next(5s)
print(job.type, job.data)
job.ack()
mq.close()
```

output (with a FlowMQ v6 broker):

```text
{id: 42}
user 42
welcome ana@example.com
```

## fogu:bullmq

```fogu
import bullmq from "fogu:bullmq"
```

Job queues on Redis, wire-compatible with [BullMQ](https://docs.bullmq.io) for Node.js v5 (on the `bullmq-rs` crate): Fogu and Node producers and workers can share the same queues, and dashboards such as Bull Board see them. The worker owns locks, stalled-job recovery, retries with backoff, concurrency and rate limits; each job is handed to the program, which finishes it with `complete` or `fail`. Redis failures are `error` values.

### Queue

- `bullmq.queue(name, { connection, prefix = "bull" })` → BullQueue · error — `connection` is a `redis://` / `rediss://` URL (default `$REDIS_URL` or `redis://127.0.0.1:6379`).
- `q.add(name, data, opts?)` → job · error — Options: `delay attempts backoff: { type: "fixed" | "exponential", delay, max } priority jobId ttl deduplication: { id, ttl }`.
- `q.addBulk([{ name, data, opts }])` → list · error
- `q.getJob(id) · q.getJobs(states, start = 0, end = -1, asc = false)` → job | nil · list — A job: `{ id name data state timestamp attemptsMade progress processedOn finishedOn failedReason returnvalue opts }`.
- `q.counts() · q.count()` → map · int — Per state: `wait active delayed prioritized completed failed paused waiting-children`.
- `q.upsertJobScheduler(id, { every | pattern, tz, limit, immediately }, { name, data, opts })` → job · error — Repeatable jobs (cron `pattern` or `every` duration).
- `q.removeJobScheduler(id)` → bool · error
- `q.pause() · resume() · isPaused() · drain() · remove(id) · clean(grace, limit, state) · obliterate({ force }) · getJobLogs(id)`

### Worker and events

Limitation: the worker of `bullmq-rs` publishes `completed` events with an empty return value; `q.getJob(id).returnvalue` has the value given to `complete`.

- `bullmq.worker(name, { connection, prefix, concurrency = 1, lockDuration, maxStalledCount, limiter: { max, duration } })` → BullWorker · error
- `w.next(timeout?) · w.tryNext()` → BullJob | nil · error — Waits cooperatively (other `fg` tasks keep running); nil on timeout or after `close()`.
- `job.complete(value?) · job.fail(reason)` → nil — `fail` retries the job while `attempts` remain. A job dropped without an answer fails.
- `job.progress(value) · job.log(text)` → nil — Fields are those of the job map, plus `done`.
- `w.pause() · w.resume() · w.close() · w.running · w.pending`
- `bullmq.events(name, { connection, prefix, lastEventId })` → BullEvents · error — `next(timeout?)` → `{ event, jobId, id, … }` (`added waiting active progress completed failed delayed stalled removed`).

```fogu
import bullmq from "fogu:bullmq"
const conn = { connection: "redis://127.0.0.1:6379" }
const q = bullmq.queue("emails", conn)?
q.add("welcome", { to: "ana@x.com" }, { attempts: 3, backoff: { type: "exponential", delay: 1s } })?
const w = bullmq.worker("emails", { connection: conn.connection, concurrency: 4 })?
while true {
    const job = w.next()?
    print(job.name, job.data.to, job.attemptsMade)
    job.progress(50)
    job.complete({ sent: true })          // or job.fail("smtp down") → retried
}
```

output (with Redis):

```text
welcome ana@x.com 0
```

## fogu:mail

```fogu
import mail from "fogu:mail"
```

E-mail over SMTP (presets for Gmail, Outlook, Office 365, Yahoo, iCloud, Zoho, Fastmail, AOL, GMX, Amazon SES, Mailtrap, Mailpit) or the HTTP APIs of Resend, SendGrid, Mailgun, Postmark, Brevo, MailerSend and Mailjet. The SMTP client and the MIME builder are Fogu's own (STARTTLS, implicit TLS, AUTH PLAIN/LOGIN, attachments, inline images, UTF-8 headers). The `console` provider only prints (development and tests).

- `mail.connect({ provider, … } | url)` → Mailer — No connection is made yet.
- `mail.providers` → list — The names accepted by `provider`.
- `SMTP: { provider: "gmail" | "smtp" | …, host, port, secure, user, password, region }` — `secure`: `tls` (465), `starttls` (587), `none`; URLs `smtp://user:pass@host:587`, `smtps://…`.
- `APIs: { provider: "resend" | "sendgrid" | …, apiKey, domain, region, baseUrl }` — `apiKey` defaults to `$RESEND_API_KEY`, `$SENDGRID_API_KEY`…; Mailgun needs `domain`, Mailjet `apiSecret`.
- `common: { from, timeout }` — Default sender.
- `mailer.send(message)` → { id, provider } · error — A rejected message, a bad address or a network failure is an error value.
- `mailer.sendMany([messages])` → list · error
- `mailer.verify()` → bool · error — SMTP: connects and authenticates.
- `mailer.render(message)` → str — The RFC 5322 text that SMTP would send.
- `message: { from, to, cc, bcc, replyTo, subject, text, html, attachments, headers }` — Addresses: `"a@x.com"`, `"Ana "`, `{ name, email }` or a list.
- `attachment: { filename, content | path, contentType, cid, encoding }` — `content`: str or list of bytes; `cid` makes it inline (` `).

```fogu
import mail from "fogu:mail"
const mailer = mail.connect({ provider: "console", from: "Shop <shop@example.com>" })?
const r = mailer.send({
    to: ["ana@example.com", { name: "Bob", email: "bob@example.com" }],
    subject: "Your order",
    text: "Thanks for buying!",
    attachments: [{ filename: "invoice.csv", content: "item,price\nbook,10\n" }],
})?
print(r)
const gmail = mail.connect({ provider: "gmail", user: "me@gmail.com", password: "app-password" })?
print(gmail.host, gmail.port, gmail.secure)
const _, err = mailer.send({ to: "not-an-address", subject: "x", text: "x" })
print(err)
```

output:

```text
--- mail ---
From: Shop <shop@example.com>
To: ana@example.com, Bob <bob@example.com>
Subject: Your order
Attachment: invoice.csv (text/csv, 19 bytes)

Thanks for buying!
---
{id: console-1, provider: console}
smtp.gmail.com 587 starttls
error: mail: invalid address 'not-an-address' in 'to'
```

## fogu:ai

```fogu
import ai from "fogu:ai"
```

LLMs over HTTP: OpenAI-compatible APIs (OpenAI, Groq, OpenRouter, DeepSeek, Mistral, xAI, Together, Fireworks, Perplexity, Ollama, LM Studio), Anthropic and Google Gemini — chat, streaming, tools, agents, embeddings, and MCP: serve tools, resources and prompts to Claude and other clients, or use any MCP server's tools in an agent. Keys default to `$OPENAI_API_KEY`, `$ANTHROPIC_API_KEY`, `$GEMINI_API_KEY`…

### Client

- `ai.client({ provider, model, apiKey, baseUrl, timeout, headers, maxTokens } | "provider/model")` → AiClient — Provider `compatible` + `baseUrl` for any OpenAI-style server.
- `client.chat(prompt | { messages, prompt, system, model, temperature, maxTokens, topP, stop, tools, toolChoice, json })` → map · error — `{ text, toolCalls, finishReason, usage: { inputTokens, outputTokens }, model, message }`.
- `client.stream(same)` → AiStream · error — The answer a piece at a time, as a stream: `for piece in s`, or `stream.from(s)` for the operators of [fogu:stream](#fogustream) — `stream.from(s).pipe(dest)` sends the answer to a WebSocket, a chan or a `web.stream()` response as it comes. Also `next(timeout?)` → the next piece of text or nil at the end; `collect()` → like `chat`; `close()` stops reading (so does `take(n)`); fields `text done result error`.
- `client.models()` → list · error — `[{ id, name }]`.
- `client.embed(text | [texts], { model })` → list · error — Vectors (OpenAI-style and Gemini).
- `message: { role: "system" | "user" | "assistant" | "tool", content, toolCalls, toolCallId, name }` — `result.message` can be appended to continue the conversation.

### Tools and agents

A tool that returns an `error` value sends `error: …` back to the model, which can recover.

- `ai.providers` → list — The names accepted by `provider`.
- `ai.tool(name, description, parameters, run?)` → map — `parameters` is a JSON schema; also a plain map `{ name, description, parameters, run }`.
- `ai.agent({ client, model, instructions, tools, maxSteps = 10, temperature, maxTokens, memory, onStep })` → Agent — Tools need `run(args)`.
- `agent.run(input)` → map · error — Calls the model and the tools until it answers: `{ text, steps, messages, usage, finishReason }`.
- `agent.reset() · agent.history` — With `memory: true` the conversation continues across runs.

```fogu
import ai from "fogu:ai"
const llm = ai.client({ provider: "anthropic" })?          // $ANTHROPIC_API_KEY
print(llm.chat("Say hi in Portuguese, one word")?.text)

const s = llm.stream("Count to 3")?                         // a stream: the pieces as they come
for piece in s { Fogu.write(piece) }
print()
// with fogu:stream (import stream from "fogu:stream"): the answer sent on as it comes
//   stream.from(llm.stream("Tell a story")?).pipe(ws)      a WebSocket, a chan, a web.stream() response

const weather = ai.tool("weather", "Current temperature of a city",
    { type: "object", properties: { city: { type: "string" } }, required: ["city"] },
    (args) => ({ city: args.city, celsius: 21 }))
const agent = ai.agent({ client: llm, instructions: "Use the tools", tools: [weather] })
const answer = agent.run("Is it warm in Lisbon?")?
print(answer.text)
print(answer.steps[0].toolCalls[0].name, answer.steps[0].toolCalls[0].arguments)
```

output (the model's words vary):

```text
Olá
1, 2, 3
Yes — it is 21 °C in Lisbon, a pleasant temperature.
weather {city: Lisbon}
```

### MCP servers and clients

- `ai.mcpServer({ name, version, title, instructions })` → McpServer — A [Model Context Protocol](https://modelcontextprotocol.io) server (protocol 2025-06-18, also 2025-03-26 and 2024-11-05) that Claude Desktop, Claude Code, IDEs and agents can use.
- `server.tool(ai.tool(…)) · server.tool(name, description, schema, run)` → McpServer — A tool; `run(args)` returns a value (sent as text, maps also as `structuredContent`) or an `error` (sent as `isError`). It may also return a **stream** — the answer of `client.stream(…)`, a [fogu:stream](#fogustream), a readable: it is read to its end and joined as the result, and a client that asked for progress gets each piece as it comes (over stdio; the HTTP transport answers once). A runtime error in a tool is reported to the client, the server keeps running.
- `server.resource(uri, { name, description, mimeType }, fn() → text) · server.prompt(name, { description, arguments: [{ name, required }] }, fn(args) → text | [{ role, text }])` → McpServer
- `server.serveStdio()` → nil — Serves on stdin/stdout until stdin closes — the transport of local servers. Do not `print` anything else in this mode (use `log` on stderr).
- `server.listen(port, { path = "/mcp", host = "127.0.0.1", token, origins })` → int · error — Streamable HTTP (JSON answers). `token` requires `Authorization: Bearer`; requests from browsers are only accepted from `localhost` or `origins`.
- `server.handle(message)` → map · list · nil — One JSON-RPC message (str or map) → the answer: tests, or another transport.
- `ai.mcpClient({ command, args, env, cwd, stderr } | { url, headers }, { timeout = 30s })` → McpClient · error — Starts a local server (stdio) or connects to a remote one (Streamable HTTP, JSON or SSE answers); fields `serverInfo protocolVersion capabilities instructions closed`.
- `mcp.notifications()` → McpNotifications — What the server sends without being asked — progress, log messages, lists that changed — as a stream of `{ method, params }`: `for n in mcp.notifications()`, `stream.from(…)`, `next(timeout?)`, `close()`; it ends when the client closes. Nothing is kept before it is asked for; at most 1024 wait to be read. `callTool(name, args, { progress: true })` (or a token of your own) asks the server to report the progress of that call there (`notifications/progress`, with `params.progressToken`).
- `mcp.listTools() · callTool(name, args, { progress }?) · listResources() · readResource(uri) · listPrompts() · getPrompt(name, args) · ping() · close()` — `callTool` → the structured result, else the text; a tool's `isError` is an error value.
- `mcp.tools()` → list — The server's tools as `ai.tool` values: `ai.agent({ client, tools: mcp.tools()? })` lets a model use any MCP server.

```fogu
import ai from "fogu:ai"
import json from "fogu:json"

const mcp = ai.mcpServer({ name: "notes", version: "1.0.0" })
mcp.tool("add", "Adds two numbers", { type: "object", properties: { a: { type: "number" }, b: { type: "number" } } },
    (args) => args.a + args.b)
mcp.resource("notes://today", { name: "Today" }, () => "- ship MCP")

// what a client sends (mcp.serveStdio() or mcp.listen(8000) serve it for real)
const call = (method, params) => mcp.handle({ jsonrpc: "2.0", id: 1, method: method, params: params })
print(call("initialize", { protocolVersion: "2025-06-18" }).result.serverInfo)
print(json.stringify(call("tools/call", { name: "add", arguments: { a: 2, b: 3 } }).result.content))
print(call("resources/read", { uri: "notes://today" }).result.contents[0].text)
```

output:

```text
{name: notes, version: 1.0.0}
[{"text":"5","type":"text"}]
- ship MCP
```

## fogu:ssh

```fogu
import ssh from "fogu:ssh"
```

Commands, file copies and tunnels over the system's OpenSSH client (key or password).

- `ssh.connect("user@host:port" | { host, user, port, key, password, strictHostKey, knownHosts, timeout, options, jump })` → Ssh · error — Checks the connection; `strictHostKey` defaults to `accept-new`; `jump` (another connection or `"user@host"`) goes through a bastion with that connection's key and settings. `options`: extra `-o` settings (`{ ServerAliveInterval: 15 }`); values with spaces — a `knownHosts` in `Application Support` — are quoted for ssh. On Windows, in a program without a console (the desktop host), ssh starts without a console window.
- `s.run(command, { input })` → { ok, code, stdout, stderr } · error — A non-zero exit code is not an error.
- `s.upload(local, remote) · s.download(remote, local)` → nil · error — scp, folders included.
- `s.forward(localPort | 0, host, port, { bind })` → Tunnel · error — `-L`: a local port that reaches `host:port` through the server. Returns once the local port accepts connections (other tasks keep running meanwhile); a local port already in use, or ssh exiting first, is an error value with ssh's message (`bind [127.0.0.1]:5433: Address already in use`…). `0` picks a free port. `bind`: the local address to listen on (default ssh's `localhost`; `"0.0.0.0"` or `"*"` for every interface).
- `s.reverse(remotePort | 0, host, localPort, { bind })` → Tunnel · error — `-R`: a port on the server that reaches a local service. Returns once the server accepted the forward; a port the server refuses (already taken) is an error value. With `0` the server picks the port: `tunnel.port` is the one it allocated. `bind`: the address on the server (the server's `GatewayPorts` decides whether a non-loopback one is honoured; give `"127.0.0.1"` to avoid a forward that silently binds only `[::1]` when the IPv4 port is taken).
- `tunnel.port · .localPort · .remotePort · .kind · .target · .via · .bind · .alive() · .pid() · .close()` — `kind` is `"local"` or `"remote"`; `pid()` is the ssh process (nil once closed; on macOS its small `sh` watcher: ending either ends the tunnel). A tunnel is closed by `close()`, when the value is dropped and when the program ends in any way (`process.exit`, an uncaught error, a closed window): Linux `PR_SET_PDEATHSIG`, macOS a watcher on a pipe, Windows a kill-on-close job. ssh's stdout is not inherited (`fogu x.fg | head` ends).
- `s.mount(remote, local, { readonly, keep, options, tunnel, jump })` → Mount · error — Like sshfs: the remote folder appears as a local folder. Uses the connection's user, port, key (or password, sent on stdin), `knownHosts` and `strict`; `options` are extra `-o` sshfs options. Needs `sshfs` (Linux: `apt install sshfs`; macOS: macFUSE + sshfs; or `$FOGU_SSHFS`). `tunnel`: through an open `s.forward(…)`; `jump`: through a bastion. Unmounted when the program ends — also on Ctrl+C/SIGTERM — unless `keep`. Windows: SSHFS-Win (+ WinFsp), the local side is a drive letter (`"X:"`), only `%USERPROFILE%\.ssh\id_rsa` or a password, no `readonly`.
- `mount.path · .remote · .host · .mounted · .unmount()` — A missing remote folder, a refused key or a busy mount point is an error value.
- `s.shell({ pty, shell = "sh", cwd, env })` → SshShell · error — One persistent remote shell: `sh.run(cmd, { timeout })` → `{ ok, code, stdout, stderr }` keeps the working directory and variables between commands (one command at a time per shell).
- `sh.send(text) · sh.expect(text | regex, { timeout = 30s }) · sh.read({ timeout = 200ms }) · sh.alive() · sh.close()` — Expect-style control of programs that ask questions; with `pty: true` the remote side gets a terminal (sudo prompts…).
- `s.interactive(command?)` → int · error — Hands the user's terminal to the remote shell (`ssh -t`); returns its exit code.
- `FOGU_SSH` — The ssh client to use (another build, a wrapper).
- `s.close()` → nil

```fogu
import ssh from "fogu:ssh"
import fs from "fogu:fs"
const s = ssh.connect("deploy@server.example.com:22", { key: "~/.ssh/id_ed25519" })?
print(s.run("uname -s")?.stdout.trim())
s.upload("dist/app", "/srv/app")?
const db = s.forward(0, "127.0.0.1", 5432)?          // the server's PostgreSQL, locally
print("postgres://app@127.0.0.1:" + str(db.localPort) + "/app")
db.close()
const _, busy = s.forward(8080, "127.0.0.1", 80, { bind: "127.0.0.1" })
print(busy)                                          // 8080 is taken on this machine
const r = s.reverse(0, "127.0.0.1", 3000)?                 // the server picks the port
print("server port", r.port, "pid", r.pid())
r.close()
const www = s.mount("/var/www", "./www", { readonly: true })?   // a local folder backed by the server
print(fs.list("./www")?)
www.unmount()?
s.close()
```

output (with an SSH server):

```text
Linux
postgres://app@127.0.0.1:53110/app
ssh.forward: local port 8080 (127.0.0.1) is already in use
server port 41873 pid 23116
[index.html, static]
```

```fogu
import ssh from "fogu:ssh"
const s = ssh.connect("deploy@server.example.com")?
const sh = s.shell({ cwd: "/srv/app", env: { APP_ENV: "prod" } })?
sh.run("git pull -q && export VERSION=$(git rev-parse --short HEAD)")?
print(sh.run("echo $APP_ENV $VERSION; pwd")?.stdout)
const t = s.shell({ pty: true })?
t.send("sudo -k; sudo systemctl restart app\n")
t.expect("password")?
t.send(Fogu.env.SUDO_PASS + "\n")
print(t.expect("\\$ ")?.contains("restart"))
```

output (with an SSH server):

```text
prod 3f9c2a1
/srv/app

true
```

## fogu:shell

```fogu
import shell from "fogu:shell"
```

A small POSIX-style shell: pipes, `&&` `||` `;`, redirections (`> >> 2>&1 &>`), `$VAR`, `$(…)`, quotes, globs and `~`. The usual Linux commands are built in, so scripts behave the same on Windows: `echo cat ls pwd cd mkdir rm cp mv touch grep head tail wc sort uniq cut tr tee basename dirname which env export true false exit sleep seq`. Other commands run as programs.

- `shell.run(command, { cwd, env, input, native = true, hidden })` → { ok, code, stdout, stderr } — A non-zero exit is not an error; `native: false` uses system programs only. On Windows a program name is looked up with `PATHEXT` (`npm` → `npm.cmd`; a `.cmd`/`.bat` runs through cmd.exe with its arguments escaped) and starts without a console window when this program has no console (a GUI) or with `hidden: true`.
- `shell.exec(command, opts?)` → same — Output goes to the terminal as it happens.
- `shell.text(command, opts?)` → str · error — stdout without the final newline; a failure is an error value.
- `shell.lines(command, opts?) · shell.json(command, opts?)` → list · value
- `shell.quote(text)` → str — Safe to interpolate into a command.
- `shell.cd(dir) · shell.cwd()` → nil · str — The shell's own working folder.
- `shell.which(program) · shell.builtins` → str · list — `which`: the full path or nil; on Windows with the `PATHEXT` extension (`C:/Program Files/nodejs/npm.cmd`).

```fogu
import shell from "fogu:shell"
shell.run("mkdir -p data && echo banana > data/fruits.txt && echo apple >> data/fruits.txt")?
print(shell.text("cat data/fruits.txt | sort | head -n 1")?)
print(shell.lines("ls data")?, shell.text("cat data/*.txt | wc -l")?)
const name = "file with spaces.txt"
shell.run(`echo ok > data/${shell.quote(name)}`)?
print(shell.text("echo \"$WHO has $(cat data/fruits.txt | wc -l) fruits\"", { env: { WHO: "Ana" } })?)
const r = shell.run("grep kiwi data/fruits.txt || echo 'no kiwi'")?
print(r.ok, r.stdout.trim())
const _, err = shell.text("cat missing.txt")
print(err)
```

output:

```text
apple
[fruits.txt] 2
Ana has 2 fruits
true no kiwi
error: shell.text: exit code 1: cat: missing.txt: No such file or directory
```

## fogu:ffi

```fogu
import ffi from "fogu:ffi"
```

Calls functions of native libraries (C ABI): `.dll`, `.so`, `.dylib`, and lets C call Fogu functions back. **Unsafe by nature**: a wrong signature can crash the program. Each signature gets a native stub generated with Cranelift: any number of arguments mixing integers, pointers, `f64` and `f32` (`ffi.native` is `true`). On 32-bit ARM, which has no Cranelift backend, a precompiled table is used instead (up to 4 arguments mixing integers and floats, or up to 8 integers; no `f32` arguments, no callbacks).

- `ffi.open(name)` → Library · error — A path or a name; `"c"` and `"m"` are the C runtime and the math library. The same name works on every platform: without an extension it gets the platform's prefix and suffix (`"native/mylib"` → `native/libmylib.so` on Linux, `native/libmylib.dylib` on macOS, `native/mylib.dll` on Windows), and another platform's extension is mapped to the native one (`"mylib.dll"` on Linux also tries `libmylib.so`). The error lists every file tried.
- `lib.func(symbol, [argTypes], returnType = "void")` → fn · error — A Fogu function that calls the symbol.
- `lib.has(symbol) · lib.addr(symbol) · lib.name` → bool · int · str — `addr`: the address of a function or a global variable (read it with `ffi.read`).
- `types` — `i8 i16 i32 i64 u8 u16 u32 u64 isize usize bool f32 f64 ptr str buffer`; results also `void`. `str` passes a NUL-terminated copy; a `str` result reads a C string. A `ptr` takes an int address, `nil` (NULL), a Buffer, a Callback or a Pointer. `*T` is a pointer to a `T` (`*i32`, `**u8`, `*void`): it takes the same values, and as a result or a callback argument it gives a Pointer (`nil` for NULL) instead of an int.
- `ffi.alloc(size) · ffi.cstring(text)` → Buffer — Memory for out-parameters and structs (zeroed), or a NUL-terminated copy of a text. Methods: `get(type, offset = 0)`, `set(type, offset, value)`, `ptr(offset = 0)`, `text()`, `bytes(start?, len?)`, `write(offset, str | bytes | buffer)`, `toBuffer()`, `i8 u8 i16 u16 i32 u32 i64 u64 f32 f64(offset)`; fields `size address`. Little-endian.
- `ffi.callback(fn, [argTypes], returnType = "void")` → Callback — A C function pointer that runs `fn`: pass it as a `ptr` argument (`qsort`, `EnumWindows`, event loops…). Field `address`; `close()` releases the function (later calls return 0). Callbacks run on the interpreter's thread while a C function called through `fogu:ffi` is running; a call from another thread returns 0 and is reported on stderr. An error inside a callback makes the C call that ran it fail with that error.
- `ffi.read(ptr, type, offset = 0) · ffi.write(ptr, type, value, offset = 0)` → value · nil — Raw memory at an address (or a Buffer).
- `ffi.string(ptr, len?) · ffi.bytes(ptr, len)` → str · buffer — A C string (`nil` for NULL), or a copy of `len` bytes.
- `ffi.new(type, count = 1) · ffi.free(pointer)` → Pointer · nil — Zeroed memory for `count` values of a type, as a `*type`. Every read and write through it (and through pointers made from it) is checked against its size; it is freed by `ffi.free` or when nothing holds it, and using it after `ffi.free` is an error.
- `ffi.ptr(value, type = "u8") · ffi.addr(value)` → Pointer · int — `ptr`: a typed pointer to a Buffer (checked against the buffer, which it keeps alive), or to an address C gave (an int, `nil`; not checked: Fogu does not know the size of memory it did not make). `addr`: the address of a Pointer, a Buffer or a Callback as an int.
- `Pointer` — Fields `address type null size`. `read(index = 0)` · `write(value, index = 0)` (as `p[index]` in C; a `**T` reads a Pointer) · `add(n)` (moves by `n` values) · `cast(type)` · `string(len?)` · `bytes(len)` · `equals(other)`.
- `ffi.struct([[name, type], …])` → Struct — The layout a C compiler gives a struct. A field type is a number type, `*T`, `[type, n]` (an array) or another Struct. Fields `size align fields`; `offset(field)` · `new(count = 1)` (a Pointer to zeroed instances) · `read(p, index = 0)` → map · `write(p, map, index = 0)` · `get(p, field, index = 0)` · `set(p, field, value, index = 0)` · `ptr(p, field, index = 0)`. `p` is a Pointer or a Buffer.
- `ffi.sizeof(type) · ffi.NULL · ffi.lastError()` → int — `lastError`: `errno` (`GetLastError` on Windows) right after the last ffi call.
- `ffi.types · ffi.suffix · ffi.native` → list · str · bool

```fogu
import ffi from "fogu:ffi"
const libc = ffi.open("c")?
const strlen = libc.func("strlen", ["str"], "usize")?
const atoi = libc.func("atoi", ["str"], "i32")?
print(strlen("hello"), strlen("olá"), atoi("42abc"))
const pow = ffi.open("m")?.func("pow", ["f64", "f64"], "f64")?
print(pow(2.0, 10))
const strcpy = libc.func("strcpy", ["buffer", "str"], "ptr")?
const buf = ffi.alloc(16)
strcpy(buf, "copied")
print(buf.text(), buf.bytes(0, 3))
```

output:

```text
5 4 42
1024.0
copied [99, 111, 112]
```

### Pointers, addresses and structs

Pointers exist only here, at the boundary with native code: the language has no pointer type ([FNI](https://github.com/microaitec-deploy/fogulang/blob/main/docs/architecture/fni.md)).

```fogu
import ffi from "fogu:ffi"
const libc = ffi.open("c")?

// typed memory, checked against its size
const xs = ffi.new("i32", 3)
xs.write(30)
xs.write(10, 1)
xs.write(20, 2)
print(xs.type, xs.size, xs.read(1), xs.add(2).read())

// a C function that takes and returns pointers
const strchr = libc.func("strchr", ["*u8", "i32"], "*u8")?
const text = ffi.cstring("fogu:ffi")
const at = strchr(text, 58)
print(at.string(), at.address - ffi.addr(text), strchr(text, 122))

// a struct with the layout C gives it
const Point = ffi.struct([["x", "i32"], ["y", "f64"]])
const p = Point.new()
Point.write(p, { x: 3, y: 0.5 })
Point.set(p, "x", 4)
print(Point.size, Point.offset("y"), Point.read(p))
ffi.free(p)
ffi.free(xs)
```

output:

```text
*i32 4 10 20
:ffi 4 nil
16 8 {x: 4, y: 0.5}
```

### Callbacks

```fogu
import ffi from "fogu:ffi"
// qsort sorts C ints, calling a Fogu comparator for each pair
const qsort = ffi.open("c")?.func("qsort", ["buffer", "usize", "usize", "ptr"])?
const nums = [42, -7, 19, 3, 0]
const buf = ffi.alloc(4 * nums.len())
for i in 0..nums.len() { buf.set("i32", 4 * i, nums[i]) }
const cmp = ffi.callback(fn(a, b) { return ffi.read(a, "i32") - ffi.read(b, "i32") }, ["ptr", "ptr"], "i32")
qsort(buf, nums.len(), 4, cmp)
let out = []
for i in 0..nums.len() { out.push(buf.get("i32", 4 * i)) }
print(out)
```

output:

```text
[-7, 0, 3, 19, 42]
```

## fogu:playbook

```fogu
import playbook from "fogu:playbook"
```

Configuration management in the style of Ansible: an **inventory** of hosts and **playbooks** of idempotent tasks, run over SSH (the system's OpenSSH client) or on the local machine (through [fogu:shell](#fogushell), so it also works on Windows). Hosts run in parallel; the output and the `PLAY RECAP` follow Ansible's. From the command line: `fogu play site.yml -i inventory.yml [--check] [-l hosts] [-t tags] [--skip-tags t] [-e key=value] [-f forks] [-v]` (exit code 2 when a host failed or was unreachable).

### Inventory

`vars` for every host; `hosts`: name → `{ host, port, user, key, password, become_password, connection: "local", …vars }`; `groups`: name → list of hosts or `{ hosts, vars }`. Patterns in `hosts:` — `all`, a host, a group, `web:db`, `web:!web2`.

```yaml
hosts:
  web1: { host: 192.0.2.10, user: deploy, key: ~/.ssh/id_ed25519 }
  laptop: { connection: local }
groups:
  web: { hosts: [web1], vars: { port: 8080 } }
```

### Playbooks and tasks

Templates: `{{ expr }}` with variables (`item`, `facts`, `inventory_hostname`, `groups`, registered results), `. []`, `+ - * / % ~`, comparisons, `and or not in`, `is defined`, and the filters `default upper lower trim length join first last replace split int float string bool to_json basename dirname`.

- `play: { name, hosts, vars, become, gather_facts = true, tags, tasks, handlers }` — Facts: `facts.os arch hostname distribution distribution_version pkg_mgr service_mgr user`.
- `task keys: name, when, loop, register, notify, ignore_errors, changed_when, check_mode, become, tags` — `when` is an expression; `loop` sets `item`; `register` keeps the result.
- `shell / command: "cmd" | { cmd, chdir, creates, removes, stdin }` — Skipped in check mode (unless `check_mode: false`); `{ rc, stdout, stderr, stdout_lines }`.
- `copy: { content | src, dest, mode } · template: { src, dest, mode }` — Written only when the content or mode differs; `template` renders `{{ }}`.
- `file: { path, state: directory | absent | touch | file, mode }`
- `lineinfile: { path, line, regexp, state, create, mode }` — Replaces the last line matching `regexp`, or appends.
- `package: { name, state: present | absent, update_cache, use }` — apt, dnf, yum, zypper, apk, pacman (from the facts).
- `service: { name, state: started | stopped | restarted | reloaded, enabled }` — systemd.
- `debug: { msg } | { var } · set_fact: { … } · fail: { msg } · wait_for: { port | path, host, timeout }`

```yaml
- name: Web servers
  hosts: web
  become: true
  vars: { app: shop }
  tasks:
    - name: App folder
      file: { path: "/srv/{{ app }}", state: directory, mode: "0755" }
    - name: Config
      template: { src: templates/app.conf, dest: "/srv/{{ app }}/app.conf" }
      notify: restart nginx
    - name: Packages
      package: { name: [curl, nginx], state: present }
      when: facts.os == 'linux'
  handlers:
    - name: restart nginx
      service: { name: nginx, state: restarted }
```

### From Fogu

- `playbook.run(plays | path, { inventory, vars, check, limit, tags, skipTags, forks, verbose, quiet })` → map · error — `{ ok, failed: [hosts], recap: { host: { ok, changed, unreachable, failed, skipped, ignored } } }`.
- `playbook.inventory(path | map)` → map — The hosts and groups it describes.
- `playbook.render(text, vars)` → str · error — The template engine on its own.

```fogu
import playbook from "fogu:playbook"
const plays = [{
    hosts: "all",
    gather_facts: false,
    vars: { dir: "site", pages: ["index", "about"] },
    tasks: [
        { name: "pages", copy: { content: "<h1>{{ item | upper }}</h1>", dest: "{{ dir }}/{{ item }}.html" }, loop: "{{ pages }}" },
        { debug: { msg: "{{ pages | length }} pages in {{ dir }}" } },
    ],
}]
const first = playbook.run(plays)?
const again = playbook.run(plays, { quiet: true })?
print(first.ok, again.recap.localhost.changed)
print(playbook.render("{{ name | default('anon') | upper }}: {{ n * 3 }}", { n: 7 }))
```

output:

```text
PLAY [all] *************************************************************

TASK [pages] ***********************************************************
changed: [localhost] => (item=index)
changed: [localhost] => (item=about)

TASK [debug] ***********************************************************
ok: [localhost] => 2 pages in site

PLAY RECAP *************************************************************
localhost : ok=2    changed=1    unreachable=0    failed=0    skipped=0    ignored=0
true 0
ANON: 21
```

## Embedding Fogu (C API, .so / .dll)

The runtime builds as a dynamic library that other programs load: `cargo ffi` (= `cargo build --release -p fogu-ffi`) writes `target/release/libfogu_rt.so` (`fogu_rt.dll` on Windows — `cargo ffi --target x86_64-pc-windows-gnu` from Linux — and `libfogu_rt.dylib` on macOS); the header is `ffi/fogu.h`. A runtime runs on its own thread: code evaluated by the host shares its globals, and servers, `fg` tasks and `Fogu.signal` handlers keep running between calls. Values cross as JSON; every call returns `{"ok":true,"value":…}` or `{"ok":false,"error":"…"}`, freed with `fogu_free_string`. Rust programs can use `fogu::embed::Runtime` directly.

- `fogu_new() · fogu_free(rt) · fogu_version() · fogu_free_string(s)`
- `fogu_eval(rt, code)` → char* — Runs code in the global scope → the value of its last expression.
- `fogu_spawn(rt, code) · fogu_run_file(rt, path)` → char* — `spawn`: as a background task (servers, loops), returns at once.
- `fogu_call(rt, name, argsJson) · fogu_get(rt, name) · fogu_set(rt, name, json)` → char* — Global functions and variables.
- `fogu_emit(rt, name, dataJson)` → char* — Fires the program's `Fogu.signal.on(name, fn)` handlers.
- `fogu_on_host(rt, cb, user)` → char* — `void cb(char *name, char *json, void *user)` — called by `Fogu.host.emit(name, data)` on the runtime's thread; it owns both strings (`fogu_free_string`), so asynchronous hosts can read them later.

```ts
import { dlopen, FFIType, CString, JSCallback } from "bun:ffi";
const { symbols: F } = dlopen("target/release/libfogu_rt.so", {
  fogu_new: { args: [], returns: FFIType.ptr },
  fogu_eval: { args: [FFIType.ptr, FFIType.cstring], returns: FFIType.ptr },
  fogu_call: { args: [FFIType.ptr, FFIType.cstring, FFIType.cstring], returns: FFIType.ptr },
  fogu_emit: { args: [FFIType.ptr, FFIType.cstring, FFIType.cstring], returns: FFIType.ptr },
  fogu_on_host: { args: [FFIType.ptr, FFIType.function, FFIType.ptr], returns: FFIType.ptr },
  fogu_free_string: { args: [FFIType.ptr], returns: FFIType.void },
  fogu_free: { args: [FFIType.ptr], returns: FFIType.void },
});
const c = (t: string) => Buffer.from(t + "\\0");
const take = (p: any) => { const r = JSON.parse(new CString(p).toString()); F.fogu_free_string(p); if (!r.ok) throw new Error(r.error); return r.value; };

const rt = F.fogu_new();
take(F.fogu_eval(rt, c("fn greet(name, n) { return { msg: \"hi \" + name, twice: n * 2 } }")));
console.log(take(F.fogu_call(rt, c("greet"), c('["bun", 21]'))));      // { msg: "hi bun", twice: 42 }

const cb = new JSCallback((name, json) => {
  console.log(new CString(name).toString(), new CString(json).toString());   // done {"id":7}
  F.fogu_free_string(name); F.fogu_free_string(json);
}, { args: [FFIType.ptr, FFIType.ptr, FFIType.ptr], returns: FFIType.void, threadsafe: true });
take(F.fogu_on_host(rt, cb.ptr, null));
take(F.fogu_eval(rt, c('Fogu.signal.on("job", fn(d) { Fogu.host.emit("done", d) })')));
take(F.fogu_emit(rt, c("job"), c('{"id": 7}')));
await Bun.sleep(100);
F.fogu_free(rt);
```

## fogu:vm

```fogu
import vm from "fogu:vm"
```

Runs Fogu source code at run time, in the style of Node's `node:vm`. The code runs on the same interpreter, so its functions can be called from the program and vice versa. A new context only sees the global natives plus the keys of its sandbox map (it may still `import` modules); like `node:vm`, it is **not a security boundary**. The value of the last expression is returned; syntax, name, runtime and timeout errors come back as `error` values.

- `vm.runInNewContext(code, sandbox?, options?)` → value · error — Options: `{ filename = " ", timeout }` or a filename. Variables the code declares are copied into the sandbox map.
- `vm.createContext(sandbox?) · vm.isContext(x)` → VmContext · bool — A context keeps its variables between runs: `ctx.sandbox`, `ctx.name` reads a variable, `ctx.run(code, options?)`.
- `vm.runInContext(code, ctx, options?)` → value · error — Changes to the sandbox map are seen by the next run.
- `vm.runInThisContext(code, options?)` → value · error — Sees the program's globals; its declarations persist between calls.
- `vm.Script(code, options?)` → VmScript · error — Parsed once: `runInContext(ctx) runInNewContext(sandbox?) runInThisContext()`, fields `source filename`.
- `vm.compileFunction(code, params = [], { context, filename })` → fn · error — A function whose body is `code`.
- `timeout` — A duration; loops and calls stop once it passes (`script execution timed out after 50ms`). It belongs to the task that runs the code: other `fg` tasks (and their JIT) are not affected.
- `vm.spawn(code, sandbox?, { timeout, filename, semaphore, context }) · script.spawn(sandbox | ctx, opts) · ctx.spawn(code, opts)` → VmTask — Runs in its own `fg` task. `semaphore`: a [sync.Semaphore](#fogusync) limiting how many run at once.
- `task.wait() · task.cancel() · task.done · ok · result · error` → value · error — `cancel()` → true if it was running (`script execution cancelled`).
- `vm.all(tasks)` → list · error — Their values in order; the first error if one fails.
- `ctx.mutex · ctx.busy` → Mutex · bool — A context runs one script at a time (concurrent runs wait); its lock is a real `sync.Mutex` the program can hold. A run may nest in its own context.

```fogu
import vm from "fogu:vm"
print(vm.runInNewContext("x * 2 + y", { x: 20, y: 2 })?)
const ctx = vm.createContext({ count: 0 })
vm.runInContext("count += 1; let msg = `count is ${count}`", ctx)?
print(ctx.sandbox.count, ctx.msg)
const square = vm.Script("n * n")?
print([1, 2, 3].map((n) => square.runInNewContext({ n: n })?))
const add = vm.compileFunction("return a + b", ["a", "b"])?
print(add(2, 3))
const v, err = vm.runInNewContext("while true {}", nil, { timeout: 50ms })
print(err)
print(vm.runInNewContext("1 +", nil, "bad.fg"))
```

output:

```text
42
1 count is 1
[1, 4, 9]
5
error: <vm>:1: runtime error: script execution timed out after 50ms
error: bad.fg: line 1:4: syntax error: unexpected expression: Eof
```

Concurrency: each `spawn` is a task; timeouts and cancellations are per task.

```fogu
import vm from "fogu:vm"
import sync from "fogu:sync"
const square = vm.Script("Fogu.sleep(20ms)\nn * n")?
const sem = sync.Semaphore(2)
let tasks = []
for n in 1..6 { tasks.push(square.spawn({ n: n }, { semaphore: sem })) }
print(vm.all(tasks)?)
const t = vm.spawn("while true { Fogu.sleep(5ms) }", nil, { filename: "loop.fg" })
Fogu.sleep(20ms)
print(t.cancel(), t.wait())
const ctx = vm.createContext({ count: 0 })
const inc = vm.Script("{\nlet c = count\nFogu.sleep(2ms)\ncount = c + 1\n}")?
vm.all([0, 1, 2, 3, 4].map((i) => inc.spawn(ctx)))?
print(ctx.sandbox.count)
```

output:

```text
[1, 4, 9, 16, 25]
true error: loop.fg:1: runtime error: script execution cancelled
5
```

### A complete example: plugins, in both directions

The host gives each plugin an API — functions it may call, a store kept between runs, a channel to send messages back — through the sandbox of its context. A plugin registers hooks the host calls, calls the host back, and defines functions the host reads from the context (`ctx.report`). Each hook runs with its own deadline: a plugin that fails or loops is stopped and reported alone, the others go on.

```fogu
// Plugins in fogu:vm, both ways: the host gives each plugin an API (functions,
// a store, a channel); a plugin registers hooks the host calls, calls the host
// back, and answers messages. A plugin that fails or loops is stopped alone.
import vm from "fogu:vm"
import time from "fogu:time"

// ---------- the host's side ----------
let hooks = {}                 // event → [ { plugin, fn } ]
let logs = []
const inbox = chan(16)           // plugins → host messages

// the API one plugin sees: what it may call on the host
fn apiFor(name) {
    return {
        plugin: name,
        log: (msg) => logs.push(`[${name}] ${msg}`),
        on: (event, f) => {                       // a plugin registers a hook
            if !hooks.has(event) { hooks[event] = [] }
            hooks[event].push({ plugin: name, fn: f })
        },
        send: (msg) => { inbox <- { from: name, msg: msg } },
        store: {},                                // its own state, kept between runs
    }
}

// fire an event: call every hook, each bounded by a deadline, each failure apart
fn emit(event, data) {
    let out = []
    for h in hooks[event] ?? [] {
        const r, err = vm.runInNewContext("hook(data)", { hook: h.fn, data: data }, { timeout: 50ms, filename: h.plugin })
        if err != nil {
            out.push(`${h.plugin}: failed (${err.message})`)
        } else {
            out.push(`${h.plugin}: ${r}`)
        }
    }
    return out
}

// ---------- the plugins: code the host did not write ----------
const sources = {
    greeter: `
        log("loaded")
        on("user.created", (u) => {
            send("welcome mail for " + u.name)
            return "hello, " + u.name
        })`,
    counter: `
        store.count = 0
        on("user.created", (u) => {
            store.count += 1
            return "users so far: " + str(store.count)
        })
        // a function the host can call directly
        fn report() { return { plugin: plugin, users: store.count } }`,
    broken: `
        on("user.created", (u) => u.missing.field)   // a bug: fails, alone
        on("tick", (n) => { while true {} })         // a loop: stopped by the timeout`,
}

let contexts = {}
for name, code in sources {
    const ctx = vm.createContext(apiFor(name))
    const _, err = vm.runInContext(code, ctx, { filename: name + ".fg", timeout: 100ms })
    if err != nil { print("could not load", name, err.message) }
    contexts[name] = ctx
}

// host → plugins: events
for line in emit("user.created", { name: "Ana" }) { print(line) }
for line in emit("user.created", { name: "Rui" }) { print(line) }
for line in emit("tick", 1) { print(line) }

// host → plugin: call a function the plugin defined, and read its state
const report = contexts.counter.report
print("report:", report())
print("counter store:", contexts.counter.sandbox.store)

// plugins → host: the messages they sent, through the channel
while len(inbox) > 0 {
    const m = <-inbox
    print("inbox:", m.from, "->", m.msg)
}
print(logs)

// a plugin compiled once and run concurrently, each run in its own task
const scorer = vm.Script("score(x) * weight")?
const tasks = [1, 2, 3].map((x) => scorer.spawn({ x: x, weight: 10, score: (v) => v * v }))
print("scores:", vm.all(tasks)?)
```

output:

```text
broken: failed (broken.fg:2: runtime error: access '.field' not applicable to 'nil')
counter: users so far: 1
greeter: hello, Ana
broken: failed (broken.fg:2: runtime error: access '.field' not applicable to 'nil')
counter: users so far: 2
greeter: hello, Rui
broken: failed (broken.fg:3: runtime error: script execution timed out after 50ms)
report: {plugin: counter, users: 2}
counter store: {count: 2}
inbox: greeter -> welcome mail for Ana
inbox: greeter -> welcome mail for Rui
[[greeter] loaded]
scores: [10, 40, 90]
```

## fogu:cli

```fogu
import cli from "fogu:cli"
```

Terminal interaction: prompts (`dialoguer`), colors and terminal control (`console`), spinners and progress bars (`indicatif`), tables (`comfy-table`) and argument parsing (`clap`). Without a terminal on stdin (pipes, CI) the prompts read plain lines, so `echo Ana | fogu app.fg` works; spinners and bars draw on stderr, only on a terminal. Colors are off when stdout is not a terminal or `NO_COLOR` is set.

### Prompts

- `cli.input(prompt, { default, allowEmpty, type: "str" | "int" | "float" })` → str | int | float · error
- `cli.password(prompt, { confirm: "Repeat password", allowEmpty })` → str · error — Hidden input.
- `cli.confirm(prompt, { default })` → bool · error
- `cli.select(prompt, items, { default, fuzzy, index })` → value | nil · error — Items are strings or `{ label, value }`; nil when cancelled with Esc; `fuzzy` filters while typing.
- `cli.multiSelect(prompt, items, { defaults, index })` → list | nil · error — Without a terminal: names or numbers separated by commas.

```fogu
import cli from "fogu:cli"
const name = cli.input("Your name", { default: "Ana" })?
const age = cli.input("Age", { type: "int" })?
const lang = cli.select("Language", ["Fogu", "Rust", { label: "Go lang", value: "go" }])?
if cli.confirm(`Save ${name}?`, { default: true })? { print(name, age, lang) }
```

output (answers piped):

```text
$ printf 'Bia\n30\n3\ny\n' | fogu app.fg
Bia 30 go
```

### Styles, terminal, spinners and tables

- `cli.style(text, ...styles)` → str — `bold dim italic underline strike inverse`, colors `red green yellow blue magenta cyan white black gray`, `brightRed`, backgrounds `bgRed`, 256 colors `"208"` / `"bg208"`.
- `cli.red(text) · green · yellow · blue · magenta · cyan · white · black · gray · bold · dim · italic · underline · strike · inverse` → str
- `cli.colors(on?) · cli.stripAnsi(s) · cli.textWidth(s) · cli.link(text, url)` → bool · str · int · str — `colors(true)` forces colors.
- `cli.isTTY("stdin" | "stdout" | "stderr") · cli.size()` → bool · { columns, rows } | nil
- `cli.clear() · clearLine() · hideCursor() · showCursor() · readKey()` — `readKey` → a character or `Enter Escape Backspace Tab ArrowUp ArrowDown ArrowLeft ArrowRight Home End PageUp PageDown Delete`.
- `cli.spinner(text, { frames })` → Spinner — `text(t) succeed(msg?) fail(msg?) warn(msg?) info(msg?) stop()`.
- `cli.progress(total, { message, prefix, template, chars })` → ProgressBar — `inc(n = 1) set(n) length(n?) message(m) println(line) finish(msg?)` (`length()` returns the total), fields `position elapsed finished`. Templates of `indicatif`.
- `cli.table(rows, { headers, style: "rounded" | "utf8" | "ascii" | "markdown" | "none", align, width })` → str — Rows are lists or maps; numbers are right aligned.

```fogu
import cli from "fogu:cli"
print(cli.red("error"), cli.style("ok", "bold", "green"))
print(cli.table([["ana", 3], ["rui", 15]], { headers: ["name", "jobs"] }))
print(cli.table([{ name: "fogu", stars: 9 }], { style: "markdown" }))
const bar = cli.progress(3)
for i in 0..3 { bar.inc() }
bar.finish()
print(bar.position, cli.stripAnsi(cli.red("x")))
```

output:

```text
error ok
╭──────┬──────╮
│ name ┆ jobs │
╞══════╪══════╡
│ ana  ┆    3 │
│ rui  ┆   15 │
╰──────┴──────╯
| name | stars |
|------|-------|
| fogu |     9 |
3 x
```

### Arguments

- `cli.parse(spec, argv = Fogu.args, { exit = true })` → map · error — `spec`: `{ name, version, about, args: [...], commands: [{ name, about, args }], commandRequired }`. `--help` and `--version` print and exit; a usage error prints and exits with 2, or is an `error` value with `{ exit: false }`.
- `arg: { name, type, short, long, help, positional, required, multiple, default, choices, env }` — Types `str int float bool count`; `multiple` gives a list. A subcommand sets `command` and its values in `args`.

```fogu
import cli from "fogu:cli"
const opts = cli.parse({
    name: "deploy", version: "1.0.0", about: "Deploys the app",
    args: [
        { name: "env", positional: true, required: true, choices: ["dev", "prod"] },
        { name: "force", short: "f", type: "bool", help: "skip the checks" },
        { name: "tag", type: "str", multiple: true },
        { name: "verbose", short: "v", type: "count" },
    ],
    commands: [{ name: "logs", args: [{ name: "lines", short: "n", type: "int", default: 10 }] }],
}, ["prod", "-f", "--tag", "a", "--tag", "b", "-vv", "logs", "-n", "5"])
print(opts)
```

output:

```text
{args: {lines: 5}, command: logs, env: prod, force: true, tag: [a, b], verbose: 2}
```

## fogu:html

```fogu
import html from "fogu:html"
```

Parse HTML and query it with CSS selectors (scraping), render Jinja templates (minijinja), sanitize untrusted HTML (ammonia) and convert between HTML, plain text and Markdown. An invalid selector stops the program; template errors are error values.

### Parsing and selectors

- `html.parse(text) · html.fragment(text)` → HtmlDocument — A full document or a fragment.
- `doc.select(css) · doc.find(css)` → list · HtmlElement | nil — All matches · the first one.
- `doc.title · doc.text · doc.html · doc.root`
- `el.tag · el.text · el.html · el.outerHtml · el.id · el.classes · el.attrs · el.children · el.parent` — `text` has whitespace collapsed.
- `el.attr(name) · el.hasClass(c) · el.select(css) · el.find(css) · el.closest(css) · el.matches(css)`
- `html.select(text, css)` → list — Parse + select in one call.

```fogu
import html from "fogu:html"
import http from "fogu:http"
const doc = html.parse("<ul id='news'><li><a href='/a'>Fogu 1.0</a> <b>new</b></li><li><a href='/b'>JIT notes</a></li></ul>")
for a in doc.select("#news li > a") {
    print(a.text, "→", a.attr("href"))
}
print(doc.find("b").closest("li").find("a").text, doc.find(".missing"))
// scraping a real page: html.parse(http.get(url)?.text)
```

output:

```text
Fogu 1.0 → /a
JIT notes → /b
Fogu 1.0 nil
```

### Templates (Jinja)

- `html.render(source, data)` → str · error — Autoescaped; `{{ x | markdown }}` (its HTML is sanitized like `html.sanitize`: no scripts, event attributes or `javascript:` links) and `| striptags` are added to the Jinja filters. `nil` prints nothing and booleans print `true`/`false`.
- `html.template(source, { autoescape = true })` → Template — `t.render(data)`.
- `html.templates(folder, { autoescape })` → Templates — `render(name, data)`, `renderString(source, data)`, `has(name)`; `extends`/`include`/`import` load from the folder; autoescape by extension (an inline `renderString` template counts as `.html`).

```fogu
import html from "fogu:html"
const page = html.render("<h1>{{ title }}</h1>{% for p in items %}<li>{{ loop.index }}. {{ p.name | upper }}</li>{% endfor %}", {
    title: "Tom & Jerry",
    items: [{ name: "café" }, { name: "pão" }],
})?
print(page)
const _, err = html.render("{% if %}", {})
print(err)
```

output:

```text
<h1>Tom &amp; Jerry</h1><li>1. CAFÉ</li><li>2. PÃO</li>
error: html.render: syntax error: unexpected end of block (in <string>:1)
```

### Sanitizing and conversions

- `html.escape(text) · html.unescape(text)` → str — Entities: named, decimal and hex.
- `html.sanitize(text, { tags, addTags, removeTags, attributes, stripComments })` → str — Removes scripts, event handlers and dangerous URLs.
- `html.text(text) · el.toText()` → str — Plain text with paragraphs, bullets and tab-separated cells.
- `html.toMarkdown(text) · el.toMarkdown()` → str — Headings, emphasis, links, images, lists, code blocks, quotes, tables.
- `html.fromMarkdown(md, { sanitize })` → str — CommonMark + tables, strikethrough, task lists, footnotes. Markdown lets raw HTML through: pass `sanitize: true` for text that is not the program's own (` `, `onerror=`, `javascript:` links are removed).

```fogu
import html from "fogu:html"
print(html.sanitize("<p onclick='steal()'>hi<script>alert(1)</script></p>"))
print(html.toMarkdown("<h2>Notes</h2><p>Some <b>bold</b> and <a href='https://fogu.dev'>a link</a></p><ul><li>one</li><li>two</li></ul>"))
print(html.fromMarkdown("**fogu** is *fun*"))
```

output:

```text
<p>hi</p>
## Notes

Some **bold** and [a link](https://fogu.dev)

- one
- two
<p><strong>fogu</strong> is <em>fun</em></p>
```

## fogu:webview

```fogu
import webview from "fogu:webview"
```

Drives a real browser (Chrome, Edge, Chromium or Brave) through the DevTools protocol: render JavaScript-heavy pages, click, type, run scripts, take screenshots and PDFs. The browser is found in `FOGU_CHROME`, the `path` option, the PATH or the usual install folders. Every command runs on a worker thread; the browser processes are closed when the program ends.

- `webview.launch({ headless = true, path, args, width = 1280, height = 800, userAgent, timeout = 30s })` → Browser · error
- `webview.render(url, { wait, timeout })` → str · error — The HTML after the page's JavaScript ran (shared headless browser).
- `webview.find()` → str | nil — The browser that would be used.
- `browser.open(url?, { wait = "load" | "domcontentloaded" | "networkidle" | "none", timeout })` → Page · error — A new tab.
- `browser.version() · browser.close()`
- `page.goto(url, opts) · reload() · back() · forward()` → nil · error
- `page.title() · url() · content() · text(css?)` → str · error
- `page.eval(js, ...args)` → value · error — An expression (promises are awaited) or a function called with JSON arguments.
- `page.click(css) · type(css, text) · fill(css, value) · press(key)` → nil · error — Real mouse/keyboard events; `press("Enter")`.
- `page.waitFor(css, timeout) · waitForNavigation(opts)` → nil · error
- `page.select(css)` → list · error — `[{ tag, text, html, attrs }]` from the live DOM.
- `page.setContent(html) · setViewport(w, h) · setHeaders(map)` → nil · error
- `page.screenshot({ fullPage, element })` → Image · error — A [fogu:image](#foguimage) image.
- `page.pdf(path?, { format = "A4", landscape, background = true, scale })` → nil | bytes · error
- `page.cookies() · setCookie({ name, value, url | domain })`
- `page.close()` → nil

```fogu
import webview from "fogu:webview"
const browser = webview.launch()?
const page = browser.open("https://example.com")?
print(page.title()?)
print(page.eval("document.querySelectorAll('a').length")?)
page.screenshot({ fullPage: true })?.save("example.png")?
page.pdf("example.pdf")?
browser.close()
```

output (with Chrome installed):

```text
Example Domain
1
```

## fogu:image

```fogu
import image from "fogu:image"
```

Create, transform, draw on and encode images (PNG, JPEG, WebP, GIF, BMP, ICO, TIFF), render SVG (resvg) and HTML, and build animated GIFs. Transformations return a **new** image; drawing methods change the image in place. Colors: `"#rgb"`, `"#rrggbb(aa)"`, CSS names, `"rgb(r,g,b)"`, `"rgba(r,g,b,a)"` or `[r, g, b, a?]`. Encoded data comes back as a [buffer](#values); inputs also take a list of byte ints, base64 or a `data:` URL.

- `image.new(w, h, background?) · image.open(path) · image.decode(buffer | bytes | base64 | dataUrl)` → Image · error
- `image.fromSvg(svg, { width, height, scale, background })` → Image · error — Text uses the system fonts.
- `image.fromHtml(html, { width = 800, height = 600, fullPage = true })` → Image · error — Rendered by a headless Chrome/Edge ([fogu:webview](#foguwebview)).
- `image.info(path)` → { width, height, format } · error — Without decoding the pixels.
- `image.gif(frames, { delay = 100ms, loop = 0, speed }) · image.writeGif(path, frames, opts)` → buffer · nil — Frames: images or `{ image, delay }`.
- `image.frames(path | buffer)` → list · error — `[{ image, delay }]` of an animated GIF.
- `image.color(c)` → list · error — `[r, g, b, a]`; an invalid colour is an error value (elsewhere it stops the program).
- `img.width · img.height` → int
- `img.resize(w, h?, { fit = "fill" | "contain" | "cover", filter }) · thumbnail(w, h?) · crop(x, y, w, h)` → Image — One side keeps the aspect ratio.
- `img.rotate(degrees, { background }) · flipH() · flipV()` → Image — Any angle; 90/180/270 are exact.
- `img.grayscale() · invert() · blur(sigma) · sharpen(sigma, threshold)` → Image
- `img.brightness(d) · contrast(c) · hue(deg) · saturate(f) · opacity(f)` → Image
- `img.fill(c) · setPixel(x, y, c) · getPixel(x, y)` → nil · str
- `img.rect(x, y, w, h, { fill, stroke, width, radius }) · circle(cx, cy, r, opts) · ellipse(cx, cy, rx, ry, opts)` → nil — Anti-aliased (tiny-skia).
- `img.line(x1, y1, x2, y2, { color, width }) · polygon([[x, y], …], { fill, stroke, closed })` → nil
- `img.text(str, x, y, { size = 16, color, font, bold, align }) · measureText(str, opts)` → nil · { width, height } — `font`: a .ttf/.otf path or a family (`"sans-serif"`, `"monospace"`…).
- `img.paste(other, x, y, { opacity }) · drawSvg(svg, x, y, opts)` → nil — Alpha-blended.
- `img.save(path, { quality, background }) · encode(format) · toBase64(format) · toDataUrl(format)` — Format from the extension; JPEG flattens alpha over white. `encode` → buffer.

```fogu
import image from "fogu:image"
const card = image.new(320, 160, "#1e293b")
card.rect(16, 16, 96, 96, { fill: "#f97316", radius: 16 })
card.circle(250, 64, 40, { stroke: "white", width: 4 })
card.text("Fogu", 130, 110, { size: 28, color: "white", bold: true })
card.save("card.png")?
print(card.width, card.height, card.getPixel(30, 30))
const thumb = card.resize(160).grayscale()
print(thumb.width, thumb.height, image.info("card.png")?)
let frames = []
for i in 0..4 {
    const f = image.new(32, 32, "white")
    f.circle(16, 16, 4 + i * 3, { fill: "#f97316" })
    frames.push(f)
}
image.writeGif("pulse.gif", frames, { delay: 80ms })?
print(len(image.frames("pulse.gif")?))
```

output:

```text
320 160 #f97316
160 80 {format: png, height: 160, width: 320}
4
```

## fogu:plot

```fogu
import plot from "fogu:plot"
```

Charts in the style of matplotlib — line, scatter, area, bar (grouped), histogram and pie/donut — drawn as SVG and saved as SVG, PNG, JPEG or WebP. Works with lists and ranges (arrays and data frames from the `datascience` lib: pass `a.toList()` / `df.col(name)`).

- `plot.figure({ title, xlabel, ylabel, width = 800, height = 450, theme = "light" | "dark", grid = true, legend = true, xmin, xmax, ymin, ymax, background })` → Figure
- `plot.palette` → list — The default series colours, in order.
- `fig.line(x?, y, { label, color, width, dash, marker, size, opacity }) · scatter(…) · area(…)` → nil — `line(y)` uses 0, 1, 2… as x.
- `fig.bar(categories, values, { label, color })` → nil — Several `bar` calls are grouped.
- `fig.hist(values, { bins = 10 }) · fig.pie(labels, values, { donut })` → nil
- `fig.hline(y, { color }) · vline(x) · text(x, y, str) · title(t) · xlabel(t) · ylabel(t)` → nil
- `fig.svg() · fig.image({ scale }) · fig.save(path, { scale = 2, quality })` → str · Image · nil
- `plot.line(x, y, options) · plot.bar · plot.scatter · plot.area · plot.hist · plot.pie` → Figure — One-series shortcuts (options also take the figure options).

```fogu
import plot from "fogu:plot"
const fig = plot.figure({ title: "Sales", xlabel: "month", ylabel: "€" })
fig.area([1, 2, 3, 4, 5, 6], [10, 14, 9, 17, 21, 19], { label: "2025" })
fig.line([1, 2, 3, 4, 5, 6], [8, 11, 13, 15, 14, 22], { label: "2026", dash: true, marker: true })
fig.save("sales.png")?
const langs = plot.figure({ title: "Languages", theme: "dark" })
langs.bar(["Fogu", "Rust", "Go"], [42, 30, 25], { label: "2025" })
langs.bar(["Fogu", "Rust", "Go"], [55, 33, 22], { label: "2026" })
langs.save("langs.svg")?
print(plot.pie(["A", "B"], [70, 30], { donut: true }).svg().starts_with("<svg"))
```

output:

```text
true
```

## fogu:docker

```fogu
import docker from "fogu:docker"
```

Control Docker or Podman (containers, images, networks, volumes, compose projects, Swarm services) and write or edit Dockerfiles and compose files. Commands use the `docker`/`podman` CLI (`FOGU_CONTAINER_ENGINE` or `docker.use("podman")`); `docker.remote(ssh)` runs everything on a server through [fogu:ssh](#fogussh). A failing command is an error value with its stderr.

### Containers, images, networks

- `docker.engine · docker.available() · docker.version() · docker.raw(args, { cwd })` — `raw` never fails on exit codes.
- `docker.ps({ all, filter }) · docker.status(container)` → list · map — `status`: running, state, health, exitCode, startedAt, restarts, image.
- `docker.run(image, { name, detach = true, rm, ports, env, volumes, network, restart, labels, workdir, user, entrypoint, command, args })` → str · error — The container id (or the output when `detach: false`).
- `docker.start(name) · stop · restart · kill · pause · unpause · rm(name, { force, volumes })` → nil · error
- `docker.logs(name, { tail, since, timestamps }) · exec(name, command, { user, workdir, env }) · inspect(name) · stats() · cp(from, to)`
- `docker.images() · pull · push · tag · rmi · build(context, { tag, file, args, target, noCache, platform })`
- `docker.networks() · volumes() · createNetwork · removeNetwork · createVolume · removeVolume · prune(what)`

### Compose and Swarm services

- `docker.compose(file?, { project, cwd, envFile })` → ComposeProject — On a remote engine a local compose file is copied first.
- `p.up(services?, { detach = true, build, pull, wait, removeOrphans }) · down({ volumes, images }) · ps() · logs(svc?, { tail })`
- `p.services() · p.status(service)` → list · map — `{ name, state, running, status, health, containers, ports }`, including services not created yet.
- `p.restart(svc?) · stop · start · pull · build · rm · exec(service, command) · config()`
- `docker.services({ filter }) · docker.service(name)` → list · SwarmService — Swarm: `status()`, `tasks()`, `restart()` (rolling), `stop()`, `start(n)`, `scale(n)`, `update({ image, replicas, env })`, `logs()`, `remove()`.
- `docker.readCompose(path) · writeCompose(path, value) · composeString(value)` — Compose files as maps, written with the usual key order.

### Dockerfiles

- `docker.dockerfile(from?, { as, platform }) · parseDockerfile(text) · readDockerfile(path)` → Dockerfile
- `df.from · run(cmd | [cmds]) · copy(src, dest, { from, chown, chmod }) · add · workdir · env(k, v | map) · arg · label · expose(…) · volume(…) · user · cmd · entrypoint · healthcheck(cmd, { interval, timeout, retries }) · comment · raw` → nil — A list of commands becomes one `RUN` joined with `&&`.
- `df.instructions · find(instr) · replace(instr, value) · insert(i, instr, value) · remove(i)` — Edit an existing Dockerfile.
- `df.toString() · df.save(path = "Dockerfile")`

```fogu
import docker from "fogu:docker"
const df = docker.dockerfile("node:20-alpine", { as: "app" })
df.workdir("/app")
df.copy("package*.json", ".")
df.run(["npm ci --omit=dev", "npm cache clean --force"])
df.env({ NODE_ENV: "production" })
df.expose(3000)
df.cmd(["node", "server.js"])
print(df.toString())
docker.writeCompose("compose.yaml", { services: { web: { build: ".", ports: ["3000:3000"], restart: "always" } } })?
print(docker.composeString(docker.readCompose("compose.yaml")?))
```

output:

```text
FROM node:20-alpine AS app
WORKDIR /app
COPY package*.json .
RUN npm ci --omit=dev \
    && npm cache clean --force
ENV NODE_ENV=production
EXPOSE 3000
CMD ["node","server.js"]

services:
  web:
    build: .
    restart: always
    ports:
    - 3000:3000
```

```fogu
import docker from "fogu:docker"
import ssh from "fogu:ssh"
const id = docker.run("nginx:alpine", { name: "web", ports: { "8080": "80" } })?
print(docker.status("web")?.running, docker.exec("web", "nginx -v")?.stderr)
docker.rm("web", { force: true })?
const app = docker.compose("compose.yaml", { project: "shop" })
app.up()?
for s in app.services()? { print(s.name, s.state) }
app.restart("web")?
const prod = docker.remote(ssh.connect("deploy@prod.example.com")?)
print(prod.ps()?)
```

output (with Docker):

```text
true nginx version: nginx/1.27.2
web running
worker running
[{Names: shop-web-1, State: running, …}]
```

## fogu:service

```fogu
import service from "fogu:service"
```

Linux services with systemd: generate unit files and `service.sh` management scripts, install, deploy, control and inspect them — locally or on a server with `{ ssh }`. Commands run `systemctl`/`journalctl` (with `sudo -n` when `sudo: true`).

- `service.define({ name, exec, args, description, user = "root", group, workdir, env, envFile, after = "network.target", type = "simple", restart = "always", restartSec = 5, limitNofile = 65535, wantedBy, extra, sudo, dir, ssh })` → Service — `extra`: `{ Service: { MemoryMax: "1G" } }`; `ssh`: a connection or `"user@host"`.
- `svc.unit() · svc.script()` → str — The `.service` file · a bash script: `create start stop restart status remove logs`.
- `svc.writeUnit(path?) · svc.writeScript(path = "service.sh") · svc.installScript(path)` → nil · error — `installScript` writes it on the (remote) host.
- `svc.install() · svc.uninstall()` → nil · error — Unit file, daemon-reload, enable · stop, disable, remove.
- `svc.deploy(localBinary)` → nil · error — Copies the program to its `exec` path (scp on a server), installs and restarts.
- `svc.start() · stop · restart · reload · enable · disable · isActive() · isEnabled() · logs({ lines, since })`
- `svc.status() · service.status(name, { ssh })` → map · error — `{ active, sub, enabled, running, pid, memory, since, exitStatus, description }`.
- `service.list({ all, ssh }) · service.start(name, { sudo, ssh }) · stop · restart · reload · enable · disable · logs(name, opts) · daemonReload()`
- `service.parseUnit(text) · service.readUnit(name | path, { ssh }) · service.unitString(map)` — Unit files as `{ Unit: {…}, Service: {…}, Install: {…} }`.

```fogu
import service from "fogu:service"
const kv = service.define({
    name: "microaitec-kv",
    exec: "/apps/microaitec/kv/one_kv",
    args: ["--port", "9000"],
    workdir: "/apps/microaitec/kv",
    env: { RUST_LOG: "info" },
})
print(kv.unit())
kv.writeScript("service.sh")?           // ./service.sh create | start | stop | restart | status | remove | logs
print(service.parseUnit(kv.unit()).Service.ExecStart)
```

output:

```text
[Unit]
Description=microaitec-kv
After=network.target

[Service]
Type=simple
User=root
WorkingDirectory=/apps/microaitec/kv
Environment="RUST_LOG=info"
ExecStart=/apps/microaitec/kv/one_kv --port 9000
Restart=always
RestartSec=5
LimitNOFILE=65535

[Install]
WantedBy=multi-user.target

/apps/microaitec/kv/one_kv --port 9000
```

```fogu
import service from "fogu:service"
import ssh from "fogu:ssh"
const server = ssh.connect("deploy@prod.example.com")?
const api = service.define({ name: "api", exec: "/opt/api/api", workdir: "/opt/api", sudo: true, ssh: server })
api.deploy("target/release/api")?       // upload, install the unit, restart
print(api.status()?.running)
print(api.logs({ lines: 20 })?)
```

output (with a server):

```text
true
2026-10-15T20:12:01+00:00 prod api[4121]: listening on :8080
```

## fogu:zip

```fogu
import zip from "fogu:zip"
```

ZIP archives (create, extract, list, read, append; AES-256 passwords), tar and tar.gz archives and gzip data. Extraction refuses entries that would escape the target folder. Binary data comes back as a [buffer](#values) (inputs also take a str or a list of byte ints).

- `zip.zip(dest, source | [sources], { level = 6, store, password })` → int · error — Folders are added recursively, named like `zip -r`; returns the number of files.
- `zip.write(dest, { "name": str | bytes, "folder/": nil }, opts)` → nil · error — An archive from memory.
- `zip.add(zipPath, name, content, opts)` → nil · error — Appends to an existing archive.
- `zip.unzip(src, dest = ".", { password, only: [names] })` → list · error — The extracted paths.
- `zip.list(src) · zip.read(src, name, { bytes, password })` → list · str | buffer — `[{ name, size, compressedSize, isDir, encrypted, modified }]`.
- `zip.tar(dest, sources) · zip.untar(src, dest) · zip.listTar(src)` — `.tar.gz`/`.tgz` are gzip-compressed.
- `zip.gzip(str | bytes, { level }) · zip.gunzip(bytes, { bytes })` → buffer · str | buffer
- `zip.gzipFile(src, dest?) · zip.gunzipFile(src, dest?)` → str · error — The written path.

```fogu
import zip from "fogu:zip"
import fs from "fogu:fs"
fs.mkdir("site/css")?
fs.writeText("site/index.html", "<h1>hi</h1>")?
fs.writeText("site/css/app.css", "h1 { color: red }")?
print(zip.zip("site.zip", "site")?)
for e in zip.list("site.zip")? { print(e.name, e.size) }
print(zip.read("site.zip", "site/index.html")?)
print(zip.unzip("site.zip", "copy")?)
zip.zip("secret.zip", "site/index.html", { password: "s3cret" })?
print(zip.read("secret.zip", "index.html", { password: "s3cret" })?)
zip.tar("site.tar.gz", "site")?
print(zip.untar("site.tar.gz", "restored")?)
print(zip.gunzip(zip.gzip("hello hello hello"))?)
```

output:

```text
2
site/ 0
site/css/ 0
site/css/app.css 17
site/index.html 11
<h1>hi</h1>
[copy/site/css/app.css, copy/site/index.html]
<h1>hi</h1>
[restored/site/css/app.css, restored/site/index.html]
hello hello hello
```

## fogu:protobuf

```fogu
import protobuf from "fogu:protobuf"
```

Protocol Buffers without code generation: `.proto` files are compiled at run time in pure Rust (protox — no `protoc`), messages are encoded from and decoded to Fogu maps (prost-reflect). Field names follow the proto3 JSON mapping (camelCase; `protoNames` for the original ones); 64-bit integers are ints; `bytes` fields are base64 text; well-known types (`Timestamp`, `Duration`…) use their JSON forms.

- `protobuf.load(path | [paths], { includes: [folders] })` → ProtoSchema · error — Imports are searched in `includes` (default: the files' folders).
- `protobuf.parse(source, { name, imports: { "file.proto": source } })` → ProtoSchema · error — Google's well-known types are built in.
- `protobuf.loadDescriptor(path | bytes)` → ProtoSchema · error — A FileDescriptorSet (`protoc --descriptor_set_out`, `buf build`).
- `schema.messages · schema.enums · schema.services` → list — Services: `{ name, methods: [{ name, input, output, clientStreaming, serverStreaming }] }`.
- `schema.encode(type, map) · schema.decode(type, bytes, { defaults, protoNames, enumNumbers })` → buffer · map — Unknown fields and wrong types are error values; so is a proto2 message without one of its `required` fields, written or read.
- `schema.toJson(type, bytes) · schema.fromJson(type, json) · schema.validate(type, map)` — proto3 JSON.
- `schema.fields(type) · schema.enumValues(enum)` → list · map — `[{ name, jsonName, number, type, repeated, map }]`.
- `schema.descriptor() · schema.saveDescriptor(path)` → buffer · nil

```fogu
import protobuf from "fogu:protobuf"
const schema = protobuf.parse("
syntax = \"proto3\";
package shop;
enum Status { UNKNOWN = 0; PAID = 1; }
message Item { string sku = 1; int32 qty = 2; double price = 3; }
message Order { int64 id = 1; string customer_name = 2; repeated Item items = 3; Status status = 4; }
")?
print(schema.messages)
const bytes = schema.encode("shop.Order", { id: 42, customerName: "Ana", items: [{ sku: "cafe", qty: 2, price: 4.5 }], status: "PAID" })?
print(len(bytes), "bytes")
print(schema.decode("shop.Order", bytes)?)
print(schema.toJson("shop.Order", bytes)?)
const _, err = schema.encode("shop.Item", { nope: 1 })
print(err)
```

output:

```text
[shop.Item, shop.Order]
28 bytes
{customerName: Ana, id: 42, items: [{price: 4.5, qty: 2, sku: cafe}], status: PAID}
{"id":"42","customerName":"Ana","items":[{"sku":"cafe","qty":2,"price":4.5}],"status":"PAID"}
error: protobuf: unrecognized field name 'nope' at line 1 column 7
```
