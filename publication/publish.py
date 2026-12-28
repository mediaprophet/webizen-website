#!/usr/bin/env python3
# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Publish authored public entities through the real QualiaDB Q42 codec, gated fail-closed on:
1. `synth qprod` Stage-9 (`qprod.stage9-release-receipt/v1.9`) 4 KB-aligned `QBDL` v1 Chronicle receipt
   with full-field canonical `receipt_sha256` verification
2. `synth-p64-forge` FIPS 204 `ML-DSA-65`-signed (`1,952`B PK + `3,309`B signature) 4-view parity receipt
3. `h6-master-export` ITU-R BT.1702 / `OUT-05` Harding `< 3.0 Hz` photosensitive safety receipt
   cross-bound to `stage9_seal.hmc_sha256`
4. `tooling/ci/verify_corpus_hmc.py` machine corpus & boot-cartridge verification pass (`REQ-GOV-04`, `ENF-10`).
"""
from __future__ import annotations

import argparse
import hashlib
import html
import importlib.util
import json
import math
import re
import subprocess
import sys
import tempfile
import uuid
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
BASE = "https://webizen.au/"
W = BASE + "world/"
R = BASE + "relation/"
M = BASE + "module/"
P = BASE + "purpose/"
J = BASE + "journey/"
JOURNEY_FIELDS = (
    "id",
    "title",
    "month_bands",
    "relative_order",
    "stay_band",
    "artistic_palette",
    "landscape_copy",
)

QPROD_STAGE9_RELEASE_RECEIPT_SCHEMA = "qprod.stage9-release-receipt/v1.9"
PARITY_REPORT_MLDSA_CTX = b"synth-p64-forge/parity-report/v1"
HARDING_STRICT_CEILING_HZ = 3.0
PARITY_MIN_SILHOUETTE_IOU_BPS = 9_200
PARITY_MIN_DEPTH_IOU_BPS = 9_200
PARITY_MIN_MS_SSIM_BPS = 8_800
ORDERED_PARITY_VIEWS = ("FrontElevation", "Isometric34", "OrthoTopDown", "HeroCloseUp")
REQUIRED_PARITY_VIEWS = frozenset(ORDERED_PARITY_VIEWS)
_HEX64_RE = re.compile(r"^[0-9a-fA-F]{64}$")

# --- Pure-stdlib NIST FIPS 204 ML-DSA-65 (q=8380417, k=6, l=5, PK=1952B, SIG=3309B) ---
_MLDSA_Q = 8_380_417
_MLDSA_D = 13
_MLDSA_K = 6
_MLDSA_L = 5
_MLDSA_ETA = 4
_MLDSA_TAU = 49
_MLDSA_BETA = 196
_MLDSA_GAMMA1 = 1 << 19
_MLDSA_GAMMA2 = (_MLDSA_Q - 1) // 32
_MLDSA_OMEGA = 55
_MLDSA_CTILDE_BYTES = 48
ML_DSA_65_PK_LEN = 1_952
ML_DSA_65_SK_LEN = 4_032
ML_DSA_65_SIG_LEN = 3_309


def _bitrev8(x: int) -> int:
    r = 0
    for _ in range(8):
        r = (r << 1) | (x & 1)
        x >>= 1
    return r


_MLDSA_ZETAS = [pow(1753, _bitrev8(i), _MLDSA_Q) for i in range(256)]
_MLDSA_INV_256 = pow(256, _MLDSA_Q - 2, _MLDSA_Q)


def _mldsa_ntt(a: list[int]) -> list[int]:
    w = list(a)
    m, length = 0, 128
    while length >= 1:
        start = 0
        while start < 256:
            m += 1
            z = _MLDSA_ZETAS[m]
            for j in range(start, start + length):
                t = (z * w[j + length]) % _MLDSA_Q
                w[j + length] = (w[j] - t) % _MLDSA_Q
                w[j] = (w[j] + t) % _MLDSA_Q
            start += 2 * length
        length >>= 1
    return w


def _mldsa_inv_ntt(a: list[int]) -> list[int]:
    w = list(a)
    m, length = 256, 1
    while length < 256:
        start = 0
        while start < 256:
            m -= 1
            z = -_MLDSA_ZETAS[m] % _MLDSA_Q
            for j in range(start, start + length):
                t = w[j]
                w[j] = (t + w[j + length]) % _MLDSA_Q
                w[j + length] = (z * (t - w[j + length])) % _MLDSA_Q
            start += 2 * length
        length <<= 1
    return [(x * _MLDSA_INV_256) % _MLDSA_Q for x in w]


def _poly_add(a: list[int], b: list[int]) -> list[int]:
    return [(x + y) % _MLDSA_Q for x, y in zip(a, b)]


def _poly_sub(a: list[int], b: list[int]) -> list[int]:
    return [(x - y) % _MLDSA_Q for x, y in zip(a, b)]


def _poly_pw(a: list[int], b: list[int]) -> list[int]:
    return [(x * y) % _MLDSA_Q for x, y in zip(a, b)]


def _mod_pm(r: int, alpha: int) -> int:
    r %= alpha
    return r - alpha if r > alpha // 2 else r


def _power2round(r: int) -> tuple[int, int]:
    rp = r % _MLDSA_Q
    r0 = _mod_pm(rp, 1 << _MLDSA_D)
    return (rp - r0) >> _MLDSA_D, r0


def _decompose(r: int) -> tuple[int, int]:
    rp = r % _MLDSA_Q
    r0 = _mod_pm(rp, 2 * _MLDSA_GAMMA2)
    if rp - r0 == _MLDSA_Q - 1:
        return 0, r0 - 1
    return (rp - r0) // (2 * _MLDSA_GAMMA2), r0


def _use_hint(h: int, r: int) -> int:
    m = (_MLDSA_Q - 1) // (2 * _MLDSA_GAMMA2)
    r1, r0 = _decompose(r)
    if h == 0:
        return r1
    return (r1 + 1) % m if r0 > 0 else (r1 - 1) % m


def _simple_bit_pack(w: list[int], bits: int) -> bytes:
    acc, shift = 0, 0
    out = bytearray()
    for coeff in w:
        acc |= coeff << shift
        shift += bits
        while shift >= 8:
            out.append(acc & 0xFF)
            acc >>= 8
            shift -= 8
    if shift > 0:
        out.append(acc & 0xFF)
    return bytes(out)


def _simple_bit_unpack(buf: bytes, bits: int) -> list[int]:
    acc = int.from_bytes(buf, "little")
    mask = (1 << bits) - 1
    return [(acc >> (i * bits)) & mask for i in range(256)]


def _bit_pack(w: list[int], a: int, b: int) -> bytes:
    return _simple_bit_pack([b - c for c in w], (a + b).bit_length())


def _bit_unpack(buf: bytes, a: int, b: int) -> list[int]:
    vals = _simple_bit_unpack(buf, (a + b).bit_length())
    out = [b - v for v in vals]
    if any(c < -a or c > b for c in out):
        raise ValueError("ML-DSA-65 coefficient out of range")
    return out


def _expand_a(rho: bytes) -> list[list[list[int]]]:
    mat: list[list[list[int]]] = []
    for r in range(_MLDSA_K):
        row: list[list[int]] = []
        for s in range(_MLDSA_L):
            stream = hashlib.shake_128(rho + bytes([s, r])).digest(960)
            coeffs: list[int] = []
            pos = 0
            while len(coeffs) < 256:
                if pos + 3 > len(stream):
                    stream = hashlib.shake_128(rho + bytes([s, r])).digest(len(stream) + 480)
                z = stream[pos] | (stream[pos + 1] << 8) | ((stream[pos + 2] & 0x7F) << 16)
                pos += 3
                if z < _MLDSA_Q:
                    coeffs.append(z)
            row.append(coeffs)
        mat.append(row)
    return mat


def _sample_in_ball(c_tilde: bytes) -> list[int]:
    stream = hashlib.shake_256(c_tilde).digest(272)
    signs = int.from_bytes(stream[:8], "little")
    pos = 8
    c = [0] * 256
    for i in range(256 - _MLDSA_TAU, 256):
        while True:
            if pos >= len(stream):
                stream = hashlib.shake_256(c_tilde).digest(len(stream) + 136)
            j = stream[pos]
            pos += 1
            if j <= i:
                break
        c[i] = c[j]
        c[j] = (_MLDSA_Q - 1) if (signs & 1) else 1
        signs >>= 1
    return c


def _sig_decode_65(sig: bytes) -> tuple[bytes, list[list[int]], list[list[int]]]:
    if len(sig) != ML_DSA_65_SIG_LEN:
        raise ValueError("invalid ML-DSA-65 signature length")
    c_tilde = sig[:_MLDSA_CTILDE_BYTES]
    off = _MLDSA_CTILDE_BYTES
    z = [
        _bit_unpack(sig[off + i * 640 : off + (i + 1) * 640], _MLDSA_GAMMA1 - 1, _MLDSA_GAMMA1)
        for i in range(_MLDSA_L)
    ]
    y = sig[off + _MLDSA_L * 640 :]
    h = [[0] * 256 for _ in range(_MLDSA_K)]
    idx = 0
    for i in range(_MLDSA_K):
        end = y[_MLDSA_OMEGA + i]
        if end < idx or end > _MLDSA_OMEGA:
            raise ValueError("malformed ML-DSA-65 hint count")
        for j in range(idx, end):
            if j > idx and y[j] <= y[j - 1]:
                raise ValueError("unsorted ML-DSA-65 hint indices")
            h[i][y[j]] = 1
        idx = end
    if any(y[j] != 0 for j in range(idx, _MLDSA_OMEGA)):
        raise ValueError("nonzero ML-DSA-65 hint padding")
    return c_tilde, z, h


def verify_mldsa65_with_context(pk: bytes, message: bytes, ctx: bytes, sig: bytes) -> bool:
    """Pure NIST FIPS 204 Algorithm 3 (`ML-DSA-65.Verify`) cryptographic verification."""
    if len(pk) != ML_DSA_65_PK_LEN or len(sig) != ML_DSA_65_SIG_LEN or len(ctx) > 255:
        return False
    m_prime = bytes([0, len(ctx)]) + ctx + message
    try:
        rho = pk[:32]
        t1 = [_simple_bit_unpack(pk[32 + i * 320 : 32 + (i + 1) * 320], 10) for i in range(_MLDSA_K)]
        c_tilde, z_signed, h = _sig_decode_65(sig)
    except ValueError:
        return False
    if any(abs(c) >= _MLDSA_GAMMA1 - _MLDSA_BETA for poly in z_signed for c in poly):
        return False
    if sum(sum(row) for row in h) > _MLDSA_OMEGA:
        return False
    a_hat = _expand_a(rho)
    tr = hashlib.shake_256(pk).digest(64)
    mu = hashlib.shake_256(tr + m_prime).digest(64)
    c_hat = _mldsa_ntt(_sample_in_ball(c_tilde))
    z_hat = [_mldsa_ntt([c % _MLDSA_Q for c in poly]) for poly in z_signed]
    w1_enc = bytearray()
    for i in range(_MLDSA_K):
        az = [0] * 256
        for j in range(_MLDSA_L):
            az = _poly_add(az, _poly_pw(a_hat[i][j], z_hat[j]))
        t1_scaled = _mldsa_ntt([(c << _MLDSA_D) % _MLDSA_Q for c in t1[i]])
        w_approx = _mldsa_inv_ntt(_poly_sub(az, _poly_pw(c_hat, t1_scaled)))
        w1_enc.extend(_simple_bit_pack([_use_hint(h[i][idx], w_approx[idx]) for idx in range(256)], 4))
    return c_tilde == hashlib.shake_256(mu + bytes(w1_enc)).digest(_MLDSA_CTILDE_BYTES)


def _keygen_and_sign_mldsa65_deterministic(xi: bytes, message: bytes, ctx: bytes) -> tuple[bytes, bytes]:
    """Deterministic NIST FIPS 204 `ML-DSA-65` keygen + sign used strictly by `--self-test`."""
    assert len(xi) == 32 and len(ctx) <= 255
    expanded = hashlib.shake_256(xi + bytes([_MLDSA_K, _MLDSA_L])).digest(128)
    rho, rho_p, k_seed = expanded[:32], expanded[32:96], expanded[96:128]
    a_hat = _expand_a(rho)

    def rej_eta(nonce: int) -> list[int]:
        st = hashlib.shake_256(rho_p + nonce.to_bytes(2, "little")).digest(680)
        out: list[int] = []
        p = 0
        while len(out) < 256:
            if p >= len(st):
                st = hashlib.shake_256(rho_p + nonce.to_bytes(2, "little")).digest(len(st) + 340)
            b = st[p]
            p += 1
            for z in (b & 0x0F, b >> 4):
                if z < 9 and len(out) < 256:
                    out.append((_MLDSA_ETA - z) % _MLDSA_Q)
        return out

    s1 = [rej_eta(r) for r in range(_MLDSA_L)]
    s2 = [rej_eta(_MLDSA_L + r) for r in range(_MLDSA_K)]
    s1_hat = [_mldsa_ntt(p) for p in s1]
    s2_hat = [_mldsa_ntt(p) for p in s2]
    t1, t0 = [], []
    for i in range(_MLDSA_K):
        acc = [0] * 256
        for j in range(_MLDSA_L):
            acc = _poly_add(acc, _poly_pw(a_hat[i][j], s1_hat[j]))
        ti = _poly_add(_mldsa_inv_ntt(acc), s2[i])
        prs = [_power2round(c) for c in ti]
        t1.append([x[0] for x in prs])
        t0.append([x[1] % _MLDSA_Q for x in prs])
    t0_hat = [_mldsa_ntt(p) for p in t0]
    pk = rho + b"".join(_simple_bit_pack(p, 10) for p in t1)
    tr = hashlib.shake_256(pk).digest(64)
    m_prime = bytes([0, len(ctx)]) + ctx + message
    mu = hashlib.shake_256(tr + m_prime).digest(64)
    rho_pp = hashlib.shake_256(k_seed + (b"\x00" * 32) + mu).digest(64)
    kappa = 0
    as_signed = lambda c: c - _MLDSA_Q if c > _MLDSA_Q // 2 else c
    while True:
        y = [
            [
                c % _MLDSA_Q
                for c in _bit_unpack(
                    hashlib.shake_256(rho_pp + (kappa + r).to_bytes(2, "little")).digest(640),
                    _MLDSA_GAMMA1 - 1,
                    _MLDSA_GAMMA1,
                )
            ]
            for r in range(_MLDSA_L)
        ]
        kappa += _MLDSA_L
        y_hat = [_mldsa_ntt(p) for p in y]
        w, w1_enc = [], bytearray()
        for i in range(_MLDSA_K):
            acc = [0] * 256
            for j in range(_MLDSA_L):
                acc = _poly_add(acc, _poly_pw(a_hat[i][j], y_hat[j]))
            wi = _mldsa_inv_ntt(acc)
            w.append(wi)
            w1_enc.extend(_simple_bit_pack([_decompose(c)[0] for c in wi], 4))
        c_tilde = hashlib.shake_256(mu + bytes(w1_enc)).digest(_MLDSA_CTILDE_BYTES)
        c_hat = _mldsa_ntt(_sample_in_ball(c_tilde))
        cs1 = [_mldsa_inv_ntt(_poly_pw(c_hat, s1_hat[j])) for j in range(_MLDSA_L)]
        z_s = [[as_signed((y[j][idx] + cs1[j][idx]) % _MLDSA_Q) for idx in range(256)] for j in range(_MLDSA_L)]
        if any(abs(c) >= _MLDSA_GAMMA1 - _MLDSA_BETA for p in z_s for c in p):
            continue
        cs2 = [_mldsa_inv_ntt(_poly_pw(c_hat, s2_hat[i])) for i in range(_MLDSA_K)]
        if any(abs(_decompose((w[i][idx] - cs2[i][idx]) % _MLDSA_Q)[1]) >= _MLDSA_GAMMA2 - _MLDSA_BETA for i in range(_MLDSA_K) for idx in range(256)):
            continue
        ct0 = [_mldsa_inv_ntt(_poly_pw(c_hat, t0_hat[i])) for i in range(_MLDSA_K)]
        if any(abs(as_signed(c)) >= _MLDSA_GAMMA2 for p in ct0 for c in p):
            continue
        h_idx_rows: list[list[int]] = []
        total_h = 0
        for i in range(_MLDSA_K):
            row_h = []
            for idx in range(256):
                base = (w[i][idx] - cs2[i][idx] + ct0[i][idx]) % _MLDSA_Q
                if _decompose(base)[0] != _decompose((base - ct0[i][idx]) % _MLDSA_Q)[0]:
                    row_h.append(idx)
            total_h += len(row_h)
            h_idx_rows.append(row_h)
        if total_h > _MLDSA_OMEGA:
            continue
        sig_out = bytearray(c_tilde)
        for p in z_s:
            sig_out.extend(_bit_pack(p, _MLDSA_GAMMA1 - 1, _MLDSA_GAMMA1))
        h_buf = bytearray(_MLDSA_OMEGA + _MLDSA_K)
        pos = 0
        for i, row_h in enumerate(h_idx_rows):
            for idx in row_h:
                h_buf[pos] = idx
                pos += 1
            h_buf[_MLDSA_OMEGA + i] = pos
        sig_out.extend(h_buf)
        return pk, bytes(sig_out)


def _parse_exact_nonzero_bytes(val: Any, expected_len: int, label: str) -> bytes:
    if isinstance(val, str):
        s = val.strip()
        if len(s) != expected_len * 2:
            raise ValueError(f"{label}: expected {expected_len * 2}-char hex ({expected_len} bytes), got {len(s)}")
        try:
            raw = bytes.fromhex(s)
        except ValueError as exc:
            raise ValueError(f"{label}: invalid hex string") from exc
    elif isinstance(val, list) and len(val) == expected_len and all(type(b) is int and 0 <= b <= 255 for b in val):
        raw = bytes(val)
    else:
        raise ValueError(f"{label}: expected {expected_len * 2}-char hex or {expected_len}-byte array")
    if all(b == 0 for b in raw):
        raise ValueError(f"{label}: all-zero byte buffer is forbidden")
    return raw


def _parse_nonzero_sha256(val: Any, label: str) -> str:
    return _parse_exact_nonzero_bytes(val, 32, label).hex()


def _load_json_object(path: Path, gate_name: str) -> tuple[dict[str, Any], str]:
    if not path.is_file():
        raise RuntimeError(f"Fail-closed gate '{gate_name}' missing required receipt file: {path}")
    raw = path.read_bytes()
    sha = hashlib.sha256(raw).hexdigest()
    try:
        obj = json.loads(raw.decode("utf-8"))
    except Exception as exc:
        raise RuntimeError(f"Fail-closed gate '{gate_name}' invalid JSON in {path}: {exc}") from exc
    if not isinstance(obj, dict):
        raise RuntimeError(f"Fail-closed gate '{gate_name}' expected JSON object in {path}")
    return obj, sha


def build_canonical_parity_signing_bytes(
    source_sha: str,
    vibe_sha: str,
    views_sha: str,
    issuer_pk_digest: str,
    views_by_name: dict[str, dict[str, Any]],
) -> bytes:
    """Exact canonical UTF-8 JSON bytes signed under `PARITY_REPORT_MLDSA_CTX` (matches Rust byte-for-byte)."""
    ordered_views = [
        {
            "cand_foreground_pixels": views_by_name[vname]["cand_foreground_pixels"],
            "depth_iou_bps": views_by_name[vname]["depth_iou_bps"],
            "inverted_normal_pixels": views_by_name[vname]["inverted_normal_pixels"],
            "ms_ssim_bps": views_by_name[vname]["ms_ssim_bps"],
            "passed": True,
            "ref_foreground_pixels": views_by_name[vname]["ref_foreground_pixels"],
            "silhouette_iou_bps": views_by_name[vname]["silhouette_iou_bps"],
            "view": vname,
        }
        for vname in ORDERED_PARITY_VIEWS
    ]
    payload = {
        "issuer_pk_digest": issuer_pk_digest,
        "rendered_views_sha256": views_sha,
        "report": {
            "all_passed": True,
            "thermal_sanity_passed": True,
            "views": ordered_views,
        },
        "source_scene_sha256": source_sha,
        "vibescript_sha256": vibe_sha,
    }
    return json.dumps(payload, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def compute_release_receipt_digest(obj: dict[str, Any]) -> str:
    """Recompute the full-field canonical SHA-256 of a `qprod.stage9-release-receipt/v1.9` envelope."""
    seal = obj["stage9_seal"]
    parity = obj["four_view_parity"]
    harding = obj["harding_safety"]
    canonical_map = {
        "acceptance_digest_sha256": str(obj["acceptance_digest_sha256"]),
        "acceptance_passed": bool(obj["acceptance_passed"]),
        "art_approval": str(obj["art_approval"]),
        "chronicle_did": str(obj["chronicle_did"]),
        "current_stage": str(obj["current_stage"]),
        "harding_ceiling_hz": f"{float(harding['ceiling_hz']):.6f}",
        "harding_fps": f"{float(harding['fps']):.6f}",
        "harding_frame_count": int(harding["frame_count"]),
        "harding_general_flashes_peak_per_sec": f"{float(harding['general_flashes_peak_per_sec']):.6f}",
        "harding_master_sha256_hex": str(harding["master_sha256_hex"]),
        "harding_passed": bool(harding["passed"]),
        "harding_receipt_sha256": str(harding["harding_receipt_sha256"]),
        "harding_red_flashes_peak_per_sec": f"{float(harding['red_flashes_peak_per_sec']):.6f}",
        "parity_all_passed": bool(parity["all_passed"]),
        "parity_issuer_pk_digest": str(parity["issuer_pk_digest"]),
        "parity_min_depth_iou_bps": int(parity["min_depth_iou_bps"]),
        "parity_min_ms_ssim_bps": int(parity["min_ms_ssim_bps"]),
        "parity_min_silhouette_iou_bps": int(parity["min_silhouette_iou_bps"]),
        "parity_mldsa65_signed": bool(parity["mldsa65_signed"]),
        "parity_receipt_sha256": str(parity["parity_receipt_sha256"]),
        "parity_rendered_views_sha256": str(parity["rendered_views_sha256"]),
        "parity_source_scene_sha256": str(parity["source_scene_sha256"]),
        "parity_thermal_sanity_passed": bool(parity["thermal_sanity_passed"]),
        "parity_total_inverted_normal_pixels": int(parity["total_inverted_normal_pixels"]),
        "parity_vibescript_sha256": str(parity["vibescript_sha256"]),
        "parity_view_count": int(parity["view_count"]),
        "schema": QPROD_STAGE9_RELEASE_RECEIPT_SCHEMA,
        "stage9_entity_count": int(seal["entity_count"]),
        "stage9_hmc_sha256": str(seal["hmc_sha256"]),
        "stage9_maturity_tier": str(seal["maturity_tier"]),
        "stage9_page_aligned_4096": bool(seal["page_aligned_4096"]),
        "stage9_stage": str(seal["stage"]),
        "stage9_tier_chunk_count": int(seal["tier_chunk_count"]),
        "stage9_total_bundle_bytes": int(seal["total_bundle_bytes"]),
        "title": str(obj["title"]),
    }
    encoded = json.dumps(canonical_map, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return hashlib.sha256(encoded).hexdigest()


def verify_qprod_stage9_receipt(path: Path) -> dict[str, Any]:
    """Fail-closed gate 1: `synth qprod` `qprod.stage9-release-receipt/v1.9` pass + digest recomputation."""
    obj, file_sha = _load_json_object(path, "synth-qprod-stage9")
    if obj.get("safeguard_halt_reason") not in (None, ""):
        raise RuntimeError("synth qprod receipt rejected: safeguard_halt_reason is active")
    if obj.get("schema") != QPROD_STAGE9_RELEASE_RECEIPT_SCHEMA:
        raise RuntimeError(
            f"synth qprod receipt rejected: bare seal_report is forbidden; required schema '{QPROD_STAGE9_RELEASE_RECEIPT_SCHEMA}', got {obj.get('schema')!r}"
        )
    if obj.get("gate_passed") is not True or obj.get("acceptance_passed") is not True:
        raise RuntimeError("synth qprod Stage-9 release receipt reports gate_passed/acceptance_passed != True")
    if obj.get("current_stage") != "STAGE-9:SEAL-STREAM":
        raise RuntimeError(f"synth qprod receipt not at STAGE-9:SEAL-STREAM: {obj.get('current_stage')!r}")
    if not isinstance(obj.get("title"), str) or not obj["title"].strip():
        raise RuntimeError("synth qprod Stage-9 release receipt missing non-empty title")
    _parse_nonzero_sha256(obj.get("acceptance_digest_sha256"), "acceptance_digest_sha256")
    claimed_receipt_sha = _parse_nonzero_sha256(obj.get("receipt_sha256"), "receipt_sha256")

    seal = obj.get("stage9_seal")
    parity = obj.get("four_view_parity")
    harding = obj.get("harding_safety")
    if not isinstance(seal, dict) or not isinstance(parity, dict) or not isinstance(harding, dict):
        raise RuntimeError("synth qprod Stage-9 release receipt missing stage9_seal/four_view_parity/harding_safety")

    if seal.get("stage") != "STAGE-9:SEAL-STREAM" or seal.get("page_aligned_4096") is not True:
        raise RuntimeError("synth qprod Stage-9 receipt failed STAGE-9:SEAL-STREAM 4096-byte QBDL v1 requirement")
    hmc_sha = _parse_nonzero_sha256(seal.get("hmc_sha256"), "stage9_seal.hmc_sha256")
    total_bytes = seal.get("total_bundle_bytes")
    if type(total_bytes) is not int or total_bytes <= 0:
        raise RuntimeError("synth qprod Stage-9 receipt requires total_bundle_bytes > 0")
    did = str(seal.get("chronicle_did") or obj.get("chronicle_did") or "").strip()
    if not did:
        raise RuntimeError("synth qprod Stage-9 receipt missing chronicle_did")

    if parity.get("mldsa65_signed") is not True:
        raise RuntimeError("synth qprod Stage-9 receipt four_view_parity.mldsa65_signed must be True")
    parity_ref_sha = _parse_nonzero_sha256(parity.get("parity_receipt_sha256"), "parity_receipt_sha256")
    harding_ref_sha = _parse_nonzero_sha256(harding.get("harding_receipt_sha256"), "harding_receipt_sha256")
    harding_master_sha = _parse_nonzero_sha256(harding.get("master_sha256_hex"), "harding_safety.master_sha256_hex")
    if harding_master_sha != hmc_sha:
        raise RuntimeError(
            f"synth qprod Stage-9 receipt cross-binding mismatch: harding.master_sha256_hex ({harding_master_sha}) != stage9_seal.hmc_sha256 ({hmc_sha})"
        )

    expected_receipt_sha = compute_release_receipt_digest(obj)
    if claimed_receipt_sha != expected_receipt_sha:
        raise RuntimeError(
            f"synth qprod Stage-9 receipt_sha256 tamper/mismatch (expected {expected_receipt_sha}, got {claimed_receipt_sha})"
        )

    return {
        "gate": "synth_qprod_stage9",
        "passed": True,
        "receipt_file_sha256": file_sha,
        "receipt_sha256": claimed_receipt_sha,
        "chronicle_did": did,
        "hmc_sha256": hmc_sha,
        "parity_receipt_sha256": parity_ref_sha,
        "harding_receipt_sha256": harding_ref_sha,
        "total_bundle_bytes": total_bytes,
        "page_aligned_4096": True,
    }


def verify_p64_forge_parity_receipt(path: Path) -> dict[str, Any]:
    """Fail-closed gate 2: cryptographic FIPS 204 `ML-DSA-65` (`1,952`B PK + `3,309`B sig) 4-view parity pass."""
    obj, file_sha = _load_json_object(path, "synth-p64-forge-4view-parity")
    rep = obj.get("report")
    if not isinstance(rep, dict):
        raise RuntimeError(
            "4-view parity receipt rejected: unsigned bare ParityReport is forbidden; signed BoundParityReport with 'report', 'mldsa65_pk', and 'mldsa65_sig' is mandatory"
        )
    src_hex = _parse_nonzero_sha256(obj.get("source_scene_sha256"), "source_scene_sha256")
    vibe_hex = _parse_nonzero_sha256(obj.get("vibescript_sha256"), "vibescript_sha256")
    views_hex = _parse_nonzero_sha256(obj.get("rendered_views_sha256"), "rendered_views_sha256")
    issuer_hex = _parse_nonzero_sha256(obj.get("issuer_pk_digest"), "issuer_pk_digest")

    pk_val = obj.get("mldsa65_pk") if "mldsa65_pk" in obj else obj.get("issuer_pk_hex")
    pk_bytes = _parse_exact_nonzero_bytes(pk_val, ML_DSA_65_PK_LEN, "mldsa65_pk")
    sig_bytes = _parse_exact_nonzero_bytes(obj.get("mldsa65_sig"), ML_DSA_65_SIG_LEN, "mldsa65_sig")

    if hashlib.sha256(pk_bytes).hexdigest() != issuer_hex:
        raise RuntimeError("BoundParityReport issuer_pk_digest does not match SHA-256(mldsa65_pk)")

    if rep.get("all_passed") is not True or rep.get("thermal_sanity_passed") is not True:
        raise RuntimeError("4-view parity receipt rejected: all_passed and thermal_sanity_passed must both be True")
    views = rep.get("views")
    if not isinstance(views, list) or len(views) != 4:
        raise RuntimeError("4-view parity receipt requires exactly 4 ParityView entries")

    views_by_name: dict[str, dict[str, Any]] = {}
    min_sil, min_dep, min_ssim = 10_000, 10_000, 10_000
    for idx, v in enumerate(views):
        if not isinstance(v, dict):
            raise RuntimeError(f"4-view parity views[{idx}] must be an object")
        vname = v.get("view")
        if vname not in REQUIRED_PARITY_VIEWS or vname in views_by_name:
            raise RuntimeError(f"4-view parity invalid or duplicate view {vname!r}")
        if v.get("passed") is not True:
            raise RuntimeError(f"4-view parity view {vname} has passed != True")
        sil = v.get("silhouette_iou_bps")
        dep = v.get("depth_iou_bps")
        ssim = v.get("ms_ssim_bps")
        ref_px = v.get("ref_foreground_pixels")
        cand_px = v.get("cand_foreground_pixels")
        inv_nrm = v.get("inverted_normal_pixels")
        if not all(type(x) is int for x in (sil, dep, ssim, ref_px, cand_px, inv_nrm)):
            raise RuntimeError(f"4-view parity view {vname} contains non-integer metric fields")
        if (
            ref_px <= 0
            or cand_px <= 0
            or inv_nrm != 0
            or sil < PARITY_MIN_SILHOUETTE_IOU_BPS
            or dep < PARITY_MIN_DEPTH_IOU_BPS
            or ssim < PARITY_MIN_MS_SSIM_BPS
        ):
            raise RuntimeError(f"4-view parity view {vname} failed threshold or normal invariants")
        views_by_name[vname] = v
        min_sil = min(min_sil, sil)
        min_dep = min(min_dep, dep)
        min_ssim = min(min_ssim, ssim)

    canonical_msg = build_canonical_parity_signing_bytes(
        src_hex, vibe_hex, views_hex, issuer_hex, views_by_name
    )
    if not verify_mldsa65_with_context(pk_bytes, canonical_msg, PARITY_REPORT_MLDSA_CTX, sig_bytes):
        raise RuntimeError("FIPS 204 ML-DSA-65 cryptographic signature verification FAILED on 4-view parity receipt")

    return {
        "gate": "synth_p64_forge_4view_parity",
        "passed": True,
        "receipt_sha256": file_sha,
        "issuer_pk_digest": issuer_hex,
        "mldsa65_signed": True,
        "min_silhouette_iou_bps": min_sil,
        "min_depth_iou_bps": min_dep,
        "min_ms_ssim_bps": min_ssim,
    }


def verify_h6_harding_receipt(path: Path) -> dict[str, Any]:
    """Fail-closed gate 3: `h6-master-export` ITU-R BT.1702 / `OUT-05` Harding `< 3.0 Hz` pass."""
    obj, file_sha = _load_json_object(path, "h6-master-export-harding")
    cmaf = obj["cmaf_manifest"] if isinstance(obj.get("cmaf_manifest"), dict) else obj
    if "master_sha256_hex" not in cmaf:
        raise RuntimeError("h6-master-export Harding receipt missing required master_sha256_hex for Chronicle binding")
    master_sha = _parse_nonzero_sha256(cmaf.get("master_sha256_hex"), "master_sha256_hex")
    seam = cmaf.get("seam_report")
    if isinstance(seam, dict) and seam.get("passed") is not True:
        raise RuntimeError("h6-master-export seam_report.passed != True")
    hs = cmaf["harding_safety"] if isinstance(cmaf.get("harding_safety"), dict) else cmaf

    if hs.get("passed") is not True:
        raise RuntimeError("OUT-05 Harding photosensitive safety receipt has passed != True")
    fps = hs.get("fps")
    frames = hs.get("frame_count")
    gen_hz = hs.get("general_flashes_peak_per_sec")
    red_hz = hs.get("red_flashes_peak_per_sec")
    if type(fps) not in (int, float) or not math.isfinite(fps) or fps <= 0.0:
        raise RuntimeError(f"OUT-05 Harding receipt invalid fps: {fps!r}")
    if type(frames) is not int or frames < 2:
        raise RuntimeError(f"OUT-05 Harding receipt requires frame_count >= 2, got {frames!r}")
    for metric_name, val in (
        ("general_flashes_peak_per_sec", gen_hz),
        ("red_flashes_peak_per_sec", red_hz),
    ):
        if type(val) not in (int, float) or not math.isfinite(val) or not (0.0 <= float(val) < HARDING_STRICT_CEILING_HZ):
            raise RuntimeError(
                f"OUT-05 Harding photosensitive safety violation: {metric_name}={val!r} must be strictly < {HARDING_STRICT_CEILING_HZ} Hz"
            )
    return {
        "gate": "h6_master_export_harding_lt_3hz",
        "passed": True,
        "receipt_sha256": file_sha,
        "master_sha256_hex": master_sha,
        "fps": float(fps),
        "frame_count": frames,
        "general_flashes_peak_per_sec": float(gen_hz),
        "red_flashes_peak_per_sec": float(red_hz),
    }


def verify_corpus_hmc_gate(
    website: Path,
    out_dir: Path,
    *,
    cartridge_override: Path | None = None,
    intenteco_root: Path | None = None,
    poiesis_root: Path | None = None,
) -> dict[str, Any]:
    """Fail-closed gate 4: `tooling/ci/verify_corpus_hmc.py` machine corpus & boot-cartridge pass."""
    verifier_script = ROOT / "tooling/ci/verify_corpus_hmc.py"
    if not verifier_script.is_file():
        raise RuntimeError(f"Missing mandatory machine corpus verifier: {verifier_script}")
    out_dir.mkdir(parents=True, exist_ok=True)
    corpus_receipt_path = out_dir / "corpus-hmc-receipt.json"
    cmd = [
        sys.executable,
        str(verifier_script),
        "--website-root",
        str(website),
        "--require-all-external",
        "--receipt-out",
        str(corpus_receipt_path),
    ]
    if cartridge_override is not None:
        cmd.extend(["--cartridge", str(cartridge_override)])
    if intenteco_root is not None:
        cmd.extend(["--intenteco-root", str(intenteco_root)])
    if poiesis_root is not None:
        cmd.extend(["--poiesis-root", str(poiesis_root)])
    run = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", timeout=180)
    if run.returncode != 0:
        detail = run.stderr.strip() or run.stdout.strip() or "verify_corpus_hmc.py exited non-zero"
        raise RuntimeError(f"Machine corpus verifier gate FAILED: {detail}")
    corpus_obj, file_sha = _load_json_object(corpus_receipt_path, "verify_corpus_hmc")
    summary = corpus_obj.get("summary") or {}
    if (
        corpus_obj.get("gate_passed") is not True
        or corpus_obj.get("retired_packers_absent") is not True
        or summary.get("violations_count") != 0
        or summary.get("manifests_invalid") != 0
        or summary.get("hmc_invalid") != 0
        or summary.get("containers_10d_invalid") != 0
        or summary.get("spurious_static_skl2_count") != 0
        or summary.get("cartridge_sha256_mismatches") != 0
        or summary.get("cartridge_unmounted_external_count") != 0
    ):
        raise RuntimeError(
            f"Machine corpus verifier receipt failed release invariants: {corpus_obj.get('violations')}"
        )
    return {
        "gate": "verify_corpus_hmc",
        "passed": True,
        "receipt_sha256": file_sha,
        "manifests_valid": summary.get("manifests_valid", 0),
        "cartridge_items_verified_on_disk": summary.get("cartridge_items_verified_on_disk", 0),
    }


def verify_release_gates(
    website: Path,
    out_dir: Path,
    *,
    qprod_receipt_path: Path | None = None,
    parity_receipt_path: Path | None = None,
    harding_receipt_path: Path | None = None,
    cartridge_override: Path | None = None,
    intenteco_root: Path | None = None,
    poiesis_root: Path | None = None,
) -> dict[str, Any]:
    """Enforce all 4 fail-closed release gates (`REQ-GOV-04`) with cryptographic cross-receipt binding."""
    ev_dir = website / "publication/evidence"
    qprod_p = Path(qprod_receipt_path or (ev_dir / "qprod-stage9-receipt.json"))
    parity_p = Path(parity_receipt_path or (ev_dir / "p64-forge-4view-parity.json"))
    harding_p = Path(harding_receipt_path or (ev_dir / "h6_master.cmaf.json"))

    g_parity = verify_p64_forge_parity_receipt(parity_p)
    g_harding = verify_h6_harding_receipt(harding_p)
    g_qprod = verify_qprod_stage9_receipt(qprod_p)

    # Cross-bind Harding master_sha256_hex & individual receipt SHA-256s to the Stage-9 release receipt.
    if g_harding["master_sha256_hex"] != g_qprod["hmc_sha256"]:
        raise RuntimeError(
            f"Cross-receipt binding FAILED: Harding master_sha256_hex ({g_harding['master_sha256_hex']}) != Stage-9 hmc_sha256 ({g_qprod['hmc_sha256']})"
        )
    if g_qprod["parity_receipt_sha256"] != g_parity["receipt_sha256"]:
        raise RuntimeError(
            f"Cross-receipt binding FAILED: Stage-9 parity_receipt_sha256 ({g_qprod['parity_receipt_sha256']}) != parity file SHA-256 ({g_parity['receipt_sha256']})"
        )
    if g_qprod["harding_receipt_sha256"] != g_harding["receipt_sha256"]:
        raise RuntimeError(
            f"Cross-receipt binding FAILED: Stage-9 harding_receipt_sha256 ({g_qprod['harding_receipt_sha256']}) != Harding file SHA-256 ({g_harding['receipt_sha256']})"
        )

    g_corpus = verify_corpus_hmc_gate(
        website,
        out_dir,
        cartridge_override=cartridge_override,
        intenteco_root=intenteco_root,
        poiesis_root=poiesis_root,
    )
    return {
        "all_passed": True,
        "qprod_stage9": g_qprod,
        "p64_forge_4view_parity": g_parity,
        "h6_harding_safety": g_harding,
        "corpus_hmc_verifier": g_corpus,
    }


def validate_journey(value):
    """Accept only the reviewed, broad public projection, never raw timeline fields."""
    if not isinstance(value, dict) or set(value) != {"schema", "default_language", "method", "chapters"}:
        raise ValueError("Unknown public journey fields")
    if value["schema"] != "webizen.journey/v1" or value["default_language"] != "en-AU":
        raise ValueError("Unsupported journey version or default language")
    if not isinstance(value["method"], str) or not 1 <= len(value["method"]) <= 4000:
        raise ValueError("Journey method is required")
    chapters = value["chapters"]
    if not isinstance(chapters, list) or not 1 <= len(chapters) <= 64:
        raise ValueError("Bounded chapter list required")
    ids = set()
    orders = set()
    for c in chapters:
        if not isinstance(c, dict) or set(c) != set(JOURNEY_FIELDS):
            raise ValueError("Unknown public chapter fields; exact locations are not publishable")
        if (
            not isinstance(c["id"], str)
            or not re.fullmatch("[a-z][a-z0-9-]{0,79}", c["id"])
            or c["id"] in ids
            or c["id"] == "publication"
        ):
            raise ValueError("Invalid or duplicate chapter id")
        ids.add(c["id"])
        if type(c["relative_order"]) is not int or c["relative_order"] < 1 or c["relative_order"] in orders:
            raise ValueError("Invalid chapter order")
        orders.add(c["relative_order"])
        for key in ("title", "stay_band", "landscape_copy"):
            if not isinstance(c[key], str) or not 1 <= len(c[key]) <= 2000:
                raise ValueError("Invalid chapter text")
        months = c["month_bands"]
        palette = c["artistic_palette"]
        if (
            not isinstance(months, list)
            or not 1 <= len(months) <= 24
            or any(not isinstance(m, str) or not re.fullmatch(r"20\d{2}-(0[1-9]|1[0-2])", m) for m in months)
            or months != sorted(set(months))
        ):
            raise ValueError("Only ordered month bands are publishable")
        if (
            not isinstance(palette, list)
            or not 1 <= len(palette) <= 16
            or any(not isinstance(col, str) or not re.fullmatch("#[0-9a-fA-F]{6}", col) for col in palette)
        ):
            raise ValueError("Invalid artistic palette")
    if [c["relative_order"] for c in chapters] != list(range(1, len(chapters) + 1)):
        raise ValueError("Chapters must use contiguous reading order")
    return value


SOURCE_LINK_LABELS = {
    "/source/domains-solvers.html": "Domains & solvers",
    "/source/playground/living-world-showcase.html": "Catchment model showcase",
    "/source/graph.html": "Knowledge graph",
    "/source/agreement-instruments.html": "Agreement instruments",
    "/source/agreement-ledger.html": "Agreement ledger",
    "/source/hypermedia-studio.html": "Hypermedia studio",
    "/source/audio-showcase.html": "Audio showcase",
    "/source/emf-qac-showcase.html": "EMF & QAC showcase",
    "/source/vision-showcase.html": "Vision showcase",
    "/source/benchmark.html": "Benchmarks",
    "/source/playground/anatomy.html": "Anatomical models",
}


def render_reading_html(entities):
    def link_label(href, idx):
        if idx == 0:
            return "Explore the source demonstration"
        if href in SOURCE_LINK_LABELS:
            return SOURCE_LINK_LABELS[href]
        stem = href.rstrip("/").rsplit("/", 1)[-1].removesuffix(".html").replace("-", " ").strip()
        return stem[:1].upper() + stem[1:] if stem else "Related demonstration"

    sections = []
    for e in entities:
        links = list(dict.fromkeys(e.get("source_links", [])))
        anchors = " · ".join(
            '<a href="' + html.escape(link) + '">' + html.escape(link_label(link, i)) + "</a>"
            for i, link in enumerate(links)
        )
        links_html = "<p>" + anchors + "</p>" if anchors else ""
        sections.append(
            '<section id="'
            + html.escape(e["id"])
            + '"><h2>'
            + html.escape(e["title"])
            + "</h2><p>"
            + html.escape(e["description"])
            + "</p>"
            + links_html
            + "</section>"
        )
    return (
        '<!doctype html><html lang="en-AU"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
        "<title>Webizen — Field study publication</title>"
        "<style>body{font:18px/1.7 system-ui;max-width:850px;margin:auto;padding:2rem;color:#203c32;background:#f3efdf}section{margin:3rem 0}a{color:#15594e}</style>"
        '<main><a href="/">Return to spatial view</a><h1>Human-centric computing, shared understanding</h1>'
        + "".join(sections)
        + "</main></html>"
    )


def decoded_journey(rows):
    """Project allowlisted chapter data exclusively from real native decoded terms."""
    index = {}
    for s, p, o in rows:
        index.setdefault((s, p), []).append(o)

    def one(s, p):
        found = index.get((s, R + p), [])
        if len(found) != 1:
            raise ValueError("Missing or ambiguous journey field " + p)
        return json.loads(found[0])

    chapters = []
    linked = index.get((W + "field-studio", R + "hasChapter"), [])
    typed = {s for s, p, o in rows if p == R + "kind" and o == J + "chapter"}
    if set(linked) != typed or len(linked) != len(typed):
        raise ValueError("Journey membership mismatch")
    for uri in linked:
        if not uri.startswith(J):
            raise ValueError("Chapter must use the journey namespace")
        c = {key: one(uri, key) for key in JOURNEY_FIELDS}
        if uri != J + c["id"]:
            raise ValueError("Chapter URI does not match id")
        chapters.append(c)
    result = {key: one(J + "publication", key) for key in ("schema", "default_language", "method")}
    result["chapters"] = sorted(chapters, key=lambda c: c["relative_order"])
    return validate_journey(result)


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def save(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def native(helper, *args):
    run = subprocess.run(
        [str(helper), *map(str, args)], capture_output=True, text=True, encoding="utf-8", timeout=90
    )
    if run.returncode:
        raise RuntimeError(run.stderr.strip() or run.stdout.strip())
    return json.loads(run.stdout)


def source(path, repo, path_in_repo):
    return {"repository": repo, "revision": "content-sha256:" + digest(path), "path": path_in_repo, "sha256": digest(path)}


def publish(
    website,
    baseline,
    out,
    helper,
    journey_path=None,
    *,
    qprod_receipt_path=None,
    parity_receipt_path=None,
    harding_receipt_path=None,
    cartridge_override=None,
    intenteco_root=None,
    poiesis_root=None,
):
    website = Path(website)
    baseline = Path(baseline)
    out = Path(out)
    helper = Path(helper)
    gate_evidence = verify_release_gates(
        website,
        out,
        qprod_receipt_path=qprod_receipt_path,
        parity_receipt_path=parity_receipt_path,
        harding_receipt_path=harding_receipt_path,
        cartridge_override=cartridge_override,
        intenteco_root=intenteco_root,
        poiesis_root=poiesis_root,
    )

    world_path = website / "data/world.json"
    locale_path = website / "site/locales/en-AU.json"
    modules_path = baseline / "modules.json"
    world = json.loads(world_path.read_text(encoding="utf-8"))
    language = json.loads(locale_path.read_text(encoding="utf-8"))
    modules = json.loads(modules_path.read_text(encoding="utf-8"))["modules"]
    journey_path = Path(journey_path or website / "data/journey.json")
    journey = validate_journey(json.loads(journey_path.read_text(encoding="utf-8")))
    layout_path = website / "data/native-world-layout.json"
    vibe_path = website / "site/world/field-study.vibe"
    layout = json.loads(layout_path.read_text(encoding="utf-8"))
    if layout.get("schema") != "webizen.vibe-world-layout/v1" or layout.get("source_sha256") != digest(vibe_path):
        raise ValueError("Native Vibe layout is stale or invalid")
    placements = {p["id"]: p for p in layout["places"]}
    if set(placements) != {e["id"] for e in world["exhibits"]}:
        raise ValueError("Native Vibe layout must cover every exhibit exactly")
    if "field-studio" not in {e["id"] for e in world["exhibits"]}:
        raise ValueError("Journey requires the public field-studio exhibit")
    triples = []
    entities = []

    def fact(s, p, o):
        triples.append([s, R + p, o])

    for key in ("schema", "default_language", "method"):
        fact(J + "publication", key, canonical(journey[key]))
    for chapter in journey["chapters"]:
        uri = J + chapter["id"]
        fact(uri, "kind", J + "chapter")
        fact(W + "field-studio", "hasChapter", uri)
        for key in JOURNEY_FIELDS:
            fact(uri, key, canonical(chapter[key]))
    for e in world["exhibits"]:
        entity = {
            "id": e["id"],
            "uri": W + e["id"],
            "title": language.get(e["id"], e["id"]),
            "description": language.get(e["id"] + "Body", language.get(e["id"] + "Short", "")),
            "reading_route": "/publication/reading.html#" + e["id"],
            "source_links": ["/source/" + x for x in e["links"]],
        }
        entities.append(entity)
        fact(entity["uri"], "kind", W + e["kind"])
        fact(entity["uri"], "title", json.dumps(entity["title"], ensure_ascii=False))
        fact(entity["uri"], "description", json.dumps(entity["description"], ensure_ascii=False))
        fact(entity["uri"], "readingRoute", json.dumps(entity["reading_route"]))
        for key in ("position", "camera"):
            values = placements[e["id"]][key]
            if len(values) != 3 or any(type(v) not in (int, float) for v in values):
                raise ValueError("Invalid native camera coordinates")
            fact(entity["uri"], key, canonical(values))
            entity[key] = values
        for link in entity["source_links"]:
            fact(entity["uri"], "source", BASE.rstrip("/") + link)
    module_lookup = {m["name"].casefold(): m["id"] for m in modules}
    module_lookup.update({"hypermedia": "hypermedia", "webizen": "webizen", "web civics": "web-civics", "ecopunk": "ecopunk"})
    for e, entity in zip(world["exhibits"], entities):
        missing = [name for name in e["modules"] if name.casefold() not in module_lookup]
        if missing:
            raise ValueError("Unmapped module names: " + str(missing))
        entity["module_ids"] = [module_lookup[name.casefold()] for name in e["modules"]]
        for module_id in entity["module_ids"]:
            fact(W + e["id"], "module", M + module_id)
    for edge in world["relationships"]:
        fact(W + edge["from"], edge["kind"], W + edge["to"])
    policies = {
        "learn": ("river", "knowledge"),
        "research": ("observatory", "information"),
        "create": ("atelier", "knowledge"),
        "participate": ("commons", "socioeconomic"),
    }
    for purpose, (start, relation) in policies.items():
        fact(P + purpose, "startsAt", W + start)
        fact(P + purpose, "prefersRelation", R + relation)
    for m in modules:
        fact(M + m["id"], "kind", M + "module")
        fact(M + m["id"], "title", json.dumps(m["name"], ensure_ascii=False))
        fact(M + m["id"], "purpose", json.dumps(m["purpose"], ensure_ascii=False))
    triples = sorted({tuple(x) for x in triples})
    triples = [list(x) for x in triples]
    canonical_digest = hashlib.sha256(canonical(triples).encode()).hexdigest()
    out.mkdir(parents=True, exist_ok=True)
    triple_path = out / "triples.json"
    save(triple_path, triples)
    q42 = out / ("world-" + canonical_digest[:16] + ".q42")
    if q42.exists():
        build = native(helper, "inspect", q42)
    else:
        build = native(helper, "build", triple_path, q42)
    loaded = native(helper, "inspect", q42)
    if sorted(loaded["rows"]) != triples:
        raise RuntimeError("Native Q42 decoded triples differ from authored publication")
    replay = out / ("replay-" + uuid.uuid4().hex[:12] + ".q42")
    native(helper, "build", triple_path, replay)
    replay_equal = digest(q42) == digest(replay)
    replay_decoded = native(helper, "inspect", replay)
    canonical_replay_equal = sorted(replay_decoded["rows"]) == triples
    if not canonical_replay_equal:
        raise RuntimeError("Replay changed canonical graph triples")

    def ttl_term(term):
        return term if term.startswith('"') else json.dumps(term, ensure_ascii=False) if term.startswith(("[", "{")) else "<" + term + ">"

    (out / "world.ttl").write_text("\n".join(" ".join(map(ttl_term, row)) + " ." for row in triples) + "\n", encoding="utf-8")
    graph_uri = "/publication/" + q42.name
    decoded = decoded_journey(loaded["rows"])
    if decoded != journey:
        raise RuntimeError("Native journey projection changed sanitised source semantics")
    input_sources = [
        (world_path, "data/world.json"),
        (locale_path, "site/locales/en-AU.json"),
        (modules_path, "migration/baseline/modules.json"),
        (journey_path, "data/journey.json"),
        (layout_path, "data/native-world-layout.json"),
        (vibe_path, "site/world/field-study.vibe"),
    ]
    revision = "content-sha256:" + hashlib.sha256("".join(digest(path) for path, name in input_sources).encode()).hexdigest()
    sources = [{"repository": "webizen-website", "revision": revision, "path": name, "sha256": digest(path)} for path, name in input_sources]
    receipt = {
        "schema": "webizen.q42-publication-evidence/v1",
        "observed_at": datetime.now(timezone.utc).isoformat(),
        "canonical_triples_sha256": canonical_digest,
        "q42_uri": graph_uri,
        "q42_sha256": digest(q42),
        "q42_bytes": q42.stat().st_size,
        "replay_uri": "/publication/" + replay.name,
        "replay_sha256": digest(replay),
        "strict_replay_verified": replay_equal,
        "canonical_replay_equal": canonical_replay_equal,
        "native_byte_replay_note": "QualiaDB UnifiedVolumeBuilder records current timestamps in the DAG and header; native bytes are not expected to replay identically. No header/DAG bytes are rewritten.",
        "decoded_triples_equal": True,
        "release_gates": gate_evidence,
        "native": build,
        "readback": {
            "reader": loaded["reader"],
            "version": loaded["version"],
            "verified_blocks": loaded["verified_blocks"],
            "total_quins": loaded["total_quins"],
        },
        "adapter_binary_sha256": digest(helper),
        "scope": "Authored public website entities; no personal data or authority grants; actual QualiaDB codec/reader, native token hashing and embedded lexicon.",
    }
    receipt["sources"] = sources
    receipt["journey"] = {
        "chapters": len(decoded["chapters"]),
        "source_sha256": digest(journey_path),
        "semantic_roundtrip_equal": True,
        "projection_uri": "/publication/journey.json",
        "default_language": "en-AU",
        "method": "Allowlisted chapter properties decoded from the native Q42 reader; field-studio hasChapter membership, ordered by relative_order.",
    }
    save(out / "q42-receipt.json", receipt)
    journey_projection = {
        **decoded,
        "graph": {
            "format": "q42",
            "uri": graph_uri,
            "sha256": digest(q42),
            "receipt_uri": "/publication/q42-receipt.json",
            "reader": loaded["reader"],
            "verified_blocks": loaded["verified_blocks"],
        },
        "projection": {
            "schema": "webizen.journey-q42-projection/v1",
            "source_sha256": digest(journey_path),
            "semantic_roundtrip_equal": True,
            "method": receipt["journey"]["method"],
        },
    }
    save(out / "journey.json", journey_projection)
    projection = {
        "schema": "webizen.public-entities/v1",
        "default_locale": "en-AU",
        "graph": {"uri": graph_uri, "sha256": digest(q42), "receipt_uri": "/publication/q42-receipt.json"},
        "entities": entities,
        "modules": [{k: m[k] for k in ("id", "name", "purpose", "publication_status")} for m in modules],
        "relationships": world["relationships"],
        "purposes": list(policies),
    }
    save(out / "entities.json", projection)
    (out / "reading.html").write_text(render_reading_html(entities), encoding="utf-8")
    module_ids = {m["name"].casefold(): m["id"] for m in modules}
    module_ids.update(
        {
            "hypermedia": "hypermedia",
            "webcivics": "web-civics",
            "webizen host": "webizen-host",
            "vibe": "vibescript",
            "webizen": "webizen",
            "web civics": "web-civics",
            "ecopunk": "ecopunk",
        }
    )

    def rec(kind, id, **kwargs):
        return {"schema": "webizen." + kind + "/v1", "id": id, **kwargs}

    bundle = rec(
        "publication",
        "field-study",
        stage="draft",
        default_locale="en-AU",
        created_at=receipt["observed_at"],
        sources=sources,
        runtimes=[
            {
                "id": "native-q42",
                "profile": "native",
                "version": "qualia-core-db/0.0.41; adapter " + digest(helper)[:16],
                "device": None,
                "backend": "native Q42 writer/reader",
            }
        ],
        modules=[
            rec(
                "module",
                m["id"],
                name=m["name"],
                purpose=m["purpose"],
                difference="Module-specific comparison awaits source-qualified editorial review.",
                human_significance="Part of the human-centric computing ecosystem; detailed human-facing profile is in editorial development.",
                qualification="not-yet-qualified",
                sources=[sources[2]],
                capabilities=[],
                runtime_ids=[],
                related_modules=[],
                evidence=[],
            )
            for m in modules
        ],
        exhibits=[],
        experiments=[],
        test_runs=[],
        benchmarks=[],
        locales=[
            rec(
                "locale",
                "locale-en-au",
                locale="en-AU",
                default=True,
                source_locale="en-AU",
                source_revision=revision,
                direction="ltr",
                messages={k: {"value": v, "language": "en-AU", "review_state": "draft", "reviewer": None} for k, v in language.items()},
                fallbacks=[],
                evidence=[],
            )
        ],
        assets=[],
        observers=[],
        migrations=[],
        graph={
            "uri": graph_uri,
            "sha256": digest(q42),
            "format": "q42",
            "reader_identity": loaded["reader"],
            "roundtrip_evidence": {
                "kind": "runtime",
                "uri": "/publication/q42-receipt.json",
                "sha256": digest(out / "q42-receipt.json"),
                "observed_at": receipt["observed_at"],
            },
        },
    )
    for e in world["exhibits"]:
        mids = sorted({module_ids.get(n.casefold()) for n in e["modules"]} - {None})
        if not mids:
            raise RuntimeError("No source-qualified module mapping for " + e["id"])
        bundle["exhibits"].append(
            rec(
                "exhibit",
                e["id"],
                title_key=e["id"],
                body_key=e["id"] + "Body",
                module_ids=mids,
                experiment_id=None,
                environment=world["environment"],
                position=placements[e["id"]]["position"],
                camera=placements[e["id"]]["camera"],
                reading_route="/publication/reading.html#" + e["id"],
                asset_ids=[],
                related_exhibits=sorted({x["to"] for x in world["relationships"] if x["from"] == e["id"]}),
            )
        )
    spec = importlib.util.spec_from_file_location("publication_validator", ROOT / "contracts/validate.py")
    validator = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(validator)
    validator.validate(bundle)
    save(out / "publication.json", bundle)
    save(
        out / "current.json",
        {
            "q42": q42.name,
            "sha256": digest(q42),
            "entities": "entities.json",
            "publication": "publication.json",
            "receipt": "q42-receipt.json",
            "journey": "journey.json",
        },
    )
    print(
        json.dumps(
            {
                "q42": str(q42),
                "quins": loaded["total_quins"],
                "roundtrip": True,
                "replay": replay_equal,
                "entities": len(entities),
                "modules": len(modules),
                "validated_publication": True,
                "release_gates_passed": True,
            }
        )
    )
    return receipt


def _run_gates_self_test() -> int:
    """Verify real FIPS 204 ML-DSA-65 parity verification, full-field receipt SHA-256, cross-binding, and zero loopholes."""
    assertions = 0

    def expect_raises(fn, *args, **kwargs):
        nonlocal assertions
        try:
            fn(*args, **kwargs)
        except (RuntimeError, ValueError):
            assertions += 1
            return
        raise AssertionError(f"Expected fail-closed rejection from {fn.__name__}")

    # 1. Reject --skip-gates CLI loophole
    skip_run = subprocess.run(
        [sys.executable, str(Path(__file__).resolve()), "--skip-gates"],
        capture_output=True,
        text=True,
    )
    if skip_run.returncode == 0:
        raise AssertionError("--skip-gates loophole must fail closed with non-zero exit")
    assertions += 1

    with tempfile.TemporaryDirectory(prefix="publish-gates-selftest-") as tmp_raw:
        tmp = Path(tmp_raw)
        out_dir = tmp / "out"
        qprod_p = tmp / "qprod.json"
        parity_p = tmp / "parity.json"
        harding_p = tmp / "harding.json"

        # 2. Missing receipts fail closed
        expect_raises(
            verify_release_gates,
            ROOT,
            out_dir,
            qprod_receipt_path=qprod_p,
            parity_receipt_path=parity_p,
            harding_receipt_path=harding_p,
        )

        # Build a REAL FIPS 204 ML-DSA-65 signed BoundParityReport (1,952B PK + 3,309B signature)
        views_list = [
            {
                "view": v,
                "passed": True,
                "silhouette_iou_bps": 9_500,
                "depth_iou_bps": 9_450,
                "ms_ssim_bps": 9_100,
                "ref_foreground_pixels": 1024,
                "cand_foreground_pixels": 1020,
                "inverted_normal_pixels": 0,
            }
            for v in ORDERED_PARITY_VIEWS
        ]
        views_map = {v["view"]: v for v in views_list}
        src_sha = "21" * 32
        vibe_sha = "32" * 32
        rviews_sha = "43" * 32
        pk_probe, _ = _keygen_and_sign_mldsa65_deterministic(b"\x53" * 32, b"probe", PARITY_REPORT_MLDSA_CTX)
        issuer_digest = hashlib.sha256(pk_probe).hexdigest()
        canonical_msg = build_canonical_parity_signing_bytes(
            src_sha, vibe_sha, rviews_sha, issuer_digest, views_map
        )
        pk_bytes, sig_bytes = _keygen_and_sign_mldsa65_deterministic(
            b"\x53" * 32, canonical_msg, PARITY_REPORT_MLDSA_CTX
        )
        assert pk_bytes == pk_probe and len(pk_bytes) == ML_DSA_65_PK_LEN and len(sig_bytes) == ML_DSA_65_SIG_LEN

        good_parity = {
            "report": {
                "all_passed": True,
                "thermal_sanity_passed": True,
                "views": views_list,
            },
            "source_scene_sha256": src_sha,
            "vibescript_sha256": vibe_sha,
            "rendered_views_sha256": rviews_sha,
            "issuer_pk_digest": issuer_digest,
            "mldsa65_pk": pk_bytes.hex(),
            "mldsa65_sig": sig_bytes.hex(),
        }

        # 3. Unsigned bare ParityReport fails closed
        save(parity_p, good_parity["report"])
        expect_raises(verify_p64_forge_parity_receipt, parity_p)

        # 4. Forged 3,309-byte ML-DSA-65 signature fails closed
        forged_parity = {**good_parity, "mldsa65_sig": "ab" * ML_DSA_65_SIG_LEN}
        save(parity_p, forged_parity)
        expect_raises(verify_p64_forge_parity_receipt, parity_p)

        # 5. Tampered metric after real ML-DSA-65 signing fails closed
        tampered_metric = json.loads(json.dumps(good_parity))
        tampered_metric["report"]["views"][0]["silhouette_iou_bps"] = 9_501
        save(parity_p, tampered_metric)
        expect_raises(verify_p64_forge_parity_receipt, parity_p)

        save(parity_p, good_parity)
        parity_file_sha = digest(parity_p)

        chronicle_hmc_sha = "c4" * 32
        good_harding = {
            "schema": "qualia.h6-master.cmaf/v1",
            "master_sha256_hex": chronicle_hmc_sha,
            "harding_safety": {
                "fps": 60.0,
                "frame_count": 120,
                "general_flashes_peak_per_sec": 1.2,
                "red_flashes_peak_per_sec": 0.4,
                "passed": True,
            },
            "seam_report": {"passed": True},
        }

        # 6. Harding >= 3.0 Hz fails closed
        bad_harding = json.loads(json.dumps(good_harding))
        bad_harding["harding_safety"]["general_flashes_peak_per_sec"] = 3.0
        save(harding_p, bad_harding)
        expect_raises(verify_h6_harding_receipt, harding_p)

        save(harding_p, good_harding)
        harding_file_sha = digest(harding_p)

        good_qprod: dict[str, Any] = {
            "schema": QPROD_STAGE9_RELEASE_RECEIPT_SCHEMA,
            "chronicle_did": "did:q42:chronicle:cotter-field-study",
            "title": "Cotter Field Study Chronicle",
            "current_stage": "STAGE-9:SEAL-STREAM",
            "acceptance_passed": True,
            "acceptance_digest_sha256": "a1" * 32,
            "stage9_seal": {
                "stage": "STAGE-9:SEAL-STREAM",
                "chronicle_did": "did:q42:chronicle:cotter-field-study",
                "hmc_path": "cotter-field-study.hmc",
                "hmc_sha256": chronicle_hmc_sha,
                "maturity_tier": "M2",
                "page_aligned_4096": True,
                "total_bundle_bytes": 16_384,
                "index_bytes_read": 4_096,
                "range_reads": 2,
                "tier_chunk_count": 4,
                "entity_count": 1,
            },
            "four_view_parity": {
                "parity_receipt_sha256": parity_file_sha,
                "source_scene_sha256": src_sha,
                "vibescript_sha256": vibe_sha,
                "rendered_views_sha256": rviews_sha,
                "issuer_pk_digest": issuer_digest,
                "mldsa65_signed": True,
                "view_count": 4,
                "min_silhouette_iou_bps": 9_500,
                "min_depth_iou_bps": 9_450,
                "min_ms_ssim_bps": 9_100,
                "total_inverted_normal_pixels": 0,
                "thermal_sanity_passed": True,
                "all_passed": True,
            },
            "harding_safety": {
                "harding_receipt_sha256": harding_file_sha,
                "master_sha256_hex": chronicle_hmc_sha,
                "fps": 60.0,
                "frame_count": 120,
                "general_flashes_peak_per_sec": 1.2,
                "red_flashes_peak_per_sec": 0.4,
                "ceiling_hz": 3.0,
                "passed": True,
            },
            "art_approval": "PENDING_HUMAN_REVIEW",
            "gate_passed": True,
            "receipt_sha256": "",
        }
        good_qprod["receipt_sha256"] = compute_release_receipt_digest(good_qprod)

        # 7. Bare seal_report fallback is rejected fail-closed
        save(qprod_p, good_qprod["stage9_seal"])
        expect_raises(verify_qprod_stage9_receipt, qprod_p)

        # 8. Dummy receipt_sha256 ("b"*64) or tampered title fails closed
        dummy_sha_qprod = {**good_qprod, "receipt_sha256": "b" * 64}
        save(qprod_p, dummy_sha_qprod)
        expect_raises(verify_qprod_stage9_receipt, qprod_p)

        save(qprod_p, good_qprod)

        # 9. Cross-receipt master_sha256_hex mismatch fails closed
        mismatched_harding = json.loads(json.dumps(good_harding))
        mismatched_harding["master_sha256_hex"] = "99" * 32
        bad_harding_p = tmp / "harding_mismatch.json"
        save(bad_harding_p, mismatched_harding)
        expect_raises(
            verify_release_gates,
            ROOT,
            out_dir,
            qprod_receipt_path=qprod_p,
            parity_receipt_path=parity_p,
            harding_receipt_path=bad_harding_p,
        )

        # 10. Full 4-gate positive pass with self-contained in-repo cartridge fixture
        in_repo_cart = tmp / "self-contained.cartridge.q42.yaml"
        vibe_f_sha = digest(ROOT / "data/ewm/cartridges/cotter-realism-rig.vibe")
        vibe_len = (ROOT / "data/ewm/cartridges/cotter-realism-rig.vibe").stat().st_size
        cat_sha = digest(ROOT / "data/ewm/species-catalog.q42")
        cat_len = (ROOT / "data/ewm/species-catalog.q42").stat().st_size
        in_repo_cart.write_text(
            "\n".join(
                [
                    "%YAML 1.2",
                    "---",
                    '"@context":',
                    '  "@vocab": "https://ns.civics.au/qualiadb/core#"',
                    '"@id": "urn:qualia:cartridge:self-test:1.0.0"',
                    '"@type": "HypermediaAssetManifest"',
                    'schema: "yaml-ld-q42/v2"',
                    'license_policy: "PC-PAYDOWN-1.0"',
                    'maturity_tier: "M1"',
                    "multi_scale_layers:",
                    '  - "L0Continuum"',
                    '  - "L1RigidArticulatedPgaXpbd"',
                    '  - "L2SoftBodyFluid"',
                    '  - "L3MolecularChemical"',
                    '  - "L4CellularBiological"',
                    '  - "L5EcologicalGeomorphic"',
                    '  - "L6QuantumPhysics"',
                    "q42_volumes:",
                    '  - id: "species-catalog"',
                    '    url: "/data/ewm/species-catalog.q42"',
                    f'    sha256: "{cat_sha}"',
                    f"    bytes: {cat_len}",
                    "vibe_scripts:",
                    '  - id: "cotter-realism-rig"',
                    '    url: "/data/ewm/cartridges/cotter-realism-rig.vibe"',
                    f'    sha256: "{vibe_f_sha}"',
                    f"    bytes: {vibe_len}",
                    "hmc_bundles: []",
                    "assets: []",
                    "texture_digests: []",
                    "species: []",
                ]
            )
            + "\n",
            encoding="utf-8",
        )
        res = verify_release_gates(
            ROOT,
            out_dir,
            qprod_receipt_path=qprod_p,
            parity_receipt_path=parity_p,
            harding_receipt_path=harding_p,
            cartridge_override=in_repo_cart,
        )
        if res.get("all_passed") is not True:
            raise AssertionError(f"Expected 4-gate positive pass, got {res}")
        assertions += 1

    print(json.dumps({"status": "PASS", "mode": "publish-gates-self-test", "assertions_passed": assertions}))
    return 0


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--website", type=Path, default=ROOT)
    p.add_argument("--baseline", type=Path, default=ROOT / "migration/baseline")
    p.add_argument("--out", type=Path, default=ROOT / "publication/generated")
    p.add_argument("--helper", type=Path, default=ROOT / "adapters/qualiadb/q42_web.exe")
    p.add_argument("--journey", type=Path)
    p.add_argument("--qprod-receipt", type=Path, default=None, help="Path to synth qprod Stage-9 JSON receipt")
    p.add_argument("--parity-receipt", type=Path, default=None, help="Path to synth-p64-forge 4-view parity JSON receipt")
    p.add_argument("--harding-receipt", type=Path, default=None, help="Path to h6-master-export Harding < 3.0 Hz JSON receipt")
    p.add_argument("--intenteco-root", type=Path, default=None)
    p.add_argument("--poiesis-root", type=Path, default=None)
    p.add_argument("--self-test", action="store_true", help="Run isolated fail-closed release-gate self-tests")
    a = p.parse_args()
    if a.self_test:
        sys.exit(_run_gates_self_test())
    publish(
        a.website,
        a.baseline,
        a.out,
        a.helper,
        a.journey,
        qprod_receipt_path=a.qprod_receipt,
        parity_receipt_path=a.parity_receipt,
        harding_receipt_path=a.harding_receipt,
        intenteco_root=a.intenteco_root,
        poiesis_root=a.poiesis_root,
    )
