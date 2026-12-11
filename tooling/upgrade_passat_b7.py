#!/usr/bin/env python3
"""Upgrade the 2011 VW Passat B7 Wagon (car-passat-b7--*) .10d v2 assets in place.

Preserves the exact 72,890-triangle geometry, local/world bounding box, wheel
ground contact, forward axis, Drive-mode / camera / Hitch placement contract,
NRM1 normals, BVH SpatialIndex, PRV1 provenance, PROC synthesis, and Holographic
10D v2 MID2 (HOLO 0x0306) sections while upgrading MAT4 PBR materials to match
the real 2011 VW Passat B7 Variant reference photographs:
  - Body paint: Cashmere Brown / Champagne Titanium Metallic (#8b806e)
  - Chrome & 4-slat grille / roof rails / window trim: Bright brushed chrome (#d8dce0)
  - 5-twin-spoke alloy wheels: Bright silver-aluminium (#cfd4da)
  - Wrap-around B7 tail lamps: Deep glossy ruby-red (#7c1018)
  - Headlamps & projectors: Crisp clear-lens optics
  - Glasshouse: Reflective dark-tinted automotive glass (#182028)
  - B/C-pillar trim, tyres, brakes, plates, sleek dark gloss charcoal roofbox

Outputs upgraded .10d files under:
  C:\\github\\webizen-website\\production\\cotter-drive\\assets\\passat-b7-upgraded-<part>-<sha12>.10d

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import hashlib
import json
import os
import struct
from pathlib import Path

ROOT = Path(r"C:\github\webizen-website")
SCENE_JSON = ROOT / "production" / "cotter-drive" / "scene.json"
OUT_DIR = ROOT / "production" / "cotter-drive" / "assets"

# Precompute Castagnoli CRC-32C lookup table (polynomial 0x82F63B78).
_CRC32C_TABLE: list[int] = []
for _i in range(256):
    _c = _i
    for _ in range(8):
        _c = (_c >> 1) ^ 0x82F63B78 if (_c & 1) else (_c >> 1)
    _CRC32C_TABLE.append(_c)


def crc32c(data: bytes | bytearray | memoryview) -> int:
    crc = 0xFFFFFFFF
    table = _CRC32C_TABLE
    for b in data:
        crc = table[(crc ^ b) & 0xFF] ^ (crc >> 8)
    return crc ^ 0xFFFFFFFF


def srgb_hex_to_linear(hex_str: str) -> tuple[float, float, float]:
    h = hex_str.lstrip("#")
    vals = []
    for i in (0, 2, 4):
        s = int(h[i : i + 2], 16) / 255.0
        lin = s / 12.92 if s <= 0.04045 else ((s + 0.055) / 1.055) ** 2.4
        vals.append(lin)
    return (vals[0], vals[1], vals[2])


# Target PBR materials matched to Timothy's two 2011 VW Passat B7 Variant photos.
# Calibrated for Etalon/Synth PBR metallic-roughness shading (dielectric clearcoat
# over metallic flake so Cashmere Brown / Champagne Titanium reads cleanly under
# both directional sky/sun lighting and studio preview without crushing to black).
# Tuple: (srgb_hex, metallic, roughness, specular)
UPGRADED_MATERIALS: dict[str, tuple[str, float, float, float]] = {
    "gold": ("#b2a288", 0.54, 0.24, 0.85),           # Cashmere Brown / Champagne Titanium Metallic
    "chrome": ("#e4e8ec", 0.84, 0.15, 0.95),         # Brushed chrome grille, emblem, roof rails, trim
    "alloy": ("#dce0e6", 0.76, 0.22, 0.85),          # 5-twin-spoke bright silver-aluminium alloys
    "red": ("#96141e", 0.16, 0.16, 0.65),            # Deep ruby-red wrap-around B7 tail lamps
    "lamp": ("#e8eef4", 0.18, 0.08, 0.85),           # Crisp clear-lens headlamp outer glass
    "projector": ("#9cb0c8", 0.72, 0.10, 0.90),      # Clear projector optic lens & reflector
    "lamp-interior": ("#5c6570", 0.70, 0.18, 0.75),  # Headlamp internal chrome/gunmetal housing
    "glass": ("#1b242d", 0.24, 0.08, 0.90),          # Sleek reflective dark-tinted automotive glass
    "trim": ("#141618", 0.08, 0.28, 0.45),           # Crisp black B/C-pillar & lower valance trim
    "rubber": ("#1b1d20", 0.00, 0.86, 0.20),         # Dark charcoal vulcanized tyre rubber
    "brake": ("#858b92", 0.76, 0.32, 0.65),          # Brushed steel brake rotor discs
    "plate": ("#e8eaec", 0.12, 0.28, 0.50),          # Clean reflective white-silver licence plate
    "roofbox": ("#22262a", 0.22, 0.16, 0.70),        # Sleek dark gloss charcoal roofbox shell
    "roofbox-base": ("#16181b", 0.12, 0.42, 0.40),   # Satin black roofbox base & crossbars
}


def verify_and_upgrade_10d(src_path: Path, part: str) -> tuple[bytes, dict]:
    buf = bytearray(src_path.read_bytes())
    assert buf[:4] == b"10d\x00", f"Not a 10D file: {src_path}"

    stored_file_crc = struct.unpack_from("<I", buf, 52)[0]
    zeroed = bytearray(buf)
    zeroed[52:56] = b"\x00\x00\x00\x00"
    calc_file_crc = crc32c(zeroed)
    assert stored_file_crc == calc_file_crc, (
        f"Source whole-file CRC-32C mismatch on {src_path}: "
        f"stored={stored_file_crc:#010x} calc={calc_file_crc:#010x}"
    )

    sec_off, sec_cnt = struct.unpack_from("<II", buf, 56)
    hex_col, metallic, roughness, specular = UPGRADED_MATERIALS[part]
    lr, lg, lb = srgb_hex_to_linear(hex_col)

    mat4_updated = False
    has_holo = False
    for i in range(sec_cnt):
        desc_off = sec_off + i * 24
        st, align, res, boff, blen, stride, ecnt, scrc = struct.unpack_from("<BBHIIIII", buf, desc_off)
        actual_scrc = crc32c(memoryview(buf)[boff : boff + blen])
        assert scrc == actual_scrc, f"Section {st} CRC mismatch on {src_path}"

        if st == 15:  # MID2
            if b"\x06\x03" in buf[boff : boff + blen]:
                has_holo = True

        if st == 13:  # MAT4
            assert buf[boff : boff + 4] == b"MAT4", f"Expected MAT4 in {src_path}"
            ver, pad, mcnt, rcnt, msz, rsz = struct.unpack_from("<HHIIII", buf, boff + 4)
            hdr_sz = blen - (mcnt * msz + rcnt * rsz)
            assert hdr_sz == 24, f"Unexpected MAT4 header size {hdr_sz}"

            # Collect material IDs referenced by submesh ranges
            ro = boff + hdr_sz + mcnt * msz
            used_ids = set()
            for r in range(rcnt):
                _, _, mid, _ = struct.unpack_from("<IIQQ", buf, ro + r * rsz)
                used_ids.add(mid)

            updated_records = 0
            for m in range(mcnt):
                mo = boff + hdr_sz + m * msz
                mid = struct.unpack_from("<Q", buf, mo)[0]
                if mid in used_ids:
                    # Preserve alpha, emissive, normal_scale, occlusion_strength, alpha_cutoff
                    _, _, _, alpha, er, eg, eb, _, _, _, nsc, occ, acut = struct.unpack_from(
                        "<13f", buf, mo + 12
                    )
                    struct.pack_into(
                        "<13f",
                        buf,
                        mo + 12,
                        lr, lg, lb, alpha,
                        er, eg, eb,
                        metallic, roughness, specular,
                        nsc, occ, acut,
                    )
                    updated_records += 1

            assert updated_records > 0, f"No active MAT4 records updated in {src_path}"
            new_scrc = crc32c(memoryview(buf)[boff : boff + blen])
            struct.pack_into("<I", buf, desc_off + 20, new_scrc)
            mat4_updated = True

    assert mat4_updated, f"No MAT4 section found in {src_path}"
    assert has_holo, f"No HOLO 0x0306 marker found in MID2 of {src_path}"

    # Re-seal whole-file CRC-32C
    buf[52:56] = b"\x00\x00\x00\x00"
    new_file_crc = crc32c(buf)
    struct.pack_into("<I", buf, 52, new_file_crc)

    meta = {
        "hex": hex_col,
        "linear_rgb": [round(lr, 4), round(lg, 4), round(lb, 4)],
        "metallic": metallic,
        "roughness": roughness,
        "specular": specular,
        "holo_0x0306": has_holo,
    }
    return bytes(buf), meta


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    scene = json.loads(SCENE_JSON.read_text(encoding="utf-8"))
    passat_assets = [a for a in scene.get("assets", []) if a.get("id", "").startswith("car-passat-b7--")]
    assert len(passat_assets) == 14, f"Expected 14 passat assets, found {len(passat_assets)}"

    results = []
    for asset in passat_assets:
        aid = asset["id"]
        part = aid.split("car-passat-b7--", 1)[1]
        src_path = ROOT / asset["url"].lstrip("/").replace("/", os.sep)
        upgraded_bytes, meta = verify_and_upgrade_10d(src_path, part)
        sha256 = hashlib.sha256(upgraded_bytes).hexdigest()
        sha12 = sha256[:12]
        out_name = f"passat-b7-upgraded-{part}-{sha12}.10d"
        out_path = OUT_DIR / out_name
        out_path.write_bytes(upgraded_bytes)

        results.append({
            "id": aid,
            "part": part,
            "url": f"/production/cotter-drive/assets/{out_name}",
            "path": str(out_path),
            "bytes": len(upgraded_bytes),
            "sha256": sha256,
            "material": meta,
        })
        print(f"{aid:30s} -> {out_name} ({len(upgraded_bytes):8d} B, sha256={sha12}..)")

    manifest_path = OUT_DIR / "passat-b7-upgraded-manifest.json"
    manifest_path.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    print(f"\nWrote manifest: {manifest_path}")


if __name__ == "__main__":
    main()
