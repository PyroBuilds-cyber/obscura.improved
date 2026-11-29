# Test map

## Scale

- 136 integration test files under `crates/*/tests/`, plus unit tests inside
  source modules and a generated JS bootstrap suite.
- Workspace gate with the #933 offsets and #807 box-model fix: 3,026 tests
  run, 3,026 passed, 5 skipped, 0 failed in 225.9 s.
- The gate includes the 20,000-node `slot_element_has_own_brand_and_named_assignment`
  test, which is consistently slow (~188-200 s) but passes.

## Suites and focused commands

All commands below use the MSVC toolchain because the default gnullvm linker is
missing on this host:

```bash
RUSTUP=/c/Users/Student/.cargo/bin/rustup.exe
"$RUSTUP" run stable-x86_64-pc-windows-msvc cargo nextest run --release ...
```

| Area | Command | Last result |
|---|---|---|
| Full workspace | `cargo nextest run --release --features render --no-fail-fast` | 3,026/3,026, 5 skipped |
| Render/layout | `cargo nextest run --release -p obscura-render --features paint` | 777/777, 1 skipped |
| Vertical-align shifts | `cargo nextest run --release -p obscura-render --features paint --test vertical_align_layout --test vertical_align_paint` | 3/3 |
| CLI UA override | `cargo nextest run --release -p obscura-cli --features render --test fetch_user_agent` | 1/1 |
| JS/DOM/Web APIs | `cargo nextest run --release -p obscura-js --features render` | 980/980 |
| Browser/navigation | `cargo nextest run --release -p obscura-browser --features render` | 229/229 |
| Networking/TLS | `cargo nextest run --release -p obscura-net` | 185/185 |
| WebSocket | `cargo nextest run --release -p obscura-cdp --test integration -E 'test(/page_websocket::/)'` | 13/13 |
| CSP parser | `cargo nextest run --release -p obscura-js --features render -E 'test(/csp::/)'` | 5/5 |
| Release build | `CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 cargo build --release -p obscura-cli --bins --features render` | exit 0, 3m32 |

## Coverage strengths

- Navigation, redirects, partial documents, frames and lifecycle waits.
- CDP domains: Page, Runtime, DOM, Network, Fetch, Target, Emulation, Input,
  Storage, Accessibility, PDF, Log/Performance.
- Renderer: flex/grid/table, inline formatting, floats, text shaping, paint,
  hit testing, animations, screenshots.
- Networking: cookies, CORS, SSRF, proxies, response limits, AIA chain
  completion and timeouts.
- Security: CSP image blocking, blocked URL patterns, fetch interception,
  WebSocket blocked/private-network policy.

## Coverage gaps

- **Stealth path not compiled or run here.** BoringSSL needs NASM/CMake. The
  non-stealth default is covered; stealth TLS/header ordering is not.
- **No live-network suite in the gate.** AIA and `incomplete-chain.badssl.com`
  were checked manually, but most tests use local fixtures.
- **No multi-hour soak.** #783 RSS growth needs a long-running `serve` run.
- **No pixel-parity gate.** Many renderer tests assert geometry, not reference
  screenshots.
- **CSP scope is `img-src` only.** No `script-src`, `style-src`,
  `securitypolicyviolation` or report-only handling.
- **Vertical-align is partial.** Baseline/top/middle/bottom work; `sub`,
  `super`, text-top/bottom semantics and length offsets do not.
- **No obstacle course.** `obscura-benchmark` is not present in this workspace.

## Reproducing the new CSP tests

```bash
"$RUSTUP" run stable-x86_64-pc-windows-msvc cargo nextest run --release \
  -p obscura-browser --features render \
  -E 'test(/csp_img_src|navigation_reads_the_content_security_policy/)'
```

The blocked-image test intentionally asserts that the local SVG server receives
no request. The allowed-image test asserts the same server receives exactly the
same-origin request.
