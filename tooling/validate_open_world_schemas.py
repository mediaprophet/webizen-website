# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
#!/usr/bin/env python3
"""
Validate the 6 Webizen Open-World Draft 2020-12 JSON Schemas and verify that
`schemas/open-world/bridge-events.md` documents all 16 DOM bridge CustomEvents.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import sys
from typing import Any

import jsonschema

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCHEMAS_DIR = ROOT / "schemas" / "open-world"
_FORBIDDEN_VOCAB_RE = re.compile("sov" + "ereign", re.I)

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
    if _FORBIDDEN_VOCAB_RE.search(raw_text):
        errors.append(f"{name}: forbidden vocabulary found")

    try:
        jsonschema.Draft202012Validator.check_schema(data)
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

    validator = jsonschema.Draft202012Validator(schema)
    for err in validator.iter_errors(instance):
        loc = ".".join(str(p) for p in err.absolute_path) or "<root>"
        errors.append(f"{instance_path} @ {loc}: {err.message}")

    return errors


def check_bridge_doc() -> list[str]:
    errors: list[str] = []
    if not BRIDGE_DOC.exists():
        return [f"missing {BRIDGE_DOC}"]
    text = BRIDGE_DOC.read_text(encoding="utf-8")
    for event_name in REQUIRED_EVENTS:
        if f"`{event_name}`" not in text:
            errors.append(f"bridge-events.md missing documented event `{event_name}`")
    if _FORBIDDEN_VOCAB_RE.search(text):
        errors.append("bridge-events.md: forbidden vocabulary found")
    return errors


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--validate-instance",
        nargs=2,
        metavar=("JSON_PATH", "SCHEMA_KEY"),
        action="append",
        default=[],
        help=f"Validate an instance JSON file against one of: {', '.join(REQUIRED_SCHEMAS)}",
    )
    args = parser.parse_args()

    errors: list[str] = []
    for key, filename in REQUIRED_SCHEMAS.items():
        path = SCHEMAS_DIR / filename
        if not path.exists():
            errors.append(f"missing schema file: {path}")
            continue
        errors.extend(check_schema_structure(key, load_json(path)))

    errors.extend(check_bridge_doc())

    for raw_path, schema_key in args.validate_instance:
        if schema_key not in REQUIRED_SCHEMAS:
            errors.append(f"unknown schema key {schema_key!r}")
            continue
        errors.extend(validate_instance(pathlib.Path(raw_path), schema_key))

    if errors:
        for err in errors:
            print(f"FAIL: {err}", file=sys.stderr)
        return 1

    print(
        f"PASS: All {len(REQUIRED_SCHEMAS)} Draft 2020-12 schemas and {len(REQUIRED_EVENTS)} bridge events validated."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
