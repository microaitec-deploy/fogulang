"""What survived in a file writer.fg wrote: ok <n> | torn … | stale … | missing."""
import hashlib, os, sys

path = sys.argv[1]
done = 0
try:
    done = int(open(path + ".done").read().strip() or 0)
except (OSError, ValueError):
    pass
if not os.path.exists(path):
    print("missing" if done else "ok 0 (nothing written yet)")
    sys.exit()
data = open(path, "rb").read()
head, _, body = data.partition(b"\n")
try:
    n, digest = head.split(b" ")
    n = int(n)
except ValueError:
    print(f"torn (no header: {len(data)} bytes; version {done} had returned)")
    sys.exit()
if hashlib.sha256(body).hexdigest().encode() != digest:
    print(f"torn (checksum of version {n})")
elif n < done:
    print(f"stale (version {n}, but {done} had returned)")
else:
    print(f"ok {n}")
