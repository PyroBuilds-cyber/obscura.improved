# Findings

## Fixed during this pass

### F-001: CSP image warmup bypass (high)

**Found by:** the first page-level CSP test. With `img-src 'none'`, the image
still reached the local HTTP server.

**Cause:** `Page::render_resource_candidates` built the navigation warmup list
from DOM and CSS candidates and checked only URL blocklists and the
private-network policy. It did not consult the document's CSP. The scripted
image loader had a check, but the warmup path did not.

**Fix:** `crates/obscura-browser/src/page.rs` now calls
`ObscuraJsRuntime::image_csp_allows` for each candidate before it is marked
loadable. Rejected candidates are seeded as missing instead of fetched.
Commit `96a9c0b`.

**Tests:** `csp_img_src_blocks_renderer_image_requests`,
`csp_img_src_allows_same_origin_images`,
`navigation_reads_the_content_security_policy_header`, plus five parser tests.

### F-002: Atomic inline boxes ignored their baseline (medium)

**Found by:** reading the `vertical-align` path and probing the issue #933
fixture.

**Cause:** `baseline` was parsed as `top`, and omitted `vertical-align` left
`None`, which mapped to flex-start. A 10px image and a 40px image therefore
shared a top edge instead of a baseline.

**Fix:** added `VerticalAlign::Baseline`, preserved it in computed style, and
mapped both it and the initial value to Taffy baseline alignment for
inline-level boxes. Table cells still treat baseline as top. Commit `7290737`.

**Tests:** `inline_atomic_boxes_default_to_baseline_alignment`,
`inline_images_default_to_baseline_alignment`, plus the existing
`inline_atomic_vertical_align_controls_cross_axis_placement`.

**Follow-up (`0c12052`, `f83dc58`):** text runs shift for `sub`, `super`,
`text-top`, `text-bottom`, pixel lengths and percentages, and the shifted
run's vertical extent grows the line box. Atomic replaced boxes now apply the
same offsets from the shared baseline and reserve downward overflow, and a
mixed text/atomic line reserves the parent strut descent. A live CLI probe
matches Chromium for baseline, top, bottom, middle, sub, super, 10px, -10px
and 50%; text-top/text-bottom differ by 1-2 px from the bundled font metrics.
#933 is closed.

### F-008: #783 and #1050 were already fixed but unverified (verified)

**#783:** the reported trigger is a CDP client that resets TCP without a close
frame while its page runs a continuous rAF loop. `busy_page_tcp_resets_release_every_connection`
creates eight busy pages, sends RSTs and verifies every connection slot is
released; it passes in 0.66 s. No new source change was needed in this pass.

**#1050:** the representative open flex `<dialog>` with nested column flex
containers and text now keeps positive height and width.
`flex_dialog_with_nested_column_content_keeps_its_intrinsic_height` passes; the
full render suite is 774/774. The reporter's authenticated LinkedIn modal was
not available, so this is the reported shape, not a live LinkedIn capture.

### F-009: Input commands blocked behind JS-triggered navigation (#921) (fixed)

`Input.dispatchKeyEvent` and `Input.dispatchMouseEvent` that scheduled a document
navigation were acknowledged, but the matching keyUp or mouseReleased entered
the interception loop and was deferred until the fetch completed. The loop now
acknowledges input aimed at the navigating target immediately, without entering
V8; input for another target still waits for the load. On a live 1.5 s document,
keyUp fell from 1,511 ms to 2 ms and mouseReleased answered in 2 ms. Two focused
regressions cover both paths.

### F-010: Craigslist shell hydration (#993) has a supported UA override (verified)

Craigslist returns a JS shell to the default browser UA and full server-rendered
results to a non-browser UA. The existing `--user-agent` flag resolves the
reported failure: `--user-agent 'curl/8.0'` returned 63 `.cl-search-result`
cards live, while the default UA returned 0. `--dump original` is the plain-fetch
alternative. A new CLI test asserts the override reaches the origin request. The
browser shell itself still does not hydrate; that deeper path has no trace yet.

### F-011: CDP command stalls are page-task time (#1242, #1433) (open)

Playwright 1.64.1 against `obscura serve` on `https://github.com` measured
navigate 2.5 s, first `Runtime.evaluate` 7.9 s, then 403 ms and 2 ms. With
`OBSCURA_RENDER_INTENT=0` the 6.5 s stall moved to the second evaluate, so it is
the page's JS task chain, not layout or paint. A 20,000-node page still raises
RSS from 90 MB to 431 MB on the first `boundingBox`, though later boxes are
15-19 ms. `getByRole('heading', {level: 1})` now returns the heading on both a
simple page and live French Wikipedia, so that part of #1433 no longer throws.
The remaining work is a scheduler that regains control between page tasks.
#1515 is fixed separately: `Page.navigate` without `waitUntil` now replies at
commit (11 ms live against a 1.2 s blocking script) instead of after load.

## Open findings and limitations

### F-012: CDP box models fabricated geometry on failure (medium)

**Found by:** the `#807` follow-up comments and a source read of
`DOM.getBoxModel`/`getContentQuads`.

**Cause:** when node resolution or layout geometry failed, both handlers
returned a fixed 100x20 quad at `(8,8)` instead of a protocol error. A client
polling actionability could never see the element's real box change.

**Fix:** `afb2b33` returns `Could not compute box model.`/`Could not compute
content quads.`, and `getContentQuads` now maps every `getClientRects()` rect.
A `display:none` node reports no quads, matching Chromium.

**Tests:** `box_model_errors_and_content_quads_are_empty_without_a_layout_box`,
`box_model_errors_on_a_missing_node`, and a live CDP probe against the release
binary. Playwright fill/click passes on styled and unstyled forms.

### F-003: Stealth build unverified (blocker)

#571, #977, #1355, #1399 and the stealth half of #1216 need a host with
NASM/CMake. The default transport is fixed and live-tested; the wreq hook is
not. Do not report the stealth path as working.

### F-004: Vertical-align is only partly implemented (medium)

`sub`, `super`, `text-top`, `text-bottom`, lengths and percentages are still
approximated or ignored for inline text. Pure text runs are shaped without a
per-run vertical offset, so a `vertical-align: super` span still sits on the
paragraph baseline. Atomic boxes now baseline-align, but the line strut and
descender growth are not fully matched to Chrome.

### F-005: CSP is image-only (medium)

`img-src` and `default-src` fallback are enforced. `script-src`, `style-src`,
`securitypolicyviolation` events, nonces/hashes and report-only policies are
not. Child frame documents inherit the top document's policy rather than
parsing their own header.

### F-006: Issue ledger is stale (low)

This ledger now records 88 fixed, 8 open, 7 blocked and 0 inconclusive. #683,
#737, #783, #807, #921, #933, #993, #1038, #1050 and #1648 are closed; #1216
is partially closed. #1242 moved from INCONCLUSIVE to OPEN after a live GitHub
capture. Refresh the counts and deferred table before using them for planning.

### F-007: No live/soak evidence for the stealth issues (blocker)

#571, #977, #1216, #1355 and #1399 need the stealth build, which this host
cannot compile. #783's multi-hour `serve` soak with RSS sampling was not run;
its exact TCP-reset regression passes.
