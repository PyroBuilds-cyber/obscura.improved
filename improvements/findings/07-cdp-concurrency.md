# 07 — CDP and Concurrency

**Verdict:** Obscura already parallelizes across CDP **connections** with a thread per connection
and a per-connection V8 lock. The gap is parallelism **inside one connection** across multiple
targets. Fix that only if a real client workload is blocked by it; the architectural cost is high.

---

## Code map

| What | Where |
|------|-------|
| Per-connection V8 lock | `crates/obscura-cdp/src/dispatch.rs:157–166` |
| Thread-per-connection server | `crates/obscura-cdp/src/server.rs` (see `docs/Architecture-overview.md`) |
| `serve --workers` supervisor | `crates/obscura-cli/src/main.rs` (serve worker mode) |
| Screencast state/backpressure | `dispatch.rs:18–45` |
| Screencast pump | `crates/obscura-cdp/src/domains/page.rs` (`pump_screencast_frames`) |
| Screencast encode | `page.rs:690–703` |
| Screenshot `optimizeForSpeed` | `page.rs:273`, `:361–366` |
| CDP Page docs | <https://chromedevtools.github.io/devtools-protocol/tot/Page/> |

The lock's own comment is important:

> Serializes V8 work within THIS connection. With the thread-per-connection server each connection
> runs on its own OS thread, so isolates never collide across connections; this per-connection lock
> keeps a connection's own nav task and command dispatch from interleaving two of its pages'
> isolates on that one thread. It is deliberately per-connection, not a process-wide lock, so
> connections run in parallel (measured ~2x at concurrency 2, ~3x at 4) instead of serializing all
> V8 on one mutex.

So “CDP is single-threaded” would be wrong. The accurate statement is:

- multiple clients/connections scale reasonably well;
- one client connection with multiple pages serializes those pages' V8 work;
- the server is not a process-per-target browser.

---

## 1. Why one connection serializes targets

V8 isolates are thread-affine and the runtime's entry stack is per-thread. `v8_lock` prevents two
tasks on the same connection thread from interleaving their isolate entries. A single Puppeteer/
Playwright connection that creates several pages will therefore run them one at a time.

Chrome's architecture solves this with multiple renderer processes: site isolation gives each
site/frame its own process, and the browser can run them concurrently
([Chromium multi-process](https://www.chromium.org/developers/design-documents/multi-process-architecture),
[site isolation](https://www.chromium.org/developers/design-documents/site-isolation)). Obscura's
`serve --workers` is a coarser version of that idea: multiple workers handle multiple connections.

### Options

1. **Document the scaling model.** If clients can open one connection per page/worker, the existing
   server may already meet the need. Measure the client's actual pattern first.
2. **Per-target worker process.** Route each target to a worker and proxy CDP. This is the Chrome-like
   model but a large change: target IDs, sessions, event ordering, and lifecycle must survive the
   proxy.
3. **Per-target execution context with a stricter scheduler.** Still thread-affine; would require
   moving a page's V8 work to a dedicated thread and marshaling commands. This is effectively a
   worker pool inside the connection.

Do not simply remove `v8_lock`; it is protecting a real thread-affinity invariant.

**Expected:** high for a single client driving many pages; near zero for one-page-at-a-time clients.
**Effort:** L–XL.
**Risk:** high (event ordering, session semantics, shutdown, target lifecycle).
**Confidence:** medium.

---

## 2. Screencast is not a general concurrency problem

The screencast path already has the right shape:

- frames are produced on a 30 Hz pump, not per mutation;
- `maxFramesInFlight` and `Page.screencastFrameAck` provide backpressure;
- idle pages are suppressed by an activity generation;
- the frame raster is resized with `fast_image_resize` when needed.

The cost is in capture/encode, not scheduling. See
[06 — Raster, screenshots, and screencast](06-raster-capture.md).

One protocol nuance: `Page.startScreencast` does **not** expose `optimizeForSpeed`; that parameter
belongs to `Page.captureScreenshot`
([CDP Page](https://chromedevtools.github.io/devtools-protocol/tot/Page/)). The screencast encoder
can still choose a faster internal path without changing the client contract.

---

## 3. Command dispatch and JSON

CDP messages are JSON. `serde_json` parsing/serialization is visible throughout the CDP types. It
may or may not be a hot path:

- a command-per-frame screencast sends base64 image data, where JSON escaping/serialization can be
  significant;
- ordinary `Runtime.evaluate`/`Page.navigate` commands are tiny.

Profile before replacing `serde_json`. If large JSON is hot, `simd-json` can be faster on large
documents but is not universally faster on small objects and requires mutable input
([serde-rs benchmark](https://github.com/serde-rs/json-benchmark),
[simd-json discussion](https://github.com/simd-lite/simd-json/issues/370)). A JSON rewrite is not a
first-line optimization.

---

## 4. Event ordering and backpressure

Any concurrency change must preserve:

- per-session event ordering;
- `Page.screencastFrame` / ack semantics;
- navigation lifecycle event order (`commit`, `DOMContentLoaded`, `load`, network idle);
- target/session routing for `Runtime.addBinding`, isolated worlds, and interception;
- shutdown behavior when a client disconnects.

These are correctness constraints, not performance details. The existing `pending_events` queue and
per-connection lock are part of that contract.

---

## 5. What is already good

- Thread-per-connection avoids a global V8 mutex.
- The per-connection lock is deliberately scoped, with a measured scaling note.
- Screencast has explicit in-flight limits and ack handling.
- CDP sessions/targets are modeled separately from pages.
- `Page.startScreencast` has idle suppression, so an idle tab does not burn CPU.

---

## Bottom line

Do not touch the concurrency model until a real client workload shows that one connection is the
bottleneck. If it does, the principled fix is per-target process isolation/proxying, not removing the
V8 lock. In the meantime, the screencast encoder is the concrete per-frame win.
