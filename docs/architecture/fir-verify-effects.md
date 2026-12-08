# FIR verification failure on a loop with a constant-true `if` (open)

Status: **known gap, cause not determined**. Recorded in 0.8.10, to be investigated in 0.8.11. Nothing
in the JIT or in the verifier was changed for it.

| | |
|---|---|
| component | JIT / FIR verifier (`crates/fogu-fir/src/passes.rs`, `check_step`) |
| category | FIR verification failure, cause to be determined (possibly a false positive of the verifier) |
| first version observed | 0.8.9 (the same on 0.8.10 before and after the closure-scope fix) |
| reproducible | yes, the 9-line program below |
| effect in production | not shown: the verifier runs only with `FOGU_FIR_CHECK=1` (the spec suite) and in debug builds |
| compiled results | correct in the four cases tested below |
| cause | to be confirmed |

## The case

```fogu
let out = 0
for round in 0..1000 {
    out += round
    if true {
        let more = round * 2
        out += more
    }
}
print(out)
```

```
$ FOGU_FIR_CHECK=1 FOGU_FIR_DEBUG=1 FOGU_JIT_CALLS=1 FOGU_JIT_LOOPS=2 fogu min.fg
[fir] unit not taken: fir verify: @loop op 11 (line 5): pass.effects: two ops whose effects conflict changed their order
1498500
```

With the check on, the loop is not taken by FIR and the interpreter runs it; the answer is right. With the
check off (a release binary without the variable) the loop is compiled. In the spec suite a unit that does
not verify fails the test, which is how it was found: the first version of `tests/spec/closures_big_scope.fg`
had `if true { let … }` inside a loop. That test now uses a condition that is not constant
(`if round >= 0`), because it is about closures and scopes, not about this.

What triggers it, as far as observed: a loop whose body has a statement with an effect, then an `if` whose
condition is the constant `true`, holding a declaration. The same loop with a non-constant condition
verifies.

## What was checked

Four loops of that shape whose result depends on the order of the operations (sums, calls, `push` on a
list, and a sequence where each step reads what the one before wrote):

```fogu
// loops with a constant-true `if` holding a declaration: every result computed twice,
// once by this loop and once by a plain formula
fn sq(n) { return n * n }
let a = 0
for round in 0..1000 {
    a += round
    if true {
        let more = round * 2
        a += more
    }
}
let b = 0
for round in 0..1000 {
    let x = sq(round)
    b += x
    if true {
        let y = sq(round + 1)
        b += y
    }
}
let xs = []
let c = 0
for round in 0..1000 {
    xs.push(round)
    c += xs.len()
    if true {
        let n = xs.len()
        xs.push(round)
        c += xs.len() - n
    }
}
// order-sensitive: the block reads what the statement before it wrote
let d = 1
for round in 0..40 {
    d = d * 3 % 1000003
    if true {
        let t = d + round
        d = t % 1000003
    }
}
print(a, b, c, d)
```

Output, identical in every cell: `1498500 666667000 1001000 462845`.

| binary | JIT (check off, loops compiled) | interpreter (`--no-jit`) | VM (`--engine=vm`) | JIT with `FOGU_FIR_CHECK=1` |
|---|---|---|---|---|
| 0.8.9 | same | same | same | same; the loops are "not taken" |
| 0.8.10 | same | same | same | same; four messages, one per loop (ops 11, 12, 12, 13; lines 8, 17, 27, 37) |

(macOS x86-64, `FOGU_JIT_CALLS=1 FOGU_JIT_LOOPS=2`, 2026-12-07.)

This shows no divergence in the cases tried. It does **not** prove the JIT keeps the order in every case.

## An unproven reading

From reading `check_step` only: after the constant condition is folded and the blocks are merged
(FoldCleanup), the verifier orders the ops by a key made of the number of merge hops to the block's root
and the op id; that key may stop matching the real order of the merged block, and two ops that did not
move would look swapped. This was not demonstrated.

## To investigate (0.8.11)

1. **The transformation**: do folding the constant condition and merging the blocks keep the original
   order of the operations?
2. **The verifier**: does the key it orders ops by represent the effective order in the FIR after merging?
3. **Safety**: is there a program where the verifier *accepts* a transformation that changes the order of
   operations with effects? A false positive is a nuisance; a false negative would undermine the trust in
   the JIT.

Not to do: turn the verifier off to get around it, or reorder operations only to satisfy the check.
