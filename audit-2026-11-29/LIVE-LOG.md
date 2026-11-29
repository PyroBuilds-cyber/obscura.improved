# Live log

## Environment

- Host: Windows, Git Bash.
- Default Rust target `x86_64-pc-windows-gnullvm` cannot link:
  `linker 'x86_64-w64-mingw32-clang' not found`.
- All builds use `stable-x86_64-pc-windows-msvc`.
- Stealth cannot build: BoringSSL needs NASM/CMake.

## Commits pushed in this pass

| Commit | Subject |
|---|---|
| `c9a35ae` | Wrap overflowing inline-block rows inside their container |
| `94c75b0` | Fetch missing TLS intermediates from AIA caIssuers |
| `4ee78a5` | Implement the page WebSocket client transport |
| `7290737` | Align atomic inline boxes on their baseline |
| `96a9c0b` | Enforce CSP img-src for image subresources |

Remote `refs/heads/main` matched `96a9c0b` after the last push.

## Checks observed

### #737

- Focused render suite: 771/771 with `--features paint`.
- The new table regression
  `overflowing_inline_block_list_wraps_inside_its_container` passes.

### #1216

- `obscura-net` suite: 185/185.
- AIA fixtures: 3/3.
- Live `https://incomplete-chain.badssl.com/`:
  `./target/release/obscura.exe fetch ... --dump text` exited 0 and rendered
  text.
- Stealth hook not built.

### #1038

- WebSocket integration subset: 13/13.
- Full JS suite: 975/975 (before the later CSP additions).
- Existing `page_websocket_target` still passes.

### #683

- Exact issue URL through MCP `browser_navigate`:
  `https://www.wftv.com/news/local/daytona-beach-officer-joel-llinas-fired-after-viral-handcuffing-video/...`
  returned in 1.8 s on `https://www.wftv.com/unavailable-location/` with
  "This website is unavailable in your location." Page scripts still logged
  Osano and Amazon ads errors, but the call did not hang.
- `Page::within_navigation_deadline` bounds a navigation at 30 s;
  `fetch_script_timeout` covers a hung script at that deadline.
- Not re-tested: a background tab that spins after the navigation completes.

### #1242 and #1433

- Local 4,000-node page with repeated forced layout: successive evaluate
  round trips 5, 178, 1, 1, 1, 197, 1, 1 ms. Stalls line up with page layout
  tasks on the same thread; spaced 500 ms calls were all 1 ms.
- Local 20,000-node page: `$eval` 70 ms, `getByRole` 128 ms,
  `locator.boundingBox` 1.2 s on first call and 47-48 ms on repeats.
  RSS went from 80 MB to 482 MB during the first box query, stayed near
  485 MB across three calls, and did not grow per call.
- No code change; both issues remain open.

### #807

- Playwright 1.64.1 `connectOverCDP` against the release `serve` binary.
- Styled form (32px controls): fill 91 ms, selectOption 9 ms, click 51 ms,
  locator fill 5 ms.
- Unstyled form with background unhandled rejections, a repeating rejection
  every 250 ms and an input inserted after 300 ms: fill 24 ms, selectOption
  6 ms, textarea fill 6 ms, click 50 ms, late fill 4 ms. Values read back
  correctly and the rejections were reported as page errors.
- Live CDP on the same build: hidden `DOM.getBoxModel` returned
  `Could not compute box model.`, hidden `DOM.getContentQuads` returned
  `{"quads":[]}`, a 100x40 node reported `[100,40]`, and nodeId 999999 errored.
- Fix commit `afb2b33`; earlier causes `ce9714f`, `40a3463`, `ad29745`.
- Full gate 3,026/3,026, 5 skipped in 225.9 s.

### #933

- Render suite: 777/777, 1 skipped.
- New tests for inline-flex atoms and real `<img>` baseline alignment.
- Follow-up `0c12052`: text-run `sub`, `super`, `text-top`, `text-bottom`,
  pixel lengths and percentages shift painted glyphs and grow the line box.
  `vertical_align_layout` 2/2 and `vertical_align_paint` 1/1.
- Live CLI probe with a 20px/24px inline-block: plain 24px, super 32px, sub
  29px. Chrome reports 24px and 32px for the first two.
- Follow-up `f83dc58`: atomic images now apply baseline, top, bottom, middle,
  sub, super, text-top, text-bottom, 10px, -10px and 50%. Live 16px monospace
  geometry for a 10px image beside a 40px image: `(30,40)`, `(0,40)`, `(30,40)`,
  `(31,41)`, `(34,44)`, `(24,40)`, `(27,40)`, `(35,45)`, `(20,40)`, `(40,50)`,
  `(21,40)` as `(top,row height)`. Chromium returns the same values except
  text-top `(25,40)` and text-bottom `(34,44)`, which differ only because the
  bundled font ascent/descent is 13/5 against Chromium's 15/4.
- Focused render suite 779/779, 1 skipped; full gate 3,024/3,024, 5 skipped.

### #1648

- CSP parser: 5/5.
- Browser suite: 229/229.
- JS suite: 980/980.
- New page tests: blocked image never reaches the HTTP sink; same-origin image
  still loads; navigation reads the response header.

### Full gate and build

- Full gate at `4ee78a5`: 3,004 run, 3,004 passed, 5 skipped, 0 failed, 212 s.
- Post-CSP full gate at `96a9c0b`: 3,014 run, 3,014 passed (1 slow),
  5 skipped, 0 failed, exit 0 in 224.6 s. The slow test is the existing
  20,000-node slot-brand test at 200.2 s.
- Exact release build at `96a9c0b`:
  `cargo build --release -p obscura-cli --bins --features render` exited 0 in
  2m59. The binary reports `obscura 0.1.0-dev+96a9c0b`.
- CLI smoke at `96a9c0b`: public `example.com` fetch exited 0 with the expected
  title and text. An unpermitted `http://127.0.0.1:1/` fetch exited 1 with the
  SSRF guard message. `serve -p 9333` answered `/json/version` (Chrome 145,
  protocol 1.3) and `/json/list` (one about:blank page).
- AIA live check at `96a9c0b`: the first `incomplete-chain.badssl.com` attempt
  hit a transient TCP connect timeout. `curl` returned HTTP 200 immediately
  afterward, and the Obscura retry loaded the page and rendered its text.

### Not run

- `obscura-benchmark` obstacle course: repository not present.
- Stealth build and stealth TLS tests: host lacks NASM/CMake.
- Long-running `serve` RSS soak (#783): not yet run.
- Cloudflare challenge fixtures: none supplied. The live ad-heavy #683 URL is
  covered above, and #993's UA override was checked separately.
- CDP scheduling and geometry-cache pass (2026-11-29): the 5 ms quiet window before `pump_live_page_event_loop` was tested and rejected. It removed the 933 ms immediate evaluate stall on live GitHub, but 500 ms-spaced calls regressed to 1293/6898/381/1/1 ms in two runs against a baseline of 1/1/1/1/1 and 385/1/1/1/1; the change was reverted and the tree is clean. A 20k-node `#1433` probe shows the one-time RSS rise is the first real geometry read: `h1.offsetHeight` raises RSS from 52 MB to 461 MB before any box query, and `boundingBox` reaches 486 MB. `document.body.offsetHeight` is a synthetic viewport shortcut and does not touch layout. At 5k nodes the first geometry read adds 107 MB, about 20 KB per node for the prepared render cache.
- Zero-scroll preparation pass (2026-11-29): `clamp_scroll_offset_for_consumer` now returns `(0,0)` for a non-positive root request before preparing layout. This keeps an initial `window.scrollY` read from building the entire render cache. Unit regression `ops::tests::non_positive_root_scroll_does_not_prepare_layout` passes, as do the two rendered window-scroll tests. Live 20k-node probe: load 52 MB, first `window.scrollY` 52 MB, then `h1.offsetHeight` 458 MB. The first real geometry read still builds the cache at about 20 KB per node. Release build succeeded in 3m08 and full gate after both changes: 3,027 run, 3,027 passed, 5 skipped, exit 0 in 216.687 s.
- Root offset metrics pass (2026-11-29): `offsetWidth` and `offsetHeight` no longer return viewport dimensions for `html` or `body`; they use the renderer border box, while only `clientWidth`/`clientHeight` on the root expose the viewport. The padding-box test now asserts root and body offset values. Live 20k-node fixture: html 1280x680080 and body 1264x680043, against Chromium 1280x680080 and 1264x680042. The first `window.scrollY` read still stays at 52 MB. Full gate after the change: 3,027 run, 3,027 passed, 5 skipped, exit 0 in 224.871 s.
- Wikipedia recheck at `37a7b1e`: `https://fr.wikipedia.org/wiki/Pau` loaded in 1.9 s. The first main-world evaluate took 8.9 s, `$eval` 6.1 s, `getByRole` 2.8 s, `boundingBox` 26 ms, and a delayed main evaluate 2 ms. RSS rose from 166 MB after load to 546 MB after the first utility read. Two `autonomous browser task was terminated` warnings were logged. The 5.5 s autonomous watchdog protects against unyielding page scripts, so no timeout change was made.
- Body scroll box pass (2026-11-29): `document.body.scrollWidth` and `document.body.scrollHeight` now report body's element scroll box instead of the document scrolling area, matching Chromium. `document.documentElement` still reports the root document area, and non-render builds keep their synthetic viewport-sized body metrics. The regression `body_scroll_metrics_use_element_scroll_box` uses a 320x200 viewport with a 24px body margin and expects body 272x700 against root 320x748. Full gate: 3,028 run, 3,028 passed, 5 skipped, exit 0 in 219.056 s.
- Body scrollHeight live confirmation at `0d957c8`: rebuilt the release binary and ran `https://fr.wikipedia.org/wiki/Pau` at 1280x720 in both Obscura and bundled Chromium. The current Vector 2022 skin sets `html` and `body` to the 720 px viewport height with `margin: 0`, so body and document scroll boxes coincide in both browsers: Obscura body and html `scrollHeight` were both 92802, Chromium both 83902. The body-specific delta is 0; the 8900 px absolute difference is the pre-existing document layout divergence and appears identically on `documentElement.scrollHeight`. The 20,000-node fixture that produced the original mismatch now gives Obscura body 1264x680043 against html 1280x680080, versus Chromium body 1264x680042 against html 1280x680080, so `document.body.scrollHeight` matches Chromium within 1 px and the previous 680080 document-height value is gone. No source changed after the full gate; the probe used the rebuilt release binary from `0d957c8`.
