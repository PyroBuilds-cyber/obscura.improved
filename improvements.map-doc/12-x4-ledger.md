# 12 — The 4× ledger: dimension by dimension

> **Purpose.** This is the verdict document. For every axis the user named — CPU, RAM, storage, network size, network speed, compute execution — it states what Obscura does now, what known engineering can reach, what physics forbids, and what breaks first. Numbers are labelled measured, derived or inferred.

---

## 0. How to read the ledger

- **Current** — Obscura today, from the implementation map's measurements or code-confirmed structure.
- **Best engineering** — what the techniques in this dossier can plausibly reach on this laptop, stacked but not multiplied blindly.
- **Physical floor** — bandwidth, latency, thermodynamics or algorithmic lower bound.
- **Factor** — best engineering ÷ current, rounded.
- **Verdict** — whether 4× is available on this axis, and why.

No row is a promise. Every row has a gate in [15-implementation-blueprint.md](15-implementation-blueprint.md).

---

## 1. CPU time per page

| | Value |
|---|---|
| **Current** | 8.5 ms/URL measured on the local 140-URL corpus; 20–250 ms engine time on a 1 MB page (model) |
| **Best engineering** | 2.5–4 ms/URL local; 8–60 ms on the model page |
| **Physical floor** | ~28 µs to read 1 MB at 37.5 GB/s; ~1 ms of unavoidable tree/layout traffic for 10k nodes |
| **Factor** | **2–3.5×** local; **2–4×** on parse/style/paint-heavy pages |
| **Verdict** | 4× is reachable on pages dominated by parser/style/paint, not on pages dominated by page JS |
| **Breaks first** | Amdahl: serial V8 execution and network wait |
| **Levers** | PGO/BOLT, `znver4`, SIMD scanners, arena/interning, typed ops, allocator, retained layout |

**Derivation.** Local CPU is 8.5 ms: ~2 ms startup, ~1.5 ms parse/style, ~1 ms layout, ~2 ms JS/bridge, ~1 ms paint/encode, ~1 ms protocol. Optimizing each by its factor gives 2.0/3 + 1.5/3 + 1/3 + 2/3 + 1/4 + 1/2 ≈ 3.1 ms, i.e. **2.7×**. To reach 4× (2.1 ms) requires skipping V8 for static pages, which is a policy change, not a code optimization.

---

## 2. Wall time, local crawl (140 URLs, c2)

| | Value |
|---|---|
| **Current** | 0.792 s (5.7 ms/URL) measured |
| **Best engineering** | 0.35–0.45 s (2.5–3.2 ms/URL) |
| **Physical floor** | ~0.1 s (process/syscall floor) |
| **Factor** | **1.8–2.3×** |
| **Verdict** | 4× needs 1.4 ms/URL, which means no per-page process and no per-page V8 for most URLs |
| **Breaks first** | per-URL fixed cost and isolate creation |
| **Levers** | worker pool (done), isolate reuse, no-JS gate, connection reuse, smaller binary |

The local corpus is the best case for Obscura and the one where 4× is closest. A no-JS fast path plus a warm isolate is the difference between 2.3× and 4×.

---

## 3. Wall time, real-site crawl (40 URLs, c4)

| | Value |
|---|---|
| **Current** | 4.910 s (123 ms/URL) measured, CPU −23% already |
| **Best engineering** | 4.2–4.7 s (105–118 ms/URL) |
| **Physical floor** | RTT + server think + transfer; ~30–80 ms per regional page, more for distant origins |
| **Factor** | **1.05–1.2×** |
| **Verdict** | **4× is impossible** on third-party origins. The network and the server own the time |
| **Breaks first** | speed of light and origin latency |
| **Levers** | connection reuse, HTTP/3, fewer origins, overlap, caching |

This row is the honest counterweight to every other row. A benchmark that reports 4× on real sites is measuring a different corpus or a broken baseline.

---

## 4. Peak RSS per page

| | Value |
|---|---|
| **Current** | ~15–75 MB (model); Chrome idle tab ~76 MB for reference |
| **Best engineering** | 6–25 MB |
| **Physical floor** | V8 isolate few MB + DOM/CSS/pixmap bytes |
| **Factor** | **2–3×** |
| **Verdict** | 4× is possible only on body-retaining, string-duplicating pages; not universal |
| **Breaks first** | V8 heap and decoded image/body retention |
| **Levers** | drop bodies, intern strings, arena DOM, smaller stacks, isolate reuse, bounded caches |

---

## 5. Peak RSS per worker

| | Value |
|---|---|
| **Current** | 80–200 MB (estimate, 64-page recycle) |
| **Best engineering** | 40–90 MB |
| **Physical floor** | one isolate + one page + caches |
| **Factor** | **1.8–2.5×** |
| **Verdict** | 4× requires aggressive page teardown and no warm caches; that trades speed for memory |
| **Breaks first** | fragmentation over hours, code/image caches |
| **Levers** | mimalloc/jemalloc, byte-bounded caches, `DiscardVirtualMemory` for idle pages, worker recycle |

---

## 6. Binary size / storage footprint

| | Value |
|---|---|
| **Current** | 99 MB main, 83 MB worker measured |
| **Best engineering** | 40–55 MB main, 30–40 MB worker |
| **Physical floor** | V8 + code + data, ~25–35 MB |
| **Factor** | **~2×** |
| **Verdict** | 4× is not available without removing V8 or ICU; 2× is |
| **Breaks first** | V8 and ICU data |
| **Levers** | strip, LTO, feature gates, icu4x subsets, delay-load |

Disk storage for profiles/caches is small (tens of MB) and not a 4× axis; the binary is the storage story.

---

## 7. Network bytes per page

| | Value |
|---|---|
| **Current** | ~4.5 MB uncompressed, ~1.3 MB brotli (model) |
| **Best engineering** | ~1.1–1.3 MB (compression already near entropy) |
| **Physical floor** | entropy of the content; images dominate and are already compressed |
| **Factor** | **1.1–1.5×** on first load; **∞** on repeat loads via cache/revalidation |
| **Verdict** | 4× on first-load bytes is not available; 4×+ on repeat-crawl bytes is, via caching and immutable assets |
| **Breaks first** | image/video payloads, which the origin controls |
| **Levers** | accept br/zstd, conditional requests, immutable cache, no refetch |

---

## 8. Network setup latency (per new origin)

| | Value |
|---|---|
| **Current** | 2 RTT (TCP + TLS) + handshake CPU |
| **Best engineering** | 1 RTT (QUIC) or 0 (resumption) |
| **Physical floor** | 1 RTT |
| **Factor** | **1.5–2×**, or ∞ on warm connections |
| **Verdict** | 4× is possible only by eliminating origins, not by protocol choice |
| **Breaks first** | physics |
| **Levers** | connection pool, TLS tickets, HTTP/3, DNS cache, origin consolidation |

---

## 9. Wide-area page latency

| | Value |
|---|---|
| **Current** | 100–500 ms typical |
| **Best engineering** | RTT + server think + transfer |
| **Physical floor** | 9.8 µs/km RTT |
| **Factor** | **1.05–1.3×** |
| **Verdict** | **4× impossible** |
| **Breaks first** | light in glass, then the origin's own latency |
| **Levers** | geography (choose nearby origins), connection reuse, overlap, prefetch |

---

## 10. Cold start

| | Value |
|---|---|
| **Current** | 5–15 ms warm process, 50–150 ms first run |
| **Best engineering** | 2–5 ms warm, 20–40 ms cold |
| **Physical floor** | loader + V8 snapshot ~2 ms |
| **Factor** | **2–3×** |
| **Verdict** | 4× is reachable on cold first-run by halving the image and precompiling the shim |
| **Breaks first** | PE loader and V8 init |
| **Levers** | strip, delay-load, snapshot the shim, prefetch, pool |

---

## 11. Crawl throughput (pages/s)

| | Value |
|---|---|
| **Current** | ~177 pages/s local at c2 (140/0.792); ~8 pages/s real at c4 (40/4.91) |
| **Best engineering** | 350–500 pages/s local; 9–10 pages/s real |
| **Physical floor** | network concurrency and CPU |
| **Factor** | **2–2.8×** local; **1.1–1.2×** real |
| **Verdict** | 4× local requires the no-JS path; 4× real requires more origins or more concurrency, not faster code |
| **Breaks first** | Little's Law and per-origin latency |

---

## 12. Screenshot latency

| | Value |
|---|---|
| **Current** | 50–200 ms (layout + paint + slow PNG + base64) |
| **Best engineering** | 15–50 ms |
| **Physical floor** | ~0.1 ms pixmap write + encode |
| **Factor** | **3–4×** |
| **Verdict** | **4× is credible** on capture-heavy workloads |
| **Breaks first** | layout/text, then encode |
| **Levers** | fast PNG/JPEG, retain layout, glyph atlas, sparse-strip raster, dirty rects |

---

## 13. CDP command latency

| | Value |
|---|---|
| **Current** | p50 ~1–5 ms local, p95 10–50 ms under load (estimate) |
| **Best engineering** | p50 <1 ms, p95 <10 ms |
| **Physical floor** | local socket RTT ~50–200 µs + handler |
| **Factor** | **2–5×** on p95, **1.2–2×** on p50 |
| **Verdict** | 4× is possible on tail latency by removing lock contention and queueing; not on the wire |
| **Breaks first** | per-connection `v8_lock`, JSON serialization, event volume |
| **Levers** | per-target queues, direct serialization, backpressure, zero-copy WebSocket |

---

## 14. Energy per page

| | Value |
|---|---|
| **Current** | not measured; estimated 0.5–3 J/page local |
| **Best engineering** | 0.2–1 J/page |
| **Physical floor** | Landauer is ~1e-21 J/bit; irrelevant |
| **Factor** | **2–3×** |
| **Verdict** | energy tracks CPU time; no separate 4× lever beyond doing less work |

---

## 15. The combined scenario

If every engineering lever lands at its realistic midpoint:

| Dimension | Current | Optimized | Factor |
|---|---|---|---|
| Local CPU/URL | 8.5 ms | 3.1 ms | 2.7× |
| Local wall/URL | 5.7 ms | 2.8 ms | 2.0× |
| Real wall/URL | 123 ms | 110 ms | 1.12× |
| RSS/page | 30 MB | 13 MB | 2.3× |
| Binary | 99 MB | 45 MB | 2.2× |
| Cold start | 10 ms | 4 ms | 2.5× |
| Screenshot | 80 ms | 25 ms | 3.2× |
| Network bytes (repeat) | 1.3 MB | 0.2 MB | 6× |
| Network setup | 2 RTT | 1 RTT | 2× |
| WAN page | 200 ms | 180 ms | 1.1× |

**A uniform 4× is not achievable.** A **2–3× on controllable axes with 4× on capture and repeat-byte workloads** is achievable, and that is the correct target.

---

## 16. Where the last factor hides

To go from 2.7× to 4× on local CPU, one of these must be true:

1. **V8 is skipped** for most pages (no-JS fast path).
2. **The DOM is not built** for extraction (streaming).
3. **Rendering is skipped** unless requested (lazy render).
4. **The page never leaves the worker** (isolate reuse, no teardown).
5. **Everything above** plus PGO/SIMD/allocator.

Each is a product decision as much as an optimization: it changes what the engine does, not just how fast it does it. That is why the blueprint puts **intent detection** before micro-optimization.

---

## 17. Where 4× is impossible, stated plainly

- Wide-area latency: bounded by light in glass and the origin's think time.
- First-load bytes for images/video: bounded by the origin's encoding.
- V8 execution of page JavaScript: bounded by the page's own algorithm.
- Thermodynamic efficiency: bounded by Landauer, but irrelevant at current scale.
- Single-thread scalar IPC: bounded by issue width and dependency latency.

Any plan that promises 4× on these is either redefining the metric, changing the workload, or wrong. The rest of this dossier is about the axes where the number is real.
