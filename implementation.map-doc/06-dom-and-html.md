# 6. DOM and HTML

Primary sources: `crates/obscura-dom/src/{tree,tree_sink,selector,serialize}.rs`; JS bindings in `crates/obscura-js/js/bootstrap.js`.

---

## 6.1 Parsing

`tree_sink.rs` implements html5ever's `TreeSink` over `DomTree`.

| Function | Purpose |
|----------|---------|
| `parse_html(html)` | Full document parse; enables declarative shadow roots |
| `parse_srcdoc(html, scripting_enabled)` | iframe `srcdoc`; scripting flag affects `<noscript>` etc. |
| `parse_fragment(html)` | Fragment parse (e.g. `innerHTML` with no context) |
| `parse_fragment_with_context(html, context_name)` | Context-sensitive fragment parsing (table rows, select options, etc.) |

The parser handles:

- quirks mode detection (`DomTree::set_quirks`), which makes class/id selectors ASCII-case-insensitive;
- `<template>` contents stored separately (`NodeData::Element.template_contents`);
- MathML annotation-xml integration points;
- parser-associated form owners (`set_parser_form_owner`);
- parser-started script tracking (`mark_parser_script_started`) used by `document.write` and dynamic script scheduling;
- incomplete-document markers for partial responses.

Depth is capped at 512 (`MAX_PARSER_DEPTH`). The parser is synchronous and allocates nodes/strings as it goes; there is no streaming parse into the live document for the main navigation (the body is fully received first).

### Cost characteristics

- Each element = a `Node` in a `Vec<Option<Node>>` slot + a `QualName` + a `Vec<Attribute>` + each attribute's `String`.
- Text = one `String` per text node; html5ever may split text around entities.
- The arena can have holes after removals; `free_list` reuses slots.
- The DOM is not compacted. Long-lived pages with heavy add/remove churn retain capacity.

This is the second-largest per-page memory consumer after V8.

---

## 6.2 Arena and node representation

```rust
pub struct Node {
    pub id: NodeId,
    pub connected: bool,          // shadow-including connectivity
    pub parent: Option<NodeId>,
    pub first_child: Option<NodeId>,
    pub last_child: Option<NodeId>,
    pub prev_sibling: Option<NodeId>,
    pub next_sibling: Option<NodeId>,
    pub data: NodeData,
}

pub enum NodeData {
    Document,
    Doctype { name, public_id, system_id },
    Element {
        name: QualName,
        attrs: Vec<Attribute>,
        template_contents: Option<NodeId>,
        mathml_annotation_xml_integration_point: bool,
    },
    Text { contents: String },
    Comment { contents: String },
    ProcessingInstruction { target, data },
}
```

`DomTree` is `RefCell<DomTreeInner>` plus caches:

```rust
nodes: Vec<Option<Node>>,
free_list: Vec<u32>,
document: NodeId,                 // always 0
id_index: HashMap<String, NodeId>,
form_controls: HashMap<NodeId, FormControlState>,
parser_form_owners: HashMap<NodeId, NodeId>,
external_stylesheets: HashMap<NodeId, ExternalStylesheet>,
shadow_roots: HashMap<NodeId, ShadowRoot>,
shadow_roots_by_host: HashMap<NodeId, NodeId>,
```

### NodeId and generations

`NodeId(u32)` indexes the arena. Because slots are reused, `NodeAllocationGenerations` records reused ids and a generation counter so stale handles (e.g. a removed node kept in a JS wrapper) can be detected. The generation map is allocated lazily (`Option<Box<...>>`) to avoid enlarging ordinary DOM storage.

### Why an arena

- O(1) parent/child/sibling traversal.
- Stable ids for JS wrappers, selectors, layout caches and CDP node ids.
- Cheap `clone_node`/`import_node_from` via subtree copies.
- No `Rc<RefCell<Node>>` per node and no reference cycles.

The trade-off is that all mutation goes through `borrow_inner()` and cannot be held across JS re-entry. Most methods borrow briefly; `with_node`/`with_node_mut` encapsulate this.

---

## 6.3 Tree mutation

Key methods:

| Method | Notes |
|--------|-------|
| `append_child`, `insert_before` | Maintain sibling links and `connected` flags |
| `detach`, `detach_for_reparent` | Unlink without dropping the subtree |
| `remove_child`, `remove` | Detach + possibly free |
| `inclusive_owned_subtrees` | Iteration helper |
| `clone_node` | Deep or shallow clone, including template contents and shadow roots |
| `import_node_from` | Cross-document adoption |
| `import_children_from` | Fragment adoption |

`set_subtree_connected` updates the shadow-including connectivity flag incrementally on insertion/removal, so `is_connected` is O(1) rather than walking ancestors on every hot path.

### Caches

- `id_index` maps id → node for `getElementById`; updated on id attribute changes.
- Form caches (`form_controls_cache`, `form_id_cache`) are generation-guarded via `AtomicU64`; `watch_form_cache_generation` lets JS wrappers invalidate.
- `external_stylesheet_generation` increments when CSSOM state changes so the renderer knows to re-cascade.
- `parser_depth_cache` caches whether parsing is in progress for script scheduling.

Caches are invalidation-sensitive. A missed invalidation can produce stale `form.elements`, CSSOM or selector results; an over-eager invalidation costs a full walk. This is why the render layer has an explicit invalidation map rather than re-cascading on every mutation.

---

## 6.4 Shadow DOM

Shadow roots are **arena nodes with their own child list**, but kept outside ordinary parent links:

- `shadow_roots: HashMap<NodeId, ShadowRoot>` (root → info)
- `shadow_roots_by_host: HashMap<NodeId, NodeId>` (host → root)
- `attach_shadow_root` validates host is an element, not already a host, and the root is a detached fragment.
- `tree_scope_root`, `containing_shadow_root`, `shadow_including_root` implement scope walking.
- `host_including_parent`, `is_host_including_inclusive_ancestor`, `would_create_host_including_cycle` guard reparenting.
- `assigned_slot`, `assigned_nodes`, `slot_rendered_children` implement slot assignment for rendering.
- `shadow_children`, `shadow_descendants` traverse the shadow tree.

Declarative shadow roots are enabled only for full-document parsing; fragment parsing (`innerHTML`) deliberately leaves `allow_declarative_shadow_roots = false`, matching the spec's restrictions.

**Rendering impact:** `slot` flattening happens in the layout tree builder, not by mutating the DOM. The renderer walks light/shadow trees and uses `slot_rendered_children` to decide what paints.

---

## 6.5 Forms

Live control state is separate from content attributes:

```rust
pub struct FormControlState {
    value: Option<String>,
    checked: Option<bool>,
    indeterminate: bool,
}
```

This separation is required because:

- typing changes `value` without changing the `value` attribute;
- checking a box changes `checked` property, not the `checked` attribute;
- serialization must emit the content attributes, while form submission uses live state.

`form_owner` resolves a control to its form, including parser-associated controls outside the form subtree (`parser_form_owners`). `form_controls`, `select_options`, `option_index` provide collection APIs. `form_control_value_matches` implements the "successful control" rules used by `FormData`/submission.

`invalidate_form_caches` bumps the generation; JS wrappers and CDP reads consult it.

---

## 6.6 Selectors

`selector.rs` integrates the Servo `selectors` crate.

- `ObscuraSelector` implements the `SelectorImpl` types.
- `parse_selector(str)` → `SelectorList`.
- `Matcher` implements matching against `DomElement`.
- `CompiledSelector` + `SelectorKey` cache parsed/matched selectors (cap 256).
- `querySelector`, `querySelectorAll`, `matches`, `closest` are exposed through JS and used internally for stylesheet discovery, assets, links, snapshots and accessibility.

Supported pseudo-classes include the common structural/UI set (`:hover`, `:focus`, `:nth-*`, `:not`, `:is`, `:where`, `:has`, etc. — see the `PseudoClass` enum), with scoping rules for shadow trees.

### Cost

- Parsing a selector is cached; matching is tree-order dependent.
- `querySelectorAll` allocates a `Vec<NodeId>`.
- Complex selectors with descendant combinators can be O(nodes × depth).
- Stylesheet matching is the dominant selector cost during rendering; the renderer builds invalidation maps and buckets rules to avoid rematching everything.

The selector cache is per parse call/context, not global; repeated `querySelector` with the same string still pays hash lookup + match. A page that queries in a loop is a CPU hotspot.

---

## 6.7 Serialization

`serialize.rs` implements HTML serialization:

- escapes text and attribute values correctly (`&`, `<`, `>`, quotes);
- handles void elements, raw-text elements (`script`, `style`), comments, doctypes, processing instructions;
- depth cap 256 (`MAX_SERIALIZE_DEPTH`) to prevent stack overflow on pathological trees;
- `outer_html`, `inner_html`, `text_content` variants.

Serialization is used by:

- CLI `--dump html`;
- CDP `DOM.getOuterHTML`, `DOM.getInnerHTML`, `Page.captureSnapshot` (MHTML);
- MCP `browser_extract`, `browser_markdown`;
- test assertions.

It allocates a new `String` proportional to subtree size. For a 5 MB page, `--dump html` creates another multi-MB buffer. This is a straightforward memory/CPU target: streaming serialization into the output sink would avoid the copy.

---

## 6.8 The JS-facing DOM

`bootstrap.js` (20,674 lines) builds the web-facing wrappers over the ops:

- `Node`, `Element`, `Document`, `DocumentFragment`, `ShadowRoot`, `Text`, `Comment`;
- `HTML*Element` subclasses and interface brands;
- attributes, `classList`, `dataset`, `style`;
- `querySelector*`, `getElementsBy*`, `children`, `childNodes`;
- `innerHTML`/`outerHTML` (parse/serialize via ops);
- events (`addEventListener`, capture/bubble, `dispatchEvent`, custom events);
- `MutationObserver`, `ResizeObserver`, `IntersectionObserver`;
- form controls and validation;
- `DOMParser`, `XMLSerializer`, `Range`, `TreeWalker`, `NodeIterator`;
- `CustomEvent`, `AbortSignal`, `URL`, `URLSearchParams`;
- `Document.write` and dynamic script insertion.

The wrapper layer stores a node id (`_nid`) on JS objects and resolves through ops. Node identity maps (`__obscura_objects`) keep wrappers stable for the same node. CDP object ids are a separate namespace.

### DOM op surface

| Op | Role |
|----|------|
| `op_dom`, `op_dom_inner` | Query/mutate through a compact command protocol |
| `op_shadow_attach`, `op_shadow_root_info` | Shadow DOM |
| `op_form_owner`, `op_form_cache_buffer` | Form ownership/caches |
| `op_external_stylesheet_*` | CSSOM sheet bytes |
| `op_cssom_stylesheet_*` | CSSOM rule edits |
| `op_layout_*` | Geometry (render feature) |
| `op_check_visibility`, `op_element_scroll_*` | Scrolling/visibility |
| `op_computed_style`, `op_css_supports` | CSSOM |
| `op_stylesheet_generation` | Invalidation signal |

Keeping the DOM in Rust and the wrappers in JS avoids exposing Rust pointers and makes GC of wrappers safe, at the cost of op-call overhead per property/method. Hot loops in page JS can therefore be slower than in Chromium; batching ops is a potential optimization but changes semantics.

---

## 6.9 Limits and failure behaviour

| Limit | Value | Where |
|-------|------:|-------|
| Parser depth | 512 | `MAX_PARSER_DEPTH` |
| Serialization depth | 256 | `MAX_SERIALIZE_DEPTH` |
| Selector cache | 256 | `SELECTOR_CACHE_CAP` |
| CSS math nesting | 64 | `MAX_CSS_MATH_NESTING` |
| Container query depth | 64 | `MAX_CONTAINER_QUERY_DEPTH` |
| Test-only node ceiling | 5,000,000 | `MAX_NODES` in tests |
| Template contents | separate subtree | DOM model |

The parser does not impose a hard node count in production; memory is bounded by response size (64 MiB default) and the process. A 64 MiB HTML document can produce millions of nodes and dominate RSS. Response caps and worker recycling are the current defences.

---

## 6.10 Optimization notes

1. **Avoid parsing when the caller only needs raw bytes.** `fetch --dump original` already bypasses DOM/JS entirely; other paths always parse.
2. **Avoid retaining the raw body** after parse if CDP body retrieval is not enabled. Today the body is stored for `Network.getResponseBody` unconditionally.
3. **Serialization copies.** Stream `outer_html` for large dumps.
4. **Attribute storage.** `Vec<Attribute>` per element and `String` per value is allocation-heavy; interning common names/values or a compact attribute map would cut memory, at the cost of mutation complexity.
5. **Text nodes.** Many small text nodes from entities/inline markup; coalescing during parse could reduce node count.
6. **Selector matching** in render is cached/invalidated; DOM API queries are not. A page-level selector cache keyed by (selector, tree generation) could help repeated queries.
7. **Shadow DOM maps** add two hash maps even for pages with no shadow roots; they are empty and cheap until used, but the `HashMap` headers exist per DOM.

These are explored with expected gains in [15-x4-optimization-levers.md](15-x4-optimization-levers.md).
