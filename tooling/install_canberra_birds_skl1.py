import json, os, shutil, hashlib, struct, math

COTTER_DIR = r"C:\github\webizen-website\production\cotter-drive"
ASSETS_DIR = os.path.join(COTTER_DIR, "assets")
SKL_DIR = os.path.join(COTTER_DIR, "skl1-rigged")

NEW_BIRDS = {
    "gymnorhina":     ("gymnorhina-tibicen-v2-skl1.10d", 1520),
    "corvus":         ("corvus-coronoides-v2-skl1.10d", 1512),
    "malurus_male":   ("malurus-cyaneus-male-v2-skl1.10d", 1144),
    "malurus_female": ("malurus-cyaneus-female-v2-skl1.10d", 1144),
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
    for key, (fname, tris) in NEW_BIRDS.items():
        src = os.path.join(SKL_DIR, fname)
        data = open(src, "rb").read()
        sha = hashlib.sha256(data).hexdigest()
        out_name = f"{fname[:-4]}-{sha[:12]}.10d"
        shutil.copyfile(src, os.path.join(ASSETS_DIR, out_name))
        installed[key] = {
            "url": f"/production/cotter-drive/assets/{out_name}",
            "sha256": sha,
            "tris": tris,
        }
        print(f"Installed SKL1 {key:16s} -> {out_name} ({len(data):,} B, {tris:,} tris)")

    bird_ids = {
        "cotter-gymnorhina-tibicen": 1520,
        "cotter-corvus-coronoides": 1512,
        "cotter-malurus-cyaneus-male": 1144,
        "cotter-malurus-cyaneus-female": 1144,
    }
    old_expanded = scene["expanded_triangle_count"]
    delta_tris = 0

    kept = []
    for a in scene["assets"]:
        if a["id"] in bird_ids:
            delta_tris -= len(a.get("placements", [])) * bird_ids[a["id"]]
        else:
            kept.append(a)

    # 1. Australian Magpie Territorial Families (12 birds across 3 families!)
    magpie_specs = [
        # Family 1: Field Studio open grassy clearing & lawn (right ahead of turning pad!)
        ("magpie-fam1-dad",     1516.5, 469.5,  0.60, 1.14),
        ("magpie-fam1-mum",     1514.2, 467.8,  1.25, 1.06),
        ("magpie-fam1-juv-a",   1515.4, 466.5,  0.90, 0.94),
        ("magpie-fam1-juv-b",   1511.8, 469.2, -0.45, 0.96),
        ("magpie-fam1-helper",  1508.5, 464.2,  1.80, 1.02),
        # Family 2: Cotter Road Valley grassy verge
        ("magpie-fam2-dad",     1406.0, 417.5,  0.40, 1.12),
        ("magpie-fam2-mum",     1403.5, 415.8, -0.80, 1.05),
        ("magpie-fam2-juv",     1405.0, 414.5,  1.10, 0.94),
        # Family 3: Cotter Campground grassy flat
        ("magpie-fam3-dad",      325.0,  76.5,  0.20, 1.14),
        ("magpie-fam3-mum",      322.6,  74.8,  1.00, 1.06),
        ("magpie-fam3-juv-a",    324.2,  73.6, -0.60, 0.94),
        ("magpie-fam3-juv-b",    327.8,  77.4,  2.00, 0.96),
    ]
    magpie_pl = [mk_pl(pid, x, height(x, z), z, yaw, sc) for pid, x, z, yaw, sc in magpie_specs]

    # 2. Australian Ravens / Crows (8 birds in pairs & scavenging parties!)
    raven_specs = [
        # Pair 1: Field Studio clearing edge & near picnic shelter
        ("raven-fs-a",          1504.5, 476.8,  0.80, 1.08),
        ("raven-fs-b",          1502.2, 478.6, -0.50, 1.02),
        # Pair 2: Field Studio east grassy verge
        ("raven-verge-a",       1528.8, 468.5, -1.35, 1.06),
        ("raven-verge-b",       1530.4, 466.4, -0.85, 1.00),
        # Pair 3: Cotter Road shoulder
        ("raven-valley-a",      1424.5, 423.8,  0.30, 1.05),
        ("raven-valley-b",      1427.2, 421.9,  1.15, 1.02),
        # Pair 4: Cotter Campground picnic shelter
        ("raven-cg-a",          -172.5, -64.0,  0.65, 1.08),
        ("raven-cg-b",          -176.8, -62.5, -0.95, 1.02),
    ]
    raven_pl = [mk_pl(pid, x, height(x, z), z, yaw, sc) for pid, x, z, yaw, sc in raven_specs]

    # 3. Superb Fairywren Families clustered right around the big Acacia pycnantha wattle bushes!
    # Nearest big bushes verified from scene.json:
    #   corridor-wattle-19: (1513.83, 455.60)  [12.1 m ahead-left of spawn]
    #   gateway-hero-6:     (1532.00, 474.00)  [14.4 m ahead-right of spawn]
    #   gateway-hero-5:     (1500.00, 468.00)  [25.0 m near Field Studio]
    #   corridor-wattle-23: (1484.95, 467.49)  [near grassland wombats]
    wren_male_specs = [
        ("fairywren-wattle19-male", 1513.83, 455.60, 0.40, 1.45),
        ("fairywren-hero6-male",    1532.00, 474.00, 1.20, 1.45),
        ("fairywren-hero5-male",    1500.00, 468.00, -0.70, 1.45),
        ("fairywren-wattle23-male", 1484.95, 467.49, 2.10, 1.45),
    ]
    wren_female_specs = [
        # Around corridor-wattle-19 (3 females/helpers with the cobalt male)
        ("fairywren-wattle19-f1",   1513.83, 455.60, 1.50, 1.38),
        ("fairywren-wattle19-f2",   1513.83, 455.60, 2.80, 1.35),
        ("fairywren-wattle19-f3",   1513.83, 455.60, 4.10, 1.32),
        # Around gateway-hero-6 (2 females)
        ("fairywren-hero6-f1",      1532.00, 474.00, 2.50, 1.38),
        ("fairywren-hero6-f2",      1532.00, 474.00, 4.30, 1.34),
        # Around gateway-hero-5 (3 females)
        ("fairywren-hero5-f1",      1500.00, 468.00, 0.90, 1.38),
        ("fairywren-hero5-f2",      1500.00, 468.00, 2.40, 1.34),
        ("fairywren-hero5-f3",      1500.00, 468.00, 4.20, 1.36),
        # Around corridor-wattle-23 (2 females)
        ("fairywren-wattle23-f1",   1484.95, 467.49, 0.60, 1.36),
        ("fairywren-wattle23-f2",   1484.95, 467.49, 3.60, 1.34),
    ]
    # Offset initial positions cleanly around bush perimeter (r = 1.85 m) so they never spawn inside the trunk
    wren_male_pl = []
    for idx, (pid, bx, bz, ang, sc) in enumerate(wren_male_specs):
        x = bx + 1.85 * math.cos(ang); z = bz + 1.85 * math.sin(ang)
        wren_male_pl.append(mk_pl(pid, x, height(x, z), z, ang + 1.5, sc))
    wren_female_pl = []
    for idx, (pid, bx, bz, ang, sc) in enumerate(wren_female_specs):
        r = 1.75 + (idx % 3) * 0.35
        x = bx + r * math.cos(ang); z = bz + r * math.sin(ang)
        wren_female_pl.append(mk_pl(pid, x, height(x, z), z, ang + 1.5, sc))

    # Insert right after cotter-dacelo-novaeguineae
    insert_at = next(i for i, a in enumerate(kept) if a["id"] == "cotter-dacelo-novaeguineae") + 1
    additions = [
        ("cotter-gymnorhina-tibicen",     "gymnorhina",     magpie_pl),
        ("cotter-corvus-coronoides",      "corvus",         raven_pl),
        ("cotter-malurus-cyaneus-male",   "malurus_male",   wren_male_pl),
        ("cotter-malurus-cyaneus-female", "malurus_female", wren_female_pl),
    ]
    for offset, (aid, key, pls) in enumerate(additions):
        kept.insert(insert_at + offset, {
            "id": aid,
            "url": installed[key]["url"],
            "sha256": installed[key]["sha256"],
            "colour": [1, 1, 1, 1],
            "placements": pls,
        })
        delta_tris += len(pls) * installed[key]["tris"]

    scene["assets"] = kept
    scene["expanded_triangle_count"] = old_expanded + delta_tris

    with open(scene_path, "w", encoding="utf-8") as f:
        json.dump(scene, f, indent=2)
        f.write("\n")

    print(f"\nMounted Magpie families (12), Australian Ravens (8), and Superb Fairywrens (4M+10F = 14) -> {len(kept)} scene assets.")
    print(f"expanded_triangle_count: {old_expanded:,} -> {scene['expanded_triangle_count']:,} (delta {delta_tris:+,})")

if __name__ == "__main__":
    main()
