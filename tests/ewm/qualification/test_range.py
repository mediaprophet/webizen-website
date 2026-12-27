# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""EWM-02 executable RFC 7233 HTTP 206 Partial Content & 416 Range tests (replaces SKIRT-10)."""
from __future__ import annotations

import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT


def _reserve_ephemeral_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def test_live_world_server_subprocess_rfc7233_206_416_and_cors():
    port = _reserve_ephemeral_port()
    proc = subprocess.Popen(
        [sys.executable, str(ROOT / "tooling/world_server.py"), "--static-only", "--port", str(port)],
        cwd=ROOT,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    base_url = f"http://127.0.0.1:{port}"
    try:
        deadline = time.monotonic() + 10.0
        while time.monotonic() < deadline:
            try:
                with urllib.request.urlopen(f"{base_url}/favicon.ico", timeout=1) as r:
                    if r.status == 200:
                        break
            except Exception:
                time.sleep(0.1)
        else:
            raise AssertionError("world_server.py --static-only did not become ready within 10s")

        disk_bytes = (ROOT / "data/ewm/catalog.q42").read_bytes()
        total = len(disk_bytes)

        # 1. Exact 206 Partial Content window 0..63
        req = urllib.request.Request(
            f"{base_url}/data/ewm/catalog.q42",
            headers={"Range": "bytes=0-63"},
        )
        with urllib.request.urlopen(req, timeout=10) as resp:
            assert resp.status == 206
            assert resp.headers.get("Accept-Ranges") == "bytes"
            assert resp.headers.get("Content-Range") == f"bytes 0-63/{total}"
            assert resp.headers.get("Access-Control-Allow-Origin") == "*"
            assert resp.read() == disk_bytes[0:64]

        # 2. Mid-volume 206 Partial Content window 64..191
        req2 = urllib.request.Request(
            f"{base_url}/data/ewm/catalog.q42",
            headers={"Range": "bytes=64-191"},
        )
        with urllib.request.urlopen(req2, timeout=10) as resp2:
            assert resp2.status == 206
            assert resp2.headers.get("Content-Range") == f"bytes 64-191/{total}"
            assert resp2.read() == disk_bytes[64:192]

        # 3. Sibling /intenteco/ 206 Partial Content window
        req3 = urllib.request.Request(
            f"{base_url}/intenteco/cotter-bend-river/dist/cotter-bend-river.10d",
            headers={"Range": "bytes=0-15"},
        )
        with urllib.request.urlopen(req3, timeout=10) as resp3:
            assert resp3.status == 206
            slice16 = resp3.read()
            assert len(slice16) == 16
            assert slice16[:4] == b"10d\x00"

        # 4. CORS OPTIONS preflight advertises Range
        opt_req = urllib.request.Request(
            f"{base_url}/intenteco/cotter-bend-river/dist/cotter-bend-river.10d",
            method="OPTIONS",
        )
        with urllib.request.urlopen(opt_req, timeout=10) as opt_resp:
            assert opt_resp.status == 204
            allow_headers = opt_resp.headers.get("Access-Control-Allow-Headers", "")
            assert "Range" in allow_headers

        # 5. Unsatisfiable Range fails closed with HTTP 416
        bad_req = urllib.request.Request(
            f"{base_url}/data/ewm/catalog.q42",
            headers={"Range": f"bytes={total + 100}-{total + 200}"},
        )
        try:
            urllib.request.urlopen(bad_req, timeout=10)
            raise AssertionError("Expected HTTP 416 Range Not Satisfiable")
        except urllib.error.HTTPError as err:
            assert err.code == 416
            assert err.headers.get("Content-Range") == f"bytes */{total}"
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
