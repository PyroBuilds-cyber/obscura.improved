# Preserved drivers

These are the exact scripts used for the recorded runs. Most were copied from the
workspace `.tmp` directory; `real_lazy_ab.py` and `real_lazy_parity.py` were authored in
the tracker and run from there. They contain absolute workspace paths from the machine
that ran them; adjust those paths if re-running elsewhere.

| Script | Used for |
|---|---|
| `bench_profile.ps1` | Windows Job Object wall/CPU/peak-commit harness used by the 40-URL real set and the exploratory runs |
| `bench_driver.py` | Driver imported by the phase-specific wrappers; warms builds/configs, invokes `bench_profile.ps1`, parses scrape JSON |
| `bench_ab_clean.py` | Phase 1.1 render-intent A/B: baseline vs current, 40-URL c4 corpus, 3 repeats |
| `bench_ab_c4.py` | Same corpus/config wrapper used during the render-intent work |
| `render_intent_ab.py` | Local slow-image/slow-font fixture; 5 runs each at intent 1/0 |
| `https_crawl_ab.py` | Corrected HTTPS 16-page / 48-request crawl; c1/c2; HEAD vs pooled-per-nav vs no-pool-per-nav; 6 rounds |
| `pool_ab.py` | Initial 12-URL keepalive accepts/wall run; later invalidated |
| `lazy_js_ab.py` | 24-page lazy-vs-eager wall A/B; c1/c4; 4 rounds |
| `lazy_js_profile.py` | 96-page lazy-vs-eager process-tree profile; wall/CPU/peak RSS; c1/c4; 4 rounds |
| `lazy_js_parity.py` | Fetch/scrape output parity for lazy vs eager on static, scripted, HTML, Markdown and eval fixtures |
| `real_lazy_ab.py` | Real static/SSR A/B: 5/7 rounds at c1/c4; current default is the 12-page set, overridden by `REAL_AB_CORPUS`, `REAL_AB_OUT`, `REAL_AB_ROUNDS`; process-tree wall/CPU/RSS and embedded parity |
| `real_lazy_parity.py` | Dedicated `fetch --dump markdown` SHA-256 parity for the real corpus, with one retry per mismatched pair |
| `audit_dom_ab.py` | Issue-audit DOM A/B: 96 local fixture pages, 7 rounds at c1; pre-audit vs current; process-tree wall/CPU/RSS and functional marker gate |

`bench_profile.ps1` samples the root working set every 100 ms and queries the Job Object
after exit. `lazy_js_profile.py` samples the whole process tree every 10 ms for CPU and
RSS; the two memory metrics are not interchangeable.
