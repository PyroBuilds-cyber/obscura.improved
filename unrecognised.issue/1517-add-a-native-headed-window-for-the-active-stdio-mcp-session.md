# #1517: Add a native headed window for the active stdio MCP session

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1517
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

A native headed window for an MCP session is a new feature. It has a proposed interface and PR, not a regression in the current headless MCP contract.

## Evidence

The issue proposes `--headed` and a new child-process window architecture.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
