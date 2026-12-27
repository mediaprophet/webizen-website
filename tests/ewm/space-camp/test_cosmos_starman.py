# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""SPACE-04 & SPACE-05: real cosmos-catalog.q42 & Starman exhibit tests with ZERO skip backdoors (MOCK-05)."""
from __future__ import annotations

import re
import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test, verify_q42_v4_header

COSMOS_TTL = ROOT / "data/ewm/cosmos-catalog.ttl"
COSMOS_Q42 = ROOT / "data/ewm/cosmos-catalog.q42"
DEST_N3 = ROOT / "data/ewm/space-camp/destinations.n3"

STARMAN_DID = "did:q42:cosmos:starman-roadster"
STARMAN_USRI = "urn:omni:v1:physical:observable:standard:sol:starman-roadster"
FORBIDDEN_WORDS = ("tesla", "spacex", "elon")


def _assert_clean_text(text: str, label: str) -> None:
    lowered = text.lower()
    for word in FORBIDDEN_WORDS:
        assert word not in lowered, f"{label} contains forbidden trademark token {word!r}"
    for leak in ("timeline.json", "inferred_work", "placeids"):
        assert leak not in lowered, f"{label} contains privacy leak {leak!r}"
    assert not re.search(r"[A-Za-z]:[/\\]Users[/\\]", text), f"{label} leaks local Windows user path"


def test_destinations_n3_and_cosmos_ttl_carry_starman_without_trademark_or_privacy_leaks():
    assert DEST_N3.is_file(), f"Missing {DEST_N3}"
    n3_text = DEST_N3.read_text(encoding="utf-8")
    first_non_comment = next(
        line.strip() for line in n3_text.splitlines() if line.strip() and not line.lstrip().startswith("#")
    )
    assert first_non_comment.startswith("@prefix")
    assert STARMAN_DID in n3_text
    assert STARMAN_USRI in n3_text
    _assert_clean_text(n3_text, str(DEST_N3))

    ttl_text = COSMOS_TTL.read_text(encoding="utf-8")
    assert STARMAN_DID in ttl_text
    assert STARMAN_USRI in ttl_text
    _assert_clean_text(ttl_text, str(COSMOS_TTL))


def test_cosmos_catalog_q42_admits_starman_and_heliocentric_dids_unconditionally():
    size = verify_q42_v4_header(COSMOS_Q42)
    assert size > 5_000
    run_host_rust_test(
        "pack_host::ocs_frames::tests_compass::cosmos_taxi_and_orbital_q42_volumes_admit_into_poet_snapshot_and_merge_tree"
    )
    run_host_rust_test("pack_host::ocs_frames::tests_compass::default_webizen_cosmos_tree_spans_all_four_regimes")
