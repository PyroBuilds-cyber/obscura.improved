# #1465: [feature] Configurable per-request timeout instead of the fixed 30 s total

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1465
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

Configurable per-request total/idle timeouts are new configuration. The current fixed 30-second request timeout is documented behavior, not an unintended regression.

## Evidence

The issue proposes new `OBSCURA_REQUEST_*_TIMEOUT_MS` variables; the existing 30 s cap is the current contract.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
