# 11. MCP Server

Primary sources: `crates/obscura-mcp/src/lib.rs` (3,726 lines), `http.rs` (660), `tests/*`.

---

## 11.1 What it is

`obscura mcp` exposes browser automation as Model Context Protocol tools. Two transports:

- **stdio** (default): newline-delimited JSON-RPC on stdin/stdout, for editor/agent integrations that spawn the process.
- **HTTP** (`--http`): `POST /mcp` JSON-RPC plus SSE responses, for remote/local agent clients.

The MCP server is a **single browser state** with multiple tabs. It does not expose CDP and does not accept arbitrary CDP methods; tools are a curated, agent-friendly subset.

---

## 11.2 JSON-RPC surface

| Method | Behaviour |
|--------|-----------|
| `initialize` | Returns protocol version, server info, capabilities |
| `notifications/initialized` | No-op |
| `tools/list` | Returns tool schemas |
| `tools/call` | Executes a named tool |
| `ping` | Health |
| Unknown | JSON-RPC error |

Tool results use MCP content blocks:

```json
{"content":[{"type":"text","text":"..."}]}
```

Errors are returned as tool results with `"isError": true` (so the agent sees the message) rather than transport errors. Screenshots/PDFs return `{"type":"image","data":"<base64>","mimeType":"image/png"}`.

---

## 11.3 Tools

38 tools, grouped:

### Navigation / tabs

| Tool | Purpose |
|------|---------|
| `browser_navigate` | Go to URL, wait for load |
| `browser_back` / `browser_forward` / `browser_reload` | History |
| `browser_tab_new` / `browser_tab_list` / `browser_tab_switch` / `browser_tab_close` | Tab management |
| `browser_close` | Close active tab/all |

### Inspection

| Tool | Purpose |
|------|---------|
| `browser_snapshot` | Accessibility/DOM snapshot with element refs |
| `browser_extract` | Extract text/HTML/attributes |
| `browser_markdown` | HTML → Markdown |
| `browser_links` | Links |
| `browser_interactive_elements` | Clickable/fillable elements |
| `browser_detect_forms` | Form discovery |
| `browser_get_attribute` | Attribute read |
| `browser_search` | Search page text |
| `browser_count` | Count selector matches |

### Interaction

| Tool | Purpose |
|------|---------|
| `browser_click` | Click by ref/selector |
| `browser_fill` | Set input value |
| `browser_type` | Type text |
| `browser_press_key` | Key event |
| `browser_select_option` | `<select>` |
| `browser_scroll` | Scroll |
| `browser_fill_form` | Multi-field form fill |

### Waiting / JS

| Tool | Purpose |
|------|---------|
| `browser_wait_for` | Wait for selector |
| `browser_wait_for_text` | Wait for text |
| `browser_wait_for_function` | Wait for JS predicate |
| `browser_evaluate` | Evaluate JS |

### Network / storage

| Tool | Purpose |
|------|---------|
| `browser_network_requests` | Request log |
| `browser_get_cookies` / `browser_set_cookie` / `browser_clear_cookies` | Cookies |
| `browser_storage_state` / `browser_set_storage_state` | Cookies + localStorage snapshot/restore |

### Media / diagnostics

| Tool | Purpose |
|------|---------|
| `browser_screenshot` | PNG/JPEG screenshot |
| `browser_pdf` | PDF |
| `browser_console_messages` | Console log |

`browser_snapshot` assigns stable-in-snapshot refs (`e1`, `e2`, ...) to interactive elements. Refs are wiped on navigation/tab switch and refilled on the next snapshot; this avoids agents guessing CSS selectors.

---

## 11.4 `BrowserState`

```rust
pub struct BrowserState {
    tabs: BTreeMap<String, Page>,   // stable tab-1, tab-2 ordering
    active_tab: Option<String>,
    tab_counter: u32,
    context: Arc<BrowserContext>,
    user_agent: Option<String>,
    operator_network_hints: bool,
    console_messages: Vec<String>,
    interactive_refs: HashMap<String, ElementRef>,
    ref_generation: u64,
}
```

- One `BrowserContext` is shared by all tabs, so cookies/localStorage are shared (like one browser profile).
- `page_mut()` lazily creates `tab-1` with id `"mcp-page"` and console capture enabled.
- Tabs are `Page`s. Switching tabs uses `suspend_js`/`resume_js` so inactive tabs do not hold V8 isolates; this bounds memory for many tabs at the cost of reconstruction latency.
- `interactive_refs` is per active tab and per snapshot generation.
- `console_messages` accumulates across calls; it is not automatically bounded, so a noisy page can grow it (a potential memory lever).

`BrowserState::new` reads `OBSCURA_STORAGE_DIR` directly because `--storage-dir` is a global CLI flag that may not be threaded into the MCP constructor. This was a bug fix; keep the env path if refactoring.

---

## 11.5 HTTP transport

`http.rs::run`:

- Parses host/port, requires `OBSCURA_MCP_TOKEN` (≥32 bytes) for non-loopback binds.
- Binds `TcpListener`, accepts with a `Semaphore` connection cap.
- Each connection is handled by a spawned task that reads HTTP requests with timeouts.
- Requests are sent to a single `mpsc` queue and processed **serially** by the main loop, because `BrowserState` is `!Send` (contains `Page`/V8).
- While idle, the loop can pump the active page's autonomous event loop (same wake-driven approach as CDP).
- Responses are JSON; `Accept: text/event-stream` gets SSE framing for streaming/long-running calls.

### Limits

| Limit | Value |
|-------|------:|
| Request line | 8 KiB |
| Header line | 16 KiB |
| Total headers | 64 KiB |
| Body | 1 MiB |
| Batch items | 64 |
| Pending requests | 32 |
| Connections | semaphore cap |
| Read timeout | per-request timeout |

These prevent a local/remote client from exhausting memory with giant JSON bodies or header floods.

### Security

- Loopback default; non-loopback requires token.
- `OBSCURA_MCP_ALLOWED_ORIGINS` gates browser-origin requests (mitigates a malicious local web page driving the session).
- CORS preflight handled explicitly.
- `Content-Type` must be JSON for POST.
- Path must be `/mcp`; everything else 404s.

SSE connections are tested not to wedge the server (`sse_stream_does_not_wedge.rs`).

---

## 11.6 stdio transport

`run` (lib.rs) reads line-delimited JSON-RPC from stdin and writes responses to stdout. Logs go to stderr (important: stdout is protocol-only). The loop is synchronous over `BrowserState`; long tool calls block subsequent messages, which is acceptable for single-agent use but means no parallel tool execution.

`initialize` negotiates protocol version; tool schemas are returned from a static list. `tools/call` dispatches by name; unknown names return an error result.

---

## 11.7 Media tools

Screenshot/PDF are behind `#[cfg(feature = "render")]`. They:

1. get the active page;
2. prepare resources/settle;
3. capture viewport/full page or PDF;
4. base64-encode;
5. return an image content block.

Limits mirror CDP: capture dimensions/pixels, PDF pages/bytes. MCP returns an error block on failure rather than dropping the connection.

---

## 11.8 Cost profile

| Operation | Cost |
|-----------|------|
| `browser_navigate` | Full navigation (isolate, parse, resources) |
| `browser_snapshot` | DOM/AX traversal + ref table |
| `browser_screenshot` | Layout + paint + PNG + base64 (4/3) |
| `browser_pdf` | Multi-page raster + PDF + base64 |
| `browser_evaluate` | V8 |
| `browser_markdown` | HTML serialize + JS conversion |
| Tab switch | Runtime suspend/resume reconstruction |
| Console log | Unbounded Vec growth |

MCP is not designed for high concurrency; it is an agent-facing convenience layer. Performance work should focus on navigation, snapshot size and screenshot encoding, not RPC throughput.

---

## 11.9 Optimization notes

1. **Console ring buffer.** Replace unbounded `Vec<String>` with a capped ring; agents rarely need thousands of messages.
2. **Snapshot size.** The snapshot/ref table can be large; cap elements and omit hidden/non-interactive nodes by default.
3. **Screenshot defaults.** Return JPEG or downscaled PNG unless full fidelity is requested.
4. **Tab suspension is already a win.** Document its reconstruction cost and avoid switching tabs in tight loops.
5. **Serialized HTTP processing** is intentional; do not make `BrowserState` shared across threads without an isolate-per-thread redesign.
6. **Tool schema size** is paid on every `tools/list`; static and small today, but keep it lean.
