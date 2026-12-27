#!/usr/bin/env python3
"""Generate Synth .vibe recipes for Webizen Playable Characters:
- Default Male (`explorer-male-v3.vibe`): Tim — 48-year-old adult male (~1.85 m, solid/fuller build),
  blue eyes, longer collar-length dark-brown hair, short jawline beard stubble & moustache,
  untucked relaxed olive camp shirt, knee-length khaki cargo shorts, bare calves, and
  Australian leather Y-strap thong sandals (matching `field-studio-operator.vibe` self-description).
- Selectable Female (`explorer-female-v3.vibe`): Sculpted female field explorer (1.66 m).

Ready for 17-joint, 10-clip `SKL1` rigging via `fauna_skl1_rigger.rs`.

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
    sides: int = 24,
    interp: str = "cubic",
    samples: int = 3,
    caps: bool = True,
    shape_fn=None,
) -> str:
    """Loft a smooth organic closed mesh through vertical stations `(cx, cy, cz, rx, rz)` (`cy` ascending!)."""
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
    use_interp = interp if len(stations) >= 3 else "linear"
    use_samples = samples if use_interp == "cubic" else 1
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f'    sections: [\n        ' + ",\n        ".join(rings) + "\n    ],\n"
        f'    interpolation: "{use_interp}", samples: {use_samples}, caps: {"true" if caps else "false"}\n'
        f"}});"
    )


def ellipsoid_loft(
    var: str,
    cx: float,
    cy: float,
    cz: float,
    rx: float,
    ry: float,
    rz: float,
    rings_n: int = 7,
    sides: int = 16,
) -> str:
    """Create a smooth cubic-interpolated organic ellipsoid (`cy` ascending)."""
    stations = []
    for k in range(rings_n):
        t = -0.95 + 1.90 * (k / (rings_n - 1))
        y = cy + ry * t
        r = math.sqrt(max(0.03, 1.0 - t * t))
        stations.append((cx, y, cz, rx * r, rz * r))
    return organic_loft(var, stations, sides=sides, interp="cubic", samples=2, caps=True)


def swept_limb_loft(
    var: str,
    joints: list[tuple[float, float, float, float, float]],
    sides: int = 18,
    interp: str = "cubic",
    samples: int = 3,
) -> str:
    """Loft a smooth limb/digit/strap along a 3D spine `(x, y, z, r_side, r_front)`."""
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
        ref = (0.0, 0.0, 1.0) if abs(tz) < 0.9 else (1.0, 0.0, 0.0)
        ux = ref[1] * tz - ref[2] * ty
        uy = ref[2] * tx - ref[0] * tz
        uz = ref[0] * ty - ref[1] * tx
        ulen = math.sqrt(ux * ux + uy * uy + uz * uz) or 1.0
        ux, uy, uz = ux / ulen, uy / ulen, uz / ulen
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


def build_tim_male_v4() -> str:
    """Default Male Character (`Tim`):
    48-year-old adult male, ~1.85 m standing, solid fuller build, blue eyes,
    longer dark-brown hair, short facial stubble & moustache, olive camp shirt,
    khaki cargo shorts, bare calves, and leather Y-strap thong sandals.
    """
    stature = 1.85
    s = stature / 1.74

    skin = [0.84, 0.68, 0.56, 1.0]
    skin_warm = [0.78, 0.60, 0.49, 1.0]
    lip_col = [0.68, 0.47, 0.42, 1.0]
    sclera_col = [0.95, 0.94, 0.92, 1.0]
    iris_col = [0.22, 0.42, 0.64, 1.0]  # Blue eyes
    pupil_col = [0.06, 0.06, 0.08, 1.0]
    hair = [0.18, 0.11, 0.07, 1.0]      # Longer dark-brown hair
    stubble = [0.23, 0.15, 0.10, 1.0]   # Short dark-brown facial stubble

    olive_shirt = [0.42, 0.47, 0.31, 1.0]
    olive_trim = [0.34, 0.39, 0.25, 1.0]
    under_tee = [0.20, 0.22, 0.21, 1.0]
    khaki_shorts = [0.63, 0.56, 0.40, 1.0]
    khaki_pkt = [0.57, 0.50, 0.35, 1.0]
    sandal_sole = [0.30, 0.18, 0.11, 1.0]
    sandal_strap = [0.22, 0.13, 0.08, 1.0]
    watch_case = [0.15, 0.16, 0.18, 1.0]

    hip_w = 0.114 * s
    sh_w = 0.232 * s
    hip_rx = 0.206 * s
    abdomen_rx = 0.236 * s
    abdomen_rz = 0.168 * s
    chest_rx = 0.228 * s
    chest_rz = 0.148 * s

    lines = [
        'requires [capability("capability.invoke")];',
        "// Webizen Default Playable Male Character v4 (Tim) — High-Density Sculpted Character",
        "// 48yo adult male, ~1.85m, solid build, olive camp shirt, khaki cargo shorts, longer dark-brown hair, stubble, leather sandals",
        "// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
    ]
    parts: list[tuple[str, str, str, list[float], float, float, str]] = []

    def add_part(key: str, var: str, sid: str, col: list[float], rough: float, met: float = 0.02, sh: str = "smooth"):
        parts.append((key, var, sid, col, rough, met, sh))

    # 1. KHAKI CARGO SHORTS SEAT & YOKE (tucked cleanly inside untucked olive camp shirt hem!)
    lines.append(organic_loft(
        "m_pelvis",
        [
            (0.0, 0.785 * s,  0.002 * s, hip_rx * 0.90, 0.122 * s),
            (0.0, 0.845 * s,  0.004 * s, hip_rx * 0.97, 0.132 * s),
            (0.0, 0.905 * s,  0.006 * s, hip_rx * 0.98, 0.134 * s),
            (0.0, 0.955 * s,  0.008 * s, hip_rx * 0.95, 0.128 * s),
        ],
        sides=24, interp="cubic", samples=3,
    ))
    add_part("shorts_pelvis", "m_pelvis", "UBERON:homo_sapiens#pelvis", khaki_shorts, 0.78)

    # 2. UNTUCKED OLIVE CAMP SHIRT OVER SOLID 48YO BUILD & FULLER ABDOMEN (`0.890..1.448 * s`)
    def tim_torso_shape(st_idx: int, ang: float, rx: float, rz: float):
        ca, sa = math.cos(ang), math.sin(ang)
        x = rx * ca
        z = rz * sa
        # Realistic anterior abdomen fullness on stations 0..3 (+Z) while keeping lumbar back natural (-Z)
        if st_idx in (0, 1, 2, 3) and sa > 0.0:
            belly_w = [0.018, 0.040, 0.032, 0.014][st_idx]
            z += belly_w * s * (sa ** 1.35)
        elif st_idx in (1, 2, 3) and sa < -0.15:
            z += 0.012 * s * (-sa)  # flatter natural lower/mid back
        if st_idx == 3 and sa > 0.15:
            z += 0.008 * s * (sa ** 1.6) * (0.78 + 0.22 * abs(math.sin(2.0 * ang)))
        return x, z

    lines.append(organic_loft(
        "m_torso",
        [
            (0.0, 0.892 * s, 0.008 * s, hip_rx * 1.07,  0.148 * s),  # 0: untucked olive shirt hem
            (0.0, 1.025 * s, 0.014 * s, abdomen_rx,     abdomen_rz), # 1: fuller lower abdomen
            (0.0, 1.145 * s, 0.012 * s, 0.232 * s,      0.160 * s),  # 2: upper abdomen / ribs
            (0.0, 1.262 * s, 0.008 * s, chest_rx,       chest_rz),   # 3: broad chest
            (0.0, 1.364 * s, 0.002 * s, sh_w * 1.01,    0.122 * s),  # 4: broad shoulder yoke
            (0.0, 1.418 * s, 0.000,     sh_w * 0.64,    0.092 * s),  # 5: trapezius slope
            (0.0, 1.448 * s, 0.002 * s, 0.072 * s,      0.068 * s),  # 6: neck base
        ],
        sides=24, interp="cubic", samples=3, shape_fn=tim_torso_shape,
    ))
    add_part("olive_camp_shirt", "m_torso", "UBERON:homo_sapiens#torso", olive_shirt, 0.74)

    # Dark charcoal crew tee inside open olive camp collar
    lines.append(organic_loft(
        "m_under_tee",
        [
            (0.0, 1.426 * s, 0.008 * s, 0.072 * s, 0.070 * s),
            (0.0, 1.446 * s, 0.007 * s, 0.066 * s, 0.065 * s),
            (0.0, 1.460 * s, 0.006 * s, 0.062 * s, 0.060 * s),
        ],
        sides=20, interp="cubic", samples=2,
    ))
    add_part("under_tee", "m_under_tee", "poiesis:explorer#under_tee", under_tee, 0.84)

    def collar_shape(_st_idx: int, ang: float, rx: float, rz: float):
        ca, sa = math.cos(ang), math.sin(ang)
        pinch = 1.0 - 0.11 * max(0.0, sa - 0.62) / 0.38
        return rx * ca * pinch, rz * sa * pinch

    lines.append(organic_loft(
        "m_collar_band",
        [
            (0.0, 1.418 * s, 0.002 * s, 0.092 * s, 0.086 * s),
            (0.0, 1.448 * s, 0.001 * s, 0.085 * s, 0.080 * s),
            (0.0, 1.470 * s, 0.000,     0.079 * s, 0.074 * s),
        ],
        sides=22, interp="cubic", samples=2, shape_fn=collar_shape,
    ))
    add_part("collar_band", "m_collar_band", "poiesis:explorer#collar", olive_trim, 0.76)

    # Center button placket curving cleanly outside the fuller olive camp shirt front
    lines.append(swept_limb_loft(
        "m_placket",
        [
            (0.0, 0.905 * s, 0.178 * s, 0.012 * s, 0.0045 * s),
            (0.0, 1.025 * s, 0.226 * s, 0.012 * s, 0.0048 * s),
            (0.0, 1.145 * s, 0.208 * s, 0.012 * s, 0.0048 * s),
            (0.0, 1.262 * s, 0.182 * s, 0.012 * s, 0.0048 * s),
            (0.0, 1.364 * s, 0.128 * s, 0.011 * s, 0.0045 * s),
            (0.0, 1.426 * s, 0.089 * s, 0.010 * s, 0.0042 * s),
        ],
        sides=12, interp="cubic", samples=2,
    ))
    add_part("shirt_placket", "m_placket", "poiesis:explorer#placket", olive_trim, 0.76)

    # 3. STURDY NECK + 48YO CRANIOFACIAL HEAD + BLUE EYES + STUBBLE + LONGER DARK-BROWN HAIR
    lines.append(organic_loft(
        "m_neck",
        [
            (0.0, 1.458 * s, 0.004 * s, 0.060 * s, 0.058 * s),
            (0.0, 1.502 * s, 0.008 * s, 0.056 * s, 0.056 * s),
            (0.0, 1.546 * s, 0.012 * s, 0.058 * s, 0.060 * s),
        ],
        sides=20, interp="cubic", samples=2,
    ))
    add_part("neck", "m_neck", "UBERON:homo_sapiens#neck", skin, 0.60)

    def tim_head_shape(st_idx: int, ang: float, rx: float, rz: float):
        ca, sa = math.cos(ang), math.sin(ang)
        x = rx * ca
        z = rz * sa
        if st_idx <= 2 and sa > 0.0:
            taper = 0.17 * (1.0 - 0.35 * st_idx)
            x *= 1.0 - taper * (sa ** 1.3)
        if st_idx == 3 and sa > 0.15:
            cheek = math.exp(-((abs(ang - math.pi * 0.5) - 0.62) ** 2) / 0.18)
            x *= 1.0 + 0.048 * cheek
            z += 0.004 * s * cheek
        if st_idx == 4 and sa > 0.55:
            z -= 0.0045 * s * ((sa - 0.55) / 0.45)
        if st_idx == 5 and sa > 0.55:
            z += 0.006 * s * ((sa - 0.55) / 0.45)
        return x, z

    lines.append(organic_loft(
        "m_head",
        [
            (0.0, 1.524 * s, 0.026 * s, 0.046 * s, 0.056 * s),  # 0: chin
            (0.0, 1.552 * s, 0.021 * s, 0.065 * s, 0.080 * s),  # 1: fuller adult jaw
            (0.0, 1.582 * s, 0.017 * s, 0.074 * s, 0.090 * s),  # 2: maxilla / mouth
            (0.0, 1.614 * s, 0.013 * s, 0.079 * s, 0.095 * s),  # 3: cheekbones
            (0.0, 1.642 * s, 0.010 * s, 0.080 * s, 0.097 * s),  # 4: orbital sockets
            (0.0, 1.670 * s, 0.008 * s, 0.081 * s, 0.100 * s),  # 5: brow / forehead
            (0.0, 1.708 * s, 0.003 * s, 0.077 * s, 0.094 * s),  # 6: upper cranium
            (0.0, 1.740 * s, 0.000,     0.056 * s, 0.070 * s),  # 7: crown
            (0.0, 1.756 * s, -0.002 * s, 0.024 * s, 0.030 * s), # 8: apex
        ],
        sides=24, interp="cubic", samples=3, shape_fn=tim_head_shape,
    ))
    add_part("head", "m_head", "UBERON:homo_sapiens#head", skin, 0.56)

    # Sculpted nose
    lines.append(swept_limb_loft(
        "m_nose",
        [
            (0.0, 1.646 * s, 0.102 * s, 0.0072 * s, 0.0060 * s),
            (0.0, 1.628 * s, 0.111 * s, 0.0090 * s, 0.0090 * s),
            (0.0, 1.609 * s, 0.118 * s, 0.0118 * s, 0.0112 * s),
            (0.0, 1.600 * s, 0.108 * s, 0.0145 * s, 0.0080 * s),
        ],
        sides=14, interp="cubic", samples=2,
    ))
    add_part("nose", "m_nose", "UBERON:homo_sapiens#nose", skin_warm, 0.58)

    # Lips
    lines.append(ellipsoid_loft("m_lips_upper", 0.0, 1.580 * s, 0.105 * s, 0.020 * s, 0.0042 * s, 0.0065 * s, rings_n=5, sides=12))
    add_part("lips_upper", "m_lips_upper", "UBERON:homo_sapiens#lips_upper", lip_col, 0.50)
    lines.append(ellipsoid_loft("m_lips_lower", 0.0, 1.572 * s, 0.103 * s, 0.018 * s, 0.0048 * s, 0.0068 * s, rings_n=5, sides=12))
    add_part("lips_lower", "m_lips_lower", "UBERON:homo_sapiens#lips_lower", lip_col, 0.48)

    # Short facial stubble: jawline strap + chin beard + moustache (proud of lower face, zero z-fighting!)
    lines.append(swept_limb_loft(
        "m_jaw_stubble",
        [
            (-0.079 * s, 1.620 * s, 0.016 * s, 0.0055 * s, 0.0095 * s),
            (-0.073 * s, 1.575 * s, 0.044 * s, 0.0065 * s, 0.0140 * s),
            (-0.054 * s, 1.546 * s, 0.075 * s, 0.0070 * s, 0.0155 * s),
            (-0.024 * s, 1.531 * s, 0.088 * s, 0.0075 * s, 0.0145 * s),
            ( 0.000,     1.527 * s, 0.092 * s, 0.0080 * s, 0.0150 * s),
            ( 0.024 * s, 1.531 * s, 0.088 * s, 0.0075 * s, 0.0145 * s),
            ( 0.054 * s, 1.546 * s, 0.075 * s, 0.0070 * s, 0.0155 * s),
            ( 0.073 * s, 1.575 * s, 0.044 * s, 0.0065 * s, 0.0140 * s),
            ( 0.079 * s, 1.620 * s, 0.016 * s, 0.0055 * s, 0.0095 * s),
        ],
        sides=12, interp="cubic", samples=2,
    ))
    add_part("jaw_stubble", "m_jaw_stubble", "UBERON:homo_sapiens#beard_stubble", stubble, 0.84)

    lines.append(ellipsoid_loft(
        "m_chin_stubble",
        0.0, 1.548 * s, 0.098 * s,
        0.026 * s, 0.022 * s, 0.012 * s, rings_n=6, sides=14,
    ))
    add_part("chin_stubble", "m_chin_stubble", "UBERON:homo_sapiens#chin_stubble", stubble, 0.84)

    lines.append(swept_limb_loft(
        "m_moustache",
        [
            (-0.026 * s, 1.576 * s, 0.098 * s, 0.0038 * s, 0.0045 * s),
            (-0.013 * s, 1.588 * s, 0.107 * s, 0.0052 * s, 0.0055 * s),
            ( 0.000,     1.590 * s, 0.109 * s, 0.0055 * s, 0.0058 * s),
            ( 0.013 * s, 1.588 * s, 0.107 * s, 0.0052 * s, 0.0055 * s),
            ( 0.026 * s, 1.576 * s, 0.098 * s, 0.0038 * s, 0.0045 * s),
        ],
        sides=10, interp="cubic", samples=2,
    ))
    add_part("moustache", "m_moustache", "UBERON:homo_sapiens#moustache", stubble, 0.84)

    # 3-Layer Blue Eyes + Brows + Ears
    for side, sign in [("l", 1.0), ("r", -1.0)]:
        ex_eye = sign * 0.030 * s
        ey_eye = 1.640 * s
        ez_eye = 0.0995 * s

        lines.append(ellipsoid_loft(f"m_sclera_{side}", ex_eye, ey_eye, ez_eye, 0.0130 * s, 0.0074 * s, 0.0066 * s, rings_n=6, sides=14))
        add_part(f"sclera_{side}", f"m_sclera_{side}", f"UBERON:homo_sapiens#sclera_{side}", sclera_col, 0.22)

        lines.append(ellipsoid_loft(f"m_iris_{side}", ex_eye * 0.985, ey_eye, ez_eye + 0.0024 * s, 0.0070 * s, 0.0066 * s, 0.0048 * s, rings_n=6, sides=14))
        add_part(f"iris_{side}", f"m_iris_{side}", f"UBERON:homo_sapiens#iris_{side}", iris_col, 0.16, 0.04)

        lines.append(ellipsoid_loft(f"m_pupil_{side}", ex_eye * 0.985, ey_eye, ez_eye + 0.0042 * s, 0.0035 * s, 0.0035 * s, 0.0032 * s, rings_n=5, sides=12))
        add_part(f"pupil_{side}", f"m_pupil_{side}", f"UBERON:homo_sapiens#pupil_{side}", pupil_col, 0.10, 0.06)

        lines.append(ellipsoid_loft(f"m_eyelid_{side}", ex_eye, ey_eye + 0.0049 * s, ez_eye + 0.0012 * s, 0.0138 * s, 0.0033 * s, 0.0064 * s, rings_n=5, sides=12))
        add_part(f"eyelid_{side}", f"m_eyelid_{side}", f"UBERON:homo_sapiens#eyelid_{side}", skin_warm, 0.56)

        lines.append(swept_limb_loft(
            f"m_brow_{side}",
            [
                (sign * 0.015 * s, 1.655 * s, 0.105 * s, 0.0038 * s, 0.0036 * s),
                (sign * 0.031 * s, 1.659 * s, 0.103 * s, 0.0044 * s, 0.0040 * s),
                (sign * 0.046 * s, 1.654 * s, 0.095 * s, 0.0028 * s, 0.0028 * s),
            ],
            sides=10, interp="cubic", samples=2,
        ))
        add_part(f"brow_{side}", f"m_brow_{side}", f"UBERON:homo_sapiens#brow_{side}", hair, 0.74)

        lines.append(ellipsoid_loft(f"m_ear_{side}", sign * 0.081 * s, 1.624 * s, 0.003 * s, 0.011 * s, 0.025 * s, 0.016 * s, rings_n=6, sides=12))
        add_part(f"ear_{side}", f"m_ear_{side}", f"UBERON:homo_sapiens#ear_{side}", skin_warm, 0.60)

    # Longer Dark-Brown Hair: Crown + Collar-Length Back/Side Flow
    def tim_hair_crown_shape(st_idx: int, ang: float, rx: float, rz: float):
        ca, sa = math.cos(ang), math.sin(ang)
        x = rx * ca
        z = rz * sa
        if st_idx <= 2 and sa > 0.05:
            # Open the face completely while flowing thickly behind temples/ears and down nape
            z = min(z, 0.014 * s)
        elif st_idx == 3 and sa > 0.30:
            sweep = 0.009 * s * math.sin(ang * 2.0 + 0.4)
            z = min(z, (0.080 * s) + sweep)
        return x, z

    lines.append(organic_loft(
        "m_hair_long",
        [
            (0.0, 1.448 * s, -0.046 * s, 0.094 * s, 0.068 * s),  # 0: collar-grazing nape & side locks
            (0.0, 1.515 * s, -0.036 * s, 0.096 * s, 0.082 * s),  # 1: mid-neck flow
            (0.0, 1.590 * s, -0.020 * s, 0.092 * s, 0.094 * s),  # 2: behind ears
            (0.0, 1.682 * s,  0.004 * s, 0.089 * s, 0.108 * s),  # 3: temples & parted brow line
            (0.0, 1.728 * s,  0.002 * s, 0.080 * s, 0.099 * s),  # 4: full upper crown
            (0.0, 1.760 * s, -0.002 * s, 0.055 * s, 0.068 * s),  # 5: top curve
            (0.0, 1.776 * s, -0.003 * s, 0.022 * s, 0.028 * s),  # 6: apex
        ],
        sides=24, interp="cubic", samples=3, shape_fn=tim_hair_crown_shape,
    ))
    add_part("hair_long", "m_hair_long", "UBERON:homo_sapiens#hair", hair, 0.72)

    # 4. BROAD OLIVE CAMP SHIRT SLEEVES, FOREARMS, WATCH & 5-DIGIT HANDS
    for side, sign in [("l", 1.0), ("r", -1.0)]:
        arm_r = 0.058 * s
        ex = sign * (sh_w + 0.064 * s)
        wx = sign * (sh_w + 0.084 * s)
        hx = sign * (sh_w + 0.088 * s)

        lines.append(organic_loft(
            f"m_upper_arm_{side}",
            [
                (ex,                        1.142 * s, -0.008 * s, arm_r * 0.96, arm_r * 0.94),
                (sign * (sh_w + 0.028 * s), 1.255 * s, -0.004 * s, arm_r * 1.02, arm_r * 1.00),
                (sign * (sh_w + 0.004 * s), 1.342 * s,  0.000,     arm_r * 1.08, arm_r * 1.06),
                (sign * (sh_w - 0.024 * s), 1.386 * s,  0.001 * s, arm_r * 0.94, arm_r * 0.94),
                (sign * (sh_w - 0.058 * s), 1.406 * s,  0.001 * s, arm_r * 0.58, arm_r * 0.58),
            ],
            sides=20, interp="cubic", samples=3,
        ))
        add_part(f"upper_arm_{side}", f"m_upper_arm_{side}", f"UBERON:homo_sapiens#upper_arm_{side}", olive_shirt, 0.74)

        lines.append(swept_limb_loft(
            f"m_cuff_{side}",
            [
                (ex * 0.99,  1.155 * s, -0.007 * s, arm_r * 1.00, arm_r * 0.98),
                (ex,         1.140 * s, -0.008 * s, arm_r * 1.02, arm_r * 1.00),
                (ex * 1.005, 1.126 * s, -0.008 * s, arm_r * 0.98, arm_r * 0.96),
            ],
            sides=18, interp="cubic", samples=2,
        ))
        add_part(f"cuff_{side}", f"m_cuff_{side}", f"poiesis:explorer#cuff_{side}", olive_trim, 0.76)

        lines.append(swept_limb_loft(
            f"m_forearm_{side}",
            [
                (ex,              1.135 * s, -0.008 * s, arm_r * 0.84, arm_r * 0.82),
                ((ex + wx) * 0.5, 1.018 * s,  0.012 * s, arm_r * 0.76, arm_r * 0.72),
                (wx,              0.892 * s,  0.032 * s, arm_r * 0.56, arm_r * 0.48),
            ],
            sides=18, interp="cubic", samples=3,
        ))
        add_part(f"forearm_{side}", f"m_forearm_{side}", f"UBERON:homo_sapiens#forearm_{side}", skin, 0.60)

        if side == "l":
            lines.append(swept_limb_loft(
                "m_field_watch",
                [
                    (wx * 0.995, 0.912 * s, 0.029 * s, arm_r * 0.62, arm_r * 0.55),
                    (wx,         0.900 * s, 0.031 * s, arm_r * 0.64, arm_r * 0.57),
                    (wx * 1.002, 0.889 * s, 0.033 * s, arm_r * 0.61, arm_r * 0.54),
                ],
                sides=16, interp="cubic", samples=2,
            ))
            add_part("field_watch", "m_field_watch", "poiesis:explorer#field_watch", watch_case, 0.36, 0.55)

        lines.append(swept_limb_loft(
            f"m_palm_{side}",
            [
                (wx, 0.894 * s, 0.032 * s, arm_r * 0.50, arm_r * 0.40),
                (hx, 0.854 * s, 0.040 * s, arm_r * 0.40, arm_r * 0.60),
                (hx, 0.814 * s, 0.044 * s, arm_r * 0.35, arm_r * 0.56),
            ],
            sides=16, interp="cubic", samples=2,
        ))
        add_part(f"palm_{side}", f"m_palm_{side}", f"UBERON:homo_sapiens#palm_{side}", skin, 0.58)

        lines.append(swept_limb_loft(
            f"m_thumb_{side}",
            [
                (hx - sign * 0.004 * s, 0.864 * s, 0.054 * s, 0.0115 * s, 0.0125 * s),
                (hx - sign * 0.010 * s, 0.834 * s, 0.074 * s, 0.0100 * s, 0.0105 * s),
                (hx - sign * 0.012 * s, 0.808 * s, 0.082 * s, 0.0075 * s, 0.0080 * s),
            ],
            sides=12, interp="cubic", samples=2,
        ))
        add_part(f"thumb_{side}", f"m_thumb_{side}", f"UBERON:homo_sapiens#thumb_{side}", skin, 0.58)

        lines.append(swept_limb_loft(
            f"m_index_{side}",
            [
                (hx - sign * 0.002 * s, 0.818 * s, 0.060 * s, 0.0090 * s, 0.0095 * s),
                (hx - sign * 0.004 * s, 0.780 * s, 0.064 * s, 0.0080 * s, 0.0085 * s),
                (hx - sign * 0.006 * s, 0.750 * s, 0.062 * s, 0.0060 * s, 0.0065 * s),
            ],
            sides=10, interp="cubic", samples=2,
        ))
        add_part(f"index_{side}", f"m_index_{side}", f"UBERON:homo_sapiens#index_{side}", skin, 0.58)

        lines.append(swept_limb_loft(
            f"m_fingers_{side}",
            [
                (hx + sign * 0.002 * s, 0.816 * s, 0.034 * s, 0.0115 * s, 0.021 * s),
                (hx - sign * 0.002 * s, 0.776 * s, 0.038 * s, 0.0100 * s, 0.019 * s),
                (hx - sign * 0.006 * s, 0.746 * s, 0.040 * s, 0.0070 * s, 0.014 * s),
            ],
            sides=12, interp="cubic", samples=2,
        ))
        add_part(f"fingers_{side}", f"m_fingers_{side}", f"UBERON:homo_sapiens#fingers_{side}", skin, 0.58)

    # 5. KNEE-LENGTH KHAKI CARGO SHORTS + BARE CALVES + AUSSIE LEATHER Y-STRAP THONG SANDALS
    for side, sign in [("l", 1.0), ("r", -1.0)]:
        lx = sign * hip_w
        shorts_r = 0.104 * s
        knee_r = 0.066 * s
        calf_r = 0.068 * s
        ankle_r = 0.048 * s

        # Relaxed knee-length khaki cargo shorts (`cy` ascending from knee 0.468 UP to hip 0.905!)
        lines.append(organic_loft(
            f"m_shorts_{side}",
            [
                (lx,        0.468 * s, 0.010 * s, shorts_r * 0.88, shorts_r * 0.92),
                (lx,        0.585 * s, 0.008 * s, shorts_r * 0.95, shorts_r * 0.98),
                (lx * 0.98, 0.735 * s, 0.004 * s, shorts_r * 1.02, shorts_r * 1.08),
                (lx * 0.86, 0.895 * s, 0.002 * s, shorts_r * 0.98, 0.126 * s),
            ],
            sides=20, interp="cubic", samples=3,
        ))
        add_part(f"shorts_{side}", f"m_shorts_{side}", f"poiesis:explorer#shorts_{side}", khaki_shorts, 0.78)

        # Side cargo pocket on outer thigh
        lines.append(swept_limb_loft(
            f"m_cargo_pkt_{side}",
            [
                (lx + sign * shorts_r * 0.94, 0.535 * s, 0.010 * s, 0.007 * s, 0.044 * s),
                (lx + sign * shorts_r * 0.97, 0.610 * s, 0.009 * s, 0.008 * s, 0.046 * s),
                (lx + sign * shorts_r * 0.96, 0.680 * s, 0.007 * s, 0.007 * s, 0.044 * s),
            ],
            sides=12, interp="linear", samples=1,
        ))
        add_part(f"cargo_pkt_{side}", f"m_cargo_pkt_{side}", f"poiesis:explorer#cargo_pkt_{side}", khaki_pkt, 0.80)

        # Bare sun-warmed lower leg & calf (`cy` ascending from ankle 0.072 UP to 0.505 inside shorts!)
        lines.append(organic_loft(
            f"m_calf_{side}",
            [
                (lx, 0.072 * s, -0.004 * s, ankle_r * 0.92, ankle_r * 0.98),
                (lx, 0.125 * s, -0.005 * s, ankle_r * 1.00, ankle_r * 1.05),
                (lx, 0.220 * s, -0.008 * s, calf_r * 0.86,  calf_r * 0.92),
                (lx, 0.340 * s, -0.010 * s, calf_r * 1.00,  calf_r * 1.08),
                (lx, 0.445 * s,  0.008 * s, knee_r * 0.98,  knee_r * 1.02),
                (lx, 0.505 * s,  0.010 * s, knee_r * 0.95,  knee_r * 0.98),
            ],
            sides=20, interp="cubic", samples=3,
        ))
        add_part(f"bare_calf_{side}", f"m_calf_{side}", f"UBERON:homo_sapiens#calf_{side}", skin, 0.58)

        # Bare sculpted foot resting on sandal footbed (`cy` ascending 0.018 -> 0.080)
        lines.append(organic_loft(
            f"m_foot_{side}",
            [
                (lx, 0.018 * s,  0.044 * s, 0.047 * s, 0.116 * s),
                (lx, 0.040 * s,  0.036 * s, 0.046 * s, 0.104 * s),
                (lx, 0.064 * s,  0.010 * s, 0.044 * s, 0.066 * s),
                (lx, 0.082 * s, -0.004 * s, 0.043 * s, 0.050 * s),
            ],
            sides=18, interp="cubic", samples=2,
        ))
        add_part(f"bare_foot_{side}", f"m_foot_{side}", f"UBERON:homo_sapiens#foot_{side}", skin, 0.58)

        # Leather thong sandal footbed sole (`cy` ascending 0.000 -> 0.019)
        lines.append(organic_loft(
            f"m_sandal_sole_{side}",
            [
                (lx, 0.000,     0.045 * s, 0.054 * s, 0.128 * s),
                (lx, 0.010 * s, 0.045 * s, 0.056 * s, 0.130 * s),
                (lx, 0.019 * s, 0.044 * s, 0.053 * s, 0.126 * s),
            ],
            sides=18, interp="cubic", samples=2,
        ))
        add_part(f"sandal_sole_{side}", f"m_sandal_sole_{side}", f"poiesis:explorer#sandal_sole_{side}", sandal_sole, 0.72)

        # Toe post + medial & lateral Y-straps curving cleanly proud over instep
        toe_x = lx - sign * 0.014 * s
        lines.append(swept_limb_loft(
            f"m_sandal_post_{side}",
            [
                (toe_x, 0.016 * s, 0.120 * s, 0.0055 * s, 0.0055 * s),
                (toe_x, 0.038 * s, 0.116 * s, 0.0058 * s, 0.0058 * s),
                (toe_x, 0.056 * s, 0.108 * s, 0.0062 * s, 0.0062 * s),
            ],
            sides=10, interp="linear", samples=1,
        ))
        add_part(f"sandal_post_{side}", f"m_sandal_post_{side}", f"poiesis:explorer#sandal_post_{side}", sandal_strap, 0.65)

        lines.append(swept_limb_loft(
            f"m_sandal_strap_med_{side}",
            [
                (toe_x,                 0.054 * s, 0.108 * s, 0.0090 * s, 0.0052 * s),
                (lx - sign * 0.036 * s, 0.060 * s, 0.066 * s, 0.0095 * s, 0.0055 * s),
                (lx - sign * 0.050 * s, 0.017 * s, 0.018 * s, 0.0090 * s, 0.0050 * s),
            ],
            sides=10, interp="cubic", samples=2,
        ))
        add_part(f"sandal_strap_med_{side}", f"m_sandal_strap_med_{side}", f"poiesis:explorer#sandal_strap_med_{side}", sandal_strap, 0.65)

        lines.append(swept_limb_loft(
            f"m_sandal_strap_lat_{side}",
            [
                (toe_x,                 0.054 * s, 0.108 * s, 0.0090 * s, 0.0052 * s),
                (lx + sign * 0.034 * s, 0.060 * s, 0.064 * s, 0.0095 * s, 0.0055 * s),
                (lx + sign * 0.050 * s, 0.017 * s, 0.016 * s, 0.0090 * s, 0.0050 * s),
            ],
            sides=10, interp="cubic", samples=2,
        ))
        add_part(f"sandal_strap_lat_{side}", f"m_sandal_strap_lat_{side}", f"poiesis:explorer#sandal_strap_lat_{side}", sandal_strap, 0.65)

    part_strs = [
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], roughness: {r:.2f}, metallic: {m:.2f}, shading: "{sh}" }}'
        for k, v, sid, c, r, m, sh in parts
    ]
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append('    title: "Webizen Default Playable Male Character v4 (Tim)",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append('let mut asset = {files: [{key: "explorer-male-v3.10d", resource: assembly.container_10d}]};')
    return "\n".join(lines) + "\n"


def build_explorer_female_v3() -> str:
    stature = 1.66
    s = stature / 1.74

    skin = [0.80, 0.62, 0.49, 1.0]
    skin_warm = [0.73, 0.53, 0.41, 1.0]
    lip_col = [0.68, 0.42, 0.38, 1.0]
    sclera_col = [0.95, 0.94, 0.92, 1.0]
    iris_col = [0.24, 0.36, 0.25, 1.0]
    pupil_col = [0.06, 0.06, 0.07, 1.0]
    hair = [0.18, 0.11, 0.07, 1.0]
    hair_band = [0.68, 0.32, 0.20, 1.0]

    shirt = [0.67, 0.31, 0.20, 1.0]
    shirt_trim = [0.55, 0.24, 0.15, 1.0]
    under_tee = [0.25, 0.24, 0.25, 1.0]
    badge_gold = [0.80, 0.66, 0.34, 1.0]
    belt_leather = [0.23, 0.14, 0.09, 1.0]
    buckle_brass = [0.78, 0.62, 0.28, 1.0]
    trousers = [0.21, 0.26, 0.31, 1.0]
    boots_upper = [0.29, 0.19, 0.12, 1.0]
    boots_cuff = [0.20, 0.13, 0.09, 1.0]
    boots_sole = [0.12, 0.11, 0.10, 1.0]
    pack_body = [0.34, 0.29, 0.21, 1.0]
    pack_flap = [0.26, 0.21, 0.15, 1.0]
    pack_strap = [0.18, 0.14, 0.10, 1.0]
    watch_case = [0.16, 0.17, 0.18, 1.0]

    hip_w = 0.102 * s
    sh_w = 0.176 * s
    waist_rx = 0.120 * s
    chest_rx = 0.156 * s
    chest_rz = 0.116 * s
    hip_rx = 0.164 * s

    lines = [
        'requires [capability("capability.invoke")];',
        "// Webizen Playable Field Explorer v3 (Female) — High-Density Sculpted Character",
        "// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
    ]
    parts: list[tuple[str, str, str, list[float], float, float, str]] = []

    def add_part(key: str, var: str, sid: str, col: list[float], rough: float, met: float = 0.02, sh: str = "smooth"):
        parts.append((key, var, sid, col, rough, met, sh))

    lines.append(organic_loft(
        "m_pelvis",
        [
            (0.0, 0.805 * s,  0.000,     hip_rx * 0.88,  0.090 * s),
            (0.0, 0.865 * s, -0.002 * s, hip_rx * 0.96,  0.094 * s),
            (0.0, 0.925 * s, -0.002 * s, hip_rx * 0.97,  0.095 * s),
            (0.0, 0.975 * s,  0.000,     waist_rx * 0.95, 0.090 * s),
        ],
        sides=24, interp="cubic", samples=3,
    ))
    add_part("pelvis_trousers", "m_pelvis", "UBERON:homo_sapiens#pelvis", trousers, 0.82)

    def torso_shape(st_idx: int, ang: float, rx: float, rz: float):
        ca, sa = math.cos(ang), math.sin(ang)
        x = rx * ca
        z = rz * sa
        if st_idx in (3, 4) and sa > 0.12:
            z += 0.017 * s * (sa ** 1.55) * (0.72 + 0.28 * abs(math.sin(2.0 * ang)))
        if st_idx >= 3 and sa < -0.25:
            z -= 0.006 * s * (-sa)
        return x, z

    lines.append(organic_loft(
        "m_torso",
        [
            (0.0, 0.942 * s, -0.002 * s, hip_rx * 1.045,  0.112 * s),
            (0.0, 1.005 * s,  0.000,     waist_rx * 1.03, 0.099 * s),
            (0.0, 1.125 * s,  0.003 * s, waist_rx * 1.00, 0.100 * s),
            (0.0, 1.255 * s,  0.008 * s, chest_rx,        chest_rz),
            (0.0, 1.362 * s,  0.002 * s, sh_w * 1.01,     0.102 * s),
            (0.0, 1.416 * s,  0.000,     sh_w * 0.64,     0.082 * s),
            (0.0, 1.448 * s,  0.002 * s, 0.064 * s,       0.061 * s),
        ],
        sides=24, interp="cubic", samples=3, shape_fn=torso_shape,
    ))
    add_part("torso_shirt", "m_torso", "UBERON:homo_sapiens#torso", shirt, 0.78)

    lines.append(organic_loft(
        "m_under_tee",
        [
            (0.0, 1.426 * s, 0.008 * s, 0.064 * s, 0.063 * s),
            (0.0, 1.446 * s, 0.007 * s, 0.059 * s, 0.058 * s),
            (0.0, 1.460 * s, 0.006 * s, 0.055 * s, 0.054 * s),
        ],
        sides=20, interp="cubic", samples=2,
    ))
    add_part("under_tee", "m_under_tee", "poiesis:explorer#under_tee", under_tee, 0.84)

    def collar_shape(_st_idx: int, ang: float, rx: float, rz: float):
        ca, sa = math.cos(ang), math.sin(ang)
        pinch = 1.0 - 0.10 * max(0.0, sa - 0.65) / 0.35
        return rx * ca * pinch, rz * sa * pinch

    lines.append(organic_loft(
        "m_collar_band",
        [
            (0.0, 1.418 * s, 0.002 * s, 0.082 * s, 0.078 * s),
            (0.0, 1.448 * s, 0.001 * s, 0.076 * s, 0.072 * s),
            (0.0, 1.470 * s, 0.000 * s, 0.070 * s, 0.066 * s),
        ],
        sides=22, interp="cubic", samples=2, shape_fn=collar_shape,
    ))
    add_part("collar_band", "m_collar_band", "poiesis:explorer#collar", shirt_trim, 0.78)

    placket_z_chest = chest_rz + 0.026 * s
    lines.append(swept_limb_loft(
        "m_placket",
        [
            (0.0, 1.032 * s, 0.104 * s,       0.011 * s, 0.0045 * s),
            (0.0, 1.145 * s, 0.108 * s,       0.011 * s, 0.0045 * s),
            (0.0, 1.265 * s, placket_z_chest, 0.011 * s, 0.0048 * s),
            (0.0, 1.365 * s, 0.113 * s,       0.011 * s, 0.0045 * s),
            (0.0, 1.425 * s, 0.081 * s,       0.010 * s, 0.0042 * s),
        ],
        sides=12, interp="cubic", samples=2,
    ))
    add_part("shirt_placket", "m_placket", "poiesis:explorer#placket", shirt_trim, 0.78)

    lines.append(ellipsoid_loft("m_ranger_pin", 0.056 * s, 1.318 * s, chest_rz + 0.016 * s, 0.011 * s, 0.013 * s, 0.0045 * s, rings_n=5, sides=12))
    add_part("ranger_pin", "m_ranger_pin", "poiesis:explorer#ranger_pin", badge_gold, 0.30, 0.80)

    lines.append(organic_loft(
        "m_belt",
        [
            (0.0, 0.988 * s, 0.000, waist_rx * 1.065, 0.105 * s),
            (0.0, 1.006 * s, 0.000, waist_rx * 1.072, 0.106 * s),
            (0.0, 1.024 * s, 0.000, waist_rx * 1.065, 0.105 * s),
        ],
        sides=24, interp="cubic", samples=2,
    ))
    add_part("belt", "m_belt", "poiesis:explorer#belt", belt_leather, 0.52, 0.08)

    lines.append(ellipsoid_loft("m_buckle", 0.0, 1.006 * s, 0.108 * s, 0.024 * s, 0.019 * s, 0.009 * s, rings_n=6, sides=14))
    add_part("buckle", "m_buckle", "poiesis:explorer#buckle", buckle_brass, 0.28, 0.82)

    lines.append(ellipsoid_loft("m_hip_pouch", -waist_rx * 1.04, 0.985 * s, 0.018 * s, 0.022 * s, 0.042 * s, 0.036 * s, rings_n=6, sides=14))
    add_part("hip_pouch", "m_hip_pouch", "poiesis:explorer#hip_pouch", belt_leather, 0.58, 0.05)

    lines.append(organic_loft(
        "m_neck",
        [
            (0.0, 1.462 * s, 0.004 * s, 0.051 * s, 0.049 * s),
            (0.0, 1.505 * s, 0.008 * s, 0.047 * s, 0.047 * s),
            (0.0, 1.548 * s, 0.012 * s, 0.049 * s, 0.051 * s),
        ],
        sides=20, interp="cubic", samples=2,
    ))
    add_part("neck", "m_neck", "UBERON:homo_sapiens#neck", skin, 0.62)

    def head_shape(st_idx: int, ang: float, rx: float, rz: float):
        ca, sa = math.cos(ang), math.sin(ang)
        x = rx * ca
        z = rz * sa
        if st_idx <= 2 and sa > 0.0:
            taper = 0.28 * (1.0 - 0.35 * st_idx)
            x *= 1.0 - taper * (sa ** 1.3)
        if st_idx == 3 and sa > 0.15:
            cheek = math.exp(-((abs(ang - math.pi * 0.5) - 0.62) ** 2) / 0.18)
            x *= 1.0 + 0.045 * cheek
            z += 0.004 * s * cheek
        if st_idx == 4 and sa > 0.55:
            z -= 0.0045 * s * ((sa - 0.55) / 0.45)
        if st_idx == 5 and sa > 0.55:
            z += 0.0035 * s * ((sa - 0.55) / 0.45)
        return x, z

    lines.append(organic_loft(
        "m_head",
        [
            (0.0, 1.526 * s, 0.026 * s, 0.040 * s, 0.052 * s),
            (0.0, 1.552 * s, 0.021 * s, 0.058 * s, 0.076 * s),
            (0.0, 1.582 * s, 0.017 * s, 0.068 * s, 0.086 * s),
            (0.0, 1.614 * s, 0.013 * s, 0.074 * s, 0.092 * s),
            (0.0, 1.642 * s, 0.010 * s, 0.075 * s, 0.094 * s),
            (0.0, 1.668 * s, 0.008 * s, 0.077 * s, 0.097 * s),
            (0.0, 1.706 * s, 0.003 * s, 0.073 * s, 0.091 * s),
            (0.0, 1.738 * s, 0.000 * s, 0.054 * s, 0.068 * s),
            (0.0, 1.754 * s, -0.002 * s, 0.024 * s, 0.030 * s),
        ],
        sides=24, interp="cubic", samples=3, shape_fn=head_shape,
    ))
    add_part("head", "m_head", "UBERON:homo_sapiens#head", skin, 0.58)

    lines.append(swept_limb_loft(
        "m_nose",
        [
            (0.0, 1.646 * s, 0.099 * s, 0.0065 * s, 0.0055 * s),
            (0.0, 1.628 * s, 0.107 * s, 0.0080 * s, 0.0085 * s),
            (0.0, 1.610 * s, 0.114 * s, 0.0105 * s, 0.0105 * s),
            (0.0, 1.601 * s, 0.105 * s, 0.0130 * s, 0.0075 * s),
        ],
        sides=14, interp="cubic", samples=2,
    ))
    add_part("nose", "m_nose", "UBERON:homo_sapiens#nose", skin_warm, 0.60)

    lines.append(ellipsoid_loft("m_lips_upper", 0.0, 1.580 * s, 0.101 * s, 0.019 * s, 0.0042 * s, 0.0065 * s, rings_n=5, sides=12))
    add_part("lips_upper", "m_lips_upper", "UBERON:homo_sapiens#lips_upper", lip_col, 0.50)
    lines.append(ellipsoid_loft("m_lips_lower", 0.0, 1.572 * s, 0.099 * s, 0.017 * s, 0.0048 * s, 0.0068 * s, rings_n=5, sides=12))
    add_part("lips_lower", "m_lips_lower", "UBERON:homo_sapiens#lips_lower", lip_col, 0.48)

    for side, sign in [("l", 1.0), ("r", -1.0)]:
        ex_eye = sign * 0.028 * s
        ey_eye = 1.640 * s
        ez_eye = 0.0965 * s

        lines.append(ellipsoid_loft(f"m_sclera_{side}", ex_eye, ey_eye, ez_eye, 0.0125 * s, 0.0072 * s, 0.0065 * s, rings_n=6, sides=14))
        add_part(f"sclera_{side}", f"m_sclera_{side}", f"UBERON:homo_sapiens#sclera_{side}", sclera_col, 0.22)

        lines.append(ellipsoid_loft(f"m_iris_{side}", ex_eye * 0.985, ey_eye, ez_eye + 0.0024 * s, 0.0068 * s, 0.0064 * s, 0.0048 * s, rings_n=6, sides=14))
        add_part(f"iris_{side}", f"m_iris_{side}", f"UBERON:homo_sapiens#iris_{side}", iris_col, 0.16, 0.04)

        lines.append(ellipsoid_loft(f"m_pupil_{side}", ex_eye * 0.985, ey_eye, ez_eye + 0.0042 * s, 0.0034 * s, 0.0034 * s, 0.0032 * s, rings_n=5, sides=12))
        add_part(f"pupil_{side}", f"m_pupil_{side}", f"UBERON:homo_sapiens#pupil_{side}", pupil_col, 0.10, 0.06)

        lines.append(ellipsoid_loft(f"m_eyelid_{side}", ex_eye, ey_eye + 0.0048 * s, ez_eye + 0.0012 * s, 0.0132 * s, 0.0032 * s, 0.0062 * s, rings_n=5, sides=12))
        add_part(f"eyelid_{side}", f"m_eyelid_{side}", f"UBERON:homo_sapiens#eyelid_{side}", skin_warm, 0.58)

        lines.append(swept_limb_loft(
            f"m_brow_{side}",
            [
                (sign * 0.014 * s, 1.654 * s, 0.102 * s, 0.0032 * s, 0.0032 * s),
                (sign * 0.029 * s, 1.658 * s, 0.100 * s, 0.0038 * s, 0.0035 * s),
                (sign * 0.043 * s, 1.653 * s, 0.092 * s, 0.0024 * s, 0.0025 * s),
            ],
            sides=10, interp="cubic", samples=2,
        ))
        add_part(f"brow_{side}", f"m_brow_{side}", f"UBERON:homo_sapiens#brow_{side}", hair, 0.72)

        lines.append(ellipsoid_loft(f"m_ear_{side}", sign * 0.075 * s, 1.624 * s, 0.003 * s, 0.010 * s, 0.024 * s, 0.015 * s, rings_n=6, sides=12))
        add_part(f"ear_{side}", f"m_ear_{side}", f"UBERON:homo_sapiens#ear_{side}", skin_warm, 0.62)

    def hair_cap_shape(st_idx: int, ang: float, rx: float, rz: float):
        ca, sa = math.cos(ang), math.sin(ang)
        x = rx * ca
        z = rz * sa
        if st_idx <= 1 and sa > 0.10:
            z = min(z, 0.018 * s)
        elif st_idx == 2 and sa > 0.35:
            sweep = 0.008 * s * math.sin(ang * 2.0 + 0.5)
            z = min(z, (0.078 * s) + sweep)
        return x, z

    lines.append(organic_loft(
        "m_hair_crown",
        [
            (0.0, 1.560 * s, -0.022 * s, 0.082 * s, 0.086 * s),
            (0.0, 1.622 * s, -0.010 * s, 0.085 * s, 0.098 * s),
            (0.0, 1.678 * s,  0.004 * s, 0.084 * s, 0.104 * s),
            (0.0, 1.724 * s,  0.002 * s, 0.076 * s, 0.096 * s),
            (0.0, 1.756 * s, -0.002 * s, 0.052 * s, 0.066 * s),
            (0.0, 1.770 * s, -0.004 * s, 0.022 * s, 0.028 * s),
        ],
        sides=24, interp="cubic", samples=3, shape_fn=hair_cap_shape,
    ))
    add_part("hair_crown", "m_hair_crown", "UBERON:homo_sapiens#hair", hair, 0.68)

    lines.append(ellipsoid_loft("m_hair_tie", 0.0, 1.622 * s, -0.098 * s, 0.024 * s, 0.018 * s, 0.020 * s, rings_n=5, sides=12))
    add_part("hair_tie", "m_hair_tie", "poiesis:explorer#hair_tie", hair_band, 0.72)

    lines.append(swept_limb_loft(
        "m_ponytail",
        [
            (0.0, 1.620 * s, -0.104 * s, 0.030 * s, 0.026 * s),
            (0.0, 1.565 * s, -0.136 * s, 0.042 * s, 0.034 * s),
            (0.0, 1.475 * s, -0.140 * s, 0.038 * s, 0.030 * s),
            (0.0, 1.385 * s, -0.125 * s, 0.024 * s, 0.020 * s),
            (0.0, 1.330 * s, -0.112 * s, 0.009 * s, 0.009 * s),
        ],
        sides=16, interp="cubic", samples=3,
    ))
    add_part("hair_ponytail", "m_ponytail", "UBERON:homo_sapiens#ponytail", hair, 0.70)

    lines.append(organic_loft(
        "m_daypack",
        [
            (0.0, 1.075 * s, -0.148 * s, 0.114 * s, 0.056 * s),
            (0.0, 1.185 * s, -0.162 * s, 0.128 * s, 0.068 * s),
            (0.0, 1.310 * s, -0.155 * s, 0.122 * s, 0.062 * s),
            (0.0, 1.388 * s, -0.136 * s, 0.098 * s, 0.044 * s),
        ],
        sides=18, interp="cubic", samples=2,
    ))
    add_part("daypack", "m_daypack", "poiesis:explorer#daypack", pack_body, 0.84)

    lines.append(organic_loft(
        "m_daypack_flap",
        [
            (0.0, 1.320 * s, -0.168 * s, 0.124 * s, 0.054 * s),
            (0.0, 1.382 * s, -0.156 * s, 0.116 * s, 0.050 * s),
            (0.0, 1.410 * s, -0.132 * s, 0.090 * s, 0.035 * s),
        ],
        sides=16, interp="cubic", samples=2,
    ))
    add_part("daypack_flap", "m_daypack_flap", "poiesis:explorer#daypack_flap", pack_flap, 0.80)

    for side, sign in [("l", 1.0), ("r", -1.0)]:
        sx_strap = sign * (sh_w * 0.58)
        front_z = chest_rz + 0.030 * s
        lines.append(swept_limb_loft(
            f"m_strap_{side}",
            [
                (sx_strap * 0.90, 1.372 * s, -0.114 * s, 0.015 * s, 0.0065 * s),
                (sx_strap * 0.95, 1.424 * s, -0.002 * s, 0.016 * s, 0.0070 * s),
                (sx_strap * 0.97, 1.375 * s,  0.114 * s, 0.016 * s, 0.0070 * s),
                (sx_strap * 1.00, 1.268 * s,  front_z,   0.015 * s, 0.0065 * s),
                (sx_strap * 1.06, 1.158 * s,  0.112 * s, 0.014 * s, 0.0060 * s),
                (sx_strap * 1.16, 1.088 * s,  0.018 * s, 0.013 * s, 0.0055 * s),
                (sx_strap * 1.00, 1.095 * s, -0.112 * s, 0.013 * s, 0.0055 * s),
            ],
            sides=12, interp="cubic", samples=2,
        ))
        add_part(f"strap_{side}", f"m_strap_{side}", f"poiesis:explorer#strap_{side}", pack_strap, 0.82)

    for side, sign in [("l", 1.0), ("r", -1.0)]:
        arm_r = 0.044 * s
        ex = sign * (sh_w + 0.044 * s)
        wx = sign * (sh_w + 0.062 * s)
        hx = sign * (sh_w + 0.066 * s)

        lines.append(organic_loft(
            f"m_upper_arm_{side}",
            [
                (ex,                        1.148 * s, -0.010 * s, arm_r * 0.92, arm_r * 0.90),
                (sign * (sh_w + 0.024 * s), 1.258 * s, -0.005 * s, arm_r * 0.98, arm_r * 0.96),
                (sign * (sh_w + 0.002 * s), 1.342 * s,  0.000,     arm_r * 1.06, arm_r * 1.05),
                (sign * (sh_w - 0.022 * s), 1.385 * s,  0.001 * s, arm_r * 0.92, arm_r * 0.92),
                (sign * (sh_w - 0.052 * s), 1.404 * s,  0.001 * s, arm_r * 0.56, arm_r * 0.58),
            ],
            sides=20, interp="cubic", samples=3,
        ))
        add_part(f"upper_arm_{side}", f"m_upper_arm_{side}", f"UBERON:homo_sapiens#upper_arm_{side}", shirt, 0.78)

        lines.append(swept_limb_loft(
            f"m_cuff_{side}",
            [
                (ex * 0.99,  1.160 * s, -0.009 * s, arm_r * 0.98, arm_r * 0.96),
                (ex,         1.146 * s, -0.010 * s, arm_r * 1.00, arm_r * 0.98),
                (ex * 1.005, 1.132 * s, -0.010 * s, arm_r * 0.96, arm_r * 0.94),
            ],
            sides=18, interp="cubic", samples=2,
        ))
        add_part(f"cuff_{side}", f"m_cuff_{side}", f"poiesis:explorer#cuff_{side}", shirt_trim, 0.80)

        lines.append(swept_limb_loft(
            f"m_forearm_{side}",
            [
                (ex,              1.140 * s, -0.010 * s, arm_r * 0.84, arm_r * 0.82),
                ((ex + wx) * 0.5, 1.022 * s,  0.010 * s, arm_r * 0.76, arm_r * 0.72),
                (wx,              0.896 * s,  0.030 * s, arm_r * 0.56, arm_r * 0.48),
            ],
            sides=18, interp="cubic", samples=3,
        ))
        add_part(f"forearm_{side}", f"m_forearm_{side}", f"UBERON:homo_sapiens#forearm_{side}", skin, 0.62)

        if side == "l":
            lines.append(swept_limb_loft(
                "m_field_watch",
                [
                    (wx * 0.995, 0.916 * s, 0.027 * s, arm_r * 0.62, arm_r * 0.55),
                    (wx,         0.904 * s, 0.029 * s, arm_r * 0.64, arm_r * 0.57),
                    (wx * 1.002, 0.893 * s, 0.031 * s, arm_r * 0.61, arm_r * 0.54),
                ],
                sides=16, interp="cubic", samples=2,
            ))
            add_part("field_watch", "m_field_watch", "poiesis:explorer#field_watch", watch_case, 0.36, 0.55)

        lines.append(swept_limb_loft(
            f"m_palm_{side}",
            [
                (wx, 0.898 * s, 0.030 * s, arm_r * 0.52, arm_r * 0.40),
                (hx, 0.858 * s, 0.038 * s, arm_r * 0.42, arm_r * 0.62),
                (hx, 0.818 * s, 0.042 * s, arm_r * 0.36, arm_r * 0.58),
            ],
            sides=16, interp="cubic", samples=2,
        ))
        add_part(f"palm_{side}", f"m_palm_{side}", f"UBERON:homo_sapiens#palm_{side}", skin, 0.60)

        lines.append(swept_limb_loft(
            f"m_thumb_{side}",
            [
                (hx - sign * 0.004 * s, 0.868 * s, 0.052 * s, 0.011 * s, 0.012 * s),
                (hx - sign * 0.010 * s, 0.838 * s, 0.072 * s, 0.0095 * s, 0.010 * s),
                (hx - sign * 0.012 * s, 0.812 * s, 0.080 * s, 0.0070 * s, 0.0075 * s),
            ],
            sides=12, interp="cubic", samples=2,
        ))
        add_part(f"thumb_{side}", f"m_thumb_{side}", f"UBERON:homo_sapiens#thumb_{side}", skin, 0.60)

        lines.append(swept_limb_loft(
            f"m_index_{side}",
            [
                (hx - sign * 0.002 * s, 0.822 * s, 0.058 * s, 0.0085 * s, 0.009 * s),
                (hx - sign * 0.004 * s, 0.784 * s, 0.062 * s, 0.0075 * s, 0.008 * s),
                (hx - sign * 0.006 * s, 0.754 * s, 0.060 * s, 0.0055 * s, 0.006 * s),
            ],
            sides=10, interp="cubic", samples=2,
        ))
        add_part(f"index_{side}", f"m_index_{side}", f"UBERON:homo_sapiens#index_{side}", skin, 0.60)

        lines.append(swept_limb_loft(
            f"m_fingers_{side}",
            [
                (hx + sign * 0.002 * s, 0.820 * s, 0.032 * s, 0.011 * s, 0.020 * s),
                (hx - sign * 0.002 * s, 0.780 * s, 0.036 * s, 0.0095 * s, 0.018 * s),
                (hx - sign * 0.006 * s, 0.750 * s, 0.038 * s, 0.0065 * s, 0.013 * s),
            ],
            sides=12, interp="cubic", samples=2,
        ))
        add_part(f"fingers_{side}", f"m_fingers_{side}", f"UBERON:homo_sapiens#fingers_{side}", skin, 0.60)

    for side, sign in [("l", 1.0), ("r", -1.0)]:
        lx = sign * hip_w
        thigh_r = 0.077 * s
        knee_r = 0.056 * s
        calf_r = 0.055 * s
        ankle_r = 0.043 * s

        lines.append(organic_loft(
            f"m_leg_{side}",
            [
                (lx,        0.115 * s, -0.004 * s, ankle_r,        ankle_r * 1.04),
                (lx,        0.175 * s, -0.006 * s, ankle_r * 1.08, ankle_r * 1.10),
                (lx,        0.345 * s, -0.008 * s, calf_r,         calf_r * 1.06),
                (lx,        0.500 * s,  0.012 * s, knee_r,         knee_r * 1.05),
                (lx,        0.675 * s,  0.006 * s, thigh_r * 0.90, thigh_r * 0.95),
                (lx * 0.94, 0.835 * s,  0.000,     thigh_r * 1.00, 0.094 * s),
                (lx * 0.78, 0.940 * s, -0.002 * s, thigh_r * 0.96, 0.094 * s),
            ],
            sides=20, interp="cubic", samples=3,
        ))
        add_part(f"leg_{side}", f"m_leg_{side}", f"UBERON:homo_sapiens#leg_{side}", trousers, 0.82)

        lines.append(organic_loft(
            f"m_boot_cuff_{side}",
            [
                (lx, 0.112 * s, -0.002 * s, 0.048 * s, 0.056 * s),
                (lx, 0.132 * s, -0.003 * s, 0.050 * s, 0.058 * s),
                (lx, 0.146 * s, -0.004 * s, 0.047 * s, 0.055 * s),
            ],
            sides=18, interp="cubic", samples=2,
        ))
        add_part(f"boot_cuff_{side}", f"m_boot_cuff_{side}", f"poiesis:explorer#boot_cuff_{side}", boots_cuff, 0.84)

        lines.append(organic_loft(
            f"m_boot_upper_{side}",
            [
                (lx, 0.024 * s,  0.045 * s, 0.052 * s, 0.120 * s),
                (lx, 0.058 * s,  0.038 * s, 0.050 * s, 0.108 * s),
                (lx, 0.095 * s,  0.012 * s, 0.048 * s, 0.072 * s),
                (lx, 0.124 * s, -0.002 * s, 0.047 * s, 0.056 * s),
            ],
            sides=18, interp="cubic", samples=3,
        ))
        add_part(f"boot_upper_{side}", f"m_boot_upper_{side}", f"poiesis:explorer#boot_upper_{side}", boots_upper, 0.68)

        lines.append(organic_loft(
            f"m_boot_sole_{side}",
            [
                (lx, 0.000,     0.046 * s, 0.054 * s, 0.125 * s),
                (lx, 0.014 * s, 0.045 * s, 0.056 * s, 0.127 * s),
                (lx, 0.026 * s, 0.044 * s, 0.054 * s, 0.123 * s),
            ],
            sides=18, interp="cubic", samples=2,
        ))
        add_part(f"boot_sole_{side}", f"m_boot_sole_{side}", f"poiesis:explorer#boot_sole_{side}", boots_sole, 0.92)

    part_strs = [
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], roughness: {r:.2f}, metallic: {m:.2f}, shading: "{sh}" }}'
        for k, v, sid, c, r, m, sh in parts
    ]
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append('    title: "Webizen Playable Field Explorer v3 (Female)",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append('let mut asset = {files: [{key: "explorer-female-v3.10d", resource: assembly.container_10d}]};')
    return "\n".join(lines) + "\n"


def main() -> None:
    male_src = build_tim_male_v4()
    male_p = OUT / "explorer-male-v3.vibe"
    male_p.write_text(male_src, encoding="utf-8")
    print(f"Wrote {male_p} ({len(male_src):,} chars)")

    female_src = build_explorer_female_v3()
    female_p = OUT / "explorer-female-v3.vibe"
    female_p.write_text(female_src, encoding="utf-8")
    print(f"Wrote {female_p} ({len(female_src):,} chars)")


if __name__ == "__main__":
    main()
