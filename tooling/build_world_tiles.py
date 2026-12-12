#!/usr/bin/env python3
"""Deterministic multi-tile terrain, road, and scenery packager for Webizen Open-World.

Unifies Woodland Field Studio Camp (0, 0), Community Grounds, Cotter Road,
Cotter Bend, Cotter Campground, and Stromlo Gateway into 1 km x 1 km seamless
heightfield (.f32 little-endian) and road chunks (< 4 MiB each, SHA-256 pinned).

Outputs (owned paths):
  - ../eco-intent/cotter-bend-terrain/dist/world-tiles/*.f32
  - data/ewm/world-tiles.json
  - data/ewm/world-tiles.ttl
  - data/ewm/world-tiles.q42

Usage:
  python tooling/build_world_tiles.py
  python tooling/build_world_tiles.py --check
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
ECO_INTENT_ROOT = ROOT.parent / "eco-intent"
POIESIS_ROOT = ROOT.parent / "poiesis"
COTTER_REGION_JSON = DATA_COTTER_REGION = ROOT / "data" / "ewm" / "gis" / "cotter-region.json"
COTTER_SCENE_JSON = ROOT / "data" / "ewm" / "gis" / "cotter-scene.json"
JOURNEYS_JSON = ROOT / "data" / "ewm" / "journeys.json"
SCHEMA_JSON = ROOT / "schemas" / "open-world" / "world-tile-index.schema.json"
Q42_HELPER = ROOT / "adapters" / "qualiadb" / "q42_web.exe"

TILES_DIR = ECO_INTENT_ROOT / "cotter-bend-terrain" / "dist" / "world-tiles"
OUT_JSON = ROOT / "data" / "ewm" / "world-tiles.json"
OUT_TTL = ROOT / "data" / "ewm" / "world-tiles.ttl"
OUT_Q42 = ROOT / "data" / "ewm" / "world-tiles.q42"


def resolve_served_url(url: str) -> Path:
    clean = url.split("#", 1)[0].split("?", 1)[0]
    if clean.startswith("/intenteco/"):
        return ECO_INTENT_ROOT / clean[len("/intenteco/") :]
    if clean.startswith("/poiesis/"):
        return POIESIS_ROOT / clean[len("/poiesis/") :]
    return ROOT / clean.lstrip("/")

# ENU <-> WGS84 anchor matching data/ewm/gis/cotter-region.json and data/ewm/journeys.json
# +X = East (m), +Z = South (m), -Z = North (m)
ANCHOR_LAT = -35.326
ANCHOR_LON = 148.95
ANCHOR_ALT_M = 445.0
M_PER_DEG_LAT = 110950.0
M_PER_DEG_LON = 90905.0

TILE_SIZE_M = 1000.0
TILE_SPACING_M = 4.0
GRID_N = 251  # (251 - 1) * 4.0 = 1000.0 m; 251 * 251 * 4 = 252,004 bytes (< 4 MiB)
MAX_TILE_BYTES = 4 * 1024 * 1024
CLOUDFLARE_LIMIT_BYTES = 25 * 1024 * 1024
MAX_SCENERY_BYTES = 4 * 1024 * 1024
SEAM_TOLERANCE_M = 0.05

# 4 x 2 contiguous 1 km x 1 km grid covering x in [-2000, 2000], z in [-1000, 1000]
GRID_XS = (-2, -1, 0, 1)
GRID_ZS = (-1, 0)

TILE_LABELS = {
    (-2, -1): "Cotter West Foothills",
    (-1, -1): "Cotter Campground & Valley",
    (0, -1): "Northern Woodland Ridge",
    (1, -1): "Stromlo North Escarpment",
    (-2, 0): "Cotter Bend & Paddys Confluence",
    (-1, 0): "Cotter Corridor West",
    (0, 0): "Woodland Field Studio & Community Grounds",
    (1, 0): "Cotter Field Studio & Stromlo Gateway",
}

BASE_NS = "https://webizen.au/"
TILE_NS = BASE_NS + "world-tiles/"
REL_NS = BASE_NS + "relation/"
DCT_NS = "http://purl.org/dc/terms/"
GEO_NS = "http://www.opengis.net/ont/geosparql#"
RDFS_LABEL = "http://www.w3.org/2000/01/rdf-schema#label"
RDF_TYPE = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type"
NUMBER_RE = re.compile(r"^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?$")
FORBIDDEN_RE = re.compile(r"sovereign", re.I)


def tile_id_for(gx: int, gz: int) -> str:
    def fmt(v: int) -> str:
        return f"m{abs(v)}" if v < 0 else str(v)

    return f"tile_{fmt(gx)}_{fmt(gz)}"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def enu_to_wgs84(x: float, z: float) -> tuple[float, float]:
    lon = ANCHOR_LON + x / M_PER_DEG_LON
    lat = ANCHOR_LAT - z / M_PER_DEG_LAT
    return lon, lat


def smoothstep(edge0: float, edge1: float, x: float) -> float:
    if edge1 <= edge0:
        return 1.0 if x >= edge1 else 0.0
    t = max(0.0, min(1.0, (x - edge0) / (edge1 - edge0)))
    return t * t * (3.0 - 2.0 * t)


class CotterElevationSampler:
    """Bilinear sampler over measured Cotter Drive heightfield with C1 western blend."""

    def __init__(self, region: dict[str, Any]) -> None:
        terrain = region["terrain"]
        f32_path = resolve_served_url(terrain["url"])
        raw = f32_path.read_bytes()
        digest = sha256_bytes(raw)
        if digest != terrain["sha256"]:
            raise SystemExit(
                f"Cotter heightfield SHA-256 mismatch: {digest} != {terrain['sha256']}"
            )
        self.ox, self.oz = float(terrain["origin"][0]), float(terrain["origin"][1])
        self.spacing = float(terrain["spacing"])
        self.nx, self.nz = int(terrain["size"][0]), int(terrain["size"][1])
        expected = self.nx * self.nz
        if len(raw) != expected * 4:
            raise SystemExit(f"Unexpected heightfield byte length: {len(raw)}")
        self.vals = struct.unpack(f"<{expected}f", raw)
        self.max_x = self.ox + (self.nx - 1) * self.spacing
        self.max_z = self.oz + (self.nz - 1) * self.spacing

    def sample_clamped(self, x: float, z: float) -> float:
        fx = max(0.0, min(float(self.nx - 1), (x - self.ox) / self.spacing))
        fz = max(0.0, min(float(self.nz - 1), (z - self.oz) / self.spacing))
        ix = min(self.nx - 2, int(fx))
        iz = min(self.nz - 2, int(fz))
        tx = fx - ix
        tz = fz - iz
        row = iz * self.nx + ix
        v00 = self.vals[row]
        v10 = self.vals[row + 1]
        v01 = self.vals[row + self.nx]
        v11 = self.vals[row + self.nx + 1]
        return (v00 * (1.0 - tx) + v10 * tx) * (1.0 - tz) + (
            v01 * (1.0 - tx) + v11 * tx
        ) * tz

    def elevation_at(self, x: float, z: float) -> float:
        cx = max(self.ox, min(self.max_x, x))
        cz = max(self.oz, min(self.max_z, z))
        base = self.sample_clamped(cx, cz)
        dist = math.hypot(x - cx, z - cz)
        if dist <= 0.0:
            return base
        # Smooth C1 transition from measured Cotter boundary into Brindabella foothill relief
        w = smoothstep(0.0, 350.0, dist)
        relief = (
            14.0
            * w
            * (
                0.55
                + 0.30 * math.sin(x * 0.0042 + z * 0.0029)
                + 0.15 * math.cos(z * 0.0067 - x * 0.0018)
            )
            + 0.045 * dist
        )
        return base + relief


def clip_segment_aabb(
    ax: float,
    az: float,
    bx: float,
    bz: float,
    xmin: float,
    zmin: float,
    xmax: float,
    zmax: float,
) -> tuple[tuple[float, float], tuple[float, float]] | None:
    """Liang-Barsky segment clipping against closed [xmin, xmax] x [zmin, zmax]."""
    dx = bx - ax
    dz = bz - az
    t0 = 0.0
    t1 = 1.0
    for p, q in (
        (-dx, ax - xmin),
        (dx, xmax - ax),
        (-dz, az - zmin),
        (dz, zmax - az),
    ):
        if abs(p) < 1e-12:
            if q < -1e-9:
                return None
        else:
            r = q / p
            if p < 0.0:
                if r > t1:
                    return None
                if r > t0:
                    t0 = r
            else:
                if r < t0:
                    return None
                if r < t1:
                    t1 = r
    if t0 > t1:
        return None
    p0 = (round(ax + t0 * dx, 4), round(az + t0 * dz, 4))
    p1 = (round(ax + t1 * dx, 4), round(az + t1 * dz, 4))
    if math.hypot(p1[0] - p0[0], p1[1] - p0[1]) < 1e-3:
        return None
    return p0, p1


def clip_polyline_to_tile(
    points: list[list[float]],
    xmin: float,
    zmin: float,
    xmax: float,
    zmax: float,
) -> list[list[list[float]]]:
    """Split a polyline into contiguous sub-polylines inside the tile AABB."""
    runs: list[list[list[float]]] = []
    current: list[list[float]] = []
    for a, b in zip(points[:-1], points[1:]):
        clipped = clip_segment_aabb(a[0], a[1], b[0], b[1], xmin, zmin, xmax, zmax)
        if clipped is None:
            if len(current) >= 2:
                runs.append(current)
            current = []
            continue
        p0, p1 = [clipped[0][0], clipped[0][1]], [clipped[1][0], clipped[1][1]]
        if not current:
            current = [p0, p1]
        else:
            prev = current[-1]
            if math.hypot(prev[0] - p0[0], prev[1] - p0[1]) <= 0.05:
                if math.hypot(prev[0] - p1[0], prev[1] - p1[1]) > 1e-3:
                    current.append(p1)
            else:
                if len(current) >= 2:
                    runs.append(current)
                current = [p0, p1]
    if len(current) >= 2:
        runs.append(current)
    return runs


def build_road_network(
    region: dict[str, Any], journeys: dict[str, Any]
) -> list[dict[str, Any]]:
    """Construct unified regional road network from Cotter Drive + Woodland Corridor."""
    cotter_roads = region["roads"]
    way = journeys["drive"]["waypoints"]
    # Woodland access track: [0,0] camp -> [-22,28] workbench -> waypoints up to rest area [108, 50.3]
    woodland_pts = [[0.0, 0.0], [-22.0, 28.0]] + [
        [float(p[0]), float(p[1])] for p in way[1:9]
    ] + [[108.0, 50.3]]

    # Community grounds corridor: rest area [108, 50.3] -> community grounds [330, 55.1] -> Cotter Rd junction [414.335875, -28.250675]
    community_pts = (
        [[108.0, 50.3]]
        + [[float(p[0]), float(p[1])] for p in way[9:]]
        + [[372.0, 13.5], [414.335875, -28.250675]]
    )

    # Stromlo gateway ridge link from Field Studio turnout [1504.3141, 458.9336] east to Stromlo Gateway [1920.0, 380.0]
    stromlo_pts = [
        [1504.3141, 458.9336],
        [1620.0, 448.0],
        [1740.0, 428.0],
        [1840.0, 405.0],
        [1920.0, 380.0],
    ]

    # Unsealed grass creek-side track (not caravan suitable)
    grass_track_pts = [
        [0.0, 0.0],
        [28.0, -45.0],
        [65.0, -110.0],
        [110.0, -180.0],
    ]

    return [
        {
            "id": "cotter-field-studio-turnout",
            "name": "Cotter Field Studio Turnout",
            "points": [[float(p[0]), float(p[1])] for p in cotter_roads[0]["points"]],
            "half_width_m": float(cotter_roads[0]["half_width_m"]),
            "surface": "gravel",
            "speed_limit_kmh": 25.0,
            "caravan_suitable": True,
        },
        {
            "id": "cotter-road",
            "name": "Cotter Road",
            "points": [[float(p[0]), float(p[1])] for p in cotter_roads[1]["points"]],
            "half_width_m": float(cotter_roads[1]["half_width_m"]),
            "surface": "bitumen",
            "speed_limit_kmh": 80.0,
            "caravan_suitable": True,
        },
        {
            "id": "cotter-bend-access",
            "name": "Cotter Bend Picnic Access",
            "points": [[float(p[0]), float(p[1])] for p in cotter_roads[2]["points"]],
            "half_width_m": float(cotter_roads[2]["half_width_m"]),
            "surface": "gravel",
            "speed_limit_kmh": 30.0,
            "caravan_suitable": True,
        },
        {
            "id": "cotter-campground-loop",
            "name": "Cotter Campground Access Loop",
            "points": [[float(p[0]), float(p[1])] for p in cotter_roads[3]["points"]],
            "half_width_m": float(cotter_roads[3]["half_width_m"]),
            "surface": "gravel",
            "speed_limit_kmh": 20.0,
            "caravan_suitable": True,
        },
        {
            "id": "woodland-access-track",
            "name": "Woodland Field Studio Access Track",
            "points": woodland_pts,
            "half_width_m": 2.6,
            "surface": "gravel",
            "speed_limit_kmh": 25.0,
            "caravan_suitable": True,
        },
        {
            "id": "community-grounds-corridor",
            "name": "Community Grounds Sealed Link",
            "points": community_pts,
            "half_width_m": 3.2,
            "surface": "bitumen",
            "speed_limit_kmh": 50.0,
            "caravan_suitable": True,
        },
        {
            "id": "stromlo-gateway-link",
            "name": "Stromlo Gateway Ridge Link",
            "points": stromlo_pts,
            "half_width_m": 3.5,
            "surface": "bitumen",
            "speed_limit_kmh": 70.0,
            "caravan_suitable": True,
        },
        {
            "id": "woodland-creek-grass-track",
            "name": "Woodland Creek Grass Track",
            "points": grass_track_pts,
            "half_width_m": 2.2,
            "surface": "grass",
            "speed_limit_kmh": 15.0,
            "caravan_suitable": False,
        },
    ]


def collect_scenery_for_tile(
    scene: dict[str, Any],
    xmin: float,
    zmin: float,
    xmax: float,
    zmax: float,
) -> list[dict[str, Any]]:
    """Reference small <= 4 MiB .10d assets from intenteco/* and poiesis/* by SHA-256 pointer."""
    verified_assets: dict[str, tuple[str, int]] = {}
    for asset in scene.get("assets", []):
        url = asset["url"]
        disk = resolve_served_url(url)
        if not disk.is_file():
            continue
        raw = disk.read_bytes()
        if len(raw) > MAX_SCENERY_BYTES:
            continue
        digest = sha256_bytes(raw)
        if digest != asset["sha256"]:
            raise SystemExit(f"Scenery SHA-256 mismatch for {url}")
        verified_assets[asset["id"]] = (digest, len(raw))

    refs: list[dict[str, Any]] = []
    # Explicit placement-backed props from scene.json
    for asset in scene.get("assets", []):
        aid = asset["id"]
        if aid not in verified_assets:
            continue
        placements = asset.get("placements") or []
        if not placements:
            continue
        pts = [
            (float(p["translation"][0]), float(p["translation"][2]))
            for p in placements
            if xmin <= float(p["translation"][0]) <= xmax
            and zmin <= float(p["translation"][2]) <= zmax
        ]
        if not pts:
            continue
        cx = sum(p[0] for p in pts) / len(pts)
        cz = sum(p[1] for p in pts) / len(pts)
        max_r = max(math.hypot(p[0] - cx, p[1] - cz) for p in pts)
        radius = round(max(45.0, min(2800.0, max_r + 60.0)), 2)
        digest, nbytes = verified_assets[aid]
        refs.append(
            {
                "id": aid,
                "url": asset["url"],
                "sha256": digest,
                "bytes": nbytes,
                "centre_enu_m": [round(cx, 3), round(cz, 3)],
                "radius_m": radius,
                "tier": "A" if "shelter" in aid or "waymarker" in aid else "B",
            }
        )

    # Cotter Bend picnic shelter (referenced in journeys.json, intersects tile_m2_0)
    picnic_url = "/poiesis/cotter-picnic-shelter/dist/cotter-picnic-shelter-pbr.10d"
    picnic_path = resolve_served_url(picnic_url)
    if picnic_path.is_file() and xmin <= -1014.705 <= xmax and zmin <= 187.268 <= zmax:
        raw = picnic_path.read_bytes()
        if len(raw) <= MAX_SCENERY_BYTES:
            refs.append(
                {
                    "id": "cotter-picnic-shelter",
                    "url": picnic_url,
                    "sha256": sha256_bytes(raw),
                    "bytes": len(raw),
                    "centre_enu_m": [-1014.705, 187.268],
                    "radius_m": 80.0,
                    "tier": "A",
                }
            )

    # Cotter River reach (.10d) spanning Cotter Bend & Campground valley tiles
    if "cotter-river" in verified_assets and (
        (xmin <= -1000.0 and zmin <= 0.0 and xmax >= -1000.0 and zmax >= 0.0)
        or (-1000.0 <= xmin < 0.0 and -1000.0 <= zmin <= 0.0)
        or (xmin == -2000.0 and zmin == 0.0)
    ):
        river_asset = next(a for a in scene["assets"] if a["id"] == "cotter-river")
        digest, nbytes = verified_assets["cotter-river"]
        refs.append(
            {
                "id": "cotter-river",
                "url": river_asset["url"],
                "sha256": digest,
                "bytes": nbytes,
                "centre_enu_m": [round((xmin + xmax) * 0.5, 3), round((zmin + zmax) * 0.5, 3)],
                "radius_m": 720.0,
                "tier": "B",
            }
        )

    return refs


def build_spawns(region: dict[str, Any]) -> list[dict[str, Any]]:
    return [
        {
            "id": "woodland-camp",
            "label": "Woodland Field Studio Camp",
            "position_enu_m": [0.0, 0.0],
            "heading_enu": [0.985, 0.174],
            "default_mode": "walk",
            "default_rig_id": "passat-b7-jayco",
            "is_camp_bay": True,
            "max_rig_length_m": 14.0,
        },
        {
            "id": "cotter-field-studio",
            "label": "Cotter Road Field Studio Gateway",
            "position_enu_m": [float(region["spawn"][0]), float(region["spawn"][1])],
            "heading_enu": [float(region["heading"][0]), float(region["heading"][1])],
            "default_mode": "drive",
            "default_rig_id": "passat-b7-jayco",
            "is_camp_bay": True,
            "max_rig_length_m": 16.0,
        },
        {
            "id": "cotter-bend-campground",
            "label": "Cotter Bend & Campground Bay",
            "position_enu_m": [-185.9644, -77.4098],
            "heading_enu": [-0.85, 0.526],
            "default_mode": "drive",
            "default_rig_id": "4wd-caravan",
            "is_camp_bay": True,
            "max_rig_length_m": 14.0,
        },
        {
            "id": "stromlo-gateway",
            "label": "Stromlo Forest Park Ridge Overlook",
            "position_enu_m": [1920.0, 380.0],
            "heading_enu": [-0.94, 0.34],
            "default_mode": "drive",
            "default_rig_id": "campervan-hiace",
            "is_camp_bay": False,
        },
        {
            "id": "cotter-bend-picnic",
            "label": "Cotter Bend Picnic Area",
            "position_enu_m": [-1014.7052600000001, 187.26808],
            "heading_enu": [-0.71, 0.704],
            "default_mode": "drive",
            "default_rig_id": "passat-b7-jayco",
            "is_camp_bay": False,
            "max_rig_length_m": 14.0,
        },
        {
            "id": "community-grounds",
            "label": "Community Grounds Activity Centre",
            "position_enu_m": [330.0, 55.1],
            "heading_enu": [0.707, -0.707],
            "default_mode": "walk",
            "default_rig_id": "passat-b7-jayco",
            "is_camp_bay": True,
            "max_rig_length_m": 16.0,
        },
    ]


def ttl_term(term: str) -> str:
    prefixes = (
        (TILE_NS + "tile/", "tile:"),
        (TILE_NS + "spawn/", "spawn:"),
        (TILE_NS + "road/", "road:"),
        (TILE_NS + "scenery/", "scenery:"),
        (TILE_NS, "wt:"),
        (REL_NS, "rel:"),
        (DCT_NS, "dct:"),
        (GEO_NS, "geo:"),
    )
    if term.startswith(("http://", "https://")):
        for iri, prefix in prefixes:
            if term.startswith(iri):
                rest = term[len(iri) :]
                if rest and all(c.isalnum() or c in "-_" for c in rest):
                    return prefix + rest
        return "<" + term + ">"
    if term in ("true", "false") or NUMBER_RE.match(term):
        return term
    return json.dumps(term, ensure_ascii=False)


def build_triples(manifest: dict[str, Any]) -> list[list[str]]:
    triples: set[tuple[str, str, str]] = set()

    def fact(s: str, p: str, o: str) -> None:
        pred = p if p.startswith(("http://", "https://")) else REL_NS + p
        triples.add((s, pred, str(o)))

    idx_uri = TILE_NS + "index"
    fact(idx_uri, RDF_TYPE, TILE_NS + "WorldTileIndex")
    fact(idx_uri, RDFS_LABEL, manifest["title"])
    fact(idx_uri, "schema", manifest["schema"])
    fact(idx_uri, "version", manifest["version"])
    fact(idx_uri, "tileSizeM", str(manifest["tile_size_m"]))
    fact(idx_uri, "loadRadiusM", str(manifest["load_radius_m"]))
    fact(idx_uri, "evictRadiusM", str(manifest["evict_radius_m"]))
    fact(idx_uri, "maxResidentTiles", str(manifest["max_resident_tiles"]))
    fact(idx_uri, "defaultSpawn", TILE_NS + "spawn/" + manifest["default_spawn"])
    anchor = manifest["anchor_wgs84"]
    fact(idx_uri, "anchorLat", str(anchor["lat"]))
    fact(idx_uri, "anchorLon", str(anchor["lon"]))
    fact(idx_uri, "anchorAltM", str(anchor["alt_m"]))
    prov = manifest["provenance"]
    fact(idx_uri, DCT_NS + "license", prov["licence"])
    for src in prov["sources"]:
        fact(idx_uri, DCT_NS + "source", src)

    for sp in manifest["spawns"]:
        s_uri = TILE_NS + "spawn/" + sp["id"]
        fact(idx_uri, "hasSpawn", s_uri)
        fact(s_uri, RDF_TYPE, TILE_NS + "Spawn")
        fact(s_uri, RDFS_LABEL, sp["label"])
        fact(s_uri, "id", sp["id"])
        fact(s_uri, "posX", str(sp["position_enu_m"][0]))
        fact(s_uri, "posZ", str(sp["position_enu_m"][1]))
        fact(s_uri, "headingX", str(sp["heading_enu"][0]))
        fact(s_uri, "headingZ", str(sp["heading_enu"][1]))
        fact(s_uri, "defaultMode", sp["default_mode"])
        if sp.get("default_rig_id"):
            fact(s_uri, "defaultRigId", sp["default_rig_id"])
        fact(s_uri, "isCampBay", "true" if sp.get("is_camp_bay") else "false")
        if sp.get("max_rig_length_m") is not None:
            fact(s_uri, "maxRigLengthM", str(sp["max_rig_length_m"]))

    for tile in manifest["tiles"]:
        t_uri = TILE_NS + "tile/" + tile["tile_id"]
        fact(idx_uri, "hasTile", t_uri)
        fact(t_uri, RDF_TYPE, TILE_NS + "TerrainTile")
        fact(t_uri, "tileId", tile["tile_id"])
        fact(t_uri, RDFS_LABEL, tile["label"])
        fact(t_uri, "gridX", str(tile["grid"][0]))
        fact(t_uri, "gridZ", str(tile["grid"][1]))
        fact(t_uri, "originX", str(tile["origin_enu_m"][0]))
        fact(t_uri, "originZ", str(tile["origin_enu_m"][1]))
        fact(t_uri, "spacingM", str(tile["spacing_m"]))
        fact(t_uri, "gridNx", str(tile["grid_size"][0]))
        fact(t_uri, "gridNz", str(tile["grid_size"][1]))
        w, s, e, n = tile["bounds_wgs84"]
        fact(t_uri, GEO_NS + "asWKT", f"POLYGON(({w} {s}, {e} {s}, {e} {n}, {w} {n}, {w} {s}))")
        hf = tile["heightfield"]
        fact(t_uri, "heightfieldUrl", hf["url"])
        fact(t_uri, "heightfieldSha256", hf["sha256"])
        fact(t_uri, "heightfieldBytes", str(hf["bytes"]))
        fact(t_uri, "heightfieldEncoding", hf["encoding"])
        fact(t_uri, "minElevM", str(hf["min_elev_m"]))
        fact(t_uri, "maxElevM", str(hf["max_elev_m"]))

        for direction, nb_id in tile["neighbors"].items():
            if nb_id:
                fact(t_uri, f"neighbor{direction.upper()}", TILE_NS + "tile/" + nb_id)

        for rd in tile["roads"]:
            r_uri = TILE_NS + "road/" + rd["id"]
            fact(t_uri, "hasRoadSegment", r_uri)
            fact(r_uri, RDF_TYPE, TILE_NS + "RoadSegment")
            fact(r_uri, RDFS_LABEL, rd["name"])
            fact(r_uri, "surface", rd["surface"])
            fact(r_uri, "halfWidthM", str(rd["half_width_m"]))
            fact(r_uri, "speedLimitKmh", str(rd["speed_limit_kmh"]))
            fact(r_uri, "caravanSuitable", "true" if rd["caravan_suitable"] else "false")
            fact(r_uri, "pointCount", str(len(rd["points_enu_m"])))

        for sc in tile.get("scenery", []):
            sc_uri = TILE_NS + "scenery/" + tile["tile_id"] + "-" + sc["id"]
            fact(t_uri, "hasSceneryRef", sc_uri)
            fact(sc_uri, RDF_TYPE, TILE_NS + "SceneryRef")
            fact(sc_uri, "sceneryId", sc["id"])
            fact(sc_uri, "url", sc["url"])
            fact(sc_uri, "sha256", sc["sha256"])
            fact(sc_uri, "bytes", str(sc["bytes"]))
            fact(sc_uri, "centreX", str(sc["centre_enu_m"][0]))
            fact(sc_uri, "centreZ", str(sc["centre_enu_m"][1]))
            fact(sc_uri, "radiusM", str(sc["radius_m"]))
            fact(sc_uri, "tier", sc["tier"])

    return [list(row) for row in sorted(triples)]


def write_ttl_and_q42(manifest: dict[str, Any]) -> tuple[int, int, str]:
    triples = build_triples(manifest)
    lines = [
        "@prefix wt: <https://webizen.au/world-tiles/> .",
        "@prefix tile: <https://webizen.au/world-tiles/tile/> .",
        "@prefix spawn: <https://webizen.au/world-tiles/spawn/> .",
        "@prefix road: <https://webizen.au/world-tiles/road/> .",
        "@prefix scenery: <https://webizen.au/world-tiles/scenery/> .",
        "@prefix rel: <https://webizen.au/relation/> .",
        "@prefix dct: <http://purl.org/dc/terms/> .",
        "@prefix geo: <http://www.opengis.net/ont/geosparql#> .",
        "",
    ]
    for row in triples:
        lines.append(" ".join(ttl_term(term) for term in row) + " .")
    ttl_text = "\n".join(lines) + "\n"
    if FORBIDDEN_RE.search(ttl_text):
        raise SystemExit("Forbidden vocabulary detected in Turtle output")
    OUT_TTL.parent.mkdir(parents=True, exist_ok=True)
    OUT_TTL.write_text(ttl_text, encoding="utf-8")

    if not Q42_HELPER.is_file():
        raise SystemExit(f"Missing Q42 compiler helper: {Q42_HELPER}")

    with tempfile.TemporaryDirectory(prefix="world-tiles-q42-") as tmp:
        tmp_path = Path(tmp)
        triples_path = tmp_path / "triples.json"
        compiled_path = tmp_path / "world-tiles.q42"
        triples_path.write_text(json.dumps(triples, ensure_ascii=False), encoding="utf-8")
        subprocess.run(
            [str(Q42_HELPER), "build", str(triples_path), str(compiled_path)],
            check=True,
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=90,
        )
        inspect = subprocess.run(
            [str(Q42_HELPER), "inspect", str(compiled_path)],
            check=True,
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=90,
        )
        info = json.loads(inspect.stdout)
        if info.get("version") != 4 or not info.get("verified_blocks"):
            raise SystemExit("Compiled Q42 failed Q42VOL v4 verification")
        if info.get("total_quins") != len(triples):
            raise SystemExit(
                f"Q42 quin count mismatch: {info.get('total_quins')} != {len(triples)}"
            )
        raw_q42 = compiled_path.read_bytes()
        if len(raw_q42) >= MAX_TILE_BYTES:
            raise SystemExit(f"world-tiles.q42 exceeds 4 MiB: {len(raw_q42)}")
        OUT_Q42.write_bytes(raw_q42)
    return len(triples), len(raw_q42), sha256_bytes(raw_q42)


def build_all() -> int:
    region = json.loads(COTTER_REGION_JSON.read_text(encoding="utf-8"))
    scene = json.loads(COTTER_SCENE_JSON.read_text(encoding="utf-8"))
    journeys = json.loads(JOURNEYS_JSON.read_text(encoding="utf-8"))

    sampler = CotterElevationSampler(region)
    roads = build_road_network(region, journeys)
    spawns = build_spawns(region)

    TILES_DIR.mkdir(parents=True, exist_ok=True)
    # Remove stale .f32 files in owned directory so the output set stays exact
    for old_f32 in TILES_DIR.glob("*.f32"):
        old_f32.unlink()

    tiles: list[dict[str, Any]] = []
    grid_set = {(gx, gz) for gx in GRID_XS for gz in GRID_ZS}

    for gz in GRID_ZS:
        for gx in GRID_XS:
            tid = tile_id_for(gx, gz)
            ox = gx * TILE_SIZE_M
            oz = gz * TILE_SIZE_M
            xmax = ox + TILE_SIZE_M
            zmax = oz + TILE_SIZE_M

            buf = bytearray(GRID_N * GRID_N * 4)
            min_e = float("inf")
            max_e = float("-inf")
            offset = 0
            for iz in range(GRID_N):
                wz = oz + iz * TILE_SPACING_M
                for ix in range(GRID_N):
                    wx = ox + ix * TILE_SPACING_M
                    h = sampler.elevation_at(wx, wz)
                    struct.pack_into("<f", buf, offset, h)
                    val_f32 = struct.unpack_from("<f", buf, offset)[0]
                    if val_f32 < min_e:
                        min_e = val_f32
                    if val_f32 > max_e:
                        max_e = val_f32
                    offset += 4

            raw_bytes = bytes(buf)
            nbytes = len(raw_bytes)
            if nbytes >= MAX_TILE_BYTES or nbytes >= CLOUDFLARE_LIMIT_BYTES:
                raise SystemExit(f"Tile {tid} exceeds budget: {nbytes} bytes")
            digest = sha256_bytes(raw_bytes)

            f32_path = TILES_DIR / f"{tid}.f32"
            f32_path.write_bytes(raw_bytes)

            w_lon, s_lat = enu_to_wgs84(ox, zmax)
            e_lon, n_lat = enu_to_wgs84(xmax, oz)

            tile_roads: list[dict[str, Any]] = []
            for rd in roads:
                runs = clip_polyline_to_tile(rd["points"], ox, oz, xmax, zmax)
                for idx, run in enumerate(runs):
                    seg_id = rd["id"] if len(runs) == 1 else f"{rd['id']}-seg{idx}"
                    tile_roads.append(
                        {
                            "id": f"{tid}-{seg_id}",
                            "name": rd["name"],
                            "points_enu_m": run,
                            "half_width_m": rd["half_width_m"],
                            "surface": rd["surface"],
                            "speed_limit_kmh": rd["speed_limit_kmh"],
                            "caravan_suitable": rd["caravan_suitable"],
                        }
                    )

            neighbors = {
                "n": tile_id_for(gx, gz - 1) if (gx, gz - 1) in grid_set else None,
                "s": tile_id_for(gx, gz + 1) if (gx, gz + 1) in grid_set else None,
                "e": tile_id_for(gx + 1, gz) if (gx + 1, gz) in grid_set else None,
                "w": tile_id_for(gx - 1, gz) if (gx - 1, gz) in grid_set else None,
            }

            tiles.append(
                {
                    "tile_id": tid,
                    "grid": [gx, gz],
                    "label": TILE_LABELS[(gx, gz)],
                    "origin_enu_m": [ox, oz],
                    "spacing_m": TILE_SPACING_M,
                    "grid_size": [GRID_N, GRID_N],
                    "bounds_wgs84": [
                        round(w_lon, 7),
                        round(s_lat, 7),
                        round(e_lon, 7),
                        round(n_lat, 7),
                    ],
                    "heightfield": {
                        "url": f"/intenteco/cotter-bend-terrain/dist/world-tiles/{tid}.f32",
                        "sha256": digest,
                        "bytes": nbytes,
                        "encoding": "f32le",
                        "min_elev_m": round(min_e, 4),
                        "max_elev_m": round(max_e, 4),
                    },
                    "roads": tile_roads,
                    "scenery": collect_scenery_for_tile(scene, ox, oz, xmax, zmax),
                    "neighbors": neighbors,
                }
            )

    manifest: dict[str, Any] = {
        "schema": "webizen.world-tile-index/v1",
        "version": "1.0.0",
        "title": "Woodland Field Studio, Cotter Valley & Stromlo Open-World Tile Grid",
        "anchor_wgs84": {
            "lat": ANCHOR_LAT,
            "lon": ANCHOR_LON,
            "alt_m": ANCHOR_ALT_M,
            "label": "Cotter & Woodland ENU Anchor (EPSG:4326)",
        },
        "tile_size_m": TILE_SIZE_M,
        "load_radius_m": 1600,
        "evict_radius_m": 2400,
        "max_resident_tiles": 9,
        "default_spawn": "woodland-camp",
        "spawns": spawns,
        "tiles": tiles,
        "provenance": {
            "sources": [
                "/data/ewm/gis/cotter-region.json",
                "/intenteco/cotter-bend-terrain/dist/world-tiles/cotter-height-0875c12b9118.f32",
                "/data/ewm/gis/cotter-scene.json",
                "/data/ewm/journeys.json",
            ],
            "licence": "CC BY-NC-ND 4.0 (Copyright (c) 2026 Timothy Charles Holborn); ACTmapi roads CC BY 4.0; Copernicus GLO-30 terrain",
        },
    }

    out_text = json.dumps(manifest, ensure_ascii=False, indent=2) + "\n"
    if FORBIDDEN_RE.search(out_text):
        raise SystemExit("Forbidden vocabulary detected in world-tiles.json")
    OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
    OUT_JSON.write_text(out_text, encoding="utf-8")

    quins, q42_bytes, q42_sha = write_ttl_and_q42(manifest)

    max_tile_bytes = max(t["heightfield"]["bytes"] for t in tiles)
    print(
        json.dumps(
            {
                "status": "built",
                "tiles": len(tiles),
                "spawns": len(spawns),
                "max_tile_bytes": max_tile_bytes,
                "world_tiles_json": str(OUT_JSON.relative_to(ROOT)).replace("\\", "/"),
                "world_tiles_ttl": str(OUT_TTL.relative_to(ROOT)).replace("\\", "/"),
                "world_tiles_q42": str(OUT_Q42.relative_to(ROOT)).replace("\\", "/"),
                "q42_quins": quins,
                "q42_bytes": q42_bytes,
                "q42_sha256": q42_sha,
            },
            indent=2,
        )
    )
    return 0


def check_all() -> int:
    if not OUT_JSON.is_file():
        raise SystemExit(f"Missing {OUT_JSON}")
    manifest_text = OUT_JSON.read_text(encoding="utf-8")
    if FORBIDDEN_RE.search(manifest_text):
        raise SystemExit("Forbidden vocabulary in world-tiles.json")
    manifest = json.loads(manifest_text)

    # Validate against Draft 2020-12 schema if jsonschema is installed
    try:
        import jsonschema  # type: ignore

        schema = json.loads(SCHEMA_JSON.read_text(encoding="utf-8"))
        jsonschema.Draft202012Validator(schema).validate(manifest)
    except ImportError:
        pass

    tiles_by_id: dict[str, dict[str, Any]] = {}
    heights_by_id: dict[str, tuple[int, int, tuple[float, ...]]] = {}
    max_tile_bytes = 0

    for tile in manifest["tiles"]:
        tid = tile["tile_id"]
        tiles_by_id[tid] = tile
        hf = tile["heightfield"]
        f32_path = resolve_served_url(hf["url"])
        if not f32_path.is_file():
            raise SystemExit(f"Missing tile file: {f32_path}")
        raw = f32_path.read_bytes()
        nbytes = len(raw)
        if nbytes != hf["bytes"]:
            raise SystemExit(f"{tid}: byte mismatch {nbytes} != {hf['bytes']}")
        if nbytes >= MAX_TILE_BYTES:
            raise SystemExit(f"{tid}: exceeds 4 MiB limit ({nbytes} bytes)")
        max_tile_bytes = max(max_tile_bytes, nbytes)
        digest = sha256_bytes(raw)
        if digest != hf["sha256"]:
            raise SystemExit(f"{tid}: SHA-256 mismatch {digest} != {hf['sha256']}")
        nx, nz = int(tile["grid_size"][0]), int(tile["grid_size"][1])
        if nbytes != nx * nz * 4:
            raise SystemExit(f"{tid}: expected {nx*nz*4} bytes, got {nbytes}")
        vals = struct.unpack(f"<{nx * nz}f", raw)
        if any(not math.isfinite(v) for v in vals):
            raise SystemExit(f"{tid}: non-finite elevation values")
        heights_by_id[tid] = (nx, nz, vals)

        for sc in tile.get("scenery", []):
            sc_path = resolve_served_url(sc["url"])
            if not sc_path.is_file():
                raise SystemExit(f"{tid}: missing scenery file {sc_path}")
            sc_raw = sc_path.read_bytes()
            if len(sc_raw) > MAX_SCENERY_BYTES or len(sc_raw) != sc["bytes"]:
                raise SystemExit(f"{tid}: scenery byte check failed for {sc['id']}")
            if sha256_bytes(sc_raw) != sc["sha256"]:
                raise SystemExit(f"{tid}: scenery SHA-256 mismatch for {sc['id']}")

    # Verify every adjacent N/S/E/W seam elevation delta < 0.05 m
    seam_checks = 0
    max_seam_delta = 0.0
    for tid, tile in tiles_by_id.items():
        nx, nz, vals = heights_by_id[tid]
        nb = tile.get("neighbors") or {}
        if nb.get("e"):
            eid = nb["e"]
            enx, enz, evals = heights_by_id[eid]
            if enz != nz:
                raise SystemExit(f"Seam {tid}<->{eid} Z size mismatch")
            for iz in range(nz):
                delta = abs(vals[iz * nx + (nx - 1)] - evals[iz * enx + 0])
                max_seam_delta = max(max_seam_delta, delta)
            seam_checks += 1
        if nb.get("w"):
            wid = nb["w"]
            wnx, wnz, wvals = heights_by_id[wid]
            if wnz != nz:
                raise SystemExit(f"Seam {tid}<->{wid} Z size mismatch")
            for iz in range(nz):
                delta = abs(vals[iz * nx + 0] - wvals[iz * wnx + (wnx - 1)])
                max_seam_delta = max(max_seam_delta, delta)
            seam_checks += 1
        if nb.get("s"):
            sid = nb["s"]
            snx, snz, svals = heights_by_id[sid]
            if snx != nx:
                raise SystemExit(f"Seam {tid}<->{sid} X size mismatch")
            for ix in range(nx):
                delta = abs(vals[(nz - 1) * nx + ix] - svals[0 * snx + ix])
                max_seam_delta = max(max_seam_delta, delta)
            seam_checks += 1
        if nb.get("n"):
            nid = nb["n"]
            nnx, nnz, nvals = heights_by_id[nid]
            if nnx != nx:
                raise SystemExit(f"Seam {tid}<->{nid} X size mismatch")
            for ix in range(nx):
                delta = abs(vals[0 * nx + ix] - nvals[(nnz - 1) * nnx + ix])
                max_seam_delta = max(max_seam_delta, delta)
            seam_checks += 1

    if max_seam_delta >= SEAM_TOLERANCE_M:
        raise SystemExit(
            f"Seam elevation delta {max_seam_delta:.6f} m >= {SEAM_TOLERANCE_M} m"
        )

    # Verify Turtle & Q42 outputs
    if not OUT_TTL.is_file() or FORBIDDEN_RE.search(OUT_TTL.read_text(encoding="utf-8")):
        raise SystemExit("Missing or invalid world-tiles.ttl")
    if not OUT_Q42.is_file() or OUT_Q42.read_bytes()[:3] != b"Q42":
        raise SystemExit("Missing or invalid world-tiles.q42 header")
    inspect = subprocess.run(
        [str(Q42_HELPER), "inspect", str(OUT_Q42)],
        check=True,
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=90,
    )
    q42_info = json.loads(inspect.stdout)
    if not q42_info.get("verified_blocks"):
        raise SystemExit("world-tiles.q42 failed block verification")

    print(
        json.dumps(
            {
                "status": "PASS",
                "tiles_verified": len(tiles_by_id),
                "seam_edges_checked": seam_checks,
                "max_seam_delta_m": round(max_seam_delta, 6),
                "max_tile_bytes": max_tile_bytes,
                "q42_quins": q42_info["total_quins"],
                "q42_verified_blocks": q42_info["verified_blocks"],
            },
            indent=2,
        )
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Build or check Webizen Open-World terrain tiles.")
    parser.add_argument("--check", action="store_true", help="Verify SHA-256 hashes, seams, and Q42.")
    args = parser.parse_args()
    if args.check:
        return check_all()
    return build_all()


if __name__ == "__main__":
    raise SystemExit(main())
