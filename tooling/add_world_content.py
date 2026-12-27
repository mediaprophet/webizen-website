#!/usr/bin/env python3
"""Zero-Rust-rebuild "Grow the World" CLI for Webizen Open-World.

Add or validate:
  - Semantic World Packs (`sync-packs`, `add-pack`)
  - Multi-rig Vehicle & Camper Descriptors (`add-vehicle`)
  - Consent-gated Geospatial Layers (`add-layer`)
  - Holographic .10d / .hmc Asset Pointers (`add-asset`)
  - 1 km x 1 km Terrain & Road Region Tiles (`add-region`)
  - End-to-end Schema, SHA-256, Seam, Q42 & Cloudflare 25 MiB Integrity (`check-all`)

Copyright (c) 2026 Timothy Charles Holborn
License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
"""

from __future__ import annotations

import argparse
import os
import hashlib
import json
import math
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
ECO_INTENT_ROOT = ROOT.parent / "eco-intent"
POIESIS_ROOT = ROOT.parent / "poiesis"
DATA_EWM = ROOT / "data" / "ewm"
SCHEMAS_DIR = ROOT / "schemas" / "open-world"
PACKS_DIR = DATA_EWM / "packs"
PACKS_INDEX_JSON = DATA_EWM / "packs-index.json"
VEHICLES_DIR = DATA_EWM / "vehicles"
VEHICLES_INDEX_JSON = VEHICLES_DIR / "vehicles-index.json"
GEOSPATIAL_LAYERS_JSON = DATA_EWM / "geospatial-layers.json"
WORLD_TILES_JSON = DATA_EWM / "world-tiles.json"
BUILD_WORLD_TILES_PY = ROOT / "tooling" / "build_world_tiles.py"
VALIDATE_SCHEMAS_PY = ROOT / "tooling" / "validate_open_world_schemas.py"
Q42_HELPER = Path(os.environ.get("Q42_WEB_HELPER") or (ROOT / "adapters" / "qualiadb" / "q42_web.exe"))

CLOUDFLARE_LIMIT_BYTES = 25 * 1024 * 1024  # 26,214,400 bytes hard Cloudflare Pages ceiling
SCHEMA_ARTIFACT_MAX_BYTES = 25165824       # 24 MiB ceiling pinned in JSON schemas
TILE_MAX_BYTES = 4 * 1024 * 1024           # 4 MiB per terrain/road/scenery chunk
MONOLITH_WARN_BYTES = 8 * 1024 * 1024      # 8 MiB anti-monolith threshold for eco-intent/poiesis
SEAM_TOLERANCE_M = 0.05

FORBIDDEN_VOCAB_RE = re.compile(("sov" + "ereign"), re.I)
SHA256_RE = re.compile(r"^[a-f0-9]{64}$")
ID_SLUG_RE = re.compile(r"^[a-z0-9][a-z0-9-]{1,63}$")

SCHEMA_FILES = {
    "world-tile-index": SCHEMAS_DIR / "world-tile-index.schema.json",
    "geospatial-layer": SCHEMAS_DIR / "geospatial-layer.schema.json",
    "world-pack": SCHEMAS_DIR / "world-pack.schema.json",
    "life-chapter-role": SCHEMAS_DIR / "life-chapter-role.schema.json",
    "vehicle-descriptor": SCHEMAS_DIR / "vehicle-descriptor.schema.json",
}


# ---------------------------------------------------------------------------
# Helpers: Hashing, IO, Vocabulary, JSON Schema Draft 2020-12 Validation
# ---------------------------------------------------------------------------

def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> tuple[str, int]:
    h = hashlib.sha256()
    size = 0
    with path.open("rb") as fh:
        while True:
            chunk = fh.read(1024 * 1024)
            if not chunk:
                break
            h.update(chunk)
            size += len(chunk)
    return h.hexdigest(), size


def load_json(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def repo_rel(path: Path) -> str:
    return str(path.resolve().relative_to(ROOT.resolve())).replace("\\", "/")


def repo_url(path: Path) -> str:
    resolved = path.resolve()
    for sibling_root, url_prefix in ((ECO_INTENT_ROOT, "/intenteco"), (POIESIS_ROOT, "/poiesis")):
        if sibling_root.is_dir():
            try:
                rel = str(resolved.relative_to(sibling_root.resolve())).replace("\\", "/")
                return f"{url_prefix}/{rel}"
            except ValueError:
                pass
    return "/" + repo_rel(path)


def resolve_served_url(url: str) -> Path:
    clean = url.split("#", 1)[0].split("?", 1)[0]
    if clean.startswith("/intenteco/"):
        return ECO_INTENT_ROOT / clean[len("/intenteco/") :]
    if clean.startswith("/poiesis/"):
        return POIESIS_ROOT / clean[len("/poiesis/") :]
    return ROOT / clean.lstrip("/")


def check_no_forbidden_vocab(text: str, label: str) -> list[str]:
    if FORBIDDEN_VOCAB_RE.search(text):
        return [f"{label}: forbidden vocabulary found (use human-rights agreement vocabulary)"]
    return []


def _resolve_ref(ref: str, root_schema: dict[str, Any]) -> dict[str, Any]:
    if not ref.startswith("#/"):
        raise ValueError(f"Unsupported external $ref: {ref}")
    node: Any = root_schema
    for part in ref[2:].split("/"):
        node = node[part]
    return node


def _is_json_type(val: Any, expected: str) -> bool:
    if expected == "object":
        return isinstance(val, dict)
    if expected == "array":
        return isinstance(val, list)
    if expected == "string":
        return isinstance(val, str)
    if expected == "boolean":
        return isinstance(val, bool)
    if expected == "null":
        return val is None
    if expected == "integer":
        return isinstance(val, int) and not isinstance(val, bool)
    if expected == "number":
        return isinstance(val, (int, float)) and not isinstance(val, bool) and math.isfinite(float(val))
    return True


def _validate_node(
    val: Any,
    schema: dict[str, Any],
    root_schema: dict[str, Any],
    path: str,
    errors: list[str],
) -> None:
    if "$ref" in schema:
        target = _resolve_ref(schema["$ref"], root_schema)
        _validate_node(val, target, root_schema, path, errors)
        return

    if "const" in schema and val != schema["const"]:
        errors.append(f"{path}: expected const {schema['const']!r}, got {val!r}")
        return

    if "enum" in schema and val not in schema["enum"]:
        errors.append(f"{path}: {val!r} not in enum {schema['enum']!r}")
        return

    if "type" in schema:
        allowed = schema["type"] if isinstance(schema["type"], list) else [schema["type"]]
        if not any(_is_json_type(val, t) for t in allowed):
            errors.append(f"{path}: expected type {allowed!r}, got {type(val).__name__}")
            return

    if isinstance(val, str):
        if "minLength" in schema and len(val) < schema["minLength"]:
            errors.append(f"{path}: string shorter than minLength {schema['minLength']}")
        if "pattern" in schema and not re.search(schema["pattern"], val):
            errors.append(f"{path}: string {val!r} fails pattern {schema['pattern']!r}")

    if isinstance(val, (int, float)) and not isinstance(val, bool):
        if "minimum" in schema and val < schema["minimum"]:
            errors.append(f"{path}: {val} < minimum {schema['minimum']}")
        if "maximum" in schema and val > schema["maximum"]:
            errors.append(f"{path}: {val} > maximum {schema['maximum']}")

    if isinstance(val, list):
        if "minItems" in schema and len(val) < schema["minItems"]:
            errors.append(f"{path}: array length {len(val)} < minItems {schema['minItems']}")
        if "maxItems" in schema and len(val) > schema["maxItems"]:
            errors.append(f"{path}: array length {len(val)} > maxItems {schema['maxItems']}")
        if "items" in schema and isinstance(schema["items"], dict):
            for idx, item in enumerate(val):
                _validate_node(item, schema["items"], root_schema, f"{path}[{idx}]", errors)

    if isinstance(val, dict):
        for req in schema.get("required", []):
            if req not in val:
                errors.append(f"{path}: missing required key {req!r}")
        props = schema.get("properties", {})
        if schema.get("additionalProperties") is False:
            extras = sorted(k for k in val if k not in props)
            if extras:
                errors.append(f"{path}: unexpected additionalProperties {extras!r}")
        for key, prop_schema in props.items():
            if key in val:
                _validate_node(val[key], prop_schema, root_schema, f"{path}.{key}", errors)

    for sub in schema.get("allOf", []):
        if "if" in sub and "then" in sub:
            cond_errors: list[str] = []
            _validate_node(val, sub["if"], root_schema, path, cond_errors)
            if not cond_errors:
                _validate_node(val, sub["then"], root_schema, path, errors)
        else:
            _validate_node(val, sub, root_schema, path, errors)


def validate_against_schema(
    data: Any,
    schema_key: str,
    label: str,
    sub_def: str | None = None,
) -> list[str]:
    schema_path = SCHEMA_FILES[schema_key]
    schema = load_json(schema_path)
    errors: list[str] = []
    target_schema = schema["$defs"][sub_def] if sub_def else schema
    _validate_node(data, target_schema, schema, label, errors)

    if sub_def is None:
        try:
            import jsonschema  # type: ignore

            validator = jsonschema.Draft202012Validator(schema)
            for err in validator.iter_errors(data):
                loc = ".".join(str(p) for p in err.absolute_path) or "<root>"
                msg = f"{label} @ {loc}: {err.message}"
                if msg not in errors:
                    errors.append(msg)
        except ImportError:
            pass

    errors.extend(check_no_forbidden_vocab(json.dumps(data, ensure_ascii=False), label))
    return errors


# ---------------------------------------------------------------------------
# N3 / Turtle Parser + Q42 Compiler Wrapper
# ---------------------------------------------------------------------------

def _tokenize_ttl(text: str) -> list[tuple[str, str]]:
    tokens: list[tuple[str, str]] = []
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch.isspace():
            i += 1
            continue
        if ch == "#":
            nl = text.find("\n", i)
            i = n if nl == -1 else nl + 1
            continue
        if ch == "<":
            end = text.find(">", i + 1)
            if end == -1:
                raise ValueError("Unterminated IRI <...>")
            tokens.append(("IRI", text[i + 1 : end]))
            i = end + 1
            continue
        if text.startswith('"""', i) or text.startswith("'''", i):
            quote = text[i : i + 3]
            i += 3
            buf: list[str] = []
            while i < n and not text.startswith(quote, i):
                if text[i] == "\\" and i + 1 < n:
                    esc = text[i + 1]
                    buf.append({"n": "\n", "r": "\r", "t": "\t"}.get(esc, esc))
                    i += 2
                else:
                    buf.append(text[i])
                    i += 1
            if not text.startswith(quote, i):
                raise ValueError("Unterminated triple-quoted string")
            tokens.append(("STR", "".join(buf)))
            i += 3
            continue
        if ch in ('"', "'"):
            quote = ch
            i += 1
            buf = []
            while i < n and text[i] != quote:
                if text[i] == "\\" and i + 1 < n:
                    esc = text[i + 1]
                    buf.append({"n": "\n", "r": "\r", "t": "\t"}.get(esc, esc))
                    i += 2
                else:
                    buf.append(text[i])
                    i += 1
            if i >= n:
                raise ValueError("Unterminated string literal")
            tokens.append(("STR", "".join(buf)))
            i += 1
            continue
        if text.startswith("^^", i):
            tokens.append(("DTYPE", "^^"))
            i += 2
            continue
        if ch == "@" and i + 1 < n and text[i + 1].isalpha():
            j = i + 1
            while j < n and (text[j].isalnum() or text[j] in "-_"):
                j += 1
            word = text[i:j]
            tokens.append(("DIR" if word.lower() in ("@prefix", "@base") else "LANG", word))
            i = j
            continue
        if ch in ";,[]()":
            tokens.append(("PUNC", ch))
            i += 1
            continue
        if ch == "." and not (i + 1 < n and text[i + 1].isdigit()):
            tokens.append(("PUNC", "."))
            i += 1
            continue
        j = i
        while j < n and not text[j].isspace() and text[j] not in "#;,[]()<>\"'":
            if text[j : j + 2] == "^^":
                break
            if text[j] == "." and not (j + 1 < n and (text[j + 1].isdigit() or text[j + 1].isalnum() or text[j + 1] in "-_")):
                break
            j += 1
        word = text[i:j]
        if word.upper() in ("PREFIX", "BASE") and tokens and tokens[-1][1] == ".":
            tokens.append(("DIR", word.upper()))
        elif word.upper() in ("PREFIX", "BASE") and not tokens:
            tokens.append(("DIR", word.upper()))
        else:
            tokens.append(("WORD", word))
        i = j
    return tokens


def parse_n3_ttl_triples(text: str, base_iri: str = "https://webizen.au/") -> list[list[str]]:
    """Parse standard Turtle / N3 declarative assertions into sorted [s, p, o] triples."""
    tokens = _tokenize_ttl(text)
    prefixes: dict[str, str] = {}
    base = base_iri
    triples: set[tuple[str, str, str]] = set()
    bnode_counter = 0
    idx = 0
    n = len(tokens)

    def resolve_qname(word: str) -> str:
        if word == "a":
            return "http://www.w3.org/1999/02/22-rdf-syntax-ns#type"
        if ":" in word:
            pfx, local = word.split(":", 1)
            if pfx in prefixes:
                return prefixes[pfx] + local
        return word

    def resolve_iri(iri: str) -> str:
        if iri.startswith(("http://", "https://", "urn:", "did:", "qualia://", "sanctuary://")):
            return iri
        return base.rstrip("/") + "/" + iri.lstrip("/")

    def next_bnode() -> str:
        nonlocal bnode_counter
        bnode_counter += 1
        return f"{base.rstrip('#/')}#bnode_{bnode_counter}"

    def parse_term() -> str:
        nonlocal idx
        kind, val = tokens[idx]
        if kind == "IRI":
            idx += 1
            return resolve_iri(val)
        if kind == "STR":
            idx += 1
            if idx < n and tokens[idx][0] == "DTYPE":
                idx += 1
                if idx < n:
                    idx += 1  # consume datatype IRI/QName; Q42 stores lexical value
            elif idx < n and tokens[idx][0] == "LANG":
                idx += 1
            return val
        if kind == "PUNC" and val == "[":
            idx += 1
            bnode = next_bnode()
            if idx < n and tokens[idx] != ("PUNC", "]"):
                parse_predicate_object_list(bnode, stop_punc="]")
            if idx >= n or tokens[idx] != ("PUNC", "]"):
                raise ValueError("Expected ']' closing blank node")
            idx += 1
            return bnode
        if kind == "PUNC" and val == "(":
            idx += 1
            items: list[str] = []
            while idx < n and tokens[idx] != ("PUNC", ")"):
                items.append(parse_term())
            if idx >= n or tokens[idx] != ("PUNC", ")"):
                raise ValueError("Expected ')' closing RDF collection")
            idx += 1
            return json.dumps(items, ensure_ascii=False)
        if kind == "WORD":
            idx += 1
            if val in ("true", "false") or re.fullmatch(r"-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?", val):
                return val
            return resolve_qname(val)
        raise ValueError(f"Unexpected token {(kind, val)!r} at index {idx}")

    def parse_predicate_object_list(subj: str, stop_punc: str = ".") -> None:
        nonlocal idx
        while idx < n:
            if tokens[idx][0] == "PUNC" and tokens[idx][1] in (stop_punc, "]"):
                break
            pred = parse_term()
            while idx < n:
                obj = parse_term()
                triples.add((subj, pred, obj))
                if idx < n and tokens[idx] == ("PUNC", ","):
                    idx += 1
                    continue
                break
            if idx < n and tokens[idx] == ("PUNC", ";"):
                while idx < n and tokens[idx] == ("PUNC", ";"):
                    idx += 1
                continue
            break

    while idx < n:
        kind, val = tokens[idx]
        if kind == "DIR":
            dir_name = val.lstrip("@").lower()
            idx += 1
            if dir_name == "prefix":
                if idx + 1 >= n or tokens[idx][0] != "WORD" or tokens[idx + 1][0] != "IRI":
                    raise ValueError("Malformed @prefix directive")
                pfx = tokens[idx][1].rstrip(":")
                iri = tokens[idx + 1][1]
                prefixes[pfx] = iri
                idx += 2
                if idx < n and tokens[idx] == ("PUNC", "."):
                    idx += 1
            elif dir_name == "base":
                if idx >= n or tokens[idx][0] != "IRI":
                    raise ValueError("Malformed @base directive")
                base = tokens[idx][1]
                idx += 1
                if idx < n and tokens[idx] == ("PUNC", "."):
                    idx += 1
            continue
        subj = parse_term()
        parse_predicate_object_list(subj, stop_punc=".")
        if idx < n and tokens[idx] == ("PUNC", "."):
            idx += 1

    return [list(row) for row in sorted(triples)]


def inspect_q42(q42_path: Path) -> dict[str, Any]:
    if not Q42_HELPER.is_file():
        raise SystemExit(f"Missing Q42 compiler helper: {Q42_HELPER}")
    if q42_path.read_bytes()[:3] != b"Q42":
        raise ValueError(f"{q42_path}: invalid Q42 magic header")
    res = subprocess.run(
        [str(Q42_HELPER), "inspect", str(q42_path)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=90,
    )
    if res.returncode != 0:
        raise ValueError(res.stderr.strip() or res.stdout.strip() or f"q42_web inspect failed on {q42_path}")
    info = json.loads(res.stdout)
    if info.get("version") != 4 or not info.get("verified_blocks"):
        raise ValueError(f"{q42_path}: failed Q42VOL v4 block verification")
    return info


def compile_n3_to_q42(n3_path: Path, q42_out: Path, base_iri: str = "https://webizen.au/") -> dict[str, Any]:
    if not Q42_HELPER.is_file():
        raise SystemExit(f"Missing Q42 compiler helper: {Q42_HELPER}")
    n3_text = n3_path.read_text(encoding="utf-8")
    vocab_errs = check_no_forbidden_vocab(n3_text, str(n3_path))
    if vocab_errs:
        raise ValueError(vocab_errs[0])
    triples = parse_n3_ttl_triples(n3_text, base_iri=base_iri)
    if not triples:
        raise ValueError(f"{n3_path}: parsed 0 triples")

    with tempfile.TemporaryDirectory(prefix="q42-compile-") as tmp:
        tmp_path = Path(tmp)
        triples_json = tmp_path / "triples.json"
        compiled = tmp_path / q42_out.name
        triples_json.write_text(json.dumps(triples, ensure_ascii=False), encoding="utf-8")
        build = subprocess.run(
            [str(Q42_HELPER), "build", str(triples_json), str(compiled)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=90,
        )
        if build.returncode != 0:
            raise ValueError(build.stderr.strip() or build.stdout.strip() or "q42_web build failed")
        info = inspect_q42(compiled)
        if info.get("total_quins") != len(triples):
            raise ValueError(f"Q42 quin count mismatch: {info.get('total_quins')} != {len(triples)}")
        raw = compiled.read_bytes()
        if len(raw) >= CLOUDFLARE_LIMIT_BYTES or len(raw) > SCHEMA_ARTIFACT_MAX_BYTES:
            raise ValueError(f"{q42_out.name} exceeds 24 MiB / 25 MiB cap ({len(raw)} bytes)")
        q42_out.parent.mkdir(parents=True, exist_ok=True)
        q42_out.write_bytes(raw)
        return {
            "quins": len(triples),
            "bytes": len(raw),
            "sha256": sha256_bytes(raw),
        }


# ---------------------------------------------------------------------------
# Pack Validation & Index Sync
# ---------------------------------------------------------------------------

def validate_pack_manifest(pack_json_path: Path, verify_files: bool = True) -> tuple[dict[str, Any], list[str]]:
    errors: list[str] = []
    manifest = load_json(pack_json_path)
    errors.extend(validate_against_schema(manifest, "world-pack", str(pack_json_path)))

    if manifest.get("non_violent") is not True:
        errors.append(f"{pack_json_path}: non_violent must be true")

    artifacts = manifest.get("artifacts", {})
    for key, ref in artifacts.items():
        url = ref.get("url", "")
        local_path = resolve_served_url(url)
        if not verify_files:
            continue
        if not local_path.is_file():
            errors.append(f"{pack_json_path}: missing artifact {key} at {local_path}")
            continue
        digest, size = sha256_file(local_path)
        if size >= CLOUDFLARE_LIMIT_BYTES or size > SCHEMA_ARTIFACT_MAX_BYTES:
            errors.append(f"{local_path}: exceeds Cloudflare / schema size limit ({size} bytes)")
        if "bytes" in ref and ref["bytes"] != size:
            errors.append(f"{pack_json_path}: artifact {key} bytes {size} != {ref['bytes']}")
        if ref.get("sha256") != digest:
            errors.append(f"{pack_json_path}: artifact {key} SHA-256 {digest} != {ref.get('sha256')}")
        if key == "ontology_q42":
            try:
                inspect_q42(local_path)
            except Exception as exc:
                errors.append(f"{pack_json_path}: ontology_q42 inspection failed: {exc}")
        elif local_path.suffix.lower() in (".n3", ".ttl", ".vibe"):
            errors.extend(check_no_forbidden_vocab(local_path.read_text(encoding="utf-8"), str(local_path)))

    return manifest, errors


def build_packs_index_payload() -> tuple[dict[str, Any], list[str]]:
    errors: list[str] = []
    pack_files = sorted(PACKS_DIR.glob("*/pack.json"))
    entries: list[dict[str, Any]] = []
    for pfile in pack_files:
        manifest, errs = validate_pack_manifest(pfile, verify_files=True)
        errors.extend(errs)
        p_sha, p_bytes = sha256_file(pfile)
        q42_ref = manifest.get("artifacts", {}).get("ontology_q42", {})
        entries.append(
            {
                "id": manifest["id"],
                "version": manifest["version"],
                "title": manifest["title"],
                "category": manifest["category"],
                "summary": manifest["summary"],
                "url": repo_url(pfile),
                "sha256": p_sha,
                "bytes": p_bytes,
                "entry_spawn": manifest["entry_spawn"],
                "ontology_q42_url": q42_ref.get("url"),
                "ontology_q42_sha256": q42_ref.get("sha256"),
                "ontology_q42_bytes": q42_ref.get("bytes"),
                "non_violent": True,
                "not_real_world_advice_notice": manifest.get(
                    "not_real_world_advice_notice",
                    "Fictional open-world scenario — not real-world financial, legal, medical, or service-eligibility advice.",
                ),
            }
        )
    entries.sort(key=lambda item: item["id"])
    payload = {
        "schema": "webizen.world-pack-index/v1",
        "version": "1.0.0",
        "packs": entries,
    }
    return payload, errors


def cmd_sync_packs(args: argparse.Namespace) -> int:
    payload, errors = build_packs_index_payload()
    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1
    if not args.dry_run:
        write_json(PACKS_INDEX_JSON, payload)
    print(
        json.dumps(
            {
                "status": "DRY_RUN" if args.dry_run else "SYNCED",
                "packs_index": repo_rel(PACKS_INDEX_JSON),
                "pack_count": len(payload["packs"]),
                "pack_ids": [p["id"] for p in payload["packs"]],
            },
            indent=2,
        )
    )
    return 0


def cmd_add_pack(args: argparse.Namespace) -> int:
    src_dir = Path(args.pack_dir).resolve()
    src_manifest_path = src_dir / "pack.json"
    if not src_manifest_path.is_file():
        print(f"FAIL: Missing pack.json in {src_dir}", file=sys.stderr)
        return 1

    manifest = load_json(src_manifest_path)
    pack_id = manifest.get("id", "")
    if not ID_SLUG_RE.fullmatch(pack_id):
        print(f"FAIL: Invalid pack id {pack_id!r}", file=sys.stderr)
        return 1

    dest_dir = PACKS_DIR / pack_id
    if dest_dir.exists() and dest_dir.resolve() != src_dir and not args.force:
        print(f"FAIL: Pack {pack_id!r} already exists at {dest_dir} (pass --force to replace)", file=sys.stderr)
        return 1

    with tempfile.TemporaryDirectory(prefix=f"pack-{pack_id}-") as tmp:
        stage_dir = Path(tmp) / pack_id
        shutil.copytree(src_dir, stage_dir)

        artifacts = manifest.setdefault("artifacts", {})

        # Locate or compile ontology_q42 from .n3/.ttl if requested or missing
        n3_candidates = list(stage_dir.glob("*.n3")) + list(stage_dir.glob("*.ttl"))
        q42_name = f"{pack_id}.q42"
        q42_stage = stage_dir / q42_name
        if args.compile_n3 or not q42_stage.is_file():
            if not n3_candidates:
                if not q42_stage.is_file():
                    print(f"FAIL: No .q42 or .n3/.ttl source found in {src_dir}", file=sys.stderr)
                    return 1
            else:
                n3_src = stage_dir / f"{pack_id}.n3"
                if not n3_src.is_file():
                    n3_src = n3_candidates[0]
                compile_n3_to_q42(
                    n3_src,
                    q42_stage,
                    base_iri=f"https://webizen.au/packs/{pack_id}/",
                )

        # Pin sha256, bytes, and canonical /data/ewm/packs/<id>/... URLs for present artifacts
        artifact_candidates = [
            ("ontology_n3", [f"{pack_id}.n3", f"{pack_id}.ttl"]),
            ("ontology_q42", [f"{pack_id}.q42"]),
            ("logic_vibe", [f"{pack_id}.vibe"]),
            ("shacl_shapes_n3", [f"{pack_id}.shapes.n3", "shapes.n3", "shapes.ttl"]),
        ]
        for key, names in artifact_candidates:
            existing_url = artifacts.get(key, {}).get("url")
            staged_file: Path | None = None
            if existing_url:
                cand = stage_dir / Path(existing_url).name
                if cand.is_file():
                    staged_file = cand
            if staged_file is None:
                for nm in names:
                    cand = stage_dir / nm
                    if cand.is_file():
                        staged_file = cand
                        break
            if staged_file is not None:
                digest, size = sha256_file(staged_file)
                if size >= CLOUDFLARE_LIMIT_BYTES or size > SCHEMA_ARTIFACT_MAX_BYTES:
                    print(f"FAIL: {staged_file.name} exceeds 24 MiB / 25 MiB cap ({size} bytes)", file=sys.stderr)
                    return 1
                artifacts[key] = {
                    "url": f"/data/ewm/packs/{pack_id}/{staged_file.name}",
                    "sha256": digest,
                    "bytes": size,
                }
                if key == "ontology_q42":
                    inspect_q42(staged_file)

        staged_manifest_path = stage_dir / "pack.json"
        write_json(staged_manifest_path, manifest)

        schema_errs = validate_against_schema(manifest, "world-pack", str(staged_manifest_path))
        if schema_errs:
            for e in schema_errs:
                print(f"FAIL: {e}", file=sys.stderr)
            return 1

        if args.dry_run:
            q42_ref = artifacts.get("ontology_q42", {})
            print(
                json.dumps(
                    {
                        "status": "DRY_RUN",
                        "pack_id": pack_id,
                        "schema_valid": True,
                        "dest_dir": repo_rel(dest_dir),
                        "ontology_q42": q42_ref,
                    },
                    indent=2,
                )
            )
            return 0

        if dest_dir.exists():
            shutil.rmtree(dest_dir)
        shutil.copytree(stage_dir, dest_dir)

    return cmd_sync_packs(argparse.Namespace(dry_run=False))


# ---------------------------------------------------------------------------
# Vehicles
# ---------------------------------------------------------------------------

def cmd_add_vehicle(args: argparse.Namespace) -> int:
    src = Path(args.file).resolve()
    if not src.is_file():
        print(f"FAIL: Vehicle file not found: {src}", file=sys.stderr)
        return 1
    data = load_json(src)
    errors = validate_against_schema(data, "vehicle-descriptor", str(src))

    for part_key in ("tow_vehicle", "trailer"):
        part = data.get(part_key)
        if isinstance(part, dict) and part.get("asset_10d_url"):
            asset_path = resolve_served_url(part["asset_10d_url"])
            if not asset_path.is_file():
                errors.append(f"{src}: missing {part_key}.asset_10d_url at {asset_path}")
            else:
                digest, size = sha256_file(asset_path)
                if size >= CLOUDFLARE_LIMIT_BYTES or size > SCHEMA_ARTIFACT_MAX_BYTES:
                    errors.append(f"{asset_path}: exceeds 24 MiB / 25 MiB cap ({size} bytes)")
                if part.get("asset_sha256") and part["asset_sha256"] != digest:
                    errors.append(f"{src}: {part_key}.asset_sha256 mismatch {digest} != {part['asset_sha256']}")
                part["asset_sha256"] = digest

    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1

    vid = data["id"]
    dest_file = VEHICLES_DIR / f"{vid}.json"
    if dest_file.exists() and dest_file.resolve() != src and not args.force and not args.dry_run:
        print(f"FAIL: Vehicle {vid!r} already exists at {dest_file} (pass --force to update)", file=sys.stderr)
        return 1

    index = load_json(VEHICLES_INDEX_JSON)
    entry = {
        "id": vid,
        "title": data["title"],
        "rig_class": data["rig_class"],
        "url": f"/data/ewm/vehicles/{vid}.json",
    }
    vehicles = [v for v in index.get("vehicles", []) if v.get("id") != vid]
    vehicles.append(entry)
    index["vehicles"] = vehicles
    if args.set_default:
        index["default_rig_id"] = vid

    if args.dry_run:
        print(
            json.dumps(
                {
                    "status": "DRY_RUN",
                    "vehicle_id": vid,
                    "rig_class": data["rig_class"],
                    "dest_file": repo_rel(dest_file),
                    "total_vehicles_after": len(vehicles),
                },
                indent=2,
            )
        )
        return 0

    write_json(dest_file, data)
    write_json(VEHICLES_INDEX_JSON, index)
    print(
        json.dumps(
            {
                "status": "ADDED",
                "vehicle_id": vid,
                "dest_file": repo_rel(dest_file),
                "vehicles_index": repo_rel(VEHICLES_INDEX_JSON),
                "total_vehicles": len(vehicles),
            },
            indent=2,
        )
    )
    return 0


# ---------------------------------------------------------------------------
# Geospatial Layers
# ---------------------------------------------------------------------------

def validate_layer_entry(layer: dict[str, Any], label: str) -> list[str]:
    errors = validate_against_schema(layer, "geospatial-layer", label, sub_def="layer")
    scope = layer.get("scope")
    if scope == "external":
        if layer.get("requires_consent") is not True:
            errors.append(f"{label}: external layer must have requires_consent=true")
        if layer.get("default_enabled") is not False:
            errors.append(f"{label}: external layer must have default_enabled=false")
        for req_field in ("attribution", "licence", "host_disclosure"):
            if not str(layer.get(req_field, "")).strip():
                errors.append(f"{label}: external layer missing {req_field}")
    elif scope == "local":
        ep = str(layer.get("endpoint", ""))
        if ep.startswith("/"):
            local_path = resolve_served_url(ep)
            if not local_path.is_file():
                errors.append(f"{label}: local endpoint missing on disk: {local_path}")
            else:
                size = local_path.stat().st_size
                if size >= CLOUDFLARE_LIMIT_BYTES or size > SCHEMA_ARTIFACT_MAX_BYTES:
                    errors.append(f"{label}: local endpoint exceeds 24 MiB / 25 MiB cap ({size} bytes)")
    return errors


def cmd_add_layer(args: argparse.Namespace) -> int:
    src = Path(args.file).resolve()
    if not src.is_file():
        print(f"FAIL: Layer JSON file not found: {src}", file=sys.stderr)
        return 1
    raw_obj = load_json(src)
    candidate_layers = raw_obj["layers"] if isinstance(raw_obj, dict) and "layers" in raw_obj else [raw_obj]

    registry = load_json(GEOSPATIAL_LAYERS_JSON)
    existing = list(registry.get("layers", []))
    by_id = {item["id"]: i for i, item in enumerate(existing) if "id" in item}

    errors: list[str] = []
    added_ids: list[str] = []
    for layer in candidate_layers:
        lid = layer.get("id", "<unknown>")
        errors.extend(validate_layer_entry(layer, f"{src}#{lid}"))
        if lid in by_id and not args.force:
            errors.append(f"{src}: layer id {lid!r} already exists in geospatial-layers.json (pass --force to replace)")
        elif lid in by_id:
            existing[by_id[lid]] = layer
            added_ids.append(lid)
        else:
            by_id[lid] = len(existing)
            existing.append(layer)
            added_ids.append(lid)

    merged = dict(registry)
    merged["layers"] = existing
    errors.extend(validate_against_schema(merged, "geospatial-layer", str(GEOSPATIAL_LAYERS_JSON)))

    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1

    if args.dry_run:
        print(
            json.dumps(
                {
                    "status": "DRY_RUN",
                    "added_or_updated": added_ids,
                    "total_layers_after": len(existing),
                    "schema_valid": True,
                },
                indent=2,
            )
        )
        return 0

    write_json(GEOSPATIAL_LAYERS_JSON, merged)
    print(
        json.dumps(
            {
                "status": "ADDED",
                "added_or_updated": added_ids,
                "registry": repo_rel(GEOSPATIAL_LAYERS_JSON),
                "total_layers": len(existing),
            },
            indent=2,
        )
    )
    return 0


# ---------------------------------------------------------------------------
# Holographic .10d / .hmc Assets
# ---------------------------------------------------------------------------

def cmd_add_asset(args: argparse.Namespace) -> int:
    src = Path(args.file).resolve()
    if not src.is_file():
        print(f"FAIL: Asset file not found: {src}", file=sys.stderr)
        return 1

    ext = src.suffix.lower()
    if ext not in (".10d", ".hmc"):
        print(f"FAIL: Asset must be .10d or .hmc, got {ext!r}", file=sys.stderr)
        return 1

    header = src.read_bytes()[:4]
    if ext == ".10d" and header != b"10d\x00":
        print(f"FAIL: {src} does not start with valid 10d\\0 magic header (got {header!r})", file=sys.stderr)
        return 1
    if ext == ".hmc" and header != b"QBDL":
        print(f"FAIL: {src} does not start with valid QBDL magic header (got {header!r})", file=sys.stderr)
        return 1

    digest, size = sha256_file(src)
    if size <= 0:
        print(f"FAIL: Asset {src} is empty", file=sys.stderr)
        return 1
    if size >= CLOUDFLARE_LIMIT_BYTES or size > SCHEMA_ARTIFACT_MAX_BYTES:
        print(
            f"FAIL: Anti-monolith / Cloudflare 25 MiB check failed: {src} is {size} bytes (> {SCHEMA_ARTIFACT_MAX_BYTES})",
            file=sys.stderr,
        )
        return 1

    src_str = str(src).lower()
    is_source_monolith = ("eco-intent" in src_str or "poiesis" in src_str or args.from_source_repo)
    if is_source_monolith and size > MONOLITH_WARN_BYTES and not args.allow_large_derivative:
        print(
            f"FAIL: Refusing raw copy from eco-intent/poiesis source > 8 MiB ({size} bytes). "
            "Export split LOD / AREF+IOVR+INST .10d chunks via Synth (`synth_produce_present`) first, "
            "or pass --allow-large-derivative if already a reviewed derivative < 24 MiB.",
            file=sys.stderr,
        )
        return 1
    if size > MONOLITH_WARN_BYTES:
        print(
            f"WARN: {src.name} is {size / (1024 * 1024):.2f} MiB (> 8 MiB); prefer LOD/AREF streaming chunks.",
            file=sys.stderr,
        )

    asset_id = args.id or re.sub(r"[^a-z0-9-]+", "-", src.stem.lower()).strip("-")
    if not ID_SLUG_RE.fullmatch(asset_id):
        print(f"FAIL: Invalid asset id {asset_id!r}; supply --id with [a-z0-9-] slug", file=sys.stderr)
        return 1

    resolved_src = src.resolve()
    sibling_url: str | None = None
    for sibling_root, url_prefix in ((ECO_INTENT_ROOT, "/intenteco"), (POIESIS_ROOT, "/poiesis")):
        if sibling_root.is_dir():
            try:
                rel_sib = str(resolved_src.relative_to(sibling_root.resolve())).replace("\\", "/")
                sibling_url = f"{url_prefix}/{rel_sib}"
                break
            except ValueError:
                pass

    if sibling_url is not None:
        url = args.url or sibling_url
        copy_needed = False
    else:
        try:
            rel = resolved_src.relative_to(ROOT.resolve())
            url = args.url or ("/" + str(rel).replace("\\", "/"))
            copy_needed = False
        except ValueError:
            dest_name = f"{asset_id}-{digest[:12]}{ext}"
            url = args.url or f"/data/ewm/assets/{dest_name}"
            copy_needed = True

    entry = {
        "id": asset_id,
        "title": args.title or asset_id.replace("-", " ").title(),
        "kind": ext.lstrip("."),
        "url": url,
        "sha256": digest,
        "bytes": size,
        "cloudflare_25mib_ok": True,
        "anti_monolith_ok": size <= MONOLITH_WARN_BYTES or bool(args.allow_large_derivative),
    }

    if args.dry_run:
        print(
            json.dumps(
                {
                    "status": "DRY_RUN",
                    "entry": entry,
                    "would_copy_to": repo_rel(ROOT / url.lstrip("/")) if copy_needed else None,
                    "catalog": args.catalog,
                },
                indent=2,
            )
        )
        return 0

    if copy_needed:
        dest = resolve_served_url(url)
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dest)

    if args.catalog:
        cat_path = Path(args.catalog).resolve()
        if cat_path.is_file():
            cat_data = load_json(cat_path)
        else:
            cat_data = {"schema": "webizen.asset-catalog/v1", "assets": []}
        assets_list = [a for a in cat_data.get("assets", []) if a.get("id") != asset_id]
        assets_list.append(entry)
        cat_data["assets"] = assets_list
        write_json(cat_path, cat_data)

    print(json.dumps({"status": "PINNED", "entry": entry, "catalog": args.catalog}, indent=2))
    return 0


# ---------------------------------------------------------------------------
# Regions / 1 km Tiles
# ---------------------------------------------------------------------------

def validate_tile_manifest_data(manifest: dict[str, Any], label: str) -> tuple[list[str], dict[str, Any]]:
    errors = validate_against_schema(manifest, "world-tile-index", label)
    tiles_by_id: dict[str, dict[str, Any]] = {}
    heights_by_id: dict[str, tuple[int, int, tuple[float, ...]]] = {}
    max_tile_bytes = 0

    for tile in manifest.get("tiles", []):
        tid = tile.get("tile_id", "<unknown>")
        tiles_by_id[tid] = tile
        hf = tile.get("heightfield", {})
        hf_path = resolve_served_url(hf.get("url", ""))
        if not hf_path.is_file():
            errors.append(f"{label}: {tid}: missing heightfield {hf_path}")
            continue
        raw = hf_path.read_bytes()
        nbytes = len(raw)
        max_tile_bytes = max(max_tile_bytes, nbytes)
        if nbytes >= TILE_MAX_BYTES:
            errors.append(f"{label}: {tid}: heightfield {nbytes} bytes >= 4 MiB limit")
        if nbytes != hf.get("bytes"):
            errors.append(f"{label}: {tid}: bytes {nbytes} != {hf.get('bytes')}")
        digest = sha256_bytes(raw)
        if digest != hf.get("sha256"):
            errors.append(f"{label}: {tid}: sha256 {digest} != {hf.get('sha256')}")
        if hf.get("encoding") == "f32le":
            nx, nz = int(tile["grid_size"][0]), int(tile["grid_size"][1])
            if nbytes != nx * nz * 4:
                errors.append(f"{label}: {tid}: expected {nx * nz * 4} bytes, got {nbytes}")
            else:
                vals = struct.unpack(f"<{nx * nz}f", raw)
                if any(not math.isfinite(v) for v in vals):
                    errors.append(f"{label}: {tid}: non-finite float32 elevation values")
                else:
                    heights_by_id[tid] = (nx, nz, vals)

        for sc in tile.get("scenery", []):
            sc_path = resolve_served_url(sc.get("url", ""))
            if not sc_path.is_file():
                errors.append(f"{label}: {tid}: missing scenery {sc_path}")
                continue
            sc_digest, sc_size = sha256_file(sc_path)
            if sc_size >= CLOUDFLARE_LIMIT_BYTES or sc_size > SCHEMA_ARTIFACT_MAX_BYTES:
                errors.append(f"{label}: {tid}: scenery {sc.get('id')} exceeds 24 MiB / 25 MiB limit")
            if sc_size != sc.get("bytes"):
                errors.append(f"{label}: {tid}: scenery {sc.get('id')} bytes {sc_size} != {sc.get('bytes')}")
            if sc_digest != sc.get("sha256"):
                errors.append(f"{label}: {tid}: scenery {sc.get('id')} sha256 mismatch")

    seam_checks = 0
    max_seam_delta = 0.0
    for tid, tile in tiles_by_id.items():
        if tid not in heights_by_id:
            continue
        nx, nz, vals = heights_by_id[tid]
        nb = tile.get("neighbors") or {}
        if nb.get("e") and nb["e"] in heights_by_id:
            enx, enz, evals = heights_by_id[nb["e"]]
            if enz == nz:
                for iz in range(nz):
                    max_seam_delta = max(max_seam_delta, abs(vals[iz * nx + (nx - 1)] - evals[iz * enx]))
                seam_checks += 1
        if nb.get("w") and nb["w"] in heights_by_id:
            wnx, wnz, wvals = heights_by_id[nb["w"]]
            if wnz == nz:
                for iz in range(nz):
                    max_seam_delta = max(max_seam_delta, abs(vals[iz * nx] - wvals[iz * wnx + (wnx - 1)]))
                seam_checks += 1
        if nb.get("s") and nb["s"] in heights_by_id:
            snx, _snz, svals = heights_by_id[nb["s"]]
            if snx == nx:
                for ix in range(nx):
                    max_seam_delta = max(max_seam_delta, abs(vals[(nz - 1) * nx + ix] - svals[ix]))
                seam_checks += 1
        if nb.get("n") and nb["n"] in heights_by_id:
            nnx, nnz, nvals = heights_by_id[nb["n"]]
            if nnx == nx:
                for ix in range(nx):
                    max_seam_delta = max(max_seam_delta, abs(vals[ix] - nvals[(nnz - 1) * nnx + ix]))
                seam_checks += 1

    if max_seam_delta >= SEAM_TOLERANCE_M:
        errors.append(f"{label}: seam elevation delta {max_seam_delta:.6f} m >= {SEAM_TOLERANCE_M} m")

    return errors, {
        "tiles_verified": len(tiles_by_id),
        "seam_edges_checked": seam_checks,
        "max_seam_delta_m": round(max_seam_delta, 6),
        "max_tile_bytes": max_tile_bytes,
    }


def cmd_add_region(args: argparse.Namespace) -> int:
    if not args.file:
        cmd = [sys.executable, str(BUILD_WORLD_TILES_PY)]
        if not args.rebuild_cotter:
            cmd.append("--check")
        res = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", timeout=120)
        if res.stdout:
            print(res.stdout.strip())
        if res.stderr:
            print(res.stderr.strip(), file=sys.stderr)
        return res.returncode

    src = Path(args.file).resolve()
    if not src.is_file():
        print(f"FAIL: Region manifest not found: {src}", file=sys.stderr)
        return 1
    candidate = load_json(src)
    errors, stats = validate_tile_manifest_data(candidate, str(src))
    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1

    if args.dry_run:
        print(json.dumps({"status": "DRY_RUN", "region_manifest": str(src), **stats}, indent=2))
        return 0

    current = load_json(WORLD_TILES_JSON)
    existing_tiles = {t["tile_id"]: t for t in current.get("tiles", [])}
    for tile in candidate.get("tiles", []):
        tid = tile["tile_id"]
        if tid in existing_tiles and not args.force:
            print(f"FAIL: Tile {tid!r} already exists in world-tiles.json (pass --force to replace)", file=sys.stderr)
            return 1
        existing_tiles[tid] = tile
    existing_spawns = {s["id"]: s for s in current.get("spawns", [])}
    for sp in candidate.get("spawns", []):
        existing_spawns[sp["id"]] = sp

    merged = dict(current)
    merged["tiles"] = sorted(existing_tiles.values(), key=lambda t: (t["grid"][1], t["grid"][0]))
    merged["spawns"] = list(existing_spawns.values())
    merged_errs, merged_stats = validate_tile_manifest_data(merged, str(WORLD_TILES_JSON))
    if merged_errs:
        for e in merged_errs:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1

    write_json(WORLD_TILES_JSON, merged)
    print(json.dumps({"status": "REGISTERED", "world_tiles": repo_rel(WORLD_TILES_JSON), **merged_stats}, indent=2))
    return 0


# ---------------------------------------------------------------------------
# check-all
# ---------------------------------------------------------------------------

def cmd_check_all(_args: argparse.Namespace) -> int:
    errors: list[str] = []

    # 1. Validate Open-World Draft 2020-12 schemas & bridge events
    schema_res = subprocess.run(
        [sys.executable, str(VALIDATE_SCHEMAS_PY)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=60,
    )
    if schema_res.returncode != 0:
        errors.append(schema_res.stderr.strip() or schema_res.stdout.strip() or "validate_open_world_schemas.py failed")

    # 2. Validate world-tiles.json, seams, < 4 MiB tiles, .ttl & .q42
    tiles_res = subprocess.run(
        [sys.executable, str(BUILD_WORLD_TILES_PY), "--check"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=90,
    )
    tiles_stats: dict[str, Any] = {}
    if tiles_res.returncode != 0:
        errors.append(tiles_res.stderr.strip() or tiles_res.stdout.strip() or "build_world_tiles.py --check failed")
    else:
        tiles_stats = json.loads(tiles_res.stdout)
        errors.extend(validate_against_schema(load_json(WORLD_TILES_JSON), "world-tile-index", str(WORLD_TILES_JSON)))

    # 3. Validate geospatial-layers.json & every layer
    geo_data = load_json(GEOSPATIAL_LAYERS_JSON)
    errors.extend(validate_against_schema(geo_data, "geospatial-layer", str(GEOSPATIAL_LAYERS_JSON)))
    for layer in geo_data.get("layers", []):
        errors.extend(validate_layer_entry(layer, f"geospatial-layers.json#{layer.get('id', '?')}"))

    # 4. Validate vehicles-index.json & all vehicles/*.json
    v_index = load_json(VEHICLES_INDEX_JSON)
    errors.extend(check_no_forbidden_vocab(json.dumps(v_index), str(VEHICLES_INDEX_JSON)))
    if v_index.get("schema") != "webizen.vehicle-index/v1":
        errors.append(f"{VEHICLES_INDEX_JSON}: unexpected schema {v_index.get('schema')!r}")
    indexed_ids = set()
    for vref in v_index.get("vehicles", []):
        indexed_ids.add(vref.get("id"))
        vpath = resolve_served_url(str(vref.get("url", "")))
        if not vpath.is_file():
            errors.append(f"{VEHICLES_INDEX_JSON}: missing vehicle file {vpath}")
    vehicle_files = sorted(p for p in VEHICLES_DIR.glob("*.json") if p.name != "vehicles-index.json")
    for vf in vehicle_files:
        vdata = load_json(vf)
        errors.extend(validate_against_schema(vdata, "vehicle-descriptor", str(vf)))
        if vdata.get("id") not in indexed_ids:
            errors.append(f"{vf}: vehicle id {vdata.get('id')!r} missing from vehicles-index.json")

    # 5. Validate all packs/*/pack.json + packs-index.json parity
    pack_files = sorted(PACKS_DIR.glob("*/pack.json"))
    pack_ids: list[str] = []
    for pf in pack_files:
        manifest, p_errs = validate_pack_manifest(pf, verify_files=True)
        errors.extend(p_errs)
        if "id" in manifest:
            pack_ids.append(manifest["id"])

    if PACKS_INDEX_JSON.is_file():
        pidx = load_json(PACKS_INDEX_JSON)
        errors.extend(check_no_forbidden_vocab(json.dumps(pidx), str(PACKS_INDEX_JSON)))
        idx_ids = [p.get("id") for p in pidx.get("packs", [])]
        if sorted(idx_ids) != sorted(pack_ids):
            errors.append(
                f"{PACKS_INDEX_JSON}: out of sync with packs/*/pack.json ({idx_ids} != {pack_ids}); run `sync-packs`"
            )
    else:
        errors.append(f"Missing {PACKS_INDEX_JSON}; run `python tooling/add_world_content.py sync-packs`")

    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1

    print(
        json.dumps(
            {
                "status": "PASS",
                "schemas_validated": len(SCHEMA_FILES),
                "tiles_verified": tiles_stats.get("tiles_verified", 0),
                "max_seam_delta_m": tiles_stats.get("max_seam_delta_m", 0.0),
                "geospatial_layers": len(geo_data.get("layers", [])),
                "vehicles_verified": len(vehicle_files),
                "packs_verified": len(pack_files),
                "pack_ids": pack_ids,
                "packs_index_synced": True,
            },
            indent=2,
        )
    )
    return 0


# ---------------------------------------------------------------------------
# CLI Entrypoint
# ---------------------------------------------------------------------------

def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Zero-Rust-rebuild 'Grow the World' CLI for Webizen Open-World.",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    p_sync = sub.add_parser("sync-packs", help="Scan data/ewm/packs/*/pack.json and write data/ewm/packs-index.json.")
    p_sync.add_argument("--dry-run", action="store_true", help="Validate packs without writing packs-index.json.")

    p_pack = sub.add_parser("add-pack", help="Validate/compile and register a webizen.world-pack/v1 directory.")
    p_pack.add_argument("--pack-dir", required=True, help="Directory containing pack.json and .n3/.ttl/.q42/.vibe files.")
    p_pack.add_argument("--compile-n3", action="store_true", help="Compile .n3/.ttl to .q42 via q42_web.exe.")
    p_pack.add_argument("--force", action="store_true", help="Replace an existing pack with the same id.")
    p_pack.add_argument("--dry-run", action="store_true", help="Validate & dry-run compile without modifying repo files.")

    p_veh = sub.add_parser("add-vehicle", help="Validate and register a vehicle-descriptor/v1 JSON.")
    p_veh.add_argument("--file", required=True, help="Path to vehicle-descriptor/v1 JSON file.")
    p_veh.add_argument("--set-default", action="store_true", help="Set as default_rig_id in vehicles-index.json.")
    p_veh.add_argument("--force", action="store_true", help="Update an existing vehicle descriptor.")
    p_veh.add_argument("--dry-run", action="store_true", help="Validate without modifying vehicles-index.json.")

    p_lay = sub.add_parser("add-layer", help="Validate and append a consent-gated geospatial layer.")
    p_lay.add_argument("--file", required=True, help="Path to layer JSON object (or {'layers': [...]}).")
    p_lay.add_argument("--force", action="store_true", help="Update an existing layer id.")
    p_lay.add_argument("--dry-run", action="store_true", help="Validate without modifying geospatial-layers.json.")

    p_ast = sub.add_parser("add-asset", help="Validate and SHA-256 pin a .10d or .hmc asset pointer.")
    p_ast.add_argument("--file", required=True, help="Path to .10d or .hmc file.")
    p_ast.add_argument("--id", help="Slug identifier for the asset entry.")
    p_ast.add_argument("--title", help="Human-readable asset title.")
    p_ast.add_argument("--url", help="Served site URL (e.g. /intenteco/<slug>/dist/... or /poiesis/<slug>/dist/...).")
    p_ast.add_argument("--catalog", help="Optional JSON catalog file to register the pinned entry into.")
    p_ast.add_argument("--from-source-repo", action="store_true", help="Treat as external eco-intent/poiesis source.")
    p_ast.add_argument("--allow-large-derivative", action="store_true", help="Permit reviewed derivatives > 8 MiB (< 24 MiB).")
    p_ast.add_argument("--dry-run", action="store_true", help="Validate and compute SHA-256 without copying or writing.")

    p_reg = sub.add_parser("add-region", help="Validate/check 1 km terrain tiles or register a new tile index manifest.")
    p_reg.add_argument("--file", help="Optional world-tile-index/v1 JSON to validate and merge into world-tiles.json.")
    p_reg.add_argument("--rebuild-cotter", action="store_true", help="Run build_world_tiles.py full build instead of --check.")
    p_reg.add_argument("--force", action="store_true", help="Replace existing tile_ids when merging --file.")
    p_reg.add_argument("--dry-run", action="store_true", help="Validate region manifest without writing world-tiles.json.")

    sub.add_parser("check-all", help="Validate all schemas, tiles, layers, vehicles, packs, SHA-256, and Q42 volumes.")
    return parser


def main() -> int:
    parser = build_parser()
    args = parser.parse_args()
    dispatch = {
        "sync-packs": cmd_sync_packs,
        "add-pack": cmd_add_pack,
        "add-vehicle": cmd_add_vehicle,
        "add-layer": cmd_add_layer,
        "add-asset": cmd_add_asset,
        "add-region": cmd_add_region,
        "check-all": cmd_check_all,
    }
    return dispatch[args.command](args)


if __name__ == "__main__":
    raise SystemExit(main())
