# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""EWM rollback & flag-off (`/` without `?ewm=1` + reading route) executable tests (replaces SKIRT-11)."""
from __future__ import annotations

import sys
import urllib.request
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import live_world_server, run_host_rust_test


def test_flag_off_root_route_reading_fallback_and_catalog_default_off():
    run_host_rust_test(
        "pack_host::ocs_frames::tests_compass::ewm_catalog_q42_admits_into_poet_snapshot_and_composes_per_place_windows"
    )
    with live_world_server() as base_url:
        # 1. Root route without ?ewm=1 serves clean shell + <noscript> reading fallback
        with urllib.request.urlopen(f"{base_url}/", timeout=10) as root_resp:
            assert root_resp.status == 200
            root_html = root_resp.read().decode("utf-8")
            assert 'id="native-world"' in root_html
            assert "/publication/reading.html" in root_html

        # 2. No-JS / no-GPU reading fallback route
        with urllib.request.urlopen(f"{base_url}/publication/reading.html", timeout=10) as resp:
            assert resp.status == 200
            html = resp.read().decode("utf-8")
            assert "<h1" in html
            assert html.count("<section") >= 5
            assert len(html) > 2000
