# Results kept from the fault harness

One file per day of runs, one JSON object per line: the verdict each script printed (and,
for scenario 4 with nothing closed, its samples; for scenario 5, one line per case and
engine), with the engine, the platform and the tree it ran on added. The full event files
of the runs were temporary and are not kept. What the numbers mean and what they do not
show: `docs/architecture/fault-harness.md` §3.1.

The per-worker memory measurements of that section (workers that import a file, a foreign
function, the hardware library) were made with short probe programs that are not in the
repository; their figures are in the note.
