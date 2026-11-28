# 09 — Build and Toolchain

**Verdict:** the release profile is tuned for size, not speed, and the release workflow ships that
profile. `opt-level=3`, PGO, and a portable `target-cpu` experiment are broad, low-risk levers.
BOLT and a global allocator are optional follow-ups.

---

## Code map / current state

| What | Where |
|------|-------|
| `release` inherits default opt-level 3, `panic="unwind"` | `Cargo.toml:60–66` |
| `release-dist`: `opt-level="s"`, fat LTO, CGU 1, strip | `Cargo.toml:69–74` |
| Release workflow builds `--profile release-dist` | `.github/workflows/release.yml:90–137` |
| Default V8 flags | `crates/obscura-cli/src/main.rs:364–365` |
| `serve` glibc tuning | `crates/obscura-cdp/src/server.rs:808–839` |
| Tiny-skia SIMD/target-cpu guidance | external: <https://docs.rs/crate/tiny-skia/latest> |
| fast_image_resize SIMD | external: <https://docs.rs/fast_image_resize/latest/fast_image_resize> |

`panic="unwind"` is not accidental: the op boundary uses `catch_unwind` so a malformed selector or
inconsistent tree degrades to a null result instead of unwinding into V8 and aborting the process.
**Do not switch to `panic="abort"`.**

---

## 1. `opt-level = "s"` is a size decision

`release-dist` uses `opt-level = "s"`, fat LTO, one codegen unit, and strips symbols. This produces a
small binary but can reduce inlining and vectorization. The Rust Performance Book notes that
`opt-level = "s"` may reduce runtime speed
([Rust Performance Book](https://nnethercote.github.io/perf-book/build-configuration.html)).

Experiment:

- A/B `release-dist` as-is vs `opt-level = 3` with the same fat LTO/CGU 1/strip.
- Measure corpus wall time, CPU, and binary size.
- If `3` wins, make `release-dist` speed-oriented and add a separate `release-small` if size
  matters for distribution.

**Expected:** 0–10% CPU; page/workload dependent.
**Effort:** S.
**Risk:** low; binary size grows.

---

## 2. PGO is the highest-confidence compiler win

Profile-guided optimization uses a training run to guide inlining, branch layout, and code
placement. Reports:

- rustc's own PGO/BOLT pipeline: up to ~15% from PGO, plus BOLT
  ([rustc guide](https://rustc-dev-guide.rust-lang.org/building/optimized-build.html));
- oxc/tsrs: 7–14% CPU reduction and 13–14% fewer instructions with PGO + fat LTO
  ([PGO notes](https://github.com/oxc-project/tsrs/blob/main/notes/perf-pgo.md));
- the Rust Performance Book: 10%+ is common
  ([link](https://nnethercote.github.io/perf-book/build-configuration.html)).

### Training corpus

Use the same matrix as [methodology.md](../methodology.md), not one page:

- static small/large;
- classic-script heavy;
- module-heavy;
- framework app;
- image-heavy;
- animation/screencast;
- a 50-page crawl (in-process worker path).

Run the instrumented binary over the corpus, merge profiles, rebuild. Keep the training data and
script in the repo (or CI artifact) so the build is reproducible. Do not train on a single
synthetic page and expect real-site gains.

### CI cost

PGO adds an instrumented build + training + final build. For a large Rust workspace this can be
significant. Build PGO only for release tags/nightlies, not every PR; use a normal `release` build
for development.

**Expected:** 5–15% CPU across the corpus; best on branchy parser/layout code.
**Effort:** M.
**Risk:** low–medium (reproducibility, build time, profile drift).
**Confidence:** high.

---

## 3. BOLT is a smaller Linux-only add-on

BOLT is a post-link optimizer that reorders code for instruction-cache locality. oxc measured
2–4% wall-time improvement on top of PGO; rustc reports 2–5% cycles
([oxc](https://github.com/oxc-project/tsrs/blob/main/notes/perf-build-level.md),
[Kobzol](https://kobzol.github.io/rust/cargo/2023/07/28/rust-cargo-pgo.html)).

Constraints:

- Linux-only in practice; do not block macOS/Windows releases on it.
- Requires the LLVM BOLT toolchain and a representative profile.
- Binary size/layout changes; keep a non-BOLT fallback.

**Expected:** 2–4% on Linux x86-64.
**Effort:** M–L.
**Risk:** medium (toolchain/reproducibility).
**Confidence:** medium.

---

## 4. `target-cpu` and SIMD

Tiny-skia uses SIMD but has no dynamic CPU detection; building with AVX2 (`target-cpu=haswell` or
`x86-64-v3`) can improve x86 rendering, at the cost of portability
([tiny-skia docs](https://docs.rs/crate/tiny-skia/latest)). `fast_image_resize` selects SIMD at
runtime and is already used in CDP.

Options:

1. Keep a baseline binary for maximum compatibility.
2. Ship an additional `x86-64-v3` build for modern Linux servers.
3. Use runtime dispatch inside the renderer where the library supports it (tiny-skia does not).

Do not make the default binary require AVX2 unless the supported platform matrix says so. A crash
on an older CPU is a much worse outcome than a 10% raster win.

**Expected:** raster-heavy workloads only; tiny-skia's own x86 gap to Skia is 20–100%, so AVX2 may
close part of that.
**Effort:** S–M.
**Risk:** medium (portability).
**Confidence:** medium.

---

## 5. Allocator

No global allocator was found. `serve` tunes glibc; other modes do not. A global mimalloc/jemalloc
experiment can reduce allocator contention and fragmentation, especially with multiple isolates and
threads. One comparable Rust workload saw mimalloc v3 beat glibc/jemalloc by 3–14%
([oxc build-level notes](https://github.com/oxc-project/tsrs/blob/main/notes/perf-build-level.md)).
That is not a guarantee for Obscura.

Measure:

- crawl throughput and p95;
- peak RSS after N pages;
- long-running `serve` RSS;
- allocator-related crashes/leaks.

Re-evaluate `mallopt` if the allocator changes; glibc-specific tuning may be irrelevant.

**Expected:** 3–14% in some workloads; could be neutral.
**Effort:** S–M.
**Risk:** low–medium.
**Confidence:** medium.

---

## 6. LTO / codegen units / strip

Fat LTO and `codegen-units=1` are already enabled in `release-dist`; keep them for the speed build.
`strip="symbols"` only affects distribution size, not runtime. Do not trade LTO away for build time
in the release profile; use a separate `release-fast` for iteration.

---

## 7. Build matrix proposal

| Profile | Use | Settings |
|---------|-----|----------|
| `dev` | local | default |
| `release` | tests/benchmarks | opt-level 3, thin/fat LTO as today |
| `release-dist` | shipped | opt-level 3 (proposed), fat LTO, CGU 1, strip |
| `release-dist-pgo` | Linux release | `release-dist` + PGO |
| `release-dist-pgo-bolt` | optional Linux | PGO + BOLT |
| `release-small` | size-sensitive | `opt-level="s"` (current `release-dist`) |
| `release-v3` | modern x86 servers | `target-cpu=x86-64-v3`, documented |

Keep `panic="unwind"` in every profile used by the browser.

---

## Bottom line

Start with `opt-level=3` and PGO; both are broad and well-supported. Add BOLT and `target-cpu`
variants only after the baseline is stable. Treat the allocator as an experiment, not a default.
