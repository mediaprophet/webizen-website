"""Emit field-studio-operator.vibe as Synth CAD (loft/extrude/revolve/assembly).

Blender equivalents already in the 150-morphism catalog. Do not call
compile_vertebrate_anatomy_10d. Metres, Y-up, +Z anterior, +X patient left,
feet on y=0. Seated at a folding camp chair, working the laptop. Door-side
sail-track awning (tent canvas, no walls, three front poles) is a lofted
organ field-studio-operator-awning.10d in desk-local metres, same ground Y.
Desk no longer carries the sail. Catalog pin is LW-04 (Enhancement).
"""
from __future__ import annotations

import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / "production" / "native-world" / "recipes" / "field-studio-operator.vibe"


def ellipse(cx: float, cy: float, cz: float, rx: float, rz_ant: float, rz_post: float, n: int) -> str:
    zc = cz + (rz_ant - rz_post) / 2.0
    rz = (rz_ant + rz_post) / 2.0
    pts = []
    for i in range(n):
        t = 2.0 * math.pi * i / n
        x = cx + rx * math.cos(t)
        z = zc + rz * math.sin(t)
        pts.append(f"[{x:.4f}, {cy:.4f}, {z:.4f}]")
    return "[" + ", ".join(pts) + "]"


def circ(cx: float, cy: float, cz: float, r: float, n: int) -> str:
    return ellipse(cx, cy, cz, r, r, r, n)


def loft(name: str, rings: list[str]) -> str:
    body = ",\n        ".join(rings)
    return (
        f"let {name} = capability.invoke(\"hypermedia.manifold.loft\", {{\n"
        f"    sections: [\n        {body}\n    ],\n    caps: true\n}});"
    )


def extrude(name: str, profile: str, path: str) -> str:
    return (
        f"let {name} = capability.invoke(\"hypermedia.manifold.extrude\", {{\n"
        f"    profile: {profile},\n"
        f"    path: {path},\n"
        f"    caps: true\n}});"
    )


def join_parts(parts: list[str]) -> str:
    return ",\n".join(parts)


N_BODY = 16
N_LIMB = 12

# Seated: pelvis on the chair at y~0.46, feet still on y=0, +Z toward the table.
# Standing torso was crotch 0.90..neck 1.62; drop 0.44 so seated head is ~1.42 m.
torso = loft(
    "torso",
    [
        ellipse(0.0, 0.46, -0.04, 0.18, 0.12, 0.10, N_BODY),
        ellipse(0.0, 0.56, -0.02, 0.22, 0.18, 0.13, N_BODY),
        ellipse(0.0, 0.66, 0.06, 0.26, 0.30, 0.14, N_BODY),
        ellipse(0.0, 0.76, 0.04, 0.25, 0.26, 0.13, N_BODY),
        ellipse(0.0, 0.88, 0.02, 0.23, 0.17, 0.12, N_BODY),
        ellipse(0.0, 1.00, 0.00, 0.24, 0.14, 0.12, N_BODY),
        ellipse(0.0, 1.10, 0.00, 0.25, 0.11, 0.10, N_BODY),
        ellipse(0.0, 1.14, 0.01, 0.13, 0.10, 0.09, N_BODY),
        ellipse(0.0, 1.18, 0.02, 0.072, 0.078, 0.070, N_BODY),
    ],
)

# 48-year-old heavy male: thick neck, wide jaw, full cheeks, flat crown.
# Pointed egg + needle vertex reads female; keep a blocky mandible.
head = loft(
    "head",
    [
        ellipse(0.0, 1.18, 0.02, 0.068, 0.075, 0.068, N_BODY),
        ellipse(0.0, 1.22, 0.04, 0.090, 0.095, 0.078, N_BODY),
        ellipse(0.0, 1.26, 0.05, 0.108, 0.110, 0.088, N_BODY),
        ellipse(0.0, 1.30, 0.04, 0.104, 0.102, 0.094, N_BODY),
        ellipse(0.0, 1.335, 0.03, 0.106, 0.100, 0.100, N_BODY),
        ellipse(0.0, 1.365, 0.025, 0.100, 0.104, 0.102, N_BODY),
        ellipse(0.0, 1.405, 0.005, 0.092, 0.090, 0.100, N_BODY),
        ellipse(0.0, 1.44, -0.01, 0.074, 0.070, 0.082, N_BODY),
        circ(0.0, 1.46, -0.01, 0.034, N_BODY),
    ],
)

# Arms reach +Z / slightly down onto the laptop keyboard.
arm_l = loft(
    "arm_l",
    [
        circ(0.26, 1.08, 0.04, 0.065, N_LIMB),
        circ(0.28, 0.98, 0.18, 0.058, N_LIMB),
        circ(0.24, 0.88, 0.32, 0.050, N_LIMB),
        circ(0.18, 0.80, 0.44, 0.042, N_LIMB),
        circ(0.14, 0.76, 0.52, 0.038, N_LIMB),
        ellipse(0.12, 0.755, 0.56, 0.045, 0.055, 0.035, N_LIMB),
    ],
)
arm_r = loft(
    "arm_r",
    [
        circ(-0.26, 1.08, 0.04, 0.065, N_LIMB),
        circ(-0.28, 0.98, 0.18, 0.058, N_LIMB),
        circ(-0.24, 0.88, 0.32, 0.050, N_LIMB),
        circ(-0.18, 0.80, 0.44, 0.042, N_LIMB),
        circ(-0.14, 0.76, 0.52, 0.038, N_LIMB),
        ellipse(-0.12, 0.755, 0.56, 0.045, 0.055, 0.035, N_LIMB),
    ],
)

# Thighs along +Z onto the chair; shins drop to feet under the table.
leg_l = loft(
    "leg_l",
    [
        circ(0.11, 0.50, -0.06, 0.090, N_LIMB),
        circ(0.12, 0.47, 0.10, 0.100, N_LIMB),
        circ(0.13, 0.44, 0.28, 0.072, N_LIMB),
        circ(0.13, 0.24, 0.34, 0.065, N_LIMB),
        circ(0.12, 0.08, 0.38, 0.045, N_LIMB),
        ellipse(0.12, 0.035, 0.44, 0.048, 0.115, 0.035, N_LIMB),
        ellipse(0.12, 0.012, 0.46, 0.046, 0.118, 0.032, N_LIMB),
    ],
)
leg_r = loft(
    "leg_r",
    [
        circ(-0.11, 0.50, -0.06, 0.090, N_LIMB),
        circ(-0.12, 0.47, 0.10, 0.100, N_LIMB),
        circ(-0.13, 0.44, 0.28, 0.072, N_LIMB),
        circ(-0.13, 0.24, 0.34, 0.065, N_LIMB),
        circ(-0.12, 0.08, 0.38, 0.045, N_LIMB),
        ellipse(-0.12, 0.035, 0.44, 0.048, 0.115, 0.035, N_LIMB),
        ellipse(-0.12, 0.012, 0.46, 0.046, 0.118, 0.032, N_LIMB),
    ],
)

shirt_body = loft(
    "shirt_body",
    [
        ellipse(0.0, 0.55, -0.02, 0.235, 0.195, 0.145, N_BODY),
        ellipse(0.0, 0.66, 0.06, 0.275, 0.315, 0.155, N_BODY),
        ellipse(0.0, 0.76, 0.04, 0.265, 0.275, 0.145, N_BODY),
        ellipse(0.0, 0.88, 0.02, 0.245, 0.185, 0.135, N_BODY),
        ellipse(0.0, 1.00, 0.00, 0.255, 0.155, 0.135, N_BODY),
        ellipse(0.0, 1.10, 0.00, 0.245, 0.125, 0.115, N_BODY),
        ellipse(0.0, 1.14, 0.01, 0.105, 0.095, 0.088, N_BODY),
    ],
)
sleeve_l = loft(
    "sleeve_l",
    [
        circ(0.24, 1.06, 0.06, 0.080, N_LIMB),
        circ(0.30, 0.98, 0.16, 0.075, N_LIMB),
        circ(0.32, 0.90, 0.26, 0.070, N_LIMB),
    ],
)
sleeve_r = loft(
    "sleeve_r",
    [
        circ(-0.24, 1.06, 0.06, 0.080, N_LIMB),
        circ(-0.30, 0.98, 0.16, 0.075, N_LIMB),
        circ(-0.32, 0.90, 0.26, 0.070, N_LIMB),
    ],
)

shorts_yoke = loft(
    "shorts_yoke",
    [
        ellipse(0.0, 0.56, -0.02, 0.225, 0.175, 0.140, N_BODY),
        ellipse(0.0, 0.50, -0.04, 0.215, 0.155, 0.125, N_BODY),
        ellipse(0.0, 0.46, -0.02, 0.200, 0.140, 0.115, N_BODY),
    ],
)
shorts_l = loft(
    "shorts_l",
    [
        circ(0.11, 0.48, 0.00, 0.115, N_LIMB),
        circ(0.12, 0.46, 0.12, 0.112, N_LIMB),
        circ(0.12, 0.44, 0.24, 0.108, N_LIMB),
    ],
)
shorts_r = loft(
    "shorts_r",
    [
        circ(-0.11, 0.48, 0.00, 0.115, N_LIMB),
        circ(-0.12, 0.46, 0.12, 0.112, N_LIMB),
        circ(-0.12, 0.44, 0.24, 0.108, N_LIMB),
    ],
)

# Longer dark-brown male cut: wider skull cap, blunt nape to the collar,
# ear-covering sides. No cone crown and no hanging side-locks.
hair_crown = loft(
    "hair_crown",
    [
        ellipse(0.0, 1.28, -0.01, 0.100, 0.080, 0.108, N_BODY),
        ellipse(0.0, 1.34, 0.00, 0.112, 0.095, 0.118, N_BODY),
        ellipse(0.0, 1.40, 0.00, 0.110, 0.100, 0.118, N_BODY),
        ellipse(0.0, 1.46, -0.01, 0.092, 0.085, 0.100, N_BODY),
        ellipse(0.0, 1.50, -0.01, 0.055, 0.050, 0.060, N_BODY),
        circ(0.0, 1.515, -0.01, 0.022, N_BODY),
    ],
)
hair_nape = loft(
    "hair_nape",
    [
        ellipse(0.0, 1.30, -0.05, 0.095, 0.045, 0.110, N_BODY),
        ellipse(0.0, 1.22, -0.07, 0.088, 0.035, 0.105, N_BODY),
        ellipse(0.0, 1.14, -0.06, 0.075, 0.028, 0.088, N_BODY),
        ellipse(0.0, 1.10, -0.04, 0.048, 0.018, 0.045, N_BODY),
    ],
)
hair_l = loft(
    "hair_l",
    [
        circ(0.100, 1.36, 0.00, 0.034, N_LIMB),
        circ(0.110, 1.30, 0.00, 0.032, N_LIMB),
        circ(0.104, 1.24, 0.00, 0.026, N_LIMB),
        circ(0.092, 1.18, 0.00, 0.016, N_LIMB),
    ],
)
hair_r = loft(
    "hair_r",
    [
        circ(-0.100, 1.36, 0.00, 0.034, N_LIMB),
        circ(-0.110, 1.30, 0.00, 0.032, N_LIMB),
        circ(-0.104, 1.24, 0.00, 0.026, N_LIMB),
        circ(-0.092, 1.18, 0.00, 0.016, N_LIMB),
    ],
)

# Short facial hair: a few millimetres proud of the mandible, mustache,
# and sideburns. Anterior-weighted so it sits on the face, not the nape.
stubble = loft(
    "stubble",
    [
        ellipse(0.0, 1.200, 0.070, 0.058, 0.058, 0.028, N_BODY),
        ellipse(0.0, 1.232, 0.065, 0.096, 0.092, 0.052, N_BODY),
        ellipse(0.0, 1.266, 0.055, 0.116, 0.098, 0.074, N_BODY),
        ellipse(0.0, 1.298, 0.048, 0.098, 0.048, 0.082, N_BODY),
    ],
)
mustache = loft(
    "mustache",
    [
        ellipse(0.0, 1.292, 0.118, 0.030, 0.016, 0.008, N_LIMB),
        ellipse(0.0, 1.302, 0.124, 0.034, 0.018, 0.008, N_LIMB),
        ellipse(0.0, 1.310, 0.118, 0.022, 0.012, 0.006, N_LIMB),
    ],
)
burn_l = loft(
    "burn_l",
    [
        circ(0.100, 1.340, 0.012, 0.018, N_LIMB),
        circ(0.108, 1.300, 0.022, 0.016, N_LIMB),
        circ(0.106, 1.262, 0.032, 0.014, N_LIMB),
    ],
)
burn_r = loft(
    "burn_r",
    [
        circ(-0.100, 1.340, 0.012, 0.018, N_LIMB),
        circ(-0.108, 1.300, 0.022, 0.016, N_LIMB),
        circ(-0.106, 1.262, 0.032, 0.014, N_LIMB),
    ],
)

SKIN = "[0.86, 0.70, 0.58, 1.0]"
OLIVE = "[0.43, 0.48, 0.32, 1.0]"
KHAKI = "[0.65, 0.58, 0.42, 1.0]"
HAIR_C = "[0.18, 0.11, 0.07, 1.0]"
STUBBLE = "[0.22, 0.14, 0.09, 1.0]"
LEATHER = "[0.30, 0.18, 0.11, 1.0]"
STRAP = "[0.24, 0.14, 0.08, 1.0]"
TIMBER = "[0.66, 0.52, 0.34, 1.0]"
CHAR = "[0.14, 0.15, 0.16, 1.0]"
EYE = "[0.22, 0.40, 0.62, 1.0]"
CANVAS = "[0.77, 0.72, 0.55, 1.0]"
ALUM = "[0.70, 0.73, 0.74, 1.0]"
KEDER = "[0.62, 0.64, 0.63, 1.0]"

# Leather thong sandals: sole + toe-post + Y-straps. Feet at (±0.12, 0, 0.46), toe +Z.
sandal_bits: list[str] = []
sandal_parts: list[str] = []
sandal_bits.append(
    'let sandal_p = capability.invoke("hypermedia.locus.construct", {\n'
    '    shape: "rectangle",\n    width: 0.11,\n    height: 0.26,\n    radius: 0.03\n});'
)
sandal_bits.append(
    'let post_p = capability.invoke("hypermedia.locus.construct", {\n'
    '    shape: "circle",\n    radius: 0.007,\n    segments: 8\n});'
)
sandal_bits.append(
    'let strap_p = capability.invoke("hypermedia.locus.construct", {\n'
    '    shape: "circle",\n    radius: 0.010,\n    segments: 8\n});'
)
sandal_bits.append(extrude("sandal_l", "sandal_p", "[[0.12, 0.000, 0.46], [0.12, 0.016, 0.46]]"))
sandal_bits.append(extrude("sandal_r", "sandal_p", "[[-0.12, 0.000, 0.46], [-0.12, 0.016, 0.46]]"))
sandal_parts.append(
    f'        {{ key: "sandal_left", mesh: sandal_l, color: {LEATHER}, roughness: 0.72, metallic: 0.0 }}'
)
sandal_parts.append(
    f'        {{ key: "sandal_right", mesh: sandal_r, color: {LEATHER}, roughness: 0.72, metallic: 0.0 }}'
)
# Left: post slightly medial (toward midline); straps to lateral/medial sole edges.
sandal_bits.append(extrude("post_l", "post_p", "[[0.105, 0.014, 0.545], [0.105, 0.052, 0.545]]"))
sandal_bits.append(extrude("strap_l_lat", "strap_p", "[[0.108, 0.048, 0.540], [0.168, 0.018, 0.415]]"))
sandal_bits.append(extrude("strap_l_med", "strap_p", "[[0.102, 0.048, 0.540], [0.062, 0.018, 0.415]]"))
# Right: mirrored.
sandal_bits.append(extrude("post_r", "post_p", "[[-0.105, 0.014, 0.545], [-0.105, 0.052, 0.545]]"))
sandal_bits.append(extrude("strap_r_lat", "strap_p", "[[-0.108, 0.048, 0.540], [-0.168, 0.018, 0.415]]"))
sandal_bits.append(extrude("strap_r_med", "strap_p", "[[-0.102, 0.048, 0.540], [-0.062, 0.018, 0.415]]"))
for name in ("post_l", "strap_l_lat", "strap_l_med", "post_r", "strap_r_lat", "strap_r_med"):
    sandal_parts.append(
        f'        {{ key: "{name}", mesh: {name}, color: {STRAP}, roughness: 0.68, metallic: 0.0 }}'
    )

# Desk-local awning. Desk world [-19.35, G, 27.12], camper origin [-21, G, 28].
# Door-side sail-track (build_camper roof-edge-gutter side=+1): local [1.13, 2.61, ±1.61].
# Desk-local: x=-0.52, y=2.61, z=-0.73..2.49. Rolls out +X (door side) 2.20 m.
CHAIR_Z = -0.57
AWN_X0 = -0.52
AWN_Y0 = 2.61
AWN_Z0 = -0.73
AWN_Z1 = 2.49
AWN_X1 = 1.68
AWN_Y1 = 1.95
AWN_CX = (AWN_X0 + AWN_X1) / 2.0
AWN_CY = (AWN_Y0 + AWN_Y1) / 2.0
AWN_CZ = (AWN_Z0 + AWN_Z1) / 2.0
AWN_LEN = AWN_Z1 - AWN_Z0
AWN_PROJ = AWN_X1 - AWN_X0
AWN_SLOPE = math.atan2(AWN_Y1 - AWN_Y0, AWN_PROJ)

chair_bits: list[str] = []
chair_parts: list[str] = []

# Folding camp chair under the sitter (desk-local x=0, z=-0.57).
seat_slat_p = "seat_slat_p"
back_slat_p = "back_slat_p"
stile_p = "stile_p"
xleg_p = "xleg_p"
chair_bits.append(
    'let seat_slat_p = capability.invoke("hypermedia.locus.construct", {\n'
    "    shape: \"rectangle\",\n    width: 0.40,\n    height: 0.055,\n    radius: 0.006\n});"
)
chair_bits.append(
    'let back_slat_p = capability.invoke("hypermedia.locus.construct", {\n'
    "    shape: \"rectangle\",\n    width: 0.40,\n    height: 0.045,\n    radius: 0.005\n});"
)
chair_bits.append(
    'let stile_p = capability.invoke("hypermedia.locus.construct", {\n'
    "    shape: \"rectangle\",\n    width: 0.028,\n    height: 0.028,\n    radius: 0.004\n});"
)
chair_bits.append(
    'let xleg_p = capability.invoke("hypermedia.locus.construct", {\n'
    "    shape: \"circle\",\n    radius: 0.012,\n    segments: 8\n});"
)

for i, z in enumerate((-0.72, -0.64, -0.56, -0.48)):
    name = f"seat_slat_{i}"
    chair_bits.append(extrude(name, "seat_slat_p", f"[[0.0, 0.42, {z:.2f}], [0.0, 0.445, {z:.2f}]]"))
    chair_parts.append(
        f'        {{ key: "{name}", mesh: {name}, color: {TIMBER}, roughness: 0.58, metallic: 0.0 }}'
    )

for i, y in enumerate((0.52, 0.64, 0.76, 0.88)):
    name = f"back_slat_{i}"
    chair_bits.append(extrude(name, "back_slat_p", f"[[0.0, {y:.2f}, -0.78], [0.0, {y + 0.04:.2f}, -0.79]]"))
    chair_parts.append(
        f'        {{ key: "{name}", mesh: {name}, color: {TIMBER}, roughness: 0.58, metallic: 0.0 }}'
    )

for side, x in (("l", -0.18), ("r", 0.18)):
    name = f"stile_{side}"
    chair_bits.append(extrude(name, "stile_p", f"[[{x:.2f}, 0.44, -0.76], [{x:.2f}, 0.96, -0.80]]"))
    chair_parts.append(
        f'        {{ key: "{name}", mesh: {name}, color: {TIMBER}, roughness: 0.58, metallic: 0.0 }}'
    )
    # X-frame on each side: front-top → back-bottom and back-top → front-bottom.
    n1 = f"xleg_{side}_a"
    n2 = f"xleg_{side}_b"
    chair_bits.append(extrude(n1, "xleg_p", f"[[{x:.2f}, 0.42, -0.40], [{x:.2f}, 0.00, -0.74]]"))
    chair_bits.append(extrude(n2, "xleg_p", f"[[{x:.2f}, 0.42, -0.74], [{x:.2f}, 0.00, -0.40]]"))
    chair_parts.append(
        f'        {{ key: "{n1}", mesh: {n1}, color: {TIMBER}, roughness: 0.58, metallic: 0.0 }}'
    )
    chair_parts.append(
        f'        {{ key: "{n2}", mesh: {n2}, color: {TIMBER}, roughness: 0.58, metallic: 0.0 }}'
    )

# Three upright tent poles at the outer edge, aluminium. Feet on y=0 (same ground Y).
pole_p = (
    'let pole_p = capability.invoke("hypermedia.locus.construct", {\n'
    "    shape: \"circle\",\n    radius: 0.016,\n    segments: 10\n});"
)
pole_bits = [pole_p]
pole_parts = []
for i, z in enumerate((-0.52, 0.88, 2.28)):
    name = f"pole_{i}"
    pole_bits.append(
        extrude(name, "pole_p", f"[[{AWN_X1:.2f}, 0.00, {z:.2f}], [{AWN_X1:.2f}, {AWN_Y1:.2f}, {z:.2f}]]")
    )
    pole_parts.append(
        f'        {{ key: "{name}", mesh: {name}, color: {ALUM}, roughness: 0.28, metallic: 0.72 }}'
    )

# Ruled loft: thin strip at the sail-track to thin strip at the pole line.
HALF_SAIL = 0.0175
canvas_src = loft(
    "canvas",
    [
        (
            f"[[{AWN_X0:.4f}, {AWN_Y0 + HALF_SAIL:.4f}, {AWN_Z0:.4f}], "
            f"[{AWN_X0:.4f}, {AWN_Y0 + HALF_SAIL:.4f}, {AWN_Z1:.4f}], "
            f"[{AWN_X0:.4f}, {AWN_Y0 - HALF_SAIL:.4f}, {AWN_Z1:.4f}], "
            f"[{AWN_X0:.4f}, {AWN_Y0 - HALF_SAIL:.4f}, {AWN_Z0:.4f}]]"
        ),
        (
            f"[[{AWN_X1:.4f}, {AWN_Y1 + HALF_SAIL:.4f}, {AWN_Z0:.4f}], "
            f"[{AWN_X1:.4f}, {AWN_Y1 + HALF_SAIL:.4f}, {AWN_Z1:.4f}], "
            f"[{AWN_X1:.4f}, {AWN_Y1 - HALF_SAIL:.4f}, {AWN_Z1:.4f}], "
            f"[{AWN_X1:.4f}, {AWN_Y1 - HALF_SAIL:.4f}, {AWN_Z0:.4f}]]"
        ),
    ],
)
awning_parts = [
    (
        f'        {{ key: "keder", shape: "box", width: 0.04, height: 0.035, '
        f"depth: {AWN_LEN:.2f}, translation: [{AWN_X0:.2f}, {AWN_Y0:.2f}, {AWN_CZ:.2f}], "
        f"color: {KEDER}, roughness: 0.32, metallic: 0.78 }}"
    ),
    f'        {{ key: "canvas", mesh: canvas, color: {CANVAS}, roughness: 0.82, metallic: 0.0 }}',
]
awning_parts.extend(pole_parts)

vibe = f"""requires [capability("capability.invoke")];

// Field-studio operator as Synth CAD. Blender equivalents:
// loft = loft/bridge, extrude = extrude, revolve = spin, assembly = objects+TRS,
// compile_10d_pbr = Principled bake. Do not call compile_vertebrate_anatomy_10d.
// Seated 48-year-old adult male, ~1.85 m standing, 130 kg, large abdomen,
// olive camp shirt, khaki cargo shorts, longer dark-brown hair, short
// facial stubble, leather thong sandals with Y-straps, working the laptop
// in a wooden folding
// camp chair. Door-side sail-track awning
// (tent canvas, no walls, three front poles) is its own lofted organ
// field-studio-operator-awning.10d, desk-local, same ground Y.
// Metres, Y-up, +Z anterior, +X patient left, feet on y=0.

{torso}

{head}

{arm_l}

{arm_r}

{leg_l}

{leg_r}

{shirt_body}

{sleeve_l}

{sleeve_r}

{shorts_yoke}

{shorts_l}

{shorts_r}

{hair_crown}

{hair_nape}

{hair_l}

{hair_r}

{stubble}

{mustache}

{burn_l}

{burn_r}

{chr(10).join(sandal_bits)}

let body = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{
    title: "Field-studio operator — seated CAD person",
    parts: [
        {{ key: "torso", mesh: torso, color: {SKIN}, roughness: 0.52, metallic: 0.02 }},
        {{ key: "head", mesh: head, color: {SKIN}, roughness: 0.48, metallic: 0.02 }},
        {{ key: "arm_left", mesh: arm_l, color: {SKIN}, roughness: 0.52, metallic: 0.02 }},
        {{ key: "arm_right", mesh: arm_r, color: {SKIN}, roughness: 0.52, metallic: 0.02 }},
        {{ key: "leg_left", mesh: leg_l, color: {SKIN}, roughness: 0.52, metallic: 0.02 }},
        {{ key: "leg_right", mesh: leg_r, color: {SKIN}, roughness: 0.52, metallic: 0.02 }},
{join_parts(sandal_parts)},
        {{ key: "eye_left", shape: "sphere", radius: 0.014, translation: [0.038, 1.338, 0.102], color: {EYE}, roughness: 0.18, metallic: 0.05 }},
        {{ key: "eye_right", shape: "sphere", radius: 0.014, translation: [-0.038, 1.338, 0.102], color: {EYE}, roughness: 0.18, metallic: 0.05 }},
        {{ key: "brow", shape: "box", width: 0.10, height: 0.016, depth: 0.030, translation: [0.0, 1.355, 0.100], color: {SKIN}, roughness: 0.52, metallic: 0.02 }},
        {{ key: "nose", shape: "sphere", radius: 0.022, translation: [0.0, 1.315, 0.122], color: {SKIN}, roughness: 0.50, metallic: 0.02 }},
        {{ key: "chin", shape: "sphere", radius: 0.032, translation: [0.0, 1.228, 0.100], color: {STUBBLE}, roughness: 0.78, metallic: 0.0 }},
        {{ key: "jaw_left", shape: "sphere", radius: 0.030, translation: [0.082, 1.250, 0.040], color: {STUBBLE}, roughness: 0.78, metallic: 0.0 }},
        {{ key: "jaw_right", shape: "sphere", radius: 0.030, translation: [-0.082, 1.250, 0.040], color: {STUBBLE}, roughness: 0.78, metallic: 0.0 }},
        {{ key: "stubble", mesh: stubble, color: {STUBBLE}, roughness: 0.80, metallic: 0.0 }},
        {{ key: "mustache", mesh: mustache, color: {STUBBLE}, roughness: 0.80, metallic: 0.0 }},
        {{ key: "burn_left", mesh: burn_l, color: {STUBBLE}, roughness: 0.80, metallic: 0.0 }},
        {{ key: "burn_right", mesh: burn_r, color: {STUBBLE}, roughness: 0.80, metallic: 0.0 }},
        {{ key: "ear_left", shape: "box", width: 0.018, height: 0.058, depth: 0.032, translation: [0.112, 1.325, 0.008], color: {SKIN}, roughness: 0.55, metallic: 0.02 }},
        {{ key: "ear_right", shape: "box", width: 0.018, height: 0.058, depth: 0.032, translation: [-0.112, 1.325, 0.008], color: {SKIN}, roughness: 0.55, metallic: 0.02 }}
    ]
}});

let olive = capability.invoke("hypermedia.radiance.create_rgba", {{
    width: 64,
    height: 64,
    color: [110, 122, 82, 255]
}});
let khaki = capability.invoke("hypermedia.radiance.create_rgba", {{
    width: 64,
    height: 64,
    color: [166, 148, 108, 255]
}});
let hair_col = capability.invoke("hypermedia.radiance.create_rgba", {{
    width: 64,
    height: 64,
    color: [58, 38, 24, 255]
}});
let charcoal = capability.invoke("hypermedia.radiance.create_rgba", {{
    width: 64,
    height: 64,
    color: [36, 38, 42, 255]
}});

let shirt = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{
    title: "Olive camp shirt",
    parts: [
        {{ key: "shirt", mesh: shirt_body, color: {OLIVE}, roughness: 0.62, metallic: 0.0 }},
        {{ key: "sleeve_left", mesh: sleeve_l, color: {OLIVE}, roughness: 0.62, metallic: 0.0 }},
        {{ key: "sleeve_right", mesh: sleeve_r, color: {OLIVE}, roughness: 0.62, metallic: 0.0 }},
        {{ key: "collar", shape: "torus", radius: 0.095, minor_radius: 0.020, translation: [0.0, 1.135, 0.02], color: {OLIVE}, roughness: 0.62, metallic: 0.0 }}
    ]
}});
let shirt10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: shirt.mesh,
    albedo: olive
}});

let pocket_p = capability.invoke("hypermedia.locus.construct", {{
    shape: "rectangle",
    width: 0.10,
    height: 0.12,
    radius: 0.008
}});
let pocket_l = capability.invoke("hypermedia.manifold.extrude", {{
    profile: pocket_p,
    path: [[0.22, 0.46, 0.12], [0.24, 0.46, 0.12]],
    caps: true
}});
let pocket_r = capability.invoke("hypermedia.manifold.extrude", {{
    profile: pocket_p,
    path: [[-0.22, 0.46, 0.12], [-0.24, 0.46, 0.12]],
    caps: true
}});
let shorts = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{
    title: "Khaki cargo shorts",
    parts: [
        {{ key: "yoke", mesh: shorts_yoke, color: {KHAKI}, roughness: 0.68, metallic: 0.0 }},
        {{ key: "leg_left", mesh: shorts_l, color: {KHAKI}, roughness: 0.68, metallic: 0.0 }},
        {{ key: "leg_right", mesh: shorts_r, color: {KHAKI}, roughness: 0.68, metallic: 0.0 }},
        {{ key: "pocket_left", mesh: pocket_l, color: {KHAKI}, roughness: 0.68, metallic: 0.0 }},
        {{ key: "pocket_right", mesh: pocket_r, color: {KHAKI}, roughness: 0.68, metallic: 0.0 }}
    ]
}});
let shorts10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: shorts.mesh,
    albedo: khaki
}});

let hair = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{
    title: "Longer dark-brown hair",
    parts: [
        {{ key: "crown", mesh: hair_crown, color: {HAIR_C}, roughness: 0.78, metallic: 0.0 }},
        {{ key: "nape", mesh: hair_nape, color: {HAIR_C}, roughness: 0.78, metallic: 0.0 }},
        {{ key: "left", mesh: hair_l, color: {HAIR_C}, roughness: 0.78, metallic: 0.0 }},
        {{ key: "right", mesh: hair_r, color: {HAIR_C}, roughness: 0.78, metallic: 0.0 }}
    ]
}});
let hair10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: hair.mesh,
    albedo: hair_col
}});

let top_p = capability.invoke("hypermedia.locus.construct", {{
    shape: "rectangle",
    width: 0.82,
    height: 0.52,
    radius: 0.02
}});
let top = capability.invoke("hypermedia.manifold.extrude", {{
    profile: top_p,
    path: [[0.0, 0.70, 0.0], [0.0, 0.74, 0.0]],
    caps: true
}});
let leg_p = capability.invoke("hypermedia.locus.construct", {{
    shape: "circle",
    radius: 0.014,
    segments: 10
}});
let desk_leg_fl = capability.invoke("hypermedia.manifold.extrude", {{
    profile: leg_p,
    path: [[-0.36, 0.70, 0.22], [-0.34, 0.00, 0.20]],
    caps: true
}});
let desk_leg_fr = capability.invoke("hypermedia.manifold.extrude", {{
    profile: leg_p,
    path: [[0.36, 0.70, 0.22], [0.34, 0.00, 0.20]],
    caps: true
}});
let desk_leg_bl = capability.invoke("hypermedia.manifold.extrude", {{
    profile: leg_p,
    path: [[-0.36, 0.70, -0.22], [-0.34, 0.00, -0.20]],
    caps: true
}});
let desk_leg_br = capability.invoke("hypermedia.manifold.extrude", {{
    profile: leg_p,
    path: [[0.36, 0.70, -0.22], [0.34, 0.00, -0.20]],
    caps: true
}});

{chr(10).join(chair_bits)}

{chr(10).join(pole_bits)}

{canvas_src}

let desk = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{
    title: "Folding timber table, camp chair",
    parts: [
        {{ key: "top", mesh: top, color: {TIMBER}, roughness: 0.58, metallic: 0.0 }},
        {{ key: "leg_fl", mesh: desk_leg_fl, color: {TIMBER}, roughness: 0.58, metallic: 0.0 }},
        {{ key: "leg_fr", mesh: desk_leg_fr, color: {TIMBER}, roughness: 0.58, metallic: 0.0 }},
        {{ key: "leg_bl", mesh: desk_leg_bl, color: {TIMBER}, roughness: 0.58, metallic: 0.0 }},
        {{ key: "leg_br", mesh: desk_leg_br, color: {TIMBER}, roughness: 0.58, metallic: 0.0 }},
{join_parts(chair_parts)}
    ]
}});

let awning = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{
    title: "Door-side sail-track awning",
    parts: [
{join_parts(awning_parts)}
    ]
}});

let base_p = capability.invoke("hypermedia.locus.construct", {{
    shape: "rectangle",
    width: 0.32,
    height: 0.22,
    radius: 0.008
}});
let laptop_base = capability.invoke("hypermedia.manifold.extrude", {{
    profile: base_p,
    path: [[0.0, 0.745, 0.02], [0.0, 0.760, 0.02]],
    caps: true
}});
let lid_p = capability.invoke("hypermedia.locus.construct", {{
    shape: "rectangle",
    width: 0.32,
    height: 0.22,
    radius: 0.008
}});
// Hinge at the +Z far edge so the screen faces the sitter (-Z).
let laptop_lid = capability.invoke("hypermedia.manifold.extrude", {{
    profile: lid_p,
    path: [[0.0, 0.760, 0.10], [0.0, 0.98, 0.18]],
    caps: true
}});
let laptop10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: laptop_base,
    albedo: charcoal
}});
let lid10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: laptop_lid,
    albedo: charcoal
}});

let mut asset = {{files: [
    {{key: "field-studio-operator.10d", resource: body.container_10d}},
    {{key: "field-studio-operator-opt.10d", resource: body.container_10d}},
    {{key: "field-studio-operator-shirt.10d", resource: shirt10d}},
    {{key: "field-studio-operator-shorts.10d", resource: shorts10d}},
    {{key: "field-studio-operator-hair.10d", resource: hair10d}},
    {{key: "field-studio-operator-desk.10d", resource: desk.container_10d}},
    {{key: "field-studio-operator-awning.10d", resource: awning.container_10d}},
    {{key: "field-studio-operator-laptop.10d", resource: laptop10d}},
    {{key: "field-studio-operator-laptop-lid.10d", resource: lid10d}},
    {{key: "field-studio-operator-turntable.png", resource: body.turntable_png}}
]}};
"""

OUT.write_text(vibe, encoding="utf-8")
print(f"wrote {OUT} ({OUT.stat().st_size} bytes)")


if __name__ == "__main__":
    pass
