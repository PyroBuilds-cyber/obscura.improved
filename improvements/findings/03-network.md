# 03 — Network Stack

**Verdict:** the network layer is competent and already coalesces duplicate resource fetches. Two
concrete gaps are worth testing: **HTTP/2 is not compiled in**, and **DNS is resolved on every
connect with no cache**. Both are A/B experiments, not assumed wins.

---

## Code map

| What | Where |
|------|-------|
| Workspace reqwest features | root `Cargo.toml`: `default-features = false`, features `gzip`, `brotli`, `deflate`, `rustls-tls`, `socks` |
| HTTP/2 feature absent | no `http2` in that list; `Cargo.lock` has no `h2` package |
| SSRF-aware resolver | `crates/obscura-net/src/client.rs:642–666` |
| Per-request DNS lookup | `Tokio::net::lookup_host((host, 0))` inside `SsrfGuardResolver::resolve` |
| Resource cache / coalescing | `crates/obscura-net/src/client.rs:1300–1459` |
| Response body as `Vec<u8>` | `obscura_net::Response` (used throughout `client.rs` and page code) |
| Scripted fetch client | `crates/obscura-js/src/ops.rs:4150–4205` |

---

## 1. HTTP/2 is compiled out

Reqwest's default features include `http2` (`h2`), but Obscura deliberately disables default
features and enables only `gzip`, `brotli`, `deflate`, `rustls-tls`, and `socks`. The lockfile has no
`h2` crate. The client therefore speaks **HTTP/1.1 only**.

### Why it could help

For a page with many small subresources from one origin, HTTP/2 multiplexes them over one connection:
no head-of-line blocking at the HTTP layer, fewer TCP/TLS handshakes, and one congestion-control
domain. That is the common browser fan-out case.

### Why it can hurt

HTTP/2 is not universally faster. One connection can become the bottleneck for large transfers; the
Hyper client does not open a second pooled HTTP/2 connection when the stream limit is reached. OpenDAL's
performance guide explicitly recommends benchmarking both and notes that HTTP/1.1 can win for
high-throughput large objects; it also cites the stream-limit issue
([OpenDAL](https://opendal.apache.org/docs/rust/opendal/docs/performance/http_optimization/index.html),
[reqwest#976](https://github.com/seanmonstar/reqwest/issues/976)).

### Experiment

Enable `http2` in a branch and run three fixtures:

1. same-origin, 100 small resources;
2. cross-origin CDN, 50 resources;
3. one 20–100 MB download.

Measure TTFB, total time, connection count, and CPU. If HTTP/2 wins only on (1), consider a
per-workload policy or leave it off by default. Do not enable it globally on one benchmark.

**Expected:** uncertain, roughly −10% to +15% depending on page mix.
**Effort:** S (feature flag + benchmark).
**Risk:** low (protocol behavior is well-tested in reqwest).
**Confidence:** medium.

---

## 2. DNS is resolved on every connect

`SsrfGuardResolver::resolve` calls `tokio::net::lookup_host((host, 0)).await` for every resolution.
There is no TTL cache. The request still must be checked against the SSRF policy, but the lookup
itself is repeated for every new connection to the same host.

Reqwest's default `GaiResolver` uses a threadpool `getaddrinfo` and does not cache; enabling the
`hickory-dns` feature gives an async resolver with caching
([reqwest docs](https://docs.rs/reqwest/latest/reqwest), [reqwest source](https://docs.rs/reqwest/latest/src/reqwest/async_impl/client.rs.html)).
OpenDAL's guide describes the same issue and recommends hickory DNS for high-throughput workloads
([OpenDAL DNS section](https://opendal.apache.org/docs/rust/opendal/docs/performance/http_optimization/index.html)).
A custom `Resolve` implementation can wrap the SSRF guard around a cache
([reqwest `Resolve`](https://docs.rs/reqwest/latest/reqwest/dns/trait.Resolve.html)).

### Design constraints

- Cache **positive** results only; a blocked/private result must be re-evaluated, not cached as a
  successful address.
- Keep the SSRF check on the resolved address at connect time; do not let a cached public address
  bypass a policy change or a rebinding attack.
- Bound the cache by entries and TTL; include negative TTL only if the resolver semantics are clear.
- Respect proxy/DNS override configuration; a cache keyed only by host can be wrong with overrides.
- Do not cache across different security contexts if the resolver is shared.

**Expected:** lower connect latency and fewer resolver calls on repeated-host crawls; little effect
on a single page with one origin.
**Effort:** S–M.
**Risk:** low–medium (SSRF correctness is non-negotiable).
**Confidence:** high that lookups repeat; medium on the size of the win.

---

## 3. Connection reuse and pooling

The clients are cached per proxy (`OnceCell`/shared client), so the pool does warm up across pages
in the same process. That is good. Verify these settings before changing them:

- idle timeout and max idle connections per host;
- TCP keepalive / nodelay;
- proxy pool behavior;
- HTTP/2 stream limits if HTTP/2 is enabled.

Do not raise `pool_max_idle_per_host` blindly: file descriptors and memory grow with the number of
origins. For a crawler, a per-host cap plus a global cap is usually better than “unlimited.”

---

## 4. Response body memory and copies

`Response.body` is a `Vec<u8>`. The resource cache stores bodies and the JS fetch path can make
UTF-8/base64 copies; `ops.rs:1148–1155` documents the cap and the copy behavior. This is a real
memory cost for large assets, but it is secondary to the request path. If profiling shows large
copies:

- return a shared `Arc<[u8]>` or `Bytes` instead of cloning `Vec<u8>`;
- stream large scripted fetches where the API allows;
- avoid base64 for binary `fetch`/XHR responses if the JS shim can use an `ArrayBuffer`.

This is a larger API change and should not be bundled with HTTP/2.

---

## 5. What is already good

- Resource cache coalesces concurrent duplicate fetches (`SharedFetchLeader`/`Follower`) and
  avoids duplicate network requests.
- Cache keys include resource type, mode, credentials, initiator, referrer, UA, and extra headers;
  authorization/cookie configurations bypass the cache. That is the right default.
- gzip/brotli/deflate are enabled, so compressed responses are decoded rather than parsed raw.
- SSRF validation is applied to redirect targets, not just the initial URL.
- The resolver checks the actual addresses the client will dial, not only the host string.

Do not regress these while optimizing.

---

## Bottom line

Run two independent network experiments: HTTP/2 A/B and a bounded DNS TTL cache. Keep HTTP/1.1 if
HTTP/2 does not win across the page classes. Fix DNS only with an SSRF-safe cache.
