# #1706: Expose inline and flex-row info in accessibility_styles()

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1706
- State when audited: open
- Classification: **API feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

Adding `inline` and `flex_row` fields to `AccessibilityStyle` is a public API enhancement. The existing API intentionally exposes hidden state only; this asks for additional geometry metadata.

## Evidence

The issue proposes two new fields and says the values are already computed internally.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
