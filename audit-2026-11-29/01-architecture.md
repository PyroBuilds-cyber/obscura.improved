# Architecture map

## Workspace shape

The workspace has ten library/binary crates plus vendored layout and text
engines. It is roughly 215k lines of Rust before generated JS and vendor code.

| Crate | Responsibility | Main entry points |
|---|---|---|
| `obscura` | Small public Rust API facade over the browser and network crates | `lib.rs`, `api`/`render`/`stealth` features |
| `obscura-cli` | `obscura` binary: `serve`, `fetch`, `scrape`, `mcp` | `crates/obscura-cli/src` |
| `obscura-browser` | `BrowserContext`, `Page`, navigation, lifecycle, frames, network events | `page.rs`, `context.rs`, `lifecycle.rs` |
| `obscura-cdp` | Chrome DevTools Protocol server and domain handlers | `server.rs`, `src/domains/*` |
| `obscura-mcp` | MCP server and HTTP transport over the browser | `lib.rs`, `http.rs` |
| `obscura-js` | V8/deno_core runtime, DOM bindings, Web APIs, ops | `runtime.rs`, `ops.rs`, `js/bootstrap.js` |
| `obscura-render` | DOM/style/layout, text shaping and rasterization | `dom.rs`, `style.rs`, `inline.rs`, `paint.rs` |
| `obscura-dom` | HTML parsing and DOM tree | `tree.rs`, parser modules |
| `obscura-net` | HTTP transport, cookies, TLS/AIA, CORS, SSRF, proxies | `client.rs`, `aia.rs`, `cookies.rs` |
| `obscura-ssrf` | Shared private-network policy | `lib.rs` |
| `test-support` | Shared test fixtures | `src/lib.rs` |

`vendor/taffy` supplies flex/grid/block layout. `vendor/cosmic-text` supplies
shaping. Both are excluded from the workspace and pinned by path.

## Main request flow

1. A frontend asks for a URL: CLI `fetch`/`scrape`, a CDP `Page.navigate`, or an
   MCP tool call.
2. `obscura-browser::Page` checks robots policy and private-network policy,
   then fetches the document through `ObscuraHttpClient` (or
   `StealthHttpClient` when the stealth feature is built).
3. `obscura-net` applies SSRF, cookie, proxy and TLS policy. `aia.rs` can fetch
   missing intermediates from a leaf certificate's AIA `caIssuers` URL and
   retry the handshake.
4. `obscura-dom` parses the response. `Page::init_js` creates a fresh V8 realm
   and installs the document, URL, storage, cookie jar, HTTP client, CSP and
   preload scripts.
5. `obscura-js` runs page script. DOM mutations, events and Web APIs are backed
   by native ops. Image, font and stylesheet loads go through the page
   transport; WebSocket uses a real tokio-tungstenite client.
6. With `render`, `obscura-render` builds a Taffy tree, lays out, shapes text and
   rasterizes screenshots/PDFs. Resource misses are reported back to the page
   runtime and loaded asynchronously.
7. CDP serializes page state, events and screenshots. MCP calls the same
   browser layer.

## Feature matrix

| Feature | Effect |
|---|---|
| `render` | Layout, geometry, screenshots, PDF, image/font cache; enables `obscura-render/paint` |
| `stealth` | BoringSSL/wreq transport, TLS impersonation, client hints, tracker blocking; requires NASM/CMake |
| `test-fault-injection` | Test-only scrape retry fault |
| defaults | Network + browser API without render or stealth |

The default host toolchain here is `x86_64-pc-windows-gnullvm`; it cannot find
`x86_64-w64-mingw32-clang`. All recorded builds use
`stable-x86_64-pc-windows-msvc`. Stealth cannot be built on this host because
BoringSSL needs NASM/CMake.

## Trust boundaries

- **Network to DOM:** response headers, HTML, CSS, JS and image bytes are
  untrusted. CSP, CORS, SSRF and response-size limits are enforced before use.
- **Page to browser:** each navigation creates a fresh V8 realm; frames hold
  V8 handles and must drop before the isolate.
- **CDP to page:** every CDP connection runs its own OS thread and isolate;
  page navigation events are owned by the attached session.
- **Filesystem:** `file://` access is off unless explicitly enabled.

## Where the recent fixes live

| Issue | Code |
|---|---|
| #737 inline-block table floor | `obscura-render/src/dom.rs` wrap helpers and calls |
| #1216 AIA chain completion | `obscura-net/src/aia.rs`, `client.rs`, `obscura-js/src/ops.rs` |
| #1038 WebSocket transport | `obscura-js/src/websocket.rs`, `js/bootstrap.js`, CDP tests |
| #933 baseline alignment | `obscura-render/src/{lib,style,dom,paint}.rs` |
| #1648 CSP `img-src` | `obscura-js/src/csp.rs`, `runtime.rs`, `ops.rs`, `obscura-browser/src/page.rs` |
