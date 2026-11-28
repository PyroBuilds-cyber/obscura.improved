# `_sys` — live documentation harness

This directory contains the tooling that documents the research while it happens, instead of reconstructing it afterwards.

## What it does

`livedoc.py` appends every step to an append-only ledger and mirrors the important ones into the workspace brain:

```
improvements.map-doc/
├── _live/
│   ├── events.ndjson     # append-only source of truth
│   └── state.json        # session id, purpose, sequence
├── _sys/
│   ├── livedoc.py        # the harness
│   └── README.md         # this file
├── LIVE-LOG.md           # generated timeline + evidence trail
└── RESEARCH-LEDGER.md    # generated source/claim table
```

- **Ledger**: one JSON object per line, with `seq`, `ts`, `session`, `kind`, `message`, `phase`, `tags`, `url`, `claim`, `level`, `source_type`.
- **Brain mirror**: `research`, `decision`, `milestone` and `measurement` events are also written to the AgenticBrain journal for project `obscura`, so the durable memory survives even if the docs folder is moved.
- **Rendered views**: `LIVE-LOG.md` and `RESEARCH-LEDGER.md` are regenerated from the ledger; never edit them by hand.

## Commands

Run from this directory (or pass the full path):

```bash
python _sys/livedoc.py start "purpose" --phase 0
python _sys/livedoc.py log research "what was learned" \
  --claim "what it supports" \
  --url https://example.com/paper \
  --level verified|supported|inference|hypothesis \
  --source-type paper|blog|docs|production|standard|measurement|benchmark \
  --tags html,parsing --phase 3
python _sys/livedoc.py log decision "what was decided and why" --phase 3
python _sys/livedoc.py log measurement "before/after numbers" --phase 4
python _sys/livedoc.py snapshot        # repo state + doc word counts
python _sys/livedoc.py render          # regenerate the two Markdown views
python _sys/livedoc.py check           # ledger, planned docs, internal links
python _sys/livedoc.py status
```

`check` exits non-zero if a planned document is missing or an internal link is broken, so it can be used as a pre-handover gate.

## Design rules

1. The ledger is append-only. Never rewrite or delete events; add a new one.
2. Anything that changes a conclusion gets a `decision` event with the reason.
3. Anything numeric gets a `measurement` event with the command and environment.
4. Anything external gets a `research` event with URL, claim and evidence level.
5. The Markdown files are derived artifacts; the ledger is the truth.

## Evidence levels

| Level | Meaning |
|---|---|
| `verified` | controlled measurement or normative specification |
| `supported` | peer-reviewed mechanism or production system report |
| `inference` | mechanism is sound, number is not measured on Obscura |
| `hypothesis` | proposed experiment |
