# 08 — Layout, text, paint and capture

> **Purpose.** Bound the rendering half of the engine: what layout and text shaping cost, why full-frame repaint is the wrong default, and how far the rasterizer and encoder can be pushed on this hardware.

---

## 1. The rendering pipeline and its costs

```
computed style → box tree → layout (Taffy) → fragments
      → text shaping (rustybuzz/swash) → display list
      → raster (tiny-skia) → pixmap → encode (PNG/JPEG) → bytes
```

For a 10k-node page at 1280×720:

| Stage | Current estimate | Floor | Bound by |
|---|---|---|---|
| Style recalc | 10–40 ms | 2–8 ms | selector matching, inheritance |
| Box tree build | 2–8 ms | 1–2 ms | allocation |
| Layout | 10–50 ms | 3–10 ms | text measurement, flex/grid |
| Text shaping | 5–30 ms | 2–10 ms | glyph count, font fallback |
| Display list | 1–5 ms | 0.5–1 ms | command count |
| Raster | 2–6 ms | 0.3–1 ms | pixels, blend mode |
| PNG encode | 20–60 ms | 3–8 ms | deflate, filters |
| **Total** | **50–200 ms** | **12–40 ms** | |

The two dominant terms are layout/text and encode. Paint itself is smaller than most people assume for a single frame; it becomes dominant for animation and screencast.

---

## 2. Layout

Taffy implements flexbox and grid with a per-node cache keyed by available space and style. Two facts from its own guidance and third-party measurements:

- Reusing one `TaffyTree` and re-setting styles costs **~2%** of rebuilding a 39-node tree (Waxy measurement).
- Changing a leaf context invalidates caches up to the root; a small change can cost **~40%** of a rebuild.

Obscura currently constructs a new `TaffyTree` and `TextEngine` per layout pass. That throws away the cache and re-allocates the font system. Retaining both across passes is the single largest layout lever.

Expected: **2–5×** on animation/mutation layout, **10–30%** on first layout (from avoiding font system setup).

Caveats:

- Cache invalidation must be correct for style, font, image and viewport changes.
- Taffy's cache is not a full incremental engine; dirty propagation must be explicit.
- Pixel parity is the gate.

---

## 3. Text

Text is the most expensive part of layout for content-heavy pages:

| Operation | Cost |
|---|---|
| Font load/parse | 1–20 ms per face |
| Shaping (HarfBuzz-class) | ~0.2–2 µs per glyph, more with complex scripts |
| Glyph raster (swash) | ~0.5–5 µs per glyph at small sizes |
| Fallback lookup | 1–10 µs per missing glyph |
| Line breaking | ~0.1–1 µs per break opportunity |

A page with 5,000 visible glyphs therefore spends **1–10 ms shaping** and **2–25 ms rasterizing** unless glyphs are cached in an atlas. The atlas is mandatory:

- Cache rasterized glyphs by (font id, glyph id, size, subpixel offset).
- Bound the atlas (e.g. 4–16 MB) and evict least-recently-used.
- Reuse the atlas across frames and pages in the same worker.

Font loading is also a hidden cost: a page with 6 web fonts can spend 10–50 ms parsing them. Subsetting (only the glyphs used) is what browsers do for PDF; for screenshots it is optional but effective.

---

## 4. Paint: full-frame versus retained

The current painter allocates and fills a full viewport pixmap per frame:

```
1280 × 720 × 4 B = 3,686,400 B
```

At 37.5 GB/s, one write pass is **98 µs**; a realistic paint with blending, clipping and text is 2–6 ms. At 60 fps that is 12–36% of a core, which is why screencast is expensive.

Published production results:

- Firefox's **retained display lists** cut median full-pipeline paint time by **>33%** (4.5 ms → 3 ms) by rebuilding only changed parts and merging into the old list.
- Chromium's display-item/paint-chunk architecture invalidates only affected chunks and rasters tiles on demand.
- WebRender's rectangle invalidation and layerization exist for the same reason.

The design for Obscura:

1. **Retain the display list** across frames.
2. On mutation, compute a **dirty rectangle** (union of changed element bounds, expanded for shadows/blurs).
3. Rebuild only the display-list items intersecting the dirty region; merge into the retained list.
4. Raster only dirty tiles; composite the rest from the previous frame.
5. Fall back to full repaint for unsupported effects (filters, 3D transforms, video).

Expected: **2–5×** on animation/screencast CPU, proportional to the changed area. For a cursor blink or a text update, the win is >10×.

---

## 5. Rasterizer choice

tiny-skia is a solid CPU rasterizer but not the fastest available in Rust. Measured comparisons:

| Renderer | Relative performance | Notes |
|---|---|---|
| Blend2D | fastest in most benchmarks | C++, not Rust |
| Vello CPU (sparse strips) | **2.2–6.1× tiny-skia**, 1.7–5× agg-rust | Rust, SIMD, multithreaded |
| tiny-skia | baseline | current |
| Cairo / Skia | comparable to tiny-skia on many scenes | mature |
| Vello GPU (compute) | ~10× CPU throughput claimed | needs Vulkan/D3D12/Metal; transfer costs |

Vello CPU's multithreading scales **4.1× on 8 threads** for large geometry. On a 6-core laptop, expect **3–4×** for large paths and less for small ones.

The catch: Vello CPU uses more memory (up to 153 MiB vs 66 MiB for tiny-skia on 4K strokes) and pulls in more crates. For a browser that renders many small pages, the crossover point matters; for screenshots of large pages, it wins clearly.

**Recommendation:** benchmark Vello CPU on the screenshot corpus before switching. Keep tiny-skia as a fallback behind a feature flag. Do not switch on microbenchmarks alone.

GPU rasterization is attractive but has three costs on this laptop:

1. **Transfer**: a 3.7 MB framebuffer readback over PCIe is ~0.2–1 ms, plus driver overhead.
2. **Driver latency**: small workloads are dominated by submission overhead.
3. **Power**: the discrete GPU wakes the whole package; on battery, CPU rendering can be more efficient.

Use the GPU for large, repeated frames (video, complex animation), not for a single 1280×720 screenshot.

---

## 6. Encoding

Screenshot encoding is often the single largest line item after layout:

| Format | 1280×720 encode | Bytes | Notes |
|---|---|---|---|
| PNG (default, slow) | 20–60 ms | 50–500 KB | `optimize_for_speed: false` |
| PNG (fast) | 3–10 ms | 100–800 KB | `CompressionType::Fast`, `NoFilter` |
| JPEG q80 | 2–6 ms | 60–200 KB | lossy, no alpha |
| WebP | 5–15 ms | 40–150 KB | good trade-off |
| AVIF | 20–100 ms | 30–100 KB | too slow for screencast |

The existing CDP screenshot path already has a fast PNG option; the screencast path encodes with `optimize_for_speed: false`. Fixing that alone is a **3–6×** reduction in per-frame encode time.

Additional levers:

- Reuse the pixmap and the encoder state instead of allocating per frame.
- Encode only the dirty rectangle for screencast frames (with a full-frame keyframe periodically).
- Use `zlib-ng`/`libdeflate` if the PNG crate does not already.
- For CDP, base64 adds 33% bytes; encode once, not per consumer.

---

## 7. PDF

PDF output is a different trade-off: vector text and shapes produce small, crisp files but require font embedding and subsetting; raster pages are simple but large. For a headless browser, vector PDF is usually correct and can be **5–20×** smaller than a rasterized page at print DPI. The cost is font subsetting (a few ms per face) and PDF object assembly. This is a quality win more than a speed win.

---

## 8. The rendering ceiling

| Lever | Expected gain | Effort | Risk |
|---|---|---|---|
| Retain Taffy tree + TextEngine | 2–5× layout on mutations | M | Medium |
| Retained display list + damage rects | 2–5× paint on small changes | L | High |
| Fast PNG/JPEG path | 3–6× encode | S | Low |
| Glyph atlas | 2–10× text raster | M | Low |
| Vello CPU rasterizer | 2–6× raster | M | Medium |
| GPU raster for large frames | 3–10× raster | L | High |
| Dirty-rect screencast | 2–10× per frame | M | Medium |

Stacked realistic result for a screenshot pipeline: **2–4×** end-to-end. For animation/screencast: **3–8×**, because every stage benefits from not doing full-frame work.

A 4× rendering improvement is therefore one of the most credible parts of the whole program, provided the parity harness proves the output did not change.

---

## 9. Correctness gates

- Pixel parity at 1× and 2× DPR on the fixture corpus; bounded diff for intentional encode changes.
- Layout parity for flex/grid/absolute/fixed/sticky, writing modes, and zoom.
- Text parity for shaping, fallback, ligatures, bidi and emoji.
- Scroll and fixed/sticky behaviour after damage-rect repaint.
- Screencast frame ordering, acks and keyframes.
- PDF text extraction and font embedding.

A faster renderer that shifts one pixel is a regression, not an optimization.
