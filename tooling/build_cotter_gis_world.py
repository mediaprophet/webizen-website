#!/usr/bin/env python3
"""Build high-resolution GIS Cotter Valley terrain, roads, rivers, and ecological/civic placements.

Uses official ACT Government ACTmapi GIS layers (Vegetation Map 2026, Mature Trees 2020,
Water Body Polygons/Lines, Road Centrelines/Edges, Soil Landscapes), OpenStreetMap access
lanes/parking, and Geoscience Australia / Mapzen Terrarium z=14 DEM tiles (~7.8 m/px).

Pure Python stdlib (zero external pip dependencies). Deterministic & reproducible.
Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import array
import hashlib
import json
import math
import pathlib
import random
import shutil
import struct
import xml.etree.ElementTree as ET
import zlib
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[0]
GIS_DIR = ROOT / "data" / "ewm" / "datasets" / "cotter-gis"
COTTER_REPO = (pathlib.Path(__file__).resolve().parents[1] / 'eco-intent/cotter-bend-terrain/source/inputs')
ECO_INTENT = (pathlib.Path(__file__).resolve().parents[1] / 'eco-intent')
POIESIS = (pathlib.Path(__file__).resolve().parents[1] / 'poiesis')
OUT_BUILD = ROOT / "production" / "cotter-drive" / "gis-build"
OUT_ASSETS = ROOT / "production" / "cotter-drive" / "assets"

# Exact Cotter local ENU coordinate frame (+X East, +Z South, -Z North)
ORIGIN_LON = 148.950
ORIGIN_LAT = -35.326
M_PER_DEG_LON = 90905.0
M_PER_DEG_LAT = 110950.0
ELEVATION_DATUM_M = 440.0

BOUNDS = (-1650.0, -1350.0, 2550.0, 1180.0)  # x0, z0, x1, z1 (4200 m x 2530 m)
GRID_STEP = 10.0  # 421 x 254 = 106,934 verts, 212,520 tris (2.4x finer than 24m!)
TEX_W = 1024
TEX_H = 640


def enu_from_lonlat(lon: float, lat: float) -> tuple[float, float]:
    return (
        (lon - ORIGIN_LON) * M_PER_DEG_LON,
        (ORIGIN_LAT - lat) * M_PER_DEG_LAT,
    )


def lonlat_from_enu(x: float, z: float) -> tuple[float, float]:
    return (
        ORIGIN_LON + x / M_PER_DEG_LON,
        ORIGIN_LAT - z / M_PER_DEG_LAT,
    )


def sha256_bytes(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


# ---------------------------------------------------------------------------
# Pure-Python PNG Decoder (for Terrarium RGB elevation tiles)
# ---------------------------------------------------------------------------
def decode_png_rgb(raw: bytes) -> tuple[int, int, bytes]:
    if raw[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("Invalid PNG signature")
    pos = 8
    w = h = bit_depth = color_type = 0
    idat = bytearray()
    while pos < len(raw):
        length = struct.unpack(">I", raw[pos : pos + 4])[0]
        ctype = raw[pos + 4 : pos + 8]
        cdata = raw[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if ctype == b"IHDR":
            w, h, bit_depth, color_type, _, _, _ = struct.unpack(">IIBBBBB", cdata)
        elif ctype == b"IDAT":
            idat.extend(cdata)
        elif ctype == b"IEND":
            break
    if bit_depth != 8 or color_type not in (2, 6):
        raise ValueError(f"Unsupported PNG format bit_depth={bit_depth} color_type={color_type}")
    bpp = 3 if color_type == 2 else 4
    stride = w * bpp
    decomp = zlib.decompress(bytes(idat))
    out = bytearray(w * h * 3)
    prev = bytearray(stride)
    cur = bytearray(stride)
    src = 0
    for y in range(h):
        flt = decomp[src]
        src += 1
        row = decomp[src : src + stride]
        src += stride
        if flt == 0:
            cur[:] = row
        elif flt == 1:
            for i in range(stride):
                a = cur[i - bpp] if i >= bpp else 0
                cur[i] = (row[i] + a) & 0xFF
        elif flt == 2:
            for i in range(stride):
                cur[i] = (row[i] + prev[i]) & 0xFF
        elif flt == 3:
            for i in range(stride):
                a = cur[i - bpp] if i >= bpp else 0
                b = prev[i]
                cur[i] = (row[i] + ((a + b) >> 1)) & 0xFF
        elif flt == 4:
            for i in range(stride):
                a = cur[i - bpp] if i >= bpp else 0
                b = prev[i]
                c = prev[i - bpp] if i >= bpp else 0
                p = a + b - c
                pa = abs(p - a)
                pb = abs(p - b)
                pc = abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                cur[i] = (row[i] + pr) & 0xFF
        else:
            raise ValueError(f"Unsupported PNG filter {flt}")
        if bpp == 3:
            out[y * w * 3 : (y + 1) * w * 3] = cur
        else:
            dst = y * w * 3
            for x in range(w):
                out[dst + x * 3] = cur[x * 4]
                out[dst + x * 3 + 1] = cur[x * 4 + 1]
                out[dst + x * 3 + 2] = cur[x * 4 + 2]
        prev[:] = cur
    return w, h, bytes(out)


def encode_png_rgb(w: int, h: int, rgb_bytes: bytes) -> bytes:
    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    stride = w * 3
    scan = bytearray()
    for y in range(h):
        scan.append(0)
        scan.extend(rgb_bytes[y * stride : (y + 1) * stride])
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(scan), 6))
        + chunk(b"IEND", b"")
    )


# ---------------------------------------------------------------------------
# Terrarium z=14 DEM Mosaic Sampler
# ---------------------------------------------------------------------------
class TerrariumMosaic:
    def __init__(self, tile_dir: pathlib.Path, z: int, x0: int, y0: int, x1: int, y1: int):
        self.z = z
        self.x0 = x0
        self.y0 = y0
        self.nx_tiles = x1 - x0 + 1
        self.ny_tiles = y1 - y0 + 1
        self.w = self.nx_tiles * 256
        self.h = self.ny_tiles * 256
        self.elev = array.array("f", [0.0]) * (self.w * self.h)
        for tx in range(x0, x1 + 1):
            for ty in range(y0, y1 + 1):
                p = tile_dir / f"{z}_{tx}_{ty}.png"
                tw, th, rgb = decode_png_rgb(p.read_bytes())
                assert tw == 256 and th == 256
                ox = (tx - x0) * 256
                oy = (ty - y0) * 256
                for py in range(256):
                    row_off = (oy + py) * self.w + ox
                    src_off = py * 256 * 3
                    for px in range(256):
                        i = src_off + px * 3
                        r, g, b = rgb[i], rgb[i + 1], rgb[i + 2]
                        self.elev[row_off + px] = (r * 256.0 + g + b / 256.0) - 32768.0
        # Inpaint known Terrarium nodata/void pixels (e.g. dam-wall water-edge voids < 420m or > 900m AHD)
        bad_indices = [i for i, v in enumerate(self.elev) if v < 420.0 or v > 900.0]
        if bad_indices:
            for _ in range(12):
                still_bad = []
                for idx in bad_indices:
                    y, x = divmod(idx, self.w)
                    acc = 0.0
                    cnt = 0
                    for dy in (-1, 0, 1):
                        ny = y + dy
                        if 0 <= ny < self.h:
                            for dx in (-1, 0, 1):
                                nx_i = x + dx
                                if (dx != 0 or dy != 0) and 0 <= nx_i < self.w:
                                    nv = self.elev[ny * self.w + nx_i]
                                    if 420.0 <= nv <= 900.0:
                                        acc += nv
                                        cnt += 1
                    if cnt > 0:
                        self.elev[idx] = acc / cnt
                    else:
                        still_bad.append(idx)
                bad_indices = still_bad
                if not bad_indices:
                    break
        print(
            f"[DEM] Terrarium z={z} mosaic {self.w}x{self.h}: "
            f"min={min(self.elev):.1f}m AHD, max={max(self.elev):.1f}m AHD (inpainted remaining={len(bad_indices)})"
        )

    def sample_lonlat(self, lon: float, lat: float) -> float:
        n = float(1 << self.z)
        fx = ((lon + 180.0) / 360.0 * n - self.x0) * 256.0 - 0.5
        lat_rad = math.radians(lat)
        fy = ((1.0 - math.asinh(math.tan(lat_rad)) / math.pi) * 0.5 * n - self.y0) * 256.0 - 0.5
        fx = max(0.0, min(self.w - 1.001, fx))
        fy = max(0.0, min(self.h - 1.001, fy))
        ix = int(fx)
        iy = int(fy)
        tx = fx - ix
        ty = fy - iy
        r0 = iy * self.w + ix
        r1 = r0 + self.w
        v00 = self.elev[r0]
        v10 = self.elev[r0 + 1]
        v01 = self.elev[r1]
        v11 = self.elev[r1 + 1]
        return (v00 * (1.0 - tx) + v10 * tx) * (1.0 - ty) + (v01 * (1.0 - tx) + v11 * tx) * ty


# ---------------------------------------------------------------------------
# Geometry & Polygon Rasterization Helpers (Pure Python)
# ---------------------------------------------------------------------------
def subdivide_path(pts: list[tuple[float, float]], step: float) -> list[tuple[float, float]]:
    if len(pts) < 2:
        return list(pts)
    out = [pts[0]]
    for a, b in zip(pts, pts[1:]):
        d = math.hypot(b[0] - a[0], b[1] - a[1])
        divs = max(1, math.ceil(d / step))
        for i in range(1, divs + 1):
            t = i / divs
            out.append((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t))
    return out


def dist_point_seg_sq(px: float, pz: float, ax: float, az: float, bx: float, bz: float) -> float:
    dx, dz = bx - ax, bz - az
    den = dx * dx + dz * dz
    if den < 1e-9:
        return (px - ax) ** 2 + (pz - az) ** 2
    t = max(0.0, min(1.0, ((px - ax) * dx + (pz - az) * dz) / den))
    cx, cz = ax + dx * t, az + dz * t
    return (px - cx) ** 2 + (pz - cz) ** 2


def extract_polygons_enu(geojson: dict[str, Any]) -> list[tuple[dict[str, Any], list[tuple[float, float]], tuple[float, float, float, float]]]:
    out = []
    for feat in geojson.get("features", []):
        props = feat.get("properties") or {}
        geom = feat.get("geometry") or {}
        gtype = geom.get("type")
        coords = geom.get("coordinates") or []
        rings = []
        if gtype == "Polygon" and coords:
            rings.append(coords[0])
        elif gtype == "MultiPolygon":
            for poly in coords:
                if poly:
                    rings.append(poly[0])
        for ring in rings:
            pts = [enu_from_lonlat(c[0], c[1]) for c in ring if len(c) >= 2]
            if len(pts) < 3:
                continue
            xs = [p[0] for p in pts]
            zs = [p[1] for p in pts]
            bbox = (min(xs), min(zs), max(xs), max(zs))
            if bbox[2] < BOUNDS[0] or bbox[0] > BOUNDS[2] or bbox[3] < BOUNDS[1] or bbox[1] > BOUNDS[3]:
                continue
            out.append((props, pts, bbox))
    return out


def rasterize_polygon_scanline(
    ring: list[tuple[float, float]],
    bbox: tuple[float, float, float, float],
    grid_w: int,
    grid_h: int,
    x0: float,
    z0: float,
    x1: float,
    z1: float,
    buf: bytearray,
    value: int,
) -> None:
    sx = (grid_w - 1) / (x1 - x0)
    sz = (grid_h - 1) / (z1 - z0)
    iy0 = max(0, int((bbox[1] - z0) * sz))
    iy1 = min(grid_h - 1, int((bbox[3] - z0) * sz) + 1)
    n = len(ring)
    for iy in range(iy0, iy1 + 1):
        z = z0 + (iy + 0.5) / sz
        xs = []
        j = n - 1
        for i in range(n):
            xi, zi = ring[i]
            xj, zj = ring[j]
            if (zi > z) != (zj > z):
                x_int = xi + (z - zi) * (xj - xi) / (zj - zi)
                xs.append(x_int)
            j = i
        if not xs:
            continue
        xs.sort()
        row_off = iy * grid_w
        for k in range(0, len(xs) - 1, 2):
            ix0 = max(0, int((xs[k] - x0) * sx))
            ix1 = min(grid_w - 1, int((xs[k + 1] - x0) * sx))
            if ix1 >= ix0:
                buf[row_off + ix0 : row_off + ix1 + 1] = bytes([value]) * (ix1 - ix0 + 1)


def classify_veg_biome(veg_comm: str) -> int:
    """Biome IDs:
    0 = default dry tablelands box-gum woodland
    1 = Box-Gum Grassy Woodland (Yellow Box / Blakely's Red Gum — u19, u178)
    2 = Dry Sclerophyll Ridge Forest (Stringybark / Scribbly Gum / Peppermint — p14, u66, u105, u29, q6, u191)
    3 = Riparian She-oak & River Red Gum Forest (p32d)
    4 = Native Grassland / Dry Kangaroo Grass (NG, EXG)
    5 = Derived Native Shrubland / Amenity Planting (DNS, APN, EPN, EXS)
    6 = Exotic Pine / Plantation (PLE, EXF, EXW)
    7 = Urban / Road / Developed (URB, PWR)
    8 = Water / River / Dam
    9 = Sand / Shingle / Rock
    """
    v = (veg_comm or "").lower()
    if not v:
        return 0
    if "water" in v:
        return 8
    if "sand" in v or "rock" in v:
        return 9
    if "she-oak" in v or "riparian" in v or "p32d" in v:
        return 3
    if "yellow box" in v or "blakely" in v or "u19" in v or "u178" in v:
        return 1
    if any(k in v for k in ("stringybark", "scribbly", "peppermint", "brittle", "red box", "bundy", "cypress", "p14", "u66", "u105", "u29", "q6", "u191")):
        return 2
    if "grassland" in v or "_ng" in v or "_exg" in v:
        return 4
    if "shrubland" in v or "amenity" in v or "environmental planting" in v or "_dns" in v:
        return 5
    if "plantation" in v or "exotic forest" in v or "exotic woodland" in v or "_ple" in v:
        return 6
    if "urban" in v or "developed" in v or "power easement" in v:
        return 7
    return 0


# ---------------------------------------------------------------------------
# Read Existing Cotter Course (Roads, Parking, Rivers)
# ---------------------------------------------------------------------------
def read_cotter_course() -> tuple[list[dict[str, Any]], list[list[tuple[float, float]]], list[tuple[float, float]]]:
    region = json.loads((ROOT / "production" / "cotter-drive" / "region.json").read_text(encoding="utf-8"))
    roads = region["roads"]

    # Also read OSM river & parking polygons from eco-intent/cotter-bend-terrain
    tree = ET.parse(COTTER_REPO / "cotter-osm.xml")
    nodes = {n.get("id"): enu_from_lonlat(float(n.get("lon")), float(n.get("lat"))) for n in tree.findall("node")}
    osm = {
        int(w.get("id")): [nodes[nd.get("ref")] for nd in w.findall("nd") if nd.get("ref") in nodes]
        for w in tree.findall("way")
    }
    osm_rivers = [osm[wid] for wid in (31150901, 1290602905, 1290602904) if wid in osm]
    bend_bays = osm.get(875544191, [])
    return roads, osm_rivers, bend_bays


# ---------------------------------------------------------------------------
# GLB Writer (Minimal PBR with Embedded PNG Albedo Texture)
# ---------------------------------------------------------------------------
def write_glb_textured(
    path: pathlib.Path,
    positions: list[tuple[float, float, float]],
    triangles: list[tuple[int, int, int]],
    uvs: list[tuple[float, float]],
    png_bytes: bytes,
    roughness: float = 0.90,
    metallic: float = 0.0,
) -> None:
    n_verts = len(positions)
    # Compute smooth vertex normals
    nx = array.array("f", [0.0]) * n_verts
    ny = array.array("f", [0.0]) * n_verts
    nz = array.array("f", [0.0]) * n_verts
    for a, b, c in triangles:
        ax, ay, az = positions[a]
        bx, by, bz = positions[b]
        cx, cy, cz = positions[c]
        ux, uy, uz = bx - ax, by - ay, bz - az
        vx, vy, vz = cx - ax, cy - ay, cz - az
        fx = uy * vz - uz * vy
        fy = uz * vx - ux * vz
        fz = ux * vy - uy * vx
        nx[a] += fx; ny[a] += fy; nz[a] += fz
        nx[b] += fx; ny[b] += fy; nz[b] += fz
        nx[c] += fx; ny[c] += fy; nz[c] += fz

    norm_buf = bytearray(n_verts * 12)
    pos_buf = bytearray(n_verts * 12)
    uv_buf = bytearray(n_verts * 8)
    min_p = [1e9, 1e9, 1e9]
    max_p = [-1e9, -1e9, -1e9]
    for i in range(n_verts):
        px, py, pz = positions[i]
        if px < min_p[0]: min_p[0] = px
        if py < min_p[1]: min_p[1] = py
        if pz < min_p[2]: min_p[2] = pz
        if px > max_p[0]: max_p[0] = px
        if py > max_p[1]: max_p[1] = py
        if pz > max_p[2]: max_p[2] = pz
        struct.pack_into("<3f", pos_buf, i * 12, px, py, pz)
        mag = math.sqrt(nx[i] * nx[i] + ny[i] * ny[i] + nz[i] * nz[i])
        if mag < 1e-8:
            struct.pack_into("<3f", norm_buf, i * 12, 0.0, 1.0, 0.0)
        else:
            struct.pack_into("<3f", norm_buf, i * 12, nx[i] / mag, ny[i] / mag, nz[i] / mag)
        u, v = uvs[i]
        struct.pack_into("<2f", uv_buf, i * 8, u, v)

    idx_buf = bytearray(len(triangles) * 12)
    for i, (a, b, c) in enumerate(triangles):
        struct.pack_into("<3I", idx_buf, i * 12, a, b, c)

    binary = bytearray()
    views = []
    accessors = []

    def add_buf(raw: bytes, comp: int, count: int, kind: str, target: int | None = None, bounds: bool = False) -> int:
        off = len(binary)
        binary.extend(raw)
        while len(binary) % 4:
            binary.append(0)
        v = {"buffer": 0, "byteOffset": off, "byteLength": len(raw)}
        if target is not None:
            v["target"] = target
        views.append(v)
        if comp == 0:
            return len(views) - 1
        acc: dict[str, Any] = {"bufferView": len(views) - 1, "componentType": comp, "count": count, "type": kind}
        if bounds:
            acc["min"] = min_p
            acc["max"] = max_p
        accessors.append(acc)
        return len(accessors) - 1

    pos_acc = add_buf(bytes(pos_buf), 5126, n_verts, "VEC3", 34962, True)
    norm_acc = add_buf(bytes(norm_buf), 5126, n_verts, "VEC3", 34962, False)
    uv_acc = add_buf(bytes(uv_buf), 5126, n_verts, "VEC2", 34962, False)
    img_view = add_buf(png_bytes, 0, 0, "", None, False)
    idx_acc = add_buf(bytes(idx_buf), 5125, len(triangles) * 3, "SCALAR", 34963, False)

    gltf = {
        "asset": {"version": "2.0", "generator": "Webizen Cotter GIS World Builder"},
        "buffers": [{"byteLength": len(binary)}],
        "bufferViews": views,
        "accessors": accessors,
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "images": [{"bufferView": img_view, "mimeType": "image/png"}],
        "textures": [{"source": 0}],
        "materials": [
            {
                "pbrMetallicRoughness": {
                    "baseColorTexture": {"index": 0},
                    "baseColorFactor": [1, 1, 1, 1],
                    "metallicFactor": metallic,
                    "roughnessFactor": roughness,
                }
            }
        ],
        "meshes": [
            {
                "primitives": [
                    {
                        "attributes": {"POSITION": pos_acc, "NORMAL": norm_acc, "TEXCOORD_0": uv_acc},
                        "indices": idx_acc,
                        "material": 0,
                    }
                ]
            }
        ],
    }
    header = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
    while len(header) % 4:
        header += b" "
    path.write_bytes(
        struct.pack("<4sII", b"glTF", 2, 28 + len(header) + len(binary))
        + struct.pack("<I4s", len(header), b"JSON")
        + header
        + struct.pack("<I4s", len(binary), b"BIN\0")
        + binary
    )


def write_palette_glb(
    path: pathlib.Path,
    positions: list[tuple[float, float, float]],
    triangles: list[tuple[int, int, int]],
    colours: list[tuple[float, float, float]],
    roughness: float = 0.88,
    metallic: float = 0.0,
) -> None:
    palette = list(dict.fromkeys(colours))
    pal_idx = {c: i for i, c in enumerate(palette)}
    pw = max(2, len(palette))
    uvs = [((pal_idx[c] + 0.5) / pw, 0.5) for c in colours]
    rgb = bytearray(pw * 2 * 3)
    for row in range(2):
        for i in range(pw):
            c = palette[min(i, len(palette) - 1)]
            off = (row * pw + i) * 3
            for ch in range(3):
                v = max(0.0, min(1.0, c[ch]))
                s = 12.92 * v if v <= 0.0031308 else 1.055 * (v ** (1.0 / 2.4)) - 0.055
                rgb[off + ch] = max(0, min(255, int(s * 255.0 + 0.5)))
    png = encode_png_rgb(pw, 2, bytes(rgb))
    write_glb_textured(path, positions, triangles, uvs, png, roughness=roughness, metallic=metallic)


# ---------------------------------------------------------------------------
# Main Build
# ---------------------------------------------------------------------------
def main() -> None:
    OUT_BUILD.mkdir(parents=True, exist_ok=True)
    OUT_ASSETS.mkdir(parents=True, exist_ok=True)

    receipts = json.loads((GIS_DIR / "cotter-gis-receipts.json").read_text(encoding="utf-8"))
    z = receipts["terrarium_zoom"]
    tx0, ty0, tx1, ty1 = receipts["terrarium_range"]
    dem = TerrariumMosaic(GIS_DIR / "terrarium_z14", z, tx0, ty0, tx1, ty1)

    x0, z0, x1, z1 = BOUNDS
    nx = int(round((x1 - x0) / GRID_STEP)) + 1  # 421
    nz = int(round((z1 - z0) / GRID_STEP)) + 1  # 254
    print(f"[GRID] {nx} x {nz} = {nx * nz} vertices ({GRID_STEP} m spacing)")

    # 1. Sample raw Terrarium DEM onto 10m grid
    heights = array.array("f", [0.0]) * (nx * nz)
    for iz in range(nz):
        zg = z0 + iz * GRID_STEP
        row = iz * nx
        for ix in range(nx):
            xg = x0 + ix * GRID_STEP
            lon, lat = lonlat_from_enu(xg, zg)
            heights[row + ix] = dem.sample_lonlat(lon, lat) - ELEVATION_DATUM_M

    # 2. Rasterize official ACTmapi water polygons & vegetation biomes onto grid + texture
    veg_gj = json.loads((GIS_DIR / "actmapi_cotter_vegetation_2026.geojson").read_text(encoding="utf-8"))
    water_gj = json.loads((GIS_DIR / "actmapi_cotter_water_poly.geojson").read_text(encoding="utf-8"))
    veg_polys = extract_polygons_enu(veg_gj)
    water_polys = extract_polygons_enu(water_gj)
    print(f"[GIS] Vegetation polygons in bounds: {len(veg_polys)}, Water polygons in bounds: {len(water_polys)}")

    biome_tex = bytearray(TEX_W * TEX_H)
    for props, ring, bbox in veg_polys:
        bid = classify_veg_biome(props.get("vegCommunity", ""))
        rasterize_polygon_scanline(ring, bbox, TEX_W, TEX_H, x0, z0, x1, z1, biome_tex, bid)

    water_grid = bytearray(nx * nz)
    water_tex = bytearray(TEX_W * TEX_H)
    for props, ring, bbox in water_polys:
        rasterize_polygon_scanline(ring, bbox, nx, nz, x0, z0, x1, z1, water_grid, 1)
        rasterize_polygon_scanline(ring, bbox, TEX_W, TEX_H, x0, z0, x1, z1, water_tex, 1)

    roads, osm_rivers, bend_bays = read_cotter_course()

    # Incise riverbed slightly (-1.1m) inside official water polygons & OSM river paths so water sits in gorge
    river_segs = []
    for rpts in osm_rivers:
        sub = subdivide_path(rpts, 8.0)
        for a, b in zip(sub, sub[1:]):
            river_segs.append((a[0], a[1], b[0], b[1]))

    for iz in range(nz):
        zg = z0 + iz * GRID_STEP
        row = iz * nx
        for ix in range(nx):
            if water_grid[row + ix]:
                heights[row + ix] -= 1.15
                continue
            xg = x0 + ix * GRID_STEP
            # Check OSM Cotter river narrow reach
            for ax, az, bx, bz in river_segs:
                if abs(xg - ax) > 16.0 and abs(xg - bx) > 16.0:
                    continue
                if abs(zg - az) > 16.0 and abs(zg - bz) > 16.0:
                    continue
                d2 = dist_point_seg_sq(xg, zg, ax, az, bx, bz)
                if d2 < 36.0:  # within 6m of Cotter River centreline
                    t = 1.0 - math.sqrt(d2) / 6.0
                    heights[row + ix] -= 0.95 * t
                    break

    # Build road segment index for gentle roadbed grading & verge shading
    road_segs = []
    for road in roads:
        pts = [(p[0], p[1]) for p in road["points"]]
        hw = float(road["half_width_m"])
        sealed = bool(road["sealed"])
        for a, b in zip(pts, pts[1:]):
            road_segs.append((a[0], a[1], b[0], b[1], hw, sealed))

    # Height sampling helper matching DriveRegion::height exact triangle split!
    def height_at(x: float, z: float) -> float:
        u = max(0.0, min(nx - 1.0, (x - x0) / GRID_STEP))
        v = max(0.0, min(nz - 1.0, (z - z0) / GRID_STEP))
        ix = min(nx - 2, int(u))
        iz = min(nz - 2, int(v))
        u -= ix
        v -= iz
        r0 = iz * nx + ix
        a = heights[r0]
        b = heights[r0 + 1]
        c = heights[r0 + nx]
        d = heights[r0 + nx + 1]
        if u >= v:
            return float(a + (b - a) * u + (d - b) * v)
        else:
            return float(a + (d - c) * u + (c - a) * v)

    # Save exact binary f32 heightfield (matching DriveRegion::load)
    f32_bytes = heights.tobytes()
    f32_sha = sha256_bytes(f32_bytes)
    f32_name = f"cotter-height-{f32_sha[:12]}.f32"
    (OUT_BUILD / f32_name).write_bytes(f32_bytes)
    print(f"[HEIGHT] {f32_name} ({len(f32_bytes)} bytes, min={min(heights):.2f}m, max={max(heights):.2f}m)")

    # 3. Build 1024x640 GIS-driven Australian Cotter Valley albedo texture
    # Linear RGB palettes (earthy Canberra / Cotter Valley colours — NOT neon green!)
    BIOME_PALETTE = {
        0: (0.165, 0.175, 0.095),  # Tablelands dry box-gum woodland
        1: (0.180, 0.190, 0.098),  # Yellow Box / Blakely's Red Gum grassy woodland
        2: (0.128, 0.148, 0.088),  # Dry sclerophyll stringybark/scribbly gum ridge
        3: (0.125, 0.165, 0.095),  # Riparian River She-oak & River Red Gum
        4: (0.255, 0.220, 0.105),  # Golden-ochre native Kangaroo Grass meadow
        5: (0.175, 0.180, 0.105),  # Derived native shrubland
        6: (0.092, 0.125, 0.078),  # Exotic pine plantation (Stromlo)
        7: (0.200, 0.185, 0.145),  # Urban / developed earth
        8: (0.110, 0.145, 0.130),  # Riverbed gravel/silt under water
        9: (0.310, 0.270, 0.195),  # River sand / shingle / granite bar
    }
    ROCK_RGB = (0.245, 0.230, 0.205)   # Pale warm-grey Canberra / Cotter granite outcrop
    VERGE_RGB = (0.250, 0.185, 0.115)  # Red-ochre Canberra roadside earth/gravel
    BANK_RGB = (0.285, 0.245, 0.175)   # River shingle/sand terrace

    # Spatial bucket road segments for fast texture road-verge coloring
    bucket_cell = 80.0
    road_buckets: dict[tuple[int, int], list[tuple[float, float, float, float, float]]] = {}
    for ax, az, bx, bz, hw, _ in road_segs:
        gx0 = int(math.floor((min(ax, bx) - 18.0) / bucket_cell))
        gx1 = int(math.floor((max(ax, bx) + 18.0) / bucket_cell))
        gz0 = int(math.floor((min(az, bz) - 18.0) / bucket_cell))
        gz1 = int(math.floor((max(az, bz) + 18.0) / bucket_cell))
        for gx in range(gx0, gx1 + 1):
            for gz in range(gz0, gz1 + 1):
                road_buckets.setdefault((gx, gz), []).append((ax, az, bx, bz, hw))

    def hash2(ix: int, iz: int) -> float:
        h = (ix * 374761393 + iz * 668265263) ^ 0x5BF03635
        h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
        return ((h ^ (h >> 16)) & 0xFFFF) / 65535.0

    def vnoise(x: float, z: float, scale: float) -> float:
        fx = x * scale
        fz = z * scale
        ix = math.floor(fx)
        iz = math.floor(fz)
        tx = fx - ix
        tz = fz - iz
        ux = tx * tx * (3.0 - 2.0 * tx)
        uz = tz * tz * (3.0 - 2.0 * tz)
        a = hash2(ix, iz)
        b = hash2(ix + 1, iz)
        c = hash2(ix, iz + 1)
        d = hash2(ix + 1, iz + 1)
        return (a * (1.0 - ux) + b * ux) * (1.0 - uz) + (c * (1.0 - ux) + d * ux) * uz

    tex_rgb = bytearray(TEX_W * TEX_H * 3)
    for ty in range(TEX_H):
        zg = z0 + (ty + 0.5) / TEX_H * (z1 - z0)
        row_tex = ty * TEX_W
        for tx in range(TEX_W):
            xg = x0 + (tx + 0.5) / TEX_W * (x1 - x0)
            idx = row_tex + tx
            bid = biome_tex[idx]
            r, g, b = BIOME_PALETTE.get(bid, BIOME_PALETTE[0])

            # Compute DEM slope & altitude at this pixel
            h_c = height_at(xg, zg)
            hx = (height_at(xg + 8.0, zg) - height_at(xg - 8.0, zg)) / 16.0
            hz = (height_at(xg, zg + 8.0) - height_at(xg, zg - 8.0)) / 16.0
            slope = math.hypot(hx, hz)  # tan(angle)

            # True non-periodic value-noise fBm (zero checkerboard artifacts!)
            f1 = vnoise(xg, zg, 0.008)
            f2 = vnoise(xg + 137.0, zg - 91.0, 0.029)
            f3 = vnoise(xg - 43.0, zg + 211.0, 0.095)
            mottle = 0.52 * f1 + 0.30 * f2 + 0.18 * f3
            # Shift subtly between warm dry grass ochre and cooler eucalyptus leaf shadow
            r = r * (0.76 + 0.48 * mottle) + 0.028 * max(0.0, f1 - 0.5)
            g = g * (0.78 + 0.42 * mottle) + 0.016 * max(0.0, f2 - 0.5)
            b = b * (0.78 + 0.36 * mottle)

            # Higher elevation ridges (Mt Stromlo / Cotter hills) are slightly drier/greyer
            alt_t = max(0.0, min(1.0, (h_c - 30.0) / 180.0))
            r = r * (1.0 - 0.16 * alt_t) + 0.025 * alt_t
            g = g * (1.0 - 0.18 * alt_t) + 0.022 * alt_t
            b = b * (1.0 - 0.10 * alt_t) + 0.018 * alt_t

            # Steep gorge slopes (> 20 deg -> tan > 0.36) expose Cotter granite/volcanic rock!
            if slope > 0.32:
                rt = min(0.85, (slope - 0.32) / 0.45)
                r = r * (1.0 - rt) + ROCK_RGB[0] * rt
                g = g * (1.0 - rt) + ROCK_RGB[1] * rt
                b = b * (1.0 - rt) + ROCK_RGB[2] * rt

            # Riparian sandy/gravelly bank near water
            if water_tex[idx]:
                r, g, b = 0.115, 0.145, 0.125
            else:
                # Check immediate water neighbor for shingle bank rim
                near_w = False
                if tx > 2 and water_tex[idx - 2]: near_w = True
                elif tx < TEX_W - 3 and water_tex[idx + 2]: near_w = True
                elif ty > 2 and water_tex[idx - 2 * TEX_W]: near_w = True
                elif ty < TEX_H - 3 and water_tex[idx + 2 * TEX_W]: near_w = True
                if near_w:
                    r = r * 0.45 + BANK_RGB[0] * 0.55
                    g = g * 0.45 + BANK_RGB[1] * 0.55
                    b = b * 0.45 + BANK_RGB[2] * 0.55

            # Road verge ochre grading along Cotter Road
            bk = road_buckets.get((int(math.floor(xg / bucket_cell)), int(math.floor(zg / bucket_cell))))
            if bk:
                min_d2 = 9999.0
                for ax, az, bx, bz, hw in bk:
                    d2 = dist_point_seg_sq(xg, zg, ax, az, bx, bz)
                    if d2 < min_d2:
                        min_d2 = d2
                if min_d2 < 121.0:  # within 11m
                    vt = max(0.0, 1.0 - math.sqrt(min_d2) / 11.0) * 0.72
                    r = r * (1.0 - vt) + VERGE_RGB[0] * vt
                    g = g * (1.0 - vt) + VERGE_RGB[1] * vt
                    b = b * (1.0 - vt) + VERGE_RGB[2] * vt

            # Linear -> sRGB byte
            off = idx * 3
            for ch, val in enumerate((r, g, b)):
                v = max(0.0, min(1.0, val))
                s = 12.92 * v if v <= 0.0031308 else 1.055 * (v ** (1.0 / 2.4)) - 0.055
                tex_rgb[off + ch] = max(0, min(255, int(s * 255.0 + 0.5)))

    terrain_png = encode_png_rgb(TEX_W, TEX_H, bytes(tex_rgb))
    (OUT_BUILD / "cotter-terrain-albedo.png").write_bytes(terrain_png)
    print(f"[TEX] Built {TEX_W}x{TEX_H} GIS terrain albedo PNG ({len(terrain_png) // 1024} KB)")

    # 4. Build Terrain Mesh GLB (exact diagonal split matching DriveRegion::height)
    t_pos: list[tuple[float, float, float]] = []
    t_uv: list[tuple[float, float]] = []
    for iz in range(nz):
        zg = z0 + iz * GRID_STEP
        v = (iz + 0.5) / nz
        row = iz * nx
        for ix in range(nx):
            xg = x0 + ix * GRID_STEP
            t_pos.append((xg, float(heights[row + ix]), zg))
            t_uv.append(((ix + 0.5) / nx, v))
    t_tris: list[tuple[int, int, int]] = []
    for iz in range(nz - 1):
        for ix in range(nx - 1):
            a = iz * nx + ix
            c = a + nx
            t_tris.append((a, c, c + 1))
            t_tris.append((a, c + 1, a + 1))
    write_glb_textured(OUT_BUILD / "cotter-terrain.glb", t_pos, t_tris, t_uv, terrain_png, roughness=0.93)
    print(f"[GLB] cotter-terrain.glb: {len(t_pos)} verts, {len(t_tris)} tris")

    # 5. Build Upgraded Road Mesh GLB draped precisely onto new 10m GIS heightfield
    r_pos: list[tuple[float, float, float]] = []
    r_tris: list[tuple[int, int, int]] = []
    r_col: list[tuple[float, float, float]] = []

    def add_strip(pts: list[tuple[float, float]], half_w: float, lift: float, col: tuple[float, float, float], offset: float = 0.0):
        if len(pts) < 2:
            return
        base = len(r_pos)
        for i, p in enumerate(pts):
            a = pts[max(0, i - 1)]
            b = pts[min(len(pts) - 1, i + 1)]
            dx, dz = b[0] - a[0], b[1] - a[1]
            d = max(0.001, math.hypot(dx, dz))
            for side in (-1.0, 1.0):
                ex = p[0] - dz / d * (offset + side * half_w)
                ez = p[1] + dx / d * (offset + side * half_w)
                r_pos.append((ex, height_at(ex, ez) + lift, ez))
                r_col.append(col)
        for i in range(len(pts) - 1):
            a = base + 2 * i
            r_tris.append((a, a + 1, a + 3))
            r_tris.append((a, a + 3, a + 2))

    for road in roads:
        pts = subdivide_path([(p[0], p[1]) for p in road["points"]], 3.0)
        w = float(road["half_width_m"])
        sealed = bool(road["sealed"])
        # Gravel/ochre shoulder
        add_strip(pts, w + 0.65, 0.14, (0.28, 0.22, 0.15))
        # Wearing surface (weathered dark bitumen for Cotter Road, compacted gravel for campground/turnouts)
        add_strip(pts, w, 0.24, (0.085, 0.088, 0.084) if sealed else (0.22, 0.20, 0.165))
        if sealed:
            # Crisp white edge lines + dashed golden centreline
            add_strip(pts, 0.07, 0.30, (0.72, 0.72, 0.68), offset=w - 0.25)
            add_strip(pts, 0.07, 0.30, (0.72, 0.72, 0.68), offset=-(w - 0.25))
            for i in range(0, len(pts) - 3, 6):
                add_strip(pts[i : i + 3], 0.075, 0.31, (0.76, 0.63, 0.28))

    if len(bend_bays) >= 4:
        poly = bend_bays[:-1]
        cx = sum(p[0] for p in poly) / len(poly)
        cz = sum(p[1] for p in poly) / len(poly)
        area2 = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(bend_bays, bend_bays[1:]))
        if area2 > 0:
            poly = list(reversed(poly))
        base = len(r_pos)
        r_pos.append((cx, height_at(cx, cz) + 0.25, cz))
        r_col.append((0.23, 0.22, 0.19))
        for x, z in poly:
            r_pos.append((x, height_at(x, z) + 0.25, z))
            r_col.append((0.23, 0.22, 0.19))
        for i in range(len(poly)):
            r_tris.append((base, base + 1 + i, base + 1 + (i + 1) % len(poly)))

    write_palette_glb(OUT_BUILD / "cotter-road.glb", r_pos, r_tris, r_col, roughness=0.86)
    print(f"[GLB] cotter-road.glb: {len(r_pos)} verts, {len(r_tris)} tris")

    # 6. Build Upgraded River & Cotter Dam Water Mesh GLB (ACTmapi water polygons + OSM Cotter River)
    w_pos: list[tuple[float, float, float]] = []
    w_tris: list[tuple[int, int, int]] = []
    w_col: list[tuple[float, float, float]] = []

    # Gridded water surface cells inside official ACTmapi water polygons (Murrumbidgee River, Cotter River, Cotter Dam!)
    w_map: dict[tuple[int, int], int] = {}
    for iz in range(nz - 1):
        for ix in range(nx - 1):
            a = iz * nx + ix
            if water_grid[a] or water_grid[a + 1] or water_grid[a + nx] or water_grid[a + nx + 1]:
                # Add quad slightly above incised riverbed
                quad = []
                for dx, dz in ((0, 0), (1, 0), (1, 1), (0, 1)):
                    key = (ix + dx, iz + dz)
                    vi = w_map.get(key)
                    if vi is None:
                        xg = x0 + (ix + dx) * GRID_STEP
                        zg = z0 + (iz + dz) * GRID_STEP
                        yg = float(heights[(iz + dz) * nx + (ix + dx)]) + 0.65
                        vi = len(w_pos)
                        w_pos.append((xg, yg, zg))
                        w_col.append((0.045, 0.165, 0.195))
                        w_map[key] = vi
                    quad.append(vi)
                w_tris.append((quad[0], quad[3], quad[2]))
                w_tris.append((quad[0], quad[2], quad[1]))

    # Plus crisp OSM Cotter River ribbon
    for rpts in osm_rivers:
        pts = subdivide_path(rpts, 5.0)
        base = len(w_pos)
        for i, p in enumerate(pts):
            a = pts[max(0, i - 1)]
            b = pts[min(len(pts) - 1, i + 1)]
            dx, dz = b[0] - a[0], b[1] - a[1]
            d = max(0.001, math.hypot(dx, dz))
            for side in (-1.0, 1.0):
                ex = p[0] - dz / d * (side * 4.4)
                ez = p[1] + dx / d * (side * 4.4)
                w_pos.append((ex, height_at(ex, ez) + 0.55, ez))
                w_col.append((0.055, 0.21, 0.22))
        for i in range(len(pts) - 1):
            a = base + 2 * i
            w_tris.append((a, a + 1, a + 3))
            w_tris.append((a, a + 3, a + 2))

    write_palette_glb(OUT_BUILD / "cotter-river.glb", w_pos, w_tris, w_col, roughness=0.14, metallic=0.12)
    print(f"[GLB] cotter-river.glb: {len(w_pos)} verts, {len(w_tris)} tris")

    # 7. Package Sealed Eco-Intent Species & Poiesis Structures + GIS-Driven Placements!
    cat = json.loads((ROOT / "data" / "ewm" / "places" / "se-australia-catchment.json").read_text(encoding="utf-8"))
    species_by_slug = {s["slug"]: s for s in cat["species"]}

    # Select rich authentic Cotter Valley species (using aboveground_lod1 for trees so roots don't float!)
    SELECTED_SPECIES = [
        ("eucalyptus-melliodora", "aboveground_lod1", 18.0),
        ("eucalyptus-camaldulensis", "aboveground_lod1", 20.5),
        ("eucalyptus-dalrympleana", "aboveground_lod1", 22.0),
        ("acacia-pycnantha", "aboveground_lod1", 6.5),
        ("banksia-integrifolia", "aboveground_lod1", 8.0),
        ("dicksonia-antarctica", "aboveground_lod1", 3.5),
        ("bursaria-spinosa", "lod1", 2.8),
        ("themeda-triandra", "lod1", 0.9),
        ("poa-labillardierei", "lod1", 1.1),
        ("lomandra-longifolia", "lod1", 1.1),
        ("chrysocephalum-apiculatum", "lod1", 0.5),
        ("wahlenbergia-capillaris", "lod1", 0.5),
        ("macropus-giganteus", "lod1", 1.6),
        ("wallabia-bicolor", "lod1", 1.1),
        ("vombatus-ursinus", "lod1", 0.7),
        ("dacelo-novaeguineae", "lod1", 0.45),
        ("ornithorhynchus-anatinus", "lod1", 0.45),
    ]

    packaged_assets: dict[str, dict[str, Any]] = {}
    for slug, tier, nominal_h in SELECTED_SPECIES:
        sp = species_by_slug[slug]
        lod = sp["lods"].get(tier) or sp["lods"]["lod1"]
        src_rel = lod["local_url"].lstrip("/")  # intenteco/<slug>/dist/lods/<file>
        src_path = ECO_INTENT / src_rel.removeprefix("intenteco/")
        if not src_path.exists():
            print(f"[WARN] missing species asset: {src_path}")
            continue
        raw = src_path.read_bytes()
        digest = sha256_bytes(raw)
        dst_name = f"{slug}-{tier}-{digest[:12]}.10d"
        (OUT_ASSETS / dst_name).write_bytes(raw)
        bmin = lod.get("bounds_min", [0.0, 0.0, 0.0])
        bmax = lod.get("bounds_max", [0.0, nominal_h, 0.0])
        model_h = max(0.3, float(bmax[1]) - max(0.0, float(bmin[1])))
        packaged_assets[slug] = {
            "id": f"cotter-{slug}",
            "url": f"/production/cotter-drive/assets/{dst_name}",
            "sha256": digest,
            "bytes": len(raw),
            "model_h": model_h,
            "min_y": float(bmin[1]),
            "colour": [1, 1, 1, 1],
        }

    # Package Poiesis structures (streaming LOD .10d)
    POIESIS_STRUCTS = [
        ("commons-rig-workshop", "dist/lods/commons-rig-workshop-streaming-024400a3fc02.10d"),
        ("community-civic-hall", "dist/lods/community-civic-hall-streaming-747801cac590.10d"),
        ("community-grounds-growing-station", "dist/lods/community-grounds-growing-station-streaming-cb71eea773db.10d"),
        ("community-mesh-comms-mast", "dist/lods/community-mesh-comms-mast-streaming-9f490d3dd687.10d"),
        ("cotter-picnic-shelter", "dist/cotter-picnic-shelter.10d"),
        ("farmers-market-harvest-stall", "dist/lods/farmers-market-harvest-stall-streaming-8d1fed357e52.10d"),
        ("foldout-camp-shelter-trailer", "dist/lods/foldout-camp-shelter-trailer-streaming-360eb44a2d0e.10d"),
        ("offgrid-solar-battery-station", "dist/lods/offgrid-solar-battery-station-streaming-6059ca102494.10d"),
        ("rover-field-utility-4wd", "dist/lods/rover-field-utility-4wd-streaming-a8c0ce05abcf.10d"),
        ("timber-storage-barn", "dist/lods/timber-storage-barn-streaming-1b89cefacbc6.10d"),
        ("timber-truss-footbridge", "dist/lods/timber-truss-footbridge-streaming-d61e1f501eba.10d"),
        ("touring-campervan", "dist/lods/touring-campervan-streaming-8f6a4e846f45.10d"),
        ("windpump-water-tank-tower", "dist/lods/windpump-water-tank-tower-streaming-a2601cfb3f0c.10d"),
        ("camp-route-marker", "dist/lods/camp-route-marker-low.10d"),
    ]
    for slug, rel in POIESIS_STRUCTS:
        src_path = POIESIS / slug / rel
        if not src_path.exists():
            print(f"[WARN] missing poiesis asset: {src_path}")
            continue
        raw = src_path.read_bytes()
        digest = sha256_bytes(raw)
        dst_name = f"{slug}-{digest[:12]}.10d"
        (OUT_ASSETS / dst_name).write_bytes(raw)
        packaged_assets[slug] = {
            "id": f"cotter-{slug}",
            "url": f"/production/cotter-drive/assets/{dst_name}",
            "sha256": digest,
            "bytes": len(raw),
            "model_h": 3.0,
            "min_y": 0.0,
            "colour": [1, 1, 1, 1],
        }
    print(f"[ASSETS] Packaged {len(packaged_assets)} sealed .10d species & structures into production/cotter-drive/assets/")

    # Helper: check road & water clearance
    def dist_to_road(x: float, z: float) -> float:
        bk = road_buckets.get((int(math.floor(x / bucket_cell)), int(math.floor(z / bucket_cell))))
        if not bk:
            return 999.0
        best = 999999.0
        for ax, az, bx, bz, hw in bk:
            d2 = dist_point_seg_sq(x, z, ax, az, bx, bz)
            if d2 < best:
                best = d2
        return math.sqrt(best)

    def in_water(x: float, z: float) -> bool:
        ix = int(round((x - x0) / GRID_STEP))
        iz = int(round((z - z0) / GRID_STEP))
        if 0 <= ix < nx and 0 <= iz < nz:
            return water_grid[iz * nx + ix] != 0
        return False

    def biome_at(x: float, z: float) -> int:
        tx = max(0, min(TEX_W - 1, int((x - x0) / (x1 - x0) * TEX_W)))
        ty = max(0, min(TEX_H - 1, int((z - z0) / (z1 - z0) * TEX_H)))
        return biome_tex[ty * TEX_W + tx]

    def quat_y(yaw: float) -> list[float]:
        s = math.sin(yaw * 0.5)
        c = math.cos(yaw * 0.5)
        mag = math.hypot(s, c)
        return [0.0, s / mag, 0.0, c / mag]

    def make_placement(pid: str, x: float, z: float, scale: float, yaw: float, y_off: float = 0.0) -> dict[str, Any]:
        y = height_at(x, z) + y_off
        return {
            "id": pid,
            "translation": [round(x, 3), round(y, 3), round(z, 3)],
            "rotation": quat_y(yaw),
            "scale": [round(scale, 3), round(scale, 3), round(scale, 3)],
        }

    # --- Curated Built Landmarks (Field Studio Gateway, Community Grounds, Cotter Campground, Cotter Bend) ---
    # All positioned carefully off-road at exact GIS heights!
    struct_placements: dict[str, list[dict[str, Any]]] = {}

    def place_struct(slug: str, pid: str, x: float, z: float, yaw: float, scale: float = 1.0, y_off: float = -0.08):
        struct_placements.setdefault(slug, []).append(make_placement(pid, x, z, scale, yaw, y_off))

    # 1. Cotter Field Studio Gateway (RIGHT NEAR CAR SPAWN [1524.2, 461.8] — immediate rich visual anchor!)
    # Car faces roughly (-2.57, +3.69) -> South-West along entry track into Cotter Road!
    place_struct("commons-rig-workshop", "gateway-rig-workshop", 1508.0, 480.0, 0.55, 1.35)
    place_struct("offgrid-solar-battery-station", "gateway-solar-microgrid", 1516.5, 488.0, 0.40, 1.25)
    place_struct("community-mesh-comms-mast", "gateway-comms-mast", 1536.0, 482.0, 0.15, 1.30)
    place_struct("touring-campervan", "gateway-visitor-campervan", 1534.0, 452.0, 2.35, 1.0)
    place_struct("rover-field-utility-4wd", "gateway-steward-4wd", 1498.0, 474.0, 1.90, 1.0)
    place_struct("camp-route-marker", "gateway-route-marker", 1511.5, 468.5, 0.50, 1.25)

    # 2. Community Grounds Activity Centre (around [330, 55] along Cotter corridor!)
    place_struct("community-civic-hall", "cg-civic-hall", 342.0, 42.0, 0.35, 1.50)
    place_struct("commons-rig-workshop", "cg-rig-workshop", 318.0, 38.0, 0.90, 1.35)
    place_struct("community-grounds-growing-station", "cg-growing-station", 358.0, 58.0, -0.30, 1.30)
    place_struct("offgrid-solar-battery-station", "cg-solar-station", 310.0, 62.0, 0.15, 1.30)
    place_struct("windpump-water-tank-tower", "cg-water-tower", 365.0, 34.0, 0.0, 1.35)
    place_struct("farmers-market-harvest-stall", "cg-market-stall", 332.0, 72.0, 1.20, 1.25)
    place_struct("timber-storage-barn", "cg-storage-barn", 298.0, 45.0, 0.65, 1.30)
    place_struct("community-mesh-comms-mast", "cg-comms-mast", 352.0, 28.0, 0.0, 1.35)
    place_struct("touring-campervan", "cg-bay-campervan", 322.0, 66.0, 0.50, 1.0)
    place_struct("foldout-camp-shelter-trailer", "cg-bay-camper-1", 346.0, 70.0, 1.40, 1.05)

    # 3. Cotter Campground (around [-186, -77] & nearby camp clearing)
    place_struct("cotter-picnic-shelter", "campground-shelter-main", -176.0, -68.0, 0.45, 1.15)
    place_struct("foldout-camp-shelter-trailer", "campground-camper-1", -196.0, -84.0, 2.10, 1.05)
    place_struct("touring-campervan", "campground-campervan-1", -172.0, -90.0, 1.15, 1.0)
    place_struct("windpump-water-tank-tower", "campground-water-tower", -208.0, -64.0, 0.25, 1.25)
    place_struct("offgrid-solar-battery-station", "campground-solar", -202.0, -72.0, 0.80, 1.15)
    place_struct("timber-truss-footbridge", "cotter-river-footbridge", -238.0, -52.0, 0.85, 1.40)

    # 4. Cotter Bend Picnic Area (western valley confluence around [-690, -190])
    place_struct("cotter-picnic-shelter", "bend-picnic-shelter", -692.0, -182.0, 0.60, 1.20)
    place_struct("farmers-market-harvest-stall", "bend-info-kiosk", -676.0, -196.0, 1.50, 1.15)
    place_struct("camp-route-marker", "bend-route-marker", -706.0, -175.0, 0.20, 1.25)

    # Collect structure exclusion circles so trees never clip inside buildings!
    excl_points = []
    for plist in struct_placements.values():
        for pl in plist:
            excl_points.append((pl["translation"][0], pl["translation"][2]))
    excl_points.append((1524.229, 461.829))  # player car spawn!

    def clear_of_structures(x: float, z: float, min_d: float = 11.0) -> bool:
        md2 = min_d * min_d
        for sx, sz in excl_points:
            if (x - sx) ** 2 + (z - sz) ** 2 < md2:
                return False
        return True

    # --- GIS-Driven Ecological Placements (Trees, Shrubs, Grasses, Wildlife) ---
    rng = random.Random(20261202)
    eco_placements: dict[str, list[dict[str, Any]]] = {}

    def add_eco(slug: str, pid: str, x: float, z: float, scale: float, yaw: float, y_off: float = -0.10):
        eco_placements.setdefault(slug, []).append(make_placement(pid, x, z, scale, yaw, y_off))

    # A) Real ACTmapi LiDAR-measured Mature Trees (filtered to corridor/valley within bounds & off-road!)
    trees_gj = json.loads((GIS_DIR / "actmapi_cotter_mature_trees.geojson").read_text(encoding="utf-8"))
    tree_count = 0
    for feat in trees_gj.get("features", []):
        coords = (feat.get("geometry") or {}).get("coordinates")
        if not coords or len(coords) < 2:
            continue
        x, z = enu_from_lonlat(coords[0], coords[1])
        if not (x0 + 30 < x < x1 - 30 and z0 + 30 < z < z1 - 30):
            continue
        if in_water(x, z) or dist_to_road(x, z) < 7.5 or not clear_of_structures(x, z, 11.0):
            continue
        # Prioritize corridor & valley sightlines so we stay crisp (~500 real LiDAR trees!)
        d_road = dist_to_road(x, z)
        if d_road > 240.0 and rng.random() > 0.22:
            continue
        props = feat.get("properties") or {}
        crown_h = float(props.get("crownHeight") or 14.0)
        bid = biome_at(x, z)
        if bid == 3:
            slug = "eucalyptus-camaldulensis"
        elif bid in (2, 6):
            slug = "eucalyptus-dalrympleana" if rng.random() < 0.65 else "eucalyptus-melliodora"
        else:
            slug = "eucalyptus-melliodora" if rng.random() < 0.72 else "eucalyptus-dalrympleana"
        mh = packaged_assets[slug]["model_h"]
        sc = max(0.55, min(1.45, crown_h / mh))
        add_eco(slug, f"act-tree-{tree_count}", x, z, sc, rng.uniform(0.0, math.tau), y_off=-0.22)
        tree_count += 1
        if tree_count >= 420:
            break

    # B) Continuous Cotter Road Bushland Framing + Riparian Canopy + Understory + Grasses + Wildlife!
    corridor_pts = []
    for road in roads:
        corridor_pts.extend(subdivide_path([(p[0], p[1]) for p in road["points"]], 16.0))

    # Also sample along Cotter River for lush riparian gums, tree ferns, lomandra, and platypus
    river_pts = []
    for rpts in osm_rivers:
        river_pts.extend(subdivide_path(rpts, 18.0))

    # Rich corridor canopy + golden wattle + kangaroo grass + lomandra along the entire 4.2 km drive!
    c_idx = 0
    for i, (rx, rz) in enumerate(corridor_pts):
        for side in (-1.0, 1.0):
            # Canopy gum every ~22m on both sides (natural setback 10..48m)
            if i % 2 == 0:
                ang = rng.uniform(0.0, math.tau)
                dist = rng.uniform(10.5, 42.0)
                tx = rx + math.cos(ang) * dist
                tz = rz + math.sin(ang) * dist
                if x0 + 20 < tx < x1 - 20 and z0 + 20 < tz < z1 - 20 and not in_water(tx, tz) and dist_to_road(tx, tz) >= 8.0 and clear_of_structures(tx, tz, 11.0):
                    bid = biome_at(tx, tz)
                    slug = "eucalyptus-camaldulensis" if bid == 3 else ("eucalyptus-dalrympleana" if bid == 2 and rng.random() < 0.55 else "eucalyptus-melliodora")
                    add_eco(slug, f"corridor-gum-{c_idx}", tx, tz, rng.uniform(0.68, 1.22), rng.uniform(0.0, math.tau), y_off=-0.25)
                    c_idx += 1

            # Golden Wattle / Banksia / Sweet Bursaria understory shrub near road verge (8..22m)
            if rng.random() < 0.55:
                ang = rng.uniform(0.0, math.tau)
                dist = rng.uniform(7.8, 22.0)
                sx = rx + math.cos(ang) * dist
                sz = rz + math.sin(ang) * dist
                if x0 + 20 < sx < x1 - 20 and z0 + 20 < sz < z1 - 20 and not in_water(sx, sz) and dist_to_road(sx, sz) >= 6.8 and clear_of_structures(sx, sz, 9.0):
                    pick = rng.random()
                    if pick < 0.48:
                        add_eco("acacia-pycnantha", f"corridor-wattle-{c_idx}", sx, sz, rng.uniform(0.75, 1.20), rng.uniform(0.0, math.tau), y_off=-0.12)
                    elif pick < 0.72:
                        add_eco("banksia-integrifolia", f"corridor-banksia-{c_idx}", sx, sz, rng.uniform(0.65, 1.05), rng.uniform(0.0, math.tau), y_off=-0.12)
                    else:
                        add_eco("bursaria-spinosa", f"corridor-bursaria-{c_idx}", sx, sz, rng.uniform(0.80, 1.35), rng.uniform(0.0, math.tau), y_off=-0.06)
                    c_idx += 1

            # Roadside Native Kangaroo Grass / Poa / Lomandra / Wildflowers (5.5..16m)
            if rng.random() < 0.75:
                ang = rng.uniform(0.0, math.tau)
                dist = rng.uniform(5.8, 16.5)
                gx = rx + math.cos(ang) * dist
                gz = rz + math.sin(ang) * dist
                if x0 + 20 < gx < x1 - 20 and z0 + 20 < gz < z1 - 20 and not in_water(gx, gz) and dist_to_road(gx, gz) >= 5.2 and clear_of_structures(gx, gz, 6.0):
                    gpick = rng.random()
                    if gpick < 0.40:
                        add_eco("themeda-triandra", f"corridor-grass-{c_idx}", gx, gz, rng.uniform(0.9, 1.6), rng.uniform(0.0, math.tau), y_off=-0.04)
                    elif gpick < 0.68:
                        add_eco("lomandra-longifolia", f"corridor-lomandra-{c_idx}", gx, gz, rng.uniform(0.85, 1.45), rng.uniform(0.0, math.tau), y_off=-0.04)
                    elif gpick < 0.86:
                        add_eco("poa-labillardierei", f"corridor-poa-{c_idx}", gx, gz, rng.uniform(0.85, 1.45), rng.uniform(0.0, math.tau), y_off=-0.04)
                    else:
                        fslug = "chrysocephalum-apiculatum" if rng.random() < 0.6 else "wahlenbergia-capillaris"
                        add_eco(fslug, f"corridor-wildflower-{c_idx}", gx, gz, rng.uniform(0.9, 1.5), rng.uniform(0.0, math.tau), y_off=-0.03)
                    c_idx += 1

    # C) Lush Cotter River Riparian Zone (River Red Gums, Tree Ferns, Mat-rush, Platypus)
    for j, (rx, rz) in enumerate(river_pts):
        for side in (-1.0, 1.0):
            ang = rng.uniform(0.0, math.tau)
            bx = rx + math.cos(ang) * rng.uniform(6.5, 18.0)
            bz = rz + math.sin(ang) * rng.uniform(6.5, 18.0)
            if not (x0 + 20 < bx < x1 - 20 and z0 + 20 < bz < z1 - 20) or in_water(bx, bz) or dist_to_road(bx, bz) < 7.0:
                continue
            if j % 2 == 0:
                add_eco("eucalyptus-camaldulensis", f"river-redgum-{j}-{int(side+2)}", bx, bz, rng.uniform(0.75, 1.25), rng.uniform(0.0, math.tau), y_off=-0.25)
            else:
                add_eco("dicksonia-antarctica", f"river-fern-{j}-{int(side+2)}", bx, bz, rng.uniform(0.75, 1.20), rng.uniform(0.0, math.tau), y_off=-0.10)
            add_eco("lomandra-longifolia", f"river-lomandra-{j}-{int(side+2)}", bx + rng.uniform(-2.5, 2.5), bz + rng.uniform(-2.5, 2.5), rng.uniform(1.0, 1.6), rng.uniform(0.0, math.tau), y_off=-0.04)
        if j % 9 == 0:
            add_eco("ornithorhynchus-anatinus", f"cotter-platypus-{j}", rx, rz, 1.15, rng.uniform(0.0, math.tau), y_off=0.45)

    # D) Immediate Hero Sightline Around Spawn (Cotter Field Studio Gateway [1524, 461]!)
    # Guarantee lush Australian bushland, golden wattle, kangaroo grass & a mob of Eastern Grey Kangaroos visible on Frame 1!
    hero_spots = [
        ("eucalyptus-melliodora", 1506.0, 444.0, 1.05),
        ("eucalyptus-melliodora", 1486.0, 456.0, 1.15),
        ("eucalyptus-dalrympleana", 1542.0, 468.0, 1.08),
        ("eucalyptus-melliodora", 1492.0, 492.0, 0.98),
        ("acacia-pycnantha", 1514.0, 451.0, 1.05),
        ("acacia-pycnantha", 1500.0, 468.0, 0.95),
        ("acacia-pycnantha", 1532.0, 474.0, 1.10),
        ("themeda-triandra", 1517.0, 456.0, 1.35),
        ("themeda-triandra", 1515.0, 471.0, 1.40),
        ("lomandra-longifolia", 1511.0, 462.0, 1.25),
        ("lomandra-longifolia", 1526.0, 474.0, 1.30),
        ("macropus-giganteus", 1504.0, 456.0, 1.05),
        ("macropus-giganteus", 1499.0, 452.0, 0.92),
        ("macropus-giganteus", 1508.0, 450.0, 1.00),
        ("dacelo-novaeguineae", 1512.0, 469.0, 1.20),
    ]
    for idx, (slug, hx, hz, sc) in enumerate(hero_spots):
        yoff = -0.22 if slug.startswith("eucalyptus") else (-0.10 if slug == "acacia-pycnantha" else -0.03)
        add_eco(slug, f"gateway-hero-{idx}", hx, hz, sc, rng.uniform(0.0, math.tau), y_off=yoff)

    # E) Iconic Wildlife Mobs along Community Grounds, Cotter Campground & Cotter Bend
    wildlife_hubs = [
        (335.0, 82.0, "macropus-giganteus", 5),
        (305.0, 74.0, "wallabia-bicolor", 3),
        (-162.0, -58.0, "macropus-giganteus", 5),
        (-212.0, -82.0, "vombatus-ursinus", 4),
        (-180.0, -64.0, "dacelo-novaeguineae", 3),
        (-665.0, -168.0, "macropus-giganteus", 6),
        (-680.0, -210.0, "vombatus-ursinus", 3),
        (820.0, 175.0, "macropus-giganteus", 4),
        (1140.0, 295.0, "wallabia-bicolor", 3),
    ]
    w_i = 0
    for wx, wz, wslug, count in wildlife_hubs:
        for k in range(count):
            px = wx + rng.uniform(-16.0, 16.0)
            pz = wz + rng.uniform(-16.0, 16.0)
            if not in_water(px, pz) and dist_to_road(px, pz) >= 7.0:
                add_eco(wslug, f"wildlife-{w_i}", px, pz, rng.uniform(0.88, 1.15), rng.uniform(0.0, math.tau), y_off=-0.02)
                w_i += 1

    # Summarize counts
    total_eco = sum(len(v) for v in eco_placements.values())
    total_struct = sum(len(v) for v in struct_placements.values())
    print(f"[PLACEMENTS] Ecological: {total_eco} across {len(eco_placements)} species | Structures: {total_struct} across {len(struct_placements)} types")

    summary = {
        "heightfield": {
            "origin": [x0, z0],
            "spacing": GRID_STEP,
            "size": [nx, nz],
            "file": f32_name,
            "sha256": f32_sha,
            "bytes": len(f32_bytes),
        },
        "packaged_assets": packaged_assets,
        "eco_placements": eco_placements,
        "struct_placements": struct_placements,
    }
    (OUT_BUILD / "cotter-gis-manifest.json").write_text(
        json.dumps(summary, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"[DONE] Wrote {OUT_BUILD / 'cotter-gis-manifest.json'}")


if __name__ == "__main__":
    main()
