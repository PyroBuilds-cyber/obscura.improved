import ctypes
import json
import os
import pathlib
import ssl
import statistics
import subprocess
import sys
import threading
import time
from ctypes import wintypes
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = pathlib.Path(r"C:\Users\Public\Documents\plans")
FIXTURE = ROOT / ".tmp" / "https-fixture"
RESULTS = ROOT / ".tmp" / "https-crawl-results.json"
PAGES = 16
ROUNDS = 6
WARMUP_ROUNDS = 1
CONCURRENCIES = (1, 2)
BINARIES = {
    "head": ROOT / ".tmp" / "pool-baseline-head",
    "pooled_pernav": ROOT / ".tmp" / "pool-current",
    "nopool_pernav": ROOT / ".tmp" / "pool-baseline",
}


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    server: "FixtureServer"

    def do_GET(self):
        self.server.requests += 1
        path = self.path.split("?", 1)[0]
        n = 0
        if path.startswith("/page/"):
            n = int(path.rsplit("/", 1)[1])
            body = (
                "<!doctype html><html><head><title>page-{n}</title>"
                "<link rel='stylesheet' href='/static/{n}.css'>"
                "<script src='/static/{n}.js'></script></head>"
                "<body><h1>page {n}</h1><p>{pad}</p></body></html>"
            ).format(n=n, pad="x" * 256).encode()
            content_type = "text/html; charset=utf-8"
        elif path.startswith("/static/") and path.endswith(".css"):
            n = int(path.rsplit("/", 1)[1].split(".", 1)[0])
            body = ("/* {n} */\nbody{{margin:0}} .p{n}{{color:#123456}}\n".format(n=n) + "a" * 512).encode()
            content_type = "text/css"
        elif path.startswith("/static/") and path.endswith(".js"):
            n = int(path.rsplit("/", 1)[1].split(".", 1)[0])
            body = "window.__crawl = {};\n".format(n).encode()
            content_type = "application/javascript"
        else:
            body = b"missing"
            content_type = "text/plain"
            self.send_response(404)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)
            return
        self.send_response(200)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, fmt, *args):
        pass


class FixtureServer(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self, address, handler, context):
        super().__init__(address, handler)
        self.tls = context
        self.accepts = 0
        self.requests = 0

    def get_request(self):
        connection, address = super().get_request()
        self.accepts += 1
        return self.tls.wrap_socket(connection, server_side=True), address


class FILETIME(ctypes.Structure):
    _fields_ = [("dwLowDateTime", wintypes.DWORD), ("dwHighDateTime", wintypes.DWORD)]


class PROCESSENTRY32W(ctypes.Structure):
    _fields_ = [
        ("dwSize", wintypes.DWORD),
        ("cntUsage", wintypes.DWORD),
        ("th32ProcessID", wintypes.DWORD),
        ("th32DefaultHeapID", ctypes.c_size_t),
        ("th32ModuleID", wintypes.DWORD),
        ("cntThreads", wintypes.DWORD),
        ("th32ParentProcessID", wintypes.DWORD),
        ("pcPriClassBase", ctypes.c_long),
        ("dwFlags", wintypes.DWORD),
        ("szExeFile", wintypes.WCHAR * 260),
    ]


kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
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
    entries = snapshot_processes()
    children = {}
    for pid, parent in entries:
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


def process_cpu_seconds(pid):
    handle = kernel32.OpenProcess(0x1000, False, pid)
    if not handle:
        handle = kernel32.OpenProcess(0x0400, False, pid)
    if not handle:
        return None
    try:
        created, exited, kernel, user = FILETIME(), FILETIME(), FILETIME(), FILETIME()
        if not kernel32.GetProcessTimes(
            handle, ctypes.byref(created), ctypes.byref(exited), ctypes.byref(kernel), ctypes.byref(user)
        ):
            return None
        k = ((kernel.dwHighDateTime << 32) | kernel.dwLowDateTime) / 1e7
        u = ((user.dwHighDateTime << 32) | user.dwLowDateTime) / 1e7
        return k + u
    finally:
        kernel32.CloseHandle(handle)


def sample_tree(root_pid, totals):
    for pid in process_tree(root_pid):
        value = process_cpu_seconds(pid)
        # A crawl shorter than a second cannot consume a minute of CPU. Larger
        # readings mean the PID was recycled between snapshot and query; drop
        # them instead of letting one stale PID dominate the sample.
        if value is not None and 0.0 <= value <= 60.0:
            totals[pid] = max(totals.get(pid, 0.0), value)


def make_server():
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(str(FIXTURE / "server.pem"), str(FIXTURE / "server.key"))
    server = FixtureServer(("127.0.0.1", 0), Handler, context)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def run_once(label, directory, concurrency):
    server = make_server()
    port = server.server_address[1]
    urls = [f"https://127.0.0.1:{port}/page/{index}" for index in range(PAGES)]
    command = [
        str(directory / "obscura.exe"), "scrape", *urls,
        "--concurrency", str(concurrency), "--timeout", "30",
        "--format", "json", "--allow-private-network", "--quiet",
    ]
    env = os.environ.copy()
    env["SSL_CERT_FILE"] = str(FIXTURE / "ca.pem")
    cpu_totals = {}
    stop = threading.Event()

    def poll():
        while not stop.is_set():
            sample_tree(process.pid, cpu_totals)
            stop.wait(0.02)
        sample_tree(process.pid, cpu_totals)

    started = time.perf_counter()
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=env)
    poller = threading.Thread(target=poll, daemon=True)
    poller.start()
    try:
        stdout, stderr = process.communicate(timeout=180)
    finally:
        stop.set()
        poller.join(timeout=2)
    wall = time.perf_counter() - started
    accepts = server.accepts
    requests = server.requests
    server.shutdown()
    server.server_close()
    if process.returncode != 0:
        raise SystemExit(f"{label} c={concurrency} exit={process.returncode}\n{stderr[-2000:]}")
    report = json.loads(stdout)
    errors = [row for row in report["results"] if "error" in row]
    titles = [row.get("title") for row in report["results"]]
    expected = [f"page-{index}" for index in range(PAGES)]
    if errors or titles != expected:
        raise SystemExit(f"{label} c={concurrency} bad results: errors={errors[:2]} titles={titles[:4]}")
    return {
        "label": label,
        "concurrency": concurrency,
        "accepts": accepts,
        "requests": requests,
        "wall_s": wall,
        "cpu_s": sum(cpu_totals.values()),
        "reported_ms": report["total_time_ms"],
        "processes": len(cpu_totals),
    }


def summarize(rows):
    out = {}
    for label in BINARIES:
        for concurrency in CONCURRENCIES:
            group = [row for row in rows if row["label"] == label and row["concurrency"] == concurrency]
            out[f"{label}_c{concurrency}"] = {
                key: round(statistics.median(row[key] for row in group), 4)
                for key in ("accepts", "requests", "wall_s", "cpu_s", "reported_ms", "processes")
            }
            out[f"{label}_c{concurrency}"]["wall_s_all"] = [round(row["wall_s"], 4) for row in group]
            out[f"{label}_c{concurrency}"]["cpu_s_all"] = [round(row["cpu_s"], 4) for row in group]
    return out


def main():
    rows = []
    labels = list(BINARIES)
    for round_index in range(WARMUP_ROUNDS + ROUNDS):
        order = labels[round_index % len(labels):] + labels[:round_index % len(labels)]
        if round_index % 2:
            order = list(reversed(order))
        for concurrency in CONCURRENCIES:
            for label in order:
                row = run_once(label, BINARIES[label], concurrency)
                if round_index >= WARMUP_ROUNDS:
                    rows.append(row)
                print(
                    f"round {round_index + 1} {label} c={concurrency}: "
                    f"accepts={row['accepts']} requests={row['requests']} "
                    f"wall={row['wall_s']:.3f}s cpu={row['cpu_s']:.3f}s reported={row['reported_ms']}ms",
                    flush=True,
                )
    summary = summarize(rows)
    RESULTS.write_text(json.dumps({"rows": rows, "summary": summary}, indent=2), encoding="utf-8")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
