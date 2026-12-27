#!/usr/bin/env python3
"""Generate Synth .vibe recipes for:
1. Community Grounds Precinct structures (honouring the game-demo Community Grounds vision):
   - community-grounds-hall.vibe      (Spotted Gum & Colorbond Gathering Pavilion, verandah, noticeboard, solar)
   - community-grounds-garden.vibe    (Corrugated Rainwater Tank, Raised Herb/Edible Beds, Gathering Circle)
2. Articulated LOD1 Playable Explorer Characters (ready for 19-bone SKL1 full-ROM rigging):
   - explorer-male-v1.vibe            (1.78 m Male Field Explorer — sage field shirt, khakis, boots, daypack)
   - explorer-female-v1.vibe          (1.66 m Female Field Explorer — ochre/terracotta overshirt, trousers, ponytail, daypack)

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations
import math
from pathlib import Path

OUT = (Path(__file__).resolve().parents[0] / 'production/cotter-drive/synth-v2-vibes')
OUT.mkdir(parents=True, exist_ok=True)


def box_loft(var: str, x0: float, x1: float, y0: float, y1: float, z0: float, z1: float) -> str:
    r0 = f"[[{x0:.4f},{y0:.4f},{z0:.4f}],[{x1:.4f},{y0:.4f},{z0:.4f}],[{x1:.4f},{y0:.4f},{z1:.4f}],[{x0:.4f},{y0:.4f},{z1:.4f}]]"
    r1 = f"[[{x0:.4f},{y1:.4f},{z0:.4f}],[{x1:.4f},{y1:.4f},{z0:.4f}],[{x1:.4f},{y1:.4f},{z1:.4f}],[{x0:.4f},{y1:.4f},{z1:.4f}]]"
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f'    sections: [{r0}, {r1}],\n'
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f'}});'
    )


def sloped_slab_loft(var: str, x0: float, x1: float, z0: float, z1: float, y_z0: float, y_z1: float, thick: float) -> str:
    r0 = (
        f"[[{x0:.4f},{y_z0:.4f},{z0:.4f}],[{x1:.4f},{y_z0:.4f},{z0:.4f}],"
        f"[{x1:.4f},{y_z1:.4f},{z1:.4f}],[{x0:.4f},{y_z1:.4f},{z1:.4f}]]"
    )
    r1 = (
        f"[[{x0:.4f},{y_z0+thick:.4f},{z0:.4f}],[{x1:.4f},{y_z0+thick:.4f},{z0:.4f}],"
        f"[{x1:.4f},{y_z1+thick:.4f},{z1:.4f}],[{x0:.4f},{y_z1+thick:.4f},{z1:.4f}]]"
    )
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f'    sections: [{r0}, {r1}],\n'
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f'}});'
    )


def cyl_loft(var: str, cx: float, cz: float, radius: float, y0: float, y1: float, sides: int = 12) -> str:
    def ring(y: float) -> str:
        pts = [
            f"[{cx + radius*math.cos(2*math.pi*i/sides):.4f},{y:.4f},{cz + radius*math.sin(2*math.pi*i/sides):.4f}]"
            for i in range(sides)
        ]
        return "[" + ",".join(pts) + "]"
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f'    sections: [{ring(y0)}, {ring(y1)}],\n'
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f'}});'
    )


def ellipse_tube_loft(
    var: str,
    stations: list[tuple[float, float, float, float, float]],
    sides: int = 10,
    cap_start: bool = True,
    cap_end: bool = True,
) -> str:
    """Loft an organic limb/torso/head through vertical stations (cx, cy, cz, rx, rz)."""
    rings = []
    for cx, cy, cz, rx, rz in stations:
        pts = []
        for i in range(sides):
            ang = 2.0 * math.pi * i / sides
            x = cx + rx * math.cos(ang)
            z = cz + rz * math.sin(ang)
            pts.append(f"[{x:.4f},{cy:.4f},{z:.4f}]")
        rings.append("[" + ",".join(pts) + "]")
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f'    sections: [\n        ' + ",\n        ".join(rings) + '\n    ],\n'
        f'    interpolation: "linear", samples: 1, caps: {"true" if (cap_start or cap_end) else "false"}\n'
        f'}});'
    )


def build_community_grounds_hall() -> str:
    lines = [
        'requires [capability("capability.invoke")];',
        "// Community Grounds — Spotted Gum & Colorbond Gathering Pavilion / Commons Hall",
        "// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
    ]
    parts: list[tuple[str, str, str, list[float], float, float, str]] = []

    def add_box(key: str, x0: float, x1: float, y0: float, y1: float, z0: float, z1: float, col: list[float], rough: float = 0.75, met: float = 0.05):
        var = f"m_{key}"
        lines.append(box_loft(var, x0, x1, y0, y1, z0, z1))
        parts.append((key, var, f"poiesis:community_grounds#{key}", col, rough, met, "flat"))

    deck_timber = [0.50, 0.34, 0.20, 1.0]
    post_timber = [0.40, 0.25, 0.14, 1.0]
    wall_sage = [0.36, 0.43, 0.36, 1.0]
    wall_cream = [0.82, 0.78, 0.69, 1.0]
    terracotta = [0.68, 0.35, 0.23, 1.0]
    roof_euc = [0.22, 0.30, 0.25, 1.0]
    galv = [0.68, 0.71, 0.73, 1.0]
    solar = [0.08, 0.14, 0.26, 1.0]

    # Raised timber deck & wide community verandah
    add_box("deck_base", -4.60, 4.60, 0.00, 0.22, -3.40, 3.80, deck_timber, 0.80, 0.02)
    add_box("front_step", -1.80, 1.80, 0.00, 0.12, 3.80, 4.35, deck_timber, 0.82, 0.02)

    # Hall walls (open-sided front verandah z = +1.4..+3.8, enclosed warm hall z = -3.0..+1.4)
    add_box("wall_back", -4.10, 4.10, 0.22, 3.25, -3.05, -2.90, wall_sage, 0.72, 0.08)
    add_box("wall_west", -4.15, -4.00, 0.22, 3.10, -3.00, 1.45, wall_cream, 0.78, 0.02)
    add_box("wall_east",  4.00,  4.15, 0.22, 3.10, -3.00, 1.45, wall_cream, 0.78, 0.02)
    # Front hall facade flanking wide double doorway
    add_box("wall_front_l", -4.00, -1.25, 0.22, 3.05, 1.35, 1.50, wall_cream, 0.78, 0.02)
    add_box("wall_front_r",  1.25,  4.00, 0.22, 3.05, 1.35, 1.50, wall_cream, 0.78, 0.02)
    add_box("door_lintel",  -1.35,  1.35, 2.55, 3.05, 1.35, 1.52, terracotta, 0.70, 0.05)

    # Terracotta community noticeboard & charter plaque on verandah
    add_box("notice_frame", -3.45, -1.65, 1.10, 2.20, 1.50, 1.60, post_timber, 0.74, 0.02)
    add_box("notice_board", -3.35, -1.75, 1.18, 2.12, 1.58, 1.63, [0.76, 0.64, 0.44, 1.0], 0.85, 0.0)
    add_box("welcome_sign", -1.45,  1.45, 2.72, 3.28, 3.56, 3.66, terracotta, 0.68, 0.06)

    # Verandah posts (4 hardwood columns)
    for idx, px in enumerate([-4.10, -1.45, 1.45, 4.10]):
        add_box(f"vpost_{idx}", px - 0.09, px + 0.09, 0.22, 2.95, 3.45, 3.63, post_timber, 0.78, 0.02)
    add_box("verandah_beam", -4.35, 4.35, 2.86, 3.04, 3.44, 3.64, post_timber, 0.76, 0.02)

    # Gable Colorbond roof spanning hall + verandah
    lines.append(sloped_slab_loft("m_roof_n", -4.85, 4.85, -3.55, 0.30, 3.05, 4.35, 0.09))
    parts.append(("roof_n", "m_roof_n", "poiesis:community_grounds#roof_n", roof_euc, 0.52, 0.42, "flat"))
    lines.append(sloped_slab_loft("m_roof_s", -4.85, 4.85, 0.25, 4.05, 4.35, 2.96, 0.09))
    parts.append(("roof_s", "m_roof_s", "poiesis:community_grounds#roof_s", roof_euc, 0.52, 0.42, "flat"))
    add_box("ridge_cap", -4.88, 4.88, 4.40, 4.50, 0.16, 0.38, [0.16, 0.22, 0.19, 1.0], 0.48, 0.48)

    # Rooftop community microgrid solar PV array (north-facing slope)
    for p in range(4):
        px0 = -3.40 + p * 1.78
        px1 = px0 + 1.56
        lines.append(sloped_slab_loft(f"m_pv_{p}", px0, px1, -2.55, -0.35, 3.44, 4.18, 0.04))
        parts.append((f"pv_{p}", f"m_pv_{p}", f"poiesis:community_grounds#pv_{p}", solar, 0.15, 0.28, "flat"))

    # Long communal sharing table on verandah
    add_box("table_top", 1.75, 3.75, 0.96, 1.04, 1.95, 2.95, deck_timber, 0.70, 0.02)
    add_box("bench_l",   1.75, 3.75, 0.64, 0.71, 1.58, 1.88, post_timber, 0.76, 0.02)
    add_box("bench_r",   1.75, 3.75, 0.64, 0.71, 3.02, 3.32, post_timber, 0.76, 0.02)

    # Corrugated rainwater tank beside east wall
    lines.append(cyl_loft("m_hall_tank", 5.25, -1.40, 0.92, 0.04, 2.35, 16))
    parts.append(("hall_tank", "m_hall_tank", "poiesis:community_grounds#hall_tank", galv, 0.45, 0.65, "smooth"))

    part_strs = [
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], roughness: {r:.2f}, metallic: {m:.2f}, shading: "{sh}" }}'
        for k, v, sid, c, r, m, sh in parts
    ]
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append('    title: "Community Grounds — Gathering Pavilion & Commons Hall",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append('let mut asset = {files: [{key: "community-grounds-hall.10d", resource: assembly.container_10d}]};')
    return "\n".join(lines) + "\n"


def build_community_grounds_garden() -> str:
    lines = [
        'requires [capability("capability.invoke")];',
        "// Community Grounds — Shared Rainwater Tank, Raised Edible Garden Beds & Powered Bay Bollard",
        "// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
    ]
    parts: list[tuple[str, str, str, list[float], float, float, str]] = []

    def add_box(key: str, x0: float, x1: float, y0: float, y1: float, z0: float, z1: float, col: list[float], rough: float = 0.78, met: float = 0.04):
        var = f"m_{key}"
        lines.append(box_loft(var, x0, x1, y0, y1, z0, z1))
        parts.append((key, var, f"poiesis:community_garden#{key}", col, rough, met, "flat"))

    timber = [0.46, 0.30, 0.17, 1.0]
    soil = [0.28, 0.20, 0.14, 1.0]
    leaf_green = [0.24, 0.44, 0.22, 1.0]
    herb_sage = [0.34, 0.49, 0.32, 1.0]
    lavender = [0.48, 0.38, 0.62, 1.0]
    tank_green = [0.22, 0.33, 0.26, 1.0]
    stone = [0.58, 0.54, 0.48, 1.0]
    bollard = [0.20, 0.24, 0.26, 1.0]

    # Raised rainwater tank on timber stand
    add_box("tank_stand", -4.20, -2.20, 0.00, 0.65, -1.00, 1.00, timber, 0.80, 0.02)
    lines.append(cyl_loft("m_water_tank", -3.20, 0.00, 0.95, 0.65, 2.75, 16))
    parts.append(("water_tank", "m_water_tank", "poiesis:community_garden#water_tank", tank_green, 0.50, 0.40, "smooth"))

    # 3 Raised Spotted-Gum Edible & Native Herb Beds
    for b_idx, (bx, bz, foliage) in enumerate([
        (-0.50, -1.40, leaf_green),
        ( 2.10, -1.40, herb_sage),
        ( 0.80,  1.35, lavender),
    ]):
        add_box(f"bed_frame_{b_idx}", bx - 1.05, bx + 1.05, 0.00, 0.56, bz - 0.62, bz + 0.62, timber, 0.80, 0.02)
        add_box(f"bed_soil_{b_idx}",  bx - 0.95, bx + 0.95, 0.50, 0.58, bz - 0.52, bz + 0.52, soil, 0.94, 0.0)
        # Sculpted plant mounds inside each raised bed
        for m_idx, ox in enumerate([-0.55, 0.0, 0.55]):
            lines.append(ellipse_tube_loft(
                f"m_plant_{b_idx}_{m_idx}",
                [
                    (bx + ox, 0.56, bz, 0.16, 0.16),
                    (bx + ox, 0.76, bz, 0.28, 0.26),
                    (bx + ox, 0.94, bz, 0.18, 0.18),
                    (bx + ox, 1.04, bz, 0.05, 0.05),
                ],
                sides=8,
            ))
            parts.append((f"plant_{b_idx}_{m_idx}", f"m_plant_{b_idx}_{m_idx}", f"poiesis:community_garden#plant_{b_idx}_{m_idx}", foliage, 0.84, 0.01, "smooth"))

    # Stone gathering circle hearth + 4 low sandstone seating blocks
    lines.append(cyl_loft("m_hearth", 4.60, 0.20, 0.72, 0.00, 0.24, 12))
    parts.append(("hearth", "m_hearth", "poiesis:community_garden#hearth", stone, 0.88, 0.0, "flat"))
    for s_idx, ang_deg in enumerate([0, 90, 180, 270]):
        a = math.radians(ang_deg + 25)
        sx = 4.60 + 2.15 * math.cos(a)
        sz = 0.20 + 2.15 * math.sin(a)
        add_box(f"seat_{s_idx}", sx - 0.52, sx + 0.52, 0.00, 0.44, sz - 0.24, sz + 0.24, timber, 0.78, 0.02)

    # Powered camp bay service bollard (solar 240V + potable tap)
    add_box("power_bollard", -4.40, -4.12, 0.00, 1.18, 2.20, 2.48, bollard, 0.50, 0.55)
    add_box("bollard_cap",   -4.44, -4.08, 1.18, 1.26, 2.16, 2.52, [0.85, 0.65, 0.22, 1.0], 0.42, 0.25)

    part_strs = [
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], roughness: {r:.2f}, metallic: {m:.2f}, shading: "{sh}" }}'
        for k, v, sid, c, r, m, sh in parts
    ]
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append('    title: "Community Grounds — Rainwater Tank, Garden Beds & Gathering Circle",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append('let mut asset = {files: [{key: "community-grounds-garden.10d", resource: assembly.container_10d}]};')
    return "\n".join(lines) + "\n"


def build_explorer_human(sex: str) -> str:
    """Build clean articulated LOD1 Male or Female Explorer (.10d), feet at y=0, facing +Z.

    Designed for crisp 19-bone SKL1 skinning (arms slightly abducted ~14 deg so torso & arm
    capsules separate cleanly with zero shoulder bleed!).
    """
    is_female = (sex == "female")
    stature = 1.66 if is_female else 1.78
    s = stature / 1.74  # proportion scale relative to 1.74 m canonical height

    # Natural Australian outdoor colourways
    skin = [0.76, 0.58, 0.46, 1.0] if is_female else [0.73, 0.54, 0.42, 1.0]
    hair = [0.22, 0.13, 0.08, 1.0] if is_female else [0.18, 0.14, 0.10, 1.0]
    shirt = [0.68, 0.34, 0.22, 1.0] if is_female else [0.28, 0.39, 0.29, 1.0]  # Terracotta vs Bush Sage
    trousers = [0.25, 0.28, 0.31, 1.0] if is_female else [0.46, 0.40, 0.30, 1.0]  # Slate vs Khaki
    boots = [0.26, 0.17, 0.11, 1.0]
    pack = [0.34, 0.28, 0.20, 1.0] if is_female else [0.24, 0.27, 0.22, 1.0]
    collar = [0.85, 0.80, 0.70, 1.0]

    hip_w = 0.105 * s if is_female else 0.098 * s
    sh_w = 0.185 * s if is_female else 0.215 * s
    waist_rx = 0.125 * s if is_female else 0.148 * s
    chest_rx = 0.155 * s if is_female else 0.182 * s
    chest_rz = 0.118 * s if is_female else 0.116 * s
    hip_rx = 0.168 * s if is_female else 0.158 * s

    lines = [
        'requires [capability("capability.invoke")];',
        f"// Webizen Playable Explorer ({sex.title()}) — Articulated LOD1 Human for SKL1 Rigging",
        "// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
    ]
    parts: list[tuple[str, str, str, list[float], float, float, str]] = []

    def add_tube(key: str, stations: list[tuple[float, float, float, float, float]], col: list[float], rough: float = 0.74, sides: int = 10):
        var = f"m_{key}"
        lines.append(ellipse_tube_loft(var, stations, sides=sides))
        parts.append((key, var, f"UBERON:homo_sapiens#{key}", col, rough, 0.02, "smooth"))

    # Pelvis & Upper/Lower Torso (shirt + trousers hip waistband)
    add_tube("pelvis_trousers", [
        (0.0, 0.84*s, 0.00, hip_rx*0.96, 0.105*s),
        (0.0, 0.93*s, 0.00, hip_rx,      0.112*s),
        (0.0, 1.01*s, 0.00, waist_rx*1.04, 0.098*s),
    ], trousers, 0.82, sides=12)

    add_tube("torso_shirt", [
        (0.0, 0.99*s, 0.00, waist_rx*1.03, 0.098*s),
        (0.0, 1.12*s, 0.00, waist_rx,      0.096*s),
        (0.0, 1.26*s, 0.012*s if is_female else 0.006*s, chest_rx, chest_rz),
        (0.0, 1.39*s, 0.00, sh_w*0.92,     0.105*s),
        (0.0, 1.44*s, 0.00, 0.082*s,       0.072*s),
    ], shirt, 0.78, sides=12)

    # Shirt collar ring
    add_tube("shirt_collar", [
        (0.0, 1.42*s, 0.005*s, 0.072*s, 0.068*s),
        (0.0, 1.46*s, 0.005*s, 0.062*s, 0.058*s),
    ], collar, 0.80, sides=10)

    # Neck & Head (facing +Z, sculpted chin/forehead/cranium)
    add_tube("neck", [
        (0.0, 1.44*s, 0.00, 0.052*s, 0.050*s),
        (0.0, 1.53*s, 0.005*s, 0.048*s, 0.048*s),
    ], skin, 0.66, sides=10)

    add_tube("head", [
        (0.0, 1.52*s, 0.015*s, 0.064*s, 0.074*s),
        (0.0, 1.58*s, 0.020*s, 0.078*s, 0.092*s),
        (0.0, 1.65*s, 0.012*s, 0.082*s, 0.098*s),
        (0.0, 1.71*s, 0.004*s, 0.072*s, 0.086*s),
        (0.0, 1.74*s, 0.000*s, 0.038*s, 0.044*s),
    ], skin, 0.62, sides=12)

    # Hair cap (+ ponytail for female)
    if is_female:
        add_tube("hair_crown", [
            (0.0, 1.58*s, -0.025*s, 0.084*s, 0.088*s),
            (0.0, 1.66*s, -0.010*s, 0.088*s, 0.102*s),
            (0.0, 1.725*s, -0.005*s, 0.076*s, 0.090*s),
            (0.0, 1.755*s, -0.005*s, 0.040*s, 0.045*s),
        ], hair, 0.72, sides=10)
        add_tube("hair_ponytail", [
            (0.0, 1.62*s, -0.095*s, 0.036*s, 0.034*s),
            (0.0, 1.52*s, -0.125*s, 0.044*s, 0.038*s),
            (0.0, 1.40*s, -0.118*s, 0.032*s, 0.028*s),
            (0.0, 1.32*s, -0.105*s, 0.014*s, 0.014*s),
        ], hair, 0.74, sides=8)
    else:
        add_tube("hair_short", [
            (0.0, 1.63*s, -0.012*s, 0.084*s, 0.096*s),
            (0.0, 1.70*s, -0.006*s, 0.080*s, 0.094*s),
            (0.0, 1.745*s, -0.002*s, 0.056*s, 0.066*s),
            (0.0, 1.762*s, 0.000*s, 0.028*s, 0.032*s),
        ], hair, 0.74, sides=10)

    # Compact Field Daypack on upper back
    lines.append(box_loft("m_daypack", -0.125*s, 0.125*s, 1.08*s, 1.39*s, -0.22*s, -0.105*s))
    parts.append(("daypack", "m_daypack", "poiesis:explorer#daypack", pack, 0.82, 0.04, "flat"))

    # Arms (Left +X, Right -X): slightly abducted so sleeves & hands rig cleanly
    for side, sign in [("l", 1.0), ("r", -1.0)]:
        sx = sign * (sh_w + 0.025*s)
        ex = sign * (sh_w + 0.075*s)
        wx = sign * (sh_w + 0.095*s)
        hx = sign * (sh_w + 0.102*s)
        arm_r = 0.044*s if is_female else 0.052*s
        # Upper arm sleeve
        add_tube(f"upper_arm_{side}", [
            (sx, 1.40*s, 0.00,  arm_r*1.12, arm_r*1.08),
            ((sx+ex)*0.5, 1.26*s, -0.005*s, arm_r, arm_r*0.96),
            (ex, 1.13*s, -0.010*s, arm_r*0.92, arm_r*0.90),
        ], shirt, 0.78, sides=8)
        # Forearm (rolled sleeve -> skin)
        add_tube(f"forearm_{side}", [
            (ex, 1.14*s, -0.010*s, arm_r*0.84, arm_r*0.82),
            ((ex+wx)*0.5, 1.00*s, 0.012*s, arm_r*0.74, arm_r*0.72),
            (wx, 0.88*s, 0.030*s, arm_r*0.64, arm_r*0.60),
        ], skin, 0.65, sides=8)
        # Hand
        add_tube(f"hand_{side}", [
            (wx, 0.88*s, 0.030*s, arm_r*0.62, arm_r*0.50),
            (hx, 0.80*s, 0.042*s, arm_r*0.66, arm_r*0.42),
            (hx, 0.75*s, 0.046*s, arm_r*0.42, arm_r*0.28),
        ], skin, 0.64, sides=8)

    # Legs (Left +X, Right -X): thighs, shins, and hiking boots planted cleanly at y = 0.0
    for side, sign in [("l", 1.0), ("r", -1.0)]:
        lx = sign * hip_w
        thigh_r = 0.074*s if is_female else 0.078*s
        knee_r = 0.055*s if is_female else 0.058*s
        ankle_r = 0.042*s if is_female else 0.045*s
        add_tube(f"leg_{side}", [
            (lx, 0.88*s,  0.000, thigh_r,     thigh_r*1.04),
            (lx, 0.68*s,  0.006*s, thigh_r*0.86, thigh_r*0.88),
            (lx, 0.48*s,  0.010*s, knee_r,      knee_r*1.02),
            (lx, 0.28*s, -0.005*s, knee_r*0.88, knee_r*0.92),
            (lx, 0.11*s, -0.008*s, ankle_r,     ankle_r*1.05),
        ], trousers, 0.82, sides=10)
        # Hiking boot (y = 0.00..0.13)
        add_tube(f"boot_{side}", [
            (lx, 0.000,   0.045*s, 0.052*s, 0.115*s),
            (lx, 0.055*s, 0.040*s, 0.054*s, 0.118*s),
            (lx, 0.125*s, 0.000,   0.046*s, 0.058*s),
        ], boots, 0.78, sides=8)

    part_strs = [
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], roughness: {r:.2f}, metallic: {m:.2f}, shading: "{sh}" }}'
        for k, v, sid, c, r, m, sh in parts
    ]
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append(f'    title: "Webizen Playable Explorer ({sex.title()}, LOD1)",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append(f'let mut asset = {{files: [{{key: "explorer-{sex}-v1.10d", resource: assembly.container_10d}}]}};')
    return "\n".join(lines) + "\n"


def main() -> None:
    recipes = {
        "community-grounds-hall.vibe": build_community_grounds_hall(),
        "community-grounds-garden.vibe": build_community_grounds_garden(),
        "explorer-male-v1.vibe": build_explorer_human("male"),
        "explorer-female-v1.vibe": build_explorer_human("female"),
    }
    for name, src in recipes.items():
        p = OUT / name
        p.write_text(src, encoding="utf-8")
        print(f"Wrote {p.name} ({len(src):,} chars)")


if __name__ == "__main__":
    main()
