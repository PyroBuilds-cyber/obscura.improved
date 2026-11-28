#!/usr/bin/env python3
"""Real static/SSR lazy-vs-eager A/B for Obscura.

Same binary, same URLs, only OBSCURA_LAZY_JS differs. Measures whole-process-tree
wall/CPU/peak-RSS at c1 and c4, records per-URL scrape results, checks title/error
parity, and separately hashes Markdown output from `fetch` for content parity.
"""
import ctypes
import hashlib
import json
import os
import pathlib
import statistics
import subprocess
import sys
import threading
import time
from ctypes import wintypes
from datetime import datetime, timezone

ROOT = pathlib.Path(__file__).resolve().parents[2]
BIN = ROOT / "target" / "release" / "obscura.exe"
CORPUS = pathlib.Path(os.environ.get(
    "REAL_AB_CORPUS",
    ROOT / "benchmarks.tracker" / "corpora" / "real-static-ssr.json",
))
OUT = pathlib.Path(os.environ.get(
    "REAL_AB_OUT",
    ROOT / "benchmarks.tracker" / "data" / "phase-1.3-real-static-ssr.json",
))
ROUNDS = int(os.environ.get("REAL_AB_ROUNDS", "5"))
CONCURRENCIES = (1, 4)
TIMEOUT = 45


class FILETIME(ctypes.Structure):
    _fields_ = [("dwLowDateTime", wintypes.DWORD), ("dwHighDateTime", wintypes.DWORD)]


class PROCESSENTRY32W(ctypes.Structure):
    _fields_ = [
        ("dwSize", wintypes.DWORD), ("cntUsage", wintypes.DWORD),
        ("th32ProcessID", wintypes.DWORD), ("th32DefaultHeapID", ctypes.c_size_t),
        ("th32ModuleID", wintypes.DWORD), ("cntThreads", wintypes.DWORD),
        ("th32ParentProcessID", wintypes.DWORD), ("pcPriClassBase", ctypes.c_long),
        ("dwFlags", wintypes.DWORD), ("szExeFile", wintypes.WCHAR * 260),
    ]


class PROCESS_MEMORY_COUNTERS(ctypes.Structure):
    _fields_ = [
        ("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD),
        ("PeakWorkingSetSize", ctypes.c_size_t), ("WorkingSetSize", ctypes.c_size_t),
        ("QuotaPeakPagedPoolUsage", ctypes.c_size_t), ("QuotaPagedPoolUsage", ctypes.c_size_t),
        ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t), ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
        ("PagefileUsage", ctypes.c_size_t), ("PeakPagefileUsage", ctypes.c_size_t),
    ]


kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
psapi = ctypes.WinDLL("psapi", use_last_error=True)
kernel32.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
kernel32.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
kernel32.Process32FirstW.argtypes = [wintypes.HANDLE, ctypes.POINTER(PROCESSENTRY32W)]
kernel32.Process32FirstW.restype = wintypes.BOOL
kernel32.Process32NextW.argtypes = [wintypes.HANDLE, ctypes.POINTER(PROCESSENTRY32W)]
kernel32.Process32NextW.restype = wintypes.BOOL
kernel32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
kernel32.OpenProcess.restype = wintypes.HANDLE
kernel32.GetProcessTimes.argtypes = [
    wintypes.HANDLE, ctypes.POINTER(FILETIME), ctypes.POINTER(FILETIME),
    ctypes.POINTER(FILETIME), ctypes.POINTER(FILETIME),
]
kernel32.GetProcessTimes.restype = wintypes.BOOL
kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
kernel32.CloseHandle.restype = wintypes.BOOL
psapi.GetProcessMemoryInfo.argtypes = [
    wintypes.HANDLE, ctypes.POINTER(PROCESS_MEMORY_COUNTERS), wintypes.DWORD,
]
psapi.GetProcessMemoryInfo.restype = wintypes.BOOL
INVALID_HANDLE_VALUE = ctypes.c_void_p(-1).value


def snapshot_processes():
    snapshot = kernel32.CreateToolhelp32Snapshot(0x2, 0)
    if snapshot == INVALID_HANDLE_VALUE:
        return []
    entries = []
    entry = PROCESSENTRY32W()
    entry.dwSize = ctypes.sizeof(PROCESSENTRY32W)
    ok = kernel32.Process32FirstW(snapshot, ctypes.byref(entry))
    while ok:
        entries.append((entry.th32ProcessID, entry.th32ParentProcessID))
        ok = kernel32.Process32NextW(snapshot, ctypes.byref(entry))
    kernel32.CloseHandle(snapshot)
    return entries


def process_tree(root_pid):
    children = {}
    for pid, parent in snapshot_processes():
        children.setdefault(parent, []).append(pid)
    seen = {root_pid}
    queue = [root_pid]
    while queue:
        parent = queue.pop()
        for child in children.get(parent, []):
            if child not in seen:
                seen.add(child)
                queue.append(child)
    return seen


def open_handle(pid):
    handle = kernel32.OpenProcess(0x0410, False, pid)
    if not handle:
        handle = kernel32.OpenProcess(0x1000, False, pid)
    return handle


def cpu_seconds(handle):
    if not handle:
        return None
    created, exited, kernel, user = FILETIME(), FILETIME(), FILETIME(), FILETIME()
    if not kernel32.GetProcessTimes(
        handle, ctypes.byref(created), ctypes.byref(exited),
        ctypes.byref(kernel), ctypes.byref(user),
    ):
        return None
    k = ((kernel.dwHighDateTime << 32) | kernel.dwLowDateTime) / 1e7
    u = ((user.dwHighDateTime << 32) | user.dwLowDateTime) / 1e7
    return k + u


def working_set(handle):
    if not handle:
        return 0
    counters = PROCESS_MEMORY_COUNTERS()
    counters.cb = ctypes.sizeof(PROCESS_MEMORY_COUNTERS)
    if not psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.cb):
        return 0
    return counters.WorkingSetSize


def mode_env(lazy):
    env = os.environ.copy()
    env["OBSCURA_LAZY_JS"] = "1" if lazy else "0"
    env.pop("OBSCURA_ALLOW_PRIVATE_NETWORK", None)
    return env


def run_once(urls, lazy, concurrency):
    command = [
        str(BIN), "scrape", *urls,
        "--concurrency", str(concurrency), "--timeout", str(TIMEOUT),
        "--format", "json", "--quiet",
    ]
    env = mode_env(lazy)
    started = time.perf_counter()
    proc = subprocess.Popen(
        command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=env,
    )
    handles = {}
    cpu = {}
    peak_rss = 0
    peak_procs = 0
    stop = threading.Event()

    def sample():
        nonlocal peak_rss, peak_procs
        tree = process_tree(proc.pid)
        for pid in tree:
            if pid not in handles:
                handles[pid] = open_handle(pid)
            value = cpu_seconds(handles[pid])
            if value is not None and 0.0 <= value <= 600.0:
                cpu[pid] = max(cpu.get(pid, 0.0), value)
        rss = sum(working_set(handle) for handle in handles.values())
        peak_rss = max(peak_rss, rss)
        peak_procs = max(peak_procs, len(tree))

    def poll():
        while not stop.is_set():
            sample()
            stop.wait(0.01)
        sample()

    poller = threading.Thread(target=poll, daemon=True)
    poller.start()
    try:
        stdout, stderr = proc.communicate(timeout=300)
    finally:
        stop.set()
        poller.join(timeout=2)
    wall = time.perf_counter() - started
    for pid, handle in handles.items():
        value = cpu_seconds(handle)
        if value is not None:
            cpu[pid] = max(cpu.get(pid, 0.0), value)
        kernel32.CloseHandle(handle)
    if proc.returncode != 0:
        raise RuntimeError(
            f"lazy={lazy} c={concurrency} exit={proc.returncode}: {stderr[-1600:]}"
        )
    report = json.loads(stdout)
    rows = []
    for row in report.get("results", []):
        item = dict(row)
        item["url"] = item.get("url", "").strip()
        rows.append(item)
    return {
        "lazy": lazy,
        "concurrency": concurrency,
        "wall_s": wall,
        "cpu_s": sum(cpu.values()),
        "peak_rss_mb": peak_rss / (1024 * 1024),
        "peak_processes": peak_procs,
        "reported_ms": report.get("total_time_ms"),
        "results": rows,
        "errors": [row for row in rows if "error" in row],
    }


def run_with_retry(urls, lazy, concurrency, round_index):
    last = None
    last_error = None
    for attempt in (1, 2):
        try:
            result = run_once(urls, lazy, concurrency)
            result.update({"round": round_index, "attempt": attempt})
            if not result["errors"]:
                return result
            last = result
            last_error = f"{len(result['errors'])} task error(s)"
        except Exception as exc:  # process failure, parse failure, timeout
            last_error = str(exc)
            if attempt == 2:
                raise
    last["retry_reason"] = last_error
    return last


def title_key(row):
    return row.get("url", "").strip()


def title_snapshot(run):
    return {
        title_key(row): (row.get("title"), row.get("error"))
        for row in run["results"]
    }


def parity_check(runs, corpus_urls):
    by_pair = {}
    for run in runs:
        by_pair.setdefault((run["round"], run["concurrency"]), {})[run["lazy"]] = run
    mismatches = []
    pairs = 0
    for (round_index, concurrency), modes in sorted(by_pair.items()):
        if True not in modes or False not in modes:
            mismatches.append({
                "round": round_index, "concurrency": concurrency,
                "reason": "missing lazy/eager pair",
            })
            continue
        pairs += 1
        lazy = title_snapshot(modes[True])
        eager = title_snapshot(modes[False])
        if set(lazy) != set(eager) or set(lazy) != set(corpus_urls):
            mismatches.append({
                "round": round_index, "concurrency": concurrency,
                "reason": "URL set mismatch",
                "missing": sorted(set(corpus_urls) - (set(lazy) & set(eager))),
            })
            continue
        for url in corpus_urls:
            if lazy[url] != eager[url]:
                mismatches.append({
                    "round": round_index, "concurrency": concurrency,
                    "url": url, "lazy": lazy[url], "eager": eager[url],
                })
    return {"pairs": pairs, "mismatches": mismatches, "ok": not mismatches}


def fetch_digest(url, lazy):
    command = [
        str(BIN), "fetch", url, "--dump", "markdown",
        "--wait", "0", "--timeout", str(TIMEOUT), "--quiet",
    ]
    try:
        result = subprocess.run(
            command, capture_output=True, timeout=180, env=mode_env(lazy),
        )
    except subprocess.TimeoutExpired:
        return {"error": "timeout", "bytes": 0, "sha256": None}
    if result.returncode != 0:
        return {
            "error": (result.stderr or b"").decode("utf-8", "replace")[-400:],
            "bytes": len(result.stdout or b""),
            "sha256": None,
        }
    data = result.stdout or b""
    return {
        "error": None,
        "bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
    }


def content_parity(urls, classes):
    rows = []
    for index, url in enumerate(urls):
        order = (True, False) if index % 2 == 0 else (False, True)
        result = {"url": url, "class": classes[url]}
        for lazy in order:
            result["lazy" if lazy else "eager"] = fetch_digest(url, lazy)
        lazy = result["lazy"]
        eager = result["eager"]
        result["same"] = (
            lazy["error"] is None and eager["error"] is None
            and lazy["sha256"] == eager["sha256"]
        )
        rows.append(result)
        print(
            f"parity {url}: same={result['same']} "
            f"lazy={lazy['bytes']}B eager={eager['bytes']}B",
            flush=True,
        )
    return {
        "rows": rows,
        "ok": all(row["same"] for row in rows),
        "mismatches": [row for row in rows if not row["same"]],
    }


def median(values):
    return round(statistics.median(values), 4)


def main():
    corpus = json.loads(CORPUS.read_text(encoding="utf-8"))
    urls = [row["url"].strip() for row in corpus]
    classes = {row["url"].strip(): row["class"] for row in corpus}
    if len(urls) < 2 or len(urls) != len(set(urls)):
        raise SystemExit(f"expected at least 2 unique URLs, got {len(urls)}/{len(set(urls))}")
    if not BIN.exists():
        raise SystemExit(f"missing binary: {BIN}")
    binary_sha = hashlib.sha256(BIN.read_bytes()).hexdigest()
    print(f"binary={BIN} sha256={binary_sha}", flush=True)
    print(f"corpus={len(urls)} urls; rounds={ROUNDS}; c={CONCURRENCIES}", flush=True)

    # Warm every mode/concurrency once; not recorded.
    for concurrency in CONCURRENCIES:
        for lazy in (True, False):
            try:
                warm = run_once(urls, lazy, concurrency)
                print(
                    f"warm c{concurrency} {'lazy' if lazy else 'eager'}: "
                    f"wall={warm['wall_s']:.3f}s errors={len(warm['errors'])}",
                    flush=True,
                )
            except Exception as exc:
                print(f"warm c{concurrency} failed: {exc}", flush=True)

    runs = []
    for concurrency in CONCURRENCIES:
        for round_index in range(1, ROUNDS + 1):
            order = (True, False) if (round_index + concurrency) % 2 == 0 else (False, True)
            for lazy in order:
                row = run_with_retry(urls, lazy, concurrency, round_index)
                runs.append(row)
                print(
                    f"round {round_index} c{concurrency} "
                    f"{'lazy' if lazy else 'eager'}: wall={row['wall_s']:.4f}s "
                    f"cpu={row['cpu_s']:.4f}s rss={row['peak_rss_mb']:.1f}MB "
                    f"procs={row['peak_processes']} errors={len(row['errors'])}",
                    flush=True,
                )

    summary = {}
    for concurrency in CONCURRENCIES:
        for lazy in (False, True):
            group = [
                row for row in runs
                if row["concurrency"] == concurrency and row["lazy"] == lazy
            ]
            label = f"{'lazy' if lazy else 'eager'}-c{concurrency}"
            summary[label] = {
                "wall_s": median([row["wall_s"] for row in group]),
                "cpu_s": median([row["cpu_s"] for row in group]),
                "peak_rss_mb": median([row["peak_rss_mb"] for row in group]),
                "peak_processes": int(median([row["peak_processes"] for row in group])),
                "reported_ms": int(median([row["reported_ms"] for row in group if row["reported_ms"] is not None])),
                "wall_min_s": round(min(row["wall_s"] for row in group), 4),
                "wall_max_s": round(max(row["wall_s"] for row in group), 4),
                "runs": len(group),
                "task_errors": sum(len(row["errors"]) for row in group),
            }

    deltas = {}
    for concurrency in CONCURRENCIES:
        eager = summary[f"eager-c{concurrency}"]
        lazy = summary[f"lazy-c{concurrency}"]
        deltas[f"c{concurrency}"] = {
            metric: round((eager[metric] - lazy[metric]) / eager[metric] * 100, 2)
            for metric in ("wall_s", "cpu_s", "peak_rss_mb")
        }

    paired = {}
    for concurrency in CONCURRENCIES:
        per_metric = {metric: [] for metric in ("wall_s", "cpu_s", "peak_rss_mb")}
        per_metric_pct = {metric: [] for metric in ("wall_s", "cpu_s", "peak_rss_mb")}
        for round_index in range(1, ROUNDS + 1):
            by_mode = {
                row["lazy"]: row for row in runs
                if row["round"] == round_index and row["concurrency"] == concurrency
            }
            if True not in by_mode or False not in by_mode:
                continue
            for metric in per_metric:
                diff = by_mode[True][metric] - by_mode[False][metric]
                per_metric[metric].append(diff)
                per_metric_pct[metric].append(diff / by_mode[False][metric] * 100)
        paired[f"c{concurrency}"] = {
            "rounds": len(per_metric["wall_s"]),
            **{
                metric: {
                    "median_lazy_minus_eager": round(statistics.median(values), 4),
                    "median_pct_of_eager": round(statistics.median(per_metric_pct[metric]), 2),
                    "values": [round(value, 4) for value in values],
                }
                for metric, values in per_metric.items()
            },
        }

    per_class = {}
    for concurrency in CONCURRENCIES:
        for lazy in (False, True):
            label = f"{'lazy' if lazy else 'eager'}-c{concurrency}"
            group = [
                row for row in runs
                if row["concurrency"] == concurrency and row["lazy"] == lazy
            ]
            for cls in ("static", "ssr"):
                times = [
                    item["time_ms"] for row in group for item in row["results"]
                    if classes.get(item["url"]) == cls and "time_ms" in item
                ]
                key = f"{label}-{cls}"
                per_class[key] = {
                    "samples": len(times),
                    "median_ms": round(statistics.median(times), 1) if times else None,
                }

    parity = parity_check(runs, set(urls))
    print(f"title/error parity: pairs={parity['pairs']} mismatches={len(parity['mismatches'])}", flush=True)
    content = content_parity(urls, classes)
    print(f"markdown parity: mismatches={len(content['mismatches'])}", flush=True)

    result = {
        "meta": {
            "generated_at": datetime.now(timezone.utc).isoformat(),
            "binary": str(BIN),
            "binary_sha256": binary_sha,
            "corpus": str(CORPUS),
            "urls": len(urls),
            "static_urls": sum(classes[u] == "static" for u in urls),
            "ssr_urls": sum(classes[u] == "ssr" for u in urls),
            "rounds": ROUNDS,
            "concurrencies": list(CONCURRENCIES),
            "timeout_s": TIMEOUT,
            "warmups": "one lazy and one eager run per concurrency",
            "sampling": "process tree every 10 ms; CPU=GetProcessTimes sum, RSS=WorkingSetSize sum",
            "mode_env": "OBSCURA_LAZY_JS=1 vs 0; same binary and URLs",
            "title_parity": "scrape title and error presence for every URL in every round",
            "content_parity": "fetch --dump markdown SHA-256 once per URL and mode after timing",
        },
        "corpus": corpus,
        "runs": runs,
        "summary": summary,
        "deltas_pct": deltas,
        "paired_deltas": paired,
        "per_class": per_class,
        "parity": {"title_error": parity, "markdown": content},
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(result, indent=2), encoding="utf-8", newline="\n")
    print(f"wrote {OUT}", flush=True)
    print(json.dumps({"summary": summary, "deltas_pct": deltas, "paired_deltas": paired, "per_class": per_class}, indent=2), flush=True)
    if not parity["ok"] or not content["ok"]:
        print("PARITY FAILURES PRESENT", flush=True)


if __name__ == "__main__":
    main()
