# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""SPACE-07: Real compiled Rust SpaceTaxiSession tests replacing Python fake TaxiSession (MOCK-01)."""
from __future__ import annotations

import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test


def test_compiled_rust_space_taxi_session_board_alight_and_dual_asset_lock():
    output = run_host_rust_test("pack_host::space_taxi::tests")
    for required_rust_test in (
        "near_taxi_plus_board_sets_flyglide_alight_walkexplore_local_enu",
        "keyboard_e_boards_and_e_or_f_alights",
        "reduced_motion_still_boards_skipping_camera_flourish",
        "spawn_is_too_far_and_observe_or_drive_do_not_board",
        "boarding_does_not_move_passat_jayco_snapshot",
        "alight_from_orbit_restores_last_local_enu_at_camp",
        "keyboard_only_pointer_never_boards",
        "receipt_names_playable_slug_not_starman",
        "camp_to_heliocentric_walkthrough_and_alight_executes_real_session",
    ):
        assert required_rust_test in output, f"Expected compiled Rust test {required_rust_test} to execute"


def test_road_vehicle_descriptors_remain_distinct_from_space_taxi():
    yaml_files = [
        p
        for p in sorted((ROOT / "data/ewm/vehicles").glob("*.q42.yaml"))
        if p.name != "vehicles-index.q42.yaml"
    ]
    assert yaml_files, "Expected migrated *.q42.yaml vehicle descriptors"
    for path in yaml_files:
        text = path.read_text(encoding="utf-8")
        assert "webizen.vehicle-descriptor/v1" in text
        assert "ocs-star-taxi" not in text
        assert "ocs_star_taxi" not in text
