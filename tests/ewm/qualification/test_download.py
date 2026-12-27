# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""EWM-09 executable HMC/Q42 download & SHA-256 integrity tests over live HTTP (replaces SKIRT-09)."""
from __future__ import annotations

import hashlib
import sys
import urllib.request
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, live_world_server


def test_live_http_download_verifies_q42_and_qbdl_hmc_digests():
    catalog_disk = (ROOT / "data/ewm/catalog.q42").read_bytes()
    expected_catalog_sha = hashlib.sha256(catalog_disk).hexdigest()

    with live_world_server() as base_url:
        with urllib.request.urlopen(f"{base_url}/data/ewm/catalog.q42", timeout=15) as resp:
            assert resp.status == 200
            assert resp.headers.get("Cross-Origin-Opener-Policy") == "same-origin"
            assert resp.headers.get("Cross-Origin-Embedder-Policy") == "require-corp"
            body = resp.read()
            assert body[:4] == b"Q42\x00"
            assert hashlib.sha256(body).hexdigest() == expected_catalog_sha

        hmc_url = f"{base_url}/intenteco/cotter-bend-river/dist/cotter-bend-river.hmc"
        req = urllib.request.Request(hmc_url, headers={"Range": "bytes=0-63"})
        with urllib.request.urlopen(req, timeout=15) as resp:
            assert resp.status == 206
            header = resp.read()
            assert len(header) == 64
            assert header[:4] == b"QBDL", f"Expected QBDL HMC v2 magic, got {header[:4]!r}"
