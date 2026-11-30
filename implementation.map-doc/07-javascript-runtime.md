# 7. JavaScript Runtime (V8)

Primary sources: `crates/obscura-js/src/runtime.rs` (29,986 lines), `ops.rs` (10,639), `frame.rs`, `module_loader.rs`, `js/bootstrap.js` (20,674).

---

## 7.1 V8 integration

Obscura embeds V8 through `deno_core`/rusty_v8. There is **no Node.js** and no browser process.

### Startup snapshot

`crates/obscura-js/build.rs` compiles `js/bootstrap.js` and `js/indexed_db.js` into a V8 startup snapshot. `JsRuntime::new` is given `startup_snapshot: Some(SNAPSHOT)` and the `obscura_bootstrap` extension. A new isolate therefore restores a context that already contains:

- all DOM/HTML/JS interface constructors and prototypes;
- event dispatch;
- fetch/XHR/WebSocket shims;
- URL/URLSearchParams, TextEncoder/Decoder, streams;
- CSSOM, Canvas, WebCrypto surfaces;
- the op bridge (`Deno.core`-style internal object);
- IndexedDB JS layer.

This is why a 20k-line bootstrap does not cost 20k lines of parse time per page. Snapshot restoration is still measurable, but much cheaper than re-parsing.

### Isolate creation serialization

`with_base_url_and_proxy` uses two global mutexes (`ISOLATE_CREATE_LOCK`, `ISOLATE_CREATE_SECOND_LOCK`) and alternates between them after the first isolate. The first creation also sets the process-global ICU default locale to `en-US` and marks the V8 platform started.

**Why:** V8 platform/isolate creation has process-global initialization and snapshot-restoration interactions that must not race. Alternating locks allows two constructions to overlap in a controlled way after initialization while keeping the first one exclusive.

**Cost:** CDP connections and scrape workers are separate processes, so they do not contend. Within one process, pages created concurrently can serialize on isolate creation.

### Locale/timezone

- ICU default locale pinned to `en-US` to match `navigator.language`/`Accept-Language`.
- `TZ` pinned at CLI startup (`OBSCURA_TIMEZONE`, default `Europe/Berlin`) so `Date` and `Intl.DateTimeFormat` agree.

These are fingerprint-consistency measures; changing them affects stealth and tests.

---

## 7.2 `ObscuraJsRuntime` structure

```rust
pub struct ObscuraJsRuntime {
    state: Rc<RefCell<ObscuraState>>,       // DOM + page state
    object_store: HashMap<String, CdpObjectRecord>,
    evaluation_recipes: HashMap<String, String>,
    object_namespace: u128,
    cdp_context_id: i64,
    import_map: Rc<RefCell<ImportMap>>,
    module_load_activity: Arc<ModuleLoadActivity>,
    isolate_handle: IsolateHandle,           // for watchdogs
    watchdog_scope: Option<ExecutionScope>,
    heap_limit_state: Arc<HeapLimitState>,
    module_evaluations: HashMap<ModuleId, Result<(), String>>,
    loaded_module_specifiers: Rc<RefCell<Vec<String>>>,
    evaluated_module_specifiers: HashMap<String, Result<(), String>>,
    ops_handoff: Option<v8::Global<v8::Value>>,
    pending_cdp_evaluations: HashMap<String, v8::Global<v8::Value>>,
    js_runtime: JsRuntime,                   // declared last: drop order matters
}
```

`js_runtime` is deliberately last. Custom `Drop` enters the isolate and releases V8-backed fields; `OwnedIsolate` then performs the matching exit and disposal. Reordering fields would produce use-after-free/double-exit.

`state` is `Rc<RefCell<ObscuraState>>` because it is shared with ops and child realms on the same thread. It is not `Send`.

### `ObscuraState`

The state object carries:

- `dom: Option<DomTree>`;
- URL, encoding, content type, title, referrer, navigation timing;
- blocked URL patterns;
- cookie jar, localStorage, sessionStorage, IndexedDB;
- HTTP client and callbacks;
- stealth client;
- pending navigation/history traversal;
- interception sender/enabled/patterns/page id;
- binding calls, runtime events, console messages;
- network response bodies and order;
- fetched URLs (for `--dump assets`);
- pending frame work/messages;
- render resource requests and results;
- viewport, media preferences, animation sample;
- CDP object state.

It is the single mutable hub between Rust and the bootstrap. Most accessors borrow it for a short scope to avoid re-entrancy panics.

---

## 7.3 Realms and frames

A page has **one isolate** and **one main realm** (`v8::Context`). Child frames get additional realms in the same isolate:

- `create_realm_context()` restores a context from the snapshot (`from_snapshot(1)` then `from_snapshot(0)` fallback).
- `share_ops_with_realm` gives the new context the same native op object; native function objects are shareable across contexts in one isolate.
- `share_deno_context_state_with_realm` shares module/op state.
- `copy_identity_to_realm` copies origin/security token.
- `publish_frame_relationships` installs shared globals and the same-origin parent, top and frameElement relationships.
- `frame.rs` manages `FrameRealm`, frame navigation, messages and lifetime.

Frames are not separate threads or isolates. They share the page's event loop and V8 heap; a hostile frame can consume the page's CPU/heap. The source caps live frames and message queues via env vars:

- `OBSCURA_MAX_LIVE_FRAMES`
- `OBSCURA_FRAME_MESSAGE_QUEUE_ENTRIES`
- `OBSCURA_FRAME_MESSAGE_QUEUE_BYTES`

When the page navigates, `Page.init_js` clears `frames` before dropping `js`; otherwise realm handles would outlive the isolate. `release_detached_frames` and `forget_frame_references` clean up frame state after removal.

### Frame work queue

`Page.queue_pending_frames` stores `PendingFrameWork` (frame id, parent, URL, bytes) in a `VecDeque`. `run_next_pending_frame` creates the realm and runs scripts. `deliver_frame_messages` dispatches `postMessage` after the target realm exists. Limits: 64 documents / 32 MiB pending.

---

## 7.4 Native ops

`ops.rs` exposes **54 `#[op2]` functions** (97 distinct `op_*` identifiers including internal helpers) to JS. They fall into these groups:

| Group | Examples | Purpose |
|-------|----------|---------|
| DOM | `op_dom`, `op_dom_inner`, `op_shadow_*` | Query/mutate the arena |
| Fetch/network | `op_fetch_url`, `op_fetch_body`, `op_fetch_cancel_handle`, `op_abort_signal_state` | fetch/XHR, request cancellation |
| Cookies/storage | `op_get_cookies`, `op_set_cookie`, `op_local_storage`, `op_session_storage`, `op_storage_access`, `op_indexed_db`, `op_indexed_db_task` | Web storage and IDB |
| Frames | `op_connect_frame`, `op_post_frame_message`, `op_frame_*`, `op_initial_frame` | Cross-realm messaging |
| Layout | `op_computed_style`, `op_layout_geometry`, `op_layout_metrics`, `op_layout_hit_test`, `op_layout_caret*`, `op_element_scroll_*`, `op_check_visibility` | CSSOM/geometry |
| CSS | `op_css_supports`, `op_external_stylesheet_*`, `op_cssom_stylesheet_*`, `op_stylesheet_generation` | CSSOM and author sheets |
| Scripts | `op_execute_classic_script`, `op_script_mark_started`, `op_script_try_start`, `op_document_write` (bootstrap) | Parser/dynamic script scheduling |
| Events | `op_binding_called`, `op_console_msg`, `op_report_browser_exception`, `op_runtime_events_enabled` | CDP event bridge |
| Crypto | `op_subtle_*` (20 ops), `op_random_bytes` | WebCrypto |
| URL/text | `op_url_parse`, `op_url_resolve`, `op_url_set`, `op_url_encode_query`, `op_text_decode`, `op_encoding_for_label` | URL/encoding |
| Rendering | `op_begin_render_task`, `op_canvas_register_surface`, `op_canvas_paint_damage`, `op_image_metadata`, `op_load_image_metadata`, `op_set_dynamic_fonts`, `op_waapi_*` | Canvas, images, animations |
| Timing/tasks | `op_sleep`, `op_posted_task`, `op_posted_task_generation`, `op_async_runtime_available` | Timers and task queue |
| Misc | `op_navigate`, `op_history_traverse`, `op_scroll_to`, `op_scroll_offset`, `op_session_history`, `op_set_hovered`, `op_resize_observer_measurements`, `op_intersection_observer_measurements` | Page state |

### Op design constraints

- Ops are synchronous Rust functions called from V8. A long op blocks the isolate and cannot be pre-empted by Tokio.
- Ops that need async I/O use deno_core's async op mechanism; their futures run on the current-thread runtime.
- Ops wrap risky bodies in `catch_unwind` so a Rust panic becomes a JS exception instead of unwinding into V8's FFI frame (the workspace release profile keeps `panic = "unwind"` for this reason).
- Ops borrow `ObscuraState`; holding a borrow across a call back into JS causes a `RefCell` panic. This is why the code copies values out before executing scripts.

### `build_extension`

`ops.rs::build_extension()` declares the deno_core extension: op table, bootstrap JS, state initialization and the `ops_handoff` object. `ObscuraJsRuntime::new` takes the op table out of the global immediately (`take_ops_handoff`) so page script cannot reach native functions directly; child realms receive it explicitly.

---

## 7.5 Event loop

V8 has no event loop of its own. `deno_core::JsRuntime` provides `poll_event_loop`/`run_event_loop`, driven by Tokio timers, async ops and microtasks.

### Entry points

| Method | Behaviour |
|--------|-----------|
| `run_event_loop()` | Run to idle (deno_core future), then microtask checkpoint |
| `wait_for_event_loop_activity()` | Poll once; park on the runtime waker; return on wake or completion |
| `run_event_loop_bounded(ms)` | Cooperative turns until budget; watchdog for one unyielding turn |
| `run_event_loop_for_duration(ms)` | Fixed observation interval |
| `run_cooperative_event_loop_tick()` | One poll; yields to Tokio after a ready turn |
| `run_autonomous_event_loop_turn()` | One browser task for a live CDP page |
| `run_load_delaying_event_loop_tick()` | Only load-delaying work |
| `run_event_loop_until_quiescent()` | Adaptive settle with generation/network checks |

Every entry begins with `begin_javascript_task()` and a microtask checkpoint. `begin_javascript_task` updates task generation and may service render resources.

### Why cooperative turns

`JsRuntime::run_event_loop()` is a run-to-idle future. If a page keeps it continuously ready (rAF, zero-delay timers, streaming), Tokio never regains control to observe a timeout. Obscura polls once, yields, and re-polls; the watchdog remains as a backstop for a genuinely synchronous turn. This is a deliberate trade of a few scheduler wakeups for bounded latency and fairness.

### Timers and task queue

The bootstrap implements `setTimeout`/`setInterval`/`requestAnimationFrame`/`queueMicrotask` on top of:

- `op_sleep` (async timer);
- `op_posted_task` and `op_posted_task_generation` (task queue/generation);
- microtask checkpoints at task boundaries.

`next_pending_timeout_delay_ms` lets the runtime/CLI know when the next timer is due. `activity_generation` increments on observable DOM mutations so settle/capture can detect progress.

### Watchdogs

`cdp_watchdog.rs` arms a native thread that calls `IsolateHandle::terminate_execution()` after a budget. `WatchdogToken` stops it and reports whether it fired. `cancel_termination()` clears V8's termination flag before reusing the isolate.

- `arm_watchdog` is used around navigation, settle and screenshots.
- `arm_execution_watchdog` scopes a budget to the current synchronous entry.
- The CDP dispatcher arms one per command so a hung page cannot hold the connection's `v8_lock` forever.
- If the watchdog fires, the runtime may be left with a terminated execution; callers must cancel termination and usually treat the current task as failed.

### Heap limit recovery

`install_heap_limit_guard` registers a near-heap-limit callback. On approach:

1. record that the limit was hit;
2. terminate the current script;
3. temporarily raise the limit by 64 MiB (`HEAP_LIMIT_RECOVERY_HEADROOM_BYTES`) so V8 can unwind;
4. after the task, `recover_heap_limit` restores the original limit.

This turns an out-of-memory abort into a catchable JS error and keeps the worker alive. It is not a memory cap for the process; a page can still drive RSS high before V8 complains.

---

## 7.6 Script execution

### Classic scripts

`execute_classic_script`:

- checks the parser/dynamic script scheduler state (`op_script_try_start`, `op_script_mark_started`);
- compiles with an optional classic code cache (`CLASSIC_CODE_CACHE_BYTES = 32 MiB`);
- runs inside a `TryCatch`;
- reports uncaught exceptions to the runtime event queue;
- honors the script deadline/watchdog.

Code cache entries are keyed by source identity; repeated scripts on the same page can reuse compiled bytecode. Across navigations the runtime is recreated, so the cache must be process/runtime-scoped to survive (it is bounded at 32 MiB).

### Modules

`module_loader.rs` implements deno_core's `ModuleLoader`:

- resolves specifiers against the base URL and import map;
- fetches via the page HTTP client (proxy-aware);
- enforces module response caps;
- instantiates and evaluates;
- tracks `ModuleLoadActivity` for pending dynamic imports;
- records loaded/evaluated specifiers for idempotence.

`prepare_module` fetches/instantiates a graph but delays evaluation until the HTML scheduler's post-parse turn. `evaluate_prepared_module` evaluates it. `load_inline_module` handles `<script type="module">` inline code.

Module budget: `OBSCURA_MODULE_BUDGET_MS` and `OBSCURA_MODULE_HOSTCALL_GRACE_MS` bound module fetch/eval; `execute_scripts_with_module_budget` coordinates.

`module_evaluations` prevents double-evaluating the same `ModuleId` (deno_core asserts). `evaluated_module_specifiers` makes a dependency later seen as a top-level script a no-op.

### Dynamic scripts and `document.write`

The bootstrap maintains private queues for:

- parser-blocking scripts inserted by `document.write`;
- load-delaying connected scripts;
- ordinary dynamic scripts.

Rust queries them through hidden functions (`__obscura_hasPendingDynamicScripts`, etc.) rather than exposing the queues to page script. `take_document_write_inserted_script` is a native signal consumed by the parser driver.

### Evaluation APIs

| API | Use |
|-----|-----|
| `evaluate(expr)` | Sync value, JSON-serialized |
| `evaluate_script(name, src)` | Script with a name for errors |
| `evaluate_with_timeout(expr, dur)` | Watchdog-bounded |
| `evaluate_for_cdp(expr, await_promise, return_by_value)` | CDP `Runtime.evaluate` |
| `call_function_on_for_cdp` | CDP `Runtime.callFunctionOn` |
| `start_cdp_evaluation*` / `await_cdp_evaluation` | Non-blocking CDP path |
| `load_module` / `prepare_inline_module` | Modules |

CDP evaluations create a pending object `{done, rejected, value}`; if `awaitPromise`, an async IIFE awaits the value and fills it. This lets the dispatcher poll `has_ready_cdp_evaluations` without blocking the connection thread.

### Object store

`object_store` maps CDP object ids (`objectId`) to V8 globals/recipes. `object_namespace` includes the process id and a global counter to avoid collisions across workers. `release_object`, `release_object_group`, `take_cdp_object_state`/`restore_cdp_object_state` manage lifetime across runtime suspension (MCP tab switching).

---

## 7.7 Web platform surface in the bootstrap

The 20k-line bootstrap is effectively a small browser engine in JS. Major areas:

- **DOM/HTML**: wrappers, collections, reflected attributes, `innerHTML`, events, observers, ranges, traversal, forms, validation.
- **Fetch/XHR**: Request/Response/Headers, streams, AbortController, CORS/credentials/mode/referrer handling delegated to `op_fetch_url`.
- **URL/encoding**: URL, URLSearchParams, TextEncoder/Decoder, `atob`/`btoa`, charset labels.
- **Storage**: localStorage/sessionStorage, cookies (`document.cookie`), IndexedDB (separate JS file), StorageManager/estimate.
- **Crypto**: `crypto.getRandomValues`, `crypto.subtle` (digest, HMAC, AES-CBC/CTR/GCM/KW, HKDF, PBKDF2, JWK import/export).
- **Canvas**: 2D context with a Rust-backed surface; `op_canvas_register_surface`, `op_canvas_paint_damage`; capture reads the surface.
- **CSSOM**: `getComputedStyle`, stylesheet/rule objects, `CSS.supports`, media queries, custom properties.
- **Animation**: Web Animations API (`op_waapi_*`), `requestAnimationFrame`, CSS animation sampling.
- **Workers?** No separate worker threads; the surface is main-thread only.
- **WebSocket/EventSource**: implemented on the JS side with native fetch/stream primitives where supported.

This layer is a major source of CPU on JS-heavy pages. It is also where semantics bugs surface; the 642 `obscura-js` tests are concentrated here.

---

## 7.8 Teardown and suspension

- `Drop for ObscuraJsRuntime` enters the isolate, clears V8-backed fields, then disposes.
- `Page.init_js` drops frames before the runtime.
- MCP tab switching uses `Page.suspend_js`/`resume_js`: it takes the runtime and DOM out, preserves script-start ids, console messages and CDP object state, and rebuilds a runtime when the tab is reactivated. This avoids holding N isolates for N open tabs, at the cost of reconstruction latency on switch.
- CDP `Target.detachFromTarget`/page close drops the Page and its isolate.

Suspension is a key memory lever already present: an idle tab does not keep a V8 isolate. The reconstruction path must be kept semantically identical; it is covered by tests but is complex.

---

## 7.9 Runtime cost profile

| Cost | When | Scale |
|------|------|-------|
| Snapshot context restore | every navigation / tab resume | milliseconds per isolate |
| Bootstrap page init | every document | DOM globals, event listeners, UA-specific setup |
| Script compile/execute | page-dependent | can dominate |
| Op crossings | every DOM/property access | nanoseconds–microseconds each, but millions |
| Event-loop wakeups | timers/rAF/network | scheduler overhead |
| Heap growth/GC | page-dependent | V8 GC pauses |
| Module fetch/eval | SPAs | network + compile |
| Frame realms | per iframe | context restore each |
| Classic code cache | repeated scripts | up to 32 MiB |

The first two rows are the fixed overhead that a 4× CPU target must attack. The rest are page-dependent; wins there come from doing less work (lazy rendering, fewer resources) or from V8 flags, not from Obscura code alone.

---

## 7.10 V8 flags

`--v8-flags` passes raw flags to V8 (Chromium `--js-flags` syntax). `v8_flags.rs` records whether the platform has started and refuses late `set_v8_flags` calls that would abort the process.

The production docs recommend `--max-old-space-size` for JS-heavy pages and warn that `--optimize-for-size` implications can override a young-generation cap. Defaults are V8's; Obscura does not impose a heap cap beyond the near-limit recovery callback.

**Optimization caution:** V8 flags can change CPU/RAM trade-offs dramatically, but they are process-global and affect every page/connection in that worker. Measure with the real workload before changing defaults.
