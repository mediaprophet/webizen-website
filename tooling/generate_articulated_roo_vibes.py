import os, re

SRC = r"C:\github\webizen-website\production\cotter-drive\synth-v2-vibes\macropus-giganteus-v2.vibe"
OUT_DIR = r"C:\github\webizen-website\production\cotter-drive\synth-v2-vibes"

GROUPS = {
    "torso": lambda k: k in ("axial_dorsal_silver_grey", "flank_pale_silver_buff", "ventral_cream_white_bib", "marsupium_pouch"),
    "head": lambda k: k.startswith(("head_", "mandible_", "labial_", "cheek_", "rhinarium_", "left_naris", "right_naris", "left_eye", "right_eye", "eyelid_", "supraorbital_", "periocular_", "left_pinna", "right_pinna")),
    "forelimbs": lambda k: k.startswith(("forelimb_", "manus_")),
    "tail": lambda k: k.startswith("caudal_tail"),
    "hind-legs": lambda k: k.startswith("hindlimb_"),
    "hind-feet": lambda k: k.startswith("pes_"),
}

def main():
    txt = open(SRC, "r", encoding="utf-8").read()
    # Split off the final assembly invocation
    idx = txt.find('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile"')
    if idx < 0:
        raise RuntimeError("Could not find sweep_assembly_profile in macropus-giganteus-v2.vibe")
    header_and_defs = txt[:idx]
    assembly_block = txt[idx:]

    # Extract each part entry line inside parts: [...]
    part_entries = re.findall(r'(\{\s*key:\s*"([^"]+)",\s*mesh:\s*(m_\w+),[^\n]+\})', assembly_block)
    print(f"Parsed {len(part_entries)} assembly parts from macropus-giganteus-v2.vibe")

    # Parse all `let m_... = capability.invoke(...);` definitions
    mesh_defs = {}
    for m in re.finditer(r'(let\s+(m_\w+)\s*=\s*capability\.invoke\(.*?\);)', header_and_defs, re.S):
        mesh_defs[m.group(2)] = m.group(1)

    for gname, pred in GROUPS.items():
        selected = [(full, key, var) for full, key, var in part_entries if pred(key)]
        if not selected:
            raise RuntimeError(f"No parts matched group {gname}")
        lines = [
            'requires [capability("capability.invoke")];',
            f'// Eastern Grey Kangaroo (Macropus giganteus) — Articulated {gname} segment (v2)',
            '// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0',
        ]
        seen_vars = set()
        for _, _, var in selected:
            if var not in seen_vars:
                if var not in mesh_defs:
                    raise RuntimeError(f"Missing mesh def {var}")
                lines.append(mesh_defs[var])
                seen_vars.add(var)
        parts_str = ",\n        ".join(full for full, _, _ in selected)
        out_10d = f"macropus-{gname}-v2.10d"
        lines.append('let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {')
        lines.append(f'    title: "Macropus giganteus articulated {gname} (v2)",')
        lines.append(f'    parts: [\n        {parts_str}\n    ]')
        lines.append('});')
        lines.append(f'let mut asset = {{files: [{{key: "{out_10d}", resource: assembly.container_10d}}, {{key: "turnaround.png", resource: assembly.turntable_png}}]}};')
        out_vibe = os.path.join(OUT_DIR, f"macropus-{gname}-v2.vibe")
        with open(out_vibe, "w", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")
        print(f"Wrote {out_vibe} ({len(selected)} parts)")

if __name__ == "__main__":
    main()
