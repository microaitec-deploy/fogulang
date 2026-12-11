"""Differential test of the engines: a program keeps its meaning whatever engine runs
it. Random deterministic programs run four times — the interpreter (`--no-jit`, the
semantic reference), the JIT with the thresholds of tests/spec.rs (FOGU_JIT_CALLS=1,
FOGU_JIT_LOOPS=2) as a release build runs it, the bytecode VM (`--engine=vm`) and the
VM without the JIT — and stdout, stderr and the exit code must be the same in all four.
A fifth run has FIR's verifier on (FOGU_FIR_CHECK=1, as tests/spec.rs runs the JIT): a
unit it refuses runs on the interpreter there, so its stdout and exit code must still
agree, and each such refusal is reported ("does not verify"): a release build, without
the verifier, compiles that unit as it was built.

    python3 tests/stress/engines_diff.py target/release/fogu 1 2000

Arguments: the fogu binary, the first seed, how many programs, then optionally the
folder for the programs (default tests/stress/engines_diff.out). A program that
differs is kept there as bad<seed>.fg, with the five outputs in bad<seed>.json; the
line printed for it names the runs that differ ("verify": a unit FIR's verifier
refused). Not part of `cargo test` (about 0.25 s a program: 2 000 programs in about
2 minutes as four seed ranges at once, macOS); run it after any change to the JIT, FIR,
the VM or the interpreter's semantics. Several seed ranges can run at once, into the
same folder.

Each program is 5 to 10 units, each a function and the code that calls it and
prints what it returns:
- numeric functions of ints, of floats or of both: arithmetic, bit operators, `**`,
  division and remainder by constants (the JIT's `div_const`), sized conversions
  (`int8(x)` …), `math.*`, `if` / `while` / `loop` / `for` over a range, `match`,
  calls of earlier numeric functions; some are annotated (`a: int32`, `: float`).
  Each is called from a loop (so the JIT compiles the function and the loop); some
  are then called with a float after being compiled for ints. About one program in
  three has a function with large literals and unguarded division, meant to overflow
  or divide by zero: the error, its line and the exit code are compared too. The
  others keep their ints small (`% 1009`) so the program runs on;
- loops at the top level, which the JIT compiles mid-run: `for x in xs`, `xs[i]`,
  `push`, `m[k]`, `m[k] = v`, `break`, `continue`, over ints (half the lists have a
  float among them, so the loop's speculation fails and it goes back to the
  interpreter) or over texts;
- recursion: direct, with an accumulator, mutual (`even` / `odd`), on floats;
- in half the programs, a last unit of arithmetic the JIT may emit without its
  overflow check because a condition, a `%`, a `&` or a loop bounds an operand,
  called with values up to the extremes of int: the first overflow ends the program,
  which is why about half the programs end with a runtime error;
- strings (Unicode included), lists (plain and sized: `list<i64>`, `list<f64>`,
  `list<u8>`), maps (order, `?.`, `??`), structs with `embed`, `new`, methods and
  `equals`, closures, errors with `?` and `[v, err]`, `defer`, `match` with guards.

The JIT only takes the numeric subset (docs/jit.md): the other units are compared
between the interpreter and the VM, the JIT running them through its fallback.
Programs never use the clock, randomness, tasks or I/O. A program the interpreter
refuses before running (a static error) is a bug of this generator: it is counted
apart, as "static"."""
import json, os, random, subprocess, sys

MODES = {
    "interp": (["--no-jit"], {}),
    "jit": ([], {}),
    "vm": (["--engine=vm"], {}),
    "vm-nojit": (["--engine=vm", "--no-jit"], {}),
    # FIR's verifier on, as tests/spec.rs runs the JIT: a unit that does not verify is
    # refused (and said on stderr), so only stdout and the exit code are compared, and
    # every refusal of that kind is reported apart — it is a defect of FIR even when
    # the outputs agree
    "jit-check": ([], {"FOGU_FIR_CHECK": "1", "FOGU_FIR_DEBUG": "1"}),
}

HEAD = '''import math from "fogu:math"
fn nz(x) { return x == 0 ? 1 : x }
'''

SMALL = list(range(-9, 10))
BIG = ["1000003", "65535", "2147483647", "-2147483648", "4294967296", "123456789", "9223372036854775807", "-9223372036854775807",
       "(-9223372036854775807 - 1)"]
# divisors the JIT turns into shifts and multiplications (`div_const`), and the ones it leaves alone
DIVS = ["1", "-1", "2", "3", "7", "8", "16", "-8", "10", "1000", "1024", "-7", "4611686018427387904"]
SIZED = ["int8", "int16", "int32", "uint8", "uint16", "uint32"]
FLOATS = ["0.5", "1.5", "-2.25", "3.0", "0.1", "1e3", "-0.0", "2.5e-3", "1e300", "7.0"]
STRS = ['"a"', '"abc"', '""', '"é"', '"日本"', '"a,b,c"', '" pad "', '"x😀y"', '"Hello"', '"aaa"']


class Num:
    """A numeric function: ints (kind 'i'), floats ('f') or both ('m')."""

    def __init__(self, r, name, kind, callees, risky):
        self.r, self.name, self.kind, self.callees, self.risky = r, name, kind, callees, risky
        self.lines, self.n = [], 0
        self.scopes = [["a", "b"]]   # assignable names
        self.readonly = []          # loop variables in scope
        self.counters = 0
        self.bits = False

    def names(self):
        return [n for s in self.scopes for n in s]

    def lit(self):
        r = self.r
        if self.kind == "f" or (self.kind == "m" and r.random() < 0.4):
            return r.choice(FLOATS)
        if self.risky and r.random() < 0.15:
            return r.choice(BIG)
        return str(r.choice(SMALL))

    def expr(self, d=0):
        r = self.r
        c = r.random()
        if d > 3 or c < 0.3:
            if r.random() >= 0.7:
                return self.lit()
            v = r.choice(self.names() + self.readonly)
            return f"float({v})" if self.kind == "f" and v in self.readonly else v
        a, b = self.expr(d + 1), self.expr(d + 1)
        if c < 0.62:
            return f"({a} {r.choice(['+', '-', '*', '+', '-'])} {b})"
        if c < 0.70:
            op = r.choice(["/", "%"])
            if self.risky and r.random() < 0.3:
                return f"({a} {op} {b})"
            if self.kind == "i":
                return f"({a} {op} ({b} == 0 ? 1 : {b}))"
            if self.kind == "f":
                return f"({a} {op} ({b} == 0.0 ? 1.0 : {b}))"
            return f"({a} {op} nz({b}))"
        if c < 0.735 and self.kind == "i":
            return f"({a} {r.choice(['/', '%'])} {r.choice(DIVS)})"
        if c < 0.745 and self.kind == "i":
            return f"{r.choice(SIZED)}({a})"
        if c < 0.76 and self.kind == "i":
            self.bits = True
            op = r.choice(["&", "|", "^", "<<", ">>"])
            if op in ("<<", ">>"):
                return f"({a} {op} ({b} & {r.choice(['7', '15', '63'])}))"
            return f"({a} {op} {b})"
        if c < 0.78 and self.kind == "i":
            self.bits = True
            return f"(~{a})"
        if c < 0.81:
            return f"({a} ** (({b} & 1) + 1))" if self.kind == "i" else f"(float({a}) ** {r.choice(['2', '0.5', '3', '-1'])})"
        if c < 0.86:
            return f"({self.cond(d + 1)} ? {a} : {b})"
        if c < 0.90 and self.callees:
            f = r.choice(self.callees)
            return f"{f}({a}, {b})"
        if c < 0.94:
            if self.kind == "i":
                return r.choice([f"math.abs({a})", f"math.min({a}, {b})", f"math.max({a}, {b})", f"(-({a}))"])
            if self.kind == "f":
                return r.choice([f"math.sqrt(math.abs({a}))", f"math.abs({a})", f"math.sin({a})", f"math.min({a}, {b})", f"(-({a}))",
                                 f"float(math.floor({a}))", f"float(math.ceil({a}))", f"math.pow({a}, 2.0)", f"float32({a})"])
            return r.choice([f"math.sqrt(math.abs({a}))", f"math.floor({a})", f"math.abs({a})", f"math.sin({a})",
                             f"math.min({a}, {b})", f"float({a})", f"(-({a}))"])
        if c < 0.97:
            return f"match {a} {{ 0 => {b}, 1 | 2 => ({b} + 1), v if v < 0 => v, _ => {self.lit()} }}"
        return f"(if {self.cond(d + 1)} {{ {a} }} else {{ {b} }})"

    def cond(self, d=0):
        r = self.r
        a, b = self.expr(d + 1), self.expr(d + 1)
        c = f"{a} {r.choice(['<', '<=', '>', '>=', '==', '!='])} {b}"
        x = r.random()
        if x < 0.15:
            return f"({c} && {self.expr(d + 2)} != {self.lit()})"
        if x < 0.25:
            return f"({c} || {self.expr(d + 2)} > {self.lit()})"
        if x < 0.3:
            return f"!({c})"
        return c

    def bound(self, e):
        """Keeps the ints of a function that is not meant to overflow small."""
        return e if self.risky or self.kind != "i" else f"({e}) % 1009"

    def emit(self, s):
        self.lines.append("    " * len(self.scopes) + s)

    def stmt(self, d):
        r = self.r
        c = r.random()
        if c < 0.25 or len(self.names()) < 3:
            self.n += 1
            v = f"x{self.n}"
            self.emit(f"let {v} = {self.bound(self.expr())}")
            self.scopes[-1].append(v)
        elif c < 0.5:
            v = r.choice(self.names())
            ops = ['=', '=', '+=', '-=', '*='] if self.risky or self.kind != "i" else ['=', '=', '+=', '-=']
            self.emit(f"{v} {r.choice(ops)} {self.bound(self.expr())}")
        elif c < 0.62 and d < 3:
            self.emit(f"if {self.cond()} {{")
            self.block(d)
            if r.random() < 0.5:
                self.emit("} else {")
                self.block(d)
            self.emit("}")
        elif c < 0.74 and d < 3:
            self.counters += 1
            i = f"i{self.counters}"
            lo = r.choice(["0", "1", "-2"])
            hi = r.choice(["3", "5", "8", f"({r.choice(self.names())} & 7)"]) if self.kind == "i" else r.choice(["3", "5", "8"])
            self.bits = self.bits or "&" in hi
            self.emit(f"for {i} in {lo}..{hi} {{")
            self.readonly.append(i)
            self.block(d)
            self.readonly.pop()
            self.emit("}")
        elif c < 0.82 and d < 3:
            self.counters += 1
            k = f"k{self.counters}"
            self.emit(f"let {k} = 0")
            self.emit(f"while {k} < {r.choice(['3', '6', '10'])} {{")
            self.scopes.append([])
            self.emit(f"{k} += 1")
            if r.random() < 0.3:
                self.emit(f"if {self.cond()} {{ {r.choice(['continue', 'break'])} }}")
            for _ in range(r.randint(1, 3)):
                self.stmt(d + 1)
            self.scopes.pop()
            self.emit("}")
        elif c < 0.86 and d < 3:
            self.counters += 1
            k = f"k{self.counters}"
            self.emit(f"let {k} = 0")
            self.emit("loop {")
            self.scopes.append([])
            self.emit(f"{k} += 1")
            self.emit(f"if {k} > {r.choice(['2', '4', '7'])} {{ break }}")
            for _ in range(r.randint(1, 3)):
                self.stmt(d + 1)
            self.scopes.pop()
            self.emit("}")
        elif c < 0.92:
            self.emit(f"match {self.expr(2)} {{")
            self.emit(f"    0 => print(\"{self.name} zero\")")
            self.emit(f"    n if n > {self.lit()} => print(\"{self.name} big\")")
            self.emit("    _ => nil")
            self.emit("}")
        elif c < 0.96 and d < 3:
            self.emit(f"if {self.cond()} {{ return {self.expr()} }}")
        else:
            self.emit(f"print(\"{self.name}\", {self.expr(2)})")

    def block(self, d):
        self.scopes.append([])
        for _ in range(self.r.randint(1, 3)):
            self.stmt(d + 1)
        self.scopes.pop()

    def build(self):
        self.typed = self.kind != "m" and self.r.random() < 0.3
        if self.typed and self.kind == "i":
            ta, tb = self.r.choice([("int", "int"), ("int32", "int32"), ("int", "int16")])
            self.lines.append(f"fn {self.name}(a: {ta}, b: {tb}){self.r.choice(['', ': int'])} {{")
        elif self.typed:
            self.lines.append(f"fn {self.name}(a: float, b: float){self.r.choice(['', ': float'])} {{")
        else:
            self.lines.append(f"fn {self.name}(a, b) {{")
        for _ in range(self.r.randint(2, 7)):
            self.stmt(0)
        self.emit(f"return {self.expr()}")
        self.lines.append("}")
        return "\n".join(self.lines)


def num_driver(r, name, kind, bits, typed):
    if kind == "f":
        args = r.choice(["float(i) * 0.5, 1.25", "float(i) - 3.5, float(i * i)", "0.1 * float(i), -2.0"])
        once = f"{name}(2.5, -1.5)"
    else:
        args = r.choice(["i - 5, i * 3 + 1", "i, 7 - i", "i * i, i - 2", "-i, i"])
        once = f"{name}(7, -3)"
    other = ""
    if kind != "f" and not bits and not typed and r.random() < 0.35:
        other = f'\n    print("{name} float", {name}(1.5, 2))'   # compiled for ints, now a float
    if kind == "f" and not typed and r.random() < 0.15:
        other = f'\n    print("{name} int", {name}(3, 4))'
    n = r.choice([5, 20, 60])
    return (f"{{\n    let acc = 0\n    for i in 0..{n} {{\n        let r = {name}({args})\n        acc = acc + r\n    }}\n"
            f"    print(\"{name}\", acc, {once}){other}\n}}")


def s_expr(r, d, vs):
    c = r.random()
    if d > 2 or c < 0.25:
        return r.choice(vs) if r.random() < 0.6 else r.choice(STRS)
    a = s_expr(r, d + 1, vs)
    b = s_expr(r, d + 1, vs)
    return r.choice([
        f"({a} + {b})", f"{a}.upper()", f"{a}.lower()", f"{a}.trim()", f'{a}.replace("a", "<>")',
        f"{a}.repeat(n & 3)", f"{a}.slice(1, 3)", f"{a}.slice(-2)", f"`${{{a}}}:${{n}}`", "str(n)", "str(n * 1.5)",
        f'{a}.split(",").join("+")', f'{a}.chars().reverse().join("")', f"(len({a}) > 2 ? {a} : {b})",
        f'({a} < {b} ? "lt" : "ge")', f'({a}.contains("a") ? {a} : "no")', f'({a}.starts_with("H") ? "H" : {b})',
        f'str({a} == {b})', f'str(len({a}.split("")))',
    ])


def str_unit(r, name):
    lines = [f"fn {name}(s, n) {{", "    let t = s"]
    vs = ["s", "t"]
    for k in range(r.randint(2, 6)):
        c = r.random()
        if c < 0.5:
            lines.append(f"    t = {s_expr(r, 0, vs)}")
        elif c < 0.7:
            lines.append(f"    let u{k} = {s_expr(r, 0, vs)}")
            vs.append(f"u{k}")
        elif c < 0.85:
            lines.append(f"    for i in 0..(n % 4) {{ t = t + str(i) + {r.choice(STRS)} }}")
        else:
            lines.append(f"    for ch in {r.choice(vs)}.chars() {{ if ch == \"a\" {{ t = t + \"!\" }} }}")
    lines.append(f"    return t + \"|\" + str(len(t))")
    lines.append("}")
    calls = "\n".join(f'print("{name}", {name}({r.choice(STRS)}, {r.randint(-2, 7)}))' for _ in range(3))
    loop = f'{{\n    let all = ""\n    for i in 0..{r.choice([3, 30])} {{ all = {name}(all.slice(0, 6), i) }}\n    print("{name} loop", all)\n}}'
    return "\n".join(lines) + "\n" + calls + "\n" + loop


def list_unit(r, name):
    decl = r.choice(["let xs = []", "let xs: list<i64> = []", "let xs: list<f64> = []", "let xs = [1, \"two\", nil]", "let xs: list<u8> = []"])
    conv = {"let xs: list<f64> = []": "float", "let xs: list<u8> = []": "u8"}.get(decl, "int")
    def val(e):
        if conv == "float":
            return f"float({e})"
        if conv == "u8":
            return f"(({e}) & 255)"
        return e
    ops = []
    for _ in range(r.randint(3, 9)):
        c = r.random()
        if c < 0.3:
            ops.append(f"for i in 0..{r.randint(1, 9)} {{ xs.push({val(r.choice(['i', 'i * n', 'n - i', 'i * i']))}) }}")
        elif c < 0.38:
            ops.append(f"xs.insert(0, {val('n')})")
        elif c < 0.44:
            ops.append("if len(xs) > 0 { print(\"pop\", xs.pop()) }")
        elif c < 0.5:
            ops.append("if len(xs) > 0 { print(\"shift\", xs.shift()) }")
        elif c < 0.56:
            ops.append("if len(xs) > 0 { xs[len(xs) / 2] = xs[0] }")
        elif c < 0.62:
            ops.append("if len(xs) > 0 { print(\"ends\", xs[-1], xs.first(), xs.last()) }")
        elif c < 0.68:
            ops.append("print(\"slice\", xs.slice(1, 4), xs.reverse(), len(xs))")
        elif c < 0.74:
            ops.append("print(\"mf\", xs.map((x) => typeof(x) == \"int\" || typeof(x) == \"float\" ? x * 2 : x), xs.filter((x) => x != nil))")
        elif c < 0.8:
            ops.append("print(\"sum\", xs.reduce((a, x) => typeof(x) == \"int\" || typeof(x) == \"float\" ? a + x : a, 0))")
        elif c < 0.85:
            ops.append("print(\"has\", xs.contains(3), xs.index_of(3), xs.find((x) => x == 4), xs.any((x) => x == 0), xs.all((x) => x != nil))")
        elif c < 0.9:
            ops.append("print(\"clone\", xs == xs.clone(), xs.concat([1]) == xs)")
        elif c < 0.95:
            ops.append("{ let tot = 0; for i, x in xs { if typeof(x) == \"int\" { tot = tot + i * x } }; print(\"tot\", tot) }")
        else:
            ops.append("print(\"join\", xs.map((x) => str(x)).join(\",\"))")
    body = "\n    ".join(ops)
    sortit = "xs.sort()" if decl != "let xs = [1, \"two\", nil]" else "xs.sort((a, b) => str(a) < str(b) ? -1 : 1)"
    return (f"fn {name}(n) {{\n    {decl}\n    {body}\n    {sortit}\n    return xs\n}}\n"
            f'print("{name}", {name}(3))\nprint("{name}", {name}(-2))\n'
            f'{{\n    let c = 0\n    for i in 0..25 {{ c = c + len({name}(i)) }}\n    print("{name} n", c)\n}}')


def map_unit(r, name):
    keys = ['"a"', '"b"', '"zz"', '"é"', '"10"', '"2"']
    ops = []
    for _ in range(r.randint(3, 9)):
        c = r.random()
        k = r.choice(keys)
        if c < 0.3:
            ops.append(f"m[{k}] = n * {r.randint(1, 5)}")
        elif c < 0.4:
            ops.append(f"m.x{r.randint(0, 3)} = [n, {k}]")
        elif c < 0.5:
            ops.append(f"m.remove({k})")
        elif c < 0.6:
            ops.append(f"print(\"get\", m[{k}], m.get({k}), m.has({k}), m?.nope?.deep ?? \"dflt\")")
        elif c < 0.7:
            ops.append("print(\"kv\", m.keys(), m.values(), len(m))")
        elif c < 0.78:
            ops.append("for k, v in m { if typeof(v) == \"int\" { m[k] = v + 1 } }")
        elif c < 0.85:
            ops.append("m = m.merge({ b: 99, [str(n)]: true })")
        elif c < 0.92:
            ops.append("print(\"eq\", m == m.clone(), m.entries())")
        else:
            ops.append("{ let s = \"\"; for k, _ in m { s = s + k + \";\" }; print(\"order\", s) }")
    body = "\n    ".join(ops)
    return (f"fn {name}(n) {{\n    let m = {{ a: 1, b: \"two\" }}\n    {body}\n    return m\n}}\n"
            f'print("{name}", {name}(3))\nprint("{name}", {name}(0))\n'
            f'{{\n    let c = 0\n    for i in 0..25 {{ c = c + len({name}(i)) }}\n    print("{name} n", c)\n}}')


def struct_unit(r, name):
    return f'''struct {name}Base {{
    id = 0
    fn label() {{ return "base" + str(this.id) }}
}}
struct {name}P {{
    embed {name}Base
    x = 0
    y = {r.choice(["0", "1.5", '"s"', "nil", "[]"])}
    new(x) {{ this.x = x; this.id = x * {r.randint(1, 3)} }}
    fn move(dx) {{ this.x = this.x + dx; return this }}
    fn norm() {{ return this.x * this.x + {r.randint(0, 9)} }}
    fn equals(o) {{ return this.x == o.x }}
}}
fn {name}(n) {{
    let p = new {name}P(n)
    let q = new {name}P(n + {r.choice(["0", "1"])})
    for i in 0..{r.randint(1, 6)} {{ p.move(i) }}
    p.y = {r.choice(["p.x * 2", "[p.x]", "{ k: p.x }", "str(p.x)"])}
    return [p.norm(), p.label(), p == q, p.y, typeof(p), p.x > q.x ? "gt" : "le"]
}}
print("{name}", {name}(1), {name}(-4))
{{
    let t = 0
    for i in 0..30 {{ t = t + {name}(i)[0] }}
    print("{name} t", t)
}}'''


def closure_unit(r, name):
    return f'''fn {name}(n) {{
    let fs = []
    for i in 0..{r.randint(2, 5)} {{ fs.push((x) => x * i + n) }}
    let count = 0
    const inc = () => {{ count = count + {r.randint(1, 3)}; return count }}
    inc()
    inc()
    let outs = fs.map((f) => f({r.randint(-3, 3)}))
    const adder = fn(k) {{ return (v) => v + k + count }}
    const add5 = adder(5)
    let acc = 0
    for f in fs {{ acc = acc + f(2) }}
    return [outs, count, add5(n), acc, {r.choice(["inc()", "fs[0](1)", "len(fs)"])}]
}}
print("{name}", {name}(2), {name}(-1))
{{
    let t = 0
    for i in 0..20 {{ t = t + {name}(i)[3] }}
    print("{name} t", t)
}}'''


def error_unit(r, name):
    return f'''fn {name}a(n) {{
    if n % {r.randint(2, 4)} == 0 {{ return nil, error("bad " + str(n), {{ code: n }}) }}
    return n * 2, nil
}}
fn {name}b(n) {{
    const v = {name}a(n)?
    const w = {name}a(v + 1)?
    return v + w, nil
}}
fn {name}c(n) {{
    defer print("{name} deferred", n)
    const [v, err] = {name}b(n)
    if err != nil {{ return "err: " + err.message + " " + str(err.data?.code ?? -1) }}
    return v
}}
for i in 0..{r.randint(3, 9)} {{ print("{name}", i, {name}c(i)) }}
{{
    const [v, e] = {name}b({r.randint(0, 7)})
    print("{name} pair", v, e, typeof(e))
}}'''


def defer_unit(r, name):
    return f'''fn {name}(n) {{
    let log = []
    defer print("{name} first", log)
    for i in 0..{r.randint(1, 4)} {{
        defer log.push(i)
    }}
    defer {{ log.push("blk") }}
    let x = n
    defer print("{name} arg", x)
    x = x + 100
    if n > {r.randint(0, 3)} {{ return x }}
    log.push("end")
    return -x
}}
print("{name}", {name}(0), {name}(5))'''


def match_unit(r, name):
    return f'''fn {name}(v) {{
    return match v {{
        0 | 1 => "small"
        -1 -> "minus"
        "s" => "str s"
        nil => "nil"
        true => "yes"
        n if typeof(n) == "int" && n > {r.randint(2, 20)} => `big ${{n}}`
        x if typeof(x) == "float" => "float " + str(x)
        other => `other ${{other}}`
    }}
}}
for v in [0, 1, -1, "s", nil, true, false, 3, 50, 2.5, "q", [1]] {{ print("{name}", {name}(v)) }}
{{
    let c = 0
    for i in -5..40 {{ if {name}(i) == "small" {{ c = c + 1 }} }}
    print("{name} c", c)
}}'''


def ranges_unit(r, name):
    """Arithmetic the JIT may emit without its overflow check because a fact bounds
    one operand (docs/jit.md, `Gen::ranges`, `Gen::facts`); called with values up to
    the extremes of int. Always the last unit: the first overflow ends the program."""
    terms = []
    for _ in range(r.randint(2, 5)):
        k = r.choice(["3", "1000", "65536", "2147483648", "1099511627776", "4611686018427387904"])
        c = r.choice(["9", "100", "1000"])
        terms.append(r.choice([
            f"if a <= {c} {{ r = r ^ (a * {k}) }}",
            f"if a >= -{c} && a <= {c} {{ r = r ^ (a * {k}) }}",
            f"if a > -{c} {{ r = r ^ (a + {k}) }}",
            f"r = r ^ ((a % {c}) * {k})",
            f"r = r ^ ((b & {r.choice(['7', '255', '65535'])}) * {k})",
            f"for i in 0..{c} {{ r = r ^ (i * {k}) }}",
            f"{{ let n = 0\n        while n < {c} {{ n = n + 1; r = r ^ (n * {k}) }} }}",
            f"r = r ^ (a / {r.choice(DIVS)})",
            f"r = r ^ (a - {k})",
        ]))
    body = "\n    ".join(terms)
    return (f"fn {name}(a, b) {{\n    let r = 0\n    {body}\n    return r\n}}\n"
            f"for i in 0..20 {{ {name}(i - 10, i) }}\n"
            f"for v in [0, 1, -1, 9, -9, 10, -10, 100, -100, 1000, -1000, 65536, -1000000, 2147483648, -2147483648, "
            f"4611686018427387904, -4611686018427387904, 9223372036854775807, -9223372036854775807 - 1] {{\n"
            f"    print(\"{name}\", v, {name}(v, 7), {name}(7, v))\n}}")


def loops_unit(r, name):
    """Loops at the top level, which the JIT compiles mid-run (OSR): lists and maps go
    through its speculation, and a list that changes the type of its elements makes it
    deoptimize (docs/jit.md)."""
    if r.random() < 0.3:
        words = r.sample(['"a"', '"bb"', '"é"', '"日本"', '"x😀"', '""', '"abc"'], r.randint(2, 6))
        return (f'{{\n    let ps = [{", ".join(words)}]\n    let m = {{}}\n    let out = []\n    let n = 0\n'
                f'    for p in ps {{\n        n = n + p.len()\n        m[p] = n\n        out.push("<" + p + ">")\n'
                f'        {r.choice(["print(p)", "n = n + len(out)", "m[str(n)] = p"])}\n    }}\n'
                f'    print("{name}", n, out, m)\n}}')
    items = [str(r.randint(-20, 20)) for _ in range(r.randint(3, 12))]
    if r.random() < 0.5:
        items.insert(r.randrange(len(items) + 1), r.choice(["2.5", "-0.5", "1e3"]))
    body = []
    for _ in range(r.randint(1, 4)):
        c = r.randint(-5, 9)
        body.append(r.choice([
            f"t = t + x * {r.randint(-3, 5)}",
            f"if x > {c} {{ out.push(x) }}",
            f'm["{r.choice("ab")}"] = t',
            f't = t + m["{r.choice("ab")}"]',
            "out.push([x, t])",
            "out.push({ v: x })",
            f'print("{name}", x)',
            "t = t + out.len()",
            f"if x == {c} {{ break }}",
            f"if x < {c} {{ continue }}",
        ]))
    loop = r.choice([
        "for x in xs {\n        BODY\n    }",
        "for i in 0..len(xs) {\n        const x = xs[i]\n        BODY\n    }",
        "let i = 0\n    while i < len(xs) {\n        const x = xs[i]\n        i = i + 1\n        BODY\n    }",
    ]).replace("BODY", "\n        ".join(body))
    return (f"{{\n    let xs = [{', '.join(items)}]\n    let m = {{ a: 1, b: 2 }}\n    let out = []\n    let t = 0\n"
            f"    {loop}\n    print(\"{name}\", t, out, m)\n}}")


def rec_unit(r, name):
    k = r.randint(1, 9)
    return f'''fn {name}fib(n) {{ if n <= 1 {{ return n }} return {name}fib(n - 1) + {name}fib(n - 2) }}
fn {name}down(n, acc) {{ if n == 0 {{ return acc }} return {name}down(n - 1, acc + n * {k}) }}
fn {name}even(n) {{ if n == 0 {{ return true }} return {name}odd(n - 1) }}
fn {name}odd(n) {{ if n == 0 {{ return false }} return {name}even(n - 1) }}
fn {name}half(x, n) {{ if n == 0 {{ return x }} return {name}half(x * 0.5 + {r.choice(["1.0", "0.25", "-3.0"])}, n - 1) }}
print("{name}", {name}fib({r.randint(5, 20)}), {name}down({r.randint(10, 500)}, 0), {name}even({r.randint(0, 300)}), {name}odd({r.randint(0, 300)}), {name}half(100.0, {r.randint(1, 60)}))
{{
    let t = 0
    for i in 0..{r.randint(5, 40)} {{ t = t + {name}fib(i % 15) + {name}down(i, 1) + ({name}even(i) ? 1 : 0) }}
    print("{name} t", t)
}}'''


def program(seed):
    r = random.Random(seed)
    out = [HEAD]
    nums = []
    risky_left = 1 if r.random() < 0.3 else 0
    for u in range(r.randint(5, 10)):
        kind = r.choice(["num", "num", "num", "str", "list", "map", "struct", "closure", "error", "defer", "match",
                         "loops", "loops", "rec"])
        name = f"u{u}"
        if kind == "num":
            k = r.choice(["i", "i", "f", "m"])
            risky = False
            if risky_left and r.random() < 0.5:
                risky, risky_left = True, 0
            g = Num(r, name, k, [n for n, nk, nb, nt in nums[-4:] if nk == k or (k == "m" and nk == "i" and not nb and not nt)], risky)
            out.append(g.build())
            out.append(num_driver(r, name, k, g.bits, g.typed))
            nums.append((name, k, g.bits, g.typed))
        else:
            out.append(globals()[f"{kind}_unit"](r, name))
    if r.random() < 0.5:
        out.append(ranges_unit(r, "ur"))
    out.append('print("end")')
    return "\n".join(out) + "\n"


def run(fogu, path, mode):
    args, extra = MODES[mode]
    env = dict(os.environ, NO_COLOR="1", FOGU_JIT_CALLS="1", FOGU_JIT_LOOPS="2", FOGU_DOTENV="0", **extra)
    env.pop("FOGU_JIT", None)
    env.pop("FOGU_ENGINE", None)
    try:
        p = subprocess.run([fogu, *args, os.path.basename(path)], cwd=os.path.dirname(path), capture_output=True,
                           timeout=60, env=env, stdin=subprocess.DEVNULL)
        return [p.returncode, p.stdout.decode(errors="replace"), p.stderr.decode(errors="replace")]
    except subprocess.TimeoutExpired:
        return ["timeout", "", ""]


if __name__ == "__main__":
    fogu, start, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
    outdir = os.path.abspath(sys.argv[4] if len(sys.argv) > 4 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "engines_diff.out"))
    os.makedirs(outdir, exist_ok=True)
    bad = errs = 0
    seen = {}
    kinds = {}
    for seed in range(start, start + count):
        src = program(seed)
        path = f"{outdir}/p{seed}.fg"
        open(path, "w").write(src)
        res = {m: run(fogu, path, m) for m in MODES}
        ref = res["interp"]
        if ref[0] != 0:
            errs += 1
            first = (ref[2].strip().splitlines() or ["?"])[0]
            kind = "timeout" if ref[0] == "timeout" else ("runtime" if ("runtime error" in first or "[E02" in first or first.startswith("error: ")) else "static")
            kinds[kind] = kinds.get(kind, 0) + 1
        differ = [m for m in MODES if m != "jit-check" and res[m] != ref]
        chk = res["jit-check"]
        if [chk[0], chk[1]] != ref[:2]:
            differ.append("jit-check")
        if "does not verify" in chk[2]:
            differ.append("verify")
        if differ:
            bad += 1
            os.rename(path, f"{outdir}/bad{seed}.fg")
            json.dump(res, open(f"{outdir}/bad{seed}.json", "w"), indent=1)
            for m in differ:
                seen[m] = seen.get(m, 0) + 1
            print("DIFF seed", seed, " ".join(differ), flush=True)
        else:
            os.remove(path)
    print(f"{count} programs, {bad} differ {seen}, {errs} ended with an error {kinds}")
    sys.exit(1 if bad else 0)
