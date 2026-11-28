#!/usr/bin/env python3
"""Clean render-intent A/B: current tree vs the same tree without the page.rs patch."""
import json
import statistics
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_driver as bd

bd.BUILDS["original"] = bd.TMP / "obscura-baseline/obscura.exe"
bd.BUILDS["new"] = bd.ROOT / "projects/obscura/target/release/obscura.exe"
bd.CONFIGS = [("real-c4-40", bd.TMP / "corpus40.txt", 4, False)]
bd.REPEATS = 3
bd.RAW = bd.TMP / "bench-raw-renderintent-clean"
bd.RAW.mkdir(exist_ok=True)
code = bd.main()
rows = json.loads((bd.TMP / "bench-results.json").read_text(encoding="utf-8"))
for build in ("original", "new"):
    sel = [r for r in rows if r["build"] == build]
    print(
        f"{build}: wall={statistics.median(r['wall_s'] for r in sel):.3f}s "
        f"cpu={statistics.median(r['cpu_total_s'] for r in sel):.3f}s "
        f"peak={statistics.median(r['peak_job_commit_mb'] for r in sel):.1f}MB "
        f"procs={statistics.median(r['total_processes'] for r in sel):.0f} "
        f"errors={sum(r['task_errors'] for r in sel)}"
    )
raise SystemExit(code)
