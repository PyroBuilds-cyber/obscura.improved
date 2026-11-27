# Iterations

This folder is the project's memory. Every meaningful change set gets its own
folder here, and every folder is self-describing: a person or an agent can open
one capsule and understand what the repository looked like at that point without
reading the code first.

This convention applies to **this project only** (the `obscura.improved` fork).
It is not shared with, and does not modify, any other project in the workspace.

## Naming

```
iterations/
  001-baseline/          <- first capsule: the fork as cloned, no edits
  002-<short-slug>/      <- next change set
  003-<short-slug>/
```

- Three-digit, zero-padded sequence. Never renumber.
- The slug is lowercase kebab-case and describes the change, not the date:
  `002-windows-build-fixes`, not `002-tuesday`.
- A capsule is written **once** and then sealed. Corrections go in the next
  capsule with a note pointing back; the old one is never rewritten.

## What every capsule contains

| File | Audience | Purpose |
|------|----------|---------|
| `ITERATION.md` | human | What changed, why, base commit, verification, open items |
| `DICTIONARY.md` | human + AI | Tag definitions **and** the file/folder path map for this iteration |
| `dictionary.json` | tools | The same tags in machine-readable form |

Every capsule carries its **own copy** of the dictionary. That is deliberate:
a capsule stays readable and searchable even if later iterations rename or
delete the things it describes.

## Tag dictionary

Tags are the vocabulary. They are written inline as:

```
[TAG: NAME]
```

- `NAME` is `UPPER_SNAKE_CASE`.
- One concept gets exactly one tag. Synonyms go in the tag's `aliases` array.
- A tag must be defined in `dictionary.json` in the same change that first uses
  it. An undefined tag is a bug.
- Never delete a tag. Set `"status": "deprecated"` instead, because older
  capsules still reference it.
- Never tag or quote secrets, tokens, keys or credentials.

The canonical machine-readable form lives per capsule at
`iterations/<id>/dictionary.json` with `"namespace": "OBSCURA"`. The
`categories` object groups tags; the `tags` object defines each one once.

## Path map

`DICTIONARY.md` contains the path map: one row per meaningful file or folder,
with its kind, the tags that apply, and what it is for. Rules:

- Every top-level entry and every crate, workflow and script directory appears.
- New paths get a row in the same change that adds them.
- Deleted paths stay in the map only inside the capsule where they still apply.
- The map describes purpose, not implementation detail; code comments already
  do the latter.

## Generating tags and the dictionary

Tag comments and `dictionary.json` are produced from the iteration's real diff,
not typed by hand. Run these from the workspace root (the folder that contains
`AgenticBrain.new/` and `projects/`):

```bash
python projects/obscura/scripts/iterations/capsule.py tag --id 002-capsule-automation
python projects/obscura/scripts/iterations/capsule.py tag --id 002-capsule-automation --apply
python projects/obscura/scripts/iterations/capsule.py dictionary --id 002-capsule-automation
```

The first `tag` call is a dry run: it prints the exact comment and line for
every tag it would insert. `--apply` writes them and backs up the previous bytes
under the brain's `store/backups/tags-*`. Pass `--ref <base>..<head>` to tag a
commit range instead of the working tree, `--filter <regex>` to limit paths, and
`--tag NAME` to force a name for prose, which has no symbol to borrow one from.

The wrapper holds two commands from the brain:

| Step | Brain command |
|------|---------------|
| tag | `memory tag --git projects/obscura [--ref BASE..HEAD] [--filter REGEX] [--tag NAME] [--apply]` |
| dictionary | `memory dictionary --scope projects/obscura --out projects/obscura/iterations/<id> --namespace OBSCURA --no-markdown --strip-prefix projects/obscura` |

`memory tag` reads a unified diff, inserts one `[TAG: NAME]` comment per
contiguous added block (splitting a brand-new file at its top-level
definitions), names the tag after the nearest definition above the change, skips
a hunk whose line no longer matches the diff, and refuses syntaxes with no
comment form. `memory dictionary` scans every tag comment in the repository and
merges it into the capsule's `dictionary.json`: existing definitions, aliases,
owners and status survive, a hand-written tag with no comments yet stays active,
and a tag that used to be found and is gone is marked `stale`, never deleted.
`--no-markdown` leaves this folder's curated `DICTIONARY.md` exactly as written.

## Starting a new iteration

1. Write `ITERATION.md` with the base commit, the change, and how it was
   verified.
2. Copy the previous capsule's `DICTIONARY.md` and edit its tags and path map to
   describe this iteration. Bump `"schema_version"` only for a format change.
3. Tag the change set: run the `tag` step above without `--apply`, review the
   plan, then run it again with `--apply`.
4. Rebuild `dictionary.json` with the `dictionary` step above, passing
   `--seed-from <previous-capsule>` the first time so the new file starts from
   the previous vocabulary. Refine the generated definitions for new tags, then
   run the step again; the merge keeps them.
5. Commit the code and the capsule together.

## Index

| Iteration | Base | Summary |
|-----------|------|---------|
| [001-baseline](001-baseline/ITERATION.md) | `efe1c95` | Fork as cloned; no code changes |
| [002-capsule-automation](002-capsule-automation/ITERATION.md) | `a330c27` | Tag and dictionary commands wired into the capsule workflow |
