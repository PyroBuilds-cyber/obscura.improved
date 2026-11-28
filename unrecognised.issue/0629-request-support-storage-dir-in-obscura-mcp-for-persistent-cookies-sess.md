# #629: Request: support --storage-dir in `obscura mcp` for persistent cookies/session

- Issue: https://github.com/h4ckf0r0day/obscura/issues/629
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

Persistent `--storage-dir` support for the `mcp` subcommand is a new product capability. The current MCP command exposes font, HTTP, host, port, proxy and user-agent options, but no storage option.

## Evidence

`crates/obscura-cli/src/main.rs` `Command::Mcp` fields; the issue itself asks for a feature rather than reporting a regression.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
