# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""LW-07 executable awning & fold-channel verification without .rs source greps."""
from __future__ import annotations

import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test, verify_q42_v4_header


def test_awning_group_and_compiled_fold_channel_execution():
    verify_q42_v4_header(ROOT / "data/ewm/camp.q42")
    n3 = (ROOT / "data/ewm/camp-sequence.n3").read_text(encoding="utf-8")
    assert "group:awning" in n3
    assert "event:stow_awning" in n3
    vibe_src = (ROOT / "site/world/field-study.vibe").read_text(encoding="utf-8")
    assert "awning" in vibe_src
    run_host_rust_test("pack_host::macros::tests::fold_channel_scales_before_stow_translation")
    run_host_rust_test(
        "pack_host::macros::tests::camp_q42_and_field_study_vibe_execute_hitch_unhitch_and_about_group_sparql"
    )
