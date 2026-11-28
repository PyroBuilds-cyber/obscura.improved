# #856: `--allow-private-network` is all-or-nothing; a scoped `--allow-network <CIDR>` would keep the metadata endpoints closed

- Issue: https://github.com/h4ckf0r0day/obscura/issues/856
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

A scoped CIDR allowlist is a security/design enhancement. The blanket `--allow-private-network` behavior is intentional; the issue asks for a narrower policy, not a fix to an implemented allowlist.

## Evidence

The proposal explicitly asks for a new `--allow-network`/`OBSCURA_ALLOW_NETWORK` policy. Current code has only the blanket flag.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
