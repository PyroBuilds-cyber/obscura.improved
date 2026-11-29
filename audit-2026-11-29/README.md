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

- Nine audit items closed during this pass (six source fixes, plus three
  verified by focused regressions and live checks):
  `c9a35ae` (#737), `94c75b0` (#1216 default transport), `4ee78a5` (#1038),
  `7290737` (#933 baseline half), `96a9c0b` (#1648).
- The latest full workspace gate is green: 3,022 passed (1 slow), 5 skipped,
  0 failed in 224.2 s after `0c12052`.
- `0c12052` implements text-run `vertical-align` offsets and line-box growth;
  atomic replaced-element offsets and strut metrics remain open.
- New issue found by testing: CSP was enforced neither in the navigation
  resource warmup nor in the scripted image loader. The warmup bypass was
  exposed by the first version of the new page test and closed in `96a9c0b`.
- The audit document itself is stale: it still says 77 fixed and 18 open.
  The derived current state is 85 fixed, 11 open, 7 blocked, 0 inconclusive,
  with #933 and #1216 only partially closed. #783, #993 and #1050 were verified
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
