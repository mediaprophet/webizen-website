# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
from pathlib import Path
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORKSPACE_ROOT = ROOT.parent
MAX_STATIC_BYTES = 25 * 1024 * 1024


def sha(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def rel_posix(path_like) -> str:
    p = Path(path_like)
    try:
        resolved = p.resolve()
    except OSError:
        resolved = p
    for base in (ROOT.resolve(), WORKSPACE_ROOT.resolve()):
        try:
            return resolved.relative_to(base).as_posix()
        except ValueError:
            pass
    raw = str(path_like).replace("\\", "/")
    for marker in ("/webizen-website/", "/etalon/", "/qualiaDB/", "/synth/", "/hypermedia-production/"):
        idx = raw.find(marker)
        if idx >= 0:
            if marker == "/webizen-website/":
                return raw[idx + len(marker) :]
            return raw[idx + 1 :]
    return p.name


parser = argparse.ArgumentParser()
parser.add_argument("--output", type=Path, default=ROOT / "site/pkg/native-world")
parser.add_argument("--bindgen", type=Path, required=True)
parser.add_argument("--local-preview", action="store_true")
parser.add_argument("--gate", action="store_true", help="Enforce strict release/CI gate invariants")
a = parser.parse_args()

is_ci_or_gate = (
    a.gate
    or os.environ.get("CI", "").lower() in ("1", "true")
    or os.environ.get("GITHUB_ACTIONS", "").lower() == "true"
    or os.environ.get("WEBIZEN_RELEASE_GATE", "") == "1"
)
if a.local_preview and is_ci_or_gate:
    print("ERROR: --local-preview is forbidden for CI, gate, and release receipts (GATE-08).", file=sys.stderr)
    raise SystemExit(2)

has_secret_seed = bool(os.environ.get("WEBIZEN_QECP_SIGNING_SEED", "").strip())
if is_ci_or_gate and not has_secret_seed:
    print(
        "ERROR: WEBIZEN_QECP_SIGNING_SEED is required on CI/release gates (fail-closed).",
        file=sys.stderr,
    )
    raise SystemExit(2)
key_custody_mode = "root-delegated-qecp-cert"

WASM_CHUNK_SPECS = [
    ("core", "webizen_world", "eager-boot"),
    ("gis", "webizen_gis", "lazy-on-demand"),
    ("worker", "webizen_worker", "lazy-worker"),
]


def brotli_q11_size(p: Path):
    brotli_bin = shutil.which("brotli")
    if brotli_bin:
        proc = subprocess.run(
            [brotli_bin, "-c", "-q", "11", str(p)],
            capture_output=True,
            check=False,
        )
        if proc.returncode == 0:
            return len(proc.stdout)
    for mod_name in ("brotli", "brotlicffi"):
        try:
            mod = __import__(mod_name)
            return len(mod.compress(p.read_bytes(), quality=11))
        except Exception:
            pass
    return None


files = []
files_by_name = {}
wasm_chunks = {}
for chunk_key, out_name, load_mode in WASM_CHUNK_SPECS:
    chunk_artifacts = {}
    for suffix in (".js", "_bg.wasm", ".d.ts", "_bg.wasm.d.ts"):
        name = f"{out_name}{suffix}"
        f = a.output / name
        if not f.is_file():
            print(f"ERROR: missing served output artifact {f}", file=sys.stderr)
            raise SystemExit(1)
        raw_bytes = f.read_bytes()
        size = len(raw_bytes)
        if size >= MAX_STATIC_BYTES:
            print(
                f"ERROR: static artifact {rel_posix(f)} ({size} B) exceeds < 25 MiB Cloudflare limit ({MAX_STATIC_BYTES} B)",
                file=sys.stderr,
            )
            raise SystemExit(1)
        rec = {
            "path": rel_posix(f),
            "bytes": size,
            "sha256": hashlib.sha256(raw_bytes).hexdigest(),
        }
        files.append(rec)
        files_by_name[name] = rec
        chunk_artifacts[suffix] = rec
    wasm_path = a.output / f"{out_name}_bg.wasm"
    wasm_chunks[chunk_key] = {
        "wasm_url": f"/pkg/native-world/{out_name}_bg.wasm",
        "js_url": f"/pkg/native-world/{out_name}.js",
        "raw_bytes": chunk_artifacts["_bg.wasm"]["bytes"],
        "brotli_q11_bytes": brotli_q11_size(wasm_path),
        "sha256": chunk_artifacts["_bg.wasm"]["sha256"],
        "js_sha256": chunk_artifacts[".js"]["sha256"],
        "load_mode": load_mode,
    }

snippets_dir = a.output / "snippets"
core_snippets = {}
if snippets_dir.is_dir():
    for sp in sorted(snippets_dir.rglob("*.js"), key=lambda p: p.relative_to(a.output).as_posix()):
        if not sp.is_file():
            continue
        raw_bytes = sp.read_bytes()
        size = len(raw_bytes)
        if size >= MAX_STATIC_BYTES:
            print(
                f"ERROR: snippet artifact {rel_posix(sp)} ({size} B) exceeds < 25 MiB limit",
                file=sys.stderr,
            )
            raise SystemExit(1)
        rel_out = sp.relative_to(a.output).as_posix()
        digest = hashlib.sha256(raw_bytes).hexdigest()
        rec = {"path": rel_posix(sp), "bytes": size, "sha256": digest}
        files.append(rec)
        files_by_name[rel_out] = rec
        core_snippets[f"./{rel_out}"] = {"raw_bytes": size, "sha256": digest}
wasm_chunks["core"]["snippets"] = core_snippets

for static_path in sorted((ROOT / "site").rglob("*")):
    if static_path.is_file() and static_path.stat().st_size >= MAX_STATIC_BYTES:
        print(
            f"ERROR: static site file {rel_posix(static_path)} ({static_path.stat().st_size} B) is >= 25 MiB ({MAX_STATIC_BYTES} B)",
            file=sys.stderr,
        )
        raise SystemExit(1)

native_root = ROOT / "native"
native_rs = sorted(
    (
        p
        for p in native_root.rglob("*.rs")
        if not any(part.startswith("target") for part in p.relative_to(native_root).parts[:-1])
    ),
    key=lambda p: p.relative_to(ROOT).as_posix(),
)
for source in native_rs:
    text = source.read_text(encoding="utf-8")
    assert "\ufffd" not in text, (
        f"Replacement character in {rel_posix(source)}; host source must be valid UTF-8 so every language can live in the served copy"
    )

sources = [
    {"path": f.relative_to(ROOT).as_posix(), "sha256": sha(f)}
    for f in native_rs
]


def tree_fingerprint(entries) -> str:
    return hashlib.sha256(
        "\n".join(f"{e['path']}:{e['sha256']}" for e in entries).encode()
    ).hexdigest()


core = WORKSPACE_ROOT / "qualiaDB/crates/qualia-core-db"
core_sources = [
    {"path": f.relative_to(core).as_posix(), "sha256": sha(f)}
    for f in sorted((core / "src").rglob("*.rs"))
]
core_sources.append({"path": "Cargo.toml", "sha256": sha(core / "Cargo.toml")})
core_head = subprocess.check_output(
    ["git", "-C", str(core), "rev-parse", "HEAD"], text=True
).strip()
core_dirty = subprocess.check_output(
    ["git", "-C", str(core), "status", "--porcelain", "--untracked-files=no", "--", "."],
    text=True,
).splitlines()
core_untracked = subprocess.check_output(
    [
        "git",
        "-C",
        str(core),
        "ls-files",
        "--others",
        "--exclude-standard",
        "--",
        "src",
        "Cargo.toml",
    ],
    text=True,
).splitlines()

metadata = json.loads(
    subprocess.check_output(
        [
            "cargo",
            "metadata",
            "--offline",
            "--locked",
            "--format-version",
            "1",
            "--filter-platform",
            "wasm32-unknown-unknown",
        ],
        cwd=ROOT / "native/world-host",
    )
)
raw_resolved = [
    {k: p[k] for k in ["name", "version", "source", "manifest_path"]}
    for p in metadata["packages"]
    if p["name"].startswith("etalon") or p["name"] in ["prism", "prism-types"]
]
expected = os.environ.get(
    "WEBIZEN_ETALON_REV", "f447757b933c9195d2c746b03aa63672f8a0c433"
).strip()
etalon_root = WORKSPACE_ROOT / "etalon"
etalon_head = subprocess.check_output(
    ["git", "-C", str(etalon_root), "rev-parse", "HEAD"], text=True
).strip()
assert etalon_head == expected, f"Local etalon HEAD {etalon_head} must match pinned {expected}"
assert len(raw_resolved) == 24, (
    f"expected 24 wasm etalon/prism providers, got {len(raw_resolved)}"
)


def is_local_etalon(pkg) -> bool:
    rel_mp = rel_posix(pkg["manifest_path"])
    return rel_mp.startswith("etalon/")


git_pinned = all(
    p.get("source") and str(p["source"]).endswith("#" + expected) for p in raw_resolved
)
path_patched = all(
    (not p.get("source")) and is_local_etalon(p) for p in raw_resolved
)
assert git_pinned or path_patched, (
    "Renderer family must resolve to git pin or local sibling mediaprophet/etalon path patches at that pin"
)

render_crate = Path(
    next(p["manifest_path"] for p in raw_resolved if p["name"] == "etalon-render")
).parent
resolved = [
    {
        "name": p["name"],
        "version": p["version"],
        "source": p["source"],
        "manifest_path": rel_posix(p["manifest_path"]),
    }
    for p in raw_resolved
]

if not a.local_preview:
    (HERE / "resolved-etalon-crates.json").write_text(
        json.dumps(resolved, indent=2), encoding="utf-8"
    )

lock_providers = [
    p
    for p in tomllib.loads((ROOT / "native/world-host/Cargo.lock").read_text())[
        "package"
    ]
    if "etalon.git" in p.get("source", "")
]
if a.local_preview:
    source_kind = "local preview path patches"
    revision = etalon_head
elif git_pinned:
    revision = expected
    assert len(lock_providers) == 31 and all(
        p["source"].endswith("#" + expected) for p in lock_providers
    )
    source_kind = "pushed immutable Git revision; no local provider overrides"
else:
    revision = expected
    source_kind = "local sibling path patches of mediaprophet/etalon at git revision " + expected

render_provider = {
    "repository": "https://github.com/mediaprophet/etalon.git",
    "revision": revision,
    "source_kind": source_kind,
    "emf_shader_sha256": sha(render_crate / "src/shaders/emf_volumetric.wgsl"),
    "emf_cpu_reference_sha256": sha(render_crate / "src/emf.rs"),
    "resolved_crates": resolved,
    "resolved_wasm_provider_crates": len(resolved),
    "locked_all_platform_provider_crates": len(lock_providers),
}

chunk_manifest_entries = []
for rel_manifest in (
    "native/crates/world-gis-chunk/Cargo.toml",
    "native/crates/world-gis-chunk/Cargo.lock",
    "native/crates/world-worker-chunk/Cargo.toml",
    "native/crates/world-worker-chunk/Cargo.lock",
):
    mp = ROOT / rel_manifest
    if mp.is_file():
        chunk_manifest_entries.append({"path": rel_manifest, "sha256": sha(mp)})

identity = {
    "@context": {
        "@vocab": "https://ns.civics.au/qualiadb/core#",
        "qdb": "https://ns.civics.au/qualiadb/core#",
        "qfmt": "https://ns.civics.au/qualiadb/formats#",
        "webizen": "https://ns.civics.au/webizen/fiduciary#",
        "etalon": "https://ns.civics.au/etalon/compute#",
        "hro": "https://ns.civics.au/human-rights-odrl#",
        "xsd": "http://www.w3.org/2001/XMLSchema#",
    },
    "@id": "urn:qualia:runtime-identity:webizen-world:v1",
    "@type": ["HypermediaDocument", "webizen:NativeRuntimeIdentity"],
    "schema": "webizen.native-runtime-identity/v1",
    "identity_kind": "served build identity; browser QA must compare served WASM bytes with this digest",
    "key_custody_mode": key_custody_mode,
    "wasm": {
        "url": "/pkg/native-world/webizen_world_bg.wasm",
        "bytes": files_by_name["webizen_world_bg.wasm"]["bytes"],
        "sha256": files_by_name["webizen_world_bg.wasm"]["sha256"],
    },
    "generated_loader_sha256": files_by_name["webizen_world.js"]["sha256"],
    "wasm_chunks": wasm_chunks,
    "host_source_fingerprint": tree_fingerprint(sources),
    "cargo_lock_sha256": sha(ROOT / "native/world-host/Cargo.lock"),
    "chunk_manifests_fingerprint": tree_fingerprint(chunk_manifest_entries),
    "render_provider": render_provider,
    "native_core": {
        "repository": "qualiaDB",
        "revision": core_head,
        "tracked_dirty": core_dirty,
        "untracked_source_files": core_untracked,
        "source_fingerprint": tree_fingerprint(core_sources),
        "source_file_count": len(core_sources),
    },
    "compiler": subprocess.check_output(["rustc", "--version"], text=True).strip(),
}
if a.local_preview:
    identity["identity_kind"] = "local preview build identity"
    identity["qualification"] = "local-preview"
def _to_yaml(v, indent=0) -> str:
    pad = "  " * indent
    if isinstance(v, dict):
        lines = []
        for k, val in v.items():
            ks = str(k)
            if not ks or any(c in ks for c in "@:#- \t\n\"'[]{},&*!|>%@`"):
                ks = json.dumps(ks, ensure_ascii=False)
            if isinstance(val, dict) and val:
                lines.append(f"{pad}{ks}:")
                lines.append(_to_yaml(val, indent + 1))
            elif isinstance(val, list) and val:
                lines.append(f"{pad}{ks}:")
                lines.append(_to_yaml(val, indent + 1))
            else:
                lines.append(f"{pad}{ks}: {_to_yaml(val, 0)}")
        return "\n".join(lines)
    if isinstance(v, list):
        if not v:
            return "[]"
        lines = []
        for item in v:
            if isinstance(item, dict) and item:
                sub = _to_yaml(item, indent + 1).splitlines()
                lines.append(f"{pad}- {sub[0].lstrip()}")
                lines.extend(sub[1:])
            else:
                lines.append(f"{pad}- {_to_yaml(item, 0)}")
        return "\n".join(lines)
    if isinstance(v, bool):
        return "true" if v else "false"
    if v is None:
        return "null"
    if isinstance(v, (int, float)):
        return str(v)
    return json.dumps(str(v), ensure_ascii=False)


def _sign_identity_with_qecp(doc: dict) -> dict:
    payload = json.dumps(doc, ensure_ascii=False)
    host_env = {
        k: v
        for k, v in os.environ.items()
        if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR")
    }
    if os.name == "nt":
        # ML-DSA-87 debug keygen exceeds MSVC's default 1 MiB main-thread stack.
        host_env["RUSTFLAGS"] = "-C link-arg=/STACK:16777216"
    cmd = [
        "cargo",
        "run",
        "--quiet",
        "--manifest-path",
        str(ROOT / "native/world-host/Cargo.toml"),
        "--bin",
        "sign_runtime_identity",
    ]
    if is_ci_or_gate:
        cmd.extend(["--", "--gate"])
    proc = subprocess.run(
        cmd,
        input=payload,
        text=True,
        capture_output=True,
        check=False,
        env=host_env,
    )
    if proc.returncode != 0:
        print(
            f"ERROR: sign_runtime_identity failed (rc={proc.returncode}): {proc.stderr.strip()}",
            file=sys.stderr,
        )
        raise SystemExit(1)
    envelope = json.loads(proc.stdout.strip())
    if (
        not isinstance(envelope, dict)
        or not envelope.get("signature_hex")
        or not envelope.get("public_key_hex")
        or not envelope.get("signature_alg")
    ):
        print("ERROR: sign_runtime_identity returned invalid QECP envelope", file=sys.stderr)
        raise SystemExit(1)
    signed = dict(doc)
    signed["qecp_signature"] = envelope
    cert_path_raw = os.environ.get("WEBIZEN_QECP_DELEGATION_CERT", "").strip()
    if cert_path_raw:
        cert_path = Path(cert_path_raw)
        if not cert_path.is_file():
            print(f"ERROR: WEBIZEN_QECP_DELEGATION_CERT file not found: {cert_path_raw}", file=sys.stderr)
            raise SystemExit(2)
        signed["qecp_delegation_cert"] = json.loads(cert_path.read_text(encoding="utf-8"))
    elif not is_ci_or_gate:
        home = Path(os.environ.get("HOME") or os.environ.get("USERPROFILE") or "")
        local_cert = home / ".cache" / "webizen-keys" / "local-workstation-qecp.cert.json"
        if local_cert.is_file():
            signed["qecp_delegation_cert"] = json.loads(local_cert.read_text(encoding="utf-8"))
    return signed


def _write_wasm_chunk_pins_js(out_dir: Path, signed_identity: dict) -> Path:
    cert = signed_identity.get("qecp_delegation_cert")
    if isinstance(cert, dict) and isinstance(cert.get("root_signature"), dict):
        pk_hex = str(cert["root_signature"].get("public_key_hex", "")).strip().lower()
    else:
        pk_hex = signed_identity["qecp_signature"]["public_key_hex"].strip().lower()
    pk_bytes = bytes.fromhex(pk_hex)
    if len(pk_bytes) <= 32:
        print("ERROR: invalid QECP combined public key length", file=sys.stderr)
        raise SystemExit(1)
    ed_hex = pk_bytes[:32].hex()
    ml_sha = hashlib.sha256(pk_bytes[32:]).hexdigest()
    custody = signed_identity.get("key_custody_mode", "root-delegated-qecp-cert")
    pins_path = out_dir / "wasm-chunk-pins.js"
    pins_path.write_text(
        "// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0\n"
        "// Auto-generated QECP root-delegated trust anchor descriptor emitted by\n"
        "// `tooling/native-host/receipt.py`. Leaf keys rotate via QecpDelegationCert;\n"
        "// no leaf keys are baked into `webizen_world_bg.wasm` via option_env!.\n\n"
        f"export const TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX =\n  '{ed_hex}';\n"
        f"export const TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256 =\n  '{ml_sha}';\n"
        f"export const KEY_CUSTODY_MODE = '{custody}';\n",
        encoding="utf-8",
    )
    return pins_path


identity = _sign_identity_with_qecp(identity)
pins_js_path = _write_wasm_chunk_pins_js(a.output, identity)

stale_json = a.output / "runtime-identity.json"
if stale_json.exists():
    stale_json.unlink()
if a.local_preview:
    (a.output / "runtime-identity.local-preview.yaml").write_text(
        "%YAML 1.2\n---\n" + _to_yaml(identity) + "\n", encoding="utf-8"
    )
    print(
        json.dumps(
            {
                "wasm_bytes": files_by_name["webizen_world_bg.wasm"]["bytes"],
                "wasm_sha256": files_by_name["webizen_world_bg.wasm"]["sha256"],
                "key_custody_mode": key_custody_mode,
                "wasm_chunks": {
                    k: {
                        "raw_bytes": v["raw_bytes"],
                        "brotli_q11_bytes": v["brotli_q11_bytes"],
                        "sha256": v["sha256"],
                    }
                    for k, v in wasm_chunks.items()
                },
                "etalon_revision": revision,
                "qualification": "local-preview",
                "preview_receipt": rel_posix(a.output / "runtime-identity.local-preview.yaml"),
                "qecp_signed": True,
            }
        )
    )
    raise SystemExit(0)

(a.output / "runtime-identity.q42.yaml").write_text(
    "%YAML 1.2\n---\n" + _to_yaml(identity) + "\n", encoding="utf-8"
)

result = {
    "schema": "webizen.native-world-build/v1",
    "compiler": subprocess.check_output(["rustc", "--version"], text=True).strip(),
    "binding_generator": subprocess.check_output(
        [str(a.bindgen), "--version"], text=True
    ).strip(),
    "binding_generator_sha256": sha(a.bindgen),
    "source_files": sources,
    "cargo_lock_sha256": sha(ROOT / "native/world-host/Cargo.lock"),
    "key_custody_mode": key_custody_mode,
    "native_renderer": "QualiaPortal / PortalGpu / Etalon",
    "controller": "Rust/WASM",
    "vibe_runtime": "PoetSnapshot::eval_fn",
    "q42_reader": "WasmSliceQ42Reader",
    "authored_javascript_world_logic": False,
    "outputs": files,
    "wasm_chunks": wasm_chunks,
    "pins_js": rel_posix(pins_js_path),
    "runtime_visual_acceptance": "pending browser QA",
    "runtime_identity": identity,
}
bundle_key = hashlib.sha256(
    json.dumps(identity, sort_keys=True).encode()
).hexdigest()
bundle_rel = None
if os.environ.get("WEBIZEN_ARCHIVE_QUALIFIED") == "1":
    qualified = a.output / "qualified"
    qualified.mkdir(parents=True, exist_ok=True)
    bundle = qualified / bundle_key
    if not bundle.exists():
        with tempfile.TemporaryDirectory(prefix=".preparing-", dir=qualified) as scratch:
            prepared = Path(scratch)
            bundle_files = list(files_by_name.keys()) + ["runtime-identity.q42.yaml", "wasm-chunk-pins.js"]
            for name in bundle_files:
                dst = prepared / name
                dst.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(a.output / name, dst)
            for name, rec in files_by_name.items():
                assert sha(prepared / name) == rec["sha256"], f"Bundle checksum mismatch for {name}"
            os.rename(prepared, bundle)

    bundle_rel = rel_posix(bundle)
    result["qualified_bundle"] = {
        "path": bundle_rel,
        "identity_sha256": bundle_key,
        "publication": "complete directory renamed into place after checksum verification",
    }
else:
    result["qualified_bundle"] = None
(HERE / "build-receipt.json").write_text(
    json.dumps(result, indent=2), encoding="utf-8"
)
print(
    json.dumps(
        {
            "wasm_bytes": files_by_name["webizen_world_bg.wasm"]["bytes"],
            "wasm_sha256": files_by_name["webizen_world_bg.wasm"]["sha256"],
            "generated_loader": files_by_name["webizen_world.js"]["path"],
            "key_custody_mode": key_custody_mode,
            "wasm_chunks": {
                k: {
                    "raw_bytes": v["raw_bytes"],
                    "brotli_q11_bytes": v["brotli_q11_bytes"],
                    "sha256": v["sha256"],
                }
                for k, v in wasm_chunks.items()
            },
            "qualified_bundle": bundle_rel,
            "qecp_signed": True,
        }
    )
)
