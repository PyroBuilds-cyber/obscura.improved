# 9. Rendering, Layout and Paint

Primary sources: `crates/obscura-render/src/{css,style,dom,inline,paint,lib,border}.rs` (81,350 lines total). Feature-gated behind `render`/`paint`.

This is the largest crate and the largest source of controllable CPU and memory per captured page.

---

## 9.1 Scope

The renderer implements a CPU-only subset of CSS and HTML rendering:

- stylesheet parsing, selector matching, cascade, inheritance, custom properties;
- UA styles, inline styles, author styles, shadow-scope styles;
- Taffy-based block/flex/grid layout (vendored);
- text measurement/shaping/line breaking (vendored Cosmic Text);
- backgrounds, borders, shadows, gradients, transforms, clipping, overflow, sticky/fixed;
- images (raster, SVG), `object-fit`/`object-position`, `content:url(...)`;
- generated content, counters, quotes;
- CSS animations and WAAPI sampling;
- `position: fixed` and `sticky` handling;
- scroll containers and hit testing;
- screenshot rasterization and PDF page generation.

It does not implement GPU compositing, filters at full fidelity, 3D transforms, or every CSS property. `style_supported`/`CSS.supports` reflect the implemented subset.

---

## 9.2 Pipeline overview

```mermaid
flowchart LR
    DOM[DomTree] --> SS[Stylesheet sources]
    SS --> PARSE[CSS parse + index]
    PARSE --> CAS[Cascade / computed styles]
    CAS --> LT[Layout tree]
    LT --> TAF[Taffy layout]
    TAF --> TXT[Text shaping]
    TXT --> GEO[Geometry / scroll tree]
    GEO --> PREP[PreparedRender]
    PREP --> PAINT[Display list + TinySkia raster]
    PAINT --> PNG[PNG / JPEG / PDF]
```

Entry points:

| Function | Purpose |
|----------|---------|
| `prepare_dom` / `prepare_dom_with_dynamic_fonts*` | Build a `PreparedRender` |
| `prepare_dom_with_retained_styles*` | Incremental re-layout from a previous `PreparedRender` |
| `layout_dom` / `layout_dom_with_images` / `layout_dom_with_resources` | Layout only (JS geometry) |
| `paint_prepared*` | Rasterize a prepared layout at a scroll offset |
| `screenshot_png*` | Prepare + paint + PNG encode |
| `paint_dom*` | Convenience one-shot paint |
| `render_pdf` (browser/pdf.rs) | Multi-page PDF |

The two-phase split (`prepare` then `paint`) is deliberate: CDP can query computed style/geometry without rasterizing, and screenshots can repaint at different scroll offsets or animation times without re-laying out.

---

## 9.3 Stylesheet parsing and caching

`css.rs`:

- `Stylesheet::parse_for_viewport_and_media(tree, sources, viewport, media_type)` gathers:
  - UA styles,
  - author `<style>` and linked sheets from native DOM state,
  - inline `style` attributes,
  - shadow-scope sheets.
- Parses rules, selectors, declarations, at-rules (`@media`, `@supports`, `@container`, `@font-face`, `@keyframes`, `@page`, `@import` already materialized by the page).
- Builds indexes: id, class, attribute, local-name, universal buckets; selector keys allow skipping non-matching rules.
- `StylesheetCache` caches the parsed sheet keyed by ordered stylesheet/media/viewport sources.
  - `MAX_STYLESHEET_CACHE_SOURCE_BYTES = 8 MiB`
  - `MAX_STYLESHEET_CACHE_RULES = 100,000`

### Cascade

`layout_dom_once` performs:

1. compute a style for every rendered node (or reuse retained styles);
2. match rules via selector indexes;
3. apply specificity/order/importance, inheritance, custom properties, `var()`, `calc()`, `clamp()`, `min()/max()`;
4. resolve relative units against the viewport/root font size;
5. handle `@media`/`@supports`/`@container` conditions;
6. produce `LayoutStyle` per node.

`LayoutStyle` is a large struct with box, typography, background, border, transform, animation and content fields. Memory per styled node is non-trivial; a 10k-node page with computed styles is megabytes.

### Invalidation and retained styles

`css.rs` builds an `InvalidationMap` with dependency buckets. `dom.rs` uses it to decide whether a mutation can reuse previous computed styles:

- attribute mutations (`class`, `id`, `style`, selector-key attrs);
- tree/text mutations;
- resource-only mutations (image/font loaded) can reuse everything;
- animation damage samples only affected subtrees, falling back to full cascade when dirty coverage ≥ 50%;
- shadow sheets currently disable retained reuse for non-resource damage (conservative correctness).

`prepare_dom_with_retained_styles` validates mutations against the cached sheet's dependency map and falls back to a full cascade when unsound. This is the main mechanism that makes repeated screenshots/animation frames affordable.

### Container queries

`layout_dom_once` may need multiple passes when `@container` rules depend on geometry:

- initial cascade + layout;
- sample container sizes;
- re-cascade affected scopes;
- repeat until geometry/signature stable or `CONTAINER_LAYOUT_SAFETY_LIMIT = 512` passes;
- terminate early for no containers/no matching rules/style-only queries.

`OBSCURA_RENDER_TIMING` prints parse, cascade, pass count, termination reason and retained reuse counts. This is the primary profiling switch for layout.

---

## 9.4 Images and fonts before layout

`prepare_dom_with_dynamic_fonts_and_stylesheet_cache_internal`:

1. **Collect image intrinsics up front** (`collect_image_intrinsics`). A CSS-sized `<img>` without width/height attributes would otherwise be 0×0 and never paint. Fetching bytes before layout seeds the same cache paint uses, so each URL is fetched once.
2. **Collect web fonts** (`collect_web_fonts`) from `@font-face` and dynamic fonts. Font bytes are loaded into the shaping database.
3. **SVG fonts** are built only if the document has inline SVG text; ordinary icons don't clone the page font database.
4. **CSS `content:url(...)`** is only known after cascade. If present, a second layout is performed with the content image's intrinsics. This is deliberately rare and instrumented (`content_image_layout_retries` in tests).
5. `derived_layout_state` computes content size, viewport-fixed/sticky nodes and the scroll tree.

### Resource caches

`RenderResourceCache`:

- image bytes + decoded metadata;
- HTML image request state (`HtmlImageRequests`, max 16,384);
- content-image intrinsics;
- font cache: 8 entries / 64 MiB (`WEB_FONT_CACHE_ENTRIES`, `WEB_FONT_CACHE_BYTES`);
- raster paint cache: 8 MiB / 64 entries / 2 MiB per entry;
- sync-miss tracking so the page transport can preload resources that would otherwise block V8.

`get_or_load`/`get_or_load_image` are synchronous for the standalone renderer; with a page transport, resources are seeded asynchronously and the renderer reads cached outcomes. `stop_resource`/`abandon_render_resources` cancel work when a document goes away.

---

## 9.5 Layout

`dom.rs` builds a `LayoutNode` tree from the DOM:

- `LayoutNode` is a flat-ish tree with Taffy style, children, text runs and node ids;
- display types map to Taffy (`block`, `flex`, `grid`, `table`, `inline`, `none`);
- box model, min/max sizes, aspect ratio, position offsets, overflow, scroll containers;
- replaced elements use intrinsic sizes;
- table layout, flex/grid alignment, absolute/fixed positioning;
- writing modes and direction are handled to the implemented extent;
- `LayoutNode` children include pseudo-elements and anonymous boxes.

`layout(root, viewport)` / `layout_dom_with_resources` calls Taffy and returns `NodeRect` or `DomLayout` containing:

- per-node `LayoutStyle` (computed values),
- geometry (`Rect`),
- content size,
- scroll tree,
- sticky/fixed sets,
- derived state used by paint and CSSOM.

### Text

`inline.rs`:

- shapes text runs with Cosmic Text and font databases;
- handles font fallback, emoji, weight/style/stretch, letter/word spacing, line height;
- line breaking, `text-align`, `white-space`, ellipsis;
- inline boxes, baselines, decorations, bidi to the supported extent;
- text measurement is cached by (text, font, size, spacing) in shaping templates (limits: 64 templates, 256 chars).

Text is a major CPU cost on content-heavy pages. The shaping template cache is the main existing mitigation.

### Geometry queries

`PreparedRender` exposes:

- `computed_style`, `computed_non_geometric_style`, custom properties, pseudo content;
- `viewport_rect`, `client_size`, `border_size`, `document_rect`;
- `element_scroll_metrics`, `clamp_scroll`, `resolve_scroll_state`;
- `hit_test`, `check_visibility`, `pointer_events_none`;
- caret rect/position;
- `selected_image`, image geometry predicates.

These back `getBoundingClientRect`, `getComputedStyle`, `elementFromPoint`, scroll APIs and CDP DOM/Input.

---

## 9.6 Paint

`paint.rs` (`paint_laid_dom_scrolled` / `paint_prepared*`):

1. Create a `Pixmap` of the capture size, fill surface color.
2. Walk the layout tree in paint order:
   - backgrounds (color, gradient, image, repeat/size/position);
   - borders (including radii, collapsed tables);
   - box shadows (outer/inner);
   - replaced content (images, SVG, canvas surfaces);
   - text glyphs with decorations;
   - outlines, clipping, transforms, opacity;
   - fixed/sticky offsets;
   - scroll offsets and overflow clips.
3. Apply clip paths/masks to the supported extent.
4. Return RGBA pixels.

TinySkia is the rasterizer. Images are decoded via the `image` crate (AVIF/WebP/PNG/JPEG/GIF as enabled); SVG via `resvg`/`usvg`; fonts via `ab_glyph`/Cosmic Text/swash.

### Scroll and fixed/sticky

`ResolvedScrollState` separates root scroll from element scroll containers. `ScrollPaintState` computes translations and overflow clips per node. Paint can be called repeatedly at different scroll offsets without re-layout, as long as layout is unchanged.

### Canvas

`CanvasSurface` wraps RGBA pixels produced by the JS Canvas 2D implementation. `paint_prepared_*_and_canvas_surfaces` substitutes those surfaces when painting canvas elements. The JS side tracks damage (`op_canvas_paint_damage`) to avoid repainting unchanged canvases.

### Animation

`AnimationTimelineState` tracks:

- CSS animations (name, timing, play state, iteration, delay, direction, fill);
- WAAPI animations (`op_waapi_create/control`);
- start candidates and materialization;
- per-node local overrides and effect impact.

`prepare_dom*_at_animation_time` samples at a document time. `can_reuse_geometry_for_animation_sample` avoids re-layout for transform/opacity-only animations; other properties force a restyle/layout. Screenshot APIs can sample a specific time (`OBSCURA_SHOT_ANIMATION_TIME_MS`) and report whether CSS animations are active.

---

## 9.7 Screenshots

`Page::screenshot` / `screenshot_at_animation_time` / `screenshot_region*`:

1. Ensure resources (images/fonts) are loaded or seeded.
2. Prepare a `PreparedRender` at viewport/scroll/animation sample.
3. Paint the requested region.
4. Encode PNG (or JPEG for CDP when requested).

Capture limits:

| Limit | Value |
|-------|------:|
| Max dimension | 32,768 px |
| Max pixels | 16,777,216 |
| Max peak bytes | 128 MiB |
| Long PNG pixels | 33,554,432 |
| Long PNG dimension | 131,071 px |
| Raster cache | 8 MiB / 64 entries / 2 MiB each |

Full-page capture computes `content_size` from layout and may paint a taller pixmap. Very tall pages hit the long-PNG limits; CDP returns an error rather than OOM.

### Fast paths

- `screenshot_region_raster` captures a region without encoding when CDP asks for raw pixels.
- `screencast` uses a fast PNG path for small viewport frames; the CDP server ticks at 30 Hz.
- `prepared_content_size` can be queried without painting.
- `screenshot_prepared_with_retained_resources` reuses prepared layout/resources for repeated captures.

### Viewport and device scale

- Layout/CSSOM use CSS pixels.
- `device_scale_factor` controls raster scale only.
- `set_viewport`, `set_screen_size_override`, `apply_device_metrics_override` are separate so responsive JS sees the CSS viewport while the screen fingerprint stays independent.
- CLI `--screenshot` sets the viewport **before** navigation so responsive frameworks build for the capture size.

---

## 9.8 PDF

`crates/obscura-browser/src/pdf.rs` and `obscura-cdp/src/domains/pdf.rs`:

- paginate the prepared document into pages;
- raster each page at the requested paper size/scale;
- embed each page as a JPEG image object in the PDF (`RasterPdf`), so the current path has no selectable text layer;
- limits:
  - `MAX_PDF_PAGES = 250`
  - `MAX_PDF_PAGE_PIXELS = 16,777,216`
  - `MAX_PDF_TOTAL_RASTER_PIXELS = 67,108,864`
  - `MAX_PDF_OUTPUT_BYTES = 64 MiB`
  - `MAX_BASE64_PDF_BYTES = 64 MiB`
  - `MAX_PDF_DOCUMENT_PAGES = 1,000,000` (input guard)
- print media uses `CssMediaType::Print` and a print economy style snapshot to suppress expensive effects.

PDF is the most memory-intensive capture path: total raster pixels × 4 bytes plus output buffer plus base64 copy. A 64 MiB pixel budget is ~256 MiB before encoding.

---

## 9.9 `PreparedRender` and reuse

`PreparedRender` contains:

- viewport, animation sample, base URL;
- `DomLayout` (styles, geometry, custom properties, scroll tree);
- content size, fixed/sticky sets;
- selected images and SVG fonts;
- query seed for container-query reuse;
- active animation flags/impact.

It is designed to be retained across:

- multiple paints at different scroll offsets;
- animation frames with geometry reuse;
- CDP geometry queries;
- screenshots after small mutations (with retained styles).

Retaining it costs memory proportional to the styled tree. Dropping and rebuilding is often cheaper than keeping it for a one-shot CLI fetch. This is a key policy decision for the X4 work: **do not retain what will not be reused**.

---

## 9.10 Cost profile

| Phase | Complexity | Dominant allocations |
|-------|------------|----------------------|
| CSS parse | rules × selectors | rule/declaration vectors, selector ASTs, strings |
| Cascade | nodes × matching rules | `LayoutStyle` per node, custom property maps |
| Layout tree | nodes | `LayoutNode` + Taffy nodes + text runs |
| Taffy layout | nodes × passes | geometry cache |
| Text shaping | runs × fonts | glyph runs, shaping templates |
| Paint | visible nodes × ops | pixmap (W×H×4), glyph masks, image decodes |
| PNG encode | pixels | compression buffers |
| PDF | pages × pixels | page rasters + output |

### Typical magnitudes

- A 1280×720 screenshot pixmap is 3.7 MB RGBA; PNG output is typically 0.1–2 MB.
- A full-page 1280×10,000 capture is 51 MB RGBA (above the 16M-pixel cap; 1280×13,107 max ≈ 67 MB, within 128 MB peak).
- A moderate page (1,000 nodes) may use hundreds of KB for styles/layout; a heavy page (20k nodes) tens of MB.
- Font databases can be tens of MB; the 64 MiB font cache cap is real.

### Instrumentation

- `OBSCURA_RENDER_TIMING=1`: parse/cascade/pass timing to stderr.
- `OBSCURA_RENDER_EVIDENCE_DIR`: render evidence output.
- Allocation tests: `flat_tree_allocations.rs`, `layout_test.rs`, `text_decoration.rs`, `word_spacing_shaping.rs`.
- `paint_file` binary for standalone rendering.

---

## 9.11 Optimization notes

1. **Render only on demand.** `fetch --dump html` currently pays render warmups if built with `render`. Gate resource warmup and stylesheet fetching on an actual capture/geometry need.
2. **Stylesheet fetch/parse is paid during navigation.** For plain extraction, skip author CSS entirely.
3. **PreparedRender retention.** Keep it only across repeated paints; drop after a one-shot capture.
4. **Image intrinsics.** Pre-fetching all images before layout can be a large network cost. Lazy intrinsic loading with a re-layout fallback may be cheaper for below-the-fold images.
5. **Text shaping cache.** Expand/reuse shaping across snapshots; currently bounded at 64 templates.
6. **Paint caching.** The raster cache is small (8 MiB); repeated identical frames could reuse full pixmaps.
7. **PNG encoding.** `fast_image_resize` is used for downscaling; encoder settings/compression level affect CPU vs bytes. `--screenshot` could offer JPEG/WebP.
8. **PDF rasterization** is inherently heavy; consider vector text or per-page streaming to reduce peak memory.
9. **CSS selector indexing** is already bucketed; measure `debug_stats` before changing.
10. **Fixed 512 MiB stack** exists partly for recursive layout/serialization. Reducing stack usage (iterative traversals) would allow a much smaller reservation, improving virtual memory and thread scalability.

See [15-x4-optimization-levers.md](15-x4-optimization-levers.md) for expected impact and risks.
