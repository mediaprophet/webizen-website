# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""LW-01 executable unhitched vs hitched steering & travel tests (replaces SKIRT-03 grep)."""
from __future__ import annotations

import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import run_host_rust_test


def test_compiled_unhitched_and_hitched_group_steering():
    run_host_rust_test("pack_host::macros::tests::unhitched_steer_skips_standing_groups")
    run_host_rust_test("pack_host::macros::tests::hitched_play_steer_moves_travelling_groups")
    run_host_rust_test("pack_host::macros::tests::hitched_named_place_moves_travels_hitched_groups")
    run_host_rust_test("pack_host::macros::tests::travel_copy_is_authored_not_hardcoded")
