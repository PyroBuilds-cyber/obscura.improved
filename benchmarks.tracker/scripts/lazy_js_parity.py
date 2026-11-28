import json
import os
import pathlib
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = pathlib.Path(r"C:\Users\Public\Documents\plans")
BIN = ROOT / "projects" / "obscura" / "target" / "release" / "obscura.exe"

PAGES = {
    "/static": "<html><head><title>Static</title></head><body><p>hello static</p></body></html>",
    "/scripted": "<html><head><title>Before</title></head><body><script>document.title='Scripted';document.body.innerHTML='<p>script body</p>'</script></body></html>",
    "/markdown": "<html><head><title>Markdown</title></head><body><h1>Heading</h1><p>Body copy</p></body></html>",
}

class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def do_GET(self):
        body = PAGES.get(self.path.split("?")[0], "<html><body>missing</body></html>").encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, fmt, *args):
        pass

server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
threading.Thread(target=server.serve_forever, daemon=True).start()
base = f"http://127.0.0.1:{server.server_address[1]}"

def run(args, env=None):
    full_env = os.environ.copy()
    if env:
        full_env.update(env)
    result = subprocess.run([str(BIN), *args, "--allow-private-network", "--quiet"], capture_output=True, text=True, timeout=90, env=full_env)
    return result

def check(label, args, expected_contains, env=None):
    result = run(args, env)
    if result.returncode != 0:
        raise SystemExit(f"{label} failed: {result.stderr[-1000:]}")
    output = result.stdout.strip()
    if expected_contains not in output:
        raise SystemExit(f"{label} output mismatch: {output[:500]!r} missing {expected_contains!r}")
    print(f"OK {label}: {output[:160]!r}", flush=True)
    return output

for label, env in (("lazy", None), ("eager", {"OBSCURA_LAZY_JS": "0"})):
    check(f"static-text-{label}", ["fetch", f"{base}/static", "--dump", "text", "--wait", "0"], "hello static", env)
    check(f"scripted-text-{label}", ["fetch", f"{base}/scripted", "--dump", "text", "--wait", "0"], "script body", env)
    check(f"markdown-{label}", ["fetch", f"{base}/markdown", "--dump", "markdown", "--wait", "0"], "Heading", env)
    html = check(f"static-html-{label}", ["fetch", f"{base}/static", "--dump", "html", "--wait", "0"], "hello static", env)

scrape = run(["scrape", f"{base}/static", "--eval", "document.title", "--format", "json"])
if scrape.returncode != 0:
    raise SystemExit(f"scrape eval failed: {scrape.stderr[-1000:]}")
report = json.loads(scrape.stdout)
row = report["results"][0]
if row.get("eval") != "Static":
    raise SystemExit(f"scrape eval mismatch: {row}")
print(f"OK scrape-eval-lazy: {row}", flush=True)

server.shutdown()
