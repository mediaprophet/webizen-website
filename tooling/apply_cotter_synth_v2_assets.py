import json, os, shutil, hashlib, struct, math

SYNTH_PROD = r"C:\github\synth\production"
COTTER_DIR = r"C:\github\webizen-website\production\cotter-drive"
ASSETS_DIR = os.path.join(COTTER_DIR, "assets")

# All 8 verified Synth v2 .10d assets (production16, visually reviewed PNGs)
V2_SOURCES = {
    "workshop": (
        os.path.join(SYNTH_PROD, "cotter-v2-workshop", "commons-rig-workshop-v2.10d"),
        "commons-rig-workshop-v2",
        952,
    ),
    "picnic_shelter": (
        os.path.join(SYNTH_PROD, "cotter-v2-picnic-shelter", "cotter-picnic-shelter-v2.10d"),
        "cotter-picnic-shelter-v2",
        368,
    ),
    "macropus_stand": (
        os.path.join(SYNTH_PROD, "cotter-v2-macropus-stand", "macropus-giganteus-v2.10d"),
        "macropus-giganteus-v2",
        38056,
    ),
    "macropus_hop": (
        os.path.join(SYNTH_PROD, "cotter-v2b-macropus-hop", "macropus-giganteus-hop-v2.10d"),
        "macropus-giganteus-hop-v2",
        38056,
    ),
    "vombatus": (
        os.path.join(SYNTH_PROD, "cotter-v2-vombatus", "vombatus-ursinus-v2.10d"),
        "vombatus-ursinus-v2",
        23903,
    ),
    "wallabia": (
        os.path.join(SYNTH_PROD, "cotter-v2-wallabia", "wallabia-bicolor-v2.10d"),
        "wallabia-bicolor-v2",
        24664,
    ),
    "dacelo_flight": (
        os.path.join(SYNTH_PROD, "cotter-v2b-dacelo-flight", "dacelo-novaeguineae-flight-v2.10d"),
        "dacelo-novaeguineae-flight-v2",
        18402,
    ),
    "ornithorhynchus": (
        os.path.join(SYNTH_PROD, "cotter-v2-ornithorhynchus", "ornithorhynchus-anatinus-v2.10d"),
        "ornithorhynchus-anatinus-v2",
        38911,
    ),
}

def load_heightfield(region):
    t = region["terrain"]
    f32_path = os.path.join(COTTER_DIR, os.path.basename(t["url"]))
    raw = open(f32_path, "rb").read()
    nx, nz = t["size"]
    vals = struct.unpack(f"<{nx*nz}f", raw)
    ox, oz = t["origin"]
    sp = t["spacing"]
    def sample(x, z):
        fx = max(0.0, min(nx - 1.0001, (x - ox) / sp))
        fz = max(0.0, min(nz - 1.0001, (z - oz) / sp))
        ix = int(fx); iz = int(fz)
        tx = fx - ix; tz = fz - iz
        h00 = vals[iz * nx + ix]
        h10 = vals[iz * nx + ix + 1]
        h01 = vals[(iz + 1) * nx + ix]
        h11 = vals[(iz + 1) * nx + ix + 1]
        return (h00*(1-tx) + h10*tx)*(1-tz) + (h01*(1-tx) + h11*tx)*tz
    return sample

def yaw_quat(yaw_rad):
    h = yaw_rad * 0.5
    s = math.sin(h)
    c = math.cos(h)
    n = math.hypot(s, c)
    return [0.0, s / n, 0.0, c / n]

def install_assets():
    installed = {}
    for key, (src, stem, tris) in V2_SOURCES.items():
        data = open(src, "rb").read()
        sha = hashlib.sha256(data).hexdigest()
        fname = f"{stem}-{sha[:12]}.10d"
        dst = os.path.join(ASSETS_DIR, fname)
        shutil.copyfile(src, dst)
        installed[key] = {
            "url": f"/production/cotter-drive/assets/{fname}",
            "sha256": sha,
            "tris": tris,
            "bytes": len(data),
        }
        print(f"Installed {key:16s} -> {fname} ({len(data):,} B, {tris:,} tris)")
    return installed

def main():
    scene_path = os.path.join(COTTER_DIR, "scene.json")
    region_path = os.path.join(COTTER_DIR, "region.json")
    scene = json.load(open(scene_path, "r", encoding="utf-8"))
    region = json.load(open(region_path, "r", encoding="utf-8"))
    height = load_heightfield(region)
    installed = install_assets()

    # Exact old triangle counts of replaced boot assets (verified via synth_verify_outputs)
    OLD_WORKSHOP_TRIS = 4096
    OLD_MACROPUS_TRIS = 7199

    # Track delta from scene.json's current expanded_triangle_count (11002046)
    old_expanded = scene["expanded_triangle_count"]
    delta_tris = 0

    # Grab existing placements from region.json before promoting those species into scene.json
    promoted_ids = {
        "cotter-wallabia-bicolor",
        "cotter-dacelo-novaeguineae",
        "cotter-vombatus-ursinus",
        "cotter-ornithorhynchus-anatinus",
        "cotter-cotter-picnic-shelter",
    }
    region_placements = {}
    for g in region.get("scenery", []):
        kept = []
        for a in g.get("assets", []):
            if a["id"] in promoted_ids:
                region_placements[a["id"]] = a.get("placements", [])
            else:
                kept.append(a)
        g["assets"] = kept

    # Remove any prior v2 added ids if script is re-run idempotently
    v2_added_ids = {
        "cotter-macropus-giganteus-hop",
        "cotter-wallabia-bicolor",
        "cotter-dacelo-novaeguineae",
        "cotter-vombatus-ursinus",
        "cotter-ornithorhynchus-anatinus",
        "cotter-cotter-picnic-shelter",
    }
    # Guard against accidental double-run delta drift
    already_v2 = any(a["id"] == "cotter-macropus-giganteus-hop" for a in scene["assets"])
    if already_v2:
        raise RuntimeError("scene.json already has cotter-macropus-giganteus-hop; aborting to avoid double-applying delta")

    # 1. Update existing workshop & kangaroo entries in scene.json
    macropus_placements = []
    for a in scene["assets"]:
        if a["id"] == "cotter-commons-rig-workshop":
            old_n = len(a.get("placements", []))
            delta_tris -= old_n * OLD_WORKSHOP_TRIS
            a["url"] = installed["workshop"]["url"]
            a["sha256"] = installed["workshop"]["sha256"]
            # Real-world architectural scale (7.3 m x 5.3 m x 3.7 m)
            for p in a["placements"]:
                p["scale"] = [1.0, 1.0, 1.0]
            delta_tris += len(a["placements"]) * installed["workshop"]["tris"]
        elif a["id"] == "cotter-macropus-giganteus":
            old_n = len(a.get("placements", []))
            delta_tris -= old_n * OLD_MACROPUS_TRIS
            a["url"] = installed["macropus_stand"]["url"]
            a["sha256"] = installed["macropus_stand"]["sha256"]
            # Keep 3 hero kangaroos right in front of Field Studio + add 2 more in view of spawn,
            # plus 11 meadow/road kangaroos = 16 total
            existing = a.get("placements", [])
            chosen = list(existing[:3])
            extra_spawn_roos = [
                ("gateway-hero-15", 1515.0, 474.0, 0.95, 1.04),
                ("gateway-hero-16", 1495.5, 468.5, -0.75, 0.98),
            ]
            for pid, x, z, yaw, sc in extra_spawn_roos:
                chosen.append({
                    "id": pid,
                    "translation": [round(x, 3), round(height(x, z), 3), round(z, 3)],
                    "rotation": yaw_quat(yaw),
                    "scale": [sc, sc, sc],
                })
            chosen.extend(existing[3:14])
            a["placements"] = chosen
            macropus_placements = chosen
            delta_tris += len(chosen) * installed["macropus_stand"]["tris"]

    # 2. Build paired hop-pose kangaroo slots (initially parked underground; swapped live in play.rs)
    hop_placements = []
    for p in macropus_placements:
        t = p["translation"]
        hop_placements.append({
            "id": p["id"] + "-hop",
            "translation": [t[0], round(t[1] - 500.0, 3), t[2]],
            "rotation": list(p["rotation"]),
            "scale": [0.01, 0.01, 0.01],
        })

    # 3. Swamp Wallabies (2 near Field Studio woodland edge + existing 6)
    wallabia_pl = [
        {
            "id": "gateway-wallaby-1",
            "translation": [1511.5, round(height(1511.5, 449.0), 3), 449.0],
            "rotation": yaw_quat(0.65),
            "scale": [1.0, 1.0, 1.0],
        },
        {
            "id": "gateway-wallaby-2",
            "translation": [1492.0, round(height(1492.0, 463.0), 3), 463.0],
            "rotation": yaw_quat(-1.1),
            "scale": [0.95, 0.95, 0.95],
        },
    ] + region_placements.get("cotter-wallabia-bicolor", [])

    # 4. Bare-nosed Wombats (2 grazing near Field Studio + existing 6)
    vombatus_pl = [
        {
            "id": "gateway-wombat-1",
            "translation": [1516.8, round(height(1516.8, 456.2), 3), 456.2],
            "rotation": yaw_quat(1.8),
            "scale": [1.05, 1.05, 1.05],
        },
        {
            "id": "gateway-wombat-2",
            "translation": [1503.5, round(height(1503.5, 474.5), 3), 474.5],
            "rotation": yaw_quat(-0.5),
            "scale": [0.98, 0.98, 0.98],
        },
    ] + region_placements.get("cotter-vombatus-ursinus", [])

    # 5. Laughing Kookaburras (spread-wing soaring flight: 3 over Field Studio + existing 3)
    dacelo_pl = [
        {
            "id": "gateway-kookaburra-soar-1",
            "translation": [1506.0, round(height(1506.0, 465.0) + 6.2, 3), 465.0],
            "rotation": yaw_quat(0.4),
            "scale": [1.35, 1.35, 1.35],
        },
        {
            "id": "gateway-kookaburra-soar-2",
            "translation": [1518.0, round(height(1518.0, 478.0) + 7.5, 3), 478.0],
            "rotation": yaw_quat(-1.2),
            "scale": [1.30, 1.30, 1.30],
        },
        {
            "id": "gateway-kookaburra-soar-3",
            "translation": [1494.0, round(height(1494.0, 454.0) + 5.8, 3), 454.0],
            "rotation": yaw_quat(2.1),
            "scale": [1.35, 1.35, 1.35],
        },
    ]
    for p in region_placements.get("cotter-dacelo-novaeguineae", []):
        p2 = dict(p)
        t = list(p["translation"])
        t[1] = round(t[1] + 5.5, 3)
        p2["translation"] = t
        p2["scale"] = [1.3, 1.3, 1.3]
        dacelo_pl.append(p2)

    # 6. Platypus swimming in Cotter River (keep 6 well-spaced from region)
    platypus_pl = region_placements.get("cotter-ornithorhynchus-anatinus", [])[:6]

    # 7. Cotter Reserve Hardwood & Colorbond Picnic Shelter (1 at Field Studio clearing + existing 2)
    shelter_pl = [
        {
            "id": "gateway-picnic-shelter",
            "translation": [1500.5, round(height(1500.5, 483.5), 3), 483.5],
            "rotation": yaw_quat(0.55),
            "scale": [1.0, 1.0, 1.0],
        }
    ]
    for p in region_placements.get("cotter-cotter-picnic-shelter", []):
        p2 = dict(p)
        p2["scale"] = [1.0, 1.0, 1.0]
        shelter_pl.append(p2)

    new_assets = [
        {
            "id": "cotter-macropus-giganteus-hop",
            "url": installed["macropus_hop"]["url"],
            "sha256": installed["macropus_hop"]["sha256"],
            "colour": [1, 1, 1, 1],
            "placements": hop_placements,
        },
        {
            "id": "cotter-wallabia-bicolor",
            "url": installed["wallabia"]["url"],
            "sha256": installed["wallabia"]["sha256"],
            "colour": [1, 1, 1, 1],
            "placements": wallabia_pl,
        },
        {
            "id": "cotter-vombatus-ursinus",
            "url": installed["vombatus"]["url"],
            "sha256": installed["vombatus"]["sha256"],
            "colour": [1, 1, 1, 1],
            "placements": vombatus_pl,
        },
        {
            "id": "cotter-dacelo-novaeguineae",
            "url": installed["dacelo_flight"]["url"],
            "sha256": installed["dacelo_flight"]["sha256"],
            "colour": [1, 1, 1, 1],
            "placements": dacelo_pl,
        },
        {
            "id": "cotter-ornithorhynchus-anatinus",
            "url": installed["ornithorhynchus"]["url"],
            "sha256": installed["ornithorhynchus"]["sha256"],
            "colour": [1, 1, 1, 1],
            "placements": platypus_pl,
        },
        {
            "id": "cotter-cotter-picnic-shelter",
            "url": installed["picnic_shelter"]["url"],
            "sha256": installed["picnic_shelter"]["sha256"],
            "colour": [1, 1, 1, 1],
            "placements": shelter_pl,
        },
    ]

    key_for_id = {
        "cotter-macropus-giganteus-hop": "macropus_hop",
        "cotter-wallabia-bicolor": "wallabia",
        "cotter-vombatus-ursinus": "vombatus",
        "cotter-dacelo-novaeguineae": "dacelo_flight",
        "cotter-ornithorhynchus-anatinus": "ornithorhynchus",
        "cotter-cotter-picnic-shelter": "picnic_shelter",
    }

    # Insert new assets right after cotter-macropus-giganteus (before vehicle meshes)
    insert_at = next(i for i, a in enumerate(scene["assets"]) if a["id"] == "cotter-macropus-giganteus") + 1
    for offset, na in enumerate(new_assets):
        scene["assets"].insert(insert_at + offset, na)
        delta_tris += len(na["placements"]) * installed[key_for_id[na["id"]]]["tris"]

    new_expanded = old_expanded + delta_tris
    scene["expanded_triangle_count"] = new_expanded

    with open(scene_path, "w", encoding="utf-8") as f:
        json.dump(scene, f, indent=2)
        f.write("\n")
    with open(region_path, "w", encoding="utf-8") as f:
        json.dump(region, f, indent=2)
        f.write("\n")

    print(f"\nUpdated scene.json ({len(scene['assets'])} assets) and region.json.")
    print(f"expanded_triangle_count: {old_expanded:,} -> {new_expanded:,} (delta {delta_tris:+,})")

if __name__ == "__main__":
    main()
