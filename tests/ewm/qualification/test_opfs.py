# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""EWM-08 executable local-private OPFS scope & verified SHA-256 tests (replaces SKIRT-08)."""
from __future__ import annotations

import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _real_host import run_host_rust_test


def test_compiled_opfs_scope_and_verified_sha256_rejection():
    run_host_rust_test(
        "pack_host::journal::tests::enforces_local_private_opfs_storage_scope_and_rejects_cloud_scope"
    )
    run_host_rust_test("pack_host::verified_digest::tests::rejects_empty_malformed_and_all_zero_digests")
    run_host_rust_test("pack_host::verified_digest::tests::computes_verifies_and_roundtrips_real_sha256")
