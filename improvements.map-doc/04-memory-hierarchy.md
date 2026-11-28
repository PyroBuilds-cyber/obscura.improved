# 04 — Memory hierarchy, footprint and the Windows memory API

> **Purpose.** Quantify where Obscura's bytes live, what they cost to touch, and which levers reduce both footprint and traffic. Memory is the second axis of the 4× goal and the one most often traded away silently for speed.

---

## 1. The hierarchy on this machine

| Level | Size | Latency | Sustained bandwidth | Notes |
|---|---|---|---|---|
| Registers | ~256 B/core | 0 | issue-limited | 16 GPR + 32 vector |
| L1D | 32 KiB/core | 4–5 cycles (~1 ns) | ~100+ GB/s | 8-way, 64 B lines |
| L2 | 1 MiB/core | 14–18 cycles (~4 ns) | ~32–64 B/cycle | private |
| L3 | 16 MiB shared | 50–85 cycles (~15 ns) | tens of GB/s | shared across 6 cores |
| DRAM | 16 GB | 350–470 cycles (~90 ns) | **37.5 GB/s measured on a comparable Zen 4 laptop** | DDR5-5600 dual channel |
| NVMe | — | 50–100 µs | 3–7 GB/s sequential | page cache hides most |
| Network | — | 0.3–300 ms | link-dependent | see chapter 05 |

Two properties matter more than the rest:

1. **Latency has barely improved for two decades; bandwidth has.** A dependent pointer chase is stuck at ~11 M hops/s per thread. Sequential streams get prefetched at 10–30 GB/s.
2. **The laptop's DRAM roof is low.** 89.6 GB/s theoretical, ~37.5 GB/s measured single-core, ~38.8 GB/s all-core on comparable hardware. Adding cores does not add bandwidth; it divides it.

---

## 2. Footprint accounting for one page

A representative 1 MB HTML page with 10k nodes, 300 KB CSS, 1 MB JS and 2 MB images:

| Structure | Estimate | Notes |
|---|---|---|
| Raw HTML buffer | 1.0 MB | often retained for `--dump original` |
| Decoded DOM | 2.0–3.0 MB | ~200–300 B/node including strings |
| Attribute/class strings | 0.5–1.5 MB | heavily duplicated without interning |
| CSSOM rules | 0.5–1.0 MB | parsed selectors + declarations |
| Computed styles | 1.0–2.0 MB | ~100–200 B/node |
| Layout nodes | 0.5–1.5 MB | Taffy nodes + text runs |
| Display list | 0.2–1.0 MB | paint commands |
| Pixmap (1280×720×4) | 3.7 MB | one full frame |
| Image decode cache | up to 8 MB (bounded) | existing cap |
| V8 heap | 5–50 MB | page-dependent |
| Code cache | up to 32 MB per process | shared, bounded |
| **Total per page** | **~15–75 MB** | before worker/process overhead |

At 30 MB average and an 8 GB working budget, the memory-bound concurrency is ~260 pages. At 60 MB it is ~130. This is why per-page RSS is a throughput parameter, not a vanity metric.

For comparison: a measured idle Chrome article tab is **~76 MB RSS**; Site Isolation costs **9–13%** of total browser memory. Obscura's advantage is real but should be stated against that baseline, not against zero.

---

## 3. What costs bandwidth

Every stage that walks the tree pays for the bytes it touches. With 10k nodes:

| Operation | Bytes touched | Time at 37.5 GB/s | Time at 20 GB/s effective |
|---|---|---|---|
| Parse into arena | ~3 MB written + 1 MB read | 107 µs | 200 µs |
| Style recalc (all nodes) | 2 MB read + 1 MB write | 80 µs | 150 µs |
| Layout (all nodes) | 1.5 MB read + 1 MB write | 67 µs | 125 µs |
| Paint display list | 1 MB read + 3.7 MB write | 125 µs | 235 µs |
| PNG encode | 3.7 MB read + ~0.5 MB write | 112 µs | 210 µs |
| JSON serialize DOM | 2 MB read + 4 MB write (base64/escapes) | 160 µs | 300 µs |

These are **floors**, not predictions. Real code runs 3–10× above them because of branch misses, allocation and poor locality. But they show the shape: a full pipeline pass over a 10k-node page moves ~10 MB, which at best costs ~270 µs and in practice 5–30 ms. The gap is the optimization space.

**Corollary:** avoiding one full pass is worth more than micro-optimizing a pass. This is why lazy rendering, retained layout and damage rectangles dominate the lever list.

---

## 4. Strings are the hidden multiplier

HTML is a string-heavy format, and naive DOMs duplicate strings aggressively:

- Every element stores its tag name (often one of ~100 values).
- Every attribute stores a name (one of ~200 common values).
- Every `class` attribute stores a space-separated list that is re-split on every selector match.
- Text nodes store copies of source slices.
- CSS declarations store property names and values repeatedly.

A 10k-node page can easily hold **1–3 MB of duplicated string bytes** and pay 10–50 ns per comparison. Interning fixes all three costs:

| Technique | Effect |
|---|---|
| Tag/attribute name interning → `u16`/`u32` | comparisons become integer; memory per name drops to 2–4 B |
| Class-token interning → bitset or sorted `u32` list | selector match no longer splits strings |
| CSS property interning | declaration storage shrinks ~2× |
| `compact_str`/SSO for short text | avoids heap allocation for <24 B |
| Shared source buffer + spans | text nodes become `(start,len)` into the HTML buffer |

Expected: **20–40%** reduction in DOM+CSS memory, and **1.5–3×** faster selector matching. Both are measurable and low-risk if the interner is per-document.

---

## 5. V8 memory

V8's heap is the largest single consumer for JS-heavy pages. Relevant facts:

- **Pointer compression** reduces V8 heap size by **up to 43%** and renderer process memory by **up to 20%** on desktop. It is on by default in modern V8; verify the build enables it.
- **Embedded builtins** removed per-isolate copies of builtins and cut median V8 heap size by **19%**.
- **Lazy deserialization** saves >500 KB per tab on average.
- A fresh isolate costs a few MB (Cloudflare reports "a few megabytes" per isolate); a full context with the browser shim costs more.
- External strings and `ArrayBuffer` backing stores live outside the JS heap but inside RSS; large `fetch()` responses can double-count.

Levers:

1. **Reuse isolates across navigations** with a fresh context, not a fresh isolate. This is the big one but carries state-leak risk; see chapter 07.
2. **Bound the heap** per page (`--max-old-space-size`) and recycle the worker when exceeded. A runaway page should die, not swap.
3. **Drop the runtime after scrape** when the page is done, rather than holding it for the next URL.
4. **Avoid retaining response bodies** when only text is needed. The body cache is a memory multiplier.

---

## 6. Caches: useful, bounded, and sometimes counterproductive

Existing caches and their caps:

| Cache | Cap | Risk |
|---|---|---|
| Classic script code cache | 32 MiB / 64 entries, FIFO | eviction thrash on large sites |
| Image cache | 8 MiB / 64 entries | small for image-heavy pages |
| HTTP/resource cache | page/context scope | duplicate bodies across pages |
| DNS cache | removed after A/B (no win) | — |
| Response body retention | per-page | largest hidden cost |

Rules:

- Every cache needs a **hit-rate counter** and a **byte counter**. Without them, a cache is a leak with good PR.
- Prefer **cost-aware eviction** (retain entries whose recompute cost is high) over FIFO.
- Do not cache denials, errors or partial bodies.
- Bound by bytes, not entries; a 64-entry cache of 10 MB scripts is 640 MB.

The DNS result is instructive: a TTL cache measured **1.613 s vs 1.606 s**, paired median −1 ms, cache won 6/10. It was removed. The lesson is that a cache with a low hit rate and a per-lookup cost can be neutral or negative; measure before keeping.

---

## 7. Stacks, threads and virtual memory

The CLI reserves **512 MiB** of stack per main thread, and each CDP connection thread does the same. Virtual reservation is not resident memory, but it is not free either:

- Each thread has a TEB, guard page and committed stack growth (4 KB–64 KB increments).
- 128 CDP connections × 512 MiB = **64 GiB of virtual address space**; fine on 64-bit, but it complicates address-space layout and can interact badly with ASLR-heavy allocators.
- Deep recursion in HTML tree construction or selector matching can touch tens of MiB; 512 MiB is far more than needed.
- Large reservations fragment the VA space and make `VirtualAlloc` for large buffers (pixmaps, image decodes) harder to place contiguously.

**Recommendation:** 8–16 MiB reserve for ordinary threads, 64 MiB for the V8-owning thread if deep recursion is real, and a documented `SetThreadStackGuarantee` for the guard. Measure the high-water mark with `QueryThreadCycleTime` + stack probing before changing.

---

## 8. Windows memory APIs worth using

| API | Purpose | Caveat |
|---|---|---|
| `GetProcessMemoryInfo` / `PROCESS_MEMORY_COUNTERS_EX2` | Working set, private bytes, peak | cheap, per-process |
| `QueryWorkingSetEx` | Per-page residency and sharing | expensive; sampling only |
| `SetProcessWorkingSetSizeEx` | Bound working set | can cause thrash if too low |
| `EmptyWorkingSet` | Trim pages | hurts next-access latency |
| `DiscardVirtualMemory` | Drop pages, keep VA | data must be reconstructible |
| `OfferVirtualMemory` / `ReclaimVirtualMemory` | Page-file-backed cold storage | good for idle caches |
| `PrefetchVirtualMemory` | Batch prefetch | useful before a known walk |
| `VirtualAlloc2` | Place and align large allocations | powerful, easy to misuse |
| `MEM_LARGE_PAGES` (2 MiB) | TLB coverage | requires `SeLockMemoryPrivilege` (admin); not usable unprivileged |
| `CreateFileMapping` + `MapViewOfFile` | Shared/mapped files | good for code cache and binary assets |

Large pages are the classic 5–15% win for random-access workloads, but on Windows they require a privilege the application cannot grant itself. Do not design around them; mention them as an operator option, not a default.

**Memory compression** (Windows' built-in) helps when the system is under pressure but adds CPU. It is a safety net, not a strategy.

---

## 9. What the memory ceiling is

| Lever | Expected effect | Confidence |
|---|---|---|
| Intern strings / spans | −20–40% DOM+CSS bytes | High |
| Dense `Vec` instead of `HashMap<NodeId, T>` | −10–30% layout memory, faster walks | High |
| Arena per document | removes allocator metadata and fragmentation | High |
| Drop runtime after scrape | −5–50 MB per idle page | High |
| Isolate reuse with fresh context | avoids per-page isolate heap | Medium (risk) |
| Pointer compression (verify enabled) | −20–43% V8 heap | High if not already on |
| Bounded response bodies | −0.1–5 MB per page | High |
| Smaller stacks | VA and page-table savings, no RSS change | High |
| mimalloc/jemalloc | lower fragmentation over hours | Medium |
| 2 MiB pages | −5–15% TLB stalls | Low (privilege) |

Stacked realistic result: **1.5–2.5× lower RSS per page** and **1.2–1.6× lower peak RSS per worker**, with the largest wins on text-heavy pages where interning and body-dropping apply. A 4× memory reduction is possible only on pages that currently retain bodies and duplicate strings heavily; it is not a universal factor.

---

## 10. Measurement checklist

Before and after any memory change, record:

- Peak working set and private bytes per page (`PROCESS_MEMORY_COUNTERS_EX2`).
- Working set after N pages, not just one (leaks and fragmentation).
- V8 heap used/physical/external and isolate count.
- Cache bytes and hit rate for every cache.
- Number of committed stack pages per thread (high-water mark).
- Page faults per page (`GetProcessMemoryInfo` PageFaultCount).
- For 10 minutes of animation: peak RSS and growth rate.

A memory win that increases page faults or CPU by more than it saves in RSS is not a win. Report both sides.
