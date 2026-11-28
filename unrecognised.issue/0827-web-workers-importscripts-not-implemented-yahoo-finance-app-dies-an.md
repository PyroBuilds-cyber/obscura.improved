# #827: Web Workers: importScripts() not implemented -> Yahoo Finance app dies and redirects to /lookup

- Issue: https://github.com/h4ckf0r0day/obscura/issues/827
- State when audited: open
- Classification: **feature request (Web Worker API coverage)**
- Audit date: 2026-11-28
- Repository revision: `c314827` plus this audit pass

## Why this is not counted as a defect

`importScripts()` is a Web Worker API that has never been implemented. The reporter's own root-cause check (`grep -rn "importScripts" crates`) finds no implementation, and the Worker constructor is present, so the worker starts and then dies on a missing capability. The page failure follows from that capability gap, not from a regression in an implemented Worker path.

## Evidence

- `crates/obscura-js/js/bootstrap.js` defines `Worker` but no `importScripts`.
- A repository search for `importScripts` returns no implementation.
- The report explicitly frames the concrete case (Yahoo Finance) as "not implemented", and the failure is `ReferenceError` on the missing global.

## What would change this verdict

A documented contract that Workers must support `importScripts()`, or a regression where an
existing worker script loader stopped working. Adding the API remains valid product work; it is
simply a feature, not a bug fix.
