# 17. Complete File and Symbol Index

Snapshot: 2026-11-27 working tree. **197 Rust files.** Line numbers are anchors, not stable APIs.

---

## 17.1 `obscura-browser` — 13 files

| File | Responsibility |
|------|----------------|
| `src/lib.rs` | Crate exports; `Page`, `BrowserContext`, PDF/accessibility re-exports |
| `src/page.rs` | 12,703-line page engine: navigation, JS lifecycle, frames, scripts, screenshots, events, history |
| `src/context.rs` | `BrowserContext`, cookie/localStorage/IDB ownership, persistence |
| `src/pdf.rs` | PDF generation, page raster limits |
| `src/accessibility.rs` | Accessibility tree and name computation |
| `src/lifecycle.rs` | `LifecycleState`, `WaitUntil`, navigation timing types |
| `src/profiles.rs` | 8 Chrome UA/platform profiles + selection |
| `src/idle_deadline.rs` | Adaptive settle/idle deadlines |
| `src/fork_virtual_url.rs` | Forked child virtual URL handling |
| `tests/binary_fetch_body.rs` | Binary response body handling |
| `tests/input_accept.rs` | Input `accept` semantics |
| `tests/partial_document.rs` | Partial document retention |
| `tests/unhandled_rejection.rs` | Unhandled promise rejection behavior |

### Key symbols (`page.rs`)

| Symbol | Anchor |
|--------|--------|
| `struct Page` | 253 |
| `impl Page` | 1103 |
| `Page::new` | 1104 |
| `init_js` | 1989 |
| `fetch_stylesheets` | 2136 |
| `execute_scripts` | 2366 |
| `navigate` / `navigate_with_wait` | 3284 / 3289 |
| `within_navigation_deadline` | 3321 |
| `retain_interrupted_document` | 3349 |
| `settle` | 3397 |
| `navigate_with_wait_post_inner` | 3679 |
| `navigate_single` | 3768 |
| `wait_for_network_idle_until` | 4096 |
| `build_document_frames` | 4170 |
| `prepare_screenshot_resources` | 4444 |
| `screenshot*` | 4489+ |
| `evaluate*` | 4758+ |
| `record_network_event_inner` | 5060 |
| `suspend_js` / `resume_js` | 5176 / 5222 |
| `Drop for Page` | 5468 |

---

## 17.2 `obscura-cdp` — 76 files

### Source root (8)

| File | Responsibility |
|------|----------------|
| `src/lib.rs` | Public exports, `DEFAULT_MAX_CONNECTIONS` |
| `src/server.rs` | Listener, security, connection threads, processor, interception, screencast |
| `src/dispatch.rs` | Method routing, `CdpContext`, fast paths, event draining |
| `src/types.rs` | `CdpRequest`, `CdpResponse`, `CdpEvent` |
| `src/util.rs` | Shared helpers |
| `src/cookie_params.rs` | CDP cookie parameter conversion |
| `src/partial_document_tests.rs` | Inline partial-document tests |
| `src/partial_document_ws_tests.rs` | Inline WS partial-document tests |

### Domains (16)

| File | Responsibility |
|------|----------------|
| `src/domains/mod.rs` | Domain module registry |
| `src/domains/page.rs` | Navigation, frames, lifecycle, capture, history |
| `src/domains/runtime.rs` | Evaluate/callFunctionOn/objects/console |
| `src/domains/dom.rs` | DOM queries/mutation/box models |
| `src/domains/network.rs` | Network events/cookies/headers |
| `src/domains/fetch.rs` | Request interception |
| `src/domains/target.rs` | Targets/browser contexts/sessions |
| `src/domains/emulation.rs` | Device metrics/media/locale/timezone |
| `src/domains/input.rs` | Mouse/keyboard/touch |
| `src/domains/storage.rs` | Cookie storage |
| `src/domains/accessibility.rs` | AX tree |
| `src/domains/io.rs` | Streamed bodies |
| `src/domains/pdf.rs` | PDF |
| `src/domains/domsnapshot.rs` | DOM snapshots |
| `src/domains/browser.rs` | Browser-level commands |
| `src/domains/lp.rs` | Long-poll/event support |

### Integration tests (52)

`accept_thread_survives_silent_connections.rs`, `accessibility_names.rs`, `backspace_surrogate.rs`, `binding_called_session.rs`, `browser_close_reply.rs`, `call_function_on_object_id_arg.rs`, `cdp_click_submit_parity.rs`, `cdp_ws_origin_policy.rs`, `child_frame_tree.rs`, `concurrent_connections_heavy_page.rs`, `concurrent_navigations.rs`, `concurrent_navigations_with_fetch.rs`, `concurrent_page_isolation.rs`, `connection_storage_isolation.rs`, `control_plane_unblocked.rs`, `document_write_lifecycle.rs`, `dom_get_outer_html_object_id.rs`, `dom_node_queries.rs`, `dynamic_script_onload_fires.rs`, `dynamic_stylesheet_onload_fires.rs`, `execution_context_ownership.rs`, `execution_context_pruned_on_navigation.rs`, `file_navigation_gate.rs`, `file_upload_integrity.rs`, `form_submission_ownership.rs`, `form_submit_method_bypasses_listener.rs`, `html_serialization_escaping.rs`, `iframe_event_dispatch.rs`, `input_activation_author_accessors.rs`, `input_key_event_escaping.rs`, `input_mouse_event_parity.rs`, `input_mouse_label_activation.rs`, `integration.rs`, `js_fetch_emits_network_events.rs`, `legacy_table_apis.rs`, `lifecycle_replay.rs`, `max_connections_cap.rs`, `module_network_events.rs`, `nodefilter_constants.rs`, `page_close_destroys_target.rs`, `page_frame_contract.rs`, `runtime_by_value_undefined.rs`, `runtime_console_events.rs`, `runtime_get_properties_objectid_escaping.rs`, `runtime_primitives.rs`, `runtime_terminate_execution.rs`, `scroll_event_on_assignment.rs`, `structured_clone_crypto_parity.rs`, `target_info_session.rs`, `textarea_enter_selection.rs`, `treewalker_document_order.rs`, `window_conformance_parity.rs`.

### Key symbols

| Symbol | Anchor |
|--------|--------|
| `struct CdpContext` | `dispatch.rs:57` |
| `dispatch` | `dispatch.rs:795` |
| `is_v8_free_method` | `dispatch.rs:729` |
| `start_with_serve_options_limit_and_ready_file` | `server.rs:392` |
| `run_connection` | `server.rs:876` |
| `cdp_processor` | `server.rs:1308` |
| `process_with_interception` | `server.rs:2103` |
| `process_cdp_message` | `server.rs:2566` |
| `handle_connection_ws` | `server.rs:2718` |

---

## 17.3 `obscura-cli` — 19 files

| File | Responsibility |
|------|----------------|
| `src/main.rs` | Clap commands, dispatch, fetch/scrape/serve/mcp, dumps, hard timeout |
| `src/worker.rs` | NDJSON scrape child, fresh context/page per navigate |
| `src/pool.rs` | Multi-worker routing, connection accounting, recycle policy |
| `src/batch.rs` | Bounded ordered batch executor |
| `build.rs` | Build metadata/version embedding |
| `tests/box_shadow_screenshot.rs` | Box-shadow rendering |
| `tests/broken_pipe.rs` | Broken pipe handling |
| `tests/first_command_watchdog.rs` | First-command watchdog |
| `tests/local_network_hints.rs` | Local network operator hints |
| `tests/mcp_client.rs` | MCP end-to-end |
| `tests/obey_robots.rs` | robots.txt |
| `tests/screenshot_after_eval.rs` | Eval then screenshot |
| `tests/serve_ready_file.rs` | Ready-file publication |
| `tests/serve_shutdown.rs` | Graceful shutdown |
| `tests/serve_worker_recovery.rs` | Worker crash recovery |
| `tests/serve_worker_recycle.rs` | Worker recycling |
| `tests/text_whitespace.rs` | Whitespace extraction |
| `tests/worker_navigation_status.rs` | Worker status reporting |
| `tests/worker_navigation_wait.rs` | Worker waitUntil |

### Key symbols (`main.rs`)

| Symbol | Anchor |
|--------|--------|
| `struct Args` | 20 |
| `enum Command` | 69 |
| `enum DumpFormat` | 246 |
| `run_cli` | 400 |
| `run_fetch` | 1164 |
| `run_batch_fetch` | 1681 |
| `struct ScrapeWorker` | 2051 |
| `struct ScrapePool` | 2145 |
| `run_parallel_scrape` | 2260 |

---

## 17.4 `obscura-dom` — 6 files

| File | Responsibility |
|------|----------------|
| `src/lib.rs` | Exports |
| `src/tree.rs` | Arena DOM, nodes, shadow roots, forms, caches |
| `src/tree_sink.rs` | html5ever TreeSink, parse functions |
| `src/selector.rs` | Selector parser/matcher/cache |
| `src/serialize.rs` | HTML serialization |
| `tests/slot_query_allocations.rs` | Allocation regression for slot queries |

### Key symbols

| Symbol | Anchor |
|--------|--------|
| `struct Node` / `NodeData` | `tree.rs:124` / `tree.rs:98` |
| `struct DomTree` | `tree.rs:270` |
| `parse_html` | `tree_sink.rs:419` |
| `parse_fragment_with_context` | `tree_sink.rs:452` |
| `parse_selector` | `selector.rs:657` |
| `struct Matcher` | `selector.rs:884` |

---

## 17.5 `obscura-js` — 29 files

| File | Responsibility |
|------|----------------|
| `build.rs` | Compiles bootstrap into V8 startup snapshot |
| `src/lib.rs` | Exports |
| `src/runtime.rs` | Isolate, event loop, modules, CDP objects, render bridge |
| `src/ops.rs` | `ObscuraState`, 54 native ops, `build_extension` |
| `src/frame.rs` | Frame realms and messaging |
| `src/module_loader.rs` | ES module fetch/instantiate/evaluate |
| `src/import_map.rs` | Import maps |
| `src/indexed_db.rs` | In-memory IndexedDB |
| `src/cdp_watchdog.rs` | V8 termination watchdog |
| `src/write_stream.rs` | Web streams support |
| `src/markdown.rs` | HTML→Markdown JS |
| `src/v8_flags.rs` | V8 flag application guard |
| `src/indexed_db_tests.rs` | Inline IDB tests |
| `src/webcrypto_tests.rs` | Inline WebCrypto tests |
| `tests/color_scheme.rs` | Media preferences |
| `tests/computed_insets.rs` | Computed insets |
| `tests/data_url_modules.rs` | Data URL modules |
| `tests/document_parts.rs` | Document parsing parts |
| `tests/eof_scripts.rs` | EOF script handling |
| `tests/frame_posted_messages.rs` | Frame messaging |
| `tests/html_interface_brands.rs` | Interface brands |
| `tests/initial_frame_reentrancy.rs` | Initial frame reentrancy |
| `tests/media_query_events.rs` | Media query events |
| `tests/multi_isolate_teardown.rs` | Multi-isolate teardown |
| `tests/range_text_compat.rs` | Range/text |
| `tests/reduced_motion.rs` | Reduced motion |
| `tests/response_streams.rs` | Response streams |
| `tests/script_context.rs` | Script contexts |
| `tests/window_event.rs` | Window events |

Plus `js/bootstrap.js` (20,674 lines) and `js/indexed_db.js` (790 lines), not counted as `.rs`.

### Key symbols

| Symbol | Anchor |
|--------|--------|
| `struct ObscuraJsRuntime` | `runtime.rs:281` |
| `with_base_url_and_proxy` | `runtime.rs:689` |
| `create_realm_context` | `runtime.rs:819` |
| `set_dom` | `runtime.rs:1383` |
| `set_local_storage` | `runtime.rs:1335` |
| `run_event_loop` | `runtime.rs:3705` |
| `run_event_loop_bounded` | `runtime.rs:3888` |
| `run_cooperative_event_loop_tick` | `runtime.rs:3980` |
| `run_autonomous_event_loop_turn` | `runtime.rs:4024` |
| `execute_classic_script` | `runtime.rs:3541` |
| `prepare_module` | `runtime.rs:3297` |
| `start_cdp_evaluation` | `runtime.rs:2830` |
| `suspend`-related object state | `runtime.rs:3274` |
| `struct ObscuraState` | `ops.rs:478` |
| `build_extension` | `ops.rs:9034` |

---

## 17.6 `obscura-mcp` — 6 files

| File | Responsibility |
|------|----------------|
| `src/lib.rs` | JSON-RPC, tools, `BrowserState`, tool implementations |
| `src/http.rs` | HTTP/SSE transport, CORS, limits |
| `build.rs` | Build metadata |
| `tests/cors_preflight.rs` | CORS |
| `tests/http_page_progress.rs` | Page progress over HTTP |
| `tests/sse_stream_does_not_wedge.rs` | SSE liveness |

### Key symbols

| Symbol | Anchor |
|--------|--------|
| `struct BrowserState` | `lib.rs:70` |
| `handle_initialize` | `lib.rs:337` |
| `handle_tools_list` | `lib.rs:353` |
| `handle_tool_call` | `lib.rs:800` |
| `http::run` | `http.rs:276` |
| `process_body` | `http.rs:494` |

---

## 17.7 `obscura-net` — 15 files

| File | Responsibility |
|------|----------------|
| `src/lib.rs` | Exports, request/response types |
| `src/client.rs` | HTTP client, profiles, redirects, cache, SSRF resolver, body limits |
| `src/cookies.rs` | Cookie jar, SameSite, persistence |
| `src/wreq_client.rs` | Stealth TLS-fingerprint transport |
| `src/encoding.rs` | Charset detection/decoding, URL encoding |
| `src/robots.rs` | robots.txt cache |
| `src/interceptor.rs` | Interception trait/actions |
| `src/document_progress.rs` | Partial-document progress |
| `src/document_progress_tests.rs` | Inline progress tests |
| `src/blocklist.rs` | Tracker blocklist |
| `src/operator_hint.rs` | Operator network hints |
| `tests/compressed_responses.rs` | gzip/brotli/deflate |
| `tests/document_progress.rs` | Partial docs |
| `tests/navigation_interception.rs` | Interception |
| `tests/support/partial_server.rs` | Fixture server |

### Key symbols

| Symbol | Anchor |
|--------|--------|
| `struct ObscuraHttpClient` | `client.rs:1157` |
| `fetch_with_profile_uncached` | `client.rs:1520` |
| `fetch_request_uncached` | `client.rs:1552` |
| `ResourceCache` | `client.rs:984` |
| `SsrfGuardResolver` | `client.rs:629` |
| `struct CookieJar` | `cookies.rs:27` |
| `decode_response_with_name` | `encoding.rs:146` |
| `struct RobotsCache` | `robots.rs:10` |

---

## 17.8 `obscura-render` — 12 files

| File | Responsibility |
|------|----------------|
| `src/lib.rs` | Shared types, Taffy adapter, animation state, `layout` |
| `src/dom.rs` | DOM→layout, cascade orchestration, retained styles, geometry |
| `src/paint.rs` | Paint, raster, images, fonts, resource cache, screenshots |
| `src/style.rs` | UA styles, property apply/compute |
| `src/css.rs` | Parser, cascade, invalidation, container queries |
| `src/inline.rs` | Text shaping/line breaking |
| `src/border.rs` | Border painting |
| `src/bin/paint_file.rs` | Standalone paint harness |
| `tests/flat_tree_allocations.rs` | Allocation regression |
| `tests/layout_test.rs` | Layout semantics |
| `tests/text_decoration.rs` | Text decoration |
| `tests/word_spacing_shaping.rs` | Word spacing |

### Key symbols

| Symbol | Anchor |
|--------|--------|
| `struct LayoutStyle` | `lib.rs:1006` |
| `struct LayoutNode` | `lib.rs:2439` |
| `layout` | `lib.rs:2466` |
| `struct DomLayout` | `dom.rs:320` |
| `layout_dom_with_resources` | `dom.rs:3303` |
| `struct PreparedRender` | `paint.rs:1359` |
| `prepare_dom_with_dynamic_fonts...` | `paint.rs:3217` |
| `prepare_dom..._internal` | `paint.rs:3613` |
| `paint_prepared` | `paint.rs:3758` |
| `screenshot_png` | `paint.rs:7468` |
| `struct RenderResourceCache` | `paint.rs:319` |
| `parse_stylesheet` | `css.rs:6135` |

---

## 17.9 `obscura` — 19 files

| File | Responsibility |
|------|----------------|
| `src/lib.rs` | Public exports |
| `src/browser.rs` | `Browser` wrapper |
| `src/config.rs` | `BrowserConfig` |
| `src/page.rs` | Public `Page` wrapper |
| `src/cookie.rs` | Cookie API |
| `src/error.rs` | Error type |
| `examples/basic.rs` | Stealth example |
| `tests/attribute_injection.rs` | Attribute safety |
| `tests/child_frame_scripts.rs` | Child frames |
| `tests/concurrent_isolate_teardown.rs` | Concurrent teardown |
| `tests/fetch_relative_url_resolution.rs` | Relative fetch |
| `tests/image_shim.rs` | Image shim |
| `tests/interception.rs` | Interception API |
| `tests/select_semantics.rs` | Select semantics |
| `tests/sequential_runtime_fetch.rs` | Sequential fetch |
| `tests/stale_frame_metadata.rs` | Stale frame data |
| `tests/stealth_transport.rs` | Stealth transport |
| `tests/textarea_semantics.rs` | Textarea |
| `tests/xhr_binary_response.rs` | Binary XHR |

---

## 17.10 Remaining crates

| File | Responsibility |
|------|----------------|
| `obscura-ssrf/src/lib.rs` | Private/special IP policy (139 lines) |
| `test-support/allocations.rs` | Allocation-counting test helper (43 lines) |

---

## 17.11 Cross-cutting key locations

| Concern | File:anchor |
|---------|-------------|
| CLI command enum | `obscura-cli/src/main.rs:69` |
| CLI dispatch | `obscura-cli/src/main.rs:400` |
| CDP context | `obscura-cdp/src/dispatch.rs:57` |
| CDP dispatch | `obscura-cdp/src/dispatch.rs:795` |
| CDP connection | `obscura-cdp/src/server.rs:876` |
| Page struct | `obscura-browser/src/page.rs:253` |
| Navigation core | `obscura-browser/src/page.rs:3768` |
| V8 runtime | `obscura-js/src/runtime.rs:281` |
| Native ops | `obscura-js/src/ops.rs:478`, `:9034` |
| DOM arena | `obscura-dom/src/tree.rs:327` |
| HTTP client | `obscura-net/src/client.rs:1157` |
| Render prep | `obscura-render/src/paint.rs:3217` |
| Paint | `obscura-render/src/paint.rs:3758` |
| MCP state | `obscura-mcp/src/lib.rs:70` |
| MCP dispatch | `obscura-mcp/src/lib.rs:800` |

---

## 17.12 Index maintenance

When files move or are added:

1. Update the crate count and table in this document.
2. Update the quick facts in [README.md](README.md) if the total changes.
3. Re-check anchors in [03](03-process-thread-isolate-model.md), [05](05-navigation-lifecycle.md), [07](07-javascript-runtime.md), [09](09-rendering-layout-paint.md), [10](10-cdp-server.md).
4. Do not preserve stale line numbers for their own sake; symbol names are the durable reference.
