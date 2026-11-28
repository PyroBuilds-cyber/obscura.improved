# 5. Exploratory early runs

These files were produced while exploring the fork and are kept for audit. They are **not**
used as evidence for a phase claim because their build pair or corpus was not recorded well
enough to attribute the delta to one change.

## `data/exploratory-c4-final-ab.json`

- 12 URLs, c4, 10 rounds, `original` vs `final` binaries from the early fork.
- Medians: wall **1.949 → 1.991 s** (+2.2%, slightly worse), CPU **1.586 → 1.266 s**
  (−20.2%), peak job commit **77.3 → 95.4 MB** (+23.4%).
- 12/12 tasks, 0 errors on both.
- Why not used: the “final” build bundled several unrelated changes and the run predates
  the render-intent isolation. The CPU and commit deltas cannot be attributed to one
  mechanism.

## `data/exploratory-c4-40.json`

- 40 URLs, c4, 5 rounds per build, early `original` vs `final`.
- Medians: wall **5.186 → 4.910 s** (−5.3%), CPU **4.109 → 3.156 s** (−23.2%), peak job
  commit **82.9 → 113.0 MB** (+36.3%).
- Why not used: same attribution problem as above; peak commit moved in the wrong
  direction, so this was a signal to isolate changes, not a result to quote.

## `data/exploratory-local-140.json`

- 140 local URLs, c2, 3 runs of the `final` build only.
- Medians: wall **0.792 s**, CPU **1.188 s**, peak job commit **28.5 MB**, 140/140 tasks,
  0 errors.
- Why not used: no baseline side; it is a smoke/throughput data point, not an A/B.

## `data/exploratory-all-46-runs.json`

- 46 rows across `local-c2`, `real-c2` and `real-c4`, `original` vs `new`, 10 repeats for
  the real configurations.
- This is the broad exploratory sweep behind the early fork, not a single controlled
  experiment. It is preserved so the earlier numbers can be audited; use the phase-specific
  files for decisions.

## Early 12-URL connection-pool run

See `03-connection-pool.md` and `data/phase-2.3-keepalive-12.log`. It is not in this
exploratory file because its invalidation is itself an important result: the baseline was
an intermediate build, not HEAD.
