# 8. Issue-audit follow-up — paired local A/B

**Status: completed 2026-11-28.** This is a regression check for the follow-up
issue audit, not a speed claim.

## Question

The follow-up pass fixed four narrow defects (#1627, #1508, #1594, #1520) and
classified eleven upstream requests as unrecognised rather than defects. Does
the current build keep the same local workload correct, and does it change
wall/CPU/RSS relative to the preserved pre-audit binary?

The timed fixture is the same 96-page DOM page used by set 12. It gates the
earlier DOM fixes (#1679, #1551, #1697). It does **not** exercise the four new
fixes: promise-aware `fetch --eval`, MCP Enter submission, mouse-move pointer
events and accessibility roles. Those are gated by their focused tests, listed
below. Keeping that separation explicit avoids claiming the time run proves
behavior it never executes.

## Code and binaries

| Item | Value |
|---|---|
| Current code | `5431a71` (four fixes) plus the audit commits |
| Current binary SHA-256 | `728f47f09252339de9496ea158078a984a8ad23a2ac0ad5cafae24da2bd957b5` |
| Current worker SHA-256 | `ea9d3e33f66211d739225b93dc4150a276bd6f42125263c94191f86b314a699a` |
| Pre-audit binary | `.tmp/obscura-pre-audit.exe` |
| Pre-audit binary SHA-256 | `d9f1c979293843695b034d0b2cb6ac75c62bc3213feb375e7a879585014f49b0` |
| Pre-audit worker SHA-256 | `95f39b09e7879709c35b91eeb2558c65fefea5a933c4a9ef7a0a8ecb0520e838` |
| Fixture SHA-256 | `d4e83784f41fe347613308ade1b88cca0a47c9825e08d2bfab568cfe6ea3dcf9` |
| Build | MSVC release, `cargo build --release -p obscura-cli --bins --features render` |
| Machine | HP Victus 15, Ryzen 5 8645HS, 16 GB DDR5-5600, Windows 11 x86-64 |

The baseline pair is the same one preserved before the first audit build; its
exact source commit was not recorded. The functional probe, not a commit label,
establishes its state.

## Functional gates for the four new fixes

| Issue | Check | Command | Result |
|---|---|---|---|
| #1627 | `fetch --eval "Promise.resolve(42)"` and an async IIFE print settled values, not `{}` | `cargo test --release -p obscura-cli --test fetch_eval_await --features render` | 2/2 passed |
| #1508 | MCP Enter submits the focused form; textarea does not | `cargo test --release -p obscura-mcp --lib press_key_enter` | 2/2 passed |
| #1594 | `mouseMoved` fires pointerover/enter/move and ancestor enters | `cargo test --release -p obscura-cdp --test integration --features render mouse_move_dispatches_pointer_events_and_ancestor_enters` | 1/1 passed |
| #1520 | `<th>` maps to columnheader/rowheader; `<option>` appears with its name | `cargo test --release -p obscura-cdp --test integration --features render accessibility_maps_table_headers_and_select_options` | 1/1 passed |

These are correctness gates, not timing measurements.

## Fixture and probe

`corpora/issue-audit-dom.html` is repeated with `?i=0` through `?i=95`. It
contains:

- a `<select>` with the second option selected;
- a `multiple` `<select>` with two selected options;
- an SVG root, group and path;
- a script that writes `selected=1;multiple=2;owner=root;viewport=root`.

The untimed probe runs `fetch <fixture> --dump text`. Current must print the
marker; pre-audit must not. This run:

```text
pre-audit:  Alpha Beta A B C
            before
current:    Alpha Beta A B C
            selected=1;multiple=2;owner=root;viewport=root
```

## Measurement method

The driver is `scripts/audit_dom_ab.py`, unchanged from set 12.

1. Start a loopback HTTP server for the fixture.
2. Run the untimed probe with each binary and check the marker expectation.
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
| pre-audit | 0.926858 | 0.897173-1.266203 | 0.84375 | 32.4023 | 96 | 0 |
| current | 0.965235 | 0.930665-1.000732 | 0.921875 | 32.6992 | 96 | 0 |

### Median-to-median change

Percent is `(pre-audit - current) / pre-audit * 100`; positive means the current
binary is lower (faster/less memory), negative means it is higher.

| Metric | Pre-audit | Current | Change | Reading |
|---|---:|---:|---:|---|
| Wall (s) | 0.926858 | 0.965235 | **-4.14%** | current 4.14% slower |
| CPU (s) | 0.84375 | 0.921875 | **-9.26%** | current uses 9.26% more sampled CPU |
| Peak RSS (MB) | 32.4023 | 32.6992 | **-0.92%** | current 0.92% higher |

Arithmetic:

```text
wall: (0.926858 - 0.965235) / 0.926858 * 100 = -4.141%
cpu:  (0.84375 - 0.921875) / 0.84375 * 100 = -9.259%
rss:  (32.4023 - 32.6992) / 32.4023 * 100 = -0.916%
```

### Paired per-round deltas

Medians of the seven paired `current - pre-audit` values. Negative wall/CPU/RSS
means the current binary is lower.

| Metric | Median current - pre-audit | Median % of pre-audit | Per-round values |
|---|---:|---:|---|
| Wall (s) | +0.018737 | +2.022% | +0.085549, -0.300968, +0.010897, +0.027464, +0.018737, +0.044522, -0.031759 |
| CPU (s) | +0.031250 | +3.390% | +0.171875, -0.250000, -0.109375, +0.031250, +0.078125, 0.000000, +0.109375 |
| Peak RSS (MB) | +0.343800 | +1.060% | +0.3945, +0.1954, +0.1094, +0.6250, +0.3633, +0.3437, +0.3438 |

The wall medians and paired median disagree in magnitude and one round is
300 ms faster for the current binary; the direction is not stable. CPU values
are quantized by the 15.625 ms Windows scheduler tick and change sign across
rounds. RSS is consistently about 1% higher, as in set 12.

## Verdict

- **Functional gate: pass.** Current printed the marker on 1/1 probe and all
  7/7 measured runs had 96 results and 0 task errors. Pre-audit lacked the
  marker, so the fixture still distinguishes the earlier audit state.
- **Wall: no speed claim.** Current is 4.14% slower by medians, but the paired
  median is +2.02% and one round is faster; this is inside the project's
  roughly +/-10% noise floor.
- **CPU: unstable.** The median difference is 0.078125 s (five scheduler
  ticks), while paired values range from -0.25 s to +0.17 s. Do not quote this
  as a CPU regression or improvement.
- **RSS: small increase.** About +1% in both views, consistent with set 12 and
  small for this process tree.
- **New fixes:** covered by the four focused gates above; this timed run does
  not exercise them.
- **No public-site claim.** The corpus is one local fixture repeated 96 times.

## Limitations

- The fixture is a single local HTML page repeated 96 times, not 96 sites.
- The pre-audit binary's source commit was not recorded; the probe establishes
  its behavior.
- Only concurrency 1 was measured.
- CPU is sampled and quantized at 15.625 ms; the paired direction is not stable.
- RSS is sampled every 10 ms, not an allocation total.
- Seven rounds show the direction is small; they are not a confidence interval.
- Public-network latency and real layout variety are not represented.

## Reproduce

```bash
cd projects/obscura
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 \
  cargo build --release -p obscura-cli --bins --features render

AUDIT_AB_BASELINE='C:\Users\Public\Documents\plans\.tmp\obscura-pre-audit.exe' \
AUDIT_AB_OUT='C:\Users\Public\Documents\plans\projects\obscura\benchmarks.tracker\data\issue-audit-followup-ab.json' \
AUDIT_AB_ROUNDS=7 AUDIT_AB_PAGES=96 \
PYTHONUNBUFFERED=1 python benchmarks.tracker/scripts/audit_dom_ab.py \
  > benchmarks.tracker/data/issue-audit-followup-ab.log 2>&1
```

## Raw evidence

| File | Contents |
|---|---|
| `data/issue-audit-followup-ab.json` | Metadata, probe output, 14 measured runs, summary, percentage deltas and paired values |
| `data/issue-audit-followup-ab.log` | Stdout of the recorded run |
| `scripts/audit_dom_ab.py` | Exact driver, including process-tree sampling and the 96-page loop |
| `corpora/issue-audit-dom.html` | Deterministic fixture |
