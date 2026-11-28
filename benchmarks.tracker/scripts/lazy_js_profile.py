import ctypes
import json
import os
import pathlib
import statistics
import subprocess
import sys
import threading
import time
from ctypes import wintypes

ROOT = pathlib.Path(r"C:\Users\Public\Documents\plans")
WORK = ROOT / ".tmp"
BIN = ROOT / "projects" / "obscura" / "target" / "release" / "obscura.exe"
COUNTER = WORK / "pool-accepts.txt"
PAGES = 96
ROUNDS = 4
CONCURRENCIES = (1, 4)
RESULTS = WORK / "lazy-js-profile.json"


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


def run_once(lazy, concurrency, base):
    command = [
        str(BIN), "scrape",
        *[f"{base}/page?n={index}" for index in range(PAGES)],
        "--concurrency", str(concurrency), "--timeout", "30",
        "--format", "json", "--allow-private-network", "--quiet",
    ]
    env = os.environ.copy()
    env["OBSCURA_LAZY_JS"] = "1" if lazy else "0"
    env["OBSCURA_ALLOW_PRIVATE_NETWORK"] = "1"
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
            if value is not None and 0.0 <= value <= 120.0:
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
        stdout, stderr = proc.communicate(timeout=180)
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
        raise SystemExit(
            f"lazy={lazy} c={concurrency} exit={proc.returncode}: {stderr[-1200:]}"
        )
    report = json.loads(stdout)
    rows = report.get("results", [])
    errors = [row for row in rows if "error" in row]
    if len(rows) != PAGES or errors or any(row.get("title") != "pool" for row in rows):
        raise SystemExit(
            f"lazy={lazy} c={concurrency} bad rows: count={len(rows)} errors={errors[:2]}"
        )
    return {
        "lazy": lazy, "concurrency": concurrency,
        "wall_s": wall, "cpu_s": sum(cpu.values()),
        "peak_rss_mb": peak_rss / (1024 * 1024), "processes": peak_procs,
        "reported_ms": report["total_time_ms"],
    }


if COUNTER.exists():
    COUNTER.unlink()
server = subprocess.Popen(
    [sys.executable, str(WORK / "pool_fixture.py"), str(COUNTER)],
    stdout=subprocess.PIPE, text=True,
)
try:
    port = int(server.stdout.readline().strip())
    base = f"http://127.0.0.1:{port}"
    for lazy in (True, False):
        for concurrency in CONCURRENCIES:
            run_once(lazy, concurrency, base)
    rows = []
    for round_index in range(ROUNDS):
        for concurrency in CONCURRENCIES:
            order = (True, False) if (round_index + concurrency) % 2 == 0 else (False, True)
            for lazy in order:
                row = run_once(lazy, concurrency, base)
                row["round"] = round_index + 1
                rows.append(row)
                print(
                    f"round {round_index+1} c{concurrency} "
                    f"{'lazy' if lazy else 'eager'}: wall={row['wall_s']:.4f}s "
                    f"cpu={row['cpu_s']:.4f}s rss={row['peak_rss_mb']:.1f}MB "
                    f"procs={row['processes']}",
                    flush=True,
                )
    summary = {}
    for concurrency in CONCURRENCIES:
        for lazy in (False, True):
            group = [
                row for row in rows
                if row["concurrency"] == concurrency and row["lazy"] == lazy
            ]
            label = f"{'lazy' if lazy else 'eager'}-c{concurrency}"
            summary[label] = {
                key: round(statistics.median(row[key] for row in group), 4)
                for key in ("wall_s", "cpu_s", "peak_rss_mb", "processes", "reported_ms")
            }
    print(json.dumps(summary, indent=2))
    for concurrency in CONCURRENCIES:
        eager = summary[f"eager-c{concurrency}"]
        lazy = summary[f"lazy-c{concurrency}"]
        print(f"--- c{concurrency} ---")
        for metric in ("wall_s", "cpu_s", "peak_rss_mb"):
            delta = (eager[metric] - lazy[metric]) / eager[metric] * 100
            print(
                f"{metric}: eager={eager[metric]} lazy={lazy[metric]} "
                f"reduction={delta:.1f}%"
            )
    RESULTS.write_text(
        json.dumps({"rows": rows, "summary": summary}, indent=2), encoding="utf-8",
    )
finally:
    server.terminate()
    try:
        server.wait(timeout=5)
    except subprocess.TimeoutExpired:
        server.kill()
