# Experiment 04 — Build, PGO, BOLT, Target CPU, Allocator

## Hypothesis

The shipped `release-dist` profile is size-optimized. Switching to `opt-level=3` and adding PGO
reduces CPU across the corpus; BOLT and an allocator add smaller, workload-dependent gains.

## Baseline

- `Cargo.toml:69–74`: `release-dist` = `opt-level="s"`, fat LTO, CGU 1, strip.
- `.github/workflows/release.yml:90–137` builds `--profile release-dist`.
- `panic="unwind"` is required by the `catch_unwind` op boundary; do not change it.
- No global allocator was found; `serve` tunes glibc (`server.rs:808–839`).

## Part A — `opt-level`

Build two binaries from the same commit:

```bash
# control: current profile
cargo build --release --profile release-dist -p obscura-cli --bins --features render

# candidate: opt-level 3 with the same LTO/CGU/strip
# (temporarily set opt-level = 3 in a local profile or via a copied profile)
```

Measure the corpus with `hyperfine`, interleaved, 10 runs. Record binary size too. A size increase is
acceptable if speed improves; keep a `release-small` profile if distribution size matters.

**Acceptance:** ≥3% median CPU improvement, or no regression and a clear reason to keep speed
settings.

---

## Part B — PGO

### Build outline

```bash
# 1. instrumented build
RUSTFLAGS="-Cprofile-generate=/tmp/obscura-pgo" \
  cargo build --release --profile release-dist -p obscura-cli --bins --features render

# 2. train on the corpus (local fixture server + crawl + screenshot + screencast)
#    run the instrumented binary with representative flags

# 3. merge
llvm-profdata merge -o /tmp/obscura-pgo/merged.profdata /tmp/obscura-pgo

# 4. optimized build
RUSTFLAGS="-Cprofile-use=/tmp/obscura-pgo/merged.profdata -Cllvm-args=-pgo-warn-missing-function" \
  cargo build --release --profile release-dist -p obscura-cli --bins --features render
```

Use the toolchain's `llvm-profdata` (match the LLVM version used by rustc). If `cargo-pgo` is
available, it can automate this; the repository should still document the raw commands.

### Training corpus

Use the matrix in [methodology.md](../methodology.md), with separate runs for:

- navigation/scrape;
- rendering/screenshot;
- screencast/animation;
- module-heavy pages.

Do not train only on one page. A profile that overfits a fixture can regress other workloads.

### Metrics

- Corpus wall time, user/system CPU, instructions/cycles (`perf stat`).
- Binary size, build time.
- Correctness gates; PGO must not change behavior.

**Acceptance:** ≥5% CPU improvement on the corpus median; reproducible build script; no correctness
regression. Keep PGO for release tags/nightlies, not every PR, if build time is material.

---

## Part C — BOLT (optional, Linux)

After PGO:

```bash
# outline; exact flags depend on the LLVM BOLT version
llvm-bolt <binary> -o <binary>.bolt \
  --data=<profile> --reorder-blocks=ext-tsp --reorder-functions=hfsort \
  --split-functions --split-all-cold --split-eh --icf=1
```

Requirements:

- Linux x86-64 only unless the other platforms are proven.
- A representative profile; same caveat as PGO.
- Keep a non-BOLT binary as fallback.
- Measure binary size and startup; BOLT can move cold code and change layout.

**Acceptance:** 2–4% wall-time improvement, no correctness/startup regression. Reject if within
noise.

---

## Part D — `target-cpu` / SIMD

Build a separate artifact for modern x86:

```bash
RUSTFLAGS="-C target-cpu=x86-64-v3" \
  cargo build --release --profile release-dist -p obscura-cli --bins --features render
```

Test rendering/screenshot/screencast on a CPU with AVX2. Do not make this the default unless the
supported platform matrix guarantees AVX2. tiny-skia does not do runtime CPU detection; a wrong
binary can crash with an illegal instruction. `fast_image_resize` does runtime dispatch.

**Acceptance:** measurable raster win; documented CPU requirement; baseline artifact still shipped.

---

## Part E — Allocator

Try mimalloc or jemalloc behind a feature/global allocator in a branch:

```rust
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
```

Measure:

- crawl throughput/p95;
- peak RSS after 50/500 pages;
- long-running `serve` RSS;
- allocator-related crashes/leaks;
- interaction with `serve`'s `mallopt`/`malloc_trim` (re-evaluate those calls).

External reference: mimalloc v3 beat glibc/jemalloc by 3–14% in one Rust workload
([oxc](https://github.com/oxc-project/tsrs/blob/main/notes/perf-build-level.md)). This is not
Obscura evidence.

**Acceptance:** ≥3% throughput or a clear RSS reduction, with a clean soak. If neutral, keep the
system allocator.

---

## Expected / decision

| Lever | Expected | Effort | Risk |
|-------|----------|--------|------|
| `opt-level=3` | 0–10% CPU | S | Low |
| PGO | 5–15% CPU | M | Low–Med |
| BOLT | 2–4% Linux | M–L | Med |
| `target-cpu=v3` | Raster-only | S–M | Med (portability) |
| mimalloc/jemalloc | 3–14% in some workloads | S–M | Low–Med |

Do not add the percentages. Measure each against the same baseline; keep only what wins.
