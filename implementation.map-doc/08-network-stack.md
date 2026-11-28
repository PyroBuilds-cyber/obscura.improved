# 8. Network Stack

Primary sources: `crates/obscura-net/src/{client,cookies,wreq_client,encoding,robots,interceptor,document_progress,blocklist}.rs`; `crates/obscura-ssrf/src/lib.rs`.

---

## 8.1 Transports

| Path | Implementation | Used when |
|------|----------------|-----------|
| Standard HTTP(S) | `reqwest` with rustls | Default |
| Stealth HTTP(S) | `wreq` client | `--stealth` with the `stealth` feature |
| File | `fetch_file_url` | `file://` with context opt-in |
| Data | in-memory decode in `Page` | `data:` navigation |
| JS fetch/XHR | `op_fetch_url` → same `ObscuraHttpClient` (or stealth client) | Page script |
| Render resources | `HttpResourceLoader` / page transport | Images, fonts, CSS assets |

There is no second HTTP stack hidden in the renderer: when a page transport exists, render resources are seeded/fetched through the page client. The standalone render harness has its own `ureq`-based loader for offline use.

### reqwest configuration

```rust
Client::builder()
    .redirect(Policy::none())          // redirects handled manually
    .timeout(30s)                       // OBSCURA_FETCH_TIMEOUT_MS override documented
    .danger_accept_invalid_certs(false)
    .http1_allow_obsolete_multiline_headers_in_responses(true)
    .dns_resolver(Arc::new(SsrfGuardResolver::new(allow_private_network)))
```

- Gzip, brotli and deflate features are enabled at the workspace level.
- Socks proxy support is compiled in.
- `SSL_CERT_FILE` / `SSL_CERT_DIR` add configured roots; empty values are treated as unset.
- The client is lazily built once per `ObscuraHttpClient` via `tokio::sync::OnceCell`, then cloned (reqwest clients share the connection pool).

### Why redirects are manual

Browser semantics require:

- per-hop URL validation (SSRF);
- per-hop Referer/Origin/Sec-Fetch updates;
- CORS checks on each response;
- interception at each request;
- a 20-hop cap with the 20th followed and 21st rejected;
- recording the redirect chain.

`fetch_request_uncached` loops `0..=20`, validating and building headers each iteration.

---

## 8.2 Request profiles

`ResourceRequest` describes a request's browser context:

```text
ResourceType: Document, Script, Stylesheet, Image, Font, XHR, Fetch, ...
RequestMode: Navigate, NoCors, Cors, SameOrigin
Credentials: Include, SameOrigin, Omit
initiator, referrer, max_response_bytes
```

It drives:

- `Accept` header (`text/html...`, `image/avif,image/webp...`, `text/css...`, etc.);
- `Sec-Fetch-Site/Mode/Dest/User`;
- `Origin` (for CORS and non-GET);
- cookie inclusion (`sends_credentials_to`);
- CORS response validation;
- request cache key.

Defaults: navigation max body 64 MiB; subresources may have smaller caps; `fetch()`/XHR can override via `OBSCURA_FETCH_MAX_BODY_BYTES`.

### Header construction

The client sets, in Chrome-like order:

1. `sec-ch-ua`, `sec-ch-ua-mobile`, `sec-ch-ua-platform`;
2. `upgrade-insecure-requests` (navigations);
3. `User-Agent`;
4. `Accept`;
5. `Sec-Fetch-Site`, `Sec-Fetch-Mode`, `Sec-Fetch-Dest`, `Sec-Fetch-User`;
6. `Referer`;
7. `Accept-Language`;
8. `Cookie`;
9. extra headers (caller/CDP), then derived `Origin`.

`Origin` is a forbidden browser header: caller-supplied values are removed and the value is derived from the initiator.

### CORS

`validate_reqwest_cors_response` and `validate_request_mode` enforce:

- credentialed CORS cannot use `Access-Control-Allow-Origin: *`;
- exact origin match for credentialed requests;
- same-origin fonts need no CORS header;
- cross-origin module scripts use a CORS script profile without credentials by default;
- redirects can taint metadata (`redirect_tainted`).

These rules are tested extensively in `obscura-net` and CDP parity tests.

---

## 8.3 SSRF protection

Two layers:

1. `validate_url(url, allow_private_network)` rejects unsupported schemes and literal private/special IPs before a request.
2. `SsrfGuardResolver` implements reqwest's `Resolve` trait and checks **every resolved IP** before returning it to the connector. This blocks DNS rebinding: a hostname that resolves to `127.0.0.1` is rejected even if the URL looked public.

`obscura-ssrf` covers:

- IPv4: unspecified, loopback, private, CGNAT, link-local, multicast, reserved, broadcast;
- IPv6: loopback, unspecified, ULA, link-local, multicast, documentation, and v4-mapped/translated forms (including Teredo) that hide a forbidden IPv4;
- native non-global IPv6 ranges.

`allow_private_network = true` disables the private/special checks for development; it does not disable scheme validation.

The JS fetch op independently checks `OBSCURA_ALLOW_PRIVATE_NETWORK` because it can issue requests through its own reqwest path (and does so for proxy parity). That duplication is a correctness measure and a small CPU cost.

### Error typing

A blocked request produces `ObscuraNetError::Blocked`, which `Page` records as `navigation_blocked = true`. Typed DNS policy refusals survive transport wrapping so callers can distinguish a policy block from a network failure.

---

## 8.4 Cookies

`CookieJar` is custom (reqwest's cookie feature is deliberately not enabled).

Features:

- RFC 6265 parsing: `Domain`, `Path`, `Expires`, `Max-Age`, `Secure`, `HttpOnly`, `SameSite`;
- host-only vs domain cookies; canonical domains;
- path matching and default path;
- SameSite context (Strict/Lax/None) based on request method and site;
- `document.cookie` visibility excludes `HttpOnly`;
- CDP set/get/delete with scope;
- persistence to JSON (`cookies.json`);
- `copy_from`, `clear`, filtered deletes.

`CookieInfo` is the CDP-facing shape. `PersistedCookie` is the on-disk shape.

The jar is shared per `BrowserContext` (`Arc<CookieJar>`), so pages in one context share cookies; separate connections/workers have separate jars (except the multi-connection persistence delta merge).

### SameSite

`same_site(source, target)` compares registrable-ish site (scheme + host, with special handling for IP/localhost). `same_site_context` chooses the context for a request. Top-level GET navigations can send Lax cookies; cross-site subresources cannot.

### Persistence

`save_to_file` creates the directory (owner-only on Unix), serializes cookies, and writes. `load_from_file` restores on context creation. Invalid/expired entries are ignored.

---

## 8.5 Resource cache

`ResourceCache` is an in-memory cache with:

- default 512 entries / 64 MiB (`DEFAULT_RESOURCE_CACHE_ENTRIES`, `DEFAULT_RESOURCE_CACHE_BYTES`);
- an alternative 256-entry / 64 MiB cap in another path (`RESOURCE_CACHE_MAX_ENTRIES`);
- LRU-ish eviction with expiry handling;
- heuristic freshness from `Last-Modified` when no explicit lifetime (`10%` of age, capped);
- `no-store`, `Vary: *`, errors, authorization/cookie-bearing requests bypass;
- in-flight coalescing: identical GET subresource/module requests share one leader future; followers await the leader and receive a clone/copy.

`ResourceCacheKey` includes URL, type, mode, credentials, initiator, referrer, UA, extra headers and max bytes, so two requests that differ semantically do not collide.

Cache key exclusions are important:

- non-GET or body-bearing requests;
- `Document` requests;
- non-http(s);
- active interceptor;
- authorization/cookie/`no-cache`/`no-store` extra headers;
- credential-bearing requests with a non-empty cookie header.

The cache is per `ObscuraHttpClient`, i.e. per context, not global.

### Shared fetch leader

`SharedFetchLeader` + `InFlightGuard`:

- `active_requests` counts in-flight logical requests;
- a leader performs the network fetch, inserts into cache, and wakes followers;
- cancellation of the leader wakes followers and clears the slot (tested);
- followers do not issue duplicate requests.

This is a major network-byte lever already implemented for identical subresources. It does not coalesce different URLs that return the same content, nor cross-page/context requests.

---

## 8.6 Response reading and limits

`read_reqwest_body_into`:

- checks `Content-Length` against `max_response_bytes` before reading;
- streams chunks into a `Vec<u8>`, checking the running size;
- returns `ResponseTooLarge` if either check fails;
- preserves duplicate response headers (except `Set-Cookie`, which is not folded).

Default 64 MiB covers most pages; a malicious server can still force a 64 MiB allocation per request. Concurrency × cap is the worst-case memory.

`Response` carries:

```text
url, status, headers: HashMap<String, String>,
body: Vec<u8>, redirected_from: Vec<Url>
```

Headers use a `HashMap`, so duplicate non-Set-Cookie values are joined according to the reader's policy.

---

## 8.7 Encoding

`encoding.rs` implements:

- `label_name(label)` canonicalization;
- `decode_with_label` with fatal/ignore-BOM options;
- `decode_response` / `decode_response_with_name`:
  1. HTTP charset,
  2. `<meta charset>` sniff in the first 1 KiB,
  3. UTF-8 fallback;
- `decode_devtools_response_body` for CDP;
- `url_encode_query` honoring the document's legacy encoding;
- `detect_encoding` for raw bytes.

Supported encodings come from `encoding_rs` (via the workspace's encoding stack). The page stores the canonical name for `document.characterSet`.

**Memory note:** decoding creates a new `String`; for UTF-16-heavy pages this can be ~2× the byte size. The original body is also retained for CDP, so peak can be 3×+.

---

## 8.8 Compression

reqwest handles gzip/brotli/deflate transparently based on `Accept-Encoding`. The decoded body is what Obscura sees; `Content-Encoding` is not preserved as a separate layer for re-serving.

For network-size optimization:

- Brotli/gzip is already requested;
- images are negotiated by `Accept` (`image/avif,image/webp,...`) but the renderer must actually decode the selected format;
- no HTTP/2 push, no early hints;
- connection reuse is per reqwest client/pool;
- no cross-process connection sharing.

---

## 8.9 Interception

`interceptor.rs` defines a trait:

```rust
async fn intercept(&self, request: &RequestInfo) -> InterceptAction
```

Actions: `Continue`, `Block`, `Fulfill(Response)`, `ModifyHeaders(map)`.

`CallbackRegistry` supports page-scoped passive callbacks:

- `on_request` fires once per logical request (not per redirect);
- `on_response` fires once per final response;
- callbacks are keyed by id and removed after firing.

CDP `Fetch` interception is a separate path: the page sends `InterceptedRequest` over an unbounded mpsc channel to the CDP processor, which pauses until `Fetch.continueRequest`/`fulfillRequest`/`failRequest`. The CDP server can also intercept navigations before the main fetch (`intercept_navigation`).

Interception is disabled for resource-cache key purposes when active (cache bypass), because the interceptor may alter the response.

---

## 8.10 robots.txt

`RobotsCache`:

- per context, `Arc`;
- max 4,096 entries;
- max 500 KiB body;
- parses `User-agent` groups, `Allow`, `Disallow`, `Crawl-delay` (stored where applicable);
- `is_allowed(origin, path)` matches the longest rule;
- fetched during navigation when `obey_robots` is set;
- a failed fetch caches an empty ruleset (allow all), avoiding repeated failures.

`obey_robots` is off by default; fetch/scrape can enable it. CDP/MCP do not expose it as a per-request toggle (context-wide).

---

## 8.11 Tracker blocking and operator hints

- `blocklist.rs` contains host patterns checked when `block_trackers` is enabled (stealth contexts). A blocked request returns a synthetic status 0/empty response rather than an error, so page code sees a failed resource.
- `operator_hint.rs` provides hints for local/operator environments (e.g. when a request targets the local machine), used by MCP/CLI messaging.

Stealth mode also changes TLS fingerprint and headers via `wreq_client.rs`. It does **not** support SOCKS5 through the `wreq` path (the source explicitly warns and requires validation up front).

---

## 8.12 Network cost profile

| Cost | Driver | Notes |
|------|--------|-------|
| DNS | per new host | SSRF resolver adds a policy check per answer |
| TCP/TLS | per new connection | reqwest pool reuses; one client per context |
| Request headers | ~1–2 KiB | UA, Sec-CH, Accept, cookies |
| Response body | page-dependent | capped 64 MiB |
| Redirects | per hop | new validation/header build, no cache |
| Cookies | per request | string build + SameSite checks |
| Decoding | body size | charset conversion |
| Body copy | ×2–3 | response + network event store + decode |
| Cache lookup | per subresource | key construction includes headers/UA |
| In-flight coalescing | identical URLs | saves duplicate requests |
| robots.txt | per origin when enabled | one extra RTT |

### Network optimization opportunities

1. **Do not fetch resources the caller will not use.** Stylesheets, images and fonts are fetched during navigation even for `--dump html` when render is enabled; the warmups amplify this.
2. **Cross-page/context cache.** Identical subresources across scrape URLs are not shared because each URL gets a fresh context. A process-level shared cache (with correct keying) could cut bytes and RTTs dramatically on crawls of one site.
3. **Connection/TLS reuse.** A fresh `BrowserContext` per scrape URL means a fresh reqwest pool → new TCP/TLS handshakes. Reusing one context with storage/cookie reset would preserve the pool.
4. **Header trimming.** Full Chrome header sets are sent even for plain document fetches; some are needed for parity, but `--dump original` could use a minimal profile.
5. **Compression of CDP payloads.** WebSocket permessage-deflate is not enabled; large DOM/screenshot payloads are sent uncompressed (and screenshot bytes are base64).
6. **Avoid raw-body retention.** Do not store response bodies unless CDP/`getResponseBody` is requested.
7. **HTTP/2/3.** reqwest negotiates HTTP/2 over TLS by default; HTTP/3 is not enabled. Multiplexing already helps per-host.
8. **DNS cache.** An earlier positive DNS cache was measured and removed because it was noise (1.613 s vs 1.606 s, paired median −1 ms). Do not re-add without evidence.

These are quantified in [14-resource-map.md](14-resource-map.md) and prioritized in [15-x4-optimization-levers.md](15-x4-optimization-levers.md).
