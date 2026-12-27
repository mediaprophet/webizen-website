# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Inspect a local semantic-segments JSON export without printing coordinates or copying raw data."""
from __future__ import annotations

import argparse
import collections
import json
import os
import sys
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--input",
        default=os.environ.get("WEBIZEN_SEGMENTS_EXPORT_PATH", ""),
        help="Explicit local semantic-segments export JSON path (required; no default personal path).",
    )
    args = parser.parse_args()
    if not args.input.strip():
        print("ERROR: --input <path> (or WEBIZEN_SEGMENTS_EXPORT_PATH) is required; fail-closed.", file=sys.stderr)
        return 2
    src = Path(args.input).expanduser().resolve()
    if not src.is_file():
        print(f"ERROR: input file does not exist: {src}", file=sys.stderr)
        return 2
    data = json.loads(src.read_text(encoding="utf-8"))
    segments = data["semanticSegments"]
    kinds: collections.Counter[str] = collections.Counter()
    sample: dict[str, object] = {}
    times: list[str] = []
    for s in segments:
        for key, value in s.items():
            if key not in ("startTime", "endTime", "startTimeTimezoneUtcOffsetMinutes", "endTimeTimezoneUtcOffsetMinutes"):
                kinds[key] += 1
                if key not in sample:
                    if isinstance(value, dict):
                        sample[key] = {k: list(v) if isinstance(v, dict) else type(v).__name__ for k, v in value.items()}
                    elif isinstance(value, list) and value and isinstance(value[0], dict):
                        sample[key] = list(value[0])
                    else:
                        sample[key] = type(value).__name__
        if s.get("startTime"):
            times.append(s["startTime"])
    print(json.dumps({"segment_kinds": kinds, "schema_samples": sample, "date_range": [min(times), max(times)]}, indent=2))
    visits = [s for s in segments if "visit" in s]
    types = collections.Counter(s["visit"].get("topCandidate", {}).get("semanticType", "unknown") for s in visits)
    print("Visit semantic type counts:", dict(types))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
