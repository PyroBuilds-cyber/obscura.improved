# 10 — Storage, binary size and startup

> **Purpose.** Obscura ships as a 99 MB executable and starts a worker per crawl. This chapter bounds the cost of getting the code and its data into memory, keeping state on disk, and paying for persistence.

---

## 1. What is in the binary

| Component | Estimated size | Notes |
|---|---|---|
| V8 (with snapshot) | 30–50 MB | largest single object |
| ICU data | 20–30 MB | only if full ICU is linked |
| Rust code + monomorphized generics | 15–30 MB | 205k lines, heavy generics |
| BoringSSL/OpenSSL (stealth) | 3–8 MB | feature-dependent |
| Fonts / assets | 1–5 MB | rendering build |
| Debug/symbol info | 0–30 MB | stripped in release? verify |

Measured artifacts:

- `obscura.exe`: **99,039,232 B** (94.5 MiB)
- `obscura-worker.exe`: **83,105,792 B** (79.3 MiB)

At a 2 GB/s cold read, the image costs **47 ms / 40 ms**; warm from page cache, **5–10 ms**. At 140 URLs with one process each, that is 6.6 s of pure image reading — which is why the worker pool mattered.

---

## 2. Size reduction levers

| Lever | Expected saving | Risk |
|---|---|---|
| `strip = "symbols"` | 5–30 MB | loses backtraces unless `.pdb` kept |
| `opt-level = "s"` for cold crates | 5–15% | slower hot loops |
| Fat LTO + CGU 1 | 5–15% | longer build |
| `panic = "abort"` | 5–10% | **forbidden** (needs unwind) |
| `build-std` with `panic_immediate_abort` | 5–15% | **conflicts with catch_unwind** |
| Replace full ICU with `icu4x` subsets | 10–20 MB | locale coverage |
| Feature-gate stealth/render | 5–30 MB | separate binaries |
| Compress embedded assets | 1–5 MB | decode cost at startup |
| `cargo-bloat` / `twiggy` audit | finds 1–10 MB of accidental monomorphization | none |

The realistic target is **40–55 MB** for the main binary and **30–40 MB** for the worker, a **~2×** reduction. That halves cold image read and improves cache behaviour, but it does not by itself make pages faster; it makes *starting* faster.

`panic = "unwind"` is load-bearing: `op_dom` catches panics so they cannot unwind into V8's FFI frame. Any size optimization that changes it is a correctness regression.

---

## 3. Windows image loading

When `CreateProcess` runs:

1. The loader maps the PE sections.
2. If ASLR relocated the image, it applies base relocations (proportional to the number of relocations, which grows with code size).
3. It resolves imports and loads dependent DLLs (`kernel32`, `user32`, `ws2_32`, `bcrypt`, `d3d12`/`vulkan` if GPU).
4. TLS callbacks and static initializers run.
5. Control Flow Guard and other mitigations are applied.
6. The entry point runs; Rust's runtime initializes; V8 initializes; the snapshot deserializes.

Each step costs:

| Step | Cost |
|---|---|
| `CreateProcess` (warm) | 1–3 ms |
| Image mapping + relocations | 1–10 ms (size-dependent) |
| DLL loading | 1–5 ms |
| Defender scan | 0–50 ms (first run; can be excluded by the operator) |
| Rust/V8 init | 1–5 ms |
| Snapshot deserialize | ~2 ms |

A warm start is therefore **5–15 ms**; a cold first run can be **50–150 ms**. The worker pool amortizes all of it.

Levers:

- **Delay-load** non-critical DLLs (GPU, printing).
- **Reduce imports** (feature-gate stealth/crypto).
- **Merge sections** where the linker allows.
- **Prefetch the image** with `PrefetchVirtualMemory` before a worker burst.
- **Keep the binary on a local SSD**, not a network share.
- Do not fight Defender; document an exclusion for the binary directory as an operator choice.

---

## 4. Startup budget

For a worker process:

| Stage | Cost | Lever |
|---|---|---|
| Process create + image | 2–8 ms | size, delay-load |
| Runtime init | 0.5–2 ms | minimal statics |
| V8 platform + isolate | 1–3 ms | snapshot, shared platform |
| Snapshot deserialize | ~2 ms | already minimal |
| Bootstrap shim evaluation | 1–5 ms | code cache, smaller shim |
| First navigation setup | 0.5–2 ms | pool |
| **Total** | **5–20 ms** | |

At 5.7 ms per local URL, startup is most of the page. A pool that keeps workers alive for 64 pages amortizes it to ~0.1 ms/page.

The remaining startup levers are:

1. **Compile the bootstrap shim into the snapshot** so it is not evaluated per isolate.
2. **Code-cache the shim** if snapshot embedding is impractical.
3. **Share the V8 platform** (worker threads, allocator) across isolates in a process.
4. **Avoid ICU initialization** unless the page needs it.

---

## 5. On-disk state

| State | Format | Write pattern | Cost |
|---|---|---|---|
| Cookies | SQLite or JSON | per navigation | fsync 0.1–10 ms |
| localStorage | SQLite | per mutation | batched |
| IndexedDB | custom/SQLite | per transaction | fsync |
| HTTP cache | files/SQLite | per response | write amplification |
| Code cache | files | per script | 1–10 ms |
| Profiles | directory | per session | copy cost |

The dominant cost is **fsync**. On NVMe, a flush is 0.1–1 ms; on a busy device or with `FILE_FLAG_WRITE_THROUGH`, 1–10 ms. A page that writes cookies on every request can spend more time in storage than in parsing.

Rules:

1. **Batch writes** at navigation end, not per mutation.
2. **Use WAL mode** for SQLite and checkpoint periodically.
3. **Never fsync the HTTP cache**; it is reconstructible.
4. **Keep the profile in memory** for scrape runs that do not need persistence.
5. **Content-address** code cache entries to avoid duplicates.

SQLite vs alternatives for embedded state:

| Engine | Read | Write | Notes |
|---|---|---|---|
| SQLite (WAL) | fast | fast, single writer | mature, SQL |
| redb | fast | fast | pure Rust, MVCC |
| sled | fast | fast | pure Rust, heavier |
| fjall | fast | fast | LSM, good write throughput |
| RocksDB | fast | fast | C++ dependency, compaction cost |

For Obscura's small state (cookies, localStorage), SQLite in WAL mode is the pragmatic choice; the existing implementation already uses it. Do not migrate for performance without a measured bottleneck.

---

## 6. Filesystem effects

- NTFS cluster size is 4 KB by default; a 1 KB code-cache entry costs 4 KB on disk.
- Many small files fragment the MFT and slow directory enumeration.
- A single SQLite file or a small number of append-only logs is friendlier than thousands of cache files.
- `FILE_FLAG_DELETE_ON_CLOSE` and memory-mapped files reduce cleanup cost.
- Antivirus filters every write; cache directories should be excluded by the operator.

Storage is rarely the bottleneck for a browser, but it is the bottleneck for **cold start** and **profile load**. A 10k-file profile directory can take 100+ ms to enumerate on Windows; a single database takes 1–5 ms.

---

## 7. The storage/startup ceiling

| Dimension | Current | Best engineering | Floor |
|---|---|---|---|
| Binary size | 99 MB | 40–50 MB | code + V8 + data |
| Cold image read | 47 ms | 20 ms | 40 MB / 2 GB/s |
| Warm start | 5–15 ms | 2–5 ms | loader + V8 |
| Worker amortized start | ~2 ms/URL | ~0.05 ms/URL | pool |
| Cookie write | 0.1–10 ms | <0.1 ms batched | fsync |
| Profile load | 10–100 ms | 1–5 ms | one DB |

The startup axis is one of the few where **4× is straightforward**: pooling plus a smaller binary plus a compiled shim can take a 10 ms start to 2.5 ms. It is also the axis with the least effect on real-site wall time, because 10 ms disappears inside a 120 ms page.

---

## 8. Measurement

- Binary size by section (`dumpbin /headers`, `llvm-size`, `cargo-bloat`).
- Cold start: first run after `EmptyStandbyList` or a reboot; warm start: repeated runs.
- `CreateProcess` to first navigation, measured with `QueryPerformanceCounter` in the parent.
- Image read bytes and time (ETW file I/O).
- Profile load: files opened, bytes read, time.
- fsync count and time per page.

Report cold and warm separately. A warm-start benchmark that reuses the page cache is not a startup benchmark.
