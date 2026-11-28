# Obscura Performance Improvement Dossier

**Status:** research dossier. No source code was changed by this dossier itself; landed implementation changes are tracked in `../improvements.map-doc/15-implementation-blueprint.md`.

**Fork:** `PyroBuilds-cyber/obscura.improved`
**Baseline commit:** `58e14c2` (`main`)
**Date:** 2026-11-27
**Scope:** throughput of `scrape`/headless navigation, CDP latency and concurrency, rendering/capture cost, memory, and release-build quality.

This is not a generic browser checklist. Every finding is tied to a concrete code path in this
repository, and every non-obvious performance claim has an external source in
[references.md](references.md). Numbers labelled **expected** are hypotheses to validate, not
measurements.

---

## The short answer

The fork is already unusually sophisticated for a headless browser: it has a V8 startup snapshot,
process-wide classic-script bytecode caching, retained styles and retained prepared render state,
a resource cache, bounded image caches, CDP backpressure, and a multi-process `serve` mode. The
remaining wins are mostly about **amortizing work that is currently repeated**, **removing
translation layers from hot loops**, and **not doing full-frame work for small changes**.

If only three things are attempted first:

1. **Reuse `obscura-worker` processes instead of spawning one per URL** in parallel scrape.
2. **Re-measure V8 heap flags and the release build**: `--optimize-for-size` likely caps the
   effective semi-space near 1 MiB (verify precedence), and `release-dist` uses `opt-level = "s"`.
3. **Stop paying full-viewport paint + slow PNG encode for every screencast frame**; reuse the
   pixmap, support damage rectangles, and use the fast PNG/JPEG path already present in the CDP
   screenshot code.

These are independent, measurable, and low-to-medium risk.

---

## Opportunity board

Impact and effort are relative to this codebase; confidence is the strength of the evidence today.

| # | Opportunity | Primary location | Expected impact | Effort | Risk | Confidence |
|---|-------------|------------------|-----------------|--------|------|------------|
| 1 | Persistent worker pool for parallel scrape | `crates/obscura-cli/src/main.rs` `run_parallel_scrape` | High on many-page crawls: removes one process + V8/font startup per URL | S–M | Low | High |
| 2 | V8 heap flags / semi-space experiment | `crates/obscura-cli/src/main.rs:364` | 5–20% throughput on allocation-heavy pages, at a memory cost | S | Low | High |
| 3 | Release build: `opt-level=3`, PGO, BOLT, allocator | `Cargo.toml:69`, `.github/workflows/release.yml` | 5–20% CPU reduction across the board; workload-dependent | M | Low–Med | High |
| 4 | Fast screencast encode + pixmap reuse | `crates/obscura-cdp/src/domains/page.rs:700`, `crates/obscura-render/src/paint.rs:3783` | Large reduction in per-frame CPU / bytes; more sustainable FPS | S–M | Low | High |
| 5 | Ordered streaming of external scripts | `crates/obscura-browser/src/page.rs:2736` | Lower DCL/load on script-heavy pages; avoids discarding all fetched scripts on timeout | M | Med | High |
| 6 | Typed/opcode DOM bridge + class/id caches | `crates/obscura-js/src/ops.rs:2737`, `crates/obscura-dom/src/tree.rs:171` | Medium–high on JS-heavy pages; removes string allocation and repeated splits | L | Med | Medium |
| 7 | Retain Taffy tree and `TextEngine`; dense `NodeId` maps | `crates/obscura-render/src/dom.rs:319`, `:5375` | Medium–high for animations/re-layout; layout cache reuse is large in Taffy's own guidance | L | High | Medium |
| 8 | Module-script code cache | `crates/obscura-js/src/runtime.rs:62`, `module_loader.rs` | Medium on module-heavy sites; classic scripts already have this | M | Med | Medium |
| 9 | HTTP/2 A/B + DNS TTL cache | root `Cargo.toml` reqwest features; `crates/obscura-net/src/client.rs:642` | Uncertain: faster subresource fan-out, slower large transfers; DNS savings per connect | S | Low | Medium |
| 10 | Damage rectangles / retained display list | `crates/obscura-render/src/paint.rs` | Long-term large win for screencast/animation; highest complexity | XL | High | Medium |
| 11 | Global allocator + memory tuning outside `serve` | `crates/obscura-cdp/src/server.rs` (serve only) | 3–14% in comparable Rust workloads; lower peak RSS | S–M | Low | Medium |
| 12 | Script/settle warmup policy | `crates/obscura-browser/src/page.rs:4022`, `:4048` | Removes up to ~2 s worst-case from render-mode navigation; page-dependent | S | Low | High |
| 13 | Fast image resize in render | `crates/obscura-render/src/paint.rs:4075`, `:8557` | Medium on image/DPR-heavy captures; `fast_image_resize` is already a dependency | S | Low | High |
| 14 | Per-target parallelism inside one CDP connection | `crates/obscura-cdp/src/dispatch.rs:157` | Higher single-client multi-page concurrency; multi-connection already scales | L | High | Medium |

---

## What is already good (do not “fix” it)

- **Startup snapshot** is embedded and reused (`crates/obscura-js/src/runtime.rs`). The snapshot is
  not a bottleneck to replace; isolate count is.
- **Classic-script code cache** is process-wide, source-keyed, origin-partitioned, FIFO-bounded to
  32 MiB / 64 entries (`runtime.rs:62–98`). This is real V8 bytecode reuse.
- **Retained styles and prepared render** are already used by screenshots. The problem is not lack
  of retention; it is what is rebuilt inside each retained pass and what is repainted.
- **Image cache** is bounded (8 MiB / 64 entries) and has a synchronous-miss path.
- **CDP screencast has backpressure** (`maxFramesInFlight`, acks) and generation-based idle
  suppression. It does not rasterize while idle.
- **`serve` has glibc arena tuning** and `malloc_trim` (`crates/obscura-cdp/src/server.rs:808–839`).
- **CDP parallelism across connections** is real: the lock is per connection, with a code comment
  claiming ~2× at concurrency 2 and ~3× at 4. The gap is within one connection.

---

## Documents

### Findings

- [01 — Runtime, isolates, and process lifecycle](findings/01-runtime-and-process.md)
- [02 — JavaScript ↔ DOM bridge](findings/02-js-dom-bridge.md)
- [03 — Network stack](findings/03-network.md)
- [04 — Page load and script pipeline](findings/04-page-loading.md)
- [05 — Layout, style, and text](findings/05-render-layout-text.md)
- [06 — Raster, screenshots, and screencast](findings/06-raster-capture.md)
- [07 — CDP and concurrency](findings/07-cdp-concurrency.md)
- [08 — DOM hot paths, memory, and allocator](findings/08-memory-dom-hotpaths.md)
- [09 — Build and toolchain](findings/09-build-toolchain.md)
- [10 — Considered and rejected](findings/10-considered-rejected.md)

### Experiments

- [01 — Worker pool](experiments/01-worker-pool.md)
- [02 — V8 flags and code cache](experiments/02-v8-flags-code-cache.md)
- [03 — HTTP/2 and DNS](experiments/03-http2-dns.md)
- [04 — PGO, BOLT, opt-level, allocator](experiments/04-build-pgo-allocator.md)
- [05 — Taffy retention and dense layout maps](experiments/05-taffy-domlayout.md)
- [06 — Screencast and PNG fast path](experiments/06-screencast-png.md)
- [07 — Ordered script streaming](experiments/07-script-streaming.md)
- [08 — DOM bridge and selector caches](experiments/08-dom-bridge-selectors.md)

### Process

- [Methodology and measurement protocol](methodology.md)
- [Prioritized roadmap](roadmap.md)
- [References](references.md)

---

## How to read an impact claim

Each finding uses three labels:

- **Code-confirmed** — the behavior is visible in the cited lines.
- **Externally supported** — a source shows the mechanism or a comparable measured effect.
- **Hypothesis** — plausible for Obscura, but must be measured on this workload.

The expected percentages are deliberately ranges and are **not additive**. A 20% network win and a
20% render win do not produce a 40% page win; they overlap and depend on the page mix. The roadmap
requires a fresh baseline and an A/B for every accepted change.

---

## What was not done

- No source files were modified.
- No commit, branch, push, or release was created.
- No benchmark was run against the current binary for this document. The experiment files contain
  the exact protocol and commands to produce the missing numbers.
- Visual output was not inspected; every rendering change requires pixel-diff/parity checks before
  it is accepted.

The next step is to run Phase 0 of [roadmap.md](roadmap.md) and replace every “expected” with a
measured number on the same machine and corpus.
