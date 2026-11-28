# 7. Issue-audit DOM fixes — paired local A/B

**Status: completed 2026-11-28.** This is a regression check for the three DOM
fixes from the upstream issue audit, not a speed claim.

## Question

The audit added `HTMLSelectElement.selectedOptions` (#1679), and
`SVGElement.ownerSVGElement` / `viewportElement` (#1551). #1697 changed readable
text extraction. Do the fixes work on a page that exercises them, and is there a
measurable wall/CPU/RSS regression on the same local workload?

The fixture is intentionally small and offline. It proves the new surfaces are
live and compares the current binary against the binary preserved immediately
before the audit fixes. It does not model public-site rendering or network time.

## Code and binaries

| Item | Value |
|---|---|
| Current code commit at build | `90d0f2d` (issue fixes); docs HEAD at run `5f25cab` |
| Current binary | `target/release/obscura.exe` |
| Current binary SHA-256 | `16f29e734c57f01f8ad3ce18ddb677a120ba8e105806733c6fe9b314ff8209f8` |
| Current worker SHA-256 | `f9af538e8f0ea3dd1ef6804f5f23d74f688100bf1e92e64840201eb0405e3322` |
| Pre-audit binary | `.tmp/obscura-pre-audit.exe` (saved before the rebuild) |
| Pre-audit binary SHA-256 | `d9f1c979293843695b034d0b2cb6ac75c62bc3213feb375e7a879585014f49b0` |
| Pre-audit worker SHA-256 | `95f39b09e7879709c35b91eeb2558c65fefea5a933c4a9ef7a0a8ecb0520e838` |
| Fixture SHA-256 | `d4e83784f41fe347613308ade1b88cca0a47c9825e08d2bfab568cfe6ea3dcf9` |
| Build | MSVC release, `cargo build --release -p obscura-cli --bins --features render` |
| Machine | HP Victus 15, Ryzen 5 8645HS, 16 GB DDR5-5600, Windows 11 x86-64 |

The pre-audit CLI needs its matching `obscura-worker.exe` in the same directory.
The saved worker is the pre-audit Cargo artifact; the current worker is the
rebuilt one. The pre-audit binary was preserved before the current build, but its
exact source commit was not recorded. Its functional probe is the evidence that
it predates both new DOM surfaces.

## Fixture

`corpora/issue-audit-dom.html` contains:

- a single `<select>` with the second option selected;
- a `multiple` `<select>` with two selected options;
- an SVG root with a group containing a path;
- a small script that writes four markers into the page text:
  `selected=1;multiple=2;owner=root;viewport=root`.

A `fetch --dump text` of the fixture gives:

```text
current:    Alpha Beta A B C
            selected=1;multiple=2;owner=root;viewport=root
pre-audit:  Alpha Beta A B C
            before
```

The pre-audit binary reaches the page and exits 0, but the marker script stops
before writing the result because both new property families are absent. That
makes the fixture a functional gate as well as a timing page.

## Measurement method

The driver is `scripts/audit_dom_ab.py`.

1. Starts a local loopback HTTP server for the fixture.
2. Runs one untimed `fetch --dump text` probe with each binary and checks the
   current marker. The pre-audit probe is expected to lack it.
3. Warms each binary once with the measured command.
4. Runs 7 measured rounds. Each round runs both binaries in alternating order
   (current first on odd rounds, pre-audit first on even rounds).
5. Each measured run invokes:

   ```text
   obscura.exe scrape <96 fixture URLs> --concurrency 1 --timeout 30 \
     --format json --quiet --allow-private-network
   ```

   The 96 URLs are the same fixture with `?i=0` through `?i=95`, so the
   per-page work is identical while process startup is amortized.
6. Samples the process tree every 10 ms. `wall_s` is a Python
   `time.perf_counter()` around process start and exit. `cpu_s` is the sum of
   `GetProcessTimes` user+kernel time over the root and descendants.
   `peak_rss_mb` is the maximum sum of `WorkingSetSize` over the tree.
7. Parses the scrape JSON and requires 96 results and zero task errors for every
   run. Any nonzero exit or malformed JSON aborts the driver.

Warmups are not included in the summary. The server and fixture are local, so
the set has no public-network variance.

## Result

Medians over 7 runs per binary. Wall range is the min-max of the seven runs.

| Variant | Wall median (s) | Wall range (s) | CPU median (s) | Peak RSS median (MB) | Results | Task errors |
|---|---:|---:|---:|---:|---:|---:|
| pre-audit | 0.871014 | 0.855742-0.911417 | 0.84375 | 32.2344 | 96 | 0 |
| current | 0.914390 | 0.881164-0.941896 | 0.84375 | 32.6641 | 96 | 0 |

### Median-to-median change

Percent is `(pre-audit - current) / pre-audit * 100`; positive means the current
binary is lower (faster/less memory), negative means it is higher.

| Metric | Pre-audit | Current | Change | Reading |
|---|---:|---:|---:|---|
| Wall (s) | 0.871014 | 0.914390 | **-4.98%** | current 4.98% slower |
| CPU (s) | 0.84375 | 0.84375 | **0.00%** | equal at the 15.625 ms timer resolution |
| Peak RSS (MB) | 32.2344 | 32.6641 | **-1.33%** | current 1.33% higher |

Arithmetic:

```text
wall: (0.871014 - 0.914390) / 0.871014 * 100 = -4.98%
cpu:  (0.84375 - 0.84375) / 0.84375 * 100 = 0.00%
rss:  (32.2344 - 32.6641) / 32.2344 * 100 = -1.33%
```

### Paired per-round deltas

Medians of the seven paired `current - pre-audit` values. Negative wall/CPU/RSS
means the current binary is lower.

| Metric | Median current - pre-audit | Median % of pre-audit | Per-round values |
|---|---:|---:|---|
| Wall (s) | +0.041260 | +4.782% | +0.010150, +0.082705, +0.041260, +0.042155, +0.049754, +0.028854, +0.006751 |
| CPU (s) | -0.031250 | -3.571% | -0.078125, -0.109375, -0.078125, +0.109375, +0.031250, 0.000000, -0.031250 |
| Peak RSS (MB) | +0.421900 | +1.307% | +0.5664, +0.2227, +0.4062, +0.3946, +0.4219, +0.6328, +0.4297 |

The wall result is consistent in direction across the paired rounds, but the
magnitude is below the project's roughly +/-10% noise floor. The CPU medians are
equal; the paired CPU percentages differ because a single 15.625 ms scheduling
quantum is a large fraction of a 0.9 s run. RSS is consistently about 1.3%
higher for the current binary.

## Verdict

- **Functional gate: pass.** Current: marker on 1/1 probe and 7/7 measured runs
  with 96 results and 0 task errors. Pre-audit: marker absent, confirming the
  fixture actually distinguishes the fixed surfaces.
- **Wall: no speed gain claimed.** Current is 4.98% slower by medians
  (paired +4.78%), which is within the stated noise floor. Do not quote this as
  either a regression or a speedup without a longer run.
- **CPU: neutral.** Both medians are the same sampled value. The 7-round
  resolution is insufficient for a sub-quantum CPU claim.
- **RSS: small increase.** About +1.3% median in both the summary and paired
  view. This is consistent, but small relative to the sampled process tree and
  the tiny fixture.
- **No public-site claim.** This set says nothing about real page rendering,
  network time or the previous benchmark sets' corpora.

## Limitations

- The fixture is one local HTML page repeated 96 times; it is not 96 independent
  sites or layouts.
- `scrape` starts a worker and V8, so process startup is still part of the 0.9 s
  wall and CPU values. A longer content workload could change the ratio.
- CPU values are quantized by the Windows scheduler/timer (15.625 ms); the
  paired CPU direction is not stable enough to interpret.
- RSS is sampled every 10 ms, not an allocation total, and can miss a transient
  peak.
- Only c1 was measured. Concurrency can change worker startup and memory
  behavior; this set does not cover it.
- Seven rounds are enough to show the direction is small, not enough for a
  confidence interval. No run was deleted.
- The pre-audit binary's source commit was not recorded. The functional probe,
  not a commit label, establishes its state.

## Reproduce

```bash
cd projects/obscura
# Current build used for this set:
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 \
  cargo build --release -p obscura-cli --bins --features render

# The pre-audit pair must be saved before rebuilding. Both files are needed:
#   .tmp/obscura-pre-audit.exe
#   .tmp/obscura-worker.exe
AUDIT_AB_BASELINE='C:\Users\Public\Documents\plans\.tmp\obscura-pre-audit.exe' \
AUDIT_AB_ROUNDS=7 AUDIT_AB_PAGES=96 \
PYTHONUNBUFFERED=1 python benchmarks.tracker/scripts/audit_dom_ab.py \
  > benchmarks.tracker/data/issue-audit-dom-ab.log 2>&1
```

## Raw evidence

| File | Contents |
|---|---|
| `data/issue-audit-dom-ab.json` | Metadata, probe output, 14 measured runs, summary, deltas and paired values |
| `data/issue-audit-dom-ab.log` | Stdout of the recorded run |
| `scripts/audit_dom_ab.py` | Exact driver, including process-tree sampling and the 96-page loop |
| `corpora/issue-audit-dom.html` | Deterministic fixture |
