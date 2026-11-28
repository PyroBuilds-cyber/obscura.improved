#!/usr/bin/env python3
"""Run the local + real-site scrape benchmark against the original build and the fork.

Each measured run is a fresh `obscura scrape` process. Windows job-object
accounting captures CPU and peak commit for the whole worker tree, not just the
parent. Configurations are interleaved between builds per repeat to reduce
drift from network/cache warmth.
"""

import json
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TMP = ROOT / ".tmp"
PS = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"

BUILDS = {
    "original": TMP / "obscura-original/target/release/obscura.exe",
    "new": ROOT / "projects/obscura/target/release/obscura.exe",
}

CONFIGS = [
    # name, url list, concurrency, allow private network
    ("local-c2", TMP / "urls-local.txt", 2, True),
    ("real-c2", TMP / "urls-real.txt", 2, False),
    ("real-c4", TMP / "urls-real.txt", 4, False),
]

REPEATS = 3
RAW = TMP / "bench-raw"


def run_one(build: str, exe: Path, config: str, url_file: Path, concurrency: int,
            allow_private: bool, repeat: int) -> dict:
    label = f"{build}-{config}-r{repeat}"
    cmd = [
        PS, "-NoProfile", "-ExecutionPolicy", "Bypass",
        "-File", str(TMP / "bench_profile.ps1"),
        "-Exe", str(exe),
        "-UrlFile", str(url_file),
        "-Concurrency", str(concurrency),
        "-OutDir", str(RAW),
        "-Label", label,
        "-Repeats", "1",
    ]
    if allow_private:
        cmd.append("-AllowPrivate")

    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=900)
    if proc.returncode != 0:
        raise RuntimeError(f"{label} repeat {repeat} failed: {proc.stderr[-2000:]}")
    try:
        parsed = json.loads(proc.stdout)
    except json.JSONDecodeError:
        raise RuntimeError(f"{label} produced non-JSON output: {proc.stdout[-2000:]}")
    item = parsed[0] if isinstance(parsed, list) else parsed

    # Every run writes the scrape JSON to <label>-c<N>-r1.out.txt (Repeats=1)
    out_path = Path(item["out_file"])
    try:
        report = json.loads(out_path.read_text(encoding="utf-8-sig"))
        tasks = report.get("results", [])
        item["completed_urls"] = len(tasks)
        item["task_errors"] = sum(1 for task in tasks if "error" in task)
        item["reported_total_ms"] = report.get("total_time_ms")
    except Exception as error:  # noqa: BLE001 - report, do not hide the run
        item["completed_urls"] = 0
        item["task_errors"] = -1
        item["parse_error"] = str(error)

    item.update(build=build, config=config, repeat=repeat, exe=str(exe))
    return item


def main() -> int:
    missing = [name for name, path in BUILDS.items() if not path.exists()]
    if missing:
        print(f"missing build binaries: {missing}", file=sys.stderr)
        return 2

    RAW.mkdir(exist_ok=True)
    results = []

    # Warm every config on both builds first (OS file cache, DNS, TLS), so the
    # measured blocks differ only by the build. Warm-ups are not recorded.
    for build in ("original", "new"):
        for config, url_file, concurrency, allow_private in CONFIGS:
            print(f"warmup [{config}] {build}", flush=True)
            run_one(build, BUILDS[build], config, url_file,
                    concurrency, allow_private, 0)

    # Requested order: profile the original build, then the fork.
    for build in ("original", "new"):
        for repeat in range(1, REPEATS + 1):
            for config, url_file, concurrency, allow_private in CONFIGS:
                print(f"[{config}] {build} repeat {repeat}/{REPEATS}", flush=True)
                item = run_one(build, BUILDS[build], config, url_file,
                               concurrency, allow_private, repeat)
                print(
                    f"  wall={item['wall_s']:.3f}s cpu={item['cpu_total_s']:.3f}s "
                    f"peak={item['peak_job_commit_mb']:.1f}MB "
                    f"procs={item['total_processes']} tasks={item['completed_urls']} "
                    f"errors={item['task_errors']}",
                    flush=True,
                )
                results.append(item)

    (TMP / "bench-results.json").write_text(
        json.dumps(results, indent=2), encoding="utf-8"
    )

    print("\n=== medians (wall)s | cpu s | peak job commit MB | processes ===")
    for config, _, _, _ in CONFIGS:
        for build in ("original", "new"):
            rows = [r for r in results if r["config"] == config and r["build"] == build]
            walls = [r["wall_s"] for r in rows]
            cpus = [r["cpu_total_s"] for r in rows]
            mems = [r["peak_job_commit_mb"] for r in rows]
            procs = [r["total_processes"] for r in rows]
            print(
                f"{config:9s} {build:8s} wall={statistics.median(walls):7.3f} "
                f"(min {min(walls):.3f}) cpu={statistics.median(cpus):6.3f} "
                f"peak={statistics.median(mems):6.1f} procs={statistics.median(procs):5.0f}"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
