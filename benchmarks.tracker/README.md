# Obscura benchmark tracker

> **Purpose.** Keep every benchmark set that informed an Obscura change, with the exact
> corpus, build, command, measurement method, raw result and the calculation that turned
> it into the number quoted in the blueprint. This folder is an evidence log, not a
> marketing page.

**Project:** `projects/obscura`
**Tracker started:** 2026-11-28
**Commits covered:** `d569c60`, `5d29223`, `0b3d7ee`, `4426638`; the real A/B is in the commit that adds `06-real-static-ssr-ab.md`; the issue-audit set covers the code at `90d0f2d` with docs at `5f25cab`.
**Machine:** HP Victus 15, AMD Ryzen 5 8645HS (6 cores / 12 threads, Zen 4, 4.3 GHz boost,
6 MiB L2, 16 MiB L3), 16 GB DDR5-5600, Windows 11 x86-64.
**Build:** MSVC release, `cargo build --release -p obscura-cli --bins --features render`,
`CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=2`. Unless a set says otherwise, both sides
used the same build flags and the same machine.

## Index

| # | Benchmark set | Type | Main result | Raw evidence |
|---|---|---|---|---|
| 1 | [Render intent — local slow-resource fixture](01-render-intent.md#local-slow-resource-fixture) | wall | 1.531 s → 0.028 s (54×) | script + table |
| 2 | [Render intent — 40-URL real scrape, c4](01-render-intent.md#real-40-url-c4) | wall / CPU / peak commit | −42.7% wall, −54.0% CPU, −19.8% commit | `data/phase-1.1-render-intent-real-40-c4.json` |
| 3 | [Lazy V8 — 24 static pages, c1/c4](02-lazy-vs-eager.md#24-page-wall-ab) | wall | 5.69× c1, 2.09× c4 | `scripts/lazy_js_ab.py` + table |
| 4 | [Lazy V8 — 96 static pages, c1/c4](02-lazy-vs-eager.md#96-page-process-tree-profile) | wall / CPU / peak RSS | −88.8% / −92.0% / −44.1% at c1 | `data/phase-1.3-lazy-static-96.json` |
| 5 | [Connection pool — 12-URL keepalive](03-connection-pool.md#initial-12-url-keepalive) | accepts / wall | 12 → 1 accepts; later invalidated | `data/phase-2.3-keepalive-12.log` |
| 6 | [Connection pool — HTTPS 16-page crawl](03-connection-pool.md#corrected-https-crawl) | accepts / wall / CPU | no gain over HEAD; reverted | `data/phase-2.3-connection-pool-https.json` |
| 7 | [Body-retention bound](04-correctness-and-memory.md#body-retention-bound) | memory cap | 256 MiB → 32 MiB per page | code + tests |
| 8 | [Capture gates and pixel parity](04-correctness-and-memory.md#capture-gates) | correctness | 4/4, 58/58, 212/212 | test runs |
| 9 | [Meta-refresh gate](04-correctness-and-memory.md#meta-refresh-gate) | correctness | lazy/eager parity 2/2 | browser test |
| 10 | [Exploratory early runs](05-exploratory-runs.md) | mixed | archived, not used for a phase claim | `data/exploratory-*.json` |
| 11 | [Real static/SSR lazy-vs-eager A/B](06-real-static-ssr-ab.md) | wall / CPU / RSS / parity | wall neutral; CPU −12.2% c1, −4.6% c4; 11/11 content parity | `data/phase-1.3-real-static-ssr-stable11-7round.json` |
| 12 | [Issue-audit DOM fixes — local A/B](07-issue-audit-dom-ab.md) | wall / CPU / RSS / functional gate | current wall 4.98% slower, CPU equal, RSS 1.33% higher; 96/96 results, 0 errors; wall within ±10% noise | `data/issue-audit-dom-ab.json` |
| 13 | [Issue-audit follow-up — local A/B](08-issue-audit-followup-ab.md) | wall / CPU / RSS / functional gates | current wall 4.14% slower by medians (paired +2.02%), CPU median −9.26% (paired +3.39%, unstable), RSS 0.92% higher (about +1% paired); 96/96 results, 0 errors; four new fix gates 6/6 | `data/issue-audit-followup-ab.json` |
| 14 | [Issue batch 40 — local A/B](09-issue-batch-40-ab.md) | wall / CPU / RSS / functional gates | wall −0.19% (paired +1.61%), CPU −5.56% (four scheduler ticks), RSS −0.02%; 96/96 results, 0 errors; nine fix probes pass | `data/issue-batch-40-ab.json` |
| 15 | [End of issue pass — local A/B](10-end-of-pass-ab.md) | wall / CPU / RSS / functional gates | wall +0.48% by medians (paired −0.48%), CPU +6.67% by medians (paired −10.0%), RSS −0.30%; 96/96 results, 0 errors, no failed runs; nine fix tests pass | `data/issue-batch-end-ab.json` |

## What “benchmark” means here

Two kinds of evidence are kept separate:

- **Timed benchmark:** a wall-clock, CPU, memory or network measurement with a before and
  after, a stated corpus and a raw result file.
- **Correctness gate:** a test suite that proves a change did not break screenshots,
  capture intent, body accounting, parity or isolation. Gates are recorded because they
  are part of the acceptance criteria, but they are **not** speed claims.

Measurements are reported as medians across repeats. No confidence interval is claimed;
raw rows and ranges are in the data files. A percentage is calculated from the medians as
`(baseline - variant) / baseline * 100`; a zero or negative improvement is reported as
such, not hidden.

## Metric definitions

| Metric | How it is measured | Important limitation |
|---|---|---|
| `wall_s` | Stopwatch/Python timer around the whole `obscura scrape` process, including worker startup and shutdown | Depends on network and OS scheduling; compare only paired runs |
| `cpu_total_s` | Windows Job Object `TotalUserTime + TotalKernelTime` for the process tree (PowerShell sets) **or** sum of `GetProcessTimes` across the live/released process tree (Python sets) | Not normalized by cores; a value above wall time means more than one core was active |
| `peak_job_commit_mb` | Windows Job Object `PeakJobMemoryUsed` | **Commit**, not resident set; it includes reserved/private committed memory |
| `peak_rss_mb` | Sum of `WorkingSetSize` across the root process and descendants, sampled every 10 ms | Sampled peak, not every allocation; short runs can miss a transient peak |
| `accepts` | Count of TCP `accept()` calls in the local fixture | Only meaningful for the connection-reuse sets |
| `parity` | Per-URL title/result comparison, plus task count and zero task errors; the real A/B also compares SHA-256 of `fetch --dump markdown` bytes | The Markdown pass is separate from the timed scrape and is not a render/pixel comparison |

## Provenance rules

1. Every raw result in `data/` is a copy of the file produced by the run; it has not been
   edited. Absolute workspace paths inside it are from the machine that ran it.
2. Scripts in `scripts/` are the exact drivers used, including hard-coded workspace paths
   where applicable. They are preserved for audit, not packaged as a general benchmark
   framework.
3. The test fixture sources are in the scripts. The local HTTPS certificate files remain
   outside the repository; they are local development material, not product assets.
4. A result that was later invalidated is kept and marked **superseded** rather than
   deleted. That is why the 12-URL keepalive result appears next to the corrected HTTPS
   result.

## Caveats that apply to every set

- Local fixtures isolate a mechanism; they do not estimate a real website's speed.
- The real 40-URL corpus contains **four unique origins repeated ten times**. It is a real
  network corpus, not forty independent sites.
- The 96-page lazy profile uses a synthetic script-free fixture. It measures the lazy-V8
  path specifically, not the full engine on arbitrary pages.
- `peak_job_commit_mb` and `peak_rss_mb` are different metrics and must not be compared
  across sets.
- The real static/SSR primary set has **11 unique URLs (6 static, 5 SSR)** and excludes
  `nextjs.org` because its own 0.75-7.22 s range dominated the metric. The full 12-page
  run is archived as a sensitivity set; no run was deleted.
- Gains are not additive across phases: the render-intent, lazy-V8, body-bound and
  connection-pool sets use different corpora and different code states.
- The issue-audit DOM set is a local 96-page repetition of one fixture, not 96
  independent sites. Its wall difference is below the ±10% noise floor; it is a
  functional and regression check, not a speed claim.
