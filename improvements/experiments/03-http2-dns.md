# Experiment 03 — HTTP/2 and DNS

## Part A — HTTP/2 A/B

### Hypothesis

Enabling reqwest's `http2` feature improves same-origin many-subresource pages via multiplexing, but
may hurt large transfers. The right default may be workload-specific.

### Current state

The workspace builds reqwest with `default-features = false` and features `gzip`, `brotli`,
`deflate`, `rustls-tls`, `socks` (root `Cargo.toml`). It does not enable `http2`; the lockfile has
no `h2`. The client is HTTP/1.1 only.

### Setup

In a branch (not this documentation change):

```toml
reqwest = { version = "0.12", features = ["gzip", "brotli", "deflate", "rustls-tls", "socks", "http2"], default-features = false }
```

Verify it actually linked HTTP/2:

```bash
cargo tree -e features -p obscura-net | grep -E 'reqwest|h2|http2'
```

### Fixtures

1. `same-origin-many`: 100 small JS/CSS/images from one host.
2. `cross-origin-cdn`: 50 resources across 3 hosts.
3. `large-download`: one 20–100 MB file.
4. `mixed-page`: the framework fixture with normal browser fan-out.

Run with HTTP/1.1 and HTTP/2 against the same local server; then repeat one WAN case. Record
connection count, TTFB, total time, bytes, CPU, and failures.

### Decision rule

- Enable HTTP/2 only if it wins on the intended workload class without a large-transfer regression.
- If results conflict, keep HTTP/1.1 (the status quo) and document why. Do not flip the default on a
  single microbenchmark.
- Watch HTTP/2 stream limits; Hyper does not open a second pooled HTTP/2 connection when the limit
  is reached ([reqwest#976](https://github.com/seanmonstar/reqwest/issues/976)).

### Evidence

Reqwest feature flags: <https://docs.rs/crate/reqwest/0.12.28/features>. OpenDAL's warning about
HTTP/2 vs HTTP/1.1 for large transfers:
<https://opendal.apache.org/docs/rust/opendal/docs/performance/http_optimization/index.html>.

---

## Part B — SSRF-safe DNS TTL cache

### Hypothesis

Repeated navigations to the same hosts redo `lookup_host` on every connect. A bounded positive TTL
cache reduces DNS latency and resolver load without weakening SSRF checks.

### Current state

`SsrfGuardResolver::resolve` calls `tokio::net::lookup_host((host, 0)).await` every time
(`crates/obscura-net/src/client.rs:642–666`). Reqwest's default `GaiResolver` uses `getaddrinfo` and
does not cache; hickory is optional and not enabled.

### Design

```text
resolve(name):
    if cache.get(name) is fresh:
        addrs = cached
    else:
        addrs = lookup_host(name)
        if any forbidden and !allow_private: return Blocked
        cache.insert(name, addrs, ttl)
    // Re-check at connect time using the actual addresses; never skip this.
    return addrs
```

Requirements:

- Positive results only; do not cache a blocked/private result as a successful resolution.
- Keep the address-level SSRF check at connect time; a cached public address must not bypass a
  policy change or DNS rebinding defense.
- Bound entries and TTL; expose a disable flag.
- Key by host + port if the resolver is port-sensitive (the current resolver passes port 0; connects
  apply the URL port).
- Respect proxies/DNS overrides; do not share a cache across incompatible resolver configurations.
- Thread-safe and async-friendly; avoid blocking inside `resolve`.

### Metrics

- DNS lookups per page and per crawl.
- Connect latency p50/p95.
- Resolver CPU/threadpool usage.
- SSRF rejection tests (private IP, rebinding-style host, redirect to private address).

### Acceptance

- Fewer lookups and lower connect latency on repeated-host crawls.
- All existing SSRF/security tests pass, including redirect targets.
- Cache is bounded and disableable.

### Evidence

Reqwest resolver selection and hickory feature:
<https://docs.rs/reqwest/latest/src/reqwest/async_impl/client.rs.html>,
<https://docs.rs/reqwest/latest/reqwest>. Custom `Resolve`:
<https://docs.rs/reqwest/latest/reqwest/dns/trait.Resolve.html>. OpenDAL DNS note:
<https://opendal.apache.org/docs/rust/opendal/docs/performance/http_optimization/index.html>.

---

## Expected

HTTP/2: uncertain (−10% to +15%); DNS: likely a latency win on repeated hosts, small on a single
page. Both are experiments, not assumed defaults.
