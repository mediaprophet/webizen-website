# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""LW-02 executable hitch proximity & deontic defeater tests (replaces SKIRT-02 grep)."""
from __future__ import annotations

import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import run_host_rust_test


def test_compiled_hitch_radius_and_far_hitch_refusal():
    run_host_rust_test("pack_host::macros::tests::hitch_radius_default_is_four_metres")
    run_host_rust_test("pack_host::locomotion::tests_terrain::hitch_radius_api_defaults_to_four_metres")
    run_host_rust_test(
        "pack_host::macros::tests::hitch_when_far_is_refused_without_special_case_ids"
    )
    run_host_rust_test(
        "pack_host::macros::tests::camp_q42_and_field_study_vibe_execute_hitch_unhitch_and_about_group_sparql"
    )
