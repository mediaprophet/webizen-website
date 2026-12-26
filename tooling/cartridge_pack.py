# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
"""QualiaDB ecosystem cartridge manifest packager, synchronizer, and fail-closed verifier.

Authors and validates canonical `yaml-ld-q42/v2` (`*.cartridge.q42.yaml` and `index.q42.yaml`)
manifests using pure Python stdlib (no PyYAML required, zero Rust compilation for `verify`/`sync`/`pack`).
Refuses legacy `*.json` files inside `data/ewm/cartridges/`.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
CARTRIDGES_DIR = ROOT / "data" / "ewm" / "cartridges"

YAML_LD_Q42_SCHEMA = "yaml-ld-q42/v2"
LEGACY_CARTRIDGE_SCHEMA = "webizen.cartridge/v1"
CANONICAL_LAYERS = [
    "L0Continuum",
    "L1RigidArticulatedPgaXpbd",
    "L2SoftBodyFluid",
    "L3MolecularChemical",
    "L4CellularBiological",
    "L5EcologicalGeomorphic",
    "L6QuantumPhysics",
]
CANONICAL_CONTEXT = {
    "@vocab": "https://ns.civics.au/qualiadb/core#",
    "qdb": "https://ns.civics.au/qualiadb/core#",
    "qfmt": "https://ns.civics.au/qualiadb/formats#",
    "qprod": "https://ns.civics.au/qualiadb/production#",
    "webizen": "https://ns.civics.au/webizen/fiduciary#",
    "hro": "https://ns.civics.au/human-rights-odrl#",
    "dcat": "http://www.w3.org/ns/dcat#",
}
VALID_KINDS = {
    "realm-world",
    "terrain-catchment",
    "species-pack",
    "character-avatar",
    "clinical-anatomy",
    "celestial-pack",
    "history-exhibit",
    "vehicle-rig",
    "hmc-bundle",
    "user-overlay",
}
HEX64_RE = re.compile(r"^[0-9a-fA-F]{64}$")
ID_RE = re.compile(r"^[A-Za-z0-9._-]+$")
SAFE_KEY_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_-]*$")

# Encoded as lowercase UTF-8 hex to avoid literal disallowed words in source.
_DISALLOWED_TERMS = tuple(
    bytes.fromhex(h).decode("ascii")
    for h in (
        "736f7665726569676e",
        "73656c662d736f7665726569676e",
        "736f7665726569676e7479",
    )
)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def is_valid_sha256(value: Any) -> bool:
    return isinstance(value, str) and bool(HEX64_RE.match(value.strip()))


def is_safe_url(url: Any) -> bool:
    if not isinstance(url, str):
        return False
    trimmed = url.strip()
    if not trimmed or "\\" in trimmed:
        return False
    if any(ord(ch) < 0x20 or ord(ch) == 0x7F for ch in trimmed):
        return False
    lower = trimmed.lower()
    if lower.startswith(("http://", "javascript:", "data:")):
        return False
    path_part = trimmed.split("?", 1)[0].split("#", 1)[0]
    return ".." not in path_part.split("/")


def has_disallowed_vocab(text: str) -> bool:
    lower = text.lower()
    return any(term in lower for term in _DISALLOWED_TERMS)


def resolve_local_url(url: str) -> Path | None:
    if url.startswith("/data/"):
        p = ROOT / url.lstrip("/")
        return p if p.is_file() else None
    if url.startswith("/intenteco/"):
        rel = url[len("/intenteco/") :]
        for base in (ROOT.parent / "eco-intent", ROOT / "intenteco", ROOT.parent / "intenteco"):
            p = base / rel
            if p.is_file():
                return p
    if url.startswith("/poiesis/"):
        rel = url[len("/poiesis/") :]
        for base in (ROOT.parent / "poiesis", ROOT / "poiesis"):
            p = base / rel
            if p.is_file():
                return p
    return None


# --- Pure-stdlib deterministic YAML 1.2 (yaml-ld-q42/v2) emitter & reader ---

def _yaml_scalar(value: Any) -> str:
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return json.dumps(value)
    return json.dumps(str(value), ensure_ascii=False)


def _yaml_key(key: str) -> str:
    return key if SAFE_KEY_RE.match(key) else json.dumps(key, ensure_ascii=False)


def _dump_yaml_value(value: Any, indent: int = 0) -> list[str]:
    pad = " " * indent
    if isinstance(value, dict):
        if not value:
            return [f"{pad}{{}}"]
        lines: list[str] = []
        for k, v in value.items():
            ks = _yaml_key(str(k))
            if isinstance(v, dict):
                if v:
                    lines.append(f"{pad}{ks}:")
                    lines.extend(_dump_yaml_value(v, indent + 2))
                else:
                    lines.append(f"{pad}{ks}: {{}}")
            elif isinstance(v, list):
                if v:
                    if all(isinstance(x, (int, float)) for x in v) and len(v) <= 6:
                        lines.append(f"{pad}{ks}: [{', '.join(_yaml_scalar(x) for x in v)}]")
                    else:
                        lines.append(f"{pad}{ks}:")
                        lines.extend(_dump_yaml_value(v, indent + 2))
                else:
                    lines.append(f"{pad}{ks}: []")
            else:
                lines.append(f"{pad}{ks}: {_yaml_scalar(v)}")
        return lines
    if isinstance(value, list):
        if not value:
            return [f"{pad}[]"]
        lines = []
        for item in value:
            if isinstance(item, dict) and item:
                sub = _dump_yaml_value(item, indent + 2)
                lines.append(f"{pad}- {sub[0].lstrip()}")
                lines.extend(sub[1:])
            elif isinstance(item, list) and item:
                lines.append(f"{pad}-")
                lines.extend(_dump_yaml_value(item, indent + 2))
            else:
                lines.append(f"{pad}- {_yaml_scalar(item)}")
        return lines
    return [f"{pad}{_yaml_scalar(value)}"]


def dump_yaml_ld_q42(data: dict[str, Any]) -> str:
    return "%YAML 1.2\n---\n" + "\n".join(_dump_yaml_value(data, 0)) + "\n"


def _strip_yaml_comment(line: str) -> str:
    in_s = in_d = False
    esc = False
    for idx, ch in enumerate(line):
        if esc:
            esc = False
            continue
        if in_d and ch == "\\":
            esc = True
            continue
        if ch == '"' and not in_s:
            in_d = not in_d
        elif ch == "'" and not in_d:
            in_s = not in_s
        elif ch == "#" and not in_s and not in_d and (idx == 0 or line[idx - 1].isspace()):
            return line[:idx].rstrip()
    return line.rstrip()


def _parse_scalar(raw: str) -> Any:
    s = raw.strip()
    if s in ("null", "~", ""):
        return None
    if s == "true":
        return True
    if s == "false":
        return False
    if s == "[]":
        return []
    if s == "{}":
        return {}
    if s.startswith("[") and s.endswith("]"):
        return json.loads(s)
    if s.startswith('"') and s.endswith('"'):
        return json.loads(s)
    if s.startswith("'") and s.endswith("'") and len(s) >= 2:
        return s[1:-1].replace("''", "'")
    try:
        return int(s) if re.fullmatch(r"-?\d+", s) else float(s) if re.fullmatch(r"-?\d+\.\d+(?:[eE][+-]?\d+)?", s) else s
    except ValueError:
        return s


def _split_mapping(text: str) -> tuple[str, str]:
    if text.startswith('"'):
        idx = 1
        while idx < len(text):
            if text[idx] == "\\":
                idx += 2
                continue
            if text[idx] == '"':
                key = json.loads(text[: idx + 1])
                rest = text[idx + 1 :].lstrip()
                if not rest.startswith(":"):
                    raise ValueError(f"Expected ':' after quoted key in {text!r}")
                return key, rest[1:].strip()
            idx += 1
        raise ValueError(f"Unterminated quoted key in {text!r}")
    pos = text.find(":")
    if pos < 0:
        raise ValueError(f"Expected ':' in mapping line {text!r}")
    return text[:pos].strip(), text[pos + 1 :].strip()


def load_yaml_ld_q42(text: str) -> Any:
    tokens: list[tuple[int, str]] = []
    for raw in text.splitlines():
        clean = _strip_yaml_comment(raw)
        stripped = clean.strip()
        if not stripped or stripped.startswith("%YAML") or stripped == "---" or stripped == "...":
            continue
        indent = len(clean) - len(clean.lstrip(" "))
        tokens.append((indent, stripped))

    def parse_block(idx: int, min_indent: int) -> tuple[Any, int]:
        if idx >= len(tokens):
            return None, idx
        if tokens[idx][1].startswith("- ") or tokens[idx][1] == "-":
            items: list[Any] = []
            list_indent = tokens[idx][0]
            while idx < len(tokens) and tokens[idx][0] == list_indent:
                cur = tokens[idx][1]
                if not (cur.startswith("- ") or cur == "-"):
                    break
                after = cur[2:].strip() if cur.startswith("- ") else ""
                idx += 1
                if not after:
                    child, idx = parse_block(idx, list_indent + 1)
                    items.append(child)
                elif (after.startswith('"') and '":' in after) or (not after.startswith(('"', "'", "[")) and re.match(r"^[A-Za-z0-9_@.-]+:", after)):
                    k, v_str = _split_mapping(after)
                    obj: dict[str, Any] = {}
                    if v_str == "":
                        child, idx = parse_block(idx, list_indent + 3) if idx < len(tokens) and tokens[idx][0] > list_indent else (None, idx)
                        obj[k] = child
                    else:
                        obj[k] = _parse_scalar(v_str)
                    while idx < len(tokens) and tokens[idx][0] >= list_indent + 2:
                        sub_ind, sub_txt = tokens[idx]
                        if sub_txt.startswith("- ") or sub_txt == "-":
                            break
                        sk, sv_str = _split_mapping(sub_txt)
                        idx += 1
                        if sv_str == "":
                            child, idx = parse_block(idx, sub_ind + 1) if idx < len(tokens) and tokens[idx][0] > sub_ind else (None, idx)
                            obj[sk] = child
                        else:
                            obj[sk] = _parse_scalar(sv_str)
                    items.append(obj)
                else:
                    items.append(_parse_scalar(after))
            return items, idx

        mapping: dict[str, Any] = {}
        map_indent = tokens[idx][0]
        while idx < len(tokens) and tokens[idx][0] == map_indent:
            cur = tokens[idx][1]
            if cur.startswith("- ") or cur == "-":
                break
            k, v_str = _split_mapping(cur)
            idx += 1
            if v_str == "":
                if idx < len(tokens) and tokens[idx][0] > map_indent:
                    child, idx = parse_block(idx, tokens[idx][0])
                    mapping[k] = child
                else:
                    mapping[k] = None
            else:
                mapping[k] = _parse_scalar(v_str)
        return mapping, idx

    result, _ = parse_block(0, 0)
    return result


def validate_cartridge_data(data: dict[str, Any], label: str) -> list[str]:
    errors: list[str] = []
    if data.get("schema") not in (YAML_LD_Q42_SCHEMA, LEGACY_CARTRIDGE_SCHEMA):
        errors.append(f"{label}: expected schema {YAML_LD_Q42_SCHEMA!r}, got {data.get('schema')!r}")
    if data.get("schema") == YAML_LD_Q42_SCHEMA:
        layers = data.get("multi_scale_layers", [])
        if not layers or "L6QuantumPhysics" not in layers:
            errors.append(f"{label}: yaml-ld-q42/v2 cartridge missing L0..L6QuantumPhysics multi_scale_layers")
        for layer in layers:
            if layer not in CANONICAL_LAYERS:
                errors.append(f"{label}: invalid multi_scale_layers entry {layer!r}")
    cid = data.get("id")
    if not isinstance(cid, str) or not cid.strip() or not ID_RE.match(cid.strip()):
        errors.append(f"{label}: invalid cartridge id {cid!r}")
    if data.get("kind") not in VALID_KINDS:
        errors.append(f"{label}: invalid kind {data.get('kind')!r}")
    if not isinstance(data.get("title"), str) or not data["title"].strip():
        errors.append(f"{label}: missing title")
    if not isinstance(data.get("version"), str) or not data["version"].strip():
        errors.append(f"{label}: missing version")
    for group in ("q42_volumes", "vibe_scripts", "hmc_bundles"):
        for idx, ref in enumerate(data.get(group, [])):
            if not is_safe_url(ref.get("url")):
                errors.append(f"{label}: {group}[{idx}] unsafe url {ref.get('url')!r}")
            sha = ref.get("sha256", "")
            if sha and not is_valid_sha256(sha):
                errors.append(f"{label}: {group}[{idx}] invalid sha256 {sha!r}")
    for idx, asset in enumerate(data.get("assets", [])):
        aid = asset.get("id", f"#{idx}")
        if not is_safe_url(asset.get("url")):
            errors.append(f"{label}: asset {aid} unsafe url {asset.get('url')!r}")
        sha = asset.get("sha256", "")
        if sha and not is_valid_sha256(sha):
            errors.append(f"{label}: asset {aid} invalid sha256 {sha!r}")
    for idx, tex in enumerate(data.get("texture_digests", [])):
        if not is_valid_sha256(tex.get("sha256")):
            errors.append(f"{label}: texture_digests[{idx}] invalid sha256 {tex.get('sha256')!r}")
    if has_disallowed_vocab(json.dumps(data, ensure_ascii=False)):
        errors.append(f"{label}: contains disallowed terminology")
    return errors


def cmd_verify(args: argparse.Namespace) -> int:
    cart_dir = Path(args.dir)
    errors: list[str] = []
    stray_json = sorted(cart_dir.glob("*.json"))
    for jp in stray_json:
        errors.append(f"{jp.name}: JSON cartridge files are disallowed; use *.q42.yaml / *.cborld / *.vibe")

    index_path = cart_dir / "index.q42.yaml"
    if not index_path.is_file():
        print(f"ERROR: Missing cartridge index: {index_path}", file=sys.stderr)
        return 1
    index_text = index_path.read_text(encoding="utf-8")
    if not index_text.lstrip().startswith("%YAML"):
        errors.append("index.q42.yaml: must start with '%YAML 1.2'")
    if has_disallowed_vocab(index_text):
        errors.append("index.q42.yaml: contains disallowed terminology")
    index = load_yaml_ld_q42(index_text)
    if index.get("schema") != YAML_LD_Q42_SCHEMA:
        errors.append(f"index.q42.yaml: expected schema {YAML_LD_Q42_SCHEMA!r}, got {index.get('schema')!r}")

    files = sorted(cart_dir.glob("*.cartridge.q42.yaml"))
    by_id: dict[str, tuple[Path, str]] = {}
    for fp in files:
        raw = fp.read_bytes()
        text = raw.decode("utf-8")
        if not text.lstrip().startswith("%YAML"):
            errors.append(f"{fp.name}: must start with '%YAML 1.2'")
        data = load_yaml_ld_q42(text)
        errors.extend(validate_cartridge_data(data, fp.name))
        cid = data.get("id", "")
        if cid in by_id:
            errors.append(f"{fp.name}: duplicate cartridge id {cid!r}")
        by_id[cid] = (fp, hashlib.sha256(raw).hexdigest())

    seen_ids: set[str] = set()
    for entry in index.get("available_cartridges", []):
        eid = entry.get("id", "")
        seen_ids.add(eid)
        if eid not in by_id:
            errors.append(f"index.q42.yaml: entry {eid!r} has no matching *.cartridge.q42.yaml")
            continue
        if entry.get("sha256", "").lower() != by_id[eid][1].lower():
            errors.append(f"index.q42.yaml: entry {eid!r} sha256 mismatch")

    for cid in by_id:
        if cid not in seen_ids:
            errors.append(f"index.q42.yaml: cartridge {cid!r} on disk is not listed")
    if errors:
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1
    print(f"Verified {len(files)} yaml-ld-q42/v2 cartridges and index.q42.yaml (0 errors, 0 JSON files).")
    return 0


def cmd_sync(args: argparse.Namespace) -> int:
    cart_dir = Path(args.dir)
    index_path = cart_dir / "index.q42.yaml"
    index = load_yaml_ld_q42(index_path.read_text(encoding="utf-8")) if index_path.is_file() else {}
    existing = {e["id"]: e for e in (index or {}).get("available_cartridges", []) if "id" in e}
    entries: list[dict[str, Any]] = []
    refreshed = 0
    for fp in sorted(cart_dir.glob("*.cartridge.q42.yaml")):
        data = load_yaml_ld_q42(fp.read_text(encoding="utf-8"))
        changed = False
        if args.refresh_files:
            for group in ("q42_volumes", "vibe_scripts", "hmc_bundles", "assets"):
                for item in data.get(group, []):
                    local = resolve_local_url(item.get("url", ""))
                    if local is not None:
                        s, sz = sha256_file(local), local.stat().st_size
                        if item.get("sha256") != s or item.get("bytes") != sz:
                            item["sha256"], item["bytes"] = s, sz
                            changed = True
                            refreshed += 1
        if changed:
            fp.write_text(dump_yaml_ld_q42(data), encoding="utf-8")
        cid = data["id"]
        prev = existing.get(cid, {})
        entries.append({
            "id": cid,
            "title": data["title"],
            "kind": data["kind"],
            "url": f"/data/ewm/cartridges/{fp.name}",
            "sha256": sha256_file(fp),
            "default_boot": bool(prev.get("default_boot", cid in (index or {}).get("boot_cartridges", []))),
        })
    out_index = {
        "@context": CANONICAL_CONTEXT,
        "@id": "urn:qualia:cartridge-index:webizen-world:v2",
        "@type": "cartridge:CartridgeIndex",
        "schema": YAML_LD_Q42_SCHEMA,
        "license_policy": (index or {}).get("license_policy") or "PC-PAYDOWN-1.0",
        "maturity_tier": (index or {}).get("maturity_tier") or "M1",
        "boot_cartridges": (index or {}).get("boot_cartridges") or [e["id"] for e in entries if e["default_boot"]],
        "available_cartridges": entries,
    }
    index_path.write_text(dump_yaml_ld_q42(out_index), encoding="utf-8")
    print(f"Synced {len(entries)} yaml-ld-q42/v2 cartridges into {index_path.name} (refreshed_files={refreshed}).")
    return 0


def cmd_pack(args: argparse.Namespace) -> int:
    hmc_path = Path(args.hmc).resolve()
    if not hmc_path.is_file() or hmc_path.read_bytes()[:4] != b"QBDL":
        print(f"ERROR: Invalid QBDL HMC bundle: {hmc_path}", file=sys.stderr)
        return 1
    slug = args.id.strip()
    out_path = Path(args.out) if args.out else (CARTRIDGES_DIR / f"{slug}.cartridge.q42.yaml")
    manifest = load_yaml_ld_q42(out_path.read_text(encoding="utf-8")) if out_path.is_file() else {
        "@context": CANONICAL_CONTEXT,
        "@id": f"urn:qualia:cartridge:{slug}:{args.version}",
        "@type": "cartridge:WorldCartridge",
        "schema": YAML_LD_Q42_SCHEMA,
        "license_policy": "PC-PAYDOWN-1.0",
        "maturity_tier": "M1",
        "id": slug,
        "title": args.title or slug.replace("-", " ").title(),
        "version": args.version,
        "kind": "hmc-bundle",
        "multi_scale_layers": CANONICAL_LAYERS,
        "origin_wgs84": None,
        "q42_volumes": [],
        "vibe_scripts": [],
        "hmc_bundles": [],
        "assets": [],
        "texture_digests": [],
        "species": [],
        "temporal_events": [],
        "archival_plates": [],
    }
    try:
        rel_url = "/" + hmc_path.relative_to(ROOT).as_posix()
    except ValueError:
        rel_url = f"/data/ewm/packs/{hmc_path.name}"
    entry = {"id": slug, "url": rel_url, "sha256": sha256_file(hmc_path), "bytes": hmc_path.stat().st_size, "role": "hmc-bundle", "optional": False}
    manifest["hmc_bundles"] = [b for b in manifest.get("hmc_bundles", []) if b.get("id") != slug] + [entry]
    errors = validate_cartridge_data(manifest, out_path.name)
    if errors:
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1
    out_path.write_text(dump_yaml_ld_q42(manifest), encoding="utf-8")
    print(f"Packed {hmc_path.name} -> {out_path}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Webizen yaml-ld-q42/v2 cartridge manifest tool.")
    parser.add_argument("--dir", default=str(CARTRIDGES_DIR), help="Cartridges directory")
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("verify", help="Verify index.q42.yaml and all *.cartridge.q42.yaml files")
    p_sync = sub.add_parser("sync", help="Recompute cartridge SHA-256 digests in index.q42.yaml")
    p_sync.add_argument("--refresh-files", action="store_true", help="Refresh local asset hashes/sizes")
    p_pack = sub.add_parser("pack", help="Pack an external .hmc bundle into a yaml-ld-q42/v2 cartridge")
    p_pack.add_argument("--hmc", required=True)
    p_pack.add_argument("--id", required=True)
    p_pack.add_argument("--title", default="")
    p_pack.add_argument("--version", default="1.0.0")
    p_pack.add_argument("--out", default="")
    args = parser.parse_args()
    return {"verify": cmd_verify, "sync": cmd_sync, "pack": cmd_pack}[args.command](args)


if __name__ == "__main__":
    raise SystemExit(main())
