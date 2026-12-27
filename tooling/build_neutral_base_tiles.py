#!/usr/bin/env python3
"""Generate the 38 canonical neutral-grey 30 cm (0.30 m) base-tile .obj meshes
for sealing into Holographic 10D v2 (.10d) via Synth (synth_convert_3d).

Coordinate Frame: Webizen Local ENU (+X East, +Y Up, +Z South / -Z North).
Footprint: strictly [-0.15, +0.15] m in X and Z (0.30 m atomic lattice cell).
Geometry Invariant: strictly neutral grey (albedo/soil/water/rock optical
appearance is draped dynamically via the .emf spectral layer).

Mesh density follows the 2x2 pixel-quad overshading budget:
  - Planar/undulating tiles use lean 2x2 quads (8 tris) to prevent seam overshading.
  - Directional bevels, kerbs, river cut-banks, beach swash, coastal cliffs,
    excavation cuts, and biogenic apertures use compact 4x4 quads (32 tris)
    with exact C0 corner-pinned perimeters.

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import math
import pathlib
from typing import Callable

ROOT = pathlib.Path(__file__).resolve().parents[0]
OUT_SRC = ROOT / "production" / "base-tiles" / "neutral" / "src"
HALF = 0.15  # 0.30 m atomic tile


def make_grid_mesh(
    n: int,
    height_fn: Callable[[float, float], float],
) -> tuple[list[tuple[float, float, float]], list[tuple[float, float]], list[tuple[int, int, int]]]:
    """Generate an n x n quad grid over u, v in [-1, 1] -> x, z in [-0.15, +0.15]."""
    verts: list[tuple[float, float, float]] = []
    uvs: list[tuple[float, float]] = []
    for iz in range(n + 1):
        v = -1.0 + 2.0 * (iz / n)  # -1 = North (-Z), +1 = South (+Z)
        z = v * HALF
        for ix in range(n + 1):
            u = -1.0 + 2.0 * (ix / n)  # -1 = West (-X), +1 = East (+X)
            x = u * HALF
            y = height_fn(u, v)
            verts.append((x, y, z))
            uvs.append((ix / n, iz / n))
    tris: list[tuple[int, int, int]] = []
    stride = n + 1
    for iz in range(n):
        for ix in range(n):
            i0 = iz * stride + ix
            i1 = i0 + 1
            i2 = i0 + stride
            i3 = i2 + 1
            # CCW winding looking from +Y down
            tris.append((i0, i2, i1))
            tris.append((i1, i2, i3))
    return verts, uvs, tris


def compute_normals(
    verts: list[tuple[float, float, float]],
    tris: list[tuple[int, int, int]],
) -> list[tuple[float, float, float]]:
    acc = [[0.0, 0.0, 0.0] for _ in verts]
    for a, b, c in tris:
        ax, ay, az = verts[a]
        bx, by, bz = verts[b]
        cx, cy, cz = verts[c]
        ux, uy, uz = bx - ax, by - ay, bz - az
        vx, vy, vz = cx - ax, cy - ay, cz - az
        nx = uy * vz - uz * vy
        ny = uz * vx - ux * vz
        nz = ux * vy - uy * vx
        for idx in (a, b, c):
            acc[idx][0] += nx
            acc[idx][1] += ny
            acc[idx][2] += nz
    out: list[tuple[float, float, float]] = []
    for nx, ny, nz in acc:
        ln = math.sqrt(nx * nx + ny * ny + nz * nz)
        if ln > 1e-9:
            out.append((nx / ln, ny / ln, nz / ln))
        else:
            out.append((0.0, 1.0, 0.0))
    return out


def write_obj(path: pathlib.Path, name: str, n: int, height_fn: Callable[[float, float], float]) -> int:
    verts, uvs, tris = make_grid_mesh(n, height_fn)
    norms = compute_normals(verts, tris)
    lines = [
        f"# Webizen Neutral Grey 30 cm Base-Tile Archetype: {name}",
        "# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
        f"o {name}",
    ]
    for x, y, z in verts:
        lines.append(f"v {x:.6f} {y:.6f} {z:.6f}")
    for u, v in uvs:
        lines.append(f"vt {u:.6f} {v:.6f}")
    for nx, ny, nz in norms:
        lines.append(f"vn {nx:.6f} {ny:.6f} {nz:.6f}")
    for a, b, c in tris:
        lines.append(f"f {a+1}/{a+1}/{a+1} {b+1}/{b+1}/{b+1} {c+1}/{c+1}/{c+1}")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return len(tris)


def edge_fade(u: float, v: float) -> float:
    """Zero on perimeter (|u|=1 or |v|=1) for exact C0 corner/edge pinning."""
    return max(0.0, (1.0 - u * u) * (1.0 - v * v))


# Exact 38 canonical archetypes matching base-tile-morphology.n3 (gpu_id 0..37)
ARCHETYPES: list[tuple[int, str, int, Callable[[float, float], float]]] = [
    # A. Planar, Sloped & Undulating Landforms (0..6) — lean 2x2 quads
    (0,  "flat-level",            2, lambda u, v: 0.0),
    (1,  "slope-gentle",          2, lambda u, v: -0.025 * v),
    (2,  "slope-moderate",        2, lambda u, v: -0.060 * v),
    (3,  "undulating-angulating", 2, lambda u, v: 0.018 * math.sin(u * math.pi * 0.5) * math.cos(v * math.pi * 0.5) + 0.012 * edge_fade(u, v)),
    (4,  "hill-ridge-crest",      2, lambda u, v: 0.028 * (1.0 - v * v)),
    (5,  "valley-swale",          2, lambda u, v: -0.028 * (1.0 - u * u)),
    (6,  "terrace-bench",         4, lambda u, v: 0.032 * math.tanh(-2.6 * v)),

    # B. Cliffs, Escarpments & Rock Forms (7..11)
    (7,  "cliff-face-ledge",      4, lambda u, v: 0.12 * (-v) + 0.016 * math.sin(v * math.pi * 2.0) * (1.0 - u * u)),
    (8,  "cliff-corner-outer",    4, lambda u, v: 0.11 * max(-u, -v) + 0.014 * edge_fade(u, v)),
    (9,  "cliff-corner-inner",    4, lambda u, v: 0.11 * min(-u, -v) - 0.010 * edge_fade(u, v)),
    (10, "cliff-talus-scree",     4, lambda u, v: -0.075 * v + 0.014 * math.cos(u * math.pi) * math.sin(v * math.pi) * edge_fade(u, v)),
    (11, "rock-outcrop-tor",      4, lambda u, v: 0.055 * edge_fade(u, v) + 0.012 * abs(u) * (1.0 - v * v)),

    # C. Hydrological: Rivers & Lakes (12..21)
    (12, "water-surface-calm",    2, lambda u, v: 0.0),
    (13, "water-surface-riffle",  4, lambda u, v: 0.009 * math.sin((v + 0.3 * u) * math.pi * 2.0) * (1.0 - u * u)),
    (14, "water-crest-bank",      4, lambda u, v: 0.035 * (0.5 - 0.5 * math.tanh(3.0 * v))),
    (15, "water-crest-corner",    4, lambda u, v: 0.035 * (0.5 - 0.5 * math.tanh(2.4 * (u + v)))),
    (16, "incised-creek",         4, lambda u, v: -0.055 * (1.0 - u * u)),
    (17, "river-cut-bank",        4, lambda u, v: 0.090 * (0.5 - 0.5 * math.tanh(4.2 * v)) - 0.018 * math.exp(-((v - 0.15) ** 2) * 14.0) * (1.0 - u * u)),
    (18, "river-point-bar",       4, lambda u, v: 0.022 * (1.0 - 0.5 * (v + 1.0)) + 0.008 * edge_fade(u, v)),
    (19, "river-thalweg-bed",     4, lambda u, v: -0.048 * (1.0 - u * u) - 0.008 * edge_fade(u, v)),
    (20, "lake-littoral-shelf",   4, lambda u, v: 0.018 * (-v) - 0.008 * math.tanh(2.0 * (v - 0.2))),
    (21, "lake-embankment",       4, lambda u, v: 0.068 * (0.5 - 0.5 * math.tanh(3.2 * v)) + 0.008 * math.sin(u * math.pi * 2.0) * edge_fade(u, v)),

    # D. Bays, Estuaries & Coastlines (22..26)
    (22, "bay-mudflat",           4, lambda u, v: -0.006 * v - 0.007 * math.exp(-((u - 0.15 * v) ** 2) * 10.0) * (1.0 - v * v)),
    (23, "coastal-beach-swash",   4, lambda u, v: -0.024 * v + 0.009 * (1.0 - (v + 0.35) ** 2) * (1.0 - u * u) if v < 0.2 else -0.024 * v),
    (24, "coastal-sea-cliff",     4, lambda u, v: 0.140 * (0.5 - 0.5 * math.tanh(4.5 * v)) - 0.020 * math.exp(-((v - 0.25) ** 2) * 18.0) * (1.0 - u * u)),
    (25, "coastal-rock-platform", 4, lambda u, v: 0.024 * (0.5 - 0.5 * math.tanh(5.0 * (v - 0.25))) - 0.010 * edge_fade(u, v)),
    (26, "coastal-water-surf",    4, lambda u, v: 0.022 * math.sin(v * math.pi * 1.5) * (1.0 - 0.25 * u * u) + 0.008 * math.cos(v * math.pi * 3.0) * edge_fade(u, v)),

    # E. Civil Groundworks, Roads, Pavements & Camp Pads (27..32)
    (27, "pavement-slab",         2, lambda u, v: 0.004),
    (28, "crowned-carriageway",   2, lambda u, v: 0.008 * (1.0 - u * u)),
    (29, "bevelled-kerb",         4, lambda u, v: 0.036 * (0.5 - 0.5 * math.tanh(6.0 * v))),
    (30, "road-shoulder-taper",   2, lambda u, v: -0.016 * (v + 1.0) * 0.5),
    (31, "table-drain",           4, lambda u, v: -0.042 * (1.0 - u * u)),
    (32, "sleeper-border",        4, lambda u, v: 0.040 if abs(v) < 0.30 else 0.0),

    # F. Excavation, Digging, Subsurface & Biogenic Aperture Forms (33..37)
    (33, "excavation-rim",        4, lambda u, v: -0.095 * (0.5 + 0.5 * math.tanh(5.0 * v))),
    (34, "excavation-wall",       4, lambda u, v: -0.145 * v),
    (35, "excavation-floor",      2, lambda u, v: -0.150),
    (36, "spoil-mound",           4, lambda u, v: 0.062 * edge_fade(u, v)),
    (37, "biogenic-aperture",     4, lambda u, v: 0.042 * edge_fade(u, v) - 0.075 * math.exp(-(u * u + v * v) * 9.0)),
]


def main() -> None:
    OUT_SRC.mkdir(parents=True, exist_ok=True)
    total_tris = 0
    for gpu_id, slug, n, fn in ARCHETYPES:
        out_path = OUT_SRC / f"{slug}.obj"
        tris = write_obj(out_path, slug, n, fn)
        total_tris += tris
    print(f"Generated {len(ARCHETYPES)} neutral 30 cm base-tile OBJ meshes ({total_tris} total tris) in {OUT_SRC}")


if __name__ == "__main__":
    main()
