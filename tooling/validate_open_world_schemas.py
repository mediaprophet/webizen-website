#!/usr/bin/env python3
"""Validate Open-World JSON Schemas (Draft 2020-12) and sample/production manifests.

Usage:
  python tooling/validate_open_world_schemas.py
  python tooling/validate_open_world_schemas.py --file data/ewm/world-tiles.json --schema world-tile-index
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import sys
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCHEMAS_DIR = ROOT / "schemas" / "open-world"

REQUIRED_SCHEMAS = {
    "world-tile-index": "world-tile-index.schema.json",
    "geospatial-layer": "geospatial-layer.schema.json",
    "world-pack": "world-pack.schema.json",
    "life-chapter-role": "life-chapter-role.schema.json",
    "vehicle-descriptor": "vehicle-descriptor.schema.json",
    "world-contribution": "world-contribution.schema.json",
}

BRIDGE_DOC = SCHEMAS_DIR / "bridge-events.md"

REQUIRED_EVENTS = [
    "webizen:drive-toggle",
    "webizen:hitch-toggle",
    "webizen:headlights-toggle",
    "webizen:drive-camera-toggle",
    "webizen:pedal-input",
    "webizen:rig-select",
    "webizen:camp-deploy-toggle",
    "webizen:waypoint-set",
    "webizen:map-toggle",
    "webizen:layer-toggle",
    "webizen:pack-select",
    "webizen:role-select",
    "webizen:decision-propose",
    "webizen:decision-receipt",
    "webizen:scanner-toggle",
    "webizen:journal-toggle",
]


def load_json(path: pathlib.Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def check_schema_structure(name: str, data: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    if data.get("$schema") != "https://json-schema.org/draft/2020-12/schema":
        errors.append(f"{name}: missing or non-2020-12 $schema")
    if not isinstance(data.get("$id"), str) or not data["$id"].startswith("https://webizen.au/schemas/open-world/"):
        errors.append(f"{name}: invalid $id")
    if data.get("type") != "object":
        errors.append(f"{name}: root type must be object")
    if not isinstance(data.get("required"), list) or "schema" not in data["required"]:
        errors.append(f"{name}: root required must include 'schema'")
    props = data.get("properties", {})
    if not isinstance(props, dict) or "const" not in props.get("schema", {}):
        errors.append(f"{name}: properties.schema must pin a const version string")

    raw_text = json.dumps(data)
    if re.search(r"sovereign", raw_text, re.I):
        errors.append(f"{name}: forbidden vocabulary found")

    try:
        import jsonschema  # type: ignore

        jsonschema.Draft202012Validator.check_schema(data)
    except ImportError:
        pass
    except Exception as exc:  # pragma: no cover
        errors.append(f"{name}: jsonschema Draft202012Validator failed: {exc}")

    return errors


def validate_instance(instance_path: pathlib.Path, schema_key: str) -> list[str]:
    schema_path = SCHEMAS_DIR / REQUIRED_SCHEMAS[schema_key]
    schema = load_json(schema_path)
    instance = load_json(instance_path)
    errors: list[str] = []

    expected_schema = schema["properties"]["schema"]["const"]
    if instance.get("schema") != expected_schema:
        errors.append(
            f"{instance_path}: schema={instance.get('schema')!r}, expected {expected_schema!r}"
        )
    for req in schema.get("required", []):
        if req not in instance:
            errors.append(f"{instance_path}: missing required key {req!r}")

    try:
        import jsonschema  # type: ignore

        validator = jsonschema.Draft202012Validator(schema)
        for err in validator.iter_errors(instance):
            loc = ".".join(str(p) for p in err.absolute_path) or "<root>"
            errors.append(f"{instance_path} @ {loc}: {err.message}")
    except ImportError:
        pass

    return errors


def main() -> int:
    parser = argparse.ArgumentParser(description="Validate Webizen Open-World schemas and data files.")
    parser.add_argument("--file", type=pathlib.Path, help="Optional JSON data file to validate")
    parser.add_argument("--schema", choices=sorted(REQUIRED_SCHEMAS.keys()), help="Schema key for --file")
    args = parser.parse_args()

    errors: list[str] = []

    for key, filename in REQUIRED_SCHEMAS.items():
        path = SCHEMAS_DIR / filename
        if not path.is_file():
            errors.append(f"Missing schema file: {path}")
            continue
        try:
            data = load_json(path)
        except Exception as exc:
            errors.append(f"Invalid JSON in {path}: {exc}")
            continue
        errors.extend(check_schema_structure(key, data))

    if not BRIDGE_DOC.is_file():
        errors.append(f"Missing bridge contract doc: {BRIDGE_DOC}")
    else:
        bridge_text = BRIDGE_DOC.read_text(encoding="utf-8")
        if re.search(r"sovereign", bridge_text, re.I):
            errors.append("bridge-events.md: forbidden vocabulary found")
        for ev in REQUIRED_EVENTS:
            if ev not in bridge_text:
                errors.append(f"bridge-events.md: missing event contract {ev}")

    if args.file:
        if not args.schema:
            print("ERROR: --schema is required when --file is given", file=sys.stderr)
            return 2
        errors.extend(validate_instance(args.file, args.schema))

    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1

    print(
        f"PASS: All {len(REQUIRED_SCHEMAS)} Draft 2020-12 schemas and {len(REQUIRED_EVENTS)} bridge events validated."
    )
    if args.file:
        print(f"PASS: Instance {args.file} conforms to {args.schema}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
