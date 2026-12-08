"""Process-crash test of fs.writeAtomic (and, for contrast, fs.writeText).

    python3 tests/durability/crash.py [fogu] [rounds]

Each round starts writer.fg, kills it with SIGKILL after a random delay and
checks the file: it must be one whole version (its checksum matches), and no
older than the last version whose call returned. `plain` (writeText with
sync) is expected to leave torn files; `atomic` never.

A killed process loses nothing the kernel already has, so this tests the
all-or-nothing rename, not a power cut: lazyfs.sh does that.
"""
import hashlib, os, random, signal, subprocess, sys, tempfile, time

here = os.path.dirname(os.path.abspath(__file__))
fogu = sys.argv[1] if len(sys.argv) > 1 else os.path.join(here, "..", "..", "target", "release", "fogu")
rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 100
size = os.environ.get("SIZE", "8000000")   # bytes per version: large enough that kills land mid-write

def check(path):
    if not os.path.exists(path):
        return "missing"
    data = open(path, "rb").read()
    head, _, body = data.partition(b"\n")
    try:
        n, digest = head.split(b" ")
    except ValueError:
        return "torn (no header: %d bytes)" % len(data)
    if hashlib.sha256(body).hexdigest().encode() != digest:
        return "torn (checksum of version %s)" % n.decode()
    return int(n)

def run(mode):
    bad, stale = 0, 0
    with tempfile.TemporaryDirectory() as d:
        path = os.path.join(d, "data.txt")
        for r in range(rounds):
            p = subprocess.Popen([fogu, os.path.join(here, "writer.fg"), path, mode, size], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
            time.sleep(random.uniform(0.2, 1.5))
            if p.poll() is not None:
                sys.exit(f"writer.fg stopped by itself: {p.stderr.read().decode()[:400]}")
            p.send_signal(signal.SIGKILL)
            p.wait()
            got = check(path)
            done = int(open(path + ".done").read() or 0) if os.path.exists(path + ".done") else 0
            if isinstance(got, str):
                if got != "missing" or done:
                    bad += 1
                    print(f"  {mode} round {r}: {got}")
            elif got < done:
                stale += 1
                print(f"  {mode} round {r}: version {got}, but {done} had returned")
        leftovers = [f for f in os.listdir(d) if f.endswith(".tmp")]
    print(f"{mode}: {rounds} kills, {bad} torn, {stale} older than returned, {len(leftovers)} temporary files left")
    return bad + stale

modes = sys.argv[3:] or ["atomic", "plain"]
failed = {m: run(m) for m in modes}
sys.exit(1 if failed.get("atomic") else 0)
