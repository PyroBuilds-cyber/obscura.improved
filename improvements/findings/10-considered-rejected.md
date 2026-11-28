# 10 — Considered and Rejected

A good performance dossier says what **not** to do. These ideas are plausible on the surface but are
poor fits for Obscura's architecture, risk profile, or evidence.

---

## 1. Replace html5ever with lol-html for “5–10× faster parsing”

**Rejected as a browser parser.**

`lol-html` is a streaming rewriter with no full DOM. It is excellent for edge rewriting/extraction
and can be several times faster than a DOM-building parser on one-pass workloads
([Cloudflare](https://blog.cloudflare.com/html-parsing-2),
[lol-html](https://github.com/cloudflare/lol-html)). But Obscura needs a queryable, mutable DOM with
browser-grade error recovery, `document.write`, shadow roots, forms, selectors, and layout.
Replacing html5ever would require building a DOM layer on top of a streaming parser, which is
essentially writing a browser parser.

**What to do instead:** if there is a text-extraction-only CLI path, consider a streaming fast path
there. Do not change the browser's DOM parser for a benchmark that does not need a DOM.

---

## 2. Replace tiny-skia with full Skia

**Rejected for now.**

Tiny-skia is 20–100% slower than Skia on x86-64 and 100–300% slower on ARM, by its own README
([tiny-skia](https://github.com/linebender/tiny-skia)). Full Skia is much faster but brings a large
C++ build, `clang`/GN, 4–8 GiB of build disk, and a 3–8 MiB binary before Obscura's own code. That
conflicts with the project's pure-Rust, portable build and release process.

**What to do instead:** improve the hot paths in the existing painter (fast encode, pixmap reuse,
damage rectangles, `fast_image_resize`), and optionally ship an AVX2 build. Revisit Skia only if
the product explicitly accepts the build/dependency cost.

---

## 3. GPU rendering

**Rejected for the current headless/server target.**

The renderer is CPU-only by design and runs on servers without a GPU. Adding a GPU backend is a new
architecture, not an optimization. It also complicates deterministic pixel output and CI. Do not
pursue unless the product requirements change.

---

## 4. `panic = "abort"`

**Rejected; correctness hazard.**

The op boundary uses `catch_unwind` to prevent a panic from unwinding into V8's FFI frame and
aborting the process. `panic="abort"` turns every catchable op panic into a hard crash
(`Cargo.toml:60–66` documents this). The small binary-size win is not worth losing the anti-panic
protocol.

---

## 5. Remove `catch_unwind` from `op_dom`

**Rejected; correctness hazard.**

The landing pad is explicitly there because a panic across the V8 FFI boundary calls `V8_Fatal` and
takes down the engine. Optimize around it; do not remove it.

---

## 6. HTTP/3 / QUIC by default

**Rejected for now.**

HTTP/3 can help lossy/mobile networks, but it adds a QUIC stack, TLS integration, and new failure
modes. The current HTTP/1.1 path is simpler and works. HTTP/2 is the cheaper experiment; HTTP/3 is
not justified without a measured network use case.

---

## 7. Full Chrome-style process-per-site by default

**Rejected as a default; consider selectively.**

Chrome's site isolation improves security and enables process-level parallelism, at the cost of more
processes and memory; measured process counts rose ~50% in one study
([USENIX](https://www.usenix.org/system/files/sec19-reis.pdf)). Obscura already has
multi-connection workers and a per-connection lock. A full process-per-target model is a large
architecture change; only do it for a measured single-connection multi-target workload. See
[07 — CDP and concurrency](07-cdp-concurrency.md).

---

## 8. `simd-json` everywhere

**Rejected as a blanket change.**

`simd-json` can be faster on large JSON documents but has mixed results on small objects and
requires mutable input; the serde-compatible API is not always faster
([serde-rs benchmark](https://github.com/serde-rs/json-benchmark),
[simd-json#370](https://github.com/simd-lite/simd-json/issues/370)). CDP and DOM ops mostly handle
small messages. Profile first; if large screencast/JSON payloads dominate, consider a targeted
change.

---

## 9. Cache entire rendered pages/screenshots by URL

**Rejected as a default.**

Caching a full page image or DOM by URL is a correctness and security minefield: cookies, auth,
personalization, viewport, DPR, fonts, animations, and time all affect output. It also hides
navigation work that clients expect. Cache **resources** and **compiled artifacts**, not whole pages,
unless the product defines a safe, explicit cache key.

---

## 10. Disable the JIT / run V8 in interpreter-only mode

**Rejected.**

It reduces memory/startup in some embedded cases but makes JS-heavy pages much slower. Obscura's
value is browser-grade execution; do not trade it away for a small RSS win.

---

## 11. Lower the classic code-cache threshold to every script

**Not rejected forever; low priority.**

Compiling a 2 KiB script is cheap; caching every tiny script increases cache churn and memory. The
current 4 KiB threshold is a reasonable default. Measure cache hit rate and compile time before
changing it.

---

## 12. Replace the DOM arena with `Rc<RefCell<Node>>` or an ECS

**Rejected.**

The `Vec<Option<Node>>` arena is already the right shape: O(1) indexing, stable IDs, no per-node
`Rc`. The performance work is in attribute/selector caches and dense layout maps, not the arena.

---

## 13. Use `--single-process` / one isolate for everything

**Rejected.**

It reduces process overhead but serializes pages, loses crash isolation, and makes memory/GC
interference worse. The worker pool gets the startup amortization without giving up isolation.

---

## Bottom line

The rejected list is mostly about **not confusing a different architecture with an optimization**.
Obscura's constraints — browser-grade DOM, pure-Rust portability, server CPU rendering, and
security boundaries — rule out several tempting shortcuts. The accepted work is narrower but
measurable.
