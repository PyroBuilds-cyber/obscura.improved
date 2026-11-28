# 05 — Layout, Style, and Text

**Verdict:** retained styles and a retained prepared render already exist, but each **new layout
pass** builds a fresh `TaffyTree` and a fresh `TextEngine`, throwing away Taffy's layout cache and
the font/shaping/glyph caches. `DomLayout` also stores many per-node fields in hash maps even though
`NodeId` is a dense arena index. These are medium-to-high value, higher-risk changes.

---

## Code map

| What | Where |
|------|-------|
| New Taffy tree per layout | `crates/obscura-render/src/dom.rs:5375` |
| New text engine per layout | `crates/obscura-render/src/dom.rs:5378–5379` |
| `TextEngine` owns FontSystem + caches | `crates/obscura-render/src/inline.rs:941–947` |
| `TextEngine::new` builds FontSystem/SwashCache | `crates/obscura-render/src/inline.rs:1350–1407` |
| `DomLayout` per-node maps | `crates/obscura-render/src/dom.rs:319–370` |
| Dense `NodeId` with `index()`/`raw()` | `crates/obscura-dom/src/tree.rs:8–23` |
| Class matching splits the class attribute | `crates/obscura-dom/src/selector.rs:560–570` |
| Attribute lookup is a linear scan | `crates/obscura-dom/src/tree.rs:171–179` |
| Stylesheet cache (single exact entry) | `crates/obscura-render/src/css.rs:2580–2669` |

---

## 1. `TaffyTree` is rebuilt on every layout pass

`layout_dom_with_web_fonts...` constructs `taffy_tree: TaffyTree<usize> = crate::new_taffy_tree()`
at `dom.rs:5375`. Taffy's cache lives in the tree. A new tree means every node is laid out from
scratch, even when only one subtree changed.

Taffy's own guidance is that callers who lay out every frame should **reuse one tree** and update
it with `set_style`/`set_children`/`set_node_context`. In a 39-node dashboard-shaped tree, re-setting
every style and recomputing costs about **2% of building and computing a new tree**; changing one
leaf's context costs about **40% of building a new one**
([Waxy performance notes](https://joshkarpel.github.io/waxy/performance)). Taffy also exposes
`compute_cached_layout` keyed by layout inputs
([docs](https://docs.rs/taffy/latest/taffy/fn.compute_cached_layout.html)). These are not Obscura
measurements, but they show the size of the cache being discarded.

Taffy's invalidation is not magic: a small change can dirty ancestors up to the root, and deeply
nested/grid cases can be expensive ([taffy#917](https://github.com/DioxusLabs/taffy/issues/917)).
A retained tree still wins when the dirty region is small, which is the common animation/mutation
case.

### Why it is hard in Obscura

The layout code is not a thin Taffy wrapper. It builds anonymous boxes, text-word leaves, generated
content, reparents positioned nodes, repairs percentages, and runs several post-layout passes. The
tree's node IDs are internal and the mapping to `NodeId` is rebuilt (`id_map`, `words`, generated
boxes). A retained tree needs:

- stable Taffy IDs per DOM node and per generated box;
- correct child/style updates when the DOM mutates;
- invalidation when fonts, images, viewport, media type, or animations change;
- a clean fallback to a full rebuild when the incremental path cannot prove correctness.

Start with a conservative “reuse if the DOM generation is unchanged” path for repeated animation
samples, then extend to attribute/style mutations. Do not attempt incremental layout for arbitrary
DOM mutations on day one.

---

## 2. `TextEngine` is recreated on every layout

`TextEngine` owns the `FontSystem`, `SwashCache`, variable-font cache, shape templates, and inline
items (`inline.rs:941–947`). `TextEngine::new_with_web_fonts_and_emoji` builds a `FontSystem` and
fresh caches at `inline.rs:1350–1407`. The base font database is cached, but the per-engine caches
are not.

That means a re-layout discards:

- shaped-text templates (`shape_templates`);
- glyph raster cache (`swash`);
- variable-font instances;
- measured text runs.

For a page with a lot of text and repeated layout (animation, resize, incremental DOM updates),
this is exactly the cache you want to keep. `DomLayout` owns the engine today, so a new layout
drops it. Move the engine to a longer-lived render state (per page/runtime) and pass it into layout,
or make `DomLayout` reuse an `Arc`/pooled engine. Keep the font database and web-font cache
immutable/shared.

### Risks

- The engine's `items` and `ifc_items` are layout-specific; they must be cleared/rebuilt without
  clearing the glyph/shape caches.
- Web-font changes must invalidate shaped templates for affected families.
- The engine is not `Send`/`Sync`; keep the existing thread confinement.

---

## 3. `DomLayout` uses hash maps for dense node IDs

`NodeId` is a `u32` arena index (`tree.rs:8–23`). `DomLayout` stores:

- `rects: HashMap<NodeId, Rect>` (dense for elements);
- `styles: HashMap<NodeId, LayoutStyle>` (dense);
- `custom_properties` (often inherited/shared, sparse);
- `clip_rects`, `translates`, `transforms` (sparse);
- `text_runs` (sparse, text nodes only);
- `ifc_items`, `run_ifc_items`, `word_ifc_items` (sparse).

Every `get`/`insert` hashes a `u32` with SipHash and may allocate buckets. A dense `Vec<Option<T>>`
indexed by `NodeId::index()` is a better fit for the hot, mostly-dense fields. For sparse fields,
keep a map or use a hybrid `NodeMap<T>` that switches representation based on occupancy.

Do not convert everything blindly:

- `custom_properties` can share one `Rc` across a subtree; a dense map of `Rc` clones may cost more
  memory than it saves.
- `transforms`/`translates` are identity for most nodes; a sparse map avoids allocating a slot per
  node.
- A dense `Vec<Option<LayoutStyle>>` can be large (`LayoutStyle` is big); consider boxing or an
  index into a compact style arena.

Measure both time and RSS. This is a classic “faster but fatter” trade.

---

## 4. Selector matching repeats attribute work

`Matcher::has_class` fetches the `class` attribute and calls `split_whitespace()` for **every class
selector test** (`selector.rs:560–570`). `has_id` fetches `id` via a linear attribute scan
(`tree.rs:171`). On a page with many class rules and many elements, the same class string is split
thousands of times.

Options:

- cache the parsed class list per element (invalidate on `class` attribute mutation);
- cache `id`/`class` in the element data rather than scanning the attribute vector;
- use a small per-element bitset/hash of class names for common selectors;
- add a fast path for `#id` / `.class` / tag queries before the generic matcher.

The render stylesheet already builds a candidate index (`css.rs`), so the remaining cost is the
per-element match, not the rule scan. This is a good complement to the DOM bridge work.

---

## 5. Stylesheet cache is single-entry

`StylesheetCache` keeps exactly one compiled sheet keyed by sources + viewport bits + media type
(`css.rs:2580–2669`). That avoids cross-document growth, but:

- alternating viewport sizes (responsive screenshots) reparse;
- alternating media types (`screen`/`print`) reparse;
- if the cache is shared across pages, two pages thrash.

If it is per-runtime, the practical impact is smaller. Measure hit/miss counters before adding an
LRU; a bounded 2–4 entry cache is a small change if the miss rate is material.

---

## 6. What is already good

- **Retained styles** and mutation-aware invalidation exist; do not replace them with a full recalc.
- **Retained `PreparedRender`** means an ordinary repeated screenshot at the same viewport does not
  re-layout.
- **Stylesheet candidate indexing** avoids matching every rule against every element.
- **Text shaping caches** exist within one engine; the issue is lifetime, not absence.
- **Bundled font DB** is cached statically; web-font DBs are cached.

---

## Expected impact

| Change | Expected | Effort | Risk | Confidence |
|--------|----------|--------|------|------------|
| Reuse `TaffyTree` for repeated/animation layouts | High when dirty region is small; could be 2–5× on layout pass | L | High | Medium |
| Retain `TextEngine` across layout passes | Medium–high on text-heavy re-layout | M–L | Medium | Medium |
| Dense `NodeMap` for hot fields | Medium (5–20% of layout) | M | Medium | Medium |
| Class/id caches | Medium on selector-heavy pages | S–M | Low–Med | High |
| Stylesheet LRU | Low–medium | S | Low | Low |

**Experiment:** [05 — Taffy retention and dense layout maps](../experiments/05-taffy-domlayout.md).

---

## Bottom line

The retained-render architecture is the right foundation. The next step is to retain the **layout
engine state** and the **text engine caches**, not just the resulting rectangles. Do it behind a
correctness-first fallback and measure pixel parity on the animation/mutation corpus.
