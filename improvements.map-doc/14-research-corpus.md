# 14 — Research corpus and annotated bibliography

> Every source consulted for this map, grouped by subsystem, with the claim it supports. The machine-readable version with evidence levels is generated in [RESEARCH-LEDGER.md](RESEARCH-LEDGER.md). Links are external; local code references are in the implementation map.

---

## A. Limits, physics and performance models

| Source | Claim it supports |
|---|---|
| Williams, Waterman, Patterson, *Roofline: An Insightful Visual Performance Model*, CACM 2009 — <https://cacm.acm.org/research/roofline-an-insightful-visual-performance-model-for-multicore-architectures> | Throughput ≤ min(peak compute, arithmetic intensity × bandwidth); browser stages sit far left of the ridge point |
| NERSC roofline documentation — <https://docs.nersc.gov/tools/performance/roofline> | Practical construction of rooflines, arithmetic intensity |
| Landauer principle review, arXiv 2506.10876 — <https://arxiv.org/html/2506.10876v2> | kT ln2 bound; CMOS is many orders above it |
| Bennett, *Logical Reversibility of Computation* (1973) — <https://www.cs.princeton.edu/courses/archive/fall04/cos576/papers/bennett73.html> | Reversible computation can avoid Landauer dissipation in principle |
| Frank, *Physical Foundations of Landauer's Principle* — <https://arxiv.org/pdf/1901.10327> | Rigorous basis and the reversible-computing escape hatch |
| PMC review of Landauer bound and minimal physical principles — <https://pmc.ncbi.nlm.nih.gov/articles/PMC11119825> | Landauer, Margolus–Levitin and Bekenstein in one place |
| *Dissecting Latency in the Internet's Fiber Infrastructure*, arXiv 1811.10737 — <https://arxiv.org/html/1811.10737> | 4.9 µs/km in fiber; internet paths median 3.1× above the floor |
| Fiber latency per 1,000 km — <https://internet-analysis.com/network-physics/fiber-latency-per-1000-km> | RTT tables by distance |
| Latency numbers 2026 — <https://ruchitsuthar.com/reference/latency-numbers-2026> | L1/L2/L3/DRAM/NVMe/network figures |
| Measured memory hierarchy on a modern laptop — <https://github.com/randalburns/pppe26-public/blob/main/examples/memory_hierarchy/README.memory.md> | L1 0.8 ns, DRAM 103 ns, 37.5 GB/s single-core, prefetch worth up to 66×, alignment effects |

---

## B. CPU microarchitecture and code generation

| Source | Claim it supports |
|---|---|
| AMD *Software Optimization Guide for Zen 4* (57647) — <https://www.numberworld.org/blogs/2024_8_7_zen5_avx512_teardown/57647_zen4_sog.pdf> | 256-bit datapath, 512-bit ops, branch mispredict 11–18 cycles (13 common) |
| Agner Fog, Zen 4 test results — <https://www.agner.org/forum/viewtopic.php?t=87> | Two 256-bit FP pipes issue a 512-bit FMA + add per cycle |
| Phoronix, Ryzen 7040 AVX-512 — <https://www.phoronix.com/review/amd-ryzen7040-avx512/8> | 54% geomean uplift over AVX2 on Phoenix, no clock penalty |
| Phoronix, Zen 4 AVX-512 desktop — <https://www.phoronix.com/review/amd-zen4-avx512> | ~59% average uplift on AVX-512 workloads |
| Ash Vardanian, port-level AVX-512 reductions — <https://ashvardanian.com/posts/cpu-ports> | Port scheduling matters; 211 → 330 GB/s per core with FMA/add interleave |
| Rust Performance Book, build configuration — <https://nnethercote.github.io/perf-book/build-configuration.html> | PGO 10%+; `opt-level="s"` can reduce speed |
| oxc/tsrs PGO notes — <https://github.com/oxc-project/tsrs/blob/main/notes/perf-pgo.md> | 7–14% CPU reduction with PGO + fat LTO |
| Kobzol, PGO/BOLT with cargo-pgo — <https://kobzol.github.io/rust/cargo/2023/07/28/rust-cargo-pgo.html> | BOLT adds 2–5% on top of PGO |
| Allocator shootout for async Rust — <https://punkeel.com/posts/allocator-shootout-async> | mimalloc/snmalloc 1.3–1.9× on small allocations, jemalloc wins 4 KB |
| mimalloc — <https://github.com/microsoft/mimalloc> | Windows-first general allocator, v3 available |
| Allocator fragmentation over 24 h — <https://quant67.com/post/linux/allocator-arena/allocator-arena.html> | RSS/actual 1.6× (jemalloc) to 3.5× (glibc) |

---

## C. V8 and JavaScript

| Source | Claim it supports |
|---|---|
| V8, custom startup snapshots — <https://v8.dev/blog/custom-startup-snapshots> | Context creation 40 ms → <2 ms with snapshot |
| V8, lazy deserialization — <https://v8.dev/blog/lazy-deserialization> | >500 KB per tab saved; snapshot trade-offs |
| V8, embedded builtins — <https://v8.dev/blog/embedded-builtins> | 19% median V8 heap reduction |
| V8, pointer compression — <https://v8.dev/blog/pointer-compression> | Up to 43% V8 heap, up to 20% renderer memory |
| V8, static roots — <https://v8.dev/blog/static-roots> | Compile-time constant addresses in the read-only heap |
| V8, code caching for developers — <https://v8.dev/blog/code-caching-for-devs> | Isolate and serialized code caches |
| V8, improved code caching — <https://v8.dev/blog/improved-code-caching> | 20–40% parse/compile reduction |
| OpenWorkers, anatomy of a V8 cold start — <https://openworkers.com/blog/anatomy-of-a-v8-cold-start> | Snapshot 6%, per-script code cache 57–62% of a cold SSR cycle |
| Kvakil, snapshot deserialization — <https://www.kvakil.me/posts/2023-05-11-nodejs-startup-series-externalizing-startup-strings.html> | Where snapshot time goes; `--profile-deserialization` |
| Node.js `--max-semi-space-size` — <https://nodejs.org/api/cli.html#--max-semi-space-sizesize-in-mib> | Young-gen sizing and throughput trade-off |

---

## D. Network protocols

| Source | Claim it supports |
|---|---|
| RFC 9438, CUBIC — <https://www.rfc-editor.org/rfc/rfc9438.html> | Default CCAs and cubic window growth |
| BBRv3 public Internet study, ANRW 2024 — <https://dl.acm.org/doi/10.1145/3673422.3674889> | BBRv3 default at Google; fairness issues with CUBIC |
| BBRv3 experimental evaluation, IFIP 2025 — <https://networking.ifip.org/2025/images/Net25_papers/1571125683.pdf> | Short-flow FCT slightly better than CUBIC; delay/fairness caveats |
| Cloudflare, HTTP/3 vs HTTP/2 — <https://blog.cloudflare.com/http-3-vs-http-2> | TTFB 176 vs 201 ms (−12.4%); gains shrink for large pages |
| Production QUIC dissection — <https://dl.acm.org/doi/fullHtml/10.1145/3442381.3450103> | HOL removal has little PLT effect vs congestion control |
| RFC 9001, TLS for QUIC — <https://www.rfc-editor.org/rfc/rfc9001.html> | 1-RTT and 0-RTT handshakes; replay caveat |
| RFC 9846, TLS 1.3 — <https://www.rfc-editor.org/rfc/rfc9846.html> | 1-RTT full handshake, 0-RTT resumption |
| What a TLS handshake costs — <https://www.mehdi.cz/blog/what-a-tls-handshake-costs> | 0.8–2.9 ms CPU loopback; 1.4–2.4 KB chains |
| RFC 9842, Compression Dictionary Transport — <https://datatracker.ietf.org/doc/rfc9842/> | Shared dictionaries, `dcb`/`dcz` |
| Chrome, search compression dictionaries — <https://developer.chrome.com/blog/search-compression-dictionaries> | 23% average HTML reduction, ~50% on hits, LCP −1.7%/−9% |
| Cloudflare, shared dictionaries — <https://blog.cloudflare.com/shared-dictionaries> | Delta assets to 514 B (99.6%) |
| RFC 9218, Extensible Prioritization — <https://www.rfc-editor.org/rfc/rfc9218.html> | urgency 0–7, incremental |
| Cloudflare, HTTP/3 prioritization — <https://blog.cloudflare.com/better-http-3-prioritization-for-a-faster-web> | Up to 37% LCP improvement |
| Marx, *Web Performance Characteristics of HTTP/2* — <https://theaxec.github.io/publications/conference/WebPerfCharacteristicsOfH2_MarxRobin_13aug2017.pdf> | Single connection can bottleneck under loss; limited H2 gains |
| Early Hints — <https://developer.chrome.com/docs/web-platform/early-hints> | 103 responses and measured LCP gains |

---

## E. HTML, CSS and DOM

| Source | Claim it supports |
|---|---|
| lexbor, HTML parser design — <https://lexbor.com/articles/html> | Buffer-based tokenizer stages; 235 MB/s on 2012 hardware |
| Rust HTML parser benchmark — <https://github.com/y21/rust-html-parser-benchmark> | html5ever ~50 MB/s, lol-html ~400 MB/s, tl ~500 MB/s |
| SIMD HTML scanning at tens of GB/s — <https://onlinelibrary.wiley.com/doi/full/10.1002/spe.3420> | Up to 20× conventional scanning; WebKit/Blink adoption |
| Blink `SelectorFilter` — <https://chromium.googlesource.com/chromium/src/+/HEAD/third_party/blink/renderer/core/css/selector_filter.h> | One-hash counting Bloom filter over ancestors |
| How Stylo matches selectors — <https://pavpanchekha.com/blog/how-stylo-matches.html> | Rule maps by key selector, Bloom filter, style-sharing cache |
| Selector matching is quadratic — <https://pavpanchekha.com/blog/selectors-quadratic.html> | Descendant selectors can be O(n²) |
| Chromium issue 558051879 — <https://issues.chromium.org/issues/558051879> | `:has()` key-selector collision costs 7–10 ms |
| Blink `:has()` invalidation — <https://blogs.igalia.com/blee/posts/2023/05/31/how-blink-invalidates-styles-when-has-in-use.html> | Invalidation sets and dynamic restyle flags |
| Chrome selector stats — <https://developer.chrome.com/docs/devtools/performance/selector-stats> | Per-selector match time and attempts |

---

## F. Layout, paint and raster

| Source | Claim it supports |
|---|---|
| Taffy — <https://github.com/DioxusLabs/taffy> | Flex/grid layout, per-node cache |
| Waxy performance notes — <https://joshkarpel.github.io/waxy/performance> | Reusing a tree costs ~2% of rebuild; leaf context change ~40% |
| Taffy issue 917 — <https://github.com/DioxusLabs/taffy/issues/917> | Small changes invalidate caches to the root |
| Firefox, retained display lists — <https://hacks.mozilla.org/2018/06/retained-display-lists/> | Median paint time −33% (4.5 → 3 ms) |
| Firefox rendering overview — <https://firefox-source-docs.mozilla.org/gfx/RenderingOverview.html> | Layer tree, dirty rectangles, occlusion |
| WebRender explainer — <https://hacks.mozilla.org/2017/10/the-whole-web-at-maximum-fps-how-webrender-gets-rid-of-jank> | Display lists, rectangle invalidation, GPU batching |
| Chromium Slimming Paint — <https://www.chromium.org/blink/slimming-paint> | Display items, paint chunks, raster invalidation |
| Chromium RenderingNG — <https://developer.chrome.com/docs/chromium/blinkng> | Paint/layerize/raster architecture |
| Vello architecture — <https://github.com/linebender/vello/blob/main/ARCHITECTURE.md> | Sparse strips, CPU and GPU renderers |
| Vello CPU benchmark decision — <https://github.com/Flare-Animate/Flare/blob/main/docs/decisions/RENDERER.md> | 2.2–6.1× over tiny-skia, 1.7–5× over agg-rust |
| LaurenzV master's thesis on sparse strips — <https://ethz.ch/content/dam/ethz/special-interest/infk/inst-pls/plf-dam/documents/StudentProjects/MasterTheses/2025-Laurenz-Thesis.pdf> | Vello CPU scales 4.1× on 8 threads; Blend2D still faster |
| tiny-skia — <https://github.com/linebender/tiny-skia> | CPU-only SIMD rasterizer, 20–100% slower than Skia on x86 |
| Skia Graphite — <https://blog.google/chromium/introducing-skia-graphite-chromes> | GPU compute path rasterization direction |

---

## G. Systems, Windows and orchestration

| Source | Claim it supports |
|---|---|
| Microsoft, I/O Completion Ports — <https://learn.microsoft.com/en-us/windows/win32/fileio/i-o-completion-ports> | IOCP semantics and queueing |
| io_uring vs Windows I/O — <https://veltzer.org/2026/03/29/linux-io_uring-vs-windows-io-a-technical-comparison> | One syscall per op on IOCP; no shared-ring socket batching |
| High-performance DBMSs with io_uring — <https://www.dfki.de/fileadmin/user_upload/import/17681_2512.04859v3.pdf> | Windows lacks a unified queue abstraction for sockets |
| Cloudflare, how Workers works — <https://developers.cloudflare.com/workers/reference/how-workers-works/> | Isolates start ~100× faster than Node processes, ~10× less memory |
| Cloudflare, Dynamic Workers — <https://blog.cloudflare.com/dynamic-workers> | Isolate a few ms, a few MB; per-request isolation feasible |
| Cloudflare, Kitesurf — <https://blog.cloudflare.com/kitesurf/> | Browser in isolates: 3.1–3.8× less CPU, 4.7–7× less memory, 1.7–1.8× slower wall |
| Site Isolation paper — <https://storage.googleapis.com/gweb-research2023-media/pubtools/5105.pdf> | 9–13% memory overhead for process-per-site |
| Chromium memory backgrounder — <https://www.chromium.org/developers/memory-usage-backgrounder> | Multi-process model and per-tab memory |
| Chrome per-tab RAM 2026 — <https://www.superchargebrowser.com/library/chrome-ram-usage-per-tab-2026> | ~76 MB idle article tab, ~530 MB video tab |

---

## H. Obscura-internal evidence

| Source | Claim it supports |
|---|---|
| [`../implementation.map-doc/14-resource-map.md`](../implementation.map-doc/14-resource-map.md) | Measured baselines: 140 URLs 1.905 → 0.792 s; 40 URLs −5.3% wall, −23% CPU |
| [`../implementation.map-doc/15-x4-optimization-levers.md`](../implementation.map-doc/15-x4-optimization-levers.md) | Ranked levers and 4× analysis |
| [`../improvements/references.md`](../improvements/references.md) | Prior bibliography for V8, HTTP/2, PGO, raster and Taffy |
| [`../improvements/methodology.md`](../improvements/methodology.md) | Measurement protocol and correctness gates |

---

## I. Evidence-quality notes

- Vendor blogs (V8, Cloudflare, Chrome) are primary sources for their own systems but are not independent. They are marked `production`/`supported`, not `verified`, unless they report a controlled measurement.
- Academic papers report results on their own hardware and workloads. Their numbers justify an experiment on Obscura, never substitute for one.
- Microbenchmark aggregators vary by 2× or more between machines. Use them for orders of magnitude and mechanisms, not for expected deltas.
- The strongest evidence in this dossier is the Obscura-internal measurement set, because it is the same code, machine and corpus. It is also the smallest set, which is why Phase 0 of the blueprint is instrumentation.
