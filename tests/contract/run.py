"""Inventory of observable behaviour for the semantic contract (docs/semantic-contract.md).

Each tests/contract/<domain>.fg holds small cases:

    //## V-12 language | int("x") of a text that is not a number
    const [v, err] = int("x")
    print(v, err.message)

A case is a whole program, written from `//## <id> <category> | <what>` to the next such
line; lines before the first case are a prelude copied into every case. The runner runs
each case on the interpreter (--no-jit, the reference), the JIT with the thresholds of
tests/spec.rs, the VM and the VM without the JIT, and compares stdout, stderr and the exit
code. It records what the interpreter did; it does not say what should happen.

    python3 tests/contract/run.py target/release/fogu            # every domain, a summary
    python3 tests/contract/run.py target/release/fogu --write    # and <domain>.observed.md
    python3 tests/contract/run.py target/release/fogu values     # one domain

Exit code 1 when engines differ on a case. A difference is a finding to record in the
contract, never something to hide by changing the case."""
import os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
MODES = [("interp", ["--no-jit"]), ("jit", []), ("vm", ["--engine=vm"]), ("vm-nojit", ["--engine=vm", "--no-jit"])]
ENV = dict(os.environ, FOGU_JIT_CALLS="1", FOGU_JIT_LOOPS="2", NO_COLOR="1", FOGU_DOTENV="0")


def cases(path):
    prelude, out, cur = [], [], None
    for line in open(path, encoding="utf-8").read().replace("\r\n", "\n").split("\n"):
        m = re.match(r"//## (\S+) (\S+) \| (.*)", line)
        if m:
            cur = {"id": m.group(1), "cat": m.group(2), "what": m.group(3), "src": list(prelude)}
            out.append(cur)
        elif cur is None:
            prelude.append(line)
        else:
            cur["src"].append(line)
    return out


def run(fogu, src, tmp):
    f = os.path.join(tmp, "case.fg")
    open(f, "w", encoding="utf-8").write("\n".join(src) + "\n")
    res = {}
    for name, flags in MODES:
        try:
            r = subprocess.run([fogu] + flags + [f], capture_output=True, text=True, env=ENV, cwd=tmp, timeout=60)
            res[name] = (r.stdout, r.stderr.replace(tmp + os.sep, ""), r.returncode)
        except subprocess.TimeoutExpired:
            res[name] = ("", "TIMEOUT", -1)
    return res


def cell(s):
    return s.strip().replace("|", "\\|").replace("\n", "<br>") or "—"


def main():
    fogu = os.path.abspath(sys.argv[1])
    args = sys.argv[2:]
    write = "--write" in args
    only = [a for a in args if not a.startswith("--")]
    bad = total = 0
    for name in sorted(os.listdir(HERE)):
        if not name.endswith(".fg") or name.startswith(".") or (only and name[:-3] not in only and not any(o in name for o in only)):
            continue
        rows = []
        with tempfile.TemporaryDirectory() as tmp:
            tmp = os.path.realpath(tmp)
            for c in cases(os.path.join(HERE, name)):
                total += 1
                res = run(fogu, c["src"], tmp)
                ref = res["interp"]
                diff = [m for m, _ in MODES if res[m] != ref]
                if diff:
                    bad += 1
                    print(f"DIFF {name} {c['id']}: {', '.join(diff)}")
                    for m in ["interp"] + diff:
                        print(f"  {m}: exit {res[m][2]} | {res[m][0].strip()!r} | {res[m][1].strip()[:300]!r}")
                err = ref[1].strip().split("\n")[0] if ref[2] != 0 else ""
                err = re.sub(r"^(error(\[\w+\])?: )", "", err)
                if ref[2] not in (0, 1) or (ref[2] == 1 and not err):
                    err = f"exit {ref[2]}" + (": " + err if err else "")
                rows.append(f"| {c['id']} | {c['what']} | {cell(ref[0])} | {cell(err)} | {c['cat']} | {'same' if not diff else 'DIFFER: ' + ', '.join(diff)} |")
        if write:
            with open(os.path.join(HERE, name[:-3] + ".observed.md"), "w", encoding="utf-8") as o:
                o.write(f"<!-- written by tests/contract/run.py --write; do not edit -->\n\n| Case | Behaviour | Interpreter prints | Ends with | Category | VM, JIT |\n|---|---|---|---|---|---|\n" + "\n".join(rows) + "\n")
    print(f"{total} cases, {bad} with a difference between engines")
    sys.exit(1 if bad else 0)


main()
