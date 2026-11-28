# #1333: robots.txt is refetched by every worker process and CLI invocation

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1333
- State when audited: open
- Classification: **feature request (shared robots cache), tracked by PR #1334**
- Audit date: 2026-11-28
- Repository revision: `c314827` plus this audit pass

## Why this is not counted as a defect

The per-process `RobotsCache` behaves as its current design says: each process fetches and remembers robots.txt for itself. The report asks for a new `--robots-cache-dir` / `OBSCURA_ROBOTS_CACHE_DIR` mechanism with 24-hour expiry and atomic merge-back, and states "Fix in #1334." That is new cross-process cache infrastructure and an open implementation PR, not a broken existing cache contract. Reusing `--storage-dir` is explicitly rejected because it would also share cookies and localStorage.

## Evidence

- The cache is per process by construction; no shared cache flag exists.
- The issue proposes a flag, file format, expiry policy and atomic rename.
- The report names PR #1334 as the implementation.

## What would change this verdict

A documented cross-process robots cache, or a regression in the per-process cache. The feature
and its PR remain valid work; this folder records that it is not an unfixed defect.
