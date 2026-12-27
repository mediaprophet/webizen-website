# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""EWM-06 executable camera-tile window selection tests (replaces SKIRT-06)."""
from __future__ import annotations

import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import run_host_rust_test


def test_compiled_window_cap_64_and_per_place_selection():
    run_host_rust_test("pack_host::gis_join::tests::camera_pose_copies_xz_yaw_pitch_without_zoom")
    run_host_rust_test("pack_host::gis_join::tests::overlapping_entries_windows_to_max_window")
    run_host_rust_test("pack_host::gis_join::tests::scale_regime_tile_and_radius_are_monotonic")
    run_host_rust_test(
        "pack_host::ocs_frames::tests_compass::ewm_catalog_q42_admits_into_poet_snapshot_and_composes_per_place_windows"
    )
