# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""SPACE-12: Honest Space-Camp closeout gate without fake stills, Python walkthrough, or tautology (MOCK-02..04)."""
from __future__ import annotations

import hashlib
import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test, verify_png_ihdr, verify_q42_v4_header

CLOUDFLARE_WASM_MAX_BYTES = 25 * 1024 * 1024
HEADED_DIR = ROOT / "evidence/space-camp/headed"
REFS_NON_HEADED_DIR = ROOT / "evidence/space-camp/refs-non-headed"
SERVED_WASM = ROOT / "site/pkg/native-world/webizen_world_bg.wasm"
EVIDENCE_WASM = ROOT / "evidence/space-camp/wasm/webizen_world_bg.wasm"


def test_wasm_artifacts_strictly_within_25_mib_cloudflare_budget():
    for wasm_path in (SERVED_WASM, EVIDENCE_WASM):
        assert wasm_path.is_file(), f"Missing WASM binary: {wasm_path}"
        size = wasm_path.stat().st_size
        assert 0 < size < CLOUDFLARE_WASM_MAX_BYTES, (
            f"{wasm_path} ({size} B) violates strict < 25 MiB ({CLOUDFLARE_WASM_MAX_BYTES} B) budget"
        )
        assert wasm_path.read_bytes()[:4] == b"\x00asm"


def test_headed_evidence_contains_only_genuine_live_browser_pngs():
    assert HEADED_DIR.is_dir(), f"Missing {HEADED_DIR}"
    assert (REFS_NON_HEADED_DIR / "README.md").is_file(), "Missing refs-non-headed disclaimer README.md"

    non_headed_digests = {
        hashlib.sha256(p.read_bytes()).hexdigest()
        for p in REFS_NON_HEADED_DIR.iterdir()
        if p.is_file() and p.name != "README.md" and not p.name.startswith("01-") and not p.name.startswith("03-")
    }

    headed_files = sorted(p for p in HEADED_DIR.iterdir() if p.is_file())
    assert len(headed_files) >= 6, f"Expected >= 6 live captures in {HEADED_DIR}, found {len(headed_files)}"
    for shot in headed_files:
        assert shot.suffix.lower() == ".png", f"Non-PNG file in headed evidence dir: {shot}"
        w, h, _ct = verify_png_ihdr(shot)
        # Offline 2048x2048 square studio turntable renders are forbidden inside headed/
        assert (w, h) != (2048, 2048), f"Offline 2048x2048 studio render found in headed/: {shot}"
        assert w >= 1280 and h >= 720, f"Unexpected viewport dimensions {w}x{h} in {shot}"
        sha = hashlib.sha256(shot.read_bytes()).hexdigest()
        assert sha not in non_headed_digests, f"Concept/studio reference still leaked into headed/: {shot}"


def test_compiled_camp_to_heliocentric_walkthrough_and_q42_volumes():
    for q42_rel in (
        "data/ewm/cosmos-catalog.q42",
        "data/ewm/space-camp/taxi-park.q42",
        "data/ewm/space-camp/orbital-catalog.q42",
        "data/ewm/space-camp/space-paths.q42",
    ):
        verify_q42_v4_header(ROOT / q42_rel)
    run_host_rust_test(
        "pack_host::space_taxi::tests::camp_to_heliocentric_walkthrough_and_alight_executes_real_session"
    )
