# 01 — Theoretical limits: what physics, information theory and algorithms actually bound

> **Purpose.** Before asking "can this be 4× faster", define what "faster" is bounded by. This chapter builds the ladder of limits from thermodynamics up to operating-system overhead, instantiates each rung for the target laptop, and marks which rungs Obscura can actually move.

---

## 1. Three kinds of "limit", and why conflating them wastes money

A performance limit is only meaningful relative to a model. This dossier uses three:

| Kind | Question | Who sets it | Can Obscura move it? |
|---|---|---|---|
| **Physical** | What does the laws of nature permit? | Thermodynamics, quantum mechanics, relativity, Shannon | No, not on this hardware |
| **Engineering** | What does current silicon, OS and protocol permit? | AMD, Microsoft, IETF, compiler | Yes, at known cost, within a generation |
| **Implementation** | What does this codebase currently do? | Obscura's own choices | Yes, usually cheapest |

The mistake in most "make it 10× faster" plans is to attack the physical rung with engineering effort, or to mistake an implementation inefficiency for an engineering ceiling. Every claim in this map is tagged with the rung it belongs to.

---

## 2. The machine, precisely

| Property | Value | Consequence |
|---|---|---|
| CPU | AMD Ryzen 5 8645HS, Zen 4, 6 cores / 12 threads | 6 physical cores is the real parallelism budget; SMT adds ~20–30% on mixed code |
| Clock | 4.3 GHz max boost | 1 cycle = **0.233 ns**; 1 ms = 4.3 M cycles; 1 s = 4.3 G cycles |
| L1D / L2 / L3 | 32 KiB per core / 1 MiB per core (6 MiB total) / 16 MiB shared | Working sets above 16 MiB pay DRAM latency |
| DRAM | 16 GB DDR5-5600, dual channel | 89.6 GB/s theoretical peak; **~37.5 GB/s measured single-core**, ~38.8 GB/s all-core on comparable laptops |
| GPU | Radeon 760M (RDNA3, shared memory) + RTX 4050 Laptop (4–6 GB) | GPU compute is available but data transfer and driver latency can eat small workloads |
| OS | Windows 11 x86-64 | IOCP, no io_uring, higher syscall/process costs than Linux |
| Compiler target | `x86-64-v3` baseline; Zen 4 supports AVX-512 | `target-cpu=znver4` unlocks 512-bit ops and VBMI2/GFNI/VAES |

**Aggregate compute ceiling:** 6 cores × 4.3 GHz ≈ **25.8 G cycles/s** of scalar issue, more with SMT and SIMD. A 512-bit AVX-512 instruction retires up to 64 bytes of integer work per lane group per cycle on the right port, so byte-shaped kernels can reach tens of GB/s per core — but only until DRAM bandwidth caps them at ~37.5 GB/s.

---

## 3. The thermodynamic rung: Landauer and reversible computing

Landauer's principle: erasing one bit of information dissipates at least

```
E_min = k_B · T · ln 2
```

At T = 300 K: `1.380649e-23 × 300 × 0.6931 = 2.87e-21 J` per bit. That is ~0.018 eV, or about **3e-21 J**.

Reality check: a modern CMOS logic switch dissipates on the order of 1e-15 to 1e-14 J, i.e. **10⁶–10⁷ times** the Landauer bound. A 35 W package therefore sits roughly seven orders of magnitude away from the thermodynamic floor. Reversible computing (Bennett 1973; Frank, PRX Quantum 2021) shows the bound can in principle be avoided entirely by never discarding correlated information, but no reversible CPU exists at desktop scale, and the penalty is enormous circuit overhead and slow switching.

**Verdict for Obscura:** energy per operation is not the binding constraint on this laptop. Thermal throttling is real under sustained all-core load, but the software is limited by latency, bandwidth and protocol round trips long before it is limited by kT ln2. The thermodynamic rung is interesting for [13-frontier-physics.md](13-frontier-physics.md), not for the next release.

---

## 4. The information-theoretic and quantum rungs

### 4.1 Shannon–Hartley

For a channel of bandwidth B and signal-to-noise ratio S/N:

```
C = B · log2(1 + S/N)
```

A 100 MHz channel at 20 dB SNR carries at most ~666 Mbit/s. This bounds the *last mile*, not the browser: the software cannot create bandwidth, only avoid wasting it. Compression is the only legitimate way to move more information through the same channel, which is why [05-network-physics-and-protocols.md](05-network-physics-and-protocols.md) treats bytes as a first-class budget.

### 4.2 Margolus–Levitin

The maximum rate of orthogonal state transitions for a system with mean energy E above its ground state:

```
ν ≤ 2E / (πħ)  ≈ 6.04e33 · E[J]  operations/s
```

For a 35 W package that is ~2.1e35 ops/s — twenty orders of magnitude above any real CPU. It bounds *future* computing, not this one.

### 4.3 Bremermann and Bekenstein

Bremermann's limit (`c²/h ≈ 1.36e50 bit/s/kg`) and the Bekenstein bound (information in a region scales with radius × energy) are cosmological. They confirm that computation has a finite density, and that no laptop is close to it.

**Verdict:** quantum and relativistic limits do not constrain any Obscura code path. They do bound what a hypothetical future machine could do, which is the subject of the final chapter.

---

## 5. The relativistic rung: the speed of light in glass

Light in G.652 single-mode fiber travels at ~**204,000 km/s** (group index ~1.468), or **4.9 µs per km one way** and **9.8 µs RTT per km**. Internet paths are a median **3.1×** slower than that lower bound because cables follow coasts, routes detour, and switching/queueing adds delay.

| Path (approx. fiber km) | Physical RTT floor | Typical observed RTT |
|---|---|---|
| 100 km (metro) | 1.0 ms | 1–3 ms |
| 1,000 km (regional) | 9.8 ms | 25–40 ms |
| 6,600 km (London–NY) | 65 ms | 70–80 ms |
| 9,600 km (LA–Tokyo) | 94 ms | 100–115 ms |
| 16,000 km (NY–Sydney) | 157 ms | 170–200 ms |

**This is the hardest limit in the entire system.** No protocol, compression scheme or runtime can make a request to a server 1,000 km away complete in less than ~10 ms, and in practice ~25–40 ms. A scrape that touches 12 remote origins pays this per origin unless connections are reused. Any "4× faster network" claim that ignores this is false.

---

## 6. The microarchitectural rung

### 6.1 Issue width and dependency chains

A Zen 4 core dispatches up to 6 macro-ops per cycle to 4 integer ALUs, 3 address-generation units and 4 FP pipes. The practical scalar ceiling is ~4–5 IPC on straight-line integer code, ~2–3 IPC on pointer-chasing code, and far less on branchy parser loops. At 4.3 GHz, 4 IPC = **17.2 G simple ops/s per core**.

The binding constraint is rarely raw issue: it is **dependency latency**. An L1 load-to-use is 4–5 cycles, L2 ~14, L3 ~50, DRAM ~300–500. A linked structure that misses L3 on every hop runs at ~3–10 M hops/s regardless of clock.

### 6.2 Branch prediction

Zen 4's misprediction penalty is **11–18 cycles, commonly 13**. A branchy tokenizer that mispredicts once per 20 bytes at 1 GB/s would spend 65% of its cycles recovering. This is exactly why SIMD byte classification reaches 10–20× scalar parsers: it replaces unpredictable per-byte branches with a shuffle/compare table.

### 6.3 SIMD

Zen 4 implements AVX-512 on a 256-bit datapath with two 256-bit FP pipes; a 512-bit FMA and a 512-bit add can issue in the same cycle, and integer vector work uses all four pipes. Measured geomean uplift over AVX2 is **54–59%** on AVX-512-heavy workloads, with **no clock penalty** on Phoenix mobile parts. The useful subsets for Obscura are AVX-512BW (byte/word), VBMI/VBMI2 (byte permutes, compress), VPOPCNTDQ, GFNI, VAES and VPCLMULQDQ.

At 4.3 GHz, one 64-byte vector op per cycle is **275 GB/s** of theoretical lane throughput; the DRAM roof of 37.5 GB/s is 7× lower, so SIMD wins only while data is in L1/L2 or when it reduces instruction count enough to become bandwidth-bound instead of issue-bound.

### 6.4 The roofline

```
Attainable performance ≤ min(peak compute, arithmetic intensity × peak bandwidth)
```

Machine balance for this laptop: ~25.8 G simple ops/s ÷ 37.5 GB/s ≈ **0.7 ops/byte**. Any stage with arithmetic intensity below ~1 op/byte is memory-bound. HTML tokenizing, CSS matching, DOM traversal, painting and JSON serialization are all **well below 1 op/byte**. They are bandwidth-and-latency problems wearing a CPU costume. Adding cores does not help a stage that already saturates DRAM; removing bytes and passes does.

---

## 7. The memory-hierarchy rung

| Level | Latency | Approx. cycles @ 4.3 GHz | Bandwidth |
|---|---|---|---|
| L1D | ~0.8–1.0 ns | 4–5 | ~100+ GB/s per core |
| L2 | ~3–4 ns | 14–18 | ~32–64 B/cycle |
| L3 (shared) | ~12–20 ns | 50–85 | tens of GB/s |
| DRAM | ~80–110 ns | 350–470 | 37.5 GB/s measured |
| NVMe 4K random | 50–100 µs | 200k–400k | ~0.5–1 GB/s effective at QD1 |
| Same-datacenter RTT | 0.3–1 ms | — | — |

Two consequences dominate design:

1. **A pointer chase costs ~100 ns per hop.** A DOM with 10,000 nodes and one cache miss per node visited costs 1 ms just in misses. Arena layout, SoA fields and index-based children turn that into sequential streams that the prefetcher handles at ~10–20 GB/s.
2. **Copying is not free.** At 37.5 GB/s, each additional full copy of a 1 MB document costs **27 µs**. Ten copies across parse → style → layout → paint is 270 µs per page, 38 ms across 140 pages.

---

## 8. The concurrency rungs

### 8.1 Amdahl

```
Speedup(p) = 1 / ((1 − p) + p/s)
```

If 30% of a page's CPU time is serial (single-threaded parse, V8 execution), infinite cores cap the speedup at **3.3×**. This is why the plan attacks serial work first: the only way past Amdahl is to shrink the serial fraction, not to add threads.

### 8.2 Gustafson and weak scaling

Throughput workloads (many URLs) scale better than single-page latency because each URL is independent. A scrape pool approximates embarrassingly parallel work; its ceiling is `min(cores, network concurrency)` and its efficiency is destroyed by per-URL fixed costs.

### 8.3 Little's Law

```
Concurrency = throughput × latency
```

To sustain 100 pages/s at 200 ms average latency you need **20 requests in flight**, not 6. To sustain 100 pages/s at 2 s latency you need 200. This is the correct way to size a scrape pool; sizing by core count alone under-utilizes the network and sizing by URL count alone thrashes memory.

### 8.4 Queueing (Kingman)

Wait time grows with utilization `ρ` roughly as `ρ/(1−ρ)` times variability. At 90% utilization, a 10% burst in latency doubles the queue. Pools should target ~70–80% utilization, not 100%.

---

## 9. Algorithmic lower bounds

| Operation | Lower bound | Practical implication |
|---|---|---|
| Read n bytes | Ω(n) | 1 MB cannot be parsed in less than 1 MB / 37.5 GB/s ≈ **28 µs** |
| Parse HTML | Ω(n) | 1 MB at 235 MB/s (lexbor) = **4.3 ms**; at 20 GB/s SIMD scan = **50 µs** |
| Sort n keys | Ω(n log n) | Cascade sorting 10k rules ≈ 10k × 14 comparisons |
| Hash lookup | O(1) expected | But 100 ns per cache miss dominates |
| String search | Ω(n + m) | SIMD `memchr`/Aho–Corasick are near-optimal |
| Layout | No general sub-quadratic bound for arbitrary constraints | Real engines rely on dirty propagation and caching |
| Paint | Ω(changed pixels) | Full-viewport paint is asymptotically wrong for small changes |

The gap between the lower bound and the implementation is the only legitimate source of "free" speed. Parse at 4.3 ms versus a 28 µs floor is a 150× gap, but most of that gap is tree construction and allocation, not scanning.

---

## 10. The operating-system rung

| Operation | Typical cost on Windows x86-64 | Source of cost |
|---|---|---|
| Syscall (Nt* transition) | 0.5–1.5 µs | Mode switch, KPTI-class mitigations |
| Context switch | 2–5 µs | Scheduler, TLB, cache pollution |
| `CreateProcess` | 1–3 ms warm, more cold | Image mapping, relocations, DLL init, Defender |
| Thread create | 50–200 µs | Stack reservation, TEB, scheduler |
| Page fault (zero) | 1–3 µs | Zeroing, page-table update |
| Large-page fault | 50–200 µs | 2 MiB zeroing |
| `fsync`/`FlushFileBuffers` | 0.1–10 ms | Device cache flush |

At 1,000 syscalls per page, 140 pages cost 140k syscalls = **70–210 ms** of pure kernel time. At one process per URL, 140 spawns cost **140–420 ms**. These are not micro-optimizations; they are the fixed tax that pooling removes.

---

## 11. What "breaking physics" would have to deliver

The user's framing asks what it would take to go past the limit. The honest mapping:

| Hypothetical breakthrough | What it changes | Effect on Obscura on this laptop |
|---|---|---|
| Room-temperature superconductor | Removes resistive loss, enables faster clocks | Modest CPU speed; no effect on RTT or algorithms |
| Reversible/adiabatic computing | Approaches Landauer bound | Energy only; not the bottleneck |
| Silicon photonics inside the package | Higher interconnect bandwidth, lower energy/bit | Helps GPU/CPU transfers, not WAN |
| Optical switching / hollow-core fiber | ~1.5× faster than glass, lower loss | Single-digit % on long-haul RTT |
| Quantum computer | Exponential speedups for specific problems | No known speedup for parsing, layout or HTTP |
| Memristor / analog in-memory compute | Cheap matrix ops | Irrelevant to branchy browser code |
| DNA storage | Density, not latency | Irrelevant to interactive scraping |
| FTL communication | Would break causality | Not physics |

None of these changes the two things that dominate a scrape: **remote RTT** and **serial per-page work**. The frontier is real, but it is an energy and density frontier, not a wall-clock one for this workload. That is why [13-frontier-physics.md](13-frontier-physics.md) concludes that the remaining 4× is an engineering program.

---

## 12. The ceiling table, instantiated

These are the bounds used throughout the rest of the map. "Practical" means achievable with known techniques on this machine; "physical" means the hard floor from bandwidth, latency or thermodynamics.

| Dimension | Current (Obscura) | Practical ceiling | Physical floor | Headroom |
|---|---|---|---|---|
| 1 MB HTML parse | ~10–20 ms (html5ever-class) | ~2–4 ms (lexbor-class + arena) | ~28 µs (one DRAM pass) | 3–7× |
| 1 MB JS compile | ~15–40 ms cold | ~5–10 ms with code cache | ~28 µs read + CPU work | 2–4× |
| 10k-node style+layout | tens of ms | single-digit ms with invalidation | ~1 ms memory traffic | 3–10× |
| 1280×720 paint (full) | ~2–6 ms | ~0.3–1 ms (sparse strips/GPU) | ~98 µs per pass at 37.5 GB/s | 3–10× |
| 1280×720 PNG encode | ~20–60 ms | ~3–8 ms (fast PNG/JPEG) | ~3.7 MB write | 3–8× |
| Per-URL fixed cost | process + isolate (~3–10 ms) | ~0.5–2 ms (warm pool) | ~0.2 ms (syscall floor) | 3–10× |
| New-origin network setup | 2 RTT + TLS (TCP) | 1 RTT (QUIC) / 0 (resume) | ~1 RTT physics | 1.5–2× |
| WAN page latency | 100–500 ms | ~RTT + server time | ~RTT | ~1.1–1.3× |
| Peak RSS per page | tens of MB | ~5–10 MB | V8 isolate few MB | 2–5× |
| Binary size | 99 MB / 83 MB | ~35–50 MB stripped/trimmed | code + V8 + data | ~2× |

The next chapter turns these bounds into a per-stage cost model and compares them with the measured baselines.
