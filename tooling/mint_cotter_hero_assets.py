#!/usr/bin/env python3
"""Generate Synth .vibe recipes for Cotter Campground Hero Assets & Dark Granite/Ironstone Rocks.

Produces 8 authentic Holographic .10d v2 assets via Synth (hypermedia.manifold.loft +
hypermedia.manifold.sweep_assembly_profile) with baked MAT4 PBR base_color/roughness/metallic:

Rocks (Task 1 — dark Australian granite/basalt/ironstone replacing pale-grey rocks):
  1. cotter-dark-granite-boulder.10d
  2. cotter-dark-ironstone-rock.10d
  3. cotter-dark-river-cobbles.10d

Hero Cotter Campground & Riverbank Assets (Task 2):
  4. cotter-dome-tent.10d              (Timothy's Pre-January Grey/Orange Dome Tent ~2.4x2.1x1.35m)
  5. cotter-bbq-shelter.10d            (Cotter Galvanised Skillion BBQ Shelter ~4.2x3.2x2.6m)
  6. cotter-river-access-steps.10d     (River Access Timber Steps & Dark Charcoal Bollard)
  7. casuarina-cunninghamiana.10d      (River She-oak with weeping feathery grey-green canopy)
  8. anas-superciliosa.10d             (Pacific Black Duck floating waterline body with facial stripes)

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import math
from typing import Callable


def hex_to_rgba(h: str, a: float = 1.0) -> list[float]:
    h = h.lstrip("#")
    return [
        round(int(h[0:2], 16) / 255.0, 3),
        round(int(h[2:4], 16) / 255.0, 3),
        round(int(h[4:6], 16) / 255.0, 3),
        a,
    ]


def box_loft(var: str, x0: float, x1: float, y0: float, y1: float, z0: float, z1: float) -> str:
    r0 = f"[[{x0:.4f}, {y0:.4f}, {z0:.4f}], [{x1:.4f}, {y0:.4f}, {z0:.4f}], [{x1:.4f}, {y0:.4f}, {z1:.4f}], [{x0:.4f}, {y0:.4f}, {z1:.4f}]]"
    r1 = f"[[{x0:.4f}, {y1:.4f}, {z0:.4f}], [{x1:.4f}, {y1:.4f}, {z0:.4f}], [{x1:.4f}, {y1:.4f}, {z1:.4f}], [{x0:.4f}, {y1:.4f}, {z1:.4f}]]"
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [{r0}, {r1}],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def sloped_slab_loft(var: str, x0: float, x1: float, z0: float, z1: float, y_z0: float, y_z1: float, thick: float) -> str:
    b0 = f"[[{x0:.4f}, {y_z0:.4f}, {z0:.4f}], [{x1:.4f}, {y_z0:.4f}, {z0:.4f}], [{x1:.4f}, {y_z1:.4f}, {z1:.4f}], [{x0:.4f}, {y_z1:.4f}, {z1:.4f}]]"
    b1 = f"[[{x0:.4f}, {y_z0 + thick:.4f}, {z0:.4f}], [{x1:.4f}, {y_z0 + thick:.4f}, {z0:.4f}], [{x1:.4f}, {y_z1 + thick:.4f}, {z1:.4f}], [{x0:.4f}, {y_z1 + thick:.4f}, {z1:.4f}]]"
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [{b0}, {b1}],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def cyl_loft(var: str, cx: float, cz: float, r0: float, r1: float, y0: float, y1: float, segs: int = 12) -> str:
    def ring(y: float, r: float) -> str:
        pts = [
            f"[{cx + r * math.cos(2.0 * math.pi * i / segs):.4f}, {y:.4f}, {cz + r * math.sin(2.0 * math.pi * i / segs):.4f}]"
            for i in range(segs)
        ]
        return "[" + ", ".join(pts) + "]"
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [{ring(y0, r0)}, {ring(y1, r1)}],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def rock_boulder_loft(
    var: str,
    cx: float,
    cy: float,
    cz: float,
    rx: float,
    ry: float,
    rz: float,
    seed: float = 1.0,
    layers: int = 6,
    segs: int = 10,
) -> str:
    """Organic faceted Australian granite/basalt boulder via displaced multi-ring loft."""
    sections = []
    for k in range(layers):
        t = k / (layers - 1)
        # Flatten bottom slightly so boulder seats naturally on creekbed
        ang_v = -0.35 * math.pi + t * 0.82 * math.pi
        y = cy + max(0.0, (math.sin(ang_v) + 0.55) / 1.55) * ry
        r_lat = max(0.14, math.cos(ang_v))
        pts = []
        for i in range(segs):
            a = (i / segs) * 2.0 * math.pi
            # Deterministic craggy angular granite facets
            n1 = 1.0 + 0.16 * math.sin(a * 2.0 + seed * 1.7 + t * 2.3)
            n2 = 1.0 + 0.11 * math.cos(a * 3.0 - seed * 2.9 + t * 3.1)
            n3 = 1.0 + 0.07 * math.sin(a * 5.0 + seed * 0.9)
            f = n1 * n2 * n3
            px = cx + math.cos(a) * rx * r_lat * f
            pz = cz + math.sin(a) * rz * r_lat * f
            py = y + 0.04 * ry * math.sin(a * 2.0 + seed) * (1.0 - abs(2.0 * t - 1.0))
            pts.append(f"[{px:.4f}, {py:.4f}, {pz:.4f}]")
        sections.append("        [" + ", ".join(pts) + "]")
    sec_str = ",\n".join(sections)
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [\n{sec_str}\n    ],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def tube_along_path(
    var: str,
    path_pts: list[tuple[float, float, float, float]],
    segs: int = 10,
    interp: str = "linear",
) -> str:
    """Loft a circular/elliptical tube along a 3D polyline [(x, y, z, r), ...]."""
    sections = []
    n_pts = len(path_pts)
    for idx, (x, y, z, r) in enumerate(path_pts):
        if idx == 0:
            dx, dy, dz = path_pts[1][0] - x, path_pts[1][1] - y, path_pts[1][2] - z
        elif idx == n_pts - 1:
            dx, dy, dz = x - path_pts[idx - 1][0], y - path_pts[idx - 1][1], z - path_pts[idx - 1][2]
        else:
            dx = path_pts[idx + 1][0] - path_pts[idx - 1][0]
            dy = path_pts[idx + 1][1] - path_pts[idx - 1][1]
            dz = path_pts[idx + 1][2] - path_pts[idx - 1][2]
        tlen = math.sqrt(dx * dx + dy * dy + dz * dz) or 1.0
        tx, ty, tz = dx / tlen, dy / tlen, dz / tlen
        # Pick stable up vector not parallel to tangent
        ux, uy, uz = (0.0, 1.0, 0.0) if abs(ty) < 0.9 else (1.0, 0.0, 0.0)
        # side = normalize(t x u)
        sx = ty * uz - tz * uy
        sy = tz * ux - tx * uz
        sz = tx * uy - ty * ux
        slen = math.sqrt(sx * sx + sy * sy + sz * sz) or 1.0
        sx, sy, sz = sx / slen, sy / slen, sz / slen
        # binormal = s x t
        bx = sy * tz - sz * ty
        by = sz * tx - sx * tz
        bz = sx * ty - sy * tx
        pts = []
        for i in range(segs):
            a = (i / segs) * 2.0 * math.pi
            ca, sa = math.cos(a), math.sin(a)
            px = x + r * (ca * sx + sa * bx)
            py = y + r * (ca * sy + sa * by)
            pz = z + r * (ca * sz + sa * bz)
            pts.append(f"[{px:.4f}, {py:.4f}, {pz:.4f}]")
        sections.append("        [" + ", ".join(pts) + "]")
    sec_str = ",\n".join(sections)
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [\n{sec_str}\n    ],\n"
        f'    interpolation: "{interp}", samples: 1, caps: true\n'
        f"}});\n"
    )


def finish_assembly(
    lines: list[str],
    parts: list[tuple[str, str, str, list[float], float, float, str]],
    title: str,
    out_filename: str,
) -> str:
    part_strs = [
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], roughness: {r:.2f}, metallic: {m:.2f}, shading: "{sh}" }}'
        for k, v, sid, c, r, m, sh in parts
    ]
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append(f'    title: "{title}",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append(
        f'let mut asset = {{files: [{{key: "{out_filename}", resource: assembly.container_10d}}, {{key: "turnaround.png", resource: assembly.turntable_png}}]}};'
    )
    return "\n".join(lines) + "\n"


# ==============================================================================
# TASK 1: DARK AUSTRALIAN GRANITE / BASALT / IRONSTONE CREEK ROCKS
# ==============================================================================

def build_dark_granite_boulder() -> str:
    """Weathered dark Cotter granite/basalt boulder cluster (#3d3a35, #4e463d, wet base #262522)."""
    lines = [
        'requires [capability("capability.invoke")];',
        "// Cotter Dark Australian Granite & Basalt Boulder Cluster",
    ]
    parts = []
    granite_dark = hex_to_rgba("#3d3a35")
    granite_warm = hex_to_rgba("#4e463d")
    basalt_wet = hex_to_rgba("#292724")
    iron_fleck = hex_to_rgba("#5c4e3e")

    specs = [
        ("boulder_main",   0.00, -0.05,  0.00, 1.05, 0.92, 0.88, 1.3, granite_dark, 0.88),
        ("boulder_east",   0.92, -0.06,  0.28, 0.68, 0.62, 0.58, 3.7, granite_warm, 0.86),
        ("boulder_west",  -0.85, -0.05, -0.32, 0.62, 0.54, 0.56, 5.1, basalt_wet,   0.82),
        ("boulder_front",  0.22, -0.04,  0.76, 0.52, 0.42, 0.44, 7.4, iron_fleck,   0.88),
        ("boulder_shelf", -0.35, -0.04,  0.55, 0.44, 0.32, 0.40, 9.2, granite_dark, 0.84),
    ]
    for key, cx, cy, cz, rx, ry, rz, seed, col, rough in specs:
        var = f"m_{key}"
        lines.append(rock_boulder_loft(var, cx, cy, cz, rx, ry, rz, seed=seed, layers=6, segs=10))
        parts.append((key, var, f"cotter:geology#{key}", col, rough, 0.04, "flat"))

    return finish_assembly(
        lines,
        parts,
        "Cotter Dark Australian Granite & Basalt Boulder Cluster",
        "cotter-dark-granite-boulder.10d",
    )


def build_dark_ironstone_rock() -> str:
    """Weathered Australian ironstone & granite creek bank rock (#4e463d, #5c4e3e, #3d3a35)."""
    lines = [
        'requires [capability("capability.invoke")];',
        "// Cotter Dark Australian Ironstone & Granite Bank Rock",
    ]
    parts = []
    ironstone = hex_to_rgba("#5c4e3e")
    weathered = hex_to_rgba("#4e463d")
    charcoal = hex_to_rgba("#3d3a35")

    specs = [
        ("ironstone_core",  0.00, -0.05,  0.00, 0.92, 0.78, 0.76, 2.4, weathered, 0.89),
        ("ironstone_cap",   0.52, -0.05, -0.35, 0.58, 0.50, 0.52, 6.1, ironstone, 0.90),
        ("ironstone_base", -0.58, -0.06,  0.26, 0.55, 0.44, 0.50, 8.5, charcoal,  0.86),
        ("ironstone_spur",  0.18, -0.04,  0.58, 0.42, 0.34, 0.38, 4.2, weathered, 0.87),
    ]
    for key, cx, cy, cz, rx, ry, rz, seed, col, rough in specs:
        var = f"m_{key}"
        lines.append(rock_boulder_loft(var, cx, cy, cz, rx, ry, rz, seed=seed, layers=6, segs=10))
        parts.append((key, var, f"cotter:geology#{key}", col, rough, 0.05, "flat"))

    return finish_assembly(
        lines,
        parts,
        "Cotter Dark Australian Ironstone Bank Rock",
        "cotter-dark-ironstone-rock.10d",
    )


def build_dark_river_cobbles() -> str:
    """Dark weathered river cobble shingle bar (#3d3a35, #4e463d, #5c4e3e, wet basalt #2c2a27)."""
    lines = [
        'requires [capability("capability.invoke")];',
        "// Cotter Dark River Cobble Shingle Bar",
    ]
    parts = []
    palette = [
        hex_to_rgba("#3d3a35"),
        hex_to_rgba("#4e463d"),
        hex_to_rgba("#5c4e3e"),
        hex_to_rgba("#2c2a27"),
    ]
    cobbles = [
        (-0.85,  0.12, 0.42, 0.24, 0.34, 1.1, 0),
        (-0.35, -0.28, 0.46, 0.26, 0.36, 2.3, 1),
        ( 0.22,  0.18, 0.50, 0.28, 0.38, 3.5, 2),
        ( 0.78, -0.14, 0.44, 0.22, 0.34, 4.7, 3),
        (-0.62,  0.58, 0.34, 0.19, 0.28, 5.9, 1),
        ( 0.05, -0.56, 0.38, 0.21, 0.30, 6.4, 0),
        ( 0.58,  0.48, 0.36, 0.20, 0.29, 7.8, 3),
        (-0.12,  0.55, 0.32, 0.18, 0.26, 8.9, 2),
        ( 1.08,  0.24, 0.30, 0.17, 0.25, 9.5, 0),
    ]
    for idx, (cx, cz, rx, ry, rz, seed, cidx) in enumerate(cobbles):
        key = f"cobble_{idx}"
        var = f"m_{key}"
        lines.append(rock_boulder_loft(var, cx, -0.03, cz, rx, ry, rz, seed=seed, layers=5, segs=8))
        parts.append((key, var, f"cotter:geology#{key}", palette[cidx], 0.84, 0.04, "smooth"))

    return finish_assembly(
        lines,
        parts,
        "Cotter Dark River Cobble Shingle Bar",
        "cotter-dark-river-cobbles.10d",
    )


# ==============================================================================
# TASK 2.1: TIMOTHY'S PRE-JANUARY GREY/ORANGE DOME TENT (~2.4m x 2.1m x 1.35m)
# ==============================================================================

def build_cotter_dome_tent() -> str:
    """Timothy's Pre-January Grey/Orange Dome Tent (~2.4m x 2.1m x 1.35m)."""
    lines = [
        'requires [capability("capability.invoke")];',
        "// Timothy's Pre-January Grey & Safety-Orange Dome Tent (~2.4m x 2.1m x 1.35m)",
    ]
    parts = []

    tub_charcoal = [0.14, 0.15, 0.16, 1.0]
    fly_grey = [0.64, 0.66, 0.68, 1.0]
    fly_mid_grey = [0.48, 0.50, 0.53, 1.0]
    safety_orange = [0.94, 0.36, 0.06, 1.0]
    door_mesh = [0.22, 0.24, 0.26, 1.0]
    pole_dark = [0.18, 0.19, 0.20, 1.0]

    # 1. Dark charcoal waterproof tub floor (2.40m x 2.10m x 0.14m high)
    lines.append(box_loft("m_tub_floor", -1.20, 1.20, 0.00, 0.14, -1.05, 1.05))
    parts.append(("tub_floor", "m_tub_floor", "cotter:camp#dome_tent_tub", tub_charcoal, 0.72, 0.02, "flat"))

    # 2. Arched dome rainfly (2.40m wide X, 2.10m deep Z, 1.35m peak Y) via multi-tier rounded square rings
    dome_sections = []
    tiers = [
        (0.12, 1.22, 1.07),
        (0.36, 1.16, 1.02),
        (0.64, 1.02, 0.90),
        (0.92, 0.80, 0.71),
        (1.14, 0.52, 0.46),
        (1.29, 0.24, 0.21),
        (1.35, 0.05, 0.04),
    ]
    n_ring = 16
    for y, hx, hz in tiers:
        pts = []
        for i in range(n_ring):
            a = (i / n_ring) * 2.0 * math.pi
            ca, sa = math.cos(a), math.sin(a)
            # Superellipse (n=2.6) gives authentic taut fiberglass-pole dome tent curvature!
            sx = math.copysign(abs(ca) ** 0.78, ca) * hx
            sz = math.copysign(abs(sa) ** 0.78, sa) * hz
            pts.append(f"[{sx:.4f}, {y:.4f}, {sz:.4f}]")
        dome_sections.append("        [" + ", ".join(pts) + "]")
    lines.append(
        'let m_rainfly = capability.invoke("hypermedia.manifold.loft", {\n'
        "    sections: [\n" + ",\n".join(dome_sections) + "\n    ],\n"
        '    interpolation: "linear", samples: 1, caps: true\n'
        "});\n"
    )
    parts.append(("rainfly_shell", "m_rainfly", "cotter:camp#dome_tent_fly", fly_grey, 0.58, 0.04, "smooth"))

    # 3. Lower rainfly skirt band in mid-grey
    skirt_sections = []
    for y, hx, hz in [(0.08, 1.25, 1.10), (0.34, 1.19, 1.04)]:
        pts = []
        for i in range(n_ring):
            a = (i / n_ring) * 2.0 * math.pi
            ca, sa = math.cos(a), math.sin(a)
            sx = math.copysign(abs(ca) ** 0.78, ca) * hx
            sz = math.copysign(abs(sa) ** 0.78, sa) * hz
            pts.append(f"[{sx:.4f}, {y:.4f}, {sz:.4f}]")
        skirt_sections.append("        [" + ", ".join(pts) + "]")
    lines.append(
        'let m_fly_skirt = capability.invoke("hypermedia.manifold.loft", {\n'
        "    sections: [\n" + ",\n".join(skirt_sections) + "\n    ],\n"
        '    interpolation: "linear", samples: 1, caps: true\n'
        "});\n"
    )
    parts.append(("fly_skirt", "m_fly_skirt", "cotter:camp#dome_tent_skirt", fly_mid_grey, 0.64, 0.03, "smooth"))

    # 4. Two crossed bright safety-orange diagonal seam ribs hugging the superellipse dome surface
    for rib_idx, (sx_dir, sz_dir) in enumerate([(1.0, 1.0), (1.0, -1.0)]):
        rib_pts = []
        steps = 15
        for s in range(steps):
            u = -1.0 + 2.0 * (s / (steps - 1))
            ang = u * math.pi * 0.5
            # Match the dome tier radius profile closely so orange ribs sit flush on the grey fly
            sa = math.sin(ang)
            ca = math.cos(ang)
            x = sx_dir * math.copysign(abs(sa) ** 0.85, sa) * 1.02
            z = sz_dir * math.copysign(abs(sa) ** 0.85, sa) * 0.90
            y = 0.10 + (ca ** 0.85) * 1.27
            rib_pts.append((x, y, z, 0.026))
        var = f"m_orange_rib_{rib_idx}"
        lines.append(tube_along_path(var, rib_pts, segs=8))
        parts.append((f"orange_rib_{rib_idx}", var, f"cotter:camp#dome_tent_rib_{rib_idx}", safety_orange, 0.48, 0.05, "smooth"))

    # 5. Safety-orange front vestibule brow arch + recessed charcoal mesh door (+Z front)
    brow_pts = []
    for s in range(11):
        u = -1.0 + 2.0 * (s / 10.0)
        ang = u * math.pi * 0.5
        x = math.sin(ang) * 0.72
        y = 0.14 + math.cos(ang) * 0.84
        z = 1.05 + math.cos(ang) * 0.14
        brow_pts.append((x, y, z, 0.026))
    lines.append(tube_along_path("m_orange_brow", brow_pts, segs=8))
    parts.append(("orange_vestibule_brow", "m_orange_brow", "cotter:camp#dome_tent_brow", safety_orange, 0.48, 0.05, "smooth"))

    # 6. Recessed charcoal mesh door panel framed inside the orange brow arch
    lines.append(box_loft("m_door_panel", -0.52, 0.52, 0.15, 0.82, 0.98, 1.08))
    parts.append(("door_panel", "m_door_panel", "cotter:camp#dome_tent_door", door_mesh, 0.78, 0.02, "flat"))

    # 7. Safety-orange corner guyline trim strips along lower edge
    lines.append(box_loft("m_trim_front", -1.24, 1.24, 0.11, 0.17,  1.05,  1.12))
    lines.append(box_loft("m_trim_back",  -1.24, 1.24, 0.11, 0.17, -1.12, -1.05))
    parts.append(("trim_front", "m_trim_front", "cotter:camp#dome_tent_trim_f", safety_orange, 0.52, 0.04, "flat"))
    parts.append(("trim_back",  "m_trim_back",  "cotter:camp#dome_tent_trim_b", safety_orange, 0.52, 0.04, "flat"))

    # 8. Ground pegs at 4 corners
    for pidx, (px, pz) in enumerate([(-1.32, -1.16), (1.32, -1.16), (-1.32, 1.16), (1.32, 1.16)]):
        var = f"m_peg_{pidx}"
        lines.append(cyl_loft(var, px, pz, 0.025, 0.015, 0.00, 0.14, segs=6))
        parts.append((f"peg_{pidx}", var, f"cotter:camp#dome_tent_peg_{pidx}", pole_dark, 0.45, 0.75, "flat"))

    return finish_assembly(
        lines,
        parts,
        "Timothy's Pre-January Grey & Orange Dome Tent (Cotter Campground)",
        "cotter-dome-tent.10d",
    )


# ==============================================================================
# TASK 2.2: COTTER GALVANISED SKILLION BBQ SHELTER (~4.2m x 3.2m x 2.6m)
# ==============================================================================

def build_cotter_bbq_shelter() -> str:
    """Cotter Galvanised Skillion BBQ Shelter (~4.2m x 3.2m x 2.6m)."""
    lines = [
        'requires [capability("capability.invoke")];',
        "// Cotter Campground Galvanised Skillion BBQ Shelter (~4.2m x 3.2m x 2.6m)",
    ]
    parts = []

    concrete = [0.54, 0.52, 0.49, 1.0]
    galv_steel = [0.62, 0.65, 0.67, 1.0]
    galv_roof = [0.56, 0.59, 0.62, 1.0]
    galv_rib = [0.46, 0.49, 0.52, 1.0]
    stainless = [0.76, 0.78, 0.80, 1.0]
    hotplate = [0.16, 0.16, 0.17, 1.0]
    bbq_body = [0.34, 0.36, 0.37, 1.0]
    timber_slat = [0.48, 0.31, 0.18, 1.0]
    frame_dark = [0.22, 0.24, 0.25, 1.0]

    def add_box(key: str, x0: float, x1: float, y0: float, y1: float, z0: float, z1: float, col: list[float], rough: float, met: float):
        var = f"m_{key}"
        lines.append(box_loft(var, x0, x1, y0, y1, z0, z1))
        parts.append((key, var, f"cotter:bbq_shelter#{key}", col, rough, met, "flat"))

    # 1. Concrete slab (4.20m x 3.20m x 0.12m)
    add_box("concrete_slab", -2.10, 2.10, 0.00, 0.12, -1.60, 1.60, concrete, 0.88, 0.02)

    # 2. 4 Galvanised steel RHS posts (back high y=2.62, front low y=2.22 for authentic skillion slope)
    post_specs = [
        ("post_nw", -1.85, -1.35, 2.62),
        ("post_ne",  1.85, -1.35, 2.62),
        ("post_sw", -1.85,  1.35, 2.22),
        ("post_se",  1.85,  1.35, 2.22),
    ]
    for key, px, pz, py_top in post_specs:
        add_box(key, px - 0.06, px + 0.06, 0.12, py_top, pz - 0.06, pz + 0.06, galv_steel, 0.38, 0.78)
        add_box(f"{key}_foot", px - 0.10, px + 0.10, 0.12, 0.18, pz - 0.10, pz + 0.10, frame_dark, 0.45, 0.70)

    # 3. Galvanised top beams / purlins
    add_box("beam_rear",  -1.95, 1.95, 2.52, 2.64, -1.41, -1.29, galv_steel, 0.40, 0.76)
    add_box("beam_front", -1.95, 1.95, 2.12, 2.24,  1.29,  1.41, galv_steel, 0.40, 0.76)

    # 4. Sloped corrugated galvanised skillion roof (4.40m x 3.44m overhang, slope y=2.72 -> y=2.26)
    lines.append(sloped_slab_loft("m_roof_sheet", -2.20, 2.20, -1.72, 1.72, 2.70, 2.24, 0.06))
    parts.append(("roof_sheet", "m_roof_sheet", "cotter:bbq_shelter#roof_sheet", galv_roof, 0.36, 0.74, "flat"))
    # Corrugation ribs along skillion roof
    for rib in range(9):
        rx = -2.00 + rib * 0.50
        lines.append(sloped_slab_loft(f"m_rib_{rib}", rx - 0.025, rx + 0.025, -1.72, 1.72, 2.75, 2.29, 0.025))
        parts.append((f"roof_rib_{rib}", f"m_rib_{rib}", f"cotter:bbq_shelter#roof_rib_{rib}", galv_rib, 0.38, 0.76, "flat"))

    # 5. Stainless steel twin-plate electric park BBQ bench on west side
    add_box("bbq_pedestal", -1.65, -0.75, 0.12, 0.86, -0.58, 0.58, bbq_body, 0.52, 0.48)
    add_box("bbq_benchtop", -1.72, -0.68, 0.86, 0.93, -0.66, 0.66, stainless, 0.22, 0.88)
    add_box("bbq_hotplate_1", -1.52, -0.88, 0.93, 0.96, -0.48, -0.04, hotplate, 0.55, 0.42)
    add_box("bbq_hotplate_2", -1.52, -0.88, 0.93, 0.96,  0.04,  0.48, hotplate, 0.55, 0.42)
    add_box("bbq_splashback", -1.72, -1.66, 0.93, 1.12, -0.66, 0.66, stainless, 0.24, 0.86)

    # 6. Timber-slat picnic table & twin benches on east side
    for s in range(4):
        sz = -0.36 + s * 0.24
        add_box(f"table_slat_{s}", 0.05, 1.65, 0.74, 0.79, sz - 0.09, sz + 0.09, timber_slat, 0.74, 0.02)
    add_box("bench_n_slat1", 0.05, 1.65, 0.44, 0.49, -0.96, -0.78, timber_slat, 0.74, 0.02)
    add_box("bench_n_slat2", 0.05, 1.65, 0.44, 0.49, -0.74, -0.58, timber_slat, 0.74, 0.02)
    add_box("bench_s_slat1", 0.05, 1.65, 0.44, 0.49,  0.58,  0.74, timber_slat, 0.74, 0.02)
    add_box("bench_s_slat2", 0.05, 1.65, 0.44, 0.49,  0.78,  0.96, timber_slat, 0.74, 0.02)
    add_box("table_frame_w", 0.28, 0.36, 0.12, 0.74, -0.86, 0.86, frame_dark, 0.46, 0.70)
    add_box("table_frame_e", 1.34, 1.42, 0.12, 0.74, -0.86, 0.86, frame_dark, 0.46, 0.70)

    return finish_assembly(
        lines,
        parts,
        "Cotter Galvanised Skillion BBQ Shelter",
        "cotter-bbq-shelter.10d",
    )


# ==============================================================================
# TASK 2.3: RIVER ACCESS TIMBER STEPS & DARK CHARCOAL BOLLARD
# ==============================================================================

def build_cotter_river_access_steps() -> str:
    """Stepped timber-edged earth stairs + dark charcoal vertical bollard descending to river cove."""
    lines = [
        'requires [capability("capability.invoke")];',
        "// Cotter River Access Timber-Edged Earth Steps & Dark Charcoal Bollard",
    ]
    parts = []

    timber = [0.38, 0.25, 0.15, 1.0]
    earth = [0.42, 0.34, 0.25, 1.0]
    gravel = [0.36, 0.33, 0.29, 1.0]
    bollard_dark = [0.15, 0.16, 0.17, 1.0]
    reflector_amber = [0.88, 0.62, 0.12, 1.0]

    def add_box(key: str, x0: float, x1: float, y0: float, y1: float, z0: float, z1: float, col: list[float], rough: float, met: float):
        var = f"m_{key}"
        lines.append(box_loft(var, x0, x1, y0, y1, z0, z1))
        parts.append((key, var, f"cotter:river_steps#{key}", col, rough, met, "flat"))

    # 7 descending timber-edged gravel/earth steps (1.6m wide, descending along +Z from y=0.95 down to y=0.0)
    num_steps = 7
    step_drop = 0.14
    step_run = 0.52
    for i in range(num_steps):
        y_top = (num_steps - 1 - i) * step_drop + 0.12
        z0 = -1.60 + i * step_run
        z1 = z0 + step_run
        # Heavy hardwood front riser sleeper
        add_box(f"riser_{i}", -0.82, 0.82, y_top - 0.18, y_top, z1 - 0.12, z1, timber, 0.84, 0.02)
        # Compacted earth & river-gravel tread behind sleeper
        add_box(f"tread_{i}", -0.78, 0.78, y_top - 0.18, y_top - 0.01, z0, z1 - 0.11, earth if i % 2 == 0 else gravel, 0.92, 0.01)
        # Left & right timber edge cheeks
        add_box(f"cheek_l_{i}", -0.90, -0.80, y_top - 0.18, y_top + 0.03, z0, z1, timber, 0.84, 0.02)
        add_box(f"cheek_r_{i}",  0.80,  0.90, y_top - 0.18, y_top + 0.03, z0, z1, timber, 0.84, 0.02)

    # Dark charcoal vertical ACT Parks trail bollard at top-left of steps
    top_y = (num_steps - 1) * step_drop + 0.12
    add_box("bollard_post", -1.16, -0.96, top_y - 0.20, top_y + 0.92, -1.52, -1.32, bollard_dark, 0.56, 0.18)
    add_box("bollard_cap",  -1.17, -0.95, top_y + 0.92, top_y + 0.97, -1.53, -1.31, [0.11, 0.12, 0.13, 1.0], 0.48, 0.25)
    add_box("bollard_band", -1.165, -0.955, top_y + 0.72, top_y + 0.80, -1.525, -1.315, reflector_amber, 0.30, 0.10)

    # Secondary lower trail bollard near cove entry
    add_box("bollard_low", 0.98, 1.14, -0.05, 0.78, 1.72, 1.88, bollard_dark, 0.56, 0.18)
    add_box("bollard_low_band", 0.975, 1.145, 0.58, 0.65, 1.715, 1.885, reflector_amber, 0.30, 0.10)

    return finish_assembly(
        lines,
        parts,
        "Cotter River Access Timber Steps & Dark Bollard",
        "cotter-river-access-steps.10d",
    )


# ==============================================================================
# TASK 2.4: RIVER SHE-OAK (CASUARINA CUNNINGHAMIANA)
# ==============================================================================

def build_casuarina_cunninghamiana() -> str:
    """River She-oak: grooved dark-brown trunk + weeping feathery grey-green needle foliage canopy."""
    lines = [
        'requires [capability("capability.invoke")];',
        "// River She-oak (Casuarina cunninghamiana) — Cotter Riverbank Riparian Canopy",
    ]
    parts = []

    bark_dark = [0.24, 0.19, 0.15, 1.0]
    bark_mid = [0.30, 0.24, 0.19, 1.0]
    needle_deep = [0.20, 0.29, 0.21, 1.0]
    needle_sage = [0.27, 0.36, 0.26, 1.0]
    needle_tip = [0.33, 0.41, 0.30, 1.0]

    # 1. Grooved tapering main trunk (9.5m tall, slight riparian lean toward +X/+Z)
    trunk_pts = [
        (0.00, -0.15, 0.00, 0.44),
        (0.04,  0.80, 0.02, 0.34),
        (0.12,  2.40, 0.08, 0.27),
        (0.24,  4.50, 0.16, 0.22),
        (0.38,  6.80, 0.26, 0.16),
        (0.46,  8.80, 0.34, 0.09),
        (0.50, 10.20, 0.38, 0.04),
    ]
    lines.append(tube_along_path("m_trunk", trunk_pts, segs=10))
    parts.append(("trunk_main", "m_trunk", "eco:casuarina_cunninghamiana#trunk", bark_dark, 0.92, 0.01, "flat"))

    # Root buttress flares at base
    for ridx in range(4):
        ang = ridx * math.pi * 0.5 + 0.35
        r_pts = [
            (0.05 * math.cos(ang), 0.70, 0.05 * math.sin(ang), 0.16),
            (0.45 * math.cos(ang), 0.18, 0.45 * math.sin(ang), 0.14),
            (0.82 * math.cos(ang), -0.12, 0.82 * math.sin(ang), 0.09),
        ]
        var = f"m_buttress_{ridx}"
        lines.append(tube_along_path(var, r_pts, segs=6))
        parts.append((f"buttress_{ridx}", var, f"eco:casuarina_cunninghamiana#buttress_{ridx}", bark_dark, 0.92, 0.01, "flat"))

    # 2. Spreading primary limbs + weeping feathery grey-green cladode foliage drapes
    limb_specs = [
        # (start_y, angle_deg, reach, rise, droop_tip_y)
        (3.8,   15.0, 3.2, 1.5, 2.4),
        (4.4,   88.0, 2.9, 1.7, 3.0),
        (5.0,  162.0, 2.8, 1.6, 3.4),
        (5.4,  235.0, 3.0, 1.8, 3.6),
        (6.0,  308.0, 3.3, 1.6, 3.8),
        (6.8,   45.0, 2.7, 1.8, 5.2),
        (7.2,  135.0, 2.5, 1.9, 5.6),
        (7.6,  220.0, 2.6, 1.8, 5.9),
        (8.0,  315.0, 2.4, 1.7, 6.4),
        (8.8,   90.0, 1.8, 1.5, 7.8),
        (9.2,  255.0, 1.7, 1.4, 8.2),
    ]
    foliage_cols = [needle_deep, needle_sage, needle_tip]
    for idx, (sy, deg, reach, rise, droop_y) in enumerate(limb_specs):
        ang = math.radians(deg)
        ca, sa = math.cos(ang), math.sin(ang)
        t_frac = sy / 10.2
        bx = 0.48 * t_frac
        bz = 0.36 * t_frac
        limb_pts = [
            (bx, sy, bz, 0.13),
            (bx + ca * reach * 0.55, sy + rise * 0.65, bz + sa * reach * 0.55, 0.085),
            (bx + ca * reach,        sy + rise,        bz + sa * reach,        0.045),
        ]
        var_b = f"m_limb_{idx}"
        lines.append(tube_along_path(var_b, limb_pts, segs=6))
        parts.append((f"limb_{idx}", var_b, f"eco:casuarina_cunninghamiana#limb_{idx}", bark_mid, 0.90, 0.01, "flat"))

        # Weeping feathery needle foliage curtain hanging from mid & outer limb!
        for sub, frac in enumerate([0.62, 1.0]):
            fx = bx + ca * reach * frac
            fz = bz + sa * reach * frac
            fy_top = sy + rise * frac + 0.35
            fy_bot = max(1.6, droop_y + (0.6 if sub == 0 else 0.0))
            rad_top = 0.85 if sub == 0 else 1.05
            rad_mid = 1.15 if sub == 0 else 1.35
            rad_bot = 0.45 if sub == 0 else 0.55
            # Build drooping feathery cone/curtain
            drape_sections = []
            for k, (yy, rr) in enumerate([
                (fy_top + 0.45, 0.22),
                (fy_top, rad_top),
                (0.55 * fy_top + 0.45 * fy_bot, rad_mid),
                (0.20 * fy_top + 0.80 * fy_bot, rad_mid * 0.82),
                (fy_bot, rad_bot),
            ]):
                pts = []
                n_s = 8
                for i in range(n_s):
                    a = (i / n_s) * 2.0 * math.pi + idx * 0.5
                    # Jagged feathery needle silhouette
                    wobble = 1.0 + 0.22 * math.sin(a * 4.0 + k * 1.3 + idx)
                    pts.append(f"[{fx + math.cos(a) * rr * wobble:.4f}, {yy:.4f}, {fz + math.sin(a) * rr * wobble:.4f}]")
                drape_sections.append("        [" + ", ".join(pts) + "]")
            var_f = f"m_foliage_{idx}_{sub}"
            lines.append(
                f'let {var_f} = capability.invoke("hypermedia.manifold.loft", {{\n'
                "    sections: [\n" + ",\n".join(drape_sections) + "\n    ],\n"
                '    interpolation: "linear", samples: 1, caps: true\n'
                "});\n"
            )
            col = foliage_cols[(idx + sub) % len(foliage_cols)]
            parts.append((f"foliage_{idx}_{sub}", var_f, f"eco:casuarina_cunninghamiana#foliage_{idx}_{sub}", col, 0.86, 0.01, "flat"))

    # Crown apex plume
    apex_sections = []
    for yy, rr in [(11.4, 0.15), (10.7, 0.95), (9.6, 1.45), (8.4, 1.15), (7.6, 0.45)]:
        pts = [
            f"[{0.50 + math.cos(2.0 * math.pi * i / 8) * rr * (1.0 + 0.18 * math.sin(i * 3.0)):.4f}, {yy:.4f}, {0.38 + math.sin(2.0 * math.pi * i / 8) * rr:.4f}]"
            for i in range(8)
        ]
        apex_sections.append("        [" + ", ".join(pts) + "]")
    lines.append(
        'let m_crown_apex = capability.invoke("hypermedia.manifold.loft", {\n'
        "    sections: [\n" + ",\n".join(apex_sections) + "\n    ],\n"
        '    interpolation: "linear", samples: 1, caps: true\n'
        "});\n"
    )
    parts.append(("crown_apex", "m_crown_apex", "eco:casuarina_cunninghamiana#crown_apex", needle_sage, 0.86, 0.01, "flat"))

    return finish_assembly(
        lines,
        parts,
        "River She-oak (Casuarina cunninghamiana) — Riparian Weeping Canopy",
        "casuarina-cunninghamiana.10d",
    )


# ==============================================================================
# TASK 2.5: PACIFIC BLACK DUCK (ANAS SUPERCILIOSA) — FLOATING WATERLINE BODY
# ==============================================================================

def build_anas_superciliosa() -> str:
    """Pacific Black Duck floating waterline body with mottled brown plumage & cream/dark facial stripes."""
    lines = [
        'requires [capability("capability.invoke")];',
        "// Pacific Black Duck (Anas superciliosa) — Floating Waterline Morph",
    ]
    parts = []

    body_dark_brown = [0.22, 0.17, 0.13, 1.0]
    wing_mottled = [0.28, 0.22, 0.16, 1.0]
    speculum_green = [0.10, 0.34, 0.24, 1.0]
    cream_face = [0.84, 0.77, 0.62, 1.0]
    dark_crown = [0.11, 0.09, 0.08, 1.0]
    bill_slate = [0.25, 0.27, 0.24, 1.0]
    eye_dark = [0.04, 0.04, 0.04, 1.0]

    # 1. Floating boat-shaped duck torso seated cleanly at waterline y=0.0 (+Z forward)
    # Length ~0.48m (-0.26 tail to +0.22 chest), width ~0.22m, height ~0.16m above waterline
    body_profiles = [
        # (z, y_center, rx, ry_top, ry_bot)
        (-0.29, 0.10, 0.025, 0.018, 0.015),  # Upturned tail tip
        (-0.22, 0.08, 0.068, 0.042, 0.040),  # Rump
        (-0.12, 0.07, 0.105, 0.078, 0.068),  # Mid-back
        ( 0.00, 0.07, 0.115, 0.085, 0.075),  # Broadest floating beam
        ( 0.12, 0.075, 0.098, 0.075, 0.068), # Breast
        ( 0.21, 0.09, 0.062, 0.052, 0.050),  # Chest prow
        ( 0.25, 0.11, 0.024, 0.022, 0.020),  # Base of neck
    ]
    body_sections = []
    n_b = 12
    for z, yc, rx, ryt, ryb in body_profiles:
        pts = []
        for i in range(n_b):
            a = (i / n_b) * 2.0 * math.pi
            ca, sa = math.cos(a), math.sin(a)
            px = ca * rx
            py = yc + (sa * ryt if sa >= 0 else sa * ryb)
            pts.append(f"[{px:.4f}, {py:.4f}, {z:.4f}]")
        body_sections.append("        [" + ", ".join(pts) + "]")
    lines.append(
        'let m_body = capability.invoke("hypermedia.manifold.loft", {\n'
        "    sections: [\n" + ",\n".join(body_sections) + "\n    ],\n"
        '    interpolation: "linear", samples: 1, caps: true\n'
        "});\n"
    )
    parts.append(("body_plumage", "m_body", "eco:anas_superciliosa#body", body_dark_brown, 0.80, 0.02, "smooth"))

    # 2. Folded sculpted wings flanking the body + subtle emerald speculum bar
    for side, sgn in [("l", -1.0), ("r", 1.0)]:
        wing_secs = []
        for z, yc, rx, ry in [
            (-0.22, 0.115, 0.018, 0.022),
            (-0.10, 0.112, 0.032, 0.052),
            ( 0.04, 0.105, 0.036, 0.056),
            ( 0.15, 0.100, 0.020, 0.036),
        ]:
            cx = sgn * (0.092 if abs(z) < 0.12 else 0.068)
            pts = [
                f"[{cx + math.cos(2.0 * math.pi * i / 8) * rx:.4f}, {yc + math.sin(2.0 * math.pi * i / 8) * ry:.4f}, {z:.4f}]"
                for i in range(8)
            ]
            wing_secs.append("        [" + ", ".join(pts) + "]")
        var_w = f"m_wing_{side}"
        lines.append(
            f'let {var_w} = capability.invoke("hypermedia.manifold.loft", {{\n'
            "    sections: [\n" + ",\n".join(wing_secs) + "\n    ],\n"
            '    interpolation: "linear", samples: 1, caps: true\n'
            "});\n"
        )
        parts.append((f"wing_{side}", var_w, f"eco:anas_superciliosa#wing_{side}", wing_mottled, 0.78, 0.02, "smooth"))
        # Emerald-green speculum patch
        sx0 = sgn * 0.118 if sgn < 0 else 0.105
        sx1 = sgn * 0.105 if sgn < 0 else 0.118
        lines.append(box_loft(f"m_spec_{side}", min(sx0, sx1), max(sx0, sx1), 0.085, 0.118, -0.14, -0.02))
        parts.append((f"speculum_{side}", f"m_spec_{side}", f"eco:anas_superciliosa#speculum_{side}", speculum_green, 0.42, 0.18, "flat"))

    # 3. Graceful curved neck (cream-buff throat & dark brown nape)
    neck_pts = [
        (0.0, 0.12, 0.19, 0.048),
        (0.0, 0.18, 0.21, 0.038),
        (0.0, 0.24, 0.22, 0.034),
        (0.0, 0.28, 0.23, 0.038),
    ]
    lines.append(tube_along_path("m_neck", neck_pts, segs=10))
    parts.append(("neck", "m_neck", "eco:anas_superciliosa#neck", cream_face, 0.78, 0.02, "smooth"))

    # 4. Head (cream cheek base + iconic dark crown cap + dark eye stripe & cheek stripe!)
    head_secs = []
    for z, yc, rx, ry in [
        (0.18, 0.295, 0.026, 0.026),
        (0.22, 0.305, 0.044, 0.044),
        (0.26, 0.308, 0.042, 0.040),
        (0.295, 0.298, 0.028, 0.026),
    ]:
        pts = [
            f"[{math.cos(2.0 * math.pi * i / 10) * rx:.4f}, {yc + math.sin(2.0 * math.pi * i / 10) * ry:.4f}, {z:.4f}]"
            for i in range(10)
        ]
        head_secs.append("        [" + ", ".join(pts) + "]")
    lines.append(
        'let m_head = capability.invoke("hypermedia.manifold.loft", {\n'
        "    sections: [\n" + ",\n".join(head_secs) + "\n    ],\n"
        '    interpolation: "linear", samples: 1, caps: true\n'
        "});\n"
    )
    parts.append(("head_cream", "m_head", "eco:anas_superciliosa#head", cream_face, 0.76, 0.02, "smooth"))

    # Rounded dark crown cap sculpted smoothly over the upper cranium
    crown_secs = []
    for z, yc, rx, ry in [
        (0.185, 0.312, 0.022, 0.016),
        (0.220, 0.326, 0.038, 0.024),
        (0.260, 0.328, 0.036, 0.022),
        (0.292, 0.314, 0.020, 0.014),
    ]:
        pts = [
            f"[{math.cos(2.0 * math.pi * i / 10) * rx:.4f}, {yc + math.sin(2.0 * math.pi * i / 10) * ry:.4f}, {z:.4f}]"
            for i in range(10)
        ]
        crown_secs.append("        [" + ", ".join(pts) + "]")
    lines.append(
        'let m_crown = capability.invoke("hypermedia.manifold.loft", {\n'
        "    sections: [\n" + ",\n".join(crown_secs) + "\n    ],\n"
        '    interpolation: "linear", samples: 1, caps: true\n'
        "});\n"
    )
    parts.append(("crown_cap", "m_crown", "eco:anas_superciliosa#crown", dark_crown, 0.78, 0.02, "smooth"))

    # Distinctive Pacific Black Duck double dark facial stripes hugging the cream cheeks
    for side, sgn in [("l", -1.0), ("r", 1.0)]:
        eye_pts = [
            (sgn * 0.036, 0.310, 0.205, 0.006),
            (sgn * 0.042, 0.312, 0.240, 0.006),
            (sgn * 0.038, 0.308, 0.278, 0.005),
        ]
        cheek_pts = [
            (sgn * 0.035, 0.289, 0.212, 0.005),
            (sgn * 0.041, 0.290, 0.244, 0.005),
            (sgn * 0.036, 0.288, 0.272, 0.004),
        ]
        lines.append(tube_along_path(f"m_eyestripe_{side}", eye_pts, segs=6))
        parts.append((f"eyestripe_{side}", f"m_eyestripe_{side}", f"eco:anas_superciliosa#eyestripe_{side}", dark_crown, 0.76, 0.02, "smooth"))
        lines.append(tube_along_path(f"m_cheekstripe_{side}", cheek_pts, segs=6))
        parts.append((f"cheekstripe_{side}", f"m_cheekstripe_{side}", f"eco:anas_superciliosa#cheekstripe_{side}", dark_crown, 0.76, 0.02, "smooth"))
        # Glossy dark eye bead
        lines.append(box_loft(f"m_eye_{side}", min(sgn * 0.038, sgn * 0.046), max(sgn * 0.038, sgn * 0.046), 0.308, 0.318, 0.252, 0.262))
        parts.append((f"eye_{side}", f"m_eye_{side}", f"eco:anas_superciliosa#eye_{side}", eye_dark, 0.12, 0.05, "smooth"))

    # 5. Broad flat duck bill (dark slate-olive)
    bill_secs = []
    for z, yc, rx, ry in [
        (0.285, 0.292, 0.024, 0.015),
        (0.325, 0.286, 0.025, 0.011),
        (0.358, 0.282, 0.019, 0.008),
    ]:
        pts = [
            f"[{math.cos(2.0 * math.pi * i / 8) * rx:.4f}, {yc + math.sin(2.0 * math.pi * i / 8) * ry:.4f}, {z:.4f}]"
            for i in range(8)
        ]
        bill_secs.append("        [" + ", ".join(pts) + "]")
    lines.append(
        'let m_bill = capability.invoke("hypermedia.manifold.loft", {\n'
        "    sections: [\n" + ",\n".join(bill_secs) + "\n    ],\n"
        '    interpolation: "linear", samples: 1, caps: true\n'
        "});\n"
    )
    parts.append(("bill", "m_bill", "eco:anas_superciliosa#bill", bill_slate, 0.44, 0.05, "smooth"))

    return finish_assembly(
        lines,
        parts,
        "Pacific Black Duck (Anas superciliosa) — Floating Waterline",
        "anas-superciliosa.10d",
    )


BUILDERS: dict[str, Callable[[], str]] = {
    "cotter-dark-granite-boulder": build_dark_granite_boulder,
    "cotter-dark-ironstone-rock": build_dark_ironstone_rock,
    "cotter-dark-river-cobbles": build_dark_river_cobbles,
    "cotter-dome-tent": build_cotter_dome_tent,
    "cotter-bbq-shelter": build_cotter_bbq_shelter,
    "cotter-river-access-steps": build_cotter_river_access_steps,
    "casuarina-cunninghamiana": build_casuarina_cunninghamiana,
    "anas-superciliosa": build_anas_superciliosa,
}


if __name__ == "__main__":
    import sys
    if len(sys.argv) == 2 and sys.argv[1] in BUILDERS:
        print(BUILDERS[sys.argv[1]]())
    else:
        print("Available builders:", ", ".join(BUILDERS.keys()))
