#!/usr/bin/env python3
# [TAG: CAPSULE]
"""Run the brain's tag and dictionary steps for one iteration capsule.

WHY THIS WRAPPER EXISTS
-----------------------
The capsule convention says a change set is committed with its own copy of the
tag dictionary. Two commands in the brain checkout do the mechanical part:

    memory tag         insert [TAG: NAME] comments at the lines a diff changed
    memory dictionary  rebuild dictionary.json from every tag comment

They live in a separate checkout and run from the workspace root, one directory
above this repository. Typing that path, the --git argument and the capsule
output directory for every iteration is how the steps get skipped, so they are
held here:

    python scripts/iterations/capsule.py tag --id 002-capsule-automation
    python scripts/iterations/capsule.py tag --id 002-capsule-automation --apply
    python scripts/iterations/capsule.py dictionary --id 002-capsule-automation

`tag` is a dry run unless --apply is passed. The dictionary step always writes;
the capsule is reviewed and committed by hand afterwards.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from datetime import date
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
WORKSPACE = REPO.parents[1]
CAPSULES = REPO / "iterations"
BRAIN = WORKSPACE / "AgenticBrain.new"


# [TAG: RUN_BRAIN]
def run_brain(args: list[str], brain: Path) -> int:
    """Invoke the brain CLI from the workspace root with its own PYTHONPATH."""
    src = brain / "src"
    if not (src / "agentmemory").is_dir():
        raise SystemExit(f"no brain checkout at {brain} (pass --brain)")
    env = dict(os.environ)
    env["AGENT_MEMORY_ROOT"] = str(brain)
    env["PYTHONPATH"] = str(src) + os.pathsep + env.get("PYTHONPATH", "")
    argv = [sys.executable, "-m", "agentmemory", *args]
    print("$ " + " ".join(argv), flush=True)
    return subprocess.run(argv, cwd=str(WORKSPACE), env=env).returncode


# [TAG: TAG_COMMAND]
def tag_command(args) -> int:
    if not args.ref:
        # git diff cannot see a file git does not know about yet.
        status = subprocess.run(["git", "-C", str(REPO), "status", "--porcelain"],
                                capture_output=True, text=True)
        untracked = [line[3:] for line in status.stdout.splitlines() if line.startswith("?? ")]
        if untracked:
            print("note: untracked files are invisible to git diff; `git add -N` them first:")
            for path in untracked:
                print(f"  {path}")
    argv = ["tag", "--git", "projects/obscura"]
    for flag, value in (("--ref", args.ref), ("--filter", args.filter), ("--tag", args.tag)):
        if value:
            argv += [flag, value]
    if args.apply:
        argv.append("--apply")
    code = run_brain(argv, args.brain)
    if code == 0:
        print(f"\nreview iterations/{args.id}/DICTIONARY.md, then commit the capsule with the code")
    return code


# [TAG: DICTIONARY_COMMAND]
def dictionary_command(args) -> int:
    capsule = CAPSULES / args.id
    if not capsule.is_dir():
        raise SystemExit(f"no capsule folder at {capsule}")
    target = capsule / "dictionary.json"
    if not target.is_file():
        seed = CAPSULES / args.seed_from / "dictionary.json" if args.seed_from else None
        if seed is None or not seed.is_file():
            raise SystemExit(f"{target} is missing and --seed-from did not find a dictionary")
        data = json.loads(seed.read_text(encoding="utf-8"))
        data["iteration"] = args.id
        data["updated"] = date.today().isoformat()
        target.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
        print(f"seeded {target.relative_to(REPO)} from {seed.relative_to(REPO)}")
    argv = ["dictionary", "--scope", "projects/obscura",
            "--out", f"projects/obscura/iterations/{args.id}",
            "--namespace", "OBSCURA", "--no-markdown",
            "--strip-prefix", "projects/obscura"]
    return run_brain(argv, args.brain)


# [TAG: MAIN]
def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Run the brain's tag and dictionary steps for a capsule.")
    parser.add_argument("--brain", type=Path, default=BRAIN,
                        help="brain checkout (default: AgenticBrain.new beside this repository)")
    sub = parser.add_subparsers(dest="command", required=True)

    p = sub.add_parser("tag", help="insert [TAG: NAME] comments at this iteration's diff")
    p.add_argument("--id", required=True, help="capsule id, for example 002-capsule-automation")
    p.add_argument("--ref", default="", help="git revision or range (default: the working tree)")
    p.add_argument("--filter", default="", help="regular expression on changed paths")
    p.add_argument("--tag", default="", help="force one tag name for every hunk")
    p.add_argument("--apply", action="store_true", help="write the comments (default: dry run)")
    p.set_defaults(handler=tag_command)

    p = sub.add_parser("dictionary", help="rebuild the capsule's dictionary.json from tag comments")
    p.add_argument("--id", required=True, help="capsule id")
    p.add_argument("--seed-from", default="", help="capsule to copy dictionary.json from when it is missing")
    p.set_defaults(handler=dictionary_command)

    args = parser.parse_args(argv)
    return args.handler(args)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
