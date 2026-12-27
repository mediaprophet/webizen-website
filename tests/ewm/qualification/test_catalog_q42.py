# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""PR-2: EWM catalog Q42VOL v4 volume verification via compiled PoetSnapshot + Catalog::from_host."""
from __future__ import annotations

import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test, verify_q42_v4_header


def test_catalog_q42_v4_header_ttl_and_compiled_admission():
    size = verify_q42_v4_header(ROOT / "data/ewm/catalog.q42")
    assert size > 50_000
    ttl = (ROOT / "data/ewm/catalog.ttl").read_text(encoding="utf-8")
    assert "<https://webizen.au/catalog/canberra-public-place>" in ttl
    assert "<https://webizen.au/relation/firstPaint>" in ttl
    assert "Timeline.json" not in ttl
    assert "INFERRED_WORK" not in ttl
    run_host_rust_test(
        "pack_host::ocs_frames::tests_compass::ewm_catalog_q42_admits_into_poet_snapshot_and_composes_per_place_windows"
    )
