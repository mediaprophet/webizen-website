# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""SPACE-14: Orbital craft, debris & inspection lens Q42 sidecar verification via compiled PoetSnapshot."""
from __future__ import annotations

import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test, verify_q42_v4_header

ORBITAL_N3 = ROOT / "data/ewm/space-camp/orbital-catalog.n3"
ORBITAL_Q42 = ROOT / "data/ewm/space-camp/orbital-catalog.q42"


def test_orbital_catalog_n3_and_q42_admit_with_inspection_lens():
    n3 = ORBITAL_N3.read_text(encoding="utf-8")
    assert n3.lstrip().startswith("@prefix")
    assert "firstPaint" not in n3
    for slug in (
        "orbital-habitat",
        "orbital-eo-sat",
        "orbital-comms-sat",
        "orbital-cubesat",
        "orbital-rocket-body",
        "orbital-panel-debris",
        "orbital-shard-debris",
    ):
        assert slug in n3
    for bad in ("tesla", "spacex", "elon", "starlink", "iss", "timeline.json", "inferred_work"):
        assert bad not in n3.lower()

    verify_q42_v4_header(ORBITAL_Q42)
    run_host_rust_test(
        "pack_host::ocs_frames::tests_compass::cosmos_taxi_and_orbital_q42_volumes_admit_into_poet_snapshot_and_merge_tree"
    )
