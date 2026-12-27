#!/usr/bin/env python3
"""Generate upgraded Synth v2 .vibe production recipes for Cotter Valley wildlife & civic assets.

1. Wildlife (from eco-intent canonical zoological CAD, stripped of museum ground pads/fake
   plastic branches & internal X-ray meshes for crisp, high-detail real-time open-world use):
   - macropus-giganteus-v2.vibe       (Eastern Grey Kangaroo — grounded alert/graze, richer warm pelage)
   - macropus-giganteus-hop-v2.vibe   (Eastern Grey Kangaroo — dynamic mid-hop saltatorial bound pose!)
   - vombatus-ursinus-v2.vibe         (Bare-nosed Wombat — rich grizzled Tablelands pelage, zero pad)
   - wallabia-bicolor-v2.vibe         (Swamp Wallaby — rich dark chocolate + rufous belly, zero pad)
   - dacelo-novaeguineae-flight-v2.vibe (Laughing Kookaburra — spread-wing soaring flight, zero fake branch!)
   - ornithorhynchus-anatinus-v2.vibe (Platypus — sleek swimming monotreme, zero pad)
2. Civic / Camp Gateway Assets (replacing boxy toy-like pavilions):
   - commons-rig-workshop-v2.vibe     (Australian Spotted Gum timber & Colorbond Field Studio Workshop)
   - cotter-picnic-shelter-v2.vibe    (ACT Parks Cotter Reserve Hardwood & Colorbond Picnic Shelter)

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import math
import pathlib
import re

ECO = (pathlib.Path(__file__).resolve().parents[1] / 'eco-intent')
OUT = (pathlib.Path(__file__).resolve().parents[0] / 'production/cotter-drive/synth-v2-vibes')


def strip_parts_from_vibe(
    src_text: str,
    out_key: str,
    drop_keys: set[str],
    drop_prefixes: tuple[str, ...] = ("osteology_", "myology_"),
    color_replacements: list[tuple[str, str]] | None = None,
    y_shift: float = 0.0,
    hop_transform: bool = False,
    add_kookaburra_wings: bool = False,
) -> str:
    """Cleanly filter assembly parts, keep only assembly .10d export, optionally refine pose/colours."""
    # Optional coordinate transform on 3-float vertex tuples [x, y, z] inside loft sections
    if y_shift != 0.0 or hop_transform:
        # We only transform numeric [x, y, z] triples BEFORE `let assembly =`
        split_idx = src_text.find("let assembly =")
        head = src_text[:split_idx]
        tail = src_text[split_idx:]

        coord_re = re.compile(r"\[(-?\d+\.\d+),\s*(-?\d+\.\d+),\s*(-?\d+\.\d+)\]")

        def xform_coord(m: re.Match[str]) -> str:
            x, y, z = float(m.group(1)), float(m.group(2)), float(m.group(3))
            if y_shift != 0.0:
                y += y_shift
            if hop_transform:
                # Smooth, C-infinity continuous bounding posture (zero sharp creases across thighs):
                # Pivot at hip (0, 0.54, -0.10): smooth tanh transition between upper body (+24 deg forward),
                # hind legs (-22 deg backward extension), and horizontal counterbalance tail (-24 deg lift).
                py, pz = 0.54, -0.10
                dy, dz = y - py, z - pz
                w_tail = 0.5 * (1.0 + math.tanh((-0.24 - z) * 9.0)) * 0.5 * (1.0 + math.tanh((0.70 - y) * 6.0))
                w_upper = 0.5 * (1.0 + math.tanh((y - 0.60) * 5.5)) * (1.0 - w_tail)
                w_legs = (1.0 - w_upper) * (1.0 - w_tail)
                ang = math.radians(24.0 * w_upper - 20.0 * w_legs - 24.0 * w_tail)
                ny = py + dy * math.cos(ang) + dz * math.sin(ang) + 0.08 * w_tail
                nz = pz - dy * math.sin(ang) + dz * math.cos(ang)
                y, z = ny, nz
            return f"[{x:.5f}, {y:.5f}, {z:.5f}]"

        head = coord_re.sub(xform_coord, head)
        src_text = head + tail

    # Filter parts inside `parts: [ ... ]`
    lines = src_text.splitlines()
    out_lines: list[str] = []
    in_parts = False
    for line in lines:
        if "parts: [" in line:
            in_parts = True
            out_lines.append(line)
            continue
        if in_parts:
            if line.strip().startswith("]"):
                # Inject spread wings for flying kookaburra right before closing `]`!
                if add_kookaburra_wings:
                    out_lines.append('        { key: "flight_wing_left", mesh: m_flight_wing_l, semantic_id: "UBERON:0000023#flight_wing_left", color: [0.270, 0.185, 0.130, 1.0], roughness: 0.78, metallic: 0.01, shading: "smooth" },')
                    out_lines.append('        { key: "flight_wing_right", mesh: m_flight_wing_r, semantic_id: "UBERON:0000023#flight_wing_right", color: [0.270, 0.185, 0.130, 1.0], roughness: 0.78, metallic: 0.01, shading: "smooth" },')
                    out_lines.append('        { key: "flight_covert_azure_left", mesh: m_wing_azure_l, semantic_id: "UBERON:0000023#flight_covert_azure_left", color: [0.160, 0.560, 0.800, 1.0], roughness: 0.62, metallic: 0.04, shading: "smooth" },')
                    out_lines.append('        { key: "flight_covert_azure_right", mesh: m_wing_azure_r, semantic_id: "UBERON:0000023#flight_covert_azure_right", color: [0.160, 0.560, 0.800, 1.0], roughness: 0.62, metallic: 0.04, shading: "smooth" }')
                in_parts = False
                out_lines.append(line)
                continue
            km = re.search(r'key:\s*"([^"]+)"', line)
            if km:
                k = km.group(1)
                if k in drop_keys or any(k.startswith(pref) for pref in drop_prefixes):
                    continue
                if add_kookaburra_wings and ("folded" in k.lower() or "wing_covert" in k.lower() or "primary" in k.lower() or "secondary" in k.lower()):
                    # Keep folded wing tucked lightly OR drop bulky folded wing shells so spread flight wings read cleanly
                    if "wing_" in k.lower() or "primary" in k.lower() or "secondary" in k.lower():
                        continue
            out_lines.append(line)
            continue
        out_lines.append(line)

    merged = "\n".join(out_lines)

    # Fix trailing comma before `]` inside parts array (in case the last kept item had a comma)
    merged = re.sub(r",\s*\n(\s*\])", r"\n\1", merged)

    # Inject flight wing meshes right before `let assembly =` for kookaburra
    if add_kookaburra_wings:
        wing_code = build_kookaburra_flight_wings_vibe()
        merged = merged.replace("let assembly =", wing_code + "\nlet assembly =", 1)

    if color_replacements:
        for old_c, new_c in color_replacements:
            merged = merged.replace(old_c, new_c)

    # Replace tail after `let assembly = ... });` with clean export of the .10d + turnaround preview
    asm_start = merged.find("let assembly =")
    asm_end = merged.find("});", asm_start)
    if asm_end == -1:
        raise RuntimeError(f"Could not find end of assembly block for {out_key}")
    clean_body = merged[: asm_end + 3]

    # Also keep biomechanical rig check for kangaroo!
    extra_footer = f"""

let mut asset = {{files: [
    {{key: "{out_key}", resource: assembly.container_10d}},
    {{key: "turnaround.png", resource: assembly.turntable_png}}
]}};
"""
    return clean_body + extra_footer


def loft_section_ring(cx: float, cy: float, cz: float, rx: float, ry: float, rz: float, n: int = 12) -> str:
    pts = []
    for i in range(n):
        a = (i / n) * 2.0 * math.pi
        ca, sa = math.cos(a), math.sin(a)
        px = cx + rx * ca
        py = cy + ry * sa
        pz = cz + rz * ca
        pts.append(f"[{px:.5f}, {py:.5f}, {pz:.5f}]")
    return "[" + ", ".join(pts) + "]"


def build_kookaburra_flight_wings_vibe() -> str:
    """Build sweeping arched kookaburra wings (0.82 m wingspan) with sky-blue covert patches."""
    def wing_loft(var_name: str, sign: float, span_min: float, span_max: float, y_base: float, chord_scale: float, thickness: float) -> str:
        sections = []
        steps = 7
        for s in range(steps):
            t = s / (steps - 1)
            x = sign * (span_min + (span_max - span_min) * t)
            # Natural cambered airfoil gull-arch
            arch_y = y_base + 0.048 * math.sin(t * math.pi * 0.85) - 0.015 * (t * t)
            sweep_z = 0.018 - 0.085 * (t ** 1.35)
            chord = (0.092 * (1.0 - 0.58 * (t ** 1.4)) + 0.016) * chord_scale
            thick = thickness * (1.0 - 0.65 * t)
            pts = []
            n = 12
            for i in range(n):
                a = (i / n) * 2.0 * math.pi
                # Airfoil cross-section in Y-Z plane
                dz = math.cos(a) * chord * 0.5
                dy = math.sin(a) * thick + 0.008 * (1.0 - abs(math.cos(a)))
                pts.append(f"[{x:.5f}, {arch_y + dy:.5f}, {sweep_z + dz:.5f}]")
            sections.append("        [" + ", ".join(pts) + "]")
        sec_str = ",\n".join(sections)
        return (
            f"let {var_name} = capability.invoke(\"hypermedia.manifold.loft\", {{\n"
            f"    sections: [\n{sec_str}\n    ],\n"
            f"    interpolation: \"cubic\",\n"
            f"    samples: 2,\n"
            f"    caps: true\n"
            f"}});\n"
        )

    code = ""
    # Body center in native kookaburra coordinates (no y_shift so eyes & eyelids stay 100% locked!)
    code += wing_loft("m_flight_wing_l", -1.0, 0.048, 0.420, 0.305, 1.0, 0.018)
    code += wing_loft("m_flight_wing_r",  1.0, 0.048, 0.420, 0.305, 1.0, 0.018)
    # Iconic sky-blue azure covert patch along inner wing shoulder
    code += wing_loft("m_wing_azure_l", -1.0, 0.068, 0.220, 0.316, 0.52, 0.012)
    code += wing_loft("m_wing_azure_r",  1.0, 0.068, 0.220, 0.316, 0.52, 0.012)
    return code


def box_loft(var_name: str, x0: float, x1: float, y0: float, y1: float, z0: float, z1: float) -> str:
    """Clean 8-corner closed rectangular prism via hypermedia.manifold.loft."""
    r0 = f"[[{x0:.4f}, {y0:.4f}, {z0:.4f}], [{x1:.4f}, {y0:.4f}, {z0:.4f}], [{x1:.4f}, {y0:.4f}, {z1:.4f}], [{x0:.4f}, {y0:.4f}, {z1:.4f}]]"
    r1 = f"[[{x0:.4f}, {y1:.4f}, {z0:.4f}], [{x1:.4f}, {y1:.4f}, {z0:.4f}], [{x1:.4f}, {y1:.4f}, {z1:.4f}], [{x0:.4f}, {y1:.4f}, {z1:.4f}]]"
    return (
        f'let {var_name} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [{r0}, {r1}],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def sloped_slab_loft(var_name: str, x0: float, x1: float, z0: float, z1: float, y_z0: float, y_z1: float, thick: float) -> str:
    """Sloped roof panel or solar panel spanning [x0..x1] x [z0..z1] with pitch from y_z0 to y_z1."""
    b0 = f"[[{x0:.4f}, {y_z0:.4f}, {z0:.4f}], [{x1:.4f}, {y_z0:.4f}, {z0:.4f}], [{x1:.4f}, {y_z1:.4f}, {z1:.4f}], [{x0:.4f}, {y_z1:.4f}, {z1:.4f}]]"
    b1 = f"[[{x0:.4f}, {y_z0 + thick:.4f}, {z0:.4f}], [{x1:.4f}, {y_z0 + thick:.4f}, {z0:.4f}], [{x1:.4f}, {y_z1 + thick:.4f}, {z1:.4f}], [{x0:.4f}, {y_z1 + thick:.4f}, {z1:.4f}]]"
    return (
        f'let {var_name} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [{b0}, {b1}],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def cyl_loft(var_name: str, cx: float, cz: float, r: float, y0: float, y1: float, segs: int = 16) -> str:
    def ring(y: float) -> str:
        pts = [
            f"[{cx + r * math.cos(2.0 * math.pi * i / segs):.4f}, {y:.4f}, {cz + r * math.sin(2.0 * math.pi * i / segs):.4f}]"
            for i in range(segs)
        ]
        return "[" + ", ".join(pts) + "]"
    return (
        f'let {var_name} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [{ring(y0)}, {ring(y1)}],\n"
        f'    interpolation: "linear", samples: 1, caps: true\n'
        f"}});\n"
    )


def build_commons_rig_workshop_v2() -> str:
    """Australian Spotted Gum timber & Colorbond Woodland Grey Field Studio Workshop Pavilion."""
    lines = [
        'requires [capability("capability.invoke")];',
        "// Cotter Field Studio — Commons Rig Workshop Pavilion (v2 Architectural Synth CAD)",
        "// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
    ]
    parts: list[tuple[str, str, str, list[float], float, float]] = []

    def add_box(key: str, x0: float, x1: float, y0: float, y1: float, z0: float, z1: float, col: list[float], rough: float = 0.78, met: float = 0.05):
        var = f"m_{key}"
        lines.append(box_loft(var, x0, x1, y0, y1, z0, z1))
        parts.append((key, var, f"poiesis:workshop#{key}", col, rough, met))

    # Sandstone-aggregate chamfered concrete slab (6.4 m x 4.4 m)
    add_box("slab_base", -3.20, 3.20, 0.00, 0.14, -2.20, 2.20, [0.56, 0.54, 0.50, 1.0], 0.88, 0.0)
    add_box("slab_apron", -3.35, 3.35, 0.00, 0.06, -2.35, 2.35, [0.48, 0.46, 0.42, 1.0], 0.90, 0.0)

    # 8 Heavy Spotted-Gum Hardwood Structural Posts (200x200 mm) on galvanized stirrups
    timber = [0.42, 0.27, 0.16, 1.0]
    galv = [0.58, 0.60, 0.62, 1.0]
    post_xs = [-2.95, -0.98, 0.98, 2.95]
    for idx, px in enumerate(post_xs):
        # Rear (north, higher skillion eave y=3.35) & front (south, y=2.65)
        add_box(f"stirrup_n_{idx}", px - 0.11, px + 0.11, 0.14, 0.28, -2.02, -1.80, galv, 0.42, 0.75)
        add_box(f"post_n_{idx}",    px - 0.09, px + 0.09, 0.26, 3.32, -2.00, -1.82, timber, 0.78, 0.02)
        add_box(f"stirrup_s_{idx}", px - 0.11, px + 0.11, 0.14, 0.28,  1.80,  2.02, galv, 0.42, 0.75)
        add_box(f"post_s_{idx}",    px - 0.09, px + 0.09, 0.26, 2.68,  1.82,  2.00, timber, 0.78, 0.02)
        # Exposed hardwood roof rafters spanning N-S
        var_r = f"m_rafter_{idx}"
        lines.append(sloped_slab_loft(var_r, px - 0.07, px + 0.07, -2.55, 2.55, 3.36, 2.56, 0.16))
        parts.append((f"rafter_{idx}", var_r, f"poiesis:workshop#rafter_{idx}", timber, 0.76, 0.02))

    # Top timber fascia / purlin beams
    add_box("beam_north", -3.30, 3.30, 3.16, 3.34, -2.02, -1.80, timber, 0.76, 0.02)
    add_box("beam_south", -3.30, 3.30, 2.52, 2.70,  1.80,  2.02, timber, 0.76, 0.02)

    # Rear & West Colorbond Woodland Grey clad shelter walls + horizontal timber cedar battens
    colorbond = [0.27, 0.30, 0.28, 1.0]
    cedar_slat = [0.54, 0.36, 0.21, 1.0]
    add_box("wall_rear", -2.92, 2.92, 0.14, 3.18, -1.96, -1.86, colorbond, 0.62, 0.32)
    add_box("wall_west", -2.96, -2.86, 0.14, 2.66, -1.86, 1.82, colorbond, 0.62, 0.32)
    # Architectural horizontal cedar batten privacy screen on east bay
    for s in range(9):
        sy = 0.35 + s * 0.24
        add_box(f"slat_e_{s}", 2.87, 2.95, sy, sy + 0.11, -1.78, 1.78, cedar_slat, 0.76, 0.02)

    # Pitched Corrugated Colorbond Monument Steel Roof with generous eaves + fascia trim
    roof_col = [0.21, 0.23, 0.24, 1.0]
    lines.append(sloped_slab_loft("m_roof_deck", -3.65, 3.65, -2.65, 2.65, 3.54, 2.72, 0.08))
    parts.append(("roof_deck", "m_roof_deck", "poiesis:workshop#roof_deck", roof_col, 0.52, 0.45))
    # Corrugation ribs on roof
    for rib in range(7):
        rx = -3.30 + rib * 1.10
        lines.append(sloped_slab_loft(f"m_roof_rib_{rib}", rx - 0.03, rx + 0.03, -2.65, 2.65, 3.61, 2.79, 0.03))
        parts.append((f"roof_rib_{rib}", f"m_roof_rib_{rib}", f"poiesis:workshop#roof_rib_{rib}", [0.18, 0.20, 0.21, 1.0], 0.48, 0.52))

    # 4 Monocrystalline Rooftop Solar PV Panels on brushed aluminium tilt rails
    pv_col = [0.07, 0.13, 0.24, 1.0]
    frame_col = [0.72, 0.74, 0.76, 1.0]
    for p in range(4):
        px0 = -2.75 + p * 1.42
        px1 = px0 + 1.26
        lines.append(sloped_slab_loft(f"m_pv_frame_{p}", px0, px1, -1.70, 0.90, 3.62, 3.16, 0.04))
        parts.append((f"pv_frame_{p}", f"m_pv_frame_{p}", f"poiesis:workshop#pv_frame_{p}", frame_col, 0.35, 0.80))
        lines.append(sloped_slab_loft(f"m_pv_glass_{p}", px0 + 0.04, px1 - 0.04, -1.66, 0.86, 3.66, 3.20, 0.02))
        parts.append((f"pv_glass_{p}", f"m_pv_glass_{p}", f"poiesis:workshop#pv_glass_{p}", pv_col, 0.14, 0.25))

    # Interior Spotted-Gum Timber Workbench & Modular Battery Enclosure (warm steel, not white fridges!)
    add_box("workbench_top", -2.35, 0.85, 0.92, 1.00, -1.72, -0.92, cedar_slat, 0.68, 0.02)
    add_box("workbench_leg_l", -2.28, -2.18, 0.14, 0.92, -1.66, -0.98, [0.16, 0.17, 0.18, 1.0], 0.55, 0.65)
    add_box("workbench_leg_r",  0.70,  0.80, 0.14, 0.92, -1.66, -0.98, [0.16, 0.17, 0.18, 1.0], 0.55, 0.65)
    add_box("battery_cabinet",  1.30,  2.55, 0.14, 1.68, -1.76, -1.24, [0.22, 0.25, 0.24, 1.0], 0.48, 0.45)

    # Corrugated Heritage-Green Rainwater Tank beside west gable
    lines.append(cyl_loft("m_rain_tank", -3.85, -1.10, 0.72, 0.04, 2.05, 18))
    parts.append(("rain_tank", "m_rain_tank", "poiesis:workshop#rain_tank", [0.24, 0.31, 0.26, 1.0], 0.54, 0.38))

    part_strs = [
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], roughness: {r:.2f}, metallic: {m:.2f}, shading: "flat" }}'
        for k, v, sid, c, r, m in parts
    ]
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append('    title: "Cotter Field Studio — Spotted Gum & Colorbond Commons Workshop (v2)",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append('let mut asset = {files: [{key: "commons-rig-workshop-v2.10d", resource: assembly.container_10d}, {key: "turnaround.png", resource: assembly.turntable_png}]};')
    return "\n".join(lines) + "\n"


def build_cotter_picnic_shelter_v2() -> str:
    """ACT Parks Cotter Reserve Hardwood & Colorbond Picnic Shelter with Timber Picnic Table."""
    lines = [
        'requires [capability("capability.invoke")];',
        "// Cotter Reserve — ACT Parks Timber & Colorbond Picnic Shelter (v2 Architectural Synth CAD)",
        "// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
    ]
    parts: list[tuple[str, str, str, list[float], float, float]] = []

    def add_box(key: str, x0: float, x1: float, y0: float, y1: float, z0: float, z1: float, col: list[float], rough: float = 0.78, met: float = 0.05):
        var = f"m_{key}"
        lines.append(box_loft(var, x0, x1, y0, y1, z0, z1))
        parts.append((key, var, f"poiesis:shelter#{key}", col, rough, met))

    timber = [0.43, 0.28, 0.16, 1.0]
    bench_wood = [0.54, 0.36, 0.21, 1.0]
    roof_euc = [0.22, 0.30, 0.25, 1.0]
    slab = [0.58, 0.55, 0.50, 1.0]

    add_box("concrete_pad", -2.40, 2.40, 0.00, 0.10, -1.80, 1.80, slab, 0.88, 0.0)
    for i, (px, pz) in enumerate([(-2.05, -1.45), (2.05, -1.45), (-2.05, 1.45), (2.05, 1.45)]):
        lines.append(cyl_loft(f"m_post_{i}", px, pz, 0.10, 0.10, 2.55, 12))
        parts.append((f"post_{i}", f"m_post_{i}", f"poiesis:shelter#post_{i}", timber, 0.80, 0.02))
    add_box("plate_n", -2.25, 2.25, 2.42, 2.58, -1.55, -1.35, timber, 0.78, 0.02)
    add_box("plate_s", -2.25, 2.25, 2.42, 2.58,  1.35,  1.55, timber, 0.78, 0.02)
    # Gable roof planes (north & south slopes meeting at ridge y=3.22)
    lines.append(sloped_slab_loft("m_roof_north", -2.70, 2.70, -2.05, 0.02, 2.48, 3.22, 0.07))
    parts.append(("roof_north", "m_roof_north", "poiesis:shelter#roof_north", roof_euc, 0.54, 0.40))
    lines.append(sloped_slab_loft("m_roof_south", -2.70, 2.70, -0.02, 2.05, 3.22, 2.48, 0.07))
    parts.append(("roof_south", "m_roof_south", "poiesis:shelter#roof_south", roof_euc, 0.54, 0.40))
    add_box("ridge_cap", -2.72, 2.72, 3.25, 3.33, -0.08, 0.08, [0.18, 0.24, 0.20, 1.0], 0.48, 0.48)

    # Hardwood picnic table & twin benches
    add_box("table_top", -1.15, 1.15, 0.74, 0.80, -0.44, 0.44, bench_wood, 0.72, 0.02)
    add_box("bench_n",   -1.15, 1.15, 0.44, 0.49, -0.96, -0.64, bench_wood, 0.72, 0.02)
    add_box("bench_s",   -1.15, 1.15, 0.44, 0.49,  0.64,  0.96, bench_wood, 0.72, 0.02)
    add_box("frame_w",   -0.85, -0.75, 0.10, 0.74, -0.82, 0.82, [0.22, 0.23, 0.24, 1.0], 0.55, 0.65)
    add_box("frame_e",    0.75,  0.85, 0.10, 0.74, -0.82, 0.82, [0.22, 0.23, 0.24, 1.0], 0.55, 0.65)

    part_strs = [
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], roughness: {r:.2f}, metallic: {m:.2f}, shading: "flat" }}'
        for k, v, sid, c, r, m in parts
    ]
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append('    title: "Cotter Reserve — Hardwood & Colorbond Picnic Shelter (v2)",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append('let mut asset = {files: [{key: "cotter-picnic-shelter-v2.10d", resource: assembly.container_10d}, {key: "turnaround.png", resource: assembly.turntable_png}]};')
    return "\n".join(lines) + "\n"


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)

    # 1. Eastern Grey Kangaroo — grounded alert/graze + warm Cotter Tablelands pelage (NO ground pad!)
    roo_src = (ECO / "macropus-giganteus/source/macropus-giganteus.vibe").read_text(encoding="utf-8")
    roo_colors = [
        ("[0.500, 0.490, 0.470, 1.0]", "[0.465, 0.420, 0.365, 1.0]"),
        ("[0.520, 0.510, 0.480, 1.0]", "[0.490, 0.445, 0.390, 1.0]"),
        ("[0.580, 0.570, 0.540, 1.0]", "[0.595, 0.545, 0.475, 1.0]"),
        ("[0.850, 0.840, 0.800, 1.0]", "[0.845, 0.800, 0.720, 1.0]"),
    ]
    (OUT / "macropus-giganteus-v2.vibe").write_text(
        strip_parts_from_vibe(roo_src, "macropus-giganteus-v2.10d", {"ground_contact_pad"}, color_replacements=roo_colors),
        encoding="utf-8",
    )
    # 2. Eastern Grey Kangaroo — mid-hop dynamic bounding pose!
    (OUT / "macropus-giganteus-hop-v2.vibe").write_text(
        strip_parts_from_vibe(roo_src, "macropus-giganteus-hop-v2.10d", {"ground_contact_pad"}, color_replacements=roo_colors, hop_transform=True),
        encoding="utf-8",
    )

    # 3. Bare-nosed Wombat — strip burrow_apron_pad, keep rhinarium_pad!
    wom_src = (ECO / "vombatus-ursinus/source/vombatus-ursinus.vibe").read_text(encoding="utf-8")
    (OUT / "vombatus-ursinus-v2.vibe").write_text(
        strip_parts_from_vibe(wom_src, "vombatus-ursinus-v2.10d", {"burrow_apron_pad"}),
        encoding="utf-8",
    )

    # 4. Swamp Wallaby — strip ground_contact_pad
    wal_src = (ECO / "wallabia-bicolor/source/wallabia-bicolor.vibe").read_text(encoding="utf-8")
    (OUT / "wallabia-bicolor-v2.vibe").write_text(
        strip_parts_from_vibe(wal_src, "wallabia-bicolor-v2.10d", {"ground_contact_pad"}),
        encoding="utf-8",
    )

    # 5. Laughing Kookaburra — strip plastic branch stand & add soaring spread wings!
    koo_src = (ECO / "dacelo-novaeguineae/source/dacelo-novaeguineae.vibe").read_text(encoding="utf-8")
    koo_drop = {"eucalypt_perch_base", "eucalypt_perch_branch", "eucalypt_perch_twig", "eucalypt_leaf_0", "eucalypt_leaf_1", "eucalypt_leaf_2"}
    (OUT / "dacelo-novaeguineae-flight-v2.vibe").write_text(
        strip_parts_from_vibe(koo_src, "dacelo-novaeguineae-flight-v2.10d", koo_drop, y_shift=0.0, add_kookaburra_wings=True),
        encoding="utf-8",
    )

    # 6. Platypus — strip creek_bank_pad, keep flat_paddle_tail!
    pla_src = (ECO / "ornithorhynchus-anatinus/source/ornithorhynchus-anatinus.vibe").read_text(encoding="utf-8")
    (OUT / "ornithorhynchus-anatinus-v2.vibe").write_text(
        strip_parts_from_vibe(pla_src, "ornithorhynchus-anatinus-v2.10d", {"creek_bank_pad"}),
        encoding="utf-8",
    )

    # 7 & 8. Upgraded Cotter Field Studio Workshop & Picnic Shelter
    (OUT / "commons-rig-workshop-v2.vibe").write_text(build_commons_rig_workshop_v2(), encoding="utf-8")
    (OUT / "cotter-picnic-shelter-v2.vibe").write_text(build_cotter_picnic_shelter_v2(), encoding="utf-8")

    print("Generated 8 Synth v2 .vibe recipes in", OUT)


if __name__ == "__main__":
    main()
