# Iteration 001 — baseline

**Status:** sealed (no code changes)
**Date:** 2026-11-27
**Repository:** `PyroBuilds-cyber/obscura.improved`
**Branch:** `main`
**Commit:** `efe1c95` — *Compare performance samples within each alternating pair*
**Upstream:** `h4ckf0r0day/obscura` (Apache-2.0)

## Why this capsule exists

This is the anchor. It records the fork exactly as it was cloned, before any
edit, so later capsules can be diffed against a known point and the path map
has an origin.

## What changed

Nothing. `git status` was clean at clone time; 552 files tracked; no local
commits on top of `efe1c95`.

## Contents

| File | What it is |
|------|------------|
| `ITERATION.md` | This file |
| `DICTIONARY.md` | Tag definitions and the file/folder path map for this state |
| `dictionary.json` | Machine-readable copy of the same tags (`namespace: OBSCURA`) |

## Verification

```
git log --oneline -1   -> efe1c95 Compare performance samples within each alternating pair
git status --short     -> (clean)
git ls-files | wc -l   -> 552
```

## Open items

- The fork currently has no commits of its own. Iteration 002 is the first
  change set.
- Push access from this machine is not yet established: the local GitHub CLI is
  authenticated as a different account (`zincgeek3-ai`) that has pull-only
  rights on `PyroBuilds-cyber/obscura.improved`. See the project report in the
  chat; the capsule content does not depend on it.
