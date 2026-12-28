# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
#!/usr/bin/env python3
"""Fail-closed CI Anti-Mock, Anti-Skirt, Portability, Vocab & Evidence Gate (ENF-01..ENF-11)."""
from __future__ import annotations

import argparse
import hashlib
import re
import struct
import sys
from pathlib import Path

DEFAULT_ROOT = Path(__file__).resolve().parents[2]
QUARANTINE_DIRNAME = "quarantine-retired-greps"
WAVE0_MAX_WORLD_HOST_EMPTY_SHA256 = 29
WAVE0_MAX_NATIVE_EMPTY_SHA256 = 33

_RUST_SRC_IMPORT_RE = re.compile(r"^\s*(?:from\s+_rust_src\s+import|import\s+_rust_src\b)", re.M)
_RS_GREP_RE = re.compile(r"read_rust_module\s*\(|\.rglob\(\s*['\"]\*\.rs['\"]\s*\)|\.glob\(\s*['\"]\*\.rs['\"]\s*\)")
_PYTHON_FAKE_RE = re.compile(r"^\s*(?:class\s+TaxiSession\b|def\s+copy_headed_stills\b|def\s+walkthrough_frames\b)", re.M)
_STARMAN_SKIP_RE = re.compile(r"if\s+STARMAN_DID\s+not\s+in\s+\w+\s*:\s*return")
_PAGE_ROUTE_RE = re.compile(r"\b(?:page|context)\.route\s*\(")
_IMPORT_ERR_PASS_RE = re.compile(r"import\s+jsonschema[\s\S]{0,240}?except\s+ImportError\s*:\s*pass\b")
_WIN_HARDCODED_PATH_RE = re.compile(
    r"(?<![A-Za-z])(?:[A-Za-z]:[/\\]Users[/\\]|[A-Za-z]:[/\\]Program Files|[A-Za-z]:[/\\]github[/\\]|[A-Za-z]:[/\\]synth-output)"
)
_EMPTY_SHA256_RUST_RE = re.compile(r"\b[a-z0-9_]*sha256\s*:\s*(?:String::new\(\)|\"\")")
_PROHIBITED_VOCAB_RE = re.compile(r"\b(?:self-)?" + "sov" + r"ereign\w*\b", re.I)
_PRIVACY_LEAK_RE = re.compile("Time" + r"line\.json|" + "INFERRED_" + "WORK", re.I)
_MD_RECEIPT_LINK_RE = re.compile(r"\(([^)\s]+\.json)\)")

# Negative-test files that intentionally assert rejection of Windows drive path strings:
_WIN_PATH_ALLOWLIST = frozenset(
    {
        "tooling/ci/anti_mock_gate.py",
        "tests/contracts/test_contracts.py",
        "tests/journey/test_export.py",
        "tests/ewm/qualification/test_anti_mock_gate.py",
        "tests/ewm/space-camp/test_cosmos_starman.py",
    }
)

# Negative-validator files & JSON schemas that explicitly reject personal location export tokens:
_PRIVACY_GUARD_ALLOWLIST = _WIN_PATH_ALLOWLIST | frozenset(
    {
        "schemas/ewm/catalog.v1.json",
        "schemas/ewm/place-base.json",
        "tooling/ewm_ingest.py",
        "tooling/ewm_catalog_q42.py",
        "tooling/ewm_orbital_catalog.py",
        "tooling/ewm_place_q42.py",
        "tooling/ewm_space_paths_q42.py",
        "tooling/ewm_space_taxi_catalog.py",
        "native/world-host/src/runtime/gis_ingest.rs",
        "native/world-host/src/runtime/consent.rs",
        "tests/ewm/living-world/test_n3_prefix.py",
        "tests/ewm/qualification/test_catalog_q42.py",
        "tests/ewm/qualification/test_scene_q42.py",
        "tests/ewm/space-camp/test_orbital_catalog.py",
        "tests/ewm/space-camp/test_taxi_park.py",
    }
)


def _is_quarantined_rel(rel_posix: str) -> bool:
    return (
        f"/{QUARANTINE_DIRNAME}/" in f"/{rel_posix}"
        or "/quarantined-mock03/" in f"/{rel_posix}"
    )


def _read_png_dimensions(path: Path) -> tuple[int, int] | None:
    raw = path.read_bytes()
    if len(raw) < 26 or raw[:8] != b"\x89PNG\r\n\x1a\n" or raw[12:16] != b"IHDR":
        return None
    w, h = struct.unpack(">II", raw[16:24])
    return int(w), int(h)


def check_cargo_log(log_path: Path) -> list[str]:
    """Fail closed if any compiled Rust test target prints `running 0 tests` (ENF-02, GATE-03)."""
    if not log_path.is_file():
        return [f"ENF-02: cargo log file not found: {log_path}"]
    lines = log_path.read_text(encoding="utf-8", errors="replace").splitlines()
    errors: list[str] = []
    prev_non_empty = ""
    has_any_test_run = False
    for idx, line in enumerate(lines, start=1):
        stripped = line.strip()
        if not stripped:
            continue
        if (stripped.startswith("running ") and stripped.endswith(" tests")) or stripped == "running 1 test":
            has_any_test_run = True
        if stripped == "running 0 tests":
            if not prev_non_empty.startswith("Doc-tests "):
                errors.append(
                    f"ENF-02: zero-test Cargo binary detected at {log_path}:{idx} (after {prev_non_empty!r})"
                )
        prev_non_empty = stripped
    if not has_any_test_run:
        errors.append(f"ENF-02: cargo log {log_path} contains zero executed test suites")
    return errors


def count_empty_sha256_in_native(root: Path) -> tuple[int, int]:
    """Return (world_host_count, total_native_count) of empty sha256 initializers in production Rust."""
    native_dir = root / "native"
    if not native_dir.is_dir():
        return 0, 0
    world_host_count = 0
    total_count = 0
    for rs in sorted(native_dir.rglob("*.rs")):
        rel_parts = rs.relative_to(native_dir).parts
        if any(part.startswith("target") for part in rel_parts[:-1]):
            continue
        if rs.name == "tests.rs" or rs.name.startswith("tests_"):
            continue
        code_lines = [
            ln.split("//", 1)[0]
            for ln in rs.read_text(encoding="utf-8").splitlines()
            if not ln.lstrip().startswith("//")
        ]
        hits = len(_EMPTY_SHA256_RUST_RE.findall("\n".join(code_lines)))
        total_count += hits
        if rel_parts[0] == "world-host":
            world_host_count += hits
    return world_host_count, total_count


def audit_migration_todo_checkboxes(root: Path) -> list[str]:
    """Audit docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md for unverified [x] claims (GATE-09, ENF-10)."""
    todo_path = root / "docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md"
    if not todo_path.is_file():
        return []
    errors: list[str] = []
    for lineno, line in enumerate(todo_path.read_text(encoding="utf-8").splitlines(), start=1):
        if "[x]" not in line.lower():
            continue
        receipt_links = _MD_RECEIPT_LINK_RE.findall(line)
        has_verified_receipt = False
        for link in receipt_links:
            cand = (todo_path.parent / link).resolve() if not link.startswith("/") else (root / link.lstrip("/")).resolve()
            if cand.is_file():
                has_verified_receipt = True
                break
        if not has_verified_receipt:
            errors.append(
                f"ENF-10: unverified [x] without linked machine-verifier JSON receipt at docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md:{lineno}"
            )
    return errors


def scan_workspace(root: Path, *, strict_mode: str = "wave0") -> list[str]:
    errors: list[str] = []
    tests_dir = root / "tests"

    # 1. Active Python tests (ENF-01, ENF-02, ENF-03, ENF-08, ENF-09)
    if tests_dir.is_dir():
        for py in sorted(tests_dir.rglob("*.py")):
            rel = py.relative_to(root).as_posix()
            if _is_quarantined_rel(rel):
                continue
            if py.name == "_rust_src.py":
                errors.append(f"ENF-01: _rust_src.py must reside only in quarantine ({rel})")
                continue
            if rel in {"tests/ewm/qualification/test_anti_mock_gate.py", "tests/ewm/qualification/test_first_paint.py"}:
                text = py.read_text(encoding="utf-8")
                if _RUST_SRC_IMPORT_RE.search(text):
                    errors.append(f"ENF-01: active pytest file imports retired _rust_src ({rel})")
                continue
            text = py.read_text(encoding="utf-8")
            if _RUST_SRC_IMPORT_RE.search(text):
                errors.append(f"ENF-01: active pytest file imports retired _rust_src ({rel})")
            if _RS_GREP_RE.search(text):
                errors.append(f"ENF-02: active pytest file greps .rs source files ({rel})")
            if _PYTHON_FAKE_RE.search(text):
                errors.append(f"ENF-03: Python domain fake (TaxiSession/copy_headed_stills) in {rel}")
            if _STARMAN_SKIP_RE.search(text):
                errors.append(f"MOCK-05: silent STARMAN_DID skip backdoor in {rel}")
            if _IMPORT_ERR_PASS_RE.search(text):
                errors.append(f"ENF-08: silent 'except ImportError: pass' around jsonschema in {rel}")
            if rel not in _WIN_PATH_ALLOWLIST and _WIN_HARDCODED_PATH_RE.search(text):
                errors.append(f"ENF-09: hardcoded Windows machine path in {rel}")

        # 2. Active JS/MJS/CJS E2E checks (ENF-04, ENF-09)
        for js in sorted(tests_dir.rglob("*")):
            if not js.is_file() or js.suffix not in {".js", ".mjs", ".cjs"}:
                continue
            rel = js.relative_to(root).as_posix()
            if _is_quarantined_rel(rel):
                continue
            text = js.read_text(encoding="utf-8")
            for m in _PAGE_ROUTE_RE.finditer(text):
                snippet = text[m.start() : m.start() + 260]
                is_api_passthrough = (
                    ("**/api/" in snippet or "'/api/" in snippet or '"/api/' in snippet)
                    and "route.fetch()" in snippet
                )
                if not is_api_passthrough:
                    errors.append(f"ENF-04: page.route/context.route asset rewrite forbidden in {rel}")
                    break
            if _WIN_HARDCODED_PATH_RE.search(text):
                errors.append(f"ENF-09: hardcoded Windows machine path in {rel}")

    # 3. Dual-backend & open-world E2E runner invariants (ENF-05)
    dual = root / "tests/ewm-v2/verify_dual_backend.mjs"
    if dual.is_file():
        dtext = dual.read_text(encoding="utf-8")
        if '["webgpu", "webgl2"].includes' in dtext or "['webgpu', 'webgl2'].includes" in dtext:
            errors.append("ENF-05: verify_dual_backend.mjs silently accepts webgl2 for WebGPU profile")
        if "uniqueRgb.size < 2048" in dtext or "non-fatal boot error" in dtext:
            errors.append("ENF-05: verify_dual_backend.mjs contains weakened diversity/boot checks")
        for req_tok in ("evictLru", "diff_ratio", "assertions_passed", "--disable-features=WebGPU"):
            if req_tok not in dtext:
                errors.append(f"ENF-05: verify_dual_backend.mjs missing mandatory {req_tok!r} enforcement")

    ow = root / "tests/open-world/verify_open_world.mjs"
    if ow.is_file():
        otext = ow.read_text(encoding="utf-8")
        if "startStaticServer" in otext:
            errors.append("ENF-05: verify_open_world.mjs uses non-Range inline static server")
        for req_tok in ("WEBGPU_LAUNCH_ARGS", "computePngBufferDiffRatio", "assertions_passed"):
            if req_tok not in otext:
                errors.append(f"ENF-05: verify_open_world.mjs missing mandatory {req_tok!r} enforcement")

    # 4. Full-tree tooling, adapters, native, site, schemas, data & TODO leak/vocab scan (ENF-08, ENF-09, REQ-GOV-03)
    scan_globs: list[Path] = []
    for folder, suffixes in (
        ("tooling", {".py", ".ps1", ".sh", ".rs"}),
        ("adapters", {".py", ".rs"}),
        ("native", {".rs"}),
        ("site", {".html", ".js", ".mjs", ".css", ".vibe"}),
        ("schemas", {".json", ".md"}),
        ("data/ewm", {".yaml", ".ttl", ".n3"}),
        ("evidence/space-camp", {".json", ".n3", ".ttl"}),
        ("evidence/ewm-v2", {".json"}),
        ("evidence/campsite-independent", {".cjs", ".json"}),
    ):
        base_dir = root / folder
        if base_dir.is_dir():
            for p in sorted(base_dir.rglob("*")):
                if not p.is_file() or p.suffix.lower() not in suffixes:
                    continue
                if any(part.startswith("target") for part in p.relative_to(root).parts[:-1]):
                    continue
                scan_globs.append(p)
    todo_doc = root / "docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md"
    if todo_doc.is_file():
        scan_globs.append(todo_doc)

    for fp in scan_globs:
        rel = fp.relative_to(root).as_posix()
        if _is_quarantined_rel(rel):
            continue
        text = fp.read_text(encoding="utf-8", errors="replace")
        if fp.suffix == ".py" and _IMPORT_ERR_PASS_RE.search(text):
            errors.append(f"ENF-08: silent 'except ImportError: pass' in {rel}")
        if rel not in _WIN_PATH_ALLOWLIST and _WIN_HARDCODED_PATH_RE.search(text):
            errors.append(f"ENF-09: hardcoded Windows machine path in {rel}")
        if rel not in _PRIVACY_GUARD_ALLOWLIST and _PRIVACY_LEAK_RE.search(text):
            errors.append(f"REQ-DECENT-03: forbidden personal location export token in {rel}")
        if rel != "tooling/ci/anti_mock_gate.py" and _PROHIBITED_VOCAB_RE.search(text):
            errors.append(f"REQ-GOV-03: prohibited political-absolutism vocabulary in {rel}")

    # 5. Headed evidence integrity & MOCK-03 purge (ENF-06)
    evidence_dir = root / "evidence"
    if evidence_dir.is_dir():
        for mock03_name in ("headed-walkthrough.n3", "closeout.n3", "closeout.q42"):
            leaked = evidence_dir / "space-camp" / mock03_name
            if leaked.exists():
                errors.append(f"ENF-06: fabricated MOCK-03 artifact must be quarantined ({leaked.relative_to(root).as_posix()})")

        banned_ref_shas: set[str] = set()
        refs_dir = evidence_dir / "space-camp/refs-non-headed"
        if refs_dir.is_dir():
            for ref_file in refs_dir.iterdir():
                if not ref_file.is_file() or ref_file.name == "README.md":
                    continue
                dims = _read_png_dimensions(ref_file)
                if dims is None or dims == (2048, 2048):
                    banned_ref_shas.add(hashlib.sha256(ref_file.read_bytes()).hexdigest())

        for headed_dir in sorted(p for p in evidence_dir.rglob("headed") if p.is_dir()):
            for item in sorted(headed_dir.iterdir()):
                if not item.is_file():
                    continue
                rel_item = item.relative_to(root).as_posix()
                if item.suffix.lower() in {".jpg", ".jpeg"}:
                    errors.append(f"ENF-06: JPEG concept image forbidden in headed dir ({rel_item})")
                    continue
                dims = _read_png_dimensions(item)
                if dims is None:
                    errors.append(f"ENF-06: non-PNG binary inside headed dir ({rel_item})")
                    continue
                if dims == (2048, 2048):
                    errors.append(f"ENF-06: 2048x2048 offline studio render in headed dir ({rel_item})")
                if hashlib.sha256(item.read_bytes()).hexdigest() in banned_ref_shas:
                    errors.append(f"ENF-06: non-headed reference image leaked into headed dir ({rel_item})")

    # 6. VerifiedSha256 & monotonic empty-sha256 counter (ENF-07)
    vd = root / "native/world-host/src/runtime/verified_digest.rs"
    if vd.is_file():
        vd_lines = vd.read_text(encoding="utf-8").splitlines()
        if len(vd_lines) >= 100:
            errors.append(f"ENF-07: verified_digest.rs exceeds <100 LOC budget ({len(vd_lines)} lines)")
        if "pub struct VerifiedSha256([u8; 32])" not in "\n".join(vd_lines):
            errors.append("ENF-07: verified_digest.rs missing VerifiedSha256([u8; 32])")
    elif (root / "native/world-host/Cargo.toml").is_file():
        errors.append("ENF-07: missing native/world-host/src/runtime/verified_digest.rs")

    wh_empty, native_empty = count_empty_sha256_in_native(root)
    if strict_mode == "final":
        if native_empty != 0:
            errors.append(f"ENF-07: --strict-final requires 0 empty sha256 in native/, found {native_empty}")
    else:
        if wh_empty > WAVE0_MAX_WORLD_HOST_EMPTY_SHA256:
            errors.append(
                f"ENF-07: empty sha256 count in world-host regressed ({wh_empty} > {WAVE0_MAX_WORLD_HOST_EMPTY_SHA256})"
            )
        if native_empty > WAVE0_MAX_NATIVE_EMPTY_SHA256:
            errors.append(
                f"ENF-07: empty sha256 count in native/ regressed ({native_empty} > {WAVE0_MAX_NATIVE_EMPTY_SHA256})"
            )

    # 7. Migration TODO [x] receipt audit (GATE-09, ENF-10)
    if strict_mode in {"wave0", "final"}:
        errors.extend(audit_migration_todo_checkboxes(root))

    # 8. Build & receipt scripts fail-closed static cap (GATE-08, ENF-11)
    bp = root / "tooling/build_pages.py"
    if bp.is_file() and "path.unlink()" in bp.read_text(encoding="utf-8"):
        errors.append("ENF-11: tooling/build_pages.py silently calls path.unlink() on oversized assets")
    rp = root / "tooling/native-host/receipt.py"
    if rp.is_file():
        rtext = rp.read_text(encoding="utf-8")
        if "32 * 1024 * 1024" in rtext:
            errors.append("ENF-11: tooling/native-host/receipt.py still uses 32 MiB cap instead of 25 MiB")
        if "4f9e3e9ebb6b0cd04978b775e3b3279d123fef7c" in rtext:
            errors.append("ENF-11: tooling/native-host/receipt.py still defaults to stale Etalon revision")

    # 9. VibeScript-for-CSS enforcement (ENF-13, REQ-CORE-07)
    wh_src = root / "native/world-host/src"
    if wh_src.is_dir():
        for rs in sorted(wh_src.rglob("*.rs")):
            rel_rs = rs.relative_to(root).as_posix()
            if rel_rs == "native/world-host/src/runtime/ui/vibe_hud.rs":
                continue
            rtext = rs.read_text(encoding="utf-8", errors="replace")
            if re.search(r"\bconst\s+CSS\s*:\s*&str\b", rtext):
                errors.append(f"ENF-13: hardcoded const CSS blob forbidden outside vibe_hud.rs ({rel_rs})")
            if 'create_element("style")' in rtext:
                errors.append(f"ENF-13: create_element(\"style\") forbidden outside vibe_hud.rs ({rel_rs})")
    idx_html = root / "site/index.html"
    if idx_html.is_file() and 'id="webizen-v034r7-responsive"' in idx_html.read_text(encoding="utf-8", errors="replace"):
        errors.append("ENF-13: legacy inline responsive <style id=\"webizen-v034r7-responsive\"> must be removed from site/index.html")

    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=DEFAULT_ROOT)
    parser.add_argument("--strict-wave0", action="store_true", help="Enforce Gate A0 Wave 0 baseline invariants")
    parser.add_argument("--strict-final", action="store_true", help="Enforce CP-5B zero-empty-sha256 release invariants")
    parser.add_argument("--check-cargo-log", type=Path, default=None, help="Fail if Cargo test log has running 0 tests")
    args = parser.parse_args(argv)

    violations: list[str] = []
    if args.check_cargo_log is not None:
        violations.extend(check_cargo_log(args.check_cargo_log))
        if not args.strict_wave0 and not args.strict_final:
            if violations:
                for v in violations:
                    print(f"[ANTI-MOCK-FAIL] {v}", file=sys.stderr)
                return 1
            print(f"anti_mock_gate: cargo log OK ({args.check_cargo_log})")
            return 0

    mode = "final" if args.strict_final else "wave0"
    violations.extend(scan_workspace(args.root.resolve(), strict_mode=mode))
    if violations:
        for v in violations:
            print(f"[ANTI-MOCK-FAIL] {v}", file=sys.stderr)
        print(f"anti_mock_gate ({mode}): FAILED ({len(violations)} violation(s))", file=sys.stderr)
        return 1
    wh_empty, native_empty = count_empty_sha256_in_native(args.root.resolve())
    print(
        f"anti_mock_gate ({mode}): OK (0 violations; empty_sha256 world_host={wh_empty}/{WAVE0_MAX_WORLD_HOST_EMPTY_SHA256}, native={native_empty}/{WAVE0_MAX_NATIVE_EMPTY_SHA256})"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
