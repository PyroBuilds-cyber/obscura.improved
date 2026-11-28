# 6. Real static/SSR lazy-vs-eager A/B

**Status: completed 2026-11-28.** Same binary, same URLs, only `OBSCURA_LAZY_JS`
differs. This set measures the real-network mixed corpus, not the synthetic all-static
fixture from set 4.

## Question

Phase 1.3 showed large lazy-V8 gains on a synthetic 96-page, script-free fixture:
c1 wall -88.8%, CPU -92.0%, peak RSS -44.1%; c4 wall -74.1%, CPU -90.3%, peak RSS
-56.7%. Those pages were local, tiny and all script-free. The open question was whether
the same change helps on real static and server-rendered pages, where DNS, TLS, HTTP and
page wait time dominate.

## Build and code state

| Item | Value |
|---|---|
| Binary | `target/release/obscura.exe` |
| SHA-256 | `1ea0fc8037205e13e463e37bc3ebc970b2f7544503f770aa71dd9b479e182411` |
| Commit at run | `4426638` (tracker commit; product code unchanged from `0b3d7ee`) |
| Build | MSVC release, `obscura-cli --bins --features render`; see tracker README |
| Mode switch | `OBSCURA_LAZY_JS=1` lazy, `OBSCURA_LAZY_JS=0` eager |
| Machine | HP Victus 15, Ryzen 5 8645HS, 16 GB DDR5-5600, Windows 11 x86-64 |

The binary was not rebuilt between modes. The tracker and corpus files changed around
the run; no Rust source changed.

## Primary corpus: 11 stable real pages

The full 12-page set was tried first. `https://nextjs.org/` was then removed from the
primary set because its own `time_ms` ranged **0.75-7.22 s** across modes and rounds,
while every other page stayed below 0.9 s. That single page's variance was larger than
the effect being measured. It is not removed because of which mode won; both modes had
slow and fast runs. The full 12-page set is retained as a sensitivity run below.

The 11 pages are interleaved static/SSR, rather than all SSR followed by all static. The
first full run put five SSR pages at the front, so at c4 all four workers initialized V8
before reaching a static page; that ordering is biased against lazy. The primary order
alternates classes.

| Class | URL | Delivered bytes | `<script>` / frame / refresh | Lazy eligible |
|---|---|---:|---|---|
| static | `https://nginx.org/en/docs/` | 14,064 | 0 / 0 / 0 | yes |
| ssr | `https://news.ycombinator.com/` | 32,822 | 1 / 0 / 0 | no |
| static | `https://httpbin.org/html` | 3,741 | 0 / 0 / 0 | yes |
| ssr | `https://en.wikipedia.org/wiki/Web_scraping` | 248,369 | 5 / 0 / 0 | no |
| static | `https://httpbin.org/xml` | 522 | 0 / 0 / 0 | yes |
| ssr | `https://www.rust-lang.org/` | 18,595 | 4 / 0 / 0 | no |
| static | `https://www.rfc-editor.org/rfc/rfc9110.txt` | 502,941 | 0 / 0 / 0 | yes |
| ssr | `https://docs.rs/serde/latest/serde/` | 25,651 | 8 / 1 / 0 | no |
| static | `https://www.rfc-editor.org/rfc/rfc7231.txt` | 235,053 | 0 / 0 / 0 | yes |
| ssr | `https://react.dev/` | 252,512 | 15 / 0 / 0 | no |
| static | `https://www.ietf.org/rfc/rfc791.txt` | 94,892 | 0 / 0 / 0 | yes |

Counts are from the bytes returned to `curl` before the run. The browser-side gate uses
the same three signals (script, frame, meta refresh); `lazy_eligible=yes` means all three
were zero. Six static pages, five SSR pages, nine distinct hosts. Full definitions are in
`corpora/real-static-ssr-stable11.json`; the order is in
`corpora/real-static-ssr-stable11.txt`.

### Pages rejected before the primary run

| Candidate | Why not in the primary set |
|---|---|
| three `www.gnu.org/software/...` manuals | Obscura returned `Network error ... error sending request` after ~21 s; not a lazy/eager result |
| `https://www.w3.org/TR/html401/` and the W3C RFC HTML page | Responded with a Cloudflare "Just a moment..." challenge, not the document |
| `https://www.gnu.org/software/tar/manual/tar.html` | Empty response |
| `https://nextjs.org/` | Valid page, excluded from primary only for its 0.75-7.22 s variance; kept in the full-set sensitivity run |

## Measurement method

Command for the primary set:

```bash
cd projects/obscura
REAL_AB_CORPUS=benchmarks.tracker/corpora/real-static-ssr-stable11.json \
REAL_AB_OUT=benchmarks.tracker/data/phase-1.3-real-static-ssr-stable11-7round.json \
REAL_AB_ROUNDS=7 \
PYTHONUNBUFFERED=1 python benchmarks.tracker/scripts/real_lazy_ab.py
```

The driver:

1. Reads the ordered corpus JSON.
2. Warms one lazy and one eager run at each concurrency. Warmups are not recorded.
3. Runs 7 measured rounds at c1 and c4. In each round the lazy/eager order alternates
   by `(round + concurrency) % 2`, so neither mode is always first.
4. Invokes the same command both times:

   ```text
   obscura.exe scrape <11 urls> --concurrency <1|4> --timeout 45 --format json --quiet
   ```

5. Samples the watched process tree every 10 ms. `cpu_s` is the sum of
   `GetProcessTimes` user+kernel time over the root and descendants. `peak_rss_mb` is the
   maximum sum of `WorkingSetSize` over the tree. `wall_s` is a Python
   `time.perf_counter()` around process start and exit.
6. Records every per-URL `time_ms`, title and error from the scrape JSON.
7. Repeats a run once if it has a task error or process failure. No retry occurred in
   the primary set; all 28 measured runs had zero task errors.

`reported_ms` is the CLI's own `total_time_ms`. `wall_s` additionally includes process
startup, worker startup and shutdown, so it is larger.

### Parity method

Two separate checks:

- **Timed scrape:** for every round and concurrency, compare the set of URLs returned,
  each title and each error field between lazy and eager. This runs inside the measured
  commands. Primary set: 14 lazy/eager pairs, 154 URL comparisons, 0 mismatches.
- **Markdown digest:** after timing, run one `fetch --dump markdown --wait 0 --timeout 45`
  per URL and mode, then compare SHA-256 of the raw stdout bytes. This is the content
  parity check and is deliberately separate from the timed scrape, which returns only
  title/time/worker. Primary result: 11/11 identical. The first stable run's embedded
  parity saw one HN response of 296 B; six immediate rechecks and the dedicated
  parity pass all returned the same 9,632 B in both modes. The standalone recheck is
  `data/phase-1.3-real-static-ssr-stable11-parity.json`.

The dedicated parity command:

```bash
REAL_AB_CORPUS=benchmarks.tracker/corpora/real-static-ssr-stable11.json \
PYTHONUNBUFFERED=1 python benchmarks.tracker/scripts/real_lazy_parity.py
```

It retries a mismatched pair once after one second; the primary pass needed no retry.

## Primary result: 7 rounds, c1 and c4

Medians over 7 runs per mode/concurrency. Ranges are min-max of `wall_s`.

| Concurrency | Mode | Wall median (s) | Wall range (s) | CPU median (s) | Peak RSS median (MB) | CLI reported (ms) |
|---|---|---:|---:|---:|---:|---:|
| c1 | eager | 3.1460 | 2.9603-3.3876 | 1.2812 | 134.97 | 3,116 |
| c1 | lazy | 3.0132 | 2.9058-3.3690 | 1.1250 | 135.16 | 2,989 |
| c4 | eager | 1.2657 | 1.1338-1.4607 | 1.3594 | 247.67 | 1,241 |
| c4 | lazy | 1.3073 | 1.1541-1.4219 | 1.2969 | 254.97 | 1,285 |

### Median-to-median change

Percent is `(eager - lazy) / eager * 100`; positive means lazy is lower.

| Metric | c1 eager | c1 lazy | c1 change | c4 eager | c4 lazy | c4 change |
|---|---:|---:|---:|---:|---:|---:|
| Wall (s) | 3.1460 | 3.0132 | **+4.22%** | 1.2657 | 1.3073 | **-3.29%** |
| CPU (s) | 1.2812 | 1.1250 | **+12.19%** | 1.3594 | 1.2969 | **+4.60%** |
| Peak RSS (MB) | 134.97 | 135.16 | -0.14% | 247.67 | 254.97 | -2.95% |

Arithmetic:

```text
c1 wall: (3.1460 - 3.0132) / 3.1460 * 100 = +4.22%
c1 cpu:  (1.2812 - 1.1250) / 1.2812 * 100 = +12.19%
c1 rss:  (134.9727 - 135.1562) / 134.9727 * 100 = -0.14%
c4 wall: (1.2657 - 1.3073) / 1.2657 * 100 = -3.29%
c4 cpu:  (1.3594 - 1.2969) / 1.3594 * 100 = +4.60%
c4 rss:  (247.6680 - 254.9688) / 247.6680 * 100 = -2.95%
```

### Paired per-round deltas

Medians of the seven paired `lazy - eager` values, then the median of the per-round
percentages. Negative wall/CPU/RSS means lazy is lower. This is less sensitive to
round-to-round network drift than comparing two independent medians.

| Concurrency | Metric | Median lazy - eager | Median % of eager | Per-round values |
|---|---|---:|---:|---|
| c1 | wall (s) | -0.0546 | -1.84% | +0.3854, -0.0546, -0.4010, -0.0482, -0.1466, -0.1671, +0.1587 |
| c1 | CPU (s) | -0.1719 | -13.33% | +0.1719, +0.1406, -0.1719, -0.2031, -0.1875, -0.2500, +0.1094 |
| c1 | RSS (MB) | +0.0430 | +0.03% | +0.8867, +0.3125, +2.2383, -0.2461, -1.1328, -1.2539, +0.0430 |
| c4 | wall (s) | +0.0168 | +1.22% | +0.1540, +0.0168, -0.1494, +0.1232, +0.0853, -0.1115, -0.0816 |
| c4 | CPU (s) | -0.1094 | -7.87% | +0.0469, -0.1094, -0.2969, -0.1094, -0.2344, 0.0000, 0.0000 |
| c4 | RSS (MB) | +6.7070 | +2.73% | +0.1211, -6.2852, +7.2930, +0.8477, +6.7070, +7.8281, +16.8125 |

The paired and median-to-median directions disagree on c4 wall because the medians come
from different round orderings and the effect is small. The honest summary is **wall is
neutral in both directions**; CPU is lower in both paired medians; RSS is neutral at c1
and slightly higher for lazy at c4.

## Per-class per-task time

`time_ms` is the CLI's per-URL task duration, not whole-process wall. Each cell is the
median of 42 static or 35 SSR task samples (7 runs x 6 or 5 URLs). This removes worker
startup and shutdown from the comparison but still includes network and page wait.

| Concurrency | Class | Eager median (ms) | Lazy median (ms) | Change |
|---|---|---:|---:|---:|
| c1 | static (6 URLs, 42 samples) | 177.5 | 175.5 | +1.13% |
| c1 | SSR (5 URLs, 35 samples) | 267.0 | 236.0 | +11.61% |
| c4 | static (6 URLs, 42 samples) | 189.0 | 181.5 | +3.97% |
| c4 | SSR (5 URLs, 35 samples) | 264.0 | 263.0 | +0.38% |

The per-task static gain is smaller than in the synthetic set because these pages are
network-bound and because V8 must still be initialized when an SSR page appears later in
the same worker. The c1 SSR improvement is likely noise: the same SSR pages are eager in
both modes; no mechanism should make them faster under lazy. It is reported, not
explained away.

## Full 12-page sensitivity run (5 rounds)

This is the original set with `https://nextjs.org/` included, before the stable set was
defined. It is retained to show why the outlier matters, not as the primary claim.

| Concurrency | Metric | Eager | Lazy | Change |
|---|---|---:|---:|---:|
| c1 | wall (s) | 8.0994 | 7.7688 | +4.08% |
| c1 | CPU (s) | 5.8594 | 5.7500 | +1.87% |
| c1 | RSS (MB) | 182.55 | 182.54 | 0.00% |
| c4 | wall (s) | 5.0931 | 5.1154 | -0.44% |
| c4 | CPU (s) | 6.2188 | 6.0469 | +2.76% |
| c4 | RSS (MB) | 365.50 | 364.39 | +0.30% |

`nextjs.org` per-run `time_ms` at c1 was `[4595, 5228, 4466, 5850, 4487]` eager and
`[7220, 4812, 884, 4516, 5637]` lazy. At c4 it was `[5639, 5848, 4660, 4670, 4833]`
eager and `[4722, 4875, 4896, 5620, 750]` lazy. The 884 ms and 750 ms lazy runs move
the paired wall result by seconds; that is why the 11-page set is primary.

The full set's 5-round title/error parity was 10/10 pairs and 120/120 URL comparisons.
Its Markdown parity was 12/12. The 3-round pilot had one nextjs Markdown mismatch
(9,542 B lazy vs 9,030 B eager); four immediate re-fetches all produced 9,030 B in both
modes, and the 5-round run produced 12/12, so it is recorded as transient page variation,
not a lazy-path difference.

## Archived pilot (3 rounds)

Before the 5-round run, a 3-round run used the original 12 URLs and the same driver.
It is kept as `data/phase-1.3-real-static-ssr-pilot-3round.json` and `.log`. It produced
c1 wall 8.1725 s lazy vs 7.8384 s eager (-4.26% for lazy) and c4 wall 5.1842 s lazy vs
5.9276 s eager (+12.54%). It is **not** used for the primary claim because it had only
three rounds, the 12-page order bias, and the nextjs parity incident.

## What the result means

- **Lazy V8 is a CPU optimization on this mixed real corpus.** c1 CPU is 12.2% lower
  (paired median 13.3% lower); c4 CPU is 4.6% lower (paired 7.9% lower).
- **Wall time is neutral.** c1's median-to-median +4.2% and c4's -3.3% are within the
  spread of public-network runs; the paired medians are -1.8% and +1.2%. Do not quote a
  real-corpus wall speedup from this set.
- **Peak RSS does not improve on a mixed static/SSR corpus.** The SSR pages still require
  V8, so a worker's peak includes V8 even when its static pages are lazy. The 44-57% RSS
  reduction in set 4 is specific to a corpus that never needs V8.
- **Parity is intact.** 11/11 Markdown digests and 154/154 timed title/error comparisons
  match, with zero measured task errors. The one HN 296 B response was a transient
  rate-limit page, not reproducible in six immediate fetches or the dedicated parity
  pass.
- **The feature remains useful for script-free workloads.** The synthetic all-static
  result is the right evidence for that case; this run shows it does not transfer into
  a large mixed-corpus wall/RSS win.

## Limitations

- Public network only; DNS, CDN, TLS and server load are uncontrolled. Seven rounds at
  c1/c4 are enough to show the direction is small, not enough for a confidence interval.
- Nextjs is excluded from the primary set because its 0.75-7.22 s range dominates the
  metric. The full set is reported separately; no run was deleted.
- The 11-page corpus has only six static pages. Static per-task medians use 42 samples,
  but the pages are not independent of host/network conditions.
- Process-tree CPU can miss a child that exits between 10 ms samples; RSS is a sampled
  peak, not an allocation total. Both limitations apply equally to both modes.
- The timed scrape checks title/error only. Byte-level content parity is the separate
  `fetch --dump markdown` pass, which is not part of the timed wall measurement.
- Cache state is not flushed between rounds. Warmups are run once per mode/concurrency;
  the same binary and corpus are used throughout.
- No HTTP/2, proxy or browser-cache normalization was attempted. These are real pages,
  not a controlled origin.

## Reproduce

```bash
cd projects/obscura
python benchmarks.tracker/scripts/real_lazy_ab.py   # default full 12-page set
REAL_AB_CORPUS=benchmarks.tracker/corpora/real-static-ssr-stable11.json \
REAL_AB_OUT=benchmarks.tracker/data/phase-1.3-real-static-ssr-stable11-7round.json \
REAL_AB_ROUNDS=7 \
python benchmarks.tracker/scripts/real_lazy_ab.py
REAL_AB_CORPUS=benchmarks.tracker/corpora/real-static-ssr-stable11.json \
python benchmarks.tracker/scripts/real_lazy_parity.py
```

## Raw evidence

| File | Contents |
|---|---|
| `data/phase-1.3-real-static-ssr-stable11-7round.json` | Primary 11-page run: 28 measured runs, per-URL rows, summary, paired deltas, embedded parity |
| `data/phase-1.3-real-static-ssr-stable11-7round.log` | Stdout of the primary run |
| `data/phase-1.3-real-static-ssr-stable11-parity.json` | Dedicated 11/11 Markdown parity recheck |
| `data/phase-1.3-real-static-ssr-stable11-parity.log` | Stdout of the parity recheck |
| `data/phase-1.3-real-static-ssr.json` | Full 12-page, 5-round sensitivity run |
| `data/phase-1.3-real-static-ssr-all12-5round.log` | Stdout of the full 12-page run |
| `data/phase-1.3-real-static-ssr-pilot-3round.json` | Archived 3-round pilot |
| `data/phase-1.3-real-static-ssr-pilot-3round.log` | Stdout of the pilot |
| `scripts/real_lazy_ab.py` | Exact A/B driver, including process-tree sampling and parity checks |
| `scripts/real_lazy_parity.py` | Exact dedicated Markdown parity checker |
| `corpora/real-static-ssr-stable11.json` / `.txt` | Primary corpus and order |
| `corpora/real-static-ssr.json` / `.txt` | Full 12-page corpus and order |
