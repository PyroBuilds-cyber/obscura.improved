# 15 — Implementation blueprint

> **Purpose.** Convert the evidence into an ordered program with expected deltas, risks, gates and rollback. This is the actionable document; the rest of the set exists so it can be trusted.

---

## Principles

1. **Measure before changing.** Phase 0 is non-negotiable. Every later phase compares against its own baseline.
2. **Intent first.** The largest wins come from not doing work, not from doing it faster.
3. **One variable per experiment.** Interleaved A/B, same corpus, same build flags, same readiness condition.
4. **Correctness gates are part of the change.** A performance patch that fails parity is a bug.
5. **No additive promises.** A 30% parse win and a 30% paint win do not make 60%; they are weighted by their share.
6. **Reversibility.** Every change lands behind a feature flag or a config switch until it has survived a full corpus.

---

## Execution status (2026-11-28)

| Phase | Status | Evidence |
|---|---|---|
| 0 — Instrumentation | **Landed** | `OBSCURA_PHASE_TIMING=1` emits one `event=nav` line (`fetch`, `parse`, `js_init`, `styles`, `warmup`, `scripts`, `post_warmup`) and one `event=settle` line. Fixture: warmup 1,005,938 µs with intent vs 31 µs without. |
| 1.1 — Render intent | **Landed, verified** | Clean A/B (current tree vs same tree minus `page.rs`), 40 real URLs, c4, 3 interleaved repeats: wall 5.198 s → 2.978 s (−42.7%), CPU 4.344 s → 2.000 s (−54.0%), peak job commit 115.1 → 92.3 MB (−19.8%), 5 processes both, 40/40 tasks, 0 errors. Local slow-resource fixture: 1.531 s → 0.028 s. Rollback: `OBSCURA_RENDER_INTENT=1`. |
| 1.2 — Body retention | **Landed** | Cumulative 32 MiB resident budget in both Page and JS realm caches (`OBSCURA_NETWORK_BODY_BUFFER_TOTAL_BYTES`); oldest-first eviction over entries, per-body and total. Focused tests 3/3 pass. Prior worst case 128 × 2 MiB = 256 MiB per page. |
| 1.x — Capture-gate regression coverage | **Landed, verified** | CDP `capture_gates` covers screenshot, PDF, screencast and `Network.getResponseBody`. Before the fix the three capture cases each observed 0 image requests and the budget case observed 0 evictions. After restoring eager CDP intent + fixing body-byte accounting: 4/4; MCP 58/58; full CDP 212/212; browser screenshot 3/3; JS retained-body 3/3. |
| 1.3 — No-JS fast path | **Landed, gated** | `Page::set_lazy_js(true)` keeps a script/frame-free document in native DOM state and skips `init_js`; `fetch`/`scrape` enable it only without eval, screenshot, or Markdown. `<script>`/`<iframe>`/`<frame>`/`<meta http-equiv=refresh>` opt back in; `OBSCURA_LAZY_JS=0` restores eager init. 24-page wall: c1 0.238 → 0.042 s (5.69×), c4 0.112 → 0.053 s (2.09×). 96-page process-tree profile: c1 CPU −92.0%, peak RSS −44.1%; c4 CPU −90.3%, peak RSS −56.7%. Parity: static/scripted text, HTML, Markdown, `scrape --eval`, meta refresh; lazy tests 2/2. |
| 1.4 — Settle policy | Not started | Requires a correctness corpus for hydration timers before changing the 150 ms quiet window. |
| 2.3 — Connection pool | **Reverted, not justified** | Fresh-eyes HTTPS crawl (16 same-origin pages, document+CSS+JS = 48 requests, 6 interleaved rounds) at c1/c2: HEAD already reused one connection per worker (median accepts 1 at c1, 2 at c2; wall 0.358/0.275 s, CPU 0.180/0.164 s). The pooled per-navigation build matched accepts but was 13–16 ms slower and reset cookies/localStorage per URL. The earlier 12→1 A/B compared against an intermediate per-navigation rebuild, not HEAD. Pool API and per-nav rebuild removed; worker session semantics restored. |
| 2.1 — Worker hardening (error isolation + containment) | **Landed, verified; warm spares remain** | Worker responses now carry `errorKind`; a valid navigation/protocol error releases the healthy worker, a stdin/stdout/EOF/malformed-response failure terminates it and retries the page once, and a timeout terminates without retry. The 64-page recycle counts page-level errors. Scrape workers and multi-worker `serve` children, including respawned and recycled replacements, share one `ContainedChild` wrapper that owns a Windows kill-on-close job object; CLI suite 144/144, guarded scrape smoke 2/2, and a forced balancer kill left both worker PIDs gone. Tests: worker navigation 12/12, readiness 4/4, CLI unit 1/1, scrape retry regression 1/1 (`test-fault-injection` makes the first worker exit on navigation and asserts one fresh-worker retry). Branch smoke: navigation error + next page reused one worker PID; killed worker retried and returned `Slow OK` in 2.208 s; 2 s timeout made exactly one HTTP request and returned `timeout`. A serve supervisor now samples worker handle counts every 2 s and warns once per generation when the count grows 2048 over baseline and reaches 4096. Warm spares remain. |
| 2.2, 2.4, 3–6 | Not started | Isolate strategy, adaptive concurrency, parser/DOM, layout/raster, serialization, storage/startup. |

**Checks run:** release build with `--features render`; worker session/isolation suite 12/12 (Phase 2.1 added the typed protocol-error case); worker readiness 4/4; CLI worker-classification unit 1/1; browser `isolated_copy` 1/1 and `connection_copy` 1/1; CDP capture gates 4/4; MCP capture test with `--features render` 1/1; earlier full CDP 212/212, MCP 58/58, browser screenshot 3/3 and JS retained-body 3/3. Phase 1.3 also ran: release build with render, browser lazy-JS test 1/1, worker navigation 11/11, worker readiness 4/4, and fetch/scrape parity on static, scripted, HTML, Markdown and eval fixtures. Full browser library is 209/213 under `cargo test --test-threads=1`: four cases depend on `OBSCURA_ALLOW_PRIVATE_NETWORK`/timing and pass individually; they are test-process isolation issues, not capture failures. Full `obscura-net` is 161/162 for the same reason (the custom-CA case passes alone). `cargo nextest` is the supported runner; the latest full render,stealth gate ran 3111/3111 with 5 skipped. Scrape and serve containment share one `ContainedChild` wrapper: CLI suite 144/144, guarded scrape smoke 2/2 with 0 errors, verbose assignment check clean, and a forced balancer kill left both workers gone. Retry regression: `cargo test --release -p obscura-cli --test scrape_retry --features render,test-fault-injection` 1/1.

---

## Phase 0 — Instrumentation and baseline (1 week)

**Goal:** make every number in this dossier either measured or deleted.

| Item | Detail |
|---|---|
| Phase timers | Per-page: dns, connect, tls, ttfb, transfer, parse, style, layout, js_compile, js_exec, paint, encode, settle |
| Counters | bytes_in, nodes, rules, scripts, isolates, connections, cache hits/misses, GC count/pause |
| Resource sampling | CPU user/kernel, peak RSS, page faults, effective clock |
| Corpus | local 140, real 40, static-large, js-classic-heavy, js-module-heavy, framework-app, image-heavy, animation, screenshot-dpr |
| Harness | one command, JSON out, interleaved A/B/A/B, 10 runs + 2 warmups |
| Baseline | commit, toolchain, flags, env, machine state |

**Gate:** baseline reproducible within the stated noise band; raw samples stored.

**Deliverable:** `OBSCURA_PHASE_TIMING=1` output, a benchmark script, and a baseline JSON per corpus.

---

## Phase 1 — Stop doing invisible work (2–3 weeks, highest value)

### 1.1 Render intent

- Detect whether the caller needs pixels (screenshot, PDF, screencast, render-mode navigation) or only DOM/text.
- Skip CSS cascade, layout, paint, resource warmup and font loading when not needed.
- Keep a conservative fallback: if the caller asks for geometry or a screenshot later, render then.

**Expected:** 30–60% of CPU on scrape/extract paths; 0% risk to render paths.
**Gate:** text/DOM output parity; screenshot corpus unchanged.

### 1.2 Response-body retention gate

- Retain bodies only when a feature needs them (interception, `--dump original`, cache revalidation).
- Default to streaming decode and drop after parse.

**Expected:** 10–40% lower RSS on large pages; fewer copies.
**Gate:** interception/fulfill tests; cache hit behaviour.

### 1.3 No-JS fast path

**Landed (2026-11-28), gated.** A page can opt into lazy V8 with `Page::set_lazy_js(true)`. On navigation, a document with no `<script>`, `<iframe>`, `<frame>` or `<meta http-equiv="refresh">` keeps its parsed `DomTree` in native state and never calls `init_js`; `with_dom`, title, URL, HTML/text/links/assets/cookies and network idle all work without a realm. Any script, frame or refresh directive opts that navigation back into the full path, so analytics and refresh pages are not silently stripped. The refresh scan is attribute-based and case-insensitive; it deliberately does not rely on CSS's case-insensitive selector flag. `fetch` and `scrape` enable lazy mode only when the caller did not request `--eval` or a screenshot, and `fetch --dump markdown` stays eager because its serializer is JavaScript. `OBSCURA_LAZY_JS=0` restores eager init without rebuilding.

The native path intentionally does not fetch or apply author CSS; outputs that need style state (computed style, screenshot, Markdown) stay on the realm path. `<base href>` resolution now uses `with_dom`, so relative URLs still honour the document base without V8.

**Measured — wall:** local fixture, 24 script-free pages, 4 interleaved rounds. Concurrency 1 median wall 0.2383 → 0.0419 s (5.69×); concurrency 4 median 0.1116 → 0.0533 s (2.09×). Both returned 24/24 pages with identical titles and request counts. A single lazy c1 round hit a 1.57 s cold outlier; medians exclude it.

**Measured — CPU and RSS:** 96 script-free pages from the same fixture, 4 interleaved rounds, c1/c4, same release binary with only `OBSCURA_LAZY_JS=1` versus `0`. CPU is user+kernel across the main process and all workers; peak RSS is the sampled sum of `WorkingSetSize` across that tree every 10 ms.

| Concurrency | Metric | Eager | Lazy | Change |
|---|---|---:|---:|---:|
| 1 | wall | 0.7588 s | 0.0851 s | −88.8% |
| 1 | CPU | 0.7812 s | 0.0625 s | −92.0% |
| 1 | peak RSS | 31.9 MB | 17.9 MB | −44.1% |
| 4 | wall | 0.2606 s | 0.0675 s | −74.1% |
| 4 | CPU | 0.8828 s | 0.0859 s | −90.3% |
| 4 | peak RSS | 101.1 MB | 43.8 MB | −56.7% |

All 96 URLs completed with title `pool` and zero task errors in every measured run. The resource profile is on the same static fixture, not a remote corpus.

**Parity:** static and scripted text, HTML, Markdown, `scrape --eval`, and meta-refresh lazy-vs-eager all agree. The browser lazy-JS suite passes 2/2, including `lazy_js_and_eager_agree_on_meta_refresh_documents`.

**Gate:** DOM/text parity on the fixture corpus, including the meta-refresh gate; explicit fallback tests. **Rollback:** `OBSCURA_LAZY_JS=0`.

### 1.4 Settle policy

- Replace fixed warmups with readiness-aware waits (network idle, fonts ready, no pending tasks), bounded by a maximum.
- Return as soon as the requested output is stable.

**Expected:** up to 2 s off worst-case render navigation; page-dependent.
**Gate:** screenshot parity on resource-heavy fixtures.

---

## Phase 2 — Amortize the fixed costs (2–4 weeks)

### 2.1 Worker pool hardening

**Landed (2026-11-28), error isolation.** The worker response now carries an
`errorKind` (`navigation` or `protocol`). The CLI keeps a worker after a complete JSON
error response: the page failed, but the process is healthy, so it is released back to
the pool and the next URL reuses it. A stdin/stdout write or read failure, EOF, or a
malformed response means the worker is no longer safe; it is terminated and the page is
retried exactly once on a fresh worker. A timeout is different: the worker may be stuck
in native code, so it is terminated and the page fails with `timeout`, with no retry.
The 64-page recycle counter now counts both successful pages and page-level errors,
because both consumed the worker's page state.

**Measured:** release binary, local fixture. A navigation error followed by a slow good
page kept one worker PID and returned the good page in 1.501 s. Killing the live worker
mid-navigation produced one transport failure, a replacement worker, and `Slow OK` in
2.208 s. A 2 s timeout made exactly one HTTP request, returned `timeout` in 2.006 s, and
did not retry. Tests: worker navigation 12/12, readiness 4/4, CLI classification unit
1/1.

**Landed (2026-11-28), scrape containment:** `ScrapeWorker` now owns a
`ContainedChild` wrapper around a Windows job object with
`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`; the worker is assigned after spawn. Dropping the
wrapper closes the job and terminates it plus descendants instead of relying only on the
direct-child `kill_on_drop`. Creation and kill-on-close tests pass; a guarded two-URL
scrape returns 2/2 with zero errors, and a verbose one-URL scrape emits no assignment
warning. Job creation or assignment failure is logged and falls back to `kill_on_drop`;
it is not silently treated as protected. The same wrapper now serves both scrape and
serve workers.

**Landed (2026-11-30), serve containment:** every multi-worker `serve` child now spawns
through `ContainedChild`, which owns the same kill-on-close job. The initial workers,
workers respawned after an unexpected exit, and recycled replacements all use that path.
A forced `TerminateProcess` of the balancer with two live workers left both worker PIDs
terminated. CLI suite 144/144, including the wrapper, sampler and alarm boundaries.

**Landed (2026-11-30), handle-leak alarm:** each serve supervisor samples its worker's
handle count every 2 s (Windows kernel handles, Linux open file descriptors) and logs one
warning per worker generation when the count is at least 4096 and has grown by 2048 over
the startup baseline. This is an alarm, not a recycle; a busy worker may legitimately open
handles. The baseline resets on respawn and recycle. `handle_count_of_self_is_readable` covers
the sampler and `handle_alarm_requires_floor_and_growth` covers both boundaries; the CLI
suite is 144/144.

**Remaining:** warm-spare workers. The serve smoke verifies direct worker children, not a
separately counted grandchild tree.

**Gate:** a poisoned page cannot take down the pool; no cross-URL state.

### 2.2 Isolate strategy

- Default: warm worker + fresh isolate per URL (strong isolation).
- Experiment: fresh context in a reused isolate, behind `OBSCURA_REUSE_ISOLATE=1`.
- Measure context creation vs isolate creation vs teardown.

**Expected:** 1–3 ms/URL with isolate reuse; 0.2–1 ms with context reuse.
**Gate:** adversarial cross-document tests (globals, timers, DOM refs, prototype pollution).

### 2.3 Connection and session pool

- One client per worker, keyed by origin + proxy + TLS config.
- Reuse TCP/TLS across URLs; persist session tickets where safe.
- Do not reuse across different proxy exits or fingerprint profiles.

**Expected:** 1.5–2.5× on multi-URL-per-host crawls.
**Measured:** 1.00× against HEAD on the HTTPS crawl; HEAD already reuses one
connection per worker. The 1.5–2.5× expectation was based on a baseline that
rebuilt contexts per URL, which was itself the regression.
**Gate:** cookie/origin isolation tests; proxy identity tests.

**Fresh-eyes review (2026-11-27, supersedes the earlier 12→1 result):** the
earlier A/B baseline was built from an intermediate worker that rebuilt
`BrowserContext`/`Page` per navigation, so it could not reuse a connection.
HEAD already keeps one context and one page per pooled worker, and therefore
one `reqwest::Client`; a direct worker probe showed **1 TCP accept across two
navigations** and cookies/localStorage surviving navigation. Rebuilding per
navigation was the regression, not the thing a pool fixed.

On a local CA-signed HTTPS/1.1 keep-alive fixture (16 same-origin pages, each
with a document, CSS and JS = 48 requests), six interleaved rounds after one
warmup:

| build | c=1 accepts | c=1 wall | c=1 CPU | c=2 accepts | c=2 wall | c=2 CPU |
|---|---|---|---|---|---|---|
| HEAD (reuse) | 1 | 0.358 s | 0.180 s | 2 | 0.275 s | 0.164 s |
| pooled per-nav | 1 | 0.371 s | 0.180 s | 2 | 0.291 s | 0.156 s |
| no-pool per-nav | 16 | 0.399 s | 0.180 s | 16 | 0.293 s | 0.188 s |

The pool only closes the gap created by rebuilding contexts. Against HEAD its
accepts are identical, but it is 13 ms slower at c1 and 16 ms slower at c2
(rebuilding the context/page has a cost); CPU is within noise. It also loses
same-origin cookies and localStorage between URLs.
The public `ConnectionPool`/`with_shared_pool` API and the per-navigation
rebuild were removed. A worker is one session per process, matching HEAD;
isolation is between workers, not between sequential navigations.

### 2.4 Adaptive concurrency

- Start at `min(cores, 8)`, adjust on p95 latency and RSS.
- Backpressure the producer when the queue is full.

**Expected:** 1.2–1.5× under variable latency; fewer OOM kills.
**Gate:** no starvation; bounded queue; deterministic shutdown.

---

## Phase 3 — Parser, DOM and CSS (4–8 weeks)

### 3.1 Streaming extraction

- Implement text/links/markdown extraction over a streaming tokenizer (lol-html class) without a full DOM.
- Keep the DOM path for selectors/screenshots.

**Expected:** 5–10× on extraction paths.
**Gate:** parity with DOM-based extraction on a fixture corpus, including entities and malformed HTML.

### 3.2 Faster parser / arena DOM

- Evaluate lexbor (FFI) or a Rust parser with a compatible tree builder.
- Move to arena nodes with interned names, children in `SmallVec`, attributes in side arrays.
- Keep the cycle guards and descendants cap.

**Expected:** 2–4× parse time, 2–4× DOM memory.
**Gate:** HTML5 tree-construction conformance; mutation invariants.

### 3.3 Selector engine

- Key-selector rule map (id/class/tag).
- One-hash Bloom filter over ancestors.
- Class-token interning and per-element class bitset.
- Invalidation sets for common mutations; correct `:has()` handling.

**Expected:** 2–5× style matching.
**Gate:** selector conformance; `:has()`/`nth-child(of)` tests; no quadratic blowup on adversarial pages.

### 3.4 Typed DOM bridge

- Replace string commands with opcodes and interned ids.
- Use `#[op2(fast)]`/`v8::CFunction` where possible.
- Keep `catch_unwind` around the op boundary.

**Expected:** 3–5× bridge, 3–10% end-to-end on framework pages.
**Gate:** DOM API conformance; panic-safety tests.

---

## Phase 4 — Rendering (4–8 weeks)

### 4.1 Retain layout state

- One `TaffyTree` and `TextEngine` per page; update instead of rebuild.
- Correct invalidation for style, font, image, viewport.

**Expected:** 2–5× on mutation/animation layout.
**Gate:** pixel parity; layout conformance.

### 4.2 Retained display list + damage rects

- Record display items, retain across frames, merge changed items.
- Dirty-rect raster; full repaint fallback for filters/3D/video.

**Expected:** 2–5× paint on small changes; >10× on cursor/text updates.
**Gate:** pixel parity on animation corpus; scroll/fixed/sticky tests.

### 4.3 Capture fast path

- `CompressionType::Fast` + `NoFilter` for PNG; JPEG/WebP for screencast.
- Reuse pixmap and encoder state.
- SIMD base64.

**Expected:** 3–6× encode.
**Gate:** visual quality threshold documented; byte-size trade-off recorded.

### 4.4 Rasterizer evaluation

- Benchmark Vello CPU vs tiny-skia on the screenshot corpus.
- Keep tiny-skia fallback; feature-flag the switch.
- GPU path only for large/repeated frames.

**Expected:** 2–6× raster for large geometry.
**Gate:** pixel parity; memory ceiling; no GPU-only dependency.

---

## Phase 5 — Build, allocator and startup (2–3 weeks)

1. `target-cpu=znver4` with runtime dispatch for hot kernels.
2. PGO trained on the mixed corpus.
3. BOLT where available (optional).
4. mimalloc global allocator; measure RSS and CPU.
5. Strip symbols; feature-gate stealth/render; evaluate `icu4x` subsets.
6. Compile the bootstrap shim into the snapshot or code-cache it.
7. Reduce default stack reservations.

**Expected:** 10–25% CPU, 2× binary size, 2–3× warm start.
**Gate:** full test suite; obstacle course 33/33; no panic/ABI regression.

---

## Phase 6 — Network (3–6 weeks, lowest wall-clock return)

1. HTTP/3 client with TCP fallback (only if proxies support UDP).
2. Persistent TLS sessions and 0-RTT for idempotent GETs.
3. DNS cache at pool scope, measured on a many-host corpus.
4. Request scheduler with urgency (document, CSS, blocking JS first; images later).
5. Conditional requests and immutable caching.
6. Compression preference (`br`, `zstd`) and decompression buffers.

**Expected:** 1.2–2× on new-origin-heavy crawls; 1.05–1.2× on single pages.
**Gate:** proxy compatibility; no cross-origin reuse; replay-safety tests.

---

## Sequencing and expected cumulative effect

| After phase | Local wall | Local CPU | Real wall | RSS | Binary |
|---|---|---|---|---|---|
| Baseline | 5.7 ms | 8.5 ms | 123 ms | 30 MB | 99 MB |
| P0–P1 | 4.0 ms | 6.0 ms | 120 ms | 25 MB | 99 MB |
| P2 | 3.2 ms | 5.2 ms | 116 ms | 22 MB | 99 MB |
| P3 | 2.8 ms | 4.2 ms | 113 ms | 16 MB | 99 MB |
| P4 | 2.6 ms | 3.8 ms | 112 ms | 15 MB | 99 MB |
| P5 | 2.4 ms | 3.2 ms | 111 ms | 14 MB | 50 MB |
| P6 | 2.3 ms | 3.1 ms | 105 ms | 14 MB | 50 MB |

These are **projections**, not measurements. The local column reaches ~2.5×; the real column ~1.17×. A 4× local result requires Phase 1.1–1.3 to remove most per-page work, which is plausible for extraction workloads and not for full rendering.

---

## Do not do

- Do not switch `panic` to `abort`.
- Do not remove the V8 watchdog or the CLI hard deadline.
- Do not share cookies, caches or connections across proxy identities.
- Do not enable 0-RTT for non-idempotent requests.
- Do not vectorize pointer chases or add threads to bandwidth-bound stages.
- Do not enable huge pages as a default (privilege requirement).
- Do not bulk-format the tree.
- Do not claim a gain without a paired measurement and a correctness gate.

---

## Rollback plan

Every phase lands behind a flag or a build feature. If a gate fails:

1. Disable the flag, keep the code.
2. Record the failure and the measurement in the ledger.
3. Re-run the phase baseline to confirm the system is back to its prior state.
4. Only delete the code after the cause is understood.

The dossier's ledger (`_live/events.ndjson`) is the audit trail; the brain journal is the durable memory.
