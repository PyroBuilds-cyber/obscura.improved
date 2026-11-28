# #1565: Support PDF header and footer templates in Page.printToPDF

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1565
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

PDF header/footer templates are a new `Page.printToPDF` feature. The current exporter rejects `displayHeaderFooter=true` explicitly; this is a documented capability limit, not a silent failure.

## Evidence

The issue quotes the explicit `Page.printToPDF does not yet support headers and footers` error and asks whether the feature is planned.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
