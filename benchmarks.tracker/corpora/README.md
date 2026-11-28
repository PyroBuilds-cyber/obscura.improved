# Tracked corpora

## `real-40.txt`

40 lines, **four unique public URLs repeated ten times**:

```text
https://example.com/
https://en.wikipedia.org/wiki/Web_scraping
https://news.ycombinator.com/
https://www.rust-lang.org/
```

Used by the Phase 1.1 render-intent real-corpus run at c4. The repetition reduces
origin/DNS noise; it does not make the set forty independent websites.

## `real-12.txt`

12 lines, the same four URLs repeated three times. Used by the early 12-URL connection-pool
keepalive run and by the exploratory driver defaults.

## Static 96-page fixture

There is no fixed URL file because the port is assigned when the fixture starts. The
driver generates:

```text
http://127.0.0.1:<port>/page?n=0 ... ?n=95
```

The server returns one script-free, frame-free HTML document with title `pool` and 256
padded characters. See `scripts/lazy_js_profile.py` and `scripts/lazy_js_ab.py`.

## Real static/SSR run

The corpus for `06-real-static-ssr-ab.md` is written by its driver after the pages are
checked; it is stored alongside that report when the run completes.
