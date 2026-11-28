# 10. End of issue pass — paired local A/B

**Status: completed 2026-11-28.** This closes the issue-audit pass after the
recheck. It is a regression and stability check, not a speed claim.

## Question

After the 40 issue verdicts, the 12 reopens and the nine fix regression tests,
does the current build still return the same 96-page workload, and does it
change wall, CPU or RSS relative to the pre-batch binary?

The timed fixture guards the earlier DOM fixes. It does not execute the nine
new fixes; those are gated by the automated tests recorded below.

## Code and binaries

| Item | Value |
|---|---|
| Current code | `9fa96c3` (all issue, test and audit commits) |
| Current binary SHA-256 | `a1c6bdb642e88f6c97babfd72fe8ca334b7e48ccbef23bae3cb752d2bf48e5b9` |
| Current worker SHA-256 | `8984d427dac7541017589b80ae538869e5596d554994ba098c0d71ce742ca54f` |
| Pre-batch code | `56f05b7` |
| Pre-batch binary SHA-256 | `d06a70bd6c1a101fcfacd7670737701493db7f88aaee38c0f1c6610de845e19c` |
| Pre-batch worker SHA-256 | `dbc032bcd7be7565e58bcf8f0617d88ca1eacdd77ff4a2510d8d0684ebe50fe2` |
| Fixture SHA-256 | `d4e83784f41fe347613308ade1b88cca0a47c9825e08d2bfab568cfe6ea3dcf9` |
| Build | MSVC release, `cargo build --release -p obscura-cli --bins --features render` |
| Machine | HP Victus 15, Ryzen 5 8645HS, 16 GB DDR5-5600, Windows 11 x86-64 |

The current binary was rebuilt from `9fa96c3` immediately before this run. Its
hash differs from the set-14 binary because the PE image was relinked; the
product source is unchanged since set 14.

## Functional gates

The nine fixes are covered by the tests added in this pass:

| Suite | Result |
|---|---|
| `cargo test --release -p obscura-cli --test issue_batch_40_js --features render` | 5/5 passed (#1207, #1416, #1555, #1581, #1625) |
| `cargo test --release -p obscura-cdp --test integration --features render issue_batch_40_cdp -- --test-threads=1` | 1/1 passed (#1539, #1527, #1664, #1666) |

These are correctness gates, not timing measurements.

## Fixture and probe

`corpora/issue-audit-dom.html` is repeated with `?i=0` through `?i=95`. It
contains a selected `<select>`, a `multiple` select, an SVG root/group/path and
a script that writes `selected=1;multiple=2;owner=root;viewport=root`.

The untimed probe runs `fetch <fixture> --dump text`. Both binaries printed the
marker because the pre-batch code already contains the earlier audit fixes.

```text
pre-batch: Alpha Beta A B C
           selected=1;multiple=2;owner=root;viewport=root
current:   Alpha Beta A B C
           selected=1;multiple=2;owner=root;viewport=root
```

## Measurement method

The driver is `scripts/audit_dom_ab.py`, unchanged from sets 12, 8 and 9.

1. Start a loopback HTTP server for the fixture.
2. Run the untimed probe with each binary and check the current marker.
3. Warm each binary once with the measured command.
4. Run 7 measured rounds, alternating which binary goes first by round parity.
5. Each measured run invokes:

   ```text
   obscura.exe scrape <96 fixture URLs> --concurrency 1 --timeout 30 \
     --format json --quiet --allow-private-network
   ```

6. Sample the process tree every 10 ms. `wall_s` is a Python
   `time.perf_counter()` around process start and exit. `cpu_s` is the sum of
   `GetProcessTimes` user+kernel time over the root and descendants.
   `peak_rss_mb` is the maximum sum of `WorkingSetSize` over the tree.
7. Parse the scrape JSON and require 96 results and zero task errors for every
   run. A nonzero exit or malformed JSON aborts the driver.

Warmups are excluded. No run was deleted.

## Result

Medians over 7 runs per binary. Wall range is the min-max of the seven runs.

| Variant | Wall median (s) | Wall range (s) | CPU median (s) | Peak RSS median (MB) | Results | Task errors |
|---|---:|---:|---:|---:|---:|---:|
| pre-batch | 0.957777 | 0.945488-1.275388 | 0.9375 | 32.6641 | 96 | 0 |
| current | 0.953170 | 0.945499-1.068171 | 0.8750 | 32.7617 | 96 | 0 |

### Median-to-median change

Percent is `(pre-batch - current) / pre-batch * 100`; positive means the current
binary is lower (faster/less memory), negative means it is higher.

| Metric | Pre-batch | Current | Change | Reading |
|---|---:|---:|---:|---|
| Wall (s) | 0.957777 | 0.953170 | **+0.481%** | current 0.48% faster |
| CPU (s) | 0.9375 | 0.8750 | **+6.667%** | current uses 6.67% less sampled CPU |
| Peak RSS (MB) | 32.6641 | 32.7617 | **-0.299%** | current 0.30% higher |

Arithmetic:

```text
wall: (0.957777 - 0.953170) / 0.957777 * 100 = +0.481%
cpu:  (0.9375 - 0.8750) / 0.9375 * 100 = +6.667%
rss:  (32.6641 - 32.7617) / 32.6641 * 100 = -0.299%
```

### Paired per-round deltas

Medians of the seven paired `current - pre-batch` values. Negative wall/CPU/RSS
means the current binary is lower.

| Metric | Median current - pre-batch | Median % of pre-batch | Per-round values |
|---|---:|---:|---|
| Wall (s) | -0.004607 | -0.481% | -0.071752, +0.026786, -0.207217, -0.031209, +0.000011, -0.004607, -0.003666 |
| CPU (s) | -0.093750 | -10.000% | -0.109375, +0.03125, -0.21875, -0.09375, -0.109375, -0.078125, +0.03125 |
| Peak RSS (MB) | +0.050700 | +0.155% | +0.0391, +0.0976, -0.0390, -0.2812, +0.0937, +0.0507, +0.1407 |

The wall medians say current is 0.48% faster while the paired wall median says
0.48% slower; the direction is not stable. CPU is lower in both views, by 5 of
7 paired rounds, but the values are quantized by the 15.625 ms Windows
scheduler tick. RSS is higher by 0.3% in both views.

## Failures

- **No failed benchmark run.** All 14 measured runs exited 0, returned 96
  results and 0 task errors. The probe passed for the current binary.
- No run was discarded, retried or hidden. The raw log is the complete driver
  output.

## Verdict

- **Functional gate: pass.** 14/14 runs with 96 results and 0 task errors; all
  nine fix tests pass.
- **Wall: no speed claim.** The two views disagree in direction at 0.48%, well
  inside the roughly +/-10% noise floor.
- **CPU: no reliable claim.** Both views lean lower, but the paired median is
  ten scheduler ticks and two rounds are positive; set 14 pointed the other
  way on the same corpus.
- **RSS: effectively flat.** +0.3% in both views.
- **No public-site claim.** The corpus is one local fixture repeated 96 times.

## Limitations

- The fixture is a single local HTML page repeated 96 times, not 96 sites.
- The pre-batch binary already contains all earlier audit fixes, so the fixture
  cannot distinguish the two states.
- Only concurrency 1 was measured.
- CPU is sampled and quantized at 15.625 ms; the direction is not stable.
- RSS is sampled every 10 ms, not an allocation total.
- Seven rounds show the direction is small; they are not a confidence interval.
- Public-network latency and real layout variety are not represented.

## Reproduce

```bash
cd projects/obscura
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 \
  cargo build --release -p obscura-cli --bins --features render

AUDIT_AB_BASELINE='C:\Users\Public\Documents\plans\.tmp\obscura-40-baseline\obscura.exe' \
AUDIT_AB_OUT='C:\Users\Public\Documents\plans\projects\obscura\benchmarks.tracker\data\issue-batch-end-ab.json' \
AUDIT_AB_ROUNDS=7 AUDIT_AB_PAGES=96 \
PYTHONUNBUFFERED=1 python benchmarks.tracker/scripts/audit_dom_ab.py \
  > benchmarks.tracker/data/issue-batch-end-ab.log 2>&1
```

## Raw evidence

| File | Contents |
|---|---|
| `data/issue-batch-end-ab.json` | Metadata, probe output, 14 measured runs, summary, percentage deltas and paired values |
| `data/issue-batch-end-ab.log` | Complete stdout of the recorded run |
| `scripts/audit_dom_ab.py` | Exact driver, including process-tree sampling and the 96-page loop |
| `corpora/issue-audit-dom.html` | Deterministic fixture |
