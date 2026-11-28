# 02 — Cost model and measured baseline

> **Purpose.** Turn the abstract limits into an accounting model for one page and for a crawl, then populate it with the numbers Obscura has actually measured. This is the baseline every later claim is compared against.

---

## 1. The per-page equation

Every navigation can be decomposed into additive phases. Some overlap; the model treats them as a critical path and notes where overlap is possible.

```
T_page = T_spawn
       + T_dns
       + T_connect (TCP or QUIC)
       + T_tls
       + T_request
       + T_ttfb
       + T_transfer
       + T_parse
       + T_style
       + T_layout
       + T_js
       + T_paint
       + T_settle
```

For a crawl of N URLs at concurrency C:

```
T_crawl ≈ (N / C) · T_page_effective
```

only when the pool is perfectly utilized. In reality:

```
T_crawl ≈ max(N · CPU_page / (C · cores), N · T_page / C, N · bytes / bandwidth)
```

The binding term is whichever is largest. This is the first thing to measure and the thing most optimization plans get wrong.

---

## 2. Machine constants used in this document

| Constant | Value | Use |
|---|---|---|
| Clock | 4.3 GHz | cycle budgets |
| Cycle | 0.233 ns | conversion |
| Cores / threads | 6 / 12 | parallelism |
| Scalar issue | ~4 IPC sustained | instruction budgets |
| DRAM bandwidth | 37.5 GB/s measured, 89.6 GB/s theoretical | byte budgets |
| L3 | 16 MiB | working-set threshold |
| L2 | 1 MiB/core | per-thread working set |
| Fiber latency | 4.9 µs/km one way | RTT floors |
| Syscall | ~1 µs | kernel tax |
| Process spawn | ~1–3 ms | pool math |
| Context switch | ~3 µs | thread math |

---

## 3. Measured Obscura baselines

These come from the preceding optimization work and the implementation map. They are the only Obscura-specific wall-clock numbers in this dossier; everything else is external evidence or inference.

### 3.1 Local scrape corpus (140 URLs, concurrency 2)

| Metric | Before | After | Change |
|---|---|---|---|
| Wall time | 1.905 s | **0.792 s** | 2.4× |
| CPU time | 3.703 s | **1.188 s** | 3.1× |
| Per-URL wall | 13.6 ms | **5.7 ms** | 2.4× |
| Per-URL CPU | 26.5 ms | **8.5 ms** | 3.1× |

This corpus is local, small pages, warm server. It isolates engine overhead almost perfectly. The 5.7 ms per URL at concurrency 2 implies ~11.4 ms of serialized work per pair, which is consistent with ~8.5 ms CPU plus scheduling.

### 3.2 Real-site scrape (40 URLs, concurrency 4)

| Metric | Before | After | Change |
|---|---|---|---|
| Wall time | 5.186 s | **4.910 s** | −5.3% |
| CPU time | — | — | −23% |
| Per-URL wall | 130 ms | **123 ms** | −5.3% |

The CPU drop is large; the wall drop is small. That is the signature of a **network-latency-bound** workload: the engine got cheaper, but each URL still waits on remote servers. This single result is the strongest evidence that uniform 4× wall-clock improvement on real sites is impossible.

### 3.3 Real-site scrape (12 URLs, concurrency 2 and 4)

| Config | Before | After | Paired median | Wins |
|---|---|---|---|---|
| c2 | 3.434 s | 3.337 s | −176 ms | 8/10 |
| c4 | 1.949 s | 1.991 s | −2 ms | 5/10 |

At c4 the wall time is within noise while CPU drops ~20%. More concurrency hides engine work behind network waits. It also means **wall-clock benchmarks at high concurrency cannot detect CPU improvements**; CPU time and per-phase instrumentation must be reported alongside.

### 3.4 Binary and startup

| Artifact | Size | Notes |
|---|---|---|
| `obscura.exe` | 99,039,232 B (94.5 MiB) | release, includes V8, ICU, fonts |
| `obscura-worker.exe` | 83,105,792 B (79.3 MiB) | worker subset |
| Cold image read at 2 GB/s | ~47 ms / 40 ms | before page cache |
| Warm image read | ~5–10 ms | page cache |

### 3.5 Structure

| Metric | Value |
|---|---|
| Rust files | 197 |
| Rust lines | 205,143 |
| Largest modules | `runtime.rs` 29,986; `dom.rs` 22,854; `paint.rs` 21,091; `page.rs` 12,703 |
| JS bootstrap | 20,674 lines |
| Tests | 2,127 `#[test]`/`#[tokio::test]` |
| Default navigation ceiling | 30 s |
| Scrape worker recycle | 64 pages |
| Reserved stack | 512 MiB per CLI/CDP thread (virtual) |

---

## 4. Phase budget for a representative page

The following is a **model**, not a measurement. It uses 1 MB HTML, 300 KB CSS, 1 MB JS, 50 images totalling 2 MB, 10k DOM nodes, 1280×720 viewport, one origin, 50 ms RTT. Each line shows the cost at the current engineering point and at a realistic optimized point.

| Phase | Current estimate | Optimized estimate | Bound by | Notes |
|---|---|---|---|---|
| DNS | 0–50 ms (cached/uncached) | ~0 ms | network | cache with TTL; per-worker |
| TCP+TLS | 2 RTT ≈ 100 ms | 1 RTT ≈ 50 ms (QUIC) or 0 (resume) | physics | connection reuse is the real fix |
| Request+TTFB | 50–200 ms | 50–150 ms | server | nothing client-side can remove think time |
| Transfer 3.3 MB | 30–300 ms | 20–200 ms | bandwidth | compression, fewer bytes |
| HTML parse 1 MB | 10–20 ms | 2–4 ms | parser + allocation | lexbor-class, arena |
| CSS parse 300 KB | 2–5 ms | 0.5–1.5 ms | parser | lightningcss-class |
| Style 10k nodes | 10–40 ms | 2–8 ms | selector matching | Bloom + rule map + invalidation |
| Layout 10k nodes | 10–50 ms | 3–10 ms | text + Taffy | retention, dirty propagation |
| JS compile 1 MB | 20–60 ms | 5–15 ms | V8 parse/compile | code cache |
| JS execute | 10–500 ms | 10–400 ms | page logic | unavoidable |
| Paint 1280×720 | 2–6 ms | 0.3–1 ms | raster | retained display list / sparse strips |
| PNG encode | 20–60 ms | 3–8 ms | zlib/PNG | fast path, or JPEG/WebP |
| Settle/warmup | 0–2000 ms | 0–100 ms | policy | readiness-aware |
| **Engine subtotal** | **~80–250 ms** | **~20–60 ms** | | excludes network and page JS |

The engine subtotal is where Obscura competes. The network and page-JS terms are largely outside its control, which is why the CPU-side 3× already achieved does not translate into a 3× wall-clock win on real sites.

---

## 5. Fixed-cost accounting: why pooling dominates at low page sizes

Per-URL fixed costs today:

| Cost | Value | Amortized by |
|---|---|---|
| Process spawn | 1–3 ms | worker pool |
| V8 isolate + snapshot | 1–3 ms | isolate reuse / warm pool |
| Runtime/bootstrap evaluation | 1–5 ms | snapshot, code cache |
| TLS handshake | 1 RTT + 1–3 ms CPU | connection pool |
| DNS | 0–50 ms | resolver cache |
| Allocator warmup | 0.1–1 ms | persistent worker |

At 5.7 ms per local URL, a 3 ms spawn is **53%** of the cost. At 123 ms per real URL, it is **2.4%**. This explains the entire pattern of the measured results: pooling transformed the local corpus and barely moved the real one.

The formula to keep:

```
fraction_of_time_that_is_fixed = T_fixed / (T_fixed + T_work)
max_gain_from_removing_fixed = 1 / (1 − fraction)
```

At 53% fixed, removing all of it caps the gain at 2.1×. At 2.4%, it caps at 1.02×. Neither is 4×.

---

## 6. Amdahl decomposition of a scrape

Assume a page spends:

- 35% waiting on network (not optimizable client-side),
- 25% in V8 executing page JS (partially optimizable),
- 15% parsing/style/layout (optimizable 3–5×),
- 10% paint/encode (optimizable 3–8×),
- 10% fixed startup (optimizable 5–10× with pooling),
- 5% serialization/protocol (optimizable 2–3×).

If every optimizable term improves by its realistic factor, the total speedup is:

```
1 / (0.35 + 0.25/1.5 + 0.15/4 + 0.10/5 + 0.10/7 + 0.05/2.5)
= 1 / (0.35 + 0.167 + 0.0375 + 0.02 + 0.014 + 0.02)
= 1 / 0.608
≈ 1.64×
```

That is the honest end-to-end ceiling for a **single remote page**. For a local crawl where network is ~0 and fixed cost is high, the same math gives 2.5–3.5×. For CPU time alone it gives 3–5×. This is the arithmetic behind the README's claim that 4× is a vector, not a scalar.

---

## 7. Throughput model and pool sizing

Using Little's Law with measured per-URL latency:

| Scenario | Latency | Target throughput | Required concurrency |
|---|---|---|---|
| Local fixture | 6 ms | 500 URLs/s | 3 |
| Local fixture | 6 ms | 1,000 URLs/s | 6 |
| Regional site | 120 ms | 100 URLs/s | 12 |
| Regional site | 120 ms | 500 URLs/s | 60 |
| Global site | 400 ms | 100 URLs/s | 40 |

But concurrency is capped by memory and CPU:

```
C_max ≈ min(cores × 2, RAM_budget / RSS_per_page, network_conns)
```

At 30 MB RSS per page and 8 GB budget, C_max ≈ 260. At 6 cores and CPU-bound pages, C_max ≈ 12–18. The real pool size is the minimum of the three, and it changes with page type. A fixed `--concurrency` flag is therefore always wrong for some workload; the pool should adapt or at least document the trade-off.

---

## 8. Byte accounting

For the representative page:

| Object | Bytes |
|---|---|
| HTML | 1,000,000 |
| CSS | 300,000 |
| JS | 1,000,000 |
| Images | 2,000,000 |
| Fonts | 200,000 |
| **Wire total** | **4,500,000** (before compression) |
| After brotli (text ~4:1) | ~1,300,000 |
| Decoded DOM (10k nodes × ~200 B) | ~2,000,000 |
| CSSOM + computed styles | ~1,500,000 |
| Layout tree | ~1,000,000 |
| Display list | ~500,000 |
| Pixmap 1280×720×4 | 3,686,400 |
| V8 heap (page-dependent) | 5,000,000–50,000,000 |

The engine's own retained state is comparable to the wire size. That is why memory and network cannot be optimized independently: every byte decoded is a byte that must be traversed, styled, laid out and possibly painted.

---

## 9. Where the time actually goes (profile priorities)

Based on the phase model and prior measurements, the expected distribution for a **local, JS-light** page is:

| Bucket | Share |
|---|---|
| V8 isolate/runtime setup | 20–35% |
| HTML parse + DOM build | 15–25% |
| Style + layout | 10–20% |
| Paint/encode (render mode) | 10–30% |
| Protocol/serialization | 5–10% |
| Actual page JS | 5–20% |

For a **remote, JS-heavy** page:

| Bucket | Share |
|---|---|
| Network wait | 40–70% |
| Page JS execution | 15–30% |
| Parse/style/layout | 5–15% |
| Paint/encode | 5–15% |
| Setup | 1–5% |

Any optimization plan must state which row it is targeting. A 50% win on setup is invisible on the second row; a 50% win on paint is invisible on the first if rendering is disabled.

---

## 10. Instrumentation gaps

The current build does not emit per-phase timings in release mode. Without them, every claim in this dossier remains a model. The minimum viable instrumentation is:

```
[obscura] phase=dns_us=... connect_us=... tls_us=... ttfb_us=...
          transfer_us=... parse_us=... style_us=... layout_us=...
          js_compile_us=... js_exec_us=... paint_us=... encode_us=...
          bytes_in=... nodes=... rss_kb=... cpu_us=...
```

Emit one line per page behind `OBSCURA_PHASE_TIMING=1`, aggregate offline, and never enable it in normal release runs. This is the first item in [15-implementation-blueprint.md](15-implementation-blueprint.md) because every later decision depends on it.

---

## 11. Baselines that must be recorded before any change

Per the existing methodology: commit, toolchain, target triple, OS build, CPU, RAM, build flags, features, V8 flags, environment variables, cold/warm state, corpus, readiness condition, and raw samples. A run that cannot be reproduced from its note is not evidence.

The measurement protocol, Windows tooling and statistical tests are in [16-measurement-and-verification.md](16-measurement-and-verification.md).
