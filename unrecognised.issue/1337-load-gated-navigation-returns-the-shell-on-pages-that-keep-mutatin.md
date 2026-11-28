# #1337: load-gated navigation returns the shell on pages that keep mutating after load

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1337
- State when audited: open
- Classification: **feature request (new `waitUntil: "settle"` mode)**
- Audit date: 2026-11-28
- Repository revision: `c314827` plus this audit pass

## Why this is not counted as a defect

The existing `waitUntil` values do what they are named: `load` returns at the load event and `networkidle*` waits for network quiet. The report proposes an additional engine-side mode that polls node count and title until the document has been stable, with a 15 s deadline. In its own words, clients currently implement that loop themselves. Adding a new settling mode is a feature request, not a claim that `load` or `networkidle` are implemented incorrectly.

## Evidence

- `WaitUntil` exposes load, domcontentloaded, networkidle0 and networkidle2; no settle mode.
- The issue describes the proposed algorithm and its measured effect (8 ms shell vs 2.7 s real document).
- No documentation promises mutation-aware settling.

## What would change this verdict

A documented `settle` contract, or a regression in one of the existing modes. The new mode
remains valid product work.
