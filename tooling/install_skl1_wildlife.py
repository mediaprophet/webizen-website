import json, os, shutil, hashlib, struct, math

COTTER_DIR = r"C:\github\webizen-website\production\cotter-drive"
ASSETS_DIR = os.path.join(COTTER_DIR, "assets")
SKL_DIR = os.path.join(COTTER_DIR, "skl1-rigged")

SKL_FILES = {
    "macropus_graze": ("macropus-giganteus-v2-skl1-graze.10d", 38056),
    "macropus_bound": ("macropus-giganteus-v2-skl1-bound.10d", 38056),
    "wallabia":       ("wallabia-bicolor-v2-skl1.10d", 24664),
    "vombatus":       ("vombatus-ursinus-v2-skl1.10d", 23903),
    "dacelo":         ("dacelo-novaeguineae-flight-v2-skl1.10d", 18402),
    "cacatua":        ("cacatua-galerita-flight-v2-skl1.10d", 2804),
    "ornithorhynchus":("ornithorhynchus-anatinus-v2-skl1.10d", 38911),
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
    s = math.sin(h); c = math.cos(h)
    n = math.hypot(s, c)
    return [0.0, s / n, 0.0, c / n]

def mk_pl(pid, x, y, z, yaw, sc):
    return {
        "id": pid,
        "translation": [round(x, 3), round(y, 3), round(z, 3)],
        "rotation": yaw_quat(yaw),
        "scale": [sc, sc, sc],
    }

def main():
    scene_path = os.path.join(COTTER_DIR, "scene.json")
    region_path = os.path.join(COTTER_DIR, "region.json")
    scene = json.load(open(scene_path, "r", encoding="utf-8"))
    region = json.load(open(region_path, "r", encoding="utf-8"))
    height = load_heightfield(region)

    installed = {}
    for key, (fname, tris) in SKL_FILES.items():
        src = os.path.join(SKL_DIR, fname)
        data = open(src, "rb").read()
        sha = hashlib.sha256(data).hexdigest()
        stem = fname[:-4]
        out_name = f"{stem}-{sha[:12]}.10d"
        shutil.copyfile(src, os.path.join(ASSETS_DIR, out_name))
        installed[key] = {
            "url": f"/production/cotter-drive/assets/{out_name}",
            "sha256": sha,
            "tris": tris,
            "bytes": len(data),
        }
        print(f"Installed SKL1 {key:16s} -> {out_name} ({len(data):,} B, {tris:,} tris)")

    # Remove old wildlife entries from scene.json and track exact triangle delta
    old_tris_by_id = {
        "cotter-macropus-giganteus": 38056,
        "cotter-macropus-giganteus-hop": 38056,
        "cotter-macropus-giganteus-bounder": 38056,
        "cotter-wallabia-bicolor": 24664,
        "cotter-vombatus-ursinus": 23903,
        "cotter-dacelo-novaeguineae": 18402,
        "cotter-cacatua-galerita": 2804,
        "cotter-ornithorhynchus-anatinus": 38911,
    }
    old_expanded = scene["expanded_triangle_count"]
    delta_tris = 0

    existing_platypus = []
    existing_wombat = []
    existing_wallaby = []
    existing_kooka = []
    kept_assets = []
    insert_idx = None

    for a in scene["assets"]:
        aid = a["id"]
        if aid in old_tris_by_id:
            if insert_idx is None:
                insert_idx = len(kept_assets)
            delta_tris -= len(a.get("placements", [])) * old_tris_by_id[aid]
            if aid == "cotter-ornithorhynchus-anatinus":
                existing_platypus = a.get("placements", [])
            elif aid == "cotter-vombatus-ursinus":
                existing_wombat = [p for p in a.get("placements", []) if not p["id"].startswith("gateway-")]
            elif aid == "cotter-wallabia-bicolor":
                existing_wallaby = [p for p in a.get("placements", []) if not p["id"].startswith("gateway-")]
            elif aid == "cotter-dacelo-novaeguineae":
                existing_kooka = [p for p in a.get("placements", []) if not p["id"].startswith("gateway-")]
        else:
            kept_assets.append(a)

    if insert_idx is None:
        insert_idx = len(kept_assets)

    # 1. Eastern Grey Kangaroo FAMILY MOBS (Grazing & Alert Scan — feet planted, multi-age families!)
    graze_specs = [
        # Family Mob 1: Field Studio Open Meadow (visible right ahead from spawn!)
        ("mob1-alpha-buck",   1504.2, 456.8,  0.45, 1.12),
        ("mob1-adult-doe-a",  1501.4, 454.5,  1.15, 0.96),
        ("mob1-joey-at-foot", 1502.6, 453.2,  0.90, 0.62),
        ("mob1-adult-doe-b",  1498.6, 457.8, -0.55, 0.94),
        ("mob1-subadult",     1506.4, 451.6, -1.25, 0.78),
        # Family Mob 2: Cotter Road Valley Grassy Flat
        ("mob2-alpha-buck",   1396.0, 416.5,  0.80, 1.10),
        ("mob2-adult-doe",    1393.5, 414.2,  1.40, 0.95),
        ("mob2-joey",         1394.8, 413.0,  1.10, 0.60),
        ("mob2-subadult",     1399.2, 418.4, -0.70, 0.80),
        # Family Mob 3: Cotter Campground River Flat
        ("mob3-alpha-buck",    326.0,  81.5,  0.30, 1.14),
        ("mob3-adult-doe-a",   323.2,  79.4,  0.95, 0.97),
        ("mob3-joey-a",        324.4,  78.1,  0.75, 0.60),
        ("mob3-adult-doe-b",   329.4,  83.0, -0.60, 0.94),
        ("mob3-subadult",      321.5,  83.6,  1.85, 0.76),
    ]
    graze_pl = [mk_pl(pid, x, height(x, z), z, yaw, sc) for pid, x, z, yaw, sc in graze_specs]

    # 2. Eastern Grey Kangaroo BOUNDING FAMILY PAIRS (SKL1 saltatorial bound!)
    bound_specs = [
        # Pair 1: Bounding across Field Studio northern grassy clearing
        ("mob1-bound-doe",      1513.5, 474.5,  1.35, 0.98),
        ("mob1-bound-flyer",    1510.2, 472.2,  1.35, 0.78),
        # Pair 2: Bounding along Cotter Valley slope
        ("mob2-bound-doe",      1412.0, 424.0, -0.85, 1.00),
        ("mob2-bound-flyer",    1408.8, 421.8, -0.85, 0.80),
        # Pair 3: Bounding on Cotter Campground flat
        ("mob3-bound-doe",       338.0,  74.0,  0.50, 1.02),
        ("mob3-bound-flyer",     335.0,  71.8,  0.50, 0.82),
    ]
    bound_pl = [mk_pl(pid, x, height(x, z), z, yaw, sc) for pid, x, z, yaw, sc in bound_specs]

    # 3. Swamp Wallabies (woodland undergrowth edges, SKL1 agile hop)
    wallaby_pl = [
        mk_pl("gateway-wallaby-1", 1490.5, height(1490.5, 447.0), 447.0,  0.65, 1.00),
        mk_pl("gateway-wallaby-2", 1486.0, height(1486.0, 464.0), 464.0, -1.10, 0.94),
    ] + existing_wallaby[:4]

    # 4. Bare-nosed Wombats (LONG NATIVE TUSSOCK GRASSLANDS & RIVERBANK BURROW TERRACES!)
    wombat_pl = [
        # Tucked in dense tall kangaroo-grass/lomandra tussocks west of Field Studio
        mk_pl("grassland-wombat-1", 1489.5, height(1489.5, 471.5), 471.5,  1.45, 1.06),
        mk_pl("grassland-wombat-2", 1485.8, height(1485.8, 468.8), 468.8, -0.60, 0.96),
        # Cotter River alluvial bank burrow terrace (near platypus habitat!)
        mk_pl("riverbank-wombat-1", -218.5, height(-218.5, -88.5), -88.5,  0.40, 1.04),
        mk_pl("riverbank-wombat-2", -224.0, height(-224.0, -91.0), -91.0, -1.20, 0.98),
        mk_pl("riverbank-wombat-3", -668.0, height(-668.0, -198.0), -198.0, 0.85, 1.02),
        mk_pl("riverbank-wombat-4", -674.5, height(-674.5, -203.0), -203.0, -0.45, 0.94),
    ]
    # Add dense native Themeda kangaroo-grass & Lomandra tussock cover right around the grassland wombats!
    for a in kept_assets:
        if a["id"] == "cotter-themeda-triandra":
            extra_grass = [
                (1489.0, 470.4, 1.45), (1490.6, 472.2, 1.50), (1488.2, 472.5, 1.40),
                (1486.5, 469.8, 1.55), (1484.8, 468.2, 1.45), (1487.2, 467.8, 1.38),
                (1491.2, 470.8, 1.42), (1485.4, 470.5, 1.48),
            ]
            for gi, (gx, gz, gsc) in enumerate(extra_grass):
                a["placements"].append(mk_pl(f"wombat-tallgrass-{gi}", gx, height(gx, gz), gz, gi * 0.9, gsc))
            delta_tris += len(extra_grass) * 2490
        elif a["id"] == "cotter-lomandra-longifolia":
            extra_lom = [
                (1488.8, 471.8, 1.35), (1486.0, 468.0, 1.40),
                (1490.2, 470.2, 1.30), (1484.5, 469.5, 1.35),
            ]
            for li, (lx, lz, lsc) in enumerate(extra_lom):
                a["placements"].append(mk_pl(f"wombat-tussock-{li}", lx, height(lx, lz), lz, li * 1.2, lsc))
            delta_tris += len(extra_lom) * 2064

    # 5. Sulphur-crested Cockatoo Flock (8 snow-white & sulphur-yellow cockatoos wheeling overhead!)
    cockatoo_specs = [
        # Lively flock of 5 wheeling over Field Studio eucalyptus canopy (clearly visible from spawn!)
        ("cockatoo-flock-fs-1", 1508.0, 468.0,  7.2,  0.30, 1.35),
        ("cockatoo-flock-fs-2", 1511.2, 470.5,  7.8,  0.35, 1.30),
        ("cockatoo-flock-fs-3", 1504.8, 471.2,  8.4,  0.25, 1.32),
        ("cockatoo-flock-fs-4", 1514.0, 465.8,  6.8,  0.40, 1.28),
        ("cockatoo-flock-fs-5", 1501.5, 466.0,  9.0,  0.20, 1.34),
        # Flock of 3 wheeling over Cotter River & Campground
        ("cockatoo-flock-cg-1",  324.0,  76.0,  9.5, -0.50, 1.35),
        ("cockatoo-flock-cg-2",  328.5,  79.2, 10.2, -0.45, 1.30),
        ("cockatoo-flock-cg-3", -180.0, -56.0,  9.0,  1.10, 1.35),
    ]
    cockatoo_pl = [mk_pl(pid, x, height(x, z) + alt, z, yaw, sc) for pid, x, z, alt, yaw, sc in cockatoo_specs]

    # 6. Laughing Kookaburras (SKL1 wingbeat + glide)
    kooka_pl = [
        mk_pl("gateway-kookaburra-soar-1", 1505.0, height(1505.0, 464.0) + 6.4, 464.0,  0.40, 1.35),
        mk_pl("gateway-kookaburra-soar-2", 1519.0, height(1519.0, 478.0) + 7.6, 478.0, -1.20, 1.30),
        mk_pl("gateway-kookaburra-soar-3", 1493.0, height(1493.0, 453.0) + 5.8, 453.0,  2.10, 1.35),
    ] + existing_kooka[:3]

    # 7. Platypus swimming in Cotter River along shaded banks
    platypus_pl = existing_platypus[:6]

    new_wildlife = [
        ("cotter-macropus-giganteus",         "macropus_graze",  graze_pl),
        ("cotter-macropus-giganteus-bounder", "macropus_bound",  bound_pl),
        ("cotter-wallabia-bicolor",           "wallabia",        wallaby_pl),
        ("cotter-vombatus-ursinus",           "vombatus",        wombat_pl),
        ("cotter-cacatua-galerita",           "cacatua",         cockatoo_pl),
        ("cotter-dacelo-novaeguineae",        "dacelo",          kooka_pl),
        ("cotter-ornithorhynchus-anatinus",   "ornithorhynchus", platypus_pl),
    ]

    for offset, (aid, key, pls) in enumerate(new_wildlife):
        kept_assets.insert(insert_idx + offset, {
            "id": aid,
            "url": installed[key]["url"],
            "sha256": installed[key]["sha256"],
            "colour": [1, 1, 1, 1],
            "placements": pls,
        })
        delta_tris += len(pls) * installed[key]["tris"]

    scene["assets"] = kept_assets
    scene["expanded_triangle_count"] = old_expanded + delta_tris

    with open(scene_path, "w", encoding="utf-8") as f:
        json.dump(scene, f, indent=2)
        f.write("\n")

    print(f"\nMounted 7 SKL1 skeletal wildlife species ({len(kept_assets)} total scene assets).")
    print(f"expanded_triangle_count: {old_expanded:,} -> {scene['expanded_triangle_count']:,} (delta {delta_tris:+,})")

if __name__ == "__main__":
    main()
