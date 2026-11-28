import json
import pathlib
import subprocess
import sys
import time

ROOT = pathlib.Path(r"C:\Users\Public\Documents\plans")
WORK = ROOT / ".tmp"
COUNTER = WORK / "pool-accepts.txt"
BASELINE = WORK / "pool-baseline-head"
CURRENT = ROOT / "projects" / "obscura" / "target" / "release"
URLS = 24
ROUNDS = 4


def read_count():
    try:
        return int(COUNTER.read_text().strip())
    except (FileNotFoundError, ValueError):
        return 0


def run(binary_dir, concurrency, base):
    before = read_count()
    command = [
        str(binary_dir / "obscura.exe"), "scrape",
        *[f"{base}/page?n={index}" for index in range(URLS)],
        "--concurrency", str(concurrency),
        "--timeout", "20", "--format", "json",
        "--allow-private-network", "--quiet",
    ]
    started = time.perf_counter()
    result = subprocess.run(command, capture_output=True, text=True, timeout=240)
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
    stdout=subprocess.PIPE, text=True,
)
try:
    port = int(server.stdout.readline().strip())
    base = f"http://127.0.0.1:{port}"
    rows = {}
    for concurrency in (1, 4):
        for label in ("baseline", "lazy"):
            rows[f"{label}-c{concurrency}"] = []
        for round_index in range(ROUNDS):
            for label, directory in (("baseline", BASELINE), ("lazy", CURRENT)):
                accepts, elapsed, reported_ms = run(directory, concurrency, base)
                rows[f"{label}-c{concurrency}"].append(
                    {"accepts": accepts, "wall_s": round(elapsed, 4), "reported_ms": reported_ms}
                )
                print(f"round {round_index+1} c{concurrency} {label}: accepts={accepts} wall={elapsed:.4f}s reported={reported_ms}ms", flush=True)
    print(json.dumps(rows, indent=2))
    for concurrency in (1, 4):
        print(f"--- c{concurrency} ---")
        for label in ("baseline", "lazy"):
            walls = sorted(row["wall_s"] for row in rows[f"{label}-c{concurrency}"])
            med = walls[len(walls)//2]
            print(f"{label}: median_wall={med:.4f}s min={walls[0]:.4f}s max={walls[-1]:.4f}s")
        b = sorted(row["wall_s"] for row in rows[f"baseline-c{concurrency}"])
        l = sorted(row["wall_s"] for row in rows[f"lazy-c{concurrency}"])
        print(f"median speedup: {b[len(b)//2] / l[len(l)//2]:.3f}x")
finally:
    server.terminate()
    try:
        server.wait(timeout=5)
    except subprocess.TimeoutExpired:
        server.kill()
