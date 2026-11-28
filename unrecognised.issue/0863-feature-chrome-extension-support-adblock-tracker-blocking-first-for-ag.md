# #863: Feature: Chrome extension support (adblock/tracker-blocking first) for agent workflows

- Issue: https://github.com/h4ckf0r0day/obscura/issues/863
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

Chrome extension hosting is a new subsystem. Obscura is an independent engine with no extension host; the issue proposes one rather than identifying a defect in an existing extension path.

## Evidence

No extension host exists in the workspace; this is a product/architecture proposal.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
