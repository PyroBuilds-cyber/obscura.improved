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
worker navigation **12/12**, worker readiness **4/4**. The retry path now has an
automated regression test rather than only a smoke run: `tests/scrape_retry.rs`
uses the `test-fault-injection` feature to make the first worker exit during its
first navigation, then asserts the CLI starts a fresh worker, returns the page,
and reports no error (**1/1**). Command:

```bash
cargo test --release -p obscura-cli --test scrape_retry \
  --features render,test-fault-injection
```

Release-binary branch smoke:

| Case | Observation |
|---|---|
| navigation error then valid page | one worker PID for both; first result error, second `OK` in 1.501 s |
| live worker killed mid-navigation | replacement worker; `Slow OK` in 2.208 s, no error in result |
| first worker exits on navigation (regression test) | fresh worker serves the page; `RetrySuccess`, no error; **1/1** passed |
| 2 s navigation timeout | exactly one HTTP request; `timeout` result in 2.006 s; no retry |

These are correctness checks, not latency benchmarks. The branch smoke ran on a local
fixture with the release binary; no throughput percentage is claimed.

### Scrape worker job containment

**Change:** each `ScrapeWorker` owns a `ContainedChild` wrapper around a Windows job
object configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` and assigned to the worker PID
after spawn. Dropping the wrapper closes the job, so the direct child and its descendants
are terminated even if the pool is dropped or panics. Unix keeps the existing
`kill_on_drop` behavior. Job creation or assignment failure logs a warning and falls back
to `kill_on_drop`; it is not treated as protected. Serve workers use the same wrapper.

**Evidence:**

| Gate | Result |
|---|---:|
| Job object creation, unit test | 1/1 |
| Assigned live child is reaped after job close, unit test | 1/1 |
| Guarded local scrape, two fixture URLs | 2/2 results, 0 task errors |
| Verbose guarded scrape, assignment warning check | exit 0, no warning |
| CLI suite after unifying scrape and serve ownership | 144/144 |

Command for the focused tests:

```text
cargo nextest run --release -p obscura-cli --features render,stealth job::tests
```

This is a containment correctness gate, not a performance benchmark. The kill-on-close
test verifies that a live assigned child is reaped after the job handle closes; it does
not separately count grandchildren in a live process tree.

### Serve worker job containment

**Change:** multi-worker `serve` now spawns every worker through `ContainedChild`, which
owns the same kill-on-close job as `ScrapeWorker`. Initial workers, workers respawned
after an unexpected exit, and recycled replacements all use that wrapper. Dropping the
wrapper, including when the balancer is terminated without unwinding, closes the job and
kills the worker plus descendants.

**Evidence:**

| Gate | Result |
|---|---:|
| Job object creation, unit test | 1/1 |
| Assigned live child is reaped after job close, unit test | 1/1 |
| `ContainedChild` spawn, job ownership and reap, unit test | 1/1 |
| Forced `TerminateProcess` of a two-worker balancer | both worker PIDs gone within the 5 s bound |
| Guarded two-URL scrape through the unified wrapper | 2/2 results, 0 task errors |

Command for the focused tests:

```text
cargo nextest run --release -p obscura-cli --features render,stealth job::tests
```

The forced-kill smoke started `obscura serve --workers 2`, read the two direct worker
PIDs, killed the balancer with `Stop-Process -Force`, and polled until both workers were
absent. This is a containment correctness check, not a performance benchmark. It does not
separately count grandchildren created by a serve worker.

### Serve worker handle-leak alarm

**Change:** each serve supervisor samples its worker's handle count every 2 s. Windows
uses `GetProcessHandleCount`; Linux counts `/proc/<pid>/fd` entries. A single warning is
emitted per worker generation when the count reaches 4096 and has grown by at least 2048
over the startup baseline. The baseline resets on respawn and recycle. This is an alarm,
not a recycle policy: a busy worker can legitimately open many handles.

**Evidence:** `pool::tests::handle_count_of_self_is_readable` and
`pool::tests::handle_alarm_requires_floor_and_growth` pass, and the full `obscura-cli`
package suite is **144/144**. The boundary test covers 4095/4096 and growth of
2047/2048; no threshold-crossing live workload was run.

## Meta-refresh gate

**Change:** a document with `<meta http-equiv="refresh">` is kept on the eager path, even
when it has no scripts/frames. The scan is attribute-based and case-insensitive.

**Evidence:** `lazy_js_and_eager_agree_on_meta_refresh_documents` passes. It asserts that
the lazy page starts JS, and that lazy and eager produce the same title and body. The
lazy-JS browser suite is **2/2**. This is a correctness gate, not a performance benchmark.

Limitation: native meta-refresh navigation is not implemented in this change; the gate
keeps such pages on the existing eager path.
