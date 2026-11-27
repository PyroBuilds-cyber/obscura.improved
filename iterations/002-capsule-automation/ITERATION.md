# Iteration 002 — capsule automation

**Status:** sealed
**Date:** 2026-11-27
**Repository:** `PyroBuilds-cyber/obscura.improved`
**Branch:** `main`
**Base commit:** `a330c27` — *chore(iterations): add tag dictionary and path map capsules*

## Why this capsule exists

001 recorded the fork as cloned. This is the first change set on top of it, and
it is deliberately about the capsule system itself: the tag dictionary was hand
written, so the first real diff had no automated way to gain tags or to rebuild
the dictionary from them.

`AgenticBrain.new` already knows how to read a unified diff, insert
`[TAG: NAME]` comments (`memory tag`) and generate a dictionary from those
comments (`memory dictionary`). The missing piece was the bridge between those
commands and this repository: the right `--git` path, the capsule output
directory and the merge order.

## What changed

| Path | Change |
|------|--------|
| `scripts/iterations/capsule.py` | New wrapper: `tag` runs the brain's diff tagger against this checkout, `dictionary` seeds and rebuilds the capsule's `dictionary.json`. |
| `iterations/README.md` | Documents the two commands, the exact brain invocations behind them, and the new steps in "Starting a new iteration". |
| `iterations/002-capsule-automation/` | This capsule. |

The wrapper adds no tagging logic of its own. It passes the change set through
and keeps the two commands in one place so a capsule cannot silently skip them.

## Tags added

`CAPSULE`, `RUN_BRAIN`, `TAG_COMMAND`, `DICTIONARY_COMMAND` and `MAIN`, all in
`scripts/iterations/capsule.py`. They name the wrapper, the brain invocation and
the two subcommands.

## Verification

```bash
python projects/obscura/scripts/iterations/capsule.py tag --id 002-capsule-automation --filter 'scripts/iterations/capsule\.py$'
python projects/obscura/scripts/iterations/capsule.py tag --id 002-capsule-automation --filter 'scripts/iterations/capsule\.py$' --apply
python projects/obscura/scripts/iterations/capsule.py dictionary --id 002-capsule-automation --seed-from 001-baseline
```

- `tag` planned five comments in `scripts/iterations/capsule.py` (lines 2, 42,
  56, 79 and 101) and `--apply` wrote all five. A second dry run of the same
  diff plans nothing: the comments sit above the lines they name and re-tagging
  is refused.
- `dictionary` scanned 373 files and rebuilt `dictionary.json` with 39 tags:
  the 34 hand-written tags of 001 stayed `active` with no comments yet, and the
  five new tags were recorded with one occurrence each in
  `scripts/iterations/capsule.py`.
- Editing the five generated definitions and rebuilding again kept them, so a
  hand-written definition wins over the generated fallback exactly as 001
  promised.
- The capsule's path map uses repository paths (`scripts/iterations/capsule.py`),
  not workspace paths; paths are stripped by `--strip-prefix`.

## Open items

- The first performance iteration is 003; it is the first capsule that uses this
  path for a code diff, and the first one whose dictionary is mostly generated.
