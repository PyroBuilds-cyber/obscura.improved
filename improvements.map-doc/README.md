# Obscura Improvements Map — to the engineering limit and the physics behind it

> **Status:** research, design and execution dossier, 2026-11-27. Landed changes and measurements are tracked in [15-implementation-blueprint.md](15-implementation-blueprint.md).
> **Subject:** the Obscura headless browser at commit `58e14c2` plus the uncommitted performance work already in the tree.
> **Machine:** HP Victus 15, AMD Ryzen 5 8645HS (6 cores / 12 threads, Zen 4, 4.3 GHz boost, 6 MiB L2, 16 MiB L3), 16 GB DDR5-5600, Radeon 760M + RTX 4050 Laptop, Windows 11 x86-64.

---

## What this document set is

This is the second map of Obscura. The first, [`../implementation.map-doc/`](../implementation.map-doc/README.md), explains **how the system works**. This one answers a different question:

> For every axis that matters — CPU, RAM, storage, network bytes, network latency, startup, throughput — how far can this software be pushed, what does the published evidence say the ceiling is, and what would it take to go past it?

The answer is built from three kinds of limit, kept strictly separate:

| Limit | Meaning | Example |
|---|---|---|
| **Physical** | Set by thermodynamics, relativity, quantum mechanics or information theory. Cannot be engineered away on this hardware. | 9.8 µs RTT per km of fiber; kT ln2 per erased bit |
| **Engineering** | Set by current silicon, operating systems, protocols and algorithms. Movable with known techniques at known cost. | 37.5 GB/s single-core DRAM; 1 RTT TLS handshake; 13-cycle branch mispredict |
| **Obscura-specific** | Set by choices in this codebase. Usually the largest and cheapest gap. | one process per URL; full-viewport repaint; string-typed DOM bridge |

The third category is where nearly all of the remaining 4× lives. The first category is where 4× stops being possible, and saying so precisely is part of the deliverable.

---

## The one-paragraph answer

Obscura is already faster than headless Chrome by roughly an order of magnitude on framework pages, so the easy wins are gone. What remains is not one trick. It is a stack of independently measurable moves: stop paying for work the caller never sees (render, resource warmup, body retention), stop rebuilding state per URL (isolates, connections, caches), shrink the bytes and pointers moved per node (arena layout, interning, typed ops), replace scalar loops with AVX-512 kernels where the data is byte-shaped, and replace full-frame repaint with retained display lists and damage rectangles. On this laptop those moves can plausibly deliver **2–4× on CPU-bound local workloads, 1.5–2.5× on memory, 2–5× on cold start, and 10–40% on wide-area wall time**. They cannot deliver 4× on remote-origin latency, because light in glass and the server's own think time are not ours to optimize. Any claim of uniform 4× is a claim about the controllable dimensions only.

---

## Method

1. **Read the system first.** The implementation map's 197-file index and measured baselines are the starting point; every recommendation names a real module or path.
2. **Research the ceiling.** Each subsystem was matched to published measurements, specifications, production post-mortems and papers: V8 team data, Chromium/Firefox design docs, RFCs, ACM/Usenix/IFIP measurements, vendor optimization guides, and independent benchmarks. Sources are logged with the claim they support and an evidence level.
3. **Separate evidence from extrapolation.** `verified` means a controlled measurement or normative spec; `supported` means a peer-reviewed mechanism or a production report; `inference` means the mechanism is sound but the number is not measured on Obscura; `hypothesis` means it needs an experiment.
4. **Document live.** Every research step, decision and milestone is appended to `_live/events.ndjson` by `_sys/livedoc.py`, mirrored into the AgenticBrain journal, and rendered into [LIVE-LOG.md](LIVE-LOG.md) and [RESEARCH-LEDGER.md](RESEARCH-LEDGER.md). The ledger is the audit trail for this document set.
5. **Refuse false precision.** Where a number is borrowed from another machine or workload it is labelled as such. Where a gain is not additive, it says so.

---

## Document map

| # | Document | Question it answers |
|---|---|---|
| 00 | **README.md** | Scope, method, headline conclusions |
| 01 | [01-theoretical-limits.md](01-theoretical-limits.md) | What physics, information theory and algorithms say the absolute ceilings are |
| 02 | [02-cost-model-and-baseline.md](02-cost-model-and-baseline.md) | What each Obscura stage costs today, in ns/byte/cycle, and where the time goes |
| 03 | [03-cpu-execution.md](03-cpu-execution.md) | Instruction-level limits, SIMD, PGO/BOLT, allocators, data layout |
| 04 | [04-memory-hierarchy.md](04-memory-hierarchy.md) | Cache/TLB/DRAM behaviour, footprint accounting, Windows memory APIs |
| 05 | [05-network-physics-and-protocols.md](05-network-physics-and-protocols.md) | RTT floors, TCP/QUIC/TLS, compression, DNS, connection reuse |
| 06 | [06-html-css-dom.md](06-html-css-dom.md) | Parser ceilings, selector matching, DOM representation and bridge cost |
| 07 | [07-javascript-runtime.md](07-javascript-runtime.md) | V8 startup, code cache, tiering, ops, GC, isolate/process strategy |
| 08 | [08-layout-text-raster.md](08-layout-text-raster.md) | Layout, shaping, paint, rasterizer choice, capture and encode |
| 09 | [09-cdp-mcp-serialization.md](09-cdp-mcp-serialization.md) | JSON/WebSocket/CDP/MCP costs and the serialization ceiling |
| 10 | [10-storage-and-startup.md](10-storage-and-startup.md) | Binary size, process/image startup, on-disk state, fsync |
| 11 | [11-orchestration-and-os.md](11-orchestration-and-os.md) | Scheduling, pools, Windows I/O and power behaviour, concurrency math |
| 12 | [12-x4-ledger.md](12-x4-ledger.md) | The per-dimension verdict: current, achievable, physical, and what breaks first |
| 13 | [13-frontier-physics.md](13-frontier-physics.md) | Landauer, reversible/quantum/optical computing, and what would actually break the limits |
| 14 | [14-research-corpus.md](14-research-corpus.md) | Annotated bibliography by subsystem |
| 15 | [15-implementation-blueprint.md](15-implementation-blueprint.md) | Phased plan with expected deltas, risks, gates and rollback |
| 16 | [16-measurement-and-verification.md](16-measurement-and-verification.md) | How to measure all of this on Windows without fooling yourself |
| 17 | [17-glossary-and-constants.md](17-glossary-and-constants.md) | Constants, formulas and terms used throughout |

Generated and always current: [LIVE-LOG.md](LIVE-LOG.md) (timeline), [RESEARCH-LEDGER.md](RESEARCH-LEDGER.md) (every source and claim). The harness that produces them is documented in [`_sys/README.md`](_sys/README.md).

---

## Ten conclusions that drive the rest

1. **The controllable 4× is real but not uniform.** Local CPU-bound scrape, startup and memory can move 2–4×; wide-area latency cannot. Treat "4×" as a vector, not a scalar.
2. **The biggest single lever is not doing work.** Render-mode warmups, response-body retention and full-DOM construction for text output are pure waste for the majority of scrape calls.
3. **The second biggest is amortization.** Process spawn, V8 isolate creation, TLS handshakes and DNS are per-URL costs today; pooling and connection reuse turn them into per-worker costs.
4. **Memory bandwidth, not FLOPs, is the wall.** At ~37.5 GB/s single-core, every avoided copy of a 1 MB document saves ~27 µs; at 140 URLs that is seconds of aggregate CPU.
5. **SIMD is the free multiplier.** Zen 4 has AVX-512 with a 256-bit datapath and no clock penalty; byte classification, UTF-8 validation, hashing, base64, PNG filters and raster all have 2–20× published speedups.
6. **V8 startup is already solved; script compile is not.** The snapshot bought the 40 ms → 2 ms win. Code cache is where the remaining 57–62% of a cold JS cycle sits.
7. **Paint is the largest documented single-stage win left.** Firefox's retained display lists cut paint time by >33%; Obscura repaints the full viewport every frame.
8. **CPU raster can improve 2–6× without a GPU.** Sparse-strip renderers (Vello CPU) beat tiny-skia by 2.2–6.1× on measured scenes, and scale ~4× on 8 threads.
9. **Windows costs more per I/O than Linux.** No shared-ring socket batching; one syscall per submission and completion. The fix is fewer, larger operations, not a ring.
10. **No physics breakthrough helps this laptop.** Reversible computing, optics and superconductors change energy efficiency and future hardware, not the RTT to a remote server or the parse cost of a megabyte today. The honest frontier is engineering, and it is far from exhausted.

---

## What was not done

- No source code, build configuration or test was modified for this dossier.
- No benchmark was run for these documents; the numbers are either from the implementation map's prior measurements or from cited external work, and are labelled accordingly.
- No claim here is a guarantee. Every recommendation in [15-implementation-blueprint.md](15-implementation-blueprint.md) carries its own measurement and correctness gate.
- Visual output was not inspected. Any render change requires the parity harness described in [16-measurement-and-verification.md](16-measurement-and-verification.md).
