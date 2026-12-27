# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""LW-04 executable per-place Q42 window composition tests (replaces SKIRT-04 Python fake)."""
from __future__ import annotations

import sys
import urllib.request
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, live_world_server, run_host_rust_test, verify_q42_v4_header


def test_compiled_catalog_q42_composes_per_place_windows():
    run_host_rust_test(
        "pack_host::ocs_frames::tests_compass::ewm_catalog_q42_admits_into_poet_snapshot_and_composes_per_place_windows"
    )


def test_place_q42_volumes_are_valid_v4_and_range_streamable():
    for place in ("field-studio", "river", "canopy", "commons"):
        vol = ROOT / f"data/ewm/places/{place}.q42"
        size = verify_q42_v4_header(vol)
        assert size > 1000
    with live_world_server() as base_url:
        req = urllib.request.Request(
            f"{base_url}/data/ewm/places/river.q42",
            headers={"Range": "bytes=0-63"},
        )
        with urllib.request.urlopen(req, timeout=10) as resp:
            assert resp.status == 206
            chunk = resp.read()
            assert len(chunk) == 64
            assert chunk[:4] == b"Q42\x00"
