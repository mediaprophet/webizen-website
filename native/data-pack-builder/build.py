#!/usr/bin/env python3
# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""Portable native data-pack-builder helper (zero hardcoded workstation paths)."""

from pathlib import Path
import argparse
import hashlib
import json
import os
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).parent
WORKSPACE = Path(os.environ.get("WEBIZEN_WORKSPACE_ROOT", str(ROOT.parent)))


def main() -> int:
    ap = argparse.ArgumentParser(description="Portable data-pack-builder helper")
    ap.add_argument(
        "--qualia-core-src",
        default=os.environ.get("QUALIADB_CORE_SRC", str(WORKSPACE / "qualiaDB" / "crates" / "qualia-core-db" / "src")),
    )
    ap.add_argument(
        "--deps-dir",
        default=os.environ.get("WEBIZEN_DEPS_DIR", str(HERE / "target" / "debug" / "deps")),
    )
    args = ap.parse_args()

    core = Path(args.qualia_core_src)
    deps = Path(args.deps_dir)
    mod_src = (core / "domains/geospatial/adapters/mod.rs").read_text(encoding="utf-8")
    fetch = mod_src[
        mod_src.index("fn execute_http_request_bytes(") : mod_src.index("/// Status-only variant")
    ].replace("rustls::crypto::ring::default_provider()", "rustls::crypto::aws_lc_rs::default_provider()")
    impl = mod_src[
        mod_src.index("impl DataAdapter for DemAdapter {") : mod_src.index("impl DataAdapter for OsmAdapter {")
    ]
    (HERE / "native_adapter_support.rs").write_text(
        "// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.\n"
        "// Exact native source excerpts from adapters/mod.rs, not replacement algorithms.\n"
        + fetch
        + impl,
        encoding="utf-8",
    )

    bin_ext = ".exe" if os.name == "nt" else ""
    bin_path = HERE / f"data-pack{bin_ext}"
    test_path = HERE / f"data-pack-tests{bin_ext}"
    cmd = ["cargo", "build", "--manifest-path", str(HERE / "Cargo.toml"), "--bin", "data-pack"]
    subprocess.run(cmd, check=True)
    tests = subprocess.run(
        ["cargo", "test", "--manifest-path", str(HERE / "Cargo.toml"), "--", "--nocapture"],
        capture_output=True,
    )
    sys.stdout.buffer.write(tests.stdout)
    sys.stderr.buffer.write(tests.stderr)
    ev = ROOT / "evidence" / "aaa-data"
    ev.mkdir(parents=True, exist_ok=True)
    (ev / "native-tests.txt").write_bytes(tests.stdout + tests.stderr)
    if tests.returncode != 0:
        return tests.returncode

    sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
    built_bin = HERE / "target" / "debug" / f"data-pack{bin_ext}"
    sources = [
        HERE / "main.rs",
        HERE / "regional_pack.rs",
        HERE / "native_adapter_support.rs",
        core / "domains/geospatial/adapters/dem_adapter.rs",
        core / "domains/geospatial/adapters/mod.rs",
    ]
    m_pass = re.search(rb"(\d+) passed;", tests.stdout)
    receipt = {
        "schema": "webizen.native-data-build/v1",
        "passed": True,
        "native_tests": int(m_pass.group(1)) if m_pass else 0,
        "compiler": subprocess.check_output(["rustc", "--version"]).decode().strip(),
        "sources": [{"path": p.name, "sha256": sha(p)} for p in sources if p.exists()],
        "binary_sha256": sha(built_bin) if built_bin.exists() else (sha(bin_path) if bin_path.exists() else ""),
        "deps_dir_name": deps.name,
        "test_binary_name": test_path.name,
    }
    (ev / "native-build.json").write_text(json.dumps(receipt, indent=2), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
