#!/usr/bin/env python3
"""
Upgrade Cotter Drive / Field Studio wildlife to SKL1-rigged Neural PBR Holographic .10d v2
heroes and add Buddy, native camp birds, marsupials, monotremes, and personal era vehicles.
Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / Permissive Commons.
"""
import hashlib
import json
import math
import pathlib
import shutil
import struct

COTTER_DIR = (pathlib.Path(__file__).resolve().parents[0] / 'production/cotter-drive')
ASSETS_DIR = COTTER_DIR / "assets"
SRC_NEURAL = (pathlib.Path(__file__).resolve().parents[1] / 'synth/production/colab-neural')
DEST_NEURAL = (pathlib.Path(__file__).resolve().parents[0] / 'production/world-expansion-neural')
SCRIPTS_DIR = (pathlib.Path(__file__).resolve().parents[1] / 'synth/scripts/world-expansion')


def load_heightfield(region: dict):
    t = region["terrain"]
    f32_path = COTTER_DIR / pathlib.Path(t["url"]).name
    raw = f32_path.read_bytes()
    nx, nz = t["size"]
    vals = struct.unpack(f"<{nx * nz}f", raw)
    ox, oz = t["origin"]
    sp = t["spacing"]

    def sample(x: float, z: float) -> float:
        fx = max(0.0, min(nx - 1.0001, (x - ox) / sp))
        fz = max(0.0, min(nz - 1.0001, (z - oz) / sp))
        ix, iz = int(fx), int(fz)
        tx, tz = fx - ix, fz - iz
        h00 = vals[iz * nx + ix]
        h10 = vals[iz * nx + ix + 1]
        h01 = vals[(iz + 1) * nx + ix]
        h11 = vals[(iz + 1) * nx + ix + 1]
        return (h00 * (1 - tx) + h10 * tx) * (1 - tz) + (h01 * (1 - tx) + h11 * tx) * tz

    return sample


def yaw_quat(yaw_rad: float) -> list[float]:
    h = yaw_rad * 0.5
    s, c = math.sin(h), math.cos(h)
    n = math.hypot(s, c)
    return [0.0, round(s / n, 6), 0.0, round(c / n, 6)]


def inspect_glb(slug: str) -> dict:
    d = SRC_NEURAL / slug
    glb = d / "output.glb"
    if not glb.exists():
        glbs = sorted(d.glob("*.glb"))
        if not glbs:
            return {"tris": 25000, "min_y": -0.5, "ext_x": 1.0, "ext_y": 1.0, "ext_z": 1.0}
        glb = glbs[0]
    raw = glb.read_bytes()
    jlen = struct.unpack_from("<I", raw, 12)[0]
    g = json.loads(raw[20 : 20 + jlen])
    prim = g["meshes"][0]["primitives"][0]
    pos_acc = g["accessors"][prim["attributes"]["POSITION"]]
    idx_acc = g["accessors"][prim["indices"]]
    mn, mx = pos_acc["min"], pos_acc["max"]
    ext = [mx[i] - mn[i] for i in range(3)]
    return {
        "tris": idx_acc["count"] // 3,
        "min_y": mn[1],
        "ext_x": ext[0],
        "ext_y": ext[1],
        "ext_z": ext[2],
    }


def neural_10d_path(slug: str) -> pathlib.Path:
    p1 = SRC_NEURAL / slug / "10d-v2" / "output-archetype.10d"
    return p1 if p1.exists() else (SRC_NEURAL / slug / "output-archetype.10d")


def install_asset(slug: str) -> dict:
    src = neural_10d_path(slug)
    data = src.read_bytes()
    sha = hashlib.sha256(data).hexdigest()
    out_name = f"{slug}-neural-skl1-{sha[:12]}.10d"
    out_path = ASSETS_DIR / out_name
    if not out_path.exists():
        shutil.copy2(src, out_path)
    meta = inspect_glb(slug)
    meta["url"] = f"/production/cotter-drive/assets/{out_name}"
    meta["sha256"] = sha
    meta["bytes"] = len(data)
    return meta


def scale_for_height(meta: dict, target_h: float) -> float:
    return round(target_h / max(meta["ext_y"], 0.05), 4)


def scale_for_length(meta: dict, target_len: float) -> float:
    max_h = max(meta["ext_x"], meta["ext_z"], 0.05)
    return round(target_len / max_h, 4)


def mk_pl(pid: str, x: float, y: float, z: float, yaw: float, sc: float) -> dict:
    return {
        "id": pid,
        "translation": [round(x, 3), round(y, 3), round(z, 3)],
        "rotation": yaw_quat(yaw),
        "scale": [round(sc, 4), round(sc, 4), round(sc, 4)],
    }


def main():
    scene_path = COTTER_DIR / "scene.json"
    region_path = COTTER_DIR / "region.json"
    scene = json.loads(scene_path.read_text(encoding="utf-8"))
    region = json.loads(region_path.read_text(encoding="utf-8"))
    height = load_heightfield(region)

    # 1. Existing Cotter wildlife IDs to upgrade in-place to SKL1-rigged Neural PBR .10d v2
    # Maps asset_id -> (slug, target_height_m)
    UPGRADE_EXISTING = {
        "cotter-gymnorhina-tibicen": ("gymnorhina-tibicen", 0.42),
        "cotter-corvus-coronoides": ("corvus-coronoides", 0.50),
        "cotter-malurus-cyaneus-male": ("malurus-cyaneus", 0.22),
        "cotter-malurus-cyaneus-female": ("malurus-cyaneus", 0.19),
        "cotter-dacelo-novaeguineae": ("dacelo-novaeguineae", 0.44),
        "cotter-cacatua-galerita": ("cacatua-galerita", 0.50),
        "cotter-macropus-giganteus": ("macropus-giganteus", 1.55),
        "cotter-macropus-giganteus-bounder": ("macropus-giganteus", 1.55),
    }

    # New camp & bushland hero IDs (remove any prior run's entries for idempotency)
    NEW_HERO_SPECS = [
        # Buddy (Border Collie) right beside Field Studio camp pad, facing visitor!
        (
            "cotter-buddy-border-collie",
            "canis-lupus-familiaris-border-collie",
            "height",
            0.56,
            [
                ("buddy-field-studio-camp", 1519.2, 465.2, 0.0, 2.55, 1.0),
            ],
        ),
        # Pied Currawongs around Field Studio & campground
        (
            "cotter-strepera-graculina",
            "strepera-graculina",
            "height",
            0.46,
            [
                ("currawong-fs-a", 1511.2, 474.5, 0.0, 0.70, 1.02),
                ("currawong-fs-b", 1509.4, 472.8, 0.0, -0.55, 0.98),
                ("currawong-verge-a", 1526.0, 456.5, 0.0, 1.40, 1.00),
                ("currawong-cg-a", 318.5, 72.0, 0.0, 0.25, 1.02),
            ],
        ),
        # Satin Bowerbirds tending shaded bushland bower near wattle/eucalypt edge
        (
            "cotter-ptilonorhynchus-violaceus",
            "ptilonorhynchus-violaceus",
            "height",
            0.34,
            [
                ("bowerbird-male-bower", 1502.8, 466.2, 0.0, 0.95, 1.05),
                ("bowerbird-visitor-f", 1504.1, 467.0, 0.0, -2.10, 0.95),
            ],
        ),
        # Crimson Rosellas near Field Studio eucalypts
        (
            "cotter-platycercus-elegans",
            "platycercus-elegans",
            "height",
            0.36,
            [
                ("crimson-rosella-fs-1", 1507.5, 459.0, 0.0, 0.40, 1.02),
                ("crimson-rosella-fs-2", 1506.2, 457.8, 0.0, 1.85, 0.98),
                ("crimson-rosella-bough", 1506.0, 444.8, 3.2, -0.70, 1.00),
                ("crimson-rosella-cg", 331.0, 80.5, 0.0, 2.10, 1.00),
            ],
        ),
        # Eastern Rosellas on grassy verge
        (
            "cotter-platycercus-eximius",
            "platycercus-eximius",
            "height",
            0.33,
            [
                ("eastern-rosella-fs-1", 1521.5, 473.2, 0.0, -0.80, 1.02),
                ("eastern-rosella-fs-2", 1522.8, 474.0, 0.0, 2.30, 0.96),
                ("eastern-rosella-valley", 1412.5, 419.0, 0.0, 0.50, 1.00),
            ],
        ),
        # Rainbow Lorikeets in flowering eucalypts & wattles
        (
            "cotter-trichoglossus-moluccanus",
            "trichoglossus-moluccanus",
            "height",
            0.31,
            [
                ("lorikeet-wattle-1", 1515.2, 454.8, 1.6, 0.60, 1.02),
                ("lorikeet-wattle-2", 1514.4, 456.4, 1.8, -1.20, 0.98),
                ("lorikeet-euc-1", 1495.0, 462.8, 3.8, 1.10, 1.00),
                ("lorikeet-euc-2", 1493.8, 461.6, 4.1, -2.00, 1.00),
            ],
        ),
        # Galahs foraging on grassy flat
        (
            "cotter-eolophus-roseicapilla",
            "eolophus-roseicapilla",
            "height",
            0.36,
            [
                ("galah-fs-1", 1517.8, 475.5, 0.0, 0.30, 1.02),
                ("galah-fs-2", 1519.0, 476.4, 0.0, -1.40, 0.98),
                ("galah-fs-3", 1516.8, 477.1, 0.0, 1.90, 1.00),
                ("galah-valley-1", 1409.0, 421.5, 0.0, 0.80, 1.00),
            ],
        ),
        # Male Gang-gang Cockatoos perched in Yellow Box eucalypts
        (
            "cotter-callocephalon-fimbriatum",
            "callocephalon-fimbriatum",
            "height",
            0.36,
            [
                ("gang-gang-euc-1", 1505.2, 444.5, 4.0, 0.50, 1.04),
                ("gang-gang-euc-2", 1494.6, 463.2, 4.2, -0.90, 1.00),
            ],
        ),
        # Wedge-tailed Eagles soaring high over Cotter Valley
        (
            "cotter-aquila-audax",
            "aquila-audax",
            "height",
            1.15,
            [
                ("wedgetail-soar-1", 1465.0, 445.0, 24.0, 0.65, 1.05),
                ("wedgetail-soar-2", 1360.0, 395.0, 28.0, -1.10, 1.00),
            ],
        ),
        # Black Swans on Cotter River
        (
            "cotter-cygnus-atratus",
            "cygnus-atratus",
            "height",
            0.95,
            [
                ("black-swan-river-1", 312.0, 52.0, 0.0, 0.40, 1.02),
                ("black-swan-river-2", 316.5, 54.5, 0.0, 1.25, 0.96),
            ],
        ),
        # Koalas perched in eucalypt forks
        (
            "cotter-phascolarctos-cinereus",
            "phascolarctos-cinereus",
            "height",
            0.72,
            [
                ("koala-euc-fs", 1494.3, 462.4, 3.4, 0.85, 1.02),
                ("koala-euc-valley", 1506.1, 444.1, 3.6, -1.30, 0.98),
            ],
        ),
        # Common Brushtail Possum with Joey (nocturnal — active dusk to dawn)
        (
            "cotter-trichosurus-vulpecula",
            "trichosurus-vulpecula",
            "height",
            0.46,
            [
                ("brushtail-joey-shelter", 1502.5, 481.2, 0.0, 1.15, 1.02),
                ("brushtail-joey-euc", 1505.8, 445.2, 2.4, -0.75, 0.98),
            ],
        ),
        # Common Ringtail Possum
        (
            "cotter-pseudocheirus-peregrinus",
            "pseudocheirus-peregrinus",
            "height",
            0.36,
            [
                ("ringtail-wattle-1", 1500.6, 468.6, 1.8, 0.45, 1.00),
                ("ringtail-wattle-2", 1532.4, 474.5, 1.9, -1.60, 0.96),
            ],
        ),
        # Short-beaked Echidna
        (
            "cotter-tachyglossus-aculeatus",
            "tachyglossus-aculeatus",
            "height",
            0.30,
            [
                ("echidna-fs-edge", 1508.8, 456.8, 0.0, 0.95, 1.02),
                ("echidna-grassland", 1487.5, 465.0, 0.0, -1.10, 0.98),
            ],
        ),
        # Red Kangaroos out on valley flat
        (
            "cotter-osphranter-rufus",
            "osphranter-rufus",
            "height",
            1.65,
            [
                ("red-roo-valley-1", 1442.0, 434.0, 0.0, 0.60, 1.04),
                ("red-roo-valley-2", 1446.5, 436.2, 0.0, -0.95, 0.96),
            ],
        ),
        # Dingo patrolling far ridge edge
        (
            "cotter-canis-dingo",
            "canis-dingo",
            "height",
            0.62,
            [
                ("dingo-ridge-patrol", 1468.0, 488.0, 0.0, -2.20, 1.00),
            ],
        ),
        # Timothy's 4 personal era vehicles parked neatly along Field Studio turning pad / verge
        (
            "cotter-compact-cabriolet-1998-red",
            "compact-cabriolet-1998-red",
            "length",
            4.18,
            [
                ("era-car-peugeot-306", 1528.5, 455.2, 0.0, -0.60, 1.0),
            ],
        ),
        (
            "cotter-awd-estate-wagon-1996-white",
            "awd-estate-wagon-1996-white",
            "length",
            4.67,
            [
                ("era-car-subaru-liberty-96", 1524.0, 451.8, 0.0, -0.60, 1.0),
            ],
        ),
        (
            "cotter-crosscountry-estate-wagon-2006-grey",
            "crosscountry-estate-wagon-2006-grey",
            "length",
            4.73,
            [
                ("era-car-volvo-xc70-06", 1519.2, 448.6, 0.0, -0.60, 1.0),
            ],
        ),
        (
            "cotter-touring-estate-wagon-2009-silver",
            "touring-estate-wagon-2009-silver",
            "length",
            4.70,
            [
                ("era-car-audi-a4-avant-09", 1514.4, 445.4, 0.0, -0.60, 1.0),
            ],
        ),
    ]
    new_hero_ids = {spec[0] for spec in NEW_HERO_SPECS}

    # Rebuild assets list cleanly
    upgraded_count = 0
    kept_assets = []
    for a in scene["assets"]:
        aid = a["id"]
        if aid in new_hero_ids:
            continue  # idempotent replacement
        if aid in UPGRADE_EXISTING:
            slug, target_h = UPGRADE_EXISTING[aid]
            meta = install_asset(slug)
            base_sc = scale_for_height(meta, target_h)
            a["url"] = meta["url"]
            a["sha256"] = meta["sha256"]
            new_pls = []
            for p in a.get("placements", []):
                x, old_y, z = p["translation"]
                ground_y = height(x, z)
                # Preserve perched/flying elevation above terrain if old_y was > 0.5 m above ground
                elev = max(0.0, old_y - ground_y) if (old_y - ground_y) > 0.5 else 0.0
                # Preserve relative size variation around 1.0 (clamped 0.85..1.20)
                old_sc = p["scale"][0] if p.get("scale") else 1.0
                rel = max(0.85, min(1.20, old_sc / 1.05))
                sc = round(base_sc * rel, 4)
                y = round(ground_y + elev - meta["min_y"] * sc, 3)
                new_pls.append({
                    "id": p["id"],
                    "translation": [round(x, 3), y, round(z, 3)],
                    "rotation": p["rotation"],
                    "scale": [sc, sc, sc],
                })
            a["placements"] = new_pls
            upgraded_count += 1
            print(f"Upgraded {aid:36s} -> {slug:28s} ({len(new_pls):2d} placements, base_sc={base_sc})")
        kept_assets.append(a)

    added_placements = 0
    for aid, slug, mode, target_dim, placements in NEW_HERO_SPECS:
        meta = install_asset(slug)
        base_sc = scale_for_height(meta, target_dim) if mode == "height" else scale_for_length(meta, target_dim)
        pls = []
        for pid, x, z, elev, yaw, rel_sc in placements:
            sc = round(base_sc * rel_sc, 4)
            y = height(x, z) + elev - meta["min_y"] * sc
            pls.append(mk_pl(pid, x, y, z, yaw, sc))
        kept_assets.append({
            "id": aid,
            "url": meta["url"],
            "sha256": meta["sha256"],
            "placements": pls,
        })
        added_placements += len(pls)
        print(f"Added    {aid:36s} -> {slug:38s} ({len(pls):2d} placements, sc={base_sc})")

    scene["assets"] = kept_assets
    scene_path.write_text(json.dumps(scene, indent=2), encoding="utf-8")

    # Copy behaviour ruleset & SKL1 rig manifest into production/world-expansion-neural/
    DEST_NEURAL.mkdir(parents=True, exist_ok=True)
    for src_f, dst_name in [
        (SCRIPTS_DIR / "world-expansion-behaviours.n3", "behaviours.n3"),
        (SCRIPTS_DIR / "world-expansion-behaviours.vibe", "behaviours.vibe"),
        ((pathlib.Path(__file__).resolve().parents[1] / 'synth/production/world-expansion-behaviours.q42'), "behaviours.q42"),
        (SRC_NEURAL / "skl1-rig-manifest.json", "skl1-rig-manifest.json"),
    ]:
        if src_f.exists():
            shutil.copy2(src_f, DEST_NEURAL / dst_name)
            print(f"Synced   {dst_name} -> {DEST_NEURAL / dst_name}")

    print(f"\nDONE: Upgraded {upgraded_count} wildlife assets, added {len(NEW_HERO_SPECS)} hero assets ({added_placements} new placements), total scene assets={len(kept_assets)}")


if __name__ == "__main__":
    main()
