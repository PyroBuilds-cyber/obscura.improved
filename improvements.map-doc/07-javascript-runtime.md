# 07 — JavaScript: V8 startup, compilation, execution and isolate strategy

> **Purpose.** Separate the three V8 costs — creating an isolate, compiling a page's scripts, and executing them — because they have different ceilings and different fixes. Obscura has already solved the first; the second and third are where the remaining time sits.

---

## 1. The V8 pipeline

```
source → scanner → parser (eager/lazy) → bytecode (Ignition)
                                      → Sparkplug (baseline)
                                      → Maglev (mid-tier)
                                      → Turbofan (optimizing)
```

- **Ignition** interprets bytecode and collects feedback.
- **Sparkplug** compiles bytecode to machine code with almost no optimization; it is fast to produce and typically 2–5× faster than the interpreter.
- **Maglev** is a mid-tier optimizing compiler, faster to compile than Turbofan, most of its speed.
- **Turbofan** is the top tier; it is slow to compile and can deoptimize.

For short-lived pages, **the top tier never runs**. A page that executes for 20 ms may never leave Ignition/Sparkplug. Optimizing for Turbofan throughput is irrelevant for scraping; optimizing for **compile latency and interpreter speed** is what matters.

---

## 2. Isolate creation: already near the floor

V8's startup snapshot serializes the built-in heap so a new context does not re-evaluate thousands of lines of builtins.

| Measurement | Value |
|---|---|
| Context creation without snapshot | ~40 ms desktop, ~270 ms mobile |
| With snapshot | **<2 ms** desktop, ~10 ms mobile |
| Snapshot size (typical embedder) | 200–500 KB |
| Lazy deserialization saving | >500 KB per tab |
| Embedded builtins heap reduction | 19% median V8 heap |
| Pointer compression heap reduction | up to 43% V8 heap, up to 20% renderer memory |
| Isolate startup (Cloudflare) | a few ms, a few MB |

Obscura already embeds a snapshot. Further snapshot work has a **<1 ms** ceiling per page and is not where the remaining time is.

What still costs:

- Creating a **context** and evaluating the 20,674-line `bootstrap.js` shim.
- Installing the ops and the DOM bindings.
- Creating the first realm and its global object.
- Warm-up of inline caches for the shim itself.

A warm pool avoids all of this; a cold navigation pays it every time.

---

## 3. Code cache: the largest remaining V8 lever

V8 can serialize compiled bytecode per script and reuse it on later loads. Published results:

- Code caching reduces parse/compile time by **20–40%** in V8's own measurements.
- In a measured SSR cold cycle, a per-script code cache cut total time from 6.02 ms to 2.61 ms (**57–62%**), while the startup snapshot alone saved only 6%.
- Obscura already has a process-wide classic-script cache: 32 MiB / 64 entries, source-keyed and origin-partitioned.

Gaps:

1. **Module scripts are not cached.** Module-heavy sites pay full compile every time.
2. **Cache key is source-only.** A different V8 flags set or a different code version can invalidate correctness; include a build/version key.
3. **FIFO eviction** thrashes on sites with many bundles. Use cost-aware LRU (retain large, frequently reused scripts).
4. **Cache is per process.** A worker pool with N processes has N caches; a shared on-disk cache would help cold workers.

Expected: **10–30%** of JS compile time on repeat crawls, **5–15%** end-to-end on script-heavy pages.

---

## 4. Execution: where the time actually goes

For a typical framework page:

| Phase | Share of JS time |
|---|---|
| Parse/compile | 10–30% cold, 2–5% warm |
| Framework bootstrap | 20–40% |
| Application code | 30–50% |
| DOM ops (bridge) | 5–15% |
| GC | 5–20% |

The engine can influence compile, bridge and GC; it cannot influence the page's own algorithm. This caps the JS-side gain at roughly **1.3–1.8×** unless the bridge is pathological.

### 4.1 The op bridge

`deno_core` ops cross the Rust↔V8 boundary. Costs per call:

| Path | Approx. cost |
|---|---|
| `#[op2]` with `String` args | 200–800 ns (alloc + copy + validate) |
| `#[op2(fast)]` with `u32` args | 20–80 ns |
| `v8::CFunction` fast API call | 10–40 ns |

At 100k DOM ops per page, the difference between 500 ns and 50 ns is **45 ms** — larger than the entire parse budget. This is why typed ops are a top-five lever.

### 4.2 GC

V8's young generation is a semi-space; its size is the single most important GC knob.

- A larger semi-space means fewer scavenges and better throughput, at the cost of memory.
- `--max-semi-space-size=4` (MiB) is a common starting point; 8–32 MiB can help allocation-heavy pages.
- `--optimize-for-size` caps the max semi-space near 1 MiB and keeps the initial semi-space at the floor; it is the wrong default for throughput.
- Old-space size (`--max-old-space-size`) bounds leaks; a runaway page should hit the limit and die, not swap.

Measure GC count and pause time, not just wall time. A page that spends 20% in GC will not be fixed by a faster parser.

---

## 5. Isolate strategy: four options

| Strategy | Startup cost | Isolation | Memory | Risk |
|---|---|---|---|---|
| **A. Fresh process per URL** (current parallel scrape) | 1–3 ms process + 2–5 ms V8 | strongest | highest | low |
| **B. Persistent worker, fresh isolate per page** | 2–5 ms isolate per page | strong | medium | low |
| **C. Persistent worker, fresh context in reused isolate** | ~0.2–1 ms context | medium | lowest | state leakage |
| **D. Shared isolate, multiple contexts** | ~0.2 ms | weak (same heap, shared GC) | lowest | cross-page interference |

Obscura currently uses A for parallel scrape and a fresh runtime per navigation in the page object. The measured local win from pooling (2.4×) came mostly from removing A's process cost.

**Recommendation:** B as the default (pool of warm workers, fresh isolate per URL), with C as an opt-in experiment behind a flag. C's risk is real: a leaked global, a retained timer or a cached DOM reference can contaminate the next page. V8 contexts isolate the global object but share the isolate heap, GC and code cache; a bug in the shim can cross the boundary.

Cloudflare's production experience is instructive: isolates are cheap enough to create per request, and the platform does exactly that. Kitesurf, a browser built on isolates, used **3.1–3.8× less CPU and 4.7–7× less memory** than Chromium but was **1.7–1.8× slower wall-clock** because of cold JIT and software rendering. For Obscura, the lesson is: isolate-per-page is affordable, but a warm code cache and a compiled renderer are what close the wall-clock gap.

---

## 6. Module graph

ES modules add:

- Resolution (URL → fetch → parse).
- Instantiation (link imports/exports).
- Evaluation (depth-first, async for TLA).
- A separate compile cache keyed by module URL.

Costs for 100–500 modules: 10–100 ms of resolution and compile, plus network. Levers:

1. **Module code cache** (missing today).
2. **Parallel fetch** of the graph with correct ordering.
3. **Avoid re-instantiation** across pages that share a framework bundle.
4. **HTTP/2/3 multiplexing** so the graph does not pay a connection per module.

---

## 7. Flags that matter

| Flag | Effect | Recommendation |
|---|---|---|
| `--max-semi-space-size` | young-gen size | 8–32 MiB for throughput; measure RSS |
| `--max-old-space-size` | heap cap | 1–4 GiB per worker; kill on exceed |
| `--optimize-for-size` | caps semi-space ~1 MiB | remove for throughput builds |
| `--jitless` | no JIT, lower memory/startup | test for short scrape pages |
| `--single-threaded` | no concurrent GC/compiler threads | test for many small isolates |
| `--no-lazy` | eager parse | rarely helps |
| `--sparkplug` / `--maglev` / `--turbofan` | tier control | leave defaults; measure |
| `--trace-gc` / `--trace-deopt` | diagnostics | profiling builds only |

`--jitless` is underrated for scraping: many pages execute <50 ms of JS, and JIT compilation can cost more than it saves. It also removes executable-memory security surface. Test it on the corpus before dismissing it.

---

## 8. The JS ceiling

| Lever | Expected gain | Confidence |
|---|---|---|
| Module code cache | 10–30% of compile time | High |
| Cache eviction policy | 5–15% on multi-bundle sites | Medium |
| Typed ops / fast API | 3–10% end-to-end | Medium |
| Semi-space tuning | 5–20% on allocation-heavy pages | High |
| Isolate reuse (context only) | 1–3 ms/page | Medium (risk) |
| `--jitless` for short pages | −1–3 ms/page, −memory | Medium |
| Shared on-disk code cache | 10–30 ms cold start per worker | Medium |

Stacked realistic result: **1.3–1.8×** on JS-heavy pages, **1.1–1.3×** end-to-end. V8 itself is not the place to find 4×; the place to find it is not running V8 at all when the page does not need it.

---

## 9. The biggest JS-adjacent win: don't start V8

Many scrape targets are static HTML, server-rendered content, or API responses. For those, the correct optimization is to **not create an isolate**:

- `--dump html|text|links|markdown` on a page with no scripts needs no JS.
- A page whose scripts are only analytics/trackers can be scraped without executing them.
- A `fetch`-style request needs no DOM at all.

A "scripts detected → decide whether to initialize" gate is worth **2–5 ms and several MB per page**, which is 20–50% of a local scrape's cost. This is the single largest JS-related lever in the system, and it is a policy change, not a V8 change.

Correctness caveat: some pages render content only via JS. The gate must inspect the document (script tags, framework markers, `noscript`) and fall back when uncertain. Default to executing scripts when the caller asked for rendered output; default to skipping when the caller asked for raw extraction.
