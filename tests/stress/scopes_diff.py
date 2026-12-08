"""Differential test of scope-end emptying (docs/architecture/memory-scopes.md,
phase 2): random functions that make containers, link them, and let some of
them out through every way this generator knows. The output of each program
must be the same with FOGU_SCOPES=load (every container the escape analysis
proves local is emptied when its scope ends) and FOGU_SCOPES=0 (none is). A
difference is a container emptied that was still in use: an unsound rule of
runtime/escape.rs.

    python3 tests/stress/scopes_diff.py target/release/fogu 1 2000
    python3 tests/stress/scopes_diff.py target/release/fogu 1 500 --no-jit --engine=vm

Arguments: the fogu binary, the first seed, how many programs, then the
engines to run each program on (default --no-jit). A program that differs is
written to scopes_diff.out/bad<seed>.fg. Not part of `cargo test` (minutes);
run it after any change to runtime/escape.rs.

Every container is declared with `let`: since 0.8.9 a `const` freezes its value, and a program that
writes to one stops there (the generator made `const` containers until 0.8.10, so each program ended
at its first such write and compared almost nothing)."""
import random, subprocess, sys, os

HEAD = '''struct N {
    a = nil
    b = nil
    v = 0
}
struct E {
    a = nil
    v = 0
    fn equals(o) { G.push(this); return true }
    fn me() { return this }
}
let G = []
let K = nil
fn dump(v, d) {
    if d > 5 { return "~" }
    const t = typeof(v)
    if t == "list" { let s = "["; for x in v { s += dump(x, d + 1) + "," }; return s + "]" }
    if t == "map" { let s = "{"; for k, x in v { s += k + ":" + dump(x, d + 1) + "," }; return s + "}" }
    if t == "struct" { return "S(" + dump(v.a, d + 1) + "," + str(v.v) + ")" }
    if t == "fn" { return "fn:" + dump(v(), d + 1) }
    if t == "tuple" { return "tuple" }
    return str(v)
}
fn keep(x) { G.push(x) }
fn ident(x) { return x }
fn pair(x, y) { return x, y }
fn look(x) { return dump(x, 3) }
fn isC(x) { const t = typeof(x); return t == "list" || t == "map" || t == "struct" }
'''

class Fn:
    def __init__(self, r, idx):
        self.r = r; self.idx = idx; self.n = 0
        self.calm = r.random() < 0.6
        self.lines = []
        # scopes: list of dicts name -> kind ('map','list','node','eq','any')
        self.scopes = [{'p': 'param'}]
    def vars(self, kinds=None):
        out = []
        for s in self.scopes:
            for n, k in s.items():
                if kinds is None or k in kinds: out.append((n, k))
        return out
    def fresh(self, pre):
        self.n += 1; return f"{pre}{self.n}"
    def val(self, depth=0):
        r = self.r
        vs = self.vars()
        c = r.random()
        if c < 0.55 and vs:
            n, k = r.choice(vs)
            c2 = r.random()
            if c2 < 0.6 or k == 'any': return n
            if k == 'param': return r.choice(['p.a', 'p.out', 'p.items', 'p'])
            if k == 'map': return r.choice([f"{n}.a", f"{n}.b", f'{n}["a"]', f"{n}.get(\"a\")", f"{n}.values()", f"{n}.keys()", f"{n}.entries()", f"{n}.clone()", f"{n}.merge({{}})"])
            if k == 'list': return r.choice([f"{n}.first()", f"{n}.last()", f"{n}.slice(0, 1)", f"{n}.map((x) => x)", f"{n}.filter((x) => isC(x))", f"{n} + []", f"{n}.reverse()", f"len({n})", f"{n}.pop()", f"{n}.shift()", f"{n}.concat([])", f"{n}.find((x) => isC(x))", f"{n}.reduce((acc, x) => x, nil)", f"{n}.sort((x, y) => 0)"])
            if k in ('node', 'eq'): return r.choice([f"{n}.a", f"{n}.v"] + ([f"{n}.b"] if k == 'node' else [f"{n}.me()"]))
        if c < 0.63 and depth < 2: return "({ a: %s })" % self.val(depth + 1)
        if c < 0.71 and depth < 2: return "[%s]" % self.val(depth + 1)
        if c < 0.75 and vs and not self.calm: return f"ident({r.choice(vs)[0]})"
        if c < 0.79 and vs and depth < 2: return f"(flag ? {r.choice(vs)[0]} : {self.val(depth + 1)})"
        if c < 0.82 and vs and depth < 2: return f"({r.choice(vs)[0]} ?? {self.val(depth + 1)})"
        if c < 0.85 and vs and not (self.calm and r.random() < 0.7): return f"(() => {r.choice(vs)[0]})"
        if c < 0.88 and vs and depth < 2: return "(if flag { %s } else { %s })" % (r.choice(vs)[0], r.choice(vs + [("nil", 0)])[0])
        if c < 0.91 and vs and depth < 2: return "match flag { true => %s, _ => %s }" % (r.choice(vs)[0], self.val(depth + 1))
        if c < 0.93 and vs and depth < 2: return "match %s { got => got }" % r.choice(vs)[0]
        return r.choice(["nil", "1", '"s"', "p.id", "items"])
    def emit(self, s):
        if self.calm and 'look(' in s and s.startswith('out += look('):
            s = 'print(' + s[len('out += look('):]
        self.lines.append("    " * len(self.scopes) + s)
    def stmt(self, depth):
        r = self.r
        c = r.random()
        cs = self.vars(('map', 'list', 'node', 'eq'))
        if c < 0.22 or not cs:
            n = self.fresh('c'); k = r.choice(['map', 'map', 'list', 'list', 'node', 'eq'])
            init = {'map': r.choice(["{}", "{ a: %s }" % self.val(1), '{ a: 1, b: %s }' % self.val(1)]),
                    'list': r.choice(["[]", "[%s]" % self.val(1), "[1, %s]" % self.val(1)]),
                    'node': "new N()", 'eq': "new E()"}[k]
            self.emit(f"{r.choice(['let', 'let', 'let'])} {n} = {init}")
            self.scopes[-1][n] = k
        elif c < 0.50:
            n, k = r.choice(cs)
            v = self.val()
            if k == 'map':
                self.emit(r.choice([f"{n}.a = {v}", f"{n}.b = {v}", f'{n}["a"] = {v}', f"{n}[key] = {v}", f'{n}.set("b", {v})', f"{n}.remove(\"a\")", f"{n}.merge({v})" if False else f"{n}.clear()"]))
            elif k == 'list':
                self.emit(r.choice([f"{n}.push({v})", f"{n}.push({v})", f"{n}.insert(0, {v})", f"if len({n}) > 0 {{ {n}[0] = {v} }}", f"{n}.pop()" if False else f"{n}.push({v})"]))
            elif k == 'node':
                self.emit(r.choice([f"{n}.a = {v}", f"{n}.b = {v}"]))
            else:
                self.emit(f"{n}.a = {v}")
        elif c < 0.58:
            n = self.fresh('a')
            self.emit(f"let {n} = {self.val()}")
            self.scopes[-1][n] = 'any'
        elif c < 0.63:
            anys = self.vars(('any',))
            if anys: self.emit(f"{r.choice(anys)[0]} = {self.val()}")
        elif c < 0.67:
            anys = self.vars(('any',))
            if anys:
                a = r.choice(anys)[0]
                self.emit(r.choice([f'if typeof({a}) == "map" {{ {a}.a = {self.val()} }}', f'if typeof({a}) == "list" {{ {a}.push({self.val()}) }}', f'if typeof({a}) == "struct" {{ {a}.a = {self.val()} }}']))
        elif c < 0.72 and not (self.calm and r.random() < 0.8):
            # ways out
            v = self.val()
            self.emit(r.choice([f"G.push({v})", f"keep({v})", f"p.out = {v}", f"K = {v}", f"items.push({v})", f"defer keep({v})", f"G.push(() => {v})"]))
        elif c < 0.78:
            n, k = r.choice(cs)
            if k == 'list':
                self.emit(r.choice([f"{n}.each((x) => keep(x))", f"for x in {n} {{ if flag {{ G.push(x) }} }}", f"out += look({n}.map((x) => x))", f"if {n}.contains({self.val(2)}) {{ out += \"c\" }}", f"{n}.sort((x, y) => 0)" if False else f"out += str(len({n}))"]))
            elif k == 'map':
                self.emit(r.choice([f"for k, x in {n} {{ if flag {{ G.push(x) }} }}", f"out += look({n})", f"out += str(len({n}))"]))
            else:
                self.emit(r.choice([f"if {n} == {self.val(2)} {{ out += \"e\" }}", f"if {n} != nil {{ out += \"n\" }}", f"out += look({n})"]))
        elif c < 0.86 and depth < 3:
            head = r.choice(["for i in 0..2 {", "if flag {", "if !flag {", "{", "for i in 0..n {"])
            self.emit(head)
            self.scopes.append({})
            for _ in range(r.randint(1, 4)): self.stmt(depth + 1)
            if r.random() < 0.12: self.emit(f"return {self.val()}")
            self.scopes.pop()
            self.emit("}")
        elif c < 0.875:
            x = self.fresh('a'); y = self.fresh('a')
            self.emit(r.choice([f"let {x}, {y} = pair({self.val()}, {self.val()})", f"let [{x}, {y}] = [{self.val()}, {self.val()}]"]))
            self.scopes[-1][x] = 'any'; self.scopes[-1][y] = 'any'
        elif c < 0.89 and cs:
            n, k = r.choice(cs)
            w = self.fresh('a')
            if k in ('node', 'eq'):
                self.emit(f"let {w} = {n}")
                self.emit(f'for step in 0..3 {{ if typeof({w}) == "struct" {{ {w} = {w}.a }} }}')
                self.scopes[-1][w] = 'any'
            elif k == 'list':
                self.emit(f"for i, x in {n} {{ if i == 0 && isC(x) {{ {r.choice(['G.push(x)', 'K = x', 'out += str(i)'])} }} }}")
            else:
                self.emit(f"out += `${{len({n})}}`")
        elif c < 0.9:
            self.emit(f"out += look({self.val()})")
        else:
            n, k = r.choice(cs)
            self.emit(f"out += look({n})")
    def build(self):
        self.lines.append(f"fn f{self.idx}(p) {{")
        self.emit('let out = ""')
        self.emit('let flag = p.flag')
        self.emit('let key = p.key')
        self.emit('let n = p.n')
        self.emit('let items = p.items')
        self.scopes[0]['out_'] = 'any'; del self.scopes[0]['out_']
        for _ in range(self.r.randint(3, 12)): self.stmt(0)
        ret = self.r.random()
        if ret < 0.45: self.emit("return out")
        elif ret < 0.8: self.emit(f"return {self.val()}")
        else: self.emit(f"return out, {self.val()}")
        self.lines.append("}")
        return "\n".join(self.lines), ret >= 0.8

def program(seed, nfn=12):
    r = random.Random(seed)
    out = [HEAD]
    calls = []
    for i in range(nfn):
        src, two = Fn(r, i).build()
        out.append(src)
        for rep in range(3):
            flag = "true" if (rep % 2 == 0) else "false"
            arg = '{ id: %d, flag: %s, key: "%s", n: %d, items: [], out: nil }' % (rep, flag, r.choice(["a", "b", "z"]), rep)
            if two:
                calls.append(f"{{\n    let p = {arg}\n    let o, v = f{i}(p)\n    print({i}, o, look(v), look(p), look(K))\n    G.push(v)\n}}")
            else:
                calls.append(f"{{\n    let p = {arg}\n    let v = f{i}(p)\n    print({i}, look(v), look(p), look(K))\n    G.push(v)\n}}")
    out += calls
    out.append("print(dump(G, 0))")
    return "\n".join(out) + "\n"

if __name__ == "__main__":
    fogu, start, count = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    engines = sys.argv[4:] or ["--no-jit"]
    OUT = "scopes_diff.out"
    os.makedirs(OUT, exist_ok=True)
    bad = errs = marked = 0
    for seed in range(start, start + count):
        src = program(seed)
        path = f"{OUT}/p{seed % 8}.fg"
        open(path, "w").write(src)
        outs = []
        for mode in ("0", "load"):
            for e in engines:
                env = dict(os.environ, FOGU_SCOPES=mode, NO_COLOR="1")
                try:
                    p = subprocess.run([fogu, e, path], capture_output=True, text=True, env=env, timeout=30)
                    outs.append((p.returncode, p.stdout))
                except subprocess.TimeoutExpired:
                    outs.append((-9, "timeout"))
        if outs[0][0] != 0: errs += 1
        if any(o != outs[0] for o in outs[1:]):
            bad += 1
            open(f"{OUT}/bad{seed}.fg", "w").write(src)
            print("DIFF seed", seed)
    print(f"{count} programs, {bad} differ, {errs} ended with an error")
    sys.exit(1 if bad else 0)
