# #1157: RFC: Persistent storage architecture (localStorage disk sync, ACID IndexedDB via redb, CacheStorage)

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1157
- State when audited: open
- Classification: **RFC / feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

This is an RFC for persistent localStorage, IndexedDB and CacheStorage architecture. It proposes a multi-phase design, not a report of an implemented behavior that fails.

## Evidence

The title starts `RFC`; the body proposes three phased storage layers.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
