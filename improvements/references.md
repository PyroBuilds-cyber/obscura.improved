# References

External sources used to justify mechanisms and experiments. Local code references are in each
finding; this page is only for outside material.

## V8, isolates, and code caching

- V8 — Code caching for JavaScript developers: <https://v8.dev/blog/code-caching-for-devs>
  Explains the isolate in-memory cache and serialized code cache for classic and module scripts.
- V8 — Improved code caching: <https://v8.dev/blog/improved-code-caching>
  Reports a 20–40% reduction in parse/compile time from broader code caching.
- V8 — Code caching (2015): <https://v8.dev/blog/code-caching>
  Original description of producing and consuming cached compilation data.
- V8 — Lazy deserialization: <https://v8.dev/blog/lazy-deserialization>
  Snapshot deserialization and heap-size tradeoffs.
- V8 snapshot architecture: <https://chromium.googlesource.com/v8/v8/+/main/docs/snapshot/architecture.md>
  Distinguishes the startup snapshot from per-script code caching.
- Node.js CLI — `--max-semi-space-size`: <https://nodejs.org/api/cli.html#--max-semi-space-sizesize-in-mib>
  Larger semi-space may improve throughput at the cost of memory; young generation is 3× semi-space.
- Node.js issue #42511 — semi-space tuning: <https://github.com/nodejs/node/issues/42511>
  Reports ~18% throughput improvement in one workload when raising the semi-space.
- V8 build/runtime flag notes: <https://github.com/just-js/v8/blob/main/doc/V8-BUILD-OPTS.md>
  Documents that `--optimize-for-size` caps the max semi-space at 1 MiB and keeps the initial
  semi-space at the floor.
- OpenWorkers — Anatomy of a V8 cold start: <https://openworkers.com/blog/anatomy-of-a-v8-cold-start>
  Separates snapshot and code-cache costs; code cache dominated cold cycle time in its fixture.
- Akamas — tuning V8 memory/GC: <https://akamas.io/resources/tuning-nodejs-v8-performance-efficiency>
  Practical discussion of young/old generation sizing and measured effects.
- Nearform — `--max-semi-space-size` and GC: <https://nearform.com/digital-community/optimising-node-js-applications-the-impact-of-max-semi-space-size-on-garbage-collection-efficiency>
  Background on scavenge frequency and throughput.

## Network: HTTP/2, DNS, connection reuse

- reqwest 0.12 feature flags: <https://docs.rs/crate/reqwest/0.12.28/features>
  `http2`/`h2` are default features, so `default-features = false` without `http2` means HTTP/1.1.
- reqwest `ClientBuilder` source: <https://docs.rs/reqwest/latest/src/reqwest/async_impl/client.rs.html>
  DNS resolver selection (`GaiResolver` vs hickory), pool defaults, idle timeout.
- reqwest docs: <https://docs.rs/reqwest/latest/reqwest>
  `hickory-dns` feature description: async resolver instead of threadpool `getaddrinfo`.
- reqwest `Resolve` trait: <https://docs.rs/reqwest/latest/reqwest/dns/trait.Resolve.html>
  Interface for a custom resolver, useful for wrapping a TTL cache around the SSRF guard.
- OpenDAL HTTP optimization notes: <https://opendal.apache.org/docs/rust/opendal/docs/performance/http_optimization/index.html>
  Warns that HTTP/2 multiplexing can bottleneck large transfers and recommends benchmarking both;
  also explains default `getaddrinfo` has no DNS cache.
- reqwest issue #976: <https://github.com/seanmonstar/reqwest/issues/976>
  HTTP/2 stream-limit behavior under high concurrency; relevant to fan-out experiments.
- hyper-util composable pools: <https://seanmonstar.com/blog/hyper-util-composable-pools/>
  Background on HTTP/1.1 cache pools vs HTTP/2 singleton connections.
- reqwest-hickory-resolver: <https://docs.rs/reqwest-hickory-resolver/latest/src/reqwest_hickory_resolver/lib.rs.html>
  Example of a caching resolver that can be shared across clients.

## Build, PGO, BOLT, allocators

- Rust Performance Book — build configuration: <https://nnethercote.github.io/perf-book/build-configuration.html>
  PGO can improve runtime by 10%+; `opt-level = "s"` may reduce speed.
- Rustc dev guide — optimized build: <https://rustc-dev-guide.rust-lang.org/building/optimized-build.html>
  PGO/BOLT for rustc; up to ~15% from PGO, additional BOLT gains.
- oxc/tsrs PGO notes: <https://github.com/oxc-project/tsrs/blob/main/notes/perf-pgo.md>
  Reports 7–14% CPU reduction and 13–14% fewer instructions with PGO + fat LTO.
- oxc/tsrs build-level notes: <https://github.com/oxc-project/tsrs/blob/main/notes/perf-build-level.md>
  BOLT 2–4% wall-time improvement; mimalloc v3 beats glibc/jemalloc by 3–14% on that workload;
  `opt-level="s"` for cold crates was within noise.
- Kobzol — PGO/BOLT with cargo-pgo: <https://kobzol.github.io/rust/cargo/2023/07/28/rust-cargo-pgo.html>
  Practical workflow and BOLT's additional 2–5% cycle improvement on rustc.
- Rust release profiles: <https://doc.rust-lang.org/stable/book/ch14-01-release-profiles.html>
  `opt-level` semantics.
- Rust Embedded — speed vs size: <https://docs.rust-embedded.org/book/unsorted/speed-vs-size.html>
  `opt-level=3` does more vectorization/inlining than 2.

## CPU rendering, resizing, PNG

- tiny-skia README: <https://github.com/linebender/tiny-skia>
  CPU-only, SIMD-oriented; 20–100% slower than Skia on x86-64, 100–300% on ARM.
- tiny-skia docs: <https://docs.rs/crate/tiny-skia/latest>
  SIMD feature and `target-cpu` guidance; no dynamic CPU detection.
- fast_image_resize benchmarks: <https://docs.rs/fast_image_resize/latest/fast_image_resize>
  Shows large speedups over the `image` crate for common filters (e.g. Lanczos3/Bilinear).
- png crate `Compression`: <https://docs.rs/png/latest/png/enum.Compression.html>
  `Fast` is tuned for PNG and significantly outpaces libpng-class encoders at decent ratios.
- image crate PNG encoder source: <https://docs.rs/image/latest/src/image/codecs/png.rs.html>
  `CompressionType::Fast` + `NoFilter` are available for speed-oriented encoding.
- Chromium `optimizeForSpeed` commit: <https://github.com/chromium/chromium/commit/c67febd82ae3e18ac8db1397f4ccfa87b0da2ffc>
  Shows the fast-vs-slow PNG encoder split.
- ScreenshotOne — optimizeForSpeed: <https://screenshotone.com/blog/optimize-for-speed-when-rendering-screenshots-in-puppeteer-and-chrome-devtools-protocol/>
  Notes that fast encoding restricts compression and can materially improve screenshot latency.

## Layout, style, and paint retention

- Taffy benchmarks: <https://github.com/DioxusLabs/taffy>
  Layout timings across node counts/depths.
- Taffy `compute_cached_layout`: <https://docs.rs/taffy/latest/taffy/fn.compute_cached_layout.html>
  Per-node layout cache keyed by inputs.
- Waxy performance notes: <https://joshkarpel.github.io/waxy/performance>
  Reusing one `TaffyTree` and re-setting styles costs ~2% of rebuilding a 39-node tree; changing a
  leaf context costs ~40% of a rebuild. Third-party but concrete and reproducible.
- Taffy issue #917: <https://github.com/DioxusLabs/taffy/issues/917>
  Documents that small changes can invalidate caches up to the root; sets expectations for
  incremental layout.
- Taffy changelog: <https://github.com/DioxusLabs/taffy/blob/main/CHANGELOG.md>
  Cache-key correctness changes and their performance cost.
- Firefox rendering overview: <https://firefox-source-docs.mozilla.org/gfx/RenderingOverview.html>
  Layer tree, dirty rectangles, incremental display-list rebuild.
- Mozilla retained display lists: <https://mozillagfx.wordpress.com/2018/01/09/retained-display-lists/>
  Why rebuilding a full display list per paint is expensive.
- Blink CSS style invalidation: <https://chromium.googlesource.com/chromium/src/+/main/third_party/blink/renderer/core/css/style-invalidation.md>
  Invalidation sets and subtree-scoped style recalc.
- Chromium rendering critical path: <https://www.chromium.org/developers/the-rendering-critical-path>
  Display-list recording and raster scheduling.
- WebRender invalidation explainer: <https://hacks.mozilla.org/2017/10/the-whole-web-at-maximum-fps-how-webrender-gets-rid-of-jank>
  Rectangle invalidation and display lists.

## CDP, screencast, and concurrency

- CDP Page domain: <https://chromedevtools.github.io/devtools-protocol/tot/Page/>
  `Page.startScreencast` parameters (`format`, `quality`, `everyNthFrame`, `maxFramesInFlight`,
  `sendLastFrame`); `Page.captureScreenshot` `optimizeForSpeed`.
- CDP changelog: <https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/changelog.md>
  Historical parameter definitions.
- Chromium issue 40934921: <https://issues.chromium.org/issues/40934921>
  Screencast CPU grows with animation; acking too fast is called out as the wrong backpressure.
- Puppeteer screenshot optimization notes: <https://screenshotneo.com/blog/optimize-puppeteer-screenshot-speed>
  `optimizeForSpeed` defaults to false and is a tradeoff, not a universal speedup.
- Chrome multi-process architecture: <https://www.chromium.org/developers/design-documents/multi-process-architecture>
  Renderer process per tab/site; motivation for process-level parallelism.
- Chromium site isolation: <https://www.chromium.org/developers/design-documents/site-isolation>
  SiteInstance/process boundaries and cross-site frames.
- USENIX Security 2019 — Site Isolation: <https://www.usenix.org/system/files/sec19-reis.pdf>
  Measured process counts and memory overhead of per-site renderer processes.
- Google Research — Isolating Web Programs: <https://research.google.com/pubs/archive/34924.pdf>
  Multi-process browser startup/render parallelism, including the cost of process creation.

## HTML parsing (for the “considered and rejected” section)

- html5ever: <https://github.com/servo/html5ever>
  Full browser-grade HTML5 parser with hooks needed for a real DOM.
- lol-html: <https://github.com/cloudflare/lol-html>
  Streaming rewriter; explicitly no full DOM.
- Cloudflare HTML parsing history: <https://blog.cloudflare.com/html-parsing-2>
  Streaming parser throughput and selector-matching architecture.
- Rust HTML parser benchmark: <https://github.com/y21/rust-html-parser-benchmark>
  Illustrative html5ever vs lol_html throughput (not a drop-in DOM comparison).

## JSON (only if profiling shows CDP JSON is hot)

- serde-rs/json-benchmark: <https://github.com/serde-rs/json-benchmark>
  serde_json vs simd-json throughput.
- simd-json performance discussion: <https://github.com/simd-lite/simd-json/issues/370>
  Values API vs serde-compatible API; results depend on document shape.
- Rust JSON library benchmark: <https://www.pistack.xyz/posts/2026-10-03-rust-json-libraries-serde-json-simd-json-sonic-rs>
  Directional comparison; note that small objects may not benefit.
