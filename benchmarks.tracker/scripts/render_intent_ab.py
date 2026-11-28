#!/usr/bin/env python3
"""A/B the render-intent warmup gate against a local slow-resource fixture."""
import os
import statistics
import subprocess
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PNG = bytes.fromhex(
    "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4"
    "890000000d49444154789c6360000002000100ffff03000006000557bfabd400"
    "00000049454e44ae426082"
)
HTML = b"""<!doctype html><html><head><meta charset="utf-8">
<title>render intent fixture</title><link rel="stylesheet" href="/style.css"></head>
<body><h1>render intent</h1>""" + b"<p>paragraph text for extraction and layout.</p>\n" * 40 + b"""
<img src="/slow.png" width="64" height="64"></body></html>"""
CSS = b"""@font-face { font-family: Slow; src: url('/slow-font.woff2') format('woff2'); }
body { font-family: Slow, sans-serif; margin: 8px; }"""


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path == "/slow.png":
            time.sleep(1.5)
            self._send(PNG, "image/png")
        elif self.path == "/slow-font.woff2":
            time.sleep(1.5)
            self._send(b"\0" * 32, "font/woff2")
        elif self.path == "/style.css":
            self._send(CSS, "text/css")
        else:
            self._send(HTML, "text/html; charset=utf-8")

    def _send(self, body, content_type):
        self.send_response(200)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)


def main():
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    exe = os.path.abspath("projects/obscura/target/release/obscura.exe")
    base = [
        exe, "fetch", f"http://127.0.0.1:{port}/", "--dump", "text",
        "--wait-until", "domcontentloaded", "--wait", "0", "--quiet",
    ]

    def run(intent):
        env = dict(os.environ)
        env["OBSCURA_ALLOW_PRIVATE_NETWORK"] = "1"
        env["OBSCURA_RENDER_INTENT"] = intent
        start = time.perf_counter()
        proc = subprocess.run(base, env=env, capture_output=True, text=True, timeout=60)
        elapsed = time.perf_counter() - start
        ok = proc.returncode == 0 and "render intent" in proc.stdout
        return elapsed, ok, proc.returncode, proc.stderr.strip()[:200]

    for intent in ("1", "0"):
        run(intent)
    samples = {"1": [], "0": []}
    for i in range(5):
        order = ("1", "0") if i % 2 == 0 else ("0", "1")
        for intent in order:
            elapsed, ok, code, err = run(intent)
            if not ok:
                print(f"FAIL intent={intent} rc={code} err={err}")
            samples[intent].append(elapsed)
    for intent in ("1", "0"):
        values = samples[intent]
        print(
            f"intent={intent} n={len(values)} median={statistics.median(values):.3f}s "
            f"min={min(values):.3f}s max={max(values):.3f}s"
        )
    delta = statistics.median(samples["1"]) - statistics.median(samples["0"])
    print(f"median saving (intent off) = {delta:.3f}s")
    server.shutdown()


if __name__ == "__main__":
    main()
