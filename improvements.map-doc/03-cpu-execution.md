# 03 — CPU execution: instruction-level ceilings and the build that reaches them

> **Purpose.** Establish how much of Obscura's CPU time can be removed by code generation, SIMD, allocation strategy and data layout, and where those gains stop.

---

## 1. The execution budget

At 4.3 GHz with ~4 sustained IPC, one core retires ~17 G simple operations per second. A 5 ms page therefore has a budget of ~21.5 M retired instructions. If the page touches 1 MB of HTML and 10k DOM nodes, that is ~2,150 instructions per node — an enormous budget, which is why **instruction count is rarely the problem; stalls are**.

The four stall classes, in order of impact for browser code:

| Stall | Cost | Typical source in Obscura |
|---|---|---|
| Branch mispredict | 11–18 cycles | tokenizer state machines, selector matching, attribute parsing |
| L1/L2 miss | 4–18 cycles | pointer-chasing DOM, hash maps keyed by `NodeId` |
| L3/DRAM miss | 50–470 cycles | large trees, string arenas, image buffers |
| Dependency chain | latency × depth | linked lists, ref-counted pointers, serialized JSON |

Optimization is therefore about **predictability and locality**, not about shaving ALU ops.

---

## 2. Branch behaviour

Zen 4's branch predictor is strong on loops and stable patterns and weak on data-dependent switches. A byte-at-a-time HTML tokenizer is the worst case: each byte can change state, so the predictor sees a near-random sequence.

Measured consequences:

- A mispredict costs **13 cycles** in the common case on Zen 4.
- A tokenizer that mispredicts once per 16 bytes at 1 GB/s spends `(1/16) × 13 = 0.81` cycles per byte on recovery alone; at 4.3 GHz that is ~5.3 GB/s of pure recovery capacity, i.e. the branch cost is comparable to the useful work.
- SIMD classification replaces the branch with a 64-byte compare/shuffle and a mask, reducing the per-byte cost by an order of magnitude.

**Rules:**

1. Replace per-byte `match` with table lookup or SIMD class masks.
2. Keep hot enums `#[repr(u8)]` and branch on a small dense value.
3. Prefer `match` over chains of `if` for dense integer domains; LLVM emits a jump table.
4. Mark cold paths `#[cold]` and `#[inline(never)]`.
5. Use `likely`/`unlikely` hints only after measuring; LLVM's static heuristics are decent.

---

## 3. SIMD: what Zen 4 actually gives

| Feature | Relevance | Expected kernel speedup |
|---|---|---|
| AVX2 (256-bit) | baseline vector work | 4–8× over scalar |
| AVX-512F/BW/VL | 512-bit integer/byte | 8–16× over scalar, 1.5–2× over AVX2 |
| AVX-512 VBMI/VBMI2 | byte permutes, `vpermb`, compress | 2–4× on classification/compaction |
| VPOPCNTDQ | popcount, bitsets | 4–8× on bitset ops |
| GFNI | bit-matrix ops, some hashing | 2–5× on specific transforms |
| VAES/VPCLMULQDQ | AES-GCM, hashing | 3–10× on crypto/checksum |
| SHA-NI | SHA-1/256 | 5–10× |

Published anchors:

- SIMD HTML scanning (WebKit/Blink style) is reported at **up to 20×** conventional parsing in a 2025 study ([source](https://onlinelibrary.wiley.com/doi/full/10.1002/spe.3420)).
- AVX-512 on Zen 4 delivers **54–59% geomean** over AVX2 on heavy workloads, with no clock penalty on Phoenix mobile ([Phoronix](https://www.phoronix.com/review/amd-ryzen7040-avx512/8); [Agner](https://www.agner.org/forum/viewtopic.php?t=87)).
- `simdutf8` validates UTF-8 at multiple GB/s per core, versus hundreds of MB/s for scalar validation.
- `memchr` uses AVX2/AVX-512 and is several times faster than `str::find` for single-byte search.

**Where Obscura should use SIMD:**

1. HTML byte classification and tag/attribute scanning.
2. UTF-8 validation and Latin-1/Windows-1252 transcoding.
3. CSS identifier and whitespace scanning.
4. Selector key extraction (class/id/tag hashing).
5. JSON string scanning and number parsing on the CDP path.
6. Base64 encode/decode for screenshots.
7. PNG filters and deflate (zlib-ng/libdeflate already vectorized).
8. Raster blending and image resize (tiny-skia SIMD, fast_image_resize).
9. Hash maps' hashing (FxHash is already fast; SIMD hashing helps long keys only).

**Where SIMD does not help:** branchy tree walks, layout constraint solving, selector matching across ancestors, and any stage already DRAM-bound. Vectorizing a pointer chase is wasted effort.

---

## 4. Code generation: the build is a multiplier

### 4.1 Target CPU

Rust's default x86-64 target is SSE2 only. `-C target-cpu=znver4` enables AVX-512 and the Zen 4 scheduling model. This is the single highest-leverage build flag for byte kernels.

```toml
# .cargo/config.toml (local, not committed by default)
[target.x86_64-pc-windows-msvc]
rustflags = ["-C", "target-cpu=znver4"]
```

Portability caveat: the resulting binary requires AVX-512. Ship a baseline build and a `znver4` build, or use runtime dispatch (`is_x86_feature_detected!`) for the few hot kernels. Runtime dispatch keeps one binary and captures most of the win.

### 4.2 PGO

Profile-guided optimization typically yields **7–14% CPU reduction** and 10%+ runtime improvement on Rust workloads (oxc/tsrs measurements; Rust Performance Book). The workflow:

1. Build with `-Cprofile-generate`.
2. Run the corpus (local fixtures + a representative real-site set + CDP/Playwright traffic).
3. Merge profiles with `llvm-profdata`.
4. Rebuild with `-Cprofile-use` and `-Cllvm-args=-pgo-warn-missing-function`.

The training corpus matters more than the flag. Train on parse-heavy, style-heavy and paint-heavy pages, not one page.

### 4.3 BOLT

BOLT reorders code layout using sampled profiles, adding **2–4%** on top of PGO in published Rust results. It is Linux-first; on Windows the equivalent is limited. Treat it as optional.

### 4.4 LTO and codegen units

`lto = "fat"`, `codegen-units = 1`, `opt-level = 3` are the standard release settings. The existing `release-dist` profile uses `opt-level = "s"`, which trades speed for size; measured effect on throughput is workload-dependent but generally negative for hot loops. Use `release` for performance builds and `release-dist` only when binary size is the priority.

### 4.5 What must not change

- `panic = "unwind"` is required because `op_dom` uses `catch_unwind` to stop panics escaping into V8. Do not switch to `abort`.
- Do not strip symbols from profiling builds; keep a separate `.pdb`.

---

## 5. Allocation

Obscura allocates constantly: DOM nodes, strings, attributes, selector matches, JSON values, pixmaps. At 10–50 M allocations per second, allocator overhead is a real fraction of CPU.

Measured anchors:

- mimalloc/snmalloc cut cross-thread allocation time **1.5–3×** versus glibc; snmalloc is **1.3–1.4×** faster on task spawn and **1.9×** on 4 KB message batches.
- mimalloc is typically **2–14%** end-to-end in allocation-heavy Rust services.
- Long-running fragmentation over 24 h ranges from **1.6×** (jemalloc) to **3.5×** (glibc) RSS/actual; mimalloc sits in between.

**Recommendation:** use mimalloc as the global allocator on Windows (it is Microsoft-maintained and has first-class MSVC support), keep the existing glibc arena tuning only for Linux `serve`, and add per-worker RSS budgets. Measure before/after on the crawl and animation corpora; do not assume the win.

Beyond the allocator:

- **Arena the DOM.** One `bumpalo`-style arena per document, freed at navigation, removes millions of individual frees.
- **Intern strings.** Tag names, attribute names, class tokens and CSS property names repeat heavily. A global interner turns them into `u32` handles and makes comparisons integer compares.
- **SmallVec for children.** Most nodes have 0–4 children; a `SmallVec<[NodeId; 4]>` avoids a heap allocation per node.
- **SoA for hot fields.** Parent, first child, next sibling, flags and name-id packed into parallel arrays improve prefetch behaviour versus a 200-byte `Node` struct.
- **Dense maps.** `HashMap<NodeId, T>` where `NodeId` is a dense `u32` should be `Vec<T>` or `Vec<Option<T>>`. The existing `DomLayout` uses several hash maps; this is a known lever.

---

## 6. Data layout and cache behaviour

A 10k-node DOM at ~200 B/node is 2 MB, which fits in L2 (1 MB/core) only partially and in L3 (16 MB) comfortably. Layout therefore matters at the L3 level, not DRAM, for a single page. For 10 concurrent pages, 20 MB exceeds L3 and spills to DRAM at 37.5 GB/s.

Rules that follow:

1. **Traverse arrays, not pointers.** Store children contiguously; iterate by index.
2. **Pack flags into bitfields.** A 64-bit flags word replaces 8 booleans and their padding.
3. **Separate hot and cold data.** Style/layout fields used every pass belong in a dense array; rare fields (form state, custom properties) in a side table.
4. **Avoid `Box<dyn Trait>` in hot paths.** Dynamic dispatch costs a load + indirect branch, often mispredicted.
5. **Align hot buffers to 64 bytes.** Measured aligned bandwidth is ~317 GB/s versus 1.45× slower unaligned for vector streams.
6. **Prefetch explicitly** only for pointer-chasing walks where the next node is known; hardware prefetch already handles streams (worth up to 66× on predictable patterns).

---

## 7. Kernel-level case studies

### 7.1 HTML scanning

Current html5ever-class throughput is ~50–80 MB/s. lexbor reaches ~235 MB/s on 2012 hardware and lol-html ~400–600 MB/s streaming. A hand-written SIMD scanner can classify 10–20 GB/s while data is in cache. The gap is not the algorithm; it is per-byte branching and allocation.

Expected end-to-end parse gain from replacing html5ever with a lexbor-class parser plus arena DOM: **2–4×** on parse time, which is 10–20% of page time → **5–10% end-to-end**.

### 7.2 Selector matching

Blink's `SelectorFilter` is a one-hash counting Bloom filter over ancestor ids/tags/attributes, and Stylo splits rules by rightmost key selector. This rejects most rules before any ancestor walk. Obscura's selector path splits class strings on every match; caching id/class membership per element is a direct win.

Expected gain: **2–5×** on style matching for class-heavy pages, 3–8% end-to-end.

### 7.3 DOM bridge

`op_dom` currently takes three `String`s per call. Each call allocates, copies and parses a command name. A typed opcode path (`op_get_attribute(nid, name_id)`) removes the strings and the dispatch. The bridge is estimated at 5–15% of JS-heavy page time; a 3–5× improvement there is 3–10% end-to-end.

### 7.4 JSON/CDP

`serde_json` parses at ~200–500 MB/s; `simd-json` and `sonic-rs` reach 1–3 GB/s on suitable documents. CDP messages are small and latency-bound, so the win is modest except for screenshots and large DOM snapshots, where base64 and JSON dominate.

---

## 8. What the CPU ceiling actually is

| Lever | Realistic gain | Confidence | Bound by |
|---|---|---|---|
| `target-cpu=znver4` + runtime dispatch | 3–10% overall, 2× on byte kernels | High | portability |
| PGO | 7–14% CPU | High | training corpus |
| BOLT | 2–4% | Medium | platform |
| mimalloc | 2–10% CPU, lower RSS | Medium | workload |
| Arena/interner/dense maps | 10–25% on parse/style/layout | Medium | rewrite cost |
| SIMD scanners | 2–20× on specific kernels; 5–15% overall | High | Amdahl |
| Typed DOM ops | 3–10% on JS-heavy | Medium | API churn |
| Removing copies | 5–15% | Medium | ownership redesign |

Multiplying these as if independent is wrong. A realistic stacked result for CPU time on a mixed corpus is **1.8–2.8×**, with **3–4×** achievable on parse/style-heavy local pages. That is the CPU answer to the 4× question: possible on the right corpus, not universal.

---

## 9. Anti-patterns to avoid

- **Vectorizing pointer chases.** Measure the stall type first.
- **Adding threads to a DRAM-bound stage.** It lowers per-thread bandwidth and adds contention.
- **`opt-level = "s"` for hot code.** It inhibits inlining and vectorization.
- **Global locks around the allocator or DOM.** They convert parallel work into serial waits.
- **Micro-optimizing V8 startup further.** It is already ~2 ms; the remaining cost is script compile.
- **Chasing IPC without measuring stalls.** High IPC on a stalled workload means nothing.

The next chapter follows the data: memory hierarchy, footprint and the Windows APIs that control it.
