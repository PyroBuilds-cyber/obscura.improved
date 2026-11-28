# 2. Lazy V8 vs eager V8

**Change:** `Page::set_lazy_js(true)` lets a navigation with no `<script>`, `<iframe>`,
`<frame>` or `<meta http-equiv="refresh">` keep its parsed DOM in native state and skip
`init_js`. `fetch` and `scrape` enable it only when the caller did not request `--eval`,
a screenshot, or Markdown. Rollback: `OBSCURA_LAZY_JS=0`.

Commits: `5d29223` (lazy path), `0b3d7ee` (meta-refresh gate + RSS/CPU profile).

## Shared static fixture

The fixture is `scripts/lazy_js_ab.py` / the server in `pool_fixture.py` (kept in the
workspace `.tmp`; the server body is reproduced here):

```html
<!doctype html><html><head><title>pool</title></head>
<body>xxxxxxxx… (256 x characters) </body></html>
```

It has **no scripts, frames or meta refresh**, so it exercises the lazy path. The server
is a local threaded HTTP/1.1 server on `127.0.0.1`; each request returns the same
256-byte-padded page. URLs are `http://127.0.0.1:<port>/page?n=<index>`.

Command shape:

```text
obscura scrape <N URLs> --concurrency <1|4> --timeout 20|30 \
  --format json --allow-private-network --quiet
```

Environment: `OBSCURA_LAZY_JS=1` for lazy, `0` for eager; private-network permission on.

## 24-page wall A/B

### Method

- 24 URLs (`n=0..23`).
- Two builds: `.tmp/pool-baseline-head/obscura.exe` (pushed pre-lazy checkpoint
  `d569c60`) and `target/release/obscura.exe` (lazy build).
- `concurrency` 1 and 4.
- **4 rounds**, baseline and lazy alternating order each round.
- No separate warmup run; the first round is included. This is why one lazy c1 round
  showed a 1.5729 s cold outlier.
- Driver: `scripts/lazy_js_ab.py`.
- Metrics: wall only (Python `time.perf_counter` around `subprocess.run`), reported
  `total_time_ms`, accepted connections, per-URL title/error check.

### Result

| Concurrency | Baseline median | Lazy median | Speedup | Output parity |
|---|---:|---:|---:|---|
| 1 | 0.2383 s | 0.0419 s | **5.69×** | 24/24 titles `pool`, 0 errors |
| 4 | 0.1116 s | 0.0533 s | **2.09×** | 24/24 titles `pool`, 0 errors |

Only one lazy c1 round hit **1.5729 s**; the median uses the four rounds and is not the
outlier. No CPU or RSS was collected in this set. The baseline binary predates the
meta-refresh gate; the gate only adds a meta scan to static pages and does not change
this fixture’s path.

## 96-page process-tree profile

### Method

- Same fixture, 96 URLs (`n=0..95`), c1 and c4.
- **Same release binary**, only `OBSCURA_LAZY_JS=1` vs `0`. This isolates the lazy switch
  from build differences.
- One warmup run per mode/concurrency, then **4 interleaved measured rounds**; order
  alternates by round and concurrency.
- Driver: `scripts/lazy_js_profile.py`, saved result:
  `data/phase-1.3-lazy-static-96.json`.
- CPU: every 10 ms, enumerate the root process and descendants with
  `CreateToolhelp32Snapshot`; for each PID keep the maximum
  `GetProcessTimes` user+kernel reading. Handles are retained across exit so final
  readings are available.
- Peak RSS: sum `GetProcessMemoryInfo(...).WorkingSetSize` across the process tree at each
  10 ms sample; keep the maximum. This is **working set**, not job commit.
- Wall: `time.perf_counter` around `Popen` → `communicate` → poller stop.
- Output parity: every run must return 96 rows, title `pool`, zero task errors.
- The profile sampling itself adds overhead; wall values are for paired comparison, not
  absolute product latency.

### Result

| Concurrency | Metric | Eager | Lazy | Change |
|---|---|---:|---:|---:|
| 1 | wall | 0.7588 s | 0.0851 s | **−88.8%** |
| 1 | CPU | 0.7812 s | 0.0625 s | **−92.0%** |
| 1 | peak RSS | 31.9 MB | 17.9 MB | **−44.1%** |
| 4 | wall | 0.2606 s | 0.0675 s | **−74.1%** |
| 4 | CPU | 0.8828 s | 0.0859 s | **−90.3%** |
| 4 | peak RSS | 101.1 MB | 43.8 MB | **−56.7%** |

Arithmetic examples:

- c1 CPU: `(0.7812 - 0.0625) / 0.7812 = 0.9200` → **−92.0%**;
- c4 RSS: `(101.1348 - 43.791) / 101.1348 = 0.5670` → **−56.7%**.

All 96 URLs completed with the expected title and zero task errors in every measured run.

### Why c1 and c4 differ

At c4, four worker processes are alive. Each eager navigation builds a V8 realm and its
heap; lazy static pages avoid all four. The saved memory scales with the number of warm
workers: roughly 14 MB lower per worker at c4 (`101.1 - 43.8 ≈ 57.3 MB` across four
workers, but the main process and allocator also change, so do not divide this as a
precise per-worker figure). CPU falls more than wall because the skipped isolate work is
mostly parallel background cost.

## Parity checks for the lazy path

`scripts/lazy_js_parity.py` compared `OBSCURA_LAZY_JS=1` and `0` on:

- static text (`hello static`);
- a page with an inline script that rewrites the title/body (`script body`);
- HTML serialization;
- Markdown (`# Heading\n\nBody copy`);
- `scrape --eval "document.title"` (returns `Static`).

All outputs matched. The browser tests added in `5d29223`/`0b3d7ee` also cover:

- `lazy_js_keeps_native_dom_and_opts_scripts_back_in` — static page has no JS; a script
  opts back in and sets the title;
- `lazy_js_and_eager_agree_on_meta_refresh_documents` — a `<meta http-equiv="Refresh">`
  page forces the eager path; lazy/eager title and body agree.

The meta-refresh gate does **not** implement native refresh navigation; it only keeps such
documents off the native lazy path. `OBSCURA_LAZY_JS=0` restores eager behavior.

## Limitations

- Synthetic script-free fixture; not a real-site sample.
- No remote network, so no DNS/TLS/server variance in this set.
- Peak RSS is sampled every 10 ms, not a kernel high-water mark.
- The 24-page set’s baseline is a pre-lazy binary; the 96-page set’s comparison is
  same-binary and is the cleaner causal measurement.
