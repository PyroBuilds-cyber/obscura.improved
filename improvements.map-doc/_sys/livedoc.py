#!/usr/bin/env python3
"""livedoc - live documentation harness for the Obscura improvements map.

Every research step, decision, measurement and milestone is appended to an
append-only NDJSON ledger and mirrored into the AgenticBrain journal, so the
work is documented while it happens rather than reconstructed afterwards.
Rendered Markdown is generated from the ledger; the ledger is the source of
truth.

Usage (from anywhere):
  python livedoc.py start "purpose"
  python livedoc.py log <kind> "message" [--tags a,b] [--url U] [--claim C]
                        [--level verified|supported|inference|hypothesis]
                        [--phase N] [--source-type paper|blog|docs|prototype|production]
  python livedoc.py snapshot
  python livedoc.py render
  python livedoc.py status
  python livedoc.py check

Kinds: research, decision, milestone, measurement, risk, open-question, note.
"""

from __future__ import annotations

import argparse
import datetime as _dt
import json
import os
import re
import subprocess
import sys
import uuid
from pathlib import Path

HERE = Path(__file__).resolve().parent
DOCROOT = HERE.parent
LIVE = DOCROOT / "_live"
EVENTS = LIVE / "events.ndjson"
STATE = LIVE / "state.json"
LIVE_LOG = DOCROOT / "LIVE-LOG.md"
RESEARCH_LEDGER = DOCROOT / "RESEARCH-LEDGER.md"

DOC_PLAN = [
    "README.md",
    "01-theoretical-limits.md",
    "02-cost-model-and-baseline.md",
    "03-cpu-execution.md",
    "04-memory-hierarchy.md",
    "05-network-physics-and-protocols.md",
    "06-html-css-dom.md",
    "07-javascript-runtime.md",
    "08-layout-text-raster.md",
    "09-cdp-mcp-serialization.md",
    "10-storage-and-startup.md",
    "11-orchestration-and-os.md",
    "12-x4-ledger.md",
    "13-frontier-physics.md",
    "14-research-corpus.md",
    "15-implementation-blueprint.md",
    "16-measurement-and-verification.md",
    "17-glossary-and-constants.md",
]


def now() -> str:
    return _dt.datetime.now(_dt.timezone.utc).isoformat(timespec="seconds")


def load_state() -> dict:
    if STATE.exists():
        try:
            return json.loads(STATE.read_text(encoding="utf-8"))
        except Exception:
            pass
    return {"session_id": None, "purpose": None, "started": None, "seq": 0}


def save_state(state: dict) -> None:
    LIVE.mkdir(parents=True, exist_ok=True)
    STATE.write_text(json.dumps(state, indent=2), encoding="utf-8")


def append_event(event: dict) -> None:
    LIVE.mkdir(parents=True, exist_ok=True)
    with EVENTS.open("a", encoding="utf-8") as fh:
        fh.write(json.dumps(event, ensure_ascii=False) + "\n")


def read_events() -> list[dict]:
    if not EVENTS.exists():
        return []
    out = []
    for line in EVENTS.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            out.append(json.loads(line))
        except json.JSONDecodeError:
            continue
    return out


def find_brain() -> Path | None:
    for parent in [DOCROOT, *DOCROOT.parents]:
        cand = parent / "AgenticBrain.new" / "bin" / "agent-memory.cmd"
        if cand.exists():
            return cand
    return None


def brain(args: list[str], timeout: int = 60) -> str | None:
    exe = find_brain()
    if exe is None:
        return None
    env = dict(os.environ)
    env.setdefault("AGENT_MEMORY_AGENT", "buffy-main")
    cmd = ["cmd", "/c", str(exe), "--project", "obscura", *args]
    try:
        proc = subprocess.run(
            cmd, capture_output=True, text=True, timeout=timeout, env=env
        )
        text = (proc.stdout or "").strip()
        if proc.returncode != 0:
            sys.stderr.write(f"[livedoc] brain warning ({proc.returncode}): {(proc.stderr or text)[:300]}\n")
            return None
        return text
    except Exception as exc:  # brain must never break the ledger
        sys.stderr.write(f"[livedoc] brain unavailable: {exc}\n")
        return None


def new_event(kind: str, message: str, **extra) -> dict:
    state = load_state()
    state["seq"] = int(state.get("seq", 0)) + 1
    if not state.get("session_id"):
        state["session_id"] = uuid.uuid4().hex[:12]
        state["started"] = now()
    save_state(state)
    event = {
        "seq": state["seq"],
        "ts": now(),
        "session": state["session_id"],
        "kind": kind,
        "message": message,
    }
    event.update({k: v for k, v in extra.items() if v not in (None, "", [])})
    return event


def cmd_start(args: argparse.Namespace) -> int:
    state = load_state()
    state.update(
        {
            "session_id": uuid.uuid4().hex[:12],
            "purpose": args.purpose,
            "started": now(),
            "seq": int(state.get("seq", 0)),
        }
    )
    save_state(state)
    event = new_event("session", args.purpose, phase=args.phase)
    append_event(event)
    brain(["session", "start", args.purpose[:120]])
    brain(["task", "start", f"Improvements map: {args.purpose[:80]}",
           "--plan", "Research-backed limits map under improvements.map-doc"])
    print(f"session {state['session_id']} started: {args.purpose}")
    return 0


def cmd_log(args: argparse.Namespace) -> int:
    extra = {
        "phase": args.phase,
        "tags": [t.strip() for t in (args.tags or "").split(",") if t.strip()],
        "url": args.url,
        "claim": args.claim,
        "level": args.level,
        "source_type": args.source_type,
    }
    event = new_event(args.kind, args.message, **extra)
    event["id"] = f"ev-{event['seq']:05d}"
    append_event(event)
    if args.kind in {"research", "decision", "milestone", "measurement"}:
        body = args.message
        if args.claim:
            body += f"\n\nClaim: {args.claim}"
        if args.url:
            body += f"\nSource: {args.url}"
        if args.level:
            body += f"\nEvidence: {args.level}"
        brain(["journal", "add", body[:1500], "--kind",
               {"research": "reference", "decision": "decision", "measurement": "result"}.get(args.kind, "note")])
    print(json.dumps(event, ensure_ascii=False))
    return 0


def git_snapshot() -> dict:
    repo = DOCROOT.parent
    out = {}
    try:
        out["head"] = subprocess.run(
            ["git", "-C", str(repo), "rev-parse", "--short", "HEAD"],
            capture_output=True, text=True, timeout=20,
        ).stdout.strip()
        status = subprocess.run(
            ["git", "-C", str(repo), "status", "--porcelain"],
            capture_output=True, text=True, timeout=20,
        ).stdout.strip().splitlines()
        out["dirty_files"] = len(status)
    except Exception:
        pass
    docs = {}
    for p in sorted(DOCROOT.glob("*.md")):
        try:
            docs[p.name] = len(p.read_text(encoding="utf-8").split())
        except Exception:
            docs[p.name] = 0
    out["doc_words"] = docs
    out["doc_words_total"] = sum(docs.values())
    out["doc_count"] = len(docs)
    out["missing_planned_docs"] = [d for d in DOC_PLAN if not (DOCROOT / d).exists()]
    return out


def cmd_snapshot(args: argparse.Namespace) -> int:
    snap = git_snapshot()
    event = new_event("snapshot", "repository and document snapshot", **snap)
    append_event(event)
    print(json.dumps(snap, indent=2))
    return 0


def cmd_render(args: argparse.Namespace) -> int:
    events = read_events()
    state = load_state()
    counts: dict[str, int] = {}
    for e in events:
        counts[e["kind"]] = counts.get(e["kind"], 0) + 1
    by_phase: dict[str, list[dict]] = {}
    for e in events:
        by_phase.setdefault(str(e.get("phase") or "unphased"), []).append(e)

    lines: list[str] = []
    lines.append("# LIVE LOG - Obscura improvements map\n")
    lines.append("> Generated by `_sys/livedoc.py render`. The append-only ledger is "
                 "`_live/events.ndjson`; the brain journal receives the same milestones.\n")
    lines.append(f"- Generated: `{now()}`")
    lines.append(f"- Session: `{state.get('session_id')}`")
    lines.append(f"- Purpose: {state.get('purpose') or 'not started'}")
    lines.append(f"- Started: `{state.get('started')}`")
    lines.append(f"- Events: **{len(events)}** " + ", ".join(f"{k}={v}" for k, v in sorted(counts.items())))
    lines.append(f"- Documents present: **{len(list(DOCROOT.glob('*.md')))}**")
    lines.append("")

    lines.append("## Timeline\n")
    lines.append("| seq | UTC | kind | phase | entry |")
    lines.append("|---|---|---|---|---|")
    for e in events[-300:]:
        msg = str(e.get("message", "")).replace("|", "\\|").replace("\n", " ")
        if len(msg) > 220:
            msg = msg[:217] + "..."
        lines.append(f"| {e.get('seq')} | {e.get('ts','')[:19]} | `{e.get('kind')}` | "
                     f"{e.get('phase') or ''} | {msg} |")
    lines.append("")

    research = [e for e in events if e.get("kind") in {"research", "measurement"}]
    if research:
        lines.append("## Evidence trail\n")
        lines.append("| # | claim | evidence | source |")
        lines.append("|---|---|---|---|")
        for e in research:
            claim = str(e.get("claim") or e.get("message", "")).replace("|", "\\|")
            if len(claim) > 260:
                claim = claim[:257] + "..."
            url = e.get("url") or ""
            src = f"[link]({url})" if url.startswith("http") else (url or "-")
            lines.append(f"| {e.get('id')} | {claim} | `{e.get('level') or 'n/a'}` | {src} |")
        lines.append("")

    snapshots = [e for e in events if e.get("kind") == "snapshot"]
    if snapshots:
        last = snapshots[-1]
        lines.append("## Latest snapshot\n")
        lines.append(f"- HEAD `{last.get('head','?')}`, dirty files {last.get('dirty_files','?')}")
        lines.append(f"- Documents {last.get('doc_count','?')}, words {last.get('doc_words_total','?')}")
        missing = last.get("missing_planned_docs") or []
        lines.append(f"- Missing planned docs: {', '.join(missing) if missing else 'none'}")
        lines.append("")

    lines.append("## Phase index\n")
    for phase, evs in sorted(by_phase.items()):
        lines.append(f"### Phase {phase}\n")
        for e in evs[-40:]:
            lines.append(f"- `{e.get('ts','')[:19]}` **{e.get('kind')}** - {e.get('message')}")
        lines.append("")

    LIVE_LOG.write_text("\n".join(lines) + "\n", encoding="utf-8")

    led: list[str] = []
    led.append("# RESEARCH LEDGER\n")
    led.append("Every external source consulted for this map, with the claim it supports and "
               "the strength of evidence it provides. `verified` = measured in a controlled "
               "study or normative specification; `supported` = peer-reviewed mechanism or "
               "production system report; `inference` = extrapolation to Obscura; "
               "`hypothesis` = untested.\n")
    led.append(f"Generated `{now()}` from `_live/events.ndjson`.\n")
    led.append("| # | topic | claim | evidence | type | source |")
    led.append("|---|---|---|---|---|---|")
    for e in research:
        claim = str(e.get("claim") or e.get("message", "")).replace("|", "\\|")
        if len(claim) > 300:
            claim = claim[:297] + "..."
        url = e.get("url") or ""
        src = f"[{url.split('//')[-1][:60]}]({url})" if url.startswith("http") else (url or "-")
        led.append(f"| {e.get('id')} | {e.get('tags') or ''} | {claim} | `{e.get('level') or 'n/a'}` | "
                   f"{e.get('source_type') or ''} | {src} |")
    led.append("")
    RESEARCH_LEDGER.write_text("\n".join(led) + "\n", encoding="utf-8")
    print(f"rendered {LIVE_LOG.name} and {RESEARCH_LEDGER.name} from {len(events)} events")
    return 0


def cmd_status(args: argparse.Namespace) -> int:
    events = read_events()
    state = load_state()
    counts: dict[str, int] = {}
    for e in events:
        counts[e["kind"]] = counts.get(e["kind"], 0) + 1
    print(f"session   : {state.get('session_id')} started {state.get('started')}")
    print(f"purpose   : {state.get('purpose')}")
    print(f"events    : {len(events)} {counts}")
    print(f"ledger    : {EVENTS}")
    print(f"brain     : {find_brain()}")
    snap = git_snapshot()
    print(f"docs      : {snap['doc_count']} files, {snap['doc_words_total']} words")
    print(f"missing   : {snap['missing_planned_docs'] or 'none'}")
    return 0


def cmd_check(args: argparse.Namespace) -> int:
    problems = []
    if not EVENTS.exists():
        problems.append("ledger missing")
    events = read_events()
    if not events:
        problems.append("ledger empty")
    snap = git_snapshot()
    missing = snap["missing_planned_docs"]
    if missing:
        problems.append(f"missing docs: {missing}")
    # link check inside the docs folder
    for p in sorted(DOCROOT.glob("*.md")):
        text = p.read_text(encoding="utf-8")
        for target in re.findall(r"\]\(([^)#][^)]*)\)", text):
            if target.startswith(("http://", "https://", "mailto:")):
                continue
            t = target.split("#")[0]
            if t and not (DOCROOT / t).exists():
                problems.append(f"{p.name}: broken link {target}")
    words = snap["doc_words_total"]
    print(f"events={len(events)} docs={snap['doc_count']} words={words}")
    if problems:
        print("PROBLEMS:")
        for p in problems:
            print(" -", p)
        return 1
    print("OK: ledger, planned docs and internal links are consistent")
    return 0


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(prog="livedoc")
    sub = ap.add_subparsers(dest="cmd", required=True)

    s = sub.add_parser("start")
    s.add_argument("purpose")
    s.add_argument("--phase", default="0")
    s.set_defaults(fn=cmd_start)

    l = sub.add_parser("log")
    l.add_argument("kind", choices=["research", "decision", "milestone", "measurement",
                                    "risk", "open-question", "note"])
    l.add_argument("message")
    l.add_argument("--tags", default="")
    l.add_argument("--url", default="")
    l.add_argument("--claim", default="")
    l.add_argument("--level", default="", choices=["", "verified", "supported", "inference", "hypothesis"])
    l.add_argument("--source-type", default="", choices=["", "paper", "blog", "docs", "prototype", "production", "standard", "measurement", "benchmark"])
    l.add_argument("--phase", default="")
    l.set_defaults(fn=cmd_log)

    sn = sub.add_parser("snapshot")
    sn.set_defaults(fn=cmd_snapshot)

    r = sub.add_parser("render")
    r.set_defaults(fn=cmd_render)

    st = sub.add_parser("status")
    st.set_defaults(fn=cmd_status)

    c = sub.add_parser("check")
    c.set_defaults(fn=cmd_check)

    args = ap.parse_args(argv)
    return args.fn(args)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
