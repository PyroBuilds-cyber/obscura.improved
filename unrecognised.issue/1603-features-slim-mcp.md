# #1603: Features: Slim MCP

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1603
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

A `--slim` MCP tool-list mode is a new CLI feature requested to reduce context size. It is not a defect in the existing MCP protocol.

## Evidence

The issue asks for a new flag and proposes limiting the tool list; no failing command/assertion is supplied.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
