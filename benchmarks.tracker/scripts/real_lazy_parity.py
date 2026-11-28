#!/usr/bin/env python3
"""Dedicated Markdown parity pass for the real static/SSR corpus.

One lazy and one eager `fetch --dump markdown` per URL. If a pair differs, both
sides are fetched once more after a short pause; only a repeated mismatch is a
failure. This exists because a single HN fetch in the first stable run returned a
296-byte rate-limit page while six immediate rechecks and every timed scrape were
normal.
"""
import hashlib
import json
import os
import pathlib
import sys
import time
from datetime import datetime, timezone

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import real_lazy_ab  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[2]
CORPUS = pathlib.Path(os.environ.get(
    "REAL_AB_CORPUS",
    ROOT / "benchmarks.tracker" / "corpora" / "real-static-ssr-stable11.json",
))
OUT = pathlib.Path(os.environ.get(
    "REAL_AB_PARITY_OUT",
    ROOT / "benchmarks.tracker" / "data" / "phase-1.3-real-static-ssr-stable11-parity.json",
))


def check(url):
    lazy = real_lazy_ab.fetch_digest(url, True)
    eager = real_lazy_ab.fetch_digest(url, False)
    first_same = (
        lazy["error"] is None and eager["error"] is None
        and lazy["sha256"] == eager["sha256"]
    )
    result = {
        "url": url,
        "first": {"lazy": lazy, "eager": eager},
        "first_same": first_same,
        "retry": None,
        "same": first_same,
    }
    if not first_same:
        time.sleep(1.0)
        lazy2 = real_lazy_ab.fetch_digest(url, True)
        eager2 = real_lazy_ab.fetch_digest(url, False)
        retry_same = (
            lazy2["error"] is None and eager2["error"] is None
            and lazy2["sha256"] == eager2["sha256"]
        )
        result["retry"] = {"lazy": lazy2, "eager": eager2, "same": retry_same}
        result["same"] = retry_same
    print(
        f"{url}: first_same={first_same} final_same={result['same']} "
        f"lazy={result['first']['lazy']['bytes']}B "
        f"eager={result['first']['eager']['bytes']}B",
        flush=True,
    )
    return result


def main():
    corpus = json.loads(CORPUS.read_text(encoding="utf-8"))
    rows = [check(row["url"]) for row in corpus]
    result = {
        "meta": {
            "generated_at": datetime.now(timezone.utc).isoformat(),
            "corpus": str(CORPUS),
            "urls": len(rows),
            "method": "fetch --dump markdown; compare SHA-256; retry a mismatched pair once",
            "binary": str(real_lazy_ab.BIN),
            "binary_sha256": hashlib.sha256(real_lazy_ab.BIN.read_bytes()).hexdigest(),
        },
        "rows": rows,
        "ok": all(row["same"] for row in rows),
        "first_pass_mismatches": [row["url"] for row in rows if not row["first_same"]],
        "final_mismatches": [row["url"] for row in rows if not row["same"]],
    }
    OUT.write_text(json.dumps(result, indent=2), encoding="utf-8", newline="\n")
    print(f"wrote {OUT}; ok={result['ok']}", flush=True)
    print(
        f"first-pass mismatches={result['first_pass_mismatches']} "
        f"final mismatches={result['final_mismatches']}",
        flush=True,
    )


if __name__ == "__main__":
    main()
