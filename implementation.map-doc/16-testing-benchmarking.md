# 16. Testing and Benchmarking

This document records what tests exist, how to run them, and how to reproduce/measure performance without fooling yourself.

---

## 16.1 Test inventory

Counts of `#[test]` / `#[tokio::test]` attributes (snapshot):

| Crate | Tests | Notes |
|-------|------:|-------|
| `obscura-js` | 642 | Largest; DOM/JS/web platform semantics |
| `obscura-render` | 760 | Largest overall; layout/paint/text |
| `obscura-net` | 194 | Cookies, caching, SSRF, encoding, redirects |
| `obscura-cdp` | 173 | Protocol + integration |
| `obscura-dom` | 122 | Parser/selectors/tree |
| `obscura-cli` | 113 | CLI/serve/scrape/MCP integration |
| `obscura-browser` | 78 | Page lifecycle/frames/PDF |
| `obscura` | 29 | Embedding API |
| `obscura-mcp` | 16 | HTTP/SSE/CORS |
| `obscura-ssrf` | 0 | Covered via net resolver tests |
| `test-support` | 0 | Helper |
| **Total** | **2,127** | Includes inline and `tests/*.rs` |

Test file layout:

- Unit tests live in `#[cfg(test)] mod tests` inside source files.
- Integration tests live in `crates/*/tests/*.rs`.
- Fixtures live in `tests/fixtures/`, `render-repros/`, and inline HTML strings.
- `crates/obscura-cdp/tests/integration.rs` is a shared harness target; many tests are separate binaries to isolate global state.

The large `obscura-cdp` test count is mostly end-to-end protocol tests, not 173 small server unit tests.

---

## 16.2 Build prerequisites

From `AGENTS.md` / `docs/Build-from-source.md`:

- Rust toolchain pinned by the repository.
- On Windows, the MSVC toolchain is required; the gnullvm toolchain can fail linking V8.
- V8/deno_core build is heavy; first build is long.
- Release build command used in the prior work:
  ```bat
  .tmp\obscura-build.bat
  :: cargo build --release -p obscura-cli --bins --features render
  ```
  The batch file sets up VS 2026 BuildTools. It is outside the repository; do not assume it exists.

A plain `cargo build` may fail on the gnullvm toolchain. Use the project's documented toolchain/environment.

### Feature builds

```bash
# Core CLI, no render/stealth
cargo build --release -p obscura-cli

# Render + stealth
cargo build --release -p obscura-cli --features "render stealth"

# Worker only
cargo build --release -p obscura-cli --bin obscura-worker --features render
```

Build both binaries before running scrape tests; `obscura scrape` looks for `obscura-worker` next to the CLI.

---

## 16.3 Running tests

The repository's `AGENTS.md` prefers `cargo nextest`:

```bash
cargo nextest run --workspace
```

`nextest` was **not installed** in the prior session. Fallback:

```bash
cargo test --release -p obscura-net
```

Observed: 161 passed, 1 failed (`configured_roots_trust_a_private_ca_via_ssl_cert_file`). The test passes alone; the configured-roots tests mutate process-global certificate/environment state and require one process per test. This is a test-harness isolation issue, not necessarily a product bug.

### One-process-per-test

For suites that mutate global env/CA/V8 flags, use nextest or run each test in its own process. `cargo test` runs tests in threads by default and can produce false failures.

### Focused suites

| Area | Command |
|------|---------|
| DOM | `cargo test -p obscura-dom` |
| Network | `cargo test -p obscura-net` |
| Browser | `cargo test -p obscura-browser` |
| JS | `cargo test -p obscura-js` |
| Render | `cargo test -p obscura-render --features paint` |
| CDP | `cargo test -p obscura-cdp` (long) |
| CLI | `cargo test -p obscura-cli` |
| MCP | `cargo test -p obscura-mcp` |

### Test environment

Some tests need:

- a local HTTP fixture server (spawned in-process);
- private CA files (`SSL_CERT_FILE`/`SSL_CERT_DIR`);
- a built `obscura`/`obscura-worker`;
- network access (avoid for deterministic CI).

Do not run migration/data-changing commands; tests use temp dirs and local fixtures.

---

## 16.4 Test coverage map

| Subsystem | Representative tests |
|-----------|----------------------|
| DOM parser/selectors | `obscura-dom` unit tests, `slot_query_allocations` |
| Navigation/frames | `obscura-browser/tests/partial_document.rs`, CDP `child_frame_tree`, `iframe_event_dispatch`, `page_frame_contract` |
| JS/web APIs | `obscura-js/tests/*` (window, events, modules, streams, crypto, IndexedDB, Range) |
| Network | `obscura-net` cookie/cache/redirect/SSRF/encoding tests, `navigation_interception` |
| Render/layout | `layout_test`, `text_decoration`, `word_spacing_shaping`, `flat_tree_allocations`, CLI `box_shadow_screenshot` |
| CDP protocol | 60+ tests: runtime/dom/network/input/target/fetch/screencast/lifecycle |
| CLI | worker navigation status/wait, serve ready/shutdown/recovery/recycle, MCP client, robots, screenshots |
| MCP | CORS preflight, SSE no-wedge, HTTP page progress |
| Security | CDP origin policy, file navigation gate, max connections, SSRF resolver tests |

### Allocation tests

`test-support/allocations.rs` provides counting; render tests assert allocation counts for flat trees, slot queries, etc. These are useful guardrails for RAM levers but are brittle to unrelated changes.

---

## 16.5 Existing benchmark/repro harness

`render-repros/` contains Python tools:

| File | Purpose |
|------|---------|
| `capture_chromium.py` | Capture reference screenshots with Chromium |
| `capture-media-emulation.py` | Media/emulation captures |
| `paired-corpus.py` | Paired corpus runner (likely the prior benchmark harness) |
| `check.py` | Compare captures |
| `test_paired_corpus.py`, `test_check.py` | Harness tests |
| `probe_long_full_page_chromium.py` | Long-page probe |
| `run.sh` | Orchestration |

The prior session referenced raw artifacts at:

```text
.tmp/bench-results-all.json
.tmp/bench-c4-final-ab.json
.tmp/bench-c4-40.json
.tmp/bench-dns-ab.json
.tmp/bench-raw/
```

These are **not part of the repository** and were not present when this document was written. Treat the numbers in [14-resource-map.md](14-resource-map.md) as recorded results, not reproducible artifacts until the harness is re-run.

---

## 16.6 Performance measurement protocol

### Metrics

- **Wall time:** end-to-end command duration.
- **CPU time:** user + system, not wall. On Windows, process CPU counters; on Linux, `/usr/bin/time -v` or cgroup stats.
- **Peak RSS:** maximum resident set, not virtual size.
- **Binary bytes:** file size on disk.
- **Network bytes:** instrument reqwest or use a proxy/fixture server; count request+response bytes by type.
- **Throughput:** URLs/sec at fixed concurrency and error rate.

### A/B method

1. Build variants with identical features.
2. Randomize/interleave runs (A,B,A,B...), not all A then all B.
3. Use the same corpus, cache state and machine load.
4. Report paired median delta and win count, plus mean/σ.
5. Run enough iterations for stability (≥10 pairs for micro, ≥5 for crawl).
6. Keep raw JSON per run.

The DNS cache experiment is the model: 1.613 s vs 1.606 s, paired median −1 ms, 6/10 wins → no benefit, remove it.

### Corpus design

- **Local static 140 URLs:** isolates fixed overhead; good for CPU/process work.
- **Real 12 URLs:** latency-bound sanity check.
- **Real 40 URLs:** amortized crawl; capacity signal.
- **Heavy SPA:** V8/layout stress.
- **Large HTML (5–20 MB):** memory/copy stress.
- **Image/font-heavy page:** render/network stress.
- **Screenshot/PDF batch:** capture stress.

Do not tune only on one corpus; a lazy-render change may help static extraction and hurt a scripted page that reads CSSOM.

### Phase instrumentation (recommended)

Add spans (behind `OBSCURA_PERF_TRACE` or similar) around:

```text
context_create
client_create
dns/connect/tls/ttfb/body
decode
parse
isolate_create
page_init
stylesheet_fetch/parse
script_execute
frame_attach
render_warmup
settle
layout
paint
encode
serialize
```

Emit structured JSON so the harness can aggregate. Avoid `eprintln!` in hot loops; use `tracing` spans.

### Profilers

- Linux: `perf record -g`, `heaptrack`, `valgrind --tool=massif`.
- Windows: ETW/WPA, Visual Studio profiler, `Measure-Command`.
- macOS: Instruments (Time Profiler, Allocations).
- V8: `--prof`, `--trace-gc`, `--trace-gc-verbose` via `--v8-flags`.

---

## 16.7 Regression gates

Recommended CI gates (not all exist today):

1. `cargo nextest run --workspace` (with one-process isolation).
2. `cargo clippy --workspace --all-targets -- -D warnings` if the repo enforces it.
3. Formatting (`cargo fmt --check`) per project convention.
4. Binary-size budget for release artifacts.
5. Smoke crawl: local 140 URLs, assert wall/CPU within a tolerance.
6. Screenshot parity on a small corpus.
7. CDP compatibility smoke (Playwright/Puppeteer).
8. Memory soak: N navigations, assert RSS plateau.

Performance gates must use tolerant thresholds and interleaved baselines; shared CI runners are noisy.

---

## 16.8 Known issues and limitations

- `cargo nextest` not installed by default.
- Configured-roots CA tests need process isolation.
- gnullvm toolchain build failures on Windows; use MSVC.
- The prior benchmark artifacts are absent; numbers are historical.
- No phase-level CPU/RSS profile exists in the repo.
- Some tests require local network/fixtures; not all are hermetic.
- The full 2,127-test suite was not run for this documentation; only the focused net run in the prior session is reported.

### Honest reporting

When a check cannot run, say so. Do not convert "compiled" into "tested", or a single passing run into "no regression". The map's optimization plan depends on trustworthy measurements.
