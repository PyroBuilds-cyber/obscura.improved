# 06 — Raster, Screenshots, and Screencast

**Verdict:** every paint allocates and clears a full-viewport `Pixmap`, and every screencast frame
is encoded with the **slow** PNG path even though a fast path already exists for screenshots. This
is the clearest rendering win, especially for animation/screencast workloads.

---

## Code map

| What | Where |
|------|-------|
| New pixmap + full fill (normal paint) | `crates/obscura-render/src/paint.rs:3783–3786` |
| New pixmap + full fill (scrolled paint) | `paint.rs:3872–3875` |
| Capture path pixmap | `paint.rs:4018–4022` |
| Device-scale Lanczos3 resize | `paint.rs:4075–4082` |
| Raster image Triangle resize | `paint.rs:8557` |
| Fast PNG encoder (screenshot) | `crates/obscura-cdp/src/domains/page.rs:361–366` |
| Screencast hardcodes `optimize_for_speed: false` | `crates/obscura-cdp/src/domains/page.rs:690–703` |
| Screencast resize uses `fast_image_resize` | `page.rs:664–684` |
| Screencast raster + base64 | `page.rs:730–775` |
| `optimizeForSpeed` screenshot default false | `page.rs:273` |
| Screencast frame pump / backpressure | `crates/obscura-cdp/src/domains/page.rs` (`pump_screencast_frames`, `MAX_SCREENCAST_FRAMES_IN_FLIGHT`) |

---

## 1. Full-frame allocation and fill per paint

`paint_prepared_with_surface_color` does:

```rust
let mut pixmap = Pixmap::new(w, h)?;
pixmap.fill(surface_color);
```

and paints the entire display list into it. For a 1280×720 RGBA surface that is ~3.7 MB; at
2560×1440 it is ~14.7 MB. At 30 fps, allocating and clearing that repeatedly is significant memory
bandwidth, even before drawing. `tiny-skia` is CPU-only and its performance is sensitive to
overdraw and surface size
([tiny-skia README](https://github.com/linebender/tiny-skia)).

### Options

1. **Reuse a scratch pixmap.** Keep a per-page/session `Pixmap` and clear only the dirty region (or
   use a double buffer). The public paint functions currently return `Pixmap` by value, so this is
   an API refactor, but it does not change rendering semantics.
2. **Damage rectangles.** Track the union of changed element bounds (plus ink overflow for shadows,
   outlines, filters, and text) and repaint only that region. Browsers do exactly this: dirty
   rectangles, layer reuse, and incremental display-list rebuild are core rendering techniques
   ([Firefox rendering overview](https://firefox-source-docs.mozilla.org/gfx/RenderingOverview.html),
   [retained display lists](https://mozillagfx.wordpress.com/2018/01/09/retained-display-lists/),
   [Blink invalidation](https://chromium.googlesource.com/chromium/src/+/main/third_party/blink/renderer/core/css/style-invalidation.md)).
3. **Retained display list.** Record primitives once, then replay only affected ranges. This is the
   long-term architecture; damage rectangles are the pragmatic first step.

Damage tracking is conservative by necessity: a box shadow, outline, filter, transform, or
overlapping layer can extend beyond the border box. Start with full repaint for unsupported effects
and a pixel-diff test that fails closed.

---

## 2. Screencast uses the slow PNG path

`encode_screencast_frame` constructs `ScreenshotOptions` with `optimize_for_speed: false` and calls
the shared encoder. The shared encoder already supports:

```rust
CompressionType::Fast,
FilterType::NoFilter,
```

when `optimize_for_speed` is true (`cdp/domains/page.rs:361–366`). The screencast path never uses it.
That means every 30 Hz frame pays the default/slow PNG compression and filtering.

There is a nuance: the public CDP `Page.startScreencast` parameters do **not** include
`optimizeForSpeed` (that is a `Page.captureScreenshot` parameter; see the
[CDP Page docs](https://chromedevtools.github.io/devtools-protocol/tot/Page/)). So this is an
internal policy choice, not a protocol passthrough. The fast path can be used for screencast frames
without changing the CDP surface.

The `png` crate's `Compression::Fast` is explicitly tuned for PNG and significantly outperforms
libpng-class encoders at a decent ratio
([png docs](https://docs.rs/png/latest/png/enum.Compression.html)); the image crate exposes
`CompressionType::Fast` + `NoFilter`
([image source](https://docs.rs/image/latest/src/image/codecs/png.rs.html)). Fast encoding may
increase bytes; measure both CPU and bandwidth. For screencast, JPEG is often the better default
when the client can accept it, but that is a client-visible format choice.

### Base64 cost

`base64::engine::general_purpose::STANDARD.encode(encoded)` allocates a new `String` per frame
(`page.rs:771`). This is required by the CDP event shape, but it adds a copy. Use
`encode_slice` into a pre-sized `Vec<u8>`/`String` to avoid an intermediate, and reuse the buffer
where the event lifecycle allows. This is a smaller win than the encoder change.

---

## 3. Resizing uses the generic `image` path

`resize_screencast_frame` already uses `fast_image_resize` (`page.rs:664–684`), which is good. But
the capture path's device-scale fallback uses `image::imageops::resize(..., Lanczos3)`
(`paint.rs:4075–4082`), and raster-image scaling uses `FilterType::Triangle` (`paint.rs:8557`).
`fast_image_resize` benchmarks show large speedups over the `image` crate for the same filters,
including SIMD paths ([fast_image_resize benchmarks](https://docs.rs/fast_image_resize/latest/fast_image_resize)).
The workspace already depends on it for CDP; using it in render is a small, low-risk change.

Caveats:

- Preserve the exact filter/alpha policy to avoid pixel drift.
- `fast_image_resize` selects SIMD at runtime; verify on the target architectures.
- For tiny images the setup overhead can dominate; benchmark both.

---

## 4. Screencast pipeline: what is already good

- Frames are coalesced at 30 Hz, not one per DOM mutation.
- `maxFramesInFlight`/ack backpressure prevents unbounded frame production.
- Idle pages are suppressed by activity generation.
- The frame is resized with `fast_image_resize` when output dimensions differ.
- The CDP event is queued through normal transport, so ordering is preserved.

The remaining cost is **raster + encode + base64**, not scheduling. Chromium's own screencast has
high CPU under animation, and acking too fast is a known anti-pattern
([Chromium issue 40934921](https://issues.chromium.org/issues/40934921)); keep the existing
backpressure.

---

## 5. Tiny-skia and CPU features

`tiny-skia` is 20–100% slower than Skia on x86-64 and 100–300% slower on ARM, according to its own
README. It uses SIMD, but does **not** do dynamic CPU detection; enabling AVX2 via
`RUSTFLAGS="-C target-cpu=haswell"` (or a `x86-64-v3` target) can improve x86 performance
([tiny-skia docs](https://docs.rs/crate/tiny-skia/latest)). That is a build-profile decision with
portability consequences; see [09 — Build and toolchain](09-build-toolchain.md). Do not ship a
binary that crashes on older CPUs.

---

## Expected impact

| Change | Expected | Effort | Risk | Confidence |
|--------|----------|--------|------|------------|
| Fast PNG/JPEG for screencast | Large per-frame CPU/bytes reduction; more stable FPS | S | Low | High |
| Reuse pixmap / avoid full clear | Medium–large at high resolution/FPS | M | Low–Med | High |
| Damage rectangles | Large for small animations; scales with change area | XL | High | Medium |
| `fast_image_resize` in render | Medium on DPR/image-heavy captures | S | Low | High |
| Base64 buffer reuse | Small | S | Low | High |

**Experiment:** [06 — Screencast and PNG fast path](../experiments/06-screencast-png.md).

---

## Bottom line

Do the encoder and pixmap reuse first: they are small, measurable, and directly target the 30 Hz
path. Damage rectangles are the principled long-term fix, but require a display-list/dirty-region
design and a strong pixel-parity gate.
