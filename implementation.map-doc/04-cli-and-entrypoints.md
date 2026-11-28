# 4. CLI and Entrypoints

Primary source: `crates/obscura-cli/src/main.rs` (3,415 lines), `worker.rs`, `pool.rs`, `batch.rs`.

---

## 4.1 Command surface

```text
obscura [GLOBAL OPTIONS] <COMMAND>

Commands:
  serve    Start a CDP server
  fetch    Fetch one URL (or a raw batch from a file)
  scrape   Fetch many URLs through worker processes
  mcp      Start the MCP server (stdio or HTTP)
```

If no subcommand is given, the CLI prints help/usage; there is no implicit server.

### Global options

| Option | Default | Applies to | Meaning |
|--------|---------|------------|---------|
| `-v, --verbose` | off | all | Debug logging |
| `-p, --port` | 9222 | serve | Public/listen port |
| `--proxy` | none / `OBSCURA_PROXY` | all | Upstream HTTP/SOCKS proxy |
| `--stealth` | off | all | Fingerprint consistency; with feature, TLS impersonation + tracker blocking |
| `--obey-robots` | off | fetch/scrape | Respect robots.txt |
| `--user-agent` | profile | all | UA override; subcommand value wins |
| `--storage-dir` | none | fetch/serve/mcp | Persistent cookies/localStorage |
| `--allow-private-network` | off | all | Permit loopback/RFC1918/link-local |
| `--v8-flags` | none | all | Raw V8 flags, applied before any isolate |

`--allow-private-network` is also mirrored into `OBSCURA_ALLOW_PRIVATE_NETWORK` so the JS fetch op sees it.

---

## 4.2 `serve`

```text
obscura serve [OPTIONS]
```

| Option | Default | Meaning |
|--------|---------|---------|
| `--host` | `127.0.0.1` | Bind address; `0.0.0.0` for containers |
| `--proxy` | none | Upstream proxy |
| `--user-agent` | profile | UA override |
| `--workers` | 1 | Number of child worker processes |
| `--max-connections` | 128 per worker | Live CDP connection cap; excess gets 503 |
| `--worker-max-connections` | off | Recycle a worker after N sessions |
| `--worker-max-rss` | off | Recycle above RSS MB (Linux) |
| `--worker-max-age` | off | Recycle after seconds |
| `--worker-drain-timeout` | 120 s | Grace for a replaced worker |
| `--ready-file` | none | Atomically publish bound address (requires `--workers 1`) |
| `--allow-file-access` | off | Permit CDP clients to navigate to `file://` |
| `--storage-dir` | none | Persistent profile |
| `--font-dir` | none | Recursively load fonts (render build) |
| `--quiet` | off | Suppress logs |

### Single-worker path

Calls:

```rust
obscura_cdp::start_with_serve_options_limit_and_ready_file(
    port, host, proxy, stealth, user_agent,
    allow_file_access, storage_dir,
    allow_private_network, max_connections, ready_file.as_deref()
)
```

The CDP server builds a context template, binds, prints a banner, optionally writes the ready file after V8 is initialized, and accepts connections. See [10-cdp-server.md](10-cdp-server.md).

### Multi-worker path

`run_multi_worker_serve`:

1. binds the public port;
2. spawns N child `obscura` processes on private ports (passing proxy via `OBSCURA_PROXY` to avoid credentials in argv);
3. waits for readiness;
4. proxies TCP round-robin;
5. supervises recycling and drain;
6. forwards shutdown.

`--worker-max-*` requires `--workers > 1`; `--worker-max-rss` warns and is ignored outside Linux.

### Security defaults

- Loopback bind unless explicitly overridden.
- `file://` disabled for CDP clients unless `--allow-file-access`.
- SSRF private-network blocking unless `--allow-private-network`.
- Optional token/origin checks via `OBSCURA_CDP_TOKEN`/`OBSCURA_CDP_ALLOWED_ORIGINS`.

---

## 4.3 `fetch`

```text
obscura fetch [OPTIONS] [URL]
```

| Option | Default | Meaning |
|--------|---------|---------|
| `url` | required unless `--file` | Target |
| `--dump` | html | `html`, `text`, `links`, `markdown`, `original`, `assets`, `cookies` |
| `--file` | none | Newline-delimited URLs; raw batch mode |
| `--concurrency` | 1 | Batch concurrency (only with `--file`) |
| `--selector` | none | Wait for selector after settle |
| `--wait` | adaptive, cap 5 s | Post-load settle; explicit value is fixed seconds |
| `--timeout` | 30 s | Navigation/eval timeout |
| `--wait-until` | `load` | `load`, `domcontentloaded`, `networkidle0`, `networkidle2` |
| `--user-agent` | profile | UA override |
| `--eval`, `-e` | none | Evaluate JS after load/settle |
| `--output`, `-o` | stdout | Output file |
| `--quiet`, `-q` | off | Suppress progress |
| `--storage-dir` | none | Persistent profile |
| `--screenshot`, `-s` | none | PNG output (render build; single URL only) |

### `run_fetch` flow

1. **`--dump original` short-circuits.** `fetch_original_bytes` performs a raw HTTP request and writes bytes verbatim. No context, page, DOM or JS. This is the fastest path and the right one for binary payloads.
2. Build `BrowserContext` with `with_storage_and_network`.
3. Set `obey_robots`; enable file access (local CLI is trusted for its own files).
4. Create `Page("fetch-page")`; align its navigation timeout with `--timeout`.
5. If screenshotting, set the viewport from `OBSCURA_SHOT_W/H` (default 1280×720) **before navigation** so responsive JS sees the capture size.
6. Install a **process hard-timeout daemon**:
   ```text
   hard = timeout + wait × settle_passes + 10 s
   ```
   On expiry, print an error and `process::exit(124)`. This is the only defence against a synchronous native op that ignores Tokio/V8 termination.
7. `tokio::time::timeout(timeout, page.navigate_with_wait(...))`.
8. `settle_page(wait, fixed)`.
9. Optional `--eval`:
   - bare eval (no selector/dump/screenshot) returns the value immediately;
   - eval combined with capture/dump/selector runs, then settles again so async work can mutate the DOM.
10. Optional `--selector`: wait up to `wait` seconds.
11. Optional screenshot: prepare resources, settle, capture PNG, write.
12. Dump:
    - `html`: `outer_html` of `<html>` or `inner_html` of document;
    - `text`: `body.text_content` (or document);
    - `links`: `<a>` hrefs resolved against base URL, with text;
    - `markdown`: JS/bootstrap HTML→Markdown converter;
    - `assets`: static selectors + JS-fetched URLs, NDJSON;
    - `cookies`: cookie jar contents;
    - `original`: raw bytes.
13. `context.save_storage()` before returning (cookies/localStorage).

### Batch `fetch --file`

- Reads URLs, skipping blanks/`#` comments; `-` means stdin.
- Only `--dump original` is allowed.
- `run_batch_fetch` uses bounded concurrency and prints one JSON status line per URL.
- URLs and results are held in memory; concurrency bounds active requests, not total input size.
- Rendering/DOM batch work belongs to `scrape`.

### Dump formats

| Format | Data source | Allocates |
|--------|-------------|-----------|
| `html` | DOM serialization | Full subtree string |
| `text` | `text_content` | Full text string |
| `links` | DOM query + URL join | Vec of lines |
| `markdown` | Bootstrap converter | HTML + Markdown strings |
| `assets` | DOM selectors + `fetched_urls` | NDJSON lines |
| `cookies` | Cookie jar | Serialized list |
| `original` | HTTP bytes | Body buffer only |

---

## 4.4 `scrape`

```text
obscura scrape [OPTIONS] <URLS>...
```

| Option | Default | Meaning |
|--------|---------|---------|
| `urls` | at least 1 | Targets |
| `--eval`, `-e` | none | JS expression evaluated on each page |
| `--concurrency` | 10 | Worker processes / in-flight URLs |
| `--format` | `json` | `json` or text |
| `--timeout` | 60 s | Per-URL worker timeout |
| `--quiet`, `-q` | off | Suppress progress |

### Execution

1. Reject empty input.
2. Locate `obscura-worker` beside the CLI binary; fail with a build hint if absent.
3. Create `ScrapePool` with `min(concurrency, urls)` workers, spawning them **concurrently** via `std::thread::scope`.
4. `batch::run_bounded` keeps `concurrency` futures alive, preserving input order.
5. For each URL:
   - acquire a worker (pop from pool or spawn a replacement);
   - send `{"cmd":"navigate","url":...,"lazyJs":...}`;
   - optional `{"cmd":"evaluate","expression":...}`;
   - on success, or on a complete `errorKind: navigation|protocol` response, increment
     `served`; if `served >= 64`, terminate the worker, else release it. A page-level
     error does not poison the process;
   - on stdin/stdout/EOF/malformed-response failure, terminate the worker and retry
     the URL once on a fresh worker, bounded by the task deadline;
   - on timeout, terminate the worker and fail the URL with `timeout`; do not retry.
6. Shut down remaining workers gracefully (5 s), then kill.
7. Emit JSON summary:
   ```json
   {
     "total_urls": 40,
     "concurrency": 4,
     "total_time_ms": 4910,
     "avg_time_ms": 122.75,
     "results": [{"url": "...", "title": "...", "eval": null, "time_ms": 912, "worker": 3}]
   }
   ```

### Worker protocol

`obscura-worker` reads newline-delimited JSON from stdin and writes one JSON line per command to stdout. Commands:

| Command | Result |
|---------|--------|
| `navigate {url, waitUntil?, lazyJs?}` | `{title, url, status}`; reuses the worker's context/page, replaces the document |
| `navigate` failure | `{ok:false, error, errorKind:"navigation"}`; worker remains usable |
| `evaluate {expression}` | JSON value; awaits promises with a 30 s cap |
| `title` | current title |
| `dump_html` | serialized HTML |
| `dump_text` | body/document text |
| `shutdown` | exits |

`waitUntil` is a strict enum: `load`, `domcontentloaded`, `networkidle0`, `networkidle2`; an unknown value is a parse error, not a silent fallback. A malformed command returns `errorKind: "protocol"` and the worker continues.

A worker keeps one context/page for its lifetime. Same-origin cookies and localStorage
persist across navigations; page globals reset with the document. Isolation is between
worker processes, not between sequential URLs in one worker. Each scrape worker also
owns a Windows kill-on-close job object, so dropping the pool terminates the worker and
its descendants; assignment failure logs a warning and falls back to `kill_on_drop`.

### Why workers, not tasks

V8 is `!Send`, and scrape needs isolation between URLs. Child processes give:

- independent allocators/V8 heaps that can be killed;
- no shared cookie/storage state;
- crash containment;
- linear scaling with cores.

The cost is process startup (~80 MB binary mapping + V8 init) and a fresh document per URL. Recycling at 64 pages trades that against unbounded RSS growth.

---

## 4.5 `mcp`

```text
obscura mcp [--http] [--host 127.0.0.1] [--port 3000] [--proxy URL] [--user-agent UA] [--font-dir DIR]
```

- Without `--http`: MCP JSON-RPC over stdio.
- With `--http`: HTTP POST + SSE transport on host/port.
- `--font-dir` loads fonts before first render.
- Security via `OBSCURA_MCP_TOKEN` and `OBSCURA_MCP_ALLOWED_ORIGINS`.

See [11-mcp-server.md](11-mcp-server.md).

---

## 4.6 Startup sequence and environment

Before dispatch, `run_cli`:

1. parses clap args;
2. pins `TZ` (unless set) to `Europe/Berlin` or `OBSCURA_TIMEZONE`;
3. initializes tracing (quiet commands get a quieter filter);
4. applies `--v8-flags`;
5. mirrors `--allow-private-network` to the environment.

`merge_user_agent` lets a subcommand `--user-agent` override the global one. `merge_proxy` prefers the subcommand value, then global, then `OBSCURA_PROXY`.

### Quiet behaviour

`--quiet` suppresses progress/banners but not actual output. It also changes the log filter, which matters when debugging because warnings from page scripts may be hidden.

### Exit behaviour

- Normal success: 0.
- Argument/setup errors: non-zero via `anyhow`.
- Hard timeout: `process::exit(124)` from the daemon thread.
- Broken pipe on output is handled explicitly (`tests/broken_pipe.rs`) rather than panicking.

---

## 4.7 Command-to-resource map

| Command | Processes | V8 isolates | Dominant costs |
|---------|-----------|-------------|----------------|
| `fetch --dump original` | 1 | 0 | Network, body buffer |
| `fetch` (DOM) | 1 | 1 per navigation | Parse, isolate, scripts, optional render |
| `fetch --screenshot` | 1 | 1 | Above + layout/paint/PNG |
| `fetch --file` | 1 | 0 | Network concurrency, held results |
| `scrape` | 1 + C | 1 per URL, recycled process every 64 | Process start, context+isolate, parse/scripts |
| `serve` | 1 or N | per page, suspended on tab switch | Isolates, threads, protocol serialization |
| `mcp` | 1 | per active tab | Isolates, snapshots, screenshots |

This table is the basis for the per-surface optimization priorities in [15-x4-optimization-levers.md](15-x4-optimization-levers.md).
