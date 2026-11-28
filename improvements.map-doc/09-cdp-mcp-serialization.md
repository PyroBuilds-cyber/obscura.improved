# 09 — CDP, MCP and serialization: the cost of talking in JSON

> **Purpose.** Quantify the protocol layer that sits between Obscura and its clients. It is rarely the largest cost, but it is the easiest to make accidentally quadratic, and it is where screenshots become 33% larger for no reason.

---

## 1. The shape of the traffic

| Message class | Typical size | Frequency |
|---|---|---|
| CDP command | 100 B–10 KB | per action |
| CDP event | 100 B–100 KB | per DOM/network change |
| `Runtime.evaluate` result | 100 B–10 MB | per evaluation |
| DOM snapshot | 1–50 MB | per inspection |
| Screenshot | 50 KB–5 MB (base64 +33%) | per capture |
| MCP request/response | 100 B–1 MB | per tool call |
| MCP tool schema | 1–10 KB per tool | per session |

For a typical Playwright session, CDP messages are small and latency-bound; for scraping and screenshots, large payloads dominate. The optimization strategy differs accordingly.

---

## 2. JSON costs

| Library | Parse throughput | Serialize throughput | Notes |
|---|---|---|---|
| `serde_json` | 200–500 MB/s | 300–600 MB/s | ubiquitous, correct |
| `simd-json` | 1–3 GB/s | — | SIMD parse, different API |
| `sonic-rs` | 1–3 GB/s | fast | SIMD, serde-compatible |
| `jiter` | fast | — | Python-oriented |

For a 1 MB DOM snapshot, `serde_json` costs ~2–5 ms; a SIMD parser costs <1 ms. That is meaningful for snapshots and negligible for a 200 B command.

More important than the library is **what is serialized**:

- Building a `serde_json::Value` DOM for every message allocates a tree; serialize directly from structs with `to_writer`.
- `RawValue`/`Box<RawValue>` lets a proxy forward untouched JSON without parsing it.
- Avoid `format!` + `parse` round trips; they are 5–10× slower than direct serialization.
- Reuse buffers (`String::clear`, `Vec::clear`) instead of allocating per message.

Expected: **2–5×** on large payloads, **<5%** end-to-end on interactive sessions.

---

## 3. Base64 and screenshots

CDP transports binary data (screenshots, PDFs) as base64 strings. Base64:

- Adds **33%** to the byte count.
- Costs encode/decode CPU (~1–3 GB/s with SIMD, ~300–800 MB/s scalar).
- Forces an extra copy through the JSON string.

For a 1 MB PNG: 1.33 MB on the wire, ~1–3 ms encode, ~1–3 ms decode. At 10 fps screencast, that is 20–60 ms/s of pure base64 — not dominant, but not free.

Levers:

1. Encode once per frame; do not re-encode per client.
2. Use a SIMD base64 crate (`base64-simd`, `base64` with AVX2).
3. Prefer JPEG/WebP for screencast (smaller before base64).
4. For internal transports, send binary frames instead of JSON+base64.

---

## 4. WebSocket framing

| Implementation | Notes |
|---|---|
| `tokio-tungstenite` | correct, general, per-frame allocation |
| `fastwebsockets` | zero-copy, faster, less ergonomic |
| Raw TCP + custom framing | fastest, incompatible with CDP clients |

Costs per frame: header parse (2–14 B), masking (client→server), optional permessage-deflate. Deflate can cut text bytes 3–5× but costs CPU and latency; for small CDP messages it is usually a loss. Disable it unless the client requires it.

`TCP_NODELAY` is mandatory for interactive CDP; Nagle adds up to 40 ms to small messages.

Batching: multiple CDP events can be coalesced into one WebSocket frame only if the client tolerates it; CDP expects one JSON message per frame. Do not batch across message boundaries.

---

## 5. CDP concurrency and backpressure

Current design: one OS thread + current-thread Tokio runtime per connection, with a per-connection `v8_lock` serializing commands. Consequences:

- Multiple connections scale across threads.
- A single connection cannot execute two page commands concurrently, even for different targets.
- A slow client that does not read events applies backpressure to the whole connection.

Screencast already has `maxFramesInFlight` and acks, which is the right pattern. Extend it:

- Per-target command queues with fair scheduling.
- A bounded event queue per connection; drop or coalesce low-value events (`Network.dataReceived`) when full.
- Explicit flow control for `Runtime.evaluate` results above a size threshold.

Expected: **1.5–3×** on multi-target single-connection workloads, no change for single-target.

---

## 6. MCP

MCP adds a tool layer:

- 38 tools, each with a JSON schema.
- stdio transport (newline-delimited JSON) or HTTP/SSE.
- Tool results can be large (DOM, screenshots, extracted text).

Costs:

| Cost | Value | Lever |
|---|---|---|
| Tool schema tokens | 1–10 KB | trim descriptions, lazy tool discovery |
| JSON-RPC framing | ~50 B | negligible |
| Result serialization | same as CDP | direct serialization |
| stdio flush | ~0.1–1 ms | batch |
| SSE reconnect | 1 RTT | keep-alive |

The biggest MCP-specific cost is **context**, not CPU: every tool schema is tokens the model must read. A 38-tool server with verbose schemas can consume 5–15k tokens before the first call. Trim schemas, group tools, or expose a meta-tool that lists capabilities on demand.

---

## 7. Binary alternatives

CDP is JSON by contract; you cannot change it without breaking Puppeteer/Playwright. But internal transports (worker protocol, MCP extensions, telemetry) can use binary:

| Format | Encode | Decode | Size vs JSON | Use |
|---|---|---|---|---|
| MessagePack | fast | fast | 0.5–0.8× | general |
| CBOR | fast | fast | 0.5–0.8× | standards-friendly |
| FlatBuffers | fast | zero-copy | 0.4–0.7× | large structs |
| Cap'n Proto | fast | zero-copy | 0.4–0.7× | RPC |
| Protobuf | fast | fast | 0.3–0.6× | schema-driven |

For the worker protocol (CLI ↔ worker), a binary framing could cut serialization time and bytes by 2–3×. It is worth doing only if profiling shows the protocol is hot; today it is not.

---

## 8. The protocol ceiling

| Lever | Gain | Confidence |
|---|---|---|
| Direct serialization (no `Value`) | 2–5× on large messages | High |
| SIMD JSON | 2–4× parse | High |
| `RawValue` passthrough | avoids parse entirely | High |
| Fast PNG/JPEG before base64 | 3–6× encode | High |
| SIMD base64 | 2–4× codec | High |
| WebSocket zero-copy | 1.2–2× framing | Medium |
| Per-target queues | 1.5–3× multi-target | Medium |
| Binary internal protocol | 2–3× worker messages | Low priority |

End-to-end, the protocol layer is **5–15%** of an interactive session and **10–30%** of a screenshot-heavy one. A 4× protocol improvement yields **1.2–1.5×** overall, not 4×. The exception is a workload that is almost entirely snapshots or screenshots, where it can reach 2×.

---

## 9. Measurement

Per message: bytes, serialize time, deserialize time, queue wait, handler time. Per session: messages/s, p50/p95 latency by method, dropped/coalesced events, base64 share, peak queue depth.

Without queue-wait time, a "slow CDP" report cannot distinguish serialization from scheduling. Instrument both.
