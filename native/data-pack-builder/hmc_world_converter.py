#!/usr/bin/env python3
"""
Comprehensive Native HMC / VibeScript / Q42 World Converter
Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / Permissive Commons

Emits 100% JS-free native outputs compliant with webizen-website/native/world-host
(webizen_world_bg.wasm + Etalon WebGPU):
  - field-study.vibe (PoetSnapshot::eval_fn contract)
  - exhibit_01_world.n3 -> exhibit_01_world.q42 (full webizen.native-world/v1 scene graph
    with hasAsset, hasTexture, hasPlacement, exact SHA-256 digests, and per-placement
    plenum:validFromYear / plenum:validToYear temporal bounds)
  - Fail-closed No-JS Audit Gate (audit_no_js.py)
"""
import argparse
import os
import hashlib
import json
import math
import shutil
import sys
from pathlib import Path

from audit_no_js import audit_tree

WORKSPACE_ROOT = Path(os.environ.get("WEBIZEN_WORKSPACE_ROOT", str(Path(__file__).resolve().parents[3])))

def ws_path(rel: str) -> str:
    return str(WORKSPACE_ROOT / rel)

TERRAIN_GRID_PATH = WORKSPACE_ROOT / "australian-history/05_plenum_3d_prep/real_dem_terrain_v2/terrain_height_grid.json"


class DemSampler:
    def __init__(self, grid_path: Path):
        data = json.loads(grid_path.read_text(encoding="utf-8"))
        self.half = float(data["half_size"])
        self.n = int(data["n"])
        self.heights = data["heights"]

    def height_at(self, x: float, z: float) -> float:
        u = (x + self.half) / (2.0 * self.half) * (self.n - 1)
        v = (z + self.half) / (2.0 * self.half) * (self.n - 1)
        u = max(0.0, min(self.n - 1.0001, u))
        v = max(0.0, min(self.n - 1.0001, v))
        ix, iz = int(u), int(v)
        fx, fz = u - ix, v - iz
        h00 = self.heights[iz][ix]
        h10 = self.heights[iz][ix + 1]
        h01 = self.heights[iz + 1][ix]
        h11 = self.heights[iz + 1][ix + 1]
        return (
            h00 * (1.0 - fx) * (1.0 - fz)
            + h10 * fx * (1.0 - fz)
            + h01 * (1.0 - fx) * fz
            + h11 * fx * fz
        )


def river_center_x(z: float) -> float:
    return 14.0 * math.sin(z * 0.022) + 6.0 * math.cos(z * 0.048 + 0.7) - 4.0


def build_commons_assets(dem: DemSampler) -> list[dict]:
    def g(x: float, z: float, dy: float = 0.0) -> float:
        return round(dem.height_at(x, z) + dy, 3)

    # Clearings around buildings and expedition camp so trees don't clip into huts
    clearings = [
        (20.0, 17.5, 7.5),   # Kariwon 1834 cart
        (28.0, 13.0, 8.5),   # Kariwon 1836 slab hut
        (-24.0, 15.0, 8.5),  # Omeo McFarlane 1836 slab hut
        (-33.0, 11.0, 8.5),  # Omeo 1858 log gaol
        (56.0, 40.0, 9.0),   # Bilgalera 1842 whaling cottage
    ]

    def in_clearing_or_river(x: float, z: float) -> bool:
        if abs(x - river_center_x(z)) < 14.5:
            return True
        for cx, cz, r in clearings:
            if (x - cx) ** 2 + (z - cz) ** 2 < r * r:
                return True
        return False

    # Deterministic dense Eucalyptus bushland distribution across real DEM slopes
    pulvigera_placements = []
    pauciflora_placements = []

    def det_rand(i: int, salt: int) -> float:
        n = (i * 374761393 + salt * 668265263) & 0xFFFFFFFF
        n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
        return ((n ^ (n >> 16)) & 0xFFFFFF) / float(0x1000000)

    # 150 valley & mid-slope Eucalyptus pulvigera (dense silver-leaved mountain gum bushland)
    idx = 0
    for attempt in range(1800):
        if len(pulvigera_placements) >= 150:
            break
        rx = (det_rand(attempt, 11) - 0.5) * 260.0
        rz = (det_rand(attempt, 23) - 0.5) * 260.0
        if in_clearing_or_river(rx, rz):
            continue
        y = dem.height_at(rx, rz)
        if not (2.0 <= y <= 20.0):
            continue
        idx += 1
        sc = round(3.0 + det_rand(attempt, 37) * 2.8, 2)
        yaw = round(det_rand(attempt, 53) * 6.283, 3)
        pulvigera_placements.append({
            "id": f"bush-pulvigera-{idx:03d}",
            "tx": round(rx, 2),
            "ty": round(y + 0.88 * sc, 3),
            "tz": round(rz, 2),
            "yaw": yaw,
            "scale": sc,
            "from_year": -10000,
            "to_year": 9999,
        })

    # 500 sub-alpine & ridge Eucalyptus pauciflora LOD2 (dense snow gum forest blanketing the mountains)
    sidx = 0
    for attempt in range(5200):
        if len(pauciflora_placements) >= 500:
            break
        rx = (det_rand(attempt, 71) - 0.5) * 440.0
        rz = (det_rand(attempt, 89) - 0.5) * 440.0
        if in_clearing_or_river(rx, rz):
            continue
        y = dem.height_at(rx, rz)
        if not (4.2 <= y <= 50.0):
            continue
        sidx += 1
        sc = round(3.2 + det_rand(attempt, 103) * 3.1, 2)
        yaw = round(det_rand(attempt, 127) * 6.283, 3)
        pauciflora_placements.append({
            "id": f"alpine-snowgum-{sidx:03d}",
            "tx": round(rx, 2),
            "ty": round(y + 0.66 * sc, 3),
            "tz": round(rz, 2),
            "yaw": yaw,
            "scale": sc,
            "from_year": -10000,
            "to_year": 9999,
        })

    # 38 jointed, cryofractured Kosciuszko granite tor outcrops on slopes, ridges & gorge banks
    boulder_placements = []
    bidx = 0
    for attempt in range(450):
        if len(boulder_placements) >= 38:
            break
        if attempt < 180:
            # Gorge-side granite outcrops set back on the valley banks
            rz = (det_rand(attempt, 151) - 0.5) * 200.0
            side = 1.0 if (attempt % 2 == 0) else -1.0
            rx = river_center_x(rz) + side * (12.5 + det_rand(attempt, 163) * 14.0)
        else:
            # High-country Kosciuszko granite tors on mountain slopes & ridges
            rx = (det_rand(attempt, 173) - 0.5) * 260.0
            rz = (det_rand(attempt, 181) - 0.5) * 260.0
        too_close = False
        for cx, cz, r in clearings:
            if (rx - cx) ** 2 + (rz - cz) ** 2 < (r * 0.9) ** 2:
                too_close = True
                break
        if too_close:
            continue
        y = dem.height_at(rx, rz)
        if y < 1.8:
            continue
        bidx += 1
        sc = round(0.85 + det_rand(attempt, 197) * 1.45, 2)
        yaw = round(det_rand(attempt, 211) * 6.283, 3)
        boulder_placements.append({
            "id": f"granite-tor-{bidx:03d}",
            "tx": round(rx, 2),
            "ty": round(y + 0.42 * sc, 3),
            "tz": round(rz, 2),
            "yaw": yaw,
            "scale": sc,
            "from_year": -10000,
            "to_year": 9999,
        })

    # 72 3D Snowy River / Livingstone Creek cobble & pebble beds (5-18cm cobbles + 36-84cm sub-angular rocks)
    cobble_placements = []
    for ci in range(72):
        rz = -175.0 + ci * 4.9
        cx = river_center_x(rz) + (det_rand(ci, 307) - 0.5) * 9.5
        y = dem.height_at(cx, rz)
        sc = round(0.95 + det_rand(ci, 311) * 0.35, 2)
        yaw = round(det_rand(ci, 313) * 6.283, 3)
        cobble_placements.append({
            "id": f"river-cobble-bed-{ci + 1:03d}",
            "tx": round(cx, 2),
            "ty": round(min(y, 0.72) + 0.14 * sc, 3),
            "tz": round(rz, 2),
            "yaw": yaw,
            "scale": sc,
            "from_year": -10000,
            "to_year": 9999,
        })

    # 22 whitewater rapids & emergent 40-80cm boulder clusters in 3 distinct high-gradient rapids stretches
    # (calmer deep pools sit between the rapids stretches)
    rapids_placements = []
    rapids_zones = [(-108.0, -72.0, 7), (-18.0, 10.0, 8), (56.0, 92.0, 7)]
    ridx = 0
    for z0, z1, count in rapids_zones:
        for k in range(count):
            ridx += 1
            t = (k + 0.3 + 0.4 * det_rand(ridx, 401)) / count
            rz = z0 + t * (z1 - z0)
            cx = river_center_x(rz) + (det_rand(ridx, 409) - 0.5) * 8.0
            sc = round(0.85 + det_rand(ridx, 419) * 0.45, 2)
            yaw = round(det_rand(ridx, 421) * 6.283, 3)
            rapids_placements.append({
                "id": f"snowy-rapids-{ridx:03d}",
                "tx": round(cx, 2),
                "ty": round(0.80, 3),
                "tz": round(rz, 2),
                "yaw": yaw,
                "scale": sc,
                "from_year": -10000,
                "to_year": 9999,
            })

    return [
        {
            "id": "exhibit-01-terrain",
            "src": ws_path("australian-history/05_plenum_3d_prep/real_dem_terrain_v2/sealed_10d_4k_nrm2/exhibit_01_copernicus_dem_v2-archetype.10d"),
            "placements": [
                {"id": "copernicus-dem-terrain-0", "tx": 0.0, "ty": 0.0, "tz": 0.0, "yaw": 0.0, "scale": 1.0, "from_year": -10000, "to_year": 9999}
            ],
        },
        {
            "id": "lhotsky-1834-cart",
            "src": ws_path("poiesis/lhotsky-1834-cart/colab_v1/sealed_pbr_v2_10d/lhotsky_1834_cart_pbr_v1-archetype.10d"),
            "placements": [
                {"id": "kariwon-cart-1834", "tx": 20.0, "ty": g(20.0, 17.5, 1.21), "tz": 17.5, "yaw": -0.85, "scale": 1.9, "from_year": 1834, "to_year": 1835}
            ],
        },
        {
            "id": "monaro-slab-hut-1834",
            "src": ws_path("poiesis/monaro-slab-hut-1834/colab_v1/sealed_pbr_v2_10d/monaro_slab_hut_pbr_v1-archetype.10d"),
            "placements": [
                {"id": "kariwon-hut-1836", "tx": 28.0, "ty": g(28.0, 13.0, 1.46), "tz": 13.0, "yaw": 0.55, "scale": 3.0, "from_year": 1836, "to_year": 1890},
                {"id": "omeo-mcfarlane-hut-1836", "tx": -24.0, "ty": g(-24.0, 15.0, 1.46), "tz": 15.0, "yaw": -0.4, "scale": 3.0, "from_year": 1836, "to_year": 1890},
            ],
        },
        {
            "id": "bilgalera-whaling-cottage-1842",
            "src": ws_path("poiesis/bilgalera-whaling-cottage-1842/colab_v1/sealed_pbr_v2_10d/bilgalera_whaling_cottage_1842_pbr_v1-archetype.10d"),
            "placements": [
                {"id": "bilgalera-cottage-1842", "tx": 56.0, "ty": g(56.0, 40.0, 1.58), "tz": 40.0, "yaw": -0.5, "scale": 3.2, "from_year": 1842, "to_year": 1890}
            ],
        },
        {
            "id": "omeo-log-gaol-1858",
            "src": ws_path("poiesis/omeo-log-gaol-1858/colab_v1/sealed_pbr_v2_10d/omeo_log_gaol_1858_pbr_v1-archetype.10d"),
            "placements": [
                {"id": "omeo-gaol-1858", "tx": -33.0, "ty": g(-33.0, 11.0, 2.85), "tz": 11.0, "yaw": 0.85, "scale": 3.0, "from_year": 1858, "to_year": 2026}
            ],
        },
        {
            "id": "lhotsky-brass-pocket-watch-1834",
            "src": ws_path("poiesis/lhotsky-brass-pocket-watch-1834/colab_v1/sealed_pbr_v2_10d/lhotsky_brass_pocket_watch_1834_pbr_v1-archetype.10d"),
            "placements": [
                {"id": "pass-britannia-watch-1834", "tx": 21.3, "ty": g(21.3, 16.9, 0.16), "tz": 16.9, "yaw": 0.5, "scale": 0.25, "from_year": 1834, "to_year": 1866}
            ],
        },
        {
            "id": "eucalyptus-pulvigera",
            "src": ws_path("eco-intent/eucalyptus-pulvigera/colab_v1/sealed_pbr_v2_10d/eucalyptus_pulvigera_pbr_v1-archetype.10d"),
            "placements": pulvigera_placements,
        },
        {
            "id": "eucalyptus-pauciflora-lod2",
            "src": ws_path("eco-intent/eucalyptus-pauciflora/colab_v1/sealed_pbr_lod2_10d/eucalyptus_pauciflora_lod2_pbr-archetype.10d"),
            "placements": pauciflora_placements,
        },
        {
            "id": "lachlan-granite-boulders",
            "src": ws_path("australian-history/05_plenum_3d_prep/river_and_tor_geology_v1/colab_v1/sealed_1k_10d/kosciuszko_granite_tor_1k-archetype.10d"),
            "placements": boulder_placements,
        },
        {
            "id": "snowy-river-cobble-bar",
            "src": ws_path("australian-history/05_plenum_3d_prep/river_and_tor_geology_v1/sealed_cobble_10d/snowy_river_cobble_bar_v1-archetype.10d"),
            "placements": cobble_placements,
        },
        {
            "id": "macropus-giganteus-skl2",
            "src": ws_path("eco-intent/macropus-giganteus/dist/macropus-giganteus-skinned.10d"),
            "placements": [
                {"id": "monaro-kangaroo-01", "tx": 15.5, "ty": g(15.5, 24.0, 0.0), "tz": 24.0, "yaw": 0.7, "scale": 1.0, "from_year": -10000, "to_year": 9999},
                {"id": "monaro-kangaroo-02", "tx": 17.8, "ty": g(17.8, 25.6, 0.0), "tz": 25.6, "yaw": 2.4, "scale": 0.92, "from_year": -10000, "to_year": 9999},
                {"id": "omeo-kangaroo-03", "tx": -18.5, "ty": g(-18.5, 22.0, 0.0), "tz": 22.0, "yaw": -1.1, "scale": 1.0, "from_year": -10000, "to_year": 9999},
            ],
        },
        {
            "id": "lhotsky-1834-route-track",
            "src": ws_path("australian-history/05_plenum_3d_prep/expedition_routes_v1/sealed_lhotsky_1834_v2/lhotsky_1834_route_track-archetype.10d"),
            "placements": [
                {"id": "route-lhotsky-1834-alps", "tx": 0.0, "ty": 0.0, "tz": 0.0, "yaw": 0.0, "scale": 1.0, "from_year": 1834, "to_year": 1866},
            ],
        },
        {
            "id": "mcfarlane-1836-omeo-track",
            "src": ws_path("australian-history/05_plenum_3d_prep/expedition_routes_v1/sealed_mcfarlane_1836_v2/mcfarlane_1836_omeo_track-archetype.10d"),
            "placements": [
                {"id": "route-mcfarlane-1836-strzelecki-1840", "tx": 0.0, "ty": 0.0, "tz": 0.0, "yaw": 0.0, "scale": 1.0, "from_year": 1836, "to_year": 1866},
            ],
        },
        {
            "id": "bundian-twofold-track",
            "src": ws_path("australian-history/05_plenum_3d_prep/expedition_routes_v1/sealed_bundian_twofold/bundian_twofold_track-archetype.10d"),
            "placements": [
                {"id": "route-bundian-way-twofold", "tx": 0.0, "ty": 0.0, "tz": 0.0, "yaw": 0.0, "scale": 1.0, "from_year": 1834, "to_year": 1866},
            ],
        },
        {
            "id": "dr-john-lhotsky-1834",
            "src": ws_path("poiesis/dr-john-lhotsky-1834/colab_v1/sealed_1k_10d/dr_john_lhotsky_1834_1k-archetype.10d"),
            "placements": [
                # Dr. John Lhotsky (1834) beside his expedition cart & ridge tent at Kariwon / Plato's Plains
                {"id": "dr-john-lhotsky-1834", "tx": 22.4, "ty": g(22.4, 16.4, 0.893), "tz": 16.4, "yaw": -0.75, "scale": 0.895, "from_year": 1834, "to_year": 1835},
            ],
        },
        {
            "id": "james-macfarlane-1836",
            "src": ws_path("poiesis/james-macfarlane-1836/colab_v1/sealed_1k_10d/james_macfarlane_1836_1k-archetype.10d"),
            "placements": [
                # James Macfarlane (1836-1860) beside his Omeo vertical-slab hut
                {"id": "james-macfarlane-1836", "tx": -21.2, "ty": g(-21.2, 18.2, 0.903), "tz": 18.2, "yaw": 0.65, "scale": 0.905, "from_year": 1836, "to_year": 1860},
                # Hired Monaro stockman / expedition carter at Kariwon station
                {"id": "lhotsky-carter-1834", "tx": 18.2, "ty": g(18.2, 18.8, 0.888), "tz": 18.8, "yaw": 1.15, "scale": 0.890, "from_year": 1834, "to_year": 1866},
            ],
        },
        {
            "id": "scottish-settler-1834",
            "src": ws_path("poiesis/scottish-settler-1834/colab_v1/sealed_1k_10d/scottish_settler_1834_1k-archetype.10d"),
            "placements": [
                # Scottish Highland pastoral settlers at Kariwon & Omeo stations (1836-1866)
                {"id": "monaro-scottish-settler-1836", "tx": 26.2, "ty": g(26.2, 15.6, 0.900), "tz": 15.6, "yaw": -1.3, "scale": 0.900, "from_year": 1836, "to_year": 1866},
                {"id": "omeo-scottish-settler-1836", "tx": -26.8, "ty": g(-26.8, 17.6, 0.900), "tz": 17.6, "yaw": 0.85, "scale": 0.900, "from_year": 1836, "to_year": 1866},
            ],
        },
        {
            "id": "ngarigu-guide-1834",
            "src": ws_path("poiesis/ngarigu-guide-1834/colab_v1/sealed_1k_10d/ngarigu_guide_1834_1k-archetype.10d"),
            "placements": [
                # Ngarigu high-country guide / tracker along the Bundian Way & Kariwon camp (everyday possum-skin cloak, fail-closed ICIP)
                {"id": "ngarigu-tracker-kariwon-1834", "tx": 25.0, "ty": g(25.0, 17.8, 0.894), "tz": 17.8, "yaw": -1.05, "scale": 0.895, "from_year": -10000, "to_year": 9999},
                {"id": "ngarigu-family-father-bundian", "tx": 38.5, "ty": g(38.5, 29.5, 0.894), "tz": 29.5, "yaw": 0.45, "scale": 0.895, "from_year": -10000, "to_year": 9999},
            ],
        },
        {
            "id": "ngarigu-family-woman-1834",
            "src": ws_path("poiesis/ngarigu-family-woman-1834/colab_v1/sealed_1k_10d/ngarigu_woman_1834_1k-archetype.10d"),
            "placements": [
                # Ngarigu family group along the Bundian Way eastern terrace (everyday cold-climate possum-skin cloaks, zero ceremonial regalia)
                {"id": "ngarigu-family-mother-bundian", "tx": 40.2, "ty": g(40.2, 30.8, 0.846), "tz": 30.8, "yaw": -0.65, "scale": 0.845, "from_year": -10000, "to_year": 9999},
                {"id": "ngarigu-family-youth-bundian", "tx": 39.4, "ty": g(39.4, 32.1, 0.680), "tz": 32.1, "yaw": 1.15, "scale": 0.680, "from_year": -10000, "to_year": 9999},
            ],
        },
        {
            "id": "colonial-soldier-1834",
            "src": ws_path("poiesis/colonial-soldier-1834/colab_v1/sealed_1k_10d/colonial_soldier_1834_1k-archetype.10d"),
            "placements": [
                # 1834 British colonial garrison redcoat escort & Omeo/Twofold Bay patrol
                {"id": "colonial-redcoat-omeo-1858", "tx": -30.5, "ty": g(-30.5, 13.8, 0.935), "tz": 13.8, "yaw": 0.55, "scale": 0.935, "from_year": 1834, "to_year": 1866},
                {"id": "colonial-redcoat-bilgalera-1842", "tx": 53.2, "ty": g(53.2, 38.0, 0.935), "tz": 38.0, "yaw": -0.75, "scale": 0.935, "from_year": 1834, "to_year": 1866},
            ],
        },
        {
            "id": "colonial-mounted-police-1838",
            "src": ws_path("poiesis/colonial-mounted-police-1838/colab_v1/sealed_1k_10d/colonial_mounted_police_1838_1k-archetype.10d"),
            "placements": [
                # 1838 NSW Mounted Police Trooper patrolling the Omeo log gaol & high-country tracks
                {"id": "mounted-police-omeo-1858", "tx": -35.8, "ty": g(-35.8, 13.4, 0.916), "tz": 13.4, "yaw": 1.05, "scale": 0.915, "from_year": 1838, "to_year": 1866},
            ],
        },
        {
            "id": "colonial-expedition-tent-1834",
            "src": ws_path("poiesis/colonial-expedition-tent-1834/colab_v1/sealed_1k_10d/colonial_expedition_tent_1834_1k-archetype.10d"),
            "placements": [
                # Dr. John Lhotsky's 1834 canvas ridge tent & camp gear at Kariwon
                {"id": "kariwon-expedition-tent-1834", "tx": 23.6, "ty": g(23.6, 20.2, 1.093), "tz": 20.2, "yaw": -0.55, "scale": 2.15, "from_year": 1834, "to_year": 1836},
            ],
        },
        {
            "id": "colonial-barque-ship-1834",
            "src": ws_path("poiesis/colonial-barque-ship-1834/colab_v1/sealed_1k_10d/colonial_barque_ship_1834_1k-archetype.10d"),
            "placements": [
                # 1834 British three-masted emigrant/merchant barque anchored in the southern Twofold Bay estuary approach
                {"id": "twofold-bay-barque-1834", "tx": round(river_center_x(118.0), 2), "ty": 7.66, "tz": 118.0, "yaw": 0.35, "scale": 12.0, "from_year": 1834, "to_year": 1866},
            ],
        },
        {
            "id": "colonial-whaling-rowboat-1834",
            "src": ws_path("poiesis/colonial-whaling-rowboat-1834/colab_v1/sealed_1k_10d/colonial_whaling_rowboat_1834_1k-archetype.10d"),
            "placements": [
                # 1834 clinker ship's longboat / whaling rowboat pulled up near Bilgalera cottage & river landing
                {"id": "bilgalera-whaling-rowboat-1842", "tx": 51.5, "ty": g(51.5, 42.5, 0.697), "tz": 42.5, "yaw": -0.9, "scale": 2.6, "from_year": 1834, "to_year": 1866},
                {"id": "twofold-landing-longboat-1834", "tx": round(river_center_x(64.0) + 6.8, 2), "ty": round(max(dem.height_at(river_center_x(64.0) + 6.8, 64.0), 0.94) + 0.52, 3), "tz": 64.0, "yaw": 1.25, "scale": 2.4, "from_year": 1834, "to_year": 1866},
            ],
        },
        {
            "id": "equus-caballus-colonial-1834",
            "src": ws_path("eco-intent/equus-caballus-colonial-1834/colab_v1/sealed_1k_10d/equus_caballus_colonial_1834_1k-archetype.10d"),
            "placements": [
                # Lhotsky's 1834 cart & riding horses tethered near Kariwon camp
                {"id": "lhotsky-cart-horse-1834", "tx": 17.5, "ty": g(17.5, 16.0, 0.822), "tz": 16.0, "yaw": 0.55, "scale": 1.12, "from_year": 1834, "to_year": 1866},
                {"id": "lhotsky-riding-horse-1834", "tx": 24.5, "ty": g(24.5, 19.2, 0.793), "tz": 19.2, "yaw": -1.1, "scale": 1.08, "from_year": 1834, "to_year": 1866},
                # McFarlane's Omeo stock horse & NSW Mounted Police charger (1836-1866)
                {"id": "mcfarlane-stock-horse-1836", "tx": -18.8, "ty": g(-18.8, 17.4, 0.822), "tz": 17.4, "yaw": 2.2, "scale": 1.12, "from_year": 1836, "to_year": 1866},
                {"id": "mounted-police-horse-1838", "tx": -34.2, "ty": g(-34.2, 15.2, 0.822), "tz": 15.2, "yaw": 0.85, "scale": 1.12, "from_year": 1838, "to_year": 1866},
            ],
        },
        {
            "id": "bos-taurus-colonial-1834",
            "src": ws_path("eco-intent/bos-taurus-colonial-1834/colab_v1/sealed_1k_10d/bos_taurus_colonial_1834_1k-archetype.10d"),
            "placements": [
                # Attests Lhotsky's 1834 30-station Monaro census (22,950 cattle) & Omeo pastoral herds
                {"id": "monaro-cattle-01", "tx": 34.5, "ty": g(34.5, 12.0, 0.709), "tz": 12.0, "yaw": 0.5, "scale": 1.06, "from_year": 1834, "to_year": 1866},
                {"id": "monaro-cattle-02", "tx": 37.8, "ty": g(37.8, 14.5, 0.682), "tz": 14.5, "yaw": -1.2, "scale": 1.02, "from_year": 1834, "to_year": 1866},
                {"id": "monaro-cattle-03", "tx": 36.0, "ty": g(36.0, 9.2, 0.722), "tz": 9.2, "yaw": 2.1, "scale": 1.08, "from_year": 1834, "to_year": 1866},
                {"id": "omeo-cattle-04", "tx": -29.5, "ty": g(-29.5, 20.5, 0.709), "tz": 20.5, "yaw": 0.85, "scale": 1.06, "from_year": 1836, "to_year": 1866},
                {"id": "omeo-cattle-05", "tx": -32.8, "ty": g(-32.8, 22.8, 0.689), "tz": 22.8, "yaw": -0.6, "scale": 1.03, "from_year": 1836, "to_year": 1866},
            ],
        },
        {
            "id": "colonial-working-dog-skl2",
            "src": ws_path("eco-intent/canis-lupus-familiaris-border-collie/dist/lods/lod1.10d"),
            "placements": [
                {"id": "kariwon-camp-dog-1834", "tx": 23.2, "ty": g(23.2, 17.8, 0.0), "tz": 17.8, "yaw": -0.4, "scale": 1.0, "from_year": 1834, "to_year": 1866},
                {"id": "omeo-droving-dog-1836", "tx": -20.2, "ty": g(-20.2, 19.2, 0.0), "tz": 19.2, "yaw": 0.9, "scale": 1.0, "from_year": 1836, "to_year": 1866},
            ],
        },
        {
            "id": "monaro-merino-sheep-skl2",
            "src": ws_path("eco-intent/ovis-aries/dist/ovis-aries-skinned.10d"),
            "placements": [
                # Attests Lhotsky's 1834 30-station Monaro census (39,800 sheep; 1,200 at Kariwon)
                {"id": "monaro-sheep-01", "tx": 31.0, "ty": g(31.0, 21.0, 0.0), "tz": 21.0, "yaw": 0.4, "scale": 1.0, "from_year": 1834, "to_year": 1866},
                {"id": "monaro-sheep-02", "tx": 33.4, "ty": g(33.4, 22.8, 0.0), "tz": 22.8, "yaw": 1.8, "scale": 0.94, "from_year": 1834, "to_year": 1866},
                {"id": "monaro-sheep-03", "tx": 34.8, "ty": g(34.8, 19.6, 0.0), "tz": 19.6, "yaw": -0.9, "scale": 1.02, "from_year": 1834, "to_year": 1866},
                {"id": "monaro-sheep-04", "tx": 36.2, "ty": g(36.2, 23.5, 0.0), "tz": 23.5, "yaw": 2.6, "scale": 0.96, "from_year": 1834, "to_year": 1866},
                {"id": "omeo-sheep-05", "tx": -28.0, "ty": g(-28.0, 22.5, 0.0), "tz": 22.5, "yaw": 0.7, "scale": 1.0, "from_year": 1836, "to_year": 1866},
                {"id": "omeo-sheep-06", "tx": -30.2, "ty": g(-30.2, 24.0, 0.0), "tz": 24.0, "yaw": -1.4, "scale": 0.95, "from_year": 1836, "to_year": 1866},
            ],
        },
        {
            "id": "vombatus-ursinus-skl2",
            "src": ws_path("eco-intent/vombatus-ursinus/dist/vombatus-ursinus-skinned.10d"),
            "placements": [
                {"id": "snowy-bank-wombat-01", "tx": 11.5, "ty": g(11.5, 29.0, 0.0), "tz": 29.0, "yaw": 1.2, "scale": 1.0, "from_year": -10000, "to_year": 9999},
                {"id": "omeo-slope-wombat-02", "tx": -15.5, "ty": g(-15.5, -14.0, 0.0), "tz": -14.0, "yaw": -0.8, "scale": 0.95, "from_year": -10000, "to_year": 9999},
            ],
        },
        {
            "id": "gymnorhina-tibicen-native",
            "src": ws_path("eco-intent/gymnorhina-tibicen/dist/gymnorhina-tibicen.10d"),
            "placements": [
                {"id": "kariwon-magpie-01", "tx": 25.0, "ty": g(25.0, 12.2, 0.0), "tz": 12.2, "yaw": 0.6, "scale": 1.0, "from_year": -10000, "to_year": 9999},
                {"id": "omeo-magpie-02", "tx": -22.5, "ty": g(-22.5, 12.0, 0.0), "tz": 12.0, "yaw": 2.1, "scale": 1.0, "from_year": -10000, "to_year": 9999},
            ],
        },
        {
            "id": "alpine-boulder-river-native",
            "src": ws_path("eco-intent/alpine-boulder-river/dist/alpine-boulder-river-pbr.10d"),
            "placements": [
                # Emergent alpine river boulders paired with the 8 Snowy River rapids obstacles
                {"id": "snowy-rapids-boulder-01", "tx": round(river_center_x(-40.0) - 2.2, 2), "ty": 0.55, "tz": -40.0, "yaw": 0.4, "scale": 0.72, "from_year": -10000, "to_year": 9999},
                {"id": "snowy-rapids-boulder-02", "tx": round(river_center_x(-18.0) + 2.6, 2), "ty": 0.52, "tz": -18.0, "yaw": 1.7, "scale": 0.68, "from_year": -10000, "to_year": 9999},
                {"id": "snowy-rapids-boulder-03", "tx": round(river_center_x(2.0) - 1.8, 2), "ty": 0.56, "tz": 2.0, "yaw": 2.5, "scale": 0.64, "from_year": -10000, "to_year": 9999},
                {"id": "snowy-rapids-boulder-04", "tx": round(river_center_x(26.0) + 2.1, 2), "ty": 0.54, "tz": 26.0, "yaw": 0.9, "scale": 0.75, "from_year": -10000, "to_year": 9999},
                {"id": "snowy-rapids-boulder-05", "tx": round(river_center_x(52.0) - 2.4, 2), "ty": 0.55, "tz": 52.0, "yaw": 3.1, "scale": 0.70, "from_year": -10000, "to_year": 9999},
                {"id": "snowy-rapids-boulder-06", "tx": round(river_center_x(78.0) + 1.9, 2), "ty": 0.53, "tz": 78.0, "yaw": 1.3, "scale": 0.66, "from_year": -10000, "to_year": 9999},
            ],
        },
    ]


def verify_dem_tile_coverage(dem_dir: Path) -> list[str]:
    missing = []
    for lat_s in (36, 37, 38):
        for lon_w in (147, 148, 149, 150):
            fname = f"Copernicus_DSM_COG_10_S{lat_s:02d}_00_E{lon_w:03d}_00_DEM.tif"
            if not (dem_dir / fname).exists():
                missing.append(fname)
    return missing


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    h.update(p.read_bytes())
    return h.hexdigest()


def emit_native_living_world_vibe(out_dir: Path) -> Path:
    vibe = '''// Native Webizen Historical Field Study Program — history.civics.au Exhibit 01 (1834–1866)
// Generated by hmc_world_converter.py — ZERO authored JavaScript.
// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / Permissive Commons
module field_study;
import "vibe:0.1/math" as math;

pure fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    return math.min(hi, math.max(lo, v));
}

pure fn terrain_height(x: f64, z: f64) -> f64 {
    let alpine_d = math.sqrt((x + 95.0) * (x + 95.0) + (z + 85.0) * (z + 85.0));
    return 3.4 + 28.0 * math.exp(-alpine_d * alpine_d / 11000.0);
}

pure fn view(id: String, x: f64, z: f64, dx: f64, dy: f64, dz: f64) -> Record {
    let y = terrain_height(x, z) + 1.0;
    return {id: id, position: [x, y, z], camera: [x + dx, y + dy, z + dz]};
}

pure fn scene_positions() -> List {
    return [
        view("kariwon", 22.0, 16.0, 16.0, 9.5, 22.0),
        view("kosciuszko", -75.0, -65.0, 22.0, 16.0, 26.0),
        view("omeo", -28.0, 13.0, 18.0, 10.0, 20.0),
        view("bilgalera", 56.0, 40.0, 14.0, 8.0, 16.0)
    ];
}

pure fn world_settings() -> Record {
    return {
        default_locale: "en-AU",
        marker_height: 3.0,
        marker_sigma: 0.42,
        marker_alpha: 1.0,
        markers_visible: false,
        sky_preset: 1,
        environment_fallback: [0.0, 0.0, 0.0],
        environment_probes: [
            [0.0, 48.0, 0.0, 320.0, 0.92, 1.04, 1.12, 0.18, 0.23, 0.26, 0.16, 0.21, 0.23, 0.14, 0.18, 0.19, 0.12, 0.15, 0.15, 0.09, 0.12, 0.11, 0.0, 1.0, 0.0],
            [-65.0, 22.0, 45.0, 220.0, 0.72, 0.78, 0.60, 0.11, 0.13, 0.09, 0.10, 0.12, 0.08, 0.09, 0.11, 0.07, 0.08, 0.10, 0.06, 0.07, 0.08, 0.05, 0.7, 0.5, -0.4],
            [65.0, 20.0, -35.0, 240.0, 0.58, 0.72, 0.82, 0.11, 0.15, 0.18, 0.10, 0.14, 0.17, 0.09, 0.13, 0.15, 0.08, 0.11, 0.13, 0.07, 0.09, 0.11, -0.7, 0.5, 0.4]
        ],
        exposure_ev: 0.25,
        sun: [-0.46, 0.62, 0.44, 2.05, 0.28],
        camera: {yaw: 0.65, pitch: 0.14, zoom: 30.0, target: [14.0, 5.2, 16.0]},
        water: {colour: [0.07, 0.21, 0.26, 0.90], amplitude: 0.024, frequency: 1.18, quality: 1},
        max_dpr: 1.5
    };
}

pure fn select_place(places: List, id: String) budget(steps: 10000) -> Record {
    for place in places {
        if place.id == id { return place; }
    }
    return {id: ""};
}

pure fn fit_view(camera: Record, aspect: f64) -> Record {
    let factor = math.max(1.0, 0.9 / math.max(0.25, aspect));
    return {yaw: camera.yaw, pitch: camera.pitch,
        zoom: clamp(camera.zoom * factor, 4.0, 240.0), target: camera.target};
}

pure fn input_camera(camera: Record, event: Record) -> Record {
    let orbit = event.kind == "orbit";
    let pan = event.kind == "pan";
    let zoom = event.kind == "zoom";
    let yaw = camera.yaw + if orbit { event.dx * 0.005 } else { 0.0 };
    let pitch = clamp(camera.pitch + if orbit { event.dy * 0.005 } else { 0.0 }, 0.06, 1.45);
    let distance = clamp(camera.zoom * if zoom { math.exp(event.dy * 0.001) } else { 1.0 }, 4.0, 240.0);
    let px = if pan { event.dx * camera.zoom * 0.0015 } else { 0.0 };
    let pz = if pan { event.dy * camera.zoom * 0.0015 } else { 0.0 };
    let tx = clamp(camera.target[0] + px, -240.0, 240.0);
    let tz = clamp(camera.target[2] + pz, -240.0, 240.0);
    let ty = math.max(camera.target[1], 1.2);
    return {yaw: yaw, pitch: pitch, zoom: distance, target: [tx, ty, tz]};
}

pure fn contains_id(ids: List, id: String) budget(steps: 10000) -> bool {
    for candidate in ids { if candidate == id { return true; } }
    return false;
}

pure fn is_place(places: List, id: String) budget(steps: 10000) -> bool {
    for place in places { if place.id == id { return true; } }
    return false;
}

pure fn observer_path(places: List, edges: List, purpose: String) budget(steps: 200000) -> List {
    let mut anchor = "";
    let mut route = [];
    for edge in edges {
        if edge.subject == purpose && edge.predicate == "startsAt" { anchor = edge.object; }
    }
    if is_place(places, anchor) { route = route.push(anchor); }
    for place in places {
        if !contains_id(route, place.id) { route = route.push(place.id); }
    }
    return route;
}
'''
    out = out_dir / "field-study.vibe"
    out.write_text(vibe, encoding="utf-8")
    return out


def emit_native_world_v1_n3(out_dir: Path, site_assets_dir: Path, url_prefix: str) -> Path:
    """Emit full webizen.native-world/v1 N3 graph with exact SHA-256 digests for all .10d v2 assets, PBR textures & grounded placements."""
    site_assets_dir.mkdir(parents=True, exist_ok=True)
    dem = DemSampler(TERRAIN_GRID_PATH)
    commons_assets = build_commons_assets(dem)

    world_iri = "<https://webizen.au/scene/history-exhibit-01>"
    rel = "https://webizen.au/relation"

    lines = [
        "# Zero-JS Native Webizen World Realm — history.civics.au Exhibit 01 (1834–1866)",
        "# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / Permissive Commons",
        '<qualia://spatial/webizen/realm/history-exhibit-01> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://webizen.au/ontology/ocs#PublicRealm> .',
        '<qualia://spatial/webizen/realm/history-exhibit-01> <http://www.w3.org/2000/01/rdf-schema#label> "history.civics.au — Beyond the Limits (1834–1866)" .',
        '<qualia://spatial/webizen/realm/history-exhibit-01> <https://webizen.au/ontology/ocs#anonymousWebsiteAccess> "true" .',
    ]

    asset_uris = []
    texture_entries = []
    seen_tex = set()
    total_placements = 0

    for idx, asset in enumerate(commons_assets):
        src = Path(asset["src"])
        if not src.exists():
            raise FileNotFoundError(f"Missing sealed .10d asset: {src}")
        raw_10d = src.read_bytes()
        digest = hashlib.sha256(raw_10d).hexdigest()
        dst_name = f"{asset['id']}-{digest[:12]}.10d"
        shutil.copy2(src, site_assets_dir / dst_name)
        asset_url = f"{url_prefix}/{dst_name}"

        # Discover content-addressed PBR textures referenced by this .10d's MAT1 section
        # (scans both `textures/*.png` and sibling `*.png` such as `pelage-albedo.png`)
        candidate_pngs = []
        tex_dir = src.parent / "textures"
        if tex_dir.is_dir():
            candidate_pngs.extend(sorted(tex_dir.glob("*.png")))
        candidate_pngs.extend(sorted(src.parent.glob("*.png")))
        if src.parent.name in ("variants", "lods") and src.parent.parent.is_dir():
            candidate_pngs.extend(sorted(src.parent.parent.glob("*.png")))
        if candidate_pngs:
            hits = []
            for tf in candidate_pngs:
                t_raw = tf.read_bytes()
                t_dig = hashlib.sha256(t_raw).digest()
                pos = raw_10d.find(t_dig)
                if pos != -1:
                    hits.append((pos, tf, t_dig.hex()))
            hits.sort(key=lambda item: item[0])
            if hits:
                base_pos = hits[0][0]
                for pos, tf, t_hex in hits:
                    delta = pos - base_pos
                    role = 0 if delta == 0 else (1 if delta == 32 else 2)
                    key = (t_hex, role)
                    if key in seen_tex:
                        continue
                    seen_tex.add(key)
                    t_dst = f"tex-{asset['id']}-r{role}-{t_hex[:12]}.png"
                    shutil.copy2(tf, site_assets_dir / t_dst)
                    texture_entries.append({
                        "url": f"{url_prefix}/{t_dst}",
                        "sha256": t_hex,
                        "mime": "image/png",
                        "role": role,
                    })

        a_iri = f"<https://webizen.au/scene/asset/{asset['id']}>"
        asset_uris.append(a_iri)
        lines.extend([
            f"{a_iri} <{rel}/kind> <https://webizen.au/scene/asset> .",
            f'{a_iri} <{rel}/id> "{asset["id"]}" .',
            f"{a_iri} <{rel}/index> {idx} .",
            f'{a_iri} <{rel}/url> "{asset_url}" .',
            f'{a_iri} <{rel}/sha256> "{digest}" .',
            f"{a_iri} <{rel}/colourR> 1.0 .",
            f"{a_iri} <{rel}/colourG> 1.0 .",
            f"{a_iri} <{rel}/colourB> 1.0 .",
            f"{a_iri} <{rel}/colourA> 1.0 .",
        ])

        for p_idx, pl in enumerate(asset["placements"]):
            total_placements += 1
            p_iri = f"<https://webizen.au/scene/placement/{pl['id']}>"
            half = pl["yaw"] * 0.5
            rw = math.cos(half)
            ry = math.sin(half)
            sc = pl["scale"]
            lines.extend([
                f"{a_iri} <{rel}/hasPlacement> {p_iri} .",
                f"{p_iri} <{rel}/kind> <https://webizen.au/scene/placement> .",
                f'{p_iri} <{rel}/id> "{pl["id"]}" .',
                f"{p_iri} <{rel}/index> {p_idx} .",
                f"{p_iri} <{rel}/translationX> {pl['tx']} .",
                f"{p_iri} <{rel}/translationY> {pl['ty']} .",
                f"{p_iri} <{rel}/translationZ> {pl['tz']} .",
                f"{p_iri} <{rel}/rotationW> {rw} .",
                f"{p_iri} <{rel}/rotationX> 0.0 .",
                f"{p_iri} <{rel}/rotationY> {ry} .",
                f"{p_iri} <{rel}/rotationZ> 0.0 .",
                f"{p_iri} <{rel}/scaleX> {sc} .",
                f"{p_iri} <{rel}/scaleY> {sc} .",
                f"{p_iri} <{rel}/scaleZ> {sc} .",
                f"{p_iri} <https://ns.webcivics.net/plenum#validFromYear> {pl['from_year']} .",
                f"{p_iri} <https://ns.webcivics.net/plenum#validToYear> {pl['to_year']} .",
                f'{p_iri} <https://ns.webcivics.net/plenum#epochBand> "1834-1866" .',
            ])

    # Canonical Snowy River / Livingstone Creek QBDL .hmc hydrology bundle
    # (exact carved river .10d + 32-brick Q42EMF64 spectral optics + 8 shader rapids boulder obstacles for water.wgsl)
    water_src = Path(ws_path("australian-history/05_plenum_3d_prep/real_dem_terrain_v2/water_hmc/snowy_river_hydrology_v1.hmc"))
    water_sha = sha256_file(water_src)
    water_name = f"snowy_river_hydrology_v1-{water_sha[:12]}.hmc"
    shutil.copy2(water_src, site_assets_dir / water_name)
    water_url = f"{url_prefix}/{water_name}"

    for a_iri in asset_uris:
        lines.append(f"{world_iri} <{rel}/hasAsset> {a_iri} .")
    for t_idx, tex in enumerate(texture_entries):
        t_iri = f"<https://webizen.au/scene/texture/exhibit01-{t_idx}>"
        lines.extend([
            f"{world_iri} <{rel}/hasTexture> {t_iri} .",
            f"{t_iri} <{rel}/kind> <https://webizen.au/scene/texture> .",
            f"{t_iri} <{rel}/index> {t_idx} .",
            f'{t_iri} <{rel}/url> "{tex["url"]}" .',
            f'{t_iri} <{rel}/sha256> "{tex["sha256"]}" .',
            f'{t_iri} <{rel}/mimeType> "{tex["mime"]}" .',
            f"{t_iri} <{rel}/role> {tex['role']} .",
        ])
    lines.extend([
        f"{world_iri} <{rel}/kind> <https://webizen.au/scene/world> .",
        f'{world_iri} <{rel}/schema> "webizen.native-world/v1" .',
        f'{world_iri} <{rel}/units> "metres" .',
        f'{world_iri} <{rel}/up> "+Y" .',
        f'{world_iri} <{rel}/waterGeometry> "{water_url}" .',
        f'{world_iri} <{rel}/waterSha256> "{water_sha}" .',
        f'{world_iri} <https://ns.webcivics.net/plenum#validFromYear> 1834 .',
        f'{world_iri} <https://ns.webcivics.net/plenum#validToYear> 1866 .',
        f'{world_iri} <https://ns.webcivics.net/plenum#forbidsModernProps> "true"^^<http://www.w3.org/2001/XMLSchema#boolean> .',
    ])

    out = out_dir / "exhibit_01_world.n3"
    out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"[OK] Emitted real-DEM webizen.native-world/v1 N3: {len(asset_uris)} .10d assets, {len(texture_entries)} PBR textures, {total_placements} grounded placements")
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description="Comprehensive Native HMC / VibeScript / Q42 World Converter")
    ap.add_argument("--dem-dir", required=True)
    ap.add_argument("--out-dir", required=True)
    ap.add_argument("--site-assets-dir", required=True)
    ap.add_argument("--url-prefix", default="/data/ewm/history-exhibit-01/assets")
    args = ap.parse_args()

    dem_dir = Path(args.dem_dir)
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    missing = verify_dem_tile_coverage(dem_dir)
    if missing:
        print(f"[FAIL] Missing Copernicus DEM tiles: {missing}")
        return 1
    print("[OK] Stage 1: 12/12 Copernicus DEM tiles verified (0 missing tiles)")

    emit_native_living_world_vibe(out_dir)
    emit_native_world_v1_n3(out_dir, Path(args.site_assets_dir), args.url_prefix)

    violations = audit_tree(out_dir, strict_json=True)
    if violations:
        print(f"[FAIL] No-JS Gate tripped: {violations}")
        return 1
    print(f"[PASS] Stage 5: Fail-closed No-JS Gate passed on {out_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
