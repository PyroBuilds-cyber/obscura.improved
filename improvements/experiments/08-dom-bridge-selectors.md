# Experiment 08 — DOM Bridge and Selector Caches

## Hypothesis

`op_dom` string conversion/dispatch and repeated class/id scans are a material share of JS-heavy
page CPU. Typed fast paths and per-element caches reduce it without changing DOM semantics.

## Current behavior

- `op_dom` takes `cmd`, `arg1`, `arg2` as `String`s and returns `String`
  (`crates/obscura-js/src/ops.rs:2737–2778`); the code calls it the hottest op (`:1677`).
- The bridge has 93 `#[op2]` ops; `runtime.rs` has 123 `_dom(` occurrences (including tests).
- `Node::get_attribute` scans the attribute vector (`tree.rs:171–179`).
- `Matcher::has_class` fetches `class` and splits it for every match (`selector.rs:560–570`).
- The selector parse cache is 256 entries and clears entirely when full (`selector.rs:640–675`).

## Part A — Command-mix profile

Add a debug/feature-gated counter around `op_dom`:

- count by command;
- total time per command (or a sampling profiler);
- bytes/allocations per command;
- frame/no-frame path.

Run:

- `framework-app` boot + 100 interactions;
- `js-classic-heavy`;
- a synthetic loop of 1M `getAttribute` / `querySelector` / `appendChild` calls.

Do not optimize until the top 5 commands are known.

## Part B — Typed fast paths

For the top commands, add dedicated ops that:

- take `u32` node IDs, not strings;
- take borrowed/interned strings for attributes/selectors;
- return typed values (`Option<String>`, `bool`, `f64`, small structs) instead of a serialized
  string;
- skip command-string dispatch.

Keep generic `op_dom` as fallback. Do not remove `catch_unwind`; a panic across the V8 FFI boundary
aborts the process. Do not batch reads unless the shim can prove no mutation between them.

Measure the same command mix before/after; a microbenchmark that only calls one op can overstate
the page-level win.

## Part C — Class/id caches

- Cache `id` and parsed class tokens per element, invalidated on attribute mutation.
- Or add fast fields to the element data and update them in `set_attribute`/`remove_attribute`.
- Use them in `Matcher::has_id`/`has_class` and in common query fast paths.
- Keep shadow-DOM scoping and case sensitivity unchanged.

Measure selector-heavy fixtures and a large DOM; verify `class` changes and duplicate class tokens.

## Part D — Selector parse cache

Replace clear-all eviction with a small LRU (or two-generation cache) if the hit rate is low. Keep
the cap and thread-local design; selectors are small but attacker-controlled, so memory must remain
bounded.

## Protocol

- Metrics: op calls/sec, CPU per 100k ops, framework boot time, time-to-interactive, selector match
  time, allocation count.
- Interleaved A/B, 10 runs; profile with `perf`/`samply`.
- Correctness: attribute mutation, class changes, shadow DOM, namespace attributes, duplicate IDs,
  invalid selectors, and frame retirement.

## Acceptance

- ≥15% improvement on the DOM-op microbenchmark and a measurable framework-fixture win.
- No semantic change in attribute/selector behavior.
- No unbounded cache growth.
- The generic path remains correct and available.

## Risks

- String interning can leak or grow unbounded; use a bounded/interned command enum.
- Caching class tokens must invalidate on `class` changes exactly.
- Fast paths can diverge from the spec for namespaced/qualified attributes; keep the generic path.
- The bridge is security-sensitive (frame retirement, origin scoping); do not bypass checks for
  speed.

## Expected

Medium–high on JS-heavy pages; near zero on static pages. Profile first; the bridge may be smaller
than network/render on real pages.
