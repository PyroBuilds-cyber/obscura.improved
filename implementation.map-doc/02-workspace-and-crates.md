# 2. Workspace and Crate Graph

## 2.1 Workspace layout

`Cargo.toml` defines a resolver-2 workspace with 10 members and three excluded vendored crates:

```text
crates/
├── obscura-dom        DOM, HTML parser, selectors, serialization
├── obscura-ssrf       private/special IP policy
├── obscura-net        HTTP, cookies, robots, encoding, interception
├── obscura-browser    BrowserContext + Page orchestration
├── obscura-js         V8 runtime, bootstrap, ops, frames, IndexedDB
├── obscura-render     CSS, layout, text, paint, screenshots, PDF
├── obscura-cdp        CDP server + domains
├── obscura-mcp        MCP server + tools
├── obscura-cli        obscura / obscura-worker binaries
├── obscura            Rust embedding API
└── test-support       allocation-counting test helper
vendor/
├── taffy              vendored layout engine
├── cosmic-text        vendored text shaping/line breaking
└── wreq-util          stealth HTTP helpers
```

### Size inventory (snapshot)

| Crate | `.rs` files | Lines | Share | Role |
|-------|------------:|------:|------:|------|
| `obscura-render` | 12 | 81,350 | 39.7% | Largest by far; CSS/layout/paint |
| `obscura-js` | 29 | 46,932 | 22.9% | V8 runtime + web shims |
| `obscura-cdp` | 76 | 30,317 | 14.8% | Protocol surface + integration tests |
| `obscura-browser` | 13 | 16,439 | 8.0% | Page lifecycle |
| `obscura-net` | 15 | 8,882 | 4.3% | Network |
| `obscura-dom` | 6 | 7,048 | 3.4% | DOM |
| `obscura-cli` | 19 | 6,557 | 3.2% | Entrypoints |
| `obscura-mcp` | 6 | 4,806 | 2.3% | MCP |
| `obscura` | 19 | 2,630 | 1.3% | Embedding API + tests |
| `obscura-ssrf` | 1 | 139 | 0.1% | IP policy |
| `test-support` | 1 | 43 | 0.0% | Test helper |
| **Total** | **197** | **205,143** | **100%** | |

Counts include inline `#[cfg(test)]` modules and standalone `tests/*.rs`. `obscura-cdp` has 76 files because 60+ are integration tests, not because the server is that fragmented.

---

## 2.2 Dependency graph

```mermaid
flowchart LR
    SSRF[obscura-ssrf]
    DOM[obscura-dom]
    NET[obscura-net]
    RENDER[obscura-render]
    JS[obscura-js]
    BROWSER[obscura-browser]
    CDP[obscura-cdp]
    MCP[obscura-mcp]
    CLI[obscura-cli]
    API[obscura]

    NET --> SSRF
    JS --> DOM
    JS --> NET
    JS -. render feature .-> RENDER
    BROWSER --> DOM
    BROWSER --> NET
    BROWSER --> JS
    BROWSER -. render feature .-> RENDER
    RENDER --> DOM
    RENDER --> SSRF
    CDP --> BROWSER
    CDP --> JS
    CDP --> NET
    MCP --> BROWSER
    CLI --> BROWSER
    CLI --> CDP
    CLI --> MCP
    CLI --> JS
    API --> BROWSER
    API --> NET
```

Solid edges are unconditional; dotted edges exist only with the `render` feature. `obscura-cdp` and `obscura-mcp` are siblings, not layers: neither depends on the other. The CLI is the only crate that knows all surfaces.

### Dependency implications

- **`obscura-render` is optional.** A build without `--features render` cannot screenshot, PDF, or use layout-dependent JS geometry. Several `Page` methods and JS ops are behind `#[cfg(feature = "render")]`.
- **`obscura-js` depends on `obscura-render` only for paint.** The core JS runtime does not require the renderer.
- **`obscura-net` is the only crate that talks to the network.** JS's `op_fetch_url` uses `obscura_net::ObscuraHttpClient` through page state, not a second HTTP stack (except the stealth `wreq` client, which is still owned by `obscura-net`).
- **`obscura-ssrf` is tiny and dependency-free.** It can be unit-tested in isolation and is used by both reqwest and the JS fetch path.

---

## 2.3 Crate-by-crate responsibilities

### `obscura-dom` (7,048 lines)

| File | Lines | Responsibility |
|------|------:|----------------|
| `tree.rs` | 3,560 | Arena DOM, `Node`, `NodeData`, tree mutation, shadow roots, forms, caches |
| `selector.rs` | 1,921 | `selectors` crate integration, parser, matcher, compiled selector cache |
| `tree_sink.rs` | 956 | `html5ever` TreeSink implementation, `parse_html`, fragments, srcdoc |
| `serialize.rs` | 532 | HTML serialization with escaping/depth limits |
| `lib.rs` | ~79 | Re-exports |

No network, no V8, no rendering. It is the cleanest layer to fuzz or benchmark in isolation.

### `obscura-ssrf` (139 lines)

A single `is_forbidden_ip`-style policy over IPv4/IPv6, including loopback, RFC1918, CGNAT, link-local, ULA, multicast, unspecified, v4-mapped and translation addresses. Tests live in `obscura-net` because they exercise the resolver integration.

### `obscura-net` (8,882 lines)

| File | Lines | Responsibility |
|------|------:|----------------|
| `client.rs` | 3,644 | `ObscuraHttpClient`, request profiles, redirects, cache, SSRF resolver, body limits |
| `cookies.rs` | 2,187 | Cookie jar, SameSite, CDP/JS views, persistence |
| `wreq_client.rs` | 1,121 | Stealth TLS-fingerprint transport |
| `encoding.rs` | 736 | Charset detection/decoding, URL query encoding |
| `robots.rs` | 379 | robots.txt cache and matching |
| `interceptor.rs` | ~147 | Request interception trait/action |
| `document_progress.rs` | 147 | Partial-document progress and interruption |
| `blocklist.rs`, `operator_hint.rs`, `lib.rs` | remainder | Tracker blocklist, operator hints, re-exports |

### `obscura-js` (46,932 lines)

| File | Lines | Responsibility |
|------|------:|----------------|
| `runtime.rs` | 29,986 | `ObscuraJsRuntime`, isolate lifecycle, event loop, modules, CDP objects, render-resource bridge |
| `ops.rs` | 10,639 | Native ops and `ObscuraState` |
| `frame.rs` | 2,069 | Child frame realms and messaging |
| `module_loader.rs` | 553 | ES module fetch/instantiate/evaluate |
| `import_map.rs` | 455 | Import map parsing/resolution |
| `indexed_db.rs` | 364 | In-memory IndexedDB |
| `cdp_watchdog.rs` | 258 | V8 termination watchdog |
| `write_stream.rs` | 229 | Web streams sink support |
| `markdown.rs`, `v8_flags.rs`, `lib.rs` | remainder | Markdown converter, V8 flags, exports |
| `js/bootstrap.js` | 20,674 | The web platform: DOM bindings, events, fetch, XHR, CSSOM, Canvas, WebCrypto, etc. |
| `js/indexed_db.js` | 790 | IndexedDB JS surface |

The bootstrap is embedded into a V8 startup snapshot at build time (`build.rs`), so a new isolate restores a pre-built context instead of parsing 20k lines of JS.

### `obscura-render` (81,350 lines)

| File | Lines | Responsibility |
|------|------:|----------------|
| `dom.rs` | 22,854 | DOM→layout tree, style resolution orchestration, retained styles, geometry queries |
| `paint.rs` | 21,091 | Display list, rasterization, text painting, images, resource cache, screenshot/PDF |
| `style.rs` | 11,291 | User-agent styles, property parsing/application, computed values |
| `css.rs` | 10,643 | Stylesheet parser, selector matching, cascade, invalidation maps, container queries |
| `inline.rs` | 6,037 | Inline formatting, text shaping, font handling |
| `lib.rs` | 3,022 | Shared types (`LayoutStyle`, `LayoutNode`, animation types) and Taffy adapter |
| `border.rs` | 452 | Border painting helpers |
| `bin/paint_file.rs` | ~? | Standalone paint harness |
| `tests/*` | ~? | Layout/text allocation tests |

This crate is where a large fraction of CPU and memory per rendered page is spent. It is also the least exercised path for plain `fetch --dump html` workloads.

### `obscura-browser` (16,439 lines)

| File | Lines | Responsibility |
|------|------:|----------------|
| `page.rs` | 12,703 | Everything a page does: navigation, scripts, frames, screenshots, events, history |
| `context.rs` | 754 | `BrowserContext`, storage/profile ownership, persistence |
| `pdf.rs` | 1,072 | PDF generation and page raster limits |
| `accessibility.rs` | 955 | Accessibility tree/name computation |
| `lifecycle.rs` | ~? | `LifecycleState`, `WaitUntil`, navigation timing |
| `profiles.rs` | 103 | 8 Chrome UA/platform profiles |
| `idle_deadline.rs` | 329 | Adaptive settle deadlines |
| `fork_virtual_url.rs` | ~? | Forked child URL handling |

### `obscura-cdp` (30,317 lines)

| Area | Lines | Responsibility |
|------|------:|----------------|
| `server.rs` | 5,573 | Listener, security, per-connection threads, processor loop, interception/screencast |
| `dispatch.rs` | 1,591 | Method routing, fast paths, `CdpContext`, event draining |
| `domains/page.rs` | 4,258 | Navigation, frames, capture, lifecycle, history |
| `domains/runtime.rs` | 1,262 | Evaluate, callFunctionOn, objects, console |
| `domains/dom.rs` | 1,227 | DOM tree queries and mutation |
| `domains/target.rs` | 668 | Targets and browser contexts |
| `domains/emulation.rs` | 616 | Device metrics, media, locale, timezone |
| `domains/input.rs` | 540 | Mouse/keyboard/touch |
| `domains/pdf.rs` | 535 | PDF |
| `domains/network.rs` | 435 | Network events and cookies |
| `domains/domsnapshot.rs` | 416 | Snapshot capture |
| `domains/fetch.rs` | 365 | Request interception |
| `domains/io.rs` | 283 | Streamed response bodies |
| `domains/storage.rs`, `accessibility.rs`, `lp.rs`, `browser.rs`, `mod.rs` | remainder | Cookies, a11y, long-poll, browser control |
| Tests | 60+ files | Protocol/integration coverage |

### `obscura-mcp` (4,806 lines)

| File | Lines | Responsibility |
|------|------:|----------------|
| `lib.rs` | 3,726 | JSON-RPC, tool schemas, 38 tool implementations, `BrowserState` |
| `http.rs` | 660 | HTTP/SSE transport, CORS, request limits |

### `obscura-cli` (6,557 lines)

| File | Lines | Responsibility |
|------|------:|----------------|
| `main.rs` | 3,415 | Clap definitions, dispatch, fetch/scrape/serve/MCP setup, dumps |
| `worker.rs` | 241 | NDJSON child worker |
| `pool.rs` | 267 | Multi-worker serve routing/recycle |
| `batch.rs` | 130 | Bounded ordered batch executor |
| `build.rs` | ~? | Embeds version/build metadata |

### `obscura` (2,630 lines)

Thin stable API: `Browser`, `BrowserConfig`, `Page`, cookie wrappers, error type, interception callbacks. Defaults to `api`; `stealth` and `render` are additive features.

### `test-support` (43 lines)

`allocations.rs`: an allocator wrapper/counter used by allocation-regression tests. Not a workspace member; pulled in by path from tests.

---

## 2.4 Binaries and test targets

| Target | Crate | Required features | Purpose |
|--------|-------|-------------------|---------|
| `obscura` | `obscura-cli` | `render`/`stealth` optional | Main CLI and server |
| `obscura-worker` | `obscura-cli` | same | NDJSON scrape child |
| `integration` | `obscura-cdp` | default | CDP integration test harness |
| `paint_file` | `obscura-render` | `paint` | Render an HTML file to an image for debugging |
| `basic` | `obscura` | `stealth` | Rust API example |

Release binary sizes observed in the prior work: `obscura.exe` ≈ 95 MB, `obscura-worker.exe` ≈ 80 MB. A `release-dist` profile exists with `opt-level = "s"`, fat LTO, one codegen unit and stripped symbols; the normal `release` profile keeps symbols and is much larger. This is directly relevant to the storage-dimension target.

---

## 2.5 Feature matrix

| Feature | Crate(s) | Enables |
|---------|----------|---------|
| `render` | `obscura-cli` → `obscura-browser/render`, `obscura-cdp/render`, `obscura-mcp/render` | Screenshots, PDF, layout geometry, Canvas raster, render-resource bridge |
| `stealth` | `obscura-cli` → browser/net/mcp | Tracker blocking, `wreq` TLS fingerprint, stealth UA/platform defaults |
| `paint` | `obscura-render` | TinySkia, image, font, SVG, HTTP resource loading for paint |
| `api` | `obscura` | Default embedding API |
| `stealth` (obscura) | `obscura` | API + browser stealth |
| `render` (obscura) | `obscura` | API + browser render |

A build with neither `render` nor `stealth` is a valid pure-DOM/network browser. It still parses HTML, runs JS, fetches subresources and supports CDP navigation/evaluation; it cannot screenshot or answer layout geometry queries that need the renderer.

Feature-gating mistakes are a recurring source of `cfg` complexity in `Page`, `ObscuraJsRuntime`, `CdpContext` and MCP. When optimizing, always measure the **feature set you ship**, because e.g. disabling `render` removes tens of megabytes and entire code paths.

---

## 2.6 Why the crate boundaries look like this

- **DOM is independent** so the parser and selector engine can be tested without V8 or a network.
- **SSRF is independent** so the security policy has one owner and no heavy dependencies.
- **Net is independent** so cookies/HTTP can be tested against fixtures without a browser.
- **JS owns V8** because `deno_core` and V8 handles dominate the `!Send` boundary; keeping them in one crate limits the blast radius.
- **Render is optional and huge** because not every user needs pixels; keeping it behind a feature avoids linking TinySkia/Cosmic Text/image codecs for pure scraping.
- **Browser is the orchestrator** because navigation is inherently cross-layer.
- **CDP/MCP are adapters**, deliberately siblings so neither protocol depends on the other.

The main architectural cost of these boundaries is that `Page` must expose many narrow methods (`with_dom`, `isolate_handle`, `take_pending_*`, `seed_render_resource`, ...) that leak internals across crates. These methods are visible in the file index and are useful anchors for tracing a feature end-to-end.

---

## 2.7 Vendored dependencies

| Vendor | Why vendored | Risk |
|--------|--------------|------|
| `taffy` | Layout engine; patched for Obscura needs | Diverges from upstream; must track security fixes manually |
| `cosmic-text` | Text shaping/line breaking | Same |
| `wreq-util` | Stealth HTTP fingerprint helpers | Same |

`Cargo.lock` has roughly 490 package entries. Dependency count is a major contributor to binary size and compile time; the `release-dist` profile (LTO + strip) is the existing lever.
