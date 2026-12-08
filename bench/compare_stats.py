"""Statistics of a comparison made by bench/compare.fg (its compare.json keeps every run and the load before
each round):

    python3 bench/compare_stats.py bench/compare.json [more.json ...]

Per program: the median of each binary, the ratio of the medians (B / A) with a 95% interval by bootstrap
(10 000 resamples of whole A B B A rounds, so runs made at the same moment stay together), the interquartile
range and p10-p90 of each binary, the drift (median of the second half of the runs / the first half) and the
load per round. Reading, as used for 0.8.10 (docs/analysis.md): interval all below 1, faster; all above 1 with
a stable control program (fib), a probable regression, to be repeated with more runs; interval that includes
1, no difference detected - and the width of the interval is the smallest difference the runs could show."""
import json, random, statistics as st, sys
random.seed(1)
def q(xs, p):
    s = sorted(xs); i = p * (len(s) - 1); lo = int(i); hi = min(lo + 1, len(s) - 1)
    return s[lo] + (s[hi] - s[lo]) * (i - lo)
def boot(a, b, n=10000):
    # the runs are interleaved in rounds (A B B A, then B A A B): two runs of each binary
    # per round. Resample whole rounds, so runs made at the same moment stay together.
    k = (min(len(a), len(b)) + 1) // 2
    rounds = [(a[2*i:2*i+2], b[2*i:2*i+2]) for i in range(k)]
    rs = []
    for _ in range(n):
        pick = random.choices(rounds, k=k)
        xa = [x for r in pick for x in r[0]]; xb = [x for r in pick for x in r[1]]
        rs.append(st.median(xb) / st.median(xa))
    rs.sort()
    return rs[int(0.025 * n)], rs[int(0.975 * n)]
for path in sys.argv[1:]:
    d = json.load(open(path))
    print(f"\n== {path.split('/')[-1]} · runs {d['runs']} · load {d['load']}")
    print("program    med A    med B   ratio   95% CI          IQR A / B        p10-p90 A        p10-p90 B        drift A / B   verdict")
    for r in d['results']:
        if 'times' not in r: continue
        a, b = r['times']['A'], r['times']['B']
        ma, mb = st.median(a), st.median(b)
        lo, hi = boot(a, b)
        h = len(a) // 2
        da = st.median(a[h:]) / st.median(a[:h]); db = st.median(b[h:]) / st.median(b[:h])
        if r.get('loads'): print(f"          load per round: min {min(r['loads']):.2f} median {st.median(r['loads']):.2f} max {max(r['loads']):.2f}")
        v = "faster" if hi < 1 else "slower" if lo > 1 else "no difference detected"
        print(f"{r['program']:9} {ma:8.1f} {mb:8.1f}  {mb/ma:.3f}  [{lo:.3f}, {hi:.3f}]  {q(a,.75)-q(a,.25):6.1f} / {q(b,.75)-q(b,.25):6.1f}  {q(a,.1):7.1f}-{q(a,.9):7.1f}  {q(b,.1):7.1f}-{q(b,.9):7.1f}  {da:.3f} / {db:.3f}  {v}")
