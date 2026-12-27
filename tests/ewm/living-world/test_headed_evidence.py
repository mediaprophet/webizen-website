# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""LW-10 living-world headed PNG & WASM runtime-identity binding verification."""
from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

import yaml

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test, verify_png_ihdr, verify_q42_v4_header

EV = ROOT / "evidence/ewm/living-world"
SERVED_WASM = ROOT / "site/pkg/native-world/webizen_world_bg.wasm"
IDENTITY_YAML = ROOT / "site/pkg/native-world/runtime-identity.q42.yaml"


def test_headed_evidence_pngs_and_served_wasm_identity_binding():
    verify_q42_v4_header(ROOT / "data/ewm/catalog.q42")
    run_host_rust_test(
        "pack_host::ocs_frames::tests_compass::ewm_catalog_q42_admits_into_poet_snapshot_and_composes_per_place_windows"
    )

    for name in ("unhitch-river.png", "hitch-river.png", "place-unload.png", "unhitch-wasd.png"):
        shot = EV / name
        w, h, _ct = verify_png_ihdr(shot)
        assert w >= 1200 and h >= 720
        assert (w, h) != (2048, 2048)
        assert shot.stat().st_size > 20_000

    # Bind current served WASM bytes to runtime-identity.q42.yaml
    raw_yaml = IDENTITY_YAML.read_text(encoding="utf-8")
    identity = yaml.safe_load(raw_yaml.split("\n---\n", 1)[1] if "\n---\n" in raw_yaml else raw_yaml)
    served_sha = hashlib.sha256(SERVED_WASM.read_bytes()).hexdigest()
    assert identity["wasm"]["sha256"] == served_sha

    report = json.loads((EV / "headed.json").read_text(encoding="utf-8"))
    assert report["schema"] == "webizen.living-world-evidence/v1"
    assert len(report["wasm"]["sha256"]) == 64
    assert report["wasm"]["sha256"] != "0" * 64
    assert report["streaming_default"] is False
    assert report["inner_ranges"] is False
    assert report["first_paint"] == 24
    assert report["ewm_unload"] == "omit-and-rebuild"
