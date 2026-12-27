# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""EWM qualification: zero-JSON Q42 first-paint membership, UTF-8 native tree, and QBDL HMC v2 admission."""
from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test, verify_q42_v4_header


def test_first_paint_24_membership_in_catalog_q42():
    verify_q42_v4_header(ROOT / "data/ewm/catalog.q42")
    run_host_rust_test(
        "pack_host::ocs_frames::tests_compass::ewm_catalog_q42_admits_into_poet_snapshot_and_composes_per_place_windows"
    )


def test_native_rust_sources_are_valid_utf8_and_receipt_rejects_local_preview_on_gate():
    native_root = ROOT / "native"
    rs_files = [
        p
        for p in native_root.rglob("*.rs")
        if not any(part.startswith("target") for part in p.relative_to(native_root).parts[:-1])
    ]
    assert len(rs_files) > 50
    for rs_path in rs_files:
        decoded = rs_path.read_text(encoding="utf-8")
        assert "\ufffd" not in decoded, f"UTF-8 replacement char in {rs_path}"

    # Behavioral check on receipt.py: --local-preview + --gate fails closed with exit code 2
    with tempfile.TemporaryDirectory() as td:
        proc = subprocess.run(
            [
                sys.executable,
                str(ROOT / "tooling/native-host/receipt.py"),
                "--output",
                td,
                "--bindgen",
                sys.executable,
                "--local-preview",
                "--gate",
            ],
            cwd=ROOT,
            capture_output=True,
            text=True,
            timeout=15,
        )
        assert proc.returncode != 0, "receipt.py must reject --local-preview under --gate"


def test_canonical_water_hmc_passes_compiled_bundle_admission():
    run_host_rust_test("pack_host::canonical_lush_woodland_water_hmc_passes_bundle_10d_and_q42_admission")
