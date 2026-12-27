#!/usr/bin/env python3
"""Install freshly sealed SKL1 wildlife (with rest+active clips), Male & Female
Playable Explorers (17-joint, 6-clip full ROM), and Community Grounds structures
into production/cotter-drive/assets/ and production/cotter-drive/scene.json.

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import hashlib
import json
import math
import shutil
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[0]
ASSETS_DIR = ROOT / "production" / "cotter-drive" / "assets"
SKL1_DIR = ROOT / "production" / "cotter-drive" / "skl1-rigged"
SYNTH_DIR = (Path(__file__).resolve().parents[1] / 'synth/production')
SCENE_PATH = ROOT / "production" / "cotter-drive" / "scene.json"
REGION_PATH = ROOT / "production" / "cotter-drive" / "region.json"


class HeightSampler:
    def __init__(self, region: dict):
        t = region["terrain"]
        self.ox, self.oz = float(t["origin"][0]), float(t["origin"][1])
        self.sp = float(t["spacing"])
        self.nx, self.nz = int(t["size"][0]), int(t["size"][1])
        raw = (ROOT / t["url"].lstrip("/")).read_bytes()
        self.data = struct.unpack(f"<{self.nx * self.nz}f", raw)

    def height(self, x: float, z: float) -> float:
        fx = max(0.0, min(self.nx - 1.001, (x - self.ox) / self.sp))
        fz = max(0.0, min(self.nz - 1.001, (z - self.oz) / self.sp))
        ix, iz = int(fx), int(fz)
        tx, tz = fx - ix, fz - iz
        h00 = self.data[iz * self.nx + ix]
        h10 = self.data[iz * self.nx + ix + 1]
        h01 = self.data[(iz + 1) * self.nx + ix]
        h11 = self.data[(iz + 1) * self.nx + ix + 1]
        return (h00 * (1 - tx) + h10 * tx) * (1 - tz) + (h01 * (1 - tx) + h11 * tx) * tz


def yaw_quat(yaw_rad: float) -> list[float]:
    return [0.0, math.sin(yaw_rad * 0.5), 0.0, math.cos(yaw_rad * 0.5)]


def install_file(src: Path, stem: str) -> tuple[str, str]:
    raw = src.read_bytes()
    sha = hashlib.sha256(raw).hexdigest()
    dst_name = f"{stem}-{sha[:12]}.10d"
    dst = ASSETS_DIR / dst_name
    shutil.copy2(src, dst)
    return f"/production/cotter-drive/assets/{dst_name}", sha


def main() -> None:
    scene = json.loads(SCENE_PATH.read_text(encoding="utf-8"))
    region = json.loads(REGION_PATH.read_text(encoding="utf-8"))
    hs = HeightSampler(region)

    # 1. Update all 11 SKL1 wildlife assets with rest+active clip rigs
    wildlife_map = {
        "cotter-macropus-giganteus": (SKL1_DIR / "macropus-giganteus-v2-skl1-graze.10d", "macropus-giganteus-v2-skl1-graze-lod1"),
        "cotter-macropus-giganteus-bounder": (SKL1_DIR / "macropus-giganteus-v2-skl1-bound.10d", "macropus-giganteus-v2-skl1-bound-lod1"),
        "cotter-wallabia-bicolor": (SKL1_DIR / "wallabia-bicolor-v2-skl1.10d", "wallabia-bicolor-v2-skl1-lod1"),
        "cotter-vombatus-ursinus": (SKL1_DIR / "vombatus-ursinus-v2-skl1.10d", "vombatus-ursinus-v2-skl1-lod1"),
        "cotter-cacatua-galerita": (SKL1_DIR / "cacatua-galerita-flight-v2-skl1.10d", "cacatua-galerita-flight-v2-skl1"),
        "cotter-dacelo-novaeguineae": (SKL1_DIR / "dacelo-novaeguineae-flight-v2-skl1.10d", "dacelo-novaeguineae-flight-v2-skl1-lod1"),
        "cotter-gymnorhina-tibicen": (SKL1_DIR / "gymnorhina-tibicen-v2-skl1.10d", "gymnorhina-tibicen-v2-skl1"),
        "cotter-corvus-coronoides": (SKL1_DIR / "corvus-coronoides-v2-skl1.10d", "corvus-coronoides-v2-skl1"),
        "cotter-malurus-cyaneus-male": (SKL1_DIR / "malurus-cyaneus-male-v2-skl1.10d", "malurus-cyaneus-male-v2-skl1"),
        "cotter-malurus-cyaneus-female": (SKL1_DIR / "malurus-cyaneus-female-v2-skl1.10d", "malurus-cyaneus-female-v2-skl1"),
        "cotter-ornithorhynchus-anatinus": (SKL1_DIR / "ornithorhynchus-anatinus-v2-skl1.10d", "ornithorhynchus-anatinus-v2-skl1-lod1"),
    }

    old_urls = []
    for asset in scene["assets"]:
        aid = asset["id"]
        if aid in wildlife_map:
            old_urls.append(asset["url"])
            src, stem = wildlife_map[aid]
            url, sha = install_file(src, stem)
            asset["url"] = url
            asset["sha256"] = sha
            print(f"Updated wildlife SKL1: {aid} -> {Path(url).name}")

    # 2. Install Community Grounds Hall & Garden/Rainwater/Circle + Male & Female Explorers
    hall_url, hall_sha = install_file(
        SYNTH_DIR / "webizen-community-grounds-hall-v1" / "community-grounds-hall.10d",
        "community-grounds-hall",
    )
    garden_url, garden_sha = install_file(
        SYNTH_DIR / "webizen-community-grounds-garden-v1" / "community-grounds-garden.10d",
        "community-grounds-garden",
    )
    male_url, male_sha = install_file(
        SKL1_DIR / "explorer-male-v1-skl1.10d",
        "explorer-male-v1-skl1",
    )
    female_url, female_sha = install_file(
        SKL1_DIR / "explorer-female-v1-skl1.10d",
        "explorer-female-v1-skl1",
    )

    spawn_x, spawn_z = float(region["spawn"][0]), float(region["spawn"][1])
    spawn_y = hs.height(spawn_x, spawn_z)
    hall_y = hs.height(336.0, 56.0)
    garden_y = hs.height(324.0, 64.0)

    new_assets = [
        {
            "id": "cotter-community-grounds-hall",
            "url": hall_url,
            "sha256": hall_sha,
            "colour": [1.0, 1.0, 1.0, 1.0],
            "placements": [
                {
                    "id": "cg-gathering-pavilion",
                    "translation": [336.0, round(hall_y, 3), 56.0],
                    "rotation": yaw_quat(-0.35),
                    "scale": [1.0, 1.0, 1.0],
                }
            ],
        },
        {
            "id": "cotter-community-grounds-garden",
            "url": garden_url,
            "sha256": garden_sha,
            "colour": [1.0, 1.0, 1.0, 1.0],
            "placements": [
                {
                    "id": "cg-water-garden-circle",
                    "translation": [324.0, round(garden_y, 3), 64.0],
                    "rotation": yaw_quat(0.25),
                    "scale": [1.0, 1.0, 1.0],
                }
            ],
        },
        {
            "id": "player-explorer-male",
            "url": male_url,
            "sha256": male_sha,
            "colour": [1.0, 1.0, 1.0, 1.0],
            "placements": [
                {
                    "id": "player-explorer-male-0",
                    "translation": [round(spawn_x - 2.4, 3), round(spawn_y, 3), round(spawn_z + 1.2, 3)],
                    "rotation": yaw_quat(0.6),
                    "scale": [1.0, 1.0, 1.0],
                }
            ],
        },
        {
            "id": "player-explorer-female",
            "url": female_url,
            "sha256": female_sha,
            "colour": [1.0, 1.0, 1.0, 1.0],
            "placements": [
                {
                    "id": "player-explorer-female-0",
                    "translation": [round(spawn_x - 2.4, 3), round(spawn_y - 60.0, 3), round(spawn_z + 1.2, 3)],
                    "rotation": yaw_quat(0.6),
                    "scale": [0.001, 0.001, 0.001],
                }
            ],
        },
    ]

    # Replace or append each new asset cleanly
    by_id = {a["id"]: i for i, a in enumerate(scene["assets"])}
    for na in new_assets:
        if na["id"] in by_id:
            old_urls.append(scene["assets"][by_id[na["id"]]]["url"])
            scene["assets"][by_id[na["id"]]] = na
        else:
            scene["assets"].append(na)
        print(f"Mounted asset: {na['id']} -> {Path(na['url']).name}")

    # Also add a Community Grounds picnic shelter & route marker placement if not present
    for a in scene["assets"]:
        if a["id"] == "cotter-cotter-picnic-shelter":
            if not any(p["id"] == "cg-picnic-shelter" for p in a["placements"]):
                sy = hs.height(342.0, 44.0)
                a["placements"].append({
                    "id": "cg-picnic-shelter",
                    "translation": [342.0, round(sy, 3), 44.0],
                    "rotation": yaw_quat(-0.55),
                    "scale": [1.0, 1.0, 1.0],
                })
        elif a["id"] == "cotter-camp-route-marker":
            if not any(p["id"] == "cg-route-marker" for p in a["placements"]):
                my = hs.height(332.0, 49.0)
                a["placements"].append({
                    "id": "cg-route-marker",
                    "translation": [332.0, round(my, 3), 49.0],
                    "rotation": yaw_quat(0.1),
                    "scale": [1.0, 1.0, 1.0],
                })

    # Recompute exact expanded_triangle_count from every .10d QuantizedMesh section header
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

    # Remove superseded old wildlife .10d files no longer referenced in scene.json
    new_blob = SCENE_PATH.read_text(encoding="utf-8")
    removed = 0
    for u in set(old_urls):
        p = ROOT / u.lstrip("/")
        if p.exists() and p.name not in new_blob:
            p.unlink()
            removed += 1
    print(f"Saved {SCENE_PATH} ({len(scene['assets'])} assets); cleaned {removed} superseded .10d files.")


if __name__ == "__main__":
    main()
