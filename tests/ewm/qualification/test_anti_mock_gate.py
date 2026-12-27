# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Unit & self-verification tests for tooling/ci/anti_mock_gate.py (ENF-01..ENF-11)."""
from __future__ import annotations

import importlib.util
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
    assert wh_empty <= 29
    assert native_empty <= 33
    # --strict-final must fail until Wave 5 SOTA-14A/14B eliminates the remaining empty sha256 sites
    final_errs = anti_mock_gate.scan_workspace(ROOT, strict_mode="final")
    assert any("ENF-07" in e for e in final_errs)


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
    (tmp_path / "tests/ewm").mkdir(parents=True)
    (tmp_path / "tests/quarantine-retired-greps").mkdir(parents=True)
    (tmp_path / "tests/ewm-v2").mkdir(parents=True)
    (tmp_path / "tooling").mkdir(parents=True)
    (tmp_path / "docs").mkdir(parents=True)
    (tmp_path / "evidence/space-camp/headed").mkdir(parents=True)

    (tmp_path / "tests/quarantine-retired-greps/_rust_src.py").write_text("# retired\n", encoding="utf-8")
    (tmp_path / "tests/quarantine-retired-greps/test_old.py").write_text(
        "from _rust_src import read_rust_module\n", encoding="utf-8"
    )
    assert anti_mock_gate.scan_workspace(tmp_path, strict_mode="wave0") == []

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
    for code in ("ENF-01", "ENF-03", "ENF-04", "ENF-05", "ENF-06", "ENF-08", "ENF-09", "ENF-10", "ENF-11", "REQ-GOV-03"):
        assert code in errs, f"Expected {code} to be flagged, got:\n{errs}"


def test_anti_mock_gate_catches_every_forbidden_pattern(tmp_path: Path | None = None):
    if tmp_path is not None:
        _run_forbidden_pattern_checks(tmp_path)
    else:
        with tempfile.TemporaryDirectory() as td:
            _run_forbidden_pattern_checks(Path(td))
