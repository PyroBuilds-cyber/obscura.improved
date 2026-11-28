# 5. Navigation Lifecycle

This document follows one top-level navigation from `page.navigate()` to a settled document. It is the spine that connects network, DOM, JS and render.

Primary source: `crates/obscura-browser/src/page.rs` (12,703 lines).

---

## 5.1 Entry points and layers

```text
Page::navigate(url)
  └─ navigate_with_wait(url, WaitUntil::Load)
       └─ navigate_with_wait_post(url, wait, "GET", "")
            └─ within_navigation_deadline(...)
                 ├─ tokio::time::timeout(navigation_timeout)
                 └─ navigate_with_wait_post_inner(...)
                      ├─ file:// gate
                      ├─ for chain in 0..navigation_chain_limit
                      │    └─ navigate_single(...)
                      │         ├─ robots.txt
                      │         ├─ about:/data:/file:/http(s) response
                      │         ├─ decode + parse
                      │         ├─ init_js (fresh isolate)
                      │         ├─ fetch_stylesheets
                      │         ├─ execute_scripts
                      │         ├─ build_document_frames
                      │         └─ wait_until handling
                      └─ take_pending_navigation (JS redirect chain)
```

CDP, MCP, CLI `fetch` and the scrape worker all converge on `navigate_with_wait`/`navigate_with_wait_post`. There is no alternate navigation implementation.

### Timeout layers

| Layer | Default | Source |
|-------|---------|--------|
| Page-scoped navigation timeout | 30,000 ms | `DEFAULT_NAVIGATION_TIMEOUT_MS`, `OBSCURA_NAV_TIMEOUT_MS`, or `set_navigation_timeout` |
| JS redirect chain | 10 documents | `DEFAULT_NAVIGATION_CHAIN_LIMIT`, `OBSCURA_NAV_CHAIN_LIMIT` |
| Response body / resource cap | 64 MiB | `ResourceRequest::max_response_bytes`; `OBSCURA_FETCH_MAX_BODY_BYTES` for fetch |
| CLI hard process deadline | `timeout + wait × passes + 10 s` | daemon thread in `run_fetch` |
| Script execution phase | 30 s | `OBSCURA_SCRIPT_DEADLINE_MS` (documented) |
| CDP command watchdog | configurable | `OBSCURA_CDP_COMMAND_TIMEOUT_MS` |

`within_navigation_deadline` wraps the entire inner chain in one `tokio::time::timeout`. If it expires **after** an HTML body was received, `retain_interrupted_document` keeps the partial DOM (marked incomplete), records the network event, and returns an error whose message says the HTML was retained. This avoids turning a slow page into an empty page.

---

## 5.2 `navigate_with_wait_post_inner`: chain driver

1. `sync_history_updates()` applies any same-document `pushState`/`replaceState` changes from the runtime to the page history.
2. **file:// gate.** If the target is `file:` and the context did not opt in, fail before doing anything. This one gate covers CLI, CDP `Page.navigate`, history traversal, `Target.createTarget` and MCP because they all call `Page`.
3. Start a deadline: `now + navigation_timeout()`.
4. Clear `network_events` (the per-navigation request log).
5. Loop up to `navigation_chain_limit`:
   - call `navigate_single`;
   - ask the runtime for a pending JS-initiated navigation (`location.href = ...`, form submit, history traversal);
   - block web→file cross-scheme navigation;
   - carry method/body/referrer/initiator into the next iteration;
   - if the cap is reached and another navigation is pending, return `TooManyClientNavigations`.
6. On success, `navigate_with_wait_post` pushes the final URL into history.

The loop is what makes a JS redirect chain (HTTP 302 → page script redirect → meta refresh) look like one navigation to the caller. Each hop resets the DOM and runtime, but shares one deadline and one chain budget.

---

## 5.3 `navigate_single`: one document

### Step 0 — state reset

- `navigation_timing = default`; records `fetchStart` just before fetch.
- `retire_render_resources()`: clears pending render loads from the previous document.
- lifecycle = `Loading`.
- `network_events` retains only intercepted Document events belonging to this page's id (so interception history can be reconciled).

### Step 1 — robots.txt

If `context.obey_robots` and scheme is http(s):

- compute origin;
- if not cached, GET `/robots.txt` through the same HTTP client and callbacks;
- parse into `RobotsCache` (max 4,096 entries, max 500 KiB body);
- if disallowed, lifecycle = `Failed`, return `Blocked by robots.txt`.

The robots cache is per `BrowserContext` (`Arc<RobotsCache>`), so pages/connections sharing a context share decisions. A fresh scrape context pays one robots fetch per origin if enabled.

### Step 2 — scheme handling

| Scheme | Handling |
|--------|----------|
| `about:` | `navigate_blank()`, set referrer, `init_js()`, run preload scripts (`Page.addScriptToEvaluateOnNewDocument`, `Runtime.addBinding` shims) and `__obscura_init_frames()` with a 5 s timeout |
| `data:` | Parse MIME from the data URI header, decode body in memory, synthesize a 200 response |
| `file:` | Allowed only with context opt-in; delegated to net's file loader with the response cap |
| `http(s)` | Normal fetch, with interception first |
| other | URL parse succeeds but fetch will reject unsupported scheme |

For `about:blank`, no HTTP request occurs, but JS still starts. This matters for Puppeteer's `newPage()` → `exposeFunction` sequence.

### Step 3 — fetch or interception

`intercept_navigation(url, method, body, initiator)` is attempted first. If the CDP Fetch domain has paused the main document, the request is routed to the client and can be continued, fulfilled or failed. Otherwise:

- POST or document-initiated navigation uses `fetch_navigation_from_document`;
- direct navigation uses `do_fetch`.

The fetch reports:
- final URL after redirects;
- status and headers;
- body bytes;
- `redirected_from` chain.

A transport error maps to `PageError::NetworkError`; `Blocked` sets `navigation_blocked` so callers can distinguish SSRF/tracker blocks.

### Step 4 — record network event/body

`record_network_event_inner(..., "Document", status, headers, body.len())` creates a `NetworkEvent` with a request id. `store_response_body_with` stores the raw body + content type for CDP `Network.getResponseBody`. This is a **full copy of the document body** in addition to the decode/parse copy — a known memory multiplier.

If the request was intercepted, the last event is marked `intercepted = true`.

### Step 5 — error-status policy

If `status >= 400` and the body is empty, fail with `net::ERR_HTTP_RESPONSE_CODE_FAILURE`. Chrome does the same; otherwise a WAF's bare 403 would become an empty but "successful" document. A 404 **with** an HTML body still renders.

### Step 6 — decode

`decode_response_with_name(body, content_type)`:

1. HTTP `Content-Type` charset;
2. `<meta charset>` sniff in the first 1 KiB;
3. UTF-8 fallback.

It returns `(String, encoding_name)`, stored on the page for `document.characterSet` and legacy URL encoding.

### Step 7 — parse

- `plain_text_document_type(content_type)` detects `text/plain`, markdown, etc.
- Plain text becomes a single `<pre>` document (prevents `<word>` being parsed as an element).
- Otherwise `parse_html(&body_text)` uses html5ever into `DomTree`.

The parsed DOM replaces `self.dom`; the old DOM and its runtime are dropped on `init_js`.

### Step 8 — metadata

- title from `<title>` text content;
- URL: final response URL if redirected, else requested URL;
- referrer;
- content type (base MIME without parameters);
- `self.dom = Some(dom)`.

### Step 9 — `init_js`

This is the expensive step. `init_js`:

1. clears suspended script ids and CDP object state;
2. clears pending frame work;
3. if a runtime exists: clears `frames` first, then drops `js` (V8 handles must die before their isolate);
4. creates `ObscuraJsRuntime::with_base_url_and_proxy`;
5. configures watchdog scope, URL, encoding, content type, title, referrer, session history;
6. configures stealth UA/platform or normal UA/platform;
7. applies locale, geolocation, viewport, screen override, device scale;
8. attaches cookie jar, localStorage, IndexedDB, sessionStorage, HTTP client, callbacks, blocked URLs;
9. attaches interception page id, sender, patterns;
10. attaches runtime/console event flags;
11. moves the new `DomTree` into the runtime state;
12. sets navigation timing, preload scripts;
13. calls `run_page_init()` or `run_incomplete_page_init()`;
14. applies media preferences and executes `globalThis.devicePixelRatio=...`.

The runtime now owns the DOM. `Page::with_dom` and `Page::dom` borrow through the runtime.

### Step 10 — author stylesheets

`fetch_stylesheets()`:

- discovers `<link rel~="stylesheet">` in document order, skipping `disabled`;
- discovers `@import` in inline `<style>` blocks;
- resolves relative URLs against `<base href>` or the document URL;
- fetches each unique URL once (network dedupe separate from cascade expansion);
- follows imports recursively to depth 4, max 128 resources;
- records response URL and origin-cleanliness;
- returns `(target, css, origin_clean, response_url)`.

The CSS bytes are installed in **native DOM state** via `dom.append_external_stylesheet(owner, css, origin_clean)`, never a synthetic `<style>` that page JS could read. Linked sheets get a script that registers CSSOM state and dispatches `load`; cross-origin CSS remains unreadable through DOM text.

This is a major performance decision: CSS is fetched eagerly during navigation even for a plain HTML dump that will never render. `MAX_STYLESHEET_RESOURCES = 128`, `MAX_STYLESHEET_IMPORT_DEPTH = 4`.

### Step 11 — iframe kickoff

Executes a small script that finds `iframe[src]` and calls `_loadIframeSrc(src)` for non-`about:blank` sources. Frames are queued as `PendingFrameWork`, not navigated synchronously; `build_document_frames()` later creates realms/events.

Limits: 64 pending frame documents, 32 MiB pending frame bytes (`MAX_PENDING_FRAME_DOCUMENTS`, `MAX_PENDING_FRAME_BYTES`), configurable live-frame and message-queue budgets via `OBSCURA_MAX_LIVE_FRAMES`, `OBSCURA_FRAME_MESSAGE_QUEUE_*`.

### Step 12 — render warmup (feature `render`)

Immediately after DOM/JS setup, `prepare_screenshot_resources(warmup_ms)` starts fetching images/fonts that CSSOM reads may need. Default budget `OBSCURA_RENDER_RESOURCE_WARMUP_MS = 1000`.

Rationale in the source: a framework calling `getComputedStyle()` synchronously would otherwise hit the renderer's synchronous resource loader and pin V8 for seconds. The warmup is bounded so navigation cannot wait forever on decorative assets.

**Cost:** every navigation with `render` enabled scans the DOM and may fetch images/fonts even when the caller only wants HTML. This is one of the clearest "do less" levers.

### Step 13 — scripts

`execute_scripts()` runs the document's scripts after the DOM is parsed. The driver distinguishes:

- parser-blocking scripts (`document.write` inserted, `has_pending_parser_blocking_scripts`);
- load-delaying scripts (connected dynamic scripts before load);
- ordinary post-load dynamic scripts;
- modules and inline modules with a module budget (`OBSCURA_MODULE_BUDGET_MS`, hostcall grace).

It then drives the event loop until script work reaches its boundary. `OBSCURA_SCRIPT_DEADLINE_MS` bounds the phase.

After scripts, `context.save_local_storage()` flushes changed origins.

### Step 14 — post-script render warmup

A second `prepare_screenshot_resources` pass (default 1,000 ms, `OBSCURA_RENDER_RESOURCE_POST_SCRIPT_WARMUP_MS`) discovers responsive images, inline styles and `@font-face` rules created by scripts. Known parser resources are filtered by the render cache, so ordinary pages pay only a scan.

### Step 15 — lifecycle events and frames

- lifecycle = `DomContentLoaded`.
- `build_document_frames().await` creates frame realms and emits frame events. This happens **before** any `wait_until` return because Puppeteer/Playwright expect frames as soon as `Page.navigate` returns; the source notes that clients otherwise see a page with no frames.
- If `wait_until == DomContentLoaded`, return.
- Update title from `document.title`.
- lifecycle = `Loaded`.
- For `NetworkIdle0/2`, `wait_for_network_idle_until(threshold, deadline)` polls in-flight requests and arms a watchdog for the remaining time.

---

## 5.4 `settle`: post-load event-loop driving

`Page::settle(max_ms)` is used by CLI `fetch --wait`, scrape after evaluation, MCP waits and CDP capture preparation.

Algorithm:

```text
loop until budget exhausted:
    drive one bounded event-loop turn
    if a pending frame document completed:
        attach its realm (runs its scripts, may start more timers/fetches/frames)
    if runtime idle and no pending frames: stop
```

It alternates runtime pumping and frame attachment because attaching a frame realm executes its scripts, which can create more work. `MAX_PENDING_FRAME_DOCUMENTS` bounds the frame queue.

`settle_for_duration` is the fixed-delay variant: it runs the event loop for the whole interval rather than returning early on idle. CLI `--wait N` is fixed; the default 5 s is adaptive (stops at quiescence).

Inside the runtime, `run_event_loop_bounded` uses cooperative turns so a continuously ready page scheduler (rAF, zero-delay timers) cannot starve Tokio. The watchdog is armed once for the whole pump plus a synchronous floor, not per task.

### Network-idle interaction

`wait_for_network_idle_until` does not simply sleep. It checks `http_client.is_network_idle()`, services pending render resources, advances frames, and repeats until the idle threshold or deadline. `NetworkIdle0` requires zero in-flight; `NetworkIdle2` allows two.

---

## 5.5 History and same-document navigation

`Page` keeps:

- `history: Vec<String>` — visit order;
- `history_index` — current position;
- `document_history_start` — first entry of the current document;
- `pending_history_traversal` — target index for `history.go()`.

`push_history` appends after a successful navigation and truncates forward entries. `push_same_document_history` handles `pushState`. The JS runtime has a mirror (`SessionHistory`) and `sync_js_session_history` reconciles them after navigation. This duplication exists because JS `history` must be observable synchronously while Page owns the CDP-visible history.

`Page.getNavigationHistory` reads the Page side; `Page.navigateToHistoryEntry` triggers a navigation and moves the cursor instead of appending.

---

## 5.6 Failure modes and state

| Failure | Page state | Caller sees |
|---------|------------|-------------|
| DNS/TLS/connect error | `Failed` | `PageError::NetworkError` |
| SSRF/tracker block | `Failed`, `navigation_blocked = true` | error text; `navigation_was_blocked()` |
| Robots disallow | `Failed` | `Blocked by robots.txt` |
| HTTP ≥400 with empty body | `Failed` | `ERR_HTTP_RESPONSE_CODE_FAILURE` |
| Timeout after HTML body | `Failed`, partial DOM retained, no JS | error mentioning retained HTML |
| Body timeout | `Failed`, partial DOM if `DocumentProgress` captured it | error |
| JS redirect chain exceeded | previous doc state | `TooManyClientNavigations` |
| file:// without opt-in | unchanged | explicit disabled error |

`retain_interrupted_document` deliberately does **not** start JS on the partial DOM: it parses, marks incomplete, records the network event, drops frames/runtime, and leaves the document inspectable. This makes partial-failure scraping possible without pretending the page loaded.

---

## 5.7 Timing instrumentation

`NavigationTiming` records at least:

- `fetchStart`
- `responseEnd`
- `domLoading`

and is shared with JS (`performance.timing`/navigation timing surface). The source records more phases in the runtime. `OBSCURA_RENDER_TIMING` enables render timing evidence, and `OBSCURA_RENDER_EVIDENCE_DIR` selects where evidence is written.

For optimization work, instrument these boundaries rather than guessing:

| Phase | What to measure |
|-------|-----------------|
| fetchStart → responseEnd | DNS, connect, TLS, TTFB, body |
| responseEnd → domLoading | decode + parse |
| domLoading → scripts done | JS bootstrap/execute |
| scripts done → DCL | frame setup, warmups |
| DCL → load | network idle, late resources |
| load → settle end | timers/rAF/async work |
| capture | layout, paint, encode |

The prior benchmarks measured whole-command wall time and process CPU, not these phases. Phase-level data is the first requirement for a credible 4× plan.

---

## 5.8 Navigation cost summary

For a typical HTML page with JS and CSS, the order of magnitude is:

1. HTTP request/response (network-bound).
2. Body copy into `Response` + network event store (2× body bytes).
3. Decode to `String` (up to 2–3× bytes in UTF-16/UTF-8).
4. html5ever parse into arena (nodes + strings + attributes).
5. V8 isolate/context construction from snapshot.
6. Bootstrap initialization and page init scripts.
7. Stylesheet fetch + parse + cascade (if render).
8. Script execution, event loop.
9. Frame realms.
10. Render warmup resource scans/fetches (if render).
11. Settle/timers.

The map's optimization thesis is that steps 2–3, 5–6, 7 and 10 are often unnecessary or repeatable for the requested output. See [15-x4-optimization-levers.md](15-x4-optimization-levers.md).
