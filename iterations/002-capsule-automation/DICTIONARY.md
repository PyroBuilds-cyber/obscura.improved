# OBSCURA tag dictionary — iteration 002 (capsule automation)

Namespace: `OBSCURA` · Schema `1.0.0` · Updated 2026-11-27
Machine-readable twin: [`dictionary.json`](dictionary.json)

This file is the human and AI readable half of the dictionary. It defines every
tag used in this project exactly once, then maps the repository's files and
folders to those tags. The JSON beside it is generated from tag comments: it
carries the same definitions plus the files that currently carry each tag,
while the full path map below is maintained by hand.

**How to read a tag:** `[TAG: NAME]`, where `NAME` is `UPPER_SNAKE_CASE`.
**Rule:** a tag is added to this file in the same change that first uses it.
Retire a tag with `"status": "deprecated"`; never delete it, because older
capsules still reference it. Never tag secrets, tokens or credentials.

## Categories

| Category | Meaning |
|----------|---------|
| `meta` | Project governance: iterations, tagging, agent rules. |
| `build` | Build graph, CI, and shipped artifacts. |
| `dom` | Document model, parsing and selector matching. |
| `js` | V8 execution and the Web APIs pages can see. |
| `browser` | Page, navigation and session orchestration. |
| `protocol` | Wire protocols: CDP and MCP. |
| `net` | HTTP transport and cookie storage. |
| `security` | Sandbox boundaries: SSRF policy and stealth transport. |
| `render` | Layout, paint, text and image output. |
| `cli` | Command surface and process supervision. |
| `api` | Public Rust API. |
| `docs` | Documentation and developer tooling. |
| `fixtures` | Repros and shared test helpers. |
| `vendor` | Third-party source kept in-tree. |

## Tags

### meta

| Tag | Definition | Owner |
|-----|------------|-------|
| `ITERATION_CAPSULE` | One sealed folder under `iterations/` describing a working state of the fork. | `iterations/` |
| `TAG_DICTIONARY` | The single place where every tag used by this project is defined exactly once. | `iterations/002-capsule-automation/dictionary.json` |
| `PATH_MAP` | A table mapping repository paths to their tags and purpose for one iteration. | `iterations/002-capsule-automation/DICTIONARY.md` |
| `AGENT_GUIDE` | Rules for humans and AI agents: contribution flow, security policy, ownership, licensing. | `AGENTS.md` |
| `CAPSULE` | Runs the brain's tag and dictionary steps for one iteration capsule. | `scripts/iterations/capsule.py` |
| `RUN_BRAIN` | Invokes the brain's `agent-memory` CLI from the workspace root with the brain's own `PYTHONPATH`. | `scripts/iterations/capsule.py` |
| `TAG_COMMAND` | Passes this repository's diff to `memory tag`; a dry run unless `--apply` is passed. | `scripts/iterations/capsule.py` |
| `DICTIONARY_COMMAND` | Seeds and rebuilds a capsule's `dictionary.json` from tag comments, merging the previous capsule. | `scripts/iterations/capsule.py` |
| `MAIN` | Argument parsing and subcommand dispatch for the capsule wrapper. | `scripts/iterations/capsule.py` |

### build

| Tag | Definition | Owner |
|-----|------------|-------|
| `WORKSPACE_MANIFEST` | Cargo files defining workspace members, shared dependency versions and feature flags. | `Cargo.toml` |
| `CI_PIPELINE` | GitHub Actions workflows, cargo-deny policy and the helpers in `scripts/ci`. | `.github/workflows/ci.yml` |
| `PACKAGING` | Artifacts that ship the engine: container image and release archives. | `Dockerfile` |
| `WINDOWS_PACKAGING` | Windows-only packaging: scoop manifest, VC++ runtime resolution, zip assembly. | `scripts/ci/package_windows.ps1` |

### dom

| Tag | Definition | Owner |
|-----|------------|-------|
| `DOM_TREE` | The in-memory document tree and its node, attribute and mutation APIs. | `crates/obscura-dom/src` |
| `HTML_PARSER` | The html5ever pipeline that turns response bytes into a DOM. | `crates/obscura-dom/src` |
| `CSS_SELECTORS` | Selector parsing and matching behind `querySelector`, style resolution and CDP lookups. | `crates/obscura-dom/src` |

### js

| Tag | Definition | Owner |
|-----|------------|-------|
| `JS_RUNTIME` | V8 isolate lifecycle and script execution through `deno_core`. | `crates/obscura-js/src` |
| `WEB_APIS` | Browser APIs implemented in Rust and exposed to page JS: fetch, storage, crypto, dialogs, history. | `crates/obscura-js/src/ops.rs` |
| `BOOTSTRAP_SNAPSHOT` | Precompiled V8 snapshot generated at build time from `bootstrap.js` and `indexed_db.js`. | `crates/obscura-js/build.rs` |

### browser

| Tag | Definition | Owner |
|-----|------------|-------|
| `PAGE_LIFECYCLE` | Navigation, load states, settling, targets and frames owned by one page. | `crates/obscura-browser/src` |
| `SESSION_PROFILE` | Per-connection cookies, localStorage and IndexedDB state and its persistence. | `crates/obscura-browser/src` |

### protocol

| Tag | Definition | Owner |
|-----|------------|-------|
| `CDP_SERVER` | The Chrome DevTools Protocol WebSocket endpoint and its connection and origin gate. | `crates/obscura-cdp/src/server.rs` |
| `CDP_DOMAIN` | One CDP domain module (Page, Runtime, DOM, Network, Fetch, IO, …). | `crates/obscura-cdp/src/domains` |
| `MCP_SERVER` | The Model Context Protocol server exposing browser tools over stdio or HTTP. | `crates/obscura-mcp/src` |

### net

| Tag | Definition | Owner |
|-----|------------|-------|
| `HTTP_TRANSPORT` | Request pipeline: TLS, proxies, redirects, timeouts, body buffering. | `crates/obscura-net/src` |
| `COOKIE_JAR` | Cookie storage and matching shared by navigation and JS fetch. | `crates/obscura-net/src/cookies.rs` |

### security

| Tag | Definition | Owner |
|-----|------------|-------|
| `SSRF_GUARD` | Private-network deny set and the explicit opt-in for loopback and LAN targets. | `crates/obscura-ssrf/src` |
| `STEALTH_TRANSPORT` | The wreq/BoringSSL transport with fingerprint protections and tracker blocking. | `crates/obscura-net/src` |

### render

| Tag | Definition | Owner |
|-----|------------|-------|
| `LAYOUT_ENGINE` | `taffy`-based box layout producing geometry for JS and paint. | `crates/obscura-render/src` |
| `PAINT_PIPELINE` | Raster output: text shaping, images, SVG, screenshots, PDF. | `crates/obscura-render/src` |

### cli

| Tag | Definition | Owner |
|-----|------------|-------|
| `CLI_SURFACE` | `clap` command definitions and user-facing behaviour of the `obscura` binary. | `crates/obscura-cli/src/main.rs` |
| `WORKER_POOL` | Multi-process serve/scrape supervision, load balancing and worker recycling. | `crates/obscura-cli/src/pool.rs` |

### api

| Tag | Definition | Owner |
|-----|------------|-------|
| `PUBLIC_API` | The `obscura` crate: the embeddable Rust facade over the engine. | `crates/obscura/src/lib.rs` |

### docs

| Tag | Definition | Owner |
|-----|------------|-------|
| `DOCS_GUIDE` | Human documentation under `docs/` and the repository README. | `docs/` |
| `SKILL_GUIDE` | Agent-facing skill definition that teaches an assistant to drive Obscura. | `skills/obscura/SKILL.md` |
| `DEV_TOOL` | Developer-only scripts that inspect or exercise a running instance. | `tools/live-view.mjs` |

### fixtures

| Tag | Definition | Owner |
|-----|------------|-------|
| `RENDER_REPRO` | HTML fixtures and capture scripts that pin rendering behaviour against Chromium references. | `render-repros/` |
| `TEST_SUPPORT` | Helpers compiled into tests, such as allocation assertions. | `crates/test-support/allocations.rs` |

### vendor

| Tag | Definition | Owner |
|-----|------------|-------|
| `VENDORED_CRATE` | Third-party crate source kept in-tree because it carries project patches. | `vendor/` |

## Path map — iteration 002

Every meaningful path in the tree at commit `efe1c95`. `kind` is `dir` or
`file`. New paths get a row in the same change that adds them.

### Repository root

| Path | Kind | Tags | What it is |
|------|------|------|------------|
| `.` | dir | `WORKSPACE_MANIFEST` | Repository root |
| `Cargo.toml` | file | `WORKSPACE_MANIFEST` | Workspace members, shared dependency versions, feature table |
| `Cargo.lock` | file | `WORKSPACE_MANIFEST` | Pinned dependency graph |
| `.cargo/config.toml` | file | `WORKSPACE_MANIFEST` | `RUST_TEST_THREADS=1` and the `test-js` alias |
| `README.md` | file | `DOCS_GUIDE` | Product overview, install, CLI reference, MCP tools |
| `AGENTS.md` | file | `AGENT_GUIDE` | Build/test rules for agents: scoped builds, nextest, obstacle course |
| `CONTRIBUTING.md` | file | `AGENT_GUIDE` | Contribution flow |
| `SECURITY.md` | file | `AGENT_GUIDE` | Vulnerability reporting |
| `LICENSE` | file | `AGENT_GUIDE` | Apache-2.0 |
| `deny.toml` | file | `CI_PIPELINE` | cargo-deny policy (advisories, licenses, bans) |
| `Dockerfile` | file | `PACKAGING` | Multi-stage image on distroless/cc, uid 65532 |
| `assets/` | dir | `DOCS_GUIDE` | Icon, banner, sponsor images |
| `iterations/` | dir | `ITERATION_CAPSULE` | This capsule system |

### Workspace crates

| Path | Kind | Tags | What it is |
|------|------|------|------------|
| `crates/` | dir | `WORKSPACE_MANIFEST` | All first-party crates |
| `crates/obscura` | dir | `PUBLIC_API` | Embeddable Rust API over the engine |
| `crates/obscura-browser` | dir | `PAGE_LIFECYCLE`, `SESSION_PROFILE` | Page, navigation, session profiles |
| `crates/obscura-cdp` | dir | `CDP_SERVER`, `CDP_DOMAIN` | CDP WebSocket server and domains |
| `crates/obscura-cli` | dir | `CLI_SURFACE`, `WORKER_POOL` | `obscura` and `obscura-worker` binaries |
| `crates/obscura-dom` | dir | `DOM_TREE`, `HTML_PARSER`, `CSS_SELECTORS` | DOM, parsing, selectors |
| `crates/obscura-js` | dir | `JS_RUNTIME`, `WEB_APIS`, `BOOTSTRAP_SNAPSHOT` | V8 runtime, ops, snapshot build |
| `crates/obscura-mcp` | dir | `MCP_SERVER` | MCP tools and transports |
| `crates/obscura-net` | dir | `HTTP_TRANSPORT`, `COOKIE_JAR`, `STEALTH_TRANSPORT` | Transport, cookies, stealth client |
| `crates/obscura-render` | dir | `LAYOUT_ENGINE`, `PAINT_PIPELINE` | Layout and raster output |
| `crates/obscura-ssrf` | dir | `SSRF_GUARD` | Private-network deny set |
| `crates/test-support` | dir | `TEST_SUPPORT` | Shared test helpers (`allocations.rs`) |

### Documentation, fixtures, tooling

| Path | Kind | Tags | What it is |
|------|------|------|------------|
| `docs/` | dir | `DOCS_GUIDE` | All human documentation |
| `docs/Architecture-overview.md` | file | `DOCS_GUIDE` | Engine architecture |
| `docs/Build-from-source.md` | file | `DOCS_GUIDE` | Build matrix and toolchain requirements |
| `docs/Testing-and-debugging.md` | file | `DOCS_GUIDE` | nextest rules, fast edit loop, CDP parity tests |
| `docs/Environment-variables.md` | file | `DOCS_GUIDE` | Timeout model and SSRF allow/deny rules |
| `render-repros/` | dir | `RENDER_REPRO` | HTML repros, `check.py`, `checks.json`, capture scripts |
| `scripts/ci/` | dir | `CI_PIPELINE` | PR policy, perf smoke, obstacle comparison, packaging tests |
| `scripts/ci/package_windows.ps1` | file | `WINDOWS_PACKAGING`, `CI_PIPELINE` | Windows archive assembly and DLL resolution |
| `scripts/iterations/` | dir | `ITERATION_CAPSULE` | Capsule automation |
| `scripts/iterations/capsule.py` | file | `CAPSULE`, `RUN_BRAIN`, `TAG_COMMAND`, `DICTIONARY_COMMAND`, `MAIN` | Runs the brain's tag and dictionary steps for a capsule |
| `scoop/` | dir | `WINDOWS_PACKAGING` | Scoop manifest |
| `skills/obscura/SKILL.md` | file | `SKILL_GUIDE` | Agent skill for driving Obscura |
| `tools/live-view.mjs` | file | `DEV_TOOL` | Live session viewer |

### Vendored source and CI

| Path | Kind | Tags | What it is |
|------|------|------|------------|
| `vendor/` | dir | `VENDORED_CRATE` | Excluded-workspace forks of dependencies |
| `vendor/taffy` | dir | `VENDORED_CRATE` | Layout engine source with project patches |
| `vendor/cosmic-text` | dir | `VENDORED_CRATE` | Text shaping source with project patches |
| `vendor/wreq-util` | dir | `VENDORED_CRATE` | Stealth transport support crate |
| `.github/workflows/` | dir | `CI_PIPELINE` | PR checks, docker, release, Windows packaging |
| `.github/workflows/release.yml` | file | `CI_PIPELINE`, `PACKAGING` | Tag-only release builds and archives |
| `.github/workflows/windows-package.yml` | file | `WINDOWS_PACKAGING`, `CI_PIPELINE` | Windows archive regression fixtures |
| `.github/CODEOWNERS` | file | `AGENT_GUIDE` | Review ownership |

### Iteration capsules

| Path | Kind | Tags | What it is |
|------|------|------|------------|
| `iterations/README.md` | file | `ITERATION_CAPSULE`, `TAG_DICTIONARY` | How capsules, tags and path maps work |
| `iterations/001-baseline/` | dir | `ITERATION_CAPSULE` | Baseline capsule |
| `iterations/001-baseline/ITERATION.md` | file | `ITERATION_CAPSULE` | What changed, base commit, verification |
| `iterations/001-baseline/DICTIONARY.md` | file | `TAG_DICTIONARY`, `PATH_MAP` | Dictionary for iteration 001 |
| `iterations/001-baseline/dictionary.json` | file | `TAG_DICTIONARY` | Machine-readable tags for iteration 001 |
| `iterations/002-capsule-automation/` | dir | `ITERATION_CAPSULE` | Capsule automation change set |
| `iterations/002-capsule-automation/ITERATION.md` | file | `ITERATION_CAPSULE` | What changed, base commit, verification |
| `iterations/002-capsule-automation/DICTIONARY.md` | file | `TAG_DICTIONARY`, `PATH_MAP` | This file (iteration 002) |
| `iterations/002-capsule-automation/dictionary.json` | file | `TAG_DICTIONARY` | Machine-readable tags for iteration 002 |

## Maintenance

1. Add or edit a tag in `dictionary.json` **and** this file in the same change.
2. Add a path row when a path appears; adjust rows when a path moves.
3. Copy the whole dictionary into the next capsule before editing it, so the
   previous capsule keeps describing the tree it was written for.
4. Keep definitions one sentence. If a definition needs a paragraph, it belongs
   in `docs/`, with the tag pointing at it.
5. Rebuild `dictionary.json` with `scripts/iterations/capsule.py dictionary`; the
   merge keeps hand-written definitions, so refine them there and rebuild again.
