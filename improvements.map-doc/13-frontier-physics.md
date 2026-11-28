# 13 — Frontier physics: what would actually be needed to go past the limit

> **Purpose.** The request was to push to the point where further improvement requires new physics, then to look for that physics. This chapter takes the request seriously: it states the known physical bounds precisely, surveys the technologies that could move them, separates real research from hype, and lists what can actually be tested on this laptop.

---

## 1. What "breaking the laws of physics" means operationally

A performance limit is only "physics" if it follows from a conservation law, a speed limit, a noise floor or an information bound. For Obscura, four such limits are relevant:

| Limit | Statement | What it forbids |
|---|---|---|
| **Landauer** | Erasing a bit dissipates ≥ kT ln2 | Zero-energy irreversible computation |
| **Margolus–Levitin** | ν ≤ 2E/(πħ) | Unbounded operations per second per joule |
| **Relativity** | v ≤ c; fiber v ≈ 0.68c | Faster-than-light RTT |
| **Shannon–Hartley** | C = B log2(1+S/N) | Arbitrary bandwidth on a noisy channel |

Everything else called "physics" in performance discussions is usually an engineering limit (IPC, clock, memory latency) that has moved by orders of magnitude before and can move again.

---

## 2. Energy: the Landauer rung and the technologies that approach it

At 300 K, `kT ln2 = 2.87e-21 J` per irreversible bit. Modern CMOS switches at ~1e-15–1e-14 J, **10⁶–10⁷× above**. The gap is the energy cost of maintaining signal levels, charging capacitance and switching fast, not the information-theoretic minimum.

Approaches that could close it:

| Technology | Principle | Status | Relevance to Obscura |
|---|---|---|---|
| **Adiabatic CMOS** | Recover charge instead of dumping it | Research/demo | Would cut CPU energy, not time |
| **Reversible logic (Bennett/Fredkin/Toffoli)** | Never erase information | Theory + small demos | Energy only |
| **Superconducting logic (RSFQ/adiabatic)** | Zero resistance, fast switching | Niche systems, cryogenic | Not a laptop technology |
| **Optical computing** | Photons, low loss, high bandwidth | Interconnects shipping; logic research | Interconnect bandwidth, not branchy code |
| **Spintronics / MRAM** | Magnetic state, non-volatile | MRAM shipping | Storage, not compute |
| **Memristor / analog in-memory** | Compute where data lives | Research | Matrix ops, not parsing |
| **Quantum computing** | Superposition/interference | Early fault-tolerant | No known speedup for browser workloads |

None of these makes a **single page parse faster on this laptop** in the next hardware generation. They change energy efficiency and, eventually, the shape of machines. The honest conclusion: energy is not the wall for Obscura; latency and serial work are.

---

## 3. Speed: the light rung

Fiber's group velocity is ~204,000 km/s. Hollow-core fiber can reach ~1.5× that (approaching 0.99c) and is being deployed in low-latency trading links. Even in the best case, a 1,000 km RTT improves from ~9.8 ms to ~6.7 ms — a **1.46×** gain on the physics floor, before the 3.1× routing stretch. For a London–New York page, that is ~20 ms off a 70–80 ms RTT, not 4×.

Free-space optical links can beat fiber over some routes (vacuum speed, straighter paths), but they are point-to-point, weather-dependent and not a general internet.

Faster-than-light communication would violate causality; no experiment supports it, and no engineering plan should assume it.

**Therefore:** the wide-area latency axis has a hard 4× ceiling of roughly **1.5×** even with a physics breakthrough in transmission, and only on long-haul routes.

---

## 4. Computation rate: the quantum rungs

- **Margolus–Levitin:** `ν ≤ 2E/(πħ)`. For a 35 W chip, ~2e35 ops/s. Current CPUs are ~1e10 ops/s per watt, twenty-five orders below.
- **Bremermann:** `c²/h ≈ 1.36e50 bit/s/kg`. Cosmological.
- **Bekenstein:** information in a region bounded by radius × energy. A 1 kg, 0.1 m computer could in principle hold ~1e42 bits; a laptop holds ~1e13.

Quantum computers offer speedups for factoring (Shor), search (Grover, quadratic), and simulation. None of these maps to HTML parsing, CSS matching, layout or HTTP. A quantum browser is not a thing, and even a fault-tolerant quantum co-processor would not accelerate the serial, branchy, memory-bound work that dominates this engine.

---

## 5. The end of scaling: why the silicon itself is a limit

- **Dennard scaling ended around 2006.** Clock frequency stalled at ~4–5 GHz because power density could not be cooled. The response was multicore, then dark silicon.
- **Transistor density continues (3 nm, 2 nm), but gains are uneven.** SRAM scaling has slowed; interconnect resistance and capacitance now dominate; leakage limits low-power budgets.
- **Quantum tunneling** through gate oxides limits how thin the insulator can get. This is a genuine physics wall at the device level, already reached.
- **Thermal density** limits sustained all-core clocks on a laptop: 6 cores at 4.3 GHz boost will downclock under AVX-512 load. The achievable sustained clock may be 3.5–4.0 GHz.
- **Room-temperature superconductors** would change this, but the 2023 LK-99 claim was debunked; no reproducible ambient-pressure room-temperature superconductor exists.

This is the real "new physics" frontier for computing: not faster light, but a switch that dissipates less and packs denser. It is a materials-science problem, not a software one.

---

## 6. Architectures that could change the shape of the problem

| Architecture | What it changes | Could it help Obscura? |
|---|---|---|
| **Chiplets / 3D stacking** | More memory bandwidth, shorter wires | Yes, indirectly: more bandwidth per core |
| **Near-memory / processing-in-memory** | Moves compute to data | Maybe for layout/raster tiles, not parsers |
| **HBM on package** | 1–3 TB/s bandwidth | Would remove the 37.5 GB/s wall; big for rendering |
| **Optical interconnects** | 10–100× link bandwidth, lower energy | Helps multi-socket/GPU, not single-page |
| **Domain-specific accelerators** | Fixed-function engines | A regex/scan accelerator could help parsing |
| **FPGA/GPU offload** | Parallel throughput | Raster, image decode, hashing — not DOM |
| **Neuromorphic** | Event-driven, low power | No known fit |

The most plausible near-term change is **memory bandwidth** (HBM/3D), because Obscura's stages are bandwidth-bound. If a future laptop has 200 GB/s instead of 37.5, parse/layout/paint could improve 2–4× with no code change. That is the one hardware trend worth watching.

---

## 7. What can be tested on this laptop today

"New physics" at the microscale is already accessible through the ISA:

| Feature | Test | Expected |
|---|---|---|
| AVX-512 (Zen 4) | Byte-classification kernel vs scalar | 5–20× |
| AVX-512 VBMI2 compress | Filtering/compaction | 2–4× over AVX2 |
| VPOPCNTDQ | Bitset/selector sets | 4–8× |
| VAES/VPCLMULQDQ | Hashing, AES-GCM | 3–10× |
| Non-temporal stores | Streaming pixmap writes | avoids RFO, 1.2–1.5× |
| Software prefetch | Pointer-chasing DOM walk | 1.2–2× |
| Huge pages | Random access over >16 MB | 1.05–1.15× (needs privilege) |
| `RDTSC`/`RDTSCP` | Cycle-accurate microbenchmarks | measurement |
| `CLFLUSH`/`CLFLUSHOPT` | Cache behaviour experiments | measurement |
| GPU compute (Vulkan/D3D12) | Raster/blur/encode | 3–10× on large frames |
| Power/thermal telemetry | Sustained clock under load | explains variance |

These are not physics breakthroughs; they are the physics already paid for in the silicon. Exploiting them is the closest thing to "free" performance available.

---

## 8. What a genuine breakthrough would have to deliver

To make a **4× end-to-end** difference on a remote page, a new technology would need to do at least one of:

1. **Cut WAN RTT by 4×** — requires >c transmission, not possible.
2. **Make the origin's server 4× faster** — not Obscura's problem.
3. **Execute page JavaScript 4× faster** — a JIT/algorithm breakthrough, not physics.
4. **Eliminate the need to fetch** — caching/prediction, already an engineering lever.
5. **Parse/layout/paint 4× faster** — achievable with engineering, no new physics.

Only (5) is both plausible and in scope, and it is exactly what the rest of this dossier plans. New physics is not on the critical path.

---

## 9. A research agenda that is actually worth running

If the goal is to be ready for a post-silicon world, the useful experiments are:

1. **Bandwidth sensitivity curve.** Measure Obscura's stages as a function of available bandwidth (throttle with a microbenchmark). This tells you what HBM would buy.
2. **SIMD ceiling study.** Implement the top 10 byte kernels in AVX-512 and measure the end-to-end delta. This is the most concrete "free physics" available.
3. **GPU offload boundary.** Find the frame size at which GPU raster beats CPU raster after transfer and driver overhead.
4. **Isolate/context cost curve.** Measure V8 context creation and teardown across 1–10,000 iterations to find the real per-page floor.
5. **Thermal sustained-clock profile.** Run a 10-minute crawl and record effective clock; use it to set realistic expectations.
6. **Memory-latency sensitivity.** Randomize DOM layout and measure the penalty; quantifies the value of locality.

Each is testable on this laptop, with existing tools, in days. None requires a particle accelerator.

---

## 10. Conclusion

The limits that bind Obscura are, in order: **remote latency**, **serial page work**, **memory bandwidth**, **branchy scalar code**, and **per-page fixed costs**. Only the last three are addressable, and they are addressable with known engineering. Landauer, Margolus–Levitin, Bekenstein and relativity are real, beautiful, and irrelevant to the next 4×.

The frontier is not a loophole in physics. It is the large, unglamorous gap between what the code does and what the hardware can do. That gap is where [15-implementation-blueprint.md](15-implementation-blueprint.md) works.
