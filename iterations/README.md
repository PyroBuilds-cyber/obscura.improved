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

## Starting a new iteration

1. Copy the previous capsule's `dictionary.json` to the new folder.
2. Update `"updated"`, add or edit tags, bump `"schema_version"` only for a
   format change.
3. Copy the path map into the new `DICTIONARY.md` and edit it to match reality.
4. Write `ITERATION.md` with the base commit, the change, and how it was
   verified.
5. Commit the code and the capsule together.

## Index

| Iteration | Base | Summary |
|-----------|------|---------|
| [001-baseline](001-baseline/ITERATION.md) | `efe1c95` | Fork as cloned; no code changes |
