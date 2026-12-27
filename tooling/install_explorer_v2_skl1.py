#!/usr/bin/env python3
"""Install freshly sealed 10-clip SKL1 Male & Female Explorer v2 models into
production/cotter-drive/assets/ and update production/cotter-drive/scene.json
(recomputing exact expanded_triangle_count and removing superseded v1 rigs).

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import hashlib
import json
import shutil
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[0]
ASSETS_DIR = ROOT / "production" / "cotter-drive" / "assets"
SKL1_DIR = ROOT / "production" / "cotter-drive" / "skl1-rigged"
SCENE_PATH = ROOT / "production" / "cotter-drive" / "scene.json"


def install_file(src: Path, stem: str) -> tuple[str, str]:
    raw = src.read_bytes()
    sha = hashlib.sha256(raw).hexdigest()
    dst_name = f"{stem}-{sha[:12]}.10d"
    dst = ASSETS_DIR / dst_name
    shutil.copy2(src, dst)
    return f"/production/cotter-drive/assets/{dst_name}", sha


def mesh_tri_count(path: Path) -> int:
    buf = path.read_bytes()
    sec_off, sec_cnt = struct.unpack_from("<II", buf, 56)
    for i in range(sec_cnt):
        base = sec_off + i * 24
        stype = buf[base]
        boff = struct.unpack_from("<I", buf, base + 4)[0]
        if stype == 1:  # SectionType::QuantizedMesh
            _verts, tris = struct.unpack_from("<II", buf, boff + 4)
            return tris
    return 0


def main() -> None:
    scene = json.loads(SCENE_PATH.read_text(encoding="utf-8"))
    replacements = {
        "player-explorer-male": (SKL1_DIR / "explorer-male-v3-skl1.10d", "explorer-male-v3-skl1"),
        "player-explorer-female": (SKL1_DIR / "explorer-female-v3-skl1.10d", "explorer-female-v3-skl1"),
    }
    old_urls: list[str] = []
    for asset in scene["assets"]:
        aid = asset["id"]
        if aid in replacements:
            src, stem = replacements[aid]
            assert src.exists(), f"Missing sealed SKL1 file: {src}"
            old_urls.append(asset["url"])
            url, sha = install_file(src, stem)
            asset["url"] = url
            asset["sha256"] = sha
            print(f"Upgraded {aid}: {Path(url).name} ({mesh_tri_count(src):,} tris)")

    old_expanded = scene.get("expanded_triangle_count", 0)
    total_expanded = 0
    for a in scene["assets"]:
        p = ROOT / a["url"].lstrip("/")
        tris = mesh_tri_count(p)
        n = max(1, len(a.get("placements", [])))
        total_expanded += tris * n
    scene["expanded_triangle_count"] = total_expanded
    print(f"Updated expanded_triangle_count: {old_expanded:,} -> {total_expanded:,} (delta {total_expanded - old_expanded:+,})")

    SCENE_PATH.write_text(json.dumps(scene, indent=2) + "\n", encoding="utf-8")

    new_blob = SCENE_PATH.read_text(encoding="utf-8")
    removed = 0
    for u in set(old_urls):
        p = ROOT / u.lstrip("/")
        if p.exists() and p.name not in new_blob:
            p.unlink()
            removed += 1
            print(f"Removed superseded: {p.name}")
    print(f"Done. Cleaned {removed} superseded explorer .10d files.")


if __name__ == "__main__":
    main()
