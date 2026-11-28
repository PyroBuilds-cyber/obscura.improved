# #1220: failed to perform detect tests

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1220
- State when audited: open
- Classification: **insufficient reproduction**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

The report targets two third-party fingerprint pages and says tests stay pending, but supplies no minimal fixture, exact assertion, headers, console output, or deterministic local reproduction. It overlaps the missing fingerprint surfaces in #527/#844.

## Evidence

The body lists two external URLs and screenshots only; no minimal offline case or logs.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
