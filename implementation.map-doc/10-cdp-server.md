# 10. CDP Server

Primary sources: `crates/obscura-cdp/src/server.rs` (5,573 lines), `dispatch.rs` (1,591), `domains/*` (~12k), `types.rs`, `util.rs`.

---

## 10.1 Purpose

`obscura serve` exposes a Chrome DevTools Protocol endpoint so Playwright, Puppeteer and custom clients can drive Obscura as if it were Chromium. It is not a full DevTools implementation; it covers the domains needed by those clients and returns protocol errors for unknown methods.

---

## 10.2 Transport and endpoints

- HTTP discovery and WebSocket upgrade on the same port.
- `/json/version` — browser version/WebSocket URL.
- `/json` and `/json/list` — target list.
- `/json/new`, `/json/activate`, `/json/close` — target management where supported.
- WebSocket endpoint per target/browser.
- Raw HTTP JSON-RPC fallback for some control operations (`handle_http_json_blocking`).

The accept loop uses a **blocking `std::net::TcpListener` on a dedicated OS thread**, with the listener set non-blocking so it can alternate between accepting and servicing parked connections. HTTP control-plane requests are answered directly with blocking I/O. This keeps `/json` responsive even when the V8 `LocalSet` is blocked by a long synchronous evaluation (issue #62).

### WebSocket handoff

Accepted sockets are queued to the connection processor through a **bounded** channel (`MAX_PENDING_WS_HANDOFFS = 128`). If the processor is saturated, the accept thread closes the new connection instead of buffering unbounded sockets. This prevents FD/memory exhaustion during a stall.

---

## 10.3 Security

| Control | Behaviour |
|---------|-----------|
| Bind | Default `127.0.0.1`; non-loopback requires auth |
| Token | `OBSCURA_CDP_TOKEN`, minimum 32 bytes, constant-time comparison |
| Public bind | Refused without a token |
| Forwarded authority | `OBSCURA_CDP_FORWARDED_HOST` + `PORT`, both required, loopback-only |
| Origin | `OBSCURA_CDP_ALLOWED_ORIGINS`; browser origins checked on WebSocket upgrade |
| Host | Host header must match bind/forwarded authority |
| file:// | Disabled unless `--allow-file-access` |
| Private network | Blocked unless `--allow-private-network` |
| Max connections | 128 per worker default; HTTP 503 with `X-Obscura-Reason: max-connections` |
| Command watchdog | `OBSCURA_CDP_COMMAND_TIMEOUT_MS` bounds V8 work per command |

Refusals are explicit HTTP responses, not silent resets. Control-plane and WebSocket authorization share the same token/origin policy.

**Threat model:** a CDP client is trusted to control the browser (navigate, evaluate JS, read cookies). The security controls prevent *unauthenticated network attackers* and *malicious web pages* (via Origin checks) from becoming CDP clients. They do not sandbox an authorized client.

---

## 10.4 Connection lifecycle

For each accepted connection:

1. Reserve a live-connection slot (`SlotGuard`).
2. Spawn `obscura-cdp-conn` (512 MiB stack).
3. Clone a `BrowserContext` template (`connection_copy`) so each connection has isolated cookies/localStorage but shares the profile template for persistence.
4. Snapshot initial cookies/localStorage for delta merge.
5. Build a current-thread Tokio runtime and `LocalSet`.
6. Spawn `obscura-cdp-io` thread with its own runtime to run the WebSocket.
7. Run `cdp_processor(msg_rx, default_context, ...)`.
8. On exit: drop `LocalSet` and runtime, merge cookie/localStorage deltas under a lock, save storage, release slot, trim allocator memory if idle.

### Message flow

```text
socket bytes
  → IO thread: WebSocket decode
  → mpsc ServerMessage
  → processor: dispatch / nav / eval
  → mpsc reply string
  → IO thread: WebSocket encode
```

The processor never touches the socket; the IO thread never touches V8.

---

## 10.5 `cdp_processor`

The loop handles:

- **pending CDP evaluations** whose promises are ready (`DeferredEvaluation`);
- **deferred messages** held during an interception window;
- **new messages** from the client;
- **shutdown** notification;
- **evaluation deadlines**;
- **autonomous page event-loop pump** when a page has JS and is not idle;
- **screencast tick** at 30 Hz (`interval(33ms)`, `Skip` missed ticks).

After each unit of work it drains:

- runtime events (console/exceptions),
- binding calls (`Runtime.bindingCalled`),
- frame events,
- pending navigation events.

`process_with_interception` handles commands while a `Fetch` request is paused; `process_capture_with_interception` handles screenshots/PDFs that need resource loading to complete; `capture_needs_interception_pump` decides when to pump.

### Why deferred messages

Issue #19: routing a new command through `process_cdp_message → dispatch` while a navigation task is in flight could trip V8's `TryGetCurrent` invariant. Messages that would re-enter V8 during an interception window are queued and processed after the window closes.

### `v8_lock`

`CdpContext.v8_lock` serializes V8 work within the connection. Navigation tasks, command dispatch and pending evaluation completion all acquire it. It is per-connection, not process-wide, so connections scale across threads.

---

## 10.6 Dispatch

`dispatch(req, ctx)` routes `method` strings. It has:

- a **V8-free fast path** (`is_v8_free_method`) for methods that only read/modify protocol state (e.g. `Browser.getVersion`, target listing, some Network/Storage calls), avoiding the lock and isolate entry;
- full dispatch for methods that touch pages/DOM/JS;
- error responses with CDP codes (`-32000` server error, `-32601` method not found, `-32602` invalid params).

`dispatch_send_message_to_target` handles nested target messages.

### Implemented domains

The domain modules and observed method names:

| Domain | Coverage |
|--------|----------|
| `Browser` | `getVersion`, `close`, window bounds/get/set, download behavior |
| `Target` | create/attach/detach targets, browser contexts, target info/list, auto-attach, discover, nested messages |
| `Page` | navigate/reload/stop, frame tree, lifecycle, history, scripts, isolated worlds, capture snapshot, screencast, file chooser, download behavior |
| `Runtime` | evaluate, callFunctionOn, getProperties, object groups, bindings, console/exception events, `runIfWaitingForDebugger` |
| `DOM` | document/node queries, outer/inner HTML, attributes, mutation, box models, describe node, focus, shadow roots |
| `Network` | enable/disable, cookies, headers, UA override, blocked URLs, cache disable, response bodies, request interception |
| `Fetch` | enable/continue/fulfill/fail, response body, auth, patterns |
| `Emulation` | device metrics, media, locale, timezone, vision deficiency, background color, touch, geolocation, CPU throttling |
| `Input` | mouse, keyboard, touch, drag, text, key events |
| `Storage` | cookies get/set/delete/clear |
| `Accessibility` | full/partial AX tree, node lookup, name computation |
| `IO` | stream read/close for large bodies |
| `HeapProfiler` | `collectGarbage` |
| `Log` | console/log entry events |
| `Audits` | `enable` (compatibility no-op) |
| `Page.captureSnapshot` | MHTML snapshot |
| `Page.printToPDF` | PDF generation |

Unknown domains/methods return an error (e.g. `DefinitelyNotADomain.enable` is tested).

### Method semantics

- CDP object ids are namespaced by process id + counter to avoid collisions across workers.
- Execution context ids are allocated monotonically; `valid_context_ids` rejects stale/unknown contexts with Chrome's "Cannot find context with specified id".
- Isolated worlds are per-page maps (`page_isolated_worlds`), not a growing global vector, to avoid leak with page churn.
- `Page.createIsolatedWorld` and navigation no longer hardcode context id 100 (issue #192).
- `Target.attachToTarget` maps session id → page id; events are delivered only to subscribed sessions.
- `Runtime.addBinding` is session-scoped; `binding_sessions` routes calls back to the registering session.
- Console/exception events are page-scoped but only delivered to sessions that called `Runtime.enable`.
- Lifecycle events are replayed to late subscribers from `lifecycle_timestamps`.

---

## 10.7 Events

| Event family | Source |
|--------------|--------|
| `Page.frameAttached/Detached/Navigated/StoppedLoading` | Page frame work |
| `Page.lifecycleEvent` | lifecycle state + timestamps |
| `Page.navigationHistory` | history |
| `Runtime.consoleAPICalled` | runtime event queue |
| `Runtime.exceptionThrown` | uncaught exception records |
| `Runtime.bindingCalled` | binding call queue |
| `Runtime.executionContextCreated/Destroyed` | context allocation/pruning |
| `Network.requestWillBeSent/responseReceived/loadingFinished/loadingFailed` | `Page.network_events` |
| `Network.webSocket*` | WebSocket shim |
| `Fetch.requestPaused` | interception channel |
| `Page.screencastFrame` | 30 Hz capture |
| `Target.targetCreated/Destroyed/InfoChanged` | target lifecycle |
| `Log.entryAdded` | console/log bridge |

Events are accumulated in `CdpContext.pending_events` and forwarded after each command/pump. `forward_pending_events` serializes once per event.

### Network events

`Page` records every navigation/subresource request with a stable id, URL, method, resource type, status, headers, size and timing. JS fetch/XHR events are drained from the runtime (`take_js_network_events`) and merged. The same data backs `Network.getResponseBody`, MCP `browser_network_requests` and CLI `--dump assets`.

Body storage is per page (`response_bodies`, order deque), bounded by env:
- `OBSCURA_NETWORK_BODY_BUFFER_ENTRIES`
- `OBSCURA_NETWORK_BODY_BUFFER_BYTES`

CDP `Network.getResponseBody` returns the raw body; DevTools clients decode base64. `Fetch.takeResponseBodyAsStream` moves a body into an `IoStreamStore` (bounded entries/bytes via `OBSCURA_IO_STREAM_MAX_*`) and streams via `IO.read`.

---

## 10.8 Screencast

`Page.startScreencast` stores a `ScreencastState` in `CdpContext` with format/quality/max dimensions/everyNthFrame. The processor ticks at 30 Hz and, when active:

1. pumps the page event loop;
2. prepares resources;
3. captures a viewport frame;
4. encodes PNG/JPEG;
5. emits `Page.screencastFrame` with `sessionId`;
6. waits for `Page.screencastFrameAck` before sending more (ack pacing).

There is no compositor thread, so screencast is best-effort and can be starved by long JS/layout tasks. The 30 Hz tick uses `Skip` to avoid a backlog after a stall.

---

## 10.9 Browser contexts and persistence

`CdpContext` holds:

- `pages: Vec<Page>`;
- `sessions: HashMap<session_id, page_id>`;
- `browser_contexts: HashMap<id, Arc<BrowserContext>>`;
- `default_context`;
- counters for pages/contexts/sessions/isolated ids;
- DOM document caches, screencasts, IO streams, fetch state;
- preload scripts and per-page ownership;
- lifecycle/event subscriptions.

`Target.createBrowserContext` creates an isolated context; `disposeBrowserContext` drops it. Pages in a context share cookies/storage; different contexts do not.

Each connection starts from a clone of the persistence template. On exit, only changed cookies/localStorage are merged back. This avoids last-writer-wins clobbering.

---

## 10.10 Limits and failure behaviour

| Limit | Value |
|-------|------:|
| Live connections | 128/worker default |
| Pending WS handoffs | 128 |
| Max connection stack | 512 MiB reserve |
| Shutdown drain | 3,000 ms |
| Deferred messages | 256 |
| Pending CDP evaluations | bounded by client/command timeouts |
| IO streams | env entries/bytes |
| Response bodies | env entries/bytes |
| Screencast rate | 30 Hz |
| CDP command watchdog | env ms |
| Frame pending docs | 64 / 32 MiB |
| PDF pages | 250 |

When the connection cap is hit, the client receives `503 Service Unavailable` with a reason header. When the command watchdog fires, the command returns an error and the isolate's termination flag is cleared before reuse.

---

## 10.11 Cost profile

| Cost | Driver |
|------|--------|
| Thread + 512 MiB reserve | per live connection |
| Context clone | per connection (cookie/storage maps) |
| JSON parse/serialize | every message/event |
| Base64 screenshots | 4/3 size increase |
| Event volume | network events can be thousands per page |
| V8 lock contention | multiple pages in one connection |
| Autonomous pump | wakeups while any page has JS |
| Screencast | 30 captures/sec + encode |

### Optimization notes

1. **WebSocket compression** is not enabled; large DOM/screenshot events are uncompressed.
2. **Screenshots are base64** in JSON; unavoidable for CDP, but JPEG/quality can cut bytes substantially.
3. **Network event volume** can outweigh page HTML; filtering/capping events per resource type would cut CPU and memory.
4. **Per-connection context clone** duplicates storage; a copy-on-write/persistent overlay could reduce it.
5. **512 MiB stack reserve** limits connection density; iterative traversal would allow reduction.
6. **Fast paths** already avoid V8 for metadata calls; expanding them is low-risk.
7. **One connection = one V8 thread** means multi-page concurrency requires multiple connections. Document this for users; changing it is architectural.
