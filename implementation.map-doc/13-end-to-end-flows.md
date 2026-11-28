# 13. End-to-End Flows

Sequence-level views of the main operations. Timing notes are qualitative unless a measurement is cited in [14-resource-map.md](14-resource-map.md).

---

## 13.1 `fetch --dump html`

```mermaid
sequenceDiagram
    participant U as User
    participant CLI as obscura CLI
    participant CTX as BrowserContext
    participant P as Page
    participant NET as ObscuraHttpClient
    participant DOM as DomTree
    participant JS as ObscuraJsRuntime
    participant R as Renderer

    U->>CLI: fetch URL --dump html
    CLI->>CTX: with_storage_and_network
    CLI->>P: Page::new
    CLI->>P: navigate_with_wait
    P->>NET: GET URL
    NET-->>P: status, headers, body bytes
    P->>P: record network event + store body
    P->>P: decode charset
    P->>DOM: parse_html
    P->>JS: init_js (new isolate/context)
    JS->>DOM: owns DOM
    P->>NET: fetch stylesheets (if any)
    P->>JS: execute_scripts + event loop
    P->>R: prepare_screenshot_resources (render feature)
    P->>P: build frames / lifecycle / settle
    CLI->>P: settle_page
    CLI->>P: with_dom -> outer_html
    CLI-->>U: HTML
```

**Dominant costs:** network, body copy, parse, isolate init, scripts. For a static page with no JS, isolate init and render warmups can exceed the parse itself.

---

## 13.2 `fetch --dump original`

```mermaid
sequenceDiagram
    participant U as User
    participant CLI as obscura CLI
    participant NET as ObscuraHttpClient

    U->>CLI: fetch URL --dump original
    CLI->>NET: fetch_original_bytes
    NET-->>CLI: bytes
    CLI-->>U: raw bytes
```

No DOM, no V8, no render. This is the reference for minimum possible fetch cost.

---

## 13.3 `scrape` with worker pool

```mermaid
sequenceDiagram
    participant CLI as Parent CLI
    participant Q as run_bounded
    participant Pool as ScrapePool
    participant W1 as obscura-worker 1
    participant W2 as obscura-worker 2

    CLI->>Pool: new (spawn concurrently)
    Pool->>W1: spawn + init
    Pool->>W2: spawn + init
    CLI->>Q: URLs, concurrency
    Q->>Pool: acquire
    Pool-->>Q: W1
    Q->>W1: {"cmd":"navigate",url}
    W1->>W1: new context + page
    W1-->>Q: {title,url,status}
    Q->>W1: {"cmd":"evaluate",expr}
    W1-->>Q: value
    Q->>Pool: release W1
    Q->>Pool: acquire
    Pool-->>Q: W2
    Note over W1: after 64 pages: terminate
    Pool->>W1: shutdown
    CLI-->>CLI: JSON results in input order
```

**Cost note:** every URL gets a new `BrowserContext` + `Page`; every page navigation creates a new isolate. Process recycling bounds leaks but adds startup cost.

---

## 13.4 CDP navigation + evaluation

```mermaid
sequenceDiagram
    participant C as CDP client
    participant IO as WS I/O thread
    participant PX as cdp_processor
    participant D as dispatch
    participant P as Page
    participant JS as ObscuraJsRuntime

    C->>IO: WS Page.navigate
    IO->>PX: ServerMessage
    PX->>D: process_cdp_message
    D->>P: navigate_with_wait
    P->>P: fetch/parse/init_js/scripts
    P-->>P: lifecycle events queued
    PX->>PX: drain events
    PX->>IO: Page.frameNavigated / lifecycleEvent
    IO-->>C: WS events
    C->>IO: Runtime.evaluate
    IO->>PX: message
    PX->>D: dispatch
    D->>JS: start_cdp_evaluation
    JS-->>PX: ready
    PX->>D: finish
    PX->>IO: Runtime.evaluate result
    IO-->>C: WS result
```

**Concurrency:** each connection has its own processor thread and `v8_lock`. Two connections can evaluate in parallel; two pages in one connection serialize.

---

## 13.5 Screenshot (CLI)

```mermaid
sequenceDiagram
    participant CLI as CLI
    participant P as Page
    participant R as Renderer
    participant NET as Page transport

    CLI->>P: set_viewport (before nav)
    CLI->>P: navigate_with_wait
    P->>R: warmup image/font resources
    P->>NET: fetch render resources
    CLI->>P: settle
    CLI->>P: screenshot / screenshot_region
    P->>R: prepare_dom (cascade + layout)
    R->>NET: load missing images/fonts
    P->>R: paint_prepared
    R-->>P: RGBA pixmap
    P->>R: PNG encode
    P-->>CLI: PNG bytes
```

**Cost note:** layout and paint are synchronous; resource warmups before layout can add network latency that the caller may not need for a small above-the-fold capture.

---

## 13.6 PDF

```mermaid
sequenceDiagram
    participant C as Client
    participant P as Page
    participant R as Renderer
    participant PDF as PDF writer

    C->>P: printToPDF(options)
    P->>R: prepare (print media)
    R->>R: paginate content
    loop each page (<=250)
        R->>R: raster page (<=16M px)
        R->>PDF: embed image
    end
    PDF-->>C: PDF bytes (<=64MB)
```

PDF is raster-based and memory-heavy. `MAX_PDF_TOTAL_RASTER_PIXELS` bounds total work; output is capped.

---

## 13.7 Request interception

```mermaid
sequenceDiagram
    participant Page as Page JS
    participant OP as op_fetch_url
    participant CH as intercept channel
    participant PX as cdp_processor
    participant C as CDP client

    Page->>OP: fetch(url)
    OP->>CH: InterceptedRequest
    CH->>PX: request paused
    PX->>C: Fetch.requestPaused
    C->>PX: Fetch.continueRequest
    PX->>OP: resolve action
    OP->>OP: perform request
    OP-->>Page: Response
```

Navigation interception uses the same channel before the main document fetch. While paused, new commands that would re-enter V8 are deferred to avoid the `TryGetCurrent` invariant.

---

## 13.8 MCP tool call

```mermaid
sequenceDiagram
    participant A as Agent
    participant M as MCP server
    participant S as BrowserState
    participant P as Page

    A->>M: tools/call browser_navigate
    M->>S: page_mut()
    S->>P: navigate
    P-->>S: loaded
    M-->>A: text result
    A->>M: tools/call browser_snapshot
    M->>S: snapshot
    S->>P: AX/DOM traversal
    S-->>M: snapshot + refs
    M-->>A: content
```

MCP requests are serialized through one `BrowserState`; the browser work is the same as CLI/CDP.

---

## 13.9 Iframe load

```mermaid
sequenceDiagram
    participant P as Page
    participant JS as Runtime
    participant F as Frame queue
    participant FR as FrameRealm

    P->>JS: init_js (main realm)
    P->>JS: execute iframe loader script
    JS->>F: queue PendingFrameWork
    P->>F: build_document_frames
    F->>FR: navigate + create realm
    FR->>JS: share ops/state
    FR-->>P: frame events
```

Frames share the isolate and event loop; a frame's scripts can block the page. Pending frame docs/bytes are capped.

---

## 13.10 State transitions

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Loading: navigate
    Loading --> DomContentLoaded: parse + scripts
    DomContentLoaded --> Loaded: load event
    Loaded --> NetworkIdle: idle threshold
    Loaded --> Failed: timeout/error
    NetworkIdle --> Loaded: new activity
    Failed --> Idle: next navigate
    Loaded --> Idle: next navigate
```

`LifecycleState` drives CDP lifecycle events and `WaitUntil`. A failed navigation leaves the Page inspectable (partial DOM if available) but not runnable until the next navigation.

---

## 13.11 Where time goes (qualitative)

| Flow | Likely dominant | Evidence needed |
|------|-----------------|-----------------|
| Static HTML fetch | network, parse, isolate init | phase timings |
| JS SPA fetch | script execution, network | V8 profile |
| Screenshot | layout/paint, image/font fetch, PNG encode | render timing |
| Scrape crawl | process/context/isolate init per URL, network | CPU profile |
| CDP automation | protocol serialization, V8, page waits | per-command timing |
| MCP | navigation + snapshot/screenshot | tool timing |
| PDF | rasterization + encoding | PDF phase timing |

The optimization plan starts by filling these evidence gaps. See [15-x4-optimization-levers.md](15-x4-optimization-levers.md).
