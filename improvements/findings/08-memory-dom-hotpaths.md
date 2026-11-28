# 08 — DOM Hot Paths, Memory, and Allocator

**Verdict:** the DOM arena is a good design, but attribute/selector operations repeatedly scan and
split strings, and the renderer stores dense per-node data in hash maps. Memory policy is also
uneven: only `serve` tunes glibc. These are medium-value, low-to-medium-risk changes once profiled.

---

## Code map

| What | Where |
|------|-------|
| Arena `Vec<Option<Node>>` | `crates/obscura-dom/src/tree.rs` (`nodes` in the inner tree) |
| Dense `NodeId(u32)` | `tree.rs:8–23` |
| `id_index: HashMap<String, NodeId>` | `tree.rs:359` |
| `get_element_by_id` fast path | `tree.rs:2074–2092` |
| `Node::get_attribute` linear scan | `tree.rs:171–179` |
| `Matcher::has_class` splits class each time | `crates/obscura-dom/src/selector.rs:560–570` |
| Selector parse cache, 256 entries, clear-all eviction | `selector.rs:640–675` |
| `DomLayout` per-node hash maps | `crates/obscura-render/src/dom.rs:319–370` |
| `serve` glibc tuning | `crates/obscura-cdp/src/server.rs:808–839` |
| Response body `Vec<u8>` | `obscura_net::Response` |

---

## 1. Attribute lookup is linear; class matching splits repeatedly

`get_attribute` iterates the element's attribute vector and compares qualified names. Most elements
have few attributes, so this is not automatically a problem. It becomes one when:

- a selector matcher calls `get_attribute("class")` for every class selector on every element;
- the matcher then calls `split_whitespace()` on the same class string for every test;
- framework code calls `getAttribute` in a loop through the JS bridge (see
  [02 — JS/DOM bridge](02-js-dom-bridge.md)).

`Matcher::has_class` is the clearest offender (`selector.rs:560–570`): the class list is re-parsed
for each match attempt. A per-element cached class list, invalidated on `class` mutation, removes
that repeated work. A cached `id`/`class` field in the element data also removes the linear scan for
the two most common selectors.

Do not add a hash map per element for all attributes; that would increase memory for the common
2–5 attribute case. Cache only the hot, mutation-tracked fields, or use a small inline vector.

---

## 2. Selector parse cache eviction is crude but bounded

`SELECTOR_CACHE` is a thread-local `HashMap<String, Arc<SelectorList>>` capped at 256; when full, it
clears the entire table (`selector.rs:640–675`). This is bounded and simple, but a page with >256
distinct selectors (large apps, generated selectors) can thrash: every new selector clears the
cache, forcing reparses of the common ones.

A small LRU (or a two-generation cache) is a low-risk improvement if profiling shows parse time.
The current comment explicitly says “a real LRU would be more memory-friendly”; that is the right
follow-up, not a rewrite.

---

## 3. Dense per-node fields in hash maps

`NodeId` is a dense `u32` index, but `DomLayout` uses `HashMap<NodeId, T>` for `rects`, `styles`,
`custom_properties`, `clip_rects`, `translates`, `transforms`, `text_runs`, and the inline maps
(`dom.rs:319–370`). Every lookup hashes and probes; every insert may allocate.

A hybrid `NodeMap<T>` is the right abstraction:

- **dense** `Vec<Option<T>>` for `rects`, `styles`, and other fields present on most elements;
- **sparse** `HashMap` for transforms, clips, text runs, and custom properties that are absent on
  most nodes;
- a threshold/occupancy switch if the representation should adapt.

Watch memory: `LayoutStyle` is large; a dense `Vec<Option<LayoutStyle>>` may be worse than a map.
Box large values or store indices into a compact arena.

See [05 — Layout, style, and text](05-render-layout-text.md) for the full discussion.

---

## 4. The arena itself is good

`Vec<Option<Node>>` with free-list/generation tracking is a solid arena: O(1) indexing, stable IDs,
and no per-node `Rc`/`RefCell`. `NodeId` exposes `index()` and `raw()`, so dense structures are
possible without changing the public identity model.

Do not replace the arena with `Rc<RefCell<Node>>` or an ECS as a “performance” change. The arena is
already the right shape. The gains are in the maps and string caches around it.

---

## 5. Memory policy is uneven

`serve` calls `mallopt(M_ARENA_MAX, 2)` and `mallopt(M_MMAP_THRESHOLD, 1 MiB)`, and uses
`malloc_trim` (`server.rs:808–839`). The `scrape` path and other CLI modes do not. The default
allocator is glibc unless a global allocator is installed elsewhere (none was found).

A global allocator experiment is worthwhile:

- mimalloc v3 beat glibc and jemalloc by 3–14% in one Rust workload
  ([oxc build-level notes](https://github.com/oxc-project/tsrs/blob/main/notes/perf-build-level.md));
- jemalloc/mimalloc can reduce fragmentation in multi-threaded, multi-isolate processes;
- the result is workload-specific; measure CPU and RSS on crawl and animation corpora.

Caveats:

- `serve`'s glibc tuning becomes irrelevant or harmful with a different allocator; re-evaluate it.
- A global allocator affects every crate; run the full test suite and a long-running soak.
- Memory budgets per worker/isolate matter more than the allocator choice at high concurrency.

---

## 6. Response bodies and caches

`Response.body` is a `Vec<u8>` and the resource cache stores bodies for reuse. The cache has a
leader/follower coalescing path and a key that includes credentials/mode/headers. Verify:

- total bytes retained per page and across pages;
- eviction policy under a large image/script workload;
- whether the JS fetch path makes avoidable UTF-8/base64 copies (`ops.rs:1148–1155`).

A `Bytes`/`Arc<[u8]>` representation can reduce copies, but it is an API-wide change. Profile first.

---

## 7. Other micro-hotspots worth checking

- `Node::set_attribute` also scans the attribute vector; a cache would help writes as well.
- `id_index` uses the default SipHash `HashMap`; a faster hasher could help pages with many IDs, but
  it is a small win and a dependency/consistency choice. Measure before adding.
- `DomLayout` `HashMap` iteration order is nondeterministic; any dense-map refactor must preserve
  paint order where iteration is used for rendering. Most paint order comes from the tree, not the
  maps, but verify.
- `form_id_cache`/mutation invalidation paths are correctness-sensitive; do not “optimize” them
  without tests.

---

## Expected impact

| Change | Expected | Effort | Risk | Confidence |
|--------|----------|--------|------|------------|
| Cache `id`/class per element | Medium on selector-heavy pages | S–M | Low–Med | High |
| LRU selector parse cache | Low–medium | S | Low | Medium |
| Dense `NodeMap` for hot layout fields | Medium | M | Medium | Medium |
| Global allocator | 3–14% in comparable workloads; workload-specific | S–M | Low | Medium |
| `Bytes` response bodies | Medium for large assets | M–L | Medium | Low |

**Experiment:** [08 — DOM bridge and selector caches](../experiments/08-dom-bridge-selectors.md),
[05 — Taffy and dense layout maps](../experiments/05-taffy-domlayout.md).

---

## Bottom line

The DOM arena and ID model are already good. The next wins are **cached class/id membership**,
**less per-node hashing in layout**, and a **measured allocator experiment** — not a rewrite of the
tree.
