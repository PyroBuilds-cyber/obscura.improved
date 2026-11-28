# 11 — Orchestration and the operating system

> **Purpose.** The engine can be fast per page and still lose on a crawl. This chapter covers the execution-unit choice, pool sizing, Windows scheduling and I/O behaviour, and the concurrency math that decides throughput.

---

## 1. Execution units and what they cost

| Unit | Creation cost | Isolation | Memory | Notes |
|---|---|---|---|---|
| Process | 1–3 ms warm | strongest (VA, handles, crash) | 20–80 MB | image + V8 + heap |
| Thread | 50–200 µs | none (shared heap) | 1–8 MB stack committed | |
| V8 isolate | 1–3 ms | heap + global | few MB | one per thread (not `Send`) |
| V8 context | 0.1–1 ms | global object | ~100 KB–1 MB | shares isolate heap |
| Tokio task | ~1 µs | none | ~100 B | cooperative |
| Fiber/coroutine | ~0.1 µs | none | ~4–16 KB | not used by Tokio |

The current design uses a process per worker, a thread per CDP connection, a current-thread Tokio runtime plus `LocalSet` per V8-owning thread, and one isolate per page. That is a defensible default: it isolates crashes and keeps V8's `!Send` constraint local.

The cost is that every page pays isolate creation unless the worker reuses it. A pool of warm workers with fresh isolates per page is the middle ground; isolate reuse with a fresh context is the aggressive option (chapter 07).

---

## 2. Why `LocalSet`

V8 handles are `!Send`. A future that holds a `v8::Global` or calls into V8 cannot move between threads. Tokio's multi-thread runtime may migrate tasks, so the runtime must be `current_thread` with a `LocalSet`, or the V8 work must be confined to a dedicated thread with a channel.

Consequences:

- One V8-owning thread per isolate (or per group of isolates).
- Blocking V8 execution stalls that thread's event loop; the watchdog thread exists because `tokio::time::timeout` cannot preempt synchronous V8 work.
- Parallelism across pages requires multiple threads/processes, not just multiple tasks.

This is an architectural constraint, not a tuning knob. Any plan that assumes "just use Tokio multi-thread" is wrong.

---

## 3. Pool sizing

Using Little's Law:

```
concurrency = throughput × latency
```

| Workload | Latency | Target | Concurrency |
|---|---|---|---|
| Local fixtures | 6 ms | 500/s | 3 |
| Local fixtures | 6 ms | 2,000/s | 12 |
| Regional pages | 120 ms | 100/s | 12 |
| Regional pages | 120 ms | 500/s | 60 |
| Global pages | 400 ms | 100/s | 40 |

CPU-bound pages cap concurrency at ~cores × 1.5 (SMT); network-bound pages cap at sockets/memory. The pool should be sized by the **minimum of the three** and adjusted per workload class.

A fixed `--concurrency` is a footgun. Better: a target in-flight count with additive-increase/multiplicative-decrease on latency, or a simple two-tier scheme (CPU pool = cores, I/O pool = 4× cores) with a shared semaphore.

---

## 4. Windows scheduling

| Control | Effect | Use |
|---|---|---|
| Priority class | CPU share under contention | `NORMAL` for workers, `BELOW_NORMAL` for background |
| Thread priority | Per-thread share | avoid `TIME_CRITICAL` |
| EcoQoS (`PROCESS_POWER_THROTTLING_EXECUTION_SPEED`) | Lower power, lower clock | background crawls |
| `SetThreadAffinityMask` | Pin to cores | rare; can hurt |
| `SetThreadIdealProcessor` | Hint | mild benefit |
| `timeBeginPeriod(1)` | 1 ms timer resolution | only while needed; costs power |
| MMCSS | Multimedia scheduling | not relevant |
| Job objects | Memory/CPU limits, kill-on-close | worker supervision |

On a 6-core/12-thread laptop, the scheduler will happily migrate threads and share SMT siblings. For a latency-sensitive engine, pinning the V8 thread and its I/O thread to different physical cores can reduce jitter, but it also reduces flexibility. Measure tail latency before and after; do not pin by default.

**Power:** sustained all-core load will hit the laptop's power/thermal limit and downclock. A 6-core AVX-512 workload may run at 3.5–4.0 GHz rather than 4.3. Benchmark on AC power, with a fixed power plan, and record the effective clock (`QueryThreadCycleTime` / `% Processor Performance`).

---

## 5. Windows I/O

| Mechanism | Batching | Notes |
|---|---|---|
| Blocking `ReadFile`/`WSARecv` | none | one syscall per op |
| Overlapped + IOCP | none per op; completion queue | one syscall per submission and dequeue |
| Registered I/O (RIO) | yes | network only, rarely adopted |
| `GetQueuedCompletionStatusEx` | batch dequeue | reduces wakeups |
| `PrefetchVirtualMemory` | batch prefetch | helps known walks |
| Memory-mapped files | page faults | good for read-only assets |

Unlike Linux's `io_uring`, Windows has no shared-ring submission for sockets. Every `WSARecv` is a syscall. The practical consequence:

- Prefer **fewer, larger** reads (16–64 KB) over many small ones.
- Use **vectored I/O** (`WSABUF` arrays) to avoid copies.
- Batch completions with `GetQueuedCompletionStatusEx`.
- Avoid one connection per tiny request; reuse.

At ~1 µs per syscall, 1,000 syscalls/page × 140 pages = 140 ms. That is a measurable fraction of a local crawl.

---

## 6. Memory and process limits

- **Job objects** can cap committed memory, CPU time and process count; use them to kill runaway workers.
- **`SetProcessWorkingSetSizeEx`** bounds the working set but can cause thrashing.
- **`EmptyWorkingSet`** trims pages; useful before idle, harmful before work.
- **Stack reservation**: 512 MiB per thread is excessive; see chapter 04.
- **Handle leaks**: each page opens sockets, files and events; a recycled worker must close them. Monitor handle count per worker.

A worker that leaks 100 handles/page will hit the 16M handle limit after 160k pages, but will hit practical limits much sooner. Recycle at 64 pages is a blunt but effective mitigation; a handle audit is better.

---

## 7. Observability on Windows

| Tool | What it gives |
|---|---|
| ETW + WPA | CPU sampling, file/network I/O, context switches, ready threads |
| `GetProcessTimes` | user/kernel CPU per process |
| `QueryThreadCycleTime` | per-thread cycles (includes some wait) |
| `QueryProcessCycleTime` | per-process cycles |
| `GetProcessMemoryInfo` | working set, private bytes, page faults |
| `Get-Counter` / `typeperf` | system counters |
| `powercfg /energy` | power/thermal issues |
| `PresentMon` | frame presentation (GPU path) |
| `Tracy` / `samply` / `puffin` | instrumentation/profiling |
| `cargo flamegraph` (ETW backend) | CPU flame graphs |

`perf` is not available; ETW is the substitute. Build a script that captures a trace around a crawl and summarizes per-phase CPU, I/O and context switches. Without it, every tuning claim is a guess.

---

## 8. Scrape architecture: current and target

**Current:** a `ScrapePool` starts N workers, each a separate `obscura-worker` process. Each URL gets a fresh `BrowserContext`/`Page`; a worker recycles after 64 pages. Parallel startup is already implemented.

**Target:**

1. **Shared resolver** across workers (already implemented as an SSRF-aware resolver; extend to a pool-level cache if measured).
2. **Connection pool per worker**, keyed by origin + proxy + TLS config; reuse across URLs.
3. **Warm isolate per worker**, fresh context per URL; opt-in isolate reuse behind a flag.
4. **Adaptive concurrency** based on p95 latency and RSS.
5. **Backpressure**: a bounded queue; when full, slow the producer rather than spawning more workers.
6. **Supervision**: job object per worker, restart on crash, handle-leak alarm.
7. **Phase telemetry** per URL, aggregated by the pool.

Expected: **1.5–2.5×** crawl wall time from connection reuse alone on multi-URL-per-host crawls; **1.5–2×** on local crawls from isolate reuse; **1.2–1.5×** from adaptive concurrency under variable latency.

---

## 9. The orchestration ceiling

| Dimension | Current | Best engineering | Floor |
|---|---|---|---|
| Process spawn | 1–3 ms | 0 (pool) | ~0.2 ms |
| Isolate create | 1–3 ms | 0.2 ms (context reuse) | ~0.1 ms |
| Context switch | 2–5 µs | fewer switches | ~1 µs |
| Syscall | ~1 µs | fewer, larger ops | ~0.3 µs |
| Pool efficiency | 50–70% | 85–90% | queueing limit |
| Crawl throughput | measured | 1.5–3× | network/CPU min |

Orchestration is where the **local** 4× lives: a 5.7 ms page with 3 ms of process/isolate overhead can approach 2 ms with a warm pool and no per-page V8. On a 123 ms remote page, the same work saves 2.4% and is invisible. State the target workload before claiming the gain.
