# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""LW-05 executable play-mode & SPARQL group-affordance tests (replaces SKIRT-01 grep)."""
from __future__ import annotations

import sys
import urllib.request
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, live_world_server, run_host_rust_test, verify_q42_v4_header


def test_compiled_sparql_actions_about_group_and_play_locomotion():
    run_host_rust_test("pack_host::macros::tests::actions_about_group_lists_authored_affordances")
    run_host_rust_test(
        "pack_host::macros::tests::camp_q42_and_field_study_vibe_execute_hitch_unhitch_and_about_group_sparql"
    )
    run_host_rust_test("pack_host::locomotion::tests_core::movement_mode_transitions_and_parsing")


def test_live_server_serves_camp_q42_and_field_study_vibe():
    verify_q42_v4_header(ROOT / "data/ewm/camp.q42")
    with live_world_server() as base_url:
        with urllib.request.urlopen(f"{base_url}/data/ewm/camp.q42", timeout=10) as resp:
            assert resp.status == 200
            raw = resp.read()
            assert raw[:4] == b"Q42\x00"
        with urllib.request.urlopen(f"{base_url}/world/field-study.vibe", timeout=10) as resp:
            assert resp.status == 200
            vibe_text = resp.read().decode("utf-8")
            assert "fn camp_rig()" in vibe_text
