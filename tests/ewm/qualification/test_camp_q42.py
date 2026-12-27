# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""PR-3: Camp logic sequence Q42VOL v4 volume & VibeScript camp_rig compiled execution."""
from __future__ import annotations

import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test, verify_q42_v4_header


def test_camp_q42_v4_and_compiled_poet_snapshot_execution():
    size = verify_q42_v4_header(ROOT / "data/ewm/camp.q42")
    assert size > 5_000
    vibe_src = (ROOT / "site/world/field-study.vibe").read_text(encoding="utf-8")
    assert "fn camp_rig()" in vibe_src
    run_host_rust_test(
        "pack_host::macros::tests::camp_q42_and_field_study_vibe_execute_hitch_unhitch_and_about_group_sparql"
    )
