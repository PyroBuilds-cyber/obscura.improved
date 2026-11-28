# 05 — Network: physics, protocols and the bytes that remain

> **Purpose.** Separate what the network makes impossible from what it merely makes expensive, and identify the client-side levers that survive the physics.

---

## 1. The floor: light in glass

| Quantity | Value |
|---|---|
| Speed in vacuum | 299,792 km/s |
| Group velocity in G.652 fiber | ~204,000 km/s (n ≈ 1.468) |
| One-way delay | **4.9 µs/km** |
| RTT delay | **9.8 µs/km** |
| Median internet stretch over the floor | **3.1×** |

| Route | Fiber km (approx.) | RTT floor | Typical RTT |
|---|---|---|---|
| Metro | 100 | 1.0 ms | 1–3 ms |
| Regional | 1,000 | 9.8 ms | 25–40 ms |
| London–New York | 6,600 | 65 ms | 70–80 ms |
| LA–Tokyo | 9,600 | 94 ms | 100–115 ms |
| New York–Sydney | 16,000 | 157 ms | 170–200 ms |

No software change moves these numbers. The only client-side responses are: **reuse the connection** so the RTT is paid once, **avoid origins** so fewer RTTs are paid, and **overlap** requests so RTTs are concurrent rather than serial.

---

## 2. Bandwidth-delay product

The amount of data that must be in flight to fill a link:

```
BDP = bandwidth × RTT
```

| Link | RTT | BDP |
|---|---|---|
| 100 Mbit/s | 50 ms | 625 KB |
| 1 Gbit/s | 50 ms | 6.25 MB |
| 1 Gbit/s | 150 ms | 18.75 MB |
| 10 Gbit/s | 10 ms | 12.5 MB |

A single TCP stream that has not grown its window to the BDP cannot fill the link. This is why parallel connections help short flows (each gets its own slow start) and why HTTP/2 multiplexing over one connection can be *slower* under loss: all streams share one congestion window. Published HTTP/2 measurements found the single multiplexed connection can become a bottleneck under packet loss, and that HTTP/2 rarely improves much over HTTP/1.1 except in reduced overhead ([Marx 2017](https://theaxec.github.io/publications/conference/WebPerfCharacteristicsOfH2_MarxRobin_13aug2017.pdf)).

---

## 3. TCP: what the client can and cannot change

A new TCP connection costs **1 RTT** before the request can be sent, plus the TLS handshake. The initial congestion window is 10 MSS (~14.6 KB) per RFC 6928, so the first round trip carries at most ~14.6 KB. For a 1 MB response, that means several RTTs of slow start before the pipe fills.

Congestion control is chosen by the **sender**, which is the server. A scraper cannot make a third-party origin use BBR. Published BBRv3 results are therefore informative but not actionable for Obscura's download path:

- BBRv3 is the default for all Google/YouTube public traffic.
- It slightly but consistently improves short-flow completion times versus CUBIC.
- It can be unfair to CUBIC, especially with ECN, taking >99% of bandwidth against five CUBIC flows.
- It maintains throughput at 1% loss with fewer retransmits.

Client-side TCP levers that do exist:

| Lever | Effect |
|---|---|
| `TCP_NODELAY` | removes Nagle delay on small writes (CDP, uploads) |
| `SIO_TCP_SET_ACK_FREQUENCY` | trades ACK latency for overhead |
| Larger `SO_RCVBUF` | helps high-BDP links, but Windows autotuning usually handles it |
| `TCP_FASTOPEN` | saves 1 RTT on repeat connections; often blocked by middleboxes |
| Connection reuse | eliminates handshake and slow start entirely |
| More parallel connections | each gets its own window; helps short flows, hurts fairness and CPU |

---

## 4. TLS 1.3

| Property | Value |
|---|---|
| Full handshake | 1 RTT |
| Resumption | 1 RTT (PSK), or 0-RTT with early data |
| 0-RTT risk | replayable; only safe for idempotent requests |
| Certificate chain | ~1.4 KB with X25519; ~2.4 KB with X25519MLKEM768 hybrid |
| CPU per handshake (loopback) | 0.8–2.9 ms, 20–200× a plain TCP connect |
| Session resumption rates | ~80% at CDNs, ~35% elsewhere |

Implications:

1. **The RTT is the cost, not the crypto.** At 50 ms RTT, a full handshake costs 50 ms of wall time and ~1–3 ms of CPU. At 150 ms RTT it costs 150 ms.
2. **PQ hybrid certificates add ~2 KB to every handshake**, including resumed ones. On a 1 Mbit/s link that is ~16 ms; on a fast link it is noise.
3. **Resumption is worth one RTT per origin.** A scraper that visits the same origin repeatedly should persist tickets, but must treat 0-RTT as unsafe for non-idempotent requests.
4. **ECH** hides SNI but adds a DNS lookup and a retry path; it is a privacy feature, not a speed feature.

---

## 5. QUIC and HTTP/3

QUIC integrates the TLS 1.3 handshake into the transport:

| Setup | Round trips before request |
|---|---|
| TCP + TLS 1.3 | 2 (TCP + TLS) |
| QUIC | 1 |
| QUIC 0-RTT | 0 |

Measured effects:

- Cloudflare: TTFB **176 ms vs 201 ms** (−12.4%) for HTTP/3 versus HTTP/2.
- Request Metrics: HTTP/3 was 200–1000 ms faster on small pages at long distance; the gain shrank to near zero for 1 MB pages.
- A production QUIC study found that removing TCP head-of-line blocking has **little impact on page load time** relative to congestion control; implementation and configuration choices dominate.
- QUIC's userspace stack costs more CPU per byte than kernel TCP, especially at high throughput.

**Verdict:** HTTP/3 is worth roughly **one RTT per new origin**, which is large at 100+ ms RTT and negligible on a warm connection. It is a latency optimization, not a bandwidth one. It also complicates proxies: many residential proxies do not support UDP, so a scraper needs a TCP fallback.

---

## 6. HTTP/2, multiplexing and prioritization

HTTP/2 multiplexes streams over one connection and compresses headers with HPACK. Benefits:

- One connection per origin instead of 6–8.
- Header compression saves bytes on repeated requests.
- Stream prioritization (theoretically) orders responses.

Reality:

- A single TCP connection is one congestion window; loss stalls all streams (TCP HOL blocking).
- The original priority tree was complex and poorly implemented; RFC 9218 replaced it with urgency (0–7) and incremental flags.
- Cloudflare measured **up to 37% LCP improvement** from correct HTTP/3 prioritization; Etsy measured 4% from priority hints.
- Many servers implement prioritization poorly; a client cannot rely on it.

For a headless browser, the practical conclusion is: **the client's own scheduler matters more than the protocol's priority system**, because the client decides what to request and when. Protocol priority is a tiebreaker when many streams share one connection.

---

## 7. Compression

| Codec | Typical text ratio | Speed | Notes |
|---|---|---|---|
| gzip | 3–4× | fast | universal |
| Brotli | 4–6× | slower, especially q11 | best ratio for static text |
| Zstandard | 3–5× | very fast | good trade-off; `zstd -3` |
| Shared dictionary (RFC 9842) | 10–100× on deltas | fast | origin must opt in |

Measured anchors:

- Google Search's shared Brotli dictionary cut HTML payload **23% on average** across all Chrome users and **~50% on dictionary hits**, with LCP −1.7% overall and **−9% on high-latency networks**.
- Versioned assets can delta to **514 bytes** (99.6% saving) from the previous release.

A scraper cannot force an origin to use dictionaries, but it can:

1. Advertise `br, zstd, gzip` and prefer the best ratio the origin supports.
2. Keep its own compressed representation cache for repeated URLs (revalidation instead of refetch).
3. Avoid re-downloading immutable assets (`Cache-Control: immutable`).
4. Use `If-None-Match`/`If-Modified-Since` aggressively.

Compression is one of the few places where the 4× byte goal is already achievable on the wire: text compresses 4–6×, and a client that stops refetching immutable bytes can cut transfer to near zero on repeat crawls.

---

## 8. DNS

| Path | Cost |
|---|---|
| Uncached `getaddrinfo` | 20–120 ms (recursive resolver) |
| OS cache hit | <1 ms |
| DoH/DoT | adds an HTTPS connection, but can be pooled |
| Cache miss on a cold worker | full resolver RTT |

A prior A/B of a TTL DNS cache in Obscura measured **1.613 s vs 1.606 s**, paired median −1 ms, cache won 6/10 — no win, and it was removed. The explanation is that the OS resolver cache and connection reuse already absorb most lookups on the measured corpus.

Where DNS does matter:

- Crawls spanning many distinct hosts (each host = one lookup).
- Workers that are recycled every 64 pages and lose the process-local cache.
- Proxy setups where DNS is resolved by the proxy, not the client.

The right design is a **shared resolver with a bounded positive cache**, owned by the worker pool rather than each page, and measured on a many-host corpus before being enabled.

---

## 9. Connection reuse and pooling

This is the largest network lever available to a client.

| Reuse level | Saves per request |
|---|---|
| TCP connection | 1 RTT + slow start |
| TLS session | 1 RTT + handshake CPU |
| HTTP/2 or /3 connection | new stream instead of new connection |
| DNS | resolver RTT |

Pool keys must include: scheme, host, port, proxy, TLS configuration/fingerprint, client certificate, and any header that changes origin semantics. Getting the key wrong causes cross-origin credential leaks; getting it too specific causes pool misses.

Practical limits:

- HTTP/1.1: ~6 connections per host is the browser convention; more helps short flows but costs sockets and CPU.
- HTTP/2: one connection per origin, with a stream limit (often 100–1000).
- HTTP/3: one connection per origin, streams independent.
- Proxies: each proxy connection may be a separate tunnel; reuse depends on the proxy.

Expected gain on a crawl of 100 URLs across 10 hosts: **1.5–2.5×** wall time versus a fresh connection per URL, simply from removing handshakes and slow starts.

---

## 10. Proxies and stealth: the hidden RTT tax

Residential/ISP proxies add:

- One extra network hop (often 20–200 ms).
- Their own TLS termination or tunnel setup.
- Variable egress quality and jitter.
- Sometimes DNS resolution at the exit.

TLS fingerprint emulation (BoringSSL/`wreq`) and HTTP/2 fingerprint shaping add CPU per connection but are usually <5% of page time. The real cost of stealth is **architectural**: a custom TLS stack may not support session resumption or HTTP/3 as well as the default, and a proxy may not support UDP at all.

The honest ledger: stealth buys access, not speed. Budget it as a latency cost and measure the success-rate benefit separately.

---

## 11. The network ceiling for Obscura

| Scenario | Current | Best achievable | Physical floor |
|---|---|---|---|
| New origin, TCP+TLS | 2 RTT | 1 RTT (QUIC) or 0 (resume) | 1 RTT |
| Repeat origin, warm pool | 0 RTT + request | 0 RTT | 0 |
| 1 MB text transfer | ~250 KB compressed | ~200 KB (br/zstd) | entropy of content |
| 12 subresources, one origin | 6 connections, serialized handshakes | 1 connection, multiplexed, prioritized | 1 RTT + transfer |
| Cross-region page | 300–800 ms | ~RTT + server think + transfer | ~RTT |
| Many-host crawl | per-host handshake | shared resolver + pool | per-host RTT once |

The network term is the one place where "4×" is **not** available on third-party sites: a 200 ms RTT page cannot become 50 ms. It is available in **aggregate bytes** (compression, caching, no refetch) and in **per-origin setup** (reuse, QUIC), which is why the crawl-level gains are larger than the single-page gains.

---

## 12. What to measure

Per request: DNS time, connect time, TLS time, TTFB, transfer time, bytes, protocol, connection reused (bool), stream id, proxy. Per crawl: unique hosts, connections opened, handshakes, resumptions, bytes by content type, cache hits.

Without `connection_reused` and `protocol`, a network benchmark cannot distinguish a real improvement from a warm-cache artifact.
