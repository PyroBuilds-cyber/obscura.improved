# Methodology and Measurement Protocol

## 1. Why this document exists

Performance work on a browser is easy to get wrong: a change can improve a microbenchmark while
making real pages slower, or improve a local fixture while regressing a different page class. This
protocol exists so every recommendation in this folder can be accepted or rejected with evidence.

The rule is simple:

> No performance claim is accepted without a before/after measurement on the same machine, corpus,
> build flags, and readiness condition — and a correctness gate.

## 2. Evidence levels

Each finding states its strongest evidence:

| Level | Meaning | Example |
|-------|---------|---------|
| Code-confirmed | The behavior is directly visible in this repository | `op_dom` takes three `String`s (`ops.rs:2737`) |
| Externally supported | A source documents the mechanism or a comparable measured result | V8 code caching reduces parse/compile time |
| Hypothesis | Plausible for Obscura, but not yet measured here | A worker pool will improve crawl throughput by X% |

External results are never copied as Obscura results. They only justify running an experiment.

## 3. Baseline first

Record all of the following before touching code:

- Git commit (`git rev-parse HEAD`) and branch.
- `rustc -Vv`, `cargo -V`, target triple, OS/kernel, CPU model, core count, RAM.
- Build command and profile (`release` vs `release-dist`, features, `RUSTFLAGS`).
- Whether the binary is stripped, PGO/BOLT-instrumented, or uses a non-default allocator.
- V8 flags actually passed (`DEFAULT_V8_FLAGS` plus user flags).
- Environment variables that affect behavior, especially:
  `OBSCURA_SCRIPT_DEADLINE_MS`, `OBSCURA_RENDER_RESOURCE_WARMUP_MS`,
  `OBSCURA_RENDER_RESOURCE_POST_SCRIPT_WARMUP_MS`,
  `OBSCURA_RENDER_RESOURCE_SETTLE_WARMUP_MS`, `OBSCURA_FETCH_TIMEOUT_MS`,
  `OBSCURA_ALLOW_PRIVATE_NETWORK`, proxy settings.
- Whether the run is cold or warm (OS page cache, DNS cache, HTTP connection pool, V8 code cache).

Run each configuration at least 10 times with 2 warmups, interleaved A/B/A/B, not all A then all B.
Report median, p95, min/max, and the raw samples. A change is interesting only when the medians
separate and the distributions do not overlap.

Suggested tool:

```bash
hyperfine --warmup 2 --runs 10 --export-json results.json \
  './target/release/obscura ...'
```

For page-level work, run the same fixture server on loopback. Do not mix WAN variance into a
layout/paint experiment.

## 4. Corpus

A single “real website” is not a benchmark. Use a matrix that isolates the cost being studied:

| Fixture | What it stresses | Suggested content |
|---------|------------------|-------------------|
| `static-small` | startup, parse, basic layout | 5–20 KB HTML, a few styles, one image |
| `static-large` | parse, DOM construction, layout | 1–5 MB HTML, 5k–50k nodes |
| `js-classic-heavy` | classic script fetch/compile/execute | 20–100 external scripts, 1–5 MB total |
| `js-module-heavy` | ES module graph, module cache | 100–500 modules, dynamic imports |
| `framework-app` | DOM ops, mutation, style invalidation | React/Vue/Svelte production build |
| `image-heavy` | network fan-out, decode, raster | 50–200 images, mixed formats/sizes |
| `css-layout-heavy` | selector matching, flex/grid, text | large stylesheet, nested layout, web fonts |
| `animation` | per-frame layout/paint, screencast | CSS/WAAPI animation over 5–10 s |
| `crawl-50` | process/isolate lifecycle | 50 small pages, same origin, distinct URLs |
| `screenshot-dpr` | capture scaling and encoding | 1280×720 and 2560×1440 output |

For network experiments, add two WAN cases: one same-origin many-subresource page and one
cross-origin CDN page. Keep a localhost control so network effects are separable.

## 5. Metrics

Measure per page and in aggregate:

### Throughput / latency
- Navigation wall time to `domcontentloaded`, `load`, and `networkidle` separately.
- `scrape` pages/second and total wall time.
- CDP command latency p50/p95 (especially `Page.navigate`, `Runtime.evaluate`,
  `Page.captureScreenshot`).
- Screencast delivered frames/second and dropped/coalesced frames.

### CPU
- User + system CPU time per page (`/usr/bin/time -v`, `perf stat`, or process accounting).
- CPU profile (`perf record -g`, `samply`, or `pprof`) for the changed path.
- V8 GC count and pause time (heap statistics or a tracing build; do not rely on wall time alone).

### Memory
- Peak RSS and resident set after N pages (not just one).
- V8 heap used/physical, external memory, and number of isolates.
- For screencast, peak RSS while 10 s of animation is captured.

### Rendering
- Layout time per pass, paint time per frame, encode time per image.
- Output bytes and encode format/quality.
- Pixel parity: exact or bounded-diff against the reference for a fixed corpus.

### Network
- Connect time, TLS time, TTFB, total per resource.
- Number of connections, DNS lookups per page, bytes transferred.
- Cache hit/miss counters where available.

Instrumentation should be feature-gated or behind an env var; do not leave hot-path counters in
release builds.

## 6. Correctness gates

A performance change is not accepted unless all of these pass:

1. `cargo nextest run --release --features render --no-fail-fast`
   (the repository's release test gate; see `docs/Testing-and-debugging.md`).
2. Focused tests for the changed subsystem, including edge cases named in the finding.
3. Render parity: screenshot corpus at 1× and 2× DPR, diff against baseline; no unintended pixel
   changes. For intentional encode/quality changes, document the allowed delta.
4. CDP contract checks for the affected domains (ordering, events, backpressure, error codes).
5. Security invariants: SSRF checks, origin partitioning, cookie partitioning, and no
   cross-document state leakage.
6. Memory bound: no unbounded cache; verify eviction under a synthetic large page.

Performance tests are not a substitute for these. Do not weaken assertions to make a benchmark
pass.

## 7. Common traps

- **Comparing different readiness points.** A change that returns earlier from `load` can look
  faster while producing an incomplete page. Measure the content/DOM/screenshot state too.
- **Warm caches.** Reusing the same URL/process can hit V8 bytecode, DNS, connection, and image
  caches. Measure cold and warm separately.
- **Process startup in the wrong place.** If the benchmark starts a new process per iteration, a
  pool looks better for the wrong reason. Separate process startup from per-page work.
- **Single-run noise.** Browser work is bursty; use interleaved runs and medians.
- **Microbenchmark myopia.** A faster DOM op does not matter if the page spends 80% of its time
  waiting on the network. Profile first.
- **Memory-for-speed trades.** A larger semi-space or pixmap cache may improve speed but raise peak
  RSS. Report both.
- **Portability.** `target-cpu`/AVX2 and PGO/BOLT builds can be non-portable or platform-specific.
  Ship variants or gate them explicitly.

## 8. Reproduction template

For each experiment, record:

```text
commit:
build:
command:
environment:
fixture/corpus:
readiness:
runs:
median / p95 / min / max:
CPU user/system:
peak RSS:
correctness gates:
verdict:
```

Store raw JSON/CSV next to the experiment note, not just a summary. If a result cannot be
reproduced from the note, it is not evidence.
