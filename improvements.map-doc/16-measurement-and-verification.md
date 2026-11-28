# 16 — Measurement and verification on Windows

> **Purpose.** Every claim in this dossier is only as good as the measurement behind it. This chapter specifies how to measure each dimension on this laptop, how to avoid the standard traps, and which correctness gates a performance change must pass.

---

## 1. Why browser benchmarking lies

| Trap | What happens | Defence |
|---|---|---|
| Readiness mismatch | A change returns earlier from `load` with a less complete page | Measure DOM/content/screenshot state, not just timestamps |
| Warm caches | Same URL/process hits V8, DNS, connection and image caches | Separate cold and warm runs; flush between cold runs |
| Process startup in the wrong place | Pool looks faster because the benchmark spawns per iteration | Measure startup separately; keep it constant across A/B |
| Single-run noise | Background tasks, thermal boost, Defender | 10+ runs, interleaved, medians and distributions |
| Thermal throttling | First runs boost, later runs throttle | Fixed power plan, AC power, record effective clock |
| WAN variance | Remote latency swamps the change | Loopback fixtures for engine work; WAN only for network work |
| Microbenchmark myopia | A faster DOM op is invisible if the page waits on network | Profile the whole page first |
| Memory-for-speed | Bigger caches/semi-space improve speed and raise RSS | Report both; cap the trade |
| Portability | `znver4`/PGO builds are not representative of other machines | Ship baseline + tuned variants; record flags |

---

## 2. Windows tooling

| Need | Tool | Notes |
|---|---|---|
| CPU sampling | ETW + Windows Performance Analyzer | `wpr -start CPU -filemode`, `wpa` |
| Flame graphs | `cargo flamegraph` (ETW), `samply`, `Tracy`, `puffin` | instrumentation for precise phases |
| Per-process CPU | `GetProcessTimes` | user + kernel, cheap |
| Per-thread cycles | `QueryThreadCycleTime` | includes some wait; compare relatively |
| Memory | `GetProcessMemoryInfo`, `PROCESS_MEMORY_COUNTERS_EX2` | working set, private, peak, faults |
| Working-set detail | `QueryWorkingSetEx` | sampling only; expensive |
| System counters | `Get-Counter`, `typeperf` | CPU, disk, network |
| Power/thermal | `powercfg /energy`, `powercfg /batteryreport` | throttling evidence |
| Frame presentation | PresentMon | GPU path |
| GPU counters | AMD uProf / NVIDIA Nsight | vendor-specific |
| Syscalls/IO | ETW File I/O, Network | per-op latency and counts |
| Context switches | ETW CSwitch | ready/blocked analysis |

There is no `perf`; ETW is the substitute. Build one script that captures a trace around a crawl and emits a summary: CPU by module, I/O bytes, context switches, page faults, effective clock.

---

## 3. Harness design

```
bench/
  corpus/            # local fixtures served on loopback
  run.py             # one command, JSON output
  analyse.py         # medians, CIs, paired tests
  baselines/         # committed baseline JSON per commit
```

Requirements:

1. **One command per corpus**, with `--runs`, `--warmup`, `--json-out`.
2. **Interleaved A/B/A/B**, not all A then all B.
3. **At least 10 measured runs** after 2 warmups; 30 for noisy WAN tests.
4. **Fixed environment**: AC power, high-performance plan, no other workloads, fixed viewport, fixed settle policy.
5. **Record raw samples**, not just summaries.
6. **Record effective clock** and peak RSS per run.
7. **Fail loudly** if a navigation did not succeed or produced a blank page.

Statistics:

- Report median, p95, min/max, and the full sample.
- Use a paired test (Wilcoxon signed-rank) or bootstrap CI on the median difference.
- A change is interesting only when the CI excludes zero and the distributions separate.
- The noise floor on this class of machine is roughly ±10%; do not chase 3% wins.

---

## 4. Per-dimension recipes

### 4.1 CPU time

- `GetProcessTimes` before/after each page; sum user + kernel.
- ETW sampling for attribution; phase timers for the breakdown.
- Report CPU per page and CPU per byte.
- Watch for CPU that moves to another thread (worker, GC, compiler); measure the process, not the thread.

### 4.2 Wall time

- `QueryPerformanceCounter` around the whole navigation and around each phase.
- Separate `domcontentloaded`, `load`, `networkidle`, and "output ready".
- For crawls, measure from first submit to last completion, including pool startup.

### 4.3 Memory

- `PROCESS_MEMORY_COUNTERS_EX2` after each page and at peak.
- Working set after N pages (leak detection).
- Page faults per page.
- V8 heap statistics (used/physical/external) if exposed.
- Cache bytes and hit rate.

### 4.4 Network

- Per request: DNS, connect, TLS, TTFB, transfer, bytes, protocol, reused (bool).
- Use a local server with controlled latency (`tc` is Linux; on Windows use a proxy or a fixture server with `Thread.Sleep`/delays).
- For WAN, record the route and RTT; do not compare across days.

### 4.5 Storage

- Count and time `fsync`/`FlushFileBuffers`.
- Measure profile load: files opened, bytes read, time.
- Measure cold vs warm image read (drop the standby list or reboot for cold).

### 4.6 Rendering

- Pixel diff against a baseline at 1× and 2× DPR.
- Separate layout, paint, encode times.
- For screencast: frames/s, dropped frames, bytes/frame, CPU/frame.
- Use deterministic fixtures and a fixed animation clock.

### 4.7 CDP/MCP

- Per method: p50/p95/p99 latency, bytes, queue wait.
- Distinguish handler time from transport time.
- Measure with one client and with multiple concurrent clients.

---

## 5. Correctness gates

A performance change is not accepted unless:

1. **Focused tests** for the changed subsystem pass in release mode.
2. **`cargo nextest run --release --features render --no-fail-fast`** passes.
   (`cargo test` runs the whole binary in one process and breaks the one-isolate-per-process assumption; use nextest.)
3. **Obstacle course 33/33** on the companion benchmark repo.
4. **WPT conformance** reported as subtest pass %, not whole-file pass.
5. **Render parity** on the fixture corpus at 1× and 2× DPR; no unintended pixel changes.
6. **CDP contract** for affected domains: ordering, events, error codes, backpressure.
7. **Security invariants**: SSRF checks, origin/cookie partitioning, no cross-document state leakage.
8. **Memory bound**: no unbounded cache; eviction verified under a large page.
9. **Panic safety**: no unwind into V8; `op_dom` still catches.
10. **Watchdog**: a runaway script still terminates; the CLI hard deadline still fires.

Performance tests are not a substitute for these. Never weaken an assertion to make a benchmark pass.

---

## 6. Instrumentation sketch

A phase timer that is zero-cost when disabled:

```rust
#[cfg(feature = "phase-timing")]
macro_rules! phase {
    ($name:literal, $body:block) => {{
        let t = std::time::Instant::now();
        let r = $body;
        eprintln!("phase={} us={}", $name, t.elapsed().as_micros());
        r
    }};
}
#[cfg(not(feature = "phase-timing"))]
macro_rules! phase { ($name:literal, $body:block) => { $body } }
```

For production, emit one structured line per page behind `OBSCURA_PHASE_TIMING=1`, aggregate offline, and keep the code out of the hot path when disabled. Do not leave counters in release builds without a feature gate.

---

## 7. Reporting template

```
commit:
build:            release / release-dist, features, RUSTFLAGS, PGO/BOLT
machine:          CPU, cores, RAM, OS build, power plan
corpus:           name, size, locality
readiness:        dcl / load / networkidle / output-ready
runs:             N warmup + M measured, interleaved
wall:             median / p95 / min / max
cpu:              user / kernel / per page
memory:           peak RSS, RSS after N pages, faults
network:          bytes, connections, handshakes, protocol
correctness:      tests, obstacle course, pixel diff
verdict:          accept / revise / reject
```

Store the raw JSON next to the note. If it cannot be reproduced from the note, it is not evidence.

---

## 8. What "verified" means in this dossier

- **Verified**: a controlled measurement on named hardware, or a normative specification.
- **Supported**: a peer-reviewed mechanism or a production system's reported result.
- **Inference**: the mechanism is sound and the numbers are plausible for Obscura, but not measured here.
- **Hypothesis**: a proposed experiment.

No Obscura number in this dossier is labelled verified unless it comes from the prior measured baselines. Everything else is a projection and must be replaced by a measurement before it is used to justify a release.
