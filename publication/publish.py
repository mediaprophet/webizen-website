#!/usr/bin/env python3
# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Publish authored public entities through the real QualiaDB Q42 codec, gated fail-closed on:
1. `synth qprod` Stage-9 (`STAGE-9:SEAL-STREAM`) 4 KB-aligned `QBDL` v1 Chronicle receipt
2. `synth-p64-forge` 4-view parity (`FrontElevation`, `Isometric34`, `OrthoTopDown`, `HeroCloseUp`) receipt
3. `h6-master-export` ITU-R BT.1702 / `OUT-05` Harding `< 3.0 Hz` photosensitive safety receipt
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

HARDING_STRICT_CEILING_HZ = 3.0
PARITY_MIN_SILHOUETTE_IOU_BPS = 9_200
PARITY_MIN_DEPTH_IOU_BPS = 9_200
PARITY_MIN_MS_SSIM_BPS = 8_800
REQUIRED_PARITY_VIEWS = frozenset(
    {"FrontElevation", "Isometric34", "OrthoTopDown", "HeroCloseUp"}
)
_HEX64_RE = re.compile(r"^[0-9a-fA-F]{64}$")


def _parse_nonzero_sha256(val: Any, label: str) -> str:
    if isinstance(val, str):
        s = val.strip()
        if not _HEX64_RE.fullmatch(s):
            raise ValueError(f"{label}: expected 64-char hex SHA-256")
        low = s.lower()
        if low == "0" * 64:
            raise ValueError(f"{label}: all-zero SHA-256 digest is forbidden")
        return low
    if isinstance(val, list) and len(val) == 32 and all(type(b) is int and 0 <= b <= 255 for b in val):
        if all(b == 0 for b in val):
            raise ValueError(f"{label}: all-zero 32-byte SHA-256 digest is forbidden")
        return bytes(val).hex()
    raise ValueError(f"{label}: expected 64-hex string or 32-byte array")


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


def verify_qprod_stage9_receipt(path: Path) -> dict[str, Any]:
    """Fail-closed gate 1: `synth qprod` `STAGE-9:SEAL-STREAM` receipt pass."""
    obj, file_sha = _load_json_object(path, "synth-qprod-stage9")
    if obj.get("safeguard_halt_reason") not in (None, ""):
        raise RuntimeError("synth qprod receipt rejected: safeguard_halt_reason is active")

    if obj.get("schema") == "qprod.stage9-release-receipt/v1.9":
        if obj.get("gate_passed") is not True or obj.get("acceptance_passed") is not True:
            raise RuntimeError("synth qprod Stage-9 release receipt reports gate_passed/acceptance_passed != True")
        if obj.get("current_stage") != "STAGE-9:SEAL-STREAM":
            raise RuntimeError(f"synth qprod receipt not at STAGE-9:SEAL-STREAM: {obj.get('current_stage')!r}")
        _parse_nonzero_sha256(obj.get("acceptance_digest_sha256"), "acceptance_digest_sha256")
        _parse_nonzero_sha256(obj.get("receipt_sha256"), "receipt_sha256")
        seal = obj.get("stage9_seal")
        if not isinstance(seal, dict):
            raise RuntimeError("synth qprod Stage-9 release receipt missing stage9_seal object")
    else:
        seal = obj.get("seal_report") if isinstance(obj.get("seal_report"), dict) else obj

    if seal.get("stage") != "STAGE-9:SEAL-STREAM":
        raise RuntimeError(f"synth qprod seal receipt requires STAGE-9:SEAL-STREAM, got {seal.get('stage')!r}")
    if seal.get("page_aligned_4096") is not True:
        raise RuntimeError("synth qprod Stage-9 receipt failed 4096-byte QBDL v1 page alignment requirement")
    hmc_sha = _parse_nonzero_sha256(seal.get("hmc_sha256"), "stage9_seal.hmc_sha256")
    total_bytes = seal.get("total_bundle_bytes")
    if type(total_bytes) is not int or total_bytes <= 0:
        raise RuntimeError("synth qprod Stage-9 receipt requires total_bundle_bytes > 0")
    did = str(seal.get("chronicle_did") or obj.get("chronicle_did") or "").strip()
    if not did:
        raise RuntimeError("synth qprod Stage-9 receipt missing chronicle_did")
    return {
        "gate": "synth_qprod_stage9",
        "passed": True,
        "receipt_sha256": file_sha,
        "chronicle_did": did,
        "hmc_sha256": hmc_sha,
        "total_bundle_bytes": total_bytes,
        "page_aligned_4096": True,
    }


def verify_p64_forge_parity_receipt(path: Path) -> dict[str, Any]:
    """Fail-closed gate 2: `synth-p64-forge` 4-view parity receipt pass."""
    obj, file_sha = _load_json_object(path, "synth-p64-forge-4view-parity")
    signed = False
    if "report" in obj:
        rep = obj["report"]
        if not isinstance(rep, dict):
            raise RuntimeError("BoundParityReport.report must be an object")
        for key in ("source_scene_sha256", "vibescript_sha256", "rendered_views_sha256", "issuer_pk_digest"):
            _parse_nonzero_sha256(obj.get(key), key)
        sig = obj.get("mldsa65_sig")
        if isinstance(sig, str):
            s = sig.strip()
            if len(s) < 128 or len(s) % 2 != 0 or not all(c in "0123456789abcdefABCDEF" for c in s) or set(s) == {"0"}:
                raise RuntimeError("BoundParityReport has invalid or zeroed mldsa65_sig")
        elif isinstance(sig, list):
            if len(sig) < 64 or not any(type(b) is int and b != 0 for b in sig):
                raise RuntimeError("BoundParityReport has invalid or zeroed mldsa65_sig byte array")
        else:
            raise RuntimeError("BoundParityReport missing mldsa65_sig")
        signed = True
    else:
        rep = obj

    if rep.get("all_passed") is not True or rep.get("thermal_sanity_passed") is not True:
        raise RuntimeError("4-view parity receipt rejected: all_passed and thermal_sanity_passed must both be True")
    views = rep.get("views")
    if not isinstance(views, list) or len(views) != 4:
        raise RuntimeError("4-view parity receipt requires exactly 4 ParityView entries")

    seen: set[str] = set()
    min_sil = 10_000
    min_dep = 10_000
    min_ssim = 10_000
    for idx, v in enumerate(views):
        if not isinstance(v, dict):
            raise RuntimeError(f"4-view parity views[{idx}] must be an object")
        vname = v.get("view")
        if vname not in REQUIRED_PARITY_VIEWS or vname in seen:
            raise RuntimeError(f"4-view parity invalid or duplicate view {vname!r}")
        seen.add(vname)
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
        min_sil = min(min_sil, sil)
        min_dep = min(min_dep, dep)
        min_ssim = min(min_ssim, ssim)

    if seen != REQUIRED_PARITY_VIEWS:
        raise RuntimeError("4-view parity receipt did not cover all 4 distinct ParityView angles")
    return {
        "gate": "synth_p64_forge_4view_parity",
        "passed": True,
        "receipt_sha256": file_sha,
        "mldsa65_signed": signed,
        "min_silhouette_iou_bps": min_sil,
        "min_depth_iou_bps": min_dep,
        "min_ms_ssim_bps": min_ssim,
    }


def verify_h6_harding_receipt(path: Path) -> dict[str, Any]:
    """Fail-closed gate 3: `h6-master-export` ITU-R BT.1702 / `OUT-05` Harding `< 3.0 Hz` pass."""
    obj, file_sha = _load_json_object(path, "h6-master-export-harding")
    cmaf = obj["cmaf_manifest"] if isinstance(obj.get("cmaf_manifest"), dict) else obj
    if "harding_safety" in cmaf:
        hs = cmaf["harding_safety"]
        if not isinstance(hs, dict):
            raise RuntimeError("h6-master-export harding_safety must be an object")
        if "master_sha256_hex" in cmaf:
            _parse_nonzero_sha256(cmaf.get("master_sha256_hex"), "master_sha256_hex")
        seam = cmaf.get("seam_report")
        if isinstance(seam, dict) and seam.get("passed") is not True:
            raise RuntimeError("h6-master-export seam_report.passed != True")
    else:
        hs = cmaf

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
    """Enforce all 4 fail-closed release gates (`REQ-GOV-04`) with zero silent bypasses."""
    ev_dir = website / "publication/evidence"
    qprod_p = Path(qprod_receipt_path or (ev_dir / "qprod-stage9-receipt.json"))
    parity_p = Path(parity_receipt_path or (ev_dir / "p64-forge-4view-parity.json"))
    harding_p = Path(harding_receipt_path or (ev_dir / "h6_master.cmaf.json"))

    g_qprod = verify_qprod_stage9_receipt(qprod_p)
    g_parity = verify_p64_forge_parity_receipt(parity_p)
    g_harding = verify_h6_harding_receipt(harding_p)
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
    """Verify all 4 fail-closed release gates reject missing/failed inputs and reject --skip-gates."""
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
        expect_raises(verify_release_gates, ROOT, out_dir, qprod_receipt_path=qprod_p, parity_receipt_path=parity_p, harding_receipt_path=harding_p)

        good_qprod = {
            "schema": "qprod.stage9-release-receipt/v1.9",
            "chronicle_did": "did:q42:chronicle:cotter-field-study",
            "current_stage": "STAGE-9:SEAL-STREAM",
            "acceptance_passed": True,
            "acceptance_digest_sha256": "a" * 64,
            "gate_passed": True,
            "receipt_sha256": "b" * 64,
            "stage9_seal": {
                "stage": "STAGE-9:SEAL-STREAM",
                "chronicle_did": "did:q42:chronicle:cotter-field-study",
                "hmc_sha256": "c" * 64,
                "page_aligned_4096": True,
                "total_bundle_bytes": 16_384,
            },
        }
        good_parity = {
            "report": {
                "all_passed": True,
                "thermal_sanity_passed": True,
                "views": [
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
                    for v in ("FrontElevation", "Isometric34", "OrthoTopDown", "HeroCloseUp")
                ],
            },
            "source_scene_sha256": "1" * 64,
            "vibescript_sha256": "2" * 64,
            "rendered_views_sha256": "3" * 64,
            "issuer_pk_digest": "4" * 64,
            "mldsa65_sig": "ab" * 128,
        }
        good_harding = {
            "schema": "qualia.h6-master.cmaf/v1",
            "master_sha256_hex": "5" * 64,
            "harding_safety": {
                "fps": 60.0,
                "frame_count": 120,
                "general_flashes_peak_per_sec": 1.2,
                "red_flashes_peak_per_sec": 0.4,
                "passed": True,
            },
            "seam_report": {"passed": True},
        }

        # 3. Unsealed Stage-8 qprod fails closed
        bad_qprod = {**good_qprod, "current_stage": "STAGE-8:DERIVE"}
        save(qprod_p, bad_qprod)
        expect_raises(verify_qprod_stage9_receipt, qprod_p)
        save(qprod_p, good_qprod)

        # 4. 4-view parity inverted normal or missing view fails closed
        bad_parity = json.loads(json.dumps(good_parity))
        bad_parity["report"]["views"][0]["inverted_normal_pixels"] = 2
        save(parity_p, bad_parity)
        expect_raises(verify_p64_forge_parity_receipt, parity_p)
        save(parity_p, good_parity)

        # 5. Harding >= 3.0 Hz fails closed
        bad_harding = json.loads(json.dumps(good_harding))
        bad_harding["harding_safety"]["general_flashes_peak_per_sec"] = 3.0
        save(harding_p, bad_harding)
        expect_raises(verify_h6_harding_receipt, harding_p)
        save(harding_p, good_harding)

        # 6. Full 4-gate positive pass with self-contained in-repo cartridge fixture
        in_repo_cart = tmp / "self-contained.cartridge.q42.yaml"
        vibe_sha = digest(ROOT / "data/ewm/cartridges/cotter-realism-rig.vibe")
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
                    f'    sha256: "{vibe_sha}"',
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
