# 01 — Runtime, Isolates, and Process Lifecycle

**Verdict:** the largest avoidable cost in crawl-style workloads is that each URL gets a fresh OS
process, and each navigation gets a fresh V8 isolate. Process reuse is low risk and should be done
first. Isolate reuse is a bigger, riskier second step.

---

## Code map

| What | Where |
|------|-------|
| One worker process per URL | `crates/obscura-cli/src/main.rs:2042` (`run_parallel_scrape`) and the `TokioCommand::spawn` around `:2058` |
| Worker protocol supports multiple commands | `crates/obscura-cli/src/worker.rs:8–71` (navigate/evaluate/title/dump/shutdown), one `Page` reused at `:75` |
| Fresh runtime per navigation | `crates/obscura-browser/src/page.rs:1989–2016` (`init_js` drops `self.js`, then `with_base_url_and_proxy`) |
| Isolate creation serialization | `crates/obscura-js/src/runtime.rs:48–50` (`ISOLATE_CREATE_LOCK`; allows two concurrent restorations) |
| Embedded startup snapshot | `crates/obscura-js/src/runtime.rs:46` |
| Classic script code cache | `crates/obscura-js/src/runtime.rs:62–98` (32 MiB / 64 entries, source-keyed, origin-partitioned) |
| Default V8 flags | `crates/obscura-cli/src/main.rs:364–365` |
| Release profile | `Cargo.toml:69–74` (`release-dist`: `opt-level="s"`, fat LTO, CGU 1) |

---

## 1. One process per URL

`run_parallel_scrape` maps every URL to a fresh `obscura-worker` child, writes one `navigate`
command, optionally one `evaluate`, then sends `shutdown` and waits. The worker itself is already a
line-oriented, multi-command server: it constructs one `BrowserContext` and one `Page` and loops over
commands (`worker.rs:75–190`). The pool is therefore mostly a scheduling change, not a new protocol.

### Why it matters

A new process pays for, at minimum:

- OS process creation and dynamic linking;
- Tokio runtime and tracing setup;
- `BrowserContext`/font/static initialization;
- V8 platform startup and snapshot deserialization;
- cold per-process caches (DNS, connection pool, classic-script bytecode cache).

The V8 snapshot and classic code cache are process-wide; a fresh process cannot benefit from the
previous page's warm cache. External measurements show that V8 cold start is dominated by code
cache rather than the runtime snapshot for a realistic worker bundle
([OpenWorkers](https://openworkers.com/blog/anatomy-of-a-v8-cold-start)), and multi-process browsers
pay a measurable process-creation penalty that is amortized across tabs/pages
([Google Research](https://research.google.com/pubs/archive/34924.pdf)).
Those numbers are not Obscura numbers; the mechanism is what matters.

### What to change

- Start `N = concurrency` workers once.
- Maintain a queue of URLs; each idle worker takes the next URL.
- Send repeated `navigate` (and `evaluate`) commands over the same stdin/stdout.
- Recycle a worker on protocol error, timeout, crash, or after a configurable page count.
- Keep one page in flight per worker; do not multiplex URLs into one `Page` concurrently.
- Preserve the existing per-URL isolation boundary: `Page::navigate` already resets the runtime and
  document, so process reuse does not imply document-state reuse.

### Expected impact

High on `crawl-50` and any many-small-page workload. The gain is bounded by per-page work: for a
large SPA the process startup is noise; for a 100 ms static page it can be a large fraction.

### Risks

- A worker that panics or hangs must not poison the pool; use a per-URL deadline and respawn.
- Stdout framing must remain line-delimited and unbuffered; a partial line must not deadlock.
- Environment (`OBSCURA_PROXY`, stealth, robots, UA) is currently per child; set it once per worker.
- Memory grows with N workers; cap N and add a memory budget.

**Experiment:** [01 — Worker pool](../experiments/01-worker-pool.md).

---

## 2. Fresh isolate per navigation

`init_js` intentionally drops the old runtime before creating a new one. The comment explains the
security reason: reusing the isolate and only re-binding `globalThis.document` left prior
`window.onload`, custom properties, and event handlers alive, enabling cross-document state
attacks. That decision is correct and must not be undone casually.

The cost is that every navigation repeats isolate construction and snapshot restoration. The
`ISOLATE_CREATE_LOCK` limits concurrent creations to two, which protects peak memory but also means
a highly concurrent `serve` can queue behind isolate creation.

### Options, in increasing risk

1. **Process reuse only** (recommended first): keep the fresh isolate per navigation, but stop
   paying process startup per URL. This captures most of the crawl win with low risk.
2. **Pre-created runtime pool**: keep a small pool of fully initialized `ObscuraJsRuntime`s and
   hand one to a page, then rebuild its document/context. Still pays context work but amortizes
   platform startup. Requires a clean reset contract and security review.
3. **Fresh V8 context in a reused isolate**: create a new context from the snapshot while keeping
   the isolate. This is the real prize but needs a rigorous audit of globals, embedder slots,
   module map, timers, and frame handles. The old bug is a warning, not an invitation to shortcut.

Do not implement option 3 by clearing a few globals. The codebase already documents why that is
unsafe.

### Expected impact

Medium for navigation-heavy crawls, potentially high for small pages. The right metric is
isolate-construction time and pages/sec at fixed RSS, not “startup feels faster.”

### Risks

- Cross-document state leakage is a security bug, not just a correctness bug.
- `v8::Global` handles, frame realms, module maps, and embedder data must be invalidated in the
  correct order; the runtime's drop order is carefully documented.
- Isolate creation concurrency interacts with heap limits and peak RSS.

---

## 3. V8 heap flags are likely self-defeating

The default flags are:

```text
--max-old-space-size=4096 --max-semi-space-size=4 --optimize-for-size
```

V8's `--optimize-for-size` caps the maximum semi-space at **1 MiB** and keeps the initial semi-space
at the floor ([V8 build/runtime flag notes](https://github.com/just-js/v8/blob/main/doc/V8-BUILD-OPTS.md)).
Depending on V8's flag precedence, that implication may neutralize the explicit
`--max-semi-space-size=4`, leaving a 1 MiB semi-space (a 3 MiB young generation). That is very
small for a browser running a framework and a large DOM. Verify the effective value with heap/GC
telemetry before treating this as a confirmed cause; the experiment is designed to settle it. Node's documentation notes that increasing
the semi-space may improve throughput at the cost of memory, and that the young generation is three
times the semi-space ([Node CLI](https://nodejs.org/api/cli.html#--max-semi-space-sizesize-in-mib)).
A Node issue reports ~18% throughput improvement in one allocation-heavy workload from a larger
semi-space ([nodejs/node#42511](https://github.com/nodejs/node/issues/42511)).

This is a high-value, low-risk experiment: remove `--optimize-for-size`, sweep semi-space sizes, and
measure GC time, wall time, and RSS. Do not assume the memory cost is acceptable; a browser process
multiplied by N workers can exhaust a host quickly.

**Experiment:** [02 — V8 flags and code cache](../experiments/02-v8-flags-code-cache.md).

---

## 4. Code caching is good, but only for classic scripts

The process-wide cache is a real strength:

- only sources ≥ 4 KiB and ≤ 16 MiB enter;
- keyed by origin + script URL + exact source;
- partitioned by document origin;
- bounded to 32 MiB or 64 entries, FIFO;
- consumes V8 `CachedData` and creates it after execution when the cache was rejected.

Two gaps remain:

1. **Module scripts have no equivalent cache.** V8's own guidance covers both classic and module
   scripts ([V8 code caching](https://v8.dev/blog/code-caching-for-devs)); Obscura's module loader
   fetches and registers sources but does not serialize compilation data. This matters for
   module-heavy SPAs.
2. **The 4 KiB threshold excludes many small scripts.** Compiling a 2 KiB script is cheap, so this
   is lower priority; do not lower it without measuring cache pollution.

A module cache is harder than the classic path because `deno_core` owns the module map and module
types. Prototype only if the API exposes a safe compile-cache hook; otherwise document the
limitation rather than hacking around V8 internals.

---

## 5. Build profile is a separate, broad lever

`release-dist` uses `opt-level = "s"` (size), fat LTO, and one codegen unit. Size optimization can
reduce inlining/vectorization and therefore speed; the Rust Performance Book explicitly notes that
`opt-level = "s"` may reduce runtime speed
([Rust Performance Book](https://nnethercote.github.io/perf-book/build-configuration.html)).
PGO can recover 7–15% CPU on Rust workloads
([oxc PGO notes](https://github.com/oxc-project/tsrs/blob/main/notes/perf-pgo.md),
[rustc guide](https://rustc-dev-guide.rust-lang.org/building/optimized-build.html)); BOLT can add a
few percent on Linux ([oxc build-level notes](https://github.com/oxc-project/tsrs/blob/main/notes/perf-build-level.md)).

This is not a runtime-code change, but it affects every page. See
[09 — Build and toolchain](09-build-toolchain.md) and
[Experiment 04](../experiments/04-build-pgo-allocator.md).

---

## Bottom line

1. **Pool the workers** — biggest low-risk crawl win.
2. **Fix the V8 semi-space experiment** — likely a cheap throughput win, with a memory tradeoff.
3. **Keep the fresh isolate per navigation until a secure context-reset design exists.**
4. **Add a module code cache only if the engine API makes it safe.**
