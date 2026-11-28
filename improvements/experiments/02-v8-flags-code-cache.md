# Experiment 02 — V8 Flags and Code Cache

## Part A — Heap flags

### Hypothesis

The default combination `--max-old-space-size=4096 --max-semi-space-size=4 --optimize-for-size`
likely leaves a 1 MiB semi-space (V8's `--optimize-for-size` implication caps it), causing more
scavenges than necessary. Removing `--optimize-for-size` and/or raising the semi-space may improve
throughput on allocation-heavy pages at an acceptable RSS cost. Verify the effective value first;
flag precedence is part of the experiment.

### Evidence

- `--optimize-for-size` caps the max semi-space at 1 MiB and keeps the initial semi-space at the
  floor ([V8 flag notes](https://github.com/just-js/v8/blob/main/doc/V8-BUILD-OPTS.md)).
- Node: larger semi-space may improve throughput at the cost of memory; young generation is 3× the
  semi-space ([Node CLI](https://nodejs.org/api/cli.html#--max-semi-space-sizesize-in-mib)).
- One Node workload saw ~18% throughput improvement from a larger semi-space
  ([nodejs/node#42511](https://github.com/nodejs/node/issues/42511)).

### Matrix

Run each on `framework-app`, `js-classic-heavy`, and `crawl-50`:

| Variant | Flags |
|---------|-------|
| baseline | `--max-old-space-size=4096 --max-semi-space-size=4 --optimize-for-size` |
| no-size-opt | `--max-old-space-size=4096 --max-semi-space-size=4` |
| semi-16 | `--max-old-space-size=4096 --max-semi-space-size=16` |
| semi-32 | `--max-old-space-size=4096 --max-semi-space-size=32` |
| semi-64 | `--max-old-space-size=4096 --max-semi-space-size=64` |
| old-2g | best semi-space + `--max-old-space-size=2048` |
| old-8g | best semi-space + `--max-old-space-size=8192` |

Measure wall time, user/system CPU, peak RSS, GC count/pause (if available), and timeout/heap-limit
events. Do not compare only one page; a large semi-space may help throughput and hurt peak memory.

### Acceptance

- A variant improves the corpus median by ≥5% with no correctness/timeout regression.
- Peak RSS stays within the agreed per-worker budget at the target concurrency.
- The chosen default is documented in the CLI help and release notes.

### Commands

Use the CLI's `--v8-flags` (or the equivalent existing option; verify `obscura --help`) to override
the default. Example shape:

```bash
OBSCURA_V8_FLAGS='--max-old-space-size=4096 --max-semi-space-size=32' \
  hyperfine --warmup 2 --runs 10 './target/release/obscura ...'
```

If the CLI prepends `DEFAULT_V8_FLAGS` and appends user flags, verify which duplicate wins before
trusting the result.

---

## Part B — Module code cache

### Hypothesis

Classic scripts get process-wide V8 bytecode reuse; module scripts do not. A bounded module
compile-cache reduces cold compile time on module-heavy sites.

### Evidence

V8's code caching covers both classic and module scripts
([V8](https://v8.dev/blog/code-caching-for-devs)). Obscura's cache is only in
`execute_classic_script` (`runtime.rs:3535+`); the module loader fetches/registers sources without a
serialized compile cache (`module_loader.rs`).

### Prototype

- Check whether `deno_core` exposes a supported way to attach/produce `v8::script_compiler::CachedData`
  for a `ModuleSource`. If not, stop; do not fork V8 internals.
- Key by final module URL + exact source bytes + origin; bound by bytes/entries; origin-partition.
- Invalidate on source change, V8 version change, and compile-option change.
- Never share a live context or module namespace; only serialized compilation data.

### Metrics

- Module graph preparation/evaluation time on `js-module-heavy` (100–500 modules).
- Cold vs warm process; first page vs second page.
- Cache hit rate, bytes stored, memory.

### Acceptance

- ≥10% reduction in module compile/prepare time on the fixture, or a clear cold-start win.
- No stale-bytecode or cross-origin correctness issue.
- Cache is bounded and can be disabled by env/flag.

### Risks

- Module code caching APIs may be unstable or unavailable in the pinned `deno_core`.
- Incorrect cache keys can execute stale code; exact source + URL + origin is the minimum.
- A process-wide cache can grow; mirror the classic cache's byte/entry bounds.

---

## Expected

Part A: 5–20% throughput on allocation-heavy pages, memory tradeoff. Part B: medium on module-heavy
sites, low elsewhere. Both must be measured; neither is guaranteed by the external numbers.
