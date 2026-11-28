# 14. Resource Map

This document turns the architecture into a resource budget. It separates **measured facts**, **static facts from source**, and **inferences that need profiling**.

---

## 14.1 Measurement baseline (prior optimization work)

All numbers below were recorded during the preceding optimization session on the same machine, interleaved A/B where noted. They are **whole-command wall time and process CPU**, not phase-level profiles.

### Local corpus, 140 URLs, concurrency 2

| Metric | Before | After | Change |
|--------|-------:|------:|-------:|
| Wall time | 1.905 s | 0.792 s | **2.4× faster** |
| CPU time | 3.703 s | 1.188 s | **3.1× less** |

This corpus is local/static, so network latency is minimal and fixed overhead dominates. It is the best evidence that process/worker/pool changes can produce multi-x gains.

### Real-site corpus, 12 URLs

| Concurrency | Before | After | Paired median | Wins | CPU |
|------------:|-------:|------:|--------------:|-----:|----:|
| 2 | 3.434 s | 3.337 s | −176 ms | 8/10 | −18.6% |
| 4 | 1.949 s | 1.991 s | −2 ms | 5/10 | −20% |

At c2 the improvement is real but modest; at c4 wall time is at parity while CPU drops ~20%. This is the signature of a **latency-bound** workload: remote RTT/bandwidth dominates, so local CPU savings do not translate 1:1 into wall time.

### Real-site corpus, 40 URLs, concurrency 4

| Metric | Before | After | Change |
|--------|-------:|------:|-------:|
| Wall time | 5.186 s | 4.910 s | −5.3% (5/5 paired) |
| CPU | — | — | −23% |

Larger corpus amortizes startup; wall gain is still single-digit because the network is the constraint. CPU is a leading indicator for capacity (more URLs per core), even when wall time barely moves.

### DNS cache A/B

| Variant | Wall | Paired median | Cache wins |
|---------|-----:|--------------:|-----------:|
| Positive DNS cache | 1.613 s | −1 ms (0.06%) | 6/10 |
| No cache | 1.606 s | — | — |

The cache was removed: no measurable benefit, added state. This is a useful guard against speculative caching.

### What changed in that work

1. Parallel initial `ScrapePool` worker startup (`std::thread::scope`) — removes serial process-start latency.
2. Shared SSRF-aware `resolve_host` resolver — avoids duplicate resolution/policy work.
3. Pooled scrape workers + fresh context/page per URL — isolation without per-URL process spawn.
4. Fast resize and fast screencast PNG paths.
5. Worker isolation/render parity fixes.

**What was not changed:** V8 isolate construction per navigation, eager stylesheet/render-resource fetching, response-body retention, binary size, stack reservations, CDP serialization.

---

## 14.2 CPU budget

No sampling profile is stored in the repository. The following is an **inference** based on call structure; it must be validated with `perf`/ETW/Instruments before acting.

| Phase | Relative cost (static HTML) | Relative cost (JS SPA) | Notes |
|-------|----------------------------:|-----------------------:|-------|
| Process/worker startup | High for scrape | Medium | Binary mapping, V8 platform init |
| Context + HTTP client creation | Medium | Medium | Per scrape URL |
| DNS/TCP/TLS | Low local, high remote | Same | Network |
| Body copy/retention | Medium | Medium | Multiple copies |
| Charset decode | Low–medium | Low–medium | Body-size dependent |
| HTML parse | High | High | html5ever + allocations |
| V8 isolate/context restore | **High** | **High** | Per navigation |
| Bootstrap/page init | Medium | Medium | 20k-line bootstrap, snapshot |
| Stylesheet fetch/parse | High if render | High | Eager during navigation |
| Script execution | Low | **Dominant** | Page-dependent |
| Layout/paint | 0 unless capture | High if capture | Synchronous |
| Event loop/settle | Low | Medium–high | Timers/rAF |
| Serialization/output | Medium | Medium | HTML dump copies |
| Protocol JSON/CDP | 0 for CLI | 0 | Medium for CDP/MCP |

### Fixed vs variable

- **Fixed per navigation:** isolate/context restore, page init, lifecycle bookkeeping.
- **Fixed per scrape URL:** process/context/client creation (unless reused).
- **Variable:** page bytes, node count, script work, resources, capture size.

A 4× CPU target must first remove fixed work for workloads that don't need it. Optimizing html5ever by 10% will not move a page that spends 60% in V8 init/layout.

### CPU capacity model

For scrape with C workers on N cores:

```text
throughput ≈ C / (CPU_per_url / N)   when CPU-bound
throughput ≈ C / RTT_per_url         when network-bound
```

The measured real-site results show the second regime at c4. Increasing concurrency helps until remote rate limits/bandwidth, not until CPU saturation. CPU reductions increase **capacity** (more URLs per machine) even when single-run wall time is flat.

---

## 14.3 RAM budget

### Process-level

| Component | Size | Nature |
|-----------|-----:|--------|
| `obscura` binary mapping | ~95 MB | File-backed, shared pages |
| `obscura-worker` mapping | ~80 MB | File-backed |
| `obscura-main` stack reserve | 512 MiB | Virtual, demand-paged |
| CDP connection stack reserve | 512 MiB each | Virtual, demand-paged |
| V8 platform/isolate baseline | several MB per isolate | Native |
| Tokio/runtime/allocator | MBs | Native |

The README claims ~30 MB typical memory vs 200+ MB for Chromium. That is workload-dependent and refers to resident memory, not virtual size. A fully loaded CDP server with many connections reserves far more address space than 30 MB.

### Per page/document

| Component | Approximate | Driver |
|-----------|------------:|--------|
| V8 isolate/context | MBs | V8 baseline + page heap |
| DOM arena | 100s KB–10s MB | nodes/attributes/text |
| Decoded HTML string | body size × 1–2 | UTF-8/UTF-16 |
| Raw response body | body size | retained for CDP |
| Network events | KBs–MBs | request count |
| Response bodies | capped | env entries/bytes |
| Render styles/layout | 100s KB–10s MB | node count |
| Prepared pixmap | W×H×4 | capture size |
| Image/font caches | up to 64 MB each | assets |
| JS heap | page-dependent | V8 |

### Multipliers to watch

1. **Body copies:** network buffer + decode string + DOM text + serialization.
2. **Per-navigation isolate:** old runtime freed, new allocated; peak can briefly hold both.
3. **Frames:** each realm adds a V8 context and DOM; capped at 64 pending.
4. **Caches:** 64 MB resource + 64 MB fonts + 8 MB raster + 8 MB CSS + response bodies.
5. **Connections:** each reserves 512 MiB virtual and holds its own pages/isolates.
6. **Scrape:** C processes each with binary mappings + V8 baseline; RSS is roughly additive.

### RAM target

A 4× reduction is plausible for **plain HTML extraction** by:

- not creating V8 when no scripts are needed (or reusing a reset context),
- not fetching/parsing CSS or render resources,
- not retaining raw response bodies,
- streaming output.

It is much harder for **JS-heavy rendering**, where V8 and layout dominate. The honest goal is workload-specific: 4× on extraction, 1.5–2.5× on full rendering.

---

## 14.4 Storage budget

| Artifact | Size | Notes |
|----------|-----:|-------|
| `obscura` release binary | ~95 MB | Symbols included |
| `obscura-worker` release binary | ~80 MB | Symbols included |
| Docker image | ~57 MB compressed | Distroless, separate build |
| `Cargo.lock` | ~490 packages | Dependency surface |
| Profile cookies | KBs–MBs | JSON |
| localStorage | ≤32 MiB total | 5 MiB/origin |
| Screenshot PNG | 0.1–5 MB typical | 16M px cap |
| PDF | ≤64 MB | raster pages |
| No disk HTTP cache | — | memory only |
| No IndexedDB on disk | — | in-memory |

### Binary-size levers

- `release-dist`: `opt-level = "s"`, fat LTO, `codegen-units = 1`, `strip = "symbols"`.
- Feature-gate `render`/`stealth` for deployments that don't need them.
- Remove unused dependencies/features (image codecs, fonts, vendored engines are large).
- Avoid monomorphization bloat in generic DOM/render code.
- Split the worker binary from the full CLI if the worker doesn't need render/PDF.

A 4× binary reduction (95 MB → ~24 MB) is credible with LTO+strip+feature trimming; the Docker image suggests the code itself can fit in tens of MB compressed.

---

## 14.5 Network budget

| Component | Bytes | Notes |
|-----------|------:|-------|
| Request headers | ~0.8–2 KB | Chrome-like UA/Sec-CH/Accept/cookies |
| HTML | page-dependent | compressed by server |
| CSS | 10s–100s KB | fetched eagerly during nav |
| JS | 100s KB–MBs | |
| Images | largest | format negotiated |
| Fonts | 10s–100s KB each | fetched for render |
| robots.txt | ≤500 KiB | per origin when enabled |
| CDP screenshots | base64 ×4/3 | JSON |
| WebSocket frames | uncompressed | no permessage-deflate |

### Measured network behaviour

- Identical subresources/module scripts coalesce into one in-flight request.
- Redirects up to 20 are followed; each is a new request.
- Fresh scrape contexts do not share connection pools or caches across URLs.
- DNS caching was tested and removed (no benefit).

### Network target

- **Bytes:** 4× is possible on crawls by caching shared assets across URLs and not fetching render-only assets for extraction. It is not possible for a single page whose HTML is already compressed and whose images the caller needs.
- **Wall time:** 4× on repeated crawls via connection reuse/cache; not on first-visit RTT.

---

## 14.6 Concurrency and scaling

| Mode | Scaling unit | Limit |
|------|--------------|-------|
| scrape | worker process | CPU/network; 64 pages/worker |
| serve single | connection thread | 128 connections/worker |
| serve multi | worker process | N × 128 connections |
| CDP pages per connection | serialized by `v8_lock` | one V8 thread |
| frames | same isolate | 64 pending docs |
| MCP | one state | serialized |

### Observed scaling

- Local 140 URLs c2 improved 2.4× wall / 3.1× CPU after pooling/startup work.
- Real 12 URLs c4 is network-bound; more concurrency did not improve wall time beyond c2.
- CDP per-connection threading was previously measured at ~2× at c2 and ~3× at c4 (source comment), showing connection-level parallelism works.

### Amdahl warnings

- A single connection with multiple pages cannot use multiple cores for JS.
- A single page's layout/paint is single-threaded.
- Scrape parallelism is capped by remote servers and by process memory.
- The 512 MiB stack reserve limits how many connections fit in address space.

---

## 14.7 Measurement gaps

To make the X4 plan rigorous, collect:

1. **Phase timings** for navigation (fetch/parse/isolate/styles/scripts/layout/paint).
2. **CPU profiles** for: static HTML, JS SPA, screenshot, scrape c1/c4.
3. **RSS breakdown** at each phase (V8 heap, DOM, caches, bodies).
4. **Binary size** with `release` vs `release-dist` vs feature-trimmed.
5. **Network bytes** by resource type for a representative corpus.
6. **CDP payload sizes** (events, screenshots) and serialization time.
7. **Connection scaling** (wall/CPU/RSS vs c1/c2/c4/c8).
8. **Cold vs warm** process/worker start.

Existing switches:

- `OBSCURA_RENDER_TIMING=1` (parse/cascade/pass stats)
- `OBSCURA_RENDER_EVIDENCE_DIR`
- `--v8-flags` (e.g. `--trace-gc`, profiling flags)
- OS profilers (perf/ETW/Instruments)
- `/usr/bin/time -v`, PowerShell `Measure-Command`, process CPU counters.

---

## 14.8 Scorecard (honest)

| Dimension | Current evidence | 4× plausible? | Where |
|-----------|------------------|---------------|-------|
| CPU (local static scrape) | 3.1× already achieved | **Yes**, extend with lazy render/context reuse | 15 |
| CPU (real-site scrape) | −20–23% CPU | Capacity 4× plausible; wall no | 15 |
| RAM (HTML extraction) | Not measured | **Yes** by skipping V8/render/body retention | 15 |
| RAM (full render) | Not measured | 1.5–2.5× realistic | 15 |
| Storage (binary) | 95 MB | **Yes**, 3–4× with LTO/strip/features | 15 |
| Network bytes (crawl) | Not measured | **Yes** with shared cache/lazy assets | 15 |
| Network wall (first visit) | RTT-bound | **No**; only parallelism/cache helps | 15 |
| Compute (JS) | V8 fixed | No 4× from Obscura code; do less/reuse | 15 |

This scorecard is the basis for the prioritized plan. It avoids promising a uniform 4× where physics does not allow it.
