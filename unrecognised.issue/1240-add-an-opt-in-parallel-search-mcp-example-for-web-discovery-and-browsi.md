# #1240: Add an opt-in Parallel Search MCP example for web discovery and browsing

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1240
- State when audited: open
- Classification: **feature/example request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

This proposes an optional MCP-client example that pairs Obscura with a search MCP. It explicitly says the change is outside the browser engine and is not a defect.

## Evidence

The issue says it adds an opt-in example with no changes to rendering, stealth, or runtime paths.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
