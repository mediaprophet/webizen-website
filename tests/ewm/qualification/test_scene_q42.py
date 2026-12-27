# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""PR-1: Public zero-JSON realm Q42VOL v4 scene volumes and VibeScript realm scripts."""
from __future__ import annotations

import sys
import urllib.request
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, live_world_server, verify_q42_v4_header

REALMS = (
    "field-studio-camp",
    "cotter-community-grounds",
    "heliosphere-tour",
    "public-field-atlas",
)


def test_realm_q42_volumes_and_vibe_scripts_are_valid_and_range_served():
    for realm in REALMS:
        q42_path = ROOT / f"data/ewm/realms/{realm}.q42"
        size = verify_q42_v4_header(q42_path)
        assert size > 100_000
        vibe_path = ROOT / f"site/realms/{realm}.vibe"
        assert vibe_path.is_file(), f"Missing realm script: {vibe_path}"
        vibe_text = vibe_path.read_text(encoding="utf-8")
        assert len(vibe_text) > 100
        assert "Timeline.json" not in vibe_text

    with live_world_server() as base_url:
        req = urllib.request.Request(
            f"{base_url}/data/ewm/realms/field-studio-camp.q42",
            headers={"Range": "bytes=0-63"},
        )
        with urllib.request.urlopen(req, timeout=10) as resp:
            assert resp.status == 206
            chunk = resp.read()
            assert len(chunk) == 64
            assert chunk[:4] == b"Q42\x00"
