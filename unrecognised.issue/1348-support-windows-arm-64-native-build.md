# #1348: Support windows arm 64 (native build)

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1348
- State when audited: open
- Classification: **platform feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

Native Windows ARM64 packaging is a new build target. The current release matrix does not claim that target; this is not a broken supported platform.

## Evidence

The issue requests support for a platform absent from the documented release matrix.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
