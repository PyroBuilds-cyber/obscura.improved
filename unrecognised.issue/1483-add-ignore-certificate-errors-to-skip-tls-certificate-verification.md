# #1483: Add --ignore-certificate-errors to skip TLS certificate verification

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1483
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

`--ignore-certificate-errors` is a new security-sensitive escape hatch. Its absence is a capability gap, not a bug in an implemented flag.

## Evidence

No such flag exists in the CLI; the issue explicitly asks to add one.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
