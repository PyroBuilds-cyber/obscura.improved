# 1. Render-intent benchmarks

**Change:** navigation-time image/font/resource warmups were gated on a page-level
`render_intent`. DOM/text callers leave intent off; screenshot/CDP/MCP capture callers
turn it on. Rollback: `OBSCURA_RENDER_INTENT=0` (force off) or `1` (force on).

Commit: `d569c60` (the instrumentation and gate landed in that checkpoint).
Relevant code: `crates/obscura-browser/src/page.rs`, `set_render_intent()` and the
`prepare_screenshot_resources` calls in `navigate_with_wait_post_inner`.

## Local slow-resource fixture

### What was run

A synthetic HTML page with:

- one stylesheet (`/style.css`, served immediately);
- a `@font-face` whose font URL sleeps **1.5 s**;
- an `<img src="/slow.png">` whose PNG sleeps **1.5 s**;
- 40 paragraphs of text.

Command shape, per run:

```bash
obscura fetch http://127.0.0.1:<port>/ \
  --dump text --wait-until domcontentloaded --wait 0 --quiet
```

Environment:

```text
OBSCURA_ALLOW_PRIVATE_NETWORK=1
OBSCURA_RENDER_INTENT=1   # capture-like
OBSCURA_RENDER_INTENT=0   # DOM/text-like
```

Driver: `scripts/render_intent_ab.py`. It starts the fixture on a loopback port, runs
one warmup for each setting, then **5 measured runs per setting**, alternating the order
on each repeat. The result is the median wall time; no CPU or RSS was collected in this
set.

### Result

| Intent | Runs | Median wall | Min | Max |
|---|---:|---:|---:|---:|
| 1 (warmup enabled) | 5 | **1.531 s** | — | — |
| 0 (warmup skipped) | 5 | **0.028 s** | — | — |

Saving: `1.531 - 0.028 = 1.503 s`; ratio `1.531 / 0.028 = 54.7×`.
The fixture is deliberately pathological: the entire 1.5 s warmup budget is visible.
This number must not be generalized to ordinary pages.

A separate regression check ran `intent=0` plus `--screenshot`: navigation took 15.2 ms
and `prepare_screenshot_resources` still produced a valid **65,523-byte PNG**. Capture
waits for its resources outside navigation; the gate did not remove screenshot capability.

## Real 40-URL c4

### Corpus

`corpora/real-40.txt` contains four public URLs repeated ten times each:

```text
https://example.com/
https://en.wikipedia.org/wiki/Web_scraping
https://news.ycombinator.com/
https://www.rust-lang.org/
```

It is **four unique origins repeated ten times**, not forty independent sites. The
repetition reduces origin/DNS noise but does not make the corpus representative of the
whole web.

### Builds and command

- Baseline: `.tmp/obscura-baseline/obscura.exe` — the same tree with only the render-intent
  `page.rs` change removed.
- Variant: `target/release/obscura.exe` — the current tree.
- Driver: `scripts/bench_ab_clean.py`, which imports `scripts/bench_driver.py`, sets
  `CONFIGS = [("real-c4-40", corpus40.txt, 4, False)]`, and `REPEATS = 3`.
- Command per run (inside `scripts/bench_profile.ps1`):

```text
obscura scrape <40 URLs> --concurrency 4 --format json --timeout 45
```

- Each build/config was warmed once before measurement. The measured order in the saved
  data is original repeats 1–3 followed by variant repeats 1–3; the driver does not
  interleave builds within a repeat, despite the older shorthand “interleaved.”
- `OBSCURA_PROXY` was cleared; stealth/robots/UA variables were removed; private-network
  permission was off because the URLs are public.

### Measurement method

`scripts/bench_profile.ps1` starts the process in a Windows Job Object, assigns the root
process, and lets worker children inherit the job. While the process is alive it samples
the root working set every **100 ms**; after exit it queries the job:

- `TotalUserTime + TotalKernelTime` → `cpu_total_s`;
- `PeakJobMemoryUsed` → `peak_job_commit_mb` (**commit**, not RSS);
- `TotalProcesses` / `ActiveProcesses`;
- wall clock from `Stopwatch` around start → exit.

The scrape JSON is parsed for `results`, `completed_urls` and `task_errors`.

### Result

Raw: `data/phase-1.1-render-intent-real-40-c4.json` (6 rows: 3 original, 3 variant).

| Build | Median wall | Median CPU | Median peak job commit | Completed / errors |
|---|---:|---:|---:|---:|
| Baseline (intent warmups on) | **5.198 s** | **4.344 s** | **115.1 MB** | 40 / 0 |
| Variant (intent gate) | **2.978 s** | **2.000 s** | **92.3 MB** | 40 / 0 |

Arithmetic:

- wall: `(5.198 - 2.978) / 5.198 = 0.4267` → **−42.7%**;
- CPU: `(4.344 - 2.000) / 4.344 = 0.5396` → **−54.0%**;
- peak commit: `(115.1 - 92.3) / 115.1 = 0.1981` → **−19.8%**.

Both sides reported 40/40 tasks and zero task errors. This set did **not** assert
per-URL title/body parity; it only checked completion and error counts.

### Why the result is credible, and what it does not say

The gate removes network work that a DOM/text scrape cannot observe: the slow image and
font are only needed by layout/paint. The real-corpus drop shows the mechanism is not
limited to the synthetic fixture. It does **not** prove a 42.7% speedup for screenshots,
CDP clients, or pages whose extraction depends on layout; those callers keep intent on.
