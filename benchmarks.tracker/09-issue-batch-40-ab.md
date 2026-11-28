# 9. Issue batch 40 — paired local A/B

**Status: completed 2026-11-28.** This is a regression and stability check for
the 40-issue batch, not a speed claim.

## Question

The batch fixed nine narrow defects (#1207, #1416, #1527, #1539, #1555, #1581,
#1625, #1664, #1666) and classified 31 missing-surface reports as unrecognised.
Does the current build keep the 96-page local workload correct, and does it
change wall, CPU or RSS relative to the pre-batch binary?

The timed fixture exercises the earlier DOM fixes, not this batch. The nine
fixes are gated by the two probes recorded below. Keeping that separation
explicit avoids claiming the time run proves behavior it never executes.

## Code and binaries

| Item | Value |
|---|---|
| Current code | `6d88948` (nine fixes plus audit commits) |
| Current binary SHA-256 | `3ed478277daab89623fa41d9de90bc70e06af0a0768e15694d547c11b3037e5b` |
| Current worker SHA-256 | `e8cdecc3d58448b6a4fa233e02e01943ba9b87c28d5b58b3e2400bd8cac8c8bd` |
| Pre-batch code | `56f05b7` |
| Pre-batch binary SHA-256 | `d06a70bd6c1a101fcfacd7670737701493db7f88aaee38c0f1c6610de845e19c` |
| Pre-batch worker SHA-256 | `dbc032bcd7be7565e58bcf8f0617d88ca1eacdd77ff4a2510d8d0684ebe50fe2` |
| Fixture SHA-256 | `d4e83784f41fe347613308ade1b88cca0a47c9825e08d2bfab568cfe6ea3dcf9` |
| Build | MSVC release, `cargo build --release -p obscura-cli --bins --features render` |
| Machine | HP Victus 15, Ryzen 5 8645HS, 16 GB DDR5-5600, Windows 11 x86-64 |

The pre-batch binary was built from a clean checkout of `56f05b7` immediately
before the current build, with the same command and toolchain.

## Functional gates for the nine fixes

The probes ran against the current release binary. Exact output is in
`data/issue-batch-40-probes.txt`.

| Issue | Check | Result |
|---|---|---|
| #1207 | `permissions.query({name:'geolocation'})` state against a resolving `getCurrentPosition` | `granted`, position `ok` |
| #1416 | assign a non-empty file input `value`, then read `value`/`files` | `InvalidStateError`; `value=''`, `files.length=0` |
| #1527 | `Profiler.start` over CDP | error `-32601 start is not supported by Obscura's Profiler domain` |
| #1539 | `Runtime.evaluate` on `document.querySelectorAll('a')` | `type=object`, `subtype=array`, `className=NodeList` |
| #1555 | `new Request(url,{body:FormData})` then `text()`/headers | multipart body with boundary; `multipart/form-data; boundary=...` |
| #1581 | `navigator.sendBeacon('/collect', new URLSearchParams('k=v'))` | `true`; server logged `POST /collect k=v application/x-www-form-urlencoded` |
| #1625 | `<html dir="rtl">` document | `document.dir=rtl`, `getComputedStyle(document.body).direction=rtl` |
| #1664 | `/json/protocol` and `Browser.close` | 17 domains; close replied `{}` |
| #1666 | `Runtime.evaluate` with `throwOnSideEffect:true` running `globalThis.__sideEffectRan=1` | error; `typeof __sideEffectRan` stayed `undefined` |

These are correctness gates, not timing measurements.

## Fixture and probe

`corpora/issue-audit-dom.html` is repeated with `?i=0` through `?i=95`. It
contains a selected `<select>`, a `multiple` select, an SVG root/group/path and
a script that writes `selected=1;multiple=2;owner=root;viewport=root`.

The untimed probe runs `fetch <fixture> --dump text`. Both binaries printed the
marker in this set because the pre-batch code `56f05b7` already contains the
earlier audit fixes. The fixture therefore guards those fixes, not this batch.

```text
pre-batch: Alpha Beta A B C
           selected=1;multiple=2;owner=root;viewport=root
current:   Alpha Beta A B C
           selected=1;multiple=2;owner=root;viewport=root
```

## Measurement method

The driver is `scripts/audit_dom_ab.py`, unchanged from sets 12 and 8.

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
| pre-batch | 0.953539 | 0.925001-1.061209 | 0.84375 | 32.6406 | 96 | 0 |
| current | 0.955333 | 0.919389-1.313203 | 0.890625 | 32.6484 | 96 | 0 |

### Median-to-median change

Percent is `(pre-batch - current) / pre-batch * 100`; positive means the current
binary is lower (faster/less memory), negative means it is higher.

| Metric | Pre-batch | Current | Change | Reading |
|---|---:|---:|---:|---|
| Wall (s) | 0.953539 | 0.955333 | **-0.188%** | current 0.19% slower |
| CPU (s) | 0.84375 | 0.890625 | **-5.556%** | current uses 5.56% more sampled CPU |
| Peak RSS (MB) | 32.6406 | 32.6484 | **-0.024%** | effectively flat |

Arithmetic:

```text
wall: (0.953539 - 0.955333) / 0.953539 * 100 = -0.188%
cpu:  (0.84375 - 0.890625) / 0.84375 * 100 = -5.556%
rss:  (32.6406 - 32.6484) / 32.6406 * 100 = -0.024%
```

### Paired per-round deltas

Medians of the seven paired `current - pre-batch` values. Negative wall/CPU/RSS
means the current binary is lower.

| Metric | Median current - pre-batch | Median % of pre-batch | Per-round values |
|---|---:|---:|---|
| Wall (s) | +0.014901 | +1.611% | +0.251994, +0.029325, -0.009232, -0.039204, +0.014901, -0.018971, +0.054308 |
| CPU (s) | +0.062500 | +6.061% | +0.0625, +0.078125, +0.0625, -0.015625, -0.03125, +0.046875, +0.0625 |
| Peak RSS (MB) | -0.007800 | -0.024% | +0.0977, +0.3008, -0.0078, -0.1328, -0.1719, +0.1875, -0.0391 |

The wall medians and paired median disagree in magnitude, and one current round
reached 1.313 s versus a 1.061 s pre-batch maximum. CPU values are quantized by
the 15.625 ms Windows scheduler tick; the 0.0625 s median is four ticks and five
of seven rounds are positive, so the direction is weak but not random. RSS is
flat.

## Verdict

- **Functional gate: pass.** All 14 measured runs returned 96 results and 0 task
  errors; the current marker was present in the untimed probe.
- **Wall: no speed claim.** The median difference is -0.188%, while the paired
  median is +1.611%; this is inside the roughly +/-10% noise floor.
- **CPU: small increase, not a reliable claim.** Four scheduler ticks, with two
  rounds below the pre-batch value. The batch changes bootstrap JS and CDP
  dispatch, neither on the `scrape` hot path; treat this as measurement noise
  until a larger sample shows otherwise.
- **RSS: flat.**
- **Batch fixes:** covered by the nine focused probes above; the timed run does
  not exercise them.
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
AUDIT_AB_OUT='C:\Users\Public\Documents\plans\projects\obscura\benchmarks.tracker\data\issue-batch-40-ab.json' \
AUDIT_AB_ROUNDS=7 AUDIT_AB_PAGES=96 \
PYTHONUNBUFFERED=1 python benchmarks.tracker/scripts/audit_dom_ab.py \
  > benchmarks.tracker/data/issue-batch-40-ab.log 2>&1
```

## Raw evidence

| File | Contents |
|---|---|
| `data/issue-batch-40-ab.json` | Metadata, probe output, 14 measured runs, summary, percentage deltas and paired values |
| `data/issue-batch-40-ab.log` | Stdout of the recorded run |
| `data/issue-batch-40-probes.txt` | Fetch-eval and CDP probe output for the nine fixes |
| `scripts/audit_dom_ab.py` | Exact driver, including process-tree sampling and the 96-page loop |
| `corpora/issue-audit-dom.html` | Deterministic fixture |
