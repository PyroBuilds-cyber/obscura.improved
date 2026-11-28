# #1614: Feature request: preserve sharp, selectable text in Page.printToPDF

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1614
- State when audited: open
- Classification: **duplicate feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

This asks for selectable/vector PDF text, the same capability gap as #870 (`Page.printToPDF` rasterizes pages). It adds a CJK sample but no distinct engine contract.

## Evidence

Canonical: #870. Both describe the raster PDF exporter and request a vector/text PDF mode.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
