# Experiment 07 — Ordered Script Streaming

## Hypothesis

Executing each external script as soon as it and all earlier scripts are ready reduces DCL/load
latency on script-heavy pages, and avoids discarding all fetched scripts when one fetch hits the
deadline.

## Current behavior

`execute_scripts_with_module_budget`:

- builds fetch futures for external scripts (`page.rs:2660–2735`);
- runs up to 16 concurrently with `buffer_unordered(16)`;
- waits for **all** of them via `collect::<Vec<_>>()` (`:2736–2745`);
- on timeout, uses `Vec::new()`, discarding every successful result (`:2745–2753`);
- then executes scripts in document order (`:2967–3005`).

A slow script therefore delays every later script, and a deadline can erase the whole batch.

## Design

### Ordered streaming

```text
queue = scripts in document order
inflight = BTreeMap<index, future>
next_to_execute = 0
start up to 16 fetches from the front

while next_to_execute < N:
    if inflight has next_to_execute:
        await it (with the global deadline)
        execute it, handling document.write/async/defer/module rules
        next_to_execute += 1
        start more fetches to keep 16 in flight
    else:
        await the earliest in-flight completion
```

Key properties:

- fetch/execute overlap;
- execution order is unchanged;
- a slow script only blocks scripts **after** it, as in a browser;
- failures can be represented as “missing” without discarding other results.

### Deadline behavior

- At the deadline, execute the longest ready prefix; skip the missing tail with a warning.
- If script 0 is missing, nothing after it can execute (order), but already-fetched scripts should
  remain available for a retry/extension if the API allows.
- Do not turn a timeout into “all scripts missing.”

### Ordering rules to preserve

- classic parser-blocking scripts execute in document order;
- `async` scripts may execute when ready, but their relative order is not guaranteed;
- `defer` scripts execute after parsing, in order;
- module graphs have their own dependency order and budget;
- `document.write` can insert parser-blocking work; keep the existing drive loop;
- `readyState` must be `"loading"` while parser-discovered scripts execute.

The current code already distinguishes parser-blocking, load-delaying, and post-parse scripts. The
streaming scheduler should reuse those queues rather than flattening everything into one list.

## Protocol

- Fixture `js-classic-heavy` with a deliberate slow script at position 0, middle, and last.
- Variants: control; streaming; streaming + deadline keeps ready prefix.
- Measure: DCL, load, first script execution time, total script phase, CPU, bytes.
- Add a correctness fixture where scripts append ordered markers and `document.write` inserts a
  later script.

## Acceptance

- ≥15% lower DCL/load on at least one script-heavy fixture, with no ordering regression.
- On a deadline, every script that was ready and whose predecessors executed is executed.
- Parser-blocking/async/defer/module/`document.write` tests pass.
- The 16-connection bound and resource callbacks are preserved.

## Risks

- Browser script semantics are subtle; a faster scheduler that changes order is a correctness bug.
- Cancellation: a navigation abort must drop in-flight fetches without leaking tasks.
- Interception callbacks and network events must still fire once per script, in order.
- Module evaluation can pin V8; keep the watchdog.

---

## Part B — Warmup budget

### Hypothesis

The two 1 s render warmups (`page.rs:4022`, `:4048`) are usually cheap because
`prepare_screenshot_resources` returns early, but they can be the tail on slow-resource pages.

### Protocol

- Fixture with one image that responds after 0/100/500/1500 ms; and with no images.
- Measure navigation time to load and to screenshot-ready, with warmup 0/100/500/1000 ms.
- Compare a readiness-aware policy: return when render-critical resources settle, with a hard cap.

### Acceptance

- No screenshot completeness regression on the resource-heavy fixture.
- Navigation latency drops where the warmup was the tail.
- A hanging resource never blocks beyond the cap.

## Expected

Streaming: medium–high on script-heavy pages, low on static pages. Warmup: page-dependent, up to
~2 s worst case; often near zero. Both need separate DCL/load/capture measurements.
