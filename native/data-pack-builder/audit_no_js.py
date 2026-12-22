#!/usr/bin/env python3
"""
Fail-Closed No-JS / No-Ad-Hoc-JSON / Q42-Sentinel Audit Gate
Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / Permissive Commons

Refuses any authored JavaScript (.js/.mjs/.cjs/.ts), Three.js/CDN imports,
non-whitelisted .json files, U+FFFD broken UTF-8, or >42 MiB .q42 vaults.
"""
import argparse
import sys
from pathlib import Path

FORBIDDEN_EXTS = {".js", ".mjs", ".cjs", ".ts", ".jsx", ".tsx"}
ALLOWED_JSON_NAMES = {
    "production-receipt.json",
    "review-completion.json",
    "review-receipt.json",
    "changelog.json",
    "license-contract.json",
    "build-receipt.json",
    "constituency_aref_manifest.json",
    "colab_burst_spec.json",
}
ALLOWED_JSON_SUFFIXES = ("-open-master.json",)
ALLOWED_WASM_BINDGEN_JS = {"webizen_world.js"}
Q42_SENTINEL_BYTES = 42 * 1024 * 1024  # 42 MiB Prolog Sentinel


def audit_tree(root: Path, strict_json: bool = True) -> list[str]:
    violations: list[str] = []
    if not root.exists():
        return [f"MISSING_ROOT: {root}"]

    for p in sorted(root.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(root).as_posix()
        parts = set(p.parts)
        if ".git" in parts or ".venv" in parts or "__pycache__" in parts or "node_modules" in parts:
            continue

        ext = p.suffix.lower()

        # 1. Fail closed on any authored JS / TS
        if ext in FORBIDDEN_EXTS:
            if p.name in ALLOWED_WASM_BINDGEN_JS and "pkg/native-world" in rel:
                continue
            violations.append(f"FORBIDDEN_JS: {rel}")

        # 2. Fail closed on ad-hoc JSON outside Synth receipts / Open Master manifests
        if strict_json and ext == ".json":
            if p.name not in ALLOWED_JSON_NAMES and not p.name.endswith(ALLOWED_JSON_SUFFIXES):
                violations.append(f"FORBIDDEN_ADHOC_JSON: {rel}")

        # 3. Check 42 MiB Prolog Sentinel on .q42 vaults
        if ext == ".q42" and p.stat().st_size > Q42_SENTINEL_BYTES:
            violations.append(f"Q42_SENTINEL_EXCEEDED ({p.stat().st_size} B > 42 MiB): {rel}")

        # 4. Check UTF-8 & U+FFFD broken encoding + banned Three.js script tags in text files
        if ext in {".vibe", ".n3", ".ttl", ".yaml", ".yml", ".html", ".md"}:
            try:
                txt = p.read_text(encoding="utf-8")
                if "\ufffd" in txt:
                    violations.append(f"BROKEN_UTF8_UFFFD: {rel}")
                if ext == ".html" and ("three.module" in txt or "OrbitControls" in txt or "GLTFLoader" in txt):
                    violations.append(f"FORBIDDEN_THREEJS_IN_HTML: {rel}")
            except UnicodeDecodeError:
                violations.append(f"NON_UTF8_TEXT: {rel}")

    return violations


def main() -> int:
    ap = argparse.ArgumentParser(description="Fail-closed No-JS & Native HMC/Q42 Audit Gate")
    ap.add_argument("paths", nargs="+", help="Directories to audit")
    ap.add_argument("--allow-json", action="store_true", help="Relax ad-hoc JSON check (still forbids all JS/TS)")
    args = ap.parse_args()

    all_violations: list[str] = []
    for raw in args.paths:
        root = Path(raw)
        v = audit_tree(root, strict_json=not args.allow_json)
        if v:
            print(f"[FAIL] {root}: {len(v)} violation(s)")
            for item in v:
                print(f"  - {item}")
            all_violations.extend(v)
        else:
            print(f"[PASS] {root}: 0 JS/TS violations, 0 ad-hoc JSON violations, 0 Q42 sentinel errors, UTF-8 clean")

    return 1 if all_violations else 0


if __name__ == "__main__":
    sys.exit(main())
