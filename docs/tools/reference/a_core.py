"""Standard library reference: overview, globals, values and core modules."""

G = "Standard library"
C = "Core modules"

MODULE_TABLE = [
    ("Core", "fogu:math fogu:json fogu:time fogu:types fogu:system fogu:fs fogu:path fogu:process fogu:sync fogu:stream fogu:test fogu:log fogu:regex fogu:crypto fogu:password"),
    ("Data formats", "fogu:csv fogu:excel fogu:yaml fogu:toml fogu:xml"),
    ("Storage", "fogu:kv fogu:surrealkv fogu:surrealdb fogu:sql fogu:orm fogu:redis fogu:s3 fogu:scylla fogu:etcd"),
    ("Web &amp; network", "fogu:http fogu:web fogu:jwt fogu:topcoat fogu:websocket fogu:socketio fogu:grpc fogu:net fogu:tls fogu:security"),
    ("Messaging &amp; events", "fogu:nats fogu:kafka fogu:rabbitmq fogu:mqtt fogu:broker fogu:fogumq fogu:foguMQ-client fogu:events fogu:cron"),
    ("Integrations", "fogu:mail fogu:ai fogu:ssh fogu:shell fogu:ffi fogu:playbook"),
]


def overview_table():
    rows = "".join(
        '<tr><td class="py-2 pr-4 font-medium whitespace-nowrap">%s</td><td class="py-2">%s</td></tr>'
        % (group, " ".join('<a class="text-ember-600 dark:text-ember-400 underline" href="#mod-%s"><code>%s</code></a>' % (m.split(":")[1], m) for m in mods.split()))
        for group, mods in MODULE_TABLE
    )
    return '<div class="overflow-x-auto mt-4"><table class="w-full text-sm"><tbody class="[&>tr]:border-b [&>tr]:border-slate-100 dark:[&>tr]:border-slate-800/60">%s</tbody></table></div>' % rows


SECTIONS = [
    {
        "id": "library",
        "group": G,
        "title": "Overview",
        "heading": "Standard library",
        "intro": "Modules are imported with <code>import name from \"fogu:name\"</code> (or by name: "
        "<code>import { parse } from \"fogu:json\"</code>). Each section below lists every function with its "
        "parameters and return value, and shows an example with its <strong>real output</strong> "
        "(the examples are run when this page is generated). " + overview_table(),
        "blocks": [
            {
                "h3": "Conventions",
                "text": "<strong>Errors are values.</strong> Operational failures — a missing file, a refused "
                "connection, a server error, malformed input — come back as an <code>error</code> value: handle them "
                "with <code>?</code> (propagate) or <code>const value, err = f()</code>. Programming mistakes — a "
                "wrong argument type, an unknown option — stop the program with a message. "
                "<strong>Options</strong> are passed as a last map argument: <code>f(x, { timeout: 5s })</code>. "
                "<strong>Durations</strong> accept a duration literal (<code>500ms</code>, <code>2s</code>, "
                "<code>1h</code>) or an int number of milliseconds; a duration has the fields <code>ns us ms</code> (int) and "
                "<code>seconds minutes hours</code> (float). Network operations wait cooperatively: other "
                "<code>fg</code> tasks keep running while one waits.",
                "example": r'''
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
''',
                "run": True,
            },
        ],
    },
    {
        "id": "globals",
        "group": G,
        "title": "Global functions",
        "intro": "Available everywhere, without an import.",
        "blocks": [
            {
                "api": [
                    ("print(...values)", "nil", "Writes the values separated by spaces and a newline (<code>Fogu.write</code> writes without them)."),
                    ("len(x)", "int", "Length of a <code>str</code> (characters), <code>list</code>, <code>map</code>, <code>buffer</code> (bytes) or <code>chan</code> (queued items)."),
                    ("typeof(x)", "str", "<code>int float str bool nil list map buffer fn duration chan error struct …</code>"),
                    ("str(x)", "str", "Text form of any value (the same text <code>print</code> shows)."),
                    ("int(x)", "int · error", "From a float (truncates), a numeric str or a bool. A text that is not a number gives an error value: <code>const [n, err] = int(text)</code>, or <code>int(text)?</code>."),
                    ("float(x)", "float", "From an int or a numeric str."),
                    ("bytes(x, encoding = \"utf8\")", "buffer", "A new <a class=\"underline\" href=\"#values\">buffer</a>: from a str (encodings <code>utf8 hex base64 base64url latin1</code>), an int <code>n</code> (n zero bytes), a list of byte ints, or a buffer (a copy)."),
                    ("clock()", "float", "Seconds since the UNIX epoch, with fractions — use differences to measure time."),
                    ("error(message, cause?)", "error", "A new error value; <code>err.message</code>, <code>err.cause</code>."),
                    ("panic(...values)", "—", "Stops the program with a message (for impossible situations)."),
                    ("timeout(d)", "chan", "A channel that receives once after <code>d</code> (use with <code>select</code>)."),
                    ("close(ch)", "nil", "Closes a channel: receivers get <code>nil</code> once it is empty."),
                ],
                "example": r'''
print(len("olá"), len([1, 2, 3]), len({ a: 1 }))
print(typeof(1), typeof(1.5), typeof("x"), typeof(nil), typeof([]), typeof({}), typeof(2s), typeof(bytes(2)))
print(str(42) + "!", int("17") + 1, int(3.9), float("2.5") * 2)
const e = error("disk full")
print(typeof(e), e.message)
const t0 = clock()
print(clock() - t0 < 1)
''',
                "run": True,
            },
        ],
    },
    {
        "id": "values",
        "group": G,
        "title": "Strings, lists, maps and buffers",
        "intro": "Methods of the built-in values. Indexes start at 0; negative indexes count from the end in "
        "<code>slice</code>.",
        "blocks": [
            {
                "h3": "str",
                "api": [
                    ("s.len()", "int", "Number of characters."),
                    ("s.upper() · s.lower()", "str", "Case conversion."),
                    ("s.trim()", "str", "Without leading and trailing whitespace."),
                    ("s.split(sep)", "list", "Parts between <code>sep</code>."),
                    ("s.lines() · s.chars()", "list", "Lines (without line endings) · single characters."),
                    ("s.contains(t) · s.starts_with(t) · s.ends_with(t)", "bool", "Substring tests."),
                    ("s.index_of(t)", "int", "Character index of the first <code>t</code>, or <code>-1</code>."),
                    ("s.replace(old, new)", "str", "Every <code>old</code> replaced."),
                    ("s.repeat(n)", "str", "<code>s</code> repeated <code>n</code> times."),
                    ("s.slice(start, end?)", "str", "Characters from <code>start</code> up to (not including) <code>end</code>."),
                ],
                "example": r'''
const s = "  Fogu, fast & small  "
print(s.trim().upper(), s.trim().split(", "))
print("a-b-c".replace("-", "+"), "ab".repeat(3), "olá mundo".slice(4))
print("main.fg".ends_with(".fg"), "fogu".index_of("g"), "x\ny".lines(), "abc".chars())
print(`template: ${1 + 1} items`)
''',
                "run": True,
            },
            {
                "h3": "list",
                "api": [
                    ("l.push(x...) · l.pop()", "list · value", "Add to / remove from the end. <code>push</code> returns the list itself (chainable: <code>xs.push(1).push(2)</code>)."),
                    ("l.unshift(x) · l.shift()", "nil · value", "Add to / remove from the start."),
                    ("l.insert(i, x) · l.remove(i)", "nil · value", "At an index."),
                    ("l.first() · l.last()", "value", "<code>nil</code> when empty."),
                    ("l.contains(x) · l.index_of(x)", "bool · int", "Search by value."),
                    ("l.join(sep)", "str", "Items as text joined with <code>sep</code>."),
                    ("l.reverse() · l.sort(fn?)", "list", "New list; <code>sort</code> takes an optional comparator <code>(a, b) =&gt; int</code>."),
                    ("l.slice(start, end?) · l.concat(other)", "list", "Copies."),
                    ("l.map(fn) · l.filter(fn) · l.find(fn)", "list · list · value", "Functional helpers."),
                    ("l.any(fn) · l.all(fn) · l.each(fn)", "bool · bool · nil", ""),
                    ("l.reduce(fn, initial)", "value", "<code>fn(acc, item)</code> over the items."),
                    ("l.clone() · l.deepClone()", "list", "Copies. <code>clone</code>: a new list of the same items (shared). <code>deepClone</code>: every list, map, struct, buffer and tuple inside copied too, nothing shared that can change; a value reached twice is copied once and cycles are kept. A copy is never frozen, even of a <code>const</code>."),
                    ("l.clear() · l.len()", "nil · int", ""),
                ],
                "example": r'''
let nums = [5, 3, 8, 1]
nums.push(10)
print(nums, nums.sort(), nums.sort((a, b) => b - a))
print(nums.map((n) => n * 2), nums.filter((n) => n > 4), nums.find((n) => n > 6))
print(nums.reduce((acc, n) => acc + n, 0), nums.any((n) => n > 9), nums.all((n) => n > 0))
print(nums.slice(1, 3), nums.first(), nums.last(), nums.join(" | "))
''',
                "run": True,
            },
            {
                "h3": "map",
                "api": [
                    ("m.keys() · m.values() · m.entries()", "list", "Entries are <code>[key, value]</code> pairs."),
                    ("m.has(key)", "bool", ""),
                    ("m.get(key, default?)", "value", "The value, or <code>default</code> (nil)."),
                    ("m.set(key, value) · m[key] = value", "map", "<code>set</code> returns the map itself (chainable)."),
                    ("m.remove(key)", "value", "Removes and returns the value."),
                    ("m.merge(other)", "map", "A new map; <code>other</code> wins on equal keys."),
                    ("m.clone() · m.deepClone()", "map", "<code>clone</code>: a new map with the same entries (a shallow copy: the values inside are shared, and stay frozen when they belong to a <code>const</code>). <code>deepClone</code>: a copy that shares nothing that can change, as for lists. Functions and native objects (connections, files) are shared by both."),
                    ("m.len() · m.clear()", "int · nil", ""),
                ],
                "example": r'''
let user = { name: "Ana", age: 30 }
user.city = "Lisboa"
print(user.keys(), user.has("age"), user.get("email", "none"))
print(user.merge({ age: 31, admin: true }))
for entry in user.entries() { print(entry[0], "=", entry[1]) }
''',
                "run": True,
            },
            {
                "h3": "buffer",
                "text": "A mutable sequence of bytes, for binary data: files, network packets, protocols. Built with "
                "<code>bytes(...)</code>; <code>typeof</code> gives <code>\"buffer\"</code> and <code>buffer</code> works as a "
                "type annotation. <code>b[i]</code> reads an int 0..255 and <code>b[i] = n</code> writes one (any other value "
                "stops the program); <code>for x in b</code> and <code>for i, x in b</code> walk the bytes; <code>==</code> "
                "compares the bytes; <code>print</code> shows the first 32 bytes in hex and <code>json.stringify</code> writes an "
                "array of ints. The network modules (<code>fogu:net</code>, <code>fogu:websocket</code>, <code>res.bytes()</code> "
                "of <code>fogu:http</code>) and <code>zip image protobuf serial usb kafka</code> return binary data as buffers; "
                "their inputs also accept a str or a list of byte ints.",
                "api": [
                    ("b.len() · b.isEmpty()", "int · bool", ""),
                    ("b.text(enc = \"utf8\") · b.toString(enc)", "str", "Decoded (<code>utf8 hex base64 base64url latin1</code>; invalid UTF-8 becomes U+FFFD)."),
                    ("b.hex() · b.base64() · b.toList()", "str · str · list", ""),
                    ("b.get(i)", "int · nil", "The byte, or <code>nil</code> out of range."),
                    ("b.push(byte...) · b.append(x...) · b.write(x...)", "buffer", "Add to the end, in place, and return the buffer (chainable); <code>append</code>/<code>write</code> take a str, a buffer, a list or byte ints."),
                    ("b.concat(x...)", "buffer", "A new buffer: <code>b</code> followed by the arguments."),
                    ("b.slice(start, end?) · b.copy() · b.clone()", "buffer", "Copies; negative indexes count from the end."),
                    ("b.indexOf(needle, from = 0) · b.includes(needle)", "int · bool", "<code>needle</code>: a byte, a str or a buffer; <code>-1</code> when missing."),
                    ("b.startsWith(x) · b.endsWith(x) · b.equals(x)", "bool", ""),
                    ("b.split(sep)", "list", "Buffers between <code>sep</code>."),
                    ("b.fill(byte, start?, end?) · b.reverse() · b.clear()", "buffer · buffer · nil", "In place."),
                    ("b.readU8 · readI8 · readU16 · readI16 · readU32 · readI32 · readI64 · readF32 · readF64 (offset, bigEndian = false)", "int · float", "A number at <code>offset</code>, little-endian unless <code>bigEndian</code>."),
                    ("b.writeU8 … b.writeF64(offset, value, bigEndian = false)", "", "Writes a number at <code>offset</code>."),
                ],
                "example": r'''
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
''',
                "run": True,
            },
        ],
    },
    {
        "id": "fogu-object",
        "group": G,
        "title": "The Fogu object",
        "intro": "Runtime helpers available everywhere, without an import.",
        "blocks": [
            {
                "api": [
                    ("Fogu.version · Fogu.os", "str", "Fogu's version · <code>windows</code>, <code>linux</code>, <code>macos</code>…"),
                    ("Fogu.cores() · Fogu.cores(n) · Fogu.cores([cpus])", "int · list · error", "How many threads the runtime uses for networking and blocking work (default: the machine's CPUs) · use <code>n</code> · run only on those CPUs (Linux, Windows). Set it at the top of the program — once the runtime has started it is an error value. Also <code>--cores 4</code>, <code>--cores 0,2-3</code>, <code>$FOGU_CORES</code>."),
                    ("Fogu.env", "map", "Environment variables."),
                    ("Fogu.args", "list", "Arguments after the script name (<code>fogu run app.fg a b</code>)."),
                    ("Fogu.file(path)", "File", "<code>text() lines() json() write(data) append(data) exists() size() remove()</code>, fields <code>path name ext dir</code>. <code>data</code> is a str (UTF-8) or a buffer (its bytes); another type stops the program."),
                    ("Fogu.asset(path)", "str", "A project file: relative to the project root — and inside <code>fogu build --compile</code> executables, the extracted embedded files."),
                    ("Fogu.run(cmd, args?, opts?)", "map · error", "Runs a program → <code>{ ok, code, stdout, stderr }</code> (see <a class=\"underline\" href=\"#mod-process\">fogu:process</a>)."),
                    ("Fogu.glob(pattern)", "list", "Files matching <code>*</code>, <code>?</code> and <code>**</code>."),
                    ("Fogu.hash(data, algo?)", "str", "Hex digest, <code>sha256</code> (default) or <code>sha512</code>."),
                    ("Fogu.sql(url)", "Database", "Same as <code>sql.open(url)</code>."),
                    ("Fogu.sleep(d)", "nil", "Waits (other tasks keep running)."),
                    ("Fogu.signal.wait(names = [\"SIGINT\", \"SIGTERM\"], { timeout })", "str · nil", "Keeps the program alive (servers — fogu:web/http requests are answered while it waits — and <code>fg</code> tasks keep running) until one of the signals or events happens; returns its name, <code>nil</code> after <code>timeout</code>."),
                    ("Fogu.signal.on(name, fn(data)) · off(name) · emit(name, data?) · last · names", "", "Handlers for OS signals (<code>SIGINT SIGTERM SIGHUP SIGQUIT SIGUSR1 SIGUSR2</code>; Windows: <code>SIGINT SIGBREAK SIGTERM</code>) or the program's own events; they run as <code>fg</code> tasks. With no handler and nobody waiting, SIGINT/SIGTERM still end the program (exit code 130/143) — after releasing sshfs mounts, browsers and SurrealKV/broker stores. <code>emit</code> also simulates a signal."),
                    ("Fogu.host.embedded · Fogu.host.emit(name, data)", "bool", "When the runtime is embedded through the C API (<a class=\"underline\" href=\"#embed\">libfogu_rt</a>): calls the host's callback; <code>false</code> without one."),
                    ("Fogu.write(...values)", "nil", "Like <code>print</code>, without spaces or newline (streaming output)."),
                    ("Fogu.watch(path | [paths], { recursive = true, debounce = 50ms })", "Watcher · error", "File system events: <code>w.next(timeout?)</code> → <code>{ kind, path, paths }</code> (<code>create modify remove rename</code>; absolute paths, written with <code>/</code>), <code>tryNext()</code>, <code>close()</code>."),
                    ("Fogu.exit(code?)", "—", "Ends the program."),
                ],
                "example": r'''
Fogu.file("notes.txt").write("one\ntwo")?
const f = Fogu.file("notes.txt")
print(f.name, f.ext, f.exists(), f.size(), f.lines()?)
print(Fogu.hash("abc"))
print(typeof(Fogu.env), typeof(Fogu.args), Fogu.asset("data/logo.png").ends_with("data/logo.png"))
Fogu.write("no newline: ", 1, 2)
print()
''',
                "run": True,
            },
            {
                "text": "Signals and the program's events (<code>emit</code> stands in for a real Ctrl+C here):",
                "example": r'''
let seen = []
Fogu.signal.on("job.done", fn(d) { seen.push(d.id) })
Fogu.signal.emit("job.done", { id: 7 })
fg fn() {
    Fogu.sleep(10ms)
    Fogu.signal.emit("SIGINT")          // a real one comes from Ctrl+C / kill -INT
}()
print("stopping on", Fogu.signal.wait())
print(seen, Fogu.signal.wait("never", { timeout: 20ms }))
''',
                "run": True,
            },
            {
                "text": "Watching files — rebuild on every change:",
                "example": r'''
const w = Fogu.watch("src")?
while true {
    const ev = w.next()?
    print(ev.kind, ev.path)
    Fogu.run("fogu", ["test"])
}
''',
                "title": "watch.fg",
                "output": "modify /home/ana/app/src/app.fg\ncreate /home/ana/app/src/new.fg\nremove /home/ana/app/src/old.fg",
            },
        ],
    },
    # ------------------------------------------------------------------ core
    {
        "id": "mod-math",
        "group": C,
        "title": "fogu:math",
        "import": 'import math from "fogu:math"',
        "intro": "Numbers. Rounding to an int (<code>floor ceil trunc round</code>) keeps ints as they are; a float with no int value "
        "(NaN, ±inf, beyond ±2^63) stops the program instead of becoming 0 or MAX_INT; "
        "the other functions return floats. The JIT compiles these calls inside hot code with the same results.",
        "blocks": [
            {
                "api": [
                    ("math.PI · E · TAU · LN2 · LN10 · SQRT2 · EPSILON · INF · NAN", "float", "Constants."),
                    ("math.MAX_INT · math.MIN_INT", "int", "The int range (64-bit)."),
                    ("math.abs(x) · math.sign(x)", "number", "Ints stay ints; <code>sign</code> is -1, 0 or 1."),
                    ("math.sqrt(x) · cbrt(x) · pow(base, exp) · hypot(x, y)", "float", ""),
                    ("math.floor(x) · ceil(x) · trunc(x) · round(x)", "int", "<code>round</code> takes halves away from zero."),
                    ("math.round(x, digits) · math.fract(x)", "float", "Rounded to <code>digits</code> decimals; the fractional part."),
                    ("math.sin cos tan asin acos atan (x) · atan2(y, x)", "float", "Radians."),
                    ("math.sinh cosh tanh asinh acosh atanh (x)", "float", "Hyperbolic."),
                    ("math.exp(x) · exp2 · expm1 · log(x, base?) · log2 · log10 · log1p", "float", "<code>log(x)</code> is the natural logarithm."),
                    ("math.degrees(rad) · math.radians(deg)", "float", ""),
                    ("math.min(...) · math.max(...)", "number", "Of the arguments or of one list; keeps the winner's type."),
                    ("math.clamp(x, lo, hi) · math.lerp(a, b, t)", "number · float", "<code>clamp</code> of ints is an int."),
                    ("math.isNaN(x) · isInf(x) · isFinite(x)", "bool", ""),
                    ("math.gcd(a, b) · lcm(a, b) · factorial(n) · isPrime(n)", "int · bool", "Ints; overflow is an error."),
                    ("math.band(a, b) · bor(a, b) · bxor(a, b) · bnot(a)", "int", "Bit operations on ints (64-bit two's complement): and, or, exclusive or, complement."),
                    ("math.shl(a, n) · shr(a, n) · ushr(a, n)", "int", "Shifts: left, right keeping the sign, right filling with zeros. 64 or more shifts everything out; a negative <code>n</code> shifts the other way. With the sized conversions: <code>uint32(math.shl(x, 8))</code>."),
                    ("math.popcount(a) · clz(a) · ctz(a)", "int", "Bits set, leading zeros, trailing zeros (64 for 0). Compiled code calls every bit function natively."),
                    ("math.sum(list) · mean(list) · median(list)", "number · float", "<code>sum</code> of ints is an int."),
                    ("math.random() · randomInt(min, max) · uniform(lo, hi)", "float · int · float", "<code>[0, 1)</code>; both ends included; <code>[lo, hi)</code>. Not for secrets: use <code>crypto</code>."),
                    ("math.choice(list) · math.shuffle(list) · math.seed(n)", "value · list · nil", "A random element (<code>nil</code> if empty); shuffles in place and returns the list; a repeatable sequence."),
                ],
                "example": r'''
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
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-json",
        "group": C,
        "title": "fogu:json",
        "import": 'import json from "fogu:json"',
        "blocks": [
            {
                "api": [
                    ("json.parse(text)", "value · error", "JSON text → maps, lists, str, int, float, bool, nil. Invalid JSON is an error value."),
                    ("json.stringify(value, { strict })", "str · error", "Compact JSON (map keys in order). NaN and infinity are written <code>null</code> and a value JSON has no form for as its type name; with <code>strict: true</code> they are an error instead."),
                ],
                "example": r'''
import json from "fogu:json"
const data = json.parse("{\"name\": \"Ana\", \"tags\": [\"a\", \"b\"], \"age\": 30}")?
print(data.name, data.tags, typeof(data.age))
print(json.stringify({ ok: true, list: [1, 2.5, nil] }))
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-types",
        "group": C,
        "title": "fogu:types",
        "import": 'import types from "fogu:types"',
        "intro": "Runtime type checks, lenient conversions and schemas for data that comes from outside "
        "(JSON bodies, query strings, environment variables, files).",
        "blocks": [
            {
                "api": [
                    ("types.isInt isFloat isNumber isStr isBool isNil isList isMap isBuffer isFn isError isDuration isRange isStruct isObject isChan (v)", "bool", ""),
                    ("types.isEmpty(v)", "bool", "<code>nil</code>, <code>\"\"</code>, <code>[]</code>, <code>{}</code>, an empty buffer or range."),
                    ("types.of(v)", "str", "Like <code>typeof</code>, but the name of a struct or native object (<code>\"User\"</code>, <code>\"Date\"</code>)."),
                    ("types.toInt toFloat toBool toStr toList toMap (v, default?)", "value · error", "Lenient conversions: <code>\" 0x1F \"</code> → 31, <code>\"1_000\"</code> → 1000, <code>\"yes\"/\"off\"</code> → bool, a struct → map, pairs → map. When it can't convert: <code>default</code>, or an error value."),
                    ("types.is(v, spec)", "bool", "Whether <code>v</code> matches the spec."),
                    ("types.check(v, spec)", "value · error", "<code>v</code>, or an error value naming the first problem with its path (<code>tags[1]: expected str, got int 2</code>)."),
                    ("types.validate(v, spec)", "list", "Every problem (empty when valid)."),
                    ("types.assert(v, spec)", "value", "Like <code>check</code>, but a mismatch stops the program."),
                    ("types.coerce(v, spec)", "value · error", "A copy where texts become the ints, floats and bools the spec asks for (query strings, forms, env vars), then checked."),
                    ("types.equal(a, b) · types.clone(v)", "bool · value", "Deep equality (structs by fields); a deep copy."),
                    ("spec", "", "A type name (<code>any nil bool int float number str list map buffer fn error duration range struct object chan</code>, or a struct/object name); <code>\"T?\"</code> also nil, <code>\"A|B\"</code>, <code>\"[T]\"</code> a list of T, <code>\"{T}\"</code> a map of T; <code>[spec]</code>; <code>{ field: spec, \"opt?\": spec }</code>; or <code>{ \"$type\": spec, min, max, minLen, maxLen, pattern, oneOf, nullable, fields, items, strict }</code>."),
                    ("types.str() int() float() number() bool() any() duration() buffer()", "Schema", "Schemas in the style of Zod: a spec with methods. Every method returns a new schema."),
                    ("types.object({ field: schema | spec, … }, { strict }) · types.list(item) · types.map(values)", "Schema", "A map with those fields (a field made with <code>.optional()</code> may be missing or nil; <code>strict</code> refuses unknown fields); a list of <code>item</code>; a map whose values match <code>values</code>."),
                    ("types.enum([values]) · types.literal(v) · types.union([schemas]) · types.instance(\"Date\") · types.schema(spec)", "Schema", "One of the values; exactly <code>v</code>; a value that matches one of the schemas; a struct or native object by name; a plain spec as a schema."),
                    ("schema.min(n) max(n) minLen(n) maxLen(n) length(n) pattern(re) email() url() uuid() oneOf([…]) optional() nullable() default(v) strict() describe(text)", "Schema", "The constraints of the spec table (<code>min</code>/<code>max</code> are the value of a number or the length of a text, list or map); <code>default(v)</code> fills a missing field in <code>parse</code> and <code>coerce</code>."),
                    ("schema.parse(v)", "value · error", "<code>v</code> with its defaults, or an error value with the first problem (<code>const u, err = User.parse(body)</code>)."),
                    ("schema.safeParse(v)", "map", "<code>{ ok: true, value }</code>, or <code>{ ok: false, errors: [every problem] }</code>."),
                    ("schema.is(v) · validate(v) · assert(v) · coerce(v) · spec()", "bool · list · value · value · error · map", "As the module functions, for this schema; <code>spec()</code> is the plain spec it stands for (usable anywhere a spec is)."),
                ],
                "example": r'''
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
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-time",
        "group": C,
        "title": "fogu:time",
        "import": 'import time from "fogu:time"',
        "intro": "Clocks, waits and dates. A Date is an instant plus a time zone (UTC unless you choose another); "
        "its fields and <code>format</code> use that zone. The IANA time zone database is built in.",
        "blocks": [
            {
                "api": [
                    ("time.now()", "int", "Milliseconds since the UNIX epoch."),
                    ("time.monotonic()", "float", "Seconds from a fixed point; never goes backwards (the wall clock can jump): measure durations with it."),
                    ("time.Date(at?, zone?)", "Date · error", "The current instant; or <code>at</code> = milliseconds, a text (as <code>time.parse</code>) or a map <code>{ year, month, day, hour, minute, second, millis, zone }</code>."),
                    ("time.zone() · time.setZone(name)", "str · nil · error", "The default zone of new dates (\"UTC\" at start): an IANA name (<code>\"America/Sao_Paulo\"</code>), <code>\"UTC\"</code> or <code>\"local\"</code> (the system's zone). An unknown name is an error value."),
                    ("time.localZone() · time.zones()", "str · list", "The system's zone (<code>TZ</code>, then the OS); every IANA name."),
                    ("time.parse(text, format?, zone?)", "Date · error", "RFC 3339 / ISO 8601, RFC 2822, <code>YYYY-MM-DD[ HH:MM[:SS]]</code>, or a strftime <code>format</code>. Texts without an offset are read in <code>zone</code> (default: the default zone)."),
                    ("time.format(date | ms, format, zone?)", "str", "strftime: <code>%Y %m %d %H %M %S %3f %A %a %B %b %j %U %Z %z %s</code>…"),
                    ("time.isLeapYear(y) · time.daysInMonth(y, m)", "bool · int", ""),
                    ("time.delay(d) · time.sleep(seconds)", "nil", "Waits; other <code>fg</code> tasks keep running."),
                ],
            },
            {
                "h3": "Date",
                "api": [
                    ("d.year · d.month · d.day", "int", "Month 1–12."),
                    ("d.hour · d.minute · d.second · d.millis · d.weekday", "int", "Weekday 0 = Sunday."),
                    ("d.zone · d.offset", "str · int", "The zone name; minutes east of UTC (São Paulo: -180)."),
                    ("d.dayOfYear · d.week · d.isLeapYear · d.daysInMonth", "int · bool", "<code>week</code> is the ISO week."),
                    ("d.getTime()", "int", "Milliseconds since the epoch (also <code>d.ms</code>)."),
                    ("d.toISOString() · d.iso()", "str", "UTC (<code>2026-10-10T12:00:00.000Z</code>); RFC 3339 with the zone's offset."),
                    ("d.toString() · d.format(fmt)", "str", "Human readable; strftime."),
                    ("d.setZone(name) · d.in(name)", "nil · Date", "The same instant in another zone: in place, or a copy."),
                    ("d.add(units) · d.sub(units)", "Date", "A new Date. <code>units</code>: a duration (<code>90m</code>), ms, or <code>{ years, months, weeks, days, hours, minutes, seconds, millis }</code> — calendar units follow the zone's clock (a day can be 23 or 25 hours; Jan 31 + 1 month = Feb 28)."),
                    ("d.startOf(unit) · d.clone()", "Date", "<code>year month week day hour minute second</code> (weeks start on Monday)."),
                    ("d.addMs(ms)", "nil", "Moves the date by <code>ms</code> (in place)."),
                    ("d.diff(other) · before · after · equals · sameDay", "int · bool", "Milliseconds between the dates; comparisons (a Date or ms)."),
                    ("getFullYear() getMonth() getDate() getDay() getHours() getMinutes() getSeconds() getMilliseconds() getTimezoneOffset()", "int", "JavaScript-style getters (month 0–11)."),
                ],
                "example": r'''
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
''',
                "run": True,
            },
        ],
    },
    {
        "id": "mod-system",
        "group": C,
        "title": "fogu:system",
        "import": 'import system from "fogu:system"',
        "blocks": [
            {
                "api": [
                    ("system.args", "list", "Script arguments (<code>fogu run app.fg a b</code> → <code>[a, b]</code>)."),
                    ("system.time()", "float", "Seconds since the epoch."),
                    ("system.readLine()", "str · nil", "The next line of stdin without its ending; <code>nil</code> at the end. Other <code>fg</code> tasks keep running while it waits."),
                    ("system.exit(code)", "—", "Ends the program."),
                    ("system.info.os · .arch · .family", "str", "<code>windows</code>/<code>linux</code>/<code>macos</code> · <code>x86_64</code>/<code>aarch64</code> · <code>windows</code>/<code>unix</code>."),
                    ("system.info.cores · .pid", "int", "Logical CPUs · process id."),
                    ("system.info.env(name)", "str · nil", "An environment variable."),
                    ("system.info.sleep_ms(ms)", "nil", "Blocks the whole program (prefer <code>time.delay</code>)."),
                ],
                "example": r'''
import system from "fogu:system"
const info = system.info
print(typeof(info.os), info.cores > 0, typeof(info.pid), system.args)
print(info.env("FOGU_DOES_NOT_EXIST"), system.time() > 0)
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-fs",
        "group": C,
        "title": "fogu:fs",
        "import": 'import fs from "fogu:fs"',
        "intro": "Files and folders. Failures (missing file, permission) are error values.",
        "blocks": [
            {
                "api": [
                    ("fs.readText(path)", "str · error", "Whole file as UTF-8 text."),
                    ("fs.readLines(path)", "list · error", "Lines without line endings."),
                    ("fs.writeText(path, text, { sync }?)", "nil · error", "Creates or replaces. <code>sync: true</code> (also on <code>writeBytes</code> and <code>append</code>): the data is on the disk (<code>fsync</code>) when the call returns. File calls never stop the other tasks: the caller waits, <code>fg</code> tasks and servers go on."),
                    ("fs.writeAtomic(path, text | buffer, { sync }?)", "nil · error", "Replaces the file all or nothing: after a crash or a power cut it holds the old content or the new one, never a mix. The data goes to a temporary file in the same folder (so the rename never crosses file systems), is synced, renamed over the file and the folder synced. <code>sync: false</code> skips the two syncs: still all or nothing for other programs, not across a power cut. A crash before the rename can leave <code>.&lt;name&gt;.&lt;pid&gt;.&lt;n&gt;.tmp</code> in the folder. Replaces a symbolic link by the file; keeps the permissions of the file it replaces (Unix). Use it for files a program must never find half written (state, configuration, indexes)."),
                    ("fs.sync(path)", "nil · error", "<code>fsync</code> of a file, or of a folder (after a rename or a new file, so the entry survives a power cut)."),
                    ("fs.readBytes(path) · fs.writeBytes(path, data)", "buffer · nil · error", "Binary files (an <code>.ico</code>, an image…): the whole file as a <code>buffer</code>; <code>writeBytes</code> takes a buffer, a str or a list of byte ints and creates or replaces."),
                    ("fs.append(path, text)", "nil · error", "Adds to the end (creates the file)."),
                    ("fs.exists(path) · fs.isFile(path) · fs.isDir(path)", "bool", ""),
                    ("fs.mkdir(path)", "nil · error", "Creates the folder and its parents."),
                    ("fs.list(path)", "list · error", "Names inside a folder, sorted."),
                    ("fs.stat(path)", "map · error", "<code>{ size, isFile, isDir, modified }</code> (modified: ms since the epoch)."),
                    ("fs.copy(from, to) · fs.move(from, to)", "nil · error", ""),
                    ("fs.remove(path)", "nil · error", "A file or an empty folder."),
                    ("fs.removeAll(path)", "nil · error", "A folder and everything inside."),
                    ("fs.glob(pattern)", "list", "Paths matching <code>*</code>, <code>?</code>, <code>**</code>, sorted."),
                    ("fs.cwd() · fs.tempDir()", "str", "Working folder · system temp folder."),
                    ("fs.createReadStream(path, { start, end, lines, bufferSize, root })", "ReadStream · error", "The file read a piece at a time, in constant memory. With <code>root</code> the path is a name from outside the program, kept under that folder (as <code>web.file</code>). <code>end</code> is inclusive; <code>lines: true</code> makes <code>for</code> give lines (str) instead of buffers."),
                    ("r.read(n = 64 KiB) · r.readLine() · r.readAll() · r.readText()", "buffer · str · nil · error", "<code>nil</code> at the end. Reads that would wait run off the interpreter thread: other <code>fg</code> tasks keep going."),
                    ("for chunk in r", "", "Every chunk (or line) until the end. An error ends the loop and stays in <code>r.error</code>."),
                    ("r.pipe(w)", "int · error", "Copies the rest into a <code>WriteStream</code> or a <code>web.stream()</code> response, off the interpreter thread (the bytes never become values); returns the bytes copied."),
                    ("r.close() · r.bytesRead · r.open · r.path", "", ""),
                    ("fs.createWriteStream(path, { append })", "WriteStream · error", "<code>w.write(data) · w.writeLine(data)</code> → bytes · error (buffered, 64 KiB), <code>w.flush()</code>, <code>w.sync()</code> (flush, then <code>fsync</code>), <code>w.close()</code> / <code>w.end(data?)</code>, <code>w.bytesWritten</code>."),
                    ("fs.remote(ssh | \"user@host\", { sudo })", "RemoteFs", "The same functions on a server through <a href=\"#mod-ssh\">fogu:ssh</a> (plus <code>upload(local, remote)</code> and <code>download(remote, local)</code>); every call is an SSH command."),
                ],
                "example": r'''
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
''',
                "run": True,
            },
            {
                "h3": "Streams",
                "text": "A file of any size, a piece at a time: memory stays the size of one chunk.",
                "example": r'''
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
''',
                "run": True,
            },
        ],
    },
    {
        "id": "mod-path",
        "group": C,
        "title": "fogu:path",
        "import": 'import path from "fogu:path"',
        "blocks": [
            {
                "api": [
                    ("path.join(...parts)", "str", "Joined with <code>/</code> and normalized."),
                    ("path.dirname(p) · path.basename(p)", "str", "Folder · last component."),
                    ("path.stem(p) · path.extname(p)", "str", "Name without extension · extension with the dot."),
                    ("path.normalize(p)", "str", "Resolves <code>.</code> and <code>..</code> by name only: the result may start with <code>..</code> — neither it nor <code>join</code> keeps a path inside a folder."),
                    ("path.safeJoin(base, name)", "str · error", "The path of a name that comes from outside the program under <code>base</code>: an error when it has <code>..</code>, a drive letter, or leaves the folder through a symbolic link."),
                    ("path.isInside(base, p)", "bool", "Is <code>p</code> the folder <code>base</code> or under it, with <code>..</code> and symbolic links resolved?"),
                    ("path.real(p) · fs.realpath(p)", "str · error", "The absolute path with every symbolic link resolved (the file must exist)."),
                    ("path.isAbsolute(p)", "bool", ""),
                    ("path.absolute(p)", "str", "Absolute path from the working folder."),
                    ("path.sep", "str", "The system separator."),
                ],
                "example": r'''
import path from "fogu:path"
print(path.join("src", "lib", "../main.fg"))
print(path.dirname("a/b/c.txt"), path.basename("a/b/c.txt"), path.stem("a/b/c.tar.gz"), path.extname("a/b/c.txt"))
print(path.normalize("a/./b/../c"), path.isAbsolute("/etc"), path.isAbsolute("etc"))
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-process",
        "group": C,
        "title": "fogu:process",
        "import": 'import process from "fogu:process"',
        "intro": "A program that exits with a non-zero code is <em>not</em> an error: check <code>ok</code> and "
        "<code>code</code>. Not being able to start it is an error value. For pipes and Linux commands see "
        "<a class=\"underline\" href=\"#mod-shell\">fogu:shell</a>.",
        "blocks": [
            {
                "api": [
                    ("process.run(cmd, args?, { cwd, env, input, timeout, hidden })", "map · error", "<code>{ ok, code, stdout, stderr, timedOut }</code>. <code>input</code> is a str or a buffer; <code>timeout</code> kills the program when it runs longer (<code>timedOut: true</code>); a missing <code>cwd</code> folder or a program that cannot start → error value; an unknown option stops the program. On Windows a name without an extension is looked up with <code>PATHEXT</code> (<code>npm</code> → <code>npm.cmd</code>, run through cmd.exe with escaped arguments), and the program starts without a console window when this program has none (a GUI, the desktop host) or with <code>hidden: true</code>."),
                    ("process.shell(command)", "map", "Through <code>sh -c</code> / <code>cmd /C</code>."),
                    ("process.spawn(cmd, args?, { cwd, env, stdout, stderr, hidden })", "Process · error", "Starts a program and returns at once (<code>process.run</code> returns when it ends). <code>stdout</code> / <code>stderr</code>: <code>\"inherit\"</code> (the default), <code>\"null\"</code> or <code>{ file: path }</code> (appended). The program is not ended when the value is dropped or this program ends."),
                    ("p.pid · p.running · p.code · p.signal · p.stopped", "", "<code>code</code> is nil while it runs and when a signal ended it; <code>stopped</code> is true when it ended after <code>stop()</code> or <code>kill()</code> — an end that was asked for, not a crash."),
                    ("p.wait(timeout?) · p.stop(grace = 5s) · p.kill()", "map", "<code>{ ok, code, signal, stopped, timedOut }</code>. <code>wait</code> lets the other tasks run; with a timeout, <code>timedOut: true</code> means it still runs. <code>stop</code> asks it to end (<code>SIGTERM</code>) and kills it after <code>grace</code>; on Windows it is ended at once. <code>kill</code> ends it at once and returns nil."),
                    ("process.env(name) · process.setEnv(name, value)", "str · nil", ""),
                    ("process.cwd() · process.chdir(path)", "str · nil", ""),
                    ("process.pid · process.os · process.arch · process.args", "", ""),
                    ("process.exit(code)", "—", ""),
                ],
                "example": r'''
import process from "fogu:process"
const r = process.run("git", ["--version"])?
print(r.ok, r.code, r.stdout.starts_with("git version"))
const _, err = process.run("no-such-program-xyz")
print(err != nil)
const p = process.spawn("git", ["--version"], { stdout: "null" })?
const end = p.wait(10s)
print(p.pid > 0, end.ok, end.code, end.stopped, p.running)
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-sync",
        "group": C,
        "title": "fogu:sync",
        "import": 'import sync from "fogu:sync"',
        "intro": "Coordination of <code>fg</code> tasks. Waiting operations yield to the other tasks; waiting forever "
        "is reported as a deadlock.",
        "blocks": [
            {
                "api": [
                    ("sync.Mutex()", "Mutex", "<code>lock()</code> <code>unlock()</code> <code>tryLock()</code> → bool, field <code>locked</code>."),
                    ("sync.WaitGroup()", "WaitGroup", "<code>add(n = 1)</code> <code>done()</code> <code>wait()</code>, field <code>count</code>."),
                    ("sync.Once()", "Once", "<code>do(fn)</code> runs <code>fn</code> only the first time."),
                    ("sync.Atomic(value)", "Atomic", "<code>get()</code> <code>set(v)</code> <code>add(n = 1)</code> → new value, <code>compareAndSwap(old, new)</code> → bool."),
                    ("sync.Semaphore(n)", "Semaphore", "<code>acquire()</code> (waits for a permit) <code>tryAcquire()</code> → bool <code>release()</code>, fields <code>available size</code>. Also limits <a class=\"underline\" href=\"#mod-vm\">fogu:vm</a> tasks (<code>{ semaphore }</code>)."),
                    ("sync.Worker(file | code | fn, { core, queue }?)", "Worker · error", "From a function: its source is sent (never the value), <code>w.call(...args)</code> runs it; what it uses must be a <code>fogu:</code> module, a top-level function or a constant — a captured local is an error naming it. A program of its own on another OS thread, with its own interpreter — on CPU <code>core</code> if given: the way to use several cores (<code>fg</code> tasks share one thread). <code>w.call(name, ...args)</code> calls a global function of the worker and waits without stopping the other tasks; arguments and results cross as copies, exactly (0.8.11, FDE M2): nil, bools, numbers (NaN, infinities and <code>-0.0</code> too), text, buffers, durations, ranges, lists, sized lists of their own kind, maps, tuples at any depth, errors with their cause, and <code>sync.Channel</code>s; a function, a struct instance, a <code>chan</code> or a native object is refused, naming its type. Nothing else is shared. A failure of the call comes back as an error value. Each worker is a thread of the same process, not a separate process: its own interpreter, heap of Fogu values, task scheduler and socket reactor, so workers scale over cores without locks. With <code>net.tcpListen(addr, { reusePort: true })</code> in each, a TCP server uses every core (<code>bench/net/tcp_workers.fg</code>). The worker's own <code>fg</code> tasks keep running between calls (a ticker, a listener; 0.8.11, in validation — see <code>docs/analysis.md</code>); calls run one at a time, in order. At most <code>queue</code> calls wait (1024 by default): a call beyond that waits for room, in the order the callers came. <code>w.close()</code> ends it after the calls already queued; its remaining tasks are discarded and what they held is freed. <code>w.done</code> (0.8.11, FDE M3) is a channel that yields how the worker ended, once, then reads as closed — usable in <code>select</code>, and kept if the worker ended before anyone looked: <code>{ reason, message, code }</code>, <code>reason</code> being <code>\"closed\"</code>, <code>\"failed\"</code> (native code panicked, or a task failed under <code>--strict</code>) or <code>\"exited\"</code> (its program called <code>process.exit(code)</code>, which ends the worker, not the process). A worker that failed or exited runs no more calls: each one queued or made after gets an error saying why. Fields <code>core source closed done queued queue</code> (<code>queued</code>: the calls waiting now)."),
                    ("sync.Channel(n = 0)", "chan", "A channel that can be given to a worker (0.8.11, FDE M2): as an argument of <code>w.call</code>, in its result, inside a list or a map, or through another <code>sync.Channel</code>. Every thread uses it as a <code>chan(n)</code>: <code>ch &lt;- v</code>, <code>&lt;-ch</code>, <code>for v in ch</code>, <code>select</code>, <code>close</code>, <code>len</code>, a buffer of <code>n</code> (0: a send waits for its receiver). What is sent is copied, as for <code>w.call</code>; a full channel makes the sender wait, so a slow receiver keeps memory flat. Each thread gets one handle, so <code>==</code> holds however the channel arrived. A task waiting on one is not reported as a deadlock: another thread may still send. When every other thread that held it has ended, the channel is closed — the values already sent are still received, then the receives end. A <code>chan(n)</code> still cannot cross: <code>sync.Channel</code> is the one that does."),
                ],
                "example": r'''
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
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-test",
        "group": C,
        "title": "fogu:test",
        "import": 'import { test, describe, expect, beforeAll, afterAll, beforeEach, afterEach } from "fogu:test"',
        "intro": "Used in <code>*.test.fg</code> files, run with <code>fogu test</code>. A test fails when an expectation "
        "fails, when it raises an error or returns an error value. The API follows Bun's <code>bun:test</code>: groups, "
        "hooks and parametrized tests.",
        "blocks": [
            {
                "api": [
                    ("test(name, fn) · it(name, fn)", "nil", "Declares a test."),
                    ("test.skip(name, fn) · test.todo(name) · test.only(name, fn)", "nil", "Reported but not run · a test still to write · with any <code>only</code> in the file, only those run. <code>skip(name, fn)</code> is <code>test.skip</code>."),
                    ("test.skipIf(cond)(name, fn) · test.if(cond)(name, fn)", "nil", "Skipped when <code>cond</code> is true · run only when it is."),
                    ("test.each(rows)(name, fn)", "nil", "One test per row: a list row gives its values as the arguments, any other row is the argument. In the name, <code>%s %d %i %f %j %o</code> take the row's values in order, <code>%#</code> is the index, <code>$key</code> a field of a map row."),
                    ("describe(name, fn) · describe.skip · describe.only · describe.each(rows)(name, fn)", "nil", "A group: its tests are named <code>group > test</code>; groups nest."),
                    ("beforeAll(fn) · afterAll(fn) · beforeEach(fn) · afterEach(fn)", "nil", "Hooks of the group they are declared in (the file at the top level). A group's <code>beforeAll</code> runs before its first test, its <code>afterAll</code> after its last; the <code>beforeEach</code> of the outer groups first, the <code>afterEach</code> of the inner groups first. Cleanup always runs: <code>afterEach</code> after a failed test or a failed <code>beforeEach</code>, <code>afterAll</code> after failures. A failing <code>beforeAll</code> fails the tests of its group."),
                    ("expect(value)", "Expectation", "Then a matcher; <code>.not</code> negates it."),
                    ("toBe(x) · toEqual(x)", "", "Equality (<code>toEqual</code> compares lists and maps deeply)."),
                    ("toBeTruthy() · toBeFalsy() · toBeNil() · toBeError()", "", ""),
                    ("toBeType(\"int\") · toContain(x) · toHaveLength(n)", "", ""),
                    ("toBeGreaterThan(n) · toBeLessThan(n) · toBeCloseTo(x, eps?)", "", ""),
                ],
                "example": r'''
import { test, expect } from "fogu:test"

test("math", () => {
    expect(1 + 2).toBe(3)
    expect([1, 2]).toContain(2)
    expect("abc").not.toHaveLength(2)
    expect(0.1 + 0.2).toBeCloseTo(0.3)
})
''',
                "title": "math.test.fg",
                "output": "$ fogu test\nmath.test.fg\n  ✓ math (0ms)\n\n1 passed — 1 file(s) [1ms]",
                "output_title": "fogu test",
            },
            {
                "h3": "Groups, hooks and parametrized tests",
                "example": r'''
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
''',
                "title": "settings.test.fg",
                "output": "$ fogu test\nsettings.test.fg\n  ✓ settings file > starts empty (0ms)\n  ✓ add(2, 3) = 5 (0ms)\n  ✓ add(10, 20) = 30 (0ms)\n  ✓ int(123) (0ms)\n  ✓ int(0) (0ms)\n\n5 passed — 1 file(s) [0ms]",
                "output_title": "fogu test",
            }
        ],
    },
    {
        "id": "mod-stream",
        "group": C,
        "title": "fogu:stream",
        "import": 'import stream from "fogu:stream"',
        "intro": "Streams of values: a sequence consumed a value at a time, finite or infinite. Streams are "
        "<strong>pulled</strong>: the operators work when the consumer asks for the next value, so a chain holds one "
        "value per stage and the consumer sets the pace (backpressure). The only buffer is the one of "
        "<code>stream.create</code>, where tasks push values. Design: <code>docs/architecture/value-streams.md</code>.",
        "blocks": [
            {
                "api": [
                    ("stream.create({ buffer = 16 })", "Stream", "Written by tasks, read by a consumer: <code>s.write(v)</code> → nil · error waits while <code>buffer</code> values are unread; <code>s.close()</code> ends it after the values written; <code>s.fail(err)</code> ends it with an error."),
                    ("stream.from(list | range | str | chan | readable | WebSocket | AiStream | McpNotifications | stream) · stream.of(...values) · stream.is(v)", "Stream · bool", "A readable of <code>fs</code> / <code>http</code> gives its chunks (or lines); a <a class=\"underline\" href=\"#mod-websocket\">WebSocket</a> its messages until it closes; a chan its values until it is closed; the answer of <a class=\"underline\" href=\"#mod-ai\">ai</a>'s <code>client.stream</code> its pieces of text; the <code>notifications()</code> of an MCP client its messages. <code>stream.is(v)</code>: whether <code>v</code> is a stream or something read a piece at a time."),
                    ("stream.range(start, end?, step = 1) · stream.generate(fn(i)) · stream.interval(d)", "Stream", "No <code>end</code>: infinite · <code>fn(0), fn(1)…</code> until it returns <code>nil</code> · 0, 1, 2… one every <code>d</code>."),
                    ("s.map(fn) · s.filter(fn) · s.take(n) · s.skip(n) · s.takeWhile(fn) · s.chunk(n) · s.tap(fn) · s.enumerate()", "Stream", "A new stream; nothing runs yet. <code>chunk</code>: lists of <code>n</code>; <code>enumerate</code>: <code>(index, value)</code>."),
                    ("for v in s · s.next()", "value · nil · error", "One value at a time; <code>nil</code> at the end. An error ends a <code>for</code> and stays in <code>s.error</code>."),
                    ("s.toList() · s.count() · s.reduce(fn, init) · s.forEach(fn) · s.first() · s.find(fn)", "value · error", "Consume the stream; an error it ended with is their error."),
                    ("s.pipe(dest, { end = true })", "int · error", "Every value into <code>dest</code>: a chan (<code>ch &lt;- v</code>, waiting when it is full), a WebSocket (<code>send</code>) or a writable stream (<code>write</code>); then <code>dest</code> is closed, unless <code>end: false</code>. Returns how many values went; an error of <code>dest</code> ends the stream with it."),
                    ("s.cancel()", "nil", "Stops the stream and everything upstream: a writer gets an error value, a file is closed. <code>take</code>, <code>takeWhile</code>, <code>first</code> and <code>find</code> cancel upstream once they are done."),
                    ("s.done · s.cancelled · s.error · s.buffered", "", ""),
                ],
                "example": r'''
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
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-log",
        "group": C,
        "title": "fogu:log",
        "import": 'import log from "fogu:log"',
        "intro": "Structured logs to stderr (default), stdout or a file. The level comes from <code>FOGU_LOG</code> (default <code>info</code>).",
        "blocks": [
            {
                "api": [
                    ("log.trace/debug/info/warn/error(message, fields?)", "nil", "<code>fields</code>: a map added as <code>key=value</code> (or JSON keys)."),
                    ("log.setLevel(level)", "nil", "<code>trace debug info warn error off</code>."),
                    ("log.level()", "str", "Current level."),
                    ("log.setFormat(\"text\" | \"json\")", "nil", "One line per entry."),
                    ("log.setOutput(\"stderr\" | \"stdout\" | path)", "nil · error", "A file is appended to."),
                    ("log.setTime(bool)", "nil", "Show the time stamp (default true)."),
                    ("log.child(fields)", "Logger", "A logger that adds <code>fields</code> to every line; same methods + <code>child</code>."),
                ],
                "example": r'''
import log from "fogu:log"
log.setOutput("stdout")
log.setTime(false)
log.info("server started", { port: 3000 })
log.debug("not shown at the info level")
const db = log.child({ module: "db" })
db.warn("slow query", { ms: 812, sql: "select *" })
log.setFormat("json")
log.error("failed", { code: 23 })
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-regex",
        "group": C,
        "title": "fogu:regex",
        "import": 'import regex from "fogu:regex"',
        "intro": "Rust <code>regex</code> syntax (linear time, no backtracking). Positions are character indexes. "
        "In Fogu strings write <code>\\\\d</code> for <code>\\d</code>. An invalid pattern is an error value.",
        "blocks": [
            {
                "api": [
                    ("regex.compile(pattern, { ignoreCase, multiline, dotAll, verbose })", "Regex · error", ""),
                    ("re.test(text)", "bool", "Matches somewhere."),
                    ("re.matches(text)", "bool", "The whole text matches."),
                    ("re.find(text)", "map · nil", "<code>{ text, start, end, groups, named }</code>."),
                    ("re.findAll(text)", "list", "Every match."),
                    ("re.replace(text, repl) · re.replaceAll(text, repl)", "str", "<code>$1</code>, <code>${name}</code>, <code>$$</code> in <code>repl</code>."),
                    ("re.split(text, limit?)", "list", ""),
                    ("re.source · re.groups · re.names", "", "Pattern · group count · group names."),
                    ("regex.test/find/findAll/replace/replaceAll/split/matches(text, pattern, …, opts?)", "", "One-off shortcuts; a trailing map is the options of <code>compile</code>. In a replacement, <code>$1x</code> is the group named <code>1x</code>: write <code>${1}x</code>."),
                    ("regex.escape(text)", "str", "A literal pattern."),
                ],
                "example": r'''
import regex from "fogu:regex"
const email = regex.compile("(?P<user>[\\w.]+)@(?P<host>[\\w.]+)")?
print(email.test("write to ana@fogu.dev"))
const m = email.find("contact: ana@fogu.dev")
print(m.text, m.start, m.named.host, m.groups)
print(email.replaceAll("a@x.io, b@y.io", "${user} (at ${host})"))
print(regex.split("one, two;three", "\\s*[,;]\\s*"))
print(regex.findAll("v1.2 and v3.10", "\\d+\\.\\d+").map((x) => x.text))
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-crypto",
        "group": C,
        "title": "fogu:crypto",
        "import": 'import crypto from "fogu:crypto"',
        "blocks": [
            {
                "api": [
                    ("crypto.hash(algo, data, { base64 })", "str", "<code>md5 sha1 sha256 sha384 sha512</code>; hex by default."),
                    ("crypto.encryptFile(src, dst, key) · crypto.decryptFile(src, dst, key)", "int · error", "Any file, binary too: AES-256-GCM with a key derived from <code>key</code> (the format of <code>encrypt</code>, without base64); returns the bytes written. A wrong key or an altered file is an error value and nothing is written."),
                    ("crypto.hashFile(algo, path, { base64 })", "str · error", "The digest of a file's bytes (executables, archives: files <code>fs.readText</code> cannot read). Missing file → error value."),
                    ("crypto.hmac(algo, key, data, { base64 })", "str", ""),
                    ("crypto.encrypt(data, key)", "str", "AES-256-GCM; <code>key</code> is a password (argon2id) or 64 hex chars. Base64 output with salt and nonce."),
                    ("crypto.decrypt(box, key, { bytes })", "str · buffer · error", "Wrong key or altered data → error value. <code>{ bytes: true }</code> returns a buffer; without it, data that is not UTF-8 text is an error value."),
                    ("crypto.hashPassword(password)", "str", "argon2id PHC string (OWASP parameters), for storing passwords. <a href=\"#mod-password\"><code>fogu:password</code></a> adds bcrypt, scrypt, PBKDF2, peppers and rehash checks."),
                    ("crypto.verifyPassword(password, hash)", "bool · error", "Any hash <code>password.verify</code> understands; a malformed hash → error value."),
                    ("crypto.randomBytes(n) · crypto.randomHex(n)", "buffer · str", "Secure random."),
                    ("crypto.generateKeyPair(algorithm = \"ed25519\", { bits }?)", "{ algorithm, bits, privateKey, publicKey }", "A new key pair as PEM text (private: PKCS#8, public: SPKI — what OpenSSL, JWT libraries and <code>fogu:tls</code> read). Algorithms: <code>ed25519</code>, <code>p256</code> (ECDSA, also <code>es256</code>), <code>p384</code> (<code>es384</code>) and <code>rsa</code> with <code>bits</code> 2048 (default), 3072 or 4096 (also written <code>\"rsa-4096\"</code>; big RSA keys take a moment). Certificates: <code>tls.selfSigned</code>."),
                    ("crypto.sign(alg, privateKey, data)", "buffer · error", "A signature with a PEM private key (PKCS#8 or <code>RSA PRIVATE KEY</code>): <code>RS256 RS384 RS512</code> (RSA PKCS#1 v1.5), <code>PS256 PS384 PS512</code> (RSA-PSS), <code>ES256 ES384</code> (ECDSA, as <code>r || s</code>), <code>EdDSA</code> (Ed25519). Constant-time (ring)."),
                    ("crypto.verify(alg, publicKey, data, signature)", "bool · error", "<code>publicKey</code>: PEM (<code>PUBLIC KEY</code>, <code>RSA PUBLIC KEY</code>, a certificate, or a private key's public half) or a JWK map. <code>signature</code>: a buffer or base64 / base64url text; ECDSA as <code>r || s</code> or DER. A key of another type, or RSA under 2048 bits, is an error value."),
                    ("crypto.jwk(key, { kid, alg, use })", "map · error", "The public JWK of a key (PEM or JWK): <code>{ kty, n, e }</code>, <code>{ kty: EC, crv, x, y }</code>, <code>{ kty: OKP, crv: Ed25519, x }</code> — to publish a JWK set."),
                    ("crypto.randomInt(min, max)", "int", "Inclusive, unbiased."),
                    ("crypto.uuid(version = 4, namespace?, name?)", "str", "<code>uuid()</code> / <code>uuid(4)</code> random, <code>uuid(7)</code> time-ordered, <code>uuid(5, namespace, name)</code> name-based."),
                    ("crypto.uuidv4() · crypto.uuidv7()", "str", "v4: random. v7: the creation time in milliseconds followed by random bits — sorts by creation time (also within the same millisecond), good for database keys."),
                    ("crypto.uuidv5(namespace, name)", "str", "SHA-1 of a namespace and a name: the same inputs always give the same UUID. <code>namespace</code>: <code>\"dns\"</code>, <code>\"url\"</code>, <code>\"oid\"</code>, <code>\"x500\"</code> or a UUID; <code>name</code>: str or bytes."),
                    ("crypto.uuidInfo(text)", "map · error", "<code>{ version, variant, time }</code>; <code>time</code> is the creation time in ms since the epoch for v1/v6/v7, else nil. Text that is not a UUID → error value."),
                    ("crypto.base64(data, { url }) · crypto.fromBase64(text, { bytes })", "str", "<code>data</code>: str or list of bytes. <code>fromBase64</code> reads both alphabets, with or without <code>=</code> padding."),
                    ("crypto.hex(data) · crypto.fromHex(text, { bytes })", "str", ""),
                    ("crypto.equal(a, b)", "bool", "Constant-time comparison."),
                ],
                "example": r'''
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
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-password",
        "group": C,
        "title": "fogu:password",
        "import": 'import password from "fogu:password"',
        "intro": "Password storage. <code>hash</code> and <code>verify</code> are slow on purpose and run off the interpreter thread, so other <code>fg</code> tasks keep running. The salt is always random (16 bytes). Defaults follow the OWASP Password Storage Cheat Sheet: argon2id m=19456 KiB t=2 p=1 · bcrypt cost 12 · scrypt N=2<sup>17</sup> r=8 p=1 · PBKDF2-SHA256 600 000 / PBKDF2-SHA512 210 000 iterations.",
        "blocks": [
            {
                "api": [
                    ("password.hash(pw, { algorithm, memory, time, parallelism, cost, n, r, p, iterations, pepper })", "str · error", "<code>algorithm</code>: <code>argon2id</code> (default), <code>argon2i</code>, <code>argon2d</code>, <code>bcrypt</code>, <code>scrypt</code>, <code>pbkdf2-sha256</code>, <code>pbkdf2-sha512</code>. argon2: <code>memory</code> (KiB), <code>time</code>, <code>parallelism</code>; bcrypt: <code>cost</code> 4..20; scrypt: <code>n</code> (power of two), <code>r</code>, <code>p</code>; PBKDF2: <code>iterations</code>. Costs beyond any recommended setting are refused, for new and stored hashes alike: argon2 memory above 2 GiB or memory × time above 8 GiB, scrypt above 2 GiB of memory or 8 GiB of work, bcrypt cost above 20, more than 20 000 000 PBKDF2 iterations. Returns a PHC string (<code>$argon2id$…</code>, <code>$scrypt$…</code>, <code>$pbkdf2-sha256$…</code>) or bcrypt's <code>$2b$…</code>. Unknown options stop the program."),
                    ("password.verify(pw, hash, { pepper })", "bool · error", "Detects the algorithm from the hash (<code>$argon2id$</code>, <code>$2a$</code>/<code>$2b$</code>/<code>$2y$</code>, <code>$scrypt$</code>, <code>$pbkdf2-sha256$</code>…); constant-time comparison. A malformed or unsupported hash, or one whose parameters are too large (a hash with <code>m=4294967295</code> would abort the process) → error value. Accepts the same options map as <code>hash</code>."),
                    ("password.needsRehash(hash, options?)", "bool · error", "True when the hash uses another algorithm or weaker parameters than <code>options</code> (default: argon2id with the defaults), or bcrypt <code>$2a$</code>. Check it after a successful login and store a new hash."),
                    ("password.info(hash)", "map · error", "<code>{ algorithm, version, … }</code> without salt or hash: argon2 <code>memory time parallelism length</code>, bcrypt <code>cost</code>, scrypt <code>n r p length</code>, PBKDF2 <code>iterations length</code>."),
                    ("password.generate(length = 16, { upper, lower, digits, symbols, excludeAmbiguous })", "str", "From the OS CSPRNG, unbiased, with at least one character of every class chosen (all on by default). <code>symbols</code>: a bool or the set of symbols to use; <code>excludeAmbiguous</code> drops <code>Il1O0o</code>."),
                    ("password.passphrase(words = 5, sep = \"-\")", "str", "Words from a built-in list of ~1150 (≈10 bits each: 5 words ≈ 50 bits)."),
                    ("password.strength(pw, [user inputs])", "map", "<code>{ score 0..4, guesses, bits, crackTime, crackTimeOnline, warning, suggestions, estimator }</code>: zxcvbn when built with the <code>network</code> feature, else an entropy estimate on the same scale (<code>estimator</code> says which). Same as <code>security.passwordStrength</code>."),
                    ("password.algorithms", "list", "The algorithm names <code>hash</code> accepts."),
                ],
                "note": "<b>Pepper</b>: with <code>{ pepper }</code> the hashed secret is <code>base64(HMAC-SHA256(pepper, password))</code>. Keep the pepper outside the database (environment, secret store) and pass the same one to <code>verify</code>; losing it makes every peppered hash unverifiable. <b>bcrypt</b> only reads 72 bytes: longer passwords are refused (<code>hash</code> → error value, <code>verify</code> → false) instead of silently truncated — use argon2id, or a pepper (which pre-hashes the password to 44 bytes).",
                "example": r'''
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
''',
                "run": True,
            }
        ],
    },
]
