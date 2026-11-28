# 12. Storage and State

This document inventories every significant piece of mutable state, where it lives, how long it lives, and what it costs.

---

## 12.1 Ownership map

| State | Owner | Lifetime | Shared? |
|-------|-------|----------|---------|
| Cookie jar | `BrowserContext` (`Arc<CookieJar>`) | context | Pages in context |
| `localStorage` | `BrowserContext` (`Arc<OriginStorage>`) | context | Pages in context |
| `sessionStorage` | `Page` (`Arc<OriginStorage>`) | tab/page | Frames in page |
| IndexedDB | `BrowserContext` (`Arc<IndexedDbStorage>`) | context | Pages in context |
| DOM | `Page` → `ObscuraJsRuntime` | document | Frames (same isolate) |
| JS globals / realm | `ObscuraJsRuntime` | document | Frames? separate realms |
| History | `Page` + runtime mirror | tab | — |
| Network events | `Page` | navigation (cleared) | CDP/MCP |
| Response bodies | `Page` (`HashMap` + order) | navigation/session | CDP |
| Render resources | `ObscuraJsRuntime` / `RenderResourceCache` | document | prepared renders |
| CDP object store | `ObscuraJsRuntime` | runtime | CDP session |
| CDP DOM documents | `CdpContext` | connection | — |
| IO streams | `CdpContext` | connection | CDP |
| Screencast state | `CdpContext` | connection | — |
| Profile (UA/platform) | `BrowserContext` | process/context | pages |
| MCP tabs/refs/console | `BrowserState` | server | — |
| Persistence template | CDP server | process | connections |

The **context** is the sharing boundary for cookies/storage; the **page** is the sharing boundary for sessionStorage/history; the **runtime** is the sharing boundary for JS/DOM.

---

## 12.2 Cookies

`CookieJar` (per context) stores entries keyed by (name, domain, path) with:

- value, expiry, secure, httpOnly, sameSite, creation time;
- host-only flag;
- canonical domain/path.

Operations:

- parse `Set-Cookie` (including folded headers);
- build `Cookie` header for a URL with SameSite context;
- JS-visible subset (`document.cookie`);
- CDP get/set/delete/clear with scope;
- `save_to_file` / `load_from_file`;
- `copy_from` for context clones;
- filtered deletion for CDP.

Persistence file: `<storage_dir>/cookies.json`. It is written by `save_storage()`/`save_cookies()` after navigation and on graceful shutdown. Atomic replacement is used for localStorage; cookie save writes directly (the jar is small).

In CDP multi-connection mode, each connection records its initial jar, works on a clone, and on exit merges **only changed/deleted cookies** into the template under a mutex. Unchanged cookies cannot overwrite another connection's update.

**Cost:** cookie header construction happens per request; a jar with hundreds of cookies for a domain increases header bytes and CPU. There is no explicit per-domain count cap in the jar (browser limits are not enforced), so a hostile site can grow it until storage/memory limits.

---

## 12.3 `localStorage`

`OriginStorage` (in `obscura-js/src/ops.rs`) is a map of origin → ordered `(key, value)` entries.

Limits:

- 5 MiB per origin (`LOCAL_STORAGE_ORIGIN_LIMIT`);
- 32 MiB total (`LOCAL_STORAGE_TOTAL_LIMIT`);
- 256 origins (`LOCAL_STORAGE_ORIGIN_COUNT_LIMIT`).

Semantics:

- insertion order preserved for `key(i)`;
- writes update existing keys in place;
- deletes remove;
- `isolated_snapshot` clones for connection isolation;
- `merge_changes(initial, current)` applies deltas back to persistence;
- `load(origin, entries)` validates origin and budget.

Persistence:

```text
<storage_dir>/localStorage/<sanitized-origin>-<fnv64>.json
```

Each file:

```json
{"origin":"https://example.com","entries":[["key","value"]]}
```

Writes are atomic (`write_file_atomically`: temp file + rename). Only dirty origins are flushed; an origin that loses its last entry has its file removed. A failed write leaves the origin dirty for retry.

On load:

- reads are capped at 32 MiB per file;
- origin must parse and serialize to the exact stored origin, or be `file://`;
- over-budget/invalid entries are ignored with a warning.

`save_local_storage` runs after scripts during navigation and on graceful shutdown. This means a page that writes storage then crashes/navigates before the flush may lose data; the flush is at document boundaries, not per write.

---

## 12.4 `sessionStorage`

`OriginStorage` owned by `Page`, keyed by origin, in memory only. It survives runtime teardown on same-origin navigation but not tab close. Frames share the page's store (per spec, sessionStorage is per top-level browsing context + origin).

`Page::session_storage()` exposes it; `init_js` passes it to the runtime.

---

## 12.5 IndexedDB

`IndexedDbStorage` (in `obscura-js/src/indexed_db.rs`) is an in-memory implementation:

- max 64 MiB total (`MAX_BYTES`);
- max 1,024 handles/databases/openings/transactions (`MAX_HANDLES`);
- per-database schema/object stores/indexes;
- transactions, key ranges, cursors (JS layer in `indexed_db.js`);
- pending notifications polled by the runtime (`poll_indexed_db_notifications`);
- `IndexedDbOwner` tracks the page/document that owns a database so navigation can release it.

It is **not persisted** to disk in this snapshot. A restart loses IndexedDB. This is a documented capability gap, not an optimization target unless persistence is requested.

**Cost:** values are held as bytes/JS values; 64 MiB is a hard cap but a page can reach it. Transactions and cursors allocate.

---

## 12.6 Profiles

`profiles.rs` defines 8 Chrome UA/platform profiles:

- Chrome 143–146 on Windows/macOS;
- `user_agent`, `platform`, `ua_platform`, `ua_platform_version`.

Selection:

- `OBSCURA_PROFILE=<index>` pins one;
- `OBSCURA_ROTATE_PROFILE=1` picks randomly per context;
- default is profile 0.

Stealth mode uses its own UA/platform constants unless `--user-agent` overrides. Profile rotation is opt-in because rotating identity from one IP is itself a bot signal (source comment).

`BrowserContext` stores the resolved `user_agent`, `platform`, `ua_platform`, `ua_platform_version`; the HTTP client gets the UA; JS gets navigator values.

---

## 12.7 Response-body and network-event storage

`Page`:

- `network_events: Vec<NetworkEvent>` — cleared at navigation, appended per request;
- `response_bodies: HashMap<String, CachedNetworkResponseBody>`;
- `response_body_order: VecDeque<String>` — eviction order;
- `network_event_counter` — id generation;
- `MAX_JS_NETWORK_EVENTS = 4,096` for JS-originated events.

Body cache limits are env-configurable:

- `OBSCURA_NETWORK_BODY_BUFFER_ENTRIES`
- `OBSCURA_NETWORK_BODY_BUFFER_BYTES`

Bodies are stored raw (transport bytes) and decoded on read for DevTools. The main document body is stored even if no CDP client asks for it. This is a deliberate compatibility choice with a real memory cost.

CDP `IO` streams move large bodies out of the page cache into `IoStreamStore`, bounded by:

- `OBSCURA_IO_STREAM_MAX_ENTRIES`
- `OBSCURA_IO_STREAM_MAX_BYTES`

and evict oldest on overflow.

---

## 12.8 Render caches

| Cache | Limit | Scope |
|-------|------:|-------|
| `RenderResourceCache` images | 256 entries / 64 MiB | prepared render |
| HTML image requests | 16,384 | page |
| Web fonts | 8 entries / 64 MiB | render |
| Raster paint | 8 MiB / 64 entries / 2 MiB each | render |
| Stylesheet cache | 8 MiB source / 100k rules | render |
| Shaping templates | 64 templates / 256 chars | text |
| Overflow clip mask | 2 entries | paint |
| Selector cache | 256 | DOM |

These caches are per prepared render/page, not global. They explain why a render-heavy page can retain tens of MB after navigation if the `PreparedRender` is kept.

---

## 12.9 CLI/MCP state

- CLI `fetch` creates one context/page and exits; all state dies with the process.
- CLI `scrape` creates a fresh context/page per URL; workers recycle every 64 pages.
- MCP `BrowserState` keeps tabs, refs, console messages; tabs suspend their runtime when inactive.
- CDP `CdpContext` keeps pages, sessions, DOM documents, IO streams, screencasts; it dies with the connection.

---

## 12.10 Disk layout and budgets

```text
<storage_dir>/
├── cookies.json
└── localStorage/
    └── <origin>-<hash>.json
```

Expected sizes:

- cookies: KBs to low MBs;
- each localStorage origin: ≤5 MiB (JSON escaping can expand up to ~6×; loader allows 32 MiB file read);
- total localStorage: ≤32 MiB;
- no IndexedDB on disk;
- no HTTP cache on disk (memory only);
- screenshots/PDFs are written wherever the caller asks, not in the profile.

On Unix the storage directory is created with mode 0700; files inherit process umask. On Windows, ACLs are the user's default.

---

## 12.11 Cleanup and eviction

| Event | Cleanup |
|-------|---------|
| Navigation | DOM/runtime replaced; render resources retired; network events cleared; response bodies for prior doc dropped with Page? (bodies keyed per page, cleared on navigation) |
| Page close | Page dropped; runtime/frames/DOM freed |
| Connection close | CdpContext dropped; LocalSet/runtime dropped; allocator trim |
| Scrape worker recycle | process killed after 64 pages |
| CDP IO stream close | body freed |
| Response body overflow | oldest evicted |
| Storage over budget | write rejected (`QuotaExceededError` for IndexedDB; `OriginStorage` load rejects) |

Some state is intentionally **not** cleaned:

- `console_messages` in MCP grows unbounded;
- `network_events` can grow to thousands per page;
- cookie jar has no per-domain cap;
- `fetched_urls` capped at 16,384 (`MAX_FETCHED_URLS`).

These are candidates for bounded buffers in the optimization work.

---

## 12.12 Storage-related performance levers

1. **Do not persist or retain bodies by default.** Gate response-body storage on CDP/Network enablement.
2. **Share HTTP cache across scrape URLs.** Today each URL has a fresh context and cache, so common CSS/JS/images are re-downloaded.
3. **Reuse contexts with storage reset.** Preserve connection pool/TLS sessions while clearing cookies/localStorage between URLs.
4. **Bound MCP console/network buffers.**
5. **Compress persisted localStorage/cookies** if profile size matters; JSON is verbose.
6. **Avoid JSON escaping expansion** by storing values in a compact binary format.
7. **IndexedDB persistence** is a feature gap; if added, use a bounded on-disk format, not a giant JSON blob.
8. **Binary/profile size** is covered in [14-resource-map.md](14-resource-map.md) and [15-x4-optimization-levers.md](15-x4-optimization-levers.md).
