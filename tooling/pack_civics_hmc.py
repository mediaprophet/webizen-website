"""WP-A: Non-destructive QBDL v1 (.hmc) packager & Q42VOL v4 zone directory builder.

Reads ONLY from C:/github/poiesis and C:/github/eco-intent (never modifies them).
Outputs under C:/github/webizen-website:
  - production/civics-kit/<slug>.hmc (all 50 poiesis kit leaf HMCs)
  - data/ewm/civics-grounds/place.{n3,q42}
  - production/zones/community-grounds.hmc
  - data/ewm/construct-directory.{n3,q42}

Copyright (c) 2026 Timothy Charles Holborn.
Licensed under CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import hashlib
import json
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
POIESIS = Path(r"C:\github\poiesis")
ECO_INTENT = Path(r"C:\github\eco-intent")
HELPER = ROOT / "adapters" / "qualiadb" / "q42_web.exe"

KIT_Q42_PINNED = POIESIS / "community-grounds-kit" / "dist" / "community-grounds-kit-20261203-i.q42"
KIT_Q42_EXPECTED_SHA256 = "79ffab9a3eb0168b79365513d68236e80cae0229247d4f0b1cfcf348cce15ca2"

CIVICS_KIT_OUT = ROOT / "production" / "civics-kit"
GROUNDS_DIR = ROOT / "data" / "ewm" / "civics-grounds"
ZONES_OUT = ROOT / "production" / "zones"
CONSTRUCT_N3 = ROOT / "data" / "ewm" / "construct-directory.n3"
CONSTRUCT_Q42 = ROOT / "data" / "ewm" / "construct-directory.q42"

BUNDLE_MAGIC = b"QBDL"
BUNDLE_VERSION = 1
BUNDLE_FLAG_PAGE_ALIGN_4096 = 0x0001
BUNDLE_HEADER_SIZE = 64
PAGE_ALIGN = 4096

BANNED_NEEDLES = ("tesla", "spacex", "elon", "sovereign", "owl:thing")

# --- Castagnoli CRC-32C (reflected polynomial 0x82F63B78) ---
_CRC32C_TABLE = []
for _i in range(256):
    _c = _i
    for _ in range(8):
        _c = (_c >> 1) ^ 0x82F63B78 if (_c & 1) else (_c >> 1)
    _CRC32C_TABLE.append(_c)


def crc32c(data: bytes, init: int = 0xFFFFFFFF) -> int:
    crc = init
    table = _CRC32C_TABLE
    for b in data:
        crc = table[(crc ^ b) & 0xFF] ^ (crc >> 8)
    return crc ^ 0xFFFFFFFF


assert crc32c(b"123456789") == 0xE3069283, "CRC-32C Castagnoli self-test failed"


# --- Deterministic RFC 8949 CBOR matching ciborium::into_writer(&Vec<BundleEntry>) ---
def _cbor_head(major: int, n: int) -> bytes:
    if n < 24:
        return bytes([(major << 5) | n])
    if n <= 0xFF:
        return bytes([(major << 5) | 24, n])
    if n <= 0xFFFF:
        return bytes([(major << 5) | 25]) + struct.pack(">H", n)
    if n <= 0xFFFFFFFF:
        return bytes([(major << 5) | 26]) + struct.pack(">I", n)
    return bytes([(major << 5) | 27]) + struct.pack(">Q", n)


def _cbor_str(s: str) -> bytes:
    b = s.encode("utf-8")
    return _cbor_head(3, len(b)) + b


def _cbor_u8_array(bs: bytes) -> bytes:
    # qualia_core_db::bundle::BundleEntry::sha256 is Vec<u8> (without serde_bytes),
    # which ciborium serializes as a definite CBOR array of u8 integers.
    return _cbor_head(4, len(bs)) + b"".join(_cbor_head(0, x) for x in bs)


def _decode_cbor_item(buf: bytes, pos: int) -> tuple[object, int]:
    b = buf[pos]
    pos += 1
    major = b >> 5
    info = b & 0x1F
    if info < 24:
        val = info
    elif info == 24:
        val = buf[pos]
        pos += 1
    elif info == 25:
        val = struct.unpack_from(">H", buf, pos)[0]
        pos += 2
    elif info == 26:
        val = struct.unpack_from(">I", buf, pos)[0]
        pos += 4
    elif info == 27:
        val = struct.unpack_from(">Q", buf, pos)[0]
        pos += 8
    else:
        raise ValueError(f"Unsupported CBOR additional info {info}")
    if major == 0:
        return val, pos
    if major == 2:
        return buf[pos : pos + val], pos + val
    if major == 3:
        return buf[pos : pos + val].decode("utf-8"), pos + val
    if major == 4:
        arr = []
        for _ in range(val):
            item, pos = _decode_cbor_item(buf, pos)
            arr.append(item)
        return arr, pos
    if major == 5:
        mp = {}
        for _ in range(val):
            k, pos = _decode_cbor_item(buf, pos)
            v, pos = _decode_cbor_item(buf, pos)
            mp[k] = v
        return mp, pos
    raise ValueError(f"Unsupported CBOR major type {major}")


def encode_bundle_index(entries: list[dict]) -> bytes:
    parts = [_cbor_head(4, len(entries))]
    for e in entries:
        parts.append(_cbor_head(5, 5))
        parts.append(_cbor_str("key"))
        parts.append(_cbor_str(e["key"]))
        parts.append(_cbor_str("kind"))
        parts.append(_cbor_str(e["kind"]))
        parts.append(_cbor_str("offset"))
        parts.append(_cbor_head(0, e["offset"]))
        parts.append(_cbor_str("length"))
        parts.append(_cbor_head(0, e["length"]))
        parts.append(_cbor_str("sha256"))
        parts.append(_cbor_u8_array(e["sha256"]))
    return b"".join(parts)


def align_up(n: int, align: int = PAGE_ALIGN) -> int:
    return (n + align - 1) & ~(align - 1)


def build_qbdl_hmc(files: list[tuple[str, str, bytes]]) -> tuple[bytes, list[dict]]:
    """Build a QBDL v1 bundle with BUNDLE_FLAG_PAGE_ALIGN_4096 (0x0001)."""
    seen_keys: set[str] = set()
    buf = bytearray(BUNDLE_HEADER_SIZE)
    index: list[dict] = []

    for key, kind, payload in files:
        if not key or key in seen_keys:
            raise ValueError(f"Invalid or duplicate bundle key: {key!r}")
        seen_keys.add(key)
        padded = align_up(len(buf), PAGE_ALIGN)
        if padded > len(buf):
            buf.extend(b"\x00" * (padded - len(buf)))
        offset = len(buf)
        buf.extend(payload)
        digest = hashlib.sha256(payload).digest()
        index.append(
            {
                "key": key,
                "kind": kind,
                "offset": offset,
                "length": len(payload),
                "sha256": digest,
            }
        )

    idx_padded = align_up(len(buf), PAGE_ALIGN)
    if idx_padded > len(buf):
        buf.extend(b"\x00" * (idx_padded - len(buf)))
    index_offset = len(buf)
    index_bytes = encode_bundle_index(index)
    buf.extend(index_bytes)
    index_length = len(index_bytes)
    total_length = len(buf)

    struct.pack_into(
        "<4sHHIQQQI",
        buf,
        0,
        BUNDLE_MAGIC,
        BUNDLE_VERSION,
        BUNDLE_FLAG_PAGE_ALIGN_4096,
        len(index),
        index_offset,
        index_length,
        total_length,
        0,
    )
    crc = crc32c(bytes(buf))
    struct.pack_into("<I", buf, 36, crc)
    return bytes(buf), index


def verify_qbdl_hmc(raw: bytes) -> dict:
    if len(raw) < BUNDLE_HEADER_SIZE:
        raise ValueError("HMC shorter than 64-byte header")
    magic, ver, flags, count, idx_off, idx_len, total_len, stored_crc = struct.unpack_from(
        "<4sHHIQQQI", raw, 0
    )
    if magic != BUNDLE_MAGIC:
        raise ValueError(f"Bad HMC magic: {magic!r}")
    if ver != BUNDLE_VERSION:
        raise ValueError(f"Bad HMC version: {ver}")
    if flags != BUNDLE_FLAG_PAGE_ALIGN_4096:
        raise ValueError(f"Expected flags=0x0001, got {flags:#x}")
    if total_len != len(raw):
        raise ValueError(f"Length mismatch: header {total_len} != actual {len(raw)}")
    if raw[40:64] != b"\x00" * 24:
        raise ValueError("Reserved header bytes [40..64) are non-zero")
    if idx_off % PAGE_ALIGN != 0 or idx_off + idx_len != total_len:
        raise ValueError("Index offset/length alignment or bounds invalid")

    zeroed = bytearray(raw)
    zeroed[36:40] = b"\x00\x00\x00\x00"
    computed_crc = crc32c(bytes(zeroed))
    if computed_crc != stored_crc:
        raise ValueError(f"CRC-32C mismatch: stored {stored_crc:#x} != computed {computed_crc:#x}")

    decoded, end_pos = _decode_cbor_item(raw[idx_off : idx_off + idx_len], 0)
    if end_pos != idx_len or not isinstance(decoded, list) or len(decoded) != count:
        raise ValueError("CBOR index decode count mismatch")

    entries_out = []
    for row in decoded:
        off = row["offset"]
        ln = row["length"]
        if off % PAGE_ALIGN != 0 or off < BUNDLE_HEADER_SIZE or off + ln > idx_off:
            raise ValueError(f"Entry {row['key']} unaligned or out of bounds")
        slice_bytes = raw[off : off + ln]
        actual_sha = hashlib.sha256(slice_bytes).digest()
        if bytes(row["sha256"]) != actual_sha:
            raise ValueError(f"Entry {row['key']} SHA-256 mismatch")
        entries_out.append(
            {
                "key": row["key"],
                "kind": row["kind"],
                "offset": off,
                "length": ln,
                "sha256": actual_sha.hex(),
            }
        )
    return {
        "bytes": total_len,
        "sha256": hashlib.sha256(raw).hexdigest(),
        "crc32c": f"{stored_crc:#010x}",
        "flags": flags,
        "entry_count": count,
        "index_offset": idx_off,
        "index_length": idx_len,
        "entries": entries_out,
    }


def check_no_banned(text: str, label: str) -> None:
    low = text.lower()
    for token in BANNED_NEEDLES:
        if token in low:
            raise ValueError(f"{label} contains forbidden token {token!r}")


def discover_poiesis_slugs() -> list[str]:
    sys.path.insert(0, str(POIESIS))
    import _civics_asset_logic as cal  # noqa: E402

    slugs = sorted(cal.LOGIC.keys())
    if len(slugs) != 50:
        raise RuntimeError(f"Expected 50 poiesis kit slugs, found {len(slugs)}")
    return slugs


def load_poiesis_dims(slugs: list[str]) -> dict[str, dict]:
    dims = {}
    for slug in slugs:
        n3 = (POIESIS / slug / "ontology" / "artefact.n3").read_text(encoding="utf-8")
        def grab(pred: str) -> str | None:
            m = re.search(rf'made:{pred}\s+"([^"]+)"', n3)
            return m.group(1) if m else None
        dims[slug] = {
            "lengthM": float(grab("lengthM") or 2.0),
            "widthM": float(grab("widthM") or 2.0),
            "heightM": float(grab("heightM") or 2.0),
            "substrate": grab("substrate") or "compacted_grade",
            "waterRelation": grab("waterRelation") or "above_grade",
            "collisionResponse": grab("collisionResponse") or "static_stop",
            "mount": grab("mount") or "fixed",
        }
    return dims


def pack_all_kit_hmcs(slugs: list[str]) -> list[dict]:
    CIVICS_KIT_OUT.mkdir(parents=True, exist_ok=True)
    summaries = []
    for slug in slugs:
        q42_path = POIESIS / slug / "dist" / "artefact.q42"
        vibe_path = POIESIS / slug / "source" / "actuation.vibe"
        mesh_path = POIESIS / slug / "dist" / f"{slug}.10d"
        for p in (q42_path, vibe_path, mesh_path):
            if not p.is_file():
                raise FileNotFoundError(f"Missing kit artefact {p}")
        files = [
            ("ontology/artefact.q42", "q42", q42_path.read_bytes()),
            ("logic/actuation.vibe", "vibe", vibe_path.read_bytes()),
            (f"outputs/{slug}.10d", "10d", mesh_path.read_bytes()),
        ]
        hmc_bytes, _ = build_qbdl_hmc(files)
        out_path = CIVICS_KIT_OUT / f"{slug}.hmc"
        out_path.write_bytes(hmc_bytes)
        verified = verify_qbdl_hmc(hmc_bytes)
        summaries.append(
            {
                "slug": slug,
                "path": str(out_path.relative_to(ROOT)).replace("\\", "/"),
                "bytes": verified["bytes"],
                "sha256": verified["sha256"],
                "crc32c": verified["crc32c"],
            }
        )
    return summaries


def seal_n3_to_q42(n3_path: Path, q42_path: Path) -> dict:
    sys.path.insert(0, str(ROOT / "tooling"))
    import ewm_horizons_space as h  # noqa: E402

    text = n3_path.read_text(encoding="utf-8")
    check_no_banned(text, n3_path.name)

    # Parse @prefix + static statements (including multi-line & prefixed subjects)
    prefixes: dict[str, str] = {}
    buf: list[str] = []
    stmts: list[str] = []
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        m_pfx = h.PREFIX_RE.match(line)
        if m_pfx:
            prefixes[m_pfx.group(1)] = m_pfx.group(2)
            continue
        buf.append(line)
        if line.endswith("."):
            stmts.append(" ".join(buf))
            buf = []
    if buf:
        raise ValueError(f"Unterminated N3 statement in {n3_path}: {buf}")

    triples: list[list[str]] = []
    for stmt in stmts:
        stmt = stmt.rstrip(".").strip()
        parts = stmt.split(None, 1)
        if len(parts) != 2:
            raise ValueError(f"Bad N3 statement in {n3_path}: {stmt[:120]}")
        subj = h.expand_curie(parts[0], prefixes)
        for part in h.split_top_level(parts[1], ";"):
            if not part:
                continue
            pred, obj = h.split_pred_obj(part)
            predicate = h.expand_curie(pred, prefixes)
            for item in h.split_top_level(obj, ","):
                triples.append([subj, predicate, h.object_term(item, prefixes)])

    q42_path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="wp-a-q42-") as tmp:
        tmp_dir = Path(tmp)
        tpath = tmp_dir / "triples.json"
        out_tmp = tmp_dir / q42_path.name
        tpath.write_text(json.dumps(triples, ensure_ascii=False) + "\n", encoding="utf-8")
        res = subprocess.run(
            [str(HELPER), "build", str(tpath), str(out_tmp)],
            capture_output=True,
            text=True,
            encoding="utf-8",
        )
        if res.returncode != 0:
            raise RuntimeError(f"q42_web build failed for {q42_path}: {res.stderr or res.stdout}")
        raw = out_tmp.read_bytes()
        assert raw[:3] == b"Q42"
        q42_path.write_bytes(raw)

    insp = json.loads(
        subprocess.check_output([str(HELPER), "inspect", str(q42_path)], encoding="utf-8")
    )
    assert insp["version"] == 4 and insp["verified_blocks"] is True
    return {
        "n3_bytes": n3_path.stat().st_size,
        "n3_sha256": hashlib.sha256(n3_path.read_bytes()).hexdigest(),
        "q42_bytes": q42_path.stat().st_size,
        "q42_sha256": hashlib.sha256(q42_path.read_bytes()).hexdigest(),
        "triples": len(triples),
        "quins": insp["total_quins"],
        "version": insp["version"],
        "verified_blocks": insp["verified_blocks"],
    }


def _assert_no_overlaps(placements: list[dict], dims: dict[str, dict]) -> None:
    by_epoch: dict[str, list[dict]] = {"pastoral": [], "recent": [], "present": [], "nearFuture": []}
    for p in placements:
        if p.get("seated_in"):
            continue
        ep = p["epoch"]
        if ep == "all":
            for k in by_epoch:
                by_epoch[k].append(p)
        else:
            by_epoch[ep].append(p)

    for epoch, items in by_epoch.items():
        boxes = []
        for it in items:
            if it["kind"] == "biosphere":
                lx, wz = 2.0, 2.0
            else:
                d = dims[it["slug"]]
                lx, wz = d["lengthM"], d["widthM"]
            x, z = it["pos"][0], it["pos"][2]
            boxes.append((it["id"], x - lx * 0.5, x + lx * 0.5, z - wz * 0.5, z + wz * 0.5))
        for i in range(len(boxes)):
            id1, x10, x11, z10, z11 = boxes[i]
            for j in range(i + 1, len(boxes)):
                id2, x20, x21, z20, z21 = boxes[j]
                if x10 < x21 and x11 > x20 and z10 < z21 and z11 > z20:
                    raise AssertionError(
                        f"Overlap in epoch={epoch}: {id1} [{x10:.2f}..{x11:.2f}, {z10:.2f}..{z11:.2f}] "
                        f"vs {id2} [{x20:.2f}..{x21:.2f}, {z20:.2f}..{z21:.2f}]"
                    )


def build_community_grounds_place(dims: dict[str, dict]) -> dict:
    # Verify eco-intent biosphere HMCs exist (read-only)
    biosphere_taxa = [
        ("tree-melliodora-1", "eucalyptus-melliodora", [297.0, 0.0, 40.0]),
        ("tree-melliodora-2", "eucalyptus-melliodora", [366.0, 0.0, 42.0]),
        ("tree-camaldulensis-1", "eucalyptus-camaldulensis", [312.0, 0.0, 70.5]),
        ("tree-camaldulensis-2", "eucalyptus-camaldulensis", [342.0, 0.0, 70.5]),
        ("tree-acacia-1", "acacia-pycnantha", [302.0, 0.0, 62.0]),
        ("tree-banksia-1", "banksia-integrifolia", [366.0, 0.0, 56.0]),
        ("riparian-lomandra-1", "lomandra-longifolia", [324.0, 0.0, 71.0]),
        ("riparian-lomandra-2", "lomandra-longifolia", [332.0, 0.0, 71.0]),
        ("riparian-poa-1", "poa-labillardierei", [328.0, 0.0, 71.0]),
    ]
    for _, taxon, _ in biosphere_taxa:
        assert (ECO_INTENT / taxon / "dist" / f"{taxon}.hmc").is_file(), f"Missing {taxon}.hmc"

    placements: list[dict] = []
    for pid, taxon, pos in biosphere_taxa:
        placements.append(
            {
                "id": pid,
                "kind": "biosphere",
                "slug": taxon,
                "epoch": "all",
                "pos": pos,
                "yaw": 0.0,
                "hmc_url": f"/intenteco/{taxon}/dist/{taxon}.hmc",
                "class": "ocs:BiosphereFloraPlacement",
                "substrate": "soil_rooted",
                "water_relation": "above_grade",
                "collision": "rooted_sway",
            }
        )

    def kit_p(
        pid: str,
        slug: str,
        epoch: str,
        pos: list[float],
        yaw: float = 0.0,
        seated_in: str | None = None,
        bay_start: int | None = None,
        bay_span: int | None = None,
    ) -> dict:
        d = dims[slug]
        return {
            "id": pid,
            "kind": "kit",
            "slug": slug,
            "epoch": epoch,
            "pos": pos,
            "yaw": yaw,
            "hmc_url": f"/production/civics-kit/{slug}.hmc",
            "class": "made:CivicsFacility",
            "substrate": d["substrate"],
            "water_relation": d["waterRelation"],
            "collision": d["collisionResponse"],
            "seated_in": seated_in,
            "bay_start": bay_start,
            "bay_span": bay_span,
        }

    # pastoral (~1926)
    placements.append(kit_p("pastoral-stockyard-rail", "pastoral-stockyard-rail", "pastoral", [318.0, 0.0, 48.0]))
    placements.append(kit_p("pastoral-rainwater-tank", "rainwater-tank-stand", "pastoral", [329.0, 0.0, 48.0]))

    # recent (~2016)
    placements.append(kit_p("recent-diesel-genset", "showground-diesel-genset", "recent", [315.0, 0.0, 46.0]))
    placements.append(kit_p("recent-potable-standpipe", "community-potable-standpipe", "recent", [325.0, 0.0, 54.0]))
    placements.append(kit_p("recent-ablution-block", "community-ablution-block", "recent", [315.0, 0.0, 56.0]))

    # present (2026)
    placements.append(kit_p("present-noticeboard", "community-noticeboard", "present", [330.0, 0.0, 52.0]))
    placements.append(kit_p("present-powered-bay-1", "community-powered-site-bay", "present", [303.0, 0.0, 56.0]))
    placements.append(kit_p("present-powered-bay-2", "community-powered-site-bay", "present", [303.0, 0.0, 48.0]))
    placements.append(kit_p("present-potable-standpipe", "community-potable-standpipe", "present", [311.5, 0.0, 52.0]))
    placements.append(kit_p("present-ablution-block", "community-ablution-block", "present", [318.5, 0.0, 56.0]))
    placements.append(kit_p("present-rainwater-tank", "rainwater-tank-stand", "present", [325.5, 0.0, 56.0]))
    placements.append(kit_p("present-river-pontoon", "river-pontoon", "present", [336.0, 0.22, 80.0], yaw=1.57))

    # nearFuture (~2031 hypothetical people-led civics kit — notAPlaceUpgradeClaim true)
    # Row A: Dignity hub (z=56 & z=48)
    placements.append(kit_p("nf-powered-bay-1", "community-powered-site-bay", "nearFuture", [302.0, 0.0, 56.0]))
    placements.append(kit_p("nf-powered-bay-2", "community-powered-site-bay", "nearFuture", [302.0, 0.0, 48.0]))
    placements.append(kit_p("nf-solar-shade-canopy", "community-solar-shade-canopy", "nearFuture", [313.0, 0.0, 56.0]))
    placements.append(kit_p("nf-ablution-block", "community-ablution-block", "nearFuture", [323.5, 0.0, 56.0]))
    placements.append(kit_p("nf-laundry-block", "community-laundry-block", "nearFuture", [334.0, 0.0, 56.0]))
    placements.append(kit_p("nf-kitchen-block", "community-kitchen-block", "nearFuture", [344.0, 0.0, 56.0]))
    placements.append(kit_p("nf-potable-standpipe", "community-potable-standpipe", "nearFuture", [312.0, 0.0, 49.0]))
    placements.append(kit_p("nf-noticeboard", "community-noticeboard", "nearFuture", [320.0, 0.0, 49.0]))
    placements.append(kit_p("nf-project-connect", "project-connect-node", "nearFuture", [327.0, 0.0, 48.0]))
    placements.append(kit_p("nf-edge-databox", "community-edge-databox", "nearFuture", [332.0, 0.0, 48.0]))

    # Row B: ISO-Skid Rack & Microgrid row (z=39)
    placements.append(kit_p("nf-pv-farm-row", "community-pv-farm-row", "nearFuture", [307.0, 0.0, 39.0]))
    placements.append(kit_p("nf-battery-bank", "community-battery-bank", "nearFuture", [319.0, 0.0, 39.0]))
    placements.append(kit_p("nf-microgrid-switchgear", "community-microgrid-switchgear", "nearFuture", [326.0, 0.0, 39.0]))
    placements.append(kit_p("nf-skid-plant", "skid-iso-20-plant", "nearFuture", [333.0, 0.0, 39.0]))
    placements.append(kit_p("nf-skid-rack-2", "skid-iso-20", "nearFuture", [341.0, 0.0, 39.0]))
    placements.append(
        kit_p("nf-mod-pyrolysis", "skid-mod-pyrolysis", "nearFuture", [339.20, 0.30, 39.0], seated_in="nf-skid-rack-2", bay_start=0, bay_span=2)
    )
    placements.append(
        kit_p("nf-mod-water", "skid-mod-water", "nearFuture", [341.00, 0.30, 39.0], seated_in="nf-skid-rack-2", bay_start=2, bay_span=2)
    )
    placements.append(
        kit_p("nf-mod-urea", "skid-mod-urea-recovery", "nearFuture", [342.80, 0.30, 39.0], seated_in="nf-skid-rack-2", bay_start=4, bay_span=2)
    )
    placements.append(kit_p("nf-skid-materials", "skid-iso-20-materials", "nearFuture", [349.0, 0.0, 39.0]))
    placements.append(kit_p("nf-rainwater-tank", "rainwater-tank-stand", "nearFuture", [356.0, 0.0, 39.0]))

    # Row C: Syn-Diesel & Soil Remediation row (z=29)
    placements.append(kit_p("nf-skid-synfuel", "skid-iso-20-synfuel", "nearFuture", [306.0, 0.0, 29.0]))
    placements.append(kit_p("nf-mod-oil-press", "skid-mod-oil-press", "nearFuture", [312.0, 0.0, 29.0]))
    placements.append(kit_p("nf-mod-oil-blend", "skid-mod-oil-blend", "nearFuture", [315.0, 0.0, 29.0]))
    placements.append(kit_p("nf-jatropha-stand", "jatropha-stand", "nearFuture", [319.0, 0.0, 29.0]))
    placements.append(kit_p("nf-pongamia-tree", "pongamia-tree", "nearFuture", [323.0, 0.0, 29.0]))
    placements.append(kit_p("nf-camelina-plot", "camelina-plot", "nearFuture", [328.0, 0.0, 29.0]))
    placements.append(kit_p("nf-sunflower-phyto", "sunflower-phytoremediation", "nearFuture", [334.0, 0.0, 29.0]))

    # Row D: Ecosystem & Living Water Loop
    placements.append(kit_p("nf-compost-bay", "compost-bay", "nearFuture", [341.0, 0.0, 29.0]))
    placements.append(kit_p("nf-worm-farm", "worm-farm", "nearFuture", [346.0, 0.0, 29.0]))
    placements.append(kit_p("nf-market-garden", "market-garden-bed", "nearFuture", [351.0, 0.0, 29.0]))
    placements.append(kit_p("nf-tomato-trellis", "tomato-trellis-bed", "nearFuture", [356.0, 0.0, 29.0]))
    placements.append(kit_p("nf-orchard-tree", "orchard-fruit-tree", "nearFuture", [361.0, 0.0, 29.0]))
    placements.append(kit_p("nf-citrus-tree", "citrus-tree", "nearFuture", [365.0, 0.0, 29.0]))
    placements.append(kit_p("nf-poultry-house", "poultry-house-and-run", "nearFuture", [357.0, 0.0, 48.0]))
    placements.append(kit_p("nf-livestock-shelter", "small-livestock-shelter", "nearFuture", [357.0, 0.0, 56.0]))
    placements.append(kit_p("nf-reed-bed-wetland", "reed-bed-wetland", "nearFuture", [351.0, 0.0, 66.0]))
    placements.append(kit_p("nf-natural-pool", "natural-pool", "nearFuture", [358.0, 0.0, 66.0]))
    placements.append(kit_p("nf-river-pontoon", "river-pontoon", "nearFuture", [336.0, 0.22, 80.0], yaw=1.57))

    _assert_no_overlaps(placements, dims)

    lines = [
        "@prefix rdf:    <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .",
        "@prefix rdfs:   <http://www.w3.org/2000/01/rdf-schema#> .",
        "@prefix xsd:    <http://www.w3.org/2001/XMLSchema#> .",
        "@prefix dct:    <http://purl.org/dc/terms/> .",
        "@prefix made:   <urn:qualia:made:> .",
        "@prefix civics: <https://civics.au/ns/grounds#> .",
        "@prefix kit:    <urn:qualia:design:community-grounds-kit:> .",
        "@prefix ocs:    <https://webizen.au/ontology/ocs#> .",
        "@prefix rel:    <https://webizen.au/relation/> .",
        "@prefix zone:   <https://webizen.au/zones/community-grounds#> .",
        "",
        "<qualia://construct/webizen/cotter-corridor/community-grounds>",
        "    a ocs:ConstructZone, made:CivicsFacility ;",
        '    rdfs:label "Community Grounds & Cotter River Reach" ;',
        '    dct:title "Cotter Corridor — Community Grounds Compositional Zone" ;',
        '    ocs:httpsRoute "/p/cotter-corridor/community-grounds/" ;',
        '    ocs:manifoldId "M1" ;',
        '    ocs:scaleRegime "LocalEnu" ;',
        '    ocs:usri "urn:omni:v1:physical:observable:standard:earth:wgs84" ;',
        '    ocs:centerX "330.0"^^xsd:double ;',
        '    ocs:centerY "0.0"^^xsd:double ;',
        '    ocs:centerZ "55.1"^^xsd:double ;',
        '    ocs:waterlineY "0.22"^^xsd:double ;',
        '    ocs:zoneBundleUrl "/production/zones/community-grounds.hmc" ;',
        '    ocs:zoneVibeKey "logic/zone.vibe" ;',
        '    ocs:zoneEmfKey "fields/water-and-grade.emf" ;',
        '    ocs:kitBundleKey "ontology/community-grounds-kit.q42" ;',
        f'    ocs:kitSealedSha256 "{KIT_Q42_EXPECTED_SHA256}" ;',
        '    made:notAPlaceUpgradeClaim "true"^^xsd:boolean ;',
    ]
    for p in placements:
        lines.append(f"    ocs:hasPlacement zone:{p['id']} ;")
    lines[-1] = lines[-1].rstrip(" ;") + " ."
    lines.append("")

    for p in placements:
        lines.extend(
            [
                f"zone:{p['id']}",
                f"    a {p['class']} ;",
                f'    rdfs:label "{p["slug"]}" ;',
                f'    ocs:placementId "{p["id"]}" ;',
                f'    ocs:assetSlug "{p["slug"]}" ;',
                f'    ocs:assetKind "{p["kind"]}" ;',
                f'    ocs:epochViewport "{p["epoch"]}" ;',
                f'    ocs:hmcUrl "{p["hmc_url"]}" ;',
                f'    ocs:posX "{p["pos"][0]:.4f}"^^xsd:double ;',
                f'    ocs:posY "{p["pos"][1]:.4f}"^^xsd:double ;',
                f'    ocs:posZ "{p["pos"][2]:.4f}"^^xsd:double ;',
                f'    ocs:yawRad "{p["yaw"]:.4f}"^^xsd:double ;',
                f'    made:substrate "{p["substrate"]}" ;',
                f'    made:waterRelation "{p["water_relation"]}" ;',
                f'    made:collisionResponse "{p["collision"]}" ;',
            ]
        )
        if p["epoch"] == "nearFuture":
            lines.append('    made:notAPlaceUpgradeClaim "true"^^xsd:boolean ;')
        if p.get("seated_in"):
            lines.append(f"    ocs:seatedIn zone:{p['seated_in']} ;")
            lines.append(f'    made:bayStart "{p["bay_start"]}"^^xsd:integer ;')
            lines.append(f'    made:baySpan "{p["bay_span"]}"^^xsd:integer ;')
        lines[-1] = lines[-1].rstrip(" ;") + " ."
        lines.append("")

    place_n3 = GROUNDS_DIR / "place.n3"
    place_q42 = GROUNDS_DIR / "place.q42"
    place_n3.write_text("\n".join(lines), encoding="utf-8", newline="\n")
    q42_info = seal_n3_to_q42(place_n3, place_q42)
    q42_info["placement_count"] = len(placements)
    return q42_info


def pack_community_grounds_hmc() -> dict:
    place_q42 = GROUNDS_DIR / "place.q42"
    zone_vibe = GROUNDS_DIR / "zone.vibe"
    emf_path = GROUNDS_DIR / "water-and-grade.emf"

    kit_bytes = KIT_Q42_PINNED.read_bytes()
    kit_sha = hashlib.sha256(kit_bytes).hexdigest()
    if kit_sha != KIT_Q42_EXPECTED_SHA256:
        raise RuntimeError(f"Pinned kit SHA mismatch: {kit_sha} != {KIT_Q42_EXPECTED_SHA256}")

    ZONES_OUT.mkdir(parents=True, exist_ok=True)
    hmc_bytes, _ = build_qbdl_hmc(
        [
            ("ontology/place.q42", "q42", place_q42.read_bytes()),
            ("ontology/community-grounds-kit.q42", "q42", kit_bytes),
            ("logic/zone.vibe", "vibe", zone_vibe.read_bytes()),
            ("fields/water-and-grade.emf", "emf", emf_path.read_bytes()),
        ]
    )
    out_hmc = ZONES_OUT / "community-grounds.hmc"
    out_hmc.write_bytes(hmc_bytes)
    verified = verify_qbdl_hmc(hmc_bytes)
    verified["path"] = str(out_hmc.relative_to(ROOT)).replace("\\", "/")
    return verified


def build_construct_directory() -> dict:
    zones = [
        ("cotter-corridor/community-grounds", "M1", "/production/zones/community-grounds.hmc", [330.0, 0.0, 55.1], -1.25, "LocalEnu", "present", "Community Grounds"),
        ("cotter-corridor/skid-plant", "M1", "/production/zones/community-grounds.hmc", [335.0, 0.0, 36.0], 0.0, "LocalEnu", "nearFuture", "ISO-Skid Plant & Microgrid Row"),
        ("cotter-corridor/living-water", "M1", "/production/zones/community-grounds.hmc", [355.0, 0.0, 62.0], 0.4, "LocalEnu", "nearFuture", "Living Water & Reed-Bed Loop"),
        ("cotter-corridor/river-pontoon", "M1", "/production/zones/community-grounds.hmc", [336.0, 0.22, 80.0], 1.57, "LocalEnu", "present", "Cotter River Pontoon"),
        ("cotter-corridor/stromlo-ridge", "M1", "", [-1014.71, 0.0, 187.27], 0.78, "LocalEnu", "present", "Mount Stromlo Observatory Ridge"),
        ("field-studio/riparian-creek", "M2", "", [0.0, 2.0, 16.0], 0.0, "LocalEnu", "present", "Field Studio Riparian Creek"),
        ("field-studio/star-taxi-pad", "M2", "", [-18.0, 4.49, 31.0], 0.0, "LocalEnu", "present", "OCS Star Taxi Pad"),
        ("heliosphere/earth-orbit", "M0", "", [0.0, 12500000.0, 0.0], 0.0, "PlanetaryWgs84", "present", "Earth Orbit (12,500 km)"),
        ("heliosphere/moon", "M0", "", [241295645.76, -291327786.48, -138211424.17], 0.0, "HeliocentricIcrf", "present", "Moon (Luna / JPL 301)"),
        ("heliosphere/mars", "M0", "", [-72391939208.31, 208026428048.87, 97369318095.57], 0.0, "HeliocentricIcrf", "present", "Mars (JPL 499)"),
        ("heliosphere/jupiter", "M0", "", [-560795605487.64, 514290106885.72, 234089644457.49], 0.0, "HeliocentricIcrf", "present", "Jupiter (JPL 599)"),
        ("heliosphere/saturn", "M0", "", [1375309264216.08, 300767025613.41, 65000023618.90], 0.0, "HeliocentricIcrf", "present", "Saturn (JPL 699)"),
        ("heliosphere/starman", "M0", "", [198522702615.15, 58694433521.34, 29199239553.39], 0.0, "HeliocentricIcrf", "present", "Starman Roadster Exhibit (JPL -143205)"),
    ]

    lines = [
        "@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .",
        "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .",
        "@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .",
        "@prefix dct:  <http://purl.org/dc/terms/> .",
        "@prefix ocs:  <https://webizen.au/ontology/ocs#> .",
        "@prefix rel:  <https://webizen.au/relation/> .",
        "",
        "<qualia://construct/webizen>",
        "    a ocs:ConstructDirectory ;",
        '    rdfs:label "The Construct · Webizen Zone Directory" ;',
        '    dct:title "Canonical qualia://construct/webizen Place & Zone Directory" ;',
        f'    ocs:zoneCount "{len(zones)}"^^xsd:integer ;',
    ]
    for slug, *_ in zones:
        lines.append(f"    ocs:hasZone <qualia://construct/webizen/{slug}> ;")
    lines[-1] = lines[-1].rstrip(" ;") + " ."
    lines.append("")

    for slug, manifold, hmc_url, spawn, yaw, regime, epoch, label in zones:
        uri = f"qualia://construct/webizen/{slug}"
        route = f"/p/{slug}/"
        lines.extend(
            [
                f"<{uri}>",
                "    a ocs:ConstructZone ;",
                f'    rdfs:label "{label}" ;',
                f'    ocs:zoneSlug "{slug}" ;',
                f'    ocs:httpsRoute "{route}" ;',
                f'    ocs:manifoldId "{manifold}" ;',
                f'    ocs:spawnX "{spawn[0]:.2f}"^^xsd:double ;',
                f'    ocs:spawnY "{spawn[1]:.2f}"^^xsd:double ;',
                f'    ocs:spawnZ "{spawn[2]:.2f}"^^xsd:double ;',
                f'    ocs:yawRad "{yaw:.2f}"^^xsd:double ;',
                f'    ocs:ocsRegime "{regime}" ;',
                f'    ocs:defaultEpoch "{epoch}" ;',
            ]
        )
        if hmc_url:
            lines.append(f'    ocs:zoneBundleUrl "{hmc_url}" ;')
        lines[-1] = lines[-1].rstrip(" ;") + " ."
        lines.append("")

    CONSTRUCT_N3.write_text("\n".join(lines), encoding="utf-8", newline="\n")
    return seal_n3_to_q42(CONSTRUCT_N3, CONSTRUCT_Q42)


def main() -> int:
    slugs = discover_poiesis_slugs()
    dims = load_poiesis_dims(slugs)
    kit_hmcs = pack_all_kit_hmcs(slugs)
    place_info = build_community_grounds_place(dims)
    zone_hmc = pack_community_grounds_hmc()
    dir_info = build_construct_directory()

    report = {
        "kit_count": len(kit_hmcs),
        "kit_total_bytes": sum(k["bytes"] for k in kit_hmcs),
        "kit_hmcs_sample": kit_hmcs[:5],
        "community_grounds_place": place_info,
        "community_grounds_hmc": zone_hmc,
        "construct_directory": dir_info,
    }
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
