# 02 — JavaScript ↔ DOM Bridge

**Verdict:** `op_dom` is a universal, string-typed RPC boundary and is described in the code as the
hottest op in the system. It is a strong candidate for a large JS-heavy-page win, but it is a broad
refactor: profile command mix first, then add fast paths rather than rewriting the world.

---

## Code map

| What | Where |
|------|-------|
| `op_dom` signature | `crates/obscura-js/src/ops.rs:2737–2778` |
| `op_dom_inner` dispatch | `crates/obscura-js/src/ops.rs:2780` |
| “hottest op in the system” comment | `crates/obscura-js/src/ops.rs:1677` |
| Op registration (93 `#[op2]` ops) | `crates/obscura-js/src/ops.rs:9035` |
| JS call sites | `crates/obscura-js/src/runtime.rs` (123 `_dom(` occurrences in the file, including tests) |
| Fetch op | `crates/obscura-js/src/ops.rs:4626` (`op_fetch_url`) |
| Frame registry check | `crates/obscura-js/src/ops.rs:1678` (`realm_state`) and `:2759` (`frames_removed_by`) |

---

## What the hot path does

The core signature is:

```rust
#[op2]
#[string]
fn op_dom(
    state: &OpState,
    #[string] cmd: String,
    #[string] arg1: String,
    #[string] arg2: String,
    frame_id: u32,
) -> String
```

For a call like `element.getAttribute("data-id")` or `document.querySelector("#app")`, this means:

1. V8 string → Rust `String` conversion for `cmd`, `arg1`, and `arg2` (three allocations/copies,
   except for empty strings).
2. A `std::panic::catch_unwind` boundary.
3. A `RealmStates` borrow and `frames_removed_by` check on every call, even for pages with no
   frames.
4. String comparisons to select the command (`cmd == "prefers_reduced_motion"`,
   `cmd == "performance_time_origin"`, then a `match` on `cmd.as_str()`).
5. Repeated `arg1.parse::<u32>()` / `arg2.parse::<u32>()` for node IDs.
6. A Rust `String` result, converted back to a V8 string.

The bridge is deliberately defensive: a panic in a DOM op must not unwind into V8, and frame
retirement must be observed before the result is returned. Those are correctness requirements; the
performance question is how much work happens around them on the common path.

The 123 `_dom(` occurrences in `runtime.rs` (including tests) show this is not an edge path. It is
how the DOM shim talks to Rust.

---

## Why it is expensive

Even a single small string allocation is cheap; millions of them are not. Framework boot and
hydration can issue tens of thousands of DOM reads/writes. Each op pays:

- three string conversions (command and both args);
- branchy command dispatch;
- parse of numeric IDs;
- result string allocation;
- frame bookkeeping.

`getAttribute` is a particularly bad case: the DOM side already has the attribute value as `&str`,
but the bridge materializes a `String`, V8 converts it, and the JS shim wraps it. The same applies
to `textContent`, `innerHTML`, `getBoundingClientRect` JSON, and list-returning ops.

The code comment at `ops.rs:1677` says `op_dom` is the hottest op; that is a strong hint that this
is worth profiling before any render or network work on JS-heavy pages.

---

## Options, in order of increasing ambition

### A. Measure the command mix first

Instrument a debug build (or a feature-gated counter) to bucket `cmd` by frequency and total time
for the framework fixture. Typical candidates:

- `get_attribute` / `set_attribute` / `remove_attribute`
- `query_selector` / `query_selector_all`
- `children` / `child_nodes` / `parent_node`
- `text_content` / `inner_html`
- `create_element` / `append_child` / `insert_before`
- `get_bounding_client_rect` / layout geometry

Do not optimize a command that is 0.5% of calls because it looks ugly.

### B. Fast paths for the top commands

Keep the generic `op_dom` as the fallback, but add dedicated ops for the top 5–10 commands:

- typed node IDs (`u32`) instead of strings;
- borrowed string arguments where `op2` supports them;
- typed return values (`Option<String>`, `bool`, `f64`) instead of a serialized string;
- no command string comparison.

This preserves behavior and lets the hot commands bypass the generic dispatcher. It is lower risk
than changing every call site at once.

### C. Command opcodes / interned IDs

Replace the command string with a small integer or interned ID at the JS shim boundary. The shim
already knows the command at build time; it does not need to send a fresh string each call. This
removes one conversion and makes dispatch a jump table or match on an enum.

Risks: the shim and Rust must stay in sync; debugging becomes less readable; dynamic/test-only
commands need an escape hatch.

### D. Batch DOM reads

Framework code often reads several properties in a row (`getAttribute`, `children`, `textContent`).
A batched “read node snapshot” op could return the common fields in one call. This is a larger
semantic change and can stale; only do it where the shim can guarantee no mutation between reads.

### E. Frame fast path

`frames_removed_by` is called for every op. If a page has no frames (`RealmStates` empty), gate the
check behind a cheap `is_empty()` or a runtime flag. The comment at `ops.rs:1676` says the current
path already pays only an `is_empty` check when there are no frames; verify that, and do not add
work if it is already cheap.

---

## What not to do

- Do not remove `catch_unwind`. A panic across the V8 FFI boundary aborts the process, taking down
  every CDP client. The landing pad is not the bottleneck.
- Do not switch the whole bridge to `serde_json` “for cleanliness”; JSON serialization on every DOM
  access would be worse than the current strings for small values.
- Do not return raw pointers or V8 handles from Rust without a clear lifetime/ownership model.

---

## Expected impact

- **Hypothesis:** 10–30% of JS-heavy page CPU, depending on how much time is in DOM ops versus
  V8/network.
- On static pages: near zero.
- On a framework fixture with 10k–100k DOM operations: potentially large.

**Effort:** L for B/C, M for A + top-5 fast paths.
**Risk:** medium; behavior and error semantics must be preserved.
**Confidence:** medium until profiled.

**Experiment:** [08 — DOM bridge and selector caches](../experiments/08-dom-bridge-selectors.md).

---

## Secondary: `op_fetch_url` body copies

`op_fetch_url` reads the entire body, then the JS `Response` path makes UTF-8 and base64 copies in
some modes (`ops.rs:1148–1155` documents the cap and the copies). For large scripted downloads this
is a memory and CPU cost. Streaming or returning an `ArrayBuffer`/`Uint8Array` without a base64
round-trip is a possible follow-up, but it is lower priority than DOM ops and must preserve the
existing fetch/XHR semantics (CORS, redirects, interception, cancellation).

---

## Bottom line

Profile the command mix, then add typed fast paths for the top commands. The generic string RPC is
a reasonable correctness boundary; it does not need to be the fast path.
