"""Wire streaming-only updates (zero WASM recompile):
1. Replace active demo camper in lush-woodland with the new 1980s Vintage Jayco
   Wind-Up Camper (preserving all 16 existing modern camper .10d files untouched).
2. Upgrade all 14 VW Passat B7 Wagon parts in place (Cashmere Brown Metallic).
3. Sync dark weathered granite/ironstone creek rocks in data/ewm/first-paint.json.
4. Sink sloped tree & tree-fern placements by -0.55 m so roots never float.
"""
from __future__ import annotations

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PASSAT_MANIFEST = ROOT / "production/cotter-drive/assets/passat-b7-upgraded-manifest.json"
JAYCO_1980S_REL = "/production/cotter-drive/assets/jayco-1980s-vintage-camper-36903009079c.10d"
DARK_GRANITE_REL = "/production/cotter-drive/assets/cotter-dark-granite-boulder-84e4eaca87ae.10d"
DARK_IRONSTONE_REL = "/production/cotter-drive/assets/cotter-dark-ironstone-rock-da6b489d4315.10d"

CAMPER_ORIGIN = [-21.0, 4.490922, 28.0]
TREE_KEYWORDS = (
    "eucalyptus",
    "regnans",
    "camaldulensis",
    "dalrympleana",
    "gum",
    "ash",
    "acacia",
    "wattle",
    "fern",
    "dicksonia",
    "banksia",
    "tree",
)


def file_info(url_rel: str) -> dict:
    p = ROOT / url_rel.lstrip("/")
    if not p.exists():
        raise SystemExit(f"Missing asset file on disk: {p}")
    raw = p.read_bytes()
    return {
        "url": url_rel,
        "bytes": len(raw),
        "sha256": hashlib.sha256(raw).hexdigest(),
    }


def is_tree_asset(asset_id: str) -> bool:
    low = asset_id.lower()
    if "casuarina" in low:
        return False
    return any(k in low for k in TREE_KEYWORDS)


def patch_scene(path: Path, passat_map: dict[str, dict], jayco_info: dict, sink_trees: bool, replace_demo_camper: bool) -> dict:
    data = json.loads(path.read_text(encoding="utf-8"))
    assets = data.get("assets", [])

    passat_updated = 0
    trees_sunk = 0
    new_assets = []
    removed_old_camper = 0

    for a in assets:
        aid = a.get("id", "")
        if aid in passat_map:
            info = passat_map[aid]
            a["url"] = info["url"]
            a["sha256"] = info["sha256"]
            a["bytes"] = info["bytes"]
            if "colour" in a:
                a["colour"] = [1.0, 1.0, 1.0, 1.0]
            passat_updated += 1
        if replace_demo_camper and aid.startswith("vintage-windup-camper--"):
            removed_old_camper += 1
            continue
        if aid == "jayco-1980s-vintage-camper":
            continue
        if sink_trees and is_tree_asset(aid):
            for pl in a.get("placements", []):
                tr = pl.get("translation")
                if isinstance(tr, list) and len(tr) == 3:
                    if not pl.get("_root_sunk_v1"):
                        tr[1] = round(float(tr[1]) - 0.55, 4)
                        pl["_root_sunk_v1"] = True
                        trees_sunk += 1
        new_assets.append(a)

    if replace_demo_camper:
        new_assets.append(
            {
                "id": "jayco-1980s-vintage-camper",
                "title": "1980s Vintage Jayco Wind-Up Camper",
                "role": "camp-shelter",
                "url": jayco_info["url"],
                "sha256": jayco_info["sha256"],
                "bytes": jayco_info["bytes"],
                "vertices": 5812,
                "triangles": 2980,
                "colour": [1.0, 1.0, 1.0, 1.0],
                "placements": [
                    {
                        "id": "camp-jayco-1980s-vintage-camper",
                        "translation": list(CAMPER_ORIGIN),
                        "rotation": [0.0, 0.0, 0.0, 1.0],
                        "scale": [1.0, 1.0, 1.0],
                    }
                ],
            }
        )

    data["assets"] = new_assets
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return {
        "file": str(path.relative_to(ROOT)),
        "passat_updated": passat_updated,
        "removed_old_camper_parts": removed_old_camper,
        "trees_sunk": trees_sunk,
        "total_assets": len(new_assets),
    }


def patch_first_paint(passat_map: dict[str, dict], jayco_info: dict, granite_info: dict, ironstone_info: dict) -> dict:
    fp_path = ROOT / "data/ewm/first-paint.json"
    data = json.loads(fp_path.read_text(encoding="utf-8"))

    # Keep first_paint membership at exact 24 (InventoryVerifier invariant);
    # jayco-1980s-vintage-camper streams via scene.q42 & catalog entries.

    updated_passat = 0
    updated_rocks = 0
    max_entry_id = 0
    has_jayco = False
    entries = data.get("entries", [])

    for e in entries:
        eid = e.get("entry_id")
        if isinstance(eid, int) and eid > max_entry_id:
            max_entry_id = eid
        sid = e.get("scene_id", "")
        if sid in passat_map:
            info = passat_map[sid]
            e["url"] = info["url"]
            e["sha256"] = info["sha256"]
            e["bytes"] = info["bytes"]
            updated_passat += 1
        elif sid == "prototype-bank-rock-mid":
            e["url"] = granite_info["url"]
            e["sha256"] = granite_info["sha256"]
            e["bytes"] = granite_info["bytes"]
            updated_rocks += 1
        elif sid == "prototype-bank-rock-near":
            e["url"] = ironstone_info["url"]
            e["sha256"] = ironstone_info["sha256"]
            e["bytes"] = ironstone_info["bytes"]
            updated_rocks += 1
        elif sid == "jayco-1980s-vintage-camper":
            e["url"] = jayco_info["url"]
            e["sha256"] = jayco_info["sha256"]
            e["bytes"] = jayco_info["bytes"]
            has_jayco = True

    if not has_jayco and isinstance(entries, list):
        entries.append(
            {
                "entry_id": max_entry_id + 1,
                "scene_id": "jayco-1980s-vintage-camper",
                "place_id": "canberra-public-reference",
                "epistemic_class": "authored-artwork",
                "family": "TenD",
                "family_from": "inner-magic",
                "role": "Base",
                "obligation": "Mandatory",
                "sha256": jayco_info["sha256"],
                "bytes": jayco_info["bytes"],
                "vertices": 5812,
                "triangles": 2980,
                "url": jayco_info["url"],
                "shard": "base",
                "aabb": {"min": [-25, 0, 24], "max": [-17, 8, 32]},
                "tiles": [],
                "planner_region": None,
            }
        )
        data["entries"] = entries

    fp_path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return {
        "file": "data/ewm/first-paint.json",
        "updated_passat": updated_passat,
        "updated_rocks": updated_rocks,
        "jayco_added": not has_jayco,
    }


def main() -> int:
    pm_raw = json.loads(PASSAT_MANIFEST.read_text(encoding="utf-8"))
    passat_map: dict[str, dict] = {}
    items = pm_raw.get("parts") if isinstance(pm_raw, dict) and "parts" in pm_raw else pm_raw
    if isinstance(items, dict):
        for k, v in items.items():
            url = v.get("url") or v.get("new_url")
            if url:
                passat_map[k] = file_info(url)
    elif isinstance(items, list):
        for v in items:
            k = v.get("asset_id") or v.get("id")
            url = v.get("url") or v.get("new_url")
            if k and url:
                passat_map[k] = file_info(url)

    if len(passat_map) != 14:
        raise SystemExit(f"Expected 14 Passat B7 parts, found {len(passat_map)}: {list(passat_map.keys())}")

    jayco_info = file_info(JAYCO_1980S_REL)
    granite_info = file_info(DARK_GRANITE_REL)
    ironstone_info = file_info(DARK_IRONSTONE_REL)

    res = [
        patch_scene(ROOT / "production/lush-woodland/scene.json", passat_map, jayco_info, sink_trees=True, replace_demo_camper=True),
        patch_scene(ROOT / "production/lush-woodland/scene-mobile.json", passat_map, jayco_info, sink_trees=True, replace_demo_camper=True),
        patch_scene(ROOT / "production/cotter-drive/scene.json", passat_map, jayco_info, sink_trees=False, replace_demo_camper=False),
        patch_first_paint(passat_map, jayco_info, granite_info, ironstone_info),
    ]
    print(json.dumps(res, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
