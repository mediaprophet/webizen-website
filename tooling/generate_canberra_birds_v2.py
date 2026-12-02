import math, os, re

OUT_DIR = r"C:\github\webizen-website\production\cotter-drive\synth-v2-vibes"
RAVEN_SRC = r"C:\github\eco-intent\corvus-coronoides\source\corvus-coronoides.vibe"

def ring_oval(cx, cy, cz, rx, ry, segs=14, pitch=0.0):
    pts = []
    cp, sp = math.cos(pitch), math.sin(pitch)
    for i in range(segs):
        a = 2.0 * math.pi * i / segs
        lx = rx * math.cos(a)
        ly = ry * math.sin(a)
        x = cx + lx
        y = cy + ly * cp
        z = cz + ly * sp
        pts.append(f"[{x:.5f}, {y:.5f}, {z:.5f}]")
    return "[" + ", ".join(pts) + "]"

def loft(var, sections, samples=2, interp="cubic"):
    sec_str = ",\n        ".join(sections)
    return (
        f'let {var} = capability.invoke("hypermedia.manifold.loft", {{\n'
        f"    sections: [\n        {sec_str}\n    ],\n"
        f'    interpolation: "{interp}", samples: {samples}, caps: true\n'
        f"}});\n"
    )

def build_raven_v2():
    """Strip fake brown perch stick from eco-intent corvus-coronoides and ground feet cleanly to y=0."""
    txt = open(RAVEN_SRC, "r", encoding="utf-8").read()
    # Find assembly parts & exclude perch / branch / stick / pad
    idx = txt.find('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile"')
    if idx < 0:
        # Try general assembly invocation
        m = re.search(r'let\s+\w+\s*=\s*capability\.invoke\("hypermedia\.manifold\.sweep_assembly_profile"', txt)
        if not m:
            raise RuntimeError("No sweep_assembly_profile in corvus-coronoides.vibe")
        idx = m.start()
    head = txt[:idx]
    asm = txt[idx:]
    entries = re.findall(r'(\{\s*key:\s*"([^"]+)",\s*mesh:\s*(m_\w+),[^\n]+\})', asm)
    kept = []
    dropped = []
    for full, key, var in entries:
        if any(k in key.lower() for k in ("perch", "branch", "stick", "pad", "ground", "log")):
            dropped.append(key)
        else:
            kept.append((full, key, var))
    print(f"Raven: kept {len(kept)} parts, dropped {dropped}")

    # Find min_y of kept meshes so we shift feet flush to y=0.0
    defs = {}
    for m in re.finditer(r'(let\s+(m_\w+)\s*=\s*capability\.invoke\(.*?\);)', head, re.S):
        defs[m.group(2)] = m.group(1)

    used_vars = []
    seen = set()
    for _, _, v in kept:
        if v not in seen:
            used_vars.append(v)
            seen.add(v)

    min_y = 1e9
    for v in used_vars:
        for m in re.finditer(r'\[\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*\]', defs[v]):
            y = float(m.group(2))
            if y < min_y:
                min_y = y
    print(f"Raven kept min_y = {min_y:.4f} -> shifting by {-min_y:+.4f} m to ground feet at y=0")

    def shift_y(code_str, dy):
        def repl(m):
            x, y, z = float(m.group(1)), float(m.group(2)) + dy, float(m.group(3))
            return f"[{x:.5f}, {y:.5f}, {z:.5f}]"
        return re.sub(r'\[\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*\]', repl, code_str)

    lines = [
        'requires [capability("capability.invoke")];',
        '// Australian Raven (Corvus coronoides) — Grounded Foraging Stance (v2, perch removed)',
        '// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0',
    ]
    for v in used_vars:
        lines.append(shift_y(defs[v], -min_y))
    parts_str = ",\n        ".join(full for full, _, _ in kept)
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append('    title: "Australian Raven (Corvus coronoides) — Grounded Foraging (v2)",')
    lines.append(f'    parts: [\n        {parts_str}\n    ]')
    lines.append('});')
    lines.append('let mut asset = {files: [{key: "corvus-coronoides-v2.10d", resource: assembly.container_10d}, {key: "turnaround.png", resource: assembly.turntable_png}]};')
    out_p = os.path.join(OUT_DIR, "corvus-coronoides-v2.vibe")
    open(out_p, "w", encoding="utf-8").write("\n".join(lines) + "\n")
    print(f"Wrote {out_p}")

def build_magpie_v2():
    """Australian Magpie (Gymnorhina tibicen) — ACT pied black & snow-white foraging stance (+Z forward, y=0 feet)."""
    lines = [
        'requires [capability("capability.invoke")];',
        '// Australian Magpie (Gymnorhina tibicen Latham, 1801) — Canberra Pied Foraging Anatomy (v2)',
        '// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0',
    ]
    parts = []
    jet_black = [0.068, 0.072, 0.082, 1.0]     # glossy blue-black plumage
    snow_white = [0.945, 0.942, 0.925, 1.0]    # crisp white nape, mantle/back, shoulders & rump
    bill_pale = [0.680, 0.720, 0.765, 1.0]     # pale blue-grey dagger bill base
    bill_tip = [0.110, 0.115, 0.125, 1.0]      # dark black bill tip
    eye_amber = [0.580, 0.180, 0.085, 1.0]     # signature chestnut-red iris
    leg_dark = [0.130, 0.132, 0.138, 1.0]

    # 1. Jet-black lower breast, belly & flanks (y=0.14..0.28, z=-0.10..+0.13)
    belly = [
        ring_oval(0.0, 0.175, -0.105, 0.038, 0.032),
        ring_oval(0.0, 0.185, -0.045, 0.060, 0.056),
        ring_oval(0.0, 0.205,  0.025, 0.064, 0.062),
        ring_oval(0.0, 0.235,  0.085, 0.054, 0.052),
        ring_oval(0.0, 0.275,  0.118, 0.042, 0.040),
    ]
    lines.append(loft("m_belly", belly, samples=2))
    parts.append(("breast_belly_black", "m_belly", "gymnorhina:belly", jet_black, 0.52, 0.05))

    # 2. Iconic ACT Snow-White Nape, Back/Mantle & Rump Saddle!
    back_white = [
        ring_oval(0.0, 0.205, -0.100, 0.040, 0.022),
        ring_oval(0.0, 0.228, -0.040, 0.058, 0.028),
        ring_oval(0.0, 0.254,  0.025, 0.060, 0.028),
        ring_oval(0.0, 0.282,  0.082, 0.048, 0.025),
        ring_oval(0.0, 0.308,  0.112, 0.034, 0.020),
    ]
    lines.append(loft("m_back_white", back_white, samples=2))
    parts.append(("nape_mantle_white", "m_back_white", "gymnorhina:mantle_white", snow_white, 0.72, 0.0))

    # 3. Glossy Jet-Black Head & Throat
    head = [
        ring_oval(0.0, 0.282, 0.108, 0.038, 0.038),
        ring_oval(0.0, 0.312, 0.130, 0.040, 0.040),
        ring_oval(0.0, 0.328, 0.156, 0.034, 0.034),
        ring_oval(0.0, 0.324, 0.180, 0.020, 0.020),
    ]
    lines.append(loft("m_head", head, samples=2))
    parts.append(("head_black", "m_head", "gymnorhina:head", jet_black, 0.48, 0.06))

    # 4. Pale Blue-Grey Dagger Bill with Black Tip (straight conical songbird spear!)
    bill_b = [
        ring_oval(0.0, 0.322, 0.175, 0.014, 0.015, segs=10),
        ring_oval(0.0, 0.320, 0.205, 0.010, 0.011, segs=10),
        ring_oval(0.0, 0.318, 0.222, 0.007, 0.008, segs=10),
    ]
    lines.append(loft("m_bill_base", bill_b, samples=1))
    parts.append(("bill_pale_base", "m_bill_base", "gymnorhina:bill_base", bill_pale, 0.36, 0.05))
    bill_t = [
        ring_oval(0.0, 0.318, 0.220, 0.007, 0.008, segs=10),
        ring_oval(0.0, 0.316, 0.244, 0.002, 0.002, segs=10),
    ]
    lines.append(loft("m_bill_tip", bill_t, samples=1, interp="linear"))
    parts.append(("bill_black_tip", "m_bill_tip", "gymnorhina:bill_tip", bill_tip, 0.32, 0.08))

    # 5. Signature Chestnut-Red Eyes
    for side, tag in [(-1.0, "left"), (1.0, "right")]:
        ex = side * 0.031
        es = [
            ring_oval(ex, 0.330, 0.158, 0.004, 0.007, segs=10),
            ring_oval(ex + side * 0.006, 0.330, 0.158, 0.003, 0.006, segs=10),
        ]
        lines.append(loft(f"m_eye_{tag}", es, samples=1, interp="linear"))
        parts.append((f"eye_{tag}", f"m_eye_{tag}", f"gymnorhina:eye_{tag}", eye_amber, 0.16, 0.0))

    # 6. Folded Wings (crisp white shoulder covert band + glossy black flight primaries!)
    for side, tag in [(-1.0, "left"), (1.0, "right")]:
        sh = [
            ring_oval(side * 0.056, 0.246,  0.070, 0.016, 0.028, segs=10),
            ring_oval(side * 0.064, 0.232,  0.020, 0.018, 0.032, segs=10),
            ring_oval(side * 0.058, 0.214, -0.028, 0.014, 0.024, segs=10),
        ]
        lines.append(loft(f"m_wing_white_{tag}", sh, samples=2))
        parts.append((f"wing_shoulder_white_{tag}", f"m_wing_white_{tag}", f"gymnorhina:wsh_{tag}", snow_white, 0.70, 0.0))
        pr = [
            ring_oval(side * 0.054, 0.210, -0.015, 0.014, 0.026, segs=10),
            ring_oval(side * 0.044, 0.188, -0.085, 0.011, 0.020, segs=10),
            ring_oval(side * 0.028, 0.168, -0.155, 0.006, 0.010, segs=10),
        ]
        lines.append(loft(f"m_wing_black_{tag}", pr, samples=2))
        parts.append((f"wing_primary_black_{tag}", f"m_wing_black_{tag}", f"gymnorhina:wpr_{tag}", jet_black, 0.48, 0.06))

    # 7. White Upper Tail Base + Broad Black Terminal Band
    tail_w = [
        ring_oval(0.0, 0.185, -0.095, 0.030, 0.012, segs=10),
        ring_oval(0.0, 0.162, -0.175, 0.034, 0.008, segs=10),
    ]
    lines.append(loft("m_tail_white", tail_w, samples=1, interp="linear"))
    parts.append(("tail_white_base", "m_tail_white", "gymnorhina:tail_white", snow_white, 0.72, 0.0))
    tail_b = [
        ring_oval(0.0, 0.162, -0.172, 0.034, 0.008, segs=10),
        ring_oval(0.0, 0.140, -0.245, 0.038, 0.005, segs=10),
    ]
    lines.append(loft("m_tail_black", tail_b, samples=1, interp="linear"))
    parts.append(("tail_black_band", "m_tail_black", "gymnorhina:tail_black", jet_black, 0.50, 0.05))

    # 8. Slender Dark Striding Legs & Grounded Toes (y = 0.000!)
    for side, tag in [(-1.0, "left"), (1.0, "right")]:
        lx = side * 0.030
        leg = [
            ring_oval(lx, 0.155, -0.010, 0.012, 0.012, segs=8),
            ring_oval(lx, 0.088, -0.020, 0.006, 0.006, segs=8),
            ring_oval(lx, 0.012, -0.005, 0.005, 0.005, segs=8),
        ]
        lines.append(loft(f"m_leg_{tag}", leg, samples=1))
        parts.append((f"leg_{tag}", f"m_leg_{tag}", f"gymnorhina:leg_{tag}", leg_dark, 0.65, 0.05))
        foot = [
            ring_oval(lx, 0.006, -0.025, 0.012, 0.005, segs=8),
            ring_oval(lx, 0.005,  0.032, 0.014, 0.004, segs=8),
        ]
        lines.append(loft(f"m_foot_{tag}", foot, samples=1, interp="linear"))
        parts.append((f"foot_{tag}", f"m_foot_{tag}", f"gymnorhina:foot_{tag}", leg_dark, 0.68, 0.05))

    part_strs = [
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], roughness: {r:.2f}, metallic: {m:.2f}, shading: "smooth" }}'
        for k, v, sid, c, r, m in parts
    ]
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append('    title: "Australian Magpie (Gymnorhina tibicen) — Foraging Stance (v2)",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append('let mut asset = {files: [{key: "gymnorhina-tibicen-v2.10d", resource: assembly.container_10d}, {key: "turnaround.png", resource: assembly.turntable_png}]};')
    out_p = os.path.join(OUT_DIR, "gymnorhina-tibicen-v2.vibe")
    open(out_p, "w", encoding="utf-8").write("\n".join(lines) + "\n")
    print(f"Wrote {out_p} ({len(parts)} parts)")

def build_fairywren_v2(is_male: bool):
    """Superb Fairywren (Malurus cyaneus) — iconic cocked upright tail! Breeding blue male or warm brown female."""
    sex = "male" if is_male else "female"
    lines = [
        'requires [capability("capability.invoke")];',
        f'// Superb Fairywren (Malurus cyaneus Ellis, 1782) — {sex.title()} Bush-Hopping Anatomy (v2)',
        '// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0',
    ]
    parts = []
    if is_male:
        crown_col  = [0.065, 0.440, 0.940, 1.0] # iridescent electric cobalt-blue!
        cheek_col  = [0.095, 0.560, 0.985, 1.0] # luminous azure ear coverts
        throat_col = [0.055, 0.060, 0.088, 1.0] # velvety jet-black bib & eye-band
        belly_col  = [0.895, 0.880, 0.830, 1.0] # warm creamy white belly
        wing_col   = [0.360, 0.310, 0.265, 1.0] # soft grey-brown folded wings
        tail_col   = [0.080, 0.220, 0.480, 1.0] # deep slate-blue cocked upright tail
        bill_col   = [0.080, 0.082, 0.090, 1.0]
    else:
        crown_col  = [0.460, 0.365, 0.275, 1.0] # soft warm earth-brown
        cheek_col  = [0.640, 0.320, 0.185, 1.0] # signature chestnut-rufous lores & eye-ring
        throat_col = [0.760, 0.715, 0.640, 1.0] # pale buff throat
        belly_col  = [0.880, 0.840, 0.760, 1.0] # warm cream belly
        wing_col   = [0.420, 0.340, 0.260, 1.0]
        tail_col   = [0.320, 0.340, 0.390, 1.0] # soft grey-blue cocked upright tail
        bill_col   = [0.560, 0.310, 0.210, 1.0] # warm rufous-brown bill
    eye_col = [0.045, 0.045, 0.050, 1.0]
    leg_col = [0.220, 0.195, 0.180, 1.0]

    # Plump little wren torso (~0.10 m long, perched on tiny legs y=0.00..0.11)
    belly = [
        ring_oval(0.0, 0.068, -0.046, 0.018, 0.018),
        ring_oval(0.0, 0.068, -0.010, 0.028, 0.028),
        ring_oval(0.0, 0.076,  0.024, 0.026, 0.026),
        ring_oval(0.0, 0.092,  0.042, 0.018, 0.018),
    ]
    lines.append(loft("m_belly", belly, samples=2))
    parts.append(("belly_body", "m_belly", f"malurus:{sex}:belly", belly_col, 0.74, 0.0))

    # Throat & dark chest band (velvety black on breeding male, buff on female)
    throat = [
        ring_oval(0.0, 0.076, 0.018, 0.025, 0.020),
        ring_oval(0.0, 0.096, 0.042, 0.022, 0.020),
        ring_oval(0.0, 0.114, 0.052, 0.016, 0.015),
    ]
    lines.append(loft("m_throat", throat, samples=2))
    parts.append(("throat_band", "m_throat", f"malurus:{sex}:throat", throat_col, 0.66, 0.0))

    # Upper mantle / back cap (electric cobalt on male, warm brown on female)
    mantle = [
        ring_oval(0.0, 0.088, -0.036, 0.020, 0.014),
        ring_oval(0.0, 0.095,  0.004, 0.026, 0.015),
        ring_oval(0.0, 0.106,  0.032, 0.020, 0.013),
    ]
    lines.append(loft("m_mantle", mantle, samples=2))
    parts.append(("mantle_cap", "m_mantle", f"malurus:{sex}:mantle", crown_col, 0.45 if is_male else 0.72, 0.10 if is_male else 0.0))

    # Rounded Head Crown
    head = [
        ring_oval(0.0, 0.110, 0.038, 0.021, 0.021),
        ring_oval(0.0, 0.125, 0.052, 0.022, 0.021),
        ring_oval(0.0, 0.122, 0.068, 0.013, 0.013),
    ]
    lines.append(loft("m_head", head, samples=2))
    parts.append(("head_crown", "m_head", f"malurus:{sex}:crown", crown_col, 0.42 if is_male else 0.72, 0.12 if is_male else 0.0))

    # Cheek / ear covert plumes (luminous azure on male, chestnut rufous lores on female)
    for side, tag in [(-1.0, "left"), (1.0, "right")]:
        ch = [
            ring_oval(side * 0.017, 0.116, 0.044, 0.008, 0.010, segs=8),
            ring_oval(side * 0.019, 0.117, 0.060, 0.007, 0.009, segs=8),
        ]
        lines.append(loft(f"m_cheek_{tag}", ch, samples=1, interp="linear"))
        parts.append((f"cheek_{tag}", f"m_cheek_{tag}", f"malurus:{sex}:cheek_{tag}", cheek_col, 0.42 if is_male else 0.70, 0.10 if is_male else 0.0))
        ex = side * 0.018
        es = [
            ring_oval(ex, 0.124, 0.060, 0.003, 0.004, segs=8),
            ring_oval(ex + side * 0.004, 0.124, 0.060, 0.002, 0.003, segs=8),
        ]
        lines.append(loft(f"m_eye_{tag}", es, samples=1, interp="linear"))
        parts.append((f"eye_{tag}", f"m_eye_{tag}", f"malurus:{sex}:eye_{tag}", eye_col, 0.15, 0.0))

    # Fine Insectivore Bill
    bill = [
        ring_oval(0.0, 0.120, 0.067, 0.005, 0.005, segs=8),
        ring_oval(0.0, 0.118, 0.088, 0.0015, 0.0015, segs=8),
    ]
    lines.append(loft("m_bill", bill, samples=1, interp="linear"))
    parts.append(("bill", "m_bill", f"malurus:{sex}:bill", bill_col, 0.42, 0.04))

    # Neat Folded Wings
    for side, tag in [(-1.0, "left"), (1.0, "right")]:
        wg = [
            ring_oval(side * 0.025, 0.082,  0.015, 0.008, 0.014, segs=8),
            ring_oval(side * 0.026, 0.076, -0.020, 0.007, 0.012, segs=8),
            ring_oval(side * 0.016, 0.072, -0.052, 0.004, 0.006, segs=8),
        ]
        lines.append(loft(f"m_wing_{tag}", wg, samples=2))
        parts.append((f"wing_{tag}", f"m_wing_{tag}", f"malurus:{sex}:wing_{tag}", wing_col, 0.72, 0.0))

    # ICONIC COCKED UPRIGHT SLENDER TAIL (angled sharply up at ~65 deg!)
    tail = [
        ring_oval(0.0, 0.074, -0.042, 0.010, 0.008, segs=8),
        ring_oval(0.0, 0.112, -0.062, 0.009, 0.005, segs=8),
        ring_oval(0.0, 0.154, -0.084, 0.010, 0.004, segs=8),
        ring_oval(0.0, 0.186, -0.098, 0.008, 0.003, segs=8),
    ]
    lines.append(loft("m_tail", tail, samples=2))
    parts.append(("cocked_tail", "m_tail", f"malurus:{sex}:tail", tail_col, 0.56, 0.05))

    # Tiny Grounded Wren Legs (y = 0.000!)
    for side, tag in [(-1.0, "left"), (1.0, "right")]:
        lx = side * 0.012
        lg = [
            ring_oval(lx, 0.048, -0.005, 0.004, 0.004, segs=6),
            ring_oval(lx, 0.005,  0.000, 0.0025, 0.0025, segs=6),
        ]
        lines.append(loft(f"m_leg_{tag}", lg, samples=1, interp="linear"))
        parts.append((f"leg_{tag}", f"m_leg_{tag}", f"malurus:{sex}:leg_{tag}", leg_col, 0.70, 0.0))
        ft = [
            ring_oval(lx, 0.003, -0.008, 0.006, 0.0025, segs=6),
            ring_oval(lx, 0.003,  0.014, 0.007, 0.0025, segs=6),
        ]
        lines.append(loft(f"m_foot_{tag}", ft, samples=1, interp="linear"))
        parts.append((f"foot_{tag}", f"m_foot_{tag}", f"malurus:{sex}:foot_{tag}", leg_col, 0.70, 0.0))

    part_strs = [
        f'        {{ key: "{k}", mesh: {v}, semantic_id: "{sid}", color: [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}, {c[3]:.3f}], roughness: {r:.2f}, metallic: {m:.2f}, shading: "smooth" }}'
        for k, v, sid, c, r, m in parts
    ]
    out_10d = f"malurus-cyaneus-{sex}-v2.10d"
    lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
    lines.append(f'    title: "Superb Fairywren (Malurus cyaneus) — {sex.title()} (v2)",')
    lines.append("    parts: [\n" + ",\n".join(part_strs) + "\n    ]")
    lines.append("});")
    lines.append(f'let mut asset = {{files: [{{key: "{out_10d}", resource: assembly.container_10d}}, {{key: "turnaround.png", resource: assembly.turntable_png}}]}};')
    out_p = os.path.join(OUT_DIR, f"malurus-cyaneus-{sex}-v2.vibe")
    open(out_p, "w", encoding="utf-8").write("\n".join(lines) + "\n")
    print(f"Wrote {out_p} ({len(parts)} parts)")

def main():
    build_raven_v2()
    build_magpie_v2()
    build_fairywren_v2(True)
    build_fairywren_v2(False)

if __name__ == "__main__":
    main()
