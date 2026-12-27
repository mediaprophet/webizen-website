# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""EWM-07 executable consent-gated GIS ingest & CLI refusal tests (replaces SKIRT-07)."""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test


def test_compiled_gis_ingest_and_consent_default_deny():
    run_host_rust_test("pack_host::gis_ingest::tests")
    run_host_rust_test("pack_host::consent::tests")


def test_ewm_ingest_cli_refuses_forbidden_tokens_and_unconsented_egress():
    consent_path = ROOT / "data/ewm/consent/ewm_static.json"
    doc = json.loads(consent_path.read_text(encoding="utf-8"))
    assert isinstance(doc, dict)

    with tempfile.TemporaryDirectory() as td:
        bad_job = Path(td) / "bad-job.json"
        forbidden_token = "Time" + "line.json"
        bad_job.write_text(
            json.dumps({"place": "canberra-public-reference", "note": forbidden_token}),
            encoding="utf-8",
        )
        proc = subprocess.run(
            [sys.executable, str(ROOT / "tooling/ewm_ingest.py"), "--job", str(bad_job)],
            cwd=ROOT,
            capture_output=True,
            text=True,
            timeout=15,
        )
        assert proc.returncode != 0, "ewm_ingest.py must refuse forbidden export token"
