#!/usr/bin/env python3
# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Consolidate Webizen mini-worlds into a unified navigation-driven Construct Graph (.q42),
relocate runtime binary leaf derivatives from `production/` into their owning standalone
`eco-intent/*` and `poiesis/*` repositories, rewrite all `/production/...` references in
`data/ewm/` to `/intenteco/<slug>/...` and `/poiesis/<slug>/...`, and compile zero-JSON
public realm `.q42` volumes (`Q42VOL v4`).

Copyright (c) 2026 Timothy Charles Holborn
License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
"""

from __future__ import annotations

import hashlib
import os
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
DATA_EWM = ROOT / "data" / "ewm"
PROD_DIR = ROOT / "production"
ECO_ROOT = ROOT.parent / "eco-intent"
POI_ROOT = ROOT.parent / "poiesis"
SYNTH_EXE = Path(os.environ.get("SYNTH_EXE") or (ROOT.parent / "synth" / "target-prod" / "debug" / "synth.exe"))
Q42_HELPER = Path(os.environ.get("Q42_WEB_HELPER") or (ROOT / "adapters" / "qualiadb" / "q42_web.exe"))
MIGRATION_OUT = (Path(__import__('os').environ.get('SYNTH_OUTPUT_ROOT', str(Path(__file__).resolve().parents[1] / 'synth-output'))) / 'projects/webizen-world-migration')
RETIRED_JSON_DIR = MIGRATION_OUT / "retired-ewm-json"

sys.path.insert(0, str(ROOT / "tooling"))
import add_world_content as awc  # noqa: E402
import build_world_tiles as bwt  # noqa: E402

FORBIDDEN_VOCAB_RE = re.compile(("sov" + "ereign"), re.I)

# Exact mapping of multi-material leaf .10d assets (by semantic asset id prefix or exact id)
# to their owning standalone repository (`(domain, slug)`).
LEAF_OWNER_BY_ID: list[tuple[str, str, str]] = [
    ("car-passat-b7--", "poiesis", "station-wagon-field-car"),
    ("vintage-windup-camper--", "poiesis", "vintage-windup-camper-1980s"),
    ("solar-array-three--", "poiesis", "portable-folding-solar-array"),
    ("solar-array-two--", "poiesis", "portable-folding-solar-array"),
    ("starlink-mini--", "poiesis", "portable-leo-field-terminal"),
    ("field-studio-operator-", "poiesis", "field-studio-explorer-kit"),
    ("canopy--", "poiesis", "canopy-timber-pavilion"),
    ("tidal-vessel--", "poiesis", "tidal-vessel-sculpture"),
    ("memory-frond--", "poiesis", "memory-frond-sculpture"),
    ("footbridge--", "poiesis", "timber-truss-footbridge"),
    ("observatory--", "poiesis", "field-observatory-dome"),
    ("biology--", "poiesis", "biology-helix-sculpture"),
    ("riparian-gum-", "eco-intent", "cotter-woodland-foliage-assemblage"),
    ("understorey-shrub-", "eco-intent", "cotter-woodland-foliage-assemblage"),
    ("prototype-bank-rock-", "eco-intent", "cotter-river-riparian-substrate"),
    ("lush-river-", "eco-intent", "cotter-river-riparian-substrate"),
    ("prototype-", "eco-intent", "cotter-woodland-foliage-assemblage"),
    ("habitat-terrain", "eco-intent", "cotter-bend-terrain"),
]

# Whole-asset semantic ID -> standalone `(domain, slug)` for upgraded Synth 0.0.41.32 HMC/10D v2 resolution.
WHOLE_ASSET_OWNER: dict[str, tuple[str, str]] = {
    "cotter-bbq-shelter": ("poiesis", "cotter-camp-bbq-shelter"),
    "cotter-dome-tent": ("poiesis", "cotter-dome-field-tent"),
    "cotter-picnic-shelter": ("poiesis", "cotter-picnic-shelter"),
    "cotter-cotter-picnic-shelter": ("poiesis", "cotter-picnic-shelter"),
    "poiesis-community-civic-hall": ("poiesis", "community-civic-hall"),
    "cotter-community-grounds-hall": ("poiesis", "community-civic-hall"),
    "poiesis-community-grounds-growing-station": ("poiesis", "community-grounds-growing-station"),
    "cotter-community-grounds-garden": ("poiesis", "community-grounds-growing-station"),
    "poiesis-timber-storage-barn": ("poiesis", "timber-storage-barn"),
    "poiesis-community-mesh-comms-mast": ("poiesis", "community-mesh-comms-mast"),
    "cotter-community-mesh-comms-mast": ("poiesis", "community-mesh-comms-mast"),
    "cotter-commons-rig-workshop": ("poiesis", "commons-rig-workshop"),
    "cotter-offgrid-solar-battery-station": ("poiesis", "offgrid-solar-battery-station"),
    "cotter-camp-route-marker": ("poiesis", "camp-route-marker"),
    "cotter-rover-field-utility-4wd": ("poiesis", "rover-field-utility-4wd"),
    "cotter-touring-campervan": ("poiesis", "touring-campervan"),
    "cotter-touring-estate-wagon-2009-silver": ("poiesis", "touring-estate-wagon-2009-silver"),
    "cotter-compact-cabriolet-1998-red": ("poiesis", "compact-cabriolet-1998-red"),
    "cotter-awd-estate-wagon-1996-white": ("poiesis", "awd-estate-wagon-1996-white"),
    "cotter-crosscountry-estate-wagon-2006-grey": ("poiesis", "crosscountry-estate-wagon-2006-grey"),
    "vintage-windup-camper-1980s": ("poiesis", "vintage-windup-camper-1980s"),
    "lush-casuarina-cunninghamiana": ("eco-intent", "casuarina-cunninghamiana"),
    "lush-anas-superciliosa": ("eco-intent", "anas-superciliosa"),
    "cotter-buddy-border-collie": ("eco-intent", "canis-lupus-familiaris-border-collie"),
    "cotter-macropus-giganteus-bounder": ("eco-intent", "macropus-giganteus"),
    "cotter-malurus-cyaneus-female": ("eco-intent", "malurus-cyaneus"),
    "cotter-malurus-cyaneus-male": ("eco-intent", "malurus-cyaneus"),
    "cotter-wahlenbergia-capillaris": ("eco-intent", "wahlenbergia-gloriosa"),
    "wahlenbergia-capillaris": ("eco-intent", "wahlenbergia-gloriosa"),
}

LEGACY_PLENUM_ZONE_DIR_MAP: dict[str, str] = {
    "/production/aaa-environment": "/intenteco/cotter-woodland-foliage-assemblage",
    "/production/aaa-field": "/data/ewm/fields",
    "/production/aaa-instancing": "/intenteco/cotter-woodland-foliage-assemblage",
    "/production/aaa-proof": "/data/ewm/realms",
    "/production/aaa-terrain": "/intenteco/cotter-bend-terrain",
    "/production/artifacts": "/poiesis/community-grounds-kit",
    "/production/assets": "/poiesis/field-studio-explorer-kit",
    "/production/base-tiles": "/intenteco/cotter-bend-terrain/dist/base-tiles",
    "/production/campsite": "/data/ewm/realms",
    "/production/civics-kit": "/poiesis/community-grounds-kit",
    "/production/cotter-drive": "/intenteco/cotter-bend-terrain/dist/world-tiles",
    "/production/ground": "/intenteco/cotter-bend-terrain",
    "/production/holographic-v2": "/poiesis/station-wagon-field-car/dist/variants",
    "/production/journeys": "/poiesis/camp-route-marker",
    "/production/loader": "/poiesis/webizen-loader-emblem",
    "/production/lush-woodland": "/data/ewm/realms",
    "/production/native-world": "/data/ewm/realms",
    "/production/previews": "/poiesis/community-grounds-kit/previews",
    "/production/recipes": "/data/ewm/realms",
    "/production/river-habitat": "/intenteco/cotter-bend-river",
    "/production/space-camp": "/poiesis/ocs-star-taxi",
    "/production/species-cohort": "/intenteco/macropus-giganteus",
    "/production/terrain-v2": "/intenteco/cotter-bend-terrain/dist/variants",
    "/production/world-tiles": "/intenteco/cotter-bend-terrain/dist/world-tiles",
    "/production/zones": "/poiesis/community-grounds-kit/dist/zones",
}


def sha256_file(path: Path) -> tuple[str, int]:
    h = hashlib.sha256()
    n = 0
    with path.open("rb") as fh:
        while True:
            chunk = fh.read(1024 * 1024)
            if not chunk:
                break
            h.update(chunk)
            n += len(chunk)
    return h.hexdigest(), n


def url_prefix_for(domain: str) -> str:
    return "/intenteco" if domain == "eco-intent" else "/poiesis"


def repo_dir_for(domain: str, slug: str) -> Path:
    return (ECO_ROOT if domain == "eco-intent" else POI_ROOT) / slug


def resolve_served_url(url: str) -> Path:
    return awc.resolve_served_url(url)


def find_domain_for_slug(slug: str) -> str | None:
    if slug == "homo-sapiens":
        return None
    if (POI_ROOT / slug).is_dir():
        return "poiesis"
    if (ECO_ROOT / slug).is_dir():
        return "eco-intent"
    return None


def copy_if_present(src: Path, dst: Path) -> bool:
    if src.is_file():
        dst.parent.mkdir(parents=True, exist_ok=True)
        if not dst.is_file() or dst.stat().st_size != src.stat().st_size:
            shutil.copy2(src, dst)
        return True
    return dst.is_file()


def compile_facts_via_q42_web(n3_path: Path, q42_out: Path) -> dict[str, Any]:
    return awc.compile_n3_to_q42(n3_path, q42_out, base_iri="https://webizen.au/")


def compile_n3logic_via_synth(n3_path: Path, q42_out: Path) -> dict[str, Any]:
    txt = n3_path.read_text(encoding="utf-8")
    if FORBIDDEN_VOCAB_RE.search(txt):
        raise ValueError(f"Forbidden vocabulary in {n3_path}")
    run_dir = (Path(__import__('os').environ.get('SYNTH_OUTPUT_ROOT', str(Path(__file__).resolve().parents[1] / 'synth-output'))) / 'runs') / f"q42-construct-{q42_out.stem}-{hashlib.sha256(txt.encode('utf-8')).hexdigest()[:10]}"
    run_dir.mkdir(parents=True, exist_ok=True)
    staged = run_dir / q42_out.name
    if staged.exists():
        staged.unlink()
    fmt = "ttl" if n3_path.suffix.lower() == ".ttl" else "n3"
    res = subprocess.run(
        [str(SYNTH_EXE), "compile", "--input", str(n3_path), "--out", str(staged), "--format", fmt],
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=120,
    )
    if res.returncode != 0:
        raise RuntimeError(f"synth compile failed on {n3_path}:\n{res.stderr or res.stdout}")
    compile_meta = json.loads(res.stdout)
    raw_hdr = staged.read_bytes()[:8]
    if raw_hdr[:4] != b"Q42\x00" or raw_hdr[4] != 4:
        raise RuntimeError(f"{staged} is not a Q42VOL v4 volume (header={raw_hdr!r})")
    q42_out.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(staged, q42_out)
    sha, size = sha256_file(q42_out)
    return {"quins": compile_meta.get("quin_count", 0), "bytes": size, "sha256": sha}


def build_url_map_and_relocate() -> tuple[dict[str, dict[str, Any]], set[tuple[str, str]]]:
    """Copy binary leaf derivatives to owning standalone repos and return `old_url -> {url, sha256, bytes}`."""
    url_map: dict[str, dict[str, Any]] = {}
    touched_repos: set[tuple[str, str]] = set()

    def register_copy(old_url: str, domain: str, slug: str, rel_dst: str) -> None:
        src = PROD_DIR / old_url[len("/production/") :]
        dst_repo = repo_dir_for(domain, slug)
        dst = dst_repo / rel_dst
        if not copy_if_present(src, dst):
            raise FileNotFoundError(f"Missing binary source for {old_url} ({src}) and destination ({dst})")
        touched_repos.add((domain, slug))
        sha, size = sha256_file(dst)
        new_url = f"{url_prefix_for(domain)}/{slug}/{rel_dst.replace(chr(92), '/')}"
        url_map[old_url] = {"url": new_url, "sha256": sha, "bytes": size, "mode": "preserved_derivative"}

    def register_upgraded(old_url: str, domain: str, slug: str, rel_dist: str | None = None, max_bytes: int | None = None) -> None:
        dst_repo = repo_dir_for(domain, slug)
        candidates = []
        if rel_dist:
            candidates.append(rel_dist)
        if old_url.endswith(".hmc"):
            candidates.append(f"dist/{slug}.hmc")
        elif old_url.endswith(".emf"):
            candidates.extend([f"dist/{slug}-field.emf", f"dist/{slug}.emf"])
        elif old_url.endswith("-pbr.10d"):
            candidates.extend([f"dist/{slug}-pbr.10d", f"dist/{slug}.10d"])
        elif old_url.endswith(".png"):
            candidates.extend(["previews/three-quarter-view-assumed.png", "dist/turnaround.png"])
        else:
            candidates.extend([f"dist/{slug}-pbr.10d", f"dist/{slug}.10d", "dist/lods/lod1.10d", "dist/lods/lod2.10d"])
        chosen: Path | None = None
        chosen_rel: str = ""
        for rel in candidates:
            p = dst_repo / rel
            if p.is_file():
                if max_bytes is None or p.stat().st_size <= max_bytes:
                    chosen = p
                    chosen_rel = rel
                    break
        if chosen is None:
            for fallback_rel in ("dist/lods/lod1.10d", "dist/lods/lod2.10d", f"dist/{slug}.10d", f"dist/{slug}-pbr.10d"):
                p = dst_repo / fallback_rel
                if p.is_file() and (max_bytes is None or p.stat().st_size <= max_bytes):
                    chosen = p
                    chosen_rel = fallback_rel
                    break
        if chosen is None:
            raise FileNotFoundError(f"Could not resolve upgraded asset for {old_url} in {dst_repo}")
        sha, size = sha256_file(chosen)
        new_url = f"{url_prefix_for(domain)}/{slug}/{chosen_rel.replace(chr(92), '/')}"
        url_map[old_url] = {"url": new_url, "sha256": sha, "bytes": size, "mode": "upgraded_standalone"}

    # 1. Fixed terrain, water, textures, base-tiles, propulsion, space-taxi & space-weather files
    for gx in (-2, -1, 0, 1):
        for gz in (-1, 0):
            tid = bwt.tile_id_for(gx, gz)
            register_copy(f"/production/world-tiles/{tid}.f32", "eco-intent", "cotter-bend-terrain", f"dist/world-tiles/{tid}.f32")

    for f32_f in sorted((PROD_DIR / "cotter-drive").glob("cotter-height-*.f32")) if (PROD_DIR / "cotter-drive").is_dir() else []:
        register_copy(f"/production/cotter-drive/{f32_f.name}", "eco-intent", "cotter-bend-terrain", f"dist/world-tiles/{f32_f.name}")
    for gis_f in ("cotter-terrain-gis-b48f0dd1491f.10d", "cotter-road-gis-4a23a0d1cf11.10d", "albedo-terrain-6c4939cc3f48.png", "albedo-road-d4c0f9e2a1a3.png", "albedo-river-08cb3b3769e4.png"):
        if (PROD_DIR / f"cotter-drive/{gis_f}").is_file() or (ECO_ROOT / f"cotter-bend-terrain/dist/variants/{gis_f}").is_file():
            register_copy(f"/production/cotter-drive/{gis_f}", "eco-intent", "cotter-bend-terrain", f"dist/variants/{gis_f}")
    register_copy("/production/terrain-v2/catchment-600m-lod0.10d", "eco-intent", "cotter-bend-terrain", "dist/variants/catchment-600m-lod0.10d")
    register_copy("/production/terrain-v2/catchment-600m-lod1.10d", "eco-intent", "cotter-bend-terrain", "dist/variants/catchment-600m-lod1.10d")
    register_copy("/production/terrain-v2/catchment-600m.m64", "eco-intent", "cotter-bend-terrain", "dist/variants/catchment-600m.m64")
    register_copy("/production/terrain-v2/terrain-albedo.png", "eco-intent", "cotter-bend-terrain", "dist/textures/terrain-albedo.png")
    register_copy("/production/terrain-v2/terrain-normal.png", "eco-intent", "cotter-bend-terrain", "dist/textures/terrain-normal.png")
    register_copy("/production/terrain-v2/terrain-orm.png", "eco-intent", "cotter-bend-terrain", "dist/textures/terrain-orm.png")
    register_copy("/production/aaa-field/assets/light-field.emf", "eco-intent", "cotter-bend-terrain", "dist/variants/light-field.emf")
    register_copy("/production/holographic-v2/36eb093902204d18ac5ac3265f84979267e53e4c3d6b3558cee8bffc1c7b1570.10d", "eco-intent", "cotter-bend-terrain", "dist/variants/36eb093902204d18ac5ac3265f84979267e53e4c3d6b3558cee8bffc1c7b1570.10d")
    register_copy("/production/holographic-v2/c8763c4ac810687910592252a2a0a71b767c2a6c6e7b5f1bd4ca0eab6d1abd99.10d", "eco-intent", "cotter-bend-terrain", "dist/variants/c8763c4ac810687910592252a2a0a71b767c2a6c6e7b5f1bd4ca0eab6d1abd99.10d")
    if (PROD_DIR / "native-world/assets/habitat-terrain.10d").is_file() or (ECO_ROOT / "cotter-bend-terrain/dist/variants/habitat-terrain.10d").is_file():
        register_copy("/production/native-world/assets/habitat-terrain.10d", "eco-intent", "cotter-bend-terrain", "dist/variants/habitat-terrain.10d")

    sha_tex_dir = PROD_DIR / "terrain-v2/textures/sha256"
    if sha_tex_dir.is_dir():
        for f in sorted(sha_tex_dir.iterdir()):
            if f.is_file() and f.suffix.lower() not in {".py", ".ps1", ".js", ".rs", ".toml"}:
                register_copy(f"/production/terrain-v2/textures/sha256/{f.name}", "eco-intent", "cotter-bend-terrain", f"dist/textures/sha256/{f.name}")

    neutral_dir = PROD_DIR / "base-tiles/neutral"
    if neutral_dir.is_dir():
        for f in sorted(neutral_dir.glob("*.10d")):
            register_copy(f"/production/base-tiles/neutral/{f.name}", "eco-intent", "cotter-bend-terrain", f"dist/base-tiles/neutral/{f.name}")

    aaa_tex_dir = PROD_DIR / "aaa-proof/textures"
    if aaa_tex_dir.is_dir():
        for f in sorted(aaa_tex_dir.glob("*.png")):
            register_copy(f"/production/aaa-proof/textures/{f.name}", "eco-intent", "cotter-woodland-foliage-assemblage", f"dist/textures/{f.name}")

    register_copy("/production/terrain-v2/catchment-600m-water.10d", "eco-intent", "cotter-bend-river", "dist/variants/catchment-600m-water.10d")
    register_copy("/production/terrain-v2/textures/water-albedo.png", "eco-intent", "cotter-bend-river", "dist/textures/water-albedo.png")
    register_copy("/production/terrain-v2/textures/water-normal.png", "eco-intent", "cotter-bend-river", "dist/textures/water-normal.png")
    register_copy("/production/terrain-v2/textures/water-orm.png", "eco-intent", "cotter-bend-river", "dist/textures/water-orm.png")
    register_copy("/production/cotter-drive/cotter-river-gis-f031820d7b10.10d", "eco-intent", "cotter-bend-river", "dist/variants/cotter-river-gis-f031820d7b10.10d")
    register_copy("/production/holographic-v2/aa2993454a4e8728c7b7c5f974c6449379814e05d25b6ac885b16d2c3deec783.10d", "eco-intent", "cotter-bend-river", "dist/variants/aa2993454a4e8728c7b7c5f974c6449379814e05d25b6ac885b16d2c3deec783.10d")
    register_upgraded("/production/lush-woodland/water.bin", "eco-intent", "cotter-bend-river", "dist/variants/lush-woodland-water.hmc")

    for fname in ("touring-wagon-ion-plume.10d", "touring-wagon-mib-pods.10d", "touring-wagon-nav-guide.10d", "touring-wagon-warp-bubble.10d"):
        register_copy(f"/production/space-camp/{fname}", "poiesis", "station-wagon-field-car", f"dist/variants/{fname}")

    register_copy("/production/space-camp/ocs-booster-plume.10d", "poiesis", "ocs-star-taxi", "dist/variants/ocs-booster-plume.10d")
    register_copy("/production/space-camp/eva-pilot-seated.10d", "poiesis", "eva-orbital-flight-suit", "dist/variants/eva-pilot-seated.10d")
    register_copy("/production/space-camp/heliosphere-coupling.emf", "eco-intent", "celestial-sun-activity", "dist/variants/heliosphere-coupling.emf")
    register_copy("/production/space-camp/celestial-earth-atmosphere.10d", "eco-intent", "celestial-earth", "dist/variants/celestial-earth-atmosphere.10d")
    register_copy("/production/cotter-drive/assets/explorer-male-v3-skl1-8645eee1a005.10d", "poiesis", "field-studio-explorer-kit", "dist/variants/explorer-male-v3-skl1-8645eee1a005.10d")
    register_copy("/production/cotter-drive/assets/explorer-female-v3-skl1-dcdeb30eca08.10d", "poiesis", "field-studio-explorer-kit", "dist/variants/explorer-female-v3-skl1-dcdeb30eca08.10d")
    register_copy("/production/cotter-drive/assets/vintage-windup-camper-1980s-36903009079c.10d", "poiesis", "vintage-windup-camper-1980s", "dist/variants/vintage-windup-camper-1980s-36903009079c.10d")

    # 2. Space-camp celestial bodies, orbital traffic & star taxi -> upgraded standalone repos
    space_camp_slugs = [
        "celestial-earth",
        "celestial-moon",
        "celestial-sun",
        "celestial-sun-activity",
        "celestial-venus",
        "celestial-mars",
        "celestial-jupiter",
        "celestial-saturn",
        "earth-magnetosphere",
        "ocs-star-taxi",
        "orbital-roadster-exhibit",
        "orbital-habitat",
        "orbital-comms-sat",
        "orbital-eo-sat",
        "orbital-cubesat",
        "orbital-rocket-body",
        "orbital-panel-debris",
        "orbital-shard-debris",
    ]
    for slug in space_camp_slugs:
        dom = find_domain_for_slug(slug)
        if not dom:
            raise RuntimeError(f"Missing standalone repo for space-camp slug {slug}")
        register_upgraded(f"/production/space-camp/{slug}.10d", dom, slug, f"dist/{slug}.10d")
        pbr_cand = repo_dir_for(dom, slug) / "dist" / f"{slug}-pbr.10d"
        if pbr_cand.is_file():
            register_upgraded(f"/production/space-camp/{slug}-pbr.10d", dom, slug, f"dist/{slug}-pbr.10d")
        emf_cand = repo_dir_for(dom, slug) / "dist" / f"{slug}-field.emf"
        if emf_cand.is_file():
            register_upgraded(f"/production/space-camp/{slug}.emf", dom, slug, f"dist/{slug}-field.emf")

    for rslug in ("river-granite-boulder-cluster", "river-cobble-shingle-bar", "river-riffle-foam-rocks"):
        register_copy(f"/production/river-habitat/{rslug}.10d", "eco-intent", "cotter-river-riparian-substrate", f"dist/variants/{rslug}.10d")
    for c_rfile in (
        "river-cobble-shingle-bar-d7f490431800.10d",
        "river-granite-boulder-cluster-f642b8b25929.10d",
        "river-riffle-foam-rocks-ab640af692d2.10d",
    ):
        register_copy(f"/production/cotter-drive/assets/{c_rfile}", "eco-intent", "cotter-river-riparian-substrate", f"dist/variants/{c_rfile}")
    register_copy(
        "/production/cotter-drive/assets/cotter-river-access-steps-43936e0e3983.10d",
        "poiesis",
        "cotter-road-corridor",
        "dist/variants/cotter-river-access-steps-43936e0e3983.10d",
    )

    # 3. Civics-kit leaf HMCs -> upgraded standalone dist/<slug>.hmc
    civics_botanical_aliases = {
        "citrus-tree": ("eco-intent", "citrus-sinensis"),
        "jatropha-stand": ("eco-intent", "jatropha-curcas"),
        "orchard-fruit-tree": ("eco-intent", "malus-domestica"),
        "pongamia-tree": ("eco-intent", "millettia-pinnata"),
        "powered-site-bay": ("poiesis", "community-powered-site-bay"),
    }
    civics_place = (DATA_EWM / "civics-grounds/place.n3").read_text(encoding="utf-8")
    for m in sorted(set(re.findall(r"/production/civics-kit/([a-z0-9-]+)\.hmc", civics_place))):
        if m in civics_botanical_aliases:
            dom, target_slug = civics_botanical_aliases[m]
        else:
            dom = find_domain_for_slug(m)
            target_slug = m
        if not dom:
            raise RuntimeError(f"Missing standalone repo for civics-kit {m}")
        register_upgraded(f"/production/civics-kit/{m}.hmc", dom, target_slug, f"dist/{target_slug}.hmc")
    register_upgraded("/production/civics-kit/powered-site-bay.hmc", "poiesis", "community-powered-site-bay", "dist/community-powered-site-bay.hmc")

    # 4. Journeys assets & previews
    register_upgraded("/production/journeys/camp-route-marker-low-4c9ff01e3b38.10d", "poiesis", "camp-route-marker", "dist/lods/lod2.10d", max_bytes=bwt.MAX_SCENERY_BYTES)
    register_upgraded("/production/journeys/camp-route-marker-three-quarter.png", "poiesis", "camp-route-marker", "previews/three-quarter-view-assumed.png")
    register_upgraded("/production/cotter-drive/cotter-picnic-shelter-1ec858c18d2f.10d", "poiesis", "cotter-picnic-shelter", "dist/cotter-picnic-shelter-pbr.10d", max_bytes=bwt.MAX_SCENERY_BYTES)
    register_upgraded("/production/cotter-drive/cotter-shelter-preview-e600e42806b8.png", "poiesis", "cotter-picnic-shelter", "previews/three-quarter-view-assumed.png")

    # 5. Catalog, Place N3s, Lush-Woodland scene.ttl, and World-Tiles scenery items
    def map_asset_pair(aid: str, old_url: str, max_bytes: int | None = None) -> None:
        if old_url in url_map or not old_url.startswith("/production/"):
            return
        if aid in ("player-explorer-male", "player-explorer-female"):
            fname = Path(old_url).name
            register_copy(old_url, "poiesis", "field-studio-explorer-kit", f"dist/variants/{fname}")
            return
        if aid == "vintage-windup-camper-1980s":
            fname = Path(old_url).name
            register_copy(old_url, "poiesis", "vintage-windup-camper-1980s", f"dist/variants/{fname}")
            return
        for prefix, dom, slug in LEAF_OWNER_BY_ID:
            if aid == prefix or aid.startswith(prefix):
                fname = Path(old_url).name
                register_copy(old_url, dom, slug, f"dist/variants/{fname}")
                return
        if aid in WHOLE_ASSET_OWNER:
            dom, slug = WHOLE_ASSET_OWNER[aid]
            register_upgraded(old_url, dom, slug, max_bytes=max_bytes)
            return
        stripped = aid[len("cotter-") :] if aid.startswith("cotter-") else aid
        dom = find_domain_for_slug(stripped)
        if dom:
            register_upgraded(old_url, dom, stripped, max_bytes=max_bytes)
            return
        raise KeyError(f"Unmapped asset id {aid!r} -> {old_url!r}")

    cat_txt = (DATA_EWM / "catalog.ttl").read_text(encoding="utf-8")
    cat_ids = dict(re.findall(r"<([^>]+)>\s+<https://webizen\.au/relation/id>\s+\"([^\"]+)\"", cat_txt))
    for subj, old_url in re.findall(r"<([^>]+)>\s+<https://webizen\.au/relation/url>\s+\"(/production/[^\"]+)\"", cat_txt):
        aid = cat_ids.get(subj, subj.rsplit("/", 1)[-1])
        map_asset_pair(aid, old_url)

    wt_data = json.loads((DATA_EWM / "world-tiles.json").read_text(encoding="utf-8"))
    for tile in wt_data.get("tiles", []):
        for sc in tile.get("scenery", []):
            map_asset_pair(sc["id"], sc["url"], max_bytes=bwt.MAX_SCENERY_BYTES)

    scene_ttl = PROD_DIR / "lush-woodland/scene.ttl"
    if scene_ttl.is_file():
        stxt = scene_ttl.read_text(encoding="utf-8")
        s_ids = dict(re.findall(r"<([^>]+)>\s+<https://webizen\.au/relation/id>\s+\"([^\"]+)\"", stxt))
        for subj, old_url in re.findall(r"<([^>]+)>\s+<https://webizen\.au/relation/url>\s+\"(/production/[^\"]+)\"", stxt):
            aid = s_ids.get(subj, subj.rsplit("/", 1)[-1])
            map_asset_pair(aid, old_url)

    def _walk_json_urls(node: Any) -> None:
        if isinstance(node, dict):
            u = node.get("url")
            if isinstance(u, str) and u.startswith("/production/"):
                aid = node.get("id") or Path(u).stem.split("-lod")[0].split("-aboveground")[0].rsplit("-", 1)[0]
                map_asset_pair(str(aid), u, max_bytes=bwt.MAX_SCENERY_BYTES)
            for v in node.values():
                _walk_json_urls(v)
        elif isinstance(node, list):
            for v in node:
                _walk_json_urls(v)

    for extra_json in (PROD_DIR / "cotter-drive/scene.json", PROD_DIR / "cotter-drive/region.json"):
        if extra_json.is_file():
            _walk_json_urls(json.loads(extra_json.read_text(encoding="utf-8")))

    return url_map, touched_repos


def migrate_fields_and_plenum_registries(url_map: dict[str, dict[str, Any]], touched_repos: set[tuple[str, str]]) -> None:
    """Migrate `aaa-field` metadata to `data/ewm/fields/` and Plenum test/runtime registries to `data/ewm/plenum/`."""
    # 1. data/ewm/fields/
    fields_dir = DATA_EWM / "fields"
    fields_dir.mkdir(parents=True, exist_ok=True)
    for rel_src, rel_dst in [
        ("aaa-field/admission.json", "admission.json"),
        ("aaa-field/light-field.vibe", "light-field.vibe"),
        ("aaa-field/assets/slice-x.png", "assets/slice-x.png"),
        ("aaa-field/assets/slice-y.png", "assets/slice-y.png"),
        ("aaa-field/assets/slice-z.png", "assets/slice-z.png"),
        ("aaa-field/assets/magnitude-volume.png", "assets/magnitude-volume.png"),
    ]:
        src = PROD_DIR / rel_src
        dst = fields_dir / rel_dst
        if src.is_file():
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)

    fman_src = PROD_DIR / "aaa-field/manifest.json"
    fman_dst = fields_dir / "manifest.json"
    if fman_src.is_file() or fman_dst.is_file():
        raw = (fman_src if fman_src.is_file() else fman_dst).read_text(encoding="utf-8")
        raw = raw.replace("/production/aaa-field/assets/light-field.emf", url_map["/production/aaa-field/assets/light-field.emf"]["url"])
        raw = raw.replace("/production/aaa-field/", "/data/ewm/fields/")
        fman_dst.write_text(raw, encoding="utf-8", newline="\n")

    # 2. data/ewm/gis/cotter-{region,scene}.json (for build_world_tiles.py)
    gis_dir = DATA_EWM / "gis"
    gis_dir.mkdir(parents=True, exist_ok=True)
    def _rewrite_json_node(node: Any) -> None:
        if isinstance(node, dict):
            old_u = node.get("url")
            if isinstance(old_u, str) and old_u in url_map:
                info = url_map[old_u]
                node["url"] = info["url"]
                if "sha256" in node:
                    node["sha256"] = info["sha256"]
                if "bytes" in node:
                    node["bytes"] = info["bytes"]
            for v in node.values():
                _rewrite_json_node(v)
        elif isinstance(node, list):
            for v in node:
                _rewrite_json_node(v)

    reg_src = PROD_DIR / "cotter-drive/region.json"
    if reg_src.is_file():
        rdata = json.loads(reg_src.read_text(encoding="utf-8"))
        _rewrite_json_node(rdata)
        rtxt = json.dumps(rdata, ensure_ascii=False, indent=2) + "\n"
        for old_u, info in url_map.items():
            rtxt = rtxt.replace(old_u, info["url"])
        (gis_dir / "cotter-region.json").write_text(rtxt, encoding="utf-8", newline="\n")

    scn_src = PROD_DIR / "cotter-drive/scene.json"
    if scn_src.is_file():
        sdata = json.loads(scn_src.read_text(encoding="utf-8"))
        for asset in sdata.get("assets", []):
            old_u = asset.get("url", "")
            if old_u in url_map:
                info = url_map[old_u]
                asset["url"] = info["url"]
                asset["sha256"] = info["sha256"]
                if "bytes" in asset:
                    asset["bytes"] = info["bytes"]
        stxt_out = json.dumps(sdata, ensure_ascii=False, indent=2) + "\n"
        for old_u, info in url_map.items():
            stxt_out = stxt_out.replace(old_u, info["url"])
        (gis_dir / "cotter-scene.json").write_text(stxt_out, encoding="utf-8", newline="\n")

    # 3. data/ewm/plenum/{era-fleet-descriptors,buddy-companion-profile,audio-cues,civics-au-zone-manifest}.json
    plenum_dir = DATA_EWM / "plenum"
    plenum_dir.mkdir(parents=True, exist_ok=True)

    era_src = PROD_DIR / "cotter-drive/era-fleet-descriptors.json"
    if era_src.is_file():
        edata = json.loads(era_src.read_text(encoding="utf-8"))
        for v in edata.get("vehicles", []):
            slug = v["slug"]
            new_u = f"/poiesis/{slug}/dist/{slug}-pbr.10d"
            sha, size = sha256_file(resolve_served_url(new_u))
            a = v.get("asset", {})
            a["cotter_10d_url"] = new_u
            a["sha256"] = sha
            if "bytes" in a:
                a["bytes"] = size
            for k in list(a.keys()):
                if isinstance(a[k], str) and a[k].startswith("/production/"):
                    if k.endswith(".png") or a[k].endswith(".png"):
                        a[k] = f"/poiesis/{slug}/previews/three-quarter-view-assumed.png"
                    elif a[k].endswith(".n3"):
                        a[k] = f"/poiesis/{slug}/ontology/artefact.n3"
                    elif a[k].endswith(".yaml"):
                        a[k] = f"/poiesis/{slug}/manifest.q42.yaml"
                    else:
                        a[k] = new_u
        beh_src = PROD_DIR / "world-expansion-neural/behaviours.n3"
        if beh_src.is_file():
            shutil.copy2(beh_src, plenum_dir / "behaviours.n3")
        etxt = json.dumps(edata, ensure_ascii=False, indent=2) + "\n"
        etxt = etxt.replace("/production/world-expansion-neural/behaviours.n3", "/data/ewm/plenum/behaviours.n3")
        (plenum_dir / "era-fleet-descriptors.json").write_text(etxt, encoding="utf-8", newline="\n")

    buddy_src = PROD_DIR / "cotter-drive/buddy-companion-profile.json"
    if buddy_src.is_file():
        bdata = json.loads(buddy_src.read_text(encoding="utf-8"))
        slug = "canis-lupus-familiaris-border-collie"
        new_u = f"/intenteco/{slug}/dist/{slug}-pbr.10d"
        sha, size = sha256_file(resolve_served_url(new_u))
        if isinstance(bdata.get("asset"), dict):
            bdata["asset"]["cotter_10d_url"] = new_u
            bdata["asset"]["sha256"] = sha
            if "bytes" in bdata["asset"]:
                bdata["asset"]["bytes"] = size
            for k, val in list(bdata["asset"].items()):
                if isinstance(val, str) and val.startswith("/production/"):
                    bdata["asset"][k] = new_u
        btxt = json.dumps(bdata, ensure_ascii=False, indent=2) + "\n"
        btxt = re.sub(r"/production/[^\"]+", new_u, btxt)
        (plenum_dir / "buddy-companion-profile.json").write_text(btxt, encoding="utf-8", newline="\n")

    audio_src = PROD_DIR / "world-expansion-neural/audio/audio-cues.json"
    if audio_src.is_file():
        adata = json.loads(audio_src.read_text(encoding="utf-8"))
        wav_owner_map = {
            "magpie-carol.wav": ("eco-intent", "gymnorhina-tibicen"),
            "kookaburra-chorus.wav": ("eco-intent", "dacelo-novaeguineae"),
            "fairywren-trill.wav": ("eco-intent", "malurus-cyaneus"),
            "currawong-call.wav": ("eco-intent", "strepera-graculina"),
            "cockatoo-screech.wav": ("eco-intent", "cacatua-galerita"),
            "raven-caw.wav": ("eco-intent", "corvus-coronoides"),
            "buddy-greet.wav": ("eco-intent", "canis-lupus-familiaris-border-collie"),
            "era-car-idle.wav": ("poiesis", "compact-cabriolet-1998-red"),
        }
        wav_url_replacements: dict[str, str] = {}
        for cue in adata.get("cues", []):
            old_wav = cue.get("url", "")
            wav_name = Path(old_wav).name
            dom, slug = wav_owner_map.get(wav_name, ("eco-intent", "cotter-woodland-foliage-assemblage"))
            new_wav_url = f"{url_prefix_for(dom)}/{slug}/dist/audio/{wav_name}"
            wav_url_replacements[old_wav] = new_wav_url
            wav_src = PROD_DIR / old_wav.lstrip("/")
            wav_dst = repo_dir_for(dom, slug) / "dist" / "audio" / wav_name
            if copy_if_present(wav_src, wav_dst):
                touched_repos.add((dom, slug))
                wsha, wbytes = sha256_file(wav_dst)
                if "sha256" in cue:
                    cue["sha256"] = wsha
                if "bytes" in cue:
                    cue["bytes"] = wbytes
            cue["url"] = new_wav_url
        atxt = json.dumps(adata, ensure_ascii=False, indent=2) + "\n"
        for old_w, new_w in wav_url_replacements.items():
            atxt = atxt.replace(old_w, new_w)
        (plenum_dir / "audio-cues.json").write_text(atxt, encoding="utf-8", newline="\n")

    civ_src = PROD_DIR / "civics-au/civics-au-zone-manifest.json"
    if civ_src.is_file():
        ctxt = civ_src.read_text(encoding="utf-8")
        ctxt = ctxt.replace("/production/zones/community-grounds.hmc", "/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc")
        for old_u, info in url_map.items():
            ctxt = ctxt.replace(old_u, info["url"])
        ctxt = re.sub(
            r"/production/civics-kit/([a-z0-9-]+)\.hmc",
            lambda m: f"{url_prefix_for(find_domain_for_slug(m.group(1)) or 'poiesis')}/{m.group(1)}/dist/{m.group(1)}.hmc",
            ctxt,
        )
        (plenum_dir / "civics-au-zone-manifest.json").write_text(ctxt, encoding="utf-8", newline="\n")


def rewrite_subject_triples_text(text: str, url_map: dict[str, dict[str, Any]]) -> str:
    """Rewrite `/production/...` URLs in line-oriented N3/TTL files and refresh `sha256` & `bytes` on matching subjects."""
    # Identify which subjects map to an upgraded URL so we update their sha256 & bytes lines too
    subj_to_info: dict[str, dict[str, Any]] = {}
    url_line_re = re.compile(r'^(\S+)\s+(\S*(?:url|Url|waterGeometry)>?)\s+"(/production/[^"]+)"')
    for line in text.splitlines():
        m = url_line_re.match(line.strip())
        if m:
            subj, _pred, old_url = m.group(1), m.group(2), m.group(3)
            if old_url in url_map:
                subj_to_info[subj] = url_map[old_url]

    out_lines: list[str] = []
    sha_pred_re = re.compile(r"^(\S+)\s+(\S*sha256>?)\s+\"[0-9a-f]{64}\"(.*)$")
    bytes_pred_re = re.compile(r"^(\S+)\s+(\S*bytes>?)\s+(\d+|\"\d+\"(?:\^\^\S+)?)(.*)$")

    for line in text.splitlines():
        stripped = line.strip()
        m_sha = sha_pred_re.match(stripped)
        if m_sha and m_sha.group(1) in subj_to_info:
            info = subj_to_info[m_sha.group(1)]
            out_lines.append(f'{m_sha.group(1)} {m_sha.group(2)} "{info["sha256"]}"{m_sha.group(3)}')
            continue
        m_bytes = bytes_pred_re.match(stripped)
        if m_bytes and m_bytes.group(1) in subj_to_info:
            info = subj_to_info[m_bytes.group(1)]
            val_tok = m_bytes.group(3)
            if val_tok.startswith('"'):
                new_val = re.sub(r'^"\d+"', f'"{info["bytes"]}"', val_tok)
            else:
                new_val = str(info["bytes"])
            out_lines.append(f"{m_bytes.group(1)} {m_bytes.group(2)} {new_val}{m_bytes.group(4)}")
            continue

        new_line = line
        for old_u, info in url_map.items():
            if old_u in new_line:
                new_line = new_line.replace(old_u, info["url"])
        out_lines.append(new_line)

    return "\n".join(out_lines) + "\n"


def rebuild_community_grounds_zone(url_map: dict[str, dict[str, Any]], touched_repos: set[tuple[str, str]]) -> dict[str, Any]:
    """Rewrite `data/ewm/civics-grounds/place.n3`, compile `place.q42`, and seal `community-grounds.hmc` in `poiesis/community-grounds-kit/dist/zones/`."""
    zone_hmc_rel = "dist/zones/community-grounds.hmc"
    zone_hmc_url = f"/poiesis/community-grounds-kit/{zone_hmc_rel}"
    kit_q42_path = POI_ROOT / "community-grounds-kit" / "dist" / "artefact.q42"
    if not kit_q42_path.is_file():
        kit_q42_path = POI_ROOT / "community-grounds-kit" / "dist" / "index.q42"
    kit_sha, _ = sha256_file(kit_q42_path)

    place_n3 = DATA_EWM / "civics-grounds/place.n3"
    txt = place_n3.read_text(encoding="utf-8")
    txt = txt.replace('"/production/zones/community-grounds.hmc"', f'"{zone_hmc_url}"')
    txt = re.sub(r'ocs:kitSealedSha256\s+"[0-9a-f]{64}"', f'ocs:kitSealedSha256 "{kit_sha}"', txt)
    for old_u, info in url_map.items():
        if old_u.startswith("/production/civics-kit/"):
            txt = txt.replace(f'"{old_u}"', f'"{info["url"]}"')
    place_n3.write_text(txt, encoding="utf-8", newline="\n")

    place_q42 = DATA_EWM / "civics-grounds/place.q42"
    place_res = awc.compile_n3_to_q42(place_n3, place_q42, base_iri="https://webizen.au/")

    zone_hmc_dst = POI_ROOT / "community-grounds-kit" / zone_hmc_rel
    if not SYNTH_EXE.is_file():
        raise RuntimeError(
            f"Canonical Synth CLI binary required at {SYNTH_EXE} (ad-hoc Python HMC packers are retired in SOTA-13A)"
        )
    kit_repo = POI_ROOT / "community-grounds-kit"
    run_synth = subprocess.run(
        [
            str(SYNTH_EXE),
            "upgrade-assets",
            "--root",
            str(kit_repo),
            "--subject-domain",
            "manufactured-property",
            "--dry-run",
            "false",
        ],
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=300,
    )
    if run_synth.returncode != 0 or not zone_hmc_dst.is_file():
        raise RuntimeError(
            run_synth.stderr.strip()
            or run_synth.stdout.strip()
            or f"synth upgrade-assets failed to seal {zone_hmc_dst}"
        )
    verify_run = subprocess.run(
        [
            sys.executable,
            str(ROOT / "tooling/ci/verify_corpus_hmc.py"),
            "--inspect-file",
            str(zone_hmc_dst),
        ],
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=120,
    )
    if verify_run.returncode != 0:
        raise RuntimeError(verify_run.stderr.strip() or verify_run.stdout.strip())
    touched_repos.add(("poiesis", "community-grounds-kit"))
    zsha, zsize = sha256_file(zone_hmc_dst)
    url_map["/production/zones/community-grounds.hmc"] = {
        "url": zone_hmc_url,
        "sha256": zsha,
        "bytes": zsize,
        "mode": "repacked_compositional_zone_hmc",
    }
    return {"zone_hmc_url": zone_hmc_url, "sha256": zsha, "bytes": zsize, "place_quins": place_res["quins"]}


def author_and_compile_realms(url_map: dict[str, dict[str, Any]]) -> dict[str, Any]:
    """Author compact delta realm `.n3` ontologies referencing `base-realm.n3` and compile full `.q42` volumes."""
    realms_dir = DATA_EWM / "realms"
    realms_dir.mkdir(parents=True, exist_ok=True)
    results: dict[str, Any] = {}

    # Shared upgraded woodland scene graph stored once in base-realm.n3 (zero /production/ paths)
    src_scene_ttl = PROD_DIR / "lush-woodland/scene.ttl"
    base_realm_n3 = realms_dir / "base-realm.n3"
    existing_realm_n3 = base_realm_n3 if base_realm_n3.is_file() else realms_dir / "field-studio-camp.n3"
    raw_scene = (src_scene_ttl if src_scene_ttl.is_file() else existing_realm_n3).read_text(encoding="utf-8")
    upgraded_scene = rewrite_subject_triples_text(raw_scene, url_map)
    if "/production/" in upgraded_scene:
        leftovers = sorted(set(re.findall(r"/production/[^\s\">]+", upgraded_scene)))
        raise RuntimeError(f"Unrewritten /production/ paths in base-realm.n3: {leftovers}")

    if upgraded_scene.lstrip().startswith("# Copyright"):
        base_content = upgraded_scene
    else:
        base_content = "# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0\n" + upgraded_scene
    if not base_content.endswith("\n"):
        base_content += "\n"
    base_realm_n3.write_text(base_content, encoding="utf-8", newline="\n")
    base_line_count = len(base_content.splitlines())
    base_sha256 = hashlib.sha256(base_realm_n3.read_bytes()).hexdigest()

    realm_deltas: list[tuple[str, str]] = [
        (
            "field-studio-camp",
            "# Zero-JSON Public Realm Scene Volume — Field Studio Camp & Riparian Woodland\n",
        ),
        (
            "public-field-atlas",
            "# Zero-JSON Public Spatial Field Atlas Realm — qualia://spatial/webizen\n"
            "<qualia://spatial/webizen/realm/public-field-atlas> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://webizen.au/ontology/ocs#PublicRealm> .\n"
            '<qualia://spatial/webizen/realm/public-field-atlas> <http://www.w3.org/2000/01/rdf-schema#label> "Webizen Public Spatial Field Atlas" .\n'
            '<qualia://spatial/webizen/realm/public-field-atlas> <https://webizen.au/ontology/ocs#spatialGraphVolume> "/data/ewm/spatial-graph.q42" .\n'
            '<qualia://spatial/webizen/realm/public-field-atlas> <https://webizen.au/ontology/ocs#defaultZone> <qualia://spatial/webizen/field-studio/riparian-creek> .\n'
            '<qualia://spatial/webizen/realm/public-field-atlas> <https://webizen.au/ontology/ocs#anonymousWebsiteAccess> "true" .\n'
            '<qualia://spatial/webizen/realm/public-field-atlas> <https://webizen.au/ontology/ocs#sanctuaryStagingMount> <sanctuary://qap/staging/collected> .\n',
        ),
        (
            "cotter-community-grounds",
            "# Zero-JSON Public Realm — Cotter Corridor & Community Grounds (5-Epoch REQ-CIVICS-001)\n"
            "<qualia://spatial/webizen/realm/cotter-community-grounds> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://webizen.au/ontology/ocs#PublicRealm> .\n"
            '<qualia://spatial/webizen/realm/cotter-community-grounds> <http://www.w3.org/2000/01/rdf-schema#label> "Cotter Corridor & Community Grounds Realm" .\n'
            '<qualia://spatial/webizen/realm/cotter-community-grounds> <https://webizen.au/ontology/ocs#spatialGraphVolume> "/data/ewm/spatial-graph.q42" .\n'
            '<qualia://spatial/webizen/realm/cotter-community-grounds> <https://webizen.au/ontology/ocs#defaultZone> <qualia://spatial/webizen/cotter-corridor/community-grounds> .\n'
            '<qualia://spatial/webizen/realm/cotter-community-grounds> <https://webizen.au/ontology/ocs#zoneBundleUrl> "/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc" .\n'
            '<qualia://spatial/webizen/realm/cotter-community-grounds> <https://webizen.au/ontology/ocs#anonymousWebsiteAccess> "true" .\n',
        ),
        (
            "heliosphere-tour",
            "# Zero-JSON Public Realm — Heliosphere & Planetary ICRF Tour\n"
            "<qualia://spatial/webizen/realm/heliosphere-tour> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://webizen.au/ontology/ocs#PublicRealm> .\n"
            '<qualia://spatial/webizen/realm/heliosphere-tour> <http://www.w3.org/2000/01/rdf-schema#label> "Heliosphere & Planetary ICRF Tour Realm" .\n'
            '<qualia://spatial/webizen/realm/heliosphere-tour> <https://webizen.au/ontology/ocs#spatialGraphVolume> "/data/ewm/spatial-graph.q42" .\n'
            '<qualia://spatial/webizen/realm/heliosphere-tour> <https://webizen.au/ontology/ocs#defaultZone> <qualia://spatial/webizen/heliosphere/earth-orbit> .\n'
            '<qualia://spatial/webizen/realm/heliosphere-tour> <https://webizen.au/ontology/ocs#orbitalCatalogVolume> "/data/ewm/space-camp/orbital-catalog.q42" .\n'
            '<qualia://spatial/webizen/realm/heliosphere-tour> <https://webizen.au/ontology/ocs#spaceWeatherVolume> "/data/ewm/space-camp/space-weather-coupling.q42" .\n'
            '<qualia://spatial/webizen/realm/heliosphere-tour> <https://webizen.au/ontology/ocs#anonymousWebsiteAccess> "true" .\n',
        ),
    ]

    # Write compact delta `.n3` files on disk, but compile each `.q42` from base_content + delta.
    with tempfile.TemporaryDirectory(prefix="webizen_realm_compile_") as tmp_dir:
        tmp_path = Path(tmp_dir)
        for slug, delta_meta in realm_deltas:
            delta_n3 = (
                "# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0\n"
                f"# Compact realm delta graph; base shared triples live in base-realm.n3 ({base_line_count} lines, sha256:{base_sha256}).\n"
                f'<qualia://spatial/webizen/realm/{slug}> <https://webizen.au/ontology/ocs#extendsBaseGraph> "/data/ewm/realms/base-realm.n3" .\n'
                f"{delta_meta}"
            )
            realm_n3 = realms_dir / f"{slug}.n3"
            realm_q42 = realms_dir / f"{slug}.q42"
            realm_n3.write_text(delta_n3, encoding="utf-8", newline="\n")

            merged_n3 = tmp_path / f"{slug}.n3"
            merged_n3.write_text(delta_n3 + base_content, encoding="utf-8", newline="\n")
            results[slug] = compile_facts_via_q42_web(merged_n3, realm_q42)

    return results


def author_and_compile_construct_graph() -> dict[str, Any]:
    """Author `data/ewm/spatial-graph.n3` + `data/ewm/spatial-directory.n3` and compile `.q42` volumes."""
    zone_bundle = "/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc"
    zones = [
        # (slug, manifold, hmc_url, realm_vibe, realm_q42, spawn, yaw, regime, epoch, epistemic, trigger_r, label)
        ("cotter-corridor/community-grounds", "M1", zone_bundle, "/realms/cotter-community-grounds.vibe", "/data/ewm/realms/cotter-community-grounds.q42", [52.0, 4.2, 148.0], -0.85, "LocalEnu", "present", "CalibratedMeasurement", 650.0, "Community Grounds"),
        ("cotter-corridor/skid-plant", "M1", zone_bundle, "/realms/cotter-community-grounds.vibe", "/data/ewm/realms/cotter-community-grounds.q42", [57.0, 4.2, 128.9], 0.0, "LocalEnu", "nearFuture", "Counterfactual", 450.0, "ISO-Skid Plant & Microgrid Row"),
        ("cotter-corridor/living-water", "M1", zone_bundle, "/realms/cotter-community-grounds.vibe", "/data/ewm/realms/cotter-community-grounds.q42", [77.0, 4.2, 154.9], 0.40, "LocalEnu", "nearFuture", "Counterfactual", 450.0, "Living Water & Reed-Bed Loop"),
        ("cotter-corridor/river-pontoon", "M1", zone_bundle, "/realms/cotter-community-grounds.vibe", "/data/ewm/realms/cotter-community-grounds.q42", [58.0, 0.22, 172.9], 1.57, "LocalEnu", "present", "CalibratedMeasurement", 350.0, "Cotter River Pontoon"),
        ("cotter-corridor/stromlo-ridge", "M1", "/poiesis/cotter-picnic-shelter/dist/cotter-picnic-shelter.hmc", "/realms/cotter-community-grounds.vibe", "/data/ewm/realms/cotter-community-grounds.q42", [-185.0, 36.0, -210.0], 0.78, "LocalEnu", "present", "Empirical", 800.0, "Mount Stromlo & Cotter Bend Overlook"),
        ("field-studio/riparian-creek", "M2", "/intenteco/cotter-woodland-foliage-assemblage/dist/cotter-woodland-foliage-assemblage.hmc", "/realms/field-studio-camp.vibe", "/data/ewm/realms/field-studio-camp.q42", [0.0, 2.0, 16.0], 0.0, "LocalEnu", "present", "ModelEstimate", 500.0, "Field Studio Riparian Creek"),
        ("field-studio/star-taxi-pad", "M2", "/poiesis/ocs-star-taxi/dist/ocs-star-taxi.hmc", "/realms/field-studio-camp.vibe", "/data/ewm/realms/field-studio-camp.q42", [-18.0, 4.49, 31.0], 0.0, "LocalEnu", "present", "Fictional", 350.0, "OCS Star Taxi Pad"),
        ("field-studio/canopy-pavilion", "M2", "/poiesis/canopy-timber-pavilion/dist/canopy-timber-pavilion.hmc", "/realms/field-studio-camp.vibe", "/data/ewm/realms/field-studio-camp.q42", [-20.0, 6.0, -16.0], 0.0, "LocalEnu", "present", "ModelEstimate", 350.0, "Woodland Canopy Timber Pavilion"),
        ("field-studio/commons-crossing", "M2", "/poiesis/timber-truss-footbridge/dist/timber-truss-footbridge.hmc", "/realms/field-studio-camp.vibe", "/data/ewm/realms/field-studio-camp.q42", [-17.0, 5.0, 6.0], 0.0, "LocalEnu", "present", "ModelEstimate", 350.0, "Commons Creek Footbridge Crossing"),
        ("plenum/canberra-parliamentary-triangle", "M3", "/poiesis/canberra-parliament-house/dist/canberra-parliament-house.hmc", "/realms/public-field-atlas.vibe", "/data/ewm/realms/public-field-atlas.q42", [16120.0, 575.0, -2100.0], 0.0, "LocalEnu", "present", "Empirical", 1200.0, "Canberra Parliamentary Triangle & Civics Spine"),
        ("heliosphere/earth-orbit", "M0", "/intenteco/celestial-earth/dist/celestial-earth.hmc", "/realms/heliosphere-tour.vibe", "/data/ewm/realms/heliosphere-tour.q42", [0.0, 12500000.0, 0.0], 0.0, "PlanetaryWgs84", "present", "Empirical", 50000000.0, "Earth Orbit (12,500 km)"),
        ("heliosphere/moon", "M0", "/intenteco/celestial-moon/dist/celestial-moon.hmc", "/realms/heliosphere-tour.vibe", "/data/ewm/realms/heliosphere-tour.q42", [241295645.76, -291327786.48, -138211424.17], 0.0, "HeliocentricIcrf", "present", "Empirical", 500000000.0, "Moon (Luna / JPL 301)"),
        ("heliosphere/venus", "M0", "/intenteco/celestial-venus/dist/celestial-venus.hmc", "/realms/heliosphere-tour.vibe", "/data/ewm/realms/heliosphere-tour.q42", [-65421000000.0, 84215000000.0, 38120000000.0], 0.0, "HeliocentricIcrf", "present", "Empirical", 5000000000.0, "Venus (JPL 299)"),
        ("heliosphere/mars", "M0", "/intenteco/celestial-mars/dist/celestial-mars.hmc", "/realms/heliosphere-tour.vibe", "/data/ewm/realms/heliosphere-tour.q42", [-72391939208.31, 208026428048.87, 97369318095.57], 0.0, "HeliocentricIcrf", "present", "Empirical", 5000000000.0, "Mars (JPL 499)"),
        ("heliosphere/jupiter", "M0", "/intenteco/celestial-jupiter/dist/celestial-jupiter.hmc", "/realms/heliosphere-tour.vibe", "/data/ewm/realms/heliosphere-tour.q42", [-560795605487.64, 514290106885.72, 234089644457.49], 0.0, "HeliocentricIcrf", "present", "Empirical", 25000000000.0, "Jupiter (JPL 599)"),
        ("heliosphere/saturn", "M0", "/intenteco/celestial-saturn/dist/celestial-saturn.hmc", "/realms/heliosphere-tour.vibe", "/data/ewm/realms/heliosphere-tour.q42", [1375309264216.08, 300767025613.41, 65000023618.90], 0.0, "HeliocentricIcrf", "present", "Empirical", 25000000000.0, "Saturn (JPL 699)"),
        ("heliosphere/starman", "M0", "/poiesis/orbital-roadster-exhibit/dist/orbital-roadster-exhibit.hmc", "/realms/heliosphere-tour.vibe", "/data/ewm/realms/heliosphere-tour.q42", [198522702615.15, 58694433521.34, 29199239553.39], 0.0, "HeliocentricIcrf", "present", "Fictional", 1000000000.0, "Starman Roadster Exhibit (JPL -143205)"),
    ]

    # Update spatial-directory.n3 -> spatial-directory.q42 (zero /production/ paths)
    dir_lines = [
        "# Canonical Webizen Spatial Field Directory (Zero-JSON / Standalone HMC v2 Mounts)",
        "# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
        "@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .",
        "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .",
        "@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .",
        "@prefix dct:  <http://purl.org/dc/terms/> .",
        "@prefix skos: <http://www.w3.org/2004/02/skos/core#> .",
        "@prefix ocs:  <https://webizen.au/ontology/ocs#> .",
        "@prefix rel:  <https://webizen.au/relation/> .",
        "",
        "<qualia://spatial/webizen>",
        "    a ocs:SpatialDirectory, ocs:SpatialGraph ;",
        "    skos:exactMatch <qualia://chora/universe> ;",
        '    rdfs:label "Webizen Spatial Field Directory & Epistemic Graph" ;',
        '    dct:title "Canonical qualia://spatial/webizen Spatial Field Directory & Region Graph" ;',
        f'    ocs:zoneCount "{len(zones)}"^^xsd:integer ;',
    ]
    for slug, *_ in zones:
        dir_lines.append(f"    ocs:hasZone <qualia://spatial/webizen/{slug}> ;")
    dir_lines[-1] = dir_lines[-1].rstrip(" ;") + " ."
    dir_lines.append("")

    def _live_https_route_for_zone(z_slug: str, z_realm_vibe: str) -> str:
        if (ROOT / "site" / "p" / z_slug / "index.html").is_file():
            return f"/p/{z_slug}/"
        realm_stem = Path(z_realm_vibe).stem
        if z_slug.startswith("cotter-corridor/"):
            return f"/cotter/?realm={realm_stem}&zone={z_slug}"
        return f"/?realm={realm_stem}&zone={z_slug}"

    for slug, manifold, hmc_url, realm_vibe, realm_q42, spawn, yaw, regime, epoch, epistemic, trig_r, label in zones:
        uri = f"qualia://spatial/webizen/{slug}"
        route = _live_https_route_for_zone(slug, realm_vibe)
        dir_lines.extend(
            [
                f"<{uri}>",
                "    a ocs:SpatialZone ;",
                f'    rdfs:label "{label}" ;',
                f'    ocs:zoneSlug "{slug}" ;',
                f'    ocs:httpsRoute "{route}" ;',
                f'    ocs:manifoldId "{manifold}" ;',
                f'    ocs:hasRegion <qualia://spatial/webizen/region/{manifold}> ;',
                f'    ocs:spawnX "{spawn[0]:.2f}"^^xsd:double ;',
                f'    ocs:spawnY "{spawn[1]:.2f}"^^xsd:double ;',
                f'    ocs:spawnZ "{spawn[2]:.2f}"^^xsd:double ;',
                f'    ocs:yawRad "{yaw:.2f}"^^xsd:double ;',
                f'    ocs:ocsRegime "{regime}" ;',
                f'    ocs:defaultEpoch "{epoch}" ;',
                '    ocs:supportedEpoch "palaeo,pastoral,recent,present,nearFuture" ;',
                f'    ocs:epistemicClass "{epistemic}" ;',
                f'    ocs:streamTriggerRadiusM "{trig_r:.1f}"^^xsd:double ;',
                f'    ocs:evictRadiusM "{trig_r * 1.5:.1f}"^^xsd:double ;',
                '    ocs:shexHydrationTransition "WireframeStub->LoadedHmcPayload" ;',
                f'    ocs:realmVibeUrl "{realm_vibe}" ;',
                f'    ocs:realmQ42Url "{realm_q42}" ;',
                f'    ocs:zoneBundleUrl "{hmc_url}" .',
                "",
            ]
        )

    cd_n3 = DATA_EWM / "spatial-directory.n3"
    cd_q42 = DATA_EWM / "spatial-directory.q42"
    cd_n3.write_text("\n".join(dir_lines), encoding="utf-8", newline="\n")
    cd_info = compile_facts_via_q42_web(cd_n3, cd_q42)

    # Full unified Construct Graph: Manifolds M0..M3 + Zones + Plenum Biomes/Epochs + Statistical Sphere + Hydration Rules + Sanctuary/Credential/Commons Contracts
    cg_lines = list(dir_lines)
    cg_lines.extend(
        [
            "# --- Manifolds (M0 Heliosphere, M1 Cotter Corridor, M2 Field Studio, M3 Continental Plenum & Civics) ---",
            "@prefix log:    <http://www.w3.org/2000/10/swap/log#> .",
            "@prefix math:   <http://www.w3.org/2000/10/swap/math#> .",
            "@prefix plenum: <https://ns.webcivics.net/plenum#> .",
            "@prefix dcat:   <http://www.w3.org/ns/dcat#> .",
            "@prefix stat:   <https://ns.webcivics.net/statistics/> .",
            "",
            "<qualia://spatial/webizen>",
            "    ocs:hasRegion <qualia://spatial/webizen/region/M0>,",
            "                    <qualia://spatial/webizen/region/M1>,",
            "                    <qualia://spatial/webizen/region/M2>,",
            "                    <qualia://spatial/webizen/region/M3> ;",
            '    ocs:defaultPublicRealmVibe "/realms/public-field-atlas.vibe" ;',
            '    ocs:defaultPublicRealmQ42 "/data/ewm/realms/public-field-atlas.q42" ;',
            '    ocs:worldTilesVolume "/data/ewm/world-tiles.q42" ;',
            '    ocs:worldGridOntologyVolume "/data/ewm/ontologies/world-grid-suite.q42" ;',
            '    ocs:plenumWorldIndexVolume "/data/ewm/plenum-world-index.q42" ;',
            '    ocs:orbitalCatalogVolume "/data/ewm/space-camp/orbital-catalog.q42" ;',
            '    ocs:spaceWeatherVolume "/data/ewm/space-camp/space-weather-coupling.q42" ;',
            '    ocs:statisticsCatalogVolume "/data/ewm/statistics-catalog.q42" ;',
            '    ocs:publicAnonymousAccess "true"^^xsd:boolean ;',
            "    ocs:sanctuaryStagingQuarantine <sanctuary://qap/staging/collected> ;",
            '    ocs:collectDoesNotActivate "true"^^xsd:boolean ;',
            '    ocs:credentialGateMorphism "shacl_credential_gate" ;',
            '    ocs:pqSelectiveDisclosureSuite "SD-CBOR-LD-ML-DSA-87" ;',
            '    ocs:permissiveCommonsCharter "REQ-CIVICS-001" ;',
            '    ocs:humanRightsBasis "UDHR-Art-27-2_ICESCR-Art-15-1-c" .',
            "",
            "<qualia://spatial/webizen/region/M0>",
            "    a ocs:SpatialRegion ;",
            '    ocs:manifoldId "M0" ;',
            '    rdfs:label "M0 · Heliosphere, Magnetosphere & Planetary ICRF" ;',
            '    ocs:ocsRegime "HeliocentricIcrf" ;',
            '    ocs:coldBootSynthesis "ProceduralWgs84AndIcrfSpheres" ;',
            '    ocs:accessPolicy "public_anonymous" .',
            "",
            "<qualia://spatial/webizen/region/M1>",
            "    a ocs:SpatialRegion ;",
            '    ocs:manifoldId "M1" ;',
            '    rdfs:label "M1 · Cotter Corridor, Community Grounds & 8-Tile Regional Catchment" ;',
            '    ocs:ocsRegime "LocalEnu" ;',
            '    ocs:coldBootSynthesis "Procedural30cmLatticeAndHeightfieldClipmap" ;',
            '    ocs:accessPolicy "public_anonymous_with_optional_credential_overlays" .',
            "",
            "<qualia://spatial/webizen/region/M2>",
            "    a ocs:SpatialRegion ;",
            '    ocs:manifoldId "M2" ;',
            '    rdfs:label "M2 · Woodland Field Studio, Creek Sculptures & Star Taxi Pad" ;',
            '    ocs:ocsRegime "LocalEnu" ;',
            '    ocs:coldBootSynthesis "Procedural30cmLatticeAndWaterPlane" ;',
            '    ocs:accessPolicy "public_anonymous" .',
            "",
            "<qualia://spatial/webizen/region/M3>",
            "    a ocs:SpatialRegion ;",
            '    ocs:manifoldId "M3" ;',
            '    rdfs:label "M3 · Australian Timeline Plenum Biomes, Canberra Spine & Civics Counterfactuals" ;',
            '    ocs:ocsRegime "PlanetaryWgs84" ;',
            '    ocs:coldBootSynthesis "Plenum150ZoneProximityStreamer" ;',
            '    ocs:civicsCounterfactualManifest "/data/ewm/plenum/civics-au-zone-manifest.json" ;',
            "    ocs:statisticalSphere <https://data.webizen.au/catalog/statistical-sphere> ;",
            '    ocs:accessPolicy "public_anonymous_with_shacl_credential_gate_for_staged_packs" .',
            "",
            "# --- Navigation, Scale, Stillness & Credential Hydration Rules (N3Logic) ---",
            "{ ?z a ocs:SpatialZone . ?z ocs:streamTriggerRadiusM ?r . ?obs ocs:distanceToZoneM ?d . ?d math:notGreaterThan ?r . } => { ?z ocs:hydrationState ocs:LoadedHmcPayload . } .",
            "{ ?z a ocs:SpatialZone . ?z ocs:evictRadiusM ?er . ?obs ocs:distanceToZoneM ?d . ?d math:greaterThan ?er . } => { ?z ocs:hydrationState ocs:WireframeStub . } .",
            '{ ?obs ocs:ambientMotionState "Moving" . } => { ?obs ocs:activeStreamTier "TierTerrainAndLod2" . } .',
            '{ ?obs ocs:ambientMotionState "Calm" . } => { ?obs ocs:activeStreamTier "TierNearField30cmAndFlora" . } .',
            '{ ?obs ocs:ambientMotionState "Idle" . } => { ?obs ocs:activeStreamTier "TierAmbientFaunaAndActuation" . } .',
            '{ ?pack stat:reviewLane "community_governance_review_required" . } => { ?pack ocs:requiresCredentialGate "shacl_credential_gate" . } .',
            "",
        ]
    )

    # Embed statistical-sphere catalog & plenum epoch clock/biomes directly into spatial-graph.n3
    stats_n3 = (DATA_EWM / "statistics-catalog.n3").read_text(encoding="utf-8")
    stats_body = "\n".join(line for line in stats_n3.splitlines() if not line.strip().startswith("@prefix"))
    cg_lines.append("# --- Embedded Statistical Sphere Datasets ---")
    cg_lines.append(stats_body)

    cg_n3 = DATA_EWM / "spatial-graph.n3"
    cg_q42 = DATA_EWM / "spatial-graph.q42"
    cg_n3.write_text("\n".join(cg_lines) + "\n", encoding="utf-8", newline="\n")
    cg_info = compile_n3logic_via_synth(cg_n3, cg_q42)
    return {"construct_directory": cd_info, "construct_graph": cg_info}


def update_remaining_ewm_files(url_map: dict[str, dict[str, Any]]) -> dict[str, Any]:
    """Update origins-allowlist, consent, world-tiles, plenum-world-index, catalog, places, space-camp, journeys, and ontologies."""
    summary: dict[str, Any] = {}

    # 1. origins-allowlist.json & consent/ewm_static.json
    allow_path = DATA_EWM / "origins-allowlist.json"
    allow = json.loads(allow_path.read_text(encoding="utf-8"))
    tier1_prefixes = ["/packages/", "/data/ewm/", "/intenteco/", "/poiesis/", "/realms/", "/manifolds/"]
    tier2_prefixes = [
        "https://raw.githubusercontent.com/intenteco/",
        "https://raw.githubusercontent.com/qualia-poiesis/",
        "https://assets.webizen.au/",
    ]
    for tier in allow.get("tiers", []):
        if tier.get("tier") == 1:
            tier["prefixes"] = tier1_prefixes
        elif tier.get("tier") == 2:
            tier["prefixes"] = tier2_prefixes
    allow["allowed_prefixes"] = tier1_prefixes + tier2_prefixes
    allow_path.write_text(json.dumps(allow, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")

    consent_path = DATA_EWM / "consent/ewm_static.json"
    consent = {"prefixes": tier1_prefixes, "live_gis_default": "deny"}
    consent_path.write_text(json.dumps(consent, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")

    # 2. world-tiles.{json,ttl,q42}
    wt_path = DATA_EWM / "world-tiles.json"
    wt = json.loads(wt_path.read_text(encoding="utf-8"))
    for tile in wt.get("tiles", []):
        hf = tile["heightfield"]
        if hf["url"] in url_map:
            info = url_map[hf["url"]]
            hf["url"] = info["url"]
            hf["sha256"] = info["sha256"]
            hf["bytes"] = info["bytes"]
        for sc in tile.get("scenery", []):
            if sc["url"] in url_map:
                info = url_map[sc["url"]]
                sc["url"] = info["url"]
                sc["sha256"] = info["sha256"]
                sc["bytes"] = info["bytes"]
    wt["provenance"]["sources"] = [
        "/data/ewm/gis/cotter-region.json",
        "/intenteco/cotter-bend-terrain/dist/world-tiles/cotter-height-0875c12b9118.f32",
        "/data/ewm/gis/cotter-scene.json",
        "/data/ewm/journeys.json",
    ]
    wt_path.write_text(json.dumps(wt, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    wt_quins, wt_bytes, wt_sha = bwt.write_ttl_and_q42(wt)
    summary["world_tiles_q42"] = {"quins": wt_quins, "bytes": wt_bytes, "sha256": wt_sha}

    # 3. plenum-world-index.n3 -> plenum-world-index.q42 AND plenum-world-index.json (for 150-zone test + atlas)
    pwi_n3 = DATA_EWM / "plenum-world-index.n3"
    ptxt = pwi_n3.read_text(encoding="utf-8")
    for old_dir, new_dir in LEGACY_PLENUM_ZONE_DIR_MAP.items():
        ptxt = ptxt.replace(f'"{old_dir}"', f'"{new_dir}"')
    pwi_n3.write_text(ptxt, encoding="utf-8", newline="\n")
    summary["plenum_world_index_q42"] = compile_facts_via_q42_web(pwi_n3, DATA_EWM / "plenum-world-index.q42")

    pwi_json = DATA_EWM / "plenum-world-index.json"
    if pwi_json.is_file():
        pjtxt = pwi_json.read_text(encoding="utf-8")
        for old_dir, new_dir in LEGACY_PLENUM_ZONE_DIR_MAP.items():
            pjtxt = pjtxt.replace(f'"{old_dir}"', f'"{new_dir}"')
        pjtxt = pjtxt.replace(
            '"/production/colab-neural/skl1-rig-manifest.json"',
            '"/data/ewm/plenum/skl1-rig-manifest.json"',
        )
        def _repl_neural(m: re.Match[str]) -> str:
            slug, tail = m.group(1), m.group(2)
            dom = find_domain_for_slug(slug) or "poiesis"
            pfx = url_prefix_for(dom)
            if tail == "output-archetype.10d":
                return f'"{pfx}/{slug}/dist/{slug}-pbr.10d"'
            if tail == "preview_pbr.png":
                return f'"{pfx}/{slug}/previews/three-quarter-view-assumed.png"'
            if tail == "manifest.q42.yaml":
                return f'"{pfx}/{slug}/manifest.q42.yaml"'
            if tail == "output-provenance.n3":
                ont = "taxon.n3" if dom == "eco-intent" else "artefact.n3"
                return f'"{pfx}/{slug}/ontology/{ont}"'
            return f'"{pfx}/{slug}/dist/{tail}"'

        pjtxt = re.sub(r'"/production/world-expansion-neural/([a-z0-9-]+)/([^"]+)"', _repl_neural, pjtxt)
        for old_u, info in url_map.items():
            pjtxt = pjtxt.replace(old_u, info["url"])
        pjtxt = pjtxt.replace("/production/", "/data/ewm/plenum/")
        pwi_json.write_text(pjtxt, encoding="utf-8", newline="\n")

    # 4. catalog.ttl -> catalog.q42 + places/{field-studio,commons,canopy,river}.n3 + se-australia-catchment.ttl
    for rel_rdf, rel_q42 in [
        ("catalog.ttl", "catalog.q42"),
        ("places/field-studio.n3", "places/field-studio.q42"),
        ("places/commons.n3", "places/commons.q42"),
        ("places/canopy.n3", "places/canopy.q42"),
        ("places/river.n3", "places/river.q42"),
        ("places/se-australia-catchment.ttl", "places/se-australia-catchment.q42"),
        ("space-camp/orbital-catalog.n3", "space-camp/orbital-catalog.q42"),
        ("space-camp/taxi-park.n3", "space-camp/taxi-park.q42"),
    ]:
        rdf_p = DATA_EWM / rel_rdf
        q42_p = DATA_EWM / rel_q42
        rewritten = rewrite_subject_triples_text(rdf_p.read_text(encoding="utf-8"), url_map)
        rdf_p.write_text(rewritten, encoding="utf-8", newline="\n")
        summary[rel_q42] = compile_facts_via_q42_web(rdf_p, q42_p)

    # 5. space-camp/space-weather-coupling.n3 -> .q42 (has https://webizen.au/production/... IRIs)
    swc_p = DATA_EWM / "space-camp/space-weather-coupling.n3"
    swc_txt = swc_p.read_text(encoding="utf-8")
    swc_txt = swc_txt.replace(
        "https://webizen.au/production/space-camp/heliosphere-coupling.emf",
        "https://webizen.au" + url_map["/production/space-camp/heliosphere-coupling.emf"]["url"],
    )
    swc_txt = swc_txt.replace(
        "https://webizen.au/production/aaa-field/assets/light-field.emf",
        "https://webizen.au" + url_map["/production/aaa-field/assets/light-field.emf"]["url"],
    )
    swc_p.write_text(swc_txt, encoding="utf-8", newline="\n")
    summary["space-camp/space-weather-coupling.q42"] = compile_n3logic_via_synth(swc_p, DATA_EWM / "space-camp/space-weather-coupling.q42")

    # 6. ontologies/{world-grid-suite,base-tile-morphology,emf-surface-appearance}.n3 -> world-grid-suite.q42
    for ont_rel in ("ontologies/base-tile-morphology.n3", "ontologies/emf-surface-appearance.n3", "ontologies/world-grid-suite.n3"):
        ont_p = DATA_EWM / ont_rel
        otxt = ont_p.read_text(encoding="utf-8")
        otxt = otxt.replace(
            "https://webizen.au/production/base-tiles/neutral/",
            "https://webizen.au/intenteco/cotter-bend-terrain/dist/base-tiles/neutral/",
        )
        otxt = otxt.replace(
            "https://webizen.au/production/emf/",
            "https://webizen.au/intenteco/cotter-bend-terrain/dist/variants/",
        )
        ont_p.write_text(otxt, encoding="utf-8", newline="\n")
    summary["ontologies/world-grid-suite.q42"] = compile_n3logic_via_synth(
        DATA_EWM / "ontologies/world-grid-suite.n3",
        DATA_EWM / "ontologies/world-grid-suite.q42",
    )

    # 7. journeys.json + journeys.n3 -> journeys.q42 + gis/ingest/README.md
    j_path = DATA_EWM / "journeys.json"
    j_data = json.loads(j_path.read_text(encoding="utf-8"))
    for pl in j_data.get("places", []):
        ast = pl.get("story", {}).get("asset")
        if isinstance(ast, dict):
            if ast.get("url") in url_map:
                info = url_map[ast["url"]]
                ast["url"] = info["url"]
                ast["sha256"] = info["sha256"]
            if ast.get("preview") in url_map:
                ast["preview"] = url_map[ast["preview"]]["url"]
    j_path.write_text(json.dumps(j_data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")

    gis_readme = DATA_EWM / "gis/ingest/README.md"
    if gis_readme.is_file():
        gtxt = gis_readme.read_text(encoding="utf-8").replace("/production/", "/intenteco/cotter-bend-terrain/dist/")
        gis_readme.write_text(gtxt, encoding="utf-8", newline="\n")

    # 8. Archive & retire legacy JSON triples dumps and stale hashed Q42 duplicates from data/ewm/
    RETIRED_JSON_DIR.mkdir(parents=True, exist_ok=True)
    retire_list = [
        DATA_EWM / "catalog-triples.json",
        DATA_EWM / "camp-triples.json",
        DATA_EWM / "first-paint.json",
        DATA_EWM / "library-archived-modern-camper.json",
        DATA_EWM / "places/field-studio-triples.json",
        DATA_EWM / "places/commons-triples.json",
        DATA_EWM / "places/canopy-triples.json",
        DATA_EWM / "places/river-triples.json",
        DATA_EWM / "places/receipt.json",
    ]
    retired_count = 0
    for rp in retire_list:
        if rp.is_file():
            dst = RETIRED_JSON_DIR / rp.name
            shutil.copy2(rp, dst)
            rp.unlink()
            retired_count += 1
    summary["retired_json_files"] = retired_count
    return summary


def verify_zero_production_in_ewm_and_strict_repos(touched_repos: set[tuple[str, str]]) -> dict[str, Any]:
    """Assert 0 `/production/` strings remain in `data/ewm/` text files and all touched repos pass `strict`."""
    prod_hits: list[str] = []
    for p in DATA_EWM.rglob("*"):
        if not p.is_file() or p.suffix.lower() not in {".n3", ".ttl", ".json", ".vibe", ".md", ".yaml"}:
            continue
        txt = p.read_text(encoding="utf-8", errors="ignore")
        if "/production/" in txt:
            prod_hits.append(str(p.relative_to(ROOT)).replace("\\", "/"))
        if FORBIDDEN_VOCAB_RE.search(txt):
            raise RuntimeError(f"Forbidden vocabulary detected in {p}")
    if prod_hits:
        raise RuntimeError(f"Remaining /production/ references in data/ewm/: {prod_hits}")

    sys.path.insert(0, str(ROOT.parent / "synth/scripts/world-expansion"))
    import verify_expansion_repos as ver  # noqa: E402

    repo_failures: dict[str, list[str]] = {}
    for dom, slug in sorted(touched_repos):
        errs = ver.verify_repo(repo_dir_for(dom, slug), slug, dom, "strict")
        if errs:
            repo_failures[f"{dom}/{slug}"] = errs
    if repo_failures:
        raise RuntimeError(f"Touched standalone repos failed strict verification: {json.dumps(repo_failures, indent=2)}")

    return {"ewm_production_refs": 0, "strict_verified_touched_repos": len(touched_repos)}


def main() -> int:
    MIGRATION_OUT.mkdir(parents=True, exist_ok=True)
    url_map, touched_repos = build_url_map_and_relocate()
    zone_info = rebuild_community_grounds_zone(url_map, touched_repos)
    migrate_fields_and_plenum_registries(url_map, touched_repos)
    ewm_summary = update_remaining_ewm_files(url_map)
    realms_summary = author_and_compile_realms(url_map)
    construct_summary = author_and_compile_construct_graph()
    gate_summary = verify_zero_production_in_ewm_and_strict_repos(touched_repos)

    # Run `add_world_content.py check-all`!
    check_rc = awc.cmd_check_all(awc.argparse.Namespace())
    if check_rc != 0:
        raise SystemExit("add_world_content.py check-all failed after Construct Graph migration")

    (MIGRATION_OUT / "url-migration-map.json").write_text(
        json.dumps(url_map, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    receipt = {
        "mapped_urls": len(url_map),
        "community_grounds_zone": zone_info,
        "construct": construct_summary,
        "realms": realms_summary,
        "ewm_volumes": ewm_summary,
        "gates": gate_summary,
        "add_world_content_check_all": "PASS",
    }
    (MIGRATION_OUT / "spatial-graph-migration-receipt.json").write_text(
        json.dumps(receipt, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    print(json.dumps(receipt, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
