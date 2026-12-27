# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""EWM qualification: runtime-identity.q42.yaml exact WASM SHA-256/bytes match & non-preview check."""
from __future__ import annotations

import hashlib
import sys
from pathlib import Path

import yaml

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import ROOT, run_host_rust_test

IDENTITY_YAML = ROOT / "site/pkg/native-world/runtime-identity.q42.yaml"
WASM_BIN = ROOT / "site/pkg/native-world/webizen_world_bg.wasm"
LOADER_JS = ROOT / "site/pkg/native-world/webizen_world.js"


def test_runtime_identity_q42_yaml_matches_served_wasm_bytes_and_sha256():
    assert IDENTITY_YAML.is_file(), f"Missing {IDENTITY_YAML}"
    raw_yaml = IDENTITY_YAML.read_text(encoding="utf-8")
    body = raw_yaml.split("\n---\n", 1)[1] if "\n---\n" in raw_yaml else raw_yaml
    identity = yaml.safe_load(body)
    assert identity["schema"] == "webizen.native-runtime-identity/v1"
    assert identity.get("qualification") != "local-preview", (
        "Served runtime-identity.q42.yaml must never carry qualification=local-preview"
    )

    assert WASM_BIN.is_file(), f"Missing {WASM_BIN}"
    wasm_bytes = WASM_BIN.read_bytes()
    assert 0 < len(wasm_bytes) < 25 * 1024 * 1024
    wasm_sha = hashlib.sha256(wasm_bytes).hexdigest()
    assert wasm_sha != "0" * 64
    assert identity["wasm"]["bytes"] == len(wasm_bytes)
    assert identity["wasm"]["sha256"] == wasm_sha

    loader_sha = hashlib.sha256(LOADER_JS.read_bytes()).hexdigest()
    assert identity["generated_loader_sha256"] == loader_sha

    run_host_rust_test(
        "pack_host::activity::tests::all_migrated_q42_yaml_manifests_compile_via_qualiadb_yaml_ld_q42_auto"
    )
