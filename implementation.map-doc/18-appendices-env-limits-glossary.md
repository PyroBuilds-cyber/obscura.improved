# 18. Appendices: Environment, Limits, Errors, Glossary

---

## 18.1 Environment variables

All `OBSCURA_*` names found in source/docs at the snapshot. Some are test/CI-only; those are marked.

### Network / security

| Variable | Effect |
|----------|--------|
| `OBSCURA_ALLOW_PRIVATE_NETWORK` | Permit loopback/RFC1918/link-local; mirrors `--allow-private-network` |
| `OBSCURA_PROXY` | Default upstream proxy when no flag given |
| `OBSCURA_BLOCK_TRACKERS` | Enable tracker blocklist (stealth contexts) |
| `OBSCURA_FETCH_TIMEOUT_MS` | HTTP request timeout override (documented) |
| `OBSCURA_FETCH_MAX_BODY_BYTES` | Max `fetch()`/XHR response body |
| `OBSCURA_NETWORK_BODY_BUFFER_ENTRIES` | Per-page response-body cache entries |
| `OBSCURA_NETWORK_BODY_BUFFER_BYTES` | Per-page response-body cache bytes |
| `OBSCURA_IO_STREAM_MAX_ENTRIES` | CDP IO stream entries |
| `OBSCURA_IO_STREAM_MAX_BYTES` | CDP IO stream bytes |
| `OBSCURA_OBEY_ROBOTS` | Respect robots.txt (worker/CLI) |

### Navigation / scripts / frames

| Variable | Effect |
|----------|--------|
| `OBSCURA_NAV_TIMEOUT_MS` | Navigation deadline (default 30,000) |
| `OBSCURA_NAV_CHAIN_LIMIT` | JS redirect chain limit (default 10) |
| `OBSCURA_SCRIPT_DEADLINE_MS` | Script execution phase budget (documented default 30 s) |
| `OBSCURA_MODULE_BUDGET_MS` | Module fetch/eval budget |
| `OBSCURA_MODULE_HOSTCALL_GRACE_MS` | Module hostcall grace |
| `OBSCURA_FRAME_MESSAGE_QUEUE_ENTRIES` | Frame `postMessage` queue entries |
| `OBSCURA_FRAME_MESSAGE_QUEUE_BYTES` | Frame message queue bytes |
| `OBSCURA_MAX_LIVE_FRAMES` | Live frame realm cap |
| `OBSCURA_STRICT_SETTLE` | Stricter settle behavior (test/debug) |
| `OBSCURA_TIMEZONE` | Pins `TZ`; default `Europe/Berlin` |
| `OBSCURA_GEOLOCATION` | `lat,lon` override |
| `OBSCURA_PROFILE` | Pin a browser profile index |
| `OBSCURA_ROTATE_PROFILE` | Random profile per context |

### Render / capture

| Variable | Effect |
|----------|--------|
| `OBSCURA_RENDER_TIMING` | Print render parse/cascade/pass timing |
| `OBSCURA_RENDER_EVIDENCE_DIR` | Render evidence output directory |
| `OBSCURA_RENDER_RESOURCE_WARMUP_MS` | Pre-script resource warmup (default 1,000) |
| `OBSCURA_RENDER_RESOURCE_POST_SCRIPT_WARMUP_MS` | Post-script warmup (default 1,000) |
| `OBSCURA_RENDER_RESOURCE_SETTLE_WARMUP_MS` | Settle warmup budget |
| `OBSCURA_RENDER_RESOURCE_DEADLINE_MS` | Resource loading deadline |
| `OBSCURA_SHOT_W`, `OBSCURA_SHOT_H` | CLI screenshot viewport (default 1280×720) |
| `OBSCURA_SHOT_SCROLL_X`, `OBSCURA_SHOT_SCROLL_Y` | Controlled screenshot scroll (`bottom` allowed for Y) |
| `OBSCURA_SHOT_ANIMATION_TIME_MS` | Animation sample time |
| `OBSCURA_SHOT_EVAL_AT_CAPTURE` | Evaluate at capture boundary |
| `OBSCURA_SHOT_RESOURCE_WARMUP` | Screenshot resource warmup |

### CDP / MCP

| Variable | Effect |
|----------|--------|
| `OBSCURA_CDP_TOKEN` | Bearer token; ≥32 bytes; required for public bind |
| `OBSCURA_CDP_ALLOWED_ORIGINS` | Origin allow-list |
| `OBSCURA_CDP_COMMAND_TIMEOUT_MS` | Per-command V8 watchdog |
| `OBSCURA_CDP_FORWARDED_HOST` / `_PORT` | Forwarded authority; both required; loopback only |
| `OBSCURA_MCP_TOKEN` | MCP bearer token; ≥32 bytes; required for public bind |
| `OBSCURA_MCP_ALLOWED_ORIGINS` | MCP origin allow-list |
| `OBSCURA_STORAGE_DIR` | Profile directory (MCP reads it directly) |

### Build/version/test

| Variable | Effect |
|----------|--------|
| `OBSCURA_VERSION` / `OBSCURA_BUILD_VERSION` | Version/build metadata |
| `OBSCURA_BIN` | Worker/binary path override (used by tests/tools) |
| `OBSCURA_SNAPSHOT` / `OBSCURA_SNAPSHOT_PATH` | Snapshot fixture override (tests) |
| `OBSCURA_WEB_SEARCH` | Web-search backend/flag (MCP search tool) |
| `OBSCURA_USER_AGENT` | UA override (worker env path) |
| `OBSCURA_STEALTH` | Stealth flag (worker env path) |

Where a variable is marked "documented", see `docs/Environment-variables.md` for the user-facing contract. The source is authoritative for defaults.

---

## 18.2 Hard limits

### Navigation / network

| Limit | Value | Source |
|-------|------:|--------|
| Navigation timeout | 30,000 ms | `DEFAULT_NAVIGATION_TIMEOUT_MS` |
| JS redirect chain | 10 | `DEFAULT_NAVIGATION_CHAIN_LIMIT` |
| Redirects | 20 followed, 21st fails | `fetch_request_uncached` |
| Navigation response body | 64 MiB | `ResourceRequest::navigation` |
| robots.txt body | 500 KiB | `MAX_ROBOTS_BODY_BYTES` |
| robots cache entries | 4,096 | `MAX_ROBOTS_ENTRIES` |
| HTTP timeout | 30 s | client builder |
| Resource cache | 512 entries / 64 MiB | defaults |
| Max JS network events | 4,096 | `MAX_JS_NETWORK_EVENTS` |
| Fetched URL list | 16,384 | `MAX_FETCHED_URLS` |

### DOM / CSS

| Limit | Value |
|-------|------:|
| Parser depth | 512 |
| Serialization depth | 256 |
| Selector cache | 256 |
| CSS math nesting | 64 |
| Container query depth | 64 |
| Container layout passes | 512 |
| Stylesheet imports | 128 resources, depth 4 |
| Stylesheet cache | 8 MiB source / 100k rules |

### JS / storage

| Limit | Value |
|-------|------:|
| Classic code cache | 32 MiB |
| Heap recovery headroom | 64 MiB |
| localStorage per origin | 5 MiB |
| localStorage total | 32 MiB |
| localStorage origins | 256 |
| localStorage file read cap | 32 MiB |
| IndexedDB total | 64 MiB |
| IndexedDB handles | 1,024 |
| Pending frame docs | 64 / 32 MiB |
| CDP object store | client/command-lifetime |

### Render / capture

| Limit | Value |
|-------|------:|
| Capture dimension | 32,768 px |
| Capture pixels | 16,777,216 |
| Capture peak bytes | 128 MiB |
| Long PNG pixels | 33,554,432 |
| Long PNG dimension | 131,071 px |
| Raster cache | 8 MiB / 64 entries / 2 MiB each |
| Image cache | 256 entries / 64 MiB |
| Font cache | 8 entries / 64 MiB |
| HTML image requests | 16,384 |
| PDF pages | 250 |
| PDF page pixels | 16,777,216 |
| PDF total raster pixels | 67,108,864 |
| PDF output bytes | 64 MiB |

### Server / protocol

| Limit | Value |
|-------|------:|
| CDP connections | 128/worker default |
| Pending WS handoffs | 128 |
| CDP connection stack | 512 MiB reserve |
| `obscura-main` stack | 512 MiB reserve |
| Shutdown drain | 3,000 ms |
| Deferred CDP messages | 256 |
| MCP body | 1 MiB |
| MCP request line | 8 KiB |
| MCP header line | 16 KiB |
| MCP headers | 64 KiB |
| MCP batch items | 64 |
| MCP pending requests | 32 |
| Screencast rate | 30 Hz |

---

## 18.3 Error families

### `PageError` (browser)

Observed variants/behaviour:

- `InvalidUrl`
- `NetworkError(String)` — transport/DNS/TLS/HTTP status/robots/SSRF/timeout
- `TooManyClientNavigations(limit)`
- navigation deadline / partial-document retention messages
- file:// disabled
- PDF/capture errors (`CaptureError` in render)

`navigation_was_blocked()` distinguishes policy blocks from generic network errors.

### `ObscuraNetError` (net)

- `Blocked(url)` — SSRF/tracker/interception block
- `Network(String)` — transport/TLS/DNS
- `ResponseTooLarge { ... }`
- CORS/request-mode validation errors
- file access denied

Typed DNS policy refusals survive transport wrapping so callers can classify them.

### CDP errors

- `-32000` server error (invalid state, missing page/context, capture failure)
- `-32601` method not found
- `-32602` invalid params
- `Cannot find context with specified id`
- max-connections: HTTP 503 before WebSocket upgrade
- command watchdog: error response, isolate termination cleared

### MCP errors

- JSON-RPC parse/invalid params errors
- tool result `{isError:true, content:[...]}` for execution failures
- HTTP 401/403 for auth/origin
- HTTP 413 for body too large (where enforced)
- HTTP 404 for non-`/mcp` paths

### Render/capture

- `CaptureError` for invalid region, dimensions/pixels/peak bytes
- PDF page/raster/output limits
- missing image/font metadata degrades gracefully (no paint or fallback)

### Storage

- `QuotaExceededError` for IndexedDB limits
- rejected localStorage writes over budget
- invalid origin/corrupt JSON ignored with warning on load
- cookie persistence failure logged; run continues

---

## 18.4 Glossary

| Term | Meaning |
|------|---------|
| **Arena** | `Vec<Option<Node>>` with free-list slot reuse; stable `NodeId` |
| **CDP** | Chrome DevTools Protocol |
| **Context** | `BrowserContext`; cookies/storage/profile sharing boundary |
| **Document** | One parsed DOM + JS realm + resources; replaced on navigation |
| **Frame realm** | Additional `v8::Context` in the page isolate for an iframe |
| **Isolate** | V8 heap/execution environment; one per page, `!Send` |
| **LocalSet** | Tokio facility to run `!Send` futures on one thread |
| **MCP** | Model Context Protocol |
| **Op** | Native Rust function exposed to JS via deno_core |
| **Page** | Tab-level object owning DOM/JS/history/network events |
| **PreparedRender** | Computed styles + layout + resources ready to paint |
| **Realm** | A V8 context; main document or frame |
| **Scrape worker** | Child process speaking NDJSON |
| **SSRF** | Server-Side Request Forgery; private-IP blocking |
| **Taffy** | Vendored layout engine |
| **TinySkia** | CPU rasterizer |
| **WAAPI** | Web Animations API |
| **Watchdog** | Native thread that terminates V8 execution after a budget |
| **X4** | 4× improvement target across resource dimensions |

---

## 18.5 Cross-reference

- Architecture: [01-system-context.md](01-system-context.md), [02-workspace-and-crates.md](02-workspace-and-crates.md), [03-process-thread-isolate-model.md](03-process-thread-isolate-model.md)
- Pipelines: [04-cli-and-entrypoints.md](04-cli-and-entrypoints.md), [05-navigation-lifecycle.md](05-navigation-lifecycle.md), [13-end-to-end-flows.md](13-end-to-end-flows.md)
- Subsystems: [06-dom-and-html.md](06-dom-and-html.md), [07-javascript-runtime.md](07-javascript-runtime.md), [08-network-stack.md](08-network-stack.md), [09-rendering-layout-paint.md](09-rendering-layout-paint.md), [10-cdp-server.md](10-cdp-server.md), [11-mcp-server.md](11-mcp-server.md), [12-storage-and-state.md](12-storage-and-state.md)
- Performance: [14-resource-map.md](14-resource-map.md), [15-x4-optimization-levers.md](15-x4-optimization-levers.md), [16-testing-benchmarking.md](16-testing-benchmarking.md)
