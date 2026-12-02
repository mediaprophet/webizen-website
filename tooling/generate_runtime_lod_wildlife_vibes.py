import os, re

SRC_DIR = r"C:\github\webizen-website\production\cotter-drive\synth-v2-vibes"
OUT_DIR = r"C:\github\webizen-website\production\cotter-drive\synth-v2-lod1-vibes"
os.makedirs(OUT_DIR, exist_ok=True)

TARGETS = [
    ("macropus-giganteus-v2.vibe", "macropus-giganteus-v2-lod1.vibe", "macropus-giganteus-v2-lod1.10d"),
    ("wallabia-bicolor-v2.vibe", "wallabia-bicolor-v2-lod1.vibe", "wallabia-bicolor-v2-lod1.10d"),
    ("vombatus-ursinus-v2.vibe", "vombatus-ursinus-v2-lod1.vibe", "vombatus-ursinus-v2-lod1.10d"),
    ("dacelo-novaeguineae-flight-v2.vibe", "dacelo-novaeguineae-flight-v2-lod1.vibe", "dacelo-novaeguineae-flight-v2-lod1.10d"),
    ("ornithorhynchus-anatinus-v2.vibe", "ornithorhynchus-anatinus-v2-lod1.vibe", "ornithorhynchus-anatinus-v2-lod1.10d"),
]

def downsample_ring(ring_str: str) -> str:
    pts = re.findall(r'\[\s*-?\d+(?:\.\d+)?\s*,\s*-?\d+(?:\.\d+)?\s*,\s*-?\d+(?:\.\d+)?\s*\]', ring_str)
    n = len(pts)
    if n >= 16:
        pts = pts[::2]
    elif n >= 12:
        pts = [pts[i] for i in range(0, n, 2)]
    return "[" + ", ".join(pts) + "]"

def downsample_loft_block(m):
    blk = m.group(0)
    # Reduce loft longitudinal samples to 1 (smooth cubic interpolation still spans every authored station!)
    blk = re.sub(r'samples\s*:\s*\d+', 'samples: 1', blk)
    # Downsample dense section rings (24-pt -> 12-pt, 16-pt -> 8-pt) and thin excessive intermediate stations
    sec_m = re.search(r'sections\s*:\s*\[(.*)\]', blk, re.S)
    if sec_m:
        inner = sec_m.group(1)
        # Extract each ring `[[x,y,z], [x,y,z], ...]`
        rings = re.findall(r'\[\s*(?:\[\s*-?\d+(?:\.\d+)?\s*,\s*-?\d+(?:\.\d+)?\s*,\s*-?\d+(?:\.\d+)?\s*\]\s*,?\s*)+\]', inner)
        if len(rings) >= 2:
            # Keep first, last, and stride interior stations if > 6 stations
            if len(rings) > 8:
                idxs = list(range(0, len(rings) - 1, 2)) + [len(rings) - 1]
                rings = [rings[i] for i in idxs]
            new_rings = [downsample_ring(r) for r in rings]
            new_sec = "sections: [\n        " + ",\n        ".join(new_rings) + "\n    ]"
            blk = blk[:sec_m.start()] + new_sec + blk[sec_m.end():]
    return blk

def main():
    for src_fn, dst_fn, out_10d in TARGETS:
        txt = open(os.path.join(SRC_DIR, src_fn), "r", encoding="utf-8").read()
        out = re.sub(
            r'capability\.invoke\("hypermedia\.manifold\.loft",\s*\{.*?\}\)',
            downsample_loft_block,
            txt,
            flags=re.S,
        )
        # Update output .10d key
        out = re.sub(r'key:\s*"[^"]+\.10d"', f'key: "{out_10d}"', out)
        out_path = os.path.join(OUT_DIR, dst_fn)
        open(out_path, "w", encoding="utf-8").write(out)
        print(f"Wrote runtime LOD1 vibe: {dst_fn} ({len(txt):,} -> {len(out):,} chars)")

if __name__ == "__main__":
    main()
