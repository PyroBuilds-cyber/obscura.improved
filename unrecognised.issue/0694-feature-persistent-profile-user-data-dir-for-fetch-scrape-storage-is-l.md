# #694: Feature: persistent profile / user-data-dir for fetch & scrape (storage is lost between CLI invocations)

- Issue: https://github.com/h4ckf0r0day/obscura/issues/694
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

Cross-process persistent profile/user-data-dir for `fetch` and `scrape` is a new capability. `fetch` has `--storage-dir` for cookies, but the request is for a persistent browser profile across invocations.

## Evidence

`Command::Fetch` exposes `storage_dir`, while the proposed `--user-data-dir`/profile semantics do not exist in the CLI. This is a feature request, not a broken existing contract.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
