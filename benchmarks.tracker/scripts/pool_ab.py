import json
import pathlib
import subprocess
import sys
import time

ROOT = pathlib.Path(r"C:\Users\Public\Documents\plans")
WORK = ROOT / ".tmp"
COUNTER = WORK / "pool-accepts.txt"
BASELINE = WORK / "pool-baseline"
CURRENT = ROOT / "projects" / "obscura" / "target" / "release"
URLS = 12
ROUNDS = 3


def read_count():
    try:
        return int(COUNTER.read_text().strip())
    except (FileNotFoundError, ValueError):
        return 0


def run(binary_dir):
    before = read_count()
    command = [
        str(binary_dir / "obscura.exe"),
        "scrape",
        *[f"{BASE}/page?n={index}" for index in range(URLS)],
        "--concurrency",
        "1",
        "--timeout",
        "20",
        "--format",
        "json",
        "--allow-private-network",
        "--quiet",
    ]
    started = time.perf_counter()
    result = subprocess.run(command, capture_output=True, text=True, timeout=180)
    elapsed = time.perf_counter() - started
    after = read_count()
    if result.returncode != 0:
        raise SystemExit(f"{binary_dir} failed: {result.stderr[-2000:]}")
    report = json.loads(result.stdout)
    errors = [row for row in report["results"] if "error" in row]
    if errors:
        raise SystemExit(f"{binary_dir} task errors: {errors[:3]}")
    titles = [row.get("title") for row in report["results"]]
    if len(titles) != URLS or any(title != "pool" for title in titles):
        raise SystemExit(f"{binary_dir} returned unexpected rows: {titles}")
    return after - before, elapsed, report["total_time_ms"]


if COUNTER.exists():
    COUNTER.unlink()
server = subprocess.Popen(
    [sys.executable, str(WORK / "pool_fixture.py"), str(COUNTER)],
    stdout=subprocess.PIPE,
    text=True,
)
try:
    port = int(server.stdout.readline().strip())
    BASE = f"http://127.0.0.1:{port}"
    rows = {"baseline": [], "current": []}
    for round_index in range(ROUNDS):
        for label, directory in (("baseline", BASELINE), ("current", CURRENT)):
            accepts, elapsed, reported_ms = run(directory)
            rows[label].append(
                {"accepts": accepts, "wall_s": round(elapsed, 3), "reported_ms": reported_ms}
            )
            print(
                f"round {round_index + 1} {label}: accepts={accepts} "
                f"wall={elapsed:.3f}s reported={reported_ms}ms",
                flush=True,
            )
    print(json.dumps(rows, indent=2))
finally:
    server.terminate()
    try:
        server.wait(timeout=5)
    except subprocess.TimeoutExpired:
        server.kill()
