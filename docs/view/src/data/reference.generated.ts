// Generated from docs/tools/reference/*.py by docs/tools/gen_reference.py — do not edit.
// Outputs of examples marked `run` were produced by running them.
import type { RefData } from '../components/RefSection';

export const REFERENCE: Record<string, RefData> = {
 "library": {
  "id": "library",
  "group": "Standard library",
  "title": "Overview",
  "import": null,
  "intro": "Modules are imported with <code>import name from \"fogu:name\"</code> (or by name: <code>import { parse } from \"fogu:json\"</code>). Each section below lists every function with its parameters and return value, and shows an example with its <strong>real output</strong> (the examples are run when this page is generated). <div class=\"overflow-x-auto mt-4\"><table class=\"w-full text-sm\"><tbody class=\"[&>tr]:border-b [&>tr]:border-slate-100 dark:[&>tr]:border-slate-800/60\"><tr><td class=\"py-2 pr-4 font-medium whitespace-nowrap\">Core</td><td class=\"py-2\"><a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-math\"><code>fogu:math</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-json\"><code>fogu:json</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-time\"><code>fogu:time</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-types\"><code>fogu:types</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-system\"><code>fogu:system</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-fs\"><code>fogu:fs</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-path\"><code>fogu:path</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-process\"><code>fogu:process</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-sync\"><code>fogu:sync</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-stream\"><code>fogu:stream</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-test\"><code>fogu:test</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-log\"><code>fogu:log</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-regex\"><code>fogu:regex</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-crypto\"><code>fogu:crypto</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-password\"><code>fogu:password</code></a></td></tr><tr><td class=\"py-2 pr-4 font-medium whitespace-nowrap\">Data formats</td><td class=\"py-2\"><a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-csv\"><code>fogu:csv</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-excel\"><code>fogu:excel</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-yaml\"><code>fogu:yaml</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-toml\"><code>fogu:toml</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-xml\"><code>fogu:xml</code></a></td></tr><tr><td class=\"py-2 pr-4 font-medium whitespace-nowrap\">Storage</td><td class=\"py-2\"><a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-kv\"><code>fogu:kv</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-surrealkv\"><code>fogu:surrealkv</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-surrealdb\"><code>fogu:surrealdb</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-sql\"><code>fogu:sql</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-orm\"><code>fogu:orm</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-redis\"><code>fogu:redis</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-s3\"><code>fogu:s3</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-scylla\"><code>fogu:scylla</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-etcd\"><code>fogu:etcd</code></a></td></tr><tr><td class=\"py-2 pr-4 font-medium whitespace-nowrap\">Web &amp; network</td><td class=\"py-2\"><a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-http\"><code>fogu:http</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-web\"><code>fogu:web</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-jwt\"><code>fogu:jwt</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-topcoat\"><code>fogu:topcoat</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-websocket\"><code>fogu:websocket</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-socketio\"><code>fogu:socketio</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-grpc\"><code>fogu:grpc</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-net\"><code>fogu:net</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-tls\"><code>fogu:tls</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-security\"><code>fogu:security</code></a></td></tr><tr><td class=\"py-2 pr-4 font-medium whitespace-nowrap\">Messaging &amp; events</td><td class=\"py-2\"><a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-nats\"><code>fogu:nats</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-kafka\"><code>fogu:kafka</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-rabbitmq\"><code>fogu:rabbitmq</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-mqtt\"><code>fogu:mqtt</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-broker\"><code>fogu:broker</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-fogumq\"><code>fogu:fogumq</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-foguMQ-client\"><code>fogu:foguMQ-client</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-events\"><code>fogu:events</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-cron\"><code>fogu:cron</code></a></td></tr><tr><td class=\"py-2 pr-4 font-medium whitespace-nowrap\">Integrations</td><td class=\"py-2\"><a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-mail\"><code>fogu:mail</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-ai\"><code>fogu:ai</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-ssh\"><code>fogu:ssh</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-shell\"><code>fogu:shell</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-ffi\"><code>fogu:ffi</code></a> <a class=\"text-ember-600 dark:text-ember-400 underline\" href=\"#mod-playbook\"><code>fogu:playbook</code></a></td></tr></tbody></table></div>",
  "blocks": [
   {
    "h3": "Conventions",
    "text": "<strong>Errors are values.</strong> Operational failures — a missing file, a refused connection, a server error, malformed input — come back as an <code>error</code> value: handle them with <code>?</code> (propagate) or <code>const value, err = f()</code>. Programming mistakes — a wrong argument type, an unknown option — stop the program with a message. <strong>Options</strong> are passed as a last map argument: <code>f(x, { timeout: 5s })</code>. <strong>Durations</strong> accept a duration literal (<code>500ms</code>, <code>2s</code>, <code>1h</code>) or an int number of milliseconds; a duration has the fields <code>ns us ms</code> (int) and <code>seconds minutes hours</code> (float). Network operations wait cooperatively: other <code>fg</code> tasks keep running while one waits.",
    "example": "import json from \"fogu:json\"\n\nconst cfg, err = json.parse(\"{ broken\")      // an error value, not a crash\nif err != nil {\n    print(\"invalid config:\", err.message)\n}\n\nfn load(text: str): error {\n    const data = json.parse(text)?              // ? returns the error to the caller\n    print(\"name:\", data.name)\n    return nil\n}\nprint(load(\"{\\\"name\\\": \\\"fogu\\\"}\"), load(\"nope\") != nil)",
    "output": "invalid config: json.parse: invalid JSON at position 2: 'b'\nname: fogu\nnil true",
    "outputTitle": "output"
   }
  ]
 },
 "globals": {
  "id": "globals",
  "group": "Standard library",
  "title": "Global functions",
  "import": null,
  "intro": "Available everywhere, without an import.",
  "blocks": [
   {
    "api": [
     [
      "print(...values)",
      "nil",
      "Writes the values separated by spaces and a newline (<code>Fogu.write</code> writes without them)."
     ],
     [
      "len(x)",
      "int",
      "Length of a <code>str</code> (characters), <code>list</code>, <code>map</code>, <code>buffer</code> (bytes) or <code>chan</code> (queued items)."
     ],
     [
      "typeof(x)",
      "str",
      "<code>int float str bool nil list map buffer fn duration chan error struct …</code>"
     ],
     [
      "str(x)",
      "str",
      "Text form of any value (the same text <code>print</code> shows)."
     ],
     [
      "int(x)",
      "int · error",
      "From a float (truncates), a numeric str or a bool. A text that is not a number gives an error value: <code>const [n, err] = int(text)</code>, or <code>int(text)?</code>."
     ],
     [
      "float(x)",
      "float",
      "From an int or a numeric str."
     ],
     [
      "bytes(x, encoding = \"utf8\")",
      "buffer",
      "A new <a class=\"underline\" href=\"#values\">buffer</a>: from a str (encodings <code>utf8 hex base64 base64url latin1</code>), an int <code>n</code> (n zero bytes), a list of byte ints, or a buffer (a copy)."
     ],
     [
      "clock()",
      "float",
      "Seconds since the UNIX epoch, with fractions — use differences to measure time."
     ],
     [
      "error(message, cause?)",
      "error",
      "A new error value; <code>err.message</code>, <code>err.cause</code>."
     ],
     [
      "panic(...values)",
      "—",
      "Stops the program with a message (for impossible situations)."
     ],
     [
      "timeout(d)",
      "chan",
      "A channel that receives once after <code>d</code> (use with <code>select</code>)."
     ],
     [
      "close(ch)",
      "nil",
      "Closes a channel: receivers get <code>nil</code> once it is empty."
     ]
    ],
    "example": "print(len(\"olá\"), len([1, 2, 3]), len({ a: 1 }))\nprint(typeof(1), typeof(1.5), typeof(\"x\"), typeof(nil), typeof([]), typeof({}), typeof(2s), typeof(bytes(2)))\nprint(str(42) + \"!\", int(\"17\") + 1, int(3.9), float(\"2.5\") * 2)\nconst e = error(\"disk full\")\nprint(typeof(e), e.message)\nconst t0 = clock()\nprint(clock() - t0 < 1)",
    "output": "3 3 1\nint float str nil list map duration buffer\n42! 18 3 5.0\nerror disk full\ntrue",
    "outputTitle": "output"
   }
  ]
 },
 "values": {
  "id": "values",
  "group": "Standard library",
  "title": "Strings, lists, maps and buffers",
  "import": null,
  "intro": "Methods of the built-in values. Indexes start at 0; negative indexes count from the end in <code>slice</code>.",
  "blocks": [
   {
    "h3": "str",
    "api": [
     [
      "s.len()",
      "int",
      "Number of characters."
     ],
     [
      "s.upper() · s.lower()",
      "str",
      "Case conversion."
     ],
     [
      "s.trim()",
      "str",
      "Without leading and trailing whitespace."
     ],
     [
      "s.split(sep)",
      "list",
      "Parts between <code>sep</code>."
     ],
     [
      "s.lines() · s.chars()",
      "list",
      "Lines (without line endings) · single characters."
     ],
     [
      "s.contains(t) · s.starts_with(t) · s.ends_with(t)",
      "bool",
      "Substring tests."
     ],
     [
      "s.index_of(t)",
      "int",
      "Character index of the first <code>t</code>, or <code>-1</code>."
     ],
     [
      "s.replace(old, new)",
      "str",
      "Every <code>old</code> replaced."
     ],
     [
      "s.repeat(n)",
      "str",
      "<code>s</code> repeated <code>n</code> times."
     ],
     [
      "s.slice(start, end?)",
      "str",
      "Characters from <code>start</code> up to (not including) <code>end</code>."
     ]
    ],
    "example": "const s = \"  Fogu, fast & small  \"\nprint(s.trim().upper(), s.trim().split(\", \"))\nprint(\"a-b-c\".replace(\"-\", \"+\"), \"ab\".repeat(3), \"olá mundo\".slice(4))\nprint(\"main.fg\".ends_with(\".fg\"), \"fogu\".index_of(\"g\"), \"x\\ny\".lines(), \"abc\".chars())\nprint(`template: ${1 + 1} items`)",
    "output": "FOGU, FAST & SMALL [Fogu, fast & small]\na+b+c ababab mundo\ntrue 2 [x, y] [a, b, c]\ntemplate: 2 items",
    "outputTitle": "output"
   },
   {
    "h3": "list",
    "api": [
     [
      "l.push(x...) · l.pop()",
      "list · value",
      "Add to / remove from the end. <code>push</code> returns the list itself (chainable: <code>xs.push(1).push(2)</code>)."
     ],
     [
      "l.unshift(x) · l.shift()",
      "nil · value",
      "Add to / remove from the start."
     ],
     [
      "l.insert(i, x) · l.remove(i)",
      "nil · value",
      "At an index."
     ],
     [
      "l.first() · l.last()",
      "value",
      "<code>nil</code> when empty."
     ],
     [
      "l.contains(x) · l.index_of(x)",
      "bool · int",
      "Search by value."
     ],
     [
      "l.join(sep)",
      "str",
      "Items as text joined with <code>sep</code>."
     ],
     [
      "l.reverse() · l.sort(fn?)",
      "list",
      "New list; <code>sort</code> takes an optional comparator <code>(a, b) =&gt; int</code>."
     ],
     [
      "l.slice(start, end?) · l.concat(other)",
      "list",
      "Copies."
     ],
     [
      "l.map(fn) · l.filter(fn) · l.find(fn)",
      "list · list · value",
      "Functional helpers."
     ],
     [
      "l.any(fn) · l.all(fn) · l.each(fn)",
      "bool · bool · nil",
      ""
     ],
     [
      "l.reduce(fn, initial)",
      "value",
      "<code>fn(acc, item)</code> over the items."
     ],
     [
      "l.clone() · l.deepClone()",
      "list",
      "Copies. <code>clone</code>: a new list of the same items (shared). <code>deepClone</code>: every list, map, struct, buffer and tuple inside copied too, nothing shared that can change; a value reached twice is copied once and cycles are kept. A copy is never frozen, even of a <code>const</code>."
     ],
     [
      "l.clear() · l.len()",
      "nil · int",
      ""
     ]
    ],
    "example": "let nums = [5, 3, 8, 1]\nnums.push(10)\nprint(nums, nums.sort(), nums.sort((a, b) => b - a))\nprint(nums.map((n) => n * 2), nums.filter((n) => n > 4), nums.find((n) => n > 6))\nprint(nums.reduce((acc, n) => acc + n, 0), nums.any((n) => n > 9), nums.all((n) => n > 0))\nprint(nums.slice(1, 3), nums.first(), nums.last(), nums.join(\" | \"))",
    "output": "[5, 3, 8, 1, 10] [1, 3, 5, 8, 10] [10, 8, 5, 3, 1]\n[10, 6, 16, 2, 20] [5, 8, 10] 8\n27 true true\n[3, 8] 5 10 5 | 3 | 8 | 1 | 10",
    "outputTitle": "output"
   },
   {
    "h3": "map",
    "api": [
     [
      "m.keys() · m.values() · m.entries()",
      "list",
      "Entries are <code>[key, value]</code> pairs."
     ],
     [
      "m.has(key)",
      "bool",
      ""
     ],
     [
      "m.get(key, default?)",
      "value",
      "The value, or <code>default</code> (nil)."
     ],
     [
      "m.set(key, value) · m[key] = value",
      "map",
      "<code>set</code> returns the map itself (chainable)."
     ],
     [
      "m.remove(key)",
      "value",
      "Removes and returns the value."
     ],
     [
      "m.merge(other)",
      "map",
      "A new map; <code>other</code> wins on equal keys."
     ],
     [
      "m.clone() · m.deepClone()",
      "map",
      "<code>clone</code>: a new map with the same entries (a shallow copy: the values inside are shared, and stay frozen when they belong to a <code>const</code>). <code>deepClone</code>: a copy that shares nothing that can change, as for lists. Functions and native objects (connections, files) are shared by both."
     ],
     [
      "m.len() · m.clear()",
      "int · nil",
      ""
     ]
    ],
    "example": "let user = { name: \"Ana\", age: 30 }\nuser.city = \"Lisboa\"\nprint(user.keys(), user.has(\"age\"), user.get(\"email\", \"none\"))\nprint(user.merge({ age: 31, admin: true }))\nfor entry in user.entries() { print(entry[0], \"=\", entry[1]) }",
    "output": "[age, city, name] true none\n{admin: true, age: 31, city: Lisboa, name: Ana}\nage = 30\ncity = Lisboa\nname = Ana",
    "outputTitle": "output"
   },
   {
    "h3": "buffer",
    "text": "A mutable sequence of bytes, for binary data: files, network packets, protocols. Built with <code>bytes(...)</code>; <code>typeof</code> gives <code>\"buffer\"</code> and <code>buffer</code> works as a type annotation. <code>b[i]</code> reads an int 0..255 and <code>b[i] = n</code> writes one (any other value stops the program); <code>for x in b</code> and <code>for i, x in b</code> walk the bytes; <code>==</code> compares the bytes; <code>print</code> shows the first 32 bytes in hex and <code>json.stringify</code> writes an array of ints. The network modules (<code>fogu:net</code>, <code>fogu:websocket</code>, <code>res.bytes()</code> of <code>fogu:http</code>) and <code>zip image protobuf serial usb kafka</code> return binary data as buffers; their inputs also accept a str or a list of byte ints.",
    "api": [
     [
      "b.len() · b.isEmpty()",
      "int · bool",
      ""
     ],
     [
      "b.text(enc = \"utf8\") · b.toString(enc)",
      "str",
      "Decoded (<code>utf8 hex base64 base64url latin1</code>; invalid UTF-8 becomes U+FFFD)."
     ],
     [
      "b.hex() · b.base64() · b.toList()",
      "str · str · list",
      ""
     ],
     [
      "b.get(i)",
      "int · nil",
      "The byte, or <code>nil</code> out of range."
     ],
     [
      "b.push(byte...) · b.append(x...) · b.write(x...)",
      "buffer",
      "Add to the end, in place, and return the buffer (chainable); <code>append</code>/<code>write</code> take a str, a buffer, a list or byte ints."
     ],
     [
      "b.concat(x...)",
      "buffer",
      "A new buffer: <code>b</code> followed by the arguments."
     ],
     [
      "b.slice(start, end?) · b.copy() · b.clone()",
      "buffer",
      "Copies; negative indexes count from the end."
     ],
     [
      "b.indexOf(needle, from = 0) · b.includes(needle)",
      "int · bool",
      "<code>needle</code>: a byte, a str or a buffer; <code>-1</code> when missing."
     ],
     [
      "b.startsWith(x) · b.endsWith(x) · b.equals(x)",
      "bool",
      ""
     ],
     [
      "b.split(sep)",
      "list",
      "Buffers between <code>sep</code>."
     ],
     [
      "b.fill(byte, start?, end?) · b.reverse() · b.clear()",
      "buffer · buffer · nil",
      "In place."
     ],
     [
      "b.readU8 · readI8 · readU16 · readI16 · readU32 · readI32 · readI64 · readF32 · readF64 (offset, bigEndian = false)",
      "int · float",
      "A number at <code>offset</code>, little-endian unless <code>bigEndian</code>."
     ],
     [
      "b.writeU8 … b.writeF64(offset, value, bigEndian = false)",
      "",
      "Writes a number at <code>offset</code>."
     ]
    ],
    "example": "const b = bytes(\"héllo\")\nprint(typeof(b), len(b), b[0], b.text(), b.hex(), b.base64())\nprint(b)\nprint(bytes(\"cafe\", \"hex\").toList(), bytes(3), bytes([104, 105]).text())\n\nconst msg = bytes(0)\nmsg.push(1).append(\"ok\").append(bytes([0, 255]))\nprint(msg.hex(), msg.indexOf(\"ok\"), msg.slice(1, 3).text(), msg.startsWith(bytes([1])))\nprint(bytes(\"a,b,c\").split(\",\").map((p) => p.text()))\n\nconst header = bytes(8)\nheader.writeU16(0, 513)                 // little-endian by default\nheader.writeU32(2, 3000000000, true)    // big-endian\nprint(header.readU16(0), header.readU16(0, true), header.readU32(2, true), header.hex())\n\nfn checksum(data: buffer): int {\n    let sum = 0\n    for x in data { sum = (sum + x) % 256 }\n    return sum\n}\nprint(checksum(bytes(\"abc\")), bytes(\"x\") == bytes(\"x\"))",
    "output": "buffer 6 104 héllo 68c3a96c6c6f aMOpbGxv\n<buffer 6 bytes: 68 c3 a9 6c 6c 6f>\n[202, 254] <buffer 3 bytes: 00 00 00> hi\n016f6b00ff 1 ok true\n[a, b, c]\n513 258 3000000000 0102b2d05e000000\n38 true",
    "outputTitle": "output"
   }
  ]
 },
 "fogu-object": {
  "id": "fogu-object",
  "group": "Standard library",
  "title": "The Fogu object",
  "import": null,
  "intro": "Runtime helpers available everywhere, without an import.",
  "blocks": [
   {
    "api": [
     [
      "Fogu.version · Fogu.os",
      "str",
      "Fogu's version · <code>windows</code>, <code>linux</code>, <code>macos</code>…"
     ],
     [
      "Fogu.cores() · Fogu.cores(n) · Fogu.cores([cpus])",
      "int · list · error",
      "How many threads the runtime uses for networking and blocking work (default: the machine's CPUs) · use <code>n</code> · run only on those CPUs (Linux, Windows). Set it at the top of the program — once the runtime has started it is an error value. Also <code>--cores 4</code>, <code>--cores 0,2-3</code>, <code>$FOGU_CORES</code>."
     ],
     [
      "Fogu.env",
      "map",
      "Environment variables."
     ],
     [
      "Fogu.args",
      "list",
      "Arguments after the script name (<code>fogu run app.fg a b</code>)."
     ],
     [
      "Fogu.file(path)",
      "File",
      "<code>text() lines() json() write(data) append(data) exists() size() remove()</code>, fields <code>path name ext dir</code>. <code>data</code> is a str (UTF-8) or a buffer (its bytes); another type stops the program."
     ],
     [
      "Fogu.asset(path)",
      "str",
      "A project file: relative to the project root — and inside <code>fogu build --compile</code> executables, the extracted embedded files."
     ],
     [
      "Fogu.run(cmd, args?, opts?)",
      "map · error",
      "Runs a program → <code>{ ok, code, stdout, stderr }</code> (see <a class=\"underline\" href=\"#mod-process\">fogu:process</a>)."
     ],
     [
      "Fogu.glob(pattern)",
      "list",
      "Files matching <code>*</code>, <code>?</code> and <code>**</code>."
     ],
     [
      "Fogu.hash(data, algo?)",
      "str",
      "Hex digest, <code>sha256</code> (default) or <code>sha512</code>."
     ],
     [
      "Fogu.sql(url)",
      "Database",
      "Same as <code>sql.open(url)</code>."
     ],
     [
      "Fogu.sleep(d)",
      "nil",
      "Waits (other tasks keep running)."
     ],
     [
      "Fogu.signal.wait(names = [\"SIGINT\", \"SIGTERM\"], { timeout })",
      "str · nil",
      "Keeps the program alive (servers — fogu:web/http requests are answered while it waits — and <code>fg</code> tasks keep running) until one of the signals or events happens; returns its name, <code>nil</code> after <code>timeout</code>."
     ],
     [
      "Fogu.signal.on(name, fn(data)) · off(name) · emit(name, data?) · last · names",
      "",
      "Handlers for OS signals (<code>SIGINT SIGTERM SIGHUP SIGQUIT SIGUSR1 SIGUSR2</code>; Windows: <code>SIGINT SIGBREAK SIGTERM</code>) or the program's own events; they run as <code>fg</code> tasks. With no handler and nobody waiting, SIGINT/SIGTERM still end the program (exit code 130/143) — after releasing sshfs mounts, browsers and SurrealKV/broker stores. <code>emit</code> also simulates a signal."
     ],
     [
      "Fogu.host.embedded · Fogu.host.emit(name, data)",
      "bool",
      "When the runtime is embedded through the C API (<a class=\"underline\" href=\"#embed\">libfogu_rt</a>): calls the host's callback; <code>false</code> without one."
     ],
     [
      "Fogu.write(...values)",
      "nil",
      "Like <code>print</code>, without spaces or newline (streaming output)."
     ],
     [
      "Fogu.watch(path | [paths], { recursive = true, debounce = 50ms })",
      "Watcher · error",
      "File system events: <code>w.next(timeout?)</code> → <code>{ kind, path, paths }</code> (<code>create modify remove rename</code>; absolute paths, written with <code>/</code>), <code>tryNext()</code>, <code>close()</code>."
     ],
     [
      "Fogu.exit(code?)",
      "—",
      "Ends the program."
     ]
    ],
    "example": "Fogu.file(\"notes.txt\").write(\"one\\ntwo\")?\nconst f = Fogu.file(\"notes.txt\")\nprint(f.name, f.ext, f.exists(), f.size(), f.lines()?)\nprint(Fogu.hash(\"abc\"))\nprint(typeof(Fogu.env), typeof(Fogu.args), Fogu.asset(\"data/logo.png\").ends_with(\"data/logo.png\"))\nFogu.write(\"no newline: \", 1, 2)\nprint()",
    "output": "notes.txt .txt true 7 [one, two]\nba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\nmap list true\nno newline: 12",
    "outputTitle": "output"
   },
   {
    "text": "Signals and the program's events (<code>emit</code> stands in for a real Ctrl+C here):",
    "example": "let seen = []\nFogu.signal.on(\"job.done\", fn(d) { seen.push(d.id) })\nFogu.signal.emit(\"job.done\", { id: 7 })\nfg fn() {\n    Fogu.sleep(10ms)\n    Fogu.signal.emit(\"SIGINT\")          // a real one comes from Ctrl+C / kill -INT\n}()\nprint(\"stopping on\", Fogu.signal.wait())\nprint(seen, Fogu.signal.wait(\"never\", { timeout: 20ms }))",
    "output": "stopping on SIGINT\n[7] nil",
    "outputTitle": "output"
   },
   {
    "text": "Watching files — rebuild on every change:",
    "title": "watch.fg",
    "example": "const w = Fogu.watch(\"src\")?\nwhile true {\n    const ev = w.next()?\n    print(ev.kind, ev.path)\n    Fogu.run(\"fogu\", [\"test\"])\n}",
    "output": "modify /home/ana/app/src/app.fg\ncreate /home/ana/app/src/new.fg\nremove /home/ana/app/src/old.fg",
    "outputTitle": "output"
   }
  ]
 },
 "mod-math": {
  "id": "mod-math",
  "group": "Core modules",
  "title": "fogu:math",
  "import": "import math from \"fogu:math\"",
  "intro": "Numbers. Rounding to an int (<code>floor ceil trunc round</code>) keeps ints as they are; a float with no int value (NaN, ±inf, beyond ±2^63) stops the program instead of becoming 0 or MAX_INT; the other functions return floats. The JIT compiles these calls inside hot code with the same results.",
  "blocks": [
   {
    "api": [
     [
      "math.PI · E · TAU · LN2 · LN10 · SQRT2 · EPSILON · INF · NAN",
      "float",
      "Constants."
     ],
     [
      "math.MAX_INT · math.MIN_INT",
      "int",
      "The int range (64-bit)."
     ],
     [
      "math.abs(x) · math.sign(x)",
      "number",
      "Ints stay ints; <code>sign</code> is -1, 0 or 1."
     ],
     [
      "math.sqrt(x) · cbrt(x) · pow(base, exp) · hypot(x, y)",
      "float",
      ""
     ],
     [
      "math.floor(x) · ceil(x) · trunc(x) · round(x)",
      "int",
      "<code>round</code> takes halves away from zero."
     ],
     [
      "math.round(x, digits) · math.fract(x)",
      "float",
      "Rounded to <code>digits</code> decimals; the fractional part."
     ],
     [
      "math.sin cos tan asin acos atan (x) · atan2(y, x)",
      "float",
      "Radians."
     ],
     [
      "math.sinh cosh tanh asinh acosh atanh (x)",
      "float",
      "Hyperbolic."
     ],
     [
      "math.exp(x) · exp2 · expm1 · log(x, base?) · log2 · log10 · log1p",
      "float",
      "<code>log(x)</code> is the natural logarithm."
     ],
     [
      "math.degrees(rad) · math.radians(deg)",
      "float",
      ""
     ],
     [
      "math.min(...) · math.max(...)",
      "number",
      "Of the arguments or of one list; keeps the winner's type."
     ],
     [
      "math.clamp(x, lo, hi) · math.lerp(a, b, t)",
      "number · float",
      "<code>clamp</code> of ints is an int."
     ],
     [
      "math.isNaN(x) · isInf(x) · isFinite(x)",
      "bool",
      ""
     ],
     [
      "math.gcd(a, b) · lcm(a, b) · factorial(n) · isPrime(n)",
      "int · bool",
      "Ints; overflow is an error."
     ],
     [
      "math.band(a, b) · bor(a, b) · bxor(a, b) · bnot(a)",
      "int",
      "Bit operations on ints (64-bit two's complement): and, or, exclusive or, complement."
     ],
     [
      "math.shl(a, n) · shr(a, n) · ushr(a, n)",
      "int",
      "Shifts: left, right keeping the sign, right filling with zeros. 64 or more shifts everything out; a negative <code>n</code> shifts the other way. With the sized conversions: <code>uint32(math.shl(x, 8))</code>."
     ],
     [
      "math.popcount(a) · clz(a) · ctz(a)",
      "int",
      "Bits set, leading zeros, trailing zeros (64 for 0). Compiled code calls every bit function natively."
     ],
     [
      "math.sum(list) · mean(list) · median(list)",
      "number · float",
      "<code>sum</code> of ints is an int."
     ],
     [
      "math.random() · randomInt(min, max) · uniform(lo, hi)",
      "float · int · float",
      "<code>[0, 1)</code>; both ends included; <code>[lo, hi)</code>. Not for secrets: use <code>crypto</code>."
     ],
     [
      "math.choice(list) · math.shuffle(list) · math.seed(n)",
      "value · list · nil",
      "A random element (<code>nil</code> if empty); shuffles in place and returns the list; a repeatable sequence."
     ]
    ],
    "example": "import math from \"fogu:math\"\nprint(math.abs(-4), math.sqrt(16), math.pow(2, 10), math.floor(2.7), math.ceil(2.1))\nprint(math.round(math.sin(math.PI / 2), 6), math.atan2(1, 1) == math.PI / 4, math.hypot(3, 4))\nprint(math.log(math.E), math.log(8, 2), math.round(2.5), math.round(3.14159, 2))\nprint(math.min(3, 1, 2), math.max([4, 9, 2]), math.clamp(15, 0, 10), math.lerp(0, 10, 0.25))\nprint(math.gcd(12, 18), math.factorial(10), math.mean([1, 2, 3, 4]), math.median([5, 1, 3]))\nmath.seed(7)\nconst a = math.randomInt(1, 6)\nmath.seed(7)\nprint(a == math.randomInt(1, 6), math.random() < 1)",
    "output": "4 4.0 1024.0 2 3\n1.0 true 5.0\n1.0 3.0 3 3.14\n1 9 10 2.5\n6 3628800 2.5 3.0\ntrue true",
    "outputTitle": "output"
   }
  ]
 },
 "mod-json": {
  "id": "mod-json",
  "group": "Core modules",
  "title": "fogu:json",
  "import": "import json from \"fogu:json\"",
  "intro": null,
  "blocks": [
   {
    "api": [
     [
      "json.parse(text)",
      "value · error",
      "JSON text → maps, lists, str, int, float, bool, nil. Invalid JSON is an error value."
     ],
     [
      "json.stringify(value, { strict })",
      "str · error",
      "Compact JSON (map keys in order). NaN and infinity are written <code>null</code> and a value JSON has no form for as its type name; with <code>strict: true</code> they are an error instead."
     ]
    ],
    "example": "import json from \"fogu:json\"\nconst data = json.parse(\"{\\\"name\\\": \\\"Ana\\\", \\\"tags\\\": [\\\"a\\\", \\\"b\\\"], \\\"age\\\": 30}\")?\nprint(data.name, data.tags, typeof(data.age))\nprint(json.stringify({ ok: true, list: [1, 2.5, nil] }))",
    "output": "Ana [a, b] int\n{\"list\":[1,2.5,null],\"ok\":true}",
    "outputTitle": "output"
   }
  ]
 },
 "mod-types": {
  "id": "mod-types",
  "group": "Core modules",
  "title": "fogu:types",
  "import": "import types from \"fogu:types\"",
  "intro": "Runtime type checks, lenient conversions and schemas for data that comes from outside (JSON bodies, query strings, environment variables, files).",
  "blocks": [
   {
    "api": [
     [
      "types.isInt isFloat isNumber isStr isBool isNil isList isMap isBuffer isFn isError isDuration isRange isStruct isObject isChan (v)",
      "bool",
      ""
     ],
     [
      "types.isEmpty(v)",
      "bool",
      "<code>nil</code>, <code>\"\"</code>, <code>[]</code>, <code>{}</code>, an empty buffer or range."
     ],
     [
      "types.of(v)",
      "str",
      "Like <code>typeof</code>, but the name of a struct or native object (<code>\"User\"</code>, <code>\"Date\"</code>)."
     ],
     [
      "types.toInt toFloat toBool toStr toList toMap (v, default?)",
      "value · error",
      "Lenient conversions: <code>\" 0x1F \"</code> → 31, <code>\"1_000\"</code> → 1000, <code>\"yes\"/\"off\"</code> → bool, a struct → map, pairs → map. When it can't convert: <code>default</code>, or an error value."
     ],
     [
      "types.is(v, spec)",
      "bool",
      "Whether <code>v</code> matches the spec."
     ],
     [
      "types.check(v, spec)",
      "value · error",
      "<code>v</code>, or an error value naming the first problem with its path (<code>tags[1]: expected str, got int 2</code>)."
     ],
     [
      "types.validate(v, spec)",
      "list",
      "Every problem (empty when valid)."
     ],
     [
      "types.assert(v, spec)",
      "value",
      "Like <code>check</code>, but a mismatch stops the program."
     ],
     [
      "types.coerce(v, spec)",
      "value · error",
      "A copy where texts become the ints, floats and bools the spec asks for (query strings, forms, env vars), then checked."
     ],
     [
      "types.equal(a, b) · types.clone(v)",
      "bool · value",
      "Deep equality (structs by fields); a deep copy."
     ],
     [
      "spec",
      "",
      "A type name (<code>any nil bool int float number str list map buffer fn error duration range struct object chan</code>, or a struct/object name); <code>\"T?\"</code> also nil, <code>\"A|B\"</code>, <code>\"[T]\"</code> a list of T, <code>\"{T}\"</code> a map of T; <code>[spec]</code>; <code>{ field: spec, \"opt?\": spec }</code>; or <code>{ \"$type\": spec, min, max, minLen, maxLen, pattern, oneOf, nullable, fields, items, strict }</code>."
     ],
     [
      "types.str() int() float() number() bool() any() duration() buffer()",
      "Schema",
      "Schemas in the style of Zod: a spec with methods. Every method returns a new schema."
     ],
     [
      "types.object({ field: schema | spec, … }, { strict }) · types.list(item) · types.map(values)",
      "Schema",
      "A map with those fields (a field made with <code>.optional()</code> may be missing or nil; <code>strict</code> refuses unknown fields); a list of <code>item</code>; a map whose values match <code>values</code>."
     ],
     [
      "types.enum([values]) · types.literal(v) · types.union([schemas]) · types.instance(\"Date\") · types.schema(spec)",
      "Schema",
      "One of the values; exactly <code>v</code>; a value that matches one of the schemas; a struct or native object by name; a plain spec as a schema."
     ],
     [
      "schema.min(n) max(n) minLen(n) maxLen(n) length(n) pattern(re) email() url() uuid() oneOf([…]) optional() nullable() default(v) strict() describe(text)",
      "Schema",
      "The constraints of the spec table (<code>min</code>/<code>max</code> are the value of a number or the length of a text, list or map); <code>default(v)</code> fills a missing field in <code>parse</code> and <code>coerce</code>."
     ],
     [
      "schema.parse(v)",
      "value · error",
      "<code>v</code> with its defaults, or an error value with the first problem (<code>const u, err = User.parse(body)</code>)."
     ],
     [
      "schema.safeParse(v)",
      "map",
      "<code>{ ok: true, value }</code>, or <code>{ ok: false, errors: [every problem] }</code>."
     ],
     [
      "schema.is(v) · validate(v) · assert(v) · coerce(v) · spec()",
      "bool · list · value · value · error · map",
      "As the module functions, for this schema; <code>spec()</code> is the plain spec it stands for (usable anywhere a spec is)."
     ]
    ],
    "example": "import types from \"fogu:types\"\nprint(types.isInt(3), types.of([]), types.toInt(\"0x1F\"), types.toBool(\"yes\"), types.toInt(\"x\", 0))\nconst User = { name: { \"$type\": \"str\", minLen: 1 }, \"age?\": { \"$type\": \"int\", min: 0 }, tags: \"[str]\" }\nprint(types.is({ name: \"Ana\", tags: [] }, User))\nfor p in types.validate({ name: \"\", age: -1, tags: [1] }, User) { print(p) }\nprint(types.coerce({ page: \"2\", debug: \"true\" }, { page: \"int\", debug: \"bool\" })?)\nconst Signup = types.object({\n    name: types.str().min(1).max(40),\n    email: types.str().email(),\n    age: types.int().min(13).optional(),\n    role: types.enum([\"admin\", \"user\"]).default(\"user\"),\n})\nprint(Signup.parse({ name: \"Ana\", email: \"ana@x.io\" })?)\nprint(Signup.safeParse({ name: \"\", email: \"nope\", age: 9 }))",
    "output": "true list 31 true 0\ntrue\nage: must be >= 0, got -1\nname: length must be >= 1, got 0\ntags[0]: expected str, got int 1\n{debug: true, page: 2}\n{email: ana@x.io, name: Ana, role: user}\n{errors: [age: must be >= 13, got 9, email: does not match /[^\\s@]+@[^\\s@]+\\.[^\\s@]+/, name: length must be >= 1, got 0], ok: false}",
    "outputTitle": "output"
   }
  ]
 },
 "mod-time": {
  "id": "mod-time",
  "group": "Core modules",
  "title": "fogu:time",
  "import": "import time from \"fogu:time\"",
  "intro": "Clocks, waits and dates. A Date is an instant plus a time zone (UTC unless you choose another); its fields and <code>format</code> use that zone. The IANA time zone database is built in.",
  "blocks": [
   {
    "api": [
     [
      "time.now()",
      "int",
      "Milliseconds since the UNIX epoch."
     ],
     [
      "time.monotonic()",
      "float",
      "Seconds from a fixed point; never goes backwards (the wall clock can jump): measure durations with it."
     ],
     [
      "time.Date(at?, zone?)",
      "Date · error",
      "The current instant; or <code>at</code> = milliseconds, a text (as <code>time.parse</code>) or a map <code>{ year, month, day, hour, minute, second, millis, zone }</code>."
     ],
     [
      "time.zone() · time.setZone(name)",
      "str · nil · error",
      "The default zone of new dates (\"UTC\" at start): an IANA name (<code>\"America/Sao_Paulo\"</code>), <code>\"UTC\"</code> or <code>\"local\"</code> (the system's zone). An unknown name is an error value."
     ],
     [
      "time.localZone() · time.zones()",
      "str · list",
      "The system's zone (<code>TZ</code>, then the OS); every IANA name."
     ],
     [
      "time.parse(text, format?, zone?)",
      "Date · error",
      "RFC 3339 / ISO 8601, RFC 2822, <code>YYYY-MM-DD[ HH:MM[:SS]]</code>, or a strftime <code>format</code>. Texts without an offset are read in <code>zone</code> (default: the default zone)."
     ],
     [
      "time.format(date | ms, format, zone?)",
      "str",
      "strftime: <code>%Y %m %d %H %M %S %3f %A %a %B %b %j %U %Z %z %s</code>…"
     ],
     [
      "time.isLeapYear(y) · time.daysInMonth(y, m)",
      "bool · int",
      ""
     ],
     [
      "time.delay(d) · time.sleep(seconds)",
      "nil",
      "Waits; other <code>fg</code> tasks keep running."
     ]
    ]
   },
   {
    "h3": "Date",
    "api": [
     [
      "d.year · d.month · d.day",
      "int",
      "Month 1–12."
     ],
     [
      "d.hour · d.minute · d.second · d.millis · d.weekday",
      "int",
      "Weekday 0 = Sunday."
     ],
     [
      "d.zone · d.offset",
      "str · int",
      "The zone name; minutes east of UTC (São Paulo: -180)."
     ],
     [
      "d.dayOfYear · d.week · d.isLeapYear · d.daysInMonth",
      "int · bool",
      "<code>week</code> is the ISO week."
     ],
     [
      "d.getTime()",
      "int",
      "Milliseconds since the epoch (also <code>d.ms</code>)."
     ],
     [
      "d.toISOString() · d.iso()",
      "str",
      "UTC (<code>2026-10-10T12:00:00.000Z</code>); RFC 3339 with the zone's offset."
     ],
     [
      "d.toString() · d.format(fmt)",
      "str",
      "Human readable; strftime."
     ],
     [
      "d.setZone(name) · d.in(name)",
      "nil · Date",
      "The same instant in another zone: in place, or a copy."
     ],
     [
      "d.add(units) · d.sub(units)",
      "Date",
      "A new Date. <code>units</code>: a duration (<code>90m</code>), ms, or <code>{ years, months, weeks, days, hours, minutes, seconds, millis }</code> — calendar units follow the zone's clock (a day can be 23 or 25 hours; Jan 31 + 1 month = Feb 28)."
     ],
     [
      "d.startOf(unit) · d.clone()",
      "Date",
      "<code>year month week day hour minute second</code> (weeks start on Monday)."
     ],
     [
      "d.addMs(ms)",
      "nil",
      "Moves the date by <code>ms</code> (in place)."
     ],
     [
      "d.diff(other) · before · after · equals · sameDay",
      "int · bool",
      "Milliseconds between the dates; comparisons (a Date or ms)."
     ],
     [
      "getFullYear() getMonth() getDate() getDay() getHours() getMinutes() getSeconds() getMilliseconds() getTimezoneOffset()",
      "int",
      "JavaScript-style getters (month 0–11)."
     ]
    ],
    "example": "import time from \"fogu:time\"\nconst start = time.now()\ntime.delay(20ms)\nprint(time.now() - start >= 20)\nconst d = time.Date(1793793600000)\nprint(d.toISOString(), d.in(\"America/Sao_Paulo\").format(\"%d/%m/%Y %H:%M %Z\"))\ntime.setZone(\"America/New_York\")\nconst x = time.Date({ year: 2026, month: 1, day: 31, hour: 9 })\nprint(x.iso(), x.add({ months: 1 }).iso(), x.startOf(\"month\").format(\"%A\"))\nprint(time.parse(\"04/11/2026 08:05\", \"%d/%m/%Y %H:%M\", \"Europe/Lisbon\").toISOString())\ntime.setZone(\"UTC\")",
    "output": "true\n2026-11-04T12:00:00.000Z 04/11/2026 09:00 -03\n2026-01-31T09:00:00.000-05:00 2026-02-28T09:00:00.000-05:00 Thursday\n2026-11-04T08:05:00.000Z",
    "outputTitle": "output"
   }
  ]
 },
 "mod-system": {
  "id": "mod-system",
  "group": "Core modules",
  "title": "fogu:system",
  "import": "import system from \"fogu:system\"",
  "intro": null,
  "blocks": [
   {
    "api": [
     [
      "system.args",
      "list",
      "Script arguments (<code>fogu run app.fg a b</code> → <code>[a, b]</code>)."
     ],
     [
      "system.time()",
      "float",
      "Seconds since the epoch."
     ],
     [
      "system.readLine()",
      "str · nil",
      "The next line of stdin without its ending; <code>nil</code> at the end. Other <code>fg</code> tasks keep running while it waits."
     ],
     [
      "system.exit(code)",
      "—",
      "Ends the program."
     ],
     [
      "system.info.os · .arch · .family",
      "str",
      "<code>windows</code>/<code>linux</code>/<code>macos</code> · <code>x86_64</code>/<code>aarch64</code> · <code>windows</code>/<code>unix</code>."
     ],
     [
      "system.info.cores · .pid",
      "int",
      "Logical CPUs · process id."
     ],
     [
      "system.info.env(name)",
      "str · nil",
      "An environment variable."
     ],
     [
      "system.info.sleep_ms(ms)",
      "nil",
      "Blocks the whole program (prefer <code>time.delay</code>)."
     ]
    ],
    "example": "import system from \"fogu:system\"\nconst info = system.info\nprint(typeof(info.os), info.cores > 0, typeof(info.pid), system.args)\nprint(info.env(\"FOGU_DOES_NOT_EXIST\"), system.time() > 0)",
    "output": "str true int []\nnil true",
    "outputTitle": "output"
   }
  ]
 },
 "mod-fs": {
  "id": "mod-fs",
  "group": "Core modules",
  "title": "fogu:fs",
  "import": "import fs from \"fogu:fs\"",
  "intro": "Files and folders. Failures (missing file, permission) are error values.",
  "blocks": [
   {
    "api": [
     [
      "fs.readText(path)",
      "str · error",
      "Whole file as UTF-8 text."
     ],
     [
      "fs.readLines(path)",
      "list · error",
      "Lines without line endings."
     ],
     [
      "fs.writeText(path, text, { sync }?)",
      "nil · error",
      "Creates or replaces. <code>sync: true</code> (also on <code>writeBytes</code> and <code>append</code>): the data is on the disk (<code>fsync</code>) when the call returns. File calls never stop the other tasks: the caller waits, <code>fg</code> tasks and servers go on."
     ],
     [
      "fs.writeAtomic(path, text | buffer, { sync }?)",
      "nil · error",
      "Replaces the file all or nothing: after a crash or a power cut it holds the old content or the new one, never a mix. The data goes to a temporary file in the same folder (so the rename never crosses file systems), is synced, renamed over the file and the folder synced. <code>sync: false</code> skips the two syncs: still all or nothing for other programs, not across a power cut. A crash before the rename can leave <code>.&lt;name&gt;.&lt;pid&gt;.&lt;n&gt;.tmp</code> in the folder. Replaces a symbolic link by the file; keeps the permissions of the file it replaces (Unix). Use it for files a program must never find half written (state, configuration, indexes)."
     ],
     [
      "fs.sync(path)",
      "nil · error",
      "<code>fsync</code> of a file, or of a folder (after a rename or a new file, so the entry survives a power cut)."
     ],
     [
      "fs.readBytes(path) · fs.writeBytes(path, data)",
      "buffer · nil · error",
      "Binary files (an <code>.ico</code>, an image…): the whole file as a <code>buffer</code>; <code>writeBytes</code> takes a buffer, a str or a list of byte ints and creates or replaces."
     ],
     [
      "fs.append(path, text)",
      "nil · error",
      "Adds to the end (creates the file)."
     ],
     [
      "fs.exists(path) · fs.isFile(path) · fs.isDir(path)",
      "bool",
      ""
     ],
     [
      "fs.mkdir(path)",
      "nil · error",
      "Creates the folder and its parents."
     ],
     [
      "fs.list(path)",
      "list · error",
      "Names inside a folder, sorted."
     ],
     [
      "fs.stat(path)",
      "map · error",
      "<code>{ size, isFile, isDir, modified }</code> (modified: ms since the epoch)."
     ],
     [
      "fs.copy(from, to) · fs.move(from, to)",
      "nil · error",
      ""
     ],
     [
      "fs.remove(path)",
      "nil · error",
      "A file or an empty folder."
     ],
     [
      "fs.removeAll(path)",
      "nil · error",
      "A folder and everything inside."
     ],
     [
      "fs.glob(pattern)",
      "list",
      "Paths matching <code>*</code>, <code>?</code>, <code>**</code>, sorted."
     ],
     [
      "fs.cwd() · fs.tempDir()",
      "str",
      "Working folder · system temp folder."
     ],
     [
      "fs.createReadStream(path, { start, end, lines, bufferSize, root })",
      "ReadStream · error",
      "The file read a piece at a time, in constant memory. With <code>root</code> the path is a name from outside the program, kept under that folder (as <code>web.file</code>). <code>end</code> is inclusive; <code>lines: true</code> makes <code>for</code> give lines (str) instead of buffers."
     ],
     [
      "r.read(n = 64 KiB) · r.readLine() · r.readAll() · r.readText()",
      "buffer · str · nil · error",
      "<code>nil</code> at the end. Reads that would wait run off the interpreter thread: other <code>fg</code> tasks keep going."
     ],
     [
      "for chunk in r",
      "",
      "Every chunk (or line) until the end. An error ends the loop and stays in <code>r.error</code>."
     ],
     [
      "r.pipe(w)",
      "int · error",
      "Copies the rest into a <code>WriteStream</code> or a <code>web.stream()</code> response, off the interpreter thread (the bytes never become values); returns the bytes copied."
     ],
     [
      "r.close() · r.bytesRead · r.open · r.path",
      "",
      ""
     ],
     [
      "fs.createWriteStream(path, { append })",
      "WriteStream · error",
      "<code>w.write(data) · w.writeLine(data)</code> → bytes · error (buffered, 64 KiB), <code>w.flush()</code>, <code>w.sync()</code> (flush, then <code>fsync</code>), <code>w.close()</code> / <code>w.end(data?)</code>, <code>w.bytesWritten</code>."
     ],
     [
      "fs.remote(ssh | \"user@host\", { sudo })",
      "RemoteFs",
      "The same functions on a server through <a href=\"#mod-ssh\">fogu:ssh</a> (plus <code>upload(local, remote)</code> and <code>download(remote, local)</code>); every call is an SSH command."
     ]
    ],
    "example": "import fs from \"fogu:fs\"\nfs.mkdir(\"data/logs\")?\nfs.writeText(\"data/a.txt\", \"hello\")?\nfs.append(\"data/a.txt\", \"\\nworld\")?\nprint(fs.readLines(\"data/a.txt\")?, fs.stat(\"data/a.txt\")?.size)\nfs.copy(\"data/a.txt\", \"data/logs/b.txt\")?\nprint(fs.list(\"data\")?, fs.glob(\"data/**/*.txt\"))\nconst _, err = fs.readText(\"missing.txt\")\nprint(err != nil)\nfs.removeAll(\"data\")?\nprint(fs.exists(\"data\"))",
    "output": "[hello, world] 11\n[a.txt, logs] [data/a.txt, data/logs/b.txt]\ntrue\nfalse",
    "outputTitle": "output"
   },
   {
    "h3": "Streams",
    "text": "A file of any size, a piece at a time: memory stays the size of one chunk.",
    "example": "import fs from \"fogu:fs\"\nconst out = fs.createWriteStream(\"log.txt\")?\nfor i in 0..1000 { out.writeLine(`event ${i} ${i % 7 == 0}`)? }\nout.close()\n\n// the lines that matter, one at a time\nlet hits = 0\nfor line in fs.createReadStream(\"log.txt\", { lines: true })? {\n    if line.ends_with(\"true\") { hits = hits + 1 }\n}\nprint(hits, out.bytesWritten)\n\n// a copy that never holds the file in memory\nconst copy = fs.createWriteStream(\"copy.txt\")?\nprint(fs.createReadStream(\"log.txt\")?.pipe(copy)?)\ncopy.close()\nfs.remove(\"log.txt\")?\nfs.remove(\"copy.txt\")?",
    "output": "143 15747\n15747",
    "outputTitle": "output"
   }
  ]
 },
 "mod-path": {
  "id": "mod-path",
  "group": "Core modules",
  "title": "fogu:path",
  "import": "import path from \"fogu:path\"",
  "intro": null,
  "blocks": [
   {
    "api": [
     [
      "path.join(...parts)",
      "str",
      "Joined with <code>/</code> and normalized."
     ],
     [
      "path.dirname(p) · path.basename(p)",
      "str",
      "Folder · last component."
     ],
     [
      "path.stem(p) · path.extname(p)",
      "str",
      "Name without extension · extension with the dot."
     ],
     [
      "path.normalize(p)",
      "str",
      "Resolves <code>.</code> and <code>..</code> by name only: the result may start with <code>..</code> — neither it nor <code>join</code> keeps a path inside a folder."
     ],
     [
      "path.safeJoin(base, name)",
      "str · error",
      "The path of a name that comes from outside the program under <code>base</code>: an error when it has <code>..</code>, a drive letter, or leaves the folder through a symbolic link."
     ],
     [
      "path.isInside(base, p)",
      "bool",
      "Is <code>p</code> the folder <code>base</code> or under it, with <code>..</code> and symbolic links resolved?"
     ],
     [
      "path.real(p) · fs.realpath(p)",
      "str · error",
      "The absolute path with every symbolic link resolved (the file must exist)."
     ],
     [
      "path.isAbsolute(p)",
      "bool",
      ""
     ],
     [
      "path.absolute(p)",
      "str",
      "Absolute path from the working folder."
     ],
     [
      "path.sep",
      "str",
      "The system separator."
     ]
    ],
    "example": "import path from \"fogu:path\"\nprint(path.join(\"src\", \"lib\", \"../main.fg\"))\nprint(path.dirname(\"a/b/c.txt\"), path.basename(\"a/b/c.txt\"), path.stem(\"a/b/c.tar.gz\"), path.extname(\"a/b/c.txt\"))\nprint(path.normalize(\"a/./b/../c\"), path.isAbsolute(\"/etc\"), path.isAbsolute(\"etc\"))",
    "output": "src/main.fg\na/b c.txt c.tar .txt\na/c true false",
    "outputTitle": "output"
   }
  ]
 },
 "mod-process": {
  "id": "mod-process",
  "group": "Core modules",
  "title": "fogu:process",
  "import": "import process from \"fogu:process\"",
  "intro": "A program that exits with a non-zero code is <em>not</em> an error: check <code>ok</code> and <code>code</code>. Not being able to start it is an error value. For pipes and Linux commands see <a class=\"underline\" href=\"#mod-shell\">fogu:shell</a>.",
  "blocks": [
   {
    "api": [
     [
      "process.run(cmd, args?, { cwd, env, input, timeout, hidden })",
      "map · error",
      "<code>{ ok, code, stdout, stderr, timedOut }</code>. <code>input</code> is a str or a buffer; <code>timeout</code> kills the program when it runs longer (<code>timedOut: true</code>); a missing <code>cwd</code> folder or a program that cannot start → error value; an unknown option stops the program. On Windows a name without an extension is looked up with <code>PATHEXT</code> (<code>npm</code> → <code>npm.cmd</code>, run through cmd.exe with escaped arguments), and the program starts without a console window when this program has none (a GUI, the desktop host) or with <code>hidden: true</code>."
     ],
     [
      "process.shell(command)",
      "map",
      "Through <code>sh -c</code> / <code>cmd /C</code>."
     ],
     [
      "process.spawn(cmd, args?, { cwd, env, stdout, stderr, hidden })",
      "Process · error",
      "Starts a program and returns at once (<code>process.run</code> returns when it ends). <code>stdout</code> / <code>stderr</code>: <code>\"inherit\"</code> (the default), <code>\"null\"</code> or <code>{ file: path }</code> (appended). The program is not ended when the value is dropped or this program ends."
     ],
     [
      "p.pid · p.running · p.code · p.signal · p.stopped",
      "",
      "<code>code</code> is nil while it runs and when a signal ended it; <code>stopped</code> is true when it ended after <code>stop()</code> or <code>kill()</code> — an end that was asked for, not a crash."
     ],
     [
      "p.wait(timeout?) · p.stop(grace = 5s) · p.kill()",
      "map",
      "<code>{ ok, code, signal, stopped, timedOut }</code>. <code>wait</code> lets the other tasks run; with a timeout, <code>timedOut: true</code> means it still runs. <code>stop</code> asks it to end (<code>SIGTERM</code>) and kills it after <code>grace</code>; on Windows it is ended at once. <code>kill</code> ends it at once and returns nil."
     ],
     [
      "process.env(name) · process.setEnv(name, value)",
      "str · nil",
      ""
     ],
     [
      "process.cwd() · process.chdir(path)",
      "str · nil",
      ""
     ],
     [
      "process.pid · process.os · process.arch · process.args",
      "",
      ""
     ],
     [
      "process.exit(code)",
      "—",
      ""
     ]
    ],
    "example": "import process from \"fogu:process\"\nconst r = process.run(\"git\", [\"--version\"])?\nprint(r.ok, r.code, r.stdout.starts_with(\"git version\"))\nconst _, err = process.run(\"no-such-program-xyz\")\nprint(err != nil)\nconst p = process.spawn(\"git\", [\"--version\"], { stdout: \"null\" })?\nconst end = p.wait(10s)\nprint(p.pid > 0, end.ok, end.code, end.stopped, p.running)",
    "output": "true 0 true\ntrue\ntrue true 0 false false",
    "outputTitle": "output"
   }
  ]
 },
 "mod-sync": {
  "id": "mod-sync",
  "group": "Core modules",
  "title": "fogu:sync",
  "import": "import sync from \"fogu:sync\"",
  "intro": "Coordination of <code>fg</code> tasks. Waiting operations yield to the other tasks; waiting forever is reported as a deadlock.",
  "blocks": [
   {
    "api": [
     [
      "sync.Mutex()",
      "Mutex",
      "<code>lock()</code> <code>unlock()</code> <code>tryLock()</code> → bool, field <code>locked</code>."
     ],
     [
      "sync.WaitGroup()",
      "WaitGroup",
      "<code>add(n = 1)</code> <code>done()</code> <code>wait()</code>, field <code>count</code>."
     ],
     [
      "sync.Once()",
      "Once",
      "<code>do(fn)</code> runs <code>fn</code> only the first time."
     ],
     [
      "sync.Atomic(value)",
      "Atomic",
      "<code>get()</code> <code>set(v)</code> <code>add(n = 1)</code> → new value, <code>compareAndSwap(old, new)</code> → bool."
     ],
     [
      "sync.Semaphore(n)",
      "Semaphore",
      "<code>acquire()</code> (waits for a permit) <code>tryAcquire()</code> → bool <code>release()</code>, fields <code>available size</code>. Also limits <a class=\"underline\" href=\"#mod-vm\">fogu:vm</a> tasks (<code>{ semaphore }</code>)."
     ],
     [
      "sync.Worker(file | code | fn, { core, queue }?)",
      "Worker · error",
      "From a function: its source is sent (never the value), <code>w.call(...args)</code> runs it; what it uses must be a <code>fogu:</code> module, a top-level function or a constant — a captured local is an error naming it. A program of its own on another OS thread, with its own interpreter — on CPU <code>core</code> if given: the way to use several cores (<code>fg</code> tasks share one thread). <code>w.call(name, ...args)</code> calls a global function of the worker and waits without stopping the other tasks; arguments and results cross as copies, exactly (0.8.11, FDE M2): nil, bools, numbers (NaN, infinities and <code>-0.0</code> too), text, buffers, durations, ranges, lists, sized lists of their own kind, maps, tuples at any depth, errors with their cause, and <code>sync.Channel</code>s; a function, a struct instance, a <code>chan</code> or a native object is refused, naming its type. Nothing else is shared. A failure of the call comes back as an error value. Each worker is a thread of the same process, not a separate process: its own interpreter, heap of Fogu values, task scheduler and socket reactor, so workers scale over cores without locks. With <code>net.tcpListen(addr, { reusePort: true })</code> in each, a TCP server uses every core (<code>bench/net/tcp_workers.fg</code>). The worker's own <code>fg</code> tasks keep running between calls (a ticker, a listener; 0.8.11, in validation — see <code>docs/analysis.md</code>); calls run one at a time, in order. At most <code>queue</code> calls wait (1024 by default): a call beyond that waits for room, in the order the callers came. <code>w.close()</code> ends it after the calls already queued; its remaining tasks are discarded and what they held is freed. <code>w.done</code> (0.8.11, FDE M3) is a channel that yields how the worker ended, once, then reads as closed — usable in <code>select</code>, and kept if the worker ended before anyone looked: <code>{ reason, message, code }</code>, <code>reason</code> being <code>\"closed\"</code>, <code>\"failed\"</code> (native code panicked, or a task failed under <code>--strict</code>) or <code>\"exited\"</code> (its program called <code>process.exit(code)</code>, which ends the worker, not the process). A worker that failed or exited runs no more calls: each one queued or made after gets an error saying why. Fields <code>core source closed done queued queue</code> (<code>queued</code>: the calls waiting now)."
     ],
     [
      "sync.Channel(n = 0)",
      "chan",
      "A channel that can be given to a worker (0.8.11, FDE M2): as an argument of <code>w.call</code>, in its result, inside a list or a map, or through another <code>sync.Channel</code>. Every thread uses it as a <code>chan(n)</code>: <code>ch &lt;- v</code>, <code>&lt;-ch</code>, <code>for v in ch</code>, <code>select</code>, <code>close</code>, <code>len</code>, a buffer of <code>n</code> (0: a send waits for its receiver). What is sent is copied, as for <code>w.call</code>; a full channel makes the sender wait, so a slow receiver keeps memory flat. Each thread gets one handle, so <code>==</code> holds however the channel arrived. A task waiting on one is not reported as a deadlock: another thread may still send. When every other thread that held it has ended, the channel is closed — the values already sent are still received, then the receives end. A <code>chan(n)</code> still cannot cross: <code>sync.Channel</code> is the one that does."
     ]
    ],
    "example": "import sync from \"fogu:sync\"\nconst wg = sync.WaitGroup()\nconst total = sync.Atomic(0)\nconst once = sync.Once()\nfor i in 1..5 {\n    wg.add(1)\n    fg fn() {\n        once.do(() => print(\"first task\"))\n        total.add(i)\n        wg.done()\n    }()\n}\nwg.wait()\nprint(total.get())\n\n// at most two tasks inside at a time\nconst sem = sync.Semaphore(2)\nlet inside = 0\nlet peak = 0\nconst done = sync.WaitGroup()\nfor i in 0..5 {\n    done.add(1)\n    fg fn() {\n        sem.acquire()\n        inside += 1\n        if inside > peak { peak = inside }\n        Fogu.sleep(5ms)\n        inside -= 1\n        sem.release()\n        done.done()\n    }()\n}\ndone.wait()\nprint(\"peak\", peak, \"free\", sem.available)",
    "output": "first task\n10\npeak 2 free 2",
    "outputTitle": "output"
   }
  ]
 },
 "mod-test": {
  "id": "mod-test",
  "group": "Core modules",
  "title": "fogu:test",
  "import": "import { test, describe, expect, beforeAll, afterAll, beforeEach, afterEach } from \"fogu:test\"",
  "intro": "Used in <code>*.test.fg</code> files, run with <code>fogu test</code>. A test fails when an expectation fails, when it raises an error or returns an error value. The API follows Bun's <code>bun:test</code>: groups, hooks and parametrized tests.",
  "blocks": [
   {
    "title": "math.test.fg",
    "api": [
     [
      "test(name, fn) · it(name, fn)",
      "nil",
      "Declares a test."
     ],
     [
      "test.skip(name, fn) · test.todo(name) · test.only(name, fn)",
      "nil",
      "Reported but not run · a test still to write · with any <code>only</code> in the file, only those run. <code>skip(name, fn)</code> is <code>test.skip</code>."
     ],
     [
      "test.skipIf(cond)(name, fn) · test.if(cond)(name, fn)",
      "nil",
      "Skipped when <code>cond</code> is true · run only when it is."
     ],
     [
      "test.each(rows)(name, fn)",
      "nil",
      "One test per row: a list row gives its values as the arguments, any other row is the argument. In the name, <code>%s %d %i %f %j %o</code> take the row's values in order, <code>%#</code> is the index, <code>$key</code> a field of a map row."
     ],
     [
      "describe(name, fn) · describe.skip · describe.only · describe.each(rows)(name, fn)",
      "nil",
      "A group: its tests are named <code>group > test</code>; groups nest."
     ],
     [
      "beforeAll(fn) · afterAll(fn) · beforeEach(fn) · afterEach(fn)",
      "nil",
      "Hooks of the group they are declared in (the file at the top level). A group's <code>beforeAll</code> runs before its first test, its <code>afterAll</code> after its last; the <code>beforeEach</code> of the outer groups first, the <code>afterEach</code> of the inner groups first. Cleanup always runs: <code>afterEach</code> after a failed test or a failed <code>beforeEach</code>, <code>afterAll</code> after failures. A failing <code>beforeAll</code> fails the tests of its group."
     ],
     [
      "expect(value)",
      "Expectation",
      "Then a matcher; <code>.not</code> negates it."
     ],
     [
      "toBe(x) · toEqual(x)",
      "",
      "Equality (<code>toEqual</code> compares lists and maps deeply)."
     ],
     [
      "toBeTruthy() · toBeFalsy() · toBeNil() · toBeError()",
      "",
      ""
     ],
     [
      "toBeType(\"int\") · toContain(x) · toHaveLength(n)",
      "",
      ""
     ],
     [
      "toBeGreaterThan(n) · toBeLessThan(n) · toBeCloseTo(x, eps?)",
      "",
      ""
     ]
    ],
    "example": "import { test, expect } from \"fogu:test\"\n\ntest(\"math\", () => {\n    expect(1 + 2).toBe(3)\n    expect([1, 2]).toContain(2)\n    expect(\"abc\").not.toHaveLength(2)\n    expect(0.1 + 0.2).toBeCloseTo(0.3)\n})",
    "output": "$ fogu test\nmath.test.fg\n  ✓ math (0ms)\n\n1 passed — 1 file(s) [1ms]",
    "outputTitle": "fogu test"
   },
   {
    "h3": "Groups, hooks and parametrized tests",
    "title": "settings.test.fg",
    "example": "import { test, describe, expect, beforeAll, afterAll, beforeEach } from \"fogu:test\"\nimport fs from \"fogu:fs\"\n\ndescribe(\"settings file\", () => {\n    let path = \"\"\n    beforeAll(() => { path = fs.tempDir() + \"/fogu-settings.json\" })\n    beforeEach(() => fs.writeText(path, \"{}\"))\n    afterAll(() => fs.remove(path))\n\n    test(\"starts empty\", () => expect(fs.readText(path)?).toBe(\"{}\"))\n})\n\ntest.each([\n    [2, 3, 5],\n    [10, 20, 30],\n])(\"add(%d, %d) = %d\", (a, b, expected) => {\n    expect(a + b).toBe(expected)\n})\n\ntest.each([\n    { input: \"123\", expected: 123 },\n    { input: \"0\", expected: 0 },\n])(\"int($input)\", (row) => expect(int(row.input)).toBe(row.expected))",
    "output": "$ fogu test\nsettings.test.fg\n  ✓ settings file > starts empty (0ms)\n  ✓ add(2, 3) = 5 (0ms)\n  ✓ add(10, 20) = 30 (0ms)\n  ✓ int(123) (0ms)\n  ✓ int(0) (0ms)\n\n5 passed — 1 file(s) [0ms]",
    "outputTitle": "fogu test"
   }
  ]
 },
 "mod-stream": {
  "id": "mod-stream",
  "group": "Core modules",
  "title": "fogu:stream",
  "import": "import stream from \"fogu:stream\"",
  "intro": "Streams of values: a sequence consumed a value at a time, finite or infinite. Streams are <strong>pulled</strong>: the operators work when the consumer asks for the next value, so a chain holds one value per stage and the consumer sets the pace (backpressure). The only buffer is the one of <code>stream.create</code>, where tasks push values. Design: <code>docs/architecture/value-streams.md</code>.",
  "blocks": [
   {
    "api": [
     [
      "stream.create({ buffer = 16 })",
      "Stream",
      "Written by tasks, read by a consumer: <code>s.write(v)</code> → nil · error waits while <code>buffer</code> values are unread; <code>s.close()</code> ends it after the values written; <code>s.fail(err)</code> ends it with an error."
     ],
     [
      "stream.from(list | range | str | chan | readable | WebSocket | AiStream | McpNotifications | stream) · stream.of(...values) · stream.is(v)",
      "Stream · bool",
      "A readable of <code>fs</code> / <code>http</code> gives its chunks (or lines); a <a class=\"underline\" href=\"#mod-websocket\">WebSocket</a> its messages until it closes; a chan its values until it is closed; the answer of <a class=\"underline\" href=\"#mod-ai\">ai</a>'s <code>client.stream</code> its pieces of text; the <code>notifications()</code> of an MCP client its messages. <code>stream.is(v)</code>: whether <code>v</code> is a stream or something read a piece at a time."
     ],
     [
      "stream.range(start, end?, step = 1) · stream.generate(fn(i)) · stream.interval(d)",
      "Stream",
      "No <code>end</code>: infinite · <code>fn(0), fn(1)…</code> until it returns <code>nil</code> · 0, 1, 2… one every <code>d</code>."
     ],
     [
      "s.map(fn) · s.filter(fn) · s.take(n) · s.skip(n) · s.takeWhile(fn) · s.chunk(n) · s.tap(fn) · s.enumerate()",
      "Stream",
      "A new stream; nothing runs yet. <code>chunk</code>: lists of <code>n</code>; <code>enumerate</code>: <code>(index, value)</code>."
     ],
     [
      "for v in s · s.next()",
      "value · nil · error",
      "One value at a time; <code>nil</code> at the end. An error ends a <code>for</code> and stays in <code>s.error</code>."
     ],
     [
      "s.toList() · s.count() · s.reduce(fn, init) · s.forEach(fn) · s.first() · s.find(fn)",
      "value · error",
      "Consume the stream; an error it ended with is their error."
     ],
     [
      "s.pipe(dest, { end = true })",
      "int · error",
      "Every value into <code>dest</code>: a chan (<code>ch &lt;- v</code>, waiting when it is full), a WebSocket (<code>send</code>) or a writable stream (<code>write</code>); then <code>dest</code> is closed, unless <code>end: false</code>. Returns how many values went; an error of <code>dest</code> ends the stream with it."
     ],
     [
      "s.cancel()",
      "nil",
      "Stops the stream and everything upstream: a writer gets an error value, a file is closed. <code>take</code>, <code>takeWhile</code>, <code>first</code> and <code>find</code> cancel upstream once they are done."
     ],
     [
      "s.done · s.cancelled · s.error · s.buffered",
      "",
      ""
     ]
    ],
    "example": "import stream from \"fogu:stream\"\n\n// infinite, lazy: only what take(5) needs is computed\nprint(stream.range(0).map((x) => x * 2).filter((x) => x > 10).take(5).toList()?)\n\n// a producer task and a consumer: at most 4 values wait in between\nconst readings = stream.create({ buffer: 4 })\nfg fn() {\n    for i in 0..10 { readings.write({ sensor: \"t1\", value: 20 + i % 3 })? }\n    readings.close()\n}()\nconst avg = readings.map((r) => r.value).chunk(5).map((b) => b.reduce((a, x) => a + x, 0) / len(b))\nfor v in avg { print(\"average\", v) }\n\n// an error value from a function ends the stream; the terminal returns it\nconst _, err = stream.of(1, 2, 0, 4).map((x) => {\n    if x == 0 { return nil, error(\"division by zero\") }\n    return 12 / x\n}).toList()\nprint(err)",
    "output": "[12, 14, 16, 18, 20]\naverage 20\naverage 21\nerror: division by zero",
    "outputTitle": "output"
   }
  ]
 },
 "mod-log": {
  "id": "mod-log",
  "group": "Core modules",
  "title": "fogu:log",
  "import": "import log from \"fogu:log\"",
  "intro": "Structured logs to stderr (default), stdout or a file. The level comes from <code>FOGU_LOG</code> (default <code>info</code>).",
  "blocks": [
   {
    "api": [
     [
      "log.trace/debug/info/warn/error(message, fields?)",
      "nil",
      "<code>fields</code>: a map added as <code>key=value</code> (or JSON keys)."
     ],
     [
      "log.setLevel(level)",
      "nil",
      "<code>trace debug info warn error off</code>."
     ],
     [
      "log.level()",
      "str",
      "Current level."
     ],
     [
      "log.setFormat(\"text\" | \"json\")",
      "nil",
      "One line per entry."
     ],
     [
      "log.setOutput(\"stderr\" | \"stdout\" | path)",
      "nil · error",
      "A file is appended to."
     ],
     [
      "log.setTime(bool)",
      "nil",
      "Show the time stamp (default true)."
     ],
     [
      "log.child(fields)",
      "Logger",
      "A logger that adds <code>fields</code> to every line; same methods + <code>child</code>."
     ]
    ],
    "example": "import log from \"fogu:log\"\nlog.setOutput(\"stdout\")\nlog.setTime(false)\nlog.info(\"server started\", { port: 3000 })\nlog.debug(\"not shown at the info level\")\nconst db = log.child({ module: \"db\" })\ndb.warn(\"slow query\", { ms: 812, sql: \"select *\" })\nlog.setFormat(\"json\")\nlog.error(\"failed\", { code: 23 })",
    "output": "INFO  server started port=3000\nWARN  slow query module=db ms=812 sql=\"select *\"\n{\"level\":\"error\",\"msg\":\"failed\",\"code\":23}",
    "outputTitle": "output"
   }
  ]
 },
 "mod-regex": {
  "id": "mod-regex",
  "group": "Core modules",
  "title": "fogu:regex",
  "import": "import regex from \"fogu:regex\"",
  "intro": "Rust <code>regex</code> syntax (linear time, no backtracking). Positions are character indexes. In Fogu strings write <code>\\\\d</code> for <code>\\d</code>. An invalid pattern is an error value.",
  "blocks": [
   {
    "api": [
     [
      "regex.compile(pattern, { ignoreCase, multiline, dotAll, verbose })",
      "Regex · error",
      ""
     ],
     [
      "re.test(text)",
      "bool",
      "Matches somewhere."
     ],
     [
      "re.matches(text)",
      "bool",
      "The whole text matches."
     ],
     [
      "re.find(text)",
      "map · nil",
      "<code>{ text, start, end, groups, named }</code>."
     ],
     [
      "re.findAll(text)",
      "list",
      "Every match."
     ],
     [
      "re.replace(text, repl) · re.replaceAll(text, repl)",
      "str",
      "<code>$1</code>, <code>${name}</code>, <code>$$</code> in <code>repl</code>."
     ],
     [
      "re.split(text, limit?)",
      "list",
      ""
     ],
     [
      "re.source · re.groups · re.names",
      "",
      "Pattern · group count · group names."
     ],
     [
      "regex.test/find/findAll/replace/replaceAll/split/matches(text, pattern, …, opts?)",
      "",
      "One-off shortcuts; a trailing map is the options of <code>compile</code>. In a replacement, <code>$1x</code> is the group named <code>1x</code>: write <code>${1}x</code>."
     ],
     [
      "regex.escape(text)",
      "str",
      "A literal pattern."
     ]
    ],
    "example": "import regex from \"fogu:regex\"\nconst email = regex.compile(\"(?P<user>[\\\\w.]+)@(?P<host>[\\\\w.]+)\")?\nprint(email.test(\"write to ana@fogu.dev\"))\nconst m = email.find(\"contact: ana@fogu.dev\")\nprint(m.text, m.start, m.named.host, m.groups)\nprint(email.replaceAll(\"a@x.io, b@y.io\", \"${user} (at ${host})\"))\nprint(regex.split(\"one, two;three\", \"\\\\s*[,;]\\\\s*\"))\nprint(regex.findAll(\"v1.2 and v3.10\", \"\\\\d+\\\\.\\\\d+\").map((x) => x.text))",
    "output": "true\nana@fogu.dev 9 fogu.dev [ana, fogu.dev]\na (at x.io), b (at y.io)\n[one, two, three]\n[1.2, 3.10]",
    "outputTitle": "output"
   }
  ]
 },
 "mod-crypto": {
  "id": "mod-crypto",
  "group": "Core modules",
  "title": "fogu:crypto",
  "import": "import crypto from \"fogu:crypto\"",
  "intro": null,
  "blocks": [
   {
    "api": [
     [
      "crypto.hash(algo, data, { base64 })",
      "str",
      "<code>md5 sha1 sha256 sha384 sha512</code>; hex by default."
     ],
     [
      "crypto.encryptFile(src, dst, key) · crypto.decryptFile(src, dst, key)",
      "int · error",
      "Any file, binary too: AES-256-GCM with a key derived from <code>key</code> (the format of <code>encrypt</code>, without base64); returns the bytes written. A wrong key or an altered file is an error value and nothing is written."
     ],
     [
      "crypto.hashFile(algo, path, { base64 })",
      "str · error",
      "The digest of a file's bytes (executables, archives: files <code>fs.readText</code> cannot read). Missing file → error value."
     ],
     [
      "crypto.hmac(algo, key, data, { base64 })",
      "str",
      ""
     ],
     [
      "crypto.encrypt(data, key)",
      "str",
      "AES-256-GCM; <code>key</code> is a password (argon2id) or 64 hex chars. Base64 output with salt and nonce."
     ],
     [
      "crypto.decrypt(box, key, { bytes })",
      "str · buffer · error",
      "Wrong key or altered data → error value. <code>{ bytes: true }</code> returns a buffer; without it, data that is not UTF-8 text is an error value."
     ],
     [
      "crypto.hashPassword(password)",
      "str",
      "argon2id PHC string (OWASP parameters), for storing passwords. <a href=\"#mod-password\"><code>fogu:password</code></a> adds bcrypt, scrypt, PBKDF2, peppers and rehash checks."
     ],
     [
      "crypto.verifyPassword(password, hash)",
      "bool · error",
      "Any hash <code>password.verify</code> understands; a malformed hash → error value."
     ],
     [
      "crypto.randomBytes(n) · crypto.randomHex(n)",
      "buffer · str",
      "Secure random."
     ],
     [
      "crypto.generateKeyPair(algorithm = \"ed25519\", { bits }?)",
      "{ algorithm, bits, privateKey, publicKey }",
      "A new key pair as PEM text (private: PKCS#8, public: SPKI — what OpenSSL, JWT libraries and <code>fogu:tls</code> read). Algorithms: <code>ed25519</code>, <code>p256</code> (ECDSA, also <code>es256</code>), <code>p384</code> (<code>es384</code>) and <code>rsa</code> with <code>bits</code> 2048 (default), 3072 or 4096 (also written <code>\"rsa-4096\"</code>; big RSA keys take a moment). Certificates: <code>tls.selfSigned</code>."
     ],
     [
      "crypto.sign(alg, privateKey, data)",
      "buffer · error",
      "A signature with a PEM private key (PKCS#8 or <code>RSA PRIVATE KEY</code>): <code>RS256 RS384 RS512</code> (RSA PKCS#1 v1.5), <code>PS256 PS384 PS512</code> (RSA-PSS), <code>ES256 ES384</code> (ECDSA, as <code>r || s</code>), <code>EdDSA</code> (Ed25519). Constant-time (ring)."
     ],
     [
      "crypto.verify(alg, publicKey, data, signature)",
      "bool · error",
      "<code>publicKey</code>: PEM (<code>PUBLIC KEY</code>, <code>RSA PUBLIC KEY</code>, a certificate, or a private key's public half) or a JWK map. <code>signature</code>: a buffer or base64 / base64url text; ECDSA as <code>r || s</code> or DER. A key of another type, or RSA under 2048 bits, is an error value."
     ],
     [
      "crypto.jwk(key, { kid, alg, use })",
      "map · error",
      "The public JWK of a key (PEM or JWK): <code>{ kty, n, e }</code>, <code>{ kty: EC, crv, x, y }</code>, <code>{ kty: OKP, crv: Ed25519, x }</code> — to publish a JWK set."
     ],
     [
      "crypto.randomInt(min, max)",
      "int",
      "Inclusive, unbiased."
     ],
     [
      "crypto.uuid(version = 4, namespace?, name?)",
      "str",
      "<code>uuid()</code> / <code>uuid(4)</code> random, <code>uuid(7)</code> time-ordered, <code>uuid(5, namespace, name)</code> name-based."
     ],
     [
      "crypto.uuidv4() · crypto.uuidv7()",
      "str",
      "v4: random. v7: the creation time in milliseconds followed by random bits — sorts by creation time (also within the same millisecond), good for database keys."
     ],
     [
      "crypto.uuidv5(namespace, name)",
      "str",
      "SHA-1 of a namespace and a name: the same inputs always give the same UUID. <code>namespace</code>: <code>\"dns\"</code>, <code>\"url\"</code>, <code>\"oid\"</code>, <code>\"x500\"</code> or a UUID; <code>name</code>: str or bytes."
     ],
     [
      "crypto.uuidInfo(text)",
      "map · error",
      "<code>{ version, variant, time }</code>; <code>time</code> is the creation time in ms since the epoch for v1/v6/v7, else nil. Text that is not a UUID → error value."
     ],
     [
      "crypto.base64(data, { url }) · crypto.fromBase64(text, { bytes })",
      "str",
      "<code>data</code>: str or list of bytes. <code>fromBase64</code> reads both alphabets, with or without <code>=</code> padding."
     ],
     [
      "crypto.hex(data) · crypto.fromHex(text, { bytes })",
      "str",
      ""
     ],
     [
      "crypto.equal(a, b)",
      "bool",
      "Constant-time comparison."
     ]
    ],
    "example": "import crypto from \"fogu:crypto\"\nprint(crypto.hash(\"sha256\", \"abc\"))\nprint(crypto.hmac(\"sha256\", \"key\", \"The quick brown fox jumps over the lazy dog\"))\nconst box = crypto.encrypt(\"card 4242\", \"my secret\")\nprint(crypto.decrypt(box, \"my secret\")?)\nconst _, err = crypto.decrypt(box, \"wrong\")\nprint(err)\nconst h = crypto.hashPassword(\"hunter2\")\nprint(crypto.verifyPassword(\"hunter2\", h), crypto.verifyPassword(\"hunter3\", h))\nprint(crypto.base64(\"olá\"), crypto.fromBase64(\"b2zDoQ==\"), crypto.hex(\"hi\"), len(crypto.uuid()))\nprint(crypto.uuidv5(\"dns\", \"example.com\"), crypto.uuidv5(\"url\", \"https://fogu.dev\") == crypto.uuid(5, \"url\", \"https://fogu.dev\"))\nconst a = crypto.uuidv7()\nconst b = crypto.uuidv7()\nprint(a < b, crypto.uuidInfo(a)?.version, crypto.uuidInfo(crypto.uuidv4())?.time, crypto.uuidInfo(a)?.time > 0)\nprint(crypto.uuidInfo(\"not-a-uuid\"))\nconst k = crypto.generateKeyPair(\"p256\")\nconst sig = crypto.sign(\"ES256\", k.privateKey, \"pay 10 to ana\")?\nprint(crypto.verify(\"ES256\", k.publicKey, \"pay 10 to ana\", sig)?, crypto.verify(\"ES256\", k.publicKey, \"pay 99 to ana\", sig)?)\nprint(crypto.verify(\"ES256\", crypto.jwk(k.publicKey), \"pay 10 to ana\", sig)?, crypto.jwk(k.publicKey).crv)",
    "output": "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\nf7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8\ncard 4242\nerror: crypto.decrypt: wrong key or corrupted data\ntrue false\nb2zDoQ== olá 6869 36\ncfbff0d1-9375-5685-968c-48ce8b15ae17 true\ntrue 7 nil true\nerror: uuidInfo: 'not-a-uuid' is not a UUID: invalid character: found `n` at 0\ntrue false\ntrue P-256",
    "outputTitle": "output"
   }
  ]
 },
 "mod-password": {
  "id": "mod-password",
  "group": "Core modules",
  "title": "fogu:password",
  "import": "import password from \"fogu:password\"",
  "intro": "Password storage. <code>hash</code> and <code>verify</code> are slow on purpose and run off the interpreter thread, so other <code>fg</code> tasks keep running. The salt is always random (16 bytes). Defaults follow the OWASP Password Storage Cheat Sheet: argon2id m=19456 KiB t=2 p=1 · bcrypt cost 12 · scrypt N=2<sup>17</sup> r=8 p=1 · PBKDF2-SHA256 600 000 / PBKDF2-SHA512 210 000 iterations.",
  "blocks": [
   {
    "note": "<b>Pepper</b>: with <code>{ pepper }</code> the hashed secret is <code>base64(HMAC-SHA256(pepper, password))</code>. Keep the pepper outside the database (environment, secret store) and pass the same one to <code>verify</code>; losing it makes every peppered hash unverifiable. <b>bcrypt</b> only reads 72 bytes: longer passwords are refused (<code>hash</code> → error value, <code>verify</code> → false) instead of silently truncated — use argon2id, or a pepper (which pre-hashes the password to 44 bytes).",
    "api": [
     [
      "password.hash(pw, { algorithm, memory, time, parallelism, cost, n, r, p, iterations, pepper })",
      "str · error",
      "<code>algorithm</code>: <code>argon2id</code> (default), <code>argon2i</code>, <code>argon2d</code>, <code>bcrypt</code>, <code>scrypt</code>, <code>pbkdf2-sha256</code>, <code>pbkdf2-sha512</code>. argon2: <code>memory</code> (KiB), <code>time</code>, <code>parallelism</code>; bcrypt: <code>cost</code> 4..20; scrypt: <code>n</code> (power of two), <code>r</code>, <code>p</code>; PBKDF2: <code>iterations</code>. Costs beyond any recommended setting are refused, for new and stored hashes alike: argon2 memory above 2 GiB or memory × time above 8 GiB, scrypt above 2 GiB of memory or 8 GiB of work, bcrypt cost above 20, more than 20 000 000 PBKDF2 iterations. Returns a PHC string (<code>$argon2id$…</code>, <code>$scrypt$…</code>, <code>$pbkdf2-sha256$…</code>) or bcrypt's <code>$2b$…</code>. Unknown options stop the program."
     ],
     [
      "password.verify(pw, hash, { pepper })",
      "bool · error",
      "Detects the algorithm from the hash (<code>$argon2id$</code>, <code>$2a$</code>/<code>$2b$</code>/<code>$2y$</code>, <code>$scrypt$</code>, <code>$pbkdf2-sha256$</code>…); constant-time comparison. A malformed or unsupported hash, or one whose parameters are too large (a hash with <code>m=4294967295</code> would abort the process) → error value. Accepts the same options map as <code>hash</code>."
     ],
     [
      "password.needsRehash(hash, options?)",
      "bool · error",
      "True when the hash uses another algorithm or weaker parameters than <code>options</code> (default: argon2id with the defaults), or bcrypt <code>$2a$</code>. Check it after a successful login and store a new hash."
     ],
     [
      "password.info(hash)",
      "map · error",
      "<code>{ algorithm, version, … }</code> without salt or hash: argon2 <code>memory time parallelism length</code>, bcrypt <code>cost</code>, scrypt <code>n r p length</code>, PBKDF2 <code>iterations length</code>."
     ],
     [
      "password.generate(length = 16, { upper, lower, digits, symbols, excludeAmbiguous })",
      "str",
      "From the OS CSPRNG, unbiased, with at least one character of every class chosen (all on by default). <code>symbols</code>: a bool or the set of symbols to use; <code>excludeAmbiguous</code> drops <code>Il1O0o</code>."
     ],
     [
      "password.passphrase(words = 5, sep = \"-\")",
      "str",
      "Words from a built-in list of ~1150 (≈10 bits each: 5 words ≈ 50 bits)."
     ],
     [
      "password.strength(pw, [user inputs])",
      "map",
      "<code>{ score 0..4, guesses, bits, crackTime, crackTimeOnline, warning, suggestions, estimator }</code>: zxcvbn when built with the <code>network</code> feature, else an entropy estimate on the same scale (<code>estimator</code> says which). Same as <code>security.passwordStrength</code>."
     ],
     [
      "password.algorithms",
      "list",
      "The algorithm names <code>hash</code> accepts."
     ]
    ],
    "example": "import password from \"fogu:password\"\nconst h = password.hash(\"hunter2\")\nprint(h.starts_with(\"$argon2id$v=19$m=19456,t=2,p=1$\"), password.verify(\"hunter2\", h), password.verify(\"hunter3\", h))\nconst b = password.hash(\"hunter2\", { algorithm: \"bcrypt\", cost: 10 })\nprint(password.info(b), password.needsRehash(b))\nconst secret = { pepper: \"kept outside the database\" }\nconst p = password.hash(\"hunter2\", { algorithm: \"scrypt\", n: 16384, pepper: secret.pepper })\nprint(password.verify(\"hunter2\", p, secret), password.verify(\"hunter2\", p))\nconst _, err = password.verify(\"hunter2\", \"not a hash\")\nprint(err)\nprint(len(password.generate()), len(password.generate(24, { symbols: false })), password.passphrase(4).split(\"-\").len())\nprint(password.strength(\"password\").score, password.strength(\"correct horse battery staple 9!\").score)",
    "output": "true true false\n{algorithm: bcrypt, cost: 10, version: 2b} true\ntrue false\nerror: password.verify: not a valid password hash (password hash string missing field)\n16 24 4\n0 4",
    "outputTitle": "output"
   }
  ]
 },
 "mod-csv": {
  "id": "mod-csv",
  "group": "Data formats",
  "title": "fogu:csv",
  "import": "import csv from \"fogu:csv\"",
  "intro": "Rows with a header become maps; cells are typed (<code>42</code> → int, <code>3.5</code> → float, <code>true</code> → bool, empty → nil; codes like <code>007</code> stay text). The delimiter is guessed (<code>, ; tab |</code>).",
  "blocks": [
   {
    "api": [
     [
      "csv.parse(text, { header = true, delimiter, types = true, trim })",
      "list · error",
      "Maps (or lists without header)."
     ],
     [
      "csv.stringify(rows, { header = true, delimiter = \",\", columns })",
      "str",
      "Rows: maps (a header line is written) or lists."
     ],
     [
      "csv.read(path, options?) · csv.write(path, rows, options?)",
      "list · nil",
      "The same, from/to a file."
     ]
    ],
    "example": "import csv from \"fogu:csv\"\nconst people = csv.parse(\"name;age;code;city\\nAna;30;007;Lisboa\\nBob;25.5;12;\\n\")?\nprint(people[0])\nprint(people[1].age, people[1].city)\nprint(csv.stringify([{ name: \"Ana\", note: \"says \\\"hi\\\", ok\" }, { name: \"Bob\", age: 3 }]))\ncsv.write(\"out.csv\", people, { columns: [\"name\", \"age\"] })?\nprint(csv.read(\"out.csv\")?)",
    "output": "{age: 30, city: Lisboa, code: 007, name: Ana}\n25.5 nil\nname,note,age\nAna,\"says \"\"hi\"\", ok\",\nBob,,3\n\n[{age: 30, name: Ana}, {age: 25.5, name: Bob}]",
    "outputTitle": "output"
   }
  ]
 },
 "mod-excel": {
  "id": "mod-excel",
  "group": "Data formats",
  "title": "fogu:excel",
  "import": "import excel from \"fogu:excel\"",
  "intro": "Reads <code>.xlsx .xlsm .xls .xlsb .ods</code>; writes <code>.xlsx</code> (bold, frozen header row, column widths fitted). Dates become ISO text.",
  "blocks": [
   {
    "api": [
     [
      "excel.read(path, { sheet, header = true })",
      "list · map · error",
      "The first sheet (or <code>sheet</code>: name or index) as rows; <code>sheet: \"*\"</code> → <code>{ name: rows }</code>."
     ],
     [
      "excel.sheets(path)",
      "list · error",
      "Sheet names."
     ],
     [
      "excel.write(path, rows | { Sheet: rows }, { header = true, columns })",
      "nil · error",
      "One sheet per map key, in the alphabetical order of the keys (the first sheet is the first key); the parent folders are created. NaN, ±inf and buffers are an error value; an int beyond 2^53 is written as text (an Excel number is a double)."
     ]
    ],
    "example": "import excel from \"fogu:excel\"\nconst products = [\n    { id: 1, name: \"Café\", price: 4.5, stock: true },\n    { id: 2, name: \"Pão\", price: 0.8, stock: false },\n]\nexcel.write(\"shop.xlsx\", { Products: products, Notes: [[\"checked\", true]] })?\nprint(excel.sheets(\"shop.xlsx\")?)\nprint(excel.read(\"shop.xlsx\", { sheet: \"Products\" })?)\nprint(excel.read(\"shop.xlsx\", { sheet: \"Notes\", header: false })?)",
    "output": "[Notes, Products]\n[{id: 1, name: Café, price: 4.5, stock: true}, {id: 2, name: Pão, price: 0.8, stock: false}]\n[[checked, true]]",
    "outputTitle": "output"
   }
  ]
 },
 "mod-yaml": {
  "id": "mod-yaml",
  "group": "Data formats",
  "title": "fogu:yaml",
  "import": "import yaml from \"fogu:yaml\"",
  "intro": null,
  "blocks": [
   {
    "api": [
     [
      "yaml.parse(text)",
      "value · error",
      ""
     ],
     [
      "yaml.parseAll(text)",
      "list · error",
      "Every document of a <code>---</code> stream."
     ],
     [
      "yaml.stringify(value)",
      "str",
      ""
     ],
     [
      "yaml.read(path) · yaml.write(path, value)",
      "value · nil",
      ""
     ]
    ],
    "example": "import yaml from \"fogu:yaml\"\nconst cfg = yaml.parse(\"server:\\n  host: 0.0.0.0\\n  ports: [80, 443]\\ndebug: false\\n\")?\nprint(cfg.server.ports, cfg.debug)\nprint(yaml.stringify({ app: \"fogu\", tags: [\"web\", \"cli\"] }))",
    "output": "[80, 443] false\napp: fogu\ntags:\n- web\n- cli",
    "outputTitle": "output"
   }
  ]
 },
 "mod-toml": {
  "id": "mod-toml",
  "group": "Data formats",
  "title": "fogu:toml",
  "import": "import toml from \"fogu:toml\"",
  "intro": "Dates become text. TOML has no null: <code>nil</code> values are left out when writing; the top level must be a map.",
  "blocks": [
   {
    "api": [
     [
      "toml.parse(text)",
      "map · error",
      ""
     ],
     [
      "toml.stringify(map)",
      "str",
      ""
     ],
     [
      "toml.read(path) · toml.write(path, map)",
      "map · nil",
      ""
     ]
    ],
    "example": "import toml from \"fogu:toml\"\nconst t = toml.parse(\"title = \\\"app\\\"\\n[db]\\nurl = \\\"sqlite://x.db\\\"\\npool = 5\\n[[users]]\\nname = \\\"ana\\\"\\n\")?\nprint(t.title, t.db.pool, t.users[0].name)\nprint(toml.stringify({ name: \"fogu\", version: 5, server: { port: 8080 } }))",
    "output": "app 5 ana\nname = \"fogu\"\nversion = 5\n\n[server]\nport = 8080",
    "outputTitle": "output"
   }
  ]
 },
 "mod-xml": {
  "id": "mod-xml",
  "group": "Data formats",
  "title": "fogu:xml",
  "import": "import xml from \"fogu:xml\"",
  "intro": "An element is <code>{ name, attrs, children, text }</code>; <code>children</code> holds elements (maps) and text (str); <code>text</code> joins the element's own text.",
  "blocks": [
   {
    "api": [
     [
      "xml.parse(text, { whitespace })",
      "map · error",
      "The root element."
     ],
     [
      "xml.stringify(element, { pretty = true, declaration = true })",
      "str",
      ""
     ],
     [
      "xml.read(path) · xml.write(path, element, options?)",
      "map · nil",
      ""
     ]
    ],
    "example": "import xml from \"fogu:xml\"\nconst feed = xml.parse(\"<feed lang=\\\"pt\\\"><item id=\\\"1\\\">Olá &amp; adeus</item><item id=\\\"2\\\"/></feed>\")?\nprint(feed.name, feed.attrs.lang, feed.children.map((c) => c.attrs.id), feed.children[0].text)\nprint(xml.stringify({ name: \"note\", attrs: { to: \"Ana\" }, children: [{ name: \"body\", text: \"1 < 2\" }] }))",
    "output": "feed pt [1, 2] Olá & adeus\n<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<note to=\"Ana\">\n  <body>1 &lt; 2</body>\n</note>",
    "outputTitle": "output"
   }
  ]
 },
 "mod-json5": {
  "id": "mod-json5",
  "group": "Data formats",
  "title": "fogu:json5",
  "import": "import json5 from \"fogu:json5\"",
  "intro": "<a href=\"https://json5.org\">JSON5</a>, JSON for humans: <code>//</code> and <code>/* */</code> comments, trailing commas, unquoted keys, single-quoted and multi-line strings (<code>\\</code> at the end of a line), hex numbers, <code>.5</code> / <code>5.</code> / <code>+1</code>, <code>Infinity</code> and <code>NaN</code>. Invalid input is an error value whose message has the <code>line:column</code>. Map keys are written sorted.",
  "blocks": [
   {
    "api": [
     [
      "json5.parse(text)",
      "value · error",
      "JSON5 (or plain JSON) → maps, lists, str, int, float, bool, nil."
     ],
     [
      "json5.stringify(value, indent?)",
      "str",
      "JSON5: identifier keys unquoted, <code>NaN</code>/<code>Infinity</code> kept; <code>indent</code> is a number of spaces or a string (compact without it)."
     ],
     [
      "json5.read(path) · json5.write(path, value, indent = 2)",
      "value · nil",
      "The same, from/to a file."
     ]
    ],
    "example": "import json5 from \"fogu:json5\"\nconst cfg = json5.parse(\"{\\n  // the server\\n  host: 'localhost',\\n  port: 0x1F90,\\n  tags: ['web', 'api',],\\n}\")?\nprint(cfg.host, cfg.port, cfg.tags)\nprint(json5.stringify({ name: \"fogu\", \"dash-key\": 1, ratio: 0.5 }))\nconst _, err = json5.parse(\"{ a: 1,\\n  b: }\")\nprint(err.message)",
    "output": "localhost 8080 [web, api]\n{\"dash-key\":1,name:\"fogu\",ratio:0.5}\njson5.parse: line 2:6: unexpected character '}'",
    "outputTitle": "output"
   }
  ]
 },
 "mod-markdown": {
  "id": "mod-markdown",
  "group": "Data formats",
  "title": "fogu:markdown",
  "import": "import markdown from \"fogu:markdown\"",
  "intro": "CommonMark plus the GitHub extensions (tables, strikethrough, task lists, footnotes, <code>&gt; [!NOTE]</code> alerts), with pulldown-cmark. Front matter (<code>---</code> YAML or <code>+++</code> TOML on the first line) is skipped by every function; <code>frontmatter</code> returns it.",
  "blocks": [
   {
    "api": [
     [
      "markdown.toHtml(text, { gfm = true, sanitize = false, headingIds = false, smart = false })",
      "str",
      "HTML. <code>sanitize</code> escapes raw HTML and turns <code>javascript:</code>/<code>vbscript:</code>/<code>file:</code>/non-image <code>data:</code> links into <code>#</code> (for untrusted text); <code>headingIds</code> gives headings their slug as <code>id</code>; <code>smart</code>: curly quotes and dashes."
     ],
     [
      "markdown.toText(text)",
      "str",
      "Plain text: no markup, blocks separated by blank lines, list items with <code>- </code> / <code>1. </code>, table cells joined by <code> | </code>."
     ],
     [
      "markdown.parse(text)",
      "list",
      "The block nodes as maps <code>{ type, … }</code>: <code>heading</code> (level, id), <code>paragraph</code>, <code>list</code> (ordered, start) of <code>item</code> (checked), <code>codeBlock</code> (lang, text), <code>blockquote</code> (kind), <code>table</code> (align) of <code>row</code> (header) of <code>cell</code>, <code>html</code>, <code>rule</code>, <code>footnote</code> (label); inline: <code>text</code>, <code>code</code>, <code>emphasis</code>, <code>strong</code>, <code>strikethrough</code>, <code>link</code> (url, title), <code>image</code> (url, title, alt), <code>footnoteRef</code>, <code>break</code>. Containers have <code>children</code>."
     ],
     [
      "markdown.headings(text)",
      "list",
      "<code>{ level, text, id }</code> for every heading; <code>id</code> is a unique GitHub-style slug."
     ],
     [
      "markdown.toc(text, { minLevel = 1, maxLevel = 6 })",
      "str",
      "A table of contents: a nested Markdown list of links to the headings."
     ],
     [
      "markdown.slug(text)",
      "str",
      "GitHub-style anchor: <code>\"Hello, World!\"</code> → <code>hello-world</code>."
     ],
     [
      "markdown.frontmatter(text)",
      "tuple · error",
      "<code>[meta, body]</code>; <code>meta</code> is <code>{}</code> without front matter. Invalid YAML/TOML is an error value."
     ]
    ],
    "example": "import markdown from \"fogu:markdown\"\nconst src = \"---\\ntitle: Notes\\n---\\n# Intro\\n\\nSome *text* and a [link](https://fogu.dev).\\n\\n## Tasks\\n\\n- [x] parse\\n- [ ] render\\n\"\nconst meta, body = markdown.frontmatter(src)?\nprint(meta.title)\nprint(markdown.toHtml(body, { headingIds: true }))\nprint(markdown.toc(src))\nprint(markdown.toText(src))\nprint(markdown.parse(\"Hi **there**\")[0])",
    "output": "Notes\n<h1 id=\"intro\">Intro</h1>\n<p>Some <em>text</em> and a <a href=\"https://fogu.dev\">link</a>.</p>\n<h2 id=\"tasks\">Tasks</h2>\n<ul>\n<li><input disabled=\"\" type=\"checkbox\" checked=\"\"/>\nparse</li>\n<li><input disabled=\"\" type=\"checkbox\"/>\nrender</li>\n</ul>\n\n- [Intro](#intro)\n  - [Tasks](#tasks)\nIntro\n\nSome text and a link.\n\nTasks\n\n- [x] parse\n- [ ] render\n{children: [{text: Hi , type: text}, {children: [{text: there, type: text}], type: strong}], type: paragraph}",
    "outputTitle": "output"
   }
  ]
 },
 "mod-kv": {
  "id": "mod-kv",
  "group": "Storage",
  "title": "fogu:kv",
  "import": "import kv from \"fogu:kv\"",
  "intro": "An embedded key-value store in a single file (redb, ACID). Values are nil, bools, numbers, strs, buffers, durations, lists and maps (stored as JSON); they read back with their type.",
  "blocks": [
   {
    "api": [
     [
      "kv.open(path)",
      "Store · error",
      "Creates the file if needed."
     ],
     [
      "store.set(key, value) · store.get(key)",
      "nil · value",
      "<code>get</code> → nil when missing."
     ],
     [
      "store.has(key) · store.delete(key)",
      "bool",
      "<code>delete</code>: whether the key existed."
     ],
     [
      "store.keys() · store.len() · store.clear()",
      "list · int · nil",
      ""
     ],
     [
      "store.path · store.close()",
      "str · nil",
      ""
     ]
    ],
    "example": "import kv from \"fogu:kv\"\nconst db = kv.open(\"app.db\")?\ndb.set(\"user:1\", { name: \"Ana\", roles: [\"admin\"] })\ndb.set(\"visits\", 41)\ndb.set(\"visits\", db.get(\"visits\") + 1)\nprint(db.get(\"user:1\").name, db.get(\"visits\"), db.has(\"nope\"), db.keys(), db.len())\ndb.close()",
    "output": "Ana 42 false [user:1, visits] 2",
    "outputTitle": "output"
   }
  ]
 },
 "mod-sql": {
  "id": "mod-sql",
  "group": "Storage",
  "title": "fogu:sql",
  "import": "import sql from \"fogu:sql\"",
  "intro": "SQLite, PostgreSQL and MySQL/MariaDB by URL: <code>sqlite://app.db</code>, <code>sqlite::memory:</code>, <code>postgres://user:pass@host/db</code>, <code>mysql://user:pass@host/db</code>. Parameters: <code>?</code> (SQLite/MySQL) or <code>$1</code> (PostgreSQL).",
  "blocks": [
   {
    "api": [
     [
      "sql.open(url, { pool, connectTimeout = 10s })",
      "Database · error",
      "<code>pool</code>: up to that many connections, so statements of different tasks run at the same time — 10 for a PostgreSQL/MySQL server, 1 for SQLite (one writer; an in-memory database is always one). A <code>BEGIN</code> given to <code>run</code>/<code>exec</code> opens the task's transaction like <code>begin()</code> (the task keeps one connection until <code>COMMIT</code>/<code>ROLLBACK</code>), and a session <code>SET</code>/<code>RESET</code> outside a transaction reaches every connection. A server that cannot be reached is an error at once (<code>cannot reach the database server at host:port</code>); an unknown option stops the program."
     ],
     [
      "PostgreSQL types",
      "",
      "Parameters are sent as the type the server expects for each <code>$n</code>: a str fits a <code>uuid</code>, <code>date</code>, <code>timestamptz</code>, <code>numeric</code>, <code>inet</code>, enum or <code>text</code> column, a map or list a <code>json</code>/<code>jsonb</code> one, a list a <code>text[]</code>/<code>int[]</code> one, nil any. Results: <code>json</code>/<code>jsonb</code> → map or list; arrays → lists; <code>uuid</code>, <code>inet</code> → str; <code>date</code>, <code>timestamp</code>, <code>timestamptz</code> (UTC, <code>…Z</code>), <code>time</code>, <code>interval</code> → ISO 8601 str; <code>numeric</code> → exact str (<code>\"12.500\"</code>); <code>money</code> → int (minor units)."
     ],
     [
      "db.run(sql, params?)",
      "int · error",
      "One statement with parameters; returns the affected rows (alias <code>execute</code>)."
     ],
     [
      "db.query(sql, params?)",
      "list · error",
      "Rows as maps."
     ],
     [
      "db.one(sql, params?)",
      "map · nil · error",
      "The first row."
     ],
     [
      "db.exec(sql)",
      "nil · error",
      "Raw SQL without parameters — may hold several statements (migrations)."
     ],
     [
      "db.begin() · db.commit() · db.rollback()",
      "nil · error",
      "Transactions. A transaction belongs to the task that began it, on a connection of its own: its statements run there, while the statements of other tasks use the rest of the pool (with <code>pool: 1</code> they wait for its commit or rollback). Each task may have one open; <code>db.run(\"BEGIN\")</code> … <code>db.run(\"COMMIT\")</code> does the same."
     ],
     [
      "db.driver · db.url · db.pool · db.inTransaction · db.close()",
      "",
      "<code>inTransaction</code>: whether the calling task has one open."
     ]
    ],
    "example": "import sql from \"fogu:sql\"\nconst db = sql.open(\"sqlite::memory:\")?\ndb.exec(\"CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT, age INT)\")?\nconst n = db.run(\"INSERT INTO users (name, age) VALUES (?, ?)\", [\"Ana\", 30])?\ndb.run(\"INSERT INTO users (name, age) VALUES (?, ?)\", [\"Bob\", 25])?\nprint(\"inserted:\", n)\nprint(db.query(\"SELECT * FROM users WHERE age > ? ORDER BY name\", [20])?)\nprint(db.one(\"SELECT COUNT(*) AS n FROM users\")?.n, db.driver)\nconst _, err = db.query(\"SELECT * FROM nope\")\nprint(err != nil)",
    "output": "inserted: 1\n[{age: 30, id: 1, name: Ana}, {age: 25, id: 2, name: Bob}]\n2 sqlite\ntrue",
    "outputTitle": "output"
   }
  ]
 },
 "mod-orm": {
  "id": "mod-orm",
  "group": "Storage",
  "title": "fogu:orm",
  "import": "import { create_client } from \"fogu:orm\"",
  "intro": "A Prisma-style ORM for SQLite, PostgreSQL and MySQL. Models are described in a map; <code>migrate: \"auto\"</code> creates tables (with foreign keys) and adds new columns. Each model is reached as <code>db.&lt;model in camelCase&gt;</code>. Relations load with one query per level. A query waits cooperatively: other tasks (HTTP requests, timers) go on meanwhile, and may call the same models.",
  "blocks": [
   {
    "h3": "Client and schema",
    "api": [
     [
      "create_client({ schema, migrate, log, pool })",
      "Client · error",
      "<code>schema: { provider, url, models }</code>; <code>log: true</code> prints every SQL statement; <code>pool</code>: connections, as in <code>sql.open</code> (10 for a server, 1 for SQLite)."
     ],
     [
      "field: { type, primary, autoincrement, required, unique, defaultValue }",
      "",
      "Types <code>Int BigInt String Bool Float DateTime Json</code>; defaults <code>\"now\"</code>, <code>\"uuid\"</code> or a value."
     ],
     [
      "relation: { model, kind, foreignKey, references }",
      "",
      "<code>one-to-many</code>, <code>many-to-one</code>, <code>one-to-one</code>."
     ],
     [
      "db.query(sql, params?) · db.execute(sql, params?)",
      "list · int",
      "Raw SQL."
     ],
     [
      "db.begin() · db.commit() · db.rollback() · db.migrate() · db.disconnect()",
      "",
      "A transaction is the calling task's, on its own connection; <code>createMany</code> runs in one (or in a savepoint of the open one)."
     ]
    ]
   },
   {
    "h3": "Model methods",
    "text": "<code>where</code>: <code>{ field: value }</code>, <code>{ field: { equals, not, in, notIn, lt, lte, gt, gte, contains, startsWith, endsWith, mode: \"insensitive\" } }</code>, <code>AND</code>/<code>OR</code>/<code>NOT</code>, and <code>nil</code> for IS NULL. <code>orderBy</code>: <code>{ field: \"asc\" | \"desc\" }</code> or a list of them.",
    "api": [
     [
      "create({ data, include, select })",
      "map",
      "Missing required fields stop the program; a duplicate is an error value."
     ],
     [
      "createMany({ data: [...] })",
      "{ count }",
      ""
     ],
     [
      "findMany({ where, select, include, orderBy, take, skip })",
      "list",
      ""
     ],
     [
      "findFirst(opts) · findUnique(opts)",
      "map · nil",
      ""
     ],
     [
      "update({ where, data })",
      "map · error",
      "<code>data</code> values may be <code>{ increment, decrement, multiply, divide, set }</code>."
     ],
     [
      "updateMany({ where, data }) · deleteMany({ where })",
      "{ count }",
      ""
     ],
     [
      "upsert({ where, create, update })",
      "map",
      ""
     ],
     [
      "delete({ where })",
      "map · error",
      "The deleted record."
     ],
     [
      "count({ where })",
      "int",
      ""
     ]
    ],
    "example": "import { create_client } from \"fogu:orm\"\n\nconst db = create_client({\n    schema: {\n        provider: \"sqlite\",\n        url: \"sqlite::memory:\",\n        models: {\n            User: {\n                fields: {\n                    id:    { type: \"Int\", primary: true, autoincrement: true },\n                    email: { type: \"String\", required: true, unique: true },\n                    role:  { type: \"String\", defaultValue: \"user\" },\n                },\n                relations: { posts: { model: \"Post\", kind: \"one-to-many\", foreignKey: \"authorId\" } }\n            },\n            Post: {\n                fields: {\n                    id:       { type: \"Int\", primary: true, autoincrement: true },\n                    title:    { type: \"String\", required: true },\n                    authorId: { type: \"Int\", required: true },\n                },\n                relations: { author: { model: \"User\", kind: \"many-to-one\", foreignKey: \"authorId\" } }\n            }\n        }\n    },\n    migrate: \"auto\",\n})?\n\nconst ana = db.user.create({ data: { email: \"ana@x.com\" } })?\ndb.post.createMany({ data: [{ title: \"Hello\", authorId: ana.id }, { title: \"Fogu\", authorId: ana.id }] })?\nprint(ana)\nconst users = db.user.findMany({ include: { posts: { select: { title: true } } } })?\nprint(users[0].posts)\nprint(db.post.findFirst({ where: { title: { startsWith: \"Fo\" } }, include: { author: true } })?.author.email)\nprint(db.user.update({ where: { id: ana.id }, data: { role: \"admin\" } })?.role, db.post.count()?)",
    "output": "{email: ana@x.com, id: 1, role: user}\n[{title: Hello}, {title: Fogu}]\nana@x.com\nadmin 2",
    "outputTitle": "output"
   }
  ]
 },
 "mod-surrealkv": {
  "id": "mod-surrealkv",
  "group": "Storage",
  "title": "fogu:surrealkv",
  "import": "import surrealkv from \"fogu:surrealkv\"",
  "intro": "SurrealKV: an embedded, versioned LSM key-value store in a folder, with MVCC transactions (snapshot isolation, write conflicts as error values), the history of every key, checkpoints and encryption at rest (AES-256-GCM). Keys are strings, values any Fogu value (stored as JSON); times are ms since the epoch, like <code>time.now()</code>. Stores left open are flushed when the program exits.",
  "blocks": [
   {
    "api": [
     [
      "surrealkv.open(dir, { versions, retention, sync, key, keyFile, vlog })",
      "SurrealKV · error",
      "<code>versions</code> keeps every version (for <code>retention</code>, a duration; 0 = forever); <code>sync</code> waits for fsync on each commit; <code>key</code> (64 hex digits) or <code>keyFile</code> encrypt the store. A folder already open is an error."
     ],
     [
      "db.get(key) · db.has(key) · db.set(key, value, { at })",
      "value · nil · bool",
      "<code>at</code> writes a version for a past time (versioned stores)."
     ],
     [
      "db.delete(key) · db.purge(key) · db.deleteRange(start, end) · db.deletePrefix(prefix)",
      "nil · error",
      "In a versioned store <code>delete</code> leaves a tombstone in the history; <code>purge</code> erases every version."
     ],
     [
      "db.scan({ prefix, start, end, limit, reverse, keys })",
      "list",
      "<code>[{ key, value }]</code> in key order (<code>end</code> excluded); <code>keys: true</code> → only the keys."
     ],
     [
      "db.keys(prefix?) · db.count(prefix?)",
      "list · int",
      ""
     ],
     [
      "db.getAt(key, at) · db.history(key, { limit, deleted })",
      "value · list",
      "Versioned stores. <code>history</code> → <code>[{ value, at, deleted }]</code>, newest first."
     ],
     [
      "db.batch({ set: { key: value }, delete: [keys] })",
      "nil · error",
      "One atomic commit."
     ],
     [
      "db.begin({ readOnly }) → tx · tx.get/set/delete/scan/keys/count/getAt/history · tx.commit() · tx.rollback()",
      "Txn",
      "Reads see a snapshot plus the transaction's own writes; <code>commit</code> → error value on a write conflict."
     ],
     [
      "db.checkpoint(dir) · db.restore(dir) · db.flush() · db.path · db.closed · db.close()",
      "",
      ""
     ]
    ],
    "example": "import surrealkv from \"fogu:surrealkv\"\nconst db = surrealkv.open(\"shop.db\", { versions: true })?\ndb.set(\"user:1\", { name: \"Ana\" })?\ndb.set(\"user:2\", { name: \"Bia\" })?\nprint(db.scan({ prefix: \"user:\" }))\ndb.set(\"price\", 10, { at: 1000 })?\ndb.set(\"price\", 12, { at: 2000 })?\nprint(db.getAt(\"price\", 1500), db.get(\"price\"), db.history(\"price\").len())\n\nconst t1 = db.begin()\nconst t2 = db.begin()\nt1.set(\"stock\", 5)\nt2.set(\"stock\", 7)\nt1.commit()?\nconst _, err = t2.commit()\nprint(err != nil, db.get(\"stock\"))\ndb.close()",
    "output": "[{key: user:1, value: {name: Ana}}, {key: user:2, value: {name: Bia}}]\n10 12 2\ntrue 5",
    "outputTitle": "output"
   }
  ]
 },
 "mod-redis": {
  "id": "mod-redis",
  "group": "Storage",
  "title": "fogu:redis",
  "import": "import redis from \"fogu:redis\"",
  "intro": "Redis, Valkey and KeyDB. <strong>Every Redis command is a method</strong> (<code>r.lpush(…)</code>, <code>r.xadd(…)</code>) or goes through <code>r.command(\"CMD\", …)</code>; maps become <code>field value</code> pairs. Redis errors (<code>WRONGTYPE</code>, <code>NOAUTH</code>) are error values.",
  "blocks": [
   {
    "api": [
     [
      "redis.connect(url | { host, port, username, password, db, tls, timeout, name })",
      "Redis · error",
      "<code>redis://[user:pass@]host[:port][/db]</code>, <code>rediss://</code> for TLS, default <code>$REDIS_URL</code>."
     ],
     [
      "r.set(key, value, { ex, px, exat, nx, xx, keepTtl, get })",
      "bool · value",
      "<code>false</code> when <code>nx</code>/<code>xx</code> prevented it."
     ],
     [
      "r.get(key) · r.del(keys) · r.incr(key) · r.expire(key, s) · r.ttl(key)",
      "",
      ""
     ],
     [
      "r.hset(key, map) · r.hget(key, f) · r.hgetall(key)",
      "int · str · map",
      ""
     ],
     [
      "r.zrange(key, start, stop, { withScores, rev, byScore })",
      "list",
      "With scores: <code>[{ member, score }]</code>."
     ],
     [
      "r.setJson(key, value, opts?) · r.getJson(key)",
      "bool · value",
      "JSON values."
     ],
     [
      "r.pipeline([[cmd, …args], …])",
      "list",
      "One round trip; a failed command is an error value in its place."
     ],
     [
      "r.transaction([...])",
      "list · error",
      "<code>MULTI … EXEC</code>."
     ],
     [
      "r.subscribe(...channels) · r.psubscribe(...patterns)",
      "Subscription",
      "Its own connection: <code>next(timeout?)</code> → <code>{ channel, message, pattern? }</code>, <code>tryNext()</code>, <code>close()</code>."
     ],
     [
      "r.publish(channel, message)",
      "int",
      "Receivers."
     ],
     [
      "r.close()",
      "nil",
      ""
     ]
    ],
    "example": "import redis from \"fogu:redis\"\nconst r = redis.connect(\"redis://127.0.0.1:6379/3\")?\nprint(r.set(\"name\", \"Ana\", { ex: 60 })?, r.get(\"name\")?, r.ttl(\"name\")?)\nprint(r.set(\"name\", \"x\", { nx: true })?)              // exists: not set\nr.hset(\"user:1\", { name: \"Ana\", age: 30 })?\nprint(r.hgetall(\"user:1\")?)\nr.zadd(\"rank\", [10, \"ana\", 25, \"bob\"])?\nprint(r.zrange(\"rank\", 0, -1, { withScores: true, rev: true })?)\nprint(r.pipeline([[\"INCR\", \"n\"], [\"INCR\", \"n\"], [\"GET\", \"n\"]])?)\nconst sub = r.subscribe(\"news\")?\nr.publish(\"news\", \"hello\")?\nprint(sub.next(1s)?)",
    "output": "true Ana 60\nfalse\n{age: 30, name: Ana}\n[{member: bob, score: 25.0}, {member: ana, score: 10.0}]\n[1, 2, 2]\n{channel: news, message: hello}",
    "outputTitle": "output (with a Redis server)"
   }
  ]
 },
 "mod-s3": {
  "id": "mod-s3",
  "group": "Storage",
  "title": "fogu:s3",
  "import": "import s3 from \"fogu:s3\"",
  "intro": "AWS S3 and compatible storage (MinIO, Cloudflare R2, Backblaze B2, DigitalOcean Spaces, Wasabi) with AWS Signature V4. Credentials default to <code>$AWS_ACCESS_KEY_ID</code>, <code>$AWS_SECRET_ACCESS_KEY</code>, <code>$AWS_REGION</code>, <code>$AWS_ENDPOINT_URL</code>.",
  "blocks": [
   {
    "text": "Every method also takes <code>{ bucket }</code> in its options.",
    "api": [
     [
      "s3.connect({ endpoint, region, accessKey, secretKey, sessionToken, bucket, pathStyle, timeout })",
      "S3",
      "Path-style URLs when an <code>endpoint</code> is given."
     ],
     [
      "store.put(key, body, { contentType, metadata, cacheControl, acl })",
      "{ etag } · error",
      "<code>body</code>: str, a buffer or list of bytes (stored as those bytes), or any other value (JSON)."
     ],
     [
      "store.upload(path, key?, { partSize = 16mb, … })",
      "{ etag, parts? } · error",
      "A local file. Bigger than <code>partSize</code> (at least 5mb), it goes as a multipart upload, one part in memory at a time; a failure aborts the upload."
     ],
     [
      "store.get(key, { range }) · store.getBytes(key, { range }) · store.download(key, path, { range })",
      "str · buffer · nil",
      "<code>range</code>: <code>[start, end]</code> (inclusive), <code>[start]</code>, <code>[-lastBytes]</code> or <code>\"bytes=…\"</code>. <code>download</code> writes the body to the file as it arrives."
     ],
     [
      "store.createMultipartUpload(key, opts) · uploadPart(key, uploadId, n, body) · completeMultipartUpload(key, uploadId, parts) · abortMultipartUpload(key, uploadId)",
      "str · { partNumber, etag } · { etag }",
      "Multipart uploads step by step: a resumable upload keeps the parts done; a browser can PUT each part to <code>presign(key, { method: \"PUT\", uploadId, partNumber })</code>."
     ],
     [
      "store.head(key) · store.exists(key)",
      "map · nil · bool",
      "<code>{ size, etag, contentType, lastModified, metadata }</code>."
     ],
     [
      "store.list(prefix?, { delimiter, max })",
      "list",
      "<code>{ key, size, etag, lastModified }</code>; folders <code>{ key, dir: true }</code>."
     ],
     [
      "store.copy(from, to, { fromBucket }) · store.delete(key | keys)",
      "",
      ""
     ],
     [
      "store.presign(key, { method = \"GET\", expires = 1h, contentType, uploadId, partNumber })",
      "str",
      "A temporary URL that needs no credentials. With <code>contentType</code> the type is signed: a PUT must send exactly it."
     ],
     [
      "store.presignPost(key | { keyPrefix }, { expires = 1h, maxSize, minSize, contentType, contentTypePrefix })",
      "{ url, fields }",
      "A browser form upload (POST policy): S3 itself refuses a file over <code>maxSize</code>, of another type or under another key. Post the <code>fields</code>, then <code>file</code>."
     ],
     [
      "store.url(key) · store.withBucket(name)",
      "str · S3",
      ""
     ],
     [
      "store.createBucket(name?) · store.deleteBucket(name?) · store.listBuckets()",
      "",
      ""
     ]
    ],
    "example": "import s3 from \"fogu:s3\"\nconst store = s3.connect({ endpoint: \"http://127.0.0.1:9000\", accessKey: \"fogu\", secretKey: \"secret\", bucket: \"docs\" })?\nstore.put(\"notes/hello.txt\", \"Olá, S3!\", { metadata: { author: \"ana\" } })?\nprint(store.get(\"notes/hello.txt\")?)\nprint(store.head(\"notes/hello.txt\")?.metadata, store.exists(\"nope\")?)\nprint(store.list(\"notes/\")?.map((o) => o.key))\nprint(store.presign(\"notes/hello.txt\", { expires: 15m }).contains(\"X-Amz-Signature=\"))",
    "output": "Olá, S3!\n{author: ana}\nfalse\n[notes/hello.txt]\ntrue",
    "outputTitle": "output (with an S3 server)"
   }
  ]
 },
 "mod-scylla": {
  "id": "mod-scylla",
  "group": "Storage",
  "title": "fogu:scylla",
  "import": "import scylla from \"fogu:scylla\"",
  "intro": "The ScyllaDB client: one module, <code>fogu:scylla</code>, that connects to a ScyllaDB cluster (and to anything that speaks CQL, such as Apache Cassandra) — a client only, not a database. Statements with parameters are prepared once and cached; parameters are converted to the column types (collections, UDTs, uuid, timestamp…). Connecting, preparing and every statement run off the interpreter thread: other tasks go on meanwhile.",
  "blocks": [
   {
    "api": [
     [
      "scylla.connect(\"host:port\" | { hosts, keyspace, user, password, singleNode, addressMap })",
      "Scylla · error",
      "<code>addressMap</code> translates addresses of nodes behind Docker/NAT."
     ],
     [
      "db.execute(cql, params?)",
      "nil · error",
      ""
     ],
     [
      "db.query(cql, params?)",
      "list · error",
      "Rows as maps."
     ],
     [
      "db.one(cql, params?)",
      "map · nil · error",
      ""
     ],
     [
      "db.use(keyspace) · db.close()",
      "",
      ""
     ]
    ],
    "example": "import scylla from \"fogu:scylla\"\nconst db = scylla.connect({ hosts: [\"127.0.0.1:9042\"] })?\ndb.execute(\"CREATE KEYSPACE IF NOT EXISTS shop WITH replication = {'class': 'SimpleStrategy', 'replication_factor': 1}\")?\ndb.use(\"shop\")?\ndb.execute(\"CREATE TABLE IF NOT EXISTS users (id int PRIMARY KEY, name text, tags set<text>)\")?\ndb.execute(\"INSERT INTO users (id, name, tags) VALUES (?, ?, ?)\", [1, \"Ana\", [\"admin\"]])?\nprint(db.one(\"SELECT * FROM users WHERE id = ?\", [1])?)",
    "output": "{id: 1, name: Ana, tags: [admin]}",
    "outputTitle": "output (with a ScyllaDB server)"
   }
  ]
 },
 "mod-surrealdb": {
  "id": "mod-surrealdb",
  "group": "Storage",
  "title": "fogu:surrealdb",
  "import": "import surrealdb from \"fogu:surrealdb\"",
  "intro": "A SurrealDB client written on the runtime's networking (no SurrealDB crate): its JSON-RPC protocol over WebSocket (<code>ws://</code>, <code>wss://</code>: a session, live queries) or HTTP (<code>http://</code>, <code>https://</code>: <code>POST /rpc</code>, the session kept by the client). Tested with SurrealDB 3.3. Record ids are strings (<code>\"person:ana\"</code>); dates come back as ISO strings.",
  "blocks": [
   {
    "api": [
     [
      "surrealdb.connect(url?, { namespace, database, user, pass, auth, token, define, timeout = 10s })",
      "SurrealDB · error",
      "Default <code>$SURREAL_URL</code> or <code>ws://127.0.0.1:8000</code> (<code>/rpc</code> is added); also <code>$SURREAL_NS $SURREAL_DB $SURREAL_USER $SURREAL_PASS</code>. <code>user</code>/<code>pass</code> sign in as a root user; <code>auth</code> is passed to <code>signin</code> as it is (<code>{ ns, db, ac, … }</code> for other levels and record access). <code>define: true</code> creates the namespace and database if needed (SurrealDB 3)."
     ],
     [
      "db.query(sql, vars?) · db.queryRaw(sql, vars?)",
      "list · error",
      "One value per statement; a failed statement is an error value (<code>statement 2: …</code>). <code>queryRaw</code> keeps <code>{ status, result, time }</code>."
     ],
     [
      "db.select(thing) · create(thing, data?) · insert(table, data) · insertRelation(table, data) · update(thing, data?) · upsert(thing, data?) · merge(thing, data) · patch(thing, ops, diff?) · delete(thing)",
      "value · error",
      "<code>thing</code>: a table (<code>\"person\"</code>) or a record (<code>\"person:ana\"</code>)."
     ],
     [
      "db.relate(from, relation, to, data?) · db.run(fn, args?)",
      "value · error",
      "<code>run(\"fn::total\", [1, 2])</code> or a built-in (<code>\"string::uppercase\"</code>)."
     ],
     [
      "db.live(table, { diff }) → live · db.listen(id) · live.next(timeout?) · live.tryNext() · live.kill() · live.id · live.done",
      "Live",
      "WebSocket only. Events <code>{ action: CREATE | UPDATE | DELETE | KILLED, record, result }</code>, one at a time; <code>nil</code> after the timeout. <code>listen</code> follows a <code>LIVE SELECT</code> run with <code>query</code>."
     ],
     [
      "db.use(ns, db) · signin(params) · signup(params) · authenticate(token) · invalidate() · set(name, value) · unset(name)",
      "",
      "<code>signin</code>/<code>signup</code> return the token and use it from then on; <code>set</code> defines a <code>$name</code> session variable."
     ],
     [
      "db.info() · db.version() · db.ping() · db.close() · db.url · db.transport · db.namespace · db.database · db.token · db.closed",
      "",
      ""
     ]
    ],
    "example": "import surrealdb from \"fogu:surrealdb\"\nconst db = surrealdb.connect(\"ws://127.0.0.1:8000\", { namespace: \"shop\", database: \"main\", user: \"root\", pass: \"root\", define: true })?\ndb.create(\"person:ana\", { name: \"Ana\", age: 30 })?\ndb.insert(\"person\", [{ id: \"bia\", name: \"Bia\", age: 17 }, { id: \"caio\", name: \"Caio\", age: 41 }])?\nconst results = db.query(\"SELECT name FROM person WHERE age >= $min ORDER BY name; RETURN count(SELECT * FROM person)\", { min: 18 })?\nprint(results[0], results[1])\nconst live = db.live(\"person\")?\ndb.merge(\"person:bia\", { age: 18 })?\nconst ev = live.next(2s)?\nprint(ev.action, ev.record, ev.result.age)",
    "output": "[{name: Ana}, {name: Caio}] 3\nUPDATE person:bia 18",
    "outputTitle": "output (with a SurrealDB server)"
   }
  ]
 },
 "mod-etcd": {
  "id": "mod-etcd",
  "group": "Storage",
  "title": "fogu:etcd",
  "import": "import etcd from \"fogu:etcd\"",
  "intro": "etcd v3 over gRPC (the official protos, no code generation): keys, ranges by prefix, leases, transactions, watches and cluster status. Calls go to every endpoint in turn; with <code>user</code> the token is renewed when it expires.",
  "blocks": [
   {
    "api": [
     [
      "etcd.defaultEndpoints()",
      "list",
      "The endpoints <code>connect()</code> uses without arguments (<code>$ETCDCTL_ENDPOINTS</code> or <code>http://127.0.0.1:2379</code>)."
     ],
     [
      "etcd.connect(url? | { endpoints, user, password, tls, timeout = 15s, connectTimeout = 5s })",
      "Etcd · error",
      "Default <code>$ETCDCTL_ENDPOINTS</code> or <code>http://127.0.0.1:2379</code>; <code>user</code> may be <code>\"name:pass\"</code> (also <code>$ETCDCTL_USER</code>/<code>$ETCDCTL_PASSWORD</code>)."
     ],
     [
      "db.get(key, { prefix, rangeEnd, limit, revision, keysOnly, countOnly, serializable, sort, sortTarget })",
      "{ kvs, count, more, revision }",
      "<code>kvs</code>: <code>[{ key, value, version, createRevision, modRevision, lease }]</code>."
     ],
     [
      "db.put(key, value, { lease, prevKv, ignoreValue, ignoreLease }) · db.delete(key, { prefix, rangeEnd, prevKv })",
      "{ revision, prevKv } · { deleted, prevKvs }",
      ""
     ],
     [
      "db.grant(ttl) · db.revoke(id) · db.ttl(id) · db.keepAlive(id)",
      "{ id, ttl } · … · Stream",
      "<code>keepAlive</code> refreshes the lease until <code>close()</code>; <code>next(timeout?)</code> gives <code>{ id, ttl }</code>."
     ],
     [
      "db.txn({ compare: [{ key, op, field, value }], success: [ops], failure: [ops] })",
      "{ succeeded, responses, revision }",
      "<code>field</code>: <code>value version createRevision modRevision lease</code>; ops <code>{ type: put | get | delete, key, … }</code>."
     ],
     [
      "db.watch(key, { prefix, rangeEnd, prevKv, revision, progressNotify })",
      "Watch",
      "<code>w.next(timeout?)</code> → <code>{ type: put | delete, kv, prevKv }</code>, one event at a time · <code>w.close()</code>."
     ],
     [
      "db.status() · db.memberList() · db.compact(revision) · db.endpoints · db.close()",
      "",
      ""
     ]
    ],
    "example": "import etcd from \"fogu:etcd\"\nconst db = etcd.connect(\"http://127.0.0.1:2379\")?\ndb.put(\"/app/a\", \"1\")?\ndb.put(\"/app/b\", \"2\")?\nprint(db.get(\"/app/\", { prefix: true })?.count)\nconst w = db.watch(\"/app/\", { prefix: true })?\ndb.put(\"/app/a\", \"3\")?\nconst ev = w.next(2s)?\nprint(ev.type, ev.kv.key, ev.kv.value)\nw.close()\nprint(db.delete(\"/app/\", { prefix: true })?.deleted)",
    "output": "2\nput /app/a 3\n2",
    "outputTitle": "output (with an etcd server)"
   }
  ]
 },
 "mod-http": {
  "id": "mod-http",
  "group": "Web & network",
  "title": "fogu:http",
  "import": "import http from \"fogu:http\"",
  "intro": "An HTTP server — one handler for every request, or a map of routes, WebSocket callbacks and HTML pages — and an HTTP client. For middleware, folders of static files, uploads and SSE use <a class=\"underline\" href=\"#mod-web\">fogu:web</a>.",
  "blocks": [
   {
    "h3": "Client",
    "api": [
     [
      "http.get(url, opts?) · http.delete(url, opts?) · http.head(url, opts?)",
      "Response · error",
      "Network failures are error values; HTTP 4xx/5xx are normal responses (<code>res.ok</code> is false)."
     ],
     [
      "http.post(url, body?, opts?) · http.put(…) · http.patch(…)",
      "Response · error",
      "<code>body</code>: a str (text/plain), a map or list (JSON), bytes (octet-stream)."
     ],
     [
      "http.request({ method, url, ...opts })",
      "Response · error",
      ""
     ],
     [
      "opts: { headers, query, json, form, multipart | formData, protobuf, body, timeout, redirects = true, basicAuth: [user, pass], bearer, cookies, ca, insecure, cert, key }",
      "",
      "<code>cookies: { name: value }</code> goes in the <code>Cookie</code> header; <code>cert</code>/<code>key</code>: a client certificate for servers that ask for one (mTLS; PEM text or paths, the key PKCS#8). <code>ca</code>: a PEM certificate (or its path) trusted for HTTPS, e.g. a self-signed one; <code>insecure: true</code> accepts any certificate (development only). <code>form</code>: urlencoded fields. <code>multipart</code> (or <code>formData</code>): a map of fields — text values, <code>http.file(path)</code> (streamed from disk), <code>{ data, filename, type }</code> bytes, or a list (a repeated field). Map keys are sent in alphabetical order. <code>protobuf: { schema, message, value }</code>: the message encoded with a <a class=\"underline\" href=\"#mod-protobuf\">fogu:protobuf</a> schema (<code>application/x-protobuf</code>)."
     ],
     [
      "http.file(path, { filename, type })",
      "HttpFile · error",
      "A file to upload; the type comes from the extension."
     ],
     [
      "http.client({ baseUrl, cookies = true, headers, bearer, basicAuth, timeout, ca, insecure, cert, key, redirects })",
      "HttpClient",
      "A session: <code>get post put patch delete head request</code> as in <code>http</code>, paths relative to <code>baseUrl</code>, the options as defaults (<code>headers</code>, <code>query</code>, <code>cookies</code> merge key by key), one connection pool, and a cookie jar — the cookies servers set are kept per domain and path (with <code>Max-Age</code>, <code>Expires</code>, <code>Secure</code>) and sent back where they apply, also across the redirects it follows; credentials are not sent to another host. <code>c.cookies</code> (a map), <code>c.cookie(name)</code>, <code>c.setCookie(name, value, { url })</code>, <code>c.clearCookies()</code>; <code>cookies: false</code> keeps none, a map starts with those."
     ],
     [
      "http.download(url, path, opts?)",
      "int · error",
      "Streams the body to a file; returns the bytes written (non-2xx is an error)."
     ],
     [
      "http.stream(url, { method, body, headers, lines, … })",
      "HttpStream · error",
      "The response with its body read a piece at a time (a stream of <a href=\"#mod-fs\">fogu:fs</a>: <code>read readLine readAll readText pipe close</code>, <code>for chunk in s</code>), and <code>s.status · s.ok · s.headers · s.url</code>. Any status is a stream; a network failure is an error value. <code>lines: true</code>: <code>for</code> gives lines."
     ],
     [
      "res.status · res.ok · res.url · res.headers · res.body · res.version",
      "",
      "<code>headers</code>: the first value of each (lower case). <code>version</code>: <code>\"HTTP/2\"</code> when an HTTPS server agreed to it (offered by ALPN), else <code>\"HTTP/1.1\"</code>."
     ],
     [
      "res.json() · res.bytes() · res.protobuf(schema, message) · res.header(name) · res.cookies()",
      "",
      "<code>bytes()</code>: the body as a <a class=\"underline\" href=\"#values\">buffer</a>; <code>protobuf</code>: the body decoded as that message; <code>header</code> joins repeated values."
     ]
    ]
   },
   {
    "h3": "Server",
    "title": "server.fg",
    "api": [
     [
      "http.serve(port | \"ip:port\", fn(req), { tls: { cert, key }, quiet, reusePort, maxBody, maxHeaderBytes, headerTimeout, readTimeout, handlerTimeout, bodyToDisk, maxDiskBody, bodyDir }?)",
      "Server · error",
      "Returns the <code>Server</code>: <code>server.close()</code> stops new connections (requests in progress are answered), frees the port, and lets the program end when nothing else keeps it running; fields <code>port address closed</code>. <code>bodyToDisk: \"1mb\"</code>: a request body bigger than that is written to a temporary file as it arrives (memory stays at that size; a 200 MB upload kept the server at 26 MB), up to <code>maxDiskBody</code> (2 GB by default, 413 beyond it), in <code>bodyDir</code> (the system's temporary folder). Read it with <code>req.stream()</code>, <code>req.save(path)</code> or <code>req.form({ toDisk })</code>; <code>req.body</code> still works but reads the file into memory. The file goes with the request unless saved. <code>tls</code> serves HTTPS (see <a class=\"underline\" href=\"#mod-tls\">fogu:tls</a>). <code>reusePort: true</code> lets several servers share the port: one per <code>sync.Worker</code> serves on several cores (the kernel spreads the connections). On Linux a plain HTTP server runs on the interpreter's own thread, one <code>fg</code> task per connection. The handler returns a response (<code>http.text/json/html/bytes</code>), a str (text), a buffer (bytes, <code>application/octet-stream</code>), any other value (JSON), nil (404) or an <code>error</code> (logged; the client gets a 500). Limits (defaults): <code>maxBody</code> (10 MB, 413), <code>maxHeaderBytes</code> (64 KB for the request line and headers, 431), <code>headerTimeout</code> (30s to send the headers; also closes idle keep-alive connections), <code>readTimeout</code> (60s for the body, 408), <code>handlerTimeout</code> (60s for the program's answer, 504; <code>0</code> = none). The request path is made canonical once, before static files, middlewares and routes see it: decoded once (<code>+</code> stays <code>+</code>), repeated slashes collapsed, <code>.</code>/<code>..</code> resolved; an encoded <code>/</code> or <code>\\</code>, a raw <code>\\</code>, a control character or a <code>..</code> above the root is a 400. A Rust panic in a handler answers that request with a 500 and the server goes on. Several servers may run in one program. Requests are answered as soon as they arrive while the program is alive — waiting in <code>Fogu.signal.wait()</code>, <code>time.delay</code>, on a channel… — and each handler runs in its own task, so one that waits does not hold the others. The address is an int port (on 127.0.0.1) or <code>\"0.0.0.0:8080\"</code>, <code>\"[::1]:8080\"</code>, <code>\":8080\"</code>. <code>maxBody</code> (10 MB, 413 beyond it) and <code>maxHeaderBytes</code> are a number of <b>bytes</b> or a size written out: <code>\"512kb\"</code>, <code>\"10mb\"</code>, <code>\"1gb\"</code>."
     ],
     [
      "req.method · req.path · req.query · req.headers · req.body · req.version",
      "",
      "<code>query</code> is the raw query string. <code>version</code>: <code>\"HTTP/2\"</code> or <code>\"HTTP/1.1\"</code>. With <code>tls</code> the server offers HTTP/2 then HTTP/1.1 by ALPN (<code>tls.alpn</code> changes it); plain HTTP is HTTP/1.1. Over HTTP/2, <code>headers.host</code> is the request's authority."
     ],
     [
      "req.cookies · req.signedCookies(secret) · http.cookie(name, value, opts)",
      "map · str",
      "The request's cookies (values decoded); <code>signedCookies</code> keeps only those signed with <code>secret</code> (see <code>web.setCookie</code>). <code>http.cookie</code> makes a <code>Set-Cookie</code> line; several go out as a list: <code>headers: { \"set-cookie\": [a, b] }</code>."
     ],
     [
      "req.header(name) · req.json() · req.form({ toDisk }) · req.bytes() · req.protobuf(schema, message)",
      "",
      "<code>form()</code>: urlencoded and multipart bodies. <code>form({ toDisk: dir })</code> — and any body that went to disk — reads a multipart body in 64 KiB blocks and writes each file part into <code>dir</code> as it is read (an <code>UploadedFile</code> with <code>path</code>; <code>save</code> moves it); text fields stay in memory (1 MiB each)."
     ],
     [
      "req.stream({ lines }) · req.save(path) · req.size · req.spooled · req.bodyPath",
      "ReadStream · str",
      "The body as a stream (<code>for chunk in req.stream()</code>, <code>read</code>, <code>pipe</code>), or into a file (a body on disk is moved there). <code>spooled</code>: whether it went to disk (<code>bodyToDisk</code>)."
     ],
     [
      "http.text(body, opts?) · http.json(value, opts?) · http.html(body, opts?) · http.bytes(buffer, opts?)",
      "Response",
      "<code>opts: { status, headers }</code>; <code>bytes</code> also takes <code>type</code> (the content type, <code>application/octet-stream</code> by default) and sends the bytes as they are. <code>text(buffer)</code> sends the buffer's bytes as the text (so does <code>web.text</code>)."
     ]
    ],
    "example": "import http from \"fogu:http\"\n\nhttp.serve(8080, (req) => {\n    if req.path == \"/hello\" {\n        return http.json({ hello: \"world\", method: req.method })\n    }\n    return http.text(\"not found\", { status: 404 })\n})\nFogu.signal.wait()    // serves requests until Ctrl+C / SIGTERM"
   },
   {
    "title": "client.fg",
    "example": "import http from \"fogu:http\"\nconst r = http.get(\"http://127.0.0.1:8080/hello\")?\nprint(r.status, r.headers[\"content-type\"], r.json())\nprint(http.get(\"http://127.0.0.1:8080/nope\")?.status)\nconst _, err = http.get(\"http://127.0.0.1:1/\")\nprint(err != nil)",
    "output": "200 application/json {hello: world, method: GET}\n404\ntrue",
    "outputTitle": "output"
   },
   {
    "text": "Forms, file uploads, headers and downloads (here against a <a class=\"underline\" href=\"#mod-web\">fogu:web</a> app in the same program):",
    "example": "import http from \"fogu:http\"\nimport web from \"fogu:web\"\nimport fs from \"fogu:fs\"\n\nfs.writeText(\"report.txt\", \"hello file\\n\")?\nconst app = web.app()\napp.post(\"/echo\", (ctx) => ({ type: ctx.headers[\"content-type\"].split(\";\")[0], body: ctx.body }))\napp.post(\"/upload\", (ctx) => {\n    const f = ctx.req.form()?\n    return { title: f.title, tags: f.tags, file: f.file.filename, text: f.file.text(), avatar: f.avatar.bytes().len() }\n})\napp.listen(18471, { quiet: true })\n\nlet done = false\nfg fn() {\n    const base = \"http://127.0.0.1:18471\"\n    print(http.post(base + \"/echo\", { name: \"Ana\" }, { query: { page: 2 } })?.json())\n    print(http.post(base + \"/echo\", nil, { form: { user: \"ana\", pass: \"a b&c\" } })?.json())\n    const up = http.post(base + \"/upload\", nil, { multipart: {\n        title: \"report\", tags: [\"a\", \"b\"],\n        file: http.file(\"report.txt\"),\n        avatar: { data: [1, 2, 3, 4], filename: \"a.png\" },\n    } })?\n    print(up.ok, up.json())\n    done = true\n}()\nwhile !done { Fogu.sleep(10ms) }",
    "output": "{body: {\"name\":\"Ana\"}, type: application/json}\n{body: pass=a+b%26c&user=ana, type: application/x-www-form-urlencoded}\ntrue {avatar: 4, file: report.txt, tags: [a, b], text: hello file\n, title: report}",
    "outputTitle": "output"
   },
   {
    "h3": "Routes, WebSockets and pages in one map",
    "api": [
     [
      "http.serve({ port = 3000, host = \"127.0.0.1\", routes, fetch, websocket, error, development, … })",
      "Server · error",
      "The other options are those of <code>serve(port, handler, options)</code>. <code>port: 0</code> takes a free one (<code>server.port</code>). Since 0.8.12."
     ],
     [
      "routes: { \"/path\": answer }",
      "",
      "<code>answer</code>: a handler <code>(req) => …</code> or <code>(req, server) => …</code>; a response or any other value, sent as a handler's result is; <code>{ GET: …, POST: … }</code> by method (405 with <code>Allow</code> for the others); or an imported HTML page. <code>/users/:id</code> gives <code>req.params.id</code>, <code>*</code> matches the rest. The most exact path wins, whatever the order: <code>/users/me</code>, then <code>/users/:id</code>, then <code>/users/*</code>."
     ],
     [
      "fetch: (req, server) => response",
      "",
      "What no route answers. Without it: 404."
     ],
     [
      "error: (err) => response",
      "",
      "When a handler fails or returns an <code>error</code> (also written to the log). Without it: a 500 <code>internal error</code>."
     ],
     [
      "server.upgrade(req, { data })",
      "bool",
      "Makes the request a WebSocket, if it asks for one: return after a <code>true</code>. <code>data</code> is what the callbacks find in <code>ws.data</code>."
     ],
     [
      "websocket: { open(ws), message(ws, data), close(ws, code, reason), protocols }",
      "",
      "<code>data</code> is a str, or a buffer for a binary message. The callbacks of one connection run one at a time, in order; one that fails is logged and the connection goes on. Code 1006: the connection was cut."
     ],
     [
      "ws.send(data) · ws.close(code, reason) · ws.ping() · ws.data · ws.open · ws.remote",
      "",
      "As a <a class=\"underline\" href=\"#mod-websocket\">WebSocket</a>'s."
     ],
     [
      "ws.subscribe(topic) · ws.unsubscribe(topic) · ws.isSubscribed(topic) · ws.topics",
      "",
      "A topic exists while someone is subscribed; a connection that ends leaves its topics."
     ],
     [
      "ws.publish(topic, data) · server.publish(topic, data)",
      "int",
      "To everyone subscribed but <code>ws</code> · to everyone; returns to how many. The topics are the server's own: with a server per <code>sync.Worker</code> each has its own."
     ],
     [
      "server.subscriberCount(topic)",
      "int",
      ""
     ],
     [
      "import page from \"./index.html\"",
      "str",
      "As a route, the page is served with the files it names (<code>src</code>, <code>href</code>, and those its styles and scripts name with <code>url()</code>, <code>@import</code>, <code>import</code>): nothing else of its folder. They are sent as they are: Fogu does not bundle, and refuses a page that loads <code>.ts</code>, <code>.tsx</code> or <code>.jsx</code> (build it first, and load the result or use <code>app.static</code>)."
     ],
     [
      "development: true | { hmr, console }",
      "",
      "Both on by default. <code>hmr</code>: a saved stylesheet is replaced in the open page, any other file reloads it (a script's state is not kept: it is not module-by-module replacement). <code>console</code>: the page's <code>console.*</code> and uncaught errors print in this terminal. Not for a public server."
     ]
    ],
    "example": "import http from \"fogu:http\"\nimport websocket from \"fogu:websocket\"\n\nconst server = http.serve({\n    port: 0,\n    quiet: true,\n    routes: {\n        \"/\": http.text(\"Welcome to Fogu\"),\n        \"/api/users/:id\": (req) => http.json({ id: req.params.id }),\n        \"/api/posts\": {\n            GET: () => [\"first\"],\n            POST: (req) => http.json(req.json()?, { status: 201 }),\n        },\n    },\n    fetch: (req, server) => {\n        if server.upgrade(req, { data: { room: \"lobby\" } }) { return }\n        return http.text(\"Expected a WebSocket\", { status: 400 })\n    },\n    websocket: {\n        open: (ws) => {\n            ws.subscribe(ws.data.room)\n            ws.send(\"welcome\")\n        },\n        message: (ws, message) => { ws.publish(ws.data.room, message) },\n    },\n})?\n\nconst base = \"http://127.0.0.1:\" + str(server.port)\nprint(http.get(base + \"/\")?.body)\nprint(http.get(base + \"/api/users/42\")?.json())\nprint(http.post(base + \"/api/posts\", { title: \"new\" })?.status, http.delete(base + \"/api/posts\")?.status)\nprint(http.get(base + \"/chat\")?.status)\n\nconst ana = websocket.connect(\"ws://127.0.0.1:\" + str(server.port) + \"/chat\")?\nconst rui = websocket.connect(\"ws://127.0.0.1:\" + str(server.port) + \"/chat\")?\nprint(ana.next(2s)?.data, rui.next(2s)?.data)\nana.send(\"hello, room\")\nprint(\"rui got:\", rui.next(2s)?.data)\nserver.close()",
    "output": "Welcome to Fogu\n{id: 42}\n201 405\n400\nwelcome welcome\nrui got: hello, room",
    "outputTitle": "output"
   },
   {
    "text": "A page, its styles and its scripts, shown again as they are saved:",
    "title": "server.fg",
    "example": "import http from \"fogu:http\"\nimport homepage from \"./index.html\"\nimport dashboard from \"./dashboard.html\"\n\nhttp.serve({\n    routes: {\n        \"/\": homepage,\n        \"/dashboard\": dashboard,\n        \"/api/health\": () => http.json({ ok: true }),\n    },\n    development: {\n        hmr: true,      // saved files show in the open page\n        console: true,  // the browser's console prints in this terminal\n    },\n})?\nFogu.signal.wait()"
   }
  ]
 },
 "mod-web": {
  "id": "mod-web",
  "group": "Web & network",
  "title": "fogu:web",
  "import": "import web from \"fogu:web\"",
  "intro": "A web framework: routes with parameters, middleware, static files and SPA builds, uploads, downloads, Server-Sent Events and WebSocket — on one port. Requests are served as soon as they arrive while the program waits (<code>Fogu.signal.wait()</code>, <code>time.delay</code>, a channel), each in its own task: a handler that waits on a query or an HTTP call does not hold the others.",
  "blocks": [
   {
    "h3": "App",
    "api": [
     [
      "web.app()",
      "App",
      "Methods return the app, so calls can be chained."
     ],
     [
      "app.get/post/put/patch/delete/head/options/all(path, ...middlewares, handler)",
      "App",
      "<code>/users/:id</code> parameters, <code>*</code> wildcard. A path that has routes, but none for the request's method, answers 405 with <code>Allow</code>; 404 is for a path no route matches."
     ],
     [
      "app.route(method, path, ...middlewares, handler) · app.route({ method = \"GET\", path, handler, use }) · app.route({ \"/path\": handler, \"/other\": { GET: …, POST: … } })",
      "App",
      "The method as a value: any name, <code>\"all\"</code>, or (in the object) a list of them. <code>use</code>: a middleware or a list. In the map, a path with a handler alone answers every method. Since 0.8.12."
     ],
     [
      "app.use(fn) · app.use(prefix, fn)",
      "App",
      "Middleware for every request, or under a path prefix."
     ],
     [
      "web.router() · app.use(prefix, router) · app.use(router)",
      "Router · App",
      "Routes of a file of their own: a router has the app's <code>get … all</code>, <code>route</code>, <code>ws</code>, <code>use</code> and <code>routes</code>, and is served once mounted, under the prefix. What is added to it later is served too; a router can be mounted in another, or in several apps. Its middlewares run for the paths under the prefix (a prefix with <code>:param</code> takes only a router without them). Since 0.8.12."
     ],
     [
      "router.get/post/put/patch/delete/head/options/all(path, ...middlewares, handler) · router.route(method, path, ...middlewares, handler) · router.ws(path, ...middlewares, handler) · router.use(fn) · router.use(prefix, fn)",
      "Router",
      "As the app's."
     ],
     [
      "router.routes()",
      "list",
      ""
     ],
     [
      "app.after((ctx, res) => …)",
      "App",
      "After the handler; returning a value replaces the response."
     ],
     [
      "app.onError((ctx, err) => response)",
      "App",
      "For runtime errors and returned <code>error</code> values (default: a 500 <code>internal error</code>; the message goes to the log, never to the client)."
     ],
     [
      "app.static(dir) · app.static(prefix, dir, { spa, index, maxAge, dotfiles })",
      "App",
      "Files served by the server thread: ETag/304, <code>Cache-Control</code>; a file under the prefix of an <code>app.use</code> middleware is served only after the middlewares let the request through; <code>spa: true</code> serves <code>index.html</code> for unknown HTML routes (React, Vue, Svelte builds)."
     ],
     [
      "app.ws(path, ...middlewares, (ws, ctx) => …, { protocols })",
      "App",
      "WebSocket routes; the handler runs in its own task with a <a class=\"underline\" href=\"#mod-websocket\">WebSocket</a> on the upgraded HTTP connection."
     ],
     [
      "app.set(key, value) · app.store",
      "App · map",
      "Shared state (<code>ctx.store</code>)."
     ],
     [
      "app.listen(port | \"ip:port\", { host = \"127.0.0.1\", maxBody = \"10mb\", maxHeaderBytes, headerTimeout, readTimeout, handlerTimeout, quiet, reusePort, bodyToDisk, maxDiskBody, bodyDir, tls: { cert, key } })",
      "Server · error",
      "Returns the <code>Server</code>: <code>server.close()</code> stops new connections (requests in progress are answered), frees the port, and lets the program end when nothing else keeps it running; fields <code>port address closed</code>. Limits, <code>reusePort</code>, bodies on disk and the canonical path as in <code>http.serve</code>; an unknown option stops the program. <code>tls</code> serves HTTPS: PEM text or file paths (<code>tls.selfSigned([\"localhost\"])</code> for development; options as <code>tls.listen</code>). <code>app.listen(\"0.0.0.0:3000\")</code> (or <code>host: \"0.0.0.0\"</code>) accepts other machines; IPv6 as <code>\"[::1]:3000\"</code>. A host in the string wins over <code>host</code>."
     ],
     [
      "app.handler()",
      "fn",
      "Calls the app without a network (tests): <code>h({ method, path, headers, body })</code> → Response."
     ],
     [
      "app.routes()",
      "list",
      ""
     ]
    ]
   },
   {
    "h3": "Context and responses",
    "title": "app.fg",
    "api": [
     [
      "ctx.method · ctx.path · ctx.params · ctx.query · ctx.headers · ctx.body",
      "",
      "<code>query</code> is a map (a parameter sent twice keeps its last value: see <code>web.queryAll</code>); header names are lower case, and a header sent twice keeps every value, joined with <code>, </code> (<code>cookie</code> with <code>; </code>), as RFC 9110 says."
     ],
     [
      "web.queryAll(ctx | queryString)",
      "map",
      "Every value of every query parameter, in order: <code>{ client_id: [\"a\", \"b\"] }</code>. For a protocol that must refuse a parameter sent twice (OAuth 2.0, OIDC)."
     ],
     [
      "ctx.req.json() · ctx.req.form() · ctx.req.bytes() · ctx.req.version",
      "",
      "<code>form()</code>: fields as str (a field sent twice: a list), files as <code>UploadedFile</code>. An error value when the body is not <code>application/x-www-form-urlencoded</code> or <code>multipart/form-data</code>, has an invalid percent-encoding (<code>%zz</code>) or is not UTF-8 once decoded."
     ],
     [
      "ctx.set.status · ctx.set.headers",
      "",
      "Adjust the final response from middleware or handlers."
     ],
     [
      "ctx.store",
      "map",
      "The app's shared map."
     ],
     [
      "handler result",
      "",
      "A str (text or HTML), any value (JSON), a response, or nil (204)."
     ],
     [
      "web.setCookie(ctx, name, value, { path = \"/\", domain, maxAge, expires, secure, httpOnly = true, sameSite = \"Lax\", partitioned, secret }) · web.clearCookie(ctx, name, opts) · web.cookies(ctx, { secret }) · web.cookie(name, value, opts)",
      "nil · map · str",
      "Cookies on the answer (several cookies, several <code>Set-Cookie</code> lines) and from the request. <code>secret</code> signs the value (HMAC-SHA256 over the name and the value): <code>web.cookies(ctx, { secret })</code> returns only the cookies whose signature holds, unsigned — a session id the client cannot forge. <code>sameSite: \"None\"</code> sets <code>Secure</code>, as browsers require. Values are percent-encoded."
     ],
     [
      "web.json/text/html(body, { status, headers }) · web.bytes(buffer, { status, headers, type })",
      "Response",
      "A handler may also return a buffer (sent as <code>application/octet-stream</code>). With <code>bodyToDisk</code> on <code>app.listen</code>, a body that went to disk is empty in <code>ctx.body</code>: read it with <code>ctx.req.stream()</code>, <code>ctx.req.save(path)</code> or <code>ctx.req.form({ toDisk })</code>."
     ],
     [
      "web.redirect(url, status = 302)",
      "Response",
      ""
     ],
     [
      "web.file(path, { root, dotfiles, download, contentType, status })",
      "Response · error",
      "Sent by the server thread, a chunk at a time (binary safe; a large file does not have to fit in memory). A path with <code>..</code> is refused. <b>A name that comes from the request</b> (a query, a header, a body) goes with <code>root</code>: <code>web.file(ctx.query.f, { root: \"www\" })</code> never leaves that folder (<code>..</code>, drive letters and symbolic links out of it are an error; dotfiles are hidden unless <code>dotfiles: true</code>). Answers <code>Range</code> requests (206, <code>Accept-Ranges</code>, <code>ETag</code>, <code>Last-Modified</code>): downloads resume and media can seek. <code>download: true</code> uses the file's name, <code>download: \"name\"</code> another (non-ASCII names as RFC 6266 <code>filename*</code>)."
     ],
     [
      "web.stream({ status, headers, contentType, highWaterMark })",
      "ResponseStream",
      "Return it from the handler and write the body a piece at a time from a task: <code>s.write(data)</code> · <code>s.writeLine(data)</code> → bytes · error, <code>s.end(data?)</code> / <code>s.close()</code>. Backpressure: <code>write</code> waits while more than <code>highWaterMark</code> bytes (1 MiB) are queued for a slow client. A readable (<code>fs.createReadStream</code>, <code>http.stream</code>) returned from a handler, or <code>pipe</code>d into the stream, is sent the same way."
     ],
     [
      "web.sse({ retry, headers })",
      "SseStream",
      "Return it from the handler; <code>send(data, { event, id })</code>, <code>comment(text)</code>, <code>close()</code>, field <code>open</code>."
     ],
     [
      "web.cors({ origin, methods, headers, credentials, maxAge })",
      "middleware",
      "Answers preflight requests, also as a route's own middleware. <code>credentials: true</code> needs the origins listed (<code>origin: [\"https://app.example\"]</code>): with <code>*</code> the program stops when the middleware is made, and an origin that is not on the list gets no CORS header."
     ],
     [
      "web.logger()",
      "middleware",
      "<code>GET /path 200 0.4ms</code>."
     ],
     [
      "UploadedFile: filename, contentType, size, text(), bytes(), json(), save(path)",
      "",
      "<code>save(\"uploads/\")</code> keeps a sanitized file name (no folders, no leading dot, no trailing dot or space, no Windows device name). A path written out (<code>save(\"uploads/\" + name)</code>) is the program's own: it is refused when it has a <code>..</code>, but its name is not sanitized — never build it from <code>filename</code>."
     ]
    ],
    "example": "import web from \"fogu:web\"\nimport fs from \"fogu:fs\"\nimport time from \"fogu:time\"\n\nconst app = web.app()\napp.use(web.logger())\napp.use(\"/api\", (ctx) => {\n    if ctx.headers[\"x-key\"] != \"secret\" { return web.json({ error: \"forbidden\" }, { status: 403 }) }\n})\napp.get(\"/api/users/:id\", (ctx) => ({ id: ctx.params.id, page: ctx.query.page ?? \"1\" }))\napp.post(\"/api/upload\", (ctx) => {\n    const form = ctx.req.form()?\n    return { saved: form.file.save(\"uploads/\")?, size: form.file.size }\n})\napp.get(\"/events\", (ctx) => {\n    const stream = web.sse()\n    fg fn() {\n        for i in 1..4 { stream.send({ n: i }, { event: \"tick\" }); time.delay(1s) }\n        stream.close()\n    }()\n    return stream\n})\n// a large body, written a piece at a time (write waits for a slow client)\napp.get(\"/export.csv\", (ctx) => {\n    const out = web.stream({ contentType: \"text/csv\" })\n    fg fn() {\n        for i in 0..1000000 { out.writeLine(`${i},${i * i}`)? }\n        out.end()\n    }()\n    return out\n})\n// a file as a stream: constant memory, whatever its size\napp.get(\"/logs\", (ctx) => fs.createReadStream(\"app.log\")?)\napp.ws(\"/chat\", (ws, ctx) => {\n    while true {\n        const m = ws.next()?\n        if m == nil { break }\n        ws.send(`echo: ${m.data}`)\n    }\n})\napp.static(\"/\", \"dist\", { spa: true, maxAge: 1d })\napp.listen(3000)?\nFogu.signal.wait()    // serves requests until Ctrl+C / SIGTERM"
   },
   {
    "text": "Routes in a file of their own, with <code>router()</code>:",
    "example": "import { app, router } from \"fogu:web\"\n\n// visits.fg would end with: export { visits }, and main.fg import it\nconst visits = router()\nvisits.get(\"/\", (ctx) => [\"Ana\", \"Rui\"])\nvisits.get(\"/:id\", (ctx) => \"visit \" + ctx.params.id)\n\nconst server = app()\nserver.use(\"/visits\", visits)\nserver.route(\"GET\", \"/health\", (ctx) => \"ok\")\nserver.route({ method: [\"PUT\", \"PATCH\"], path: \"/visits/:id\", handler: (ctx) => ctx.method + \" \" + ctx.params.id })\n\nconst h = server.handler()\nfor path in [\"/visits\", \"/visits/7\", \"/health\"] { print(path, h({ method: \"GET\", path: path }).body) }\nprint(h({ method: \"PUT\", path: \"/visits/7\" }).body)\nprint(server.routes())",
    "output": "/visits [\"Ana\",\"Rui\"]\n/visits/7 visit 7\n/health ok\nPUT 7\n[GET /visits, GET /visits/:id, GET /health, PUT /visits/:id, PATCH /visits/:id]",
    "outputTitle": "output"
   },
   {
    "text": "Without a network, through <code>app.handler()</code>:",
    "example": "import web from \"fogu:web\"\nconst app = web.app()\napp.use((ctx) => { ctx.set.headers[\"x-served-by\"] = \"fogu\" })\napp.get(\"/users/:id\", (ctx) => ({ id: ctx.params.id, sort: ctx.query.sort }))\napp.get(\"/old\", (ctx) => web.redirect(\"/new\"))\napp.get(\"/fail\", (ctx) => error(\"boom\"))\napp.onError((ctx, err) => web.json({ error: err.message }, { status: 500 }))\nconst h = app.handler()\nconst show = (path) => {\n    const r = h({ method: \"GET\", path: path })\n    print(r.status, r.body, r.headers[\"x-served-by\"], r.headers[\"location\"])\n}\nshow(\"/users/7?sort=name\")\nshow(\"/old\")\nshow(\"/fail\")\nshow(\"/missing\")",
    "output": "200 {\"id\":\"7\",\"sort\":\"name\"} fogu nil\n302  fogu /new\n500 {\"error\":\"boom\"} fogu nil\n404 not found fogu nil",
    "outputTitle": "output"
   }
  ]
 },
 "mod-topcoat": {
  "id": "mod-topcoat",
  "group": "Web & network",
  "title": "fogu:topcoat",
  "import": "import tc from \"fogu:topcoat\"",
  "intro": "Server-rendered reactive pages for <a class=\"underline\" href=\"#mod-web\">fogu:web</a>, in the model of <a class=\"underline\" href=\"https://github.com/tokio-rs/topcoat\">Topcoat</a>: HTML is built on the server; <b>signals</b> hold browser state; <code>@event</code> handlers, <code>:attr</code> bindings and live text update in the browser without a round-trip; <b>shards</b> re-render on the server when their inputs change and are swapped in place (keeping focus and input state); <b>procedures</b> are server functions called from the browser. The browser runtime (~18 KB, no build step) and the stylesheets are served by every fogu:web app under <code>/_tc/</code>. Two UI kits: <code>tc.ui</code> (the look of Topcoat UI) and <code>tc.shadcn</code> (the components of <a class=\"underline\" href=\"https://github.com/hughdbrown/shadcn-rs\">shadcn-rs</a>), plus Tailwind CSS.",
  "blocks": [
   {
    "h3": "Pages and markup",
    "api": [
     [
      "tc.h(tag, attrs?, ...children)",
      "Html",
      "Children: strings (escaped), <code>Html</code>, lists, numbers, signals and expressions (live text); <code>nil</code>/<code>false</code> render nothing. Attributes: <code>true</code> → bare, <code>false</code>/<code>nil</code> → left out, <code>class</code> may be a list or a <code>{ name: on }</code> map, <code>style</code> a map."
     ],
     [
      "@event: \"js\" · :attr: \"js\" | signal",
      "",
      "<code>@click</code> runs JavaScript statements (<code>e</code> is the event, signals are in scope by name, <code>await</code> works); modifiers <code>.prevent .stop .once .self .enter .escape .debounce[.ms]</code>. <code>:value</code>, <code>:hidden</code>, <code>:class</code>, <code>:disabled</code>… follow an expression. Written as <code>tc-on:click</code> / <code>tc-bind:hidden</code> in raw HTML."
     ],
     [
      "tc.page({ title, head, body, lang = \"en\", theme = \"light\" | \"dark\" | \"system\", ui = true | \"shadcn\" | false, tailwind, icon, bodyClass })",
      "Html",
      "A whole document with the runtime, the stylesheet and the Fogu favicon (<code>icon</code>: another URL, or <code>false</code>). The theme the user picked with <code>ui.themeToggle()</code> is applied before the first paint. Return an <code>Html</code> from a handler: it is sent as HTML with the page's signals."
     ],
     [
      "tc.raw(html) · tc.fragment(...children) · tc.escape(str) · html.html",
      "Html · str",
      ""
     ],
     [
      "tc.script() · tc.styles() · tc.tailwind(true | href)",
      "Html",
      "For documents written by hand."
     ]
    ]
   },
   {
    "h3": "Signals, shards and procedures",
    "api": [
     [
      "tc.signal(ctx, name, initial)",
      "Signal",
      "Browser state named <code>name</code> (a JS identifier). <code>s.value</code> / <code>s.get()</code> read it on the server and make it <b>tracked</b>: a change in the browser renders the page (or the shard that read it) again with the new value. <code>s.peek()</code> reads without tracking. Values sent by the browser are user input: validate them."
     ],
     [
      "in the browser: s.get() · set(v) · update(f) · increment(n) · decrement(n) · toggle() · push(x)",
      "",
      "Plus <code>call(name, ...args)</code>, <code>navigate(url)</code>, <code>toast(title, { description, type, duration })</code>, <code>await ask(message, { title, confirm, cancel, danger })</code> (a confirmation dialog → bool), <code>copy(text, label)</code>, <code>toggleTheme()</code> and <code>tc.signals</code>."
     ],
     [
      "tc.expr(js, initial?)",
      "Expr",
      "A browser expression: live text, an <code>:attr</code> value or a shard prop."
     ],
     [
      "tc.shard(name, fn(ctx, props)) · shard.render(ctx, props) · app.shard(shard)",
      "Shard · Html",
      "Props are fixed values or signals/expressions; when one changes, <code>POST /_tc/s/&lt;name&gt;</code> renders it again and the browser morphs it in. The first page that renders a shard registers it; <code>app.shard</code> does it up front. Check access inside the shard: page middleware scoped to a path does not run for it."
     ],
     [
      "app.procedure(name, fn(ctx, ...args))",
      "App",
      "<code>await call(name, ...args)</code> in the browser; an <code>error</code> value (or <code>return nil, error(…)</code>) rejects the call with its message."
     ],
     [
      "ui.link(children, href) · <a tc-link>",
      "Html",
      "Navigation without a full reload (prefetched on hover, history kept)."
     ],
     [
      "protocol",
      "",
      "Topcoat's frames, one JSON object per line (<code>application/x-ndjson</code>): <code>snapshot</code> (a rerun: <code>POST</code> of the signals to the page URL with <code>x-topcoat: rerun</code>), <code>swap</code>, <code>redirect</code>, <code>error</code>. <code>ctx.tc</code>: <code>{ signals, input, rerun, page }</code>."
     ]
    ]
   },
   {
    "h3": "UI kits and Tailwind",
    "api": [
     [
      "tc.ui.button(children, { variant, size, href }) · badge · card(content, { title, description, footer, action }) · stat(label, value, { hint })",
      "Html",
      "Topcoat UI's look (its neutral theme tokens, plain CSS: <code>/_tc/ui.css</code>). Variants <code>secondary outline ghost destructive link</code>; badges also <code>success warning</code>; sizes <code>sm lg icon</code>. Extra options become attributes (<code>@click</code>, <code>class</code>…)."
     ],
     [
      "tc.ui.icon(name, { size = 16 }) · logo({ size, text }) · sparkline(values, { width, height, area }) · empty(title, { description, icon, action }) · live(text) · themeToggle()",
      "Html",
      "35 built-in stroke icons (<code>activity alert arrow-right check chevron-right clock copy database edit eye flame hash home key layers lock logout message moon network plus radio refresh search send server settings shield sun terminal trash users x zap</code>); <code>stat(label, value, { icon, tone, trend: [numbers], hint })</code> draws a trend line; tones <code>primary success warning destructive info</code>. <code>shell</code> nav items take an <code>icon</code>, and <code>footer</code> goes under the nav; <code>grid(children, { min })</code>, <code>table(…, { header: false })</code>."
     ],
     [
      "tc.ui.input · textarea · select(options, { value }) · checkbox · switch · label · field(label, control, { description, error })",
      "Html",
      ""
     ],
     [
      "tc.ui.table(columns, rows, { empty, caption }) · alert(title, text, { variant }) · progress(value) · skeleton · spinner · separator · kbd · tabs · link · shell({ brand, nav, title, actions }, content) · row · stack · grid · container",
      "Html",
      "<code>columns</code>: names or <code>{ key, label, align }</code>; rows: maps or lists; cells may be <code>Html</code>."
     ],
     [
      "tc.shadcn.button · badge · card · stat · alert · input · textarea · select · checkbox · switch(signal) · label · field · table",
      "Html",
      "The markup and class names of shadcn-rs, styled by its stylesheet (<code>page({ ui: \"shadcn\" })</code>). Button variants <code>default primary secondary destructive outline ghost link</code>, sizes <code>xs sm md lg xl</code>."
     ],
     [
      "tc.shadcn.tabs(signal, [{ value, label, content }]) · dialog(signal, { title, description, footer, trigger }, content) · accordion([{ title, content, open }], { multiple }) · dropdown(trigger, items) · tooltip(trigger, text) · pagination(page, pages, { href }) · progress · skeleton · separator · avatar · kbd · breadcrumb · shell · toaster",
      "Html",
      "Interactive parts run in the browser: tabs and dialogs follow a signal; <code>pagination</code> takes a signal or an <code>href</code> with <code>{page}</code>."
     ],
     [
      "tc.page({ tailwind: true }) · tc.page({ tailwind: \"/app.css\" }) · tc.tailwindTheme",
      "",
      "<code>true</code> loads Tailwind v4's browser build (development) with the theme tokens as utilities (<code>bg-primary</code>, <code>text-muted-foreground</code>, <code>border-border</code>, <code>dark:</code>); for production build a stylesheet with the Tailwind CLI (<code>@import \"tailwindcss\"; @source \"./**/*.fg\";</code> plus <code>tc.tailwindTheme</code>) and pass its URL."
     ]
    ],
    "example": "import web from \"fogu:web\"\nimport tc from \"fogu:topcoat\"\nimport json from \"fogu:json\"\nconst h = tc.h\nconst ui = tc.ui\n\nconst results = tc.shard(\"results\", fn(ctx, props) {\n    const found = [\"apple\", \"banana\", \"mango\"].filter(fn(f) { return f.contains(props.query ?? \"\") })\n    return ui.table([\"fruit\"], found.map(fn(f) { return { fruit: f } }), { empty: \"Nothing found\" })\n})\nconst app = web.app()\napp.procedure(\"double\", fn(ctx, n) { return n * 2 })\napp.get(\"/\", fn(ctx) {\n    const count = tc.signal(ctx, \"count\", 0)\n    const query = tc.signal(ctx, \"query\", \"\")\n    return tc.page({ title: \"Demo\", body: ui.container([\n        h(\"p\", nil, \"Count: \", count),\n        ui.button(\"+1\", { \"@click\": \"count.increment()\" }),\n        ui.button(\"double on the server\", { variant: \"outline\", \"@click\": \"count.set(await call('double', count.get()))\" }),\n        ui.input({ placeholder: \"Search\", \":value\": query, \"@input\": \"query.set(e.target.value)\" }),\n        results.render(ctx, { query: tc.expr(\"query.get()\", query.peek()) }),\n    ])})\n})\n\n// what the browser does, without a network:\nconst call = app.handler()\nprint(call({ method: \"GET\", path: \"/\" }).body.contains(\"data-tc-text=\\\"count.get()\\\"\"))\n// the runtime sends x-topcoat with every call: requests without it are refused (CSRF)\nconst swap = json.parse(call({ method: \"POST\", path: \"/_tc/s/results\", headers: { \"x-topcoat\": \"shard\" }, body: \"{\\\"props\\\":{\\\"query\\\":\\\"an\\\"}}\" }).body)\nprint(swap.t, swap.html.contains(\"banana\"), swap.html.contains(\"apple\"))\nprint(call({ method: \"POST\", path: \"/_tc/p/double\", headers: { \"x-topcoat\": \"procedure\" }, body: \"[21]\" }).body)\n// app.listen(3000) and Fogu.signal.wait() to serve it",
    "output": "true\nswap true false\n{\"ok\":42}",
    "outputTitle": "output"
   }
  ]
 },
 "mod-jwt": {
  "id": "mod-jwt",
  "group": "Web & network",
  "title": "fogu:jwt",
  "import": "import jwt from \"fogu:jwt\"",
  "intro": "JSON Web Tokens signed with HMAC (HS256/HS384/HS512) or a public key (RS256/384/512, PS256/384/512, ES256/384, EdDSA), with JWK sets fetched from a URL or found by OpenID Connect discovery (Keycloak, Auth0, Entra ID, Google…). A token that fails verification is an error value. The key decides the algorithms: a secret accepts only HS*, a public key only those of its type (and a JWK's own <code>alg</code>); <code>alg: none</code> is never accepted.",
  "blocks": [
   {
    "api": [
     [
      "jwt.sign(payload, key, { algorithm, keyid, typ, expiresIn, notBefore, issuer, audience, subject, jwtid, header, noTimestamp })",
      "str",
      "<code>typ</code>: the header's type (<code>JWT</code> by default; <code>at+jwt</code> for an access token of RFC 9068). A <code>crit</code> header is refused by <code>sign</code> and by <code>verify</code>. <code>key</code>: a secret (HS256 by default) or a PEM private key (its own algorithm by default: RS256, ES256, ES384 or EdDSA). <code>keyid</code> goes in the header as <code>kid</code>. <code>iat</code> is added; durations or seconds for times."
     ],
     [
      "jwt.verify(token, key, { algorithms, issuer, audience, subject, leeway, maxAge, ignoreExpiration })",
      "map · error",
      "The claims. <code>key</code>: a secret, a PEM public key or certificate, a JWK, a JWK set (<code>{ keys }</code> or a list: the token's <code>kid</code> picks the key; <code>use: enc</code> keys are skipped), or <code>jwt.jwks</code> / <code>jwt.oidc</code>."
     ],
     [
      "jwt.jwks(url, { ttl = 10m, minRefresh = 30s, timeout = 5s, issuer })",
      "Jwks",
      "Keys fetched on first use (waiting cooperatively: other tasks go on), again after <code>ttl</code>, and when a token names a key id they lack (key rotation) — at most once per <code>minRefresh</code>. If a refresh fails the old keys stay in use. Fields: <code>url issuer kids size error</code>."
     ],
     [
      "jwt.oidc(issuer, opts)",
      "Jwks · error",
      "OpenID Connect discovery: reads <code>issuer/.well-known/openid-configuration</code>, then its <code>jwks_uri</code>. Tokens must also carry <code>iss: issuer</code>."
     ],
     [
      "jwt.decode(token)",
      "map · error",
      "<code>{ header, payload }</code> without verifying."
     ],
     [
      "jwt.middleware(key, { property = \"user\", optional, …verify options })",
      "middleware",
      "For <code>fogu:web</code>: <code>Authorization: Bearer</code> → <code>ctx.user</code>, otherwise 401. Any <code>key</code> <code>verify</code> takes; with <code>jwt.jwks</code> the request waits for the keys without holding up the server."
     ]
    ],
    "example": "import jwt from \"fogu:jwt\"\nconst token = jwt.sign({ sub: \"42\", role: \"admin\" }, \"s3cret\", { expiresIn: 1h, issuer: \"fogu\" })\nconst claims = jwt.verify(token, \"s3cret\", { issuer: \"fogu\" })?\nprint(claims.sub, claims.role, claims.exp - claims.iat)\nprint(jwt.decode(token)?.header)\nconst _, e1 = jwt.verify(token, \"wrong\")\nconst _, e2 = jwt.verify(jwt.sign({ a: 1 }, \"s3cret\", { expiresIn: -10 }), \"s3cret\")\nprint(e1, e2)",
    "output": "42 admin 3600\n{alg: HS256, typ: JWT}\nerror: jwt: invalid signature error: jwt: token expired",
    "outputTitle": "output"
   },
   {
    "h3": "Public keys and key sets",
    "example": "import jwt from \"fogu:jwt\"\nimport crypto from \"fogu:crypto\"\nconst k = crypto.generateKeyPair(\"p256\")\nconst token = jwt.sign({ sub: \"alice\", aud: \"chat\" }, k.privateKey, { keyid: \"k1\", expiresIn: 5m })\nprint(jwt.decode(token)?.header)\nprint(jwt.verify(token, k.publicKey, { audience: \"chat\" })?.sub)\nconst set = { keys: [crypto.jwk(k.publicKey, { kid: \"k1\", use: \"sig\" })] }\nprint(jwt.verify(token, set)?.sub)\n// an HMAC token never passes a public key (no algorithm confusion)\nprint(jwt.verify(jwt.sign({ sub: \"mallory\" }, \"a guessed secret\"), k.publicKey))",
    "output": "{alg: ES256, kid: k1, typ: JWT}\nalice\nalice\nerror: jwt: an HS256 token cannot be verified with a public key",
    "outputTitle": "output"
   }
  ]
 },
 "mod-socketio": {
  "id": "mod-socketio",
  "group": "Web & network",
  "title": "fogu:socketio",
  "import": "import socketio from \"fogu:socketio\"",
  "intro": "Socket.IO (protocol v5) servers and clients, compatible with the official JavaScript, Python and Go libraries. The server is socketioxide (WebSocket and long polling); the client speaks Engine.IO v4 over WebSocket; it runs standalone or on the port of a <a class=\"underline\" href=\"#mod-web\">fogu:web</a> app. Handlers run as <code>fg</code> tasks in the order the messages arrived; keep the program alive meanwhile (<code>Fogu.signal.wait()</code>, a loop…).",
  "blocks": [
   {
    "h3": "Server",
    "api": [
     [
      "socketio.server({ path = \"/socket.io\", pingInterval, pingTimeout, ackTimeout, maxPayload, recovery, redis, redisPrefix })",
      "SocketIoServer · error",
      "<code>redis: \"redis://host:6379\"</code>: the Redis adapter — several servers (processes, machines) share rooms and broadcasts: <code>io.to(room).emit</code> on one reaches the sockets of every server (<code>redisPrefix</code> names the channels, default <code>\"socket.io\"</code>; Redis 6 or later, RESP3). It speaks socketioxide's protocol, not the one of the JavaScript <code>@socket.io/redis-adapter</code>: do not mix with Node servers. A Redis that cannot be reached is an error value. <code>io.adapter</code>: <code>\"local\"</code> or <code>\"redis\"</code>."
     ],
     [
      "socketio.server({ recovery: true | { maxDisconnection = 2m, skipMiddlewares = true } })",
      "SocketIoServer",
      "Connection state recovery, as the official servers' <code>connectionStateRecovery</code>: a client that lost its connection (network, transport closed, ping timeout) and comes back within <code>maxDisconnection</code> gets its rooms, its <code>socket.data</code> and the broadcasts it missed, and <code>socket.recovered</code> is true (the middlewares are skipped unless <code>skipMiddlewares: false</code>). Each broadcast then carries an offset as its last argument (the official clients and <code>socketio.connect</code> keep it; a handler with fewer parameters does not get it). <code>socket.id</code> is a new one. A client that left on purpose (<code>disconnect()</code>) starts over. Broadcasts are kept for <code>maxDisconnection</code>; with the Redis adapter, the broadcasts of the same server."
     ],
     [
      "io.on(\"connection\", fn(socket)) · io.of(\"/ns\").on(\"connection\", fn)",
      "nil",
      "Namespaces."
     ],
     [
      "io.use(fn(socket)) · io.of(\"/ns\").use(fn)",
      "nil",
      "Handshake middlewares, in order, before <code>connection</code>: check <code>socket.auth</code> (a token…) and keep what you found in <code>socket.data</code>. Returning an error refuses the socket: the client gets <code>connect_error</code> with its message (also the official JavaScript client). Without middlewares no connection waits for the program."
     ],
     [
      "io.listen(port | \"host:port\", { tls: { cert, key } }) · app.listen(port, { socketio: io, tls })",
      "int · nil",
      "Standalone, or on a fogu:web app (same port). An int port listens on 127.0.0.1; <code>\"0.0.0.0:port\"</code> for other machines. <code>tls</code> serves HTTPS and <code>wss://</code> (both ways)."
     ],
     [
      "io.emit(event, ...args) · io.to(room).emit(…) · io.except(room) · io.of(ns).emit(…) · io.close()",
      "",
      "Several arguments travel as several arguments."
     ],
     [
      "socket.on(event, fn(...args, ack?)) · socket.on(\"disconnect\", fn(reason)) · socket.off(event)",
      "nil",
      "<code>ack</code> is passed when the client asked for one: <code>ack(value)</code>."
     ],
     [
      "socket.emit(event, ...args) · socket.emitWithAck(event, data, { timeout })",
      "nil · value",
      ""
     ],
     [
      "socket.join(room) · leave(room) · to(room).emit(…) · broadcast.emit(…) · disconnect()",
      "",
      "<code>to</code>/<code>broadcast</code> exclude the socket itself."
     ],
     [
      "socket.id · ns · rooms · auth · data · handshake · connected · recovered",
      "",
      "<code>recovered</code>: the session came back (<code>recovery</code>). <code>auth</code>: what the client sent; <code>data</code>: a map the program keeps for the socket (from <code>use</code> on); <code>handshake</code>: headers and query."
     ]
    ]
   },
   {
    "h3": "Client",
    "api": [
     [
      "socketio.connect(url, { namespace, auth, headers, path = \"/socket.io\", reconnect = true, timeout = 10s })",
      "SocketIoClient · error",
      "Returns once connected. Like the JavaScript client, the url's path is the namespace (<code>http://host:3000/admin</code>). A refused connection (auth middleware) is an error value."
     ],
     [
      "c.on(event, fn(...args)) · c.on(\"connect\" | \"disconnect\" | \"error\", fn) · c.off(event)",
      "nil",
      "Handlers registered right after <code>connect</code> see the first messages."
     ],
     [
      "c.emit(event, ...args) · c.emitWithAck(event, data, { timeout = 5s }) · c.disconnect()",
      "",
      ""
     ],
     [
      "c.id · c.connected · c.recovered",
      "str · bool · bool",
      "After a reconnection to a server with <code>recovery</code>, <code>c.recovered</code> says whether the session came back (the missed broadcasts arrive before the next ones)."
     ]
    ],
    "example": "import socketio from \"fogu:socketio\"\nlet log = []\nconst io = socketio.server()\nio.on(\"connection\", fn(socket) {\n    socket.join(\"lobby\")\n    socket.on(\"chat\", fn(msg, ack) {\n        io.to(\"lobby\").emit(\"chat\", \"echo:\" + msg)\n        if ack != nil { ack({ ok: true }) }\n    })\n    socket.on(\"disconnect\", fn(reason) { log.push(\"bye\") })\n})\nconst port = io.listen(\"127.0.0.1:0\")\n\nlet got = []\nconst c = socketio.connect(\"http://127.0.0.1:\" + str(port), { auth: { token: \"t1\" } })?\nc.on(\"chat\", fn(m) { got.push(m) })\nc.emit(\"chat\", \"hi\")\nprint(c.emitWithAck(\"chat\", \"ack me\", { timeout: 2s })?)\nFogu.sleep(200ms)\nc.disconnect()\nFogu.sleep(200ms)\nprint(got, log)\nio.close()",
    "output": "{ok: true}\n[echo:hi, echo:ack me] [bye]",
    "outputTitle": "output"
   }
  ]
 },
 "mod-grpc": {
  "id": "mod-grpc",
  "group": "Web & network",
  "title": "fogu:grpc",
  "import": "import grpc from \"fogu:grpc\"",
  "intro": "gRPC servers and clients without code generation: the messages are described by a <a class=\"underline\" href=\"#mod-protobuf\">fogu:protobuf</a> schema (<code>.proto</code> compiled at run time) and travel as maps. Unary, server streaming, client streaming and bidirectional methods, with each message handled as it arrives; a stream of messages is a <a class=\"underline\" href=\"#mod-stream\">fogu:stream</a> source and <code>pipe</code> sends into one. Each request runs as its own <code>fg</code> task. The server answers health checks (<code>grpc.health.v1</code>) and, when asked, server reflection, so <code>grpcurl</code> works without the <code>.proto</code>.",
  "blocks": [
   {
    "api": [
     [
      "grpc.server(schema, { health = true, reflection = false })",
      "GrpcServer",
      "<code>health</code>: answer <code>grpc.health.v1.Health/Check</code>; <code>reflection</code>: serve <code>grpc.reflection.v1</code> (and v1alpha)."
     ],
     [
      "srv.handle(method, fn(req, call)) · srv.handle({ method: fn }) · srv.service(\"pkg.Service\", { Method: fn })",
      "nil",
      "Methods: <code>\"pkg.Service/Method\"</code>, <code>\"pkg.Service.Method\"</code> or a unique <code>\"Method\"</code>. Client streaming and bidirectional: <code>req</code> is a <code>GrpcStream</code> of the requests as they arrive (<code>for m in req</code>, <code>req.next()</code>, <code>stream.from(req)</code>, <code>req.toList()</code>)."
     ],
     [
      "call.send(msg) · call.end() · call.metadata · call.peer · call.method · call.cancelled",
      "",
      "<code>send</code> for server streaming (or return a list or a stream; <code>s.pipe(call)</code> works too)."
     ],
     [
      "srv.use(fn(call))",
      "nil",
      "Runs before every handler, in order; returning an error (<code>grpc.status(\"UNAUTHENTICATED\", …)</code>) fails the call."
     ],
     [
      "srv.health(service, \"SERVING\" | \"NOT_SERVING\" | \"UNKNOWN\")",
      "nil",
      "What health checks answer for <code>service</code> (<code>\"\"</code>: the whole server). By default: <code>SERVING</code> for the server and every service with a handler, <code>NOT_FOUND</code> for others."
     ],
     [
      "srv.listen(port | \"host:port\", { cert, key, clientCa })",
      "int · error",
      "The port (an int port listens on 127.0.0.1; <code>\"0.0.0.0:port\"</code> for other machines). <code>cert</code>/<code>key</code>: PEM files for TLS; <code>clientCa</code>: clients must present a certificate it signed (mTLS)."
     ],
     [
      "srv.serve() · srv.close() · srv.port · srv.address · srv.methods",
      "",
      "<code>serve</code> runs until <code>close</code> (start it with <code>fg</code>)."
     ],
     [
      "return nil, grpc.status(\"NOT_FOUND\", \"msg\")",
      "",
      "Fails the call with that code (any other error is <code>UNKNOWN</code>); <code>grpc.codes</code> lists them."
     ],
     [
      "grpc.connect(url, schema, { timeout, metadata, ca, domain, cert, key })",
      "GrpcClient",
      "<code>https://</code> uses TLS (system roots or <code>ca</code>; <code>cert</code>/<code>key</code>: a client certificate). Connects on the first call."
     ],
     [
      "c.call(method, req, { timeout, metadata })",
      "value · error",
      "A list for server streaming; a list of requests for client streaming. Failures: <code>grpc: NOT_FOUND: msg</code>, <code>grpc: DEADLINE_EXCEEDED: …</code>."
     ],
     [
      "c.stream(method, req, opts) → s.next() · for m in s · s.toList() · s.close() · s.done · s.received · s.error",
      "GrpcStream",
      "The responses one at a time (<code>nil</code> at the end); a <code>fogu:stream</code> source. An error that ends the stream is <code>s.error</code> after a <code>for</code> loop."
     ],
     [
      "c.stream(method) → s.send(msg) · s.end() · s.sent",
      "GrpcStream",
      "A client-streaming or bidirectional call opened without requests: each <code>send</code> goes out at once, <code>end()</code> says there are no more, and the responses arrive meanwhile. <code>stream.from(ch).pipe(s)</code> sends a channel."
     ],
     [
      "c.close() · c.closed",
      "",
      "No new calls; the connection closes once the open ones end."
     ]
    ],
    "example": "import grpc from \"fogu:grpc\"\nimport protobuf from \"fogu:protobuf\"\nconst schema = protobuf.parse(\"syntax = \\\"proto3\\\"; package demo;\nmessage HelloRequest { string name = 1; }\nmessage HelloReply { string message = 1; }\nmessage Num { int32 n = 1; }\nservice Greeter {\n  rpc SayHello (HelloRequest) returns (HelloReply);\n  rpc Count (Num) returns (stream Num);\n}\")?\nconst srv = grpc.server(schema)\nsrv.handle(\"demo.Greeter/SayHello\", fn(req, call) {\n    if req.name == \"\" { return nil, grpc.status(\"INVALID_ARGUMENT\", \"name is required\") }\n    return { message: \"Hello, \" + req.name }\n})\nsrv.handle(\"Count\", fn(req, call) { for i in 0..req.n { call.send({ n: i }) } })\nconst port = srv.listen(\"127.0.0.1:0\")?\nfg srv.serve()\n\nconst c = grpc.connect(\"127.0.0.1:\" + str(port), schema)?\nprint(c.call(\"SayHello\", { name: \"Ana\" })?)\nprint(c.call(\"SayHello\", { name: \"\" }))\nprint(c.call(\"Count\", { n: 3 })?)\nsrv.close()",
    "output": "{message: Hello, Ana}\nerror: grpc: INVALID_ARGUMENT: name is required\n[{n: 0}, {n: 1}, {n: 2}]",
    "outputTitle": "output"
   },
   {
    "h3": "Streams in both directions",
    "text": "A bidirectional handler reads each request as it arrives and can answer before the next one; the client sends with <code>send</code> and reads with <code>next</code> or <code>for</code>. Interceptors and health checks need no schema of their own.",
    "example": "import grpc from \"fogu:grpc\"\nimport protobuf from \"fogu:protobuf\"\nimport stream from \"fogu:stream\"\nconst schema = protobuf.parse(\"syntax = \\\"proto3\\\"; package demo;\nmessage Num { int32 n = 1; }\nservice Calc { rpc Running (stream Num) returns (stream Num); }\")?\nconst srv = grpc.server(schema)\nsrv.use(fn(call) {\n    if call.metadata[\"token\"] != \"s3cret\" { return nil, grpc.status(\"UNAUTHENTICATED\", \"bad token\") }\n})\nsrv.handle(\"Running\", fn(nums, call) {\n    let total = 0\n    for x in nums {\n        total = total + x.n\n        call.send({ n: total })                 // goes out before the next request\n    }\n})\nconst port = srv.listen(\"127.0.0.1:0\")?\nfg srv.serve()\n\nconst c = grpc.connect(\"127.0.0.1:\" + str(port), schema, { metadata: { token: \"s3cret\" } })?\nconst s = c.stream(\"Running\")?\nfor n in [5, 10, 20] {\n    s.send({ n: n })\n    print(\"total\", s.next()?.n)\n}\ns.end()\n\n// a stream of requests, piped in; the responses as a stream\nconst s2 = c.stream(\"Running\")?\nstream.range(1, 5).map(fn(i) { return { n: i } }).pipe(s2)\nprint(stream.from(s2).map(fn(m) { return m.n }).toList())\nsrv.close()",
    "output": "total 5\ntotal 15\ntotal 35\n[1, 3, 6, 10]",
    "outputTitle": "output"
   }
  ]
 },
 "mod-security": {
  "id": "mod-security",
  "group": "Web & network",
  "title": "fogu:security",
  "import": "import security from \"fogu:security\"",
  "intro": "Security and network auditing: TLS and certificates (rustls, x509-parser, rcgen), port scanning, DNS (own resolver: UDP with EDNS0, TCP fallback), HTTP security headers, password strength (zxcvbn), TOTP two-factor codes, secret scanning, Ed25519 signatures, IP ranges (ipnet) and rate limiting. Scan only hosts you are allowed to test.",
  "blocks": [
   {
    "api": [
     [
      "security.tls(host, { port = 443, sni, ca, alpn, timeout = 5s })",
      "map · error",
      "<code>{ valid, error, protocol, cipher, alpn, daysLeft, handshakeMs, chain }</code> — the chain is inspected even when it is not trusted."
     ],
     [
      "security.parseCert(pem | der) · security.selfSigned(names, { days = 365 })",
      "map · { cert, key }",
      "<code>subject commonName issuer names serial notBefore notAfter daysLeft expired selfSigned ca signature keyType keyBits sha256</code>."
     ],
     [
      "security.scan(host, ports = \"common\", { timeout = 500ms, concurrency = 200, banner = false })",
      "list · error",
      "TCP connect scan. Ports: an int, a list, a range (<code>1..1025</code>, end excluded), <code>\"22,80,8000-8100\"</code> (ends included) or <code>\"common\"</code> (about 50 well-known ports). <code>timeout</code>: per connection attempt (a duration or int ms); <code>concurrency</code>: attempts at a time (1–2000). A name with IPv4 and IPv6 addresses is scanned on IPv4. → only the <b>open</b> ports, ascending: <code>[{ port, service, banner }]</code> — <code>service</code> is the well-known name or nil, <code>banner</code> nil unless <code>banner: true</code> and the server sent something within 400 ms (first 256 bytes, trimmed). A name that does not resolve is an error value; closed or filtered ports are just left out."
     ],
     [
      "security.dns(name, type = \"A\", { server, timeout = 3s }) · security.reverseDns(ip, opts?)",
      "list · error",
      "<code>A AAAA MX TXT NS CNAME SOA CAA SRV PTR…</code> → <code>[{ type, value, ttl }]</code>. Servers: <code>server</code>, <code>$FOGU_DNS</code>, the system's, then 1.1.1.1/8.8.8.8."
     ],
     [
      "security.headers(url, { timeout })",
      "map · error",
      "HSTS, CSP, X-Content-Type-Options, X-Frame-Options, Referrer-Policy, Permissions-Policy → <code>{ grade, score, present, missing, warnings }</code> (leaky <code>server</code>, unsafe CSP, cookies without Secure/HttpOnly/SameSite…)."
     ],
     [
      "security.passwordStrength(pw, [userInputs])",
      "map",
      "<code>{ score 0..4, guesses, bits, crackTime, crackTimeOnline, warning, suggestions, estimator }</code> (zxcvbn). The same as <a href=\"#mod-password\"><code>password.strength</code></a>."
     ],
     [
      "security.totpSecret() · totp(secret, opts) · verifyTotp(secret, code, { window = 1 }) · otpauthUrl(secret, account, { issuer })",
      "",
      "RFC 6238 (SHA-1, 6 digits, 30 s); the URL goes into a QR code for authenticator apps."
     ],
     [
      "security.scanSecrets(text) · security.scanFiles(path)",
      "list",
      "AWS keys, GitHub/GitLab/Slack/Stripe/OpenAI/Anthropic tokens, private keys, JWTs, passwords in URLs, <code>password = \"…\"</code> → <code>[{ file?, rule, line, column, match }]</code> (redacted)."
     ],
     [
      "security.keypair() · sign(privateKey, msg) · verify(publicKey, msg, sig)",
      "",
      "Ed25519, base64 keys and signatures."
     ],
     [
      "security.constantTimeEq(a, b)",
      "bool",
      ""
     ],
     [
      "security.cidr(c) · inCidr(ip, c | [c]) · isPrivate(ip) · hosts(c, { limit })",
      "",
      ""
     ],
     [
      "security.rateLimiter(ratePerSecond, burst) → allow(key?, cost?) · remaining(key) · reset(key?)",
      "RateLimiter",
      "A token bucket per key (e.g. the client IP)."
     ]
    ],
    "example": "import security from \"fogu:security\"\nconst pair = security.selfSigned([\"localhost\", \"127.0.0.1\"], { days: 30 })\nconst cert = security.parseCert(pair.cert)?\nprint(cert.commonName, cert.names, cert.daysLeft, cert.selfSigned)\nprint(security.passwordStrength(\"password123\").score, security.passwordStrength(\"correct horse battery staple 9!\").score)\nconst secret = \"GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ\"\nprint(security.totp(secret, { time: 59, digits: 8 }), security.verifyTotp(secret, \"287082\", { time: 59 }))\nfor s in security.scanSecrets(\"aws_key = \\\"AKIAIOSFODNN7EXAMPLE\\\"\") { print(s) }\nconst k = security.keypair()\nprint(security.verify(k.publicKey, \"hello\", security.sign(k.privateKey, \"hello\")))\nprint(security.cidr(\"192.168.1.77/24\").network, security.inCidr(\"10.1.2.3\", \"10.0.0.0/8\"), security.isPrivate(\"8.8.8.8\"))\nconst rl = security.rateLimiter(1, 2)\nprint(rl.allow(\"ip\"), rl.allow(\"ip\"), rl.allow(\"ip\"))",
    "output": "localhost [localhost, 127.0.0.1] 29 true\n0 4\n94287082 true\n{column: 12, line: 1, match: AKIA…LE, rule: aws-access-key}\ntrue\n192.168.1.0 true false\ntrue true false",
    "outputTitle": "output"
   },
   {
    "example": "import security from \"fogu:security\"\nconst t = security.tls(\"example.com\")?\nprint(t.valid, t.protocol, t.daysLeft > 0, t.chain[0].issuer)\nprint(security.scan(\"127.0.0.1\", \"22,80,443,5432\")?)\nprint(security.dns(\"gmail.com\", \"MX\")?[0].type)\nconst h = security.headers(\"https://github.com\")?\nprint(h.grade, h.missing.map(fn(m) { return m.header }))",
    "output": "true TLSv1.3 true C=US, O=SSL Corporation, CN=Cloudflare TLS Issuing ECC CA 3\\n[{banner: nil, port: 22, service: ssh}]\\nMX\\nB [permissions-policy]",
    "outputTitle": "output (with network access)"
   }
  ]
 },
 "mod-websocket": {
  "id": "mod-websocket",
  "group": "Web & network",
  "title": "fogu:websocket",
  "import": "import websocket from \"fogu:websocket\"",
  "intro": "WebSocket client (<code>ws://</code>, <code>wss://</code>) and a standalone server; <code>fogu:ws</code> is the short name of the same module. The same connection object is used by <code>app.ws</code> in <code>fogu:web</code> and by <code>ws.upgrade</code> in an <code>http.serve</code> handler. Each connection runs on the shared runtime (no thread per connection): <code>next</code> and <code>accept</code> wait cooperatively and wake up when a message or a client arrives. A connection is a stream of its messages: <code>for m in ws</code>, <code>stream.from(ws)</code>, and <code>s.pipe(ws)</code> sends a <a class=\"underline\" href=\"#mod-stream\">stream</a> or a channel into it.",
  "blocks": [
   {
    "api": [
     [
      "import ws from \"fogu:ws\"",
      "",
      "The short name of this module: the same functions and connections (<code>ws.connect</code>, <code>ws.listen</code>, <code>ws.upgrade</code>)."
     ],
     [
      "websocket.connect(url, { headers, protocols, timeout, ca })",
      "WebSocket · error",
      "A rejected handshake (401, 404…) is an error value. <code>ca</code>: a certificate (PEM text or file) to trust for <code>wss://</code>, besides the system's (a self-signed server)."
     ],
     [
      "websocket.listen(port, { host, tls: { cert, key } })",
      "Server · error",
      "<code>port 0</code> picks a free port; <code>server.accept(timeout?)</code> → WebSocket, fields <code>port url</code>. <code>tls</code> serves <code>wss://</code> (PEM text or files; <code>tls.selfSigned([\"localhost\"])</code> for development)."
     ],
     [
      "ws.send(data)",
      "nil · error",
      "str → text frame, <a class=\"underline\" href=\"#values\">buffer</a> or list of bytes → binary frame, other values → JSON text."
     ],
     [
      "ws.next(timeout?)",
      "Message · nil",
      "<code>{ type: \"text\" | \"binary\", data, text, bytes, size, json() }</code>: <code>data</code> is a str for text frames and a buffer for binary ones, <code>text</code> always a str, <code>bytes</code> always a buffer. nil on timeout or when closed."
     ],
     [
      "for m in ws · for conn in server",
      "",
      "Every message until the connection closes (a network error ends the loop and stays in <code>ws.error</code>) · every client, as <code>accept()</code>."
     ],
     [
      "websocket.upgrade(req, (ws, req) => …, { protocols })",
      "response · error",
      "In an <a class=\"underline\" href=\"#mod-http\">http.serve</a> handler: return it to answer a request with <code>req.upgrade</code> (101); the function runs in its own task with the connection. <code>protocols</code>: the subprotocols accepted (default: the first the client offers). An error value when the request does not ask for a WebSocket."
     ],
     [
      "ws.tryNext() · ws.ping() · ws.close(code = 1000, reason)",
      "",
      "<code>tryNext</code>: a queued message or nil, without waiting."
     ],
     [
      "ws.open · ws.closeCode · ws.closeReason · ws.path · ws.url · ws.headers · ws.protocol · ws.pending · ws.error",
      "",
      "<code>pending</code>: messages queued; <code>error</code>: why the connection failed, or nil."
     ]
    ],
    "example": "import websocket from \"fogu:websocket\"\nconst server = websocket.listen(0)?\nfg fn() {\n    const conn = server.accept()?\n    while true {\n        const m = conn.next()?\n        if m == nil { break }\n        if m.type == \"binary\" {\n            conn.send(m.data)                   // a buffer: echoed as a binary frame\n        } else {\n            conn.send(`echo ${conn.path}: ${m.data}`)\n        }\n    }\n}()\nconst ws = websocket.connect(server.url + \"/room?x=1\")?\nws.send(\"hello\")\nprint(ws.next(2s)?.data)\nws.send({ kind: \"json\" })\nprint(ws.next(2s)?.data)\nws.send(bytes([1, 2, 255]))\nconst m = ws.next(2s)?\nprint(m.type, m.data, m.size, typeof(m.text))\nws.close()",
    "output": "echo /room?x=1: hello\necho /room?x=1: {\"kind\":\"json\"}\nbinary <buffer 3 bytes: 01 02 ff> 3 str",
    "outputTitle": "output"
   },
   {
    "h3": "Streams, channels and http.serve",
    "example": "import ws from \"fogu:ws\"\nimport http from \"fogu:http\"\nimport stream from \"fogu:stream\"\n\n// http.serve: answer the upgrade, the handler runs in its own task\nhttp.serve(18471, (req) => {\n    if !req.upgrade { return http.text(\"a WebSocket endpoint\") }\n    // each message, upper-cased, straight back: the socket is a stream\n    return ws.upgrade(req, (conn, r) => stream.from(conn).map((m) => m.data.upper()).pipe(conn))\n}, { quiet: true })?\n\nconst conn = ws.connect(\"ws://127.0.0.1:18471/shout\")?\n// a channel written by a task goes into the socket...\nconst lines = chan(8)\nfg fn() {\n    for w in [\"hello\", \"streams\", \"and channels\"] { lines <- w }\n    close(lines)\n}()\nprint(\"sent\", stream.from(lines).pipe(conn, { end: false })?)\n// ...and the answers come out of it as a stream\nfor text in stream.from(conn).map((m) => m.data).take(3) { print(text) }",
    "output": "sent 3\nHELLO\nSTREAMS\nAND CHANNELS",
    "outputTitle": "output"
   }
  ]
 },
 "mod-webrtc": {
  "id": "mod-webrtc",
  "group": "Web & network",
  "title": "fogu:webrtc",
  "import": "import webrtc from \"fogu:webrtc\"",
  "intro": "Peer-to-peer <b>data channels</b> (WebRTC) with other Fogu programs and with browsers, built on <a class=\"underline\" href=\"https://github.com/algesten/str0m\">str0m</a> (ICE, DTLS, SCTP; no media tracks). Each peer is a task on the shared runtime with one UDP socket per local address; <code>recv</code>, <code>accept</code> and <code>wait</code> wait cooperatively. Candidates are gathered before an offer or answer is made (host addresses, plus a STUN server-reflexive one), so one offer/answer exchange is enough; trickling with <code>on(\"candidate\")</code> / <code>addCandidate</code> works too. Signaling goes over <a class=\"underline\" href=\"#mod-web\">fogu:web</a> / <a class=\"underline\" href=\"#mod-websocket\">fogu:websocket</a> (rooms) or one HTTP POST. Not available on WebAssembly.",
  "blocks": [
   {
    "h3": "Peers and channels",
    "api": [
     [
      "webrtc.peer({ iceServers, hosts, port, disconnectTimeout = 15s })",
      "Peer · error",
      "<code>iceServers: [{ urls, username?, credential? }]</code> (default <code>stun:stun.l.google.com:19302</code>; <code>[]</code> for none — offline; TURN relays are not supported). <code>hosts</code>: local IPs to use (default: the default-route address and 127.0.0.1)."
     ],
     [
      "peer.channel(label, { ordered = true, maxRetransmits, maxPacketLifeTime, protocol, id })",
      "DataChannel · error",
      "Gets the open channel with that label, or creates one (before the offer, it goes into it; after the connection, it opens directly)."
     ],
     [
      "peer.createOffer() · peer.acceptOffer(sdp) · peer.acceptAnswer(sdp)",
      "str · error",
      "SDP text (a browser's <code>{ type, sdp }</code> is accepted too). An offer with no channel asked for opens one named <code>\"data\"</code>. Browser mDNS candidates (<code>*.local</code>) are skipped."
     ],
     [
      "peer.addCandidate(c) · peer.on(\"candidate\", fn(c))",
      "bool",
      "Trickle ICE: <code>c</code> is <code>\"candidate:…\"</code> or <code>{ candidate }</code>."
     ],
     [
      "peer.wait(state = \"connected\", timeout?)",
      "true · error",
      "States: <code>new connecting connected disconnected closed</code>; an error on timeout or when the peer closes first."
     ],
     [
      "peer.accept(timeout?)",
      "DataChannel · nil",
      "A channel the other side opened (nil on timeout or close)."
     ],
     [
      "peer.on(event, fn)",
      "",
      "<code>state(s)</code>, <code>connected()</code>, <code>channel(ch)</code>, <code>candidate(c)</code>, <code>close()</code> — each call in its own task."
     ],
     [
      "peer.state · peer.connected · peer.closed · peer.candidates · peer.addresses · peer.channels · peer.error · peer.close()",
      "",
      "A peer whose connection stays lost for <code>disconnectTimeout</code> closes."
     ],
     [
      "ch.send(str | buffer)",
      "nil · error",
      "str → text message, buffer / list of bytes → binary; queued until the channel opens. At most 128 KB per message (larger: an error value; split it)."
     ],
     [
      "ch.recv(timeout?) · for msg in ch · ch.tryRecv()",
      "str · buffer · nil",
      "nil on timeout or when the channel closes (which ends the <code>for</code>)."
     ],
     [
      "ch.on(\"open\" | \"message\" | \"close\", fn) · ch.wait(timeout?) · ch.close()",
      "",
      "With a <code>message</code> handler, messages go to it instead of <code>recv</code>."
     ],
     [
      "ch.label · ch.open · ch.closed · ch.ordered · ch.protocol · ch.pending · ch.buffered",
      "",
      ""
     ]
    ],
    "example": "import webrtc from \"fogu:webrtc\"\nconst opts = { iceServers: [], hosts: [\"127.0.0.1\"] }\nconst a = webrtc.peer(opts)?\nconst b = webrtc.peer(opts)?\nconst ch = a.channel(\"chat\")\na.acceptAnswer(b.acceptOffer(a.createOffer()?)?)?\na.wait(\"connected\", 5s)?\nconst other = b.accept(5s)\nch.send(\"hello\")\nprint(other.label, other.recv(5s))\nother.send(bytes([1, 2, 3]))\nprint(ch.recv(5s))\na.close()\nb.close()",
    "output": "chat hello\n<buffer 3 bytes: 01 02 03>",
    "outputTitle": "output"
   },
   {
    "h3": "Signaling",
    "title": "webrtc_chat.fg",
    "api": [
     [
      "webrtc.signaling(app, path = \"/rtc\")",
      "App",
      "A room-based signaling endpoint on a <code>fogu:web</code> app: a WebSocket at <code>path</code> relaying JSON <code>offer</code>/<code>answer</code>/<code>candidate</code> messages between the members of a room, and the browser client at <code>path/client.js</code>."
     ],
     [
      "webrtc.signalingServer(port, { host, path })",
      "App · error",
      "The same on its own app and port."
     ],
     [
      "webrtc.connect(signalUrl, room, opts?)",
      "Peer · error",
      "Joins the room and returns a connected peer whose first channel (<code>opts.label</code>, default <code>\"data\"</code>) is open: <code>peer.channel(\"data\")</code>. The first peer in a room waits (<code>opts.timeout</code>, default forever), the second calls. Also takes the <code>webrtc.peer</code> options, <code>channel</code> and <code>connectTimeout</code>."
     ],
     [
      "webrtc.serveHttp(app, path, fn(peer), opts?) · webrtc.connectHttp(url, opts?)",
      "App · Peer",
      "Signaling with one HTTP POST (offer in, answer out, <code>application/sdp</code>), like WHIP."
     ],
     [
      "webrtc.clientJs",
      "str",
      "The browser client: <code>FoguRTC.connect(url, room, { label, iceServers, channel })</code> and <code>FoguRTC.connectHttp(url)</code> resolve to <code>{ pc, channel, send, close }</code>."
     ]
    ],
    "example": "import webrtc from \"fogu:webrtc\"\nimport web from \"fogu:web\"\n\nconst app = web.app()\nwebrtc.signaling(app, \"/rtc\")           // the room endpoint + /rtc/client.js\napp.listen(3000)?\n\n// a Fogu peer waiting in room \"chat\"; a browser page joins with\n//   <script src=\"/rtc/client.js\"></script>\n//   const conn = await FoguRTC.connect(\"/rtc\", \"chat\")\n//   conn.channel.onmessage = (e) => console.log(e.data); conn.send(\"hi\")\nconst peer = webrtc.connect(\"ws://127.0.0.1:3000/rtc\", \"chat\")?\nconst ch = peer.channel(\"data\")\nfor msg in ch { ch.send(str(msg).upper()) }"
   }
  ]
 },
 "mod-net": {
  "id": "mod-net",
  "group": "Web & network",
  "title": "fogu:net",
  "import": "import net from \"fogu:net\"",
  "intro": "TCP and UDP sockets on the shared runtime: an operation that waits (<code>accept</code>, reads, writes, <code>recv</code>, <code>tcpConnect</code>) lets the other <code>fg</code> tasks run. Data is read as a <a class=\"underline\" href=\"#values\">buffer</a> (<code>read readExact readAll recv</code>) or as text (<code>readLine readText</code>); writes take a str, a buffer or a list of byte ints. Network failures are error values. Timeouts are durations or int milliseconds.",
  "blocks": [
   {
    "api": [
     [
      "net.tcpListen(\"host:port\", opts?)",
      "TcpListener · error",
      "Port 0 picks a free one. Options: <code>reusePort: true</code> (Linux, macOS, BSD) lets several listeners share the port — one per <code>sync.Worker</code> for a server on several cores, the kernel spreads the connections; <code>backlog</code> (default 1024). <code>accept(timeout?)</code> → TcpStream, <code>for conn in listener</code>, <code>setTimeout(d)</code>, <code>close()</code>; fields <code>addr localAddr port</code>."
     ],
     [
      "net.tcpConnect(\"host:port\", timeout?)",
      "TcpStream · error",
      ""
     ],
     [
      "stream.read(n = 64 KiB)",
      "buffer · nil · error",
      "What arrived (up to <code>n</code> bytes); <code>nil</code> at the end of the stream."
     ],
     [
      "stream.readExact(n) · stream.readAll()",
      "buffer · error",
      "Exactly <code>n</code> bytes · everything up to the end of the stream."
     ],
     [
      "stream.readLine() · stream.readText(n)",
      "str · nil · error",
      "A line without <code>\\n</code>/<code>\\r\\n</code> · up to <code>n</code> bytes as text; <code>nil</code> at the end of the stream."
     ],
     [
      "stream.write(data) · stream.writeLine(data)",
      "int · error",
      "Bytes written."
     ],
     [
      "stream.setTimeout(d) · stream.close()",
      "",
      "<code>setTimeout</code> bounds every later operation (a timeout is an error value)."
     ],
     [
      "stream.peer · stream.localAddr · stream.open",
      "",
      ""
     ],
     [
      "net.udpBind(\"host:port\")",
      "UdpSocket · error",
      "<code>sendTo(addr, data)</code>, <code>recvFrom(n?)</code> → <code>{ data, text, from, len }</code> (<code>data</code> is a buffer), <code>connect(addr)</code>, <code>send(data)</code>, <code>recv(n?)</code> → buffer, <code>setTimeout(d)</code>, <code>close()</code>; field <code>addr</code>."
     ],
     [
      "net.resolve(host)",
      "list · error",
      "IP addresses."
     ]
    ],
    "example": "import net from \"fogu:net\"\nconst server = net.tcpListen(\"127.0.0.1:0\")?\nfg fn() {\n    while true {\n        const conn = server.accept()?\n        fg fn() {                               // one task per connection\n            while true {\n                const data = conn.read()?       // a buffer · nil at end of stream\n                if data == nil { break }\n                conn.write(data)?\n            }\n            conn.close()\n        }()\n    }\n}()\n\nconst c = net.tcpConnect(server.addr, 2s)?\nc.setTimeout(2s)                                // bounds every later operation\nc.write(\"one\\ntwo\\n\")?\nprint(c.readLine()?, \"|\", c.readLine()?)\nc.write(bytes([0, 255, 10]))?\nconst raw = c.readExact(3)?\nprint(typeof(raw), raw.hex(), raw[1])\nc.close()\n\nconst a = net.udpBind(\"127.0.0.1:0\")?\nconst b = net.udpBind(\"127.0.0.1:0\")?\na.sendTo(b.addr, \"hello udp\")?\nconst p = b.recvFrom()?\nprint(p.text, p.len, typeof(p.data), p.from == a.addr)",
    "output": "one | two\nbuffer 00ff0a 255\nhello udp 9 buffer true",
    "outputTitle": "output"
   }
  ]
 },
 "mod-tls": {
  "id": "mod-tls",
  "group": "Web & network",
  "title": "fogu:tls",
  "import": "import tls from \"fogu:tls\"",
  "intro": "TLS over TCP (rustls): encrypted clients and servers with the same API as <a class=\"underline\" href=\"#mod-net\">fogu:net</a> — a <code>TlsStream</code> has every method of a <code>TcpStream</code> and a <code>TlsListener</code> works like a <code>TcpListener</code> (including <code>for conn in listener</code>). Certificates and keys are PEM text, a buffer or the path of a PEM file. HTTPS servers take the same <code>{ cert, key }</code> as the <code>tls</code> option of <code>app.listen</code> / <code>http.serve</code>.",
  "blocks": [
   {
    "api": [
     [
      "tls.connect(\"host:port\", { verify = true, ca, serverName, cert, key, alpn, timeout = 30s })",
      "TlsStream · error",
      "<code>ca</code>: the trusted certificates (default: the system's); <code>verify: false</code> accepts any (development only); <code>serverName</code> (alias <code>sni</code>): the name sent and checked (default: the host); <code>cert</code> + <code>key</code>: a client certificate (mutual TLS); <code>alpn</code>: a str or a list."
     ],
     [
      "tls.listen(\"host:port\", { cert, key, ca, clientAuth = \"require\", alpn, timeout = 10s })",
      "TlsListener · error",
      "<code>ca</code> asks clients for a certificate signed by it (<code>clientAuth: \"optional\"</code> lets clients without one in). Handshakes run in the background (bounded by <code>timeout</code>): <code>accept(timeout?)</code> returns finished connections only; fields <code>addr port failedHandshakes lastError</code>."
     ],
     [
      "stream.protocol · stream.cipher · stream.alpn · stream.serverName · stream.peerCert",
      "",
      "<code>TLSv1.3</code>, the cipher suite, the negotiated protocol, the SNI name, and the peer's certificate as <code>tls.parseCert</code> describes it (nil when there is none)."
     ],
     [
      "tls.upgrade(conn, clientOptions?) · tls.upgradeServer(conn, { cert, key, ... })",
      "TlsStream · error",
      "STARTTLS: starts TLS on a plain <code>TcpStream</code> (which is closed afterwards); data received but not read yet is an error."
     ],
     [
      "tls.selfSigned(names, { days = 365 })",
      "{ cert, key } · error",
      "A self-signed certificate (PEM) for development; names are DNS names or IPs."
     ],
     [
      "tls.parseCert(pem | der)",
      "map · error",
      "<code>subject commonName issuer names serial notBefore notAfter daysLeft expired selfSigned ca signature keyType keyBits sha256</code>."
     ]
    ],
    "example": "import tls from \"fogu:tls\"\nconst pair = tls.selfSigned([\"localhost\", \"127.0.0.1\"])?\nconst server = tls.listen(\"127.0.0.1:0\", { cert: pair.cert, key: pair.key })?\nfg fn() {\n    for conn in server {\n        conn.writeLine(\"hello \" + conn.readLine()?)?\n        conn.close()\n    }\n}()\nconst c = tls.connect(server.addr, { ca: pair.cert, serverName: \"localhost\" })?\nc.writeLine(\"tls\")?\nprint(c.readLine()?, c.protocol, c.peerCert.commonName)\nc.close()\nconst _, err = tls.connect(server.addr)       // the system roots do not trust it\nprint(typeof(err))",
    "output": "hello tls TLSv1.3 localhost\nerror",
    "outputTitle": "output"
   }
  ]
 },
 "mod-events": {
  "id": "mod-events",
  "group": "Messaging & events",
  "title": "fogu:events",
  "import": "import events from \"fogu:events\"",
  "intro": null,
  "blocks": [
   {
    "api": [
     [
      "events.EventEmitter()",
      "Emitter",
      ""
     ],
     [
      "e.on(event, fn) · e.once(event, fn)",
      "nil",
      "Listeners receive every emitted argument (declare them all)."
     ],
     [
      "e.off(event, fn?) · e.removeAll(event?)",
      "nil",
      ""
     ],
     [
      "e.emit(event, ...args)",
      "bool",
      "<code>true</code> when someone listened."
     ],
     [
      "e.listeners(event) · e.eventNames() · e.hasListeners(event)",
      "int · list · bool",
      "<code>listeners</code> is the number of listeners of the event (Node's <code>listenerCount</code>)."
     ]
    ],
    "example": "import events from \"fogu:events\"\nconst bus = events.EventEmitter()\nbus.on(\"order\", (id, total) => print(\"order\", id, \"total\", total))\nbus.once(\"order\", (id, total) => print(\"first order only:\", id))\nprint(bus.emit(\"order\", 1, 9.9))\nprint(bus.emit(\"order\", 2, 15))\nprint(bus.emit(\"nobody-listens\"), bus.eventNames())",
    "output": "order 1 total 9.9\nfirst order only: 1\ntrue\norder 2 total 15\ntrue\nfalse [order]",
    "outputTitle": "output"
   }
  ]
 },
 "mod-cron": {
  "id": "mod-cron",
  "group": "Messaging & events",
  "title": "fogu:cron",
  "import": "import cron from \"fogu:cron\"",
  "intro": "Jobs run when the program calls <code>cron.tick()</code> (typically in its main loop). <code>tick()</code> runs the jobs that are due one after the other and returns when they have ended: two runs of a job never overlap, and a job slower than its interval skips the runs it missed instead of queuing them. A <code>tick()</code> with nothing due costs one comparison, whatever the number of jobs.",
  "blocks": [
   {
    "api": [
     [
      "cron.every(interval, fn)",
      "CronJob",
      "A job every <code>interval</code> (duration, ms or a str like <code>\"2s\"</code>; at least 1 ms). The interval is measured on the monotonic clock: setting the system clock does not make the job late or early, and on Linux and macOS time the machine spends asleep does not count (a <code>schedule</code> job follows the calendar instead). Returns the job (below)."
     ],
     [
      "cron.schedule(expression, fn)",
      "CronJob",
      "5-field cron expression (<code>\"*/5 * * * *\"</code>), evaluated in <b>UTC</b>: each field is a list of <code>*</code>, <code>n</code> or <code>a-b</code>, each with an optional <code>/step</code>; month and weekday names (<code>JAN</code>, <code>MON-FRI</code>); weekday 7 is Sunday; the macros <code>@yearly @monthly @weekly @daily @hourly</code>. When both day of month and day of week are restricted, a day matches either (as in Vixie cron). An invalid expression, one that never matches a date (<code>0 0 31 2 *</code>) or <code>L W # ?</code> stops the program."
     ],
     [
      "cron.tick()",
      "int",
      "Runs the jobs that are due; returns how many ran."
     ],
     [
      "cron.list()",
      "list",
      "Job names (<code>every(10ms)</code>, the cron expression…)."
     ],
     [
      "cron.clear()",
      "nil",
      "Removes every job."
     ],
     [
      "cron.stop()",
      "nil",
      "Suspends every job: <code>tick()</code> runs nothing until <code>cron.start()</code>. The jobs stay registered."
     ],
     [
      "cron.start()",
      "nil",
      "Resumes after <code>stop()</code>. The runs missed meanwhile are not made up: each job waits its interval (or its next date) from now."
     ],
     [
      "cron.restart()",
      "nil",
      "Resumes, and every running job starts its wait over from now."
     ],
     [
      "cron.reset()",
      "nil",
      "Every job as if it had just been registered: running (also those stopped one by one), its wait starting now, <code>runs</code> back to 0."
     ],
     [
      "cron.running()",
      "bool",
      "False between <code>cron.stop()</code> and <code>cron.start()</code>."
     ],
     [
      "job.stop() · job.start() · job.restart() · job.reset()",
      "nil",
      "The same for one job: <code>stop</code> keeps it registered without running it; <code>start</code> runs it again, waiting from now (a job that is running keeps its cadence); <code>restart</code> starts its wait over from now; <code>reset</code> also puts <code>runs</code> back to 0. On a removed job they stop the program."
     ],
     [
      "job.remove()",
      "bool",
      "Removes the job; false when it was removed already. Fields: <code>job.name</code>, <code>job.running</code> (false while it or the scheduler is stopped), <code>job.runs</code> (how many times it ran), <code>job.removed</code>."
     ]
    ],
    "example": "import cron from \"fogu:cron\"\nimport time from \"fogu:time\"\nlet beats = 0\ncron.every(10ms, () => { beats = beats + 1 })\ncron.schedule(\"0 3 * * *\", () => print(\"nightly backup\"))\nfor i in 0..6 {\n    cron.tick()\n    time.delay(10ms)\n}\nprint(beats >= 3, cron.list())\n\nconst job = cron.every(10ms, () => { beats = beats + 100 })\njob.stop()                               // registered, but it does not run\ntime.delay(15ms)\ncron.tick()\nprint(beats < 100, job.running, job.runs)\njob.start()                              // waits its interval from now\ntime.delay(15ms)\ncron.tick()\nprint(beats >= 100, job.runs)\ncron.stop()                              // every job\nprint(cron.running(), job.running)\ncron.clear()",
    "output": "true [every(10ms), schedule(0 3 * * *)]\ntrue false 0\ntrue 1\nfalse false",
    "outputTitle": "output"
   }
  ]
 },
 "mod-nats": {
  "id": "mod-nats",
  "group": "Messaging & events",
  "title": "fogu:nats",
  "import": "import nats from \"fogu:nats\"",
  "intro": "NATS core protocol plus JetStream (streams, acknowledged publishing, pull consumers).",
  "blocks": [
   {
    "api": [
     [
      "nats.connect(url | { url, user, pass, token, name, timeout })",
      "Nats · error",
      "<code>nats://[user:pass@|token@]host:4222</code>, default <code>$NATS_URL</code>."
     ],
     [
      "nc.publish(subject, data?, { headers, reply })",
      "nil · error",
      "<code>data</code>: str, or any value as JSON."
     ],
     [
      "nc.subscribe(subject, { queue, max })",
      "Subscription",
      "Wildcards <code>*</code> and <code>&gt;</code>; queue groups split the messages."
     ],
     [
      "sub.next(timeout?) · sub.tryNext() · sub.unsubscribe()",
      "Message · nil",
      ""
     ],
     [
      "nc.request(subject, data?, { timeout, headers })",
      "Message · error",
      "No responders → error value."
     ],
     [
      "nc.flush() · nc.close() · nc.connected · nc.server",
      "",
      ""
     ],
     [
      "msg.subject · .data · .headers · .reply · .json() · .respond(data)",
      "",
      ""
     ]
    ]
   },
   {
    "h3": "JetStream",
    "api": [
     [
      "nc.jetstream({ prefix, timeout })",
      "JetStream",
      ""
     ],
     [
      "js.addStream({ name, subjects, storage, max_msgs, max_age, … })",
      "map · error",
      "NATS stream config (snake_case keys)."
     ],
     [
      "js.updateStream(cfg) · js.streamInfo(name) · js.deleteStream(name) · js.purgeStream(name)",
      "",
      ""
     ],
     [
      "js.publish(subject, data, { msgId, headers, timeout })",
      "{ stream, seq, duplicate }",
      "<code>msgId</code> deduplicates."
     ],
     [
      "js.consumer(stream, { durable, filter, ackWait, deliver, maxDeliver })",
      "Consumer · error",
      "A durable pull consumer."
     ],
     [
      "consumer.fetch(batch = 1, expires = 5s)",
      "list",
      "Up to <code>batch</code> messages."
     ],
     [
      "msg.ack() · msg.nak(delay?) · msg.term() · msg.inProgress()",
      "nil",
      "<code>msg.seq</code>, <code>msg.delivered</code>, <code>msg.stream</code>."
     ]
    ]
   },
   {
    "example": "import nats from \"fogu:nats\"\nconst nc = nats.connect(\"nats://127.0.0.1:4222\")?\nconst sub = nc.subscribe(\"orders.*\")\nnc.publish(\"orders.created\", { id: 1 })\nprint(sub.next(1s)?.json())\n\nconst svc = nc.subscribe(\"math.double\")\nfg fn() { const req = svc.next()?; req.respond(str(int(req.data) * 2)) }()\nprint(nc.request(\"math.double\", \"21\")?.data)\n\nconst js = nc.jetstream()\njs.addStream({ name: \"TASKS\", subjects: [\"tasks.>\"] })?\nprint(js.publish(\"tasks.email\", { to: \"ana@x.com\" }, { msgId: \"t1\" })?)\nconst c = js.consumer(\"TASKS\", { durable: \"workers\" })?\nfor msg in c.fetch(10, 1s)? { print(msg.subject, msg.seq); msg.ack() }",
    "output": "{id: 1}\n42\n{duplicate: false, seq: 1, stream: TASKS}\ntasks.email 1",
    "outputTitle": "output (with a NATS server, -js)"
   },
   {
    "h3": "fogu() — the high-level layer",
    "text": "The same API as the usual <code>nats.js</code> wrapper (KV stores, <code>sub</code>/<code>pub</code> with handlers, services with auth, commands); it interoperates with it — same KV buckets, same <code>service:&lt;name&gt;</code> subjects and error payloads. Data: nil is sent empty, a string as is, the rest as JSON; received data is parsed as JSON when it can be. Handlers run as <code>fg</code> tasks.",
    "api": [
     [
      "nats.fogu(url | config) · nc.fogu()",
      "NatsFogu · error",
      "Connects (or wraps an open connection)."
     ],
     [
      "f.store.createKV(name, fn?(entry), { history = 5, ttl })",
      "NatsKv · error",
      "A JetStream KV bucket (<code>KV_name</code>). With <code>fn</code>: a watch — the last value of each key, then every change: <code>{ bucket, key, value, operation: PUT|DEL|PURGE, revision }</code>; returning <code>false</code> stops it."
     ],
     [
      "f.store.kv(name) → create(key, data) · set · get · del · keys",
      "",
      "<code>create</code> → false when the key exists. Using a store before <code>createKV</code> is an error value."
     ],
     [
      "f.sub({ topic }, fn(data), { queue }) · f.pub({ topic }, data)",
      "nil",
      ""
     ],
     [
      "f.service(name, fn(input), auth?(headers), { queue })",
      "nil",
      "On <code>service:name</code>. <code>headers.get(n) · has(n)</code>. A falsy auth answers <code>{ error: \"unauthorized\", data: nil }</code>; a failing handler <code>{ error: \"internal_error\", data: nil }</code>; <code>nil</code> answers <code>{}</code>."
     ],
     [
      "f.command(name, data = {}, headers = {}, { timeout = 5000 ms })",
      "value · error",
      "No service → error value."
     ],
     [
      "f.connect(newConfig?) · f.close() · f.connection",
      "",
      "<code>connection</code> is the underlying <code>Nats</code>."
     ]
    ],
    "example": "import nats from \"fogu:nats\"\nconst f = nats.fogu(\"nats://127.0.0.1:4222\")?\nf.store.createKV(\"config\", fn(e) { print(\"watch\", e.operation, e.key, e.value) })?\nconst kv = f.store.kv(\"config\")\nkv.set(\"theme\", { dark: true })?\nprint(kv.get(\"theme\")?, kv.create(\"theme\", 1)?, kv.keys()?)\nf.sub({ topic: \"orders.*\" }, fn(data) { print(\"order\", data) })\nf.pub({ topic: \"orders.new\" }, { id: 1 })\nf.service(\"math.double\", fn(x) { return x * 2 }, fn(h) { return h.get(\"token\") == \"s3cret\" })\nprint(f.command(\"math.double\", 21, { token: \"s3cret\" })?)\nprint(f.command(\"math.double\", 21)?)",
    "output": "watch PUT theme {dark: true}\n{dark: true} false [theme]\norder {id: 1}\n42\n{data: nil, error: unauthorized}",
    "outputTitle": "output (with nats-server -js)"
   }
  ]
 },
 "mod-rabbitmq": {
  "id": "mod-rabbitmq",
  "group": "Messaging & events",
  "title": "fogu:rabbitmq",
  "import": "import rabbitmq from \"fogu:rabbitmq\"",
  "intro": "RabbitMQ (AMQP 0-9-1, own client on the runtime's networking; <code>amqps://</code> uses TLS). Publishing waits for the broker's confirmation. A channel closed by an error (for example declaring a queue with other options) is reopened on the next call.",
  "blocks": [
   {
    "api": [
     [
      "rabbitmq.connect(url?)",
      "RabbitMQ · error",
      "<code>amqp://user:pass@host:5672/vhost</code>, default <code>$AMQP_URL</code>."
     ],
     [
      "mq.exchange(name, kind = \"direct\", { durable, autoDelete, internal, arguments })",
      "nil · error",
      "<code>direct fanout topic headers</code>."
     ],
     [
      "mq.queue(name = \"\", { durable, exclusive, autoDelete, ttl, maxLength, deadLetter, passive })",
      "{ name, messages, consumers }",
      "\"\" gives a server-named queue."
     ],
     [
      "mq.bind(queue, exchange, key = \"\") · mq.unbind(…)",
      "nil · error",
      ""
     ],
     [
      "mq.publish(exchange, key, data, { persistent, headers, contentType, correlationId, replyTo, messageId, expiration, priority, mandatory })",
      "nil · error",
      "Maps are sent as JSON."
     ],
     [
      "mq.send(queue, data, opts?)",
      "nil · error",
      "Through the default exchange."
     ],
     [
      "mq.get(queue, { noAck })",
      "Message · nil",
      ""
     ],
     [
      "mq.consume(queue, { prefetch = 10, noAck, exclusive, tag })",
      "Consumer",
      "<code>next(timeout?)</code>, <code>tryNext()</code>, <code>cancel()</code>."
     ],
     [
      "msg.data · .json() · .routingKey · .exchange · .headers · .redelivered · …",
      "",
      "Properties: <code>contentType correlationId replyTo messageId type persistent</code>."
     ],
     [
      "msg.ack() · msg.nack({ requeue = true }) · msg.reject({ requeue })",
      "nil",
      ""
     ],
     [
      "mq.purge(queue) · mq.deleteQueue(name) · mq.deleteExchange(name) · mq.close()",
      "",
      ""
     ]
    ],
    "example": "import rabbitmq from \"fogu:rabbitmq\"\nconst mq = rabbitmq.connect(\"amqp://guest:guest@127.0.0.1:5672/%2f\")?\nmq.exchange(\"shop\", \"topic\", { durable: true })?\nmq.queue(\"emails\", { durable: true })?\nmq.bind(\"emails\", \"shop\", \"order.*\")?\nmq.publish(\"shop\", \"order.created\", { id: 7 }, { persistent: true })?\nconst worker = mq.consume(\"emails\", { prefetch: 5 })?\nconst msg = worker.next(2s)?\nprint(msg.routingKey, msg.json(), msg.persistent)\nmsg.ack()",
    "output": "order.created {id: 7} true",
    "outputTitle": "output (with RabbitMQ)"
   }
  ]
 },
 "mod-mqtt": {
  "id": "mod-mqtt",
  "group": "Messaging & events",
  "title": "fogu:mqtt",
  "import": "import mqtt from \"fogu:mqtt\"",
  "intro": "MQTT 3.1.1 and 5 (own client on the runtime's networking) with automatic reconnection (subscriptions are restored). QoS 0/1/2, retained messages, wills; with <code>version: 5</code> also message properties, subscription options and reason codes.",
  "blocks": [
   {
    "api": [
     [
      "mqtt.connect(url?, { clientId, username, password, keepAlive, clean = true, will, timeout, version = 3, sessionExpiry })",
      "Mqtt · error",
      "<code>mqtt://</code> or <code>mqtts://</code>; <code>will: { topic, payload, qos, retain }</code>; <code>version: 5</code> speaks MQTT 5. A refused connection is an error with the broker's reason."
     ],
     [
      "m.publish(topic, data, { qos = 0, retain })",
      "nil · error",
      "QoS 1/2 wait for the broker's acknowledgement."
     ],
     [
      "MQTT 5 publish options: { contentType, responseTopic, correlationData, messageExpiry, userProperties }",
      "",
      "Ignored on 3.1.1."
     ],
     [
      "m.subscribe(filter | [filters], { qos, noLocal, retainAsPublished, retainHandling }) · m.unsubscribe(…)",
      "nil · error",
      "<code>+</code> one level, <code>#</code> the rest; the last three are MQTT 5."
     ],
     [
      "m.next(timeout?) · m.tryNext()",
      "Message · nil",
      "<code>{ topic, data, qos, retain, json(), matches(filter) }</code>; MQTT 5 adds <code>contentType responseTopic correlationData messageExpiry userProperties</code>."
     ],
     [
      "m.connected · m.clientId · m.version · m.subscriptions · m.close()",
      "",
      ""
     ],
     [
      "mqtt.matches(filter, topic)",
      "bool",
      ""
     ]
    ],
    "example": "import mqtt from \"fogu:mqtt\"\nconst m = mqtt.connect(\"mqtt://127.0.0.1:1883\", { clientId: \"monitor\" })?\nm.subscribe(\"home/+/temperature\", { qos: 1 })?\nm.publish(\"home/kitchen/temperature\", \"21.5\", { qos: 1, retain: true })?\nconst msg = m.next(2s)?\nprint(msg.topic, msg.data, msg.qos, msg.matches(\"home/#\"))\nprint(mqtt.matches(\"a/+/c\", \"a/b/c\"))",
    "output": "home/kitchen/temperature 21.5 1 true\ntrue",
    "outputTitle": "output (with an MQTT broker)"
   }
  ]
 },
 "mod-broker": {
  "id": "mod-broker",
  "group": "Messaging & events",
  "title": "fogu:broker",
  "import": "import broker from \"fogu:broker\"   // also \"fogu:mq\"",
  "intro": "The Fogu broker inside the runtime: key/value store with TTLs, channels, pub/sub with wildcard topics (<code>chat.*</code>, <code>chat.**</code>), RPC (<code>act</code>/<code>call</code>), API keys with scoped permissions, persistence (SurrealKV), clusters and a web management UI (<code>b.admin</code>). It speaks the FoguMQ wire protocol, so the Bun, Go, Rust and Python clients (<code>fogu/client/</code>) and <a class=\"underline\" href=\"#mod-fogumq\">fogu:fogumq</a> talk to it. The inline client has the same API as a fogumq client, over an in-memory pipe.",
  "blocks": [
   {
    "api": [
     [
      "broker.start(addr = \"127.0.0.1:7222\", { token, db, node, peers, secret, log, purgeEvery = 60s })",
      "Broker · error",
      "<code>token</code>: the root token (default <code>$FOGU_ROOT_TOKEN</code> or a random one). <code>db</code>: a SurrealKV folder (KV and API keys survive restarts, written in order by a background writer); in memory without it. A redb file of an earlier version is converted (kept as <code>&lt;db&gt;.redb.bak</code>). Also <code>broker.broker(…)</code> / <code>mq.broker(…)</code>."
     ],
     [
      "b.client({ token, requestTimeout })",
      "FoguMQ",
      "The inline client (root by default): <code>kv</code>, <code>channel(n).join/send/onMessage/sub/pub/act/call</code>, <code>apikeys</code>."
     ],
     [
      "b.admin(port | \"host:port\", { user = \"admin\", password = b.token, host, title, theme })",
      "{ url, port } · error",
      "The management UI (fogu:web + <a class=\"underline\" href=\"#mod-topcoat\">fogu:topcoat</a>): a sign-in page (session cookie; HTTP basic auth also works for scripts), a live overview with traffic per second and trend lines, channels with their members, a key-value browser/editor and API keys (create, copy the token once, revoke), light/dark themes. <code>theme</code>: <code>system</code> (default), <code>light</code>, <code>dark</code>. Keep the program alive with <code>Fogu.signal.wait()</code>."
     ],
     [
      "b.inspect() · b.keys({ prefix, limit = 200 })",
      "map · list",
      "<code>inspect</code>: <code>{ node, address, started, clients, channels: [{ name, members }], topics: [{ pattern, subscribers }], actions, remoteActions: [{ method, node }], peers, keys, apiKeys, messages, publications, calls, pendingCalls, persistent }</code>. <code>keys</code> → <code>[{ key, value, ttl }]</code> (ttl in seconds)."
     ],
     [
      "b.stats() · b.close() · b.url · b.address · b.port · b.node · b.token",
      "",
      "<code>stats()</code>: <code>{ node, clients, channels, topics, actions, remoteActions, peers, keys }</code>. <code>close()</code> ends every connection and releases the db."
     ],
     [
      "broker.connect(url, opts)",
      "FoguMQ · error",
      "A remote broker (same as <code>fogumq.connect</code>)."
     ],
     [
      "cluster: { node, peers: [addr…], secret }",
      "",
      "Nodes link to the <code>peers</code> they are given (one side is enough) and authenticate with <code>secret</code> (default: the token). Channel messages and publications reach every node; <code>call</code> goes to the node that registered the method; KV writes made while the nodes are linked are copied to every node (last write wins; <code>incr</code> is atomic per node; there is no catch-up of older keys)."
     ]
    ],
    "example": "import broker from \"fogu:broker\"\nconst b = broker.start(\"127.0.0.1:0\", { token: \"root1\", node: \"n1\" })?\nconst c = b.client()\nc.kv.set(\"visits\", 10)?\nprint(c.kv.incr(\"visits\")?)\nconst room = c.channel(\"chat\")\nconst svc = room.act(\"add\")?\nfg fn() {\n    while true {\n        const r, err = svc.next()\n        if err != nil { break }          // the broker closed\n        r.reply(r.params.a + r.params.b)\n    }\n}()\nprint(room.call(\"add\", { a: 1, b: 2 })?)\nconst sub = room.sub(\"news\")?\nroom.pub(\"news\", { id: 1 })?\nprint(sub.next(1s))\n\n// a second node: RPC, publications and KV writes cross the link\nconst n2 = broker.start(\"127.0.0.1:0\", { token: \"root1\", node: \"n2\", peers: [b.address] })?\nFogu.sleep(300ms)\nconst c2 = n2.client()\nc.kv.set(\"shared\", \"from n1\")?          // written while the nodes are linked\nFogu.sleep(100ms)\nprint(c2.channel(\"chat\").call(\"add\", { a: 20, b: 22 })?, c2.kv.get(\"shared\")?)\nprint(n2.stats().remoteActions)\nn2.close()\nb.close()",
    "output": "11\n3\n{data: {id: 1}, topic: chat/news}\n42 from n1\n[chat/add]",
    "outputTitle": "output"
   }
  ]
 },
 "mod-kafka": {
  "id": "mod-kafka",
  "group": "Messaging & events",
  "title": "fogu:kafka",
  "import": "import kafka from \"fogu:kafka\"",
  "intro": "Apache Kafka (and Redpanda) in pure Rust (rskafka): topics, producing and consuming, compression, TLS and SASL. Values: a string is sent as UTF-8, other values as JSON; received records have <code>value</code> as text. Without a <code>partition</code>, records with a key go to <code>hash(key) % partitions</code> (same key, same order), the others round-robin. Consumers keep their own offsets — Kafka consumer groups (coordinated rebalancing, offsets stored in Kafka) are not supported.",
  "blocks": [
   {
    "api": [
     [
      "kafka.connect(brokers, { clientId, tls: true | { ca }, sasl: { mechanism, username, password }, timeout = 10s })",
      "Kafka · error",
      "<code>brokers</code>: a list or <code>\"h1:9092,h2:9092\"</code>. SASL: <code>PLAIN SCRAM-SHA-256 SCRAM-SHA-512</code>."
     ],
     [
      "k.topics() · k.createTopic(name, { partitions = 1, replication = 1 }) · k.deleteTopic(name) · k.offsets(topic)",
      "",
      "<code>createTopic</code> → false if it existed; <code>offsets</code> → <code>{ partition: { earliest, latest } }</code>."
     ],
     [
      "k.send(topic, value, { key, headers, partition, compression })",
      "{ partition, offset } · error",
      "<code>compression</code>: <code>none gzip lz4 snappy zstd</code>."
     ],
     [
      "k.sendBatch(topic, [value | { value, key, headers }], { partition, compression })",
      "list · error",
      ""
     ],
     [
      "k.consumer(topic, { from = \"latest\" | \"earliest\" | offset, partitions, maxWait = 500ms, maxBytes })",
      "KafkaConsumer · error",
      ""
     ],
     [
      "c.next(timeout = 1s) · c.poll(timeout = 1s) · c.seek(partition, offset) · c.offsets · c.close()",
      "",
      "<code>next</code> → a record or nil; <code>poll</code> → the records that arrived."
     ],
     [
      "record.topic · partition · offset · key · value · headers · timestamp · json() · bytes()",
      "",
      ""
     ]
    ],
    "example": "import kafka from \"fogu:kafka\"\nconst k = kafka.connect([\"localhost:9092\"])?\nk.createTopic(\"orders\", { partitions: 3 })?\nconst c = k.consumer(\"orders\", { from: \"earliest\" })?\nprint(k.send(\"orders\", { id: 1, total: 9.5 }, { key: \"client-7\", headers: { source: \"fogu\" } })?)\nconst r = c.next(3s)?\nprint(r.key, r.json(), r.headers)",
    "output": "{offset: 0, partition: 2}\\nclient-7 {id: 1, total: 9.5} {source: fogu}",
    "outputTitle": "output (with Kafka 3.9)"
   }
  ]
 },
 "mod-fogumq": {
  "id": "mod-fogumq",
  "group": "Messaging & events",
  "title": "fogu:fogumq",
  "import": "import fogumq from \"fogu:fogumq\"",
  "intro": "Client of the Fogu broker (binary protocol, JSON payloads): key/value store, channels, pub/sub, RPC and API keys. Methods that wait for the server let the other <code>fg</code> tasks run.",
  "blocks": [
   {
    "api": [
     [
      "fogumq.connect(\"fogu://token@host:port\", { timeout, requestTimeout })",
      "FoguMQ · error",
      "Fields <code>connected authenticated isRoot url</code>; <code>ping() close()</code>."
     ],
     [
      "mq.kv.get(key) · set(key, value, ttl?) · del(key) · exists(key) · incr(key, n?) · decr(key, n?)",
      "value · error",
      "<code>get</code> gives nil for a missing key."
     ],
     [
      "mq.channel(name)",
      "Channel",
      "<code>join(alias?) leave() send(data) members() list()</code>."
     ],
     [
      "channel.onMessage()",
      "Listener",
      "<code>next(timeout?)</code> → <code>{ channel, data, ... }</code>; <code>tryNext() close()</code>."
     ],
     [
      "channel.subscribe(topic) · channel.publish(topic, data)",
      "Subscription · error",
      "Topics live under the channel: <code>name/topic</code>. Short forms: <code>sub</code>, <code>pub</code>."
     ],
     [
      "channel.act(method)",
      "Service · error",
      "<code>next()</code> → Request with <code>method params reply(result) fail(msg)</code>."
     ],
     [
      "channel.call(method, params?, timeout?)",
      "value · error",
      ""
     ],
     [
      "mq.apikeys.create(name, { channels, kv, topics, rpc }) · delete(id) · get(id) · list()",
      "value · error",
      "Root token only."
     ]
    ],
    "example": "import fogumq from \"fogu:fogumq\"\nconst mq = fogumq.connect(Fogu.env.FOGUMQ_URL)?\nmq.kv.set(\"visits\", 1)?\nprint(mq.kv.incr(\"visits\")?)\nconst room = mq.channel(\"calc\")\nconst svc = room.act(\"sum\")?\nfg fn() { const r = svc.next(); r.reply(r.params.reduce((a, n) => a + n, 0)) }()\nprint(room.call(\"sum\", [1, 2, 3])?)",
    "output": "2\n6",
    "outputTitle": "output (with a Fogu broker)"
   }
  ]
 },
 "mod-foguMQ-client": {
  "id": "mod-foguMQ-client",
  "group": "Messaging & events",
  "title": "fogu:foguMQ-client",
  "import": "import mqc from \"fogu:foguMQ-client\"",
  "intro": "Client of the FlowMQ v6 wire protocol (length-prefixed binary frames): numbered channels, pub/sub with wildcard topics (<code>*</code> one token, <code>&gt;</code> the rest), RPC, job queues and API keys. Each method sends exactly one protocol frame. The socket runs on the shared I/O runtime; methods that wait for the broker let the other <code>fg</code> tasks run, so one task can answer the requests another makes. Messages, requests and jobs are queued in <code>Subscription</code> / <code>Service</code> / <code>Worker</code> objects. Network and broker failures are <code>error</code> values. Payloads: a str is sent as is, any other value as JSON; received payloads are strs (use <code>json.parse</code>). <code>FLOWMQ_DEBUG=1</code> prints protocol errors to stderr.",
  "blocks": [
   {
    "h3": "Connection and channels",
    "api": [
     [
      "mqc.connect(\"flowmq://token@host:7222?namespace=…\", { timeout, requestTimeout, clientId, autoReconnect })",
      "FoguMQClient · error",
      "URL query: <code>clientId namespace requestTimeout connectTimeout reconnectBackoff</code> (ms) <code>maxFrame maxChannels autoReconnect</code>. Defaults: port 7222, timeouts 5s. With <code>autoReconnect</code> the client reconnects and re-opens its channels, subscriptions, services and workers."
     ],
     [
      "mq.connected · namespace · authMode · keyId · sessionId · url",
      "",
      "From the broker's HELLO_OK. <code>authMode</code>: <code>master</code>, an API key mode, or <code>unknown</code>."
     ],
     [
      "mq.channelOpen(ch) · mq.channelClose(ch)",
      "nil · error",
      "Channels are ints 1..65535 and must be open before use; opening one twice is an error."
     ],
     [
      "mq.close()",
      "nil",
      "Sends CLOSE and ends the connection."
     ]
    ]
   },
   {
    "h3": "Pub/sub",
    "api": [
     [
      "mq.subscribe(ch, pattern, group?)",
      "Subscription · error",
      "<code>next(timeout?)</code> → <code>{ topic, group, data }</code> (nil after the timeout); <code>tryNext()</code>; fields <code>pattern group channel pending</code>; <code>close()</code> unsubscribes."
     ],
     [
      "mq.unsubscribe(ch, pattern, group?)",
      "nil · error",
      ""
     ],
     [
      "mq.publish(ch, topic, data)",
      "nil · error",
      "Fire and forget."
     ],
     [
      "mq.publishSync(ch, topic, data)",
      "nil · error",
      "Waits for the broker's ACK."
     ]
    ]
   },
   {
    "h3": "RPC",
    "api": [
     [
      "mq.serve(ch, service, topic)",
      "Service · error",
      "<code>next(timeout?)</code> → Request with <code>service topic data answered</code> and <code>reply(data) fail(msg)</code>. A request dropped without an answer fails on the caller's side. <code>close()</code> unserves."
     ],
     [
      "mq.unserve(ch, service, topic)",
      "nil · error",
      ""
     ],
     [
      "mq.request(ch, service, topic, data)",
      "str · error",
      "The reply payload; a <code>fail</code> or a missing handler is a broker error."
     ]
    ]
   },
   {
    "h3": "Job queues",
    "api": [
     [
      "mq.registerWorker(ch, queue, { filter = \">\", prefetch = 1, visibility = 30s })",
      "Worker · error",
      "<code>next(timeout?)</code> → Job with <code>id attempt deadline queue type data channel done</code>. <code>close()</code> sends WORKER_OFF."
     ],
     [
      "job.ack() · job.nack({ requeue = true, delay, reason }) · job.extend(duration)",
      "nil",
      "A job dropped without an answer is nacked and requeued."
     ],
     [
      "mq.workerOff(ch, queue)",
      "nil · error",
      ""
     ],
     [
      "mq.enqueue(ch, queue, type, data, { jobId, priority, delay, retries, ttl })",
      "{ jobId, seq } · error",
      "<code>delay</code> and <code>ttl</code>: durations or ms."
     ]
    ]
   },
   {
    "h3": "API keys",
    "api": [
     [
      "mq.apikeyCreate(ch, name, permissions, labels?)",
      "{ id, token, permissions } · error",
      "<code>permissions</code> is sent as JSON, e.g. <code>{ channels, services, queues, publish, subscribe, worker, enqueue }</code>; the key is created in the client's namespace."
     ],
     [
      "mq.apikeyRevoke(ch, id) · mq.apikeyGet(ch, id) · mq.apikeyList(ch)",
      "nil · str · str · error",
      "<code>get</code>/<code>list</code> return the broker's JSON text. All API key operations need a master token."
     ]
    ],
    "example": "import mqc from \"fogu:foguMQ-client\"\nimport json from \"fogu:json\"\nconst mq = mqc.connect(Fogu.env.FLOWMQ_URL)?\nmq.channelOpen(1)?\nmq.channelOpen(2)?\nconst sub = mq.subscribe(2, \"orders.>\")?\nmq.publishSync(1, \"orders.created\", { id: 42 })?\nprint(json.parse(sub.next(2s).data))\nconst svc = mq.serve(2, \"users\", \"get\")?\nfg fn() { const r = svc.next(); r.reply(\"user \" + r.data) }()\nprint(mq.request(1, \"users\", \"get\", \"42\")?)\nconst jobs = mq.registerWorker(2, \"emails\")?\nmq.enqueue(1, \"emails\", \"welcome\", \"ana@example.com\")?\nconst job = jobs.next(5s)\nprint(job.type, job.data)\njob.ack()\nmq.close()",
    "output": "{id: 42}\nuser 42\nwelcome ana@example.com",
    "outputTitle": "output (with a FlowMQ v6 broker)"
   }
  ]
 },
 "mod-bullmq": {
  "id": "mod-bullmq",
  "group": "Messaging & events",
  "title": "fogu:bullmq",
  "import": "import bullmq from \"fogu:bullmq\"",
  "intro": "Job queues on Redis, wire-compatible with <a class=\"underline\" href=\"https://docs.bullmq.io\">BullMQ</a> for Node.js v5 (on the <code>bullmq-rs</code> crate): Fogu and Node producers and workers can share the same queues, and dashboards such as Bull Board see them. The worker owns locks, stalled-job recovery, retries with backoff, concurrency and rate limits; each job is handed to the program, which finishes it with <code>complete</code> or <code>fail</code>. Redis failures are <code>error</code> values.",
  "blocks": [
   {
    "h3": "Queue",
    "api": [
     [
      "bullmq.queue(name, { connection, prefix = \"bull\" })",
      "BullQueue · error",
      "<code>connection</code> is a <code>redis://</code> / <code>rediss://</code> URL (default <code>$REDIS_URL</code> or <code>redis://127.0.0.1:6379</code>)."
     ],
     [
      "q.add(name, data, opts?)",
      "job · error",
      "Options: <code>delay attempts backoff: { type: \"fixed\" | \"exponential\", delay, max } priority jobId ttl deduplication: { id, ttl }</code>."
     ],
     [
      "q.addBulk([{ name, data, opts }])",
      "list · error",
      ""
     ],
     [
      "q.getJob(id) · q.getJobs(states, start = 0, end = -1, asc = false)",
      "job | nil · list",
      "A job: <code>{ id name data state timestamp attemptsMade progress processedOn finishedOn failedReason returnvalue opts }</code>."
     ],
     [
      "q.counts() · q.count()",
      "map · int",
      "Per state: <code>wait active delayed prioritized completed failed paused waiting-children</code>."
     ],
     [
      "q.upsertJobScheduler(id, { every | pattern, tz, limit, immediately }, { name, data, opts })",
      "job · error",
      "Repeatable jobs (cron <code>pattern</code> or <code>every</code> duration)."
     ],
     [
      "q.removeJobScheduler(id)",
      "bool · error",
      ""
     ],
     [
      "q.pause() · resume() · isPaused() · drain() · remove(id) · clean(grace, limit, state) · obliterate({ force }) · getJobLogs(id)",
      "",
      ""
     ]
    ]
   },
   {
    "h3": "Worker and events",
    "text": "Limitation: the worker of <code>bullmq-rs</code> publishes <code>completed</code> events with an empty return value; <code>q.getJob(id).returnvalue</code> has the value given to <code>complete</code>.",
    "api": [
     [
      "bullmq.worker(name, { connection, prefix, concurrency = 1, lockDuration, maxStalledCount, limiter: { max, duration } })",
      "BullWorker · error",
      ""
     ],
     [
      "w.next(timeout?) · w.tryNext()",
      "BullJob | nil · error",
      "Waits cooperatively (other <code>fg</code> tasks keep running); nil on timeout or after <code>close()</code>."
     ],
     [
      "job.complete(value?) · job.fail(reason)",
      "nil",
      "<code>fail</code> retries the job while <code>attempts</code> remain. A job dropped without an answer fails."
     ],
     [
      "job.progress(value) · job.log(text)",
      "nil",
      "Fields are those of the job map, plus <code>done</code>."
     ],
     [
      "w.pause() · w.resume() · w.close() · w.running · w.pending",
      "",
      ""
     ],
     [
      "bullmq.events(name, { connection, prefix, lastEventId })",
      "BullEvents · error",
      "<code>next(timeout?)</code> → <code>{ event, jobId, id, … }</code> (<code>added waiting active progress completed failed delayed stalled removed</code>)."
     ]
    ],
    "example": "import bullmq from \"fogu:bullmq\"\nconst conn = { connection: \"redis://127.0.0.1:6379\" }\nconst q = bullmq.queue(\"emails\", conn)?\nq.add(\"welcome\", { to: \"ana@x.com\" }, { attempts: 3, backoff: { type: \"exponential\", delay: 1s } })?\nconst w = bullmq.worker(\"emails\", { connection: conn.connection, concurrency: 4 })?\nwhile true {\n    const job = w.next()?\n    print(job.name, job.data.to, job.attemptsMade)\n    job.progress(50)\n    job.complete({ sent: true })          // or job.fail(\"smtp down\") → retried\n}",
    "output": "welcome ana@x.com 0",
    "outputTitle": "output (with Redis)"
   }
  ]
 },
 "mod-mail": {
  "id": "mod-mail",
  "group": "Integrations",
  "title": "fogu:mail",
  "import": "import mail from \"fogu:mail\"",
  "intro": "E-mail over SMTP (presets for Gmail, Outlook, Office 365, Yahoo, iCloud, Zoho, Fastmail, AOL, GMX, Amazon SES, Mailtrap, Mailpit) or the HTTP APIs of Resend, SendGrid, Mailgun, Postmark, Brevo, MailerSend and Mailjet. The SMTP client and the MIME builder are Fogu's own (STARTTLS, implicit TLS, AUTH PLAIN/LOGIN, attachments, inline images, UTF-8 headers). The <code>console</code> provider only prints (development and tests).",
  "blocks": [
   {
    "api": [
     [
      "mail.connect({ provider, … } | url)",
      "Mailer",
      "No connection is made yet."
     ],
     [
      "mail.providers",
      "list",
      "The names accepted by <code>provider</code>."
     ],
     [
      "SMTP: { provider: \"gmail\" | \"smtp\" | …, host, port, secure, user, password, region }",
      "",
      "<code>secure</code>: <code>tls</code> (465), <code>starttls</code> (587), <code>none</code>; URLs <code>smtp://user:pass@host:587</code>, <code>smtps://…</code>."
     ],
     [
      "APIs: { provider: \"resend\" | \"sendgrid\" | …, apiKey, domain, region, baseUrl }",
      "",
      "<code>apiKey</code> defaults to <code>$RESEND_API_KEY</code>, <code>$SENDGRID_API_KEY</code>…; Mailgun needs <code>domain</code>, Mailjet <code>apiSecret</code>."
     ],
     [
      "common: { from, timeout }",
      "",
      "Default sender."
     ],
     [
      "mailer.send(message)",
      "{ id, provider } · error",
      "A rejected message, a bad address or a network failure is an error value."
     ],
     [
      "mailer.sendMany([messages])",
      "list · error",
      ""
     ],
     [
      "mailer.verify()",
      "bool · error",
      "SMTP: connects and authenticates."
     ],
     [
      "mailer.render(message)",
      "str",
      "The RFC 5322 text that SMTP would send."
     ],
     [
      "message: { from, to, cc, bcc, replyTo, subject, text, html, attachments, headers }",
      "",
      "Addresses: <code>\"a@x.com\"</code>, <code>\"Ana &lt;a@x.com&gt;\"</code>, <code>{ name, email }</code> or a list."
     ],
     [
      "attachment: { filename, content | path, contentType, cid, encoding }",
      "",
      "<code>content</code>: str or list of bytes; <code>cid</code> makes it inline (<code>&lt;img src=\"cid:logo\"&gt;</code>)."
     ]
    ],
    "example": "import mail from \"fogu:mail\"\nconst mailer = mail.connect({ provider: \"console\", from: \"Shop <shop@example.com>\" })?\nconst r = mailer.send({\n    to: [\"ana@example.com\", { name: \"Bob\", email: \"bob@example.com\" }],\n    subject: \"Your order\",\n    text: \"Thanks for buying!\",\n    attachments: [{ filename: \"invoice.csv\", content: \"item,price\\nbook,10\\n\" }],\n})?\nprint(r)\nconst gmail = mail.connect({ provider: \"gmail\", user: \"me@gmail.com\", password: \"app-password\" })?\nprint(gmail.host, gmail.port, gmail.secure)\nconst _, err = mailer.send({ to: \"not-an-address\", subject: \"x\", text: \"x\" })\nprint(err)",
    "output": "--- mail ---\nFrom: Shop <shop@example.com>\nTo: ana@example.com, Bob <bob@example.com>\nSubject: Your order\nAttachment: invoice.csv (text/csv, 19 bytes)\n\nThanks for buying!\n---\n{id: console-1, provider: console}\nsmtp.gmail.com 587 starttls\nerror: mail: invalid address 'not-an-address' in 'to'",
    "outputTitle": "output"
   }
  ]
 },
 "mod-ai": {
  "id": "mod-ai",
  "group": "Integrations",
  "title": "fogu:ai",
  "import": "import ai from \"fogu:ai\"",
  "intro": "LLMs over HTTP: OpenAI-compatible APIs (OpenAI, Groq, OpenRouter, DeepSeek, Mistral, xAI, Together, Fireworks, Perplexity, Ollama, LM Studio), Anthropic and Google Gemini — chat, streaming, tools, agents, embeddings, and MCP: serve tools, resources and prompts to Claude and other clients, or use any MCP server's tools in an agent. Keys default to <code>$OPENAI_API_KEY</code>, <code>$ANTHROPIC_API_KEY</code>, <code>$GEMINI_API_KEY</code>…",
  "blocks": [
   {
    "h3": "Client",
    "api": [
     [
      "ai.client({ provider, model, apiKey, baseUrl, timeout, headers, maxTokens } | \"provider/model\")",
      "AiClient",
      "Provider <code>compatible</code> + <code>baseUrl</code> for any OpenAI-style server."
     ],
     [
      "client.chat(prompt | { messages, prompt, system, model, temperature, maxTokens, topP, stop, tools, toolChoice, json })",
      "map · error",
      "<code>{ text, toolCalls, finishReason, usage: { inputTokens, outputTokens }, model, message }</code>."
     ],
     [
      "client.stream(same)",
      "AiStream · error",
      "The answer a piece at a time, as a stream: <code>for piece in s</code>, or <code>stream.from(s)</code> for the operators of <a class=\"underline\" href=\"#mod-stream\">fogu:stream</a> — <code>stream.from(s).pipe(dest)</code> sends the answer to a WebSocket, a chan or a <code>web.stream()</code> response as it comes. Also <code>next(timeout?)</code> → the next piece of text or nil at the end; <code>collect()</code> → like <code>chat</code>; <code>close()</code> stops reading (so does <code>take(n)</code>); fields <code>text done result error</code>."
     ],
     [
      "client.models()",
      "list · error",
      "<code>[{ id, name }]</code>."
     ],
     [
      "client.embed(text | [texts], { model })",
      "list · error",
      "Vectors (OpenAI-style and Gemini)."
     ],
     [
      "message: { role: \"system\" | \"user\" | \"assistant\" | \"tool\", content, toolCalls, toolCallId, name }",
      "",
      "<code>result.message</code> can be appended to continue the conversation."
     ]
    ]
   },
   {
    "h3": "Tools and agents",
    "text": "A tool that returns an <code>error</code> value sends <code>error: …</code> back to the model, which can recover.",
    "api": [
     [
      "ai.providers",
      "list",
      "The names accepted by <code>provider</code>."
     ],
     [
      "ai.tool(name, description, parameters, run?)",
      "map",
      "<code>parameters</code> is a JSON schema; also a plain map <code>{ name, description, parameters, run }</code>."
     ],
     [
      "ai.agent({ client, model, instructions, tools, maxSteps = 10, temperature, maxTokens, memory, onStep })",
      "Agent",
      "Tools need <code>run(args)</code>."
     ],
     [
      "agent.run(input)",
      "map · error",
      "Calls the model and the tools until it answers: <code>{ text, steps, messages, usage, finishReason }</code>."
     ],
     [
      "agent.reset() · agent.history",
      "",
      "With <code>memory: true</code> the conversation continues across runs."
     ]
    ],
    "example": "import ai from \"fogu:ai\"\nconst llm = ai.client({ provider: \"anthropic\" })?          // $ANTHROPIC_API_KEY\nprint(llm.chat(\"Say hi in Portuguese, one word\")?.text)\n\nconst s = llm.stream(\"Count to 3\")?                         // a stream: the pieces as they come\nfor piece in s { Fogu.write(piece) }\nprint()\n// with fogu:stream (import stream from \"fogu:stream\"): the answer sent on as it comes\n//   stream.from(llm.stream(\"Tell a story\")?).pipe(ws)      a WebSocket, a chan, a web.stream() response\n\nconst weather = ai.tool(\"weather\", \"Current temperature of a city\",\n    { type: \"object\", properties: { city: { type: \"string\" } }, required: [\"city\"] },\n    (args) => ({ city: args.city, celsius: 21 }))\nconst agent = ai.agent({ client: llm, instructions: \"Use the tools\", tools: [weather] })\nconst answer = agent.run(\"Is it warm in Lisbon?\")?\nprint(answer.text)\nprint(answer.steps[0].toolCalls[0].name, answer.steps[0].toolCalls[0].arguments)",
    "output": "Olá\n1, 2, 3\nYes — it is 21 °C in Lisbon, a pleasant temperature.\nweather {city: Lisbon}",
    "outputTitle": "output (the model's words vary)"
   },
   {
    "h3": "MCP servers and clients",
    "api": [
     [
      "ai.mcpServer({ name, version, title, instructions })",
      "McpServer",
      "A <a class=\"underline\" href=\"https://modelcontextprotocol.io\">Model Context Protocol</a> server (protocol 2025-06-18, also 2025-03-26 and 2024-11-05) that Claude Desktop, Claude Code, IDEs and agents can use."
     ],
     [
      "server.tool(ai.tool(…)) · server.tool(name, description, schema, run)",
      "McpServer",
      "A tool; <code>run(args)</code> returns a value (sent as text, maps also as <code>structuredContent</code>) or an <code>error</code> (sent as <code>isError</code>). It may also return a <strong>stream</strong> — the answer of <code>client.stream(…)</code>, a <a class=\"underline\" href=\"#mod-stream\">fogu:stream</a>, a readable: it is read to its end and joined as the result, and a client that asked for progress gets each piece as it comes (over stdio; the HTTP transport answers once). A runtime error in a tool is reported to the client, the server keeps running."
     ],
     [
      "server.resource(uri, { name, description, mimeType }, fn() → text) · server.prompt(name, { description, arguments: [{ name, required }] }, fn(args) → text | [{ role, text }])",
      "McpServer",
      ""
     ],
     [
      "server.serveStdio()",
      "nil",
      "Serves on stdin/stdout until stdin closes — the transport of local servers. Do not <code>print</code> anything else in this mode (use <code>log</code> on stderr)."
     ],
     [
      "server.listen(port, { path = \"/mcp\", host = \"127.0.0.1\", token, origins })",
      "int · error",
      "Streamable HTTP (JSON answers). <code>token</code> requires <code>Authorization: Bearer</code>; requests from browsers are only accepted from <code>localhost</code> or <code>origins</code>."
     ],
     [
      "server.handle(message)",
      "map · list · nil",
      "One JSON-RPC message (str or map) → the answer: tests, or another transport."
     ],
     [
      "ai.mcpClient({ command, args, env, cwd, stderr } | { url, headers }, { timeout = 30s })",
      "McpClient · error",
      "Starts a local server (stdio) or connects to a remote one (Streamable HTTP, JSON or SSE answers); fields <code>serverInfo protocolVersion capabilities instructions closed</code>."
     ],
     [
      "mcp.notifications()",
      "McpNotifications",
      "What the server sends without being asked — progress, log messages, lists that changed — as a stream of <code>{ method, params }</code>: <code>for n in mcp.notifications()</code>, <code>stream.from(…)</code>, <code>next(timeout?)</code>, <code>close()</code>; it ends when the client closes. Nothing is kept before it is asked for; at most 1024 wait to be read. <code>callTool(name, args, { progress: true })</code> (or a token of your own) asks the server to report the progress of that call there (<code>notifications/progress</code>, with <code>params.progressToken</code>)."
     ],
     [
      "mcp.listTools() · callTool(name, args, { progress }?) · listResources() · readResource(uri) · listPrompts() · getPrompt(name, args) · ping() · close()",
      "",
      "<code>callTool</code> → the structured result, else the text; a tool's <code>isError</code> is an error value."
     ],
     [
      "mcp.tools()",
      "list",
      "The server's tools as <code>ai.tool</code> values: <code>ai.agent({ client, tools: mcp.tools()? })</code> lets a model use any MCP server."
     ]
    ],
    "example": "import ai from \"fogu:ai\"\nimport json from \"fogu:json\"\n\nconst mcp = ai.mcpServer({ name: \"notes\", version: \"1.0.0\" })\nmcp.tool(\"add\", \"Adds two numbers\", { type: \"object\", properties: { a: { type: \"number\" }, b: { type: \"number\" } } },\n    (args) => args.a + args.b)\nmcp.resource(\"notes://today\", { name: \"Today\" }, () => \"- ship MCP\")\n\n// what a client sends (mcp.serveStdio() or mcp.listen(8000) serve it for real)\nconst call = (method, params) => mcp.handle({ jsonrpc: \"2.0\", id: 1, method: method, params: params })\nprint(call(\"initialize\", { protocolVersion: \"2025-06-18\" }).result.serverInfo)\nprint(json.stringify(call(\"tools/call\", { name: \"add\", arguments: { a: 2, b: 3 } }).result.content))\nprint(call(\"resources/read\", { uri: \"notes://today\" }).result.contents[0].text)",
    "output": "{name: notes, version: 1.0.0}\n[{\"text\":\"5\",\"type\":\"text\"}]\n- ship MCP",
    "outputTitle": "output"
   }
  ]
 },
 "mod-ssh": {
  "id": "mod-ssh",
  "group": "Integrations",
  "title": "fogu:ssh",
  "import": "import ssh from \"fogu:ssh\"",
  "intro": "Commands, file copies and tunnels over the system's OpenSSH client (key or password).",
  "blocks": [
   {
    "api": [
     [
      "ssh.connect(\"user@host:port\" | { host, user, port, key, password, strictHostKey, knownHosts, timeout, options, jump })",
      "Ssh · error",
      "Checks the connection; <code>strictHostKey</code> defaults to <code>accept-new</code>; <code>jump</code> (another connection or <code>\"user@host\"</code>) goes through a bastion with that connection's key and settings. <code>options</code>: extra <code>-o</code> settings (<code>{ ServerAliveInterval: 15 }</code>); values with spaces — a <code>knownHosts</code> in <code>Application Support</code> — are quoted for ssh. On Windows, in a program without a console (the desktop host), ssh starts without a console window."
     ],
     [
      "s.run(command, { input })",
      "{ ok, code, stdout, stderr } · error",
      "A non-zero exit code is not an error."
     ],
     [
      "s.upload(local, remote) · s.download(remote, local)",
      "nil · error",
      "scp, folders included."
     ],
     [
      "s.forward(localPort | 0, host, port, { bind })",
      "Tunnel · error",
      "<code>-L</code>: a local port that reaches <code>host:port</code> through the server. Returns once the local port accepts connections (other tasks keep running meanwhile); a local port already in use, or ssh exiting first, is an error value with ssh's message (<code>bind [127.0.0.1]:5433: Address already in use</code>…). <code>0</code> picks a free port. <code>bind</code>: the local address to listen on (default ssh's <code>localhost</code>; <code>\"0.0.0.0\"</code> or <code>\"*\"</code> for every interface)."
     ],
     [
      "s.reverse(remotePort | 0, host, localPort, { bind })",
      "Tunnel · error",
      "<code>-R</code>: a port on the server that reaches a local service. Returns once the server accepted the forward; a port the server refuses (already taken) is an error value. With <code>0</code> the server picks the port: <code>tunnel.port</code> is the one it allocated. <code>bind</code>: the address on the server (the server's <code>GatewayPorts</code> decides whether a non-loopback one is honoured; give <code>\"127.0.0.1\"</code> to avoid a forward that silently binds only <code>[::1]</code> when the IPv4 port is taken)."
     ],
     [
      "tunnel.port · .localPort · .remotePort · .kind · .target · .via · .bind · .alive() · .pid() · .close()",
      "",
      "<code>kind</code> is <code>\"local\"</code> or <code>\"remote\"</code>; <code>pid()</code> is the ssh process (nil once closed; on macOS its small <code>sh</code> watcher: ending either ends the tunnel). A tunnel is closed by <code>close()</code>, when the value is dropped and when the program ends in any way (<code>process.exit</code>, an uncaught error, a closed window): Linux <code>PR_SET_PDEATHSIG</code>, macOS a watcher on a pipe, Windows a kill-on-close job. ssh's stdout is not inherited (<code>fogu x.fg | head</code> ends)."
     ],
     [
      "s.mount(remote, local, { readonly, keep, options, tunnel, jump })",
      "Mount · error",
      "Like sshfs: the remote folder appears as a local folder. Uses the connection's user, port, key (or password, sent on stdin), <code>knownHosts</code> and <code>strict</code>; <code>options</code> are extra <code>-o</code> sshfs options. Needs <code>sshfs</code> (Linux: <code>apt install sshfs</code>; macOS: macFUSE + sshfs; or <code>$FOGU_SSHFS</code>). <code>tunnel</code>: through an open <code>s.forward(…)</code>; <code>jump</code>: through a bastion. Unmounted when the program ends — also on Ctrl+C/SIGTERM — unless <code>keep</code>. Windows: SSHFS-Win (+ WinFsp), the local side is a drive letter (<code>\"X:\"</code>), only <code>%USERPROFILE%\\.ssh\\id_rsa</code> or a password, no <code>readonly</code>."
     ],
     [
      "mount.path · .remote · .host · .mounted · .unmount()",
      "",
      "A missing remote folder, a refused key or a busy mount point is an error value."
     ],
     [
      "s.shell({ pty, shell = \"sh\", cwd, env })",
      "SshShell · error",
      "One persistent remote shell: <code>sh.run(cmd, { timeout })</code> → <code>{ ok, code, stdout, stderr }</code> keeps the working directory and variables between commands (one command at a time per shell)."
     ],
     [
      "sh.send(text) · sh.expect(text | regex, { timeout = 30s }) · sh.read({ timeout = 200ms }) · sh.alive() · sh.close()",
      "",
      "Expect-style control of programs that ask questions; with <code>pty: true</code> the remote side gets a terminal (sudo prompts…)."
     ],
     [
      "s.interactive(command?)",
      "int · error",
      "Hands the user's terminal to the remote shell (<code>ssh -t</code>); returns its exit code."
     ],
     [
      "FOGU_SSH",
      "",
      "The ssh client to use (another build, a wrapper)."
     ],
     [
      "s.close()",
      "nil",
      ""
     ]
    ],
    "example": "import ssh from \"fogu:ssh\"\nimport fs from \"fogu:fs\"\nconst s = ssh.connect(\"deploy@server.example.com:22\", { key: \"~/.ssh/id_ed25519\" })?\nprint(s.run(\"uname -s\")?.stdout.trim())\ns.upload(\"dist/app\", \"/srv/app\")?\nconst db = s.forward(0, \"127.0.0.1\", 5432)?          // the server's PostgreSQL, locally\nprint(\"postgres://app@127.0.0.1:\" + str(db.localPort) + \"/app\")\ndb.close()\nconst _, busy = s.forward(8080, \"127.0.0.1\", 80, { bind: \"127.0.0.1\" })\nprint(busy)                                          // 8080 is taken on this machine\nconst r = s.reverse(0, \"127.0.0.1\", 3000)?                 // the server picks the port\nprint(\"server port\", r.port, \"pid\", r.pid())\nr.close()\nconst www = s.mount(\"/var/www\", \"./www\", { readonly: true })?   // a local folder backed by the server\nprint(fs.list(\"./www\")?)\nwww.unmount()?\ns.close()",
    "output": "Linux\npostgres://app@127.0.0.1:53110/app\nssh.forward: local port 8080 (127.0.0.1) is already in use\nserver port 41873 pid 23116\n[index.html, static]",
    "outputTitle": "output (with an SSH server)"
   },
   {
    "example": "import ssh from \"fogu:ssh\"\nconst s = ssh.connect(\"deploy@server.example.com\")?\nconst sh = s.shell({ cwd: \"/srv/app\", env: { APP_ENV: \"prod\" } })?\nsh.run(\"git pull -q && export VERSION=$(git rev-parse --short HEAD)\")?\nprint(sh.run(\"echo $APP_ENV $VERSION; pwd\")?.stdout)\nconst t = s.shell({ pty: true })?\nt.send(\"sudo -k; sudo systemctl restart app\\n\")\nt.expect(\"password\")?\nt.send(Fogu.env.SUDO_PASS + \"\\n\")\nprint(t.expect(\"\\\\$ \")?.contains(\"restart\"))",
    "output": "prod 3f9c2a1\n/srv/app\n\ntrue",
    "outputTitle": "output (with an SSH server)"
   }
  ]
 },
 "mod-shell": {
  "id": "mod-shell",
  "group": "Integrations",
  "title": "fogu:shell",
  "import": "import shell from \"fogu:shell\"",
  "intro": "A small POSIX-style shell: pipes, <code>&amp;&amp;</code> <code>||</code> <code>;</code>, redirections (<code>&gt; &gt;&gt; &lt; 2&gt; 2&gt;&amp;1 &amp;&gt;</code>), <code>$VAR</code>, <code>$(…)</code>, quotes, globs and <code>~</code>. The usual Linux commands are built in, so scripts behave the same on Windows: <code>echo cat ls pwd cd mkdir rm cp mv touch grep head tail wc sort uniq cut tr tee basename dirname which env export true false exit sleep seq</code>. Other commands run as programs.",
  "blocks": [
   {
    "api": [
     [
      "shell.run(command, { cwd, env, input, native = true, hidden })",
      "{ ok, code, stdout, stderr }",
      "A non-zero exit is not an error; <code>native: false</code> uses system programs only. On Windows a program name is looked up with <code>PATHEXT</code> (<code>npm</code> → <code>npm.cmd</code>; a <code>.cmd</code>/<code>.bat</code> runs through cmd.exe with its arguments escaped) and starts without a console window when this program has no console (a GUI) or with <code>hidden: true</code>."
     ],
     [
      "shell.exec(command, opts?)",
      "same",
      "Output goes to the terminal as it happens."
     ],
     [
      "shell.text(command, opts?)",
      "str · error",
      "stdout without the final newline; a failure is an error value."
     ],
     [
      "shell.lines(command, opts?) · shell.json(command, opts?)",
      "list · value",
      ""
     ],
     [
      "shell.quote(text)",
      "str",
      "Safe to interpolate into a command."
     ],
     [
      "shell.cd(dir) · shell.cwd()",
      "nil · str",
      "The shell's own working folder."
     ],
     [
      "shell.which(program) · shell.builtins",
      "str · list",
      "<code>which</code>: the full path or nil; on Windows with the <code>PATHEXT</code> extension (<code>C:/Program Files/nodejs/npm.cmd</code>)."
     ]
    ],
    "example": "import shell from \"fogu:shell\"\nshell.run(\"mkdir -p data && echo banana > data/fruits.txt && echo apple >> data/fruits.txt\")?\nprint(shell.text(\"cat data/fruits.txt | sort | head -n 1\")?)\nprint(shell.lines(\"ls data\")?, shell.text(\"cat data/*.txt | wc -l\")?)\nconst name = \"file with spaces.txt\"\nshell.run(`echo ok > data/${shell.quote(name)}`)?\nprint(shell.text(\"echo \\\"$WHO has $(cat data/fruits.txt | wc -l) fruits\\\"\", { env: { WHO: \"Ana\" } })?)\nconst r = shell.run(\"grep kiwi data/fruits.txt || echo 'no kiwi'\")?\nprint(r.ok, r.stdout.trim())\nconst _, err = shell.text(\"cat missing.txt\")\nprint(err)",
    "output": "apple\n[fruits.txt] 2\nAna has 2 fruits\ntrue no kiwi\nerror: shell.text: exit code 1: cat: missing.txt: No such file or directory",
    "outputTitle": "output"
   }
  ]
 },
 "mod-ffi": {
  "id": "mod-ffi",
  "group": "Integrations",
  "title": "fogu:ffi",
  "import": "import ffi from \"fogu:ffi\"",
  "intro": "Calls functions of native libraries (C ABI): <code>.dll</code>, <code>.so</code>, <code>.dylib</code>, and lets C call Fogu functions back. <strong>Unsafe by nature</strong>: a wrong signature can crash the program. Each signature gets a native stub generated with Cranelift: any number of arguments mixing integers, pointers, <code>f64</code> and <code>f32</code> (<code>ffi.native</code> is <code>true</code>). On 32-bit ARM, which has no Cranelift backend, a precompiled table is used instead (up to 4 arguments mixing integers and floats, or up to 8 integers; no <code>f32</code> arguments, no callbacks).",
  "blocks": [
   {
    "api": [
     [
      "ffi.open(name)",
      "Library · error",
      "A path or a name; <code>\"c\"</code> and <code>\"m\"</code> are the C runtime and the math library. The same name works on every platform: without an extension it gets the platform's prefix and suffix (<code>\"native/mylib\"</code> → <code>native/libmylib.so</code> on Linux, <code>native/libmylib.dylib</code> on macOS, <code>native/mylib.dll</code> on Windows), and another platform's extension is mapped to the native one (<code>\"mylib.dll\"</code> on Linux also tries <code>libmylib.so</code>). The error lists every file tried."
     ],
     [
      "lib.func(symbol, [argTypes], returnType = \"void\")",
      "fn · error",
      "A Fogu function that calls the symbol."
     ],
     [
      "lib.has(symbol) · lib.addr(symbol) · lib.name",
      "bool · int · str",
      "<code>addr</code>: the address of a function or a global variable (read it with <code>ffi.read</code>)."
     ],
     [
      "types",
      "",
      "<code>i8 i16 i32 i64 u8 u16 u32 u64 isize usize bool f32 f64 ptr str buffer</code>; results also <code>void</code>. <code>str</code> passes a NUL-terminated copy; a <code>str</code> result reads a C string. A <code>ptr</code> takes an int address, <code>nil</code> (NULL), a Buffer, a Callback or a Pointer. <code>*T</code> is a pointer to a <code>T</code> (<code>*i32</code>, <code>**u8</code>, <code>*void</code>): it takes the same values, and as a result or a callback argument it gives a Pointer (<code>nil</code> for NULL) instead of an int."
     ],
     [
      "ffi.alloc(size) · ffi.cstring(text)",
      "Buffer",
      "Memory for out-parameters and structs (zeroed), or a NUL-terminated copy of a text. Methods: <code>get(type, offset = 0)</code>, <code>set(type, offset, value)</code>, <code>ptr(offset = 0)</code>, <code>text()</code>, <code>bytes(start?, len?)</code>, <code>write(offset, str | bytes | buffer)</code>, <code>toBuffer()</code>, <code>i8 u8 i16 u16 i32 u32 i64 u64 f32 f64(offset)</code>; fields <code>size address</code>. Little-endian."
     ],
     [
      "ffi.callback(fn, [argTypes], returnType = \"void\")",
      "Callback",
      "A C function pointer that runs <code>fn</code>: pass it as a <code>ptr</code> argument (<code>qsort</code>, <code>EnumWindows</code>, event loops…). Field <code>address</code>; <code>close()</code> releases the function (later calls return 0). Callbacks run on the interpreter's thread while a C function called through <code>fogu:ffi</code> is running; a call from another thread returns 0 and is reported on stderr. An error inside a callback makes the C call that ran it fail with that error."
     ],
     [
      "ffi.read(ptr, type, offset = 0) · ffi.write(ptr, type, value, offset = 0)",
      "value · nil",
      "Raw memory at an address (or a Buffer)."
     ],
     [
      "ffi.string(ptr, len?) · ffi.bytes(ptr, len)",
      "str · buffer",
      "A C string (<code>nil</code> for NULL), or a copy of <code>len</code> bytes."
     ],
     [
      "ffi.new(type, count = 1) · ffi.free(pointer)",
      "Pointer · nil",
      "Zeroed memory for <code>count</code> values of a type, as a <code>*type</code>. Every read and write through it (and through pointers made from it) is checked against its size; it is freed by <code>ffi.free</code> or when nothing holds it, and using it after <code>ffi.free</code> is an error."
     ],
     [
      "ffi.ptr(value, type = \"u8\") · ffi.addr(value)",
      "Pointer · int",
      "<code>ptr</code>: a typed pointer to a Buffer (checked against the buffer, which it keeps alive), or to an address C gave (an int, <code>nil</code>; not checked: Fogu does not know the size of memory it did not make). <code>addr</code>: the address of a Pointer, a Buffer or a Callback as an int."
     ],
     [
      "Pointer",
      "",
      "Fields <code>address type null size</code>. <code>read(index = 0)</code> · <code>write(value, index = 0)</code> (as <code>p[index]</code> in C; a <code>**T</code> reads a Pointer) · <code>add(n)</code> (moves by <code>n</code> values) · <code>cast(type)</code> · <code>string(len?)</code> · <code>bytes(len)</code> · <code>equals(other)</code>."
     ],
     [
      "ffi.struct([[name, type], …])",
      "Struct",
      "The layout a C compiler gives a struct. A field type is a number type, <code>*T</code>, <code>[type, n]</code> (an array) or another Struct. Fields <code>size align fields</code>; <code>offset(field)</code> · <code>new(count = 1)</code> (a Pointer to zeroed instances) · <code>read(p, index = 0)</code> → map · <code>write(p, map, index = 0)</code> · <code>get(p, field, index = 0)</code> · <code>set(p, field, value, index = 0)</code> · <code>ptr(p, field, index = 0)</code>. <code>p</code> is a Pointer or a Buffer."
     ],
     [
      "ffi.sizeof(type) · ffi.NULL · ffi.lastError()",
      "int",
      "<code>lastError</code>: <code>errno</code> (<code>GetLastError</code> on Windows) right after the last ffi call."
     ],
     [
      "ffi.types · ffi.suffix · ffi.native",
      "list · str · bool",
      ""
     ]
    ],
    "example": "import ffi from \"fogu:ffi\"\nconst libc = ffi.open(\"c\")?\nconst strlen = libc.func(\"strlen\", [\"str\"], \"usize\")?\nconst atoi = libc.func(\"atoi\", [\"str\"], \"i32\")?\nprint(strlen(\"hello\"), strlen(\"olá\"), atoi(\"42abc\"))\nconst pow = ffi.open(\"m\")?.func(\"pow\", [\"f64\", \"f64\"], \"f64\")?\nprint(pow(2.0, 10))\nconst strcpy = libc.func(\"strcpy\", [\"buffer\", \"str\"], \"ptr\")?\nconst buf = ffi.alloc(16)\nstrcpy(buf, \"copied\")\nprint(buf.text(), buf.bytes(0, 3))",
    "output": "5 4 42\n1024.0\ncopied [99, 111, 112]",
    "outputTitle": "output"
   },
   {
    "h3": "Pointers, addresses and structs",
    "text": "Pointers exist only here, at the boundary with native code: the language has no pointer type (<a class=\"underline\" href=\"https://github.com/microaitec-deploy/fogulang/blob/main/docs/architecture/fni.md\">FNI</a>).",
    "example": "import ffi from \"fogu:ffi\"\nconst libc = ffi.open(\"c\")?\n\n// typed memory, checked against its size\nconst xs = ffi.new(\"i32\", 3)\nxs.write(30)\nxs.write(10, 1)\nxs.write(20, 2)\nprint(xs.type, xs.size, xs.read(1), xs.add(2).read())\n\n// a C function that takes and returns pointers\nconst strchr = libc.func(\"strchr\", [\"*u8\", \"i32\"], \"*u8\")?\nconst text = ffi.cstring(\"fogu:ffi\")\nconst at = strchr(text, 58)\nprint(at.string(), at.address - ffi.addr(text), strchr(text, 122))\n\n// a struct with the layout C gives it\nconst Point = ffi.struct([[\"x\", \"i32\"], [\"y\", \"f64\"]])\nconst p = Point.new()\nPoint.write(p, { x: 3, y: 0.5 })\nPoint.set(p, \"x\", 4)\nprint(Point.size, Point.offset(\"y\"), Point.read(p))\nffi.free(p)\nffi.free(xs)",
    "output": "*i32 4 10 20\n:ffi 4 nil\n16 8 {x: 4, y: 0.5}",
    "outputTitle": "output"
   },
   {
    "h3": "Callbacks",
    "example": "import ffi from \"fogu:ffi\"\n// qsort sorts C ints, calling a Fogu comparator for each pair\nconst qsort = ffi.open(\"c\")?.func(\"qsort\", [\"buffer\", \"usize\", \"usize\", \"ptr\"])?\nconst nums = [42, -7, 19, 3, 0]\nconst buf = ffi.alloc(4 * nums.len())\nfor i in 0..nums.len() { buf.set(\"i32\", 4 * i, nums[i]) }\nconst cmp = ffi.callback(fn(a, b) { return ffi.read(a, \"i32\") - ffi.read(b, \"i32\") }, [\"ptr\", \"ptr\"], \"i32\")\nqsort(buf, nums.len(), 4, cmp)\nlet out = []\nfor i in 0..nums.len() { out.push(buf.get(\"i32\", 4 * i)) }\nprint(out)",
    "output": "[-7, 0, 3, 19, 42]",
    "outputTitle": "output"
   }
  ]
 },
 "mod-playbook": {
  "id": "mod-playbook",
  "group": "Integrations",
  "title": "fogu:playbook",
  "import": "import playbook from \"fogu:playbook\"",
  "intro": "Configuration management in the style of Ansible: an <strong>inventory</strong> of hosts and <strong>playbooks</strong> of idempotent tasks, run over SSH (the system's OpenSSH client) or on the local machine (through <a class=\"underline\" href=\"#mod-shell\">fogu:shell</a>, so it also works on Windows). Hosts run in parallel; the output and the <code>PLAY RECAP</code> follow Ansible's. From the command line: <code>fogu play site.yml -i inventory.yml [--check] [-l hosts] [-t tags] [--skip-tags t] [-e key=value] [-f forks] [-v]</code> (exit code 2 when a host failed or was unreachable).",
  "blocks": [
   {
    "h3": "Inventory",
    "text": "<code>vars</code> for every host; <code>hosts</code>: name → <code>{ host, port, user, key, password, become_password, connection: \"local\", …vars }</code>; <code>groups</code>: name → list of hosts or <code>{ hosts, vars }</code>. Patterns in <code>hosts:</code> — <code>all</code>, a host, a group, <code>web:db</code>, <code>web:!web2</code>.",
    "lang": "yaml",
    "title": "inventory.yml",
    "example": "hosts:\n  web1: { host: 192.0.2.10, user: deploy, key: ~/.ssh/id_ed25519 }\n  laptop: { connection: local }\ngroups:\n  web: { hosts: [web1], vars: { port: 8080 } }"
   },
   {
    "h3": "Playbooks and tasks",
    "text": "Templates: <code>{{ expr }}</code> with variables (<code>item</code>, <code>facts</code>, <code>inventory_hostname</code>, <code>groups</code>, registered results), <code>. []</code>, <code>+ - * / % ~</code>, comparisons, <code>and or not in</code>, <code>is defined</code>, and the filters <code>default upper lower trim length join first last replace split int float string bool to_json basename dirname</code>.",
    "lang": "yaml",
    "title": "site.yml",
    "api": [
     [
      "play: { name, hosts, vars, become, gather_facts = true, tags, tasks, handlers }",
      "",
      "Facts: <code>facts.os arch hostname distribution distribution_version pkg_mgr service_mgr user</code>."
     ],
     [
      "task keys: name, when, loop, register, notify, ignore_errors, changed_when, check_mode, become, tags",
      "",
      "<code>when</code> is an expression; <code>loop</code> sets <code>item</code>; <code>register</code> keeps the result."
     ],
     [
      "shell / command: \"cmd\" | { cmd, chdir, creates, removes, stdin }",
      "",
      "Skipped in check mode (unless <code>check_mode: false</code>); <code>{ rc, stdout, stderr, stdout_lines }</code>."
     ],
     [
      "copy: { content | src, dest, mode } · template: { src, dest, mode }",
      "",
      "Written only when the content or mode differs; <code>template</code> renders <code>{{ }}</code>."
     ],
     [
      "file: { path, state: directory | absent | touch | file, mode }",
      "",
      ""
     ],
     [
      "lineinfile: { path, line, regexp, state, create, mode }",
      "",
      "Replaces the last line matching <code>regexp</code>, or appends."
     ],
     [
      "package: { name, state: present | absent, update_cache, use }",
      "",
      "apt, dnf, yum, zypper, apk, pacman (from the facts)."
     ],
     [
      "service: { name, state: started | stopped | restarted | reloaded, enabled }",
      "",
      "systemd."
     ],
     [
      "debug: { msg } | { var } · set_fact: { … } · fail: { msg } · wait_for: { port | path, host, timeout }",
      "",
      ""
     ]
    ],
    "example": "- name: Web servers\n  hosts: web\n  become: true\n  vars: { app: shop }\n  tasks:\n    - name: App folder\n      file: { path: \"/srv/{{ app }}\", state: directory, mode: \"0755\" }\n    - name: Config\n      template: { src: templates/app.conf, dest: \"/srv/{{ app }}/app.conf\" }\n      notify: restart nginx\n    - name: Packages\n      package: { name: [curl, nginx], state: present }\n      when: facts.os == 'linux'\n  handlers:\n    - name: restart nginx\n      service: { name: nginx, state: restarted }"
   },
   {
    "h3": "From Fogu",
    "api": [
     [
      "playbook.run(plays | path, { inventory, vars, check, limit, tags, skipTags, forks, verbose, quiet })",
      "map · error",
      "<code>{ ok, failed: [hosts], recap: { host: { ok, changed, unreachable, failed, skipped, ignored } } }</code>."
     ],
     [
      "playbook.inventory(path | map)",
      "map",
      "The hosts and groups it describes."
     ],
     [
      "playbook.render(text, vars)",
      "str · error",
      "The template engine on its own."
     ]
    ],
    "example": "import playbook from \"fogu:playbook\"\nconst plays = [{\n    hosts: \"all\",\n    gather_facts: false,\n    vars: { dir: \"site\", pages: [\"index\", \"about\"] },\n    tasks: [\n        { name: \"pages\", copy: { content: \"<h1>{{ item | upper }}</h1>\", dest: \"{{ dir }}/{{ item }}.html\" }, loop: \"{{ pages }}\" },\n        { debug: { msg: \"{{ pages | length }} pages in {{ dir }}\" } },\n    ],\n}]\nconst first = playbook.run(plays)?\nconst again = playbook.run(plays, { quiet: true })?\nprint(first.ok, again.recap.localhost.changed)\nprint(playbook.render(\"{{ name | default('anon') | upper }}: {{ n * 3 }}\", { n: 7 }))",
    "output": "PLAY [all] *************************************************************\n\nTASK [pages] ***********************************************************\nchanged: [localhost] => (item=index)\nchanged: [localhost] => (item=about)\n\nTASK [debug] ***********************************************************\nok: [localhost] => 2 pages in site\n\nPLAY RECAP *************************************************************\nlocalhost : ok=2    changed=1    unreachable=0    failed=0    skipped=0    ignored=0\ntrue 0\nANON: 21",
    "outputTitle": "output"
   }
  ]
 },
 "embed": {
  "id": "embed",
  "group": "Integrations",
  "title": "Embedding Fogu (C API, .so / .dll)",
  "import": null,
  "intro": "The runtime builds as a dynamic library that other programs load: <code>cargo ffi</code> (= <code>cargo build --release -p fogu-ffi</code>) writes <code>target/release/libfogu_rt.so</code> (<code>fogu_rt.dll</code> on Windows — <code>cargo ffi --target x86_64-pc-windows-gnu</code> from Linux — and <code>libfogu_rt.dylib</code> on macOS); the header is <code>ffi/fogu.h</code>. A runtime runs on its own thread: code evaluated by the host shares its globals, and servers, <code>fg</code> tasks and <code>Fogu.signal</code> handlers keep running between calls. Values cross as JSON; every call returns <code>{\"ok\":true,\"value\":…}</code> or <code>{\"ok\":false,\"error\":\"…\"}</code>, freed with <code>fogu_free_string</code>. Rust programs can use <code>fogu::embed::Runtime</code> directly.",
  "blocks": [
   {
    "lang": "ts",
    "title": "host.ts (bun:ffi)",
    "api": [
     [
      "fogu_new() · fogu_free(rt) · fogu_version() · fogu_free_string(s)",
      "",
      ""
     ],
     [
      "fogu_eval(rt, code)",
      "char*",
      "Runs code in the global scope → the value of its last expression."
     ],
     [
      "fogu_spawn(rt, code) · fogu_run_file(rt, path)",
      "char*",
      "<code>spawn</code>: as a background task (servers, loops), returns at once."
     ],
     [
      "fogu_call(rt, name, argsJson) · fogu_get(rt, name) · fogu_set(rt, name, json)",
      "char*",
      "Global functions and variables."
     ],
     [
      "fogu_emit(rt, name, dataJson)",
      "char*",
      "Fires the program's <code>Fogu.signal.on(name, fn)</code> handlers."
     ],
     [
      "fogu_on_host(rt, cb, user)",
      "char*",
      "<code>void cb(char *name, char *json, void *user)</code> — called by <code>Fogu.host.emit(name, data)</code> on the runtime's thread; it owns both strings (<code>fogu_free_string</code>), so asynchronous hosts can read them later."
     ]
    ],
    "example": "import { dlopen, FFIType, CString, JSCallback } from \"bun:ffi\";\nconst { symbols: F } = dlopen(\"target/release/libfogu_rt.so\", {\n  fogu_new: { args: [], returns: FFIType.ptr },\n  fogu_eval: { args: [FFIType.ptr, FFIType.cstring], returns: FFIType.ptr },\n  fogu_call: { args: [FFIType.ptr, FFIType.cstring, FFIType.cstring], returns: FFIType.ptr },\n  fogu_emit: { args: [FFIType.ptr, FFIType.cstring, FFIType.cstring], returns: FFIType.ptr },\n  fogu_on_host: { args: [FFIType.ptr, FFIType.function, FFIType.ptr], returns: FFIType.ptr },\n  fogu_free_string: { args: [FFIType.ptr], returns: FFIType.void },\n  fogu_free: { args: [FFIType.ptr], returns: FFIType.void },\n});\nconst c = (t: string) => Buffer.from(t + \"\\\\0\");\nconst take = (p: any) => { const r = JSON.parse(new CString(p).toString()); F.fogu_free_string(p); if (!r.ok) throw new Error(r.error); return r.value; };\n\nconst rt = F.fogu_new();\ntake(F.fogu_eval(rt, c(\"fn greet(name, n) { return { msg: \\\"hi \\\" + name, twice: n * 2 } }\")));\nconsole.log(take(F.fogu_call(rt, c(\"greet\"), c('[\"bun\", 21]'))));      // { msg: \"hi bun\", twice: 42 }\n\nconst cb = new JSCallback((name, json) => {\n  console.log(new CString(name).toString(), new CString(json).toString());   // done {\"id\":7}\n  F.fogu_free_string(name); F.fogu_free_string(json);\n}, { args: [FFIType.ptr, FFIType.ptr, FFIType.ptr], returns: FFIType.void, threadsafe: true });\ntake(F.fogu_on_host(rt, cb.ptr, null));\ntake(F.fogu_eval(rt, c('Fogu.signal.on(\"job\", fn(d) { Fogu.host.emit(\"done\", d) })')));\ntake(F.fogu_emit(rt, c(\"job\"), c('{\"id\": 7}')));\nawait Bun.sleep(100);\nF.fogu_free(rt);"
   }
  ]
 },
 "mod-vm": {
  "id": "mod-vm",
  "group": "Integrations",
  "title": "fogu:vm",
  "import": "import vm from \"fogu:vm\"",
  "intro": "Runs Fogu source code at run time, in the style of Node's <code>node:vm</code>. The code runs on the same interpreter, so its functions can be called from the program and vice versa. A new context only sees the global natives plus the keys of its sandbox map (it may still <code>import</code> modules); like <code>node:vm</code>, it is <strong>not a security boundary</strong>. The value of the last expression is returned; syntax, name, runtime and timeout errors come back as <code>error</code> values.",
  "blocks": [
   {
    "api": [
     [
      "vm.runInNewContext(code, sandbox?, options?)",
      "value · error",
      "Options: <code>{ filename = \"&lt;vm&gt;\", timeout }</code> or a filename. Variables the code declares are copied into the sandbox map."
     ],
     [
      "vm.createContext(sandbox?) · vm.isContext(x)",
      "VmContext · bool",
      "A context keeps its variables between runs: <code>ctx.sandbox</code>, <code>ctx.name</code> reads a variable, <code>ctx.run(code, options?)</code>."
     ],
     [
      "vm.runInContext(code, ctx, options?)",
      "value · error",
      "Changes to the sandbox map are seen by the next run."
     ],
     [
      "vm.runInThisContext(code, options?)",
      "value · error",
      "Sees the program's globals; its declarations persist between calls."
     ],
     [
      "vm.Script(code, options?)",
      "VmScript · error",
      "Parsed once: <code>runInContext(ctx) runInNewContext(sandbox?) runInThisContext()</code>, fields <code>source filename</code>."
     ],
     [
      "vm.compileFunction(code, params = [], { context, filename })",
      "fn · error",
      "A function whose body is <code>code</code>."
     ],
     [
      "timeout",
      "",
      "A duration; loops and calls stop once it passes (<code>script execution timed out after 50ms</code>). It belongs to the task that runs the code: other <code>fg</code> tasks (and their JIT) are not affected."
     ],
     [
      "vm.spawn(code, sandbox?, { timeout, filename, semaphore, context }) · script.spawn(sandbox | ctx, opts) · ctx.spawn(code, opts)",
      "VmTask",
      "Runs in its own <code>fg</code> task. <code>semaphore</code>: a <a class=\"underline\" href=\"#mod-sync\">sync.Semaphore</a> limiting how many run at once."
     ],
     [
      "task.wait() · task.cancel() · task.done · ok · result · error",
      "value · error",
      "<code>cancel()</code> → true if it was running (<code>script execution cancelled</code>)."
     ],
     [
      "vm.all(tasks)",
      "list · error",
      "Their values in order; the first error if one fails."
     ],
     [
      "ctx.mutex · ctx.busy",
      "Mutex · bool",
      "A context runs one script at a time (concurrent runs wait); its lock is a real <code>sync.Mutex</code> the program can hold. A run may nest in its own context."
     ]
    ],
    "example": "import vm from \"fogu:vm\"\nprint(vm.runInNewContext(\"x * 2 + y\", { x: 20, y: 2 })?)\nconst ctx = vm.createContext({ count: 0 })\nvm.runInContext(\"count += 1; let msg = `count is ${count}`\", ctx)?\nprint(ctx.sandbox.count, ctx.msg)\nconst square = vm.Script(\"n * n\")?\nprint([1, 2, 3].map((n) => square.runInNewContext({ n: n })?))\nconst add = vm.compileFunction(\"return a + b\", [\"a\", \"b\"])?\nprint(add(2, 3))\nconst v, err = vm.runInNewContext(\"while true {}\", nil, { timeout: 50ms })\nprint(err)\nprint(vm.runInNewContext(\"1 +\", nil, \"bad.fg\"))",
    "output": "42\n1 count is 1\n[1, 4, 9]\n5\nerror: <vm>:1: runtime error: script execution timed out after 50ms\nerror: bad.fg: line 1:4: syntax error: unexpected expression: Eof",
    "outputTitle": "output"
   },
   {
    "text": "Concurrency: each <code>spawn</code> is a task; timeouts and cancellations are per task.",
    "example": "import vm from \"fogu:vm\"\nimport sync from \"fogu:sync\"\nconst square = vm.Script(\"Fogu.sleep(20ms)\\nn * n\")?\nconst sem = sync.Semaphore(2)\nlet tasks = []\nfor n in 1..6 { tasks.push(square.spawn({ n: n }, { semaphore: sem })) }\nprint(vm.all(tasks)?)\nconst t = vm.spawn(\"while true { Fogu.sleep(5ms) }\", nil, { filename: \"loop.fg\" })\nFogu.sleep(20ms)\nprint(t.cancel(), t.wait())\nconst ctx = vm.createContext({ count: 0 })\nconst inc = vm.Script(\"{\\nlet c = count\\nFogu.sleep(2ms)\\ncount = c + 1\\n}\")?\nvm.all([0, 1, 2, 3, 4].map((i) => inc.spawn(ctx)))?\nprint(ctx.sandbox.count)",
    "output": "[1, 4, 9, 16, 25]\ntrue error: loop.fg:1: runtime error: script execution cancelled\n5",
    "outputTitle": "output"
   },
   {
    "h3": "A complete example: plugins, in both directions",
    "text": "The host gives each plugin an API — functions it may call, a store kept between runs, a channel to send messages back — through the sandbox of its context. A plugin registers hooks the host calls, calls the host back, and defines functions the host reads from the context (<code>ctx.report</code>). Each hook runs with its own deadline: a plugin that fails or loops is stopped and reported alone, the others go on.",
    "title": "plugins.fg",
    "example": "// Plugins in fogu:vm, both ways: the host gives each plugin an API (functions,\n// a store, a channel); a plugin registers hooks the host calls, calls the host\n// back, and answers messages. A plugin that fails or loops is stopped alone.\nimport vm from \"fogu:vm\"\nimport time from \"fogu:time\"\n\n// ---------- the host's side ----------\nlet hooks = {}                 // event → [ { plugin, fn } ]\nlet logs = []\nconst inbox = chan(16)           // plugins → host messages\n\n// the API one plugin sees: what it may call on the host\nfn apiFor(name) {\n    return {\n        plugin: name,\n        log: (msg) => logs.push(`[${name}] ${msg}`),\n        on: (event, f) => {                       // a plugin registers a hook\n            if !hooks.has(event) { hooks[event] = [] }\n            hooks[event].push({ plugin: name, fn: f })\n        },\n        send: (msg) => { inbox <- { from: name, msg: msg } },\n        store: {},                                // its own state, kept between runs\n    }\n}\n\n// fire an event: call every hook, each bounded by a deadline, each failure apart\nfn emit(event, data) {\n    let out = []\n    for h in hooks[event] ?? [] {\n        const r, err = vm.runInNewContext(\"hook(data)\", { hook: h.fn, data: data }, { timeout: 50ms, filename: h.plugin })\n        if err != nil {\n            out.push(`${h.plugin}: failed (${err.message})`)\n        } else {\n            out.push(`${h.plugin}: ${r}`)\n        }\n    }\n    return out\n}\n\n// ---------- the plugins: code the host did not write ----------\nconst sources = {\n    greeter: `\n        log(\"loaded\")\n        on(\"user.created\", (u) => {\n            send(\"welcome mail for \" + u.name)\n            return \"hello, \" + u.name\n        })`,\n    counter: `\n        store.count = 0\n        on(\"user.created\", (u) => {\n            store.count += 1\n            return \"users so far: \" + str(store.count)\n        })\n        // a function the host can call directly\n        fn report() { return { plugin: plugin, users: store.count } }`,\n    broken: `\n        on(\"user.created\", (u) => u.missing.field)   // a bug: fails, alone\n        on(\"tick\", (n) => { while true {} })         // a loop: stopped by the timeout`,\n}\n\nlet contexts = {}\nfor name, code in sources {\n    const ctx = vm.createContext(apiFor(name))\n    const _, err = vm.runInContext(code, ctx, { filename: name + \".fg\", timeout: 100ms })\n    if err != nil { print(\"could not load\", name, err.message) }\n    contexts[name] = ctx\n}\n\n// host → plugins: events\nfor line in emit(\"user.created\", { name: \"Ana\" }) { print(line) }\nfor line in emit(\"user.created\", { name: \"Rui\" }) { print(line) }\nfor line in emit(\"tick\", 1) { print(line) }\n\n// host → plugin: call a function the plugin defined, and read its state\nconst report = contexts.counter.report\nprint(\"report:\", report())\nprint(\"counter store:\", contexts.counter.sandbox.store)\n\n// plugins → host: the messages they sent, through the channel\nwhile len(inbox) > 0 {\n    const m = <-inbox\n    print(\"inbox:\", m.from, \"->\", m.msg)\n}\nprint(logs)\n\n// a plugin compiled once and run concurrently, each run in its own task\nconst scorer = vm.Script(\"score(x) * weight\")?\nconst tasks = [1, 2, 3].map((x) => scorer.spawn({ x: x, weight: 10, score: (v) => v * v }))\nprint(\"scores:\", vm.all(tasks)?)",
    "output": "broken: failed (broken.fg:2: runtime error: access '.field' not applicable to 'nil')\ncounter: users so far: 1\ngreeter: hello, Ana\nbroken: failed (broken.fg:2: runtime error: access '.field' not applicable to 'nil')\ncounter: users so far: 2\ngreeter: hello, Rui\nbroken: failed (broken.fg:3: runtime error: script execution timed out after 50ms)\nreport: {plugin: counter, users: 2}\ncounter store: {count: 2}\ninbox: greeter -> welcome mail for Ana\ninbox: greeter -> welcome mail for Rui\n[[greeter] loaded]\nscores: [10, 40, 90]",
    "outputTitle": "output"
   }
  ]
 },
 "mod-cli": {
  "id": "mod-cli",
  "group": "Integrations",
  "title": "fogu:cli",
  "import": "import cli from \"fogu:cli\"",
  "intro": "Terminal interaction: prompts (<code>dialoguer</code>), colors and terminal control (<code>console</code>), spinners and progress bars (<code>indicatif</code>), tables (<code>comfy-table</code>) and argument parsing (<code>clap</code>). Without a terminal on stdin (pipes, CI) the prompts read plain lines, so <code>echo Ana | fogu app.fg</code> works; spinners and bars draw on stderr, only on a terminal. Colors are off when stdout is not a terminal or <code>NO_COLOR</code> is set.",
  "blocks": [
   {
    "h3": "Prompts",
    "api": [
     [
      "cli.input(prompt, { default, allowEmpty, type: \"str\" | \"int\" | \"float\" })",
      "str | int | float · error",
      ""
     ],
     [
      "cli.password(prompt, { confirm: \"Repeat password\", allowEmpty })",
      "str · error",
      "Hidden input."
     ],
     [
      "cli.confirm(prompt, { default })",
      "bool · error",
      ""
     ],
     [
      "cli.select(prompt, items, { default, fuzzy, index })",
      "value | nil · error",
      "Items are strings or <code>{ label, value }</code>; nil when cancelled with Esc; <code>fuzzy</code> filters while typing."
     ],
     [
      "cli.multiSelect(prompt, items, { defaults, index })",
      "list | nil · error",
      "Without a terminal: names or numbers separated by commas."
     ]
    ],
    "example": "import cli from \"fogu:cli\"\nconst name = cli.input(\"Your name\", { default: \"Ana\" })?\nconst age = cli.input(\"Age\", { type: \"int\" })?\nconst lang = cli.select(\"Language\", [\"Fogu\", \"Rust\", { label: \"Go lang\", value: \"go\" }])?\nif cli.confirm(`Save ${name}?`, { default: true })? { print(name, age, lang) }",
    "output": "$ printf 'Bia\\n30\\n3\\ny\\n' | fogu app.fg\nBia 30 go",
    "outputTitle": "output (answers piped)"
   },
   {
    "h3": "Styles, terminal, spinners and tables",
    "api": [
     [
      "cli.style(text, ...styles)",
      "str",
      "<code>bold dim italic underline strike inverse</code>, colors <code>red green yellow blue magenta cyan white black gray</code>, <code>brightRed</code>, backgrounds <code>bgRed</code>, 256 colors <code>\"208\"</code> / <code>\"bg208\"</code>."
     ],
     [
      "cli.red(text) · green · yellow · blue · magenta · cyan · white · black · gray · bold · dim · italic · underline · strike · inverse",
      "str",
      ""
     ],
     [
      "cli.colors(on?) · cli.stripAnsi(s) · cli.textWidth(s) · cli.link(text, url)",
      "bool · str · int · str",
      "<code>colors(true)</code> forces colors."
     ],
     [
      "cli.isTTY(\"stdin\" | \"stdout\" | \"stderr\") · cli.size()",
      "bool · { columns, rows } | nil",
      ""
     ],
     [
      "cli.clear() · clearLine() · hideCursor() · showCursor() · readKey()",
      "",
      "<code>readKey</code> → a character or <code>Enter Escape Backspace Tab ArrowUp ArrowDown ArrowLeft ArrowRight Home End PageUp PageDown Delete</code>."
     ],
     [
      "cli.spinner(text, { frames })",
      "Spinner",
      "<code>text(t) succeed(msg?) fail(msg?) warn(msg?) info(msg?) stop()</code>."
     ],
     [
      "cli.progress(total, { message, prefix, template, chars })",
      "ProgressBar",
      "<code>inc(n = 1) set(n) length(n?) message(m) println(line) finish(msg?)</code> (<code>length()</code> returns the total), fields <code>position elapsed finished</code>. Templates of <code>indicatif</code>."
     ],
     [
      "cli.table(rows, { headers, style: \"rounded\" | \"utf8\" | \"ascii\" | \"markdown\" | \"none\", align, width })",
      "str",
      "Rows are lists or maps; numbers are right aligned."
     ]
    ],
    "example": "import cli from \"fogu:cli\"\nprint(cli.red(\"error\"), cli.style(\"ok\", \"bold\", \"green\"))\nprint(cli.table([[\"ana\", 3], [\"rui\", 15]], { headers: [\"name\", \"jobs\"] }))\nprint(cli.table([{ name: \"fogu\", stars: 9 }], { style: \"markdown\" }))\nconst bar = cli.progress(3)\nfor i in 0..3 { bar.inc() }\nbar.finish()\nprint(bar.position, cli.stripAnsi(cli.red(\"x\")))",
    "output": "error ok\n╭──────┬──────╮\n│ name ┆ jobs │\n╞══════╪══════╡\n│ ana  ┆    3 │\n│ rui  ┆   15 │\n╰──────┴──────╯\n| name | stars |\n|------|-------|\n| fogu |     9 |\n3 x",
    "outputTitle": "output"
   },
   {
    "h3": "Arguments",
    "api": [
     [
      "cli.parse(spec, argv = Fogu.args, { exit = true })",
      "map · error",
      "<code>spec</code>: <code>{ name, version, about, args: [...], commands: [{ name, about, args }], commandRequired }</code>. <code>--help</code> and <code>--version</code> print and exit; a usage error prints and exits with 2, or is an <code>error</code> value with <code>{ exit: false }</code>."
     ],
     [
      "arg: { name, type, short, long, help, positional, required, multiple, default, choices, env }",
      "",
      "Types <code>str int float bool count</code>; <code>multiple</code> gives a list. A subcommand sets <code>command</code> and its values in <code>args</code>."
     ]
    ],
    "example": "import cli from \"fogu:cli\"\nconst opts = cli.parse({\n    name: \"deploy\", version: \"1.0.0\", about: \"Deploys the app\",\n    args: [\n        { name: \"env\", positional: true, required: true, choices: [\"dev\", \"prod\"] },\n        { name: \"force\", short: \"f\", type: \"bool\", help: \"skip the checks\" },\n        { name: \"tag\", type: \"str\", multiple: true },\n        { name: \"verbose\", short: \"v\", type: \"count\" },\n    ],\n    commands: [{ name: \"logs\", args: [{ name: \"lines\", short: \"n\", type: \"int\", default: 10 }] }],\n}, [\"prod\", \"-f\", \"--tag\", \"a\", \"--tag\", \"b\", \"-vv\", \"logs\", \"-n\", \"5\"])\nprint(opts)",
    "output": "{args: {lines: 5}, command: logs, env: prod, force: true, tag: [a, b], verbose: 2}",
    "outputTitle": "output"
   }
  ]
 },
 "mod-html": {
  "id": "mod-html",
  "group": "HTML & browser",
  "title": "fogu:html",
  "import": "import html from \"fogu:html\"",
  "intro": "Parse HTML and query it with CSS selectors (scraping), render Jinja templates (minijinja), sanitize untrusted HTML (ammonia) and convert between HTML, plain text and Markdown. An invalid selector stops the program; template errors are error values.",
  "blocks": [
   {
    "h3": "Parsing and selectors",
    "api": [
     [
      "html.parse(text) · html.fragment(text)",
      "HtmlDocument",
      "A full document or a fragment."
     ],
     [
      "doc.select(css) · doc.find(css)",
      "list · HtmlElement | nil",
      "All matches · the first one."
     ],
     [
      "doc.title · doc.text · doc.html · doc.root",
      "",
      ""
     ],
     [
      "el.tag · el.text · el.html · el.outerHtml · el.id · el.classes · el.attrs · el.children · el.parent",
      "",
      "<code>text</code> has whitespace collapsed."
     ],
     [
      "el.attr(name) · el.hasClass(c) · el.select(css) · el.find(css) · el.closest(css) · el.matches(css)",
      "",
      ""
     ],
     [
      "html.select(text, css)",
      "list",
      "Parse + select in one call."
     ]
    ],
    "example": "import html from \"fogu:html\"\nimport http from \"fogu:http\"\nconst doc = html.parse(\"<ul id='news'><li><a href='/a'>Fogu 1.0</a> <b>new</b></li><li><a href='/b'>JIT notes</a></li></ul>\")\nfor a in doc.select(\"#news li > a\") {\n    print(a.text, \"→\", a.attr(\"href\"))\n}\nprint(doc.find(\"b\").closest(\"li\").find(\"a\").text, doc.find(\".missing\"))\n// scraping a real page: html.parse(http.get(url)?.text)",
    "output": "Fogu 1.0 → /a\nJIT notes → /b\nFogu 1.0 nil",
    "outputTitle": "output"
   },
   {
    "h3": "Templates (Jinja)",
    "api": [
     [
      "html.render(source, data)",
      "str · error",
      "Autoescaped; <code>{{ x | markdown }}</code> (its HTML is sanitized like <code>html.sanitize</code>: no scripts, event attributes or <code>javascript:</code> links) and <code>| striptags</code> are added to the Jinja filters. <code>nil</code> prints nothing and booleans print <code>true</code>/<code>false</code>."
     ],
     [
      "html.template(source, { autoescape = true })",
      "Template",
      "<code>t.render(data)</code>."
     ],
     [
      "html.templates(folder, { autoescape })",
      "Templates",
      "<code>render(name, data)</code>, <code>renderString(source, data)</code>, <code>has(name)</code>; <code>extends</code>/<code>include</code>/<code>import</code> load from the folder; autoescape by extension (an inline <code>renderString</code> template counts as <code>.html</code>)."
     ]
    ],
    "example": "import html from \"fogu:html\"\nconst page = html.render(\"<h1>{{ title }}</h1>{% for p in items %}<li>{{ loop.index }}. {{ p.name | upper }}</li>{% endfor %}\", {\n    title: \"Tom & Jerry\",\n    items: [{ name: \"café\" }, { name: \"pão\" }],\n})?\nprint(page)\nconst _, err = html.render(\"{% if %}\", {})\nprint(err)",
    "output": "<h1>Tom &amp; Jerry</h1><li>1. CAFÉ</li><li>2. PÃO</li>\nerror: html.render: syntax error: unexpected end of block (in <string>:1)",
    "outputTitle": "output"
   },
   {
    "h3": "Sanitizing and conversions",
    "api": [
     [
      "html.escape(text) · html.unescape(text)",
      "str",
      "Entities: named, decimal and hex."
     ],
     [
      "html.sanitize(text, { tags, addTags, removeTags, attributes, stripComments })",
      "str",
      "Removes scripts, event handlers and dangerous URLs."
     ],
     [
      "html.text(text) · el.toText()",
      "str",
      "Plain text with paragraphs, bullets and tab-separated cells."
     ],
     [
      "html.toMarkdown(text) · el.toMarkdown()",
      "str",
      "Headings, emphasis, links, images, lists, code blocks, quotes, tables."
     ],
     [
      "html.fromMarkdown(md, { sanitize })",
      "str",
      "CommonMark + tables, strikethrough, task lists, footnotes. Markdown lets raw HTML through: pass <code>sanitize: true</code> for text that is not the program's own (<code>&lt;script&gt;</code>, <code>onerror=</code>, <code>javascript:</code> links are removed)."
     ]
    ],
    "example": "import html from \"fogu:html\"\nprint(html.sanitize(\"<p onclick='steal()'>hi<script>alert(1)</script></p>\"))\nprint(html.toMarkdown(\"<h2>Notes</h2><p>Some <b>bold</b> and <a href='https://fogu.dev'>a link</a></p><ul><li>one</li><li>two</li></ul>\"))\nprint(html.fromMarkdown(\"**fogu** is *fun*\"))",
    "output": "<p>hi</p>\n## Notes\n\nSome **bold** and [a link](https://fogu.dev)\n\n- one\n- two\n<p><strong>fogu</strong> is <em>fun</em></p>",
    "outputTitle": "output"
   }
  ]
 },
 "mod-webview": {
  "id": "mod-webview",
  "group": "HTML & browser",
  "title": "fogu:webview",
  "import": "import webview from \"fogu:webview\"",
  "intro": "Drives a real browser (Chrome, Edge, Chromium or Brave) through the DevTools protocol: render JavaScript-heavy pages, click, type, run scripts, take screenshots and PDFs. The browser is found in <code>FOGU_CHROME</code>, the <code>path</code> option, the PATH or the usual install folders. Every command runs on a worker thread; the browser processes are closed when the program ends.",
  "blocks": [
   {
    "api": [
     [
      "webview.launch({ headless = true, path, args, width = 1280, height = 800, userAgent, timeout = 30s })",
      "Browser · error",
      ""
     ],
     [
      "webview.render(url, { wait, timeout })",
      "str · error",
      "The HTML after the page's JavaScript ran (shared headless browser)."
     ],
     [
      "webview.find()",
      "str | nil",
      "The browser that would be used."
     ],
     [
      "browser.open(url?, { wait = \"load\" | \"domcontentloaded\" | \"networkidle\" | \"none\", timeout })",
      "Page · error",
      "A new tab."
     ],
     [
      "browser.version() · browser.close()",
      "",
      ""
     ],
     [
      "page.goto(url, opts) · reload() · back() · forward()",
      "nil · error",
      ""
     ],
     [
      "page.title() · url() · content() · text(css?)",
      "str · error",
      ""
     ],
     [
      "page.eval(js, ...args)",
      "value · error",
      "An expression (promises are awaited) or a function called with JSON arguments."
     ],
     [
      "page.click(css) · type(css, text) · fill(css, value) · press(key)",
      "nil · error",
      "Real mouse/keyboard events; <code>press(\"Enter\")</code>."
     ],
     [
      "page.waitFor(css, timeout) · waitForNavigation(opts)",
      "nil · error",
      ""
     ],
     [
      "page.select(css)",
      "list · error",
      "<code>[{ tag, text, html, attrs }]</code> from the live DOM."
     ],
     [
      "page.setContent(html) · setViewport(w, h) · setHeaders(map)",
      "nil · error",
      ""
     ],
     [
      "page.screenshot({ fullPage, element })",
      "Image · error",
      "A <a href=\"#mod-image\">fogu:image</a> image."
     ],
     [
      "page.pdf(path?, { format = \"A4\", landscape, background = true, scale })",
      "nil | bytes · error",
      ""
     ],
     [
      "page.cookies() · setCookie({ name, value, url | domain })",
      "",
      ""
     ],
     [
      "page.close()",
      "nil",
      ""
     ]
    ],
    "example": "import webview from \"fogu:webview\"\nconst browser = webview.launch()?\nconst page = browser.open(\"https://example.com\")?\nprint(page.title()?)\nprint(page.eval(\"document.querySelectorAll('a').length\")?)\npage.screenshot({ fullPage: true })?.save(\"example.png\")?\npage.pdf(\"example.pdf\")?\nbrowser.close()",
    "output": "Example Domain\n1",
    "outputTitle": "output (with Chrome installed)"
   }
  ]
 },
 "mod-image": {
  "id": "mod-image",
  "group": "Images & charts",
  "title": "fogu:image",
  "import": "import image from \"fogu:image\"",
  "intro": "Create, transform, draw on and encode images (PNG, JPEG, WebP, GIF, BMP, ICO, TIFF), render SVG (resvg) and HTML, and build animated GIFs. Transformations return a <strong>new</strong> image; drawing methods change the image in place. Colors: <code>\"#rgb\"</code>, <code>\"#rrggbb(aa)\"</code>, CSS names, <code>\"rgb(r,g,b)\"</code>, <code>\"rgba(r,g,b,a)\"</code> or <code>[r, g, b, a?]</code>. Encoded data comes back as a <a class=\"underline\" href=\"#values\">buffer</a>; inputs also take a list of byte ints, base64 or a <code>data:</code> URL.",
  "blocks": [
   {
    "api": [
     [
      "image.new(w, h, background?) · image.open(path) · image.decode(buffer | bytes | base64 | dataUrl)",
      "Image · error",
      ""
     ],
     [
      "image.fromSvg(svg, { width, height, scale, background })",
      "Image · error",
      "Text uses the system fonts."
     ],
     [
      "image.fromHtml(html, { width = 800, height = 600, fullPage = true })",
      "Image · error",
      "Rendered by a headless Chrome/Edge (<a href=\"#mod-webview\">fogu:webview</a>)."
     ],
     [
      "image.info(path)",
      "{ width, height, format } · error",
      "Without decoding the pixels."
     ],
     [
      "image.gif(frames, { delay = 100ms, loop = 0, speed }) · image.writeGif(path, frames, opts)",
      "buffer · nil",
      "Frames: images or <code>{ image, delay }</code>."
     ],
     [
      "image.frames(path | buffer)",
      "list · error",
      "<code>[{ image, delay }]</code> of an animated GIF."
     ],
     [
      "image.color(c)",
      "list · error",
      "<code>[r, g, b, a]</code>; an invalid colour is an error value (elsewhere it stops the program)."
     ],
     [
      "img.width · img.height",
      "int",
      ""
     ],
     [
      "img.resize(w, h?, { fit = \"fill\" | \"contain\" | \"cover\", filter }) · thumbnail(w, h?) · crop(x, y, w, h)",
      "Image",
      "One side keeps the aspect ratio."
     ],
     [
      "img.rotate(degrees, { background }) · flipH() · flipV()",
      "Image",
      "Any angle; 90/180/270 are exact."
     ],
     [
      "img.grayscale() · invert() · blur(sigma) · sharpen(sigma, threshold)",
      "Image",
      ""
     ],
     [
      "img.brightness(d) · contrast(c) · hue(deg) · saturate(f) · opacity(f)",
      "Image",
      ""
     ],
     [
      "img.fill(c) · setPixel(x, y, c) · getPixel(x, y)",
      "nil · str",
      ""
     ],
     [
      "img.rect(x, y, w, h, { fill, stroke, width, radius }) · circle(cx, cy, r, opts) · ellipse(cx, cy, rx, ry, opts)",
      "nil",
      "Anti-aliased (tiny-skia)."
     ],
     [
      "img.line(x1, y1, x2, y2, { color, width }) · polygon([[x, y], …], { fill, stroke, closed })",
      "nil",
      ""
     ],
     [
      "img.text(str, x, y, { size = 16, color, font, bold, align }) · measureText(str, opts)",
      "nil · { width, height }",
      "<code>font</code>: a .ttf/.otf path or a family (<code>\"sans-serif\"</code>, <code>\"monospace\"</code>…)."
     ],
     [
      "img.paste(other, x, y, { opacity }) · drawSvg(svg, x, y, opts)",
      "nil",
      "Alpha-blended."
     ],
     [
      "img.save(path, { quality, background }) · encode(format) · toBase64(format) · toDataUrl(format)",
      "",
      "Format from the extension; JPEG flattens alpha over white. <code>encode</code> → buffer."
     ]
    ],
    "example": "import image from \"fogu:image\"\nconst card = image.new(320, 160, \"#1e293b\")\ncard.rect(16, 16, 96, 96, { fill: \"#f97316\", radius: 16 })\ncard.circle(250, 64, 40, { stroke: \"white\", width: 4 })\ncard.text(\"Fogu\", 130, 110, { size: 28, color: \"white\", bold: true })\ncard.save(\"card.png\")?\nprint(card.width, card.height, card.getPixel(30, 30))\nconst thumb = card.resize(160).grayscale()\nprint(thumb.width, thumb.height, image.info(\"card.png\")?)\nlet frames = []\nfor i in 0..4 {\n    const f = image.new(32, 32, \"white\")\n    f.circle(16, 16, 4 + i * 3, { fill: \"#f97316\" })\n    frames.push(f)\n}\nimage.writeGif(\"pulse.gif\", frames, { delay: 80ms })?\nprint(len(image.frames(\"pulse.gif\")?))",
    "output": "320 160 #f97316\n160 80 {format: png, height: 160, width: 320}\n4",
    "outputTitle": "output"
   }
  ]
 },
 "mod-plot": {
  "id": "mod-plot",
  "group": "Images & charts",
  "title": "fogu:plot",
  "import": "import plot from \"fogu:plot\"",
  "intro": "Charts in the style of matplotlib — line, scatter, area, bar (grouped), histogram and pie/donut — drawn as SVG and saved as SVG, PNG, JPEG or WebP. Works with lists and ranges (arrays and data frames from the <code>datascience</code> lib: pass <code>a.toList()</code> / <code>df.col(name)</code>).",
  "blocks": [
   {
    "api": [
     [
      "plot.figure({ title, xlabel, ylabel, width = 800, height = 450, theme = \"light\" | \"dark\", grid = true, legend = true, xmin, xmax, ymin, ymax, background })",
      "Figure",
      ""
     ],
     [
      "plot.palette",
      "list",
      "The default series colours, in order."
     ],
     [
      "fig.line(x?, y, { label, color, width, dash, marker, size, opacity }) · scatter(…) · area(…)",
      "nil",
      "<code>line(y)</code> uses 0, 1, 2… as x."
     ],
     [
      "fig.bar(categories, values, { label, color })",
      "nil",
      "Several <code>bar</code> calls are grouped."
     ],
     [
      "fig.hist(values, { bins = 10 }) · fig.pie(labels, values, { donut })",
      "nil",
      ""
     ],
     [
      "fig.hline(y, { color }) · vline(x) · text(x, y, str) · title(t) · xlabel(t) · ylabel(t)",
      "nil",
      ""
     ],
     [
      "fig.svg() · fig.image({ scale }) · fig.save(path, { scale = 2, quality })",
      "str · Image · nil",
      ""
     ],
     [
      "plot.line(x, y, options) · plot.bar · plot.scatter · plot.area · plot.hist · plot.pie",
      "Figure",
      "One-series shortcuts (options also take the figure options)."
     ]
    ],
    "example": "import plot from \"fogu:plot\"\nconst fig = plot.figure({ title: \"Sales\", xlabel: \"month\", ylabel: \"€\" })\nfig.area([1, 2, 3, 4, 5, 6], [10, 14, 9, 17, 21, 19], { label: \"2025\" })\nfig.line([1, 2, 3, 4, 5, 6], [8, 11, 13, 15, 14, 22], { label: \"2026\", dash: true, marker: true })\nfig.save(\"sales.png\")?\nconst langs = plot.figure({ title: \"Languages\", theme: \"dark\" })\nlangs.bar([\"Fogu\", \"Rust\", \"Go\"], [42, 30, 25], { label: \"2025\" })\nlangs.bar([\"Fogu\", \"Rust\", \"Go\"], [55, 33, 22], { label: \"2026\" })\nlangs.save(\"langs.svg\")?\nprint(plot.pie([\"A\", \"B\"], [70, 30], { donut: true }).svg().starts_with(\"<svg\"))",
    "output": "true",
    "outputTitle": "output"
   }
  ]
 },
 "mod-docker": {
  "id": "mod-docker",
  "group": "Containers & services",
  "title": "fogu:docker",
  "import": "import docker from \"fogu:docker\"",
  "intro": "Control Docker or Podman (containers, images, networks, volumes, compose projects, Swarm services) and write or edit Dockerfiles and compose files. Commands use the <code>docker</code>/<code>podman</code> CLI (<code>FOGU_CONTAINER_ENGINE</code> or <code>docker.use(\"podman\")</code>); <code>docker.remote(ssh)</code> runs everything on a server through <a href=\"#mod-ssh\">fogu:ssh</a>. A failing command is an error value with its stderr.",
  "blocks": [
   {
    "h3": "Containers, images, networks",
    "api": [
     [
      "docker.engine · docker.available() · docker.version() · docker.raw(args, { cwd })",
      "",
      "<code>raw</code> never fails on exit codes."
     ],
     [
      "docker.ps({ all, filter }) · docker.status(container)",
      "list · map",
      "<code>status</code>: running, state, health, exitCode, startedAt, restarts, image."
     ],
     [
      "docker.run(image, { name, detach = true, rm, ports, env, volumes, network, restart, labels, workdir, user, entrypoint, command, args })",
      "str · error",
      "The container id (or the output when <code>detach: false</code>)."
     ],
     [
      "docker.start(name) · stop · restart · kill · pause · unpause · rm(name, { force, volumes })",
      "nil · error",
      ""
     ],
     [
      "docker.logs(name, { tail, since, timestamps }) · exec(name, command, { user, workdir, env }) · inspect(name) · stats() · cp(from, to)",
      "",
      ""
     ],
     [
      "docker.images() · pull · push · tag · rmi · build(context, { tag, file, args, target, noCache, platform })",
      "",
      ""
     ],
     [
      "docker.networks() · volumes() · createNetwork · removeNetwork · createVolume · removeVolume · prune(what)",
      "",
      ""
     ]
    ]
   },
   {
    "h3": "Compose and Swarm services",
    "api": [
     [
      "docker.compose(file?, { project, cwd, envFile })",
      "ComposeProject",
      "On a remote engine a local compose file is copied first."
     ],
     [
      "p.up(services?, { detach = true, build, pull, wait, removeOrphans }) · down({ volumes, images }) · ps() · logs(svc?, { tail })",
      "",
      ""
     ],
     [
      "p.services() · p.status(service)",
      "list · map",
      "<code>{ name, state, running, status, health, containers, ports }</code>, including services not created yet."
     ],
     [
      "p.restart(svc?) · stop · start · pull · build · rm · exec(service, command) · config()",
      "",
      ""
     ],
     [
      "docker.services({ filter }) · docker.service(name)",
      "list · SwarmService",
      "Swarm: <code>status()</code>, <code>tasks()</code>, <code>restart()</code> (rolling), <code>stop()</code>, <code>start(n)</code>, <code>scale(n)</code>, <code>update({ image, replicas, env })</code>, <code>logs()</code>, <code>remove()</code>."
     ],
     [
      "docker.readCompose(path) · writeCompose(path, value) · composeString(value)",
      "",
      "Compose files as maps, written with the usual key order."
     ]
    ]
   },
   {
    "h3": "Dockerfiles",
    "api": [
     [
      "docker.dockerfile(from?, { as, platform }) · parseDockerfile(text) · readDockerfile(path)",
      "Dockerfile",
      ""
     ],
     [
      "df.from · run(cmd | [cmds]) · copy(src, dest, { from, chown, chmod }) · add · workdir · env(k, v | map) · arg · label · expose(…) · volume(…) · user · cmd · entrypoint · healthcheck(cmd, { interval, timeout, retries }) · comment · raw",
      "nil",
      "A list of commands becomes one <code>RUN</code> joined with <code>&amp;&amp;</code>."
     ],
     [
      "df.instructions · find(instr) · replace(instr, value) · insert(i, instr, value) · remove(i)",
      "",
      "Edit an existing Dockerfile."
     ],
     [
      "df.toString() · df.save(path = \"Dockerfile\")",
      "",
      ""
     ]
    ],
    "example": "import docker from \"fogu:docker\"\nconst df = docker.dockerfile(\"node:20-alpine\", { as: \"app\" })\ndf.workdir(\"/app\")\ndf.copy(\"package*.json\", \".\")\ndf.run([\"npm ci --omit=dev\", \"npm cache clean --force\"])\ndf.env({ NODE_ENV: \"production\" })\ndf.expose(3000)\ndf.cmd([\"node\", \"server.js\"])\nprint(df.toString())\ndocker.writeCompose(\"compose.yaml\", { services: { web: { build: \".\", ports: [\"3000:3000\"], restart: \"always\" } } })?\nprint(docker.composeString(docker.readCompose(\"compose.yaml\")?))",
    "output": "FROM node:20-alpine AS app\nWORKDIR /app\nCOPY package*.json .\nRUN npm ci --omit=dev \\\n    && npm cache clean --force\nENV NODE_ENV=production\nEXPOSE 3000\nCMD [\"node\",\"server.js\"]\n\nservices:\n  web:\n    build: .\n    restart: always\n    ports:\n    - 3000:3000",
    "outputTitle": "output"
   },
   {
    "example": "import docker from \"fogu:docker\"\nimport ssh from \"fogu:ssh\"\nconst id = docker.run(\"nginx:alpine\", { name: \"web\", ports: { \"8080\": \"80\" } })?\nprint(docker.status(\"web\")?.running, docker.exec(\"web\", \"nginx -v\")?.stderr)\ndocker.rm(\"web\", { force: true })?\nconst app = docker.compose(\"compose.yaml\", { project: \"shop\" })\napp.up()?\nfor s in app.services()? { print(s.name, s.state) }\napp.restart(\"web\")?\nconst prod = docker.remote(ssh.connect(\"deploy@prod.example.com\")?)\nprint(prod.ps()?)",
    "output": "true nginx version: nginx/1.27.2\nweb running\nworker running\n[{Names: shop-web-1, State: running, …}]",
    "outputTitle": "output (with Docker)"
   }
  ]
 },
 "mod-service": {
  "id": "mod-service",
  "group": "Containers & services",
  "title": "fogu:service",
  "import": "import service from \"fogu:service\"",
  "intro": "Linux services with systemd: generate unit files and <code>service.sh</code> management scripts, install, deploy, control and inspect them — locally or on a server with <code>{ ssh }</code>. Commands run <code>systemctl</code>/<code>journalctl</code> (with <code>sudo -n</code> when <code>sudo: true</code>).",
  "blocks": [
   {
    "api": [
     [
      "service.define({ name, exec, args, description, user = \"root\", group, workdir, env, envFile, after = \"network.target\", type = \"simple\", restart = \"always\", restartSec = 5, limitNofile = 65535, wantedBy, extra, sudo, dir, ssh })",
      "Service",
      "<code>extra</code>: <code>{ Service: { MemoryMax: \"1G\" } }</code>; <code>ssh</code>: a connection or <code>\"user@host\"</code>."
     ],
     [
      "svc.unit() · svc.script()",
      "str",
      "The <code>.service</code> file · a bash script: <code>create start stop restart status remove logs</code>."
     ],
     [
      "svc.writeUnit(path?) · svc.writeScript(path = \"service.sh\") · svc.installScript(path)",
      "nil · error",
      "<code>installScript</code> writes it on the (remote) host."
     ],
     [
      "svc.install() · svc.uninstall()",
      "nil · error",
      "Unit file, daemon-reload, enable · stop, disable, remove."
     ],
     [
      "svc.deploy(localBinary)",
      "nil · error",
      "Copies the program to its <code>exec</code> path (scp on a server), installs and restarts."
     ],
     [
      "svc.start() · stop · restart · reload · enable · disable · isActive() · isEnabled() · logs({ lines, since })",
      "",
      ""
     ],
     [
      "svc.status() · service.status(name, { ssh })",
      "map · error",
      "<code>{ active, sub, enabled, running, pid, memory, since, exitStatus, description }</code>."
     ],
     [
      "service.list({ all, ssh }) · service.start(name, { sudo, ssh }) · stop · restart · reload · enable · disable · logs(name, opts) · daemonReload()",
      "",
      ""
     ],
     [
      "service.parseUnit(text) · service.readUnit(name | path, { ssh }) · service.unitString(map)",
      "",
      "Unit files as <code>{ Unit: {…}, Service: {…}, Install: {…} }</code>."
     ]
    ],
    "example": "import service from \"fogu:service\"\nconst kv = service.define({\n    name: \"microaitec-kv\",\n    exec: \"/apps/microaitec/kv/one_kv\",\n    args: [\"--port\", \"9000\"],\n    workdir: \"/apps/microaitec/kv\",\n    env: { RUST_LOG: \"info\" },\n})\nprint(kv.unit())\nkv.writeScript(\"service.sh\")?           // ./service.sh create | start | stop | restart | status | remove | logs\nprint(service.parseUnit(kv.unit()).Service.ExecStart)",
    "output": "[Unit]\nDescription=microaitec-kv\nAfter=network.target\n\n[Service]\nType=simple\nUser=root\nWorkingDirectory=/apps/microaitec/kv\nEnvironment=\"RUST_LOG=info\"\nExecStart=/apps/microaitec/kv/one_kv --port 9000\nRestart=always\nRestartSec=5\nLimitNOFILE=65535\n\n[Install]\nWantedBy=multi-user.target\n\n/apps/microaitec/kv/one_kv --port 9000",
    "outputTitle": "output"
   },
   {
    "example": "import service from \"fogu:service\"\nimport ssh from \"fogu:ssh\"\nconst server = ssh.connect(\"deploy@prod.example.com\")?\nconst api = service.define({ name: \"api\", exec: \"/opt/api/api\", workdir: \"/opt/api\", sudo: true, ssh: server })\napi.deploy(\"target/release/api\")?       // upload, install the unit, restart\nprint(api.status()?.running)\nprint(api.logs({ lines: 20 })?)",
    "output": "true\n2026-10-15T20:12:01+00:00 prod api[4121]: listening on :8080",
    "outputTitle": "output (with a server)"
   }
  ]
 },
 "mod-zip": {
  "id": "mod-zip",
  "group": "Archives & serialization",
  "title": "fogu:zip",
  "import": "import zip from \"fogu:zip\"",
  "intro": "ZIP archives (create, extract, list, read, append; AES-256 passwords), tar and tar.gz archives and gzip data. Extraction refuses entries that would escape the target folder. Binary data comes back as a <a class=\"underline\" href=\"#values\">buffer</a> (inputs also take a str or a list of byte ints).",
  "blocks": [
   {
    "api": [
     [
      "zip.zip(dest, source | [sources], { level = 6, store, password })",
      "int · error",
      "Folders are added recursively, named like <code>zip -r</code>; returns the number of files."
     ],
     [
      "zip.write(dest, { \"name\": str | bytes, \"folder/\": nil }, opts)",
      "nil · error",
      "An archive from memory."
     ],
     [
      "zip.add(zipPath, name, content, opts)",
      "nil · error",
      "Appends to an existing archive."
     ],
     [
      "zip.unzip(src, dest = \".\", { password, only: [names] })",
      "list · error",
      "The extracted paths."
     ],
     [
      "zip.list(src) · zip.read(src, name, { bytes, password })",
      "list · str | buffer",
      "<code>[{ name, size, compressedSize, isDir, encrypted, modified }]</code>."
     ],
     [
      "zip.tar(dest, sources) · zip.untar(src, dest) · zip.listTar(src)",
      "",
      "<code>.tar.gz</code>/<code>.tgz</code> are gzip-compressed."
     ],
     [
      "zip.gzip(str | bytes, { level }) · zip.gunzip(bytes, { bytes })",
      "buffer · str | buffer",
      ""
     ],
     [
      "zip.gzipFile(src, dest?) · zip.gunzipFile(src, dest?)",
      "str · error",
      "The written path."
     ]
    ],
    "example": "import zip from \"fogu:zip\"\nimport fs from \"fogu:fs\"\nfs.mkdir(\"site/css\")?\nfs.writeText(\"site/index.html\", \"<h1>hi</h1>\")?\nfs.writeText(\"site/css/app.css\", \"h1 { color: red }\")?\nprint(zip.zip(\"site.zip\", \"site\")?)\nfor e in zip.list(\"site.zip\")? { print(e.name, e.size) }\nprint(zip.read(\"site.zip\", \"site/index.html\")?)\nprint(zip.unzip(\"site.zip\", \"copy\")?)\nzip.zip(\"secret.zip\", \"site/index.html\", { password: \"s3cret\" })?\nprint(zip.read(\"secret.zip\", \"index.html\", { password: \"s3cret\" })?)\nzip.tar(\"site.tar.gz\", \"site\")?\nprint(zip.untar(\"site.tar.gz\", \"restored\")?)\nprint(zip.gunzip(zip.gzip(\"hello hello hello\"))?)",
    "output": "2\nsite/ 0\nsite/css/ 0\nsite/css/app.css 17\nsite/index.html 11\n<h1>hi</h1>\n[copy/site/css/app.css, copy/site/index.html]\n<h1>hi</h1>\n[restored/site/css/app.css, restored/site/index.html]\nhello hello hello",
    "outputTitle": "output"
   }
  ]
 },
 "mod-protobuf": {
  "id": "mod-protobuf",
  "group": "Archives & serialization",
  "title": "fogu:protobuf",
  "import": "import protobuf from \"fogu:protobuf\"",
  "intro": "Protocol Buffers without code generation: <code>.proto</code> files are compiled at run time in pure Rust (protox — no <code>protoc</code>), messages are encoded from and decoded to Fogu maps (prost-reflect). Field names follow the proto3 JSON mapping (camelCase; <code>protoNames</code> for the original ones); 64-bit integers are ints; <code>bytes</code> fields are base64 text; well-known types (<code>Timestamp</code>, <code>Duration</code>…) use their JSON forms.",
  "blocks": [
   {
    "api": [
     [
      "protobuf.load(path | [paths], { includes: [folders] })",
      "ProtoSchema · error",
      "Imports are searched in <code>includes</code> (default: the files' folders)."
     ],
     [
      "protobuf.parse(source, { name, imports: { \"file.proto\": source } })",
      "ProtoSchema · error",
      "Google's well-known types are built in."
     ],
     [
      "protobuf.loadDescriptor(path | bytes)",
      "ProtoSchema · error",
      "A FileDescriptorSet (<code>protoc --descriptor_set_out</code>, <code>buf build</code>)."
     ],
     [
      "schema.messages · schema.enums · schema.services",
      "list",
      "Services: <code>{ name, methods: [{ name, input, output, clientStreaming, serverStreaming }] }</code>."
     ],
     [
      "schema.encode(type, map) · schema.decode(type, bytes, { defaults, protoNames, enumNumbers })",
      "buffer · map",
      "Unknown fields and wrong types are error values; so is a proto2 message without one of its <code>required</code> fields, written or read."
     ],
     [
      "schema.toJson(type, bytes) · schema.fromJson(type, json) · schema.validate(type, map)",
      "",
      "proto3 JSON."
     ],
     [
      "schema.fields(type) · schema.enumValues(enum)",
      "list · map",
      "<code>[{ name, jsonName, number, type, repeated, map }]</code>."
     ],
     [
      "schema.descriptor() · schema.saveDescriptor(path)",
      "buffer · nil",
      ""
     ]
    ],
    "example": "import protobuf from \"fogu:protobuf\"\nconst schema = protobuf.parse(\"\nsyntax = \\\"proto3\\\";\npackage shop;\nenum Status { UNKNOWN = 0; PAID = 1; }\nmessage Item { string sku = 1; int32 qty = 2; double price = 3; }\nmessage Order { int64 id = 1; string customer_name = 2; repeated Item items = 3; Status status = 4; }\n\")?\nprint(schema.messages)\nconst bytes = schema.encode(\"shop.Order\", { id: 42, customerName: \"Ana\", items: [{ sku: \"cafe\", qty: 2, price: 4.5 }], status: \"PAID\" })?\nprint(len(bytes), \"bytes\")\nprint(schema.decode(\"shop.Order\", bytes)?)\nprint(schema.toJson(\"shop.Order\", bytes)?)\nconst _, err = schema.encode(\"shop.Item\", { nope: 1 })\nprint(err)",
    "output": "[shop.Item, shop.Order]\n28 bytes\n{customerName: Ana, id: 42, items: [{price: 4.5, qty: 2, sku: cafe}], status: PAID}\n{\"id\":\"42\",\"customerName\":\"Ana\",\"items\":[{\"sku\":\"cafe\",\"qty\":2,\"price\":4.5}],\"status\":\"PAID\"}\nerror: protobuf: unrecognized field name 'nope' at line 1 column 7",
    "outputTitle": "output"
   }
  ]
 }
};
