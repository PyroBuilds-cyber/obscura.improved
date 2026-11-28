#!/usr/bin/env python3
"""Paired benchmark for the issue-audit DOM fixture.

Runs the pre-audit binary and the current binary against the same local page,
alternating order, and measures whole-process wall, CPU and peak working set.
The current binary must contain all four fix markers; the pre-audit binary is
expected to miss them, which proves the fixture distinguishes the two states.
"""
import ctypes
import hashlib
import http.server
import json
import os
import pathlib
import statistics
import subprocess
import threading
import time
from ctypes import wintypes
from datetime import datetime, timezone

ROOT = pathlib.Path(__file__).resolve().parents[2]
BIN = ROOT / "target" / "release" / "obscura.exe"
BASELINE = pathlib.Path(os.environ.get(
    "AUDIT_AB_BASELINE",
    r"C:\Users\Public\Documents\plans\.tmp\obscura-pre-audit.exe",
))
OUT = pathlib.Path(os.environ.get(
    "AUDIT_AB_OUT",
    ROOT / "benchmarks.tracker" / "data" / "issue-audit-dom-ab.json",
))
ROUNDS = int(os.environ.get("AUDIT_AB_ROUNDS", "7"))
PAGES = int(os.environ.get("AUDIT_AB_PAGES", "96"))
EXPECTED = "selected=1;multiple=2;owner=root;viewport=root"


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


def run_once(binary, urls):
    command = [
        str(binary), "scrape", *urls, "--concurrency", "1",
        "--timeout", "30", "--format", "json", "--quiet",
        "--allow-private-network",
    ]
    started = time.perf_counter()
    proc = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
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
        peak_rss = max(peak_rss, sum(working_set(handle) for handle in handles.values()))
        peak_procs = max(peak_procs, len(tree))

    def poll():
        while not stop.is_set():
            sample()
            stop.wait(0.01)
        sample()

    poller = threading.Thread(target=poll, daemon=True)
    poller.start()
    try:
        stdout, stderr = proc.communicate(timeout=120)
    finally:
        stop.set()
        poller.join(timeout=2)
    wall = time.perf_counter() - started
    for pid, handle in handles.items():
        value = cpu_seconds(handle)
        if value is not None:
            cpu[pid] = max(cpu.get(pid, 0.0), value)
        kernel32.CloseHandle(handle)
    text = stdout.decode("utf-8", "replace")
    if proc.returncode != 0:
        raise RuntimeError(f"{binary} exited {proc.returncode}: {stderr[-1200:]}")
    try:
        report = json.loads(text)
    except json.JSONDecodeError as exc:
        raise RuntimeError(f"{binary} returned non-JSON: {text[:500]!r}") from exc
    results = report.get("results", [])
    task_errors = [row for row in results if row.get("error")]
    return {
        "binary": str(binary),
        "exit": proc.returncode,
        "wall_s": round(wall, 6),
        "cpu_s": round(sum(cpu.values()), 6),
        "peak_rss_mb": round(peak_rss / (1024 * 1024), 4),
        "peak_processes": peak_procs,
        "result_count": len(results),
        "task_errors": len(task_errors),
        "first_error": task_errors[0].get("error") if task_errors else None,
        "stderr": stderr.decode("utf-8", "replace")[-1200:],
    }


def probe(binary, url):
    command = [
        str(binary), "fetch", url, "--dump", "text",
        "--allow-private-network", "--wait", "0", "--timeout", "30", "--quiet",
    ]
    result = subprocess.run(command, capture_output=True, timeout=60)
    text = result.stdout.decode("utf-8", "replace")
    return {
        "binary": str(binary),
        "exit": result.returncode,
        "marker_ok": EXPECTED in text,
        "text": text.strip().replace("\r", ""),
        "stderr": result.stderr.decode("utf-8", "replace")[-1200:],
    }


def median(values):
    return round(statistics.median(values), 6)


def main():
    if not BIN.exists():
        raise SystemExit(f"missing current binary: {BIN}")
    if not BASELINE.exists():
        raise SystemExit(f"missing baseline binary: {BASELINE}")
    if BIN.resolve() == BASELINE.resolve():
        raise SystemExit("baseline and current binaries are the same file")

    class QuietHandler(http.server.SimpleHTTPRequestHandler):
        def log_message(self, format, *args):
            pass

    handler = lambda *args, **kwargs: QuietHandler(
        *args, directory=str(ROOT / "benchmarks.tracker" / "corpora"), **kwargs
    )
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    base_url = f"http://127.0.0.1:{server.server_port}/issue-audit-dom.html"
    urls = [f"{base_url}?i={index}" for index in range(PAGES)]
    print(f"url={base_url} pages={len(urls)}", flush=True)

    try:
        probe_baseline = probe(BASELINE, base_url)
        probe_current = probe(BIN, base_url)
        print(
            f"probe baseline marker={probe_baseline['marker_ok']} "
            f"exit={probe_baseline['exit']}; current marker={probe_current['marker_ok']} "
            f"exit={probe_current['exit']}",
            flush=True,
        )
        if not probe_current["marker_ok"]:
            raise SystemExit(f"current binary missing marker: {EXPECTED!r}")

        warm_baseline = run_once(BASELINE, urls)
        warm_current = run_once(BIN, urls)
        print(
            f"warm baseline errors={warm_baseline['task_errors']} "
            f"wall={warm_baseline['wall_s']:.4f}s; current errors={warm_current['task_errors']} "
            f"wall={warm_current['wall_s']:.4f}s",
            flush=True,
        )

        runs = []
        for round_index in range(1, ROUNDS + 1):
            order = (True, False) if round_index % 2 else (False, True)
            for current in order:
                binary = BIN if current else BASELINE
                result = run_once(binary, urls)
                result.update({
                    "round": round_index,
                    "order": current,
                    "variant": "current" if current else "pre-audit",
                })
                runs.append(result)
                print(
                    f"round {round_index} {'current' if current else 'pre-audit'} "
                    f"wall={result['wall_s']:.4f}s cpu={result['cpu_s']:.4f}s "
                    f"rss={result['peak_rss_mb']:.1f}MB errors={result['task_errors']}",
                    flush=True,
                )
    finally:
        server.shutdown()
        server.server_close()

    summary = {}
    for variant in ("pre-audit", "current"):
        group = [row for row in runs if row["variant"] == variant]
        summary[variant] = {
            "wall_s": median([row["wall_s"] for row in group]),
            "wall_min_s": round(min(row["wall_s"] for row in group), 6),
            "wall_max_s": round(max(row["wall_s"] for row in group), 6),
            "cpu_s": median([row["cpu_s"] for row in group]),
            "peak_rss_mb": median([row["peak_rss_mb"] for row in group]),
            "runs": len(group),
            "result_count": median([row["result_count"] for row in group]),
            "task_errors": sum(row["task_errors"] for row in group),
        }

    deltas = {
        metric: round(
            (summary["pre-audit"][metric] - summary["current"][metric])
            / summary["pre-audit"][metric] * 100,
            3,
        )
        for metric in ("wall_s", "cpu_s", "peak_rss_mb")
    }
    paired = {}
    for metric in ("wall_s", "cpu_s", "peak_rss_mb"):
        values = []
        percentages = []
        for round_index in range(1, ROUNDS + 1):
            rows = {row["variant"]: row for row in runs if row["round"] == round_index}
            diff = rows["current"][metric] - rows["pre-audit"][metric]
            values.append(diff)
            percentages.append(diff / rows["pre-audit"][metric] * 100)
        paired[metric] = {
            "median_current_minus_pre_audit": round(statistics.median(values), 6),
            "median_pct_of_pre_audit": round(statistics.median(percentages), 3),
            "values": [round(value, 6) for value in values],
        }

    result = {
        "meta": {
            "generated_at": datetime.now(timezone.utc).isoformat(),
            "fixture": base_url,
            "fixture_pages": len(urls),
            "fixture_sha256": hashlib.sha256(
                (ROOT / "benchmarks.tracker" / "corpora" / "issue-audit-dom.html").read_bytes()
            ).hexdigest(),
            "current_binary": str(BIN),
            "current_sha256": hashlib.sha256(BIN.read_bytes()).hexdigest(),
            "current_worker": str(BIN.with_name("obscura-worker.exe")),
            "current_worker_sha256": hashlib.sha256(
                BIN.with_name("obscura-worker.exe").read_bytes()
            ).hexdigest(),
            "baseline_binary": str(BASELINE),
            "baseline_sha256": hashlib.sha256(BASELINE.read_bytes()).hexdigest(),
            "baseline_worker": str(BASELINE.with_name("obscura-worker.exe")),
            "baseline_worker_sha256": hashlib.sha256(
                BASELINE.with_name("obscura-worker.exe").read_bytes()
            ).hexdigest(),
            "rounds": ROUNDS,
            "command": "obscura scrape <96 local fixture URLs> --concurrency 1 --timeout 30 --format json --quiet --allow-private-network",
            "probe_command": "obscura fetch <fixture> --dump text --allow-private-network --wait 0 --timeout 30 --quiet",
            "sampling": "process tree every 10 ms; CPU=GetProcessTimes sum, RSS=WorkingSetSize sum",
            "order": "alternating current/pre-audit by round parity; warmups not recorded",
            "expected_current_marker": EXPECTED,
            "baseline_expected_marker": "absent (pre-audit binary lacks selectedOptions and SVG owner/viewport)",
        },
        "probe": {"pre-audit": probe_baseline, "current": probe_current},
        "warmups": {"pre-audit": warm_baseline, "current": warm_current},
        "runs": runs,
        "summary": summary,
        "deltas_pct": deltas,
        "paired_deltas": paired,
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(result, indent=2), encoding="utf-8", newline="\n")
    print(f"wrote {OUT}", flush=True)
    print(json.dumps({"summary": summary, "deltas_pct": deltas, "paired_deltas": paired}, indent=2), flush=True)


if __name__ == "__main__":
    main()
