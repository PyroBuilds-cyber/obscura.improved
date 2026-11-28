# 4. Memory bounds and correctness gates

These are **not timed performance benchmarks**. They are recorded because they were part
of the same changes and because a speed claim without them would be incomplete.

## Body-retention bound

**Change:** cumulative 32 MiB resident budget across cached response bodies, shared by the
Page and JS realm caches. `OBSCURA_NETWORK_BODY_BUFFER_TOTAL_BYTES` controls the total;
oldest-first eviction applies over entries, with per-body and total limits.

**What was measured:** the bound and its accounting, not a wall/CPU/RSS run.

- Prior worst case: 128 entries × 2 MiB per body = **256 MiB per page**.
- New worst case: **32 MiB per page**.
- Arithmetic: `(256 - 32) / 256 = 0.875` → **−87.5%** in the worst-case retained-body
  cap. This is a cap, not an average or a measured peak RSS.
- Focused tests: **3/3** passed for retention, eviction, and byte accounting. The CDP
  capture-gate suite also checks the `Network.getResponseBody` budget path.

The exact code is in `crates/obscura-browser/src/page.rs` and
`crates/obscura-js/src/ops.rs`; it was committed in `d569c60`.

## Capture gates

**Change:** CDP pages declare `set_render_intent(true)` at creation, so navigation keeps
image/font loading for clients that may capture; the CLI screenshot path does the same.
A body-byte accounting bug in `adopt_response_body` was fixed at the same time.

**Evidence:** test counts, not timings.

| Gate | Result |
|---|---:|
| CDP capture gates (screenshot, PDF, screencast, body retrieval) | 4/4 |
| MCP capture test with `--features render` | 1/1 |
| Full CDP suite | 212/212 |
| MCP library suite | 58/58 |
| Browser screenshot tests | 3/3 |
| JS retained-body tests | 3/3 |

Before the fix, the three CDP capture cases each observed **0 image requests**, and the
body-budget case observed **0 evictions**. After restoring eager CDP intent and fixing the
accounting, all gates passed. These are correctness results only; no speed percentage is
claimed.

## Screencast PNG and bilinear resize

**Change:** screencast PNG uses `optimize_for_speed: true`; the screenshot resize path
uses `fast_image_resize` bilinear (with the old `image` Triangle path as a fallback).
Committed in `d569c60`.

**Evidence:**

- `screencast_fast_png_encoding_preserves_rendered_pixels` — decoded pixels equal the
  legacy PNG pixels (1/1).
- `raster_resize_matches_legacy_triangle_pixels` — fast resize stays within the stated
  per-channel tolerance of the legacy Triangle resize (1/1).
- MCP slow-image capture test with `--features render` (1/1).

There is **no isolated before/after wall, CPU or byte benchmark for these two changes in
the committed record**. They are landed and pixel-parity-tested, but their performance
gain is unquantified. Do not assign them a percentage without a new capture benchmark.

## Worker orchestration

**Change:** persistent scrape workers, recycled after 64 pages, with parallel startup.
Committed in `d569c60`.

**Evidence:** worker navigation suite **12/12** (session state persists, globals reset,
separate workers do not share cookies, navigation and protocol errors are typed, transport
failure recovers) and worker readiness **4/4**. No isolated before/after throughput
benchmark for the worker pool exists in the committed record; the connection-pool set
above is about TCP reuse and is not a worker-pool speed claim.

### Phase 2.1 error isolation

**Change:** a complete worker error response is no longer treated as a dead process. The
worker returns `errorKind: navigation|protocol`; the CLI releases that healthy worker. A
stdin/stdout/EOF/malformed-response failure terminates it and retries the URL exactly once.
A timeout terminates it and fails the URL without retry. The 64-page recycle counter
counts page-level errors as well as successes.

**Evidence:** CLI unit suite **61/61** (including the release-vs-retry classification),
worker navigation **12/12**, worker readiness **4/4**. Release-binary branch smoke:

| Case | Observation |
|---|---|
| navigation error then valid page | one worker PID for both; first result error, second `OK` in 1.501 s |
| live worker killed mid-navigation | replacement worker; `Slow OK` in 2.208 s, no error in result |
| 2 s navigation timeout | exactly one HTTP request; `timeout` result in 2.006 s; no retry |

These are correctness checks, not latency benchmarks. The branch smoke ran on a local
fixture with the release binary; no throughput percentage is claimed.

## Meta-refresh gate

**Change:** a document with `<meta http-equiv="refresh">` is kept on the eager path, even
when it has no scripts/frames. The scan is attribute-based and case-insensitive.

**Evidence:** `lazy_js_and_eager_agree_on_meta_refresh_documents` passes. It asserts that
the lazy page starts JS, and that lazy and eager produce the same title and body. The
lazy-JS browser suite is **2/2**. This is a correctness gate, not a performance benchmark.

Limitation: native meta-refresh navigation is not implemented in this change; the gate
keeps such pages on the existing eager path.
