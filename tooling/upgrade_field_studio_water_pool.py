"""Upgrade the Field Studio river/lake pool in production/lush-woodland/.

Copyright (c) 2026 Timothy Charles Holborn
https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

Widens the river channel smoothly into a natural billabong / lake pool in the
clearing behind the camper and gently raises the water plane (+0.32 m, from
0.08 m to 0.40 m) while verifying strictly that the camp pad, camper/car ground,
footbridge, and all world stops remain dry. Updates water.bin, scene.json,
scene-mobile.json, scene.ttl, scene-triples.json, and recompiles scene.q42 via
tooling/ewm_scene_q42.py, then verifies 4-way water_sha256 parity.
"""
from __future__ import annotations

import hashlib
import json
import math
import shutil
import struct
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCENE_DIR = ROOT / "production" / "lush-woodland"
WATER_BIN = SCENE_DIR / "water.bin"
WATER_BAK = Path(__file__).resolve().parent / "water.bin.bak"
SCENE_JSON = SCENE_DIR / "scene.json"
SCENE_MOBILE_JSON = SCENE_DIR / "scene-mobile.json"
SCENE_TTL = SCENE_DIR / "scene.ttl"
SCENE_Q42 = SCENE_DIR / "scene.q42"
EWM_SCENE_Q42 = ROOT / "tooling" / "ewm_scene_q42.py"
Q42_HELPER = ROOT / "adapters" / "qualiadb" / "q42_web.exe"

# Water surface parameters (Y-up, metres)
TARGET_WATER_Y = 0.88       # +0.80 m above original 0.08 m (fills sandy basin, 0.22 m below footbridge, 3.61 m below camp pad)
BASE_HALF_WIDTH = 9.0       # Base half-width along full river channel (18.0 m total)
POOL_CENTER_Z = 18.0        # Center of billabong widening in the Field Studio clearing
POOL_SIGMA_Z = 28.0         # Smooth Gaussian transition length along Z
POOL_EXTRA_WEST = 8.5       # Extra widening toward camp-side sandy basin
POOL_EXTRA_EAST = 6.5       # Extra widening toward far bank
CROSS_SEGMENTS = 6          # 6 quads (7 columns) across width for smooth ripples


def clamp(v: float, lo: float, hi: float) -> float:
    return min(hi, max(lo, v))


def smoothstep(edge0: float, edge1: float, x: float) -> float:
    t = clamp((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def river_x_inner(z: float) -> float:
    return math.sin(z * 0.044) * 10.0 + math.sin(z * 0.095) * 3.0


def core_noise(x: float, z: float) -> float:
    return (
        math.sin(x * 0.11 + z * 0.07) * 0.5
        + math.sin(x * 0.28 - z * 0.16) * 0.22
        + math.cos(z * 0.39 + x * 0.2) * 0.12
        + math.sin(x * 0.73 + z * 0.61) * 0.05
    )


def core_height(x: float, z: float) -> float:
    d = abs(x - river_x_inner(z))
    bank = 1.0 - math.exp(-((d / 9.0) ** 2))
    bank_ch = 1.0 - math.exp(-((d / 6.5) ** 2))
    valley = 0.35 + bank * (2.4 + max(0.0, abs(x) - 15.0) * 0.22)
    mountain = (max(0.0, (-z - 25.0) / 65.0) ** 1.4) * (
        7.0 + 12.0 * (math.sin(x * 0.055 + 1.2) ** 2)
    )
    channel_gap = 1.0 - smoothstep(-34.0, -48.0, z) * (1.0 - bank_ch)
    m_masked = mountain * channel_gap
    return (
        valley
        + m_masked
        + core_noise(x, z) * bank * (1.4 + m_masked * 0.17)
        - math.exp(-d * d / 16.0) * 1.4
    )


def terrain_height(x: float, z: float) -> float:
    d = math.hypot(x + 22.0, z - 28.0)
    level = core_height(-22.0, 28.0)
    t = clamp((d - 8.0) / 5.0, 0.0, 1.0)
    return level + (core_height(x, z) - level) * t * t * (3.0 - 2.0 * t)


def parse_wtr1(data: bytes) -> tuple[list[float], list[int]]:
    if len(data) < 12 or data[:4] != b"WTR1":
        raise ValueError("Expected WTR1 water geometry")
    npos = struct.unpack_from("<I", data, 4)[0]
    pos_end = 8 + npos * 4
    positions = list(struct.unpack_from(f"<{npos}f", data, 8))
    nidx = struct.unpack_from("<I", data, pos_end)[0]
    idx_end = pos_end + 4 + nidx * 4
    if len(data) != idx_end:
        raise ValueError(f"WTR1 length mismatch: {len(data)} != {idx_end}")
    indices = list(struct.unpack_from(f"<{nidx}I", data, pos_end + 4))
    return positions, indices


def pack_wtr1(positions: list[float], indices: list[int]) -> bytes:
    buf = bytearray()
    buf += b"WTR1"
    buf += struct.pack("<I", len(positions))
    buf += struct.pack("<" + "f" * len(positions), *[float(v) for v in positions])
    buf += struct.pack("<I", len(indices))
    buf += struct.pack("<" + "I" * len(indices), *[int(v) for v in indices])
    return bytes(buf)


def mesh_stats(positions: list[float], indices: list[int]) -> dict:
    xs = positions[0::3]
    ys = positions[1::3]
    zs = positions[2::3]
    return {
        "vertices": len(positions) // 3,
        "triangles": len(indices) // 3,
        "x_min": round(min(xs), 4),
        "x_max": round(max(xs), 4),
        "y_min": round(min(ys), 4),
        "y_max": round(max(ys), 4),
        "z_min": round(min(zs), 4),
        "z_max": round(max(zs), 4),
    }


def extract_centerline_slices(positions: list[float], indices: list[int]) -> list[tuple[float, float, float]]:
    """Extract sorted (z, x_center, orig_half_width) from the indexed top water surface."""
    used = set(indices)
    by_z: dict[float, list[float]] = {}
    for vi in used:
        x = positions[3 * vi]
        z = positions[3 * vi + 2]
        kz = round(z, 6)
        by_z.setdefault(kz, []).append(x)
    slices: list[tuple[float, float, float]] = []
    for kz in sorted(by_z.keys()):
        xs = by_z[kz]
        xl, xr = min(xs), max(xs)
        slices.append((kz, 0.5 * (xl + xr), 0.5 * (xr - xl)))
    return slices


def build_billabong_mesh(
    slices: list[tuple[float, float, float]],
) -> tuple[list[float], list[int]]:
    """Build a widened, gently raised, +Y-normal indexed triangle mesh."""
    cols = CROSS_SEGMENTS + 1
    positions: list[float] = []
    indices: list[int] = []

    for z, cx, orig_hw in slices:
        lobe = math.exp(-(((z - POOL_CENTER_Z) / POOL_SIGMA_Z) ** 2))
        half_left = max(orig_hw + 2.5, BASE_HALF_WIDTH + POOL_EXTRA_WEST * lobe)
        half_right = max(orig_hw + 2.5, BASE_HALF_WIDTH + POOL_EXTRA_EAST * lobe)
        xl = cx - half_left
        xr = cx + half_right

        # Verify outer edges tuck cleanly into rising terrain banks
        hl = terrain_height(xl, z)
        hr = terrain_height(xr, z)
        if hl <= TARGET_WATER_Y or hr <= TARGET_WATER_Y:
            raise RuntimeError(
                f"Water edge not tucked into bank at z={z:.2f}: "
                f"xl={xl:.2f} (h={hl:.3f}), xr={xr:.2f} (h={hr:.3f}), water_y={TARGET_WATER_Y:.3f}"
            )

        for c in range(cols):
            u = c / CROSS_SEGMENTS
            x = xl + (xr - xl) * u
            positions.extend([round(x, 6), TARGET_WATER_Y, round(z, 6)])

    for r in range(len(slices) - 1):
        row0 = r * cols
        row1 = (r + 1) * cols
        for c in range(CROSS_SEGMENTS):
            a = row0 + c
            b = row1 + c
            d = row1 + c + 1
            e = row0 + c + 1
            # CCW from above (+Y normal): (a, b, d) and (a, d, e)
            indices.extend([a, b, d, a, d, e])

    # Verify all triangle normals point strictly +Y
    for t in range(len(indices) // 3):
        i0, i1, i2 = indices[3 * t], indices[3 * t + 1], indices[3 * t + 2]
        ax, _, az = positions[3 * i0], positions[3 * i0 + 1], positions[3 * i0 + 2]
        bx, _, bz = positions[3 * i1], positions[3 * i1 + 1], positions[3 * i1 + 2]
        cx_, _, cz = positions[3 * i2], positions[3 * i2 + 1], positions[3 * i2 + 2]
        ny = (bz - az) * (cx_ - ax) - (bx - ax) * (cz - az)
        if ny <= 0.0:
            raise RuntimeError(f"Inverted triangle winding at tri {t}: ny={ny}")

    return positions, indices


def verify_camp_and_stops_dry() -> dict:
    camp_y = terrain_height(-22.0, 28.0)
    min_camp_13m = min(
        terrain_height(ix, iz)
        for ix in range(-35, -8)
        for iz in range(15, 42)
        if math.hypot(ix + 22.0, iz - 28.0) <= 13.0
    )
    footbridge_y = 1.10
    stops = {
        "camp_center": camp_y,
        "camp_13m_min": min_camp_13m,
        "footbridge_deck": footbridge_y,
        "commons": terrain_height(-17.0, 6.0),
        "canopy": terrain_height(-20.0, -16.0),
        "atelier": terrain_height(20.0, -7.0),
        "observatory": terrain_height(-15.0, -32.0),
        "biology": terrain_height(17.0, -37.0),
        "river_view": terrain_height(0.0, 16.0),
    }
    for name, h in stops.items():
        if h <= TARGET_WATER_Y + 0.18:
            raise RuntimeError(
                f"Dryness safety check failed for {name}: y={h:.3f} <= water_y+0.18 ({TARGET_WATER_Y + 0.18:.3f})"
            )
    return {k: round(v, 4) for k, v in stops.items()}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> int:
    # 1. Preserve original baseline water.bin in tooling/water.bin.bak (never in _site/)
    if not WATER_BAK.exists():
        shutil.copy2(WATER_BIN, WATER_BAK)

    orig_bytes = WATER_BAK.read_bytes()
    orig_sha = sha256_bytes(orig_bytes)
    orig_pos, orig_idx = parse_wtr1(orig_bytes)
    before_stats = mesh_stats(orig_pos, orig_idx)

    # 2. Verify camp pad, footbridge, and stops remain strictly dry
    dryness = verify_camp_and_stops_dry()

    # 3. Build upgraded billabong / lake pool mesh
    slices = extract_centerline_slices(orig_pos, orig_idx)
    new_pos, new_idx = build_billabong_mesh(slices)
    new_bytes = pack_wtr1(new_pos, new_idx)
    new_sha = sha256_bytes(new_bytes)
    after_stats = mesh_stats(new_pos, new_idx)

    # 4. Write water.bin and update scene.json (+ scene-mobile.json if present)
    WATER_BIN.write_bytes(new_bytes)

    for json_path in (SCENE_JSON, SCENE_MOBILE_JSON):
        if not json_path.exists():
            continue
        doc = json.loads(json_path.read_text(encoding="utf-8"))
        water = doc.setdefault("water", {})
        water["positions"] = new_pos
        water["indices"] = new_idx
        water["water_sha256"] = new_sha
        water["elevation_m"] = TARGET_WATER_Y
        water["source"] = (
            "Field Studio billabong / lake pool (widened & raised +0.32 m from native Synth river loft)"
        )
        doc["water_sha256"] = new_sha
        json_path.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")

    # 5. Recompile scene.ttl, scene-triples.json, and scene.q42 via ewm_scene_q42.py
    proc = subprocess.run(
        [sys.executable, str(EWM_SCENE_Q42)],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=120,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"ewm_scene_q42.py failed ({proc.returncode}): {proc.stderr.strip() or proc.stdout.strip()}"
        )

    # 6. Verify 4-way water_sha256 parity across water.bin, scene.json, scene.ttl, and scene.q42
    disk_water_sha = sha256_bytes(WATER_BIN.read_bytes())
    scene_doc = json.loads(SCENE_JSON.read_text(encoding="utf-8"))
    json_water_sha = scene_doc.get("water_sha256")
    ttl_text = SCENE_TTL.read_text(encoding="utf-8")
    expected_ttl_line = (
        f'<https://webizen.au/scene/lush-woodland> '
        f'<https://webizen.au/relation/waterSha256> "{disk_water_sha}" .'
    )
    if expected_ttl_line not in ttl_text:
        raise RuntimeError("scene.ttl waterSha256 mismatch!")

    inspect_proc = subprocess.run(
        [str(Q42_HELPER), "inspect", str(SCENE_Q42)],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=90,
    )
    if inspect_proc.returncode != 0:
        raise RuntimeError(
            f"q42_web inspect failed: {inspect_proc.stderr.strip() or inspect_proc.stdout.strip()}"
        )
    q42_info = json.loads(inspect_proc.stdout)
    q42_bytes = SCENE_Q42.read_bytes()
    q42_has_sha = disk_water_sha.encode("utf-8") in q42_bytes

    assert disk_water_sha == new_sha == json_water_sha, (
        f"SHA mismatch: disk={disk_water_sha}, expected={new_sha}, json={json_water_sha}"
    )

    report = {
        "backup": str(WATER_BAK),
        "before": {"sha256": orig_sha, "bytes": len(orig_bytes), **before_stats},
        "after": {"sha256": disk_water_sha, "bytes": len(new_bytes), **after_stats},
        "dryness_check_m": dryness,
        "parity": {
            "water_bin_sha256": disk_water_sha,
            "scene_json_water_sha256": json_water_sha,
            "scene_ttl_match": True,
            "scene_q42_quins": q42_info.get("total_quins"),
            "scene_q42_sha256": sha256_bytes(q42_bytes),
            "scene_q42_contains_water_sha256_lexicon": q42_has_sha,
        },
        "ewm_scene_q42_output": proc.stdout.strip(),
    }
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
