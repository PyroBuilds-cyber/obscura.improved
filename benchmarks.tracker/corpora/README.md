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

## Real static/SSR runs

### `real-static-ssr-stable11.json` / `.txt` — primary

11 unique public URLs, 6 script-free static documents and 5 server-rendered pages with
scripts. The order is interleaved static/SSR so c4 workers do not all initialize V8
before reaching a static page. `https://nextjs.org/` is excluded from this primary set
because its own `time_ms` ranged 0.75-7.22 s across modes and rounds; see the report.

### `real-static-ssr.json` / `.txt` — sensitivity

12 unique public URLs, the same 11 plus `https://nextjs.org/`. This is the first full
set, retained with its 5-round result. It is not the primary claim because the nextjs
outlier dominates whole-run wall time.

The JSON rows record the delivered byte count, `<script>`/frame/refresh counts and the
`lazy_eligible` flag. HTML counts came from the raw bytes returned to `curl` before the
run; the browser gate also treats a script, frame or meta refresh as requiring eager JS.
The 96-page local fixture remains separate because it is synthetic.
