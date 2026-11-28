# 15. X4 Optimization Levers

Goal: **4× improvement across CPU, RAM, storage, network size/speed and compute execution speed**, without breaking browser semantics or security.

This document ranks concrete levers by expected impact, effort, risk and evidence. Expected ranges are **hypotheses**, not guarantees; every one must be measured with the harness in [16-testing-benchmarking.md](16-testing-benchmarking.md).

---

## 15.1 Rules of engagement

1. **Define the metric before changing code.** Wall time, CPU seconds, peak RSS, binary bytes, network bytes, or throughput. A change that improves one can worsen another.
2. **Interleave A/B runs on the same machine.** The prior DNS experiment shows how easily noise masquerades as a win.
3. **Use paired medians and win counts**, not a single run.
4. **Separate capacity from latency.** CPU savings improve URLs/core; they do not beat remote RTT.
5. **Preserve isolation.** A fresh JS realm per document is a security property, not an implementation detail. Any reuse must prove no state leakage.
6. **No cache without a measured hit rate and invalidation story.**
7. **Feature-set parity.** Measure the build users ship (`render` and/or `stealth`), not a stripped debug build.

---

## 15.2 Ranked lever summary

| # | Lever | Dimension | Expected | Effort | Risk | Priority |
|---|-------|-----------|---------:|--------|------|----------|
| 1 | Lazy render / skip CSS+asset warmups for non-render output | CPU, network, RAM | 20–60% on extraction | M | Low | **P0** |
| 2 | Gate response-body/network-event retention by CDP need | RAM | 10–40% on large pages | S | Low | **P0** |
| 3 | `release-dist` + feature-trimmed binaries | Storage | 3–4× smaller | S | Low | **P0** |
| 4 | Reuse HTTP client/connection pool across scrape URLs; reset storage | CPU, network, wall | 10–30% CPU, fewer RTTs | M | Medium | **P1** |
| 5 | Isolate reuse with a fresh context/realm per document | CPU, RAM | 10–30% nav CPU | L | **High** | **P1** |
| 6 | Stream/avoid body→string→DOM→serialize copies | RAM, CPU | 15–35% | M | Medium | **P1** |
| 7 | Reduce 512 MiB stack reservations via iterative traversals | RAM (virtual), density | 8–32× reserve reduction | L | High | **P2** |
| 8 | Shared cross-URL resource cache for crawls | Network bytes/wall | 20–60% bytes | M | Medium | **P1** |
| 9 | Extend retained layout/resource reuse for screenshots/animation | CPU | 2–5× repeated captures | M | Medium | **P2** |
| 10 | CDP/MCP payload compression + JPEG/size defaults | Network, CPU | 2–10× payload | S | Low | **P1** |
| 11 | Text shaping/font cache expansion | CPU | 5–20% text pages | M | Low | **P2** |
| 12 | DOM/attribute/string arenas (interning, small strings) | RAM, CPU | 10–25% DOM | L | Medium | **P2** |
| 13 | Scrape concurrency/worker tuning + prewarm | Wall | 10–40% cold start | S | Low | **P1** |
| 14 | V8 flags/heap/GC tuning per workload | CPU, RAM | workload-dependent | S | Medium | **P2** |
| 15 | Event/console/network bounded buffers | RAM | bounds worst case | S | Low | **P1** |

"Expected" is relative to the affected phase/path, not the whole system. A 30% navigation CPU win may be 5% of a network-bound crawl.

---

## 15.3 P0 — Do less work first

### Lever 1: Lazy rendering and resource warmups

**Observation.** With `render` compiled in, navigation:

- fetches all author stylesheets (`fetch_stylesheets`, up to 128 resources, depth 4);
- runs `prepare_screenshot_resources` twice (default 1,000 ms each);
- may fetch images/fonts before scripts and after scripts;
- parses CSS and builds style/layout structures only when capture/geometry asks, but the network work already happened.

For `fetch --dump html`, `text`, `links`, `assets`, `markdown`, or a CDP client that only reads DOM/JS, this is wasted network, CPU and memory.

**Change.** Introduce an explicit `RenderIntent` on the page/navigation:

- `None` for pure DOM/text extraction;
- `Geometry` for layout queries without paint;
- `Capture` for screenshot/PDF.

Only `Capture`/`Geometry` should fetch stylesheets, fonts and images. `None` should skip CSS entirely. The renderer can still lazily prepare if a geometry call arrives later.

**Expected:** 20–60% CPU and 10–50% network bytes on extraction workloads; large RAM reduction (no CSS/PreparedRender/images). For render-only pages, near-zero effect.

**Risk:** low. Semantics: `document.styleSheets` and CSSOM would be empty if CSS was never fetched. A page script that reads CSSOM could observe the difference. Mitigation: fetch CSS when page JS is present and the document is scripted, or expose a flag; for `--dump html` of scripted pages, CSS may still be needed for script behavior. Measure both static and SPA corpora.

**Validation:** local 140-URL corpus, real 12/40, a CSSOM-dependent fixture, screenshot parity.

---

### Lever 2: Gate body/event retention

**Observation.** `Page` stores the main document body and every response body for `Network.getResponseBody`, plus a `NetworkEvent` per request. CLI `fetch` and scrape never read them, yet pay the memory.

**Change.**

- Add `retain_response_bodies: bool` (default false for CLI/scrape, true when CDP `Network.enable` or MCP `browser_network_requests` is used).
- Store bodies lazily or by reference where possible.
- Cap/aggregate network events per resource type; keep only summary fields unless a client subscribed.
- For CLI dumps that need assets, keep URLs/timing but not bytes.

**Expected:** 10–40% peak RAM on large documents; less GC pressure; small CPU win from fewer copies.

**Risk:** low. Must preserve CDP behavior when enabled and MCP network listing.

**Validation:** CDP `Network.getResponseBody` tests, MCP network tests, RSS on a 10 MB page.

---

### Lever 3: Binary size

**Observation.** Release binaries are ~95 MB / ~80 MB with symbols. A `release-dist` profile already exists (`opt-level = "s"`, fat LTO, one CGU, strip).

**Change.**

1. Ship `release-dist` by default for release artifacts.
2. Build `obscura-worker` without `render`/PDF if it only navigates/evaluates/dumps (it does dump HTML/text; no screenshot/PDF in the worker protocol). This alone removes TinySkia/Cosmic Text/image/SVG code from the worker.
3. Trim image codecs to those advertised.
4. Remove unused features/dependencies; audit `cargo bloat`.
5. Consider splitting optional capabilities into dynamic libraries only if startup trade-offs justify it.

**Expected:** 3–4× smaller binary (95 MB → ~24–32 MB), faster cold start/page-cache locality. This is the most credible 4× storage win.

**Risk:** low; verify panic/unwind and symbolization needs. Stripping symbols hurts crash backtraces; keep a separate debug artifact.

**Validation:** `ls -lh` on artifacts; run the full smoke suite; Docker image size.

---

## 15.4 P1 — Reuse and copy elimination

### Lever 4: Reuse context/client across scrape URLs

**Observation.** `WorkerConfig::new_page` creates a new `BrowserContext` per URL, which creates:

- a new `CookieJar`;
- new `OriginStorage`/IndexedDB;
- a new `ObscuraHttpClient` with a lazy reqwest client and empty connection pool/cache;
- profile resolution.

Only cookies/localStorage/history/JS state need to be isolated. The HTTP connection pool, TLS sessions and static resource cache could be shared safely with correct keying.

**Change (incremental):**

1. Share one `ObscuraHttpClient`/connection pool across URLs in a worker, while resetting cookies/storage per navigation.
2. Add a process-level resource cache for immutable, non-credentialed subresources (hashed URLs, fonts, images), scoped to the worker.
3. Keep a fresh `Page`/DOM/isolate per URL.
4. For strict isolation, make sharing opt-in (`--share-connections`) and document the cookie/cache implications.

**Expected:** 10–30% CPU (less client/context setup), fewer TCP/TLS handshakes, 20–60% fewer bytes on same-site crawls, 10–30% wall improvement on multi-URL runs.

**Risk:** medium. Cookie leakage is unacceptable; reset must be complete. Cache key must include credentials/headers; do not cache authenticated responses.

**Validation:** two-account isolation test, cookie reset test, byte counts, TLS handshake counts.

---

### Lever 5: Reuse the V8 isolate, reset the realm

**Observation.** `Page::init_js` drops the runtime and creates a new isolate/context on every navigation. The source explains why: old `window` properties/handlers leaked when only `document` was rebound.

**Change options (increasing risk):**

1. **New context in the same isolate** per document (`v8::Context` restore from snapshot), dropping the old context and all globals. This preserves the isolate's compiled code/caches while giving a fresh global. It still requires careful release of all V8 globals and no cross-context handles.
2. **Context snapshot/restore** per document (V8 supports context snapshots experimentally; deno_core may not expose it cleanly).
3. **Full runtime reuse with an explicit document-reset protocol** that deletes every global/prototype mutation, event listener and timer. Highest risk; not recommended without a complete inventory of bootstrap state.

**Expected:** 10–30% navigation CPU, lower allocator churn/RSS. The isolate baseline (platform structures) is amortized; the context restore remains.

**Risk:** **high**. A single leaked global/listener is a security bug. Requires a state-leak test suite (properties, event handlers, timers, module registry, prototype pollution, WeakRefs). Only pursue option 1 with strong evidence and a feature flag.

**Validation:** differential tests that set globals/listeners/timers in doc A and assert absence in doc B; memory soak; cross-context handle checks.

---

### Lever 6: Eliminate copies in the body pipeline

**Observation.** A document body can exist as:

1. reqwest response `Vec<u8>`;
2. `Page.response_bodies` copy (for CDP);
3. decoded `String`;
4. DOM text strings;
5. serialized output `String`.

**Change.**

- Use `Bytes`/`Arc<[u8]>` for response bodies and share between page/CDP.
- Decode in place where possible; avoid an intermediate `String` for parse (html5ever can consume a `StrTendril`/`Bytes`).
- Stream serialization to the output sink instead of building a full `String`.
- Drop the raw body after parse when CDP retention is off.

**Expected:** 15–35% peak RAM and some CPU on large pages; fewer allocator spikes.

**Risk:** medium; lifetimes/ownership across page/CDP/render. Test binary bodies, encodings, partial documents.

---

### Lever 8: Shared cross-URL cache

Covered partly by lever 4. Separate cache design:

- key by URL + content hash/ETag + request profile;
- only cache responses with explicit freshness or immutable content;
- never cache `Set-Cookie`/auth/vary-star;
- bound by bytes and entries per worker;
- use a shared `Arc` store across pages in a worker, not across processes (unless a disk cache is added).

**Expected:** 20–60% fewer bytes on crawls of a site with shared CSS/JS/images; wall improvement proportional to RTT.

**Risk:** medium; cache poisoning across contexts if keys are wrong. Start with immutable assets only.

---

### Lever 10: CDP/MCP payload size

**Observation.** CDP JSON is uncompressed over WebSocket; screenshots are base64 (4/3); network events can be huge.

**Change.**

- Enable WebSocket permessage-deflate if the client supports it (negotiated; low risk).
- Default screenshots to JPEG/quality for MCP; keep PNG for CDP parity.
- Downscale screenshots by default in MCP (`maxWidth`/`maxHeight`).
- Filter/limit `Network.*` events by default; let clients opt into bodies.
- Avoid pretty-printing JSON; serialize once.

**Expected:** 2–10× smaller screenshot/event payloads; lower CPU for large captures.

**Risk:** low; protocol compatibility must be tested with Playwright/Puppeteer.

---

### Lever 13: Scrape cold start and concurrency

**Observation.** Initial worker spawn is now parallel, but each worker still pays binary mapping/V8 init. `acquire()` spawns on demand if the pool is empty; a burst can spawn serially.

**Change.**

- Pre-spawn all workers before reading URLs (already for initial pool; ensure on-demand spawns are parallel).
- Keep a warm spare worker.
- Tune `SCRAPE_PAGES_PER_WORKER` (64) vs RSS; recycling too often pays startup, too rarely grows memory.
- Use a smaller worker binary (lever 3) to cut mapping/start time.

**Expected:** 10–40% cold-start wall on small batches; better tail latency.

**Risk:** low.

---

### Lever 15: Bounded buffers

- MCP `console_messages`: cap ring.
- CDP `network_events`: cap per page or aggregate.
- Cookie jar: per-domain count cap.
- `fetched_urls`: already capped 16,384.
- Screencast frames: drop if ack backlog.

**Expected:** bounds worst-case RAM; no average-case change.

---

## 15.5 P2 — Structural and renderer work

### Lever 7: Stack reservation and iterative traversal

The 512 MiB stack exists because parser/layout/paint/serialization can recurse deeply. Reducing recursion to explicit stacks/iterators would allow 8–64 MiB stacks, increasing connection density and reducing virtual address pressure.

**Expected:** no direct RSS win (reservation is virtual), but 8–64× lower virtual reserve per thread; enables hundreds of connections in constrained environments.

**Risk:** high; stack overflow bugs are crashes. Do it module by module with depth tests.

---

### Lever 9: Retained layout/resource reuse

Already implemented for retained styles and animation frames. Extend:

- cache `PreparedRender` across repeated screenshots of the same document;
- reuse image decodes and font databases across frames/scrolls;
- avoid re-preparing after resource-only changes (partially done);
- expose a `CaptureSession` API that owns a prepared render for a batch of captures.

**Expected:** 2–5× CPU on repeated captures/screencasts; lower latency per frame.

**Risk:** medium; stale layout. Use mutation generations and fall back on any doubt.

---

### Lever 11: Text shaping

- expand shaping template cache;
- cache measured widths per (text, font, spacing);
- avoid re-shaping unchanged inline runs across layouts;
- consider HarfBuzz parity only if Cosmic Text is the bottleneck (measure first).

**Expected:** 5–20% on text-heavy pages.

---

### Lever 12: DOM memory layout

- intern tag/attribute names (`QualName` already uses atoms via markup5ever);
- small-string optimization for attribute values/text;
- compact attribute storage (SmallVec/map) for common counts;
- arena allocation for parse-time strings;
- avoid `Vec<Option<Node>>` holes by compaction on long-lived pages.

**Expected:** 10–25% DOM RAM, some cache locality CPU.

**Risk:** medium; invasive.

---

### Lever 14: V8/GC tuning

- `--max-old-space-size` for heavy SPAs;
- young-generation sizing;
- `--optimize-for-size` trade-offs;
- expose recommended profiles in docs rather than changing defaults.

**Expected:** workload-dependent; can be large for specific SPAs, neutral/negative for others.

---

## 15.6 What will *not* deliver 4×

- **Micro-optimizing html5ever or selector matching** while V8 init and network dominate.
- **Adding more scrape concurrency** beyond remote rate limits; measured c4 is latency-bound.
- **Caching DNS** without evidence (already tested and removed).
- **Reusing one isolate across concurrent pages** without solving `!Send`; would require thread-affinity redesign.
- **GPU rasterization** as a quick win; no GPU path exists.
- **Compressing already-compressed images**; focus on format negotiation and not fetching them.
- **Promising 4× first-visit wall time**; physics says no.

---

## 15.7 Recommended roadmap

### Phase 0 — Instrument (1–2 days)

- Add phase timing spans behind an env flag.
- Capture CPU/RSS/bytes for: static HTML, SPA, screenshot, scrape c1/c4, CDP navigate.
- Establish paired A/B harness and baseline JSON.

### Phase 1 — P0 (1–2 weeks)

1. Lazy render intent (lever 1).
2. Body/event retention gating (lever 2).
3. `release-dist` + worker feature trim (lever 3).
4. Bounded buffers (lever 15).

Expected: large extraction CPU/RAM/network wins; 3–4× binary reduction.

### Phase 2 — P1 (2–4 weeks)

5. Shared HTTP client/cache across scrape URLs (levers 4, 8).
6. Copy elimination (lever 6).
7. CDP/MCP payload reductions (lever 10).
8. Scrape prewarm/tuning (lever 13).

Expected: crawl bytes/wall improvements; lower peak RAM.

### Phase 3 — High-risk/high-reward (4+ weeks)

9. Isolate/context reuse with leak tests (lever 5).
10. Stack reduction via iterative traversal (lever 7).
11. Renderer retention (lever 9), DOM compactness (lever 12).

Only proceed with a feature flag and a proven leak/parity suite.

---

## 15.8 Success criteria

| Dimension | Target | Measurement |
|-----------|--------|-------------|
| CPU (local static 140) | ≥4× vs pre-work baseline | CPU seconds, paired |
| CPU (real 40 c4) | ≥2× capacity (CPU/URL) | CPU seconds |
| RAM (HTML extraction) | ≥4× lower peak RSS | peak RSS |
| RAM (full render) | ≥1.5–2× lower | peak RSS |
| Storage | ≥3× smaller artifacts | bytes |
| Network (crawl) | ≥2× fewer bytes | byte counters |
| Wall (crawl) | ≥2× on warm/shared cache | paired wall |
| Wall (first visit) | no regression; best-effort | paired wall |

If a target is not met, report the measured ceiling and why; do not redefine the metric after the fact.

---

## 15.9 Guardrails

- Fresh-realm security tests must pass before any isolate reuse ships.
- Cookie/storage isolation tests must pass before any context sharing.
- Screenshot/layout parity tests must pass before lazy render defaults.
- CDP compatibility (Playwright/Puppeteer) must pass before payload/protocol changes.
- Binary stripping must keep a symbol archive for debugging.
- No cache without hit-rate and invalidation tests.
- No performance claim without an interleaved A/B measurement.
