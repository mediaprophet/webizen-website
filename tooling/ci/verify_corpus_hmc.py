#!/usr/bin/env python3
# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Automated Machine Corpus & Boot-Cartridge Verifier (SOTA-13A, REQ-GOV-04, ENF-10).

Validates:
1. YAML-LD / RDF manifests use canonical `https://ns.civics.au/` namespaces (rejecting legacy
   un-migrated `qualiadb.org` / `ecopunk.org` namespaces, prohibited vocabulary, and Windows drive paths).
2. Retired ad-hoc Python packers (`ewm_pack.py`, `pack_civics_hmc.py`, `ewm_operator_skl1.py`,
   `apply_cotter_synth_v2_assets.py`) remain absent from `tooling/`.
3. `.hmc` bundles (both 4 KB-aligned `QBDL` v1 Chronicles and Deflate/Store ZIP `.hmc` packages):
   whole-file CRC-32C / per-member IEEE CRC-32, per-entry SHA-256, KTX2 header & mip-pyramid
   validity, uncooked raster texture detection, and embedded `.10d` structural verification.
4. `.10d` containers: 64-byte `10d\\0` header, whole-file & per-section Castagnoli CRC-32C,
   strictly ordered non-overlapping section table, `MID2` `HOLO 0x0306` presence, `MAT5` +
   `TXVR 0x0412` (`MID2` or `FieldSidecar` `TXVR..TXVE` CRC-32C) sealing when textured, and
   strict absence of spurious `SKL2`/`SKL1` (`SectionType 16`) sections in static terrain/river/road/water assets.
5. Boot cartridge (`data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml`) SHA-256 integrity.
6. Emits deterministic JSON receipts capable of regenerating `docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md`
   strictly from machine-verified JSON without fabricating Track B corpus counts.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
import math
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import zipfile
import zlib
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import yaml

_CI_DIR = str(Path(__file__).resolve().parent)
if _CI_DIR not in sys.path:
    sys.path.insert(0, _CI_DIR)

import corpus_content_checks as _ccc  # noqa: E402

DEFAULT_WEBSITE_ROOT = Path(__file__).resolve().parents[2]
RECEIPT_SCHEMA = "webizen.corpus-hmc-verification-receipt/v1"
EXPECTED_STANDALONE_REPOS = 443
MAX_NON_RENDER_RATIO = 0.15
REQUIRED_NAMESPACE = _ccc.REQUIRED_NAMESPACE
LEGACY_NAMESPACES = _ccc.LEGACY_NAMESPACES
RETIRED_PACKERS = (
    "tooling/ewm_pack.py",
    "tooling/pack_civics_hmc.py",
    "tooling/ewm_operator_skl1.py",
    "tooling/apply_cotter_synth_v2_assets.py",
)
REQUIRED_MULTISCALE_LAYERS = (
    "L0Continuum",
    "L1RigidArticulatedPgaXpbd",
    "L2SoftBodyFluid",
    "L3MolecularChemical",
    "L4CellularBiological",
    "L5EcologicalGeomorphic",
    "L6QuantumPhysics",
)

MAGIC_10D = b"10d\x00"
HEADER_10D_SIZE = 64
HEADER_10D_CRC_OFFSET = 52
SECTION_DESC_SIZE = 24
MAX_10D_SECTIONS = 1024

SEC_QUANTIZED_MESH = 1
SEC_PROVENANCE = 7
SEC_FIELD_SIDECAR = 8
SEC_TOPOLOGY = 10
SEC_SPATIAL_INDEX = 11
SEC_MATERIALS = 13
SEC_TEXCOORDS = 14
SEC_MID2 = 15
SEC_SKELETAL = 16
SEC_ENTITY_ONTOLOGY = 17
SEC_PROCEDURAL = 18
SEC_IMPOSTOR = 19
SEC_CLUSTER_DAG = 23

FIELD_KIND_AREF = 0x0301
FIELD_KIND_IOVR = 0x0302
FIELD_KIND_INST = 0x0303
FIELD_KIND_HOLO = 0x0306
FIELD_KIND_TXVR = 0x0412
TXVR_RECORD_BYTES = 32

BUNDLE_MAGIC = b"QBDL"
BUNDLE_HEADER_SIZE = 64
BUNDLE_CRC_OFFSET = 36
BUNDLE_FLAG_PAGE_ALIGN_4096 = 0x0001
ONTOLOGICAL_INDEX_KEY = "manifest/ontological_index.cborld"
KTX2_MAGIC = bytes([0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A])

_PROHIBITED_VOCAB_RE = re.compile(r"\b(?:self-)?" + "sov" + r"ereign\w*\b", re.I)
_WIN_DRIVE_RE = re.compile(
    r"(?<![A-Za-z])(?:[A-Za-z]:[/\\]Users[/\\]|[A-Za-z]:[/\\]Program Files|[A-Za-z]:[/\\]github[/\\]|[A-Za-z]:[/\\]synth-output)"
)
_SHA256_HEX_RE = re.compile(r"^[0-9a-f]{64}$")
_STATIC_GEOMORPHIC_TOKENS = frozenset(
    {
        "terrain",
        "river",
        "water",
        "road",
        "roads",
        "riparian",
        "substrate",
        "corridor",
        "catchment",
        "geomorphic",
    }
)
_STATIC_GEOMORPHIC_PHRASES = (
    "riparian-substrate",
    "base-tile",
    "base-tiles",
    "world-tile",
    "world-tiles",
    "civil-corridor",
)
_NON_STATIC_GEOMORPHIC_TOKENS = frozenset(
    {
        "flora",
        "fauna",
        "foliage",
        "soundscape",
        "sculpture",
        "pavilion",
        "footbridge",
        "roadster",
        "broadway",
        "broadwater",
        "roadhouse",
        "tank",
        "pump",
        "windpump",
        "station",
        "skid",
        "pontoon",
        "pier",
        "exhibit",
        "podium",
        "tower",
        "heliospheric",
        "light-field",
        "navigator",
    }
)
_NON_ASSET_REPO_DIRS = frozenset(
    {
        "__pycache__",
        "_albedo-src",
        "devdocs",
        "game-demo",
        "webizen-os-shell",
        "groundcover-pipeline",
        "website",
    }
)
_TODO_ROW_RE = re.compile(
    r"^\|\s*\[[ xX]\]\s*(?:[^|]*)\|\s*`([^`]+)`\s*\(`([^`]+)`\)\s*\|\s*\[([^\]]+)\]\(([^)]+)\)\s*\|([^|]+)\|([^|]+)\|([^|]+)\|([^|]+)\|\s*$"
)

# --- Castagnoli CRC-32C (reflected polynomial 0x82F63B78; hardware fast-path when available) ---
try:
    import crc32c as _fast_crc32c  # type: ignore[import-not-found]
except ImportError:
    _fast_crc32c = None

_CRC32C_TABLE: list[int] = []
for _idx in range(256):
    _crc = _idx
    for _ in range(8):
        _crc = (_crc >> 1) ^ 0x82F63B78 if (_crc & 1) else (_crc >> 1)
    _CRC32C_TABLE.append(_crc)


def crc32c_update(crc: int, chunk: bytes | memoryview) -> int:
    if _fast_crc32c is not None:
        return _fast_crc32c.crc32c(chunk, crc ^ 0xFFFFFFFF) ^ 0xFFFFFFFF
    table = _CRC32C_TABLE
    for b in chunk:
        crc = table[(crc ^ b) & 0xFF] ^ (crc >> 8)
    return crc


def crc32c(data: bytes | memoryview) -> int:
    if _fast_crc32c is not None:
        return int(_fast_crc32c.crc32c(data))
    return crc32c_update(0xFFFFFFFF, data) ^ 0xFFFFFFFF


def compute_zeroed_field_crc32c(data: bytes, zero_offset: int) -> int:
    view = memoryview(data)
    c = crc32c_update(0xFFFFFFFF, view[:zero_offset])
    c = crc32c_update(c, b"\x00\x00\x00\x00")
    c = crc32c_update(c, view[zero_offset + 4 :])
    return c ^ 0xFFFFFFFF


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        while True:
            chunk = fh.read(1024 * 1024)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()


def is_valid_non_zero_sha256(val: Any) -> bool:
    return isinstance(val, str) and bool(_SHA256_HEX_RE.fullmatch(val)) and val != ("0" * 64)


def infer_is_static_geomorphic(hint: str) -> bool:
    lower = hint.lower().replace("_", "-")
    tokens = set(re.findall(r"[a-z0-9]+", lower))
    if (tokens & _NON_STATIC_GEOMORPHIC_TOKENS) or "light-field" in lower:
        return False
    if any(phrase in lower for phrase in _STATIC_GEOMORPHIC_PHRASES):
        return True
    return bool(tokens & _STATIC_GEOMORPHIC_TOKENS)


# --- Minimal RFC 8949 CBOR decoder for QBDL TOC & entry meta ---
def decode_cbor(buf: bytes, pos: int = 0) -> tuple[Any, int]:
    if pos >= len(buf):
        raise ValueError("unexpected end of CBOR buffer")
    first = buf[pos]
    pos += 1
    major = first >> 5
    info = first & 0x1F
    if info < 24:
        val = info
    elif info == 24:
        if pos + 1 > len(buf):
            raise ValueError("truncated CBOR u8")
        val = buf[pos]
        pos += 1
    elif info == 25:
        if pos + 2 > len(buf):
            raise ValueError("truncated CBOR u16")
        val = struct.unpack_from(">H", buf, pos)[0]
        pos += 2
    elif info == 26:
        if pos + 4 > len(buf):
            raise ValueError("truncated CBOR u32")
        val = struct.unpack_from(">I", buf, pos)[0]
        pos += 4
    elif info == 27:
        if pos + 8 > len(buf):
            raise ValueError("truncated CBOR u64")
        val = struct.unpack_from(">Q", buf, pos)[0]
        pos += 8
    elif info == 31 and major in (4, 5):
        if major == 4:
            items = []
            while buf[pos] != 0xFF:
                item, pos = decode_cbor(buf, pos)
                items.append(item)
            return items, pos + 1
        mapping: dict[Any, Any] = {}
        while buf[pos] != 0xFF:
            k, pos = decode_cbor(buf, pos)
            v, pos = decode_cbor(buf, pos)
            mapping[k] = v
        return mapping, pos + 1
    else:
        if major == 7:
            if info == 20:
                return False, pos
            if info == 21:
                return True, pos
            if info == 22:
                return None, pos
            if info == 26:
                return struct.unpack_from(">f", buf, pos)[0], pos + 4
            if info == 27:
                return struct.unpack_from(">d", buf, pos)[0], pos + 8
        raise ValueError(f"unsupported CBOR major={major} info={info}")

    if major == 0:
        return val, pos
    if major == 1:
        return -1 - val, pos
    if major == 2:
        if pos + val > len(buf):
            raise ValueError("truncated CBOR byte string")
        return bytes(buf[pos : pos + val]), pos + val
    if major == 3:
        if pos + val > len(buf):
            raise ValueError("truncated CBOR text string")
        return buf[pos : pos + val].decode("utf-8"), pos + val
    if major == 4:
        arr = []
        for _ in range(val):
            item, pos = decode_cbor(buf, pos)
            arr.append(item)
        return arr, pos
    if major == 5:
        mp: dict[Any, Any] = {}
        for _ in range(val):
            k, pos = decode_cbor(buf, pos)
            v, pos = decode_cbor(buf, pos)
            mp[k] = v
        return mp, pos
    if major == 6:
        tagged, pos = decode_cbor(buf, pos)
        return tagged, pos
    if major == 7:
        if val == 20:
            return False, pos
        if val == 21:
            return True, pos
        if val == 22:
            return None, pos
    raise ValueError(f"unsupported CBOR major={major}")


def validate_ktx2_bytes(data: bytes) -> tuple[bool, list[str], dict[str, Any]]:
    errors: list[str] = []
    if len(data) < 80:
        return False, ["ktx2_too_short"], {}
    if data[:12] != KTX2_MAGIC:
        return False, ["invalid_ktx2_magic"], {}
    vk_fmt, type_sz, width, height, depth, layers, faces, levels, supercomp = struct.unpack_from(
        "<9I", data, 12
    )
    if width == 0:
        errors.append("ktx2_zero_width")
    if height == 0:
        errors.append("ktx2_zero_height")
    mip_count = max(levels, 1)
    if mip_count > 32:
        errors.append(f"ktx2_excessive_mip_levels:{mip_count}")
        return False, errors, {}
    level_idx_end = 80 + mip_count * 24
    if level_idx_end > len(data):
        errors.append("ktx2_truncated_level_index")
        return False, errors, {}
    for lvl in range(mip_count):
        boff, blen, ulen = struct.unpack_from("<3Q", data, 80 + lvl * 24)
        if boff + blen > len(data) or blen == 0:
            errors.append(f"ktx2_level_{lvl}_out_of_bounds")
            break
    info = {
        "vk_format": vk_fmt,
        "width": width,
        "height": height,
        "mip_count": mip_count,
        "supercompression": supercomp,
    }
    return len(errors) == 0, errors, info


def _validate_mat5_record(rec: bytes, idx: int) -> list[str]:
    """Validate MAT5 base tail + 112-byte optical extension matching `material_mat5.rs`."""
    errs: list[str] = []
    if len(rec) != 576:
        return [f"invalid_mat5_record:idx={idx}:len={len(rec)}"]
    mat_id = struct.unpack_from("<Q", rec, 0)[0]
    if mat_id == 0:
        errs.append(f"invalid_mat5_record:idx={idx}:id=0")
    if rec[448] > 1 or any(b != 0 for b in rec[449:464]):
        errs.append(f"invalid_mat5_record:idx={idx}:mat4_tail_reserved")
    ext = rec[464:576]
    flags = struct.unpack_from("<I", ext, 12)[0]
    res0 = struct.unpack_from("<I", ext, 92)[0]
    res1 = struct.unpack_from("<I", ext, 108)[0]
    if (flags & ~0x7) != 0 or (flags & 6) == 6 or res0 != 0 or res1 != 0:
        errs.append(f"invalid_mat5_record:idx={idx}:flags={flags:#x}:r0={res0}:r1={res1}")
    bounds = (
        (0, 0.0, 1.0, "clearcoat_weight"),
        (4, 0.0, 1.0, "clearcoat_roughness"),
        (8, 1.0, 3.0, "clearcoat_ior"),
        (16, 0.0, 10.0, "subsurface_radius_r"),
        (20, 0.0, 10.0, "subsurface_radius_g"),
        (24, 0.0, 10.0, "subsurface_radius_b"),
        (28, 0.0, 1.0, "subsurface_weight"),
        (32, 0.0, 1.0, "sheen_r"),
        (36, 0.0, 1.0, "sheen_g"),
        (40, 0.0, 1.0, "sheen_b"),
        (44, 0.0, 1.0, "sheen_roughness"),
        (48, -1.0, 1.0, "anisotropy_strength"),
        (52, -1000.0, 1000.0, "anisotropy_rotation"),
        (56, -0.9, 0.9, "subsurface_anisotropy"),
        (60, 0.0, 3000.0, "thin_film_nm"),
        (64, 0.0, 1.0, "transmission_weight"),
        (68, 1.0, 3.0, "ior"),
        (72, 0.0, 1_000_000.0, "attenuation_distance"),
        (76, 0.0, 0.15, "height_scale"),
        (80, 0.0, 1.0, "attenuation_r"),
        (84, 0.0, 1.0, "attenuation_g"),
        (88, 0.0, 1.0, "attenuation_b"),
        (96, 0.0, 1000.0, "detail_scale_m"),
        (100, 0.0, 4.0, "detail_normal_strength"),
        (104, 0.0, 1.0, "detail_roughness_strength"),
    )
    for off, lo, hi, fname in bounds:
        val = struct.unpack_from("<f", ext, off)[0]
        if not math.isfinite(val) or val < lo or val > hi:
            errs.append(f"invalid_mat5_record:idx={idx}:{fname}={val!r}")
    return errs


def _extract_material_texture_digests(sec: bytes) -> tuple[bool, list[str], set[bytes]]:
    """Parse MAT1..MAT5 section and return (valid_header, errors, non_zero_32b_texture_digests)."""
    errors: list[str] = []
    digests: set[bytes] = set()
    if len(sec) < 24:
        return False, ["material_section_too_short"], digests
    magic = sec[:4]
    if magic not in (b"MAT1", b"MAT2", b"MAT3", b"MAT4", b"MAT5"):
        return False, [f"unknown_material_magic:{magic!r}"], digests
    ver, pad0, mat_count, range_count, rec_size, range_size = struct.unpack_from("<HH4I", sec, 4)
    if mat_count == 0 or range_count == 0 or rec_size < 256 or range_size != 24:
        return False, ["invalid_material_section_counts"], digests
    if magic == b"MAT5" and (ver != 5 or pad0 != 0 or rec_size != 576):
        return False, [f"invalid_mat5_header:ver={ver},pad0={pad0},rec_size={rec_size}"], digests
    needed = 24 + mat_count * rec_size + range_count * range_size
    if needed > len(sec):
        return False, ["material_section_truncated"], digests
    is_mat5 = magic == b"MAT5"
    for idx in range(mat_count):
        rec_off = 24 + idx * rec_size
        if is_mat5:
            errors.extend(_validate_mat5_record(sec[rec_off : rec_off + rec_size], idx))
        for slot in range(6):
            d = bytes(sec[rec_off + 64 + slot * 32 : rec_off + 64 + (slot + 1) * 32])
            if any(b != 0 for b in d):
                digests.add(d)
    return len(errors) == 0, errors, digests


def _verify_txvr_records_slice(payload: bytes) -> int:
    if len(payload) == 0 or len(payload) % TXVR_RECORD_BYTES != 0:
        return 0
    valid_count = 0
    for off in range(0, len(payload), TXVR_RECORD_BYTES):
        uv_tpm = struct.unpack_from("<f", payload, off + 8)[0]
        if math.isfinite(uv_tpm) and uv_tpm > 0.0:
            valid_count += 1
        else:
            return 0
    return valid_count


def _inspect_field_sidecar_txvr(sidecar: bytes) -> int:
    if len(sidecar) < 32:
        return 0
    foot = sidecar[-16:]
    if foot[:4] != b"TXVE":
        return 0
    kind, ver, start_off, count = struct.unpack_from("<HHII", foot, 4)
    if kind != FIELD_KIND_TXVR or ver != 1 or count == 0:
        return 0
    payload_bytes = count * TXVR_RECORD_BYTES
    if start_off + 16 + payload_bytes + 16 != len(sidecar):
        return 0
    hdr = sidecar[start_off : start_off + 16]
    if hdr[:4] != b"TXVR":
        return 0
    h_kind, h_ver, h_count, stored_crc = struct.unpack_from("<HHII", hdr, 4)
    if h_kind != FIELD_KIND_TXVR or h_ver != 1 or h_count != count:
        return 0
    payload = sidecar[start_off + 16 : start_off + 16 + payload_bytes]
    if crc32c(payload) != stored_crc:
        return 0
    return _verify_txvr_records_slice(payload)


def _verify_inner_holo_payload(payload: bytes) -> tuple[bool, list[str]]:
    """Validate 64-byte `HolographicPhaseHeader` (`HOLO` v1) magic, bounds, `header_crc32c`, and `payload_crc32c`."""
    if len(payload) < 64:
        return False, ["HOLO_payload_too_short"]
    if payload[:4] != b"HOLO":
        return False, ["invalid_HOLO_magic"]
    ver, _flags, seg_cnt, wf_cnt, _max_harm, max_steps, _lut_idx, _lens_kind = struct.unpack_from(
        "<4H4B", payload, 4
    )
    errs: list[str] = []
    if ver != 1:
        errs.append(f"unsupported_HOLO_version:{ver}")
    if seg_cnt > 4096 or wf_cnt > 1024:
        errs.append("HOLO_segment_or_wavefield_limit_exceeded")
        return False, errs
    if max_steps == 0 or max_steps > 32:
        errs.append(f"invalid_HOLO_raymarch_steps:{max_steps}")
    aabb_min = struct.unpack_from("<3f", payload, 16)
    aabb_max = struct.unpack_from("<3f", payload, 28)
    for axis in range(3):
        if not math.isfinite(aabb_min[axis]) or not math.isfinite(aabb_max[axis]) or aabb_min[axis] > aabb_max[axis]:
            errs.append("invalid_HOLO_aabb_bounds")
            break
    expected_len = 64 + (seg_cnt + wf_cnt) * 64
    if len(payload) != expected_len:
        errs.append(f"invalid_HOLO_payload_length:expected={expected_len},got={len(payload)}")
        return False, errs
    stored_payload_crc, stored_header_crc = struct.unpack_from("<2I", payload, 56)
    if crc32c(payload[:60]) != stored_header_crc:
        errs.append("invalid_HOLO_header_crc32c")
    if crc32c(payload[64:expected_len]) != stored_payload_crc:
        errs.append("invalid_HOLO_payload_crc32c")
    return len(errs) == 0, errs


def inspect_10d_bytes(
    data: bytes,
    *,
    label: str = "<memory.10d>",
    is_static_geomorphic: bool | None = None,
    is_static_rigid: bool | None = None,
    require_txvr_when_textured: bool = True,
) -> dict[str, Any]:
    """Full structural `.10d` validator: CRC-32C, section table, `HOLO 0x0306`, `TXVR 0x0412`, no spurious static `SKL2`/`SKL1`."""
    static_geo = infer_is_static_geomorphic(label) if is_static_geomorphic is None else is_static_geomorphic
    static_rigid = _ccc.infer_is_static_rigid_asset(label) if is_static_rigid is None else is_static_rigid
    violations: list[str] = []
    if len(data) < HEADER_10D_SIZE:
        return {"label": label, "valid": False, "violations": ["10d_too_short"]}
    if data[:4] != MAGIC_10D:
        return {"label": label, "valid": False, "violations": ["invalid_10d_magic"]}

    ver, flags = struct.unpack_from("<HH", data, 4)
    if ver not in (1, 2):
        violations.append(f"unsupported_10d_version:{ver}")
    if data[18:20] != b"\x00\x00":
        violations.append("nonzero_10d_header_pad0")
    if data[20:52] == (b"\x00" * 32):
        violations.append("zeroed_metric_descriptor")

    stored_crc, st_off, st_cnt = struct.unpack_from("<III", data, HEADER_10D_CRC_OFFSET)
    actual_crc = compute_zeroed_field_crc32c(data, HEADER_10D_CRC_OFFSET)
    if actual_crc != stored_crc:
        violations.append(f"invalid_10d_crc32c:expected={stored_crc:#010x},got={actual_crc:#010x}")
        return {"label": label, "valid": False, "violations": violations}

    if st_cnt == 0 or st_cnt > MAX_10D_SECTIONS or st_off < HEADER_10D_SIZE:
        violations.append(f"invalid_10d_section_table_pointer:off={st_off},cnt={st_cnt}")
        return {"label": label, "valid": False, "violations": violations}
    st_end = st_off + st_cnt * SECTION_DESC_SIZE
    if st_end > len(data):
        violations.append("10d_section_table_out_of_bounds")
        return {"label": label, "valid": False, "violations": violations}

    sections_by_type: dict[int, bytes] = {}
    ranges: list[tuple[int, int, str]] = [(st_off, st_end, "section_table")]
    prev_sec_type = -1
    non_render_bytes = 0
    has_skeletal_section = False
    has_skl2_magic = False
    skeletal_header: dict[str, Any] | None = None

    for idx in range(st_cnt):
        d_off = st_off + idx * SECTION_DESC_SIZE
        sec_type, align_tier, res16, boff, blen, stride, ecnt, sec_crc = struct.unpack_from(
            "<BBHIIIII", data, d_off
        )
        if res16 != 0:
            violations.append(f"nonzero_section_reserved16:idx={idx}")
        if sec_type == 0 or sec_type <= prev_sec_type:
            violations.append(f"non_canonical_section_type_order:idx={idx},type={sec_type}")
        prev_sec_type = sec_type
        if align_tier not in (0, 1, 2, 3):
            violations.append(f"invalid_alignment_tier:idx={idx},tier={align_tier}")
            continue
        align_bytes = (1, 4, 16, 64)[align_tier]
        if boff < HEADER_10D_SIZE or (boff % align_bytes) != 0 or (boff + blen) > len(data):
            violations.append(f"invalid_section_bounds_or_alignment:type={sec_type}")
            continue
        if stride != 0 and stride * ecnt != blen:
            violations.append(f"section_stride_mismatch:type={sec_type}")
        sec_slice = data[boff : boff + blen]
        if crc32c(sec_slice) != sec_crc:
            violations.append(f"invalid_10d_section_crc32c:type={sec_type}")
            continue
        ranges.append((boff, boff + blen, f"sec_{sec_type}"))
        sections_by_type[sec_type] = sec_slice
        if sec_type in (SEC_TOPOLOGY, SEC_SPATIAL_INDEX, SEC_PROVENANCE, SEC_ENTITY_ONTOLOGY):
            non_render_bytes += blen
        if sec_type == SEC_PROVENANCE:
            if len(sec_slice) < 80 or sec_slice[:4] != b"PRV1":
                violations.append("invalid_prv1_magic_or_len")
            else:
                _pm, pver, pflags, p_sd, p_res, _p_ts, _p_vh, p_sl, p_ml, p_ll, p_vl, p_met, p_rpad = (
                    struct.unpack_from("<IHHIIQ32sIIIIII", sec_slice, 0)
                )
                if pver != 2 or p_res != 0 or p_rpad != 0 or p_ll == 0:
                    violations.append(f"invalid_prv1_v2_header:ver={pver},res={p_res},rpad={p_rpad},ll={p_ll}")
                elif (80 + p_sl + p_ml + p_ll + p_vl + p_met) != len(sec_slice):
                    violations.append("invalid_prv1_v2_bounds")
                elif crc32c(sec_slice[80 : 80 + p_sl]) != p_sd:
                    violations.append("invalid_prv1_source_digest")
        if sec_type == SEC_SKELETAL or sec_slice[:4] in (b"SKL2", b"SKL1"):
            has_skeletal_section = True
            if sec_slice[:4] == b"SKL2":
                has_skl2_magic = True
            skeletal_header = _ccc.inspect_skeletal_section_header(sec_slice, crc32c)

    if (flags & 1) != 0 and SEC_PROVENANCE not in sections_by_type:
        violations.append("missing_prv1_for_refuse_default")

    ranges_sorted = sorted(ranges, key=lambda r: (r[0], r[1]))
    for a, b in zip(ranges_sorted, ranges_sorted[1:]):
        if a[1] > b[0]:
            violations.append(f"overlapping_10d_ranges:{a[2]}_vs_{b[2]}")
            break

    # MID2 + HOLO 0x0306 + AREF/IOVR/INST/TXVR field scan
    has_holo = False
    has_aref = False
    has_iovr = False
    has_inst = False
    txvr_record_count = 0
    mid2_bytes = sections_by_type.get(SEC_MID2)
    if mid2_bytes is None:
        violations.append("missing_MID2_section")
        violations.append("missing_HOLO_0x0306")
    else:
        if len(mid2_bytes) < 112 or mid2_bytes[:4] != b"MID2":
            violations.append("invalid_MID2_magic_or_len")
            violations.append("missing_HOLO_0x0306")
        else:
            m_ver, m_hsz, m_decl_len, m_fcnt = struct.unpack_from("<HHIH", mid2_bytes, 4)
            if m_ver != 2 or m_hsz != 112 or m_decl_len != len(mid2_bytes) or (112 + m_fcnt * 48) != len(mid2_bytes):
                violations.append("invalid_MID2_header_bounds")
                violations.append("missing_HOLO_0x0306")
            else:
                for f_idx in range(m_fcnt):
                    f_off = 112 + f_idx * 48
                    f_id, f_kind, f_flags, f_unit, p_sec, p_res0, p_off, p_len, p_res1 = struct.unpack_from(
                        "<QHHQIIQQI", mid2_bytes, f_off
                    )
                    if p_sec != 0:
                        target_sec = sections_by_type.get(p_sec)
                        if target_sec is None or (p_off + p_len) > len(target_sec):
                            violations.append(f"MID2_field_out_of_bounds:kind={f_kind:#06x}")
                            continue
                    if f_kind == FIELD_KIND_HOLO:
                        if p_sec == 0 or p_len == 0:
                            violations.append("empty_HOLO_0x0306_payload")
                        else:
                            holo_slice = sections_by_type[p_sec][p_off : p_off + p_len]
                            holo_ok, holo_errs = _verify_inner_holo_payload(holo_slice)
                            if holo_ok:
                                has_holo = True
                            else:
                                violations.extend(holo_errs)
                    elif f_kind == FIELD_KIND_AREF:
                        has_aref = True
                    elif f_kind == FIELD_KIND_IOVR:
                        has_iovr = True
                    elif f_kind == FIELD_KIND_INST:
                        has_inst = True
                    elif f_kind == FIELD_KIND_TXVR and p_sec != 0:
                        target_sec = sections_by_type[p_sec]
                        txvr_record_count += _verify_txvr_records_slice(
                            target_sec[p_off : p_off + p_len]
                        )
                if not has_holo:
                    violations.append("missing_HOLO_0x0306")

    if txvr_record_count == 0 and SEC_FIELD_SIDECAR in sections_by_type:
        txvr_record_count = _inspect_field_sidecar_txvr(sections_by_type[SEC_FIELD_SIDECAR])

    referenced_tex_digests: set[bytes] = set()
    mat_is_mat5 = False
    if SEC_MATERIALS in sections_by_type:
        mat_sec = sections_by_type[SEC_MATERIALS]
        mat_is_mat5 = mat_sec[:4] == b"MAT5"
        mat_ok, mat_errs, referenced_tex_digests = _extract_material_texture_digests(mat_sec)
        if not mat_ok:
            violations.extend(mat_errs)

    is_textured = len(referenced_tex_digests) > 0
    if is_textured and require_txvr_when_textured and txvr_record_count == 0:
        violations.append("missing_or_invalid_TXVR_0x0412")

    if static_geo and has_skeletal_section:
        violations.append("spurious_static_terrain_or_river_SKL2")
    elif static_rigid and has_skeletal_section:
        violations.append("spurious_static_rigid_or_celestial_SKL")

    non_render_ratio = round(non_render_bytes / max(len(data), 1), 6)
    return {
        "label": label,
        "valid": len(violations) == 0,
        "bytes": len(data),
        "version": ver,
        "section_types": sorted(sections_by_type.keys()),
        "has_holo_0x0306": has_holo,
        "is_textured": is_textured,
        "referenced_texture_count": len(referenced_tex_digests),
        "referenced_texture_sha256": sorted(d.hex() for d in referenced_tex_digests),
        "txvr_0x0412_records": txvr_record_count,
        "mat_is_mat5": mat_is_mat5,
        "is_static_geomorphic": static_geo,
        "is_static_rigid": static_rigid,
        "has_skeletal_section": has_skeletal_section,
        "has_skl2_magic": has_skl2_magic,
        "skeletal_header": skeletal_header,
        "has_aref": has_aref,
        "has_iovr": has_iovr,
        "has_inst": has_inst,
        "has_impo": SEC_IMPOSTOR in sections_by_type,
        "has_cluster_dag": SEC_CLUSTER_DAG in sections_by_type,
        "non_render_ratio": non_render_ratio,
        "violations": violations,
    }


def _is_cookable_raster_entry(key: str, kind: str, sha_hex: str, ref_tex_shas: set[str]) -> bool:
    lk = key.lower()
    lkind = kind.lower()
    is_raster = lk.endswith((".png", ".jpg", ".jpeg")) or lkind in (
        "png",
        "jpg",
        "jpeg",
        "image/png",
        "image/jpeg",
    )
    if not is_raster:
        return False
    if sha_hex in ref_tex_shas:
        return True
    if lk.startswith("textures/"):
        return True
    if any(tok in lk for tok in ("turnaround", "spectral-slice", "preview", "relief", "thumbnail")):
        return False
    return any(tok in lk for tok in ("albedo", "normal", "orm", "rough", "foliage", "bark", "colour", "color"))


def inspect_hmc_bytes(
    data: bytes,
    *,
    label: str = "<memory.hmc>",
    is_static_geomorphic: bool | None = None,
    is_static_rigid: bool | None = None,
    require_ktx2: bool = False,
    check_hero_resolution: bool = False,
    repo_org: str = "",
    repo_slug: str = "",
) -> dict[str, Any]:
    """Validate `.hmc` bundle (both 4 KB-aligned `QBDL` v1 and Deflate/Store ZIP `.hmc`)."""
    static_geo = infer_is_static_geomorphic(label) if is_static_geomorphic is None else is_static_geomorphic
    static_rigid = _ccc.infer_is_static_rigid_asset(label) if is_static_rigid is None else is_static_rigid
    violations: list[str] = []

    if len(data) >= 4 and data[:4] == b"PK\x03\x04":
        return _inspect_zip_hmc(
            data,
            label=label,
            static_geo=static_geo,
            static_rigid=static_rigid,
            require_ktx2=require_ktx2,
            check_hero_resolution=check_hero_resolution,
            repo_org=repo_org,
            repo_slug=repo_slug,
        )
    if len(data) < BUNDLE_HEADER_SIZE or data[:4] != BUNDLE_MAGIC:
        return {"label": label, "format": "unknown", "valid": False, "violations": ["unrecognized_hmc_magic"]}

    ver, flags, entry_cnt, idx_off, idx_len, total_len, stored_crc = struct.unpack_from(
        "<HHIQQQI", data, 4
    )
    if ver != 1:
        violations.append(f"unsupported_qbdl_version:{ver}")
    if data[40:64] != (b"\x00" * 24):
        violations.append("nonzero_qbdl_header_reserved")
    if total_len != len(data):
        violations.append(f"qbdl_total_length_mismatch:hdr={total_len},actual={len(data)}")
        return {"label": label, "format": "qbdl-v1", "valid": False, "violations": violations}

    actual_crc = compute_zeroed_field_crc32c(data, BUNDLE_CRC_OFFSET)
    if actual_crc != stored_crc:
        violations.append(f"invalid_qbdl_crc32c:expected={stored_crc:#010x},got={actual_crc:#010x}")
        return {"label": label, "format": "qbdl-v1", "valid": False, "violations": violations}

    page_aligned_4096 = (flags & BUNDLE_FLAG_PAGE_ALIGN_4096) != 0
    if not page_aligned_4096:
        violations.append("missing_BUNDLE_FLAG_PAGE_ALIGN_4096")
    if idx_off < BUNDLE_HEADER_SIZE or (idx_off + idx_len) > len(data):
        violations.append("invalid_qbdl_index_pointer")
        return {"label": label, "format": "qbdl-v1", "valid": False, "violations": violations}
    if page_aligned_4096 and (idx_off % 4096) != 0:
        violations.append("unaligned_qbdl_index_offset_4096")

    try:
        entries, consumed = decode_cbor(data[idx_off : idx_off + idx_len], 0)
    except Exception as exc:
        return {
            "label": label,
            "format": "qbdl-v1",
            "valid": False,
            "violations": [f"invalid_qbdl_cbor_index:{exc}"],
        }
    if not isinstance(entries, list) or len(entries) != entry_cnt or consumed != idx_len:
        violations.append("qbdl_entry_count_or_cbor_trailing_mismatch")

    seen_keys: set[str] = set()
    embedded_10d_reports: list[dict[str, Any]] = []
    ref_tex_shas: set[str] = set()
    logical_ktx2_shas: set[str] = set()
    ktx2_count = 0
    entry_records: list[tuple[str, str, bytes, Any]] = []

    for idx, entry in enumerate(entries if isinstance(entries, list) else []):
        if not isinstance(entry, dict):
            violations.append(f"qbdl_entry_{idx}_not_map")
            continue
        key = entry.get("key", "")
        kind = entry.get("kind", "")
        off = entry.get("offset", -1)
        length = entry.get("length", -1)
        raw_sha = entry.get("sha256")
        if not isinstance(key, str) or not key or key in seen_keys:
            violations.append(f"invalid_or_duplicate_qbdl_key:{key!r}")
            continue
        seen_keys.add(key)
        if not isinstance(off, int) or not isinstance(length, int) or off < BUNDLE_HEADER_SIZE or (off + length) > idx_off:
            violations.append(f"qbdl_entry_out_of_bounds:{key}")
            continue
        if page_aligned_4096 and (off % 4096) != 0:
            violations.append(f"qbdl_entry_unaligned_4096:{key}")
        expected_sha = bytes(raw_sha).hex() if isinstance(raw_sha, (bytes, list)) else ""
        payload = data[off : off + length]
        if sha256_bytes(payload) != expected_sha:
            violations.append(f"qbdl_entry_sha256_mismatch:{key}")
            continue
        entry_records.append((key, str(kind), payload, entry.get("meta")))

    if ONTOLOGICAL_INDEX_KEY not in seen_keys:
        violations.append("missing_manifest_ontological_index")

    for key, kind, payload, meta in entry_records:
        lk = key.lower()
        if lk.endswith(".10d") or kind == "10d":
            rep = inspect_10d_bytes(
                payload,
                label=f"{label}::{key}",
                is_static_geomorphic=static_geo,
                is_static_rigid=static_rigid,
            )
            embedded_10d_reports.append(rep)
            ref_tex_shas.update(rep.get("referenced_texture_sha256", []))
            for v in rep["violations"]:
                violations.append(f"embedded_10d({key}):{v}")
        elif lk.endswith(".vibe") and repo_org and repo_slug:
            try:
                v_text = payload.decode("utf-8")
                violations.extend(
                    _ccc.validate_vibe_authenticity(v_text, org=repo_org, slug=repo_slug, rel_label=key)
                )
            except UnicodeDecodeError:
                violations.append(f"embedded_vibe_invalid_utf8:{key}")
        elif lk.endswith(".ktx2") or kind == "image/ktx2":
            ktx2_count += 1
            if not (key.startswith("textures/ktx2/") or key.startswith("textures/svt/")):
                violations.append(f"non_canonical_ktx2_key:{key}")
            k_ok, k_errs, k_info = validate_ktx2_bytes(payload)
            if not k_ok:
                violations.extend(f"ktx2({key}):{e}" for e in k_errs)
            elif require_ktx2 or check_hero_resolution:
                violations.extend(
                    _ccc.check_ktx2_quality(
                        k_info,
                        key=key,
                        require_compressed=require_ktx2,
                        is_hero=check_hero_resolution and _ccc.is_hero_texture_key(key),
                    )
                )
            parts = key.split("/")
            if len(parts) >= 3 and _SHA256_HEX_RE.fullmatch(parts[2]):
                logical_ktx2_shas.add(parts[2])
            if meta is not None:
                mb = bytes(meta) if isinstance(meta, list) else meta
                if isinstance(mb, bytes):
                    try:
                        m_dec, _ = decode_cbor(mb, 0)
                        if isinstance(m_dec, dict) and isinstance(m_dec.get("logical_texture_id"), str):
                            logical_ktx2_shas.add(m_dec["logical_texture_id"])
                    except Exception:
                        pass

    uncooked_pngs: list[str] = []
    for key, kind, payload, _ in entry_records:
        p_sha = sha256_bytes(payload)
        if _is_cookable_raster_entry(key, kind, p_sha, ref_tex_shas):
            cooked_key = f"textures/ktx2/{p_sha}/rgba8.ktx2"
            if cooked_key not in seen_keys and p_sha not in logical_ktx2_shas:
                uncooked_pngs.append(key)

    if require_ktx2:
        if uncooked_pngs:
            violations.append(f"uncooked_raster_missing_ktx2:{','.join(uncooked_pngs)}")
        missing_ref_ktx2 = sorted(s for s in ref_tex_shas if s not in logical_ktx2_shas)
        if missing_ref_ktx2:
            violations.append(f"missing_referenced_ktx2_pyramids:{len(missing_ref_ktx2)}")

    return {
        "label": label,
        "format": "qbdl-v1",
        "valid": len(violations) == 0,
        "bytes": len(data),
        "page_aligned_4096": page_aligned_4096,
        "entry_count": len(entry_records),
        "ktx2_count": ktx2_count,
        "uncooked_raster_entries": uncooked_pngs,
        "embedded_10d_count": len(embedded_10d_reports),
        "ktx2_ready": len(uncooked_pngs) == 0 and (len(ref_tex_shas) == 0 or ref_tex_shas <= logical_ktx2_shas),
        "violations": violations,
    }


def _verify_raw_zip_local_crcs(data: bytes, cd_crc_by_offset: dict[int, tuple[str, int]]) -> list[str]:
    errors: list[str] = []
    for off, (fname, cd_crc) in cd_crc_by_offset.items():
        if off + 30 > len(data) or data[off : off + 4] != b"PK\x03\x04":
            errors.append(f"zip_bad_local_header:{fname}")
            continue
        gp_flag = struct.unpack_from("<H", data, off + 6)[0]
        local_crc = struct.unpack_from("<I", data, off + 14)[0]
        if (gp_flag & 0x0008) == 0 and local_crc != cd_crc:
            errors.append(f"zip_crc32_header_mismatch:{fname}")
    return errors


def _inspect_zip_hmc(
    data: bytes,
    *,
    label: str,
    static_geo: bool,
    static_rigid: bool = False,
    require_ktx2: bool,
    check_hero_resolution: bool = False,
    repo_org: str = "",
    repo_slug: str = "",
) -> dict[str, Any]:
    violations: list[str] = []
    try:
        zf = zipfile.ZipFile(io.BytesIO(data), "r")
    except Exception as exc:
        return {"label": label, "format": "zip-hmc", "valid": False, "violations": [f"invalid_zip_hmc:{exc}"]}

    with zf:
        infos = zf.infolist()
        if not infos:
            return {"label": label, "format": "zip-hmc", "valid": False, "violations": ["empty_zip_hmc"]}
        cd_map = {zi.header_offset: (zi.filename, zi.CRC) for zi in infos}
        violations.extend(_verify_raw_zip_local_crcs(data, cd_map))

        members: list[tuple[str, bytes]] = []
        seen_names: set[str] = set()
        for zi in infos:
            name = zi.filename
            if name.startswith(("/", "\\")) or ".." in Path(name).parts or "\\" in name:
                violations.append(f"zip_path_traversal:{name}")
                continue
            if zi.is_dir():
                continue
            if name in seen_names:
                violations.append(f"duplicate_zip_member:{name}")
                continue
            seen_names.add(name)
            try:
                raw_member = zf.read(zi)
            except Exception as exc:
                violations.append(f"zip_crc32_mismatch:{name}:{exc}")
                continue
            actual_crc = zlib.crc32(raw_member) & 0xFFFFFFFF
            if actual_crc != zi.CRC:
                violations.append(f"zip_crc32_mismatch:{name}:expected={zi.CRC:#010x},got={actual_crc:#010x}")
                continue
            members.append((name, raw_member))

    ref_tex_shas: set[str] = set()
    ktx2_shas: set[str] = set()
    ktx2_count = 0
    embedded_10d_count = 0
    for name, payload in members:
        ln = name.lower()
        if ln.endswith(".10d"):
            embedded_10d_count += 1
            rep = inspect_10d_bytes(
                payload,
                label=f"{label}::{name}",
                is_static_geomorphic=static_geo,
                is_static_rigid=static_rigid,
            )
            ref_tex_shas.update(rep.get("referenced_texture_sha256", []))
            for v in rep["violations"]:
                violations.append(f"embedded_10d({name}):{v}")
        elif ln.endswith(".vibe") and repo_org and repo_slug:
            try:
                v_text = payload.decode("utf-8")
                violations.extend(
                    _ccc.validate_vibe_authenticity(v_text, org=repo_org, slug=repo_slug, rel_label=name)
                )
            except UnicodeDecodeError:
                violations.append(f"embedded_vibe_invalid_utf8:{name}")
        elif ln.endswith(".ktx2"):
            ktx2_count += 1
            k_ok, k_errs, k_info = validate_ktx2_bytes(payload)
            if not k_ok:
                violations.extend(f"ktx2({name}):{e}" for e in k_errs)
            elif require_ktx2 or check_hero_resolution:
                violations.extend(
                    _ccc.check_ktx2_quality(
                        k_info,
                        key=name,
                        require_compressed=require_ktx2,
                        is_hero=check_hero_resolution and _ccc.is_hero_texture_key(name),
                    )
                )
            parts = name.split("/")
            for part in parts:
                if _SHA256_HEX_RE.fullmatch(part):
                    ktx2_shas.add(part)

    uncooked_pngs: list[str] = []
    for name, payload in members:
        p_sha = sha256_bytes(payload)
        if _is_cookable_raster_entry(name, "", p_sha, ref_tex_shas):
            if f"textures/ktx2/{p_sha}/rgba8.ktx2" not in seen_names and p_sha not in ktx2_shas:
                uncooked_pngs.append(name)

    if require_ktx2:
        if uncooked_pngs:
            violations.append(f"uncooked_raster_missing_ktx2:{','.join(uncooked_pngs)}")
        if ktx2_count == 0 and len(ref_tex_shas) > 0:
            violations.append("missing_referenced_ktx2_pyramids")

    return {
        "label": label,
        "format": "zip-hmc",
        "valid": len(violations) == 0,
        "bytes": len(data),
        "entry_count": len(members),
        "ktx2_count": ktx2_count,
        "uncooked_raster_entries": uncooked_pngs,
        "embedded_10d_count": embedded_10d_count,
        "ktx2_ready": len(uncooked_pngs) == 0 and (len(ref_tex_shas) == 0 or ktx2_count > 0),
        "violations": violations,
    }


def validate_manifest_file(path: Path) -> dict[str, Any]:
    """Validate that a `.q42.yaml` or `.n3`/`.ttl` manifest uses `https://ns.civics.au/` and zero legacy namespaces."""
    text = path.read_text(encoding="utf-8")
    violations: list[str] = []
    if REQUIRED_NAMESPACE not in text:
        violations.append("missing_ns_civics_au_namespace")
    for legacy_ns in LEGACY_NAMESPACES:
        if legacy_ns in text:
            violations.append(f"legacy_unmigrated_namespace:{legacy_ns}")
    if _PROHIBITED_VOCAB_RE.search(text):
        violations.append("prohibited_vocabulary_detected")
    if _WIN_DRIVE_RE.search(text):
        violations.append("hardcoded_windows_drive_path")
    if path.suffix.lower() in {".yaml", ".yml"}:
        try:
            doc = yaml.safe_load(text)
            if not isinstance(doc, dict):
                violations.append("yaml_manifest_not_mapping")
        except Exception as exc:
            violations.append(f"invalid_yaml_syntax:{exc}")
    return {
        "path": path.as_posix(),
        "valid": len(violations) == 0,
        "has_ns_civics_au": REQUIRED_NAMESPACE in text,
        "violations": violations,
    }


def _resolve_served_url(
    url: str, website_root: Path, intenteco_root: Path | None, poiesis_root: Path | None
) -> tuple[Path | None, str]:
    """Return `(resolved_path, mount_status)` where `mount_status` is `'in_repo'`, `'mounted_external'`, or `'unmounted_external'`."""
    if url.startswith("/data/") or url.startswith("/site/") or url.startswith("/publication/"):
        return website_root / url.lstrip("/"), "in_repo"
    if url.startswith("/intenteco/"):
        rel = url.removeprefix("/intenteco/")
        slug = rel.split("/", 1)[0]
        if intenteco_root is not None and (intenteco_root / slug).is_dir():
            return intenteco_root / rel, "mounted_external"
        return (intenteco_root / rel if intenteco_root else None), "unmounted_external"
    if url.startswith("/poiesis/"):
        rel = url.removeprefix("/poiesis/")
        slug = rel.split("/", 1)[0]
        if poiesis_root is not None and (poiesis_root / slug).is_dir():
            return poiesis_root / rel, "mounted_external"
        return (poiesis_root / rel if poiesis_root else None), "unmounted_external"
    return website_root / url.lstrip("/"), "in_repo"


def verify_boot_cartridge(
    cartridge_path: Path,
    *,
    website_root: Path,
    intenteco_root: Path | None,
    poiesis_root: Path | None,
    require_all_external: bool = False,
) -> dict[str, Any]:
    """Verify `cotter-field-study.cartridge.q42.yaml` namespace, 7-layer hierarchy, and SHA-256 digests."""
    violations: list[str] = []
    if not cartridge_path.is_file():
        return {
            "path": cartridge_path.as_posix(),
            "valid": False,
            "violations": [f"missing_boot_cartridge:{cartridge_path}"],
        }
    m_rep = validate_manifest_file(cartridge_path)
    violations.extend(m_rep["violations"])

    doc = yaml.safe_load(cartridge_path.read_text(encoding="utf-8"))
    if not isinstance(doc, dict):
        return {"path": cartridge_path.as_posix(), "valid": False, "violations": ["invalid_cartridge_yaml"]}

    if doc.get("schema") != "yaml-ld-q42/v2":
        violations.append(f"unexpected_cartridge_schema:{doc.get('schema')!r}")
    if doc.get("license_policy") != "PC-PAYDOWN-1.0":
        violations.append("missing_PC-PAYDOWN-1.0_license_policy")
    layers = tuple(doc.get("multi_scale_layers") or ())
    if layers != REQUIRED_MULTISCALE_LAYERS:
        violations.append("invalid_7_layer_multiscale_hierarchy")

    declared_count = 0
    verified_on_disk = 0
    unmounted_external: list[str] = []
    sha_mismatches: list[str] = []

    def check_target(label: str, url: str, expected_sha: Any, expected_bytes: Any = None, role: str = "") -> None:
        nonlocal declared_count, verified_on_disk
        declared_count += 1
        if not is_valid_non_zero_sha256(expected_sha):
            violations.append(f"invalid_or_empty_cartridge_sha256:{label}")
            sha_mismatches.append(label)
            return
        resolved, status = _resolve_served_url(url, website_root, intenteco_root, poiesis_root)
        if status == "unmounted_external":
            unmounted_external.append(f"{label}:{url}")
            if require_all_external:
                violations.append(f"missing_external_cartridge_target:{label}:{url}")
            return
        if resolved is None or not resolved.is_file():
            violations.append(f"missing_cartridge_target_on_disk:{label}:{url}")
            sha_mismatches.append(label)
            return
        raw = resolved.read_bytes()
        actual_sha = sha256_bytes(raw)
        if actual_sha != expected_sha:
            violations.append(
                f"cartridge_sha256_mismatch:{label}:expected={expected_sha},got={actual_sha}"
            )
            sha_mismatches.append(label)
            return
        if isinstance(expected_bytes, int) and len(raw) != expected_bytes:
            violations.append(
                f"cartridge_byte_length_mismatch:{label}:expected={expected_bytes},got={len(raw)}"
            )
            return
        if url.lower().endswith(".10d"):
            static_role = infer_is_static_geomorphic(role or url)
            rep_10d = inspect_10d_bytes(raw, label=f"cartridge::{label}", is_static_geomorphic=static_role)
            if not rep_10d["valid"]:
                for v in rep_10d["violations"]:
                    violations.append(f"cartridge_10d_invalid({label}):{v}")
                return
        elif url.lower().endswith(".hmc"):
            rep_hmc = inspect_hmc_bytes(raw, label=f"cartridge::{label}", require_ktx2=require_all_external)
            if not rep_hmc["valid"]:
                for v in rep_hmc["violations"]:
                    violations.append(f"cartridge_hmc_invalid({label}):{v}")
                return
        verified_on_disk += 1

    for section in ("q42_volumes", "vibe_scripts", "hmc_bundles", "assets"):
        for item in doc.get(section) or []:
            if isinstance(item, dict):
                check_target(
                    f"{section}/{item.get('id', 'unknown')}",
                    str(item.get("url", "")),
                    item.get("sha256"),
                    item.get("bytes"),
                    str(item.get("role", "")),
                )

    for td in doc.get("texture_digests") or []:
        if isinstance(td, dict):
            cands = td.get("candidates") or []
            first_url = str(cands[0]) if cands else ""
            check_target(
                f"texture_digests/{td.get('label', 'tex')}",
                first_url,
                td.get("sha256"),
            )

    for sp in doc.get("species") or []:
        if isinstance(sp, dict):
            check_target(
                f"species/{sp.get('slug', 'unknown')}",
                str(sp.get("url", "")),
                sp.get("sha256"),
            )

    if verified_on_disk == 0:
        violations.append("zero_cartridge_targets_verified_on_disk")

    try:
        display_cart_path = cartridge_path.resolve().relative_to(website_root.resolve()).as_posix()
    except ValueError:
        display_cart_path = cartridge_path.name

    return {
        "path": display_cart_path,
        "valid": len(violations) == 0,
        "declared_items": declared_count,
        "verified_on_disk": verified_on_disk,
        "unmounted_external_count": len(unmounted_external),
        "unmounted_external_targets": unmounted_external,
        "sha256_mismatch_count": len(sha_mismatches),
        "hmc_bundles_count": len(doc.get("hmc_bundles") or []),
        "violations": violations,
    }


def _validate_vbc_bytes(data: bytes, rel_label: str) -> list[str]:
    """Validate VBC1 header, UTF-8 constant/function tables, code bounds, and namespace hygiene."""
    errs: list[str] = []
    if len(data) < 14:
        return [f"vbc_too_short:{rel_label}"]
    if data[:4] != b"VBC1":
        return [f"vbc_bad_magic:{rel_label}"]
    ver, _top_locals, const_count, func_count, code_len = struct.unpack_from("<5H", data, 4)
    if ver != 1:
        errs.append(f"vbc_unsupported_version:{rel_label}:{ver}")
        return errs
    pos = 14
    for idx in range(const_count):
        if pos + 3 > len(data):
            errs.append(f"vbc_truncated_const_header:{rel_label}:{idx}")
            return errs
        tag = data[pos]
        slen = struct.unpack_from("<H", data, pos + 1)[0]
        pos += 3
        if tag not in (0, 1):
            errs.append(f"vbc_invalid_const_tag:{rel_label}:{idx}:{tag}")
            return errs
        if pos + slen > len(data):
            errs.append(f"vbc_truncated_const_bytes:{rel_label}:{idx}")
            return errs
        try:
            sval = data[pos : pos + slen].decode("utf-8")
        except UnicodeDecodeError:
            errs.append(f"vbc_const_invalid_utf8:{rel_label}:{idx}")
            return errs
        pos += slen
        for legacy_ns in LEGACY_NAMESPACES:
            if legacy_ns in sval:
                errs.append(f"vbc_legacy_namespace:{rel_label}:{legacy_ns}")
        if _PROHIBITED_VOCAB_RE.search(sval):
            errs.append(f"vbc_prohibited_vocabulary:{rel_label}")
        if _WIN_DRIVE_RE.search(sval):
            errs.append(f"vbc_hardcoded_windows_path:{rel_label}")
    for idx in range(func_count):
        if pos + 1 > len(data):
            errs.append(f"vbc_truncated_func_header:{rel_label}:{idx}")
            return errs
        nlen = data[pos]
        pos += 1
        if pos + nlen + 13 > len(data):
            errs.append(f"vbc_truncated_func_bytes:{rel_label}:{idx}")
            return errs
        try:
            data[pos : pos + nlen].decode("utf-8")
        except UnicodeDecodeError:
            errs.append(f"vbc_func_invalid_utf8:{rel_label}:{idx}")
            return errs
        pos += nlen
        _param_ct = data[pos]
        _local_ct, code_off, _budget = struct.unpack_from("<HHQ", data, pos + 1)
        pos += 13
        if code_off > code_len:
            errs.append(f"vbc_func_code_offset_out_of_bounds:{rel_label}:{idx}")
    if pos + code_len != len(data):
        errs.append(f"vbc_length_mismatch:{rel_label}:expected={pos + code_len},got={len(data)}")
    return errs


def inspect_standalone_repo(
    repo_dir: Path,
    *,
    org: str,
    require_ktx2: bool = True,
) -> dict[str, Any]:
    """Audit one standalone `eco-intent` (`intenteco`) or `poiesis` (`qualia-poiesis`) repository."""
    slug = repo_dir.name
    static_geo = infer_is_static_geomorphic(slug)
    static_rigid = _ccc.infer_is_static_rigid_asset(slug)
    is_static_no_skl = static_geo or static_rigid
    violations: list[str] = []

    manifest_path = repo_dir / "manifest.q42.yaml"
    manifest_ok = False
    manifest_doc: dict[str, Any] | None = None
    layers_ok = False
    if manifest_path.is_file():
        m_rep = validate_manifest_file(manifest_path)
        manifest_ok = m_rep["valid"]
        violations.extend(f"manifest:{v}" for v in m_rep["violations"])
        try:
            parsed = yaml.safe_load(manifest_path.read_text(encoding="utf-8"))
            if isinstance(parsed, dict):
                manifest_doc = parsed
        except Exception:
            manifest_doc = None
        layer_errs = _ccc.check_manifest_multiscale_layers(manifest_doc, REQUIRED_MULTISCALE_LAYERS)
        layers_ok = len(layer_errs) == 0
        violations.extend(f"manifest:{e}" for e in layer_errs)
    else:
        violations.append("missing_manifest_q42_yaml")

    custodianship_ok, cust_errs = _ccc.validate_custodianship_n3(repo_dir)
    violations.extend(cust_errs)

    review_errs = _ccc.check_human_review_status(repo_dir, manifest_doc)
    review_ok = len(review_errs) == 0
    violations.extend(review_errs)

    hmc_files = sorted((repo_dir / "dist").rglob("*.hmc")) if (repo_dir / "dist").is_dir() else []
    t10_files = sorted((repo_dir / "dist").rglob("*.10d")) if (repo_dir / "dist").is_dir() else []
    ktx2_files = sorted((repo_dir / "dist").rglob("*.ktx2")) if (repo_dir / "dist").is_dir() else []

    hmc_ok = len(hmc_files) > 0
    ktx2_ready = len(hmc_files) > 0
    is_hero_repo = require_ktx2 and (slug in _ccc.HERO_REPO_SLUGS)
    for hp in hmc_files:
        h_rep = inspect_hmc_bytes(
            hp.read_bytes(),
            label=f"{org}/{slug}/{hp.relative_to(repo_dir).as_posix()}",
            is_static_geomorphic=static_geo,
            is_static_rigid=static_rigid,
            require_ktx2=require_ktx2,
            check_hero_resolution=is_hero_repo,
            repo_org=org,
            repo_slug=slug,
        )
        if not h_rep["valid"]:
            hmc_ok = False
            violations.extend(f"{hp.name}:{v}" for v in h_rep["violations"])
        if not h_rep.get("ktx2_ready", False):
            ktx2_ready = False
    if not hmc_files:
        violations.append("missing_dist_hmc")

    for kp in ktx2_files:
        k_ok, k_errs, k_info = validate_ktx2_bytes(kp.read_bytes())
        if not k_ok:
            ktx2_ready = False
            violations.extend(f"{kp.name}:{e}" for e in k_errs)
        elif require_ktx2:
            q_errs = _ccc.check_ktx2_quality(
                k_info,
                key=kp.relative_to(repo_dir).as_posix(),
                require_compressed=True,
                is_hero=is_hero_repo and _ccc.is_hero_texture_key(kp.name),
            )
            if q_errs:
                ktx2_ready = False
                violations.extend(q_errs)

    deriv_ok, deriv_errs = _ccc.check_derivatives_dir(repo_dir, crc32c_fn=crc32c)
    violations.extend(deriv_errs)

    holo_all = len(t10_files) > 0
    txvr_all = True
    zero_spurious_skl2 = True
    overhead_ok = True
    any_skeletal = False
    has_valid_multi_clip_anim = False
    c10d_valid_count = 0
    for tp in t10_files:
        tp_rel_low = tp.relative_to(repo_dir).as_posix().lower()
        is_articulated_variant = any(
            tok in tp_rel_low
            for tok in ("explorer-male", "explorer-female", "skl1", "skl2")
        )
        t_rep = inspect_10d_bytes(
            tp.read_bytes(),
            label=f"{org}/{slug}/{tp.relative_to(repo_dir).as_posix()}",
            is_static_geomorphic=static_geo,
            is_static_rigid=static_rigid and not is_articulated_variant,
        )
        if t_rep["valid"]:
            c10d_valid_count += 1
        if not t_rep.get("has_holo_0x0306", False):
            holo_all = False
        if t_rep.get("is_textured", False) and t_rep.get("txvr_0x0412_records", 0) == 0:
            txvr_all = False
        if is_static_no_skl and not is_articulated_variant and t_rep.get("has_skeletal_section", False):
            zero_spurious_skl2 = False
        if t_rep.get("has_skeletal_section", False):
            any_skeletal = True
            sh = t_rep.get("skeletal_header")
            if (
                isinstance(sh, dict)
                and sh.get("valid_header") is True
                and int(sh.get("clips", 0)) >= 2
                and int(sh.get("keys", 0)) >= 2
            ):
                has_valid_multi_clip_anim = True
        oh_errs = _ccc.check_non_render_overhead(
            float(t_rep.get("non_render_ratio", 0.0)), max_ratio=MAX_NON_RENDER_RATIO
        )
        if oh_errs:
            overhead_ok = False
            violations.extend(f"{tp.name}:{e}" for e in oh_errs)
        if not t_rep["valid"]:
            violations.extend(f"{tp.name}:{v}" for v in t_rep["violations"])
    if not t10_files:
        violations.append("missing_dist_10d")

    vibe_path = repo_dir / "source/actuation.vibe"
    vbc_path = repo_dir / "dist/actuation.vbc"
    has_vibe = vibe_path.is_file() or vbc_path.is_file()
    vibe_ok = False
    if vibe_path.is_file():
        try:
            v_text = vibe_path.read_text(encoding="utf-8")
            v_errs = _ccc.validate_vibe_authenticity(
                v_text, org=org, slug=slug, rel_label="source/actuation.vibe"
            )
            vibe_ok = len(v_errs) == 0
            violations.extend(v_errs)
        except UnicodeDecodeError:
            violations.append("vibe_invalid_utf8:source/actuation.vibe")
    elif vbc_path.is_file():
        vbc_errs = _validate_vbc_bytes(vbc_path.read_bytes(), "dist/actuation.vbc")
        violations.extend(vbc_errs)
        violations.append("missing_source_actuation_vibe_unverified_vbc")
        vibe_ok = False
    else:
        violations.append("missing_source_actuation_vibe")

    has_q42 = (repo_dir / "dist/index.q42").is_file() and (
        (repo_dir / "dist/taxon.q42").is_file()
        or (repo_dir / "dist/artefact.q42").is_file()
        or (repo_dir / "dist/boundary.q42").is_file()
    )
    has_bounds = manifest_path.is_file() and (
        "spatial_boundaries" in manifest_path.read_text(encoding="utf-8", errors="replace")
        or (repo_dir / "dist/boundary.q42").is_file()
    )
    requires_skl_anim = _ccc.requires_articulated_animation(org, slug, is_static_geo=static_geo)
    if requires_skl_anim:
        if not any_skeletal:
            violations.append("missing_articulated_skeletal_section")
        elif not has_valid_multi_clip_anim:
            violations.append("skeletal_animation_stub_lt_2_clips_or_keys")

    gate_g = holo_all and txvr_all and ktx2_ready and deriv_ok and overhead_ok
    gate_a = zero_spurious_skl2 and ((not requires_skl_anim) or has_valid_multi_clip_anim)
    gate_b = has_vibe and vibe_ok
    gate_s = manifest_ok and layers_ok and custodianship_ok and review_ok and has_q42
    gate_c = has_bounds and zero_spurious_skl2
    gate_h = hmc_ok and ktx2_ready and deriv_ok
    gates = {"G": gate_g, "A": gate_a, "B": gate_b, "S": gate_s, "C": gate_c, "H": gate_h}
    all_gates = len(violations) == 0 and all(gates.values())

    return {
        "org": org,
        "slug": slug,
        "is_static_geomorphic": static_geo,
        "is_static_rigid": static_rigid,
        "manifest_ns_civics_au": manifest_ok,
        "multiscale_7_layers_ok": layers_ok,
        "custodianship_n3_ok": custodianship_ok,
        "human_review_status_ok": review_ok,
        "vibe_authentic": vibe_ok,
        "derivatives_byte_distinct": deriv_ok,
        "non_render_overhead_ok": overhead_ok,
        "hmc_count": len(hmc_files),
        "hmc_valid": hmc_ok,
        "ktx2_ready": ktx2_ready,
        "containers_10d_count": len(t10_files),
        "containers_10d_valid": c10d_valid_count,
        "holo_0x0306_all": holo_all,
        "txvr_0x0412_all": txvr_all,
        "zero_spurious_static_skl2": zero_spurious_skl2,
        "requires_articulated_anim": requires_skl_anim,
        "valid_multi_clip_anim": has_valid_multi_clip_anim,
        "gates": gates,
        "all_gates_passed": all_gates,
        "violations": violations,
    }


def _discover_default_org_root(website_root: Path, env_var: str, candidates: tuple[str, ...]) -> Path | None:
    env_val = os.environ.get(env_var)
    if env_val:
        p = Path(env_val)
        if p.is_dir():
            return p
    for base in (website_root.parent, website_root.parent.parent):
        for name in candidates:
            cand = base / name
            if cand.is_dir():
                return cand
    return None


def verify_workspace_corpus(
    website_root: Path,
    *,
    intenteco_root: Path | None = None,
    poiesis_root: Path | None = None,
    cartridge_path: Path | None = None,
    scan_external_repos: bool = False,
    require_all_external: bool = False,
    require_ktx2: bool = False,
) -> dict[str, Any]:
    """Run corpus verification across `webizen-website` manifests, boot cartridge, and target `.hmc`/`.10d` assets."""
    website_root = website_root.resolve()
    eco_dir = intenteco_root or _discover_default_org_root(
        website_root, "INTENTECO_ROOT", ("intenteco", "eco-intent")
    )
    poi_dir = poiesis_root or _discover_default_org_root(
        website_root, "POIESIS_ROOT", ("poiesis", "qualia-poiesis")
    )
    violations: list[str] = []

    # 1. Retired legacy packers must remain absent.
    leaked_packers = [rel for rel in RETIRED_PACKERS if (website_root / rel).exists()]
    for lp in leaked_packers:
        violations.append(f"retired_legacy_packer_present:{lp}")

    # 2. All in-repo .q42.yaml manifests must use https://ns.civics.au/ (skip generated _site output).
    yaml_paths = sorted(
        p
        for p in website_root.rglob("*.q42.yaml")
        if not any(part.startswith(("target", ".git", "node_modules")) or part == "_site" for part in p.relative_to(website_root).parts)
    )
    manifest_reports = [validate_manifest_file(p) for p in yaml_paths]
    for mr in manifest_reports:
        for v in mr["violations"]:
            violations.append(f"in_repo_manifest({mr['path']}):{v}")

    # 3. Boot cartridge SHA-256 & structural integrity.
    cart_p = cartridge_path or (website_root / "data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml")
    cart_report = verify_boot_cartridge(
        cart_p,
        website_root=website_root,
        intenteco_root=eco_dir,
        poiesis_root=poi_dir,
        require_all_external=require_all_external,
    )
    violations.extend(cart_report["violations"])

    # 4. In-repo + mounted binary .hmc/.10d inspection & optional full external repo audit.
    hmc_checked = 0
    hmc_valid = 0
    c10d_checked = 0
    c10d_valid = 0
    spurious_skl2_count = 0
    repo_reports: list[dict[str, Any]] = []

    # Always structurally verify binary .hmc/.10d files present inside website_root or mounted cotter-bend-river dist.
    binary_scan_roots: list[Path] = [website_root]
    if not scan_external_repos and eco_dir is not None and (eco_dir / "cotter-bend-river/dist").is_dir():
        binary_scan_roots.append(eco_dir / "cotter-bend-river/dist")

    for sroot in binary_scan_roots:
        for hp in sorted(sroot.rglob("*.hmc")):
            if any(part.startswith(("target", ".git")) or part == "_site" for part in hp.parts):
                continue
            hmc_checked += 1
            rep = inspect_hmc_bytes(hp.read_bytes(), label=hp.as_posix(), require_ktx2=require_ktx2)
            if rep["valid"]:
                hmc_valid += 1
            else:
                violations.extend(f"hmc({hp.name}):{v}" for v in rep["violations"])
        for tp in sorted(sroot.rglob("*.10d")):
            if any(part.startswith(("target", ".git")) or part == "_site" for part in tp.parts):
                continue
            c10d_checked += 1
            rep = inspect_10d_bytes(tp.read_bytes(), label=tp.as_posix())
            if rep.get("is_static_geomorphic") and rep.get("has_skeletal_section"):
                spurious_skl2_count += 1
            if rep["valid"]:
                c10d_valid += 1
            else:
                violations.extend(f"10d({tp.name}):{v}" for v in rep["violations"])

    if scan_external_repos:
        for org_label, org_root in (("intenteco", eco_dir), ("qualia-poiesis", poi_dir)):
            if org_root is None or not org_root.is_dir():
                continue
            for sub in sorted(org_root.iterdir()):
                if not sub.is_dir() or sub.name.startswith(".") or sub.name in _NON_ASSET_REPO_DIRS:
                    continue
                r_rep = inspect_standalone_repo(sub, org=org_label, require_ktx2=require_ktx2)
                repo_reports.append(r_rep)
                hmc_checked += r_rep["hmc_count"]
                if r_rep["hmc_valid"]:
                    hmc_valid += r_rep["hmc_count"]
                c10d_checked += r_rep["containers_10d_count"]
                c10d_valid += r_rep["containers_10d_valid"]
                if not r_rep["zero_spurious_static_skl2"]:
                    spurious_skl2_count += 1
                for v in r_rep["violations"]:
                    violations.append(f"repo({org_label}/{sub.name}):{v}")

    repos_passed = sum(1 for r in repo_reports if r["all_gates_passed"])
    track_b_complete = (
        scan_external_repos
        and cart_report["unmounted_external_count"] == 0
        and len(repo_reports) >= EXPECTED_STANDALONE_REPOS
        and repos_passed == len(repo_reports)
        and len(violations) == 0
    )

    wasm_path = website_root / "site/pkg/native-world/webizen_world_bg.wasm"
    wasm_sha256 = sha256_file(wasm_path) if wasm_path.is_file() else None

    receipt: dict[str, Any] = {
        "schema": RECEIPT_SCHEMA,
        "observed_at": datetime.now(timezone.utc).isoformat(),
        "gate_passed": len(violations) == 0,
        "track_b_corpus_complete": track_b_complete,
        "retired_packers_absent": len(leaked_packers) == 0,
        "expected_standalone_repos": EXPECTED_STANDALONE_REPOS,
        "wasm_sha256": wasm_sha256,
        "summary": {
            "manifests_checked": len(manifest_reports),
            "manifests_valid": sum(1 for m in manifest_reports if m["valid"]),
            "manifests_invalid": sum(1 for m in manifest_reports if not m["valid"]),
            "hmc_checked": hmc_checked,
            "hmc_valid": hmc_valid,
            "hmc_invalid": hmc_checked - hmc_valid,
            "containers_10d_checked": c10d_checked,
            "containers_10d_valid": c10d_valid,
            "containers_10d_invalid": c10d_checked - c10d_valid,
            "spurious_static_skl2_count": spurious_skl2_count,
            "cartridge_items_declared": cart_report["declared_items"],
            "cartridge_items_verified_on_disk": cart_report["verified_on_disk"],
            "cartridge_unmounted_external_count": cart_report["unmounted_external_count"],
            "cartridge_sha256_mismatches": cart_report["sha256_mismatch_count"],
            "standalone_repos_scanned": len(repo_reports),
            "standalone_repos_verified_complete": repos_passed,
            "violations_count": len(violations),
        },
        "boot_cartridge": cart_report,
        "repositories": repo_reports,
        "violations": violations,
    }
    canonical_payload = json.dumps(receipt, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    receipt["receipt_sha256"] = sha256_bytes(canonical_payload)
    return receipt


def regenerate_migration_todo_markdown(
    todo_path: Path,
    receipt_path: Path,
) -> dict[str, int]:
    """Regenerate Workstream 2 checkboxes in `MASTER-HMC-AND-WORLD-MIGRATION-TODO.md` strictly from machine JSON receipts (`ENF-10`)."""
    receipt_path = receipt_path.resolve()
    todo_path = todo_path.resolve()
    receipt = json.loads(receipt_path.read_text(encoding="utf-8"))
    if receipt.get("schema") != RECEIPT_SCHEMA:
        raise ValueError(f"Unsupported corpus receipt schema: {receipt.get('schema')!r}")

    receipt_all_clear = (
        receipt.get("gate_passed") is True
        and receipt.get("track_b_corpus_complete") is True
        and (receipt.get("summary") or {}).get("violations_count", 0) == 0
        and len(receipt.get("violations") or []) == 0
    )

    rel_link = os.path.relpath(receipt_path, todo_path.parent).replace("\\", "/")
    by_org_slug: dict[tuple[str, str], dict[str, Any]] = {}
    for rep in receipt.get("repositories") or []:
        if isinstance(rep, dict) and "org" in rep and "slug" in rep:
            by_org_slug[(str(rep["org"]), str(rep["slug"]))] = rep

    checked_count = 0
    unchecked_count = 0
    seen_org_slug: set[tuple[str, str]] = set()
    receipt_sha = str(receipt.get("receipt_sha256") or "").strip()
    observed_at = str(receipt.get("observed_at") or "").strip()
    ledger_line = f"- **Machine-Readable Ledger:** `{rel_link}`"
    sha_line = (
        f"- **Verified Corpus Receipt SHA-256:** `{receipt_sha}` (`{observed_at}`)"
        if observed_at
        else f"- **Verified Corpus Receipt SHA-256:** `{receipt_sha}`"
    )

    def _format_row(
        domain: str,
        org: str,
        slug: str,
        repo_url: str,
        col_new: str,
        col_staged: str,
        col_raw: str,
        rep: dict[str, Any] | None,
    ) -> str:
        nonlocal checked_count, unchecked_count
        gates_obj = (rep or {}).get("gates") or {}
        if receipt_all_clear and rep is not None and rep.get("all_gates_passed") is True:
            done_cell = f"[x] [receipt]({rel_link})"
            gates_cell = " ".join(
                f"`[{'x' if gates_obj.get(g) else ' '}]`{g}" for g in ("G", "A", "B", "S", "C", "H")
            )
            checked_count += 1
        else:
            status_note = "unverified — pending SOTA-13B" if rep is None else "unverified — machine gate incomplete"
            done_cell = f"[ ] ({status_note})"
            gates_cell = "`" + " ".join(
                f"[{'x' if gates_obj.get(g) else ' '}]{g}" for g in ("G", "A", "B", "S", "C", "H")
            ) + "`"
            unchecked_count += 1
        return (
            f"| {done_cell} | `{domain}` (`{org}`) | [{slug}]({repo_url}) |{col_new}|{col_staged}|{col_raw}| {gates_cell} |"
        )

    new_lines: list[str] = []
    saw_sha_line = False
    in_2e_section = False
    skip_2e_until_rule = False
    for line in todo_path.read_text(encoding="utf-8").splitlines():
        if line.startswith("### 2E."):
            in_2e_section = True
            skip_2e_until_rule = True
            continue
        if skip_2e_until_rule:
            if line.strip() == "---":
                skip_2e_until_rule = False
                in_2e_section = False
                new_lines.append(line)
            continue
        if line.startswith("- **Verified Corpus Receipt SHA-256:**"):
            # Strip ALL pre-existing SHA-256 lines; emit exactly one immediately after Machine-Readable Ledger.
            continue
        if line.startswith("- **Machine-Readable Ledger:**"):
            new_lines.append(ledger_line)
            if receipt_sha:
                new_lines.append(sha_line)
                saw_sha_line = True
            continue
        m = _TODO_ROW_RE.match(line)
        if not m:
            new_lines.append(line)
            continue
        domain, org, slug, repo_url, col_new, col_staged, col_raw, _ = m.groups()
        key = (org.strip(), slug.strip())
        seen_org_slug.add(key)
        rep = by_org_slug.get(key)
        new_lines.append(_format_row(domain, org.strip(), slug.strip(), repo_url, col_new, col_staged, col_raw, rep))

    missing_repos = sorted(
        (key, rep) for key, rep in by_org_slug.items() if key not in seen_org_slug
    )
    if missing_repos:
        extra_lines = [
            f"### 2E. Additional Standalone Repositories Discovered on Disk ({len(missing_repos)} repos)",
            "",
            "Additional standalone repositories discovered in `eco-intent/` and `poiesis/` beyond the initial 269-row ledger.",
            "",
            "| Done | Domain (`Org`) | Standalone Repo | New? | Staged | Non-HOLO / Raw 3D | Gates (`G A B S C H`) |",
            "|---|---|---|---:|---:|---:|---|",
        ]
        for (org, slug), rep in missing_repos:
            domain = "eco-intent" if org == "intenteco" else "poiesis"
            repo_url = f"https://github.com/{org}/{slug}"
            extra_lines.append(_format_row(domain, org, slug, repo_url, " Yes ", " 0 ", " 0 / 0 ", rep))
        extra_lines.append("")
        insert_idx = None
        for idx, ln in enumerate(new_lines):
            if ln.startswith("## Workstream 3"):
                insert_idx = idx
                break
        if insert_idx is not None:
            # Replace preceding '---' if present so we don't duplicate rules
            if insert_idx >= 2 and new_lines[insert_idx - 2].strip() == "---":
                new_lines[insert_idx - 2 : insert_idx - 2] = extra_lines
            else:
                new_lines[insert_idx:insert_idx] = extra_lines + ["---", ""]
        else:
            new_lines.extend([""] + extra_lines)

    todo_path.write_text("\n".join(new_lines) + "\n", encoding="utf-8")
    return {
        "checked_rows": checked_count,
        "unchecked_rows": unchecked_count,
        "added_rows": len(missing_repos),
    }


# --- Deterministic binary builders used strictly by --self-test negative/positive fixtures ---
def _align_up(val: int, align: int) -> int:
    return (val + align - 1) & ~(align - 1)


def _build_minimal_ktx2(width: int = 1024, height: int = 1024, supercompression: int = 1) -> bytes:
    payload = b"\x88\x99\xaa\xbb" * 16
    level_off = 80 + 24
    hdr = bytearray(level_off)
    hdr[:12] = KTX2_MAGIC
    struct.pack_into("<9I", hdr, 12, 37, 1, width, height, 0, 0, 1, 1, supercompression)
    struct.pack_into("<3Q", hdr, 80, level_off, len(payload), len(payload))
    return bytes(hdr) + payload


def _encode_10d_container(sections: list[tuple[int, int, int, int, bytes]]) -> bytes:
    """Encode a canonical `.10d` v2 container (`(sec_type, align_tier, stride, elem_cnt, payload)`)."""
    sections_sorted = sorted(sections, key=lambda s: s[0])
    st_off = HEADER_10D_SIZE
    cursor = st_off + len(sections_sorted) * SECTION_DESC_SIZE
    descs: list[bytes] = []
    out_chunks: list[tuple[int, bytes]] = []
    for sec_type, tier, stride, ecnt, payload in sections_sorted:
        align_b = (1, 4, 16, 64)[tier]
        cursor = _align_up(cursor, align_b)
        descs.append(
            struct.pack("<BBHIIIII", sec_type, tier, 0, cursor, len(payload), stride, ecnt, crc32c(payload))
        )
        out_chunks.append((cursor, payload))
        cursor += len(payload)

    buf = bytearray(cursor)
    buf[:4] = MAGIC_10D
    struct.pack_into("<HH", buf, 4, 2, 1)
    buf[8:18] = bytes([1, 1, 1, 2, 2, 2, 2, 2, 4, 2])
    buf[20:52] = bytes.fromhex("0001f8030000000001023800000000000203380000000000ff04000000000000")
    struct.pack_into("<III", buf, HEADER_10D_CRC_OFFSET, 0, st_off, len(sections_sorted))
    for i, d in enumerate(descs):
        buf[st_off + i * SECTION_DESC_SIZE : st_off + (i + 1) * SECTION_DESC_SIZE] = d
    for off, payload in out_chunks:
        buf[off : off + len(payload)] = payload
    whole_crc = compute_zeroed_field_crc32c(bytes(buf), HEADER_10D_CRC_OFFSET)
    struct.pack_into("<I", buf, HEADER_10D_CRC_OFFSET, whole_crc)
    return bytes(buf)


def _build_mid2_section(field_kinds: list[tuple[int, int, int, int]]) -> bytes:
    """Build a valid `MID2` v2 section with `(field_id, kind, payload_sec_id, payload_len)` records."""
    total = 112 + len(field_kinds) * 48
    buf = bytearray(total)
    buf[:4] = b"MID2"
    struct.pack_into("<HHIHBB", buf, 4, 2, 112, total, len(field_kinds), 10, 0)
    buf[16:32] = b"\x01" * 16
    struct.pack_into("<3Q", buf, 32, 1, 1, 1)
    for i, (fid, kind, psec, plen) in enumerate(field_kinds):
        struct.pack_into("<QHHQIIQQI", buf, 112 + i * 48, fid, kind, 0, 0, psec, 0, 0, plen, 0)
    return bytes(buf)


def _build_txvr_sidecar(
    tex_digest: bytes, include_txvr: bool = True, corrupt_holo_crc: bool = False
) -> bytes:
    seg = b"\x01" * 64
    pay_crc = crc32c(seg)
    holo_hdr = bytearray(64)
    holo_hdr[:4] = b"HOLO"
    struct.pack_into("<4H4B", holo_hdr, 4, 1, 0, 1, 0, 4, 32, 0, 0)
    struct.pack_into("<6f", holo_hdr, 16, -1.0, -1.0, -1.0, 1.0, 1.0, 1.0)
    struct.pack_into("<I", holo_hdr, 56, pay_crc)
    hdr_crc = crc32c(bytes(holo_hdr[:60]))
    if corrupt_holo_crc:
        hdr_crc ^= 0xDEADBEEF
    struct.pack_into("<I", holo_hdr, 60, hdr_crc)
    base = bytearray(bytes(holo_hdr) + seg)
    if not include_txvr:
        return bytes(base)
    while len(base) % 16 != 0:
        base.append(0)
    txvr_start = len(base)
    rec = struct.pack(
        "<QfI3H4B6s",
        struct.unpack_from("<Q", tex_digest, 0)[0],
        256.0,
        0,
        0,
        1024,
        1024,
        0,
        0,
        11,
        128,
        b"\x00" * 6,
    )
    rec_crc = crc32c(rec)
    base.extend(b"TXVR" + struct.pack("<HHII", FIELD_KIND_TXVR, 1, 1, rec_crc))
    base.extend(rec)
    base.extend(b"TXVE" + struct.pack("<HHII", FIELD_KIND_TXVR, 1, txvr_start, 1))
    return bytes(base)


def _build_mat5_section(tex_digest: bytes | None) -> bytes:
    rec_size = 576
    buf = bytearray(24 + rec_size + 24)
    buf[:4] = b"MAT5"
    struct.pack_into("<HH4I", buf, 4, 5, 0, 1, 1, rec_size, 24)
    struct.pack_into("<Q", buf, 24, 1)
    struct.pack_into("<4f", buf, 24 + 12, 1.0, 1.0, 1.0, 1.0)
    if tex_digest is not None:
        buf[24 + 64 : 24 + 96] = tex_digest
    # Valid MAT5 extension defaults (material_mat5.rs): clearcoat_ior=1.5, ior=1.5, attenuation_color=[1,1,1]
    ext_off = 24 + 464
    struct.pack_into("<f", buf, ext_off + 8, 1.5)
    struct.pack_into("<f", buf, ext_off + 68, 1.5)
    struct.pack_into("<3f", buf, ext_off + 80, 1.0, 1.0, 1.0)
    struct.pack_into("<2I2H12s", buf, 24 + rec_size, 0, 3, 0, 0, b"\x00" * 12)
    return bytes(buf)


def _build_test_10d(
    *,
    include_holo: bool = True,
    corrupt_holo_crc: bool = False,
    tex_digest: bytes | None = None,
    include_txvr: bool = True,
    include_skl2: bool = False,
) -> bytes:
    sidecar = _build_txvr_sidecar(
        tex_digest or (b"\x22" * 32),
        include_txvr=include_txvr,
        corrupt_holo_crc=corrupt_holo_crc,
    )
    mid2_fields = [(1, FIELD_KIND_HOLO if include_holo else 0x0001, SEC_FIELD_SIDECAR, 128)]
    sb = b"https://ns.civics.au/selftest/asset"
    mb = b"application/x-qualia-10d"
    lb = b"CC-BY-NC-ND-4.0"
    prv_hdr = struct.pack(
        "<IHHIIQ32sIIIIII",
        int.from_bytes(b"PRV1", "little"),
        2,
        0,
        crc32c(sb),
        0,
        1767052800,
        hashlib.sha256(sb).digest(),
        len(sb),
        len(mb),
        len(lb),
        0,
        0,
        0,
    )
    secs: list[tuple[int, int, int, int, bytes]] = [
        (SEC_PROVENANCE, 2, 0, 0, prv_hdr + sb + mb + lb),
        (SEC_FIELD_SIDECAR, 2, 0, 0, sidecar),
        (SEC_MATERIALS, 3, 0, 0, _build_mat5_section(tex_digest)),
        (SEC_MID2, 2, 0, 0, _build_mid2_section(mid2_fields)),
    ]
    if include_skl2:
        secs.append((SEC_SKELETAL, 2, 0, 0, b"SKL2\x02\x00\x01\x00" + b"\x00" * 88))
    return _encode_10d_container(secs)


def run_self_test(website_root: Path) -> int:
    """Execute live positive fixture checks and negative tamper checks (`ENF-03`, `ENF-10`, `ENF-12`)."""
    assertions_passed = 0
    script_path = Path(__file__).resolve()

    def expect_true(cond: bool, msg: str) -> None:
        nonlocal assertions_passed
        if not cond:
            raise AssertionError(msg)
        assertions_passed += 1

    # 1. Positive verification of real in-repo manifests, boot cartridge, and mounted cotter-bend-river fixtures.
    pos_receipt = verify_workspace_corpus(website_root, require_all_external=False, require_ktx2=False)
    expect_true(pos_receipt["gate_passed"] is True, f"In-repo positive check failed: {pos_receipt['violations']}")
    expect_true(pos_receipt["retired_packers_absent"] is True, "Retired legacy packers still present")
    expect_true(pos_receipt["summary"]["manifests_valid"] >= 20, "Expected >= 20 valid ns.civics.au manifests")
    expect_true(
        pos_receipt["summary"]["cartridge_items_verified_on_disk"] >= 5,
        "Expected >= 5 boot-cartridge targets verified on disk",
    )
    expect_true(pos_receipt["summary"]["spurious_static_skl2_count"] == 0, "Spurious static SKL2 found")

    eco_dir = _discover_default_org_root(website_root, "INTENTECO_ROOT", ("intenteco", "eco-intent"))
    if eco_dir is not None and (eco_dir / "cotter-bend-river/dist/cotter-bend-river.hmc").is_file():
        expect_true(
            pos_receipt["summary"]["hmc_valid"] >= 2 and pos_receipt["summary"]["hmc_invalid"] == 0,
            f"Real cotter-bend-river .hmc fixtures failed: {pos_receipt['violations']}",
        )
        expect_true(
            pos_receipt["summary"]["containers_10d_valid"] >= 14
            and pos_receipt["summary"]["containers_10d_invalid"] == 0,
            f"Real cotter-bend-river .10d fixtures failed: {pos_receipt['violations']}",
        )

    # 2. Positive KTX2-sealed ZIP .hmc + subprocess CLI exit-0 verification.
    with tempfile.TemporaryDirectory(prefix="verify-corpus-hmc-selftest-") as tmp_raw:
        tmp = Path(tmp_raw)
        ktx2_bytes = _build_minimal_ktx2()
        png_placeholder = b"\x89PNG\r\n\x1a\n" + b"\x11" * 48
        tex_sha_bytes = hashlib.sha256(png_placeholder).digest()
        tex_sha_hex = tex_sha_bytes.hex()
        good_10d = _build_test_10d(include_holo=True, tex_digest=tex_sha_bytes, include_txvr=True, include_skl2=False)

        good_10d_path = tmp / "cotter-terrain-tile.10d"
        good_10d_path.write_bytes(good_10d)
        r_good = subprocess.run(
            [sys.executable, "-B", str(script_path), "--inspect-file", str(good_10d_path)],
            capture_output=True,
            text=True,
        )
        expect_true(r_good.returncode == 0, f"Valid .10d CLI failed: {r_good.stderr}")

        good_zip_path = tmp / "cotter-terrain-bundle.hmc"
        with zipfile.ZipFile(good_zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
            zf.writestr("dist/cotter-terrain-tile.10d", good_10d)
            zf.writestr(f"textures/ktx2/{tex_sha_hex}/rgba8.ktx2", ktx2_bytes)
        r_good_zip = subprocess.run(
            [sys.executable, "-B", str(script_path), "--inspect-file", str(good_zip_path), "--require-ktx2"],
            capture_output=True,
            text=True,
        )
        expect_true(r_good_zip.returncode == 0, f"Valid KTX2 ZIP .hmc CLI failed: {r_good_zip.stderr}")

        # 3. Negative Tamper A: Corrupted ZIP .hmc CRC-32 -> MUST exit non-zero.
        bad_zip_bytes = bytearray(good_zip_path.read_bytes())
        cd_pos = bad_zip_bytes.rfind(b"PK\x01\x02")
        expect_true(cd_pos > 0, "Central directory signature must exist")
        bad_zip_bytes[cd_pos + 16] ^= 0xFF  # Corrupt CRC-32 in central directory
        bad_zip_path = tmp / "tampered-crc.hmc"
        bad_zip_path.write_bytes(bytes(bad_zip_bytes))
        r_bad_zip = subprocess.run(
            [sys.executable, "-B", str(script_path), "--inspect-file", str(bad_zip_path)],
            capture_output=True,
            text=True,
        )
        expect_true(r_bad_zip.returncode != 0, "Corrupted ZIP CRC-32 must exit non-zero")
        expect_true("zip_crc32" in (r_bad_zip.stdout + r_bad_zip.stderr), "Expected zip_crc32 error code")

        # 4. Negative Tamper B: Corrupted .10d CRC-32C -> MUST exit non-zero.
        bad_crc_10d = bytearray(good_10d)
        bad_crc_10d[-5] ^= 0x55
        bad_crc_10d_path = tmp / "tampered-10d-crc.10d"
        bad_crc_10d_path.write_bytes(bytes(bad_crc_10d))
        r_bad_10d_crc = subprocess.run(
            [sys.executable, "-B", str(script_path), "--inspect-file", str(bad_crc_10d_path)],
            capture_output=True,
            text=True,
        )
        expect_true(r_bad_10d_crc.returncode != 0, "Corrupted .10d CRC-32C must exit non-zero")
        expect_true("invalid_10d_crc32c" in (r_bad_10d_crc.stdout + r_bad_10d_crc.stderr), "Expected invalid_10d_crc32c")

        # 5. Negative Tamper C: Missing HOLO 0x0306 AND inner HOLO header_crc32c tamper -> MUST exit non-zero.
        no_holo_path = tmp / "missing-holo.10d"
        no_holo_path.write_bytes(_build_test_10d(include_holo=False, tex_digest=None))
        r_no_holo = subprocess.run(
            [sys.executable, "-B", str(script_path), "--inspect-file", str(no_holo_path)],
            capture_output=True,
            text=True,
        )
        expect_true(r_no_holo.returncode != 0, "Missing HOLO 0x0306 must exit non-zero")
        expect_true("missing_HOLO_0x0306" in (r_no_holo.stdout + r_no_holo.stderr), "Expected missing_HOLO_0x0306")

        bad_holo_crc_path = tmp / "bad-inner-holo-crc.10d"
        bad_holo_crc_path.write_bytes(
            _build_test_10d(include_holo=True, corrupt_holo_crc=True, tex_digest=None)
        )
        r_bad_holo_crc = subprocess.run(
            [sys.executable, "-B", str(script_path), "--inspect-file", str(bad_holo_crc_path)],
            capture_output=True,
            text=True,
        )
        expect_true(r_bad_holo_crc.returncode != 0, "Corrupted inner HOLO header_crc32c must exit non-zero")
        expect_true(
            "invalid_HOLO_header_crc32c" in (r_bad_holo_crc.stdout + r_bad_holo_crc.stderr),
            "Expected invalid_HOLO_header_crc32c",
        )

        # 6. Negative Tamper D: Missing TXVR 0x0412 on textured .10d (valid CRC) -> MUST exit non-zero.
        no_txvr_path = tmp / "missing-txvr.10d"
        no_txvr_path.write_bytes(_build_test_10d(include_holo=True, tex_digest=tex_sha_bytes, include_txvr=False))
        r_no_txvr = subprocess.run(
            [sys.executable, "-B", str(script_path), "--inspect-file", str(no_txvr_path)],
            capture_output=True,
            text=True,
        )
        expect_true(r_no_txvr.returncode != 0, "Missing TXVR 0x0412 must exit non-zero")
        expect_true(
            "missing_or_invalid_TXVR_0x0412" in (r_no_txvr.stdout + r_no_txvr.stderr),
            "Expected missing_or_invalid_TXVR_0x0412",
        )

        # 7. Negative Tamper E: Spurious SKL2 in static terrain/river .10d (valid CRC) -> MUST exit non-zero.
        spurious_skl2_path = tmp / "cotter-bend-terrain-spurious.10d"
        spurious_skl2_path.write_bytes(_build_test_10d(include_holo=True, tex_digest=None, include_skl2=True))
        r_skl2 = subprocess.run(
            [sys.executable, "-B", str(script_path), "--inspect-file", str(spurious_skl2_path)],
            capture_output=True,
            text=True,
        )
        expect_true(r_skl2.returncode != 0, "Spurious terrain SKL2 must exit non-zero")
        expect_true(
            "spurious_static_terrain_or_river_SKL2" in (r_skl2.stdout + r_skl2.stderr),
            "Expected spurious_static_terrain_or_river_SKL2",
        )

        # 7a. Negative Tamper E-MAT5: invalid height_scale=1.0 (>0.15) or ior=0.0 (<1.0) with valid CRCs.
        for bad_name, ext_rel, bad_val in (("bad-mat5-height.10d", 76, 1.0), ("bad-mat5-ior.10d", 68, 0.0)):
            m_buf = bytearray(good_10d)
            _crc_m, st_off_m, st_cnt_m = struct.unpack_from("<III", m_buf, HEADER_10D_CRC_OFFSET)
            for si in range(st_cnt_m):
                doff = st_off_m + si * SECTION_DESC_SIZE
                stype, _, _, boff, blen, _, _, _ = struct.unpack_from("<BBHIIIII", m_buf, doff)
                if stype == SEC_MATERIALS:
                    struct.pack_into("<f", m_buf, boff + 24 + 464 + ext_rel, bad_val)
                    struct.pack_into("<I", m_buf, doff + 20, crc32c(m_buf[boff : boff + blen]))
                    break
            struct.pack_into("<I", m_buf, HEADER_10D_CRC_OFFSET, compute_zeroed_field_crc32c(bytes(m_buf), HEADER_10D_CRC_OFFSET))
            bad_m_path = tmp / bad_name
            bad_m_path.write_bytes(bytes(m_buf))
            r_bad_m = subprocess.run(
                [sys.executable, "-B", str(script_path), "--inspect-file", str(bad_m_path)],
                capture_output=True,
                text=True,
            )
            expect_true(r_bad_m.returncode != 0, f"Invalid MAT5 {bad_name} must exit non-zero")
            expect_true(
                "invalid_mat5_record" in (r_bad_m.stdout + r_bad_m.stderr),
                f"Expected invalid_mat5_record for {bad_name}",
            )

        # 7b. Negative Tamper E2: Spurious SKL2 in static building/sculpture/celestial .10d -> MUST exit non-zero.
        for rigid_name in ("canberra-parliament-house.10d", "biology-helix-sculpture.10d", "celestial-mars.10d"):
            rigid_path = tmp / rigid_name
            rigid_path.write_bytes(_build_test_10d(include_holo=True, tex_digest=None, include_skl2=True))
            r_rigid = subprocess.run(
                [sys.executable, "-B", str(script_path), "--inspect-file", str(rigid_path)],
                capture_output=True,
                text=True,
            )
            expect_true(r_rigid.returncode != 0, f"Spurious SKL in {rigid_name} must exit non-zero")
            expect_true(
                "spurious_static_rigid_or_celestial_SKL" in (r_rigid.stdout + r_rigid.stderr),
                f"Expected spurious_static_rigid_or_celestial_SKL for {rigid_name}",
            )

        # 7c. Negative Tamper E3: Uncompressed KTX2 (supercompression=0) & sub-1024 hero texture.
        raw_ktx2 = _build_minimal_ktx2(width=512, height=512, supercompression=0)
        bad_ktx2_zip = tmp / "uncompressed-ktx2.hmc"
        with zipfile.ZipFile(bad_ktx2_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
            zf.writestr("dist/cotter-terrain-tile.10d", good_10d)
            zf.writestr(f"textures/ktx2/{tex_sha_hex}/rgba8.ktx2", raw_ktx2)
        r_bad_k = subprocess.run(
            [sys.executable, "-B", str(script_path), "--inspect-file", str(bad_ktx2_zip), "--require-ktx2"],
            capture_output=True,
            text=True,
        )
        expect_true(r_bad_k.returncode != 0, "Uncompressed KTX2 must exit non-zero under --require-ktx2")
        expect_true(
            "ktx2_uncompressed_supercompression_0" in (r_bad_k.stdout + r_bad_k.stderr),
            "Expected ktx2_uncompressed_supercompression_0",
        )

        # 7d. Content helper tamper tests: SKL1/SKL2 CRC & length checks, KTX2 zero-height,
        # derivatives, overhead, vibe, custodianship, human_review_status, classification, layers, VBC1.
        skl1_valid = bytearray(32 + 1 * 144 + 1 * 32 + 1 * 8 + 1 * 72 + 1 * 24)
        skl1_valid[:4] = b"SKL1"
        struct.pack_into("<HH6I", skl1_valid, 4, 1, 0, 1, 1, 1, 1, 1, 0)
        skl_info = _ccc.inspect_skeletal_section_header(bytes(skl1_valid), crc32c)
        expect_true(
            skl_info["valid_header"] is True and skl_info["clips"] == 1 and skl_info["keys"] == 1,
            f"Expected parsed valid SKL1 1-clip/1-key stub, got {skl_info}",
        )
        skl1_trunc = bytearray(32)
        skl1_trunc[:4] = b"SKL1"
        struct.pack_into("<HH6I", skl1_trunc, 4, 1, 0, 9, 100, 1, 1, 1, 0)
        skl1_trunc_info = _ccc.inspect_skeletal_section_header(bytes(skl1_trunc), crc32c)
        expect_true(
            skl1_trunc_info["valid_header"] is False
            and "skl1_payload_length_mismatch" in str(skl1_trunc_info["error"]),
            f"Expected SKL1 truncated payload rejection, got {skl1_trunc_info}",
        )
        skl2_body = b"\x01" * 64
        skl2_bad_pay = bytearray(32 + len(skl2_body))
        skl2_bad_pay[:4] = b"SKL2"
        struct.pack_into("<8H", skl2_bad_pay, 4, 2, 0, 1, 0, 0, 0, 0, 0)
        bad_pay_crc = crc32c(skl2_body) ^ 0x12345678
        struct.pack_into("<2I", skl2_bad_pay, 20, 0, bad_pay_crc)
        struct.pack_into("<I", skl2_bad_pay, 28, crc32c(bytes(skl2_bad_pay[:28])))
        skl2_bad_pay[32:] = skl2_body
        skl2_bad_info = _ccc.inspect_skeletal_section_header(bytes(skl2_bad_pay), crc32c)
        expect_true(
            skl2_bad_info["valid_header"] is False
            and skl2_bad_info["error"] == "invalid_skl2_payload_crc32c",
            f"Expected SKL2 bad payload_crc rejection, got {skl2_bad_info}",
        )
        zero_h_ktx2 = _build_minimal_ktx2(width=1024, height=0, supercompression=1)
        zh_ok, zh_errs, _ = validate_ktx2_bytes(zero_h_ktx2)
        expect_true((not zh_ok) and "ktx2_zero_height" in zh_errs, f"Expected ktx2_zero_height, got {zh_errs}")
        expect_true(
            _ccc.infer_is_static_rigid_asset("macropus-giganteus-wall.10d") is True
            and _ccc.requires_articulated_animation("intenteco", "macropus-giganteus-wall.10d", is_static_geo=False) is False,
            "macropus-giganteus-wall.10d must be static rigid and NOT require articulated animation",
        )
        expect_true(
            _ccc.infer_is_static_rigid_asset("timber-truss-footbridge.10d") is True
            and _ccc.requires_articulated_animation("qualia-poiesis", "timber-truss-footbridge.10d", is_static_geo=False) is False,
            "timber-truss-footbridge.10d must be static rigid and NOT require articulated animation",
        )
        expect_true(
            any(
                "out_of_order_multi_scale_layers" in e
                for e in _ccc.check_manifest_multiscale_layers(
                    {"multi_scale_layers": list(reversed(REQUIRED_MULTISCALE_LAYERS))},
                    REQUIRED_MULTISCALE_LAYERS,
                )
            ),
            "Expected out_of_order_multi_scale_layers rejection",
        )
        expect_true(
            len(_ccc.check_non_render_overhead(0.16, max_ratio=MAX_NON_RENDER_RATIO)) == 1,
            "Expected non_render_ratio=0.16 to fail > 0.15",
        )
        expect_true(
            _ccc.check_non_render_overhead(0.15, max_ratio=MAX_NON_RENDER_RATIO) == [],
            "Expected non_render_ratio=0.15 to pass <= 0.15",
        )
        expect_true(
            any(
                "comment_only_vibe_script" in e
                for e in _ccc.validate_vibe_authenticity(
                    '// capability.invoke("x");\n/* https://ns.civics.au/ */\n',
                    org="intenteco",
                    slug="acacia-dealbata",
                    rel_label="source/actuation.vibe",
                )
            ),
            "Expected comment-only .vibe rejection",
        )
        expect_true(
            any(
                "vibe_missing_capability_invoke_call" in e
                for e in _ccc.validate_vibe_authenticity(
                    'let s = "https://ns.civics.au/";\nlet t = "capability.invoke()";\n',
                    org="intenteco",
                    slug="acacia-dealbata",
                    rel_label="source/actuation.vibe",
                )
            ),
            "Expected dummy string-only .vibe stub rejection",
        )
        expect_true(
            any(
                "vibe_cloned_morph_respiratory_or_service" in e
                for e in _ccc.validate_vibe_authenticity(
                    'requires [capability("capability.invoke")];\nlet x = { morph_respiratory_or_service: breath };',
                    org="qualia-poiesis",
                    slug="orbital-cubesat",
                    rel_label="source/actuation.vibe",
                )
            ),
            "Expected morph_respiratory_or_service rejection in orbital-cubesat",
        )
        expect_true(
            any(
                "vibe_flora_boilerplate_in_non_flora" in e
                for e in _ccc.validate_vibe_authenticity(
                    'requires [capability("capability.invoke")];\n// (biosphere / flora)\nlet a = { asset_class: "flora" };',
                    org="intenteco",
                    slug="macropus-giganteus",
                    rel_label="source/actuation.vibe",
                )
            ),
            "Expected flora boilerplate rejection in macropus-giganteus",
        )
        expect_true(
            any(
                "vibe_legacy_namespace" in e
                for e in _ccc.validate_vibe_authenticity(
                    'requires [capability("capability.invoke")];\nlet iri = "https://ecopunk.org/entity/taxa/x";',
                    org="intenteco",
                    slug="acacia-dealbata",
                    rel_label="source/actuation.vibe",
                )
            ),
            "Expected legacy ecopunk.org IRI rejection in .vibe",
        )
        dup_repo = tmp / "dup-deriv-repo"
        (dup_repo / "dist/derivatives").mkdir(parents=True)
        for role in ("film", "game", "cartoon"):
            (dup_repo / f"dist/derivatives/asset-{role}.10d").write_bytes(good_10d)
        d_ok, d_errs = _ccc.check_derivatives_dir(dup_repo, crc32c_fn=crc32c)
        expect_true((not d_ok) and "duplicate_derivative_10d_bytes" in d_errs, f"Expected dup deriv failure, got {d_errs}")
        garbage_repo = tmp / "garbage-deriv-repo"
        (garbage_repo / "dist/derivatives").mkdir(parents=True)
        for role in ("film", "game", "cartoon"):
            (garbage_repo / f"dist/derivatives/asset-{role}.10d").write_bytes(b"X")
        g_ok, g_errs = _ccc.check_derivatives_dir(garbage_repo, crc32c_fn=crc32c)
        expect_true((not g_ok) and any("too_short" in e for e in g_errs), f"Expected 1-byte garbage derivative rejection, got {g_errs}")
        c_ok, c_errs = _ccc.validate_custodianship_n3(dup_repo)
        expect_true((not c_ok) and "missing_source_custodianship_n3" in c_errs, f"Expected missing custodianship, got {c_errs}")
        expect_true(
            any(
                "unverified_human_review_status" in e
                for e in _ccc.check_human_review_status(
                    dup_repo,
                    {
                        "human_review_status": "approved",
                        "human_signature": {"reviewer_did": "did:key:z123", "signature_ed25519": "x" * 32},
                    },
                )
            ),
            "Expected forged x*32 signature rejection",
        )
        nested_review_dir = dup_repo / "nested/deep"
        nested_review_dir.mkdir(parents=True)
        (nested_review_dir / "dossier-claims.json").write_text(
            json.dumps({"art_approval": "accepted"}), encoding="utf-8"
        )
        expect_true(
            any(
                "unverified_art_approval" in e
                for e in _ccc.check_human_review_status(dup_repo, {"human_review_status": "PENDING_HUMAN_REVIEW"})
            ),
            "Expected nested dossier-claims.json unverified art_approval rejection",
        )
        valid_sig_manifest = {
            "human_review_status": "approved",
            "human_signature": {
                "algorithm": "qecp-ed25519+ml-dsa-87",
                "reviewer_did": "did:key:z6MkRealReviewer",
                "signature_hex": "ab" * 64,
                "signed_digest": "cd" * 32,
            },
        }
        (nested_review_dir / "dossier-claims.json").unlink()
        expect_true(
            _ccc.check_human_review_status(dup_repo, valid_sig_manifest) == [],
            "Expected valid structured QECP signature record to pass",
        )
        expect_true(
            _ccc.check_human_review_status(dup_repo, {"human_review_status": "PENDING_HUMAN_REVIEW"}) == [],
            "Expected PENDING_HUMAN_REVIEW to pass",
        )
        # Unverified .vbc bypass test: missing source/actuation.vibe with dist/actuation.vbc present
        vbc_repo = tmp / "vbc-only-repo"
        (vbc_repo / "dist").mkdir(parents=True)
        (vbc_repo / "dist/actuation.vbc").write_bytes(b"BAD!" + b"\x00" * 10)
        vbc_rep = inspect_standalone_repo(vbc_repo, org="intenteco", require_ktx2=False)
        expect_true(
            vbc_rep["vibe_authentic"] is False
            and "missing_source_actuation_vibe_unverified_vbc" in vbc_rep["violations"]
            and any("vbc_bad_magic" in v for v in vbc_rep["violations"]),
            f"Expected unverified/invalid VBC failure, got {vbc_rep['violations']}",
        )
        # Valid VBC1 header still fails closed without source/actuation.vibe
        (vbc_repo / "dist/actuation.vbc").write_bytes(struct.pack("<4s5H", b"VBC1", 1, 0, 0, 0, 0))
        vbc_rep2 = inspect_standalone_repo(vbc_repo, org="intenteco", require_ktx2=False)
        expect_true(
            vbc_rep2["vibe_authentic"] is False
            and "missing_source_actuation_vibe_unverified_vbc" in vbc_rep2["violations"],
            f"Expected missing_source_actuation_vibe_unverified_vbc even with valid VBC1, got {vbc_rep2['violations']}",
        )

        # 8. Negative Tamper F: Un-migrated manifest namespace -> MUST exit non-zero.
        bad_manifest = tmp / "legacy.q42.yaml"
        bad_manifest.write_text('"@context":\n  "@vocab": "https://qualiadb.org/schema/q42#"\n', encoding="utf-8")
        r_bad_ns = subprocess.run(
            [sys.executable, "-B", str(script_path), "--inspect-file", str(bad_manifest)],
            capture_output=True,
            text=True,
        )
        expect_true(r_bad_ns.returncode != 0, "Legacy namespace manifest must exit non-zero")
        expect_true("legacy_unmigrated_namespace" in (r_bad_ns.stdout + r_bad_ns.stderr), "Expected legacy_unmigrated_namespace")

        # 9. Negative Tamper G: Corrupted boot cartridge SHA-256 -> MUST exit non-zero.
        orig_cart = (website_root / "data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml").read_text(
            encoding="utf-8"
        )
        tampered_cart = tmp / "tampered-cartridge.q42.yaml"
        tampered_text, n_repl = re.subn(r"\b[0-9a-f]{64}\b", "f" * 64, orig_cart, count=1)
        expect_true(n_repl == 1, "Expected at least one 64-hex SHA-256 in boot cartridge to tamper")
        tampered_cart.write_text(tampered_text, encoding="utf-8")
        r_bad_cart = subprocess.run(
            [
                sys.executable,
                "-B",
                str(script_path),
                "--website-root",
                str(website_root),
                "--cartridge",
                str(tampered_cart),
            ],
            capture_output=True,
            text=True,
        )
        expect_true(r_bad_cart.returncode != 0, "Tampered boot cartridge SHA-256 must exit non-zero")
        expect_true("cartridge_sha256_mismatch" in (r_bad_cart.stdout + r_bad_cart.stderr), "Expected cartridge_sha256_mismatch")

        # 10. Verify TODO markdown regeneration strictly binds [x] to on-disk machine JSON receipts (ENF-10).
        todo_src = website_root / "docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md"
        if todo_src.is_file():
            fake_ws = tmp / "ws"
            (fake_ws / "docs").mkdir(parents=True)
            (fake_ws / "receipts").mkdir(parents=True)
            fake_wasm_dir = fake_ws / "site/pkg/native-world"
            fake_wasm_dir.mkdir(parents=True)
            fake_wasm = fake_wasm_dir / "webizen_world_bg.wasm"
            fake_wasm.write_bytes(b"\x00asm\x01\x00\x00\x00")
            fake_wasm_sha = sha256_file(fake_wasm)
            todo_copy = fake_ws / "docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md"
            shutil.copy2(todo_src, todo_copy)
            rec_file = fake_ws / "receipts/corpus-receipt.json"
            incomplete_receipt = {
                "schema": RECEIPT_SCHEMA,
                "gate_passed": False,
                "track_b_corpus_complete": False,
                "wasm_sha256": fake_wasm_sha,
                "summary": {"violations_count": 1},
                "violations": ["repo(intenteco/acacia-dealbata):missing_source_custodianship_n3"],
                "repositories": [
                    {
                        "org": "intenteco",
                        "slug": "cotter-bend-river",
                        "all_gates_passed": True,
                        "gates": {"G": True, "A": True, "B": True, "S": True, "C": True, "H": True},
                    }
                ],
            }
            incomplete_receipt["receipt_sha256"] = sha256_bytes(
                json.dumps(incomplete_receipt, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
            )
            rec_file.write_text(json.dumps(incomplete_receipt, indent=2, ensure_ascii=False), encoding="utf-8")
            stats_inc = regenerate_migration_todo_markdown(todo_copy, rec_file)
            expect_true(stats_inc["checked_rows"] == 0, f"Incomplete receipt must check 0 rows, got {stats_inc}")
            expect_true(stats_inc["unchecked_rows"] >= 269, f"Expected >= 269 unchecked rows, got {stats_inc}")
            sha_lines_after_inc = [
                ln for ln in todo_copy.read_text(encoding="utf-8").splitlines()
                if ln.startswith("- **Verified Corpus Receipt SHA-256:**")
            ]
            expect_true(
                len(sha_lines_after_inc) == 1,
                f"Expected exactly 1 Verified Corpus Receipt SHA-256 line, got {len(sha_lines_after_inc)}",
            )

            complete_receipt = {
                "schema": RECEIPT_SCHEMA,
                "gate_passed": True,
                "track_b_corpus_complete": True,
                "wasm_sha256": fake_wasm_sha,
                "summary": {"violations_count": 0},
                "violations": [],
                "repositories": [
                    {
                        "org": "intenteco",
                        "slug": "cotter-bend-river",
                        "all_gates_passed": True,
                        "gates": {"G": True, "A": True, "B": True, "S": True, "C": True, "H": True},
                    }
                ],
            }
            complete_receipt["receipt_sha256"] = sha256_bytes(
                json.dumps(complete_receipt, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
            )
            rec_file.write_text(json.dumps(complete_receipt, indent=2, ensure_ascii=False), encoding="utf-8")
            stats = regenerate_migration_todo_markdown(todo_copy, rec_file)
            expect_true(stats["checked_rows"] == 1, f"Expected exactly 1 checked row, got {stats}")
            expect_true(stats["unchecked_rows"] >= 268, f"Expected >= 268 honest unchecked rows, got {stats}")
            sha_lines_after_cmp = [
                ln for ln in todo_copy.read_text(encoding="utf-8").splitlines()
                if ln.startswith("- **Verified Corpus Receipt SHA-256:**")
            ]
            expect_true(
                len(sha_lines_after_cmp) == 1,
                f"Expected exactly 1 Verified Corpus Receipt SHA-256 line after repeat regen, got {len(sha_lines_after_cmp)}",
            )

            import importlib.util

            amg_spec = importlib.util.spec_from_file_location(
                "anti_mock_gate", website_root / "tooling/ci/anti_mock_gate.py"
            )
            amg = importlib.util.module_from_spec(amg_spec)
            assert amg_spec is not None and amg_spec.loader is not None
            amg_spec.loader.exec_module(amg)
            todo_errs = amg.audit_migration_todo_checkboxes(fake_ws)
            expect_true(todo_errs == [], f"ENF-10 receipt link audit failed: {todo_errs}")

    print(
        json.dumps(
            {
                "status": "PASS",
                "mode": "self-test",
                "assertions_passed": assertions_passed,
                "in_repo_manifests_verified": pos_receipt["summary"]["manifests_valid"],
                "cartridge_verified_on_disk": pos_receipt["summary"]["cartridge_items_verified_on_disk"],
            },
            ensure_ascii=False,
        )
    )
    return 0


def _inspect_single_file(path: Path, *, require_ktx2: bool, static_geomorphic: bool | None) -> int:
    if not path.is_file():
        print(json.dumps({"valid": False, "violations": [f"file_not_found:{path}"]}), file=sys.stderr)
        return 1
    lower = path.name.lower()
    if lower.endswith(".10d"):
        rep = inspect_10d_bytes(path.read_bytes(), label=path.as_posix(), is_static_geomorphic=static_geomorphic)
    elif lower.endswith(".hmc"):
        rep = inspect_hmc_bytes(
            path.read_bytes(),
            label=path.as_posix(),
            is_static_geomorphic=static_geomorphic,
            require_ktx2=require_ktx2,
        )
    elif lower.endswith((".yaml", ".yml", ".n3", ".ttl")):
        rep = validate_manifest_file(path)
    else:
        print(json.dumps({"valid": False, "violations": [f"unsupported_file_extension:{path.name}"]}), file=sys.stderr)
        return 1
    print(json.dumps(rep, indent=2, ensure_ascii=False))
    return 0 if rep.get("valid") else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--website-root", type=Path, default=DEFAULT_WEBSITE_ROOT)
    parser.add_argument("--intenteco-root", type=Path, default=None)
    parser.add_argument("--poiesis-root", type=Path, default=None)
    parser.add_argument("--cartridge", type=Path, default=None)
    parser.add_argument("--inspect-file", type=Path, default=None, help="Inspect a single .hmc, .10d, or .q42.yaml file")
    parser.add_argument("--static-geomorphic", action="store_true", help="Force static terrain/river SKL2 rejection on --inspect-file")
    parser.add_argument("--scan-external-repos", action="store_true", help="Scan mounted sibling intenteco/ and poiesis/ standalone repos")
    parser.add_argument("--require-all-external", action="store_true", help="Fail closed if any external boot-cartridge repo is unmounted")
    parser.add_argument("--require-ktx2", action="store_true", help="Require cooked KTX2 mip pyramids for all material textures in .hmc")
    parser.add_argument("--receipt-out", type=Path, default=None, help="Write structured JSON verification receipt")
    parser.add_argument("--regenerate-todo", type=Path, default=None, help="Update MASTER-HMC-AND-WORLD-MIGRATION-TODO.md strictly from --receipt-out / --from-receipt")
    parser.add_argument("--from-receipt", type=Path, default=None, help="Existing machine JSON receipt for --regenerate-todo")
    parser.add_argument("--self-test", action="store_true", help="Run positive in-repo fixture checks and negative tamper tests")
    args = parser.parse_args(argv)

    if args.self_test:
        return run_self_test(args.website_root.resolve())

    if args.inspect_file is not None:
        static_flag = True if args.static_geomorphic else None
        return _inspect_single_file(
            args.inspect_file.resolve(),
            require_ktx2=args.require_ktx2,
            static_geomorphic=static_flag,
        )

    if args.regenerate_todo is not None and args.from_receipt is not None and args.receipt_out is None:
        stats = regenerate_migration_todo_markdown(args.regenerate_todo, args.from_receipt)
        print(json.dumps({"status": "OK", **stats}, ensure_ascii=False))
        return 0

    receipt = verify_workspace_corpus(
        args.website_root,
        intenteco_root=args.intenteco_root,
        poiesis_root=args.poiesis_root,
        cartridge_path=args.cartridge,
        scan_external_repos=args.scan_external_repos,
        require_all_external=args.require_all_external,
        require_ktx2=args.require_ktx2,
    )
    if args.receipt_out is not None:
        args.receipt_out.parent.mkdir(parents=True, exist_ok=True)
        args.receipt_out.write_text(json.dumps(receipt, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        if args.regenerate_todo is not None:
            regenerate_migration_todo_markdown(args.regenerate_todo, args.receipt_out)

    print(json.dumps(receipt, indent=2, ensure_ascii=False))
    return 0 if receipt["gate_passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
