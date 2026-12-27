# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""EWM-04 executable GIS place, WGS84 ENU/ECEF, and Noosphere co-location tests (replaces SKIRT-05)."""
from __future__ import annotations

import json
import sys
from pathlib import Path

import jsonschema

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test


def test_gis_place_json_validates_against_draft202012_schema():
    schema = json.loads((ROOT / "schemas/ewm/place-base.json").read_text(encoding="utf-8"))
    place_index = json.loads((ROOT / "data/ewm/place-index.json").read_text(encoding="utf-8"))
    jsonschema.Draft202012Validator.check_schema(schema)
    validator = jsonschema.Draft202012Validator(schema)
    errors = list(validator.iter_errors(place_index))
    assert not errors, [e.message for e in errors]

    place = json.loads(
        (ROOT / "data/ewm/gis/places/canberra-public-reference.json").read_text(encoding="utf-8")
    )
    assert place["crs"] == "EPSG:4326"
    assert place["usri"] == "urn:omni:v1:physical:observable:standard:earth:wgs84"
    assert place["not_personal_campsite"] is True


def test_compiled_gis_join_and_ocs_wgs84_colocation():
    run_host_rust_test("pack_host::gis_join::tests::tile_xz_is_floor_division_not_xor")
    run_host_rust_test("pack_host::gis_join::tests::aabb_overlaps_unit_at_origin_within_80m")
    run_host_rust_test("pack_host::ocs_frames::tests_core::wgs84_geodetic_ecef_and_enu_roundtrip")
    run_host_rust_test("pack_host::ocs_frames::tests_core::colocated_stack_is_physical_earth_plus_noosphere")
    run_host_rust_test("pack_host::ocs_frames::tests_core::infosphere_rejects_cyber_realm_and_keeps_public_iris")
