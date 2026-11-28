# Obscura Implementation Map & Resource Manual

> **Status:** source-derived map of the Obscura workspace at the 2026-11-27 working tree.
> **Purpose:** explain how every subsystem fits together, what it costs in CPU, RAM, storage, network and wall time, and where a 4× improvement is physically plausible.
> **Scope:** implementation documentation only. No source changes or optimizations are part of this deliverable; it records the tree at the stated commit plus the uncommitted work then present.

---

## What this document set is

This is not a user manual and it is not a replacement for the existing `docs/` guides. It is an **implementation map**: the call chains, ownership boundaries, data structures, buffers, caches, limits and measured baselines that determine Obscura's resource behaviour.

It was produced by reading the workspace source, `Cargo.toml` manifests, existing architecture notes and test/benchmark artefacts, plus the measurements recorded during the preceding optimization work. Where a statement is inferred rather than directly observed, it is marked **Inference**.

The target is ambitious: **X4+ improvement in CPU, RAM, storage, network size/speed and compute execution speed**. A 4× improvement is not one switch. It is a portfolio of changes across:

1. eliminating repeated work (per-navigation V8 construction, re-parsing, re-layout),
2. reducing bytes moved and retained (response bodies, images, fonts, CSS, serialized CDP),
3. raising parallelism only where the bottleneck is genuinely parallel,
4. cutting fixed overheads (process start, binary size, allocator arenas, stack reservations),
5. making the common path lazy so unused rendering and resource work is never paid for.

The resource map and lever analysis are in [14-resource-map.md](14-resource-map.md) and [15-x4-optimization-levers.md](15-x4-optimization-levers.md). The rest of the set exists so those two documents can be trusted and acted on.

---

## Reading paths

**New contributor / reviewer**
1. [01-system-context.md](01-system-context.md)
2. [02-workspace-and-crates.md](02-workspace-and-crates.md)
3. [03-process-thread-isolate-model.md](03-process-thread-isolate-model.md)
4. [05-navigation-lifecycle.md](05-navigation-lifecycle.md)
5. [13-end-to-end-flows.md](13-end-to-end-flows.md)

**Performance work**
1. [14-resource-map.md](14-resource-map.md)
2. [15-x4-optimization-levers.md](15-x4-optimization-levers.md)
3. [07-javascript-runtime.md](07-javascript-runtime.md), [09-rendering-layout-paint.md](09-rendering-layout-paint.md), [08-network-stack.md](08-network-stack.md)
4. [16-testing-benchmarking.md](16-testing-benchmarking.md)

**Debugging a specific surface**
- CLI: [04-cli-and-entrypoints.md](04-cli-and-entrypoints.md)
- CDP/Playwright/Puppeteer: [10-cdp-server.md](10-cdp-server.md)
- MCP: [11-mcp-server.md](11-mcp-server.md)
- DOM/selectors: [06-dom-and-html.md](06-dom-and-html.md)
- Storage/cookies: [12-storage-and-state.md](12-storage-and-state.md)
- Build/test: [16-testing-benchmarking.md](16-testing-benchmarking.md)

---

## Document map

| # | Document | What it answers |
|---|----------|-----------------|
| 00 | **README.md** (this file) | Scope, reading order, quick facts |
| 01 | [01-system-context.md](01-system-context.md) | What the product is, surfaces, trust boundaries, deployment modes |
| 02 | [02-workspace-and-crates.md](02-workspace-and-crates.md) | Every crate, dependency edge, feature flag, binary target |
| 03 | [03-process-thread-isolate-model.md](03-process-thread-isolate-model.md) | Processes, OS threads, Tokio runtimes, `LocalSet`, V8 isolates, stack reservations |
| 04 | [04-cli-and-entrypoints.md](04-cli-and-entrypoints.md) | `serve`, `fetch`, `scrape`, `mcp`; flags; fetch/scrape pipelines; worker protocol |
| 05 | [05-navigation-lifecycle.md](05-navigation-lifecycle.md) | End-to-end navigation: fetch, decode, parse, styles, scripts, frames, settle, history |
| 06 | [06-dom-and-html.md](06-dom-and-html.md) | HTML parser, arena DOM, shadow DOM, forms, selectors, serialization |
| 07 | [07-javascript-runtime.md](07-javascript-runtime.md) | V8 isolate lifecycle, snapshot, realms, 54 ops, event loop, modules, watchdogs, heap |
| 08 | [08-network-stack.md](08-network-stack.md) | reqwest/wreq, SSRF resolver, headers, cookies, cache, compression, interception, robots |
| 09 | [09-rendering-layout-paint.md](09-rendering-layout-paint.md) | CSS cascade, style invalidation, layout, text shaping, paint, screenshots, PDFs |
| 10 | [10-cdp-server.md](10-cdp-server.md) | WebSocket server, connection threading, dispatch, domains, events, screencast, security |
| 11 | [11-mcp-server.md](11-mcp-server.md) | JSON-RPC MCP over stdio and HTTP/SSE, 38 tools, tab state |
| 12 | [12-storage-and-state.md](12-storage-and-state.md) | Cookies, localStorage, sessionStorage, IndexedDB, profiles, response-body and resource caches |
| 13 | [13-end-to-end-flows.md](13-end-to-end-flows.md) | Sequence diagrams for fetch, scrape, CDP, MCP, screenshot, PDF, interception |
| 14 | [14-resource-map.md](14-resource-map.md) | Measured baselines and a CPU/RAM/storage/network budget |
| 15 | [15-x4-optimization-levers.md](15-x4-optimization-levers.md) | Ranked 4× levers, expected ceilings, risks and validation plan |
| 16 | [16-testing-benchmarking.md](16-testing-benchmarking.md) | Test inventory, build commands, benchmark harness and baseline reproduction |
| 17 | [17-file-and-symbol-index.md](17-file-and-symbol-index.md) | Complete file tree and key symbol/location index |
| 18 | [18-appendices-env-limits-glossary.md](18-appendices-env-limits-glossary.md) | Environment variables, hard limits, error families, glossary |

---

## Quick facts

| Fact | Value |
|------|-------|
| Workspace members | 10 + `crates/test-support` helper |
| Rust source files | 197 |
| Rust lines | 205,143 |
| Largest modules | `obscura-js/runtime.rs` 29,986; `obscura-render/dom.rs` 22,854; `obscura-render/paint.rs` 21,091; `obscura-browser/page.rs` 12,703 |
| JavaScript bootstrap | 20,674 lines (`bootstrap.js`) + 790 (`indexed_db.js`) |
| `#[test]` / `#[tokio::test]` functions | 2,127 across the workspace |
| CLI binaries | `obscura` (~95 MB release), `obscura-worker` (~80 MB release) |
| V8 model | One isolate per page; child frames are additional realms in the same isolate |
| Tokio model | Current-thread runtime + `LocalSet` per V8-owning thread; V8 is `!Send` |
| CDP concurrency | One OS thread + current-thread runtime per live connection; default max 128 per worker |
| Reserved native stacks | 512 MiB per CLI thread and per CDP connection thread (virtual reservation, committed on demand) |
| Default navigation ceiling | 30 s (`OBSCURA_NAV_TIMEOUT_MS`) |
| Default JS-redirect chain | 10 documents (`OBSCURA_NAV_CHAIN_LIMIT`) |
| Scrape worker recycling | 64 pages per worker process, then terminate |
| Render pipeline | DOM → cascade → `LayoutNode` → Taffy layout → text shaping → display list → TinySkia raster |
| Measured local scrape gain (prior work) | 140 URLs, c2: 1.905 s → 0.792 s wall (2.4×), CPU 3.703 s → 1.188 s |
| Measured real-site gain (prior work) | 40 URLs, c4: 5.186 s → 4.910 s (−5.3%), CPU −23% |

The line and test counts are snapshot values generated from the working tree; they include unit-test modules and will drift.

---

## Baseline and honesty notes

- The prior optimization work is **uncommitted** in the working tree. This map describes that tree, including: parallel initial `ScrapePool` startup, the shared SSRF-aware DNS resolver, pooled scrape workers, fresh `BrowserContext`/`Page` per URL, fast resize and screencast PNG paths.
- The measured wall-clock improvement is **not yet 4×** except on the local 140-URL corpus (2.4× wall, 3.1× CPU). The real-site corpus is latency-bound and moved much less. The lever analysis therefore distinguishes **achievable 4× on controllable dimensions** from **bounded by remote servers**.
- No broad test suite was run while writing this documentation. Previous focused checks are reported in [16-testing-benchmarking.md](16-testing-benchmarking.md). Compilation of all 205k lines, every test and every browser path was **not** re-validated for this map.
- Line numbers in [17-file-and-symbol-index.md](17-file-and-symbol-index.md) are anchors for this snapshot, not stable API references. Prefer symbol names and file paths when navigating after edits.

---

## Source-of-truth hierarchy

When this map and another document disagree:

1. **Source code** wins.
2. `Cargo.toml` wins for features and dependency edges.
3. This map records the snapshot's observed behaviour and call chains.
4. `docs/` explains intended user-facing behaviour, but some pages predate recent fixes.

Where an existing doc and the source diverge, the divergence is called out in the relevant subsystem document.
