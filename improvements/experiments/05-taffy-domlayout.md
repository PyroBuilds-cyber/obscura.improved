# Experiment 05 — Taffy Retention and Dense Layout Maps

## Hypothesis

Reusing the Taffy tree and the `TextEngine` across layout passes, and replacing hot `NodeId` hash
maps with a dense/hybrid map, reduces layout time on animation, resize, and mutation workloads
without changing pixels.

## Current behavior

- A new `TaffyTree` is created per layout: `dom.rs:5375`.
- A new `TextEngine` is created per layout: `dom.rs:5378–5379`; it owns FontSystem, SwashCache, and
  shape templates (`inline.rs:941–947`, `1350–1407`).
- `DomLayout` stores per-node data in several `HashMap<NodeId, T>` fields (`dom.rs:319–370`).
- `PreparedRender` is retained, so ordinary repeated screenshots at the same viewport do not
  re-layout. The cost appears when a mutation/animation/viewport change triggers a new layout pass.

## Part A — Retained Taffy tree

### Prototype

1. Add a page/session-owned layout state holding:
   - the `TaffyTree`;
   - a stable map `NodeId -> taffy::NodeId`;
   - generated-box IDs;
   - a layout generation/dirty marker.
2. On a new pass:
   - if the DOM generation is unchanged and only animation time changed, reuse the tree;
   - otherwise update styles/children for existing nodes and add/remove changed nodes;
   - fall back to a full rebuild when the change cannot be represented safely.
3. Reuse Taffy's cache semantics:
   - `set_style` with an equal style is a no-op;
   - `set_node_context` only when the measured content actually changes (it dirties ancestors).

### Evidence

Taffy's cache lives in the tree; rebuilding discards it. Waxy's measurements: re-setting every style
on a 39-node tree costs ~2% of rebuilding; changing one leaf context costs ~40% of a rebuild
([Waxy](https://joshkarpel.github.io/waxy/performance)). Taffy's `compute_cached_layout` documents
the per-node cache ([docs](https://docs.rs/taffy/latest/taffy/fn.compute_cached_layout.html)).
Small changes can still dirty to the root, so measure the actual dirty set
([taffy#917](https://github.com/DioxusLabs/taffy/issues/917)).

### Correctness risks

- The layout builder creates anonymous boxes, word leaves, generated content, and reparented
  positioned nodes. The retained tree must track all of them, not just DOM elements.
- Font/image/viewport/media/animation changes must invalidate the right nodes.
- A stale Taffy style can silently produce wrong geometry. Keep a full-rebuild oracle in tests and
  compare rects/pixels.

## Part B — Retained `TextEngine`

Move the engine out of `DomLayout` into a longer-lived render state, or make it shared/pooled.
Clear layout-specific `items`/`ifc_items` each pass, but keep:

- `shape_templates`;
- `swash` glyph cache;
- variable-font cache;
- font database / loaded families.

Invalidate shaped templates when fonts/`@font-face`/font properties change. Keep the engine
thread-confined (it is not `Send`/`Sync`).

**Expected:** medium–high on text-heavy pages that re-layout; low on one-shot static pages.

## Part C — Dense `NodeId` maps

`NodeId` is `u32` with `index()` (`tree.rs:8–23`). Prototype `NodeMap<T>`:

- dense `Vec<Option<T>>` for `rects` and `styles`;
- sparse `HashMap` for transforms/clips/text runs/custom properties;
- a small enum/wrapper so call sites do not care.

Measure time **and** RSS. `LayoutStyle` is large; consider boxing or a compact style arena if a dense
vector is too fat. Preserve any paint-order behavior that relies on map iteration (prefer tree order).

## Protocol

- Fixtures: `animation`, `framework-app` with 100 mutations, `static-large` resize loop,
  `screenshot-dpr`.
- Metrics: layout time p50/p95, total frame time, paint time, RSS.
- Run 10 interleaved A/B; keep a full-rebuild oracle.
- Pixel diff at 1× and 2× DPR for every fixture.

## Acceptance

- ≥15% layout-time improvement on the mutation/animation corpus, or a clear memory win for dense
  maps.
- Pixel parity within the agreed tolerance; no stale geometry.
- Full-rebuild fallback works and is tested.
- No increase in peak RSS beyond the agreed budget.

## Risks

- Incremental layout is a correctness project, not just a cache. Budget for invalidation tests.
- The existing layout code has many post-passes; retention must include their state or rerun them.
- `TextEngine` caches can retain large glyph atlases; bound them if pages are long-lived.

## Expected

Taffy retention: high when the dirty region is small; DomLayout maps: medium; TextEngine: medium on
re-layout-heavy pages. None of these is guaranteed by the external numbers.
