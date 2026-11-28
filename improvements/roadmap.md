# Prioritized Roadmap

This is ordered by **evidence × impact ÷ risk**, not by how interesting the change is. Each phase
ends with a decision gate: keep, revise, or reject. Do not stack expected percentages; measure each
change against the phase baseline.

---

## Phase 0 — Baseline and guardrails (1–2 days)

**Goal:** make every later number trustworthy.

- Freeze the corpus and fixture server; record the commit, toolchain, flags, and machine.
- Add a repeatable benchmark command (existing harness if suitable, otherwise a thin script) that
  runs cold and warm, with interleaved A/B and JSON output.
- Capture baseline for:
  - `crawl-50` pages/sec, total time, peak RSS;
  - `js-classic-heavy` / `js-module-heavy` DCL/load;
  - `framework-app` navigation + 100 DOM operations;
  - `image-heavy` navigation + screenshot;
  - `animation` screencast FPS/CPU/bytes;
  - single-page `scrape` cold/warm.
- Establish correctness gates (nextest, render pixel diff, CDP contract subset).

**Gate:** baseline is reproducible within a stated noise band; raw data is stored.

---

## Phase 1 — Low-risk, high-confidence wins (1–2 weeks)

### 1.1 Persistent worker pool (Experiment 01)
- Replace one-process-per-URL with N long-lived `obscura-worker` processes.
- Keep one URL in flight per worker; recycle a worker after a crash, protocol error, or N pages.
- Preserve per-URL isolation semantics at the page/realm level; do not reuse page state across URLs.

**Expected:** removes process + V8/font startup from every URL after the first per worker.
**Gate:** pages/sec and p95 improve on `crawl-50`; no cross-URL state leakage; a poisoned page cannot
take down the pool permanently.

### 1.2 V8 flags and heap sizing (Experiment 02)
- Baseline `--max-old-space-size=4096 --max-semi-space-size=4 --optimize-for-size`.
- Test removing `--optimize-for-size`; test semi-space 8/16/32/64 MiB; test old-space 2/4/8 GiB.
- Measure GC time/count, wall time, peak RSS on JS-heavy fixtures.

**Gate:** a flag set improves throughput at an acceptable RSS cost; no timeout/heap-limit regression.

### 1.3 Release build pass (Experiment 04, part 1)
- A/B `release-dist` (`opt-level="s"`, fat LTO, CGU 1) vs `opt-level=3`.
- Add a Linux PGO build for the release profile; train on the corpus, not one page.
- Add BOLT only after PGO is stable; Linux-only is acceptable if documented.
- Keep `panic="unwind"` (required by the op anti-panic protocol).

**Gate:** PGO/opt-level improves the corpus median without a correctness or binary-size surprise.
BOLT is optional and must be evaluated separately.

### 1.4 Screencast/capture fast path (Experiment 06)
- Use fast PNG (`CompressionType::Fast`, `NoFilter`) or JPEG for screencast frames; currently every
  frame is encoded with `optimize_for_speed: false` (`cdp/domains/page.rs:700`).
- Reuse a scratch `Pixmap` instead of allocating and filling a new one per frame
  (`paint.rs:3783`).
- Evaluate damage rectangles before full display-list work.

**Gate:** frames/sec or CPU per frame improves; bytes/quality tradeoff is documented; screen content
is pixel-equivalent within the chosen tolerance.

### 1.5 DNS TTL cache (Experiment 03, part 1)
- Wrap `SsrfGuardResolver` with a bounded TTL cache keyed by host, preserving the SSRF check on
  every resolution result.
- Cache positive results only, with a short TTL and a size cap; do not cache denials as success.

**Gate:** fewer DNS lookups and lower connect latency on repeated-host crawls; SSRF rejection tests
still pass.

**Phase 1 exit:** at least two of 1.1–1.5 show a statistically clear win; no correctness gate fails.

---

## Phase 2 — Hot-loop and latency work (2–4 weeks)

### 2.1 Ordered streaming script pipeline (Experiment 07)
- Fetch up to 16 scripts concurrently, but execute script *i* as soon as all scripts before it have
  executed and *i* has arrived.
- On a deadline, execute the scripts that are ready instead of discarding the entire batch.
- Preserve parser-blocking/async/defer/module ordering and `document.write` behavior.

**Gate:** DCL/load improves on `js-classic-heavy`; ordering tests pass; a slow script no longer
erases already-fetched scripts.

### 2.2 DOM bridge and selector caches (Experiment 08)
- Profile `op_dom` share on `framework-app`.
- Add fast paths for the top commands (get/set attribute, children, text, query).
- Replace string command dispatch with opcodes or dedicated ops where measurement justifies it.
- Cache `id`/class membership per element; avoid splitting `class` on every selector match
  (`obscura-dom/src/selector.rs:560`).
- Consider a small LRU for the selector parse cache instead of clear-all eviction.

**Gate:** DOM-op microbenchmark and framework fixture improve; no selector correctness or shadow-DOM
regression.

### 2.3 HTTP/2 A/B (Experiment 03, part 2)
- Enable reqwest's `http2` feature in a branch; keep HTTP/1.1 as the control.
- Test same-origin many-small-resources, cross-origin CDN, and large-file downloads.

**Gate:** choose per workload, not globally. If HTTP/2 only helps one class and hurts another, keep
HTTP/1.1 and document the result; do not enable it by default without evidence.

### 2.4 Warmup/settle policy (Experiment 07, part 2)
- Measure the real cost of the two 1 s render warmups (`page.rs:4022`, `:4048`) on slow-resource
  pages.
- Make the budget readiness-aware: return as soon as the relevant resources settle; do not wait the
  full budget for decorative assets.
- Keep a bounded maximum so a hanging resource cannot stall navigation.

**Gate:** no screenshot regressions on resource-heavy fixtures; navigation latency drops where the
warmup was the tail.

### 2.5 Module code cache (if deno_core exposes it cleanly)
- Classic scripts already have a process-wide cache; modules do not.
- Prototype source-keyed serialized compilation data for module sources, bounded and origin-scoped.
- If the API cannot safely support it, document that and stop.

**Gate:** module-heavy compile time drops; no stale-bytecode correctness issue; cache bounded.

---

## Phase 3 — Structural render and runtime work (4–8 weeks)

### 3.1 Taffy tree + `TextEngine` retention (Experiment 05)
- Keep one `TaffyTree` per page and update styles/children instead of `new_taffy_tree()` every pass
  (`dom.rs:5375`).
- Keep `TextEngine` (FontSystem, SwashCache, shape templates) across layout passes instead of
  constructing a new one per `DomLayout` (`dom.rs:5379`).
- Use Taffy's own cache semantics; resetting equal styles is cheap, but changing a leaf context
  marks ancestors dirty.

**Gate:** animation/mutation layout time drops; pixel parity holds; cache invalidation is correct
for style, font, image, and viewport changes.

### 3.2 Dense `NodeId` maps in `DomLayout`
- `NodeId` is a dense `u32` arena index (`tree.rs:8–23`), but `DomLayout` uses multiple
  `HashMap<NodeId, T>` fields (`dom.rs:319–370`).
- Prototype a `NodeMap<T>` (dense `Vec<Option<T>>` for hot per-node fields; sparse map for rare
  fields).
- Measure memory as well as time: dense maps can trade bytes for speed.

**Gate:** layout time and/or RSS improves on `static-large` and `framework-app`; no node-reuse bug.

### 3.3 Retained display list / damage rectangles
- The current painter allocates and fills the full viewport each frame; screencast relies on
  activity generation, not dirty pixels.
- Introduce a display list and dirty-rectangle union, then repaint only affected regions.
- Start with a conservative full-repaint fallback for unsupported effects.

**Gate:** screencast CPU scales with changed area, not viewport area; pixel parity on the animation
corpus.

---

## Phase 4 — Strategic architecture (quarter+)

### 4.1 Isolate/runtime reuse across navigations
- Current `init_js` deliberately drops the runtime and creates a fresh isolate per navigation to
  avoid state leakage (`page.rs:1989–2016`).
- Investigate a fresh V8 context in a reused isolate, with strict global/context cleanup and a
  security review. Do not simply re-bind `document` (the old bug is documented in the code).
- Alternatively, pool pre-created isolates/processes and accept per-page realm reset.

**Gate:** isolate setup time drops materially; adversarial cross-document state tests pass; no
security regression.

### 4.2 Per-target parallelism inside one CDP connection
- The per-connection `v8_lock` (`dispatch.rs:157`) serializes pages in one connection; multiple
  connections already scale.
- Consider routing each target to a worker process and proxying CDP, or a per-target execution
  context with a stricter scheduling model.
- This is architecture, not a micro-optimization; do it only if a real client workload is blocked
  by single-connection serialization.

**Gate:** multi-target single-connection throughput improves; event ordering and session semantics
remain correct.

### 4.3 Allocator and memory policy
- Test mimalloc/jemalloc globally, not only in `serve`.
- Keep the glibc arena tuning for `serve`; evaluate whether it is still needed with a new allocator.
- Add per-isolate/per-process memory budgets to the worker pool.

**Gate:** CPU and peak RSS improve on the crawl and animation corpora; no allocator-related crash or
leak.

---

## Suggested sequencing (if capacity is limited)

1. Worker pool.
2. V8 flags + `opt-level=3`/PGO.
3. Screencast fast encode + pixmap reuse.
4. DNS cache.
5. Ordered script streaming.
6. DOM bridge/selector fast paths.
7. Taffy/TextEngine retention.
8. Dense layout maps.
9. Module cache.
10. Damage rectangles / isolate reuse / per-target workers (only with a measured blocker).

---

## Decision log template

For every accepted or rejected item:

```text
Item:
Owner:
Baseline commit:
Experiment note:
Result (median/p95, CPU, RSS):
Correctness gates:
Decision: accept / revise / reject
Reason:
Follow-up:
```
