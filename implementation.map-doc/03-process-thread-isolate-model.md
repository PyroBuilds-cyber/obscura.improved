# 3. Process, Thread and Isolate Model

This is the most important document for reasoning about concurrency and memory. Obscura's performance envelope is largely determined by where V8 lives and how many OS threads/processes exist.

---

## 3.1 The invariant: V8 is `!Send`

`deno_core::JsRuntime` and every V8 handle are not `Send`. They cannot move between OS threads. Rust therefore cannot run a page's JavaScript on a Tokio work-stealing pool. Obscura's answer is:

- one **current-thread** Tokio runtime per V8-owning thread;
- a `LocalSet` where the mode must spawn `!Send` tasks (`spawn_local`), as in CDP; CLI fetch/scrape drive `!Send` futures directly on the current-thread runtime;
- one **page/isolate per logical worker**;
- additional threads or processes for concurrency, never shared isolates.

`ObscuraJsRuntime` enforces the invariant with `EnteredRuntime` RAII guards: every operation that touches V8 enters the isolate for its own duration and leaves it afterward. The constructor deliberately calls `v8_isolate().exit()` after `JsRuntime::new`, because rusty_v8 would otherwise leave the isolate entered for the thread's lifetime. This design prevents accidentally entering two isolates on one thread.

`EnteredRuntimeFuture` enters the isolate while polling a future and leaves it when the future yields, so a pending network await does not hold the isolate entry.

---

## 3.2 Process topology

```mermaid
flowchart TB
    subgraph SingleServe["obscura serve --workers 1"]
        ACC[Accept loop<br/>std thread / async listener]
        C1[CDP connection thread #1<br/>current-thread runtime + LocalSet]
        C2[CDP connection thread #2]
        IO1[I/O thread #1<br/>WebSocket + socket]
        IO2[I/O thread #2]
        ACC --> C1
        ACC --> C2
        C1 <--> IO1
        C2 <--> IO2
    end

    subgraph MultiServe["obscura serve --workers N"]
        PARENT[Parent proxy<br/>public :9222]
        W1[worker process :private]
        W2[worker process :private]
        W3[worker process :private]
        PARENT --> W1
        PARENT --> W2
        PARENT --> W3
    end

    subgraph Scrape["obscura scrape"]
        MAIN[Parent async task<br/>bounded queue]
        S1[obscura-worker child #1<br/>current-thread runtime]
        S2[obscura-worker child #2]
        MAIN <-->|NDJSON| S1
        MAIN <-->|NDJSON| S2
    end
```

| Mode | Processes | Threads per unit | Unit of isolation |
|------|-----------|------------------|-------------------|
| `fetch` | 1 | main thread + hard-timeout daemon thread | one page |
| `scrape` | 1 parent + up to `concurrency` workers | 1 worker thread per child | one page per worker, fresh page per URL |
| `serve --workers 1` | 1 | accept + 2 per live CDP connection | one connection, multiple pages |
| `serve --workers N` | N workers + parent | as above per worker | worker + connection |
| `mcp` stdio | 1 | main thread | one browser state |
| `mcp --http` | 1 | HTTP accept/connection tasks | one browser state, serialized |
| library | caller's | caller's | caller's |

---

## 3.3 CLI runtime

`run_cli` is annotated:

```rust
#[tokio::main(flavor = "current_thread")]
```

The process `main` spawns a thread named `obscura-main` with a **512 MiB native stack** (`CLI_STACK_BYTES`) and runs the async CLI entrypoint there. The reservation exists for V8/render recursion. On Windows this is address-space reservation, not committed memory; on Linux it is also demand-paged. It is still a large virtual-size cost and can matter in constrained containers/32-bit-like address budgets.

Before any worker starts, `run_cli`:

1. pins `TZ` (`OBSCURA_TIMEZONE`, default `Europe/Berlin`) so V8/ICU and page JS agree;
2. initializes tracing (stderr);
3. applies `--v8-flags`;
4. mirrors `--allow-private-network` into `OBSCURA_ALLOW_PRIVATE_NETWORK` for the JS fetch path.

These are process-global, single-threaded mutations done before concurrency begins.

---

## 3.4 CDP server threading

The CDP server is the most complex execution topology. For each accepted WebSocket-capable connection:

### Thread 1: connection owner

- Spawned with name `obscura-cdp-conn` and `CDP_CONN_STACK_BYTES = 512 MiB`.
- Builds a **current-thread Tokio runtime** (`enable_all`).
- Builds a `LocalSet`.
- Runs `cdp_processor`, which owns `CdpContext`, all `Page`s, all V8 isolates, and the per-connection `v8_lock`.
- Also joins the I/O thread at the end and performs persistence merge.

### Thread 2: I/O

- Named `obscura-cdp-io`.
- Has its own current-thread runtime and `LocalSet`.
- Converts the `std::net::TcpStream` to Tokio and runs `handle_connection_ws`.
- Sends decoded protocol strings to the processor over an unbounded `mpsc` channel and receives replies to write.

### Why split them?

The comment in `server.rs` is explicit: socket I/O must not share the renderer's `LocalSet`. A synchronous V8/layout task would otherwise delay even replies already queued by a completed navigation. The split also keeps the WebSocket handshake/frame parser off the V8 thread.

### Accounting

- A `SlotGuard` decrements the live-connection counter on every exit path, including panic and early return.
- The accept loop refuses beyond `--max-connections` with HTTP 503; each worker has its own cap.
- `release_connection_memory(idle)` trims allocator arenas after the last connection exits, and can request a malloc trim when idle.

### Per-connection V8 lock

`CdpContext.v8_lock` is an `Arc<tokio::sync::Mutex<()>>`. It serializes V8 work **within one connection**, so a navigation task and a command dispatch cannot interleave two pages' isolates on the same thread. It is deliberately not process-global: different connections run in parallel on different threads.

**Consequence:** concurrency scales with connections up to CPU/memory, but a single connection cannot execute two pages' JS simultaneously. CDP clients that attach multiple targets to one connection serialize their JS.

---

## 3.5 The connection processor loop

`cdp_processor` is a hand-written event loop around `tokio::select!`:

- drains deferred messages from a previous interception window;
- polls ready pending CDP evaluations;
- waits on: new client message, shutdown notification, evaluation deadline, autonomous page event-loop pump, screencast tick (30 Hz);
- whenever work completes, drains runtime events, binding calls and frame events, then forwards pending protocol events.

`pump_live_page_event_loop` advances page JS while the client is idle. It is wake-driven, not a busy poll: it parks on deno_core's waker and is cancelled when a command arrives. When all pages are idle, the pump is disarmed so static pages consume no polling budget.

Screencasts get a bounded 30 Hz opportunity because there is no compositor thread. `tokio::time::interval(33ms)` with `MissedTickBehavior::Skip` prevents a backlog.

---

## 3.6 Scrape process model

`obscura scrape` does not run N pages in one process. It:

1. locates `obscura-worker` next to the CLI binary;
2. spawns `min(concurrency, total_urls)` child processes **in parallel** using `std::thread::scope` (the prior optimization);
3. keeps them in a `tokio::sync::Mutex<Vec<ScrapeWorker>>` pool;
4. runs `batch::run_bounded`, which keeps exactly `concurrency` futures alive and preserves input order;
5. sends one JSON command per line over stdin, reads one JSON response per line from stdout;
6. recycles a worker after 64 pages (`SCRAPE_PAGES_PER_WORKER`) to bound process growth;
7. shuts down with a 5 s graceful `shutdown` command, then kills.

Each child is a `#[tokio::main(flavor = "current_thread")]` process. On `navigate` it constructs a **new `BrowserContext` and `Page`** (`WorkerConfig::new_page`) so cookies, localStorage, history and JS globals cannot leak between URLs. That isolation is correct but expensive: every URL pays context + isolate construction, not just page reset.

The worker protocol is deliberately newline-delimited JSON rather than length-prefixed, because both sides are line-oriented and debuggable:

```json
{"cmd":"navigate","url":"https://example.com","waitUntil":"load"}
{"ok":true,"result":{"title":"Example","url":"https://example.com/","status":200}}
{"cmd":"evaluate","expression":"document.title"}
{"ok":true,"result":"Example"}
{"cmd":"shutdown"}
```

Invalid commands get `{"ok":false,"error":"..."}` and the worker continues. EOF, read error or shutdown ends the loop.

---

## 3.7 Multi-worker serve model

`--workers N`:

- parent binds the public host/port and proxies raw TCP;
- each worker listens on a private port;
- `pool::pick` round-robins over ready slots;
- `Connection` increments per-worker active count and, for real CDP sessions, served count;
- `RecyclePolicy` triggers on connections, RSS (Linux only, sampled from `/proc/<pid>/status`) or age;
- a replacement worker is started **before** the old slot is swapped; new connections go to the replacement, the old worker drains live connections until `--worker-drain-timeout` (default 120 s), then is killed.

`--ready-file` publishes the bound address atomically after V8 initialization and requires `--workers 1`.

This is coarse-grained scaling: N processes × M connections per process. It avoids shared-memory coordination but multiplies baseline RSS (V8 platform, binary mappings, caches).

---

## 3.8 Memory model

### Virtual vs resident

| Item | Nature | Typical cost |
|------|--------|--------------|
| 512 MiB `obscura-main` stack | Virtual reservation | Near-zero resident until used; large address space |
| 512 MiB per CDP connection thread | Virtual reservation | Same; N connections reserve N × 512 MiB |
| Binary mappings | File-backed, shared | ~95 MB CLI / ~80 MB worker on disk; resident subset |
| V8 isolate + context | Native heap | Dominant per-page cost; depends on page JS |
| DOM arena | Native heap | `Vec<Option<Node>>` + strings/attributes |
| Render caches | Native heap | Up to 64 MB resource cache + 64 MB font cache + 8 MB raster cache |
| Response bodies | Native heap | Per-page body buffers + CDP IO streams |
| Tokio/mpsc/WS buffers | Native heap | Per connection, bounded by message sizes |

The stack reservation is a frequent source of confusion: **it does not mean each connection uses 512 MB of RAM**. It means each thread's stack can grow to that limit and the address space is reserved. On systems with strict virtual-memory limits or many connections, it is still a real constraint.

### Isolate lifetime

- `Page::new` does **not** create a runtime.
- `init_js` creates one on first navigation, and **drops the previous runtime** on every subsequent navigation.
- Child frames (`FrameRealm`) hold V8 handles into the parent isolate. `Page.frames` is declared before `Page.js` so Rust drops frames first, then the runtime.
- `init_js` clears `frames` before taking/dropping `js`; otherwise a realm would outlive its isolate.

This churn is intentional for security (no `window` state leaks across documents) and is one of the largest optimization opportunities (see [15-x4-optimization-levers.md](15-x4-optimization-levers.md)).

### Allocator behaviour

- The CDP server caps malloc arenas (`cap_malloc_arenas`) and trims idle connection memory.
- `release_connection_memory(idle)` is called after a connection thread exits; it drops the `LocalSet` and runtime first so page allocations become eligible.
- The scrape pool terminates workers every 64 pages rather than trusting the allocator to return everything.

---

## 3.9 Blocking and cancellation

| Operation | Cancellable by Tokio timeout? | Notes |
|-----------|-------------------------------|-------|
| Network await | Yes | reqwest future is async |
| `setTimeout`/event loop | Yes at await boundaries | Watchdog terminates V8 bytecode |
| Synchronous JS loop | Only via V8 watchdog | `terminate_execution` unwinds JS, not native Rust |
| Native op doing synchronous Rust work | No | A hard process-exit watchdog is the CLI backstop |
| Layout/paint | No (synchronous) | Runs to completion on the page thread |
| `page.evaluate` with timeout | Watchdog + outer timeout | `evaluate_with_timeout` arms the isolate handle |
| Scrape worker command | Parent timeout | Parent kills the child on timeout |

The CLI installs a daemon thread that force-exits the process after `timeout + wait × settle_passes + 10 s` because a synchronous native op cannot be interrupted by Tokio or V8 termination. This is a correctness backstop, not a normal path.

---

## 3.10 Thread-count formula

For `serve --workers W --max-connections C`, with K live connections:

```text
threads ≈ W × (1 accept/control + 2 × K + 1 supervisor/IO)
```

Each live CDP connection adds two threads: the V8/processor thread and the socket I/O thread. With defaults `W=1`, `C=128`, a fully loaded server can have ~258 threads and reserve ~128 × 512 MiB of stack address space, plus the main thread.

For scrape with concurrency C: `1 parent + C worker processes`, each with one main thread plus any Tokio blocking threads used by DNS/TLS.

For fetch: 1 main thread + 1 hard-timeout daemon + reqwest internal blocking/DNS threads as needed.

---

## 3.11 Where the model hurts performance

1. **Per-navigation isolate construction.** Security requires a fresh realm, but constructing a V8 context from a snapshot is still measurable, and every page pays it.
2. **Per-URL context construction in scrape.** A fresh `BrowserContext` also constructs an HTTP client, cookie jar, storage maps and profile resolution.
3. **Per-connection stack reservation.** 512 MiB × connections is a large virtual footprint and discourages high connection counts.
4. **Single-connection serialization.** `v8_lock` means one CDP connection cannot use multiple cores for JS, even with multiple pages.
5. **Synchronous render blocking the page thread.** While layout/paint runs, timers and network progress for that page stall (other connections are unaffected).
6. **I/O/processor handoff.** Every CDP message crosses an mpsc channel and is serialized to JSON; large screenshots are base64-encoded.

These are the concrete targets behind the concurrency and CPU levers.
