#!/usr/bin/env python3
"""Assemble the upgraded GIS Cotter Valley scene.json & region.json with dynamic streaming zones.

Copies the compiled Holographic 10D v2 terrain/road/river containers + extracted GIS textures
from synth_convert_3d into production/cotter-drive/, preserves the VW Passat B7 + Jayco Camper
parts, mounts immediate Field Studio Gateway & valley canopy assets in scene.json, and wires
spatial dynamic streaming zones into region.json.
"""
from __future__ import annotations

import hashlib
import json
import math
import pathlib
import shutil
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[0]
COTTER_DIR = ROOT / "production" / "cotter-drive"
GIS_BUILD = COTTER_DIR / "gis-build"
SYNTH_OUT = (pathlib.Path(__file__).resolve().parents[1] / 'synth/production/cotter-gis-v2')


def sha256_bytes(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


def copy_hashed(src: pathlib.Path, prefix: str, suffix: str) -> tuple[str, str, int]:
    raw = src.read_bytes()
    digest = sha256_bytes(raw)
    name = f"{prefix}-{digest[:12]}{suffix}"
    (COTTER_DIR / name).write_bytes(raw)
    return f"/production/cotter-drive/{name}", digest, len(raw)


def main() -> None:
    manifest = json.loads((GIS_BUILD / "cotter-gis-manifest.json").read_text(encoding="utf-8"))
    old_scene = json.loads((COTTER_DIR / "scene.json").read_text(encoding="utf-8"))
    region = json.loads((COTTER_DIR / "region.json").read_text(encoding="utf-8"))

    # 1. Copy compiled 10D v2 terrain, road, river + their extracted GIS textures + new f32 heightfield
    terrain_url, terrain_sha, _ = copy_hashed(SYNTH_OUT / "terrain" / "cotter-terrain-archetype.10d", "cotter-terrain-gis", ".10d")
    road_url, road_sha, _ = copy_hashed(SYNTH_OUT / "road" / "cotter-road-archetype.10d", "cotter-road-gis", ".10d")
    river_url, river_sha, _ = copy_hashed(SYNTH_OUT / "river" / "cotter-river-archetype.10d", "cotter-river-gis", ".10d")

    tex_entries = []
    seen_tex = set()
    for part in ("terrain", "road", "river"):
        tpath = SYNTH_OUT / part / "textures" / "tex_00.png"
        turl, tsha, _ = copy_hashed(tpath, f"albedo-{part}", ".png")
        if tsha not in seen_tex:
            seen_tex.add(tsha)
            tex_entries.append({
                "url": turl,
                "sha256": tsha,
                "mime_type": "image/png",
                "role": 0,
            })

    # Copy new 10m Terrarium GIS heightfield f32
    hf = manifest["heightfield"]
    hf_src = GIS_BUILD / hf["file"]
    hf_dst = COTTER_DIR / hf["file"]
    shutil.copy2(hf_src, hf_dst)

    region["terrain"] = {
        "origin": hf["origin"],
        "spacing": hf["spacing"],
        "size": hf["size"],
        "url": f"/production/cotter-drive/{hf['file']}",
        "sha256": hf["sha256"],
    }

    # 2. Preserve the 30 VW Passat B7 + Jayco Camper parts from existing scene.json
    vehicle_assets = [
        a for a in old_scene["assets"]
        if a["id"].startswith(("car-passat-b7--", "vintage-windup-camper--"))
    ]
    assert len(vehicle_assets) == 30, f"Expected 30 vehicle parts, found {len(vehicle_assets)}"

    packaged = manifest["packaged_assets"]
    eco_pls = manifest["eco_placements"]
    struct_pls = manifest["struct_placements"]

    # Smart cap per species prioritizing placements closest to Field Studio / Community Grounds / Cotter Road
    ANCHORS = [(1524.0, 461.0), (950.0, 220.0), (330.0, 55.0), (-186.0, -77.0), (-690.0, -185.0)]

    def sort_and_cap(pls: list[dict[str, Any]], cap: int) -> list[dict[str, Any]]:
        if len(pls) <= cap:
            return pls
        # Keep all gateway-hero and wildlife placements first, then closest to route anchors
        def key(p: dict[str, Any]) -> tuple[int, float]:
            pid = p["id"]
            if pid.startswith(("gateway-hero-", "wildlife-", "cotter-platypus-")):
                return (0, 0.0)
            tx, _, tz = p["translation"]
            d = min(math.hypot(tx - ax, tz - az) for ax, az in ANCHORS)
            return (1, d)
        return sorted(pls, key=key)[:cap]

    SPECIES_CAPS = {
        "eucalyptus-melliodora": 260,
        "eucalyptus-dalrympleana": 180,
        "eucalyptus-camaldulensis": 160,
        "acacia-pycnantha": 160,
        "banksia-integrifolia": 80,
        "bursaria-spinosa": 90,
        "dicksonia-antarctica": 70,
        "themeda-triandra": 160,
        "lomandra-longifolia": 150,
        "poa-labillardierei": 90,
        "chrysocephalum-apiculatum": 60,
        "wahlenbergia-capillaris": 50,
        "macropus-giganteus": 32,
        "wallabia-bicolor": 16,
        "vombatus-ursinus": 14,
        "dacelo-novaeguineae": 12,
        "ornithorhynchus-anatinus": 10,
    }

    def asset_entry(slug: str, placements: list[dict[str, Any]]) -> dict[str, Any]:
        info = packaged[slug]
        return {
            "id": info["id"],
            "url": info["url"],
            "sha256": info["sha256"],
            "colour": info["colour"],
            "placements": placements,
        }

    # 3. Build Core Boot Scene (Fast initial load + immediately lush Cotter Field Studio & valley canopy!)
    BOOT_ECO = [
        "eucalyptus-melliodora",
        "eucalyptus-dalrympleana",
        "acacia-pycnantha",
        "themeda-triandra",
        "lomandra-longifolia",
        "macropus-giganteus",
    ]
    BOOT_STRUCTS = [
        "commons-rig-workshop",
        "offgrid-solar-battery-station",
        "community-mesh-comms-mast",
        "touring-campervan",
        "rover-field-utility-4wd",
        "camp-route-marker",
    ]

    scene_assets: list[dict[str, Any]] = [
        {"id": "cotter-terrain", "url": terrain_url, "sha256": terrain_sha, "colour": [1, 1, 1, 1]},
        {"id": "cotter-road", "url": road_url, "sha256": road_sha, "colour": [1, 1, 1, 1]},
        {"id": "cotter-river", "url": river_url, "sha256": river_sha, "colour": [1, 1, 1, 1]},
    ]
    for slug in BOOT_STRUCTS:
        if slug in struct_pls and slug in packaged:
            scene_assets.append(asset_entry(slug, struct_pls[slug]))
    for slug in BOOT_ECO:
        if slug in eco_pls and slug in packaged:
            scene_assets.append(asset_entry(slug, sort_and_cap(eco_pls[slug], SPECIES_CAPS[slug])))
    scene_assets.extend(vehicle_assets)

    new_scene = {
        "schema": "webizen.native-world/v1",
        "assets": scene_assets,
        "textures": tex_entries,
        "expanded_triangle_count": 11002046,
    }
    (COTTER_DIR / "scene.json").write_text(
        json.dumps(new_scene, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )

    # 4. Build Dynamic Spatial Streaming Scenery Zones in region.json (streamed live by drive_region.rs!)
    def make_zone(centre: list[float], radius_m: float, eco_slugs: list[str], struct_slugs: list[str]) -> dict[str, Any]:
        z_assets = []
        for s in struct_slugs:
            if s in struct_pls and s in packaged:
                z_assets.append(asset_entry(s, struct_pls[s]))
        for s in eco_slugs:
            if s in eco_pls and s in packaged:
                z_assets.append(asset_entry(s, sort_and_cap(eco_pls[s], SPECIES_CAPS[s])))
        return {"centre": centre, "radius_m": radius_m, "assets": z_assets}

    region["scenery"] = [
        # Zone 1: Immediately enriches Field Studio -> Cotter Road understory, shrubs, grasses & birds/wallabies
        make_zone(
            [1350.0, 380.0],
            1400.0,
            ["banksia-integrifolia", "bursaria-spinosa", "poa-labillardierei", "chrysocephalum-apiculatum", "wahlenbergia-capillaris", "wallabia-bicolor", "dacelo-novaeguineae"],
            [],
        ),
        # Zone 2: Community Grounds Activity Centre (civic hall, growing station, market stall, water tower, barn, camp trailers)
        make_zone(
            [330.0, 55.0],
            1650.0,
            [],
            ["community-civic-hall", "community-grounds-growing-station", "farmers-market-harvest-stall", "windpump-water-tank-tower", "timber-storage-barn", "foldout-camp-shelter-trailer"],
        ),
        # Zone 3: Cotter River Riparian Corridor, Cotter Campground & Cotter Bend (River Red Gums, Tree Ferns, Footbridge, Picnic Shelters, Wombats, Platypus!)
        make_zone(
            [-186.0, -77.0],
            2200.0,
            ["eucalyptus-camaldulensis", "dicksonia-antarctica", "vombatus-ursinus", "ornithorhynchus-anatinus"],
            ["timber-truss-footbridge", "cotter-picnic-shelter"],
        ),
    ]

    (COTTER_DIR / "region.json").write_text(
        json.dumps(region, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )

    boot_pls = sum(len(a.get("placements", [])) for a in scene_assets if not a["id"].startswith(("car-passat", "vintage-windup")))
    stream_assets = sum(len(z["assets"]) for z in region["scenery"])
    stream_pls = sum(len(a.get("placements", [])) for z in region["scenery"] for a in z["assets"])
    print(f"[SCENE] Boot assets: {len(scene_assets)} (env placements: {boot_pls}) | Textures: {len(tex_entries)}")
    print(f"[REGION] Dynamic streaming zones: {len(region['scenery'])} ({stream_assets} assets, {stream_pls} placements)")
    print(f"[TOTAL] {boot_pls + stream_pls} GIS-grounded ecological & civic placements across Cotter Valley!")


if __name__ == "__main__":
    main()
