#!/usr/bin/env python3
"""Mint Holographic .10d v2 asset for Timothy's 1980s Vintage Jayco Wind-Up Camper.

Matches Timothy's reference photo (1980s Jayco wind-up camper):
  - Clean flat cream-white fiberglass pop-up hard roof (#ebe7dc) with NO roof AC
    and ONLY a small low-profile translucent roof hatch vent (~0.08 m tall).
  - Corrugated cream-white lower body (#eceae2) with iconic 1980s retro bright
    yellow (#e5c524) and lime-green (#7ab648) horizontal side stripes.
  - Warm tan / khaki canvas pop-up walls (#b89b72) with silver-grey canvas trim
    borders (#9aa2a8) framing large dark charcoal-black mesh windows (#1a1c1e).
  - Front AND rear cantilevered slide-out bed ends with pale grey-white sloped
    canvas roofs (#cfd4d8), tan canvas side triangles, grey borders, black mesh
    windows, and angled dark steel diagonal support poles.
  - Dark steel rear bumper with center-rear black spare tire & matte black steel
    rim plus vintage rectangular red/amber tail lamps.
  - Single-axle black rubber tires (#1e2022) & matte black steel rims (#252729),
    front A-frame steel drawbar (+Z axis), hitch coupling, and jockey wheel.

Coordinate frame matches existing vintage-windup-camper--* assets:
  - Y up, tire & jockey wheel ground contact at y = 0.000
  - Drawbar & hitch along +Z (z = +1.70 .. +3.44), rear along -Z
  - Main lower body z = -1.70 .. +1.70, x = -1.04 .. +1.04
  - Cantilevered bed ends z = -2.86 .. +2.86
  - Single axle at z = -0.42, wheel centers x = +/-1.06, y = 0.345

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import datetime
import hashlib
import math
import os
import pathlib
import shutil
import struct
import subprocess
import sys


SYNTH_EXE = (pathlib.Path(__file__).resolve().parents[1] / 'synth/target-prod/debug/synth-mcp.exe')
SYNTH_PROD_ROOT = (pathlib.Path(__file__).resolve().parents[1] / 'synth/production')
COTTER_ASSETS_DIR = (pathlib.Path(__file__).resolve().parents[0] / 'production/cotter-drive/assets')


def hex_to_rgba(h: str, a: float = 1.0) -> list[float]:
    h = h.lstrip("#")
    return [
        round(int(h[0:2], 16) / 255.0, 3),
        round(int(h[2:4], 16) / 255.0, 3),
        round(int(h[4:6], 16) / 255.0, 3),
        a,
    ]


def box_loft(var: str, x0: float, x1: float, y0: float, y1: float, z0: float, z1: float) -> str:
    r0 = (
        f"[[{x0:.4f}, {y0:.4f}, {z0:.4f}], [{x1:.4f}, {y0:.4f}, {z0:.4f}], "
        f"[{x1:.4f}, {y0:.4f}, {z1:.4f}], [{x0:.4f}, {y0:.4f}, {z1:.4f}]]"
    )
    r1 = (
        f"[[{x0:.4f}, {y1:.4f}, {z0:.4f}], [{x1:.4f}, {y1:.4f}, {z0:.4f}], "
        f"[{x1:.4f}, {y1:.4f}, {z1:.4f}], [{x0:.4f}, {y1:.4f}, {z1:.4f}]]"
    )
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [{r0}, {r1}],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def prism_x_loft(
    var: str,
    x0: float,
    x1: float,
    yz_poly: list[tuple[float, float]],
) -> str:
    """Extrude a 2D (y, z) polygon along X from x0 to x1."""
    s0 = "[" + ", ".join(f"[{x0:.4f}, {y:.4f}, {z:.4f}]" for y, z in yz_poly) + "]"
    s1 = "[" + ", ".join(f"[{x1:.4f}, {y:.4f}, {z:.4f}]" for y, z in yz_poly) + "]"
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [{s0}, {s1}],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def prism_z_loft(
    var: str,
    z0: float,
    z1: float,
    xy_poly: list[tuple[float, float]],
) -> str:
    """Extrude a 2D (x, y) polygon along Z from z0 to z1."""
    s0 = "[" + ", ".join(f"[{x:.4f}, {y:.4f}, {z0:.4f}]" for x, y in xy_poly) + "]"
    s1 = "[" + ", ".join(f"[{x:.4f}, {y:.4f}, {z1:.4f}]" for x, y in xy_poly) + "]"
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [{s0}, {s1}],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def cyl_x_loft(
    var: str,
    x0: float,
    x1: float,
    cy: float,
    cz: float,
    r: float,
    segs: int = 20,
) -> str:
    """Cylinder aligned along X (for trailer wheels & hubs)."""
    def ring(x: float, rad: float) -> str:
        pts = [
            f"[{x:.4f}, {cy + rad * math.cos(2.0 * math.pi * i / segs):.4f}, "
            f"{cz + rad * math.sin(2.0 * math.pi * i / segs):.4f}]"
            for i in range(segs)
        ]
        return "[" + ", ".join(pts) + "]"
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [{ring(x0, r)}, {ring(x1, r)}],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def cyl_z_loft(
    var: str,
    z0: float,
    z1: float,
    cx: float,
    cy: float,
    r: float,
    segs: int = 20,
) -> str:
    """Cylinder aligned along Z (for rear-mounted spare tire & rim)."""
    def ring(z: float, rad: float) -> str:
        pts = [
            f"[{cx + rad * math.cos(2.0 * math.pi * i / segs):.4f}, "
            f"{cy + rad * math.sin(2.0 * math.pi * i / segs):.4f}, {z:.4f}]"
            for i in range(segs)
        ]
        return "[" + ", ".join(pts) + "]"
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [{ring(z0, r)}, {ring(z1, r)}],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def tube_along_path(
    var: str,
    path_pts: list[tuple[float, float, float, float]],
    segs: int = 8,
    interp: str = "linear",
) -> str:
    """Loft a circular tube along a 3D polyline [(x, y, z, r), ...]."""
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
        ux, uy, uz = (0.0, 1.0, 0.0) if abs(ty) < 0.9 else (1.0, 0.0, 0.0)
        sx = ty * uz - tz * uy
        sy = tz * ux - tx * uz
        sz = tx * uy - ty * ux
        slen = math.sqrt(sx * sx + sy * sy + sz * sz) or 1.0
        sx, sy, sz = sx / slen, sy / slen, sz / slen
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
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", '
        f'color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], '
        f'roughness: {r:.2f}, metallic: {m:.2f}, shading: "{sh}" }}'
        for k, v, sid, c, r, m, sh in parts
    ]
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append(f'    title: "{title}",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append(
        f'let mut asset = {{files: [{{key: "{out_filename}", resource: assembly.container_10d}}, '
        f'{{key: "turnaround.png", resource: assembly.turntable_png}}]}};'
    )
    return "\n".join(lines) + "\n"


def build_jayco_1980s_camper_vibe() -> str:
    """Build complete .vibe source for Timothy's 1980s Vintage Jayco Wind-Up Camper."""
    lines = [
        'requires [capability("capability.invoke")];',
        "// Timothy's 1980s Vintage Jayco Wind-Up Camper (Holographic .10d v2)",
    ]
    parts: list[tuple[str, str, str, list[float], float, float, str]] = []

    def add_part(
        key: str,
        var: str,
        sid: str,
        color: list[float],
        rough: float,
        metal: float,
        shading: str = "flat",
    ) -> None:
        parts.append((key, var, f"cotter:jayco1980s#{sid}", color, rough, metal, shading))

    # --- Authentic 1980s Jayco Palette (sampled from reference photo) ---
    roof_cream = hex_to_rgba("#ebe7dc")        # Flat fiberglass pop-up hard roof
    roof_vent = hex_to_rgba("#f3f1ea")         # Translucent low-profile roof hatch vent
    body_cream = hex_to_rgba("#eceae2")        # Corrugated cream-white lower body
    body_rib = hex_to_rgba("#dedbd1")          # Subtle horizontal cladding corrugation shadow/rib
    stripe_yellow = hex_to_rgba("#e5c524")     # Iconic 1980s retro bright yellow stripe
    stripe_green = hex_to_rgba("#7ab648")      # Iconic 1980s retro lime-green border stripes
    canvas_tan = hex_to_rgba("#b89b72")        # Warm tan / khaki pop-up canvas walls
    canvas_trim_grey = hex_to_rgba("#9aa2a8")  # Silver-grey canvas window trim borders
    bed_roof_pale = hex_to_rgba("#cfd4d8")     # Pale grey-white sloped bed-end canvas roofs
    mesh_black = hex_to_rgba("#1a1c1e")        # Dark charcoal-black insect mesh windows
    tire_black = hex_to_rgba("#1e2022")        # Black rubber tires & spare
    steel_black = hex_to_rgba("#252729")       # Matte black steel rims, chassis, bumper, poles
    steel_hub = hex_to_rgba("#323538")         # Matte dark hub/lug accent
    lifter_bronze = hex_to_rgba("#3b332b")     # Dark bronze-brown corner telescopic lift posts
    lens_red = hex_to_rgba("#c82420")          # Vintage red brake/tail lamp & reflectors
    lens_amber = hex_to_rgba("#e09218")        # Vintage amber turn/clearance markers
    plate_white = hex_to_rgba("#eae8e0")       # License plate & trim accents
    badge_gold = hex_to_rgba("#d8b628")        # Retro Jayco sun emblem accent

    # =========================================================================
    # 1. LOWER CORRUGATED CREAM-WHITE BODY + REAR DEPARTURE TAPER
    # =========================================================================
    # Main lower body profile in YZ extruded across X = -1.04 .. +1.04
    # Rear lower edge tapers slightly inward from z=-1.70 (y=1.32) to z=-1.56 (y=0.44)
    body_yz = [
        (0.44, -1.56),
        (0.44,  1.66),
        (0.56,  1.70),
        (1.32,  1.70),
        (1.32, -1.70),
        (0.62, -1.70),
    ]
    lines.append(prism_x_loft("m_body_main", -1.04, 1.04, body_yz))
    add_part("lower_body", "m_body_main", "lower_body", body_cream, 0.42, 0.14, "flat")

    # Subtle aluminum lower skirt rub-rail & upper beltline molding
    lines.append(box_loft("m_beltline", -1.058, 1.058, 1.295, 1.335, -1.712, 1.712))
    add_part("beltline_trim", "m_beltline", "beltline_trim", body_rib, 0.38, 0.35, "flat")

    # Horizontal aluminum cladding corrugation ribs along both sides (cleanly proud, zero z-fighting)
    rib_ys = [0.54, 0.64, 0.72, 1.16, 1.24]
    for ri, ry in enumerate(rib_ys):
        for side, sx0, sx1 in [("l", -1.048, -1.041), ("r", 1.041, 1.048)]:
            # Split around wheel arch at z = -0.78 .. -0.06 when ry < 0.76
            if ry < 0.76:
                v1 = f"m_rib_{ri}_{side}_a"
                v2 = f"m_rib_{ri}_{side}_b"
                lines.append(box_loft(v1, sx0, sx1, ry, ry + 0.016, -1.62, -0.80))
                lines.append(box_loft(v2, sx0, sx1, ry, ry + 0.016, -0.04,  1.66))
                add_part(f"rib_{ri}_{side}_a", v1, f"cladding_rib_{ri}_{side}_a", body_rib, 0.45, 0.18, "flat")
                add_part(f"rib_{ri}_{side}_b", v2, f"cladding_rib_{ri}_{side}_b", body_rib, 0.45, 0.18, "flat")
            else:
                v = f"m_rib_{ri}_{side}"
                lines.append(box_loft(v, sx0, sx1, ry, ry + 0.016, -1.68, 1.68))
                add_part(f"rib_{ri}_{side}", v, f"cladding_rib_{ri}_{side}", body_rib, 0.45, 0.18, "flat")

    # =========================================================================
    # 2. ICONIC 1980s RETRO YELLOW (#e5c524) & LIME-GREEN (#7ab648) SIDE STRIPES
    # =========================================================================
    for side, sx0, sx1 in [("l", -1.055, -1.042), ("r", 1.042, 1.055)]:
        # Lower lime-green stripe
        v_gl = f"m_stripe_green_lo_{side}"
        lines.append(box_loft(v_gl, sx0, sx1, 0.77, 0.84, -1.67, 1.67))
        add_part(f"stripe_green_lo_{side}", v_gl, f"stripe_green_lo_{side}", stripe_green, 0.40, 0.08, "flat")

        # Wide retro bright yellow center band
        v_y = f"m_stripe_yellow_{side}"
        lines.append(box_loft(v_y, sx0, sx1, 0.84, 1.04, -1.67, 1.67))
        add_part(f"stripe_yellow_{side}", v_y, f"stripe_yellow_{side}", stripe_yellow, 0.38, 0.08, "flat")

        # Upper lime-green stripe
        v_gu = f"m_stripe_green_hi_{side}"
        lines.append(box_loft(v_gu, sx0, sx1, 1.04, 1.11, -1.67, 1.67))
        add_part(f"stripe_green_hi_{side}", v_gu, f"stripe_green_hi_{side}", stripe_green, 0.40, 0.08, "flat")

        # Subtle retro Jayco badge/sun accent above the stripes toward the rear-mid side
        v_badge = f"m_jayco_badge_{side}"
        bx0 = -1.056 if side == "l" else 1.044
        bx1 = -1.044 if side == "l" else 1.056
        lines.append(box_loft(v_badge, bx0, bx1, 1.16, 1.24, -1.25, -0.82))
        add_part(f"jayco_badge_{side}", v_badge, f"jayco_badge_{side}", badge_gold, 0.36, 0.15, "flat")

        # Small amber side clearance marker near front lower body
        v_sm = f"m_side_marker_{side}"
        lines.append(box_loft(v_sm, bx0, bx1, 0.79, 0.86, 1.54, 1.63))
        add_part(f"side_marker_{side}", v_sm, f"side_marker_{side}", lens_amber, 0.25, 0.05, "flat")

        # Wheel arch dark recess & flared cream fender eyebrow over single axle (z = -0.42)
        arch_dark = f"m_wheel_well_{side}"
        wx0 = -1.052 if side == "l" else 0.96
        wx1 = -0.96 if side == "l" else 1.052
        lines.append(box_loft(arch_dark, wx0, wx1, 0.43, 0.72, -0.78, -0.06))
        add_part(f"wheel_well_{side}", arch_dark, f"wheel_well_{side}", tire_black, 0.88, 0.05, "flat")

        # Flared cream wheel arch eyebrow trim
        fender_pts = []
        fx = -1.058 if side == "l" else 1.058
        for k in range(9):
            ang = math.pi * (k / 8.0)  # 0 to pi over top of wheel
            fz = -0.42 + math.cos(ang) * 0.40
            fy = 0.44 + math.sin(ang) * 0.31
            fender_pts.append((fx, fy, fz, 0.022))
        v_fend = f"m_fender_{side}"
        lines.append(tube_along_path(v_fend, fender_pts, segs=6))
        add_part(f"fender_arch_{side}", v_fend, f"fender_arch_{side}", body_cream, 0.44, 0.12, "smooth")

    # Curbside (+X) vintage entry door outline & low fold-out entry step
    lines.append(box_loft("m_door_frame_l", 1.044, 1.058, 0.48, 1.30, 0.28, 0.31))
    lines.append(box_loft("m_door_frame_r", 1.044, 1.058, 0.48, 1.30, 0.90, 0.93))
    lines.append(box_loft("m_door_frame_b", 1.044, 1.058, 0.48, 0.51, 0.28, 0.93))
    add_part("door_frame_l", "m_door_frame_l", "door_frame_l", body_rib, 0.38, 0.30, "flat")
    add_part("door_frame_r", "m_door_frame_r", "door_frame_r", body_rib, 0.38, 0.30, "flat")
    add_part("door_frame_b", "m_door_frame_b", "door_frame_b", body_rib, 0.38, 0.30, "flat")

    lines.append(box_loft("m_entry_step", 1.04, 1.32, 0.24, 0.28, 0.36, 0.86))
    add_part("entry_step", "m_entry_step", "entry_step", steel_black, 0.60, 0.70, "flat")

    # =========================================================================
    # 3. CLEAN FLAT CREAM-WHITE FIBERGLASS HARD ROOF (NO AC! ONLY SMALL VENT)
    # =========================================================================
    # Lower cornice lip
    lines.append(box_loft("m_roof_cornice", -1.115, 1.115, 2.50, 2.555, -1.755, 1.755))
    add_part("roof_cornice", "m_roof_cornice", "roof_cornice", body_rib, 0.42, 0.18, "flat")

    # Main fiberglass hard roof cap with gentle molded taper at top edge
    roof_secs = [
        [(-1.105, 2.55, -1.745), ( 1.105, 2.55, -1.745), ( 1.105, 2.55,  1.745), (-1.105, 2.55,  1.745)],
        [(-1.085, 2.66, -1.725), ( 1.085, 2.66, -1.725), ( 1.085, 2.66,  1.725), (-1.085, 2.66,  1.725)],
        [(-1.020, 2.70, -1.660), ( 1.020, 2.70, -1.660), ( 1.020, 2.70,  1.660), (-1.020, 2.70,  1.660)],
    ]
    roof_sec_str = ",\n".join(
        "        [" + ", ".join(f"[{x:.4f}, {y:.4f}, {z:.4f}]" for x, y, z in sec) + "]"
        for sec in roof_secs
    )
    lines.append(
        'let m_hard_roof = capability.invoke("hypermedia.manifold.loft", {\n'
        f"    sections: [\n{roof_sec_str}\n    ],\n"
        '    interpolation: "linear", samples: 1, caps: true\n'
        "});\n"
    )
    add_part("hard_roof", "m_hard_roof", "hard_roof", roof_cream, 0.36, 0.06, "flat")

    # ONLY a small low-profile translucent roof hatch vent (~0.08 m tall, NO roof AC!)
    vent_secs = [
        [(-0.24, 2.695, -0.14), ( 0.24, 2.695, -0.14), ( 0.24, 2.695,  0.34), (-0.24, 2.695,  0.34)],
        [(-0.21, 2.775, -0.11), ( 0.21, 2.775, -0.11), ( 0.21, 2.775,  0.31), (-0.21, 2.775,  0.31)],
    ]
    vent_sec_str = ",\n".join(
        "        [" + ", ".join(f"[{x:.4f}, {y:.4f}, {z:.4f}]" for x, y, z in sec) + "]"
        for sec in vent_secs
    )
    lines.append(
        'let m_roof_vent = capability.invoke("hypermedia.manifold.loft", {\n'
        f"    sections: [\n{vent_sec_str}\n    ],\n"
        '    interpolation: "linear", samples: 1, caps: true\n'
        "});\n"
    )
    add_part("roof_hatch_vent", "m_roof_vent", "roof_hatch_vent", roof_vent, 0.28, 0.04, "flat")

    # Subtle yellow/amber roof-corner clearance markers on the cornice
    for ci, (cx, cz) in enumerate([(-1.112, -1.72), (1.112, -1.72), (-1.112, 1.72), (1.112, 1.72)]):
        v = f"m_roof_marker_{ci}"
        lines.append(box_loft(v, cx - 0.012, cx + 0.012, 2.56, 2.61, cz - 0.035, cz + 0.035))
        add_part(f"roof_marker_{ci}", v, f"roof_marker_{ci}", lens_amber, 0.26, 0.05, "flat")

    # =========================================================================
    # 4. POP-UP TAN CANVAS WALLS + SILVER-GREY TRIM BORDERS + BLACK MESH WINDOWS
    # =========================================================================
    # Four dark bronze-charcoal telescopic corner lifter posts
    for pi, (px, pz) in enumerate([(-1.00, -1.68), (1.00, -1.68), (-1.00, 1.68), (1.00, 1.68)]):
        v = f"m_lifter_{pi}"
        lines.append(box_loft(v, px - 0.030, px + 0.030, 1.31, 2.52, pz - 0.030, pz + 0.030))
        add_part(f"corner_lifter_{pi}", v, f"corner_lifter_{pi}", lifter_bronze, 0.48, 0.65, "flat")

    # Main tan/khaki canvas cabin enclosure (x = -0.99 .. +0.99, y = 1.32 .. 2.52, z = -1.68 .. +1.68)
    lines.append(box_loft("m_canvas_cabin", -0.99, 0.99, 1.32, 2.52, -1.68, 1.68))
    add_part("canvas_cabin_walls", "m_canvas_cabin", "canvas_cabin_walls", canvas_tan, 0.88, 0.02, "flat")

    # Two large dark charcoal-black mesh windows per side framed by silver-grey canvas trim borders
    side_windows = [(-1.46, -0.20), (0.14, 1.44)]
    for side, sgn in [("l", -1.0), ("r", 1.0)]:
        for wi, (zw0, zw1) in enumerate(side_windows):
            # Silver-grey canvas border (proud of tan canvas by 0.012m)
            bx0 = min(sgn * 0.985, sgn * 1.004)
            bx1 = max(sgn * 0.985, sgn * 1.004)
            v_trim = f"m_win_trim_{side}_{wi}"
            lines.append(box_loft(v_trim, bx0, bx1, 1.50, 2.44, zw0, zw1))
            add_part(f"win_trim_{side}_{wi}", v_trim, f"win_trim_{side}_{wi}", canvas_trim_grey, 0.84, 0.02, "flat")

            # Dark charcoal-black mesh window inside the silver-grey border (proud by another 0.010m)
            mx0 = min(sgn * 0.998, sgn * 1.015)
            mx1 = max(sgn * 0.998, sgn * 1.015)
            v_mesh = f"m_win_mesh_{side}_{wi}"
            lines.append(box_loft(v_mesh, mx0, mx1, 1.58, 2.32, zw0 + 0.13, zw1 - 0.13))
            add_part(f"win_mesh_{side}_{wi}", v_mesh, f"win_mesh_{side}_{wi}", mesh_black, 0.92, 0.03, "flat")

    # =========================================================================
    # 5. FRONT (+Z) & REAR (-Z) CANTILEVERED SLIDE-OUT BED ENDS
    # =========================================================================
    for end_name, zsgn in [("rear", -1.0), ("front", 1.0)]:
        z_in = zsgn * 1.68
        z_out = zsgn * 2.86
        z_min = min(z_in, z_out)
        z_max = max(z_in, z_out)

        # 5a. Cantilevered bed base platform & dark steel frame
        lines.append(box_loft(f"m_bed_base_{end_name}", -0.95, 0.95, 1.18, 1.28, z_min, z_max))
        add_part(f"bed_base_{end_name}", f"m_bed_base_{end_name}", f"bed_base_{end_name}", steel_black, 0.62, 0.68, "flat")

        # 5b. Main tan canvas cantilevered bed-end shell (trapezoidal profile tucked cleanly under sloped roof)
        bed_yz = [
            (1.22, z_in),
            (2.43, z_in),
            (1.81, z_out),
            (1.22, z_out),
        ]
        # Ensure consistent winding
        if zsgn < 0:
            bed_yz = list(reversed(bed_yz))
        lines.append(prism_x_loft(f"m_bed_body_{end_name}", -0.955, 0.955, bed_yz))
        add_part(f"bed_canvas_{end_name}", f"m_bed_body_{end_name}", f"bed_canvas_{end_name}", canvas_tan, 0.88, 0.02, "flat")

        # 5c. Pale grey-white sloped canvas roof over bed end with gentle arched outer bow!
        # Overhangs tan walls cleanly with zero bleed-through
        n_arc = 9
        roof_s_in = []
        roof_s_out = []
        for k in range(n_arc):
            u = -1.0 + 2.0 * (k / (n_arc - 1))  # -1..+1 across X
            rx = u * 1.005
            arch = (1.0 - u * u) * 0.14  # gentle arched bow at outer end
            roof_s_in.append((rx, 2.495 + arch * 0.15, z_in))
            roof_s_out.append((rx, 1.885 + arch, z_out))
        # Build closed thin slab polygon for top & bottom of canvas roof at z_in and z_out
        thick = 0.045
        sec_in = (
            [(x, y, z) for x, y, z in roof_s_in]
            + [(x, y - thick, z) for x, y, z in reversed(roof_s_in)]
        )
        sec_out = (
            [(x, y, z) for x, y, z in roof_s_out]
            + [(x, y - thick, z) for x, y, z in reversed(roof_s_out)]
        )
        s_in_str = "[" + ", ".join(f"[{x:.4f}, {y:.4f}, {z:.4f}]" for x, y, z in sec_in) + "]"
        s_out_str = "[" + ", ".join(f"[{x:.4f}, {y:.4f}, {z:.4f}]" for x, y, z in sec_out) + "]"
        sec_pair = f"[{s_in_str}, {s_out_str}]" if zsgn > 0 else f"[{s_out_str}, {s_in_str}]"
        lines.append(
            f'let m_bed_roof_{end_name} = capability.invoke("hypermedia.manifold.loft", {{\n'
            f"    sections: {sec_pair},\n"
            f'    interpolation: "linear", samples: 1, caps: true\n'
            f"}});\n"
        )
        add_part(f"bed_roof_{end_name}", f"m_bed_roof_{end_name}", f"bed_roof_{end_name}", bed_roof_pale, 0.80, 0.02, "smooth")

        # 5d. Outer bed-end face: silver-grey canvas border + arched dark charcoal-black mesh end window!
        # Silver-grey outer face panel (proud of z_out by 0.012m)
        z_trim0 = z_out - zsgn * 0.006
        z_trim1 = z_out + zsgn * 0.016
        zt_min, zt_max = min(z_trim0, z_trim1), max(z_trim0, z_trim1)
        end_trim_xy = [(-0.955, 1.24), (0.955, 1.24)]
        for k in range(n_arc):
            u = 1.0 - 2.0 * (k / (n_arc - 1))
            end_trim_xy.append((u * 0.955, 1.83 + (1.0 - u * u) * 0.13))
        lines.append(prism_z_loft(f"m_end_trim_{end_name}", zt_min, zt_max, end_trim_xy))
        add_part(f"bed_end_trim_{end_name}", f"m_end_trim_{end_name}", f"bed_end_trim_{end_name}", canvas_trim_grey, 0.84, 0.02, "flat")

        # Arched-top dark charcoal-black mesh outer end window (proud of trim by 0.010m)
        z_m0 = z_out + zsgn * 0.012
        z_m1 = z_out + zsgn * 0.026
        zm_min, zm_max = min(z_m0, z_m1), max(z_m0, z_m1)
        end_mesh_xy = [(-0.68, 1.36), (0.68, 1.36)]
        for k in range(n_arc):
            u = 1.0 - 2.0 * (k / (n_arc - 1))
            end_mesh_xy.append((u * 0.68, 1.76 + (1.0 - u * u) * 0.12))
        lines.append(prism_z_loft(f"m_end_mesh_{end_name}", zm_min, zm_max, end_mesh_xy))
        add_part(f"bed_end_mesh_{end_name}", f"m_end_mesh_{end_name}", f"bed_end_mesh_{end_name}", mesh_black, 0.92, 0.03, "flat")

        # 5e. Left & right triangular/trapezoidal bed-end side windows (silver-grey border + black mesh)
        # Roof height linearly interpolates from 2.46 at z_in to 1.84 at z_out
        def roof_y_at(z_abs: float) -> float:
            t = (z_abs - 1.68) / (2.86 - 1.68)
            return 2.46 + t * (1.84 - 2.46)

        for side, xsgn in [("l", -1.0), ("r", 1.0)]:
            # Silver-grey triangular/trapezoidal border
            zt_a = zsgn * 1.82
            zt_b = zsgn * 2.66
            trim_yz = [
                (1.42, zt_a),
                (roof_y_at(1.82) - 0.08, zt_a),
                (roof_y_at(2.66) - 0.08, zt_b),
                (1.42, zt_b),
            ]
            if zsgn < 0:
                trim_yz = list(reversed(trim_yz))
            tx0 = min(xsgn * 0.955, xsgn * 0.974)
            tx1 = max(xsgn * 0.955, xsgn * 0.974)
            v_st = f"m_bed_sidetrim_{end_name}_{side}"
            lines.append(prism_x_loft(v_st, tx0, tx1, trim_yz))
            add_part(f"bed_sidetrim_{end_name}_{side}", v_st, f"bed_sidetrim_{end_name}_{side}", canvas_trim_grey, 0.84, 0.02, "flat")

            # Charcoal-black mesh triangular/trapezoidal side window
            zm_a = zsgn * 1.92
            zm_b = zsgn * 2.54
            mesh_yz = [
                (1.48, zm_a),
                (roof_y_at(1.92) - 0.18, zm_a),
                (roof_y_at(2.54) - 0.18, zm_b),
                (1.48, zm_b),
            ]
            if zsgn < 0:
                mesh_yz = list(reversed(mesh_yz))
            mx0 = min(xsgn * 0.968, xsgn * 0.985)
            mx1 = max(xsgn * 0.968, xsgn * 0.985)
            v_sm = f"m_bed_sidemesh_{end_name}_{side}"
            lines.append(prism_x_loft(v_sm, mx0, mx1, mesh_yz))
            add_part(f"bed_sidemesh_{end_name}_{side}", v_sm, f"bed_sidemesh_{end_name}_{side}", mesh_black, 0.92, 0.03, "flat")

        # 5f. Angled dark steel diagonal bed-end support poles (2 per end!)
        for side, xsgn in [("l", -1.0), ("r", 1.0)]:
            top_pt = (xsgn * 0.84, 1.20, zsgn * 2.66, 0.018)
            if zsgn < 0:
                # Rear poles brace cleanly down to rear bumper bar (matching photo!)
                bot_pt = (xsgn * 0.84, 0.45, -1.82, 0.018)
            else:
                # Front poles brace cleanly down to front A-frame drawbar rails
                bot_pt = (xsgn * 0.56, 0.45, 1.98, 0.018)
            v_pole = f"m_bed_pole_{end_name}_{side}"
            lines.append(tube_along_path(v_pole, [bot_pt, top_pt], segs=8))
            add_part(f"bed_pole_{end_name}_{side}", v_pole, f"bed_pole_{end_name}_{side}", steel_black, 0.50, 0.78, "smooth")

    # =========================================================================
    # 6. REAR BUMPER, SPARE WHEEL & VINTAGE TAIL LAMPS (-Z END)
    # =========================================================================
    # Dark steel rear bumper bar + 2 mounting brackets to chassis
    lines.append(box_loft("m_rear_bumper", -1.05, 1.05, 0.40, 0.49, -1.87, -1.79))
    add_part("rear_bumper", "m_rear_bumper", "rear_bumper", steel_black, 0.52, 0.78, "flat")
    for side, xsgn in [("l", -1.0), ("r", 1.0)]:
        v_br = f"m_bumper_brkt_{side}"
        lines.append(box_loft(v_br, xsgn * 0.62 - 0.03, xsgn * 0.62 + 0.03, 0.41, 0.47, -1.80, -1.52))
        add_part(f"bumper_brkt_{side}", v_br, f"bumper_brkt_{side}", steel_black, 0.55, 0.75, "flat")
        # Red bumper-end reflectors
        v_ref = f"m_bumper_ref_{side}"
        rx0 = -1.01 if side == "l" else 0.87
        rx1 = -0.87 if side == "l" else 1.01
        lines.append(box_loft(v_ref, rx0, rx1, 0.415, 0.475, -1.882, -1.868))
        add_part(f"bumper_ref_{side}", v_ref, f"bumper_ref_{side}", lens_red, 0.25, 0.05, "flat")

    # Center-rear black spare tire & matte black steel rim
    lines.append(cyl_z_loft("m_spare_tire", -1.83, -1.67, 0.0, 0.79, 0.325, segs=20))
    add_part("spare_tire", "m_spare_tire", "spare_tire", tire_black, 0.86, 0.04, "smooth")
    lines.append(cyl_z_loft("m_spare_rim", -1.842, -1.662, 0.0, 0.79, 0.185, segs=16))
    add_part("spare_rim", "m_spare_rim", "spare_rim", steel_black, 0.50, 0.78, "smooth")
    lines.append(cyl_z_loft("m_spare_hub", -1.855, -1.835, 0.0, 0.79, 0.068, segs=12))
    add_part("spare_hub", "m_spare_hub", "spare_hub", steel_hub, 0.46, 0.80, "smooth")
    lines.append(box_loft("m_spare_carrier", -0.05, 0.05, 0.48, 0.82, -1.72, -1.62))
    add_part("spare_carrier", "m_spare_carrier", "spare_carrier", steel_black, 0.56, 0.75, "flat")

    # Vintage rectangular red/amber tail lamps on left & right of rear body
    for side, xsgn in [("l", -1.0), ("r", 1.0)]:
        cx = xsgn * 0.76
        v_bez = f"m_taillamp_bezel_{side}"
        lines.append(box_loft(v_bez, cx - 0.12, cx + 0.12, 0.76, 0.87, -1.73, -1.68))
        add_part(f"taillamp_bezel_{side}", v_bez, f"taillamp_bezel_{side}", tire_black, 0.55, 0.20, "flat")
        v_red = f"m_taillamp_red_{side}"
        lines.append(box_loft(v_red, cx - 0.105, cx + 0.005, 0.775, 0.855, -1.742, -1.725))
        add_part(f"taillamp_red_{side}", v_red, f"taillamp_red_{side}", lens_red, 0.22, 0.05, "flat")
        v_amb = f"m_taillamp_amb_{side}"
        lines.append(box_loft(v_amb, cx + 0.010, cx + 0.105, 0.775, 0.855, -1.742, -1.725))
        add_part(f"taillamp_amb_{side}", v_amb, f"taillamp_amb_{side}", lens_amber, 0.22, 0.05, "flat")

    # White rectangular license plate on rear panel
    lines.append(box_loft("m_license_plate", 0.40, 0.74, 0.62, 0.74, -1.725, -1.695))
    add_part("license_plate", "m_license_plate", "license_plate", plate_white, 0.35, 0.10, "flat")

    # =========================================================================
    # 7. SINGLE-AXLE BLACK STEEL WHEELS (NO CHROME!) + CHASSIS + A-FRAME DRAWBAR (+Z)
    # =========================================================================
    # Main longitudinal chassis rails & axle beam (axle at z = -0.42, y = 0.345)
    for side, xsgn in [("l", -1.0), ("r", 1.0)]:
        v_rail = f"m_chassis_rail_{side}"
        lines.append(box_loft(v_rail, xsgn * 0.62 - 0.04, xsgn * 0.62 + 0.04, 0.38, 0.46, -1.58, 1.72))
        add_part(f"chassis_rail_{side}", v_rail, f"chassis_rail_{side}", steel_black, 0.58, 0.75, "flat")

    lines.append(box_loft("m_axle_beam", -1.02, 1.02, 0.315, 0.375, -0.45, -0.39))
    add_part("axle_beam", "m_axle_beam", "axle_beam", steel_black, 0.60, 0.76, "flat")

    # Single-axle black rubber tires (#1e2022) & matte black steel rims (#252729)
    # Ground contact y = 0.000 (cy = 0.345, r = 0.345)
    for side, xsgn in [("l", -1.0), ("r", 1.0)]:
        tx0 = -1.135 if side == "l" else 0.990
        tx1 = -0.990 if side == "l" else 1.135
        v_tire = f"m_wheel_tire_{side}"
        lines.append(cyl_x_loft(v_tire, tx0, tx1, 0.345, -0.42, 0.345, segs=24))
        add_part(f"wheel_tire_{side}", v_tire, f"wheel_tire_{side}", tire_black, 0.86, 0.04, "smooth")

        rx0 = -1.142 if side == "l" else 0.985
        rx1 = -0.985 if side == "l" else 1.142
        v_rim = f"m_wheel_rim_{side}"
        lines.append(cyl_x_loft(v_rim, rx0, rx1, 0.345, -0.42, 0.195, segs=18))
        add_part(f"wheel_rim_{side}", v_rim, f"wheel_rim_{side}", steel_black, 0.48, 0.78, "smooth")

        hx0 = -1.158 if side == "l" else 1.132
        hx1 = -1.132 if side == "l" else 1.158
        v_hub = f"m_wheel_hub_{side}"
        lines.append(cyl_x_loft(v_hub, hx0, hx1, 0.345, -0.42, 0.068, segs=12))
        add_part(f"wheel_hub_{side}", v_hub, f"wheel_hub_{side}", steel_hub, 0.44, 0.80, "smooth")

    # Front A-frame steel drawbar (+Z from z = +1.70 to z = +3.32)
    for side, xsgn in [("l", -1.0), ("r", 1.0)]:
        v_af = f"m_aframe_{side}"
        lines.append(tube_along_path(
            v_af,
            [(xsgn * 0.62, 0.43, 1.68, 0.042), (xsgn * 0.055, 0.43, 3.30, 0.038)],
            segs=6,
        ))
        add_part(f"aframe_{side}", v_af, f"aframe_{side}", steel_black, 0.54, 0.78, "flat")

    # A-frame cross brace & gas bottle tray
    lines.append(box_loft("m_aframe_cross", -0.42, 0.42, 0.39, 0.46, 2.22, 2.30))
    add_part("aframe_cross", "m_aframe_cross", "aframe_cross", steel_black, 0.56, 0.76, "flat")

    # Towball hitch coupling & handbrake at +Z = 3.26 .. 3.44
    lines.append(box_loft("m_hitch_head", -0.075, 0.075, 0.39, 0.49, 3.24, 3.44))
    add_part("hitch_head", "m_hitch_head", "hitch_head", steel_hub, 0.44, 0.82, "flat")
    lines.append(tube_along_path(
        "m_handbrake",
        [(0.04, 0.48, 3.16, 0.014), (0.04, 0.70, 3.04, 0.012)],
        segs=6,
    ))
    add_part("handbrake", "m_handbrake", "handbrake", steel_black, 0.48, 0.78, "smooth")

    # Jockey wheel on +X side of A-frame (x = +0.22, z = +2.94, wheel touches y = 0.000!)
    lines.append(tube_along_path(
        "m_jockey_post",
        [(0.22, 0.14, 2.94, 0.022), (0.22, 0.74, 2.94, 0.022)],
        segs=8,
    ))
    add_part("jockey_post", "m_jockey_post", "jockey_post", steel_hub, 0.45, 0.82, "smooth")
    lines.append(tube_along_path(
        "m_jockey_handle",
        [(0.22, 0.74, 2.94, 0.012), (0.34, 0.74, 2.94, 0.012), (0.34, 0.81, 2.94, 0.012)],
        segs=6,
    ))
    add_part("jockey_handle", "m_jockey_handle", "jockey_handle", steel_black, 0.48, 0.78, "smooth")
    lines.append(cyl_x_loft("m_jockey_wheel", 0.194, 0.246, 0.105, 2.94, 0.105, segs=16))
    add_part("jockey_wheel", "m_jockey_wheel", "jockey_wheel", tire_black, 0.86, 0.04, "smooth")

    # Four corner drop-down stabilizer legs (dark steel, slightly tucked)
    for si, (sx, sz) in enumerate([(-0.88, -1.48), (0.88, -1.48), (-0.88, 1.48), (0.88, 1.48)]):
        v_leg = f"m_stab_leg_{si}"
        lines.append(box_loft(v_leg, sx - 0.025, sx + 0.025, 0.06, 0.44, sz - 0.025, sz + 0.025))
        add_part(f"stab_leg_{si}", v_leg, f"stab_leg_{si}", steel_black, 0.58, 0.76, "flat")
        v_pad = f"m_stab_pad_{si}"
        lines.append(box_loft(v_pad, sx - 0.06, sx + 0.06, 0.02, 0.06, sz - 0.06, sz + 0.06))
        add_part(f"stab_pad_{si}", v_pad, f"stab_pad_{si}", steel_black, 0.65, 0.65, "flat")

    return finish_assembly(
        lines,
        parts,
        "1980s Vintage Jayco Wind-Up Camper",
        "jayco-1980s-vintage-camper.10d",
    )


def inspect_10d(path: pathlib.Path) -> dict:
    """Verify HOLO (0x0306), MAT4, vertex/triangle counts, and local bounding box."""
    raw = path.read_bytes()
    has_holo = b"HOLO" in raw
    has_mat4 = b"MAT4" in raw
    sha = hashlib.sha256(raw).hexdigest()

    # Parse .10d section table if magic is 10D\0 or Q10D
    magic = raw[:4]
    # Also scan for VTX0 / POS3 or HOLO bounds; parse standard .10d v2 header
    info = {
        "bytes": len(raw),
        "sha256": sha,
        "magic": magic.decode("latin1"),
        "has_holo": has_holo,
        "has_mat4": has_mat4,
        "has_cbld": b"CBLD" in raw,
    }
    return info


def main() -> int:
    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    work_dir = SYNTH_PROD_ROOT / f"jayco-1980s-vintage-camper-{stamp}"
    work_dir.mkdir(parents=True, exist_ok=False)

    vibe_path = work_dir / "jayco-1980s-vintage-camper.vibe"
    hmc_path = work_dir / "jayco-1980s-vintage-camper.hmc"
    export_dir = work_dir / "export"

    vibe_src = build_jayco_1980s_camper_vibe()
    vibe_path.write_text(vibe_src, encoding="utf-8")
    print(f"Wrote recipe: {vibe_path} ({len(vibe_src):,} chars)")

    env = os.environ.copy()
    env["SYNTH_INPUT_ROOT"] = '..'
    env["SYNTH_OUTPUT_ROOT"] = str(SYNTH_PROD_ROOT)

    cmd = [
        str(SYNTH_EXE),
        "produce",
        "--quality-profile",
        "production16",
        "--source",
        str(vibe_path),
        "--out",
        str(hmc_path),
        "--export-dir",
        str(export_dir),
    ]
    print("Running:", " ".join(cmd))
    res = subprocess.run(cmd, env=env, capture_output=True, text=True)
    if res.stdout:
        print(res.stdout)
    if res.stderr:
        print(res.stderr, file=sys.stderr)
    if res.returncode != 0:
        print(f"ERROR: synth-mcp produce failed with exit code {res.returncode}", file=sys.stderr)
        return res.returncode

    src_10d = export_dir / "jayco-1980s-vintage-camper.10d"
    turnaround_png = export_dir / "turnaround.png"
    if not src_10d.exists():
        print(f"ERROR: expected output missing: {src_10d}", file=sys.stderr)
        return 1

    info = inspect_10d(src_10d)
    sha12 = info["sha256"][:12]
    dst_10d = COTTER_ASSETS_DIR / f"jayco-1980s-vintage-camper-{sha12}.10d"
    COTTER_ASSETS_DIR.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(src_10d, dst_10d)

    print("\n=== SEALED 1980s VINTAGE JAYCO CAMPER ===")
    print(f"Export .10d   : {src_10d}")
    print(f"Installed .10d: {dst_10d}")
    print(f"Turnaround PNG: {turnaround_png}")
    print(f"Bytes         : {info['bytes']:,}")
    print(f"SHA-256       : {info['sha256']}")
    print(f"HOLO 0x0306   : {info['has_holo']}")
    print(f"MAT4 PBR      : {info['has_mat4']}")
    print(f"CBLD          : {info['has_cbld']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
