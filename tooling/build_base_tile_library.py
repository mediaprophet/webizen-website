#!/usr/bin/env python3
"""Build a reusable 16-tile Modular Geomorphic & Civic Base-Tile Library (24 m x 24 m).

Each base-tile represents a distinct landform, hydrological edge, cliff, rock outcrop,
undulating slope, pavement hardstand, or serviced camp bay. Tiles use pure GLTF COLOR_0
linear vertex colours (self-contained, zero external texture dependencies) and tapered
blend skirts so hardware-instanced grid cells sit flush on real GIS topography.

Outputs GLBs into production/base-tiles/src-glb/ ready for synth_convert_3d -> Holographic 10D v2.
Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import json
import math
import pathlib
import random
import struct
from typing import Any, Callable

ROOT = pathlib.Path(__file__).resolve().parents[0]
OUT_GLB = ROOT / "production" / "base-tiles" / "src-glb"
CELL_M = 24.0


def hash2(ix: int, iz: int, seed: int = 0) -> float:
    h = (ix * 374761393 + iz * 668265263 + seed * 1442695041) ^ 0x5BF03635
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((h ^ (h >> 16)) & 0xFFFF) / 65535.0


def vnoise(x: float, z: float, scale: float, seed: int = 0) -> float:
    fx, fz = x * scale, z * scale
    ix, iz = math.floor(fx), math.floor(fz)
    tx, tz = fx - ix, fz - iz
    ux = tx * tx * (3.0 - 2.0 * tx)
    uz = tz * tz * (3.0 - 2.0 * tz)
    a = hash2(ix, iz, seed)
    b = hash2(ix + 1, iz, seed)
    c = hash2(ix, iz + 1, seed)
    d = hash2(ix + 1, iz + 1, seed)
    return (a * (1.0 - ux) + b * ux) * (1.0 - uz) + (c * (1.0 - ux) + d * ux) * uz


class MeshBuilder:
    def __init__(self) -> None:
        self.pos: list[tuple[float, float, float]] = []
        self.col: list[tuple[float, float, float, float]] = []
        self.tris: list[tuple[int, int, int]] = []

    def add_grid(
        self,
        span: float,
        n: int,
        eval_fn: Callable[[float, float, float], tuple[float, tuple[float, float, float]]],
    ) -> None:
        """Add an (n+1)x(n+1) sculpted patch centered at (0, 0) with edge blend factor `edge` in [0,1]."""
        base = len(self.pos)
        half = span * 0.5
        for iz in range(n + 1):
            vz = iz / n
            z = -half + vz * span
            ez = min(vz, 1.0 - vz) * 2.0
            for ix in range(n + 1):
                vx = ix / n
                x = -half + vx * span
                ex = min(vx, 1.0 - vx) * 2.0
                edge = min(ex, ez)  # 0 at perimeter, 1 at center
                edge_smooth = edge * edge * (3.0 - 2.0 * edge)
                y, rgb = eval_fn(x, z, edge_smooth)
                # Taper perimeter slightly downward (-0.18m) so tiles seat seamlessly into terrain
                y_final = y * edge_smooth - 0.18 * (1.0 - edge_smooth)
                self.pos.append((x, y_final, z))
                self.col.append((rgb[0], rgb[1], rgb[2], 1.0))
        stride = n + 1
        for iz in range(n):
            for ix in range(n):
                a = base + iz * stride + ix
                c = a + stride
                self.tris.append((a, c, c + 1))
                self.tris.append((a, c + 1, a + 1))

    def add_boulder(
        self,
        cx: float,
        cy: float,
        cz: float,
        rx: float,
        ry: float,
        rz: float,
        rgb: tuple[float, float, float],
        seed: int,
        rings: int = 4,
        segs: int = 7,
    ) -> None:
        """Add a sculpted faceted granite boulder/rock outcrop."""
        base = len(self.pos)
        # Top pole
        self.pos.append((cx, cy + ry * (0.85 + 0.3 * hash2(1, 2, seed)), cz))
        self.col.append((min(1.0, rgb[0] * 1.12), min(1.0, rgb[1] * 1.12), min(1.0, rgb[2] * 1.10), 1.0))
        for r in range(1, rings):
            phi = math.pi * r / rings
            sp, cp = math.sin(phi), math.cos(phi)
            for s in range(segs):
                th = math.tau * s / segs
                jitter = 0.72 + 0.48 * hash2(r * 13 + s, s * 7 + r, seed)
                px = cx + math.cos(th) * sp * rx * jitter
                py = cy + cp * ry * jitter
                pz = cz + math.sin(th) * sp * rz * jitter
                shade = 0.78 + 0.30 * max(0.0, cp) + 0.12 * (jitter - 0.9)
                self.pos.append((px, py, pz))
                self.col.append((
                    max(0.02, min(1.0, rgb[0] * shade)),
                    max(0.02, min(1.0, rgb[1] * shade)),
                    max(0.02, min(1.0, rgb[2] * shade)),
                    1.0,
                ))
        bot = len(self.pos)
        self.pos.append((cx, cy - ry * 0.5, cz))
        self.col.append((rgb[0] * 0.65, rgb[1] * 0.65, rgb[2] * 0.65, 1.0))

        # Top cap
        for s in range(segs):
            self.tris.append((base, base + 1 + (s + 1) % segs, base + 1 + s))
        # Middle rings
        for r in range(rings - 2):
            r0 = base + 1 + r * segs
            r1 = r0 + segs
            for s in range(segs):
                sn = (s + 1) % segs
                self.tris.append((r0 + s, r0 + sn, r1 + sn))
                self.tris.append((r0 + s, r1 + sn, r1 + s))
        # Bottom cap
        last = base + 1 + (rings - 2) * segs
        for s in range(segs):
            self.tris.append((bot, last + s, last + (s + 1) % segs))

    def add_box(
        self,
        cx: float,
        cy: float,
        cz: float,
        sx: float,
        sy: float,
        sz: float,
        rgb: tuple[float, float, float],
    ) -> None:
        hx, hy, hz = sx * 0.5, sy * 0.5, sz * 0.5
        corners = [
            (cx - hx, cy - hy, cz - hz),
            (cx + hx, cy - hy, cz - hz),
            (cx + hx, cy + hy, cz - hz),
            (cx - hx, cy + hy, cz - hz),
            (cx - hx, cy - hy, cz + hz),
            (cx + hx, cy - hy, cz + hz),
            (cx + hx, cy + hy, cz + hz),
            (cx - hx, cy + hy, cz + hz),
        ]
        faces = [
            (4, 5, 6, 7, 1.00),
            (1, 0, 3, 2, 0.85),
            (0, 4, 7, 3, 0.90),
            (5, 1, 2, 6, 0.95),
            (3, 7, 6, 2, 1.12),
            (0, 1, 5, 4, 0.70),
        ]
        for a, b, c, d, sh in faces:
            base = len(self.pos)
            col = (min(1.0, rgb[0] * sh), min(1.0, rgb[1] * sh), min(1.0, rgb[2] * sh), 1.0)
            for idx in (a, b, c, d):
                self.pos.append(corners[idx])
                self.col.append(col)
            self.tris.append((base, base + 1, base + 2))
            self.tris.append((base, base + 2, base + 3))

    def write_glb(self, path: pathlib.Path, roughness: float = 0.90, metallic: float = 0.0) -> tuple[int, int]:
        n = len(self.pos)
        nx = [0.0] * n
        ny = [0.0] * n
        nz = [0.0] * n
        for a, b, c in self.tris:
            ax, ay, az = self.pos[a]
            bx, by, bz = self.pos[b]
            cx, cy, cz = self.pos[c]
            ux, uy, uz = bx - ax, by - ay, bz - az
            vx, vy, vz = cx - ax, cy - ay, cz - az
            fx = uy * vz - uz * vy
            fy = uz * vx - ux * vz
            fz = ux * vy - uy * vx
            for k in (a, b, c):
                nx[k] += fx; ny[k] += fy; nz[k] += fz

        pos_buf = bytearray(n * 12)
        norm_buf = bytearray(n * 12)
        col_buf = bytearray(n * 16)
        min_p = [1e9, 1e9, 1e9]
        max_p = [-1e9, -1e9, -1e9]
        for i in range(n):
            px, py, pz = self.pos[i]
            if px < min_p[0]: min_p[0] = px
            if py < min_p[1]: min_p[1] = py
            if pz < min_p[2]: min_p[2] = pz
            if px > max_p[0]: max_p[0] = px
            if py > max_p[1]: max_p[1] = py
            if pz > max_p[2]: max_p[2] = pz
            struct.pack_into("<3f", pos_buf, i * 12, px, py, pz)
            m = math.sqrt(nx[i] ** 2 + ny[i] ** 2 + nz[i] ** 2)
            if m < 1e-8:
                struct.pack_into("<3f", norm_buf, i * 12, 0.0, 1.0, 0.0)
            else:
                struct.pack_into("<3f", norm_buf, i * 12, nx[i] / m, ny[i] / m, nz[i] / m)
            r, g, b, a = self.col[i]
            struct.pack_into("<4f", col_buf, i * 16, r, g, b, a)

        idx_buf = bytearray(len(self.tris) * 12)
        for i, (a, b, c) in enumerate(self.tris):
            struct.pack_into("<3I", idx_buf, i * 12, a, b, c)

        binary = bytearray()
        views = []
        accessors = []

        def add(raw: bytes, comp: int, count: int, kind: str, target: int, bounds: bool = False) -> int:
            off = len(binary)
            binary.extend(raw)
            while len(binary) % 4:
                binary.append(0)
            views.append({"buffer": 0, "byteOffset": off, "byteLength": len(raw), "target": target})
            acc: dict[str, Any] = {"bufferView": len(views) - 1, "componentType": comp, "count": count, "type": kind}
            if bounds:
                acc["min"] = min_p
                acc["max"] = max_p
            accessors.append(acc)
            return len(accessors) - 1

        p_acc = add(bytes(pos_buf), 5126, n, "VEC3", 34962, True)
        n_acc = add(bytes(norm_buf), 5126, n, "VEC3", 34962, False)
        c_acc = add(bytes(col_buf), 5126, n, "VEC4", 34962, False)
        i_acc = add(bytes(idx_buf), 5125, len(self.tris) * 3, "SCALAR", 34963, False)

        gltf = {
            "asset": {"version": "2.0", "generator": "Webizen Base-Tile Library Generator"},
            "buffers": [{"byteLength": len(binary)}],
            "bufferViews": views,
            "accessors": accessors,
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [{"mesh": 0}],
            "materials": [{
                "pbrMetallicRoughness": {
                    "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                    "metallicFactor": metallic,
                    "roughnessFactor": roughness,
                }
            }],
            "meshes": [{
                "primitives": [{
                    "attributes": {"POSITION": p_acc, "NORMAL": n_acc, "COLOR_0": c_acc},
                    "indices": i_acc,
                    "material": 0,
                }]
            }],
        }
        hdr = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
        while len(hdr) % 4:
            hdr += b" "
        path.write_bytes(
            struct.pack("<4sII", b"glTF", 2, 28 + len(hdr) + len(binary))
            + struct.pack("<I4s", len(hdr), b"JSON")
            + hdr
            + struct.pack("<I4s", len(binary), b"BIN\0")
            + binary
        )
        return n, len(self.tris)


def build_all_tiles() -> list[dict[str, Any]]:
    OUT_GLB.mkdir(parents=True, exist_ok=True)
    specs: list[dict[str, Any]] = []

    def emit(
        tile_id: str,
        category: str,
        label: str,
        slope_range: list[float],
        surface: str,
        align_to_slope: bool,
        mb: MeshBuilder,
        roughness: float = 0.91,
        metallic: float = 0.0,
    ) -> None:
        p = OUT_GLB / f"{tile_id}.glb"
        verts, tris = mb.write_glb(p, roughness=roughness, metallic=metallic)
        specs.append({
            "id": tile_id,
            "category": category,
            "label": label,
            "glb": str(p),
            "vertices": verts,
            "triangles": tris,
            "slope_range_deg": slope_range,
            "surface": surface,
            "align_to_slope": align_to_slope,
            "allows_social_override": category in ("flat", "hill", "pavement", "camp-bay"),
        })
        print(f"  [TILE] {tile_id:26s} | {category:12s} | verts={verts:4d} tris={tris:4d}")

    # 1. Flat Box-Gum Woodland Floor
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 8, lambda x, z, e: (
        0.16 * (vnoise(x, z, 0.22, 1) - 0.45) + 0.08 * vnoise(x, z, 0.55, 2),
        (0.19 + 0.06 * vnoise(x, z, 0.35, 3), 0.195 + 0.05 * vnoise(x, z, 0.25, 4), 0.105 + 0.03 * vnoise(x, z, 0.4, 5)),
    ))
    mb.add_boulder(-4.2, 0.08, 3.1, 0.85, 0.38, 0.65, (0.28, 0.26, 0.23), 11, 3, 6)
    mb.add_boulder(5.1, 0.06, -4.4, 0.65, 0.28, 0.55, (0.26, 0.24, 0.21), 12, 3, 6)
    emit("base-flat-boxgum", "flat", "Tablelands Box-Gum Woodland Pad", [0, 8], "grass", True, mb)

    # 2. Flat Golden Kangaroo Grassland
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 8, lambda x, z, e: (
        0.20 * (vnoise(x, z, 0.18, 21) - 0.5) + 0.06 * vnoise(x, z, 0.60, 22),
        (0.28 + 0.07 * vnoise(x, z, 0.3, 23), 0.235 + 0.05 * vnoise(x, z, 0.28, 24), 0.105 + 0.03 * vnoise(x, z, 0.35, 25)),
    ))
    emit("base-flat-grassland", "flat", "Canberra Golden Kangaroo Grass Clearing", [0, 10], "grass", True, mb)

    # 3. Gentle Woodland Hillside
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 10, lambda x, z, e: (
        0.38 * (vnoise(x, z, 0.16, 31) - 0.42) + 0.15 * math.sin(x * 0.24) * math.cos(z * 0.19),
        (0.175 + 0.07 * vnoise(x, z, 0.28, 32), 0.175 + 0.05 * vnoise(x, z, 0.32, 33), 0.098 + 0.03 * vnoise(x, z, 0.3, 34)),
    ))
    mb.add_boulder(3.8, 0.18, 2.2, 1.2, 0.55, 0.95, (0.27, 0.25, 0.22), 35, 3, 6)
    mb.add_boulder(-5.4, 0.12, -3.5, 0.9, 0.42, 0.8, (0.29, 0.26, 0.22), 36, 3, 6)
    emit("base-hill-gentle", "hill", "Rolling Box-Gum & Granite Hillside", [6, 17], "grass", True, mb)

    # 4. Undulating / Angulating Compound Slope
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 10, lambda x, z, e: (
        0.65 * math.sin(x * 0.28 + z * 0.14) * math.cos(z * 0.22 - x * 0.12) + 0.35 * (vnoise(x, z, 0.25, 41) - 0.45),
        (0.21 + 0.07 * vnoise(x, z, 0.35, 42), 0.185 + 0.05 * vnoise(x, z, 0.30, 43), 0.115 + 0.04 * vnoise(x, z, 0.4, 44)),
    ))
    for k, (bx, bz, sc) in enumerate([(-4.5, 4.2, 1.1), (4.8, -2.5, 1.3), (-1.2, -5.0, 0.9)]):
        mb.add_boulder(bx, 0.25, bz, sc, sc * 0.5, sc * 0.85, (0.29, 0.27, 0.24), 45 + k, 3, 6)
    emit("base-hill-undulating", "undulating", "Undulating Tablelands Spur & Hummocks", [10, 26], "grass", True, mb)

    # 5. Convex Hilltop / Ridge Crest (Mt Stromlo / Cotter Ridge)
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 10, lambda x, z, e: (
        1.15 * max(0.0, 1.0 - (x * x + z * z) / 140.0) + 0.28 * (vnoise(x, z, 0.32, 51) - 0.4),
        (0.24 + 0.06 * max(0.0, 1.0 - (x * x + z * z) / 90.0), 0.22 + 0.04 * vnoise(x, z, 0.3, 52), 0.175 + 0.04 * max(0.0, 1.0 - (x * x + z * z) / 90.0)),
    ))
    mb.add_boulder(0.6, 0.95, -0.4, 2.2, 0.95, 1.6, (0.31, 0.29, 0.26), 55, 4, 7)
    mb.add_boulder(-2.4, 0.72, 1.8, 1.5, 0.70, 1.2, (0.28, 0.26, 0.23), 56, 3, 6)
    emit("base-ridge-crest", "ridge", "Granite-Spined Hilltop Ridge Crest", [8, 28], "rock", True, mb)

    # 6. Concave Gully / Drainage Swale
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 10, lambda x, z, e: (
        -0.75 * math.exp(-(x * x) / 36.0) + 0.18 * (vnoise(x, z, 0.28, 61) - 0.5),
        (0.13 + 0.06 * min(1.0, abs(x) / 9.0), 0.155 + 0.04 * vnoise(x, z, 0.3, 62), 0.095 + 0.03 * min(1.0, abs(x) / 9.0)),
    ))
    for k, (bx, bz) in enumerate([(-1.2, -4.0), (1.0, 0.5), (-0.8, 5.2), (1.8, -2.0)]):
        mb.add_boulder(bx, -0.45, bz, 0.75, 0.38, 0.65, (0.24, 0.23, 0.21), 65 + k, 3, 6)
    emit("base-valley-swale", "swale", "Concave Bush Gully & Creek Drainage Swale", [2, 22], "creek_bank", True, mb)

    # 7. Steep Cotter Granite Cliff Face (> 25 deg!)
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 10, lambda x, z, e: (
        1.4 * math.sin(z * 0.22) * 0.4 + 0.75 * (vnoise(x, z, 0.30, 71) - 0.35),
        (0.28 + 0.07 * vnoise(x, z, 0.42, 72), 0.26 + 0.06 * vnoise(x, z, 0.38, 73), 0.23 + 0.05 * vnoise(x, z, 0.45, 74)),
    ))
    # Layered stepped volcanic/granite cliff ledges & crags!
    for k, (bx, by, bz, rx, ry, rz) in enumerate([
        (-4.5, 0.8, -2.0, 3.6, 1.9, 2.4),
        (1.8, 1.1, -0.5, 4.2, 2.3, 2.6),
        (6.2, 0.6, 2.4, 3.0, 1.6, 2.2),
        (-1.5, 0.4, 4.5, 3.2, 1.4, 2.0),
        (-6.0, 0.5, 3.0, 2.5, 1.3, 1.9),
    ]):
        mb.add_boulder(bx, by, bz, rx, ry, rz, (0.31, 0.29, 0.26), 75 + k, 4, 7)
    emit("base-cliff-granite", "cliff", "Cotter Gorge Layered Granite Cliff Face", [24, 65], "rock", True, mb, roughness=0.95)

    # 8. Cliff Talus / Scree Slope
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 8, lambda x, z, e: (
        0.45 * (vnoise(x, z, 0.26, 81) - 0.4),
        (0.25 + 0.05 * vnoise(x, z, 0.35, 82), 0.23 + 0.04 * vnoise(x, z, 0.35, 83), 0.18 + 0.04 * vnoise(x, z, 0.35, 84)),
    ))
    rng = random.Random(88)
    for k in range(11):
        bx = rng.uniform(-7.5, 7.5)
        bz = rng.uniform(-7.5, 7.5)
        sc = rng.uniform(0.65, 1.65)
        mb.add_boulder(bx, 0.25 * sc, bz, sc, sc * 0.55, sc * 0.85, (0.29, 0.27, 0.24), 90 + k, 3, 6)
    emit("base-cliff-talus", "cliff", "Granite Scree & Talus Apron", [18, 35], "rock", True, mb)

    # 9. Water Crest / Riverbank Shingle & Mossy Bank Lip
    mb = MeshBuilder()
    def bank_fn(x: float, z: float, e: float):
        # z < 0 = raised riverbank; z > 0 = sandy shingle bar sloping into Cotter River water
        t = max(0.0, min(1.0, (z + 4.0) / 8.0))
        y = (1.0 - t) * 0.72 - t * 0.25 + 0.16 * (vnoise(x, z, 0.35, 101) - 0.5)
        if t < 0.42:
            rgb = (0.14, 0.185, 0.10)   # mossy riparian bank
        elif t < 0.78:
            rgb = (0.33, 0.285, 0.205)  # golden-buff Cotter river sand & shingle bar
        else:
            rgb = (0.06, 0.19, 0.21)    # shallow clear river edge
        return y, rgb
    mb.add_grid(CELL_M, 10, bank_fn)
    for k, (bx, bz, sc) in enumerate([(-5.5, 1.8, 1.1), (-1.0, 2.6, 0.9), (3.6, 1.2, 1.25), (6.4, 3.0, 0.85)]):
        mb.add_boulder(bx, 0.15, bz, sc, sc * 0.45, sc * 0.8, (0.30, 0.28, 0.24), 105 + k, 3, 6)
    emit("base-water-crest-bank", "water-crest", "Cotter Riverbank Crest & Shingle Bar", [0, 22], "creek_bank", False, mb)

    # 10. Shallow Cotter River Rapids & Granite Riffle Boulders
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 8, lambda x, z, e: (
        0.08 * math.sin(x * 0.55 + z * 0.35),
        (0.065 + 0.04 * max(0.0, math.sin(x * 0.55)), 0.21 + 0.05 * max(0.0, math.cos(z * 0.45)), 0.23 + 0.04 * vnoise(x, z, 0.5, 111)),
    ))
    for k, (bx, bz, sc) in enumerate([(-4.0, -2.2, 1.4), (0.8, 1.5, 1.7), (4.5, -3.0, 1.2), (-2.2, 4.0, 1.1), (3.2, 4.5, 1.3)]):
        mb.add_boulder(bx, 0.32, bz, sc, sc * 0.58, sc * 0.85, (0.28, 0.27, 0.25), 115 + k, 4, 7)
    emit("base-water-rapids", "water-crest", "Cotter River Boulder Rapids & Riffles", [0, 12], "water", False, mb, roughness=0.22, metallic=0.08)

    # 11. Open Calm River / Cotter Dam Water Surface
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 6, lambda x, z, e: (
        0.04 * math.sin(x * 0.3 + z * 0.25),
        (0.045, 0.165, 0.205),
    ))
    emit("base-water-open", "water", "Open River & Cotter Dam Water Surface", [0, 8], "water", False, mb, roughness=0.12, metallic=0.14)

    # 12. Civic Pavement Hardstand & Kerb Apron (Community Grounds / Cotter Bend)
    mb = MeshBuilder()
    def pave_fn(x: float, z: float, e: float):
        inside = abs(x) < 9.5 and abs(z) < 9.5
        if inside:
            return 0.16, (0.145 + 0.02 * vnoise(x, z, 0.6, 121), 0.148 + 0.02 * vnoise(x, z, 0.6, 122), 0.142)
        return 0.05, (0.24, 0.20, 0.14)
    mb.add_grid(CELL_M, 10, pave_fn)
    # Crisp concrete kerbs + parking bay lines
    mb.add_box(0.0, 0.22, -9.4, 18.8, 0.18, 0.35, (0.58, 0.56, 0.52))
    mb.add_box(0.0, 0.22, 9.4, 18.8, 0.18, 0.35, (0.58, 0.56, 0.52))
    for lx in (-5.0, 0.0, 5.0):
        mb.add_box(lx, 0.19, 0.0, 0.14, 0.04, 11.0, (0.76, 0.74, 0.66))
    emit("base-pavement-apron", "pavement", "Civic Sealed Pavement & Kerb Apron", [0, 10], "bitumen", False, mb, roughness=0.84)

    # 13. Serviced Community Ground Camp Bay Pad ($15/night Bay!)
    mb = MeshBuilder()
    def bay_fn(x: float, z: float, e: float):
        in_pad = abs(x) < 7.5 and abs(z) < 9.0
        if in_pad:
            n = vnoise(x, z, 0.55, 131)
            return 0.14, (0.27 + 0.04 * n, 0.23 + 0.03 * n, 0.175 + 0.02 * n)  # compacted crushed-granite camp pad
        return 0.04, (0.18, 0.20, 0.11)  # grass apron
    mb.add_grid(CELL_M, 10, bay_fn)
    # Timber sleeper edging + solar/power utility bollard + water tap post!
    mb.add_box(-7.5, 0.20, 0.0, 0.28, 0.22, 17.5, (0.26, 0.17, 0.09))
    mb.add_box(7.5, 0.20, 0.0, 0.28, 0.22, 17.5, (0.26, 0.17, 0.09))
    mb.add_box(-6.6, 0.65, -7.8, 0.32, 1.10, 0.26, (0.16, 0.30, 0.24))  # green power bollard
    mb.add_box(-6.6, 1.05, -7.65, 0.20, 0.18, 0.06, (0.85, 0.72, 0.28)) # warm LED indicator
    mb.add_box(6.5, 0.50, -7.8, 0.14, 0.80, 0.14, (0.55, 0.58, 0.60))   # galvanized water standpipe
    emit("base-camp-bay-pad", "camp-bay", "Serviced Powered Camp Bay Pad", [0, 10], "gravel", False, mb, roughness=0.88)

    # 14. Graded Canberra Red-Ochre Road Verge & Drainage Table-Drain
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 8, lambda x, z, e: (
        -0.25 * math.exp(-((z - 3.5) ** 2) / 6.0) + 0.14 * (vnoise(x, z, 0.35, 141) - 0.4),
        (0.28 + 0.05 * vnoise(x, z, 0.4, 142), 0.205 + 0.04 * vnoise(x, z, 0.4, 143), 0.125 + 0.03 * vnoise(x, z, 0.4, 144)),
    ))
    # Classic Australian white roadside guideposts with red/white reflectors!
    for gx in (-6.5, 6.5):
        mb.add_box(gx, 0.55, -2.5, 0.11, 1.05, 0.06, (0.86, 0.86, 0.84))
        mb.add_box(gx, 0.92, -2.46, 0.09, 0.12, 0.03, (0.82, 0.18, 0.12))
    emit("base-road-shoulder-earth", "road-verge", "Australian Rural Road Verge & Guideposts", [0, 20], "gravel", True, mb)

    # 15. Iconic Weathered Canberra Granite Tor / Outcrop Cluster
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 8, lambda x, z, e: (
        0.30 * max(0.0, 1.0 - (x * x + z * z) / 110.0) + 0.14 * (vnoise(x, z, 0.3, 151) - 0.5),
        (0.20, 0.195, 0.125),
    ))
    mb.add_boulder(0.0, 1.15, 0.0, 3.2, 1.85, 2.5, (0.33, 0.31, 0.27), 155, 4, 7)
    mb.add_boulder(-3.2, 0.65, 1.8, 2.0, 1.15, 1.7, (0.29, 0.28, 0.24), 156, 4, 7)
    mb.add_boulder(2.8, 0.55, -2.1, 1.8, 0.95, 1.5, (0.31, 0.29, 0.25), 157, 3, 6)
    mb.add_boulder(1.4, 0.35, 3.0, 1.1, 0.55, 0.95, (0.27, 0.26, 0.22), 158, 3, 6)
    emit("base-granite-outcrop", "rock-outcrop", "Weathered Canberra Granite Tor Outcrop", [4, 30], "rock", True, mb)

    # 16. Wet Alluvial Riparian Terrace & Eroded Bank
    mb = MeshBuilder()
    mb.add_grid(CELL_M, 10, lambda x, z, e: (
        0.35 * (vnoise(x, z, 0.25, 161) - 0.45) + 0.22 * math.tanh(-z * 0.28),
        (0.145 + 0.06 * max(0.0, math.tanh(z * 0.3)), 0.175 + 0.04 * vnoise(x, z, 0.3, 162), 0.105 + 0.05 * max(0.0, math.tanh(z * 0.3))),
    ))
    for k, (bx, bz, sc) in enumerate([(-4.0, 2.5, 0.95), (2.2, 3.2, 1.1), (-0.8, 1.0, 0.75)]):
        mb.add_boulder(bx, 0.12, bz, sc, sc * 0.42, sc * 0.75, (0.26, 0.25, 0.22), 165 + k, 3, 6)
    emit("base-riparian-reeds-bank", "water-crest", "Alluvial Riparian Terrace & River Pebbles", [0, 18], "creek_bank", False, mb)

    (OUT_GLB / "base-tile-specs.json").write_text(json.dumps(specs, indent=2) + "\n", encoding="utf-8")
    print(f"[DONE] Built {len(specs)} modular base-tile GLBs in {OUT_GLB}")
    return specs


if __name__ == "__main__":
    build_all_tiles()
