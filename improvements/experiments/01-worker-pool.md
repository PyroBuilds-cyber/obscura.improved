# Experiment 01 — Persistent Worker Pool

## Hypothesis

Reusing `obscura-worker` processes for multiple URLs improves `scrape` throughput and p95 latency by
removing per-URL process/V8/font startup, without changing per-document isolation.

## Current behavior

`run_parallel_scrape` spawns a new worker for each URL, sends `navigate` (+ optional `evaluate`),
then sends `shutdown` and waits (`crates/obscura-cli/src/main.rs:2045–2200`). The worker already
supports multiple commands over one stdin/stdout and reuses one `Page`
(`crates/obscura-cli/src/worker.rs:8–190`). `Page::navigate` resets the runtime/document, so process
reuse is not document reuse.

## Design sketch

```text
workers = [spawn_worker() for _ in 0..concurrency]
queue = urls
in_flight = map worker -> url

while queue or in_flight:
    worker = next_idle_worker()
    url = queue.pop()
    send(worker, {"cmd":"navigate", "url":url, "waitUntil": ...})
    when response arrives:
        optionally send evaluate
        record result
        if worker is poisoned or page_count >= recycle_after:
            shutdown/respawn
        else:
            mark idle
```

Implementation notes:

- Keep one in-flight URL per worker; do not multiplex.
- Use the existing line-delimited JSON protocol, but add a request ID or a strict per-worker
  request/response state machine so a late response cannot be attributed to the next URL.
- Set env (`OBSCURA_PROXY`, stealth, robots, UA) once at spawn.
- On timeout: kill the worker and respawn; do not reuse a process with a possibly hung V8 isolate.
- On protocol error: log the raw line, respawn.
- Cap total pages per worker to bound leaks/fragmentation; measure the right value.
- Preserve output order by URL index, not completion order, if the CLI contract requires it.

## Protocol

1. Baseline `scrape` on `crawl-50` and `crawl-500` at concurrency 1, 2, 4, 8.
2. Run pooled version with the same corpus/concurrency.
3. Interleave A/B/A/B, 10 runs, 2 warmups.
4. Record wall time, pages/sec, p50/p95 per URL, peak RSS, process count, crashes/restarts.
5. Repeat with one heavy page and one hanging page to test recycling.

Suggested command shape (verify the exact flags with `obscura scrape --help`):

```bash
hyperfine --warmup 2 --runs 10 --export-json crawl.json \
  './target/release/obscura scrape --concurrency 4 --input urls.txt'
```

For cold-start isolation, drop OS caches only if the host is dedicated; otherwise report warm/cold
separately.

## Acceptance criteria

- ≥20% pages/sec improvement on `crawl-50` at concurrency 4, or a clear p95 improvement if
  throughput is network-bound.
- No cross-URL state leakage: cookies/storage/DOM/JS globals must match the per-process baseline.
- A hanging or crashing page cannot take down the pool permanently.
- Peak RSS stays within the agreed budget at the target concurrency.

## Risks / open questions

- Worker stdout can contain tracing/warnings; ensure only protocol lines are parsed. The worker
  configures tracing to stderr, but verify.
- The current `scrape` result includes a `worker` index; a pool must report a stable worker ID.
- Per-URL timeouts currently bound the whole child; a pooled worker needs a per-request timeout and
  a kill path.
- `Page` reuse across navigations is already tested; confirm storage/session isolation with a
  two-URL fixture that sets a cookie/global/localStorage.

## Expected

High on many small/medium pages; low on large SPAs. The win is process startup + warm process-wide
caches, not per-page V8 isolate creation.
