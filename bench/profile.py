"""The profile of ONE Fogu binary: what each program of bench/ costs on each engine.

Where bench/compare.fg answers "is B slower than A?", this answers "where does this
binary stand?": wall time, CPU time and peak memory of every program on the JIT, the
interpreter and the bytecode VM, next to the Go version of the same program. It is the
reference a performance cycle starts from, and what its results are compared with.

    python3 bench/profile.py [--runs 7] [--out bench/profile.json] [--fogu target/release/fogu]
                             [--max-load 3] [--build-only] [program ...]

Protocol:
  - refuses to start when the 1-minute or the 5-minute load is at or above --max-load;
  - one warm-up run per program and engine, not measured;
  - the runs are rounds: in a round every (program, engine) runs once, in an order that
    is reversed every other round, so drift hits every case alike;
  - a run counts only if it exits with 0 and prints what the first engine printed
    for that program (the engines must agree); anything else is reported, not averaged;
  - the load is recorded before each round, and the SHA-256 of the binary in the result.

Peak memory is ru_maxrss of the child (bytes on macOS, kilobytes on Linux, both given
here in MB). Go programs are built once into bench/.bin (a missing toolchain drops the column).
"""
import argparse, hashlib, json, os, platform, statistics, subprocess, sys, time

KERNELS = ["startup", "fib", "loop", "mandel", "strings", "maps", "records", "sort"]
PROGRAMS = ["parser", "orders", "wordfreq"]
ENGINES = [("jit", []), ("interpreter", ["--no-jit"]), ("vm", ["--engine=vm"])]
RSS_UNIT = 1 if sys.platform == "darwin" else 1024  # ru_maxrss → bytes


def load():
    try:
        return list(os.getloadavg())
    except OSError:
        return None


def run(argv, cwd):
    t0 = time.perf_counter()
    p = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, cwd=cwd)
    out = p.stdout.read()
    _, status, ru = os.wait4(p.pid, 0)
    wall = (time.perf_counter() - t0) * 1000
    p.returncode = os.waitstatus_to_exitcode(status)
    return {
        "ok": p.returncode == 0,
        "out": hashlib.sha256(out).hexdigest(),
        "wall_ms": wall,
        "cpu_ms": (ru.ru_utime + ru.ru_stime) * 1000,
        "rss_mb": ru.ru_maxrss * RSS_UNIT / 1e6,
    }


def med(xs):
    return statistics.median(xs) if xs else None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", type=int, default=7)
    ap.add_argument("--out", default=None)
    ap.add_argument("--fogu", default="target/release/fogu")
    ap.add_argument("--max-load", type=float, default=3.0)
    ap.add_argument("--build-only", action="store_true", help="build the Go programs and stop")
    ap.add_argument("programs", nargs="*")
    a = ap.parse_args()

    bench = os.path.dirname(os.path.abspath(__file__))
    fogu = os.path.abspath(a.fogu)
    names = a.programs or KERNELS + PROGRAMS
    bindir = os.path.join(bench, ".bin")
    os.makedirs(bindir, exist_ok=True)
    cases = []  # (program, label, argv)
    for n in names:
        for label, flags in ENGINES:
            cases.append((n, label, [fogu] + flags + [n + ".fg"]))
        exe = os.path.join(bindir, n + "-profile")
        try:
            subprocess.run(["go", "build", "-o", exe, n + ".go"], cwd=bench, check=True,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            cases.append((n, "go", [exe]))
        except (OSError, subprocess.CalledProcessError):
            pass

    # the gate comes after the Go builds (they use every core) and --build-only lets a
    # caller build first and wait for the machine to settle
    if a.build_only:
        return
    l = load()
    if l and (l[0] >= a.max_load or l[1] >= a.max_load):
        sys.exit("load %.2f / %.2f: not a quiet machine (limit %.1f), not started" % (l[0], l[1], a.max_load))

    expected, data, rejected = {}, {}, []
    for n, label, argv in cases:  # warm-up; the first Fogu engine fixes the expected output
        r = run(argv, bench)
        if label != "go":
            if not r["ok"]:
                sys.exit("%s on %s failed in the warm-up" % (n, label))
            if expected.setdefault(n, r["out"]) != r["out"]:
                sys.exit("%s: the %s engine prints something else than the first" % (n, label))
        data[(n, label)] = {"wall_ms": [], "cpu_ms": [], "rss_mb": []}

    rounds = []
    for i in range(a.runs):
        rounds.append(load())
        for n, label, argv in (cases if i % 2 == 0 else cases[::-1]):
            r = run(argv, bench)
            if not r["ok"] or (label != "go" and r["out"] != expected[n]):
                rejected.append({"program": n, "engine": label, "round": i})
                continue
            for k in ("wall_ms", "cpu_ms", "rss_mb"):
                data[(n, label)][k].append(r[k])
        print("round %d/%d done, load %s" % (i + 1, a.runs, rounds[-1]), file=sys.stderr)

    version = subprocess.run([fogu, "--version"], capture_output=True, text=True).stdout.strip()
    result = {
        "fogu": version,
        "sha256": hashlib.sha256(open(fogu, "rb").read()).hexdigest(),
        "date": time.strftime("%Y-%m-%d %H:%M"),
        "os": platform.platform(), "machine": platform.machine(), "cores": os.cpu_count(),
        "runs": a.runs, "load_per_round": rounds, "load_after": load(), "rejected": rejected,
        "results": [
            {"program": n, "engine": label, **{k: [round(x, 3) for x in v] for k, v in d.items()}}
            for (n, label), d in data.items()
        ],
    }
    if a.out:
        with open(a.out, "w") as f:
            json.dump(result, f, indent=1)

    print("%s  sha256 %s  %d runs  rejected %d" % (version, result["sha256"][:12], a.runs, len(rejected)))
    print("%-9s %-12s %10s %8s %8s %8s %8s" % ("program", "engine", "median ms", "min", "max", "MB", "x Go"))
    for n in names:
        go = med(data.get((n, "go"), {}).get("wall_ms", []))
        for label in [e[0] for e in ENGINES] + ["go"]:
            d = data.get((n, label))
            if not d or not d["wall_ms"]:
                continue
            w = d["wall_ms"]
            print("%-9s %-12s %10.1f %8.1f %8.1f %8.1f %8s" % (
                n, label, med(w), min(w), max(w), med(d["rss_mb"]),
                "%.2f" % (med(w) / go) if go else "-"))


if __name__ == "__main__":
    main()
