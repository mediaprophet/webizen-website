# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""SPACE-06: OCS Star Taxi park N3/Q42 sidecar verification via compiled PoetSnapshot."""
from __future__ import annotations

import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test, verify_q42_v4_header

TAXI_N3 = ROOT / "data/ewm/space-camp/taxi-park.n3"
TAXI_Q42 = ROOT / "data/ewm/space-camp/taxi-park.q42"
PASSAT_JAYCO_YAML = ROOT / "data/ewm/vehicles/passat-b7-jayco.q42.yaml"


def test_taxi_park_n3_and_q42_admit_as_enhancement_without_touching_road_rig():
    n3 = TAXI_N3.read_text(encoding="utf-8")
    first_non_comment = next(
        line.strip() for line in n3.splitlines() if line.strip() and not line.lstrip().startswith("#")
    )
    assert first_non_comment.startswith("@prefix")
    assert "did:q42:design:ocs_star_taxi" in n3
    assert "firstPaint" not in n3
    for bad in ("tesla", "spacex", "elon", "timeline.json", "inferred_work"):
        assert bad not in n3.lower()

    verify_q42_v4_header(TAXI_Q42)
    run_host_rust_test(
        "pack_host::ocs_frames::tests_compass::cosmos_taxi_and_orbital_q42_volumes_admit_into_poet_snapshot_and_merge_tree"
    )

    assert PASSAT_JAYCO_YAML.is_file(), f"Missing {PASSAT_JAYCO_YAML}"
    rig_yaml = PASSAT_JAYCO_YAML.read_text(encoding="utf-8")
    assert "webizen.vehicle-descriptor/v1" in rig_yaml
    assert "passat-b7-jayco" in rig_yaml
    assert "ocs-star-taxi" not in rig_yaml.lower()
