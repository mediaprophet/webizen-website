#!/usr/bin/env python3
"""Swap the 5 heavy Cotter Valley flora species (10.52M tris = 93.7% of scene)
to their canonical eco-intent LOD2 holographic .10d assets (2.06M tris, -8.46M tris)
and recompute exact expanded_triangle_count in production/cotter-drive/scene.json.

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import hashlib
import json
import shutil
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[0]
ECO = (Path(__file__).resolve().parents[1] / 'eco-intent')
ASSETS_DIR = ROOT / "production" / "cotter-drive" / "assets"
SCENE_PATH = ROOT / "production" / "cotter-drive" / "scene.json"

FLORA_LOD2 = {
    "cotter-eucalyptus-melliodora": ECO / "eucalyptus-melliodora/dist/lods/eucalyptus-melliodora-lod2-567fd0240e94.10d",
    "cotter-acacia-pycnantha": ECO / "acacia-pycnantha/dist/lods/acacia-pycnantha-lod2-762e0ae5da8e.10d",
    "cotter-eucalyptus-dalrympleana": ECO / "eucalyptus-dalrympleana/dist/lods/eucalyptus-dalrympleana-lod2-20e59c875065.10d",
    "cotter-themeda-triandra": ECO / "themeda-triandra/dist/lods/themeda-triandra-lod2-56c36f7e9786.10d",
    "cotter-lomandra-longifolia": ECO / "lomandra-longifolia/dist/lods/lomandra-longifolia-lod2-027682b19375.10d",
}


def mesh_tri_count(path: Path) -> int:
    buf = path.read_bytes()
    sec_off, sec_cnt = struct.unpack_from("<II", buf, 56)
    for i in range(sec_cnt):
        base = sec_off + i * 24
        if buf[base] == 1:
            boff = struct.unpack_from("<I", buf, base + 4)[0]
            _v, tris = struct.unpack_from("<II", buf, boff + 4)
            return tris
    return 0


def main() -> None:
    scene = json.loads(SCENE_PATH.read_text(encoding="utf-8"))
    old_urls = []
    for asset in scene["assets"]:
        aid = asset["id"]
        if aid in FLORA_LOD2:
            old_urls.append(asset["url"])
            src = FLORA_LOD2[aid]
            raw = src.read_bytes()
            sha = hashlib.sha256(raw).hexdigest()
            dst_name = src.name
            dst = ASSETS_DIR / dst_name
            shutil.copy2(src, dst)
            asset["url"] = f"/production/cotter-drive/assets/{dst_name}"
            asset["sha256"] = sha
            print(f"Upgraded {aid:34s} -> {dst_name} ({mesh_tri_count(dst):,} tris, {len(raw):,} B)")

    old_expanded = scene.get("expanded_triangle_count", 0)
    total_expanded = 0
    for a in scene["assets"]:
        p = ROOT / a["url"].lstrip("/")
        tris = mesh_tri_count(p)
        n = max(1, len(a.get("placements", [])))
        total_expanded += tris * n
    scene["expanded_triangle_count"] = total_expanded
    SCENE_PATH.write_text(json.dumps(scene, indent=2) + "\n", encoding="utf-8")

    # Remove superseded heavy flora files if no longer referenced in scene.json or region.json
    ref_blob = SCENE_PATH.read_text(encoding="utf-8") + "\n" + (ROOT / "production/cotter-drive/region.json").read_text(encoding="utf-8")
    removed = 0
    for u in set(old_urls):
        p = ROOT / u.lstrip("/")
        if p.exists() and p.name not in ref_blob:
            p.unlink()
            removed += 1
    print(f"Scene expanded_triangle_count: {old_expanded:,} -> {total_expanded:,} (saved {old_expanded - total_expanded:,} tris); cleaned {removed} old flora files.")


if __name__ == "__main__":
    main()
