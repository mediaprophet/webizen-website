import json, os, shutil, hashlib

COTTER_DIR = r"C:\github\webizen-website\production\cotter-drive"
ASSETS_DIR = os.path.join(COTTER_DIR, "assets")
SKL_DIR = os.path.join(COTTER_DIR, "skl1-rigged")

UPGRADES = {
    "cotter-macropus-giganteus":         ("macropus-giganteus-v2-skl1-graze.10d",   38056, 6520),
    "cotter-macropus-giganteus-bounder": ("macropus-giganteus-v2-skl1-bound.10d",   38056, 6520),
    "cotter-wallabia-bicolor":           ("wallabia-bicolor-v2-skl1.10d",           24664, 5708),
    "cotter-vombatus-ursinus":           ("vombatus-ursinus-v2-skl1.10d",           23903, 5980),
    "cotter-dacelo-novaeguineae":        ("dacelo-novaeguineae-flight-v2-skl1.10d", 18402, 6381),
    "cotter-ornithorhynchus-anatinus":   ("ornithorhynchus-anatinus-v2-skl1.10d",   38911, 7684),
}

def main():
    scene_path = os.path.join(COTTER_DIR, "scene.json")
    scene = json.load(open(scene_path, "r", encoding="utf-8"))
    old_expanded = scene["expanded_triangle_count"]
    delta_tris = 0

    for a in scene["assets"]:
        aid = a["id"]
        if aid not in UPGRADES:
            continue
        fname, old_tris, new_tris = UPGRADES[aid]
        src = os.path.join(SKL_DIR, fname)
        data = open(src, "rb").read()
        sha = hashlib.sha256(data).hexdigest()
        out_name = f"{fname[:-4]}-lod1-{sha[:12]}.10d"
        shutil.copyfile(src, os.path.join(ASSETS_DIR, out_name))
        a["url"] = f"/production/cotter-drive/assets/{out_name}"
        a["sha256"] = sha
        n = len(a.get("placements", []))
        delta_tris += n * (new_tris - old_tris)
        print(f"Upgraded {aid:34s} ({n:2d} inst): {old_tris:,} -> {new_tris:,} tris ({len(data):,} B)")

    scene["expanded_triangle_count"] = old_expanded + delta_tris
    with open(scene_path, "w", encoding="utf-8") as f:
        json.dump(scene, f, indent=2)
        f.write("\n")
    print(f"\nscene.json expanded_triangle_count: {old_expanded:,} -> {scene['expanded_triangle_count']:,} (delta {delta_tris:+,})")

if __name__ == "__main__":
    main()
