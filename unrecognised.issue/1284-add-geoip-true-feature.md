# #1284: add geoIP=true feature

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1284
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

GeoIP-derived timezone, locale, WebRTC and language spoofing is a new feature request. It is not a failure of an existing geoIP option.

## Evidence

The issue asks to add `geoip=True`/target-IP behavior; no such option exists to be broken.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
