# 06 — HTML, CSS and the DOM: parsing, matching and representation

> **Purpose.** Bound the cost of turning bytes into a queryable tree and a styled document, and identify the representation changes that make everything downstream cheaper.

---

## 1. The parsing pipeline

```
bytes → decode → tokenize → tree construct → DOM
                                 ↓
                         stylesheets → parse → CSSOM
                                 ↓
                         selector matching → computed style
```

Each arrow is a place where a copy, an allocation or a branch can be removed.

### 1.1 Decoding

HTML arrives as bytes with an encoding from BOM, `Content-Type`, `<meta charset>`, or sniffing. UTF-8 is the common case; Windows-1252 and Shift-JIS still appear. Decoding costs:

| Encoding | Cost | Notes |
|---|---|---|
| UTF-8 (valid) | ~10–20 GB/s with `simdutf8` | validate, no copy if borrowing |
| UTF-8 (invalid) | fallback + replacement | rare |
| Latin-1/Windows-1252 | ~1–4 GB/s | table lookup, can be SIMD |
| Multi-byte legacy | 100–500 MB/s | rare, expensive |

Borrowing the source buffer for ASCII runs avoids a full copy. A 1 MB decode at 10 GB/s is 100 µs; at 500 MB/s it is 2 ms.

### 1.2 Tokenizing

The HTML5 tokenizer is a state machine with ~80 states. Naive implementations branch per byte. Fast implementations:

- Classify bytes with a 256-entry table or SIMD shuffle.
- Scan runs of ordinary text with `memchr`-style search for `<`, `&`, `\0`.
- Specialize tag-name and attribute-name scanning with length-delimited comparisons.
- Avoid creating a `String` for every token; emit spans into the source buffer.

Measured parser throughput:

| Parser | Throughput | Notes |
|---|---|---|
| html5ever | ~50–80 MB/s | full spec, Rust |
| lexbor | ~235 MB/s on 2012 hardware, faster now | full spec, C, production-tested on 200M+ pages |
| lol-html | ~400–600 MB/s | streaming rewriter, no DOM |
| SIMD scanner (research) | up to 20 GB/s classification | not a full parser |

The 20× SIMD result is for **scanning**, not tree construction. A realistic full-parser target is **150–400 MB/s**, i.e. 2.5–5× over html5ever.

### 1.3 Tree construction

Tree construction is where the spec's complexity lives: insertion modes, foster parenting, adoption agency, implied end tags, foreign content. It is inherently branchy, but the data structure can still be fast:

- Arena of nodes, `u32` indices, no `Rc<RefCell<...>>`.
- Children in a contiguous `SmallVec`.
- Attributes in a side array sorted by interned name id.
- Text as spans into the source buffer when possible.
- No per-node `HashMap`.

Cost: roughly **4–8× the document bytes** for a full DOM (a 10 MB document allocates 40–80 MB). An arena with interning can bring that to **2–4×**.

---

## 2. DOM representation

A conventional node:

```
struct Node {
    parent: Option<NodeId>,       // 8 B with Option<u32> niche
    first_child: Option<NodeId>,  // 4 B
    next_sibling: Option<NodeId>, // 4 B
    kind: NodeKind,               // enum, 8–16 B
    name: String,                 // 24 B + heap
    attrs: Vec<(String, String)>, // 24 B + heap
    ...
}
```

That is ~100 B plus heap for names and attributes, typically **200–400 B/node**. For 10k nodes: 2–4 MB, plus duplicated strings.

A packed alternative:

```
struct Node {
    parent: u32,
    first_child: u32,
    next_sibling: u32,
    name_id: u16,        // interned
    flags: u16,
    attr_start: u32,     // into a shared attribute array
    attr_len: u16,
    text: Span,          // (u32 start, u32 len) into source or text arena
}
```

32 bytes per node, with attributes and text in side arrays. 10k nodes = 320 KB plus side data. That is a **5–10×** reduction and a much denser traversal.

The trade-off is complexity: mutation, reparenting and shadow DOM must maintain the side arrays. The existing tree already has cycle guards and a descendants length cap; those invariants must survive any representation change.

---

## 3. Selector matching

Browsers match selectors **right-to-left**: the rightmost simple selector (the "key selector") is looked up first, then ancestors are checked. The key insight is that most rules do not match most elements, so fast rejection dominates.

Proven techniques:

| Technique | What it does | Source |
|---|---|---|
| Key-selector rule map | Buckets rules by id, class or tag of the rightmost selector | Blink/Stylo |
| One-hash Bloom filter over ancestors | Rejects rules requiring an ancestor that cannot exist | Blink `SelectorFilter` |
| Style-sharing cache | Reuses computed style for identical (element, rules) pairs | Stylo |
| Invalidation sets | On mutation, marks only elements that could match | Blink |
| Dynamic restyle flags | Handles `:has()` anchor relationships | Blink |

Measured pathologies:

- A `:has()` rule keyed on a common class caused **7–10 ms** style recalcs on an unrelated mutation in a large app (Chromium issue 558051879).
- Selector matching can be **quadratic** for descendant selectors that require long ancestor walks (`div body div`), because each element walks O(n) ancestors.
- `:nth-of-type` and complex pseudo-classes are significantly slower than class/id selectors in microbenchmarks.

Obscura's known inefficiency: `class` is split on every selector match. Interning class tokens per element removes that.

Expected gains:

- 2–5× on style matching for class-heavy pages.
- 1.5–3× on mutation-heavy pages with proper invalidation sets.
- 3–8% end-to-end on typical pages, more on CSS-heavy ones.

---

## 4. CSS parsing and the cascade

CSS is simpler to parse than HTML but has its own costs:

| Stage | Cost | Lever |
|---|---|---|
| Tokenize | ~100–300 MB/s | SIMD whitespace/ident scanning |
| Parse rules | ~50–150 MB/s | `cssparser`/`lightningcss` |
| Selector compile | ~1–5 µs/rule | cache compiled selectors |
| Cascade sort | O(r log r) per element | pre-sort by origin/specificity |
| Computed style | ~1–10 µs/node | inheritance + sharing |

For 10k nodes and 5k rules, naive matching is 50 M selector tests; with a key-selector map and Bloom filter it is ~1–5 M. That is the difference between 50 ms and 5 ms.

Modern CSS features that stress the engine:

- `@layer` requires cascade-layer ordering.
- Container queries require layout-time evaluation.
- `:has()` requires relational invalidation.
- Custom properties require variable resolution and inheritance.
- `@scope` requires scope boundaries.

Each is a correctness requirement before it is a performance one. Do not optimize them away.

---

## 5. The DOM API bridge

Obscura's JS shim calls into Rust through `op_dom`, which today takes three `String`s per call: a command, an argument and a value. That means:

- 3 allocations per call.
- UTF-8 validation and copying.
- A string `match` dispatch (branchy, not inlineable).
- No type information at the boundary.

A typed bridge:

```
op_get_attribute(nid: u32, name_id: u32) -> Option<u32>
op_set_attribute(nid: u32, name_id: u32, value_id: u32)
op_first_child(nid: u32) -> u32
op_query_selector(nid: u32, selector_id: u32) -> u32
```

removes the strings and the dispatch. The JS side can intern names once and pass ids.

Expected: **3–5×** faster DOM ops, **3–10%** end-to-end on framework pages. The bridge is also where most panics can escape into V8, so keep the `catch_unwind` discipline.

---

## 6. Extraction without a DOM

Many scrape calls do not need a DOM at all:

| Output | Minimum work |
|---|---|
| `--dump text` | tokenize, skip tags, decode entities |
| `--dump links` | scan `href`/`src` attributes |
| `--dump markdown` | lightweight tree or streaming rewriter |
| `--dump html` | passthrough (no parse) |
| `--dump original` | passthrough |
| selector query | full DOM + selector engine |
| screenshot | full DOM + style + layout + paint |

A streaming extractor at 400–600 MB/s (lol-html class) is **5–10×** faster than building a DOM at 50–80 MB/s and then walking it. For text/links/markdown, this is the single largest parse-side win available, and it preserves correctness for the common case.

The design rule: **parse intent first, build the smallest structure that satisfies it.** This is the same principle as lazy rendering, applied to the DOM.

---

## 7. Ceilings and levers

| Lever | Gain | Effort | Risk |
|---|---|---|---|
| Streaming extraction for text/links/markdown | 5–10× on those paths | M | Medium (spec edge cases) |
| lexbor-class parser | 2–5× parse time | L | Medium (FFI or rewrite) |
| SIMD tokenizer kernels | 2–10× scanning | L | Medium |
| Arena + interning + packed nodes | 2–4× memory, 1.5–2× traversal | L | High (mutation correctness) |
| Key-selector map + Bloom filter | 2–5× style matching | M | Low |
| Class-token interning | 1.5–3× selector match | S | Low |
| Typed DOM ops | 3–5× bridge | M | Medium (API churn) |
| Invalidation sets | 1.5–3× mutation-heavy | L | High (correctness) |

The parse/style/DOM layer is where Obscura has the most headroom relative to its own code and the least relative to the physical floor: 1 MB must be read (28 µs), but a full DOM is inherently allocation-heavy. A 3–4× improvement on this layer is realistic; 10× requires not building the DOM at all.

---

## 8. Correctness gates specific to this layer

- HTML5 tree-construction conformance on the standard corpus; report subtest pass %, not whole-file.
- Entity decoding, including named entities without semicolons.
- Foster parenting and adoption-agency cases.
- Shadow DOM slot assignment and `:host`/`::slotted`.
- Selector specificity, `:has()`, `:nth-child(of ...)`, `@layer`, `@scope`.
- DOM mutation invariants: no cycles, `before()`/`after()`/`replaceWith()`/`replaceChild()` on connected elements.
- Text extraction parity with the DOM-based path on a fixture corpus.

A faster parser that changes the tree is not an optimization; it is a bug.
