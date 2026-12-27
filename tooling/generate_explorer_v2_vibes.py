#!/usr/bin/env python3
"""Generate improved Synth v2 .vibe recipes for Playable Male & Female Field Explorers.

Uses cubic Catmull-Rom organic lofting (`hypermedia.manifold.loft`), sculpted anatomical
deltoid shoulder bridges (zero shoulder gaps), organic facial/cranial silhouette, layered
hair/ponytail, rolled-sleeve bush field shirt with collar & cuffs, utility belt, contoured
daypack with curved chest straps, tapered outdoor trousers, and sculpted hiking boots.

Ready for 17-joint, 10-clip full-ROM `SKL1` rigging (`idle`, `walk`, `run`, `crouch`,
`crouch_walk`, `sit`, `jump`, `interact`, `wave`, `seated`).

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import math
from pathlib import Path

OUT = (Path(__file__).resolve().parents[0] / 'production/cotter-drive/synth-v2-vibes')
OUT.mkdir(parents=True, exist_ok=True)


def organic_loft(
    var: str,
    stations: list[tuple[float, float, float, float, float]],
    sides: int = 14,
    interp: str = "cubic",
    samples: int = 2,
    caps: bool = True,
    shape_fn=None,
) -> str:
    """Loft an organic closed mesh through vertical stations `(cx, cy, cz, rx, rz)`."""
    rings = []
    for st_idx, (cx, cy, cz, rx, rz) in enumerate(stations):
        pts = []
        for i in range(sides):
            ang = 2.0 * math.pi * i / sides
            ca, sa = math.cos(ang), math.sin(ang)
            if shape_fn is not None:
                dx, dz = shape_fn(st_idx, ang, rx, rz)
            else:
                dx, dz = rx * ca, rz * sa
            pts.append(f"[{cx + dx:.4f},{cy:.4f},{cz + dz:.4f}]")
        rings.append("[" + ",".join(pts) + "]")
    # cubic interpolation requires >= 3 stations
    use_interp = interp if len(stations) >= 3 else "linear"
    use_samples = samples if use_interp == "cubic" else 1
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f'    sections: [\n        ' + ",\n        ".join(rings) + "\n    ],\n"
        f'    interpolation: "{use_interp}", samples: {use_samples}, caps: {"true" if caps else "false"}\n'
        f"}});"
    )


def sphere_loft(
    var: str,
    cx: float,
    cy: float,
    cz: float,
    rx: float,
    ry: float,
    rz: float,
    rings_n: int = 7,
    sides: int = 12,
) -> str:
    """Create a smooth organic ellipsoid via multi-ring loft."""
    stations = []
    for k in range(rings_n):
        t = -0.96 + 1.92 * (k / (rings_n - 1))
        y = cy + ry * t
        r = math.sqrt(max(0.02, 1.0 - t * t))
        stations.append((cx, y, cz, rx * r, rz * r))
    return organic_loft(var, stations, sides=sides, interp="linear", samples=1, caps=True)


def swept_limb_loft(
    var: str,
    joints: list[tuple[float, float, float, float, float]],
    sides: int = 12,
    interp: str = "cubic",
    samples: int = 2,
) -> str:
    """Loft an arm/strap along a 3D spine `(x, y, z, r_side, r_front)` with rings perpendicular to tangent."""
    n = len(joints)
    rings = []
    for idx, (px, py, pz, r1, r2) in enumerate(joints):
        if idx == 0:
            tx, ty, tz = joints[1][0] - px, joints[1][1] - py, joints[1][2] - pz
        elif idx == n - 1:
            tx, ty, tz = px - joints[idx - 1][0], py - joints[idx - 1][1], pz - joints[idx - 1][2]
        else:
            tx = joints[idx + 1][0] - joints[idx - 1][0]
            ty = joints[idx + 1][1] - joints[idx - 1][1]
            tz = joints[idx + 1][2] - joints[idx - 1][2]
        tlen = math.sqrt(tx * tx + ty * ty + tz * tz) or 1.0
        tx, ty, tz = tx / tlen, ty / tlen, tz / tlen
        # Build orthonormal frame (u, v) perpendicular to tangent t using +Z reference
        ref = (0.0, 0.0, 1.0) if abs(tz) < 0.9 else (1.0, 0.0, 0.0)
        # u = normalize(ref x t)
        ux = ref[1] * tz - ref[2] * ty
        uy = ref[2] * tx - ref[0] * tz
        uz = ref[0] * ty - ref[1] * tx
        ulen = math.sqrt(ux * ux + uy * uy + uz * uz) or 1.0
        ux, uy, uz = ux / ulen, uy / ulen, uz / ulen
        # v = t x u
        vx = ty * uz - tz * uy
        vy = tz * ux - tx * uz
        vz = tx * uy - ty * ux
        pts = []
        for i in range(sides):
            ang = 2.0 * math.pi * i / sides
            ca, sa = math.cos(ang), math.sin(ang)
            x = px + r1 * ca * ux + r2 * sa * vx
            y = py + r1 * ca * uy + r2 * sa * vy
            z = pz + r1 * ca * uz + r2 * sa * vz
            pts.append(f"[{x:.4f},{y:.4f},{z:.4f}]")
        rings.append("[" + ",".join(pts) + "]")
    use_interp = interp if len(joints) >= 3 else "linear"
    use_samples = samples if use_interp == "cubic" else 1
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f'    sections: [\n        ' + ",\n        ".join(rings) + "\n    ],\n"
        f'    interpolation: "{use_interp}", samples: {use_samples}, caps: true\n'
        f"}});"
    )


def build_explorer_v2(sex: str) -> str:
    is_female = (sex == "female")
    stature = 1.66 if is_female else 1.78
    s = stature / 1.74  # canonical proportion scale

    # Rich, natural Australian bushfield palette
    skin = [0.78, 0.60, 0.47, 1.0] if is_female else [0.74, 0.56, 0.43, 1.0]
    skin_warm = [0.72, 0.52, 0.40, 1.0]
    hair = [0.20, 0.12, 0.07, 1.0] if is_female else [0.16, 0.12, 0.08, 1.0]
    eye_dark = [0.10, 0.08, 0.07, 1.0]
    shirt = [0.68, 0.32, 0.20, 1.0] if is_female else [0.26, 0.39, 0.28, 1.0]       # Terracotta vs Bush Eucalyptus
    shirt_trim = [0.56, 0.25, 0.15, 1.0] if is_female else [0.20, 0.31, 0.22, 1.0]
    under_tee = [0.87, 0.82, 0.72, 1.0]                                             # Warm Cream Henley
    belt_leather = [0.24, 0.15, 0.09, 1.0]
    buckle_brass = [0.74, 0.58, 0.26, 1.0]
    trousers = [0.23, 0.27, 0.30, 1.0] if is_female else [0.46, 0.40, 0.30, 1.0]    # Charcoal Slate vs Khaki
    boots_upper = [0.28, 0.18, 0.11, 1.0]
    boots_sole = [0.13, 0.11, 0.10, 1.0]
    pack_body = [0.35, 0.29, 0.21, 1.0] if is_female else [0.23, 0.28, 0.23, 1.0]
    pack_flap = [0.27, 0.21, 0.15, 1.0] if is_female else [0.18, 0.22, 0.18, 1.0]
    pack_strap = [0.19, 0.15, 0.11, 1.0]

    hip_w = 0.104 * s if is_female else 0.098 * s
    sh_w = 0.178 * s if is_female else 0.206 * s
    waist_rx = 0.122 * s if is_female else 0.146 * s
    chest_rx = 0.158 * s if is_female else 0.186 * s
    chest_rz = 0.118 * s if is_female else 0.116 * s
    hip_rx = 0.168 * s if is_female else 0.158 * s

    lines = [
        'requires [capability("capability.invoke")];',
        f"// Webizen Playable Explorer v2 ({sex.title()}) — Sculpted Seamless Organic Anatomy (Synth)",
        "// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
    ]
    parts: list[tuple[str, str, str, list[float], float, float, str]] = []

    def add_part(key: str, var: str, sid: str, col: list[float], rough: float, met: float = 0.02, sh: str = "smooth"):
        parts.append((key, var, sid, col, rough, met, sh))

    # 1. PELVIS & WAISTBAND (smooth anatomical hip-to-thigh wrap, zero shelf!)
    lines.append(organic_loft(
        "m_pelvis",
        [
            (0.0, 0.76 * s,  0.000,     hip_rx * 0.82, 0.094 * s),
            (0.0, 0.84 * s, -0.006 * s, hip_rx * 1.02, 0.114 * s),
            (0.0, 0.93 * s, -0.004 * s, hip_rx * 1.00, 0.112 * s),
            (0.0, 1.01 * s,  0.000,     waist_rx * 1.04, 0.098 * s),
        ],
        sides=16, interp="cubic", samples=2,
    ))
    add_part("pelvis_trousers", "m_pelvis", "UBERON:homo_sapiens#pelvis", trousers, 0.82)

    # 2. LEATHER BELT + BRASS BUCKLE
    lines.append(organic_loft(
        "m_belt",
        [
            (0.0, 0.992 * s, 0.000, waist_rx * 1.065, 0.102 * s),
            (0.0, 1.028 * s, 0.000, waist_rx * 1.060, 0.102 * s),
        ],
        sides=16, interp="linear", samples=1,
    ))
    add_part("belt", "m_belt", "poiesis:explorer#belt", belt_leather, 0.56, 0.06)

    lines.append(sphere_loft("m_buckle", 0.0, 1.010 * s, 0.102 * s, 0.024 * s, 0.019 * s, 0.010 * s, rings_n=5, sides=10))
    add_part("buckle", "m_buckle", "poiesis:explorer#buckle", buckle_brass, 0.32, 0.78)

    # 3. TORSO SHIRT — full anatomical ribcage + broad shoulder yoke + sloped trapezius
    #    Notice the shoulder station reaches `sh_w * 1.04` so deltoid caps merge SEAMLESSLY!
    def torso_shape(st_idx: int, ang: float, rx: float, rz: float):
        ca, sa = math.cos(ang), math.sin(ang)
        # Subtle anatomical flattening of front chest & spine groove at back
        z_mod = rz * sa
        if st_idx == 2 and is_female and sa > 0.15:
            # Subtle natural bust contour on front (+Z)
            z_mod += 0.018 * s * (sa ** 1.6) * (0.65 + 0.35 * abs(math.sin(2.0 * ang)))
        if st_idx >= 3 and sa < -0.2:
            # Slight upper back scapular fullness
            z_mod -= 0.006 * s * (-sa)
        return rx * ca, z_mod

    lines.append(organic_loft(
        "m_torso",
        [
            (0.0, 1.01 * s,  0.000, waist_rx * 1.04, 0.098 * s),
            (0.0, 1.13 * s,  0.002 * s, waist_rx * 0.98, 0.097 * s),
            (0.0, 1.26 * s,  0.008 * s, chest_rx, chest_rz),
            (0.0, 1.375 * s, 0.002 * s, sh_w * 1.03, 0.104 * s),
            (0.0, 1.425 * s, 0.000, sh_w * 0.68, 0.088 * s),
            (0.0, 1.455 * s, 0.000, 0.072 * s, 0.068 * s),
        ],
        sides=16, interp="cubic", samples=2, shape_fn=torso_shape,
    ))
    add_part("torso_shirt", "m_torso", "UBERON:homo_sapiens#torso", shirt, 0.78)

    # Shirt collar / henley V-neck trim
    lines.append(organic_loft(
        "m_collar",
        [
            (0.0, 1.425 * s, 0.006 * s, 0.076 * s, 0.073 * s),
            (0.0, 1.455 * s, 0.006 * s, 0.069 * s, 0.066 * s),
            (0.0, 1.475 * s, 0.004 * s, 0.058 * s, 0.056 * s),
        ],
        sides=14, interp="cubic", samples=2,
    ))
    add_part("shirt_collar", "m_collar", "poiesis:explorer#collar", under_tee, 0.80)

    # 4. NECK + SCULPTED ANATOMICAL HEAD & FACE
    lines.append(organic_loft(
        "m_neck",
        [
            (0.0, 1.455 * s, 0.002 * s, 0.054 * s, 0.052 * s),
            (0.0, 1.500 * s, 0.006 * s, 0.048 * s, 0.048 * s),
            (0.0, 1.545 * s, 0.010 * s, 0.050 * s, 0.052 * s),
        ],
        sides=14, interp="cubic", samples=2,
    ))
    add_part("neck", "m_neck", "UBERON:homo_sapiens#neck", skin, 0.64)

    def head_shape(st_idx: int, ang: float, rx: float, rz: float):
        ca, sa = math.cos(ang), math.sin(ang)
        x = rx * ca
        z = rz * sa
        # Taper front chin narrower on lower jaw stations
        if st_idx <= 1 and sa > 0.0:
            x *= 1.0 - 0.22 * sa
        # Subtle brow/cheek sculpting
        if st_idx == 2 and sa > 0.2:
            z += 0.006 * s * (sa ** 2)
        return x, z

    lines.append(organic_loft(
        "m_head",
        [
            (0.0, 1.525 * s, 0.022 * s, 0.046 * s, 0.058 * s),  # chin
            (0.0, 1.565 * s, 0.018 * s, 0.066 * s, 0.082 * s),  # jaw / mouth
            (0.0, 1.615 * s, 0.014 * s, 0.076 * s, 0.094 * s),  # cheeks / nose level
            (0.0, 1.665 * s, 0.008 * s, 0.080 * s, 0.099 * s),  # forehead / cranium
            (0.0, 1.718 * s, 0.002 * s, 0.070 * s, 0.087 * s),  # upper skull
            (0.0, 1.750 * s, 0.000 * s, 0.032 * s, 0.038 * s),  # crown
        ],
        sides=16, interp="cubic", samples=2, shape_fn=head_shape,
    ))
    add_part("head", "m_head", "UBERON:homo_sapiens#head", skin, 0.60)

    # Sculpted nose bridge, ears, dark eyes & brows (cleanly proud of facial surface)
    lines.append(sphere_loft("m_nose", 0.0, 1.616 * s, 0.112 * s, 0.011 * s, 0.017 * s, 0.014 * s, rings_n=5, sides=8))
    add_part("nose", "m_nose", "UBERON:homo_sapiens#nose", skin_warm, 0.62)

    for side, sign in [("l", 1.0), ("r", -1.0)]:
        lines.append(sphere_loft(
            f"m_ear_{side}",
            sign * 0.078 * s, 1.622 * s, 0.004 * s,
            0.011 * s, 0.024 * s, 0.015 * s, rings_n=5, sides=8,
        ))
        add_part(f"ear_{side}", f"m_ear_{side}", f"UBERON:homo_sapiens#ear_{side}", skin_warm, 0.64)

        lines.append(sphere_loft(
            f"m_eye_{side}",
            sign * 0.027 * s, 1.638 * s, 0.105 * s,
            0.009 * s, 0.007 * s, 0.007 * s, rings_n=5, sides=8,
        ))
        add_part(f"eye_{side}", f"m_eye_{side}", f"UBERON:homo_sapiens#eye_{side}", eye_dark, 0.18, 0.05)

        lines.append(sphere_loft(
            f"m_brow_{side}",
            sign * 0.028 * s, 1.653 * s, 0.105 * s,
            0.015 * s, 0.0038 * s, 0.006 * s, rings_n=5, sides=8,
        ))
        add_part(f"brow_{side}", f"m_brow_{side}", f"UBERON:homo_sapiens#brow_{side}", hair, 0.72)

    # 5. LAYERED HAIR (+ flowing sculpted ponytail for Female)
    if is_female:
        lines.append(organic_loft(
            "m_hair_crown",
            [
                (0.0, 1.565 * s, -0.026 * s, 0.084 * s, 0.086 * s),
                (0.0, 1.635 * s, -0.014 * s, 0.089 * s, 0.103 * s),
                (0.0, 1.700 * s, -0.006 * s, 0.086 * s, 0.103 * s),
                (0.0, 1.745 * s, -0.004 * s, 0.068 * s, 0.082 * s),
                (0.0, 1.768 * s, -0.004 * s, 0.032 * s, 0.038 * s),
            ],
            sides=14, interp="cubic", samples=2,
        ))
        add_part("hair_crown", "m_hair_crown", "UBERON:homo_sapiens#hair", hair, 0.70)

        lines.append(swept_limb_loft(
            "m_ponytail",
            [
                (0.0, 1.625 * s, -0.095 * s, 0.034 * s, 0.030 * s),
                (0.0, 1.560 * s, -0.130 * s, 0.044 * s, 0.036 * s),
                (0.0, 1.465 * s, -0.132 * s, 0.038 * s, 0.030 * s),
                (0.0, 1.375 * s, -0.118 * s, 0.024 * s, 0.020 * s),
                (0.0, 1.320 * s, -0.108 * s, 0.010 * s, 0.010 * s),
            ],
            sides=10, interp="cubic", samples=2,
        ))
        add_part("hair_ponytail", "m_ponytail", "UBERON:homo_sapiens#ponytail", hair, 0.72)
    else:
        lines.append(organic_loft(
            "m_hair_short",
            [
                (0.0, 1.620 * s, -0.018 * s, 0.083 * s, 0.092 * s),
                (0.0, 1.680 * s, -0.008 * s, 0.085 * s, 0.101 * s),
                (0.0, 1.732 * s, -0.003 * s, 0.075 * s, 0.090 * s),
                (0.0, 1.762 * s,  0.000 * s, 0.048 * s, 0.056 * s),
                (0.0, 1.775 * s,  0.002 * s, 0.020 * s, 0.024 * s),
            ],
            sides=14, interp="cubic", samples=2,
        ))
        add_part("hair_short", "m_hair_short", "UBERON:homo_sapiens#hair", hair, 0.72)

    # 6. CONTOURED FIELD DAYPACK + TOP FLAP + CURVED SHOULDER STRAPS
    lines.append(organic_loft(
        "m_daypack",
        [
            (0.0, 1.07 * s, -0.155 * s, 0.118 * s, 0.062 * s),
            (0.0, 1.18 * s, -0.168 * s, 0.132 * s, 0.072 * s),
            (0.0, 1.31 * s, -0.160 * s, 0.125 * s, 0.066 * s),
            (0.0, 1.39 * s, -0.140 * s, 0.102 * s, 0.048 * s),
        ],
        sides=12, interp="cubic", samples=2,
    ))
    add_part("daypack", "m_daypack", "poiesis:explorer#daypack", pack_body, 0.84)

    lines.append(organic_loft(
        "m_daypack_flap",
        [
            (0.0, 1.32 * s, -0.175 * s, 0.128 * s, 0.058 * s),
            (0.0, 1.385 * s, -0.162 * s, 0.120 * s, 0.054 * s),
            (0.0, 1.415 * s, -0.138 * s, 0.094 * s, 0.038 * s),
        ],
        sides=12, interp="cubic", samples=2,
    ))
    add_part("daypack_flap", "m_daypack_flap", "poiesis:explorer#daypack_flap", pack_flap, 0.80)

    for side, sign in [("l", 1.0), ("r", -1.0)]:
        sx_strap = sign * (sh_w * 0.58)
        front_chest_z = chest_rz + (0.024 * s if is_female else 0.016 * s)
        lines.append(swept_limb_loft(
            f"m_strap_{side}",
            [
                (sx_strap * 0.90, 1.36 * s, -0.125 * s, 0.018 * s, 0.008 * s),
                (sx_strap * 0.95, 1.425 * s, 0.008 * s, 0.019 * s, 0.009 * s),
                (sx_strap * 0.94, 1.31 * s,  front_chest_z, 0.018 * s, 0.008 * s),
                (sx_strap * 0.98, 1.15 * s,  0.106 * s, 0.017 * s, 0.008 * s),
                (sx_strap * 1.12, 1.08 * s,  0.025 * s, 0.015 * s, 0.007 * s),
                (sx_strap * 1.02, 1.09 * s, -0.115 * s, 0.015 * s, 0.007 * s),
            ],
            sides=8, interp="cubic", samples=2,
        ))
        add_part(f"strap_{side}", f"m_strap_{side}", f"poiesis:explorer#strap_{side}", pack_strap, 0.82)

    # 7. SEAMLESS NATURAL DELTOID SHOULDERS + SCULPTED ARMS, ROLLED CUFFS & HANDS
    for side, sign in [("l", 1.0), ("r", -1.0)]:
        arm_r = 0.044 * s if is_female else 0.051 * s
        # Natural tapered deltoid seated flush into shoulder slope (zero puffed bulge, zero gap!)
        sh_x = sign * (sh_w - 0.004 * s)
        sh_y = 1.358 * s
        lines.append(sphere_loft(
            f"m_deltoid_{side}",
            sh_x, sh_y, 0.000,
            arm_r * 1.04, arm_r * 1.04, arm_r * 1.02,
            rings_n=7, sides=12,
        ))
        add_part(f"deltoid_{side}", f"m_deltoid_{side}", f"UBERON:homo_sapiens#deltoid_{side}", shirt, 0.78)

        # Smooth swept upper arm sleeve emerging directly from inside deltoid
        ex = sign * (sh_w + 0.048 * s)
        wx = sign * (sh_w + 0.068 * s)
        hx = sign * (sh_w + 0.074 * s)
        lines.append(swept_limb_loft(
            f"m_upper_arm_{side}",
            [
                (sign * (sh_w - 0.010 * s), 1.362 * s,  0.000,     arm_r * 1.04, arm_r * 1.02),
                (sign * (sh_w + 0.015 * s), 1.288 * s, -0.004 * s, arm_r * 1.00, arm_r * 0.98),
                (sign * (sh_w + 0.034 * s), 1.205 * s, -0.008 * s, arm_r * 0.95, arm_r * 0.93),
                (ex,                        1.135 * s, -0.010 * s, arm_r * 0.94, arm_r * 0.92),
            ],
            sides=12, interp="cubic", samples=2,
        ))
        add_part(f"upper_arm_{side}", f"m_upper_arm_{side}", f"UBERON:homo_sapiens#upper_arm_{side}", shirt, 0.78)

        # Rolled sleeve cuff ring right above elbow
        lines.append(sphere_loft(
            f"m_cuff_{side}",
            ex, 1.140 * s, -0.010 * s,
            arm_r * 1.02, 0.022 * s, arm_r * 1.00,
            rings_n=5, sides=10,
        ))
        add_part(f"cuff_{side}", f"m_cuff_{side}", f"poiesis:explorer#cuff_{side}", shirt_trim, 0.80)

        # Forearm (natural taper from elbow muscle belly down to wrist)
        lines.append(swept_limb_loft(
            f"m_forearm_{side}",
            [
                (ex,                        1.145 * s, -0.010 * s, arm_r * 0.84, arm_r * 0.82),
                ((ex + wx) * 0.5,           1.015 * s,  0.012 * s, arm_r * 0.78, arm_r * 0.75),
                (wx,                        0.890 * s,  0.034 * s, arm_r * 0.62, arm_r * 0.56),
            ],
            sides=12, interp="cubic", samples=2,
        ))
        add_part(f"forearm_{side}", f"m_forearm_{side}", f"UBERON:homo_sapiens#forearm_{side}", skin, 0.64)

        # Sculpted hand (palm + tapered fingers + thumb)
        lines.append(swept_limb_loft(
            f"m_hand_{side}",
            [
                (wx, 0.892 * s, 0.034 * s, arm_r * 0.58, arm_r * 0.44),
                (hx, 0.825 * s, 0.044 * s, arm_r * 0.70, arm_r * 0.36),
                (hx, 0.768 * s, 0.048 * s, arm_r * 0.52, arm_r * 0.24),
                (hx, 0.742 * s, 0.050 * s, arm_r * 0.24, arm_r * 0.14),
            ],
            sides=10, interp="cubic", samples=2,
        ))
        add_part(f"hand_{side}", f"m_hand_{side}", f"UBERON:homo_sapiens#hand_{side}", skin, 0.62)

    # 8. ANATOMICAL LEGS (hips -> quads -> knee -> calf -> ankle) + SCULPTED HIKING BOOTS
    for side, sign in [("l", 1.0), ("r", -1.0)]:
        lx = sign * hip_w
        thigh_r = 0.078 * s if is_female else 0.082 * s
        knee_r = 0.057 * s if is_female else 0.060 * s
        calf_r = 0.056 * s if is_female else 0.060 * s
        ankle_r = 0.043 * s if is_female else 0.046 * s

        lines.append(organic_loft(
            f"m_leg_{side}",
            [
                (lx * 0.82, 0.91 * s,  0.000,     thigh_r * 0.76, thigh_r * 0.84),
                (lx * 0.94, 0.81 * s,  0.002 * s, thigh_r * 0.94, thigh_r * 1.00),
                (lx,        0.68 * s,  0.008 * s, thigh_r * 0.88, thigh_r * 0.92),
                (lx,        0.50 * s,  0.012 * s, knee_r,         knee_r * 1.04),
                (lx,        0.34 * s, -0.008 * s, calf_r,         calf_r * 1.06),
                (lx,        0.16 * s, -0.006 * s, ankle_r * 1.06, ankle_r * 1.08),
                (lx,        0.10 * s, -0.004 * s, ankle_r,        ankle_r * 1.04),
            ],
            sides=14, interp="cubic", samples=2,
        ))
        add_part(f"leg_{side}", f"m_leg_{side}", f"UBERON:homo_sapiens#leg_{side}", trousers, 0.82)

        # Boot rubber sole + leather boot upper with sculpted toe box
        lines.append(organic_loft(
            f"m_boot_sole_{side}",
            [
                (lx, 0.000,     0.046 * s, 0.052 * s, 0.122 * s),
                (lx, 0.026 * s, 0.044 * s, 0.054 * s, 0.124 * s),
            ],
            sides=12, interp="linear", samples=1,
        ))
        add_part(f"boot_sole_{side}", f"m_boot_sole_{side}", f"poiesis:explorer#boot_sole_{side}", boots_sole, 0.90)

        lines.append(organic_loft(
            f"m_boot_upper_{side}",
            [
                (lx, 0.024 * s, 0.044 * s, 0.051 * s, 0.118 * s),
                (lx, 0.064 * s, 0.036 * s, 0.049 * s, 0.104 * s),
                (lx, 0.108 * s, 0.006 * s, 0.047 * s, 0.062 * s),
                (lx, 0.138 * s, -0.002 * s, 0.046 * s, 0.054 * s),
            ],
            sides=12, interp="cubic", samples=2,
        ))
        add_part(f"boot_upper_{side}", f"m_boot_upper_{side}", f"poiesis:explorer#boot_upper_{side}", boots_upper, 0.72)

    part_strs = [
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], roughness: {r:.2f}, metallic: {m:.2f}, shading: "{sh}" }}'
        for k, v, sid, c, r, m, sh in parts
    ]
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append(f'    title: "Webizen Playable Explorer v2 ({sex.title()}, Organic Seamless Anatomy)",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append(f'let mut asset = {{files: [{{key: "explorer-{sex}-v2.10d", resource: assembly.container_10d}}]}};')
    return "\n".join(lines) + "\n"


def main() -> None:
    for sex in ("male", "female"):
        src = build_explorer_v2(sex)
        p = OUT / f"explorer-{sex}-v2.vibe"
        p.write_text(src, encoding="utf-8")
        print(f"Wrote {p} ({len(src):,} chars)")


if __name__ == "__main__":
    main()
