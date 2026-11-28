# 04 — Page Load and Script Pipeline

**Verdict:** external scripts are fetched with good concurrency, but **execution waits for every
fetch**, and a deadline discards the whole batch. On script-heavy pages this adds avoidable latency
and can lose work. The render-mode warmups can also add up to ~2 seconds in the worst case.

---

## Code map

| What | Where |
|------|-------|
| `execute_scripts` entry | `crates/obscura-browser/src/page.rs:2447` |
| Script deadline (default 30 s) | `page.rs:2466–2471` |
| Fetch futures, 16 concurrent | `page.rs:2660–2740` |
| Wait for all fetches | `page.rs:2736–2745` (`collect::<Vec<_>>()`) |
| Deadline returns empty results | `page.rs:2745–2753` |
| Fetched map and ordered execution | `page.rs:2755–2800`, `:2967–3005` |
| Pre-DCL resource warmup (1 s) | `page.rs:4015–4022` |
| Post-script resource warmup (1 s) | `page.rs:4040–4048` |
| `prepare_screenshot_resources` | `page.rs:4444–4485` |

---

## 1. All-fetch-before-any-execute

The pipeline builds one future per external script, runs them with `buffer_unordered(16)`, and then
collects **all** results before executing the first script. That is simpler than browser semantics,
but it means:

- a slow script at index 0 delays execution of every later script, even if they arrived quickly;
- a slow script at index 50 delays the whole batch;
- the page's first paint/interactive work waits on the slowest fetch in the set.

Real browsers block parsing at a parser-blocking script and execute it as soon as it is available;
they do not wait for later scripts. The current design already parses the entire document before
this phase, so exact parser semantics are not preserved anyway. An ordered streaming pipeline is a
better fit:

```text
spawn fetches for up to 16 scripts
for i in 0..N:
    await script i (or its failure)
    execute script i
    spawn the next not-yet-started fetch
```

This preserves execution order while overlapping fetch and execution. It also naturally supports
`async`/`defer`/module ordering if the scheduler keeps separate queues.

### Deadline behavior

On timeout, the code logs and uses `Vec::new()`, discarding **all** successful fetches, not just the
slow ones. The subsequent execution loop then has nothing for any script. That is worse than
executing what is ready. A streaming pipeline can execute all completed scripts in order and skip
only the missing tail.

### Expected impact

- **Hypothesis:** 10–40% lower DCL/load on script-heavy pages with one slow script; smaller on
  uniformly fast pages.
- **Correctness:** avoids dropping already-fetched scripts on deadline.
- **Effort:** M.
- **Risk:** medium; ordering, `document.write`, async/defer, and module interactions are subtle.

**Experiment:** [07 — Ordered script streaming](../experiments/07-script-streaming.md).

---

## 2. Render warmups can dominate slow-resource navigation

In render builds, navigation calls `prepare_screenshot_resources(1000)`:

- after styles/scripts are registered and before DOMContentLoaded (`page.rs:4015–4022`);
- again after scripts (`page.rs:4040–4048`).

The function is not a blind sleep: it returns early when there are no pending resources, and it
wakes on completion. That is good. But for a page with a slow image/font, it can wait up to the full
budget **twice**, adding up to ~2 seconds before `load`/`networkidle` returns. A screenshot-oriented
warmup is useful for capture readiness, but it should not silently become a navigation latency tax
for callers that only want the DOM or text.

### What to change

- Make the budget readiness-aware per resource class: wait for render-critical images/fonts, not
  decorative ones.
- Lower the default for non-capture flows, or make it explicit in the API.
- Keep a hard cap so a hanging resource cannot stall forever.
- Measure the actual wait distribution; many pages return immediately.

**Expected:** page-dependent; up to ~2 s worst case, likely tens of ms on ordinary pages.
**Effort:** S.
**Risk:** low, but screenshot completeness can regress if the budget is cut blindly.
**Confidence:** high that the code can wait; medium on how often it does.

---

## 3. Resource discovery and duplicated work

The page warms render resources before scripts because scripts can synchronously flush layout via
`getComputedStyle`, geometry, ResizeObserver, or IntersectionObserver; without pre-seeding, the
renderer's synchronous loader can pin V8 and make framework startup slow. This is a thoughtful
optimization and should be kept.

The second pass exists because scripts can create responsive images, inline styles, and `@font-face`
rules after the first pass. The cache filters known resources, so ordinary pages pay an inexpensive
scan. Do not remove the second pass without a replacement; instead, measure its incremental cost and
avoid re-waiting on resources that are already known.

---

## 4. Module budget and code cache

The module path has its own budget, shortened for non-SPA pages and full for empty-shell SPAs. That
is a reasonable heuristic. The missing piece is module code caching (see
[01 — Runtime](01-runtime-and-process.md) and [Experiment 02](../experiments/02-v8-flags-code-cache.md)).

Module evaluation is also bounded by a V8 watchdog because synchronous top-level work can pin the
thread. Keep that watchdog; do not trade a hang for a benchmark win.

---

## 5. Settle and `wait_until`

`navigate` defaults to `Load`; `networkidle0/2` add explicit waits. The CLI has an adaptive settle
path, and `settle_runtime_for_duration` runs the event loop for a requested duration. The main risk
is not the code but the policy: callers often ask for “load” and then settle for a fixed time. The
benchmark must state which readiness condition it measures, and the product should expose a
capture-ready distinction rather than making every navigation pay for screenshot readiness.

---

## Bottom line

The highest-value page-load change is **ordered streaming execution** with a deadline that keeps
completed scripts. The second is **making render warmup a capture concern, not an unconditional
navigation tax**. Both need latency measurements at DCL, load, and capture-ready separately.
