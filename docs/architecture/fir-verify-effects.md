# FIR verification failure on a loop with a constant-true `if` (open)

Status: **cause identified by reading the code and confirmed by five predictions (0.8.11, 2026-12-08); not
yet demonstrated on the verifier's own data and not fixed.** See "Findings" at the end. Recorded in 0.8.10;
nothing in the JIT or in the verifier has been changed for it.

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

## Findings (0.8.11, 2026-12-08)

Method: reading `passes.rs` (`cleanup`, `check_step`) and `lower.rs` (`for_values`, `Stmt::If`), then five
programs written to test what the reading predicts, on the released 0.8.10 binary (macOS x86-64,
`FOGU_FIR_CHECK=1 FOGU_FIR_DEBUG=1 FOGU_JIT_CALLS=1 FOGU_JIT_LOOPS=2`). No code was changed.

### 1. The transformation keeps the order

`cleanup` merges a block `B` into `P` only when `P` ends with `br B` and `P` is `B`'s single predecessor, and
it does so by **appending** `B`'s ops to `P`'s. A block's ops stay together and in their order, and they come
after everything that ran before the branch. No step moves an op. By construction, the merged block runs the
ops in the order control flow ran them. (This is an argument from the code, not a mechanical proof.)

### 2. The verifier's key is not the order of the merged block

The check orders the ops of a block of the result by `(hops, op id)`, where `hops` is the number of merge
records followed from the op's original block to the block it ended in. Two facts break it:

- When `P` absorbs `T`, then (now ending with `T`'s branch) absorbs `M`, then `L`, every merge is recorded as
  "into `P`": `T`, `M` and `L` all have **one** hop. The order in which they were appended is not in the key.
- Between blocks with the same hops the key falls back to the op id, which follows the order in which the
  lowering **created** the blocks — not the order control flow visits them.

`for_values` creates the loop's `body`, `exit` and `latch` blocks before it lowers the body. An `if` inside
the body creates its blocks later, so their ops have higher ids than the latch's. With a non-constant
condition the join block has two predecessors and nothing merges into the body; the latch merges into the
join (one hop against zero: the key is right). With a constant condition, fold turns the `cond_br` into a
`br`, and the body absorbs the taken branch, the join and the latch — all at one hop. The latch's ops (lower
ids) now sit after the branch's ops (higher ids), in the right order, and the key says they are swapped.

Predictions, all made before running:

| Program | Predicted | Observed |
|---|---|---|
| `for` + `if true { out += round * 2 }` (no declaration in the block) | fails | fails (op 11, line 5) |
| `for` + `if true { … }` with nothing before the `if` | fails | fails (op 10, line 4) |
| `for` + `if false { … } else { let …; … }` | fails | fails (op 14, line 7) |
| a function with two nested `if true` blocks, no loop inside | verifies (blocks are created in control-flow order) | verifies |
| `while` with the same body and a manual increment (no latch block) | verifies | verifies |

So the earlier description ("a statement with an effect, then a constant-true `if` holding a declaration")
was narrower than the cause: it is any constant-condition `if` directly in the body of a `for` over a range.
Every observed failure is a **false positive**: the ops did not move.

Still missing for "demonstrated": the merge records and the keys printed for the minimal case, in a unit
test of `crates/fogu-fir`.

### 3. The same key can accept a real reordering

Because blocks merged into the same root at the same number of hops are told apart only by op id, a step that
emitted the latch's ops *before* the branch's ops in the merged block — a genuine swap of ops with conflicting
effects — would have keys in ascending order and pass. No existing step does that (none moves an op), and
`pass.placement` only checks the block, not the position. So: no miscompilation is known or suspected, but
this rule of the verifier does not give the guarantee its name promises for merged blocks. This is the
answer to question 3, and it is the part that matters.

### Proposed correction (not applied)

Derive the expected order from the merge records themselves. The records form a forest (each block merged
into one parent; a parent's children in the order they were absorbed). The effective order of a root's
content is the **pre-order** of its tree: the root, then each child in absorption order followed by that
child's own subtree (a child that had absorbed others before it was absorbed carries them behind it). The key
becomes `(pre-order rank of the op's original block, op id)`.

Before it is accepted:

1. a unit test that prints the records and both keys for the minimal case (demonstrating §2);
2. a negative test: a deliberately wrong step that swaps two conflicting ops of different merged blocks must
   be **rejected** by the new key — and is shown to be accepted by the old one (demonstrating §3);
3. chains in both shapes (`P` absorbs `B`, then `C`; `B` absorbs `C`, then `P` absorbs `B`) and mixed;
4. the spec suite with the check on, and `tests/spec/closures_big_scope.fg` given back its original
   `if true` form as a regression test of the verifier;
5. no change to what the JIT emits: the correction is in the check only (the compiled code of the
   benchmarks compared before and after, `FOGU_JIT_DEBUG=3`).
