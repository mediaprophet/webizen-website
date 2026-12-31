# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Unit & self-verification tests for tooling/ci/anti_mock_gate.py (ENF-01..ENF-14, REQ-DECENT-R2)."""
from __future__ import annotations

import hashlib
import importlib.util
import json
import struct
import tempfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
_SPEC = importlib.util.spec_from_file_location("anti_mock_gate", ROOT / "tooling/ci/anti_mock_gate.py")
assert _SPEC and _SPEC.loader
anti_mock_gate = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(anti_mock_gate)


def _minimal_png_bytes(width: int, height: int) -> bytes:
    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    idat = zlib.compress(b"\x00\x10\x20\x30")
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", idat) + chunk(b"IEND", b"")


def test_real_repository_passes_strict_wave0_with_zero_violations():
    violations = anti_mock_gate.scan_workspace(ROOT, strict_mode="wave0")
    assert violations == [], f"Workspace violated anti_mock_gate --strict-wave0: {violations}"
    wh_empty, native_empty = anti_mock_gate.count_empty_sha256_in_native(ROOT)
    assert wh_empty == 0 and native_empty == 0, (
        f"Expected 0 empty sha256 in production native Rust, got world_host={wh_empty}, native={native_empty}"
    )
    final_errs = anti_mock_gate.scan_workspace(ROOT, strict_mode="final")
    assert final_errs == [], f"Workspace violated anti_mock_gate --strict-final: {final_errs}"


def _seal_receipt(doc: dict) -> dict:
    clean = {k: v for k, v in doc.items() if k != "receipt_sha256"}
    digest = hashlib.sha256(
        json.dumps(clean, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    ).hexdigest()
    return {**clean, "receipt_sha256": digest}


def test_expanded_empty_sha256_rust_regex_catches_all_variants():
    samples_bad = [
        "digest_sha256: String::new(),",
        'asset_sha256: "",',
        "file_sha256: Default::default(),",
        "alt_sha256: String::default(),",
        'blob_sha256: String::from(""),',
        'chunk_sha256: "".to_string(),',
        'manifest_sha256: "".into(),',
        'static_sha256: &"",',
        "vec_sha256: Vec::new(),",
        "opt_sha256: None,",
        "raw_sha256: [0u8; 32],",
        "raw2_sha256: [0_u8; 32],",
        "zero_sha256: [0; 32],",
        "let mut pointer_sha256 = String::new();",
        "let h_sha256: String = String::new();",
        "let o_sha256: Option<VerifiedSha256> = None;",
        "let t_sha256 = Option::<VerifiedSha256>::None;",
        "let s_sha256 = Option::<String>::None;",
        "let v_sha256 = Option::<Vec<u8>>::None;",
        "let c_sha256 = core::option::Option::<[u8; 32]>::None;",
        "let p_sha256 = Option::None;",
    ]
    for s in samples_bad:
        assert anti_mock_gate._EMPTY_SHA256_RUST_RE.search(s), f"Expected match for: {s}"

    samples_ok = [
        'if digest_sha256 == "" { return Err(()); }',
        'if digest_sha256 != "" { ok(); }',
        "let digest_sha256 = sha256_hex(&bytes);",
        "let opt_sha256 = Some(digest);",
        "let opt2_sha256 = Option::<VerifiedSha256>::Some(digest);",
        "let x_sha256 = NoneOf::default();",
    ]
    for s in samples_ok:
        assert not anti_mock_gate._EMPTY_SHA256_RUST_RE.search(s), f"Unexpected match for: {s}"


def test_receipt_audit_and_wasm_sha256_fail_closed():
    with tempfile.TemporaryDirectory() as td:
        root_outer = Path(td)
        ws = root_outer / "repo"
        (ws / "docs").mkdir(parents=True)
        (ws / "evidence/ewm-v2").mkdir(parents=True)
        wasm_dir = ws / "site/pkg/native-world"
        wasm_dir.mkdir(parents=True)
        wasm_bytes = b"\x00asm\x01\x00\x00\x00"
        (wasm_dir / "webizen_world_bg.wasm").write_bytes(wasm_bytes)
        good_wasm_sha = hashlib.sha256(wasm_bytes).hexdigest()

        todo = ws / "docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md"
        rec = ws / "evidence/ewm-v2/final-corpus-receipt.json"
        row_line = (
            "| [x] [receipt](../evidence/ewm-v2/final-corpus-receipt.json) "
            "| `eco-intent` (`intenteco`) | [cotter-bend-river](https://github.com/intenteco/cotter-bend-river) "
            "| No | 6 | 0 / 1 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |\n"
        )
        todo.write_text(row_line, encoding="utf-8")

        base_receipt = {
            "schema": "webizen.corpus-hmc-verification-receipt/v1",
            "gate_passed": True,
            "track_b_corpus_complete": True,
            "wasm_sha256": good_wasm_sha,
            "summary": {"violations_count": 0},
            "violations": [],
            "repositories": [
                {
                    "org": "intenteco",
                    "slug": "cotter-bend-river",
                    "all_gates_passed": True,
                }
            ],
        }
        rec.write_text(json.dumps(_seal_receipt(base_receipt), ensure_ascii=False), encoding="utf-8")
        assert anti_mock_gate.audit_migration_todo_checkboxes(ws) == []

        # 1. Invalid JSON
        rec.write_text("{not-json", encoding="utf-8")
        errs = anti_mock_gate.audit_migration_todo_checkboxes(ws)
        assert any("invalid JSON" in e for e in errs), errs

        # 2. gate_passed False
        bad = _seal_receipt({**base_receipt, "gate_passed": False})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("gate_passed" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 3. track_b_corpus_complete False
        bad = _seal_receipt({**base_receipt, "track_b_corpus_complete": False})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("track_b_corpus_complete" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 4. Non-zero / missing / bool violations_count
        bad = _seal_receipt({**base_receipt, "summary": {"violations_count": 3}})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("violations_count" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        bad = _seal_receipt({**base_receipt, "summary": {}})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("missing summary.violations_count" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        bad = _seal_receipt({**base_receipt, "summary": {"violations_count": False}})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("invalid summary.violations_count" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 5. Non-empty / null violations list
        bad = _seal_receipt({**base_receipt, "violations": ["something failed"]})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("violations list" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        bad = _seal_receipt({**base_receipt, "violations": None})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("violations is not a list" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 6. Missing (org, slug) entry in repositories
        bad = _seal_receipt({**base_receipt, "repositories": []})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("missing repository entry" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 7. Repository all_gates_passed False
        bad = _seal_receipt({
            **base_receipt,
            "repositories": [{"org": "intenteco", "slug": "cotter-bend-river", "all_gates_passed": False}],
        })
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("all_gates_passed" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 8. Duplicate repository entry shadowing (True + False, and True + True)
        bad = _seal_receipt({
            **base_receipt,
            "repositories": [
                {"org": "intenteco", "slug": "cotter-bend-river", "all_gates_passed": True},
                {"org": "intenteco", "slug": "cotter-bend-river", "all_gates_passed": False},
            ],
        })
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        dup_errs = anti_mock_gate.audit_migration_todo_checkboxes(ws)
        assert any("duplicate repository" in e for e in dup_errs), dup_errs
        assert any("all_gates_passed" in e for e in dup_errs), dup_errs

        bad = _seal_receipt({
            **base_receipt,
            "repositories": [
                {"org": "intenteco", "slug": "cotter-bend-river", "all_gates_passed": True},
                {"org": "intenteco", "slug": "cotter-bend-river", "all_gates_passed": True},
            ],
        })
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("duplicate repository" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 9. Missing / mismatched / conflicting wasm_sha256
        bad = _seal_receipt({k: v for k, v in base_receipt.items() if k != "wasm_sha256"})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("missing wasm_sha256" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        bad = _seal_receipt({**base_receipt, "wasm_sha256": "a" * 64})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("wasm_sha256 mismatch" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        bad = _seal_receipt({**base_receipt, "webizen_world_bg_wasm_sha256": "b" * 64})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("conflicting wasm_sha256" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 10. Tampered receipt_sha256 digest mismatch & missing receipt_sha256 on corpus receipts
        sealed = _seal_receipt(base_receipt)
        sealed["summary"] = {"violations_count": 0}
        sealed["receipt_sha256"] = "0" * 64
        rec.write_text(json.dumps(sealed, ensure_ascii=False), encoding="utf-8")
        assert any("receipt_sha256 mismatch" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        unsealed = {k: v for k, v in base_receipt.items() if k != "receipt_sha256"}
        rec.write_text(json.dumps(unsealed, ensure_ascii=False), encoding="utf-8")
        assert any("missing receipt_sha256" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        non_corpus_schema_row_unsealed = {
            **unsealed,
            "schema": "webizen.other-receipt/v1",
        }
        rec.write_text(json.dumps(non_corpus_schema_row_unsealed, ensure_ascii=False), encoding="utf-8")
        assert any("missing receipt_sha256" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        todo.write_text("- [x] corpus schema [r](../evidence/ewm-v2/final-corpus-receipt.json)\n", encoding="utf-8")
        rec.write_text(json.dumps(unsealed, ensure_ascii=False), encoding="utf-8")
        assert any("missing receipt_sha256" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))
        todo.write_text(row_line, encoding="utf-8")

        # 11. Restore valid receipt, test path containment bypass (../../outside.json)
        outside = root_outer / "outside.json"
        outside.write_text(json.dumps(_seal_receipt(base_receipt), ensure_ascii=False), encoding="utf-8")
        todo.write_text("- [x] escape [r](../../outside.json)\n", encoding="utf-8")
        assert any("escapes repository root" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 12. Multi-link short-circuit bypass: first link valid, second link missing/bad
        rec.write_text(json.dumps(_seal_receipt(base_receipt), ensure_ascii=False), encoding="utf-8")
        bad_second = ws / "evidence/ewm-v2/bad-second.json"
        bad_second.write_text(json.dumps({"gate_passed": False}, ensure_ascii=False), encoding="utf-8")
        todo.write_text(
            "- [x] multi [good](../evidence/ewm-v2/final-corpus-receipt.json) [bad](../evidence/ewm-v2/bad-second.json)\n",
            encoding="utf-8",
        )
        multi_errs = anti_mock_gate.audit_migration_todo_checkboxes(ws)
        assert any("bad-second.json" in e and "gate_passed" in e for e in multi_errs), multi_errs

        # 13. Non-corpus [x] receipt MUST also carry wasm_sha256
        plain_rec = ws / "evidence/ewm-v2/unit-check.json"
        plain_rec.write_text(json.dumps({"gate_passed": True}, ensure_ascii=False), encoding="utf-8")
        todo.write_text("- [x] unit check [r](../evidence/ewm-v2/unit-check.json)\n", encoding="utf-8")
        assert any("missing wasm_sha256" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 14. Missing WASM file on disk fails closed for [x]
        (wasm_dir / "webizen_world_bg.wasm").unlink()
        todo.write_text(row_line, encoding="utf-8")
        assert any("missing site/pkg/native-world/webizen_world_bg.wasm" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))
        (wasm_dir / "webizen_world_bg.wasm").write_bytes(wasm_bytes)

        # 15. Extra column in table row MUST NOT bypass corpus row validation
        extra_col_row = (
            "| [x] [receipt](../evidence/ewm-v2/final-corpus-receipt.json) "
            "| `eco-intent` (`intenteco`) | [cotter-bend-river](https://github.com/intenteco/cotter-bend-river) "
            "| No | 6 | 0 / 1 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H | EXTRA_COL |\n"
        )
        todo.write_text(extra_col_row, encoding="utf-8")
        bad = _seal_receipt({**base_receipt, "track_b_corpus_complete": False})
        rec.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        assert any("track_b_corpus_complete" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 16. Sub-gate contradiction check on [x] row with unchecked badge
        rec.write_text(json.dumps(_seal_receipt(base_receipt), ensure_ascii=False), encoding="utf-8")
        contradictory_row = (
            "| [x] [receipt](../evidence/ewm-v2/final-corpus-receipt.json) "
            "| `eco-intent` (`intenteco`) | [cotter-bend-river](https://github.com/intenteco/cotter-bend-river) "
            "| No | 6 | 0 / 1 | `[x]`G `[ ]`A `[x]`B `[x]`S `[x]`C `[x]`H |\n"
        )
        todo.write_text(contradictory_row, encoding="utf-8")
        assert any("contradictory [x] row" in e for e in anti_mock_gate.audit_migration_todo_checkboxes(ws))

        # 17. Honest unchecked [ ] row with partial [x] sub-gate badges must NOT falsely fail ENF-10.
        unchecked_line = (
            "| [ ] (unverified — machine gate incomplete) "
            "| `eco-intent` (`intenteco`) | [cotter-bend-river](https://github.com/intenteco/cotter-bend-river) "
            "| No | 6 | 0 / 1 | `[ ]G [ ]A [x]B [ ]S [x]C [ ]H` |\n"
        )
        todo.write_text(unchecked_line, encoding="utf-8")
        assert anti_mock_gate.audit_migration_todo_checkboxes(ws) == []


def test_check_zero_r2_expanded_files_tokens_and_comments():
    with tempfile.TemporaryDirectory() as td:
        ws = Path(td)
        (ws / "worker/src").mkdir(parents=True)
        (ws / "tooling").mkdir(parents=True)
        # Comment-only mentions must NOT false-positive.
        (ws / "wrangler.jsonc").write_text("// zero r2_buckets or cloudflare-r2 here\n{\"name\": \"ok\"}\n", encoding="utf-8")
        (ws / "tooling/build_pages.py").write_text("# Never use WEBIZEN_ASSETS_R2 or cloudflare-r2\nprint('ok')\n", encoding="utf-8")
        assert anti_mock_gate.check_zero_r2(ws) == []

        # Active tokens in wrangler.toml, build_pages.py, and worker/src/index.mjs MUST fail.
        (ws / "wrangler.toml").write_text('name = "x"\n# comment\n[[r2_buckets]]\n', encoding="utf-8")
        (ws / "tooling/build_pages.py").write_text('PKG = "cloudflare-r2"\n', encoding="utf-8")
        (ws / "worker/src/index.mjs").write_text('const b = env.WEBIZEN_ASSETS_R2; // comment\n', encoding="utf-8")
        errs = "\n".join(anti_mock_gate.check_zero_r2(ws))
        assert "wrangler.toml" in errs and "r2_buckets" in errs, errs
        assert "tooling/build_pages.py" in errs and "cloudflare-r2" in errs, errs
        assert "worker/src/index.mjs" in errs and "WEBIZEN_ASSETS_R2" in errs, errs


def test_check_cargo_log_rejects_running_0_tests():
    with tempfile.TemporaryDirectory() as td:
        zero_log = Path(td) / "zero.log"
        zero_log.write_text(
            "     Running unittests src/lib.rs (target/debug/deps/world_host)\nrunning 0 tests\n\ntest result: ok. 0 passed;\n",
            encoding="utf-8",
        )
        assert anti_mock_gate.main(["--check-cargo-log", str(zero_log)]) != 0

        good_log = Path(td) / "good.log"
        good_log.write_text(
            "     Running unittests src/lib.rs (target/debug/deps/world_host)\nrunning 180 tests\ntest result: ok. 180 passed; 0 failed;\n",
            encoding="utf-8",
        )
        assert anti_mock_gate.main(["--check-cargo-log", str(good_log)]) == 0


def _run_forbidden_pattern_checks(tmp_path: Path) -> None:
    (tmp_path / "tests/ewm/__pycache__").mkdir(parents=True)
    (tmp_path / "tests/ewm/__pycache__/stale.cpython-313.pyc").write_bytes(b"\x00\x01")
    (tmp_path / "tests/quarantine-retired-greps").mkdir(parents=True)
    (tmp_path / "tests/ewm-v2").mkdir(parents=True)
    (tmp_path / "tooling").mkdir(parents=True)
    (tmp_path / "worker/src").mkdir(parents=True)
    (tmp_path / "docs").mkdir(parents=True)
    (tmp_path / "evidence/space-camp/headed").mkdir(parents=True)

    (tmp_path / "tests/quarantine-retired-greps/_rust_src.py").write_text("# retired\n", encoding="utf-8")
    (tmp_path / "tests/quarantine-retired-greps/test_old.py").write_text(
        "from _rust_src import read_rust_module\n", encoding="utf-8"
    )
    # Remove pycache briefly to verify quarantine isolation alone produces 0 violations
    stale_pyc = tmp_path / "tests/ewm/__pycache__/stale.cpython-313.pyc"
    stale_pyc.unlink()
    (tmp_path / "tests/ewm/__pycache__").rmdir()
    assert anti_mock_gate.scan_workspace(tmp_path, strict_mode="wave0") == []

    # Re-add pycache + R2 leaks + other violations
    (tmp_path / "tests/ewm/__pycache__").mkdir(parents=True)
    stale_pyc.write_bytes(b"\x00\x01")
    (tmp_path / "worker/wrangler.jsonc").write_text('{"r2_buckets": [{"binding": "WEBIZEN_ASSETS_R2"}]}\n', encoding="utf-8")

    (tmp_path / "tests/ewm/test_bad.py").write_text(
        "import _rust_src\nclass TaxiSession:\n    pass\n", encoding="utf-8"
    )
    (tmp_path / "tests/ewm/bad_route.mjs").write_text(
        'await page.route("**/world/touch-controls.js", (r) => r.fulfill({ body: "" }));\n',
        encoding="utf-8",
    )
    (tmp_path / "tests/ewm-v2/verify_dual_backend.mjs").write_text(
        'const ok = ["webgpu", "webgl2"].includes(p1.backend);\n', encoding="utf-8"
    )
    win_drive = "C:" + "/Users/Example/chrome.exe"
    vocab = "self-" + "sov" + "ereign"
    (tmp_path / "tooling/bad_script.py").write_text(
        f"# {vocab}\np = '{win_drive}'\ntry:\n    import jsonschema\nexcept ImportError:\n    pass\n",
        encoding="utf-8",
    )
    (tmp_path / "tooling/build_pages.py").write_text("path.unlink()\n", encoding="utf-8")
    (tmp_path / "docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md").write_text(
        "- [x] Unverified migration claim without receipt\n", encoding="utf-8"
    )
    (tmp_path / "evidence/space-camp/headed/fake.jpg").write_bytes(b"\xff\xd8\xff\xe0JFIF")
    (tmp_path / "evidence/space-camp/headed/studio.png").write_bytes(_minimal_png_bytes(2048, 2048))

    errs = "\n".join(anti_mock_gate.scan_workspace(tmp_path, strict_mode="wave0"))
    for code in (
        "ENF-01",
        "ENF-03",
        "ENF-04",
        "ENF-05",
        "ENF-06",
        "ENF-08",
        "ENF-09",
        "ENF-10",
        "ENF-11",
        "ENF-14",
        "REQ-DECENT-R2",
        "REQ-GOV-03",
    ):
        assert code in errs, f"Expected {code} to be flagged, got:\n{errs}"


def test_anti_mock_gate_catches_every_forbidden_pattern(tmp_path: Path | None = None):
    if tmp_path is not None:
        _run_forbidden_pattern_checks(tmp_path)
    else:
        with tempfile.TemporaryDirectory() as td:
            _run_forbidden_pattern_checks(Path(td))


def test_strict_final_fails_closed_on_empty_sha256_in_native():
    with tempfile.TemporaryDirectory() as td:
        ws = Path(td)
        (ws / "native/world-host/src").mkdir(parents=True)
        (ws / "native/world-host/src/runtime").mkdir(parents=True)
        (ws / "native/world-host/Cargo.toml").write_text('[package]\nname = "world-host"\n', encoding="utf-8")
        (ws / "native/world-host/src/runtime/verified_digest.rs").write_text(
            "pub struct VerifiedSha256([u8; 32]);\n", encoding="utf-8"
        )
        sample = ws / "native/world-host/src/bad.rs"
        sample.write_text('pub fn bad() -> &\'static str { let asset_sha256 = ""; asset_sha256 }\n', encoding="utf-8")
        errs = anti_mock_gate.scan_workspace(ws, strict_mode="final")
        assert any("ENF-07" in e for e in errs), errs
        sample.write_text(
            'pub fn ok() {}\n#[cfg(test)]\nmod tests { fn t() { let asset_sha256 = ""; let _ = asset_sha256; } }\n',
            encoding="utf-8",
        )
        wh_empty, native_empty = anti_mock_gate.count_empty_sha256_in_native(ws)
        assert (wh_empty, native_empty) == (0, 0)
