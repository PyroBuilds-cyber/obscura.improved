# #491: Obscura doesn't automatically fallback to direct access when server on `HTTP_PROXY`/`HTTPS_PROXY` is down

- Issue: https://github.com/h4ckf0r0day/obscura/issues/491
- State when audited: open
- Classification: **expected behavior / product request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

An explicitly configured proxy failing is surfaced as an error. Automatically falling back to a direct connection would silently bypass the operator's egress choice and is unsafe as a default. The reporter also says headless Chrome fails the same way.

## Evidence

`crates/obscura-net/src/client.rs` builds the proxy client from the configured URL; there is no direct-fallback branch. The CLI and README document `--proxy` as an explicit route, not a best-effort hint.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
