#!/usr/bin/env python3
"""Render-intent A/B on the 40-URL real-site corpus, c4, 3 interleaved repeats."""
import json
import statistics
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_driver as bd

bd.CONFIGS = [("real-c4-40", bd.TMP / "corpus40.txt", 4, False)]
bd.REPEATS = 3
bd.RAW = bd.TMP / "bench-raw-renderintent"
bd.RAW.mkdir(exist_ok=True)

code = bd.main()
rows = json.loads((bd.TMP / "bench-results.json").read_text(encoding="utf-8"))
for build in ("original", "new"):
    sel = [r for r in rows if r["build"] == build]
    print(
        f"{build}: wall median={statistics.median(r['wall_s'] for r in sel):.3f}s "
        f"cpu median={statistics.median(r['cpu_total_s'] for r in sel):.3f}s "
        f"errors={sum(r['task_errors'] for r in sel)}"
    )
raise SystemExit(code)
