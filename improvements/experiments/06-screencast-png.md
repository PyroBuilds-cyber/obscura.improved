# Experiment 06 — Screencast and PNG Fast Path

## Hypothesis

Most screencast CPU is in full-viewport raster + slow PNG encode + base64. Using the fast encoder,
reusing the pixmap, and repainting only damaged regions improves FPS/CPU without changing the
protocol.

## Current behavior

- `paint_prepared_with_surface_color` allocates a new `Pixmap` and fills it every call
  (`paint.rs:3783–3786`); the scrolled variant does the same (`:3872–3875`).
- `encode_screencast_frame` hardcodes `optimize_for_speed: false`
  (`cdp/domains/page.rs:690–703`), so PNG uses the slow/default compression path even though the
  encoder supports `CompressionType::Fast` + `NoFilter` (`:361–366`).
- The frame is base64-encoded into a new `String` (`page.rs:771`).
- Screencast resize already uses `fast_image_resize` (`page.rs:664–684`).

## Part A — Fast encode

Add an internal policy (not a CDP parameter) for screencast frames:

- PNG: `CompressionType::Fast`, `FilterType::NoFilter`.
- JPEG: choose a quality appropriate for the client; measure bytes/quality.
- Keep the client-requested format; do not silently change PNG to JPEG.

Measure:

- encode time per frame (instrument around `encode_screenshot`);
- frame bytes;
- delivered FPS;
- CPU per frame;
- visual diff against the lossless baseline.

The `png` crate's fast mode is tuned for PNG and can be much faster than generic encoders
([png docs](https://docs.rs/png/latest/png/enum.Compression.html)); Chromium has a fast/slow PNG
split for `optimizeForSpeed`
([commit](https://github.com/chromium/chromium/commit/c67febd82ae3e18ac8db1397f4ccfa87b0da2ffc)).
Note that `Page.startScreencast` itself does not expose `optimizeForSpeed`; this is an internal
choice.

## Part B — Pixmap reuse

Refactor the paint path to accept a scratch surface or return a borrowed/reusable buffer:

- keep a per-page/per-session `Pixmap`;
- clear only the damage region, or double-buffer;
- avoid `Pixmap::new` + full `fill` for every frame.

This is an API change; preserve the existing public functions as wrappers so callers do not all
change at once. Measure allocation count and CPU, not just wall time.

## Part C — Damage rectangles (prototype)

Start conservative:

- compute a union of changed element border boxes plus ink overflow (shadows, outlines, filters,
  text);
- if the union is small relative to the viewport, repaint only that region;
- fall back to full repaint for unsupported effects, transforms, or overlapping layers.

Browsers use dirty rectangles and retained display lists for exactly this reason
([Firefox rendering](https://firefox-source-docs.mozilla.org/gfx/RenderingOverview.html),
[Mozilla retained display lists](https://mozillagfx.wordpress.com/2018/01/09/retained-display-lists/)).
This is a longer-term project; do not block Part A/B on it.

## Part D — Resize

Replace `image::imageops::resize` in the capture path (`paint.rs:4075`, `:8557`) with
`fast_image_resize`, matching the existing screencast resize. Preserve filter/alpha behavior and
benchmark tiny images separately (setup overhead).

## Protocol

- Fixture: a 10 s animation with a small moving element on a static background, at 1280×720 and
  2560×1440.
- Variants: control; fast PNG; fast JPEG; fast PNG + pixmap reuse; + damage.
- Measure: frames delivered, CPU per frame, encode time, bytes/frame, peak RSS.
- Pixel diff for a static frame and a mid-animation frame; for lossy JPEG, document the tolerance.

## Acceptance

- ≥30% lower CPU per frame or ≥30% higher delivered FPS on the animation fixture, with acceptable
  bytes/quality.
- No protocol regression: format honored, acks/backpressure unchanged, frame ordering preserved.
- Pixmap reuse does not leak/alias frames that are still in flight.
- Damage path falls back safely and passes pixel parity.

## Risks

- Reusing a pixmap while a previous frame is being encoded/sent can corrupt frames. Copy or
  double-buffer at the boundary.
- Fast PNG can increase bytes; screencast bandwidth may matter more than CPU. Measure both.
- Damage rectangles can miss ink overflow; fail closed to full repaint.
- Base64 is protocol-required; optimize allocation, not the encoding itself.

## Expected

Fast encode + pixmap reuse: large, low-risk. Damage rectangles: large long-term, high complexity.
Resize: medium on DPR-heavy captures.
