# 17 — Constants, formulas and glossary

> Reference sheet for the numbers and terms used throughout the dossier. Where a constant is machine-specific it is marked; where it is physical it is exact or a standard approximation.

---

## 1. Physical constants

| Constant | Symbol | Value |
|---|---|---|
| Speed of light (vacuum) | c | 299,792,458 m/s |
| Speed of light in G.652 fiber | v | ~204,000 km/s (n ≈ 1.468) |
| Fiber delay | — | 4.897 µs/km one way; 9.8 µs/km RTT |
| Boltzmann constant | k_B | 1.380649e-23 J/K |
| Reduced Planck constant | ħ | 1.054571817e-34 J·s |
| Landauer energy at 300 K | kT ln2 | 2.87e-21 J |
| Bremermann limit | c²/h | 1.36e50 bit/s/kg |
| Margolus–Levitin rate | 2E/(πħ) | 6.04e33 × E[J] ops/s |

---

## 2. Machine constants (this laptop)

| Constant | Value |
|---|---|
| CPU | AMD Ryzen 5 8645HS, Zen 4 |
| Cores / threads | 6 / 12 |
| Max clock | 4.3 GHz |
| Cycle time | 0.2326 ns |
| Cycles per ms | 4.3 × 10⁶ |
| L1D / L2 / L3 | 32 KiB / 1 MiB per core / 16 MiB |
| DRAM | 16 GB DDR5-5600 dual channel |
| DRAM theoretical | 89.6 GB/s |
| DRAM measured single-core (comparable Zen 4 laptop) | ~37.5 GB/s |
| DRAM measured all-core | ~38.8 GB/s |
| Branch mispredict | 11–18 cycles (13 common) |
| Syscall | ~0.5–1.5 µs |
| Context switch | ~2–5 µs |
| Process create | ~1–3 ms warm |
| Thread create | ~50–200 µs |
| OS | Windows 11 x86-64 |

---

## 3. Conversions

| From | To | Multiply by |
|---|---|---|
| ns | cycles @ 4.3 GHz | 4.3 |
| µs | cycles | 4,300 |
| ms | cycles | 4.3 × 10⁶ |
| GB/s | bytes/ns | 1 |
| MB/s | µs per MB | 1 / MB/s × 10⁶ |
| RTT (ms) | distance (km fiber) | ÷ 0.0098 |
| MiB | bytes | 1,048,576 |
| GB | bytes | 1,000,000,000 |
| Base64 size | raw size | × 4/3 |

---

## 4. Formulas

**Roofline**

```
P ≤ min(P_peak, AI × BW)
AI = operations / bytes
```

**Amdahl**

```
S(p) = 1 / ((1 − p) + p/s)
```

**Gustafson**

```
S(p) = s + p × N
```

**Little's Law**

```
L = λ × W          (concurrency = throughput × latency)
```

**Bandwidth-delay product**

```
BDP = bandwidth × RTT
```

**Shannon–Hartley**

```
C = B × log2(1 + S/N)
```

**Landauer**

```
E_min = k_B × T × ln 2
```

**Margolus–Levitin**

```
ν ≤ 2E / (πħ)
```

**Speedup**

```
speedup = T_baseline / T_optimized
```

**Cost per byte**

```
ns_per_byte = 1e9 / bytes_per_second
```

**Effective bandwidth**

```
BW_eff = bytes_moved / elapsed_time
```

---

## 5. Obscura constants

| Constant | Value | Source |
|---|---|---|
| Navigation timeout | 30,000 ms | `OBSCURA_NAV_TIMEOUT_MS` |
| JS redirect chain limit | 10 | `OBSCURA_NAV_CHAIN_LIMIT` |
| Worker recycle | 64 pages | worker pool |
| Stack reservation | 512 MiB/thread | CLI/CDP |
| CDP max connections | 128 per worker | server |
| Code cache | 32 MiB / 64 entries | runtime |
| Image cache | 8 MiB / 64 entries | render |
| Main binary | 99,039,232 B | measured |
| Worker binary | 83,105,792 B | measured |
| Rust files / lines | 197 / 205,143 | measured |
| JS bootstrap | 20,674 lines | measured |
| MCP tools | 38 | source count |

---

## 6. Glossary

| Term | Meaning |
|---|---|
| **Amdahl's law** | Speedup from parallelizing a fraction is capped by the serial fraction |
| **Arena** | A region allocator that frees all objects at once |
| **AVX-512** | x86 512-bit vector ISA; Zen 4 implements it on a 256-bit datapath |
| **BBR** | Model-based TCP congestion control (Google) |
| **BDP** | Bandwidth-delay product; bytes needed in flight to fill a link |
| **Bloom filter** | Probabilistic set membership; no false negatives |
| **CDP** | Chrome DevTools Protocol |
| **Code cache** | Serialized V8 bytecode reused across loads |
| **Context** (V8) | A global object and its bindings inside an isolate |
| **CORB/ORB** | Cross-origin read blocking (browser security) |
| **CSP** | Content Security Policy |
| **Damage rectangle** | The region of a frame that changed and must be repainted |
| **Display list** | Ordered drawing commands retained between frames |
| **DOM** | Document Object Model |
| **EcoQoS** | Windows power throttling for background work |
| **ETW** | Event Tracing for Windows |
| **FCP / LCP** | First Contentful Paint / Largest Contentful Paint |
| **Fiber** | Silica optical fiber; ~204,000 km/s group velocity |
| **Frame** | One rendered image |
| **GC** | Garbage collection |
| **HPACK** | HTTP/2 header compression |
| **IOCP** | Windows I/O Completion Ports |
| **Isolate** (V8) | An independent V8 heap and execution environment |
| **JIT** | Just-in-time compilation |
| **Landauer bound** | Minimum energy to erase a bit: kT ln2 |
| **Little's Law** | Concurrency = throughput × latency |
| **Maglev / Turbofan** | V8 mid-tier and top-tier optimizing compilers |
| **MCP** | Model Context Protocol |
| **Mispredict** | A wrong branch prediction; pipeline flush |
| **NUMA** | Non-uniform memory access; not relevant on this single-CCD laptop |
| **PGO** | Profile-guided optimization |
| **BOLT** | Post-link code layout optimization |
| **QUIC** | UDP-based transport with integrated TLS 1.3 |
| **RSS** | Resident set size (physical memory in use) |
| **Selector** | CSS pattern matched against elements |
| **Semi-space** | V8 young-generation allocation area |
| **Sparse strips** | Vello's tile/strip raster representation |
| **SSRF** | Server-side request forgery |
| **Taffy** | Rust flex/grid layout engine |
| **TLS 1.3** | 1-RTT handshake, 0-RTT resumption |
| **TTFB** | Time to first byte |
| **Urgency** (RFC 9218) | 0–7 priority value for HTTP streams |
| **V8** | Google's JavaScript engine |
| **WPT** | Web Platform Tests |
| **Working set** | Physical pages currently resident for a process |
| **0-RTT** | Sending application data with the first handshake flight |

---

## 7. The ten numbers to remember

1. **0.233 ns** per cycle at 4.3 GHz.
2. **37.5 GB/s** single-core DRAM on this laptop.
3. **4.9 µs/km** one-way in fiber; **9.8 µs/km** RTT.
4. **13 cycles** per branch mispredict.
5. **1 RTT** for a TLS 1.3 handshake; **2** for TCP+TLS.
6. **~2 ms** to create a V8 context from a snapshot.
7. **33%** overhead from base64.
8. **>33%** paint-time reduction from retained display lists.
9. **2.2–6.1×** Vello CPU over tiny-skia.
10. **1.5–2×** wall-time gain from connection reuse on multi-URL crawls.
