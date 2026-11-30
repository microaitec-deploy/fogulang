# Fogu Enhancement Proposals (FEP)

How a relevant change to Fogu is proposed, discussed and decided (spec §76). It is the written
form of what the [engineering principles](architecture/engineering-principles.md) ask of every
change: a reason, a design, a measurement and a record.

## When a change needs an FEP

| Change | FEP? |
| --- | --- |
| New syntax, or a change to the meaning of existing syntax | yes |
| A change to a fundamental: the scheduler, the memory model, worker isolation, the value representation, the reactors | yes, and a design note in `docs/architecture/` |
| An incompatible change to the language, the CLI, `fogu.json` / `fogu.lock`, the bundle format or a `fogu:` module | yes |
| A new `fogu:` module, a new command of the CLI | yes, short form (Title, Problem, Proposal, Alternatives) |
| A new function or option of an existing module, a fix, a performance improvement that changes no behaviour, documentation | no — the tests, `CHANGELOG.md` and `docs/analysis.md` are the record |

When in doubt: if someone's program could behave differently after the change, write the FEP.

## What an FEP contains

One Markdown file, `docs/fep/NNNN-short-title.md`, numbered in the order it was opened:

1. **Title** and status (`draft`, `accepted`, `implemented in <version>`, `rejected`, `withdrawn`).
2. **Problem** — what cannot be done, or is done badly, today; with a program that shows it.
3. **Motivation** — who needs it and why now.
4. **Proposal** — what changes, as a user would learn it.
5. **Syntax** — the grammar, as a change to `docs/grammar.md`, and how it reads next to what exists.
6. **Semantics** — what it does in every case, errors included; the same in the interpreter, the
   JIT and the VM.
7. **Alternatives considered** — and why each was not chosen (doing nothing is one of them).
8. **Impact on the implementation** — the parts touched, and the answers to the five questions of
   the engineering principles (execution model, isolation and efficiency, measured performance,
   justified complexity, coherence with Fogu).
9. **Impact on compatibility** — what existing programs, packages, executables or files stop
   working or change meaning.
10. **Migration plan** — the deprecation warning, for how many versions, and what to write instead.

## How it goes

1. **Draft.** The file is added with status `draft`. A change to a fundamental also gets its
   design note, with the measurements it will be judged by written before any code.
2. **Discussion.** Objections and alternatives are added to the file, not lost in a conversation.
3. **Decision.** Accepted, rejected or sent back, with the reason written in the file. A proposal
   that would cost performance, memory, isolation or simplicity without a benefit that justifies
   it is rejected, however convenient.
4. **Implementation.** In steps that can each be reverted, each with tests in `tests/spec/` on the
   three engines and, when it touches what runs, the comparison against the previous release
   (`bench/cmp.py`). The grammar, the user documentation and `CHECKLIST.md` change with the code.
5. **Record.** The status becomes `implemented in <version>`; `CHANGELOG.md` names the FEP.

A rejected or withdrawn FEP stays in the folder: the reasons are worth as much as the features.

## Design notes that came before this document

These went through the same questions and are the model for what a good proposal looks like:
`architecture/tuples.md` (a new value kind, with its compatibility break), `architecture/direct-http.md`
(a new I/O path, with its measurements), `architecture/closure-cycles.md` (a memory rule and what
the runtime does about it), `architecture/memory-scopes.md` (a phased proposal whose first phase is
analysis only).
