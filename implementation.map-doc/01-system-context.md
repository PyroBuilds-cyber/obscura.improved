# 1. System Context

## 1.1 What Obscura is

Obscura is a **headless browser and automation runtime written in Rust with an embedded V8**. It renders and executes pages without a Chromium subprocess, and exposes four kinds of surface:

| Surface | Entry | Protocol / API | Primary use |
|---------|-------|----------------|-------------|
| One-shot extraction | `obscura fetch` | CLI stdout/files | Fetch HTML/text/links/markdown/assets/cookies, evaluate JS, screenshot |
| Bulk extraction | `obscura scrape` | CLI + NDJSON worker protocol | Many URLs, bounded concurrency, per-URL JS evaluation |
| Automation server | `obscura serve` | Chrome DevTools Protocol over HTTP + WebSocket | Playwright, Puppeteer, custom CDP clients |
| Agent tool server | `obscura mcp` | MCP JSON-RPC over stdio or HTTP/SSE | LLM agents driving a browser through `browser_*` tools |
| Embedded library | `obscura` crate | Rust API | Programmatic browser/page control |

The same core (`obscura-browser`) backs all four. There is no separate "CLI engine" and "CDP engine"; differences are in how commands arrive and how results are serialized.

---

## 1.2 High-level component view

```mermaid
flowchart TB
    subgraph Clients
        U[Human / shell]
        PW[Playwright / Puppeteer]
        AG[LLM agent]
        RS[Rust application]
    end

    subgraph Entrypoints
        CLI[obscura CLI<br/>fetch / scrape / serve / mcp]
        WK[obscura-worker<br/>NDJSON child process]
        CDP[obscura-cdp<br/>HTTP discovery + WebSocket]
        MCP[obscura-mcp<br/>JSON-RPC stdio / HTTP+SSE]
        API[obscura crate]
    end

    subgraph BrowserCore["obscura-browser"]
        CTX[BrowserContext<br/>cookies, storage, profile, HTTP client]
        PAGE[Page<br/>navigation, lifecycle, frames, events]
    end

    subgraph Engine
        DOM[obscura-dom<br/>HTML + arena DOM + selectors]
        JS[obscura-js<br/>V8 isolate + bootstrap + ops]
        NET[obscura-net<br/>reqwest / wreq + cookies + cache]
        REN[obscura-render<br/>CSS + layout + text + paint]
        SSRF[obscura-ssrf<br/>IP deny-set]
    end

    U --> CLI
    CLI --> WK
    PW --> CDP
    AG --> MCP
    RS --> API
    CLI --> CTX
    WK --> CTX
    CDP --> CTX
    MCP --> CTX
    API --> CTX
    CTX --> PAGE
    PAGE --> DOM
    PAGE --> JS
    PAGE --> NET
    PAGE --> REN
    NET --> SSRF
    JS --> DOM
    JS --> NET
    JS --> REN
```

### Layer responsibilities

- **`obscura-dom`** owns the document: an arena of nodes, HTML parsing, selector parsing/matching, serialization. It knows nothing about networking or V8.
- **`obscura-js`** owns V8 and the web-platform JavaScript shims. It exposes native operations ("ops") to JS and owns the event loop, modules, frames/realm plumbing, IndexedDB, WebCrypto, Canvas hooks and CDP evaluation state.
- **`obscura-net`** owns HTTP(S), cookies, robots.txt, request profiles, resource caching, response decoding, interception and SSRF enforcement.
- **`obscura-render`** owns CSS parsing, cascade, style invalidation, layout via vendored Taffy, text shaping via vendored Cosmic Text, paint via TinySkia, images, fonts, SVG, screenshots and PDF rasterization. It is optional at compile time.
- **`obscura-browser`** owns the document lifecycle and the objects users manipulate: `BrowserContext` and `Page`. It orchestrates DOM, JS, net and render.
- **`obscura-cdp`** maps CDP domains onto `Page`/`BrowserContext` and owns the server transport.
- **`obscura-mcp`** maps MCP tools onto `Page`.
- **`obscura-cli`** parses flags, selects a mode, and drives the core.
- **`obscura`** is the stable Rust-facing wrapper over `obscura-browser`.

---

## 1.3 The one-sentence execution model

> A CLI process runs a current-thread Tokio runtime on its `obscura-main` thread; a `Page` owns a DOM and, between navigations, a V8 isolate; all V8-touching work for that page runs on one thread (inside a `LocalSet` where the mode needs spawned `!Send` tasks, as in CDP); network I/O and timers are serviced by Tokio; rendering is a synchronous Rust pass invoked on demand.

Everything expensive follows from that sentence:

- isolates cannot be moved across threads, so concurrency is achieved by **more threads/processes**, not by sharing one isolate;
- navigation rebuilds the JS runtime to guarantee a clean realm, so pages pay **V8 context construction** repeatedly;
- layout/paint are synchronous and block the page thread while they run;
- network waits release the thread to Tokio, but a synchronous native op cannot be pre-empted by a Tokio timeout.

See [03-process-thread-isolate-model.md](03-process-thread-isolate-model.md) for the full model.

---

## 1.4 Trust boundaries

Obscura executes untrusted code and fetches untrusted bytes. The security-relevant boundaries are:

| Boundary | Untrusted input | Controls |
|----------|-----------------|----------|
| Page JavaScript | Arbitrary JS from websites | V8 isolate per page; no Node APIs; watchdog termination; heap-limit recovery; `file://` navigation blocked from web origins; SSRF checks below the JS fetch op |
| Network | URLs, redirects, DNS answers, response headers/bodies | URL validation; DNS resolver rejects private/special IPs; 20-redirect cap; response-size caps; header/body read limits; TLS verification; optional pinned CA via `SSL_CERT_FILE`/`SSL_CERT_DIR` |
| Local filesystem | `file://` URLs | Opt-in only: CLI `fetch` enables it for the local user; `serve` requires `--allow-file-access`; cross-scheme web→file navigation is always blocked |
| CDP client | Arbitrary DevTools commands | Bind defaults to loopback; optional bearer token (`OBSCURA_CDP_TOKEN`); Origin allow-list; Host/forwarded-host validation; per-connection isolation; command watchdog |
| MCP client | Arbitrary tool calls | Loopback default; optional token (`OBSCURA_MCP_TOKEN`); Origin allow-list; body/batch limits; request timeouts |
| Persistent profile | Cookies/localStorage on disk | Directory created owner-only on Unix; atomic file replacement; origin validation on load; size budgets |
| Rendered content | Huge pages, huge images, pathological CSS | Node/depth/size caps, capture pixel and peak-byte caps, CSS import depth/count caps, font/cache budgets |

**Important nuance:** SSRF is enforced twice at different layers. `obscura-net` validates URLs and installs an `SsrfGuardResolver` into reqwest; the JS `fetch`/XHR op path also checks the policy before issuing its own request. This is defence in depth, and also duplicated work to examine in optimization.

---

## 1.5 Deployment modes

### Single process

```text
obscura serve --port 9222
```

One process, one CDP server, one thread per live connection. Best for local automation and small concurrency. Memory scales with live connections and their pages/isolates.

### Multi-worker serve

```text
obscura serve --port 9222 --workers 4 --max-connections 32
```

The parent binds the public port and runs a round-robin TCP proxy over N child `obscura` processes, each listening on a private port. Each worker has its own V8 isolates and its own 128-connection default cap (the cap is per worker). Workers can be recycled by connection count, RSS (Linux) or age; a replacement starts before the old one drains.

This is the recommended scaling mode because it converts a process-wide allocator/V8 heap into independently restartable units.

### Docker / distroless

The published image is multi-stage on `distroless/cc:nonroot`, runs as uid 65532 and is roughly 57 MB compressed. A mounted `--storage-dir` must be writable by that uid. Publishing to host loopback is recommended; `-p 9222:9222` exposes the port on all interfaces.

### Embedded Rust

The `obscura` crate defaults to the `api` feature and exposes `Browser`, `BrowserConfig`, `Page`, `Cookie`, `CookieStore`, `Error`, plus interception and callback types. It does not include the CLI, CDP or MCP servers.

---

## 1.6 Data at rest

With `--storage-dir <dir>` (or `OBSCURA_STORAGE_DIR`):

```text
<dir>/
├── cookies.json                  # serialized cookie jar
└── localStorage/
    ├── <sanitized-origin>-<fnv64>.json
    └── ...
```

- Cookies are loaded when the context is created and written after `save_storage()` / graceful shutdown.
- `localStorage` is written after navigation scripts run and when storage changes are flushed; writes are atomic via `*.json.tmp` + rename.
- `sessionStorage` and IndexedDB are in-memory per process/page; IndexedDB is capped at 64 MiB and 1,024 handles.
- CDP multi-connection mode merges only each connection's **delta** back into the shared persistence template under a lock, so one connection cannot overwrite another's changes.

See [12-storage-and-state.md](12-storage-and-state.md).

---

## 1.7 What Obscura is not

- It is not Chromium. There is no compositor process, GPU process, site isolation or full Blink feature set.
- It does not support every CDP domain. The implemented set is enumerated in [10-cdp-server.md](10-cdp-server.md); unknown methods return a protocol error.
- Frame module scripts and some advanced platform APIs remain unsupported or partial (documented in `docs/Architecture-overview.md`).
- It does not use a separate browser process per tab. Isolation is per connection/worker process plus per-page isolate.
- Its rendering is CPU-only; there is no GPU raster path.

These boundaries matter for performance work: some "browser optimizations" (GPU compositing, process-per-site, shared-memory transport) are simply outside the current architecture and would be rewrites, not tweaks.

---

## 1.8 Performance goals in context

The X4 goal spans five dimensions with different physics:

| Dimension | What "4×" can mean | Main constraint |
|-----------|--------------------|-----------------|
| CPU time | 4× fewer instructions/cycles per page or per URL | V8 startup, parsing, layout, serialization |
| RAM | 4× lower peak/steady RSS | isolate heaps, binary, stacks, caches, duplicate DOM/HTML |
| Storage | 4× smaller binaries/profile/screenshots | static linking, symbols, image encoding |
| Network size | 4× fewer bytes | compression, image negotiation, avoiding unused resources |
| Network speed / wall time | 4× faster completion | remote RTT/bandwidth; local parallelism and connection reuse |
| Compute execution | 4× faster JS/layout/paint | V8 itself is fixed; wins come from doing less and reusing |

The measured baseline and the levers are in [14-resource-map.md](14-resource-map.md) and [15-x4-optimization-levers.md](15-x4-optimization-levers.md).
