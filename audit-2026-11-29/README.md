# Obscura whole-software audit map

Date: 2026-11-29
Baseline: `96a9c0b` on `main` (`PyroBuilds-cyber/obscura.improved`)
Scope: every workspace crate, test suite, build path and issue state after the
fixes landed in this pass.

This folder is the practical successor to `improvements.map-doc/`. That older
map is a long-range research and optimization corpus. This one is a current
system map: what the software is made of, what was actually executed, what was
found, and what remains.

## Headline

- Eleven audit items closed or verified during this pass:
  `c9a35ae` (#737), `94c75b0` (#1216 default transport; stealth half still
  open), `4ee78a5` (#1038), `7290737`/`0c12052`/`f83dc58` (#933),
  `96a9c0b` (#1648), `afb2b33` (#807 box model), plus #683, #783, #921, #993
  and #1050 verified by focused regressions and live checks.
- The latest full workspace gate is green: 3,026 passed (1 slow), 5 skipped,
  0 failed in 225.9 s after `afb2b33`.
- `f83dc58` completes `vertical-align` for atomic replaced boxes and mixed
  text/atomic lines; the issue's image table now matches Chromium apart from
  1-2 px in the bundled font metrics for text-top/text-bottom.
- `afb2b33` removes the fabricated 100x20 box model, and a live Playwright
  fill/select/click pass covers the three published `#807` causes.
- New issue found by testing: CSP was enforced neither in the navigation
  resource warmup nor in the scripted image loader. The warmup bypass was
  exposed by the first version of the new page test and closed in `96a9c0b`.
- The audit document itself is stale: it still says 77 fixed and 18 open.
  The derived current state is 88 fixed, 8 open, 7 blocked, 0 inconclusive,
  with #1216 only partially closed. #783, #993 and #1050 were verified
  by focused regressions and live checks, and #921 is fixed by the
  input-during-navigation change.

## Contents

| File | Purpose |
|---|---|
| `01-architecture.md` | Crates, request/data flow, feature flags, trust boundaries |
| `02-test-map.md` | Suites, counts, commands, coverage strengths and gaps |
| `03-findings.md` | New findings, fixed findings and limitations |
| `04-open-issues.md` | Current issue ledger and why each item is parked |
| `05-next-actions.md` | Ordered, concrete next work |
| `LIVE-LOG.md` | Exact commands and observed results |

## How to use it

Start with `03-findings.md` for defects and `04-open-issues.md` for the queue.
`02-test-map.md` gives the commands that reproduce each check. Do not treat a
green unit suite as proof that a live network or stealth path works; those gaps
are called out explicitly.
