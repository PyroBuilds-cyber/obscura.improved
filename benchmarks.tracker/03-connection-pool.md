# 3. Connection/session pool benchmarks

**Outcome:** the public `ConnectionPool` / `with_shared_pool` API and the
per-navigation worker rebuild were **reverted**. The short version: true HEAD already
reused one TCP connection per worker, so the pool removed no accepts and produced no
wall/CPU gain; the earlier 12→1 result compared against an intermediate build that rebuilt
the context per navigation, which was itself the regression.

The history is kept because deleting the invalidated result would hide how the conclusion
was reached.

## Initial 12-URL keepalive

### Method

- 12 same-origin URLs served by `pool_fixture.py` over plain HTTP/1.1 keep-alive.
- `concurrency=1`.
- 3 rounds; baseline `.tmp/pool-baseline` (intermediate build) vs
  `.tmp/pool-current` (pooled per-navigation build).
- Metrics: accepted TCP connections (server-side counter), wall, reported scrape
  `total_time_ms`; 12/12 titles and zero errors required.
- Driver: `scripts/pool_ab.py`; log: `data/phase-2.3-keepalive-12.log`.

### Initial result

| Build | Accepts | Warm wall | Reported |
|---|---:|---:|---:|
| Baseline (intermediate) | 12 every round | 137 ms, 135 ms | 124/122 ms |
| Pooled per-navigation | 1 every round | 122 ms, 130 ms (first 1.051 s) | 109/116 ms |

The first current round’s 1.051 s is a cold outlier; later rounds are the comparison.

### Why it was invalidated

A fresh-eyes review found that the baseline was **not true HEAD**. It rebuilt
`BrowserContext` and `Page` for every navigation, so it could not reuse the HTTP client.
True HEAD already kept one context/page per pooled worker and therefore one
`reqwest::Client`; a direct worker probe showed **1 TCP accept across two navigations**
with cookies/localStorage preserved and JS globals reset. The 12→1 number measured the
cost of the intermediate rebuild, not a benefit over HEAD. The pool code was removed and
the worker’s one-session-per-process semantics restored.

This is why the set is marked **superseded**.

## Corrected HTTPS crawl

### Corpus and fixture

- 16 same-origin pages, each with a document + CSS + JS = **48 requests**.
- Local HTTPS fixture using a locally generated CA certificate (`SSL_CERT_FILE` points at
  the CA). This exercises TLS keep-alive, not just plain HTTP.
- `concurrency` 1 and 2.
- Three builds:
  - `head`: `.tmp/pool-baseline-head` (true HEAD, one context/page per worker);
  - `pooled_pernav`: `.tmp/pool-current` (pooled connection but rebuilt context/page per
    navigation);
  - `nopool_pernav`: `.tmp/pool-baseline` (rebuilds context/page and does not reuse the
    connection).
- **6 interleaved measured rounds after 1 warmup round**. Each round runs all builds at
  c1/c2 in a rotated/reversed order.
- Driver: `scripts/https_crawl_ab.py`; raw:
  `data/phase-2.3-connection-pool-https.json`.
- Metrics: accepted TLS connections, HTTP requests, wall, CPU across the process tree,
  reported `total_time_ms`, process count; 16/16 titles and zero errors required.

### Result (medians of 6 rounds)

| Build | c1 accepts | c1 wall | c1 CPU | c2 accepts | c2 wall | c2 CPU |
|---|---:|---:|---:|---:|---:|---:|
| HEAD | 1 | **0.3581 s** | **0.1797 s** | 2 | **0.2753 s** | **0.1641 s** |
| Pooled per-navigation | 1 | 0.3705 s | 0.1797 s | 2 | 0.2909 s | 0.1562 s |
| No-pool per-navigation | 16 | 0.3990 s | 0.1797 s | 16 | 0.2928 s | 0.1875 s |

A clean rerun after filtering stale-PID CPU samples (documented in the live log) gave
HEAD c1/c2 wall 0.358/0.275 s, CPU 0.180/0.164 s; pooled 0.371/0.291 s, CPU 0.180/0.156 s;
no-pool 0.399/0.293 s. The conclusion is unchanged.

### Arithmetic and conclusion

Against true HEAD:

- c1 wall: `(0.3581 - 0.3705) / 0.3581 = -3.5%` — the pooled build is **slower**;
- c2 wall: `(0.2753 - 0.2909) / 0.2753 = -5.7%` — slower;
- accepts are identical (1 at c1, 2 at c2);
- CPU is within noise, slightly lower for the pooled build at c2 but not enough to matter.

The no-pool build’s 16 accepts show what the rebuild costs. The pool only restores reuse
that the rebuild destroyed. **Verdict: reverted, not justified.** There is no connection-
pool speedup to report.

## What this does not test

- Different proxy exits or fingerprint profiles: the pool must never cross those; not
  exercised here.
- HTTP/2 or HTTP/3 multiplexing: the fixture is HTTPS/1.1.
- Wide-area TLS session resumption: local CA only.
