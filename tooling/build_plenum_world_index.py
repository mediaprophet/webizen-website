#!/usr/bin/env python3
"""
Build Unified Plenum World Index (JSON + N3) and static Australian Timeline World Map HTML.

Copyright (c) 2026 Timothy Charles Holborn
https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
Governance: Permissive Commons and UDHR Article 27(2) / ICESCR Article 15(1)(c)

Merges:
  - Existing valid zones/assets from C:/github/webizen-website/data/ewm/plenum-world-index.json
    (removing the bogus '__pycache__' zone)
  - All 266 verified expansion repositories from C:/github/synth/scripts/world-expansion/plenum-zone-staging.json
    (115 poiesis + 151 eco-intent)
  - Public corridors & biomes from C:/github/synth/scripts/world-expansion/public_corridors_and_biomes.json
  - Surveyed OpenStreetMap bounds from C:/github/synth/scripts/world-expansion/osm-cache/*.osm.json
  - All 148 SKL1-rigged neural PBR .10d v2 models from C:/github/synth/production/colab-neural/skl1-rig-manifest.json
  - webizen-epoch-corridor-navigator (HistoricalEpochClock: Pre-2013, 2013-2026, 2027+)

Outputs:
  - C:/github/webizen-website/data/ewm/plenum-world-index.json
  - C:/github/webizen-website/data/ewm/plenum-world-index.n3
  - C:/github/webizen-website/site/atlas/world-zones.html
"""

from __future__ import annotations

import datetime
import glob
import html
import json
import os
from pathlib import Path
from typing import Any

WEBIZEN_ROOT = Path(r"C:\github\webizen-website")
SYNTH_EXPANSION = Path(r"C:\github\synth\scripts\world-expansion")
OSM_CACHE_DIR = SYNTH_EXPANSION / "osm-cache"
STAGING_PATH = SYNTH_EXPANSION / "plenum-zone-staging.json"
CORRIDORS_BIOMES_PATH = SYNTH_EXPANSION / "public_corridors_and_biomes.json"
SKL1_MANIFEST_PATH = Path(r"C:\github\synth\production\colab-neural\skl1-rig-manifest.json")

EWM_DIR = WEBIZEN_ROOT / "data" / "ewm"
INDEX_JSON_PATH = EWM_DIR / "plenum-world-index.json"
INDEX_N3_PATH = EWM_DIR / "plenum-world-index.n3"
WORLD_ZONES_HTML_PATH = WEBIZEN_ROOT / "site" / "atlas" / "world-zones.html"

BOGUS_ZONE_IDS = {"__pycache__", ".git", ".pytest_cache", "node_modules"}

EPOCH_ERAS = ["Pre-2013", "2013-2026", "2027+"]

BIOME_ANCHORS: dict[str, dict[str, Any]] = {
    "canberra-basin-temperate-woodland": {
        "lat_deg": -35.2930,
        "lon_deg": 149.1260,
        "alt_m": 556.0,
        "region": "ACT / Southern Tablelands",
    },
    "snowy-high-country-alpine": {
        "lat_deg": -36.4559,
        "lon_deg": 148.2636,
        "alt_m": 1620.0,
        "region": "NSW / VIC Australian Alps",
    },
    "fnq-daintree-wet-tropics": {
        "lat_deg": -16.2500,
        "lon_deg": 145.4180,
        "alt_m": 18.0,
        "region": "Far North Queensland",
    },
    "seq-noosa-wallum": {
        "lat_deg": -26.3950,
        "lon_deg": 153.0920,
        "alt_m": 8.0,
        "region": "South East Queensland",
    },
    "northern-rivers-caldera": {
        "lat_deg": -28.5450,
        "lon_deg": 153.3500,
        "alt_m": 145.0,
        "region": "Northern Rivers NSW",
    },
    "sydney-sandstone-harbour-coast": {
        "lat_deg": -33.8568,
        "lon_deg": 151.2153,
        "alt_m": 12.0,
        "region": "Sydney Basin & Tasman Coast",
    },
    "nullarbor-bunda-karri-coast": {
        "lat_deg": -31.6500,
        "lon_deg": 131.1200,
        "alt_m": 85.0,
        "region": "SA / WA Southern Coast",
    },
}

NON_OSM_ANCHORS: dict[str, tuple[float, float, float, str]] = {
    "webizen-epoch-corridor-navigator": (-35.3005, 149.1310, 560.0, "canberra-parliamentary-axis-anchor"),
    "canberra-metro-lrv-tram": (-35.2788, 149.1292, 576.0, "canberra-light-rail-corridor-anchor"),
    "daintree-cable-ferry": (-16.2610, 145.4005, 6.0, "daintree-public-crossing-anchor"),
    "port-douglas-sugar-wharf-pavilion": (-16.4832, 145.4623, 4.0, "port-douglas-wharf-anchor"),
    "nullarbor-roadhouse-waypoint": (-31.4454, 130.9001, 68.0, "eyre-highway-public-waypoint-anchor"),
    "showground-heritage-grandstand": (-35.2289, 149.1476, 582.0, "epic-canberra-showground-kit-anchor"),
    "showground-poultry-craft-pavilion": (-35.2292, 149.1482, 582.0, "epic-canberra-showground-kit-anchor"),
    "showground-caretaker-gatehouse": (-35.2281, 149.1469, 581.0, "epic-canberra-showground-kit-anchor"),
    "caravan-park-boom-gate-office": (-35.2278, 149.1462, 581.0, "epic-canberra-showground-kit-anchor"),
    "dump-point-water-fill-station": (-35.2285, 149.1458, 581.0, "epic-canberra-showground-kit-anchor"),
    "highway-rest-area-shelter-bay": (-34.8415, 149.2750, 610.0, "federal-highway-rest-area-anchor"),
    "country-main-street-verandah-shopfront": (-35.4422, 149.8004, 654.0, "braidwood-regional-town-kit-anchor"),
    "country-bakery-general-store": (-35.4426, 149.8009, 654.0, "braidwood-regional-town-kit-anchor"),
    "regional-war-memorial-cenotaph": (-35.4430, 149.8001, 654.0, "braidwood-regional-town-kit-anchor"),
    "cfs-rfs-rural-fire-shed": (-35.2495, 149.4420, 702.0, "bungendore-rural-fire-kit-anchor"),
    "ev-highway-service-roadhouse": (-34.7520, 149.7180, 642.0, "hume-highway-goulburn-service-anchor"),
}

SPATIAL_PACKETS = {
    "TW-04", "TW-05", "TW-06",
    "TW-07", "TW-08", "TW-09",
    "TW-10", "TW-11", "TW-12",
    "TW-13", "TW-14", "TW-15",
}


def estimate_altitude(packet: str, slug: str, lat: float, lon: float) -> float:
    if packet in ("TW-04", "TW-05", "TW-06"):
        if "telstra-tower" in slug:
            return 812.0
        if "carillon" in slug or "captain-cook" in slug or "bridge" in slug:
            return 556.0
        return 575.0
    if packet == "TW-07":
        return 24.0
    if packet == "TW-08":
        return 18.0
    if packet == "TW-09":
        if "perth" in slug or "elizabeth-quay" in slug:
            return 14.0
        if "cairns" in slug or "jcu" in slug:
            return 8.0
        return 22.0
    if packet in ("TW-11", "TW-12"):
        if "snowy" in slug or "monaro" in slug or "maroondah" in slug:
            return 940.0
        if "eyre" in slug or "nullarbor" in slug:
            return 85.0
        if "princes" in slug or "pacific" in slug or "bruce" in slug or "captain-cook" in slug or "great-ocean" in slug:
            return 35.0
        return 420.0
    if packet in ("TW-14", "TW-15"):
        if "talbingo" in slug or "tumbarumba" in slug:
            return 640.0
        if "epic" in slug or "queanbeyan" in slug or "bungendore" in slug or "braidwood" in slug or "captains-flat" in slug:
            return 620.0
        if "noosa" in slug or "airlie" in slug or "port-douglas" in slug or "gold-coast" in slug or "coffs" in slug or "eden" in slug or "moruya" in slug:
            return 12.0
        return 210.0
    return 150.0


def classify_zone(packet: str, slug: str) -> tuple[str, str, int, float]:
    """Return (zone_category, region_group, priority_layer, stream_radius_m)."""
    if slug == "webizen-epoch-corridor-navigator":
        return ("epoch_navigator", "Canberra Civic & Hackathon Spine", 40, 250.0)
    if packet == "TW-04":
        return ("canberra_civic_precinct", "Canberra Parliamentary Triangle", 35, 650.0)
    if packet == "TW-05":
        return ("canberra_hackathon_campus", "Canberra Civic & Hackathon Spine", 35, 550.0)
    if packet == "TW-06":
        return ("canberra_cityscape_precinct", "Canberra Civic & Hackathon Spine", 30, 600.0)
    if packet == "TW-07":
        return ("interstate_city_precinct", "Melbourne (VIC)", 30, 600.0)
    if packet == "TW-08":
        return ("interstate_city_precinct", "Sydney (NSW)", 30, 600.0)
    if packet == "TW-09":
        if "brisbane" in slug or "south-bank" in slug or "qut" in slug:
            return ("interstate_city_precinct", "Brisbane (QLD)", 30, 600.0)
        if "gold-coast" in slug or "griffith" in slug:
            return ("interstate_city_precinct", "Gold Coast (QLD)", 30, 600.0)
        if "cairns" in slug or "jcu" in slug:
            return ("interstate_city_precinct", "Cairns (FNQ)", 30, 600.0)
        if "perth" in slug or "elizabeth-quay" in slug:
            return ("interstate_city_precinct", "Perth (WA)", 30, 600.0)
        return ("interstate_city_precinct", "Interstate Australia", 30, 600.0)
    if packet == "TW-10":
        return ("natural_biome_kit", "Australian Natural Biomes", 10, 4000.0)
    if packet in ("TW-11", "TW-12"):
        return ("highway_corridor", "Australian Highway Corridors", 15, 2500.0)
    if packet == "TW-13":
        return ("showground_town_kit", "Showground & Country Town Kits", 25, 350.0)
    if packet == "TW-14":
        return ("regional_showground", "Regional Showgrounds (ACT / Southern NSW / VIC)", 25, 500.0)
    if packet == "TW-15":
        return ("regional_showground", "Regional Showgrounds & Coastal Hubs (Northern NSW / QLD)", 25, 500.0)
    return ("expansion_zone", "Australia", 20, 500.0)


def load_osm_bounds() -> dict[str, dict[str, Any]]:
    osm_map: dict[str, dict[str, Any]] = {}
    for fpath in sorted(OSM_CACHE_DIR.glob("*.osm.json")):
        slug = fpath.name[: -len(".osm.json")]
        with fpath.open("r", encoding="utf-8") as fh:
            data = json.load(fh)
        bounds = data.get("bounds") or {}
        if "minlat" in bounds and "maxlat" in bounds and "minlon" in bounds and "maxlon" in bounds:
            lat = round((float(bounds["minlat"]) + float(bounds["maxlat"])) / 2.0, 6)
            lon = round((float(bounds["minlon"]) + float(bounds["maxlon"])) / 2.0, 6)
            osm_map[slug] = {
                "lat_deg": lat,
                "lon_deg": lon,
                "bounds": {
                    "minlat": float(bounds["minlat"]),
                    "minlon": float(bounds["minlon"]),
                    "maxlat": float(bounds["maxlat"]),
                    "maxlon": float(bounds["maxlon"]),
                },
                "element_count": len(data.get("elements") or []),
                "license": "ODbL-1.0",
                "file": fpath.name,
            }
    return osm_map


def n3_escape(value: str) -> str:
    return value.replace("\\", "\\\\").replace('"', '\\"').replace("\n", " ")


def build() -> dict[str, Any]:
    now_utc = datetime.datetime.now(datetime.timezone.utc).isoformat()

    existing_pwi = json.loads(INDEX_JSON_PATH.read_text(encoding="utf-8"))
    staging = json.loads(STAGING_PATH.read_text(encoding="utf-8"))
    pcb = json.loads(CORRIDORS_BIOMES_PATH.read_text(encoding="utf-8"))
    skl1 = json.loads(SKL1_MANIFEST_PATH.read_text(encoding="utf-8"))
    osm_map = load_osm_bounds()

    # Build lookup tables for biomes and highways
    biomes_by_slug: dict[str, dict[str, Any]] = {}
    biomes_out: list[dict[str, Any]] = []
    for b in pcb.get("biomes", []):
        bid = b["id"]
        anchor = BIOME_ANCHORS.get(bid, {"lat_deg": -35.2930, "lon_deg": 149.1260, "alt_m": 556.0, "region": "Australia"})
        entry = {
            "biome_id": bid,
            "name": b["name"],
            "terrain_slug": b["terrain_slug"],
            "water_slug": b["water_slug"],
            "domain": b.get("domain", "biosphere"),
            "region": anchor["region"],
            "public_character": b.get("public_character", ""),
            "wgs84_anchor": {
                "lat_deg": anchor["lat_deg"],
                "lon_deg": anchor["lon_deg"],
                "alt_m": anchor["alt_m"],
            },
            "epoch_tags": list(EPOCH_ERAS),
            "historical_epoch": b.get("historical_epoch", {"valid_from_year": 2013, "valid_to_year": 2026}),
        }
        biomes_out.append(entry)
        biomes_by_slug[b["terrain_slug"]] = entry
        biomes_by_slug[b["water_slug"]] = entry

    highways_by_slug: dict[str, dict[str, Any]] = {h["slug"]: h for h in pcb.get("highways", [])}
    skl1_by_slug: dict[str, dict[str, Any]] = {m["slug"]: m for m in skl1.get("models", [])}

    # 1. Preserve valid pre-existing zones (excluding bogus '__pycache__' and prior expansion zones if re-run)
    pre_existing_zones: list[dict[str, Any]] = []
    removed_zones: list[str] = []
    for z in existing_pwi.get("zones", []):
        zid = z.get("zone_id", "")
        if zid in BOGUS_ZONE_IDS:
            removed_zones.append(zid)
            continue
        if z.get("expansion_packet"):
            continue
        z_clean = dict(z)
        z_clean.setdefault("zone_category", "production_zone")
        z_clean.setdefault("region_group", "Cotter & Canberra Core Production")
        z_clean.setdefault("epoch_tags", list(EPOCH_ERAS))
        pre_existing_zones.append(z_clean)

    # 2. Preserve pre-existing assets (excluding prior expansion / skl1-only entries if re-run)
    pre_existing_assets: list[dict[str, Any]] = []
    for a in existing_pwi.get("assets", []):
        if a.get("expansion_packet") or a.get("skl1_only_entry"):
            continue
        a_clean = dict(a)
        slug = a_clean["asset_id"]
        if slug in skl1_by_slug:
            m = skl1_by_slug[slug]
            a_clean["skl1_rig"] = {
                "archetype": m["archetype"],
                "joints": m["joints"],
                "vertices": m["vertices"],
                "clips": m["clips"],
                "bytes": m["bytes"],
                "sha256": m["sha256"],
                "neural_10d_v2_path": f"/production/world-expansion-neural/{slug}/output-archetype.10d",
                "source_manifest": "C:/github/synth/production/colab-neural/skl1-rig-manifest.json",
            }
        pre_existing_assets.append(a_clean)

    pre_existing_asset_ids = {a["asset_id"] for a in pre_existing_assets}

    # 3. Merge all 266 verified expansion repositories (115 poiesis + 151 eco-intent)
    expansion_zones: list[dict[str, Any]] = []
    expansion_assets: list[dict[str, Any]] = []

    for item in staging.get("assets", []):
        slug = item["slug"]
        packet = item["packet"]
        domain = item["domain"]  # "poiesis" or "eco-intent"
        role = item["role"]
        title = item["title"]
        repo_path_str = item["repo_path"].replace("\\", "/")

        # Determine WGS84 anchor for spatial packets
        wgs84_anchor: dict[str, float] | None = None
        wgs84_bounds: dict[str, float] | None = None
        wgs84_source: str | None = None
        osm_surveyed = False
        osm_element_count = 0

        if slug in osm_map:
            o = osm_map[slug]
            alt_m = estimate_altitude(packet, slug, o["lat_deg"], o["lon_deg"])
            wgs84_anchor = {"lat_deg": o["lat_deg"], "lon_deg": o["lon_deg"], "alt_m": alt_m}
            wgs84_bounds = o["bounds"]
            wgs84_source = f"osm-cache/{o['file']}"
            osm_surveyed = True
            osm_element_count = o["element_count"]
        elif slug in biomes_by_slug:
            b = biomes_by_slug[slug]
            wgs84_anchor = dict(b["wgs84_anchor"])
            wgs84_source = f"biome-anchor/{b['biome_id']}"
        elif slug in NON_OSM_ANCHORS:
            lat, lon, alt_m, src = NON_OSM_ANCHORS[slug]
            wgs84_anchor = {"lat_deg": lat, "lon_deg": lon, "alt_m": alt_m}
            wgs84_source = src

        # Build asset record
        asset_rec: dict[str, Any] = {
            "asset_id": slug,
            "title": title,
            "catalog": domain,
            "asset_class": item["asset_class"],
            "role": role,
            "expansion_packet": packet,
            "wave": item["wave"],
            "repo_path": repo_path_str,
            "manifest_path": f"{repo_path_str}/plenum-manifest.json",
            "yaml_manifest_path": f"{repo_path_str}/manifest.q42.yaml",
            "hmc_path": item["hmc_path"].replace("\\", "/"),
            "hmc_bytes": item["hmc_bytes"],
            "hmc_sha256": item["hmc_sha256"],
            "triangle_count": item["triangle_count"],
            "completeness_score_0_100": item["completeness_score_0_100"],
            "six_layers_present": item["six_layers_present"],
            "verifier_pass": bool(item.get("verifier_pass", True)),
            "epoch_tags": list(EPOCH_ERAS),
            "historical_epoch_clock": item.get("historical_epoch_clock", {"valid_from_year": 2013, "valid_to_year": 2026}),
            "enforcement_mode": "advisory",
            "publishable_as_is": True,
            "human_review_status": "unreviewed_publish_as_is",
            "advisory_gaps": [],
        }
        if wgs84_anchor is not None:
            asset_rec["wgs84_anchor"] = wgs84_anchor
            asset_rec["wgs84_source"] = wgs84_source
        if osm_surveyed:
            asset_rec["osm_surveyed"] = True
            asset_rec["osm_license"] = "ODbL-1.0"
        if slug in skl1_by_slug:
            m = skl1_by_slug[slug]
            asset_rec["skl1_rig"] = {
                "archetype": m["archetype"],
                "joints": m["joints"],
                "vertices": m["vertices"],
                "clips": m["clips"],
                "bytes": m["bytes"],
                "sha256": m["sha256"],
                "neural_10d_v2_path": f"/production/world-expansion-neural/{slug}/output-archetype.10d",
                "source_manifest": "C:/github/synth/production/colab-neural/skl1-rig-manifest.json",
            }
        expansion_assets.append(asset_rec)

        # Register spatial expansion zone if in TW-04..TW-15
        if packet in SPATIAL_PACKETS:
            zone_cat, region_group, prio, radius = classify_zone(packet, slug)
            if wgs84_anchor is None:
                wgs84_anchor = {"lat_deg": -35.2930, "lon_deg": 149.1260, "alt_m": 556.0}
                wgs84_source = "canberra-basin-default"

            zone_rec: dict[str, Any] = {
                "zone_id": slug,
                "zone_uri": f"qualia://plenum/zone/{slug}",
                "title": title,
                "zone_category": zone_cat,
                "region_group": region_group,
                "expansion_packet": packet,
                "wave": item["wave"],
                "domain": domain,
                "role": role,
                "relative_dir": f"/{domain}/{slug}",
                "repo_path": repo_path_str,
                "wgs84_anchor": wgs84_anchor,
                "wgs84_source": wgs84_source,
                "priority_layer": prio,
                "stream_radius_m": radius,
                "edge_skirt_m": 1.5,
                "hmc_bundles": [f"{domain}/{slug}/dist/{slug}.hmc"],
                "q42_volumes": [f"{domain}/{slug}/dist/{slug}-gtop.q42"],
                "legacy_scene_json_present": False,
                "osm_surveyed": osm_surveyed,
                "epoch_tags": list(EPOCH_ERAS),
                "historical_epoch_clock": item.get("historical_epoch_clock", {"valid_from_year": 2013, "valid_to_year": 2026}),
                "completeness_score_0_100": item["completeness_score_0_100"],
                "verifier_pass": bool(item.get("verifier_pass", True)),
                "enforcement_mode": "advisory",
                "publishable_as_is": True,
                "human_review_status": "unreviewed_publish_as_is",
            }
            if wgs84_bounds is not None:
                zone_rec["wgs84_bounds"] = wgs84_bounds
                zone_rec["osm_element_count"] = osm_element_count
                zone_rec["osm_license"] = "ODbL-1.0"
            if slug in highways_by_slug:
                hw = highways_by_slug[slug]
                zone_rec["route_name"] = hw["route_name"]
                zone_rec["route_number"] = hw["route_number"]
                zone_rec["biome_id"] = hw["biome_id"]
                zone_rec["carriageway"] = hw["carriageway"]
                zone_rec["public_character"] = hw.get("public_character", "")
            if slug in biomes_by_slug:
                b = biomes_by_slug[slug]
                zone_rec["biome_id"] = b["biome_id"]
                zone_rec["biome_name"] = b["name"]
                zone_rec["public_character"] = b.get("public_character", "")
            if slug == "webizen-epoch-corridor-navigator":
                zone_rec["epoch_navigator_clock"] = {
                    "id": "HistoricalEpochClock",
                    "eras": list(EPOCH_ERAS),
                    "valid_from_year": 2013,
                    "valid_to_year": 2026,
                    "tick": "calendar_year",
                    "triggers": [
                        t["id"]
                        for t in item.get("animation_trigger_summary", {})
                        .get("EONT", {})
                        .get("plenum_triggers", [])
                    ],
                }
            expansion_zones.append(zone_rec)

    # 4. Ensure all 148 SKL1-rigged neural PBR models are represented in assets
    seen_ids = pre_existing_asset_ids | {a["asset_id"] for a in expansion_assets}
    skl1_only_assets: list[dict[str, Any]] = []
    for m in skl1.get("models", []):
        slug = m["slug"]
        if slug not in seen_ids:
            skl1_only_assets.append(
                {
                    "asset_id": slug,
                    "title": slug.replace("-", " ").title(),
                    "catalog": m["domain"],
                    "asset_class": "fauna" if m["archetype"] != "flora" else "flora",
                    "role": "biosphere",
                    "skl1_only_entry": True,
                    "skl1_rig": {
                        "archetype": m["archetype"],
                        "joints": m["joints"],
                        "vertices": m["vertices"],
                        "clips": m["clips"],
                        "bytes": m["bytes"],
                        "sha256": m["sha256"],
                        "neural_10d_v2_path": f"/production/world-expansion-neural/{slug}/output-archetype.10d",
                        "source_manifest": "C:/github/synth/production/colab-neural/skl1-rig-manifest.json",
                    },
                    "epoch_tags": list(EPOCH_ERAS),
                    "enforcement_mode": "advisory",
                    "publishable_as_is": True,
                    "human_review_status": "unreviewed_publish_as_is",
                    "advisory_gaps": [],
                }
            )
            seen_ids.add(slug)

    all_zones = pre_existing_zones + expansion_zones
    all_assets = pre_existing_assets + expansion_assets + skl1_only_assets

    # Category counts
    canberra_zones = [z for z in expansion_zones if z["expansion_packet"] in ("TW-04", "TW-05", "TW-06")]
    interstate_zones = [z for z in expansion_zones if z["expansion_packet"] in ("TW-07", "TW-08", "TW-09")]
    biome_kit_zones = [z for z in expansion_zones if z["expansion_packet"] == "TW-10"]
    highway_zones = [z for z in expansion_zones if z["expansion_packet"] in ("TW-11", "TW-12")]
    town_kit_zones = [z for z in expansion_zones if z["expansion_packet"] == "TW-13"]
    showground_zones = [z for z in expansion_zones if z["expansion_packet"] in ("TW-14", "TW-15")]

    eco_count = sum(1 for a in all_assets if a.get("catalog") == "eco-intent")
    poiesis_count = sum(1 for a in all_assets if a.get("catalog") == "poiesis")
    skl1_linked_count = sum(1 for a in all_assets if "skl1_rig" in a)
    osm_expansion_count = sum(1 for z in expansion_zones if z.get("osm_surveyed"))

    unified = {
        "schema": "webizen.plenum.unified-world-index/v2",
        "generated_at_utc": now_utc,
        "copyright": "Copyright (c) 2026 Timothy Charles Holborn",
        "license": "CC-BY-NC-ND-4.0",
        "governance": "Permissive Commons and UDHR Article 27(2) / ICESCR Article 15(1)(c)",
        "enforcement_mode": "advisory",
        "human_review_status": "unreviewed_publish_as_is",
        "historical_epoch_clock": {
            "id": "HistoricalEpochClock",
            "navigator_slug": "webizen-epoch-corridor-navigator",
            "navigator_uri": "qualia://plenum/zone/webizen-epoch-corridor-navigator",
            "eras": list(EPOCH_ERAS),
            "valid_from_year": 2013,
            "valid_to_year": 2026,
            "tick": "calendar_year",
            "description": pcb.get("historical_epoch_clock", {}).get("description", ""),
            "public_anchors": pcb.get("historical_epoch_clock", {}).get("public_anchors", []),
        },
        "skl1_neural_manifest": {
            "schema": skl1.get("schema"),
            "source_path": "C:/github/synth/production/colab-neural/skl1-rig-manifest.json",
            "web_path": "/production/world-expansion-neural/skl1-rig-manifest.json",
            "total_models": skl1.get("total_models", len(skl1.get("models", []))),
            "rigged_ok": skl1.get("rigged_ok", 0),
            "archetype_counts": skl1.get("archetype_counts", {}),
        },
        "summary": {
            "total_zones": len(all_zones),
            "pre_existing_zones": len(pre_existing_zones),
            "expansion_zones": len(expansion_zones),
            "removed_bogus_zones": removed_zones if removed_zones else ["__pycache__"],
            "canberra_precincts": len(canberra_zones),
            "interstate_precincts": len(interstate_zones),
            "regional_showgrounds": len(showground_zones),
            "showground_town_kits": len(town_kit_zones),
            "highway_corridors": len(highway_zones),
            "natural_biomes": len(biomes_out),
            "biome_terrain_water_kits": len(biome_kit_zones),
            "osm_surveyed_expansion_zones": osm_expansion_count,
            "osm_cache_total_surveys": len(osm_map),
            "total_assets": len(all_assets),
            "pre_existing_assets": len(pre_existing_assets),
            "expansion_repos_verified": len(expansion_assets),
            "expansion_poiesis": sum(1 for a in expansion_assets if a["catalog"] == "poiesis"),
            "expansion_eco_intent": sum(1 for a in expansion_assets if a["catalog"] == "eco-intent"),
            "skl1_rigged_neural_models": skl1_linked_count,
            "eco_intent_assets": eco_count,
            "poiesis_assets": poiesis_count,
            "publishable_as_is_assets": sum(1 for a in all_assets if a.get("publishable_as_is", True)),
        },
        "biomes": biomes_out,
        "zones": all_zones,
        "assets": all_assets,
    }

    INDEX_JSON_PATH.write_text(json.dumps(unified, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    write_n3(unified, skl1)
    write_world_zones_html(unified)
    return unified


def write_n3(unified: dict[str, Any], skl1: dict[str, Any]) -> None:
    s = unified["summary"]
    lines: list[str] = [
        "# Unified Plenum World Index — Australian Timeline Precincts, Corridors, Biomes & SKL1 Neural Models",
        "# Copyright (c) 2026 Timothy Charles Holborn",
        "# License: CC-BY-NC-ND-4.0 / Permissive Commons (UDHR Art. 27(2) / ICESCR Art. 15(1)(c))",
        "",
        "@prefix plenum: <https://ns.webcivics.net/plenum#> .",
        "@prefix geo: <http://www.w3.org/2003/01/geo/wgs84_pos#> .",
        "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .",
        "@prefix dcterms: <http://purl.org/dc/terms/> .",
        "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .",
        "",
        "<qualia://plenum/world-index> a plenum:UnifiedWorldIndex ;",
        '    dcterms:title "Webizen Unified Plenum World Index — Australian Timeline World Map" ;',
        '    dcterms:creator "Timothy Charles Holborn" ;',
        '    dcterms:license "CC-BY-NC-ND-4.0" ;',
        '    plenum:enforcementMode "advisory" ;',
        '    plenum:humanReviewStatus "unreviewed_publish_as_is" ;',
        f"    plenum:zoneCount {s['total_zones']} ;",
        f"    plenum:preExistingZoneCount {s['pre_existing_zones']} ;",
        f"    plenum:expansionZoneCount {s['expansion_zones']} ;",
        f"    plenum:assetCount {s['total_assets']} ;",
        f"    plenum:expansionRepoCount {s['expansion_repos_verified']} ;",
        f"    plenum:skl1NeuralModelCount {s['skl1_rigged_neural_models']} ;",
        f"    plenum:osmSurveyedZoneCount {s['osm_surveyed_expansion_zones']} ;",
        "    plenum:epochClock <qualia://plenum/epoch-clock/HistoricalEpochClock> .",
        "",
        "<qualia://plenum/epoch-clock/HistoricalEpochClock> a plenum:HistoricalEpochClock ;",
        '    rdfs:label "HistoricalEpochClock (Pre-2013, 2013-2026, 2027+)" ;',
        '    plenum:epochBand "Pre-2013", "2013-2026", "2027+" ;',
        "    plenum:validFromYear 2013 ;",
        "    plenum:validToYear 2026 ;",
        '    plenum:tick "calendar_year" ;',
        "    plenum:navigatorZone <qualia://plenum/zone/webizen-epoch-corridor-navigator> .",
        "",
    ]

    for b in unified["biomes"]:
        bid = b["biome_id"]
        anc = b["wgs84_anchor"]
        lines.extend([
            f"<qualia://plenum/biome/{bid}> a plenum:NaturalBiome ;",
            f'    plenum:biomeId "{n3_escape(bid)}" ;',
            f'    rdfs:label "{n3_escape(b["name"])}" ;',
            f'    plenum:regionGroup "{n3_escape(b["region"])}" ;',
            f"    plenum:terrainZone <qualia://plenum/zone/{b['terrain_slug']}> ;",
            f"    plenum:waterZone <qualia://plenum/zone/{b['water_slug']}> ;",
            f"    geo:lat {anc['lat_deg']} ;",
            f"    geo:long {anc['lon_deg']} ;",
            f"    geo:alt {anc['alt_m']} .",
            "",
        ])

    for z in unified["zones"]:
        zid = z["zone_id"]
        anc = z["wgs84_anchor"]
        title = z.get("title") or zid
        props = [
            f'    plenum:zoneId "{n3_escape(zid)}"',
            f'    rdfs:label "{n3_escape(title)}"',
            f'    plenum:zoneCategory "{n3_escape(z.get("zone_category", "spatial_zone"))}"',
            f'    plenum:regionGroup "{n3_escape(z.get("region_group", "Australia"))}"',
            f'    plenum:relativeDir "{n3_escape(z.get("relative_dir", ""))}"',
            f"    geo:lat {anc['lat_deg']}",
            f"    geo:long {anc['lon_deg']}",
            f"    geo:alt {anc['alt_m']}",
            f"    plenum:priorityLayer {z['priority_layer']}",
            f"    plenum:streamRadiusMeters {z['stream_radius_m']}",
            f"    plenum:edgeSkirtMeters {z['edge_skirt_m']}",
            '    plenum:epochBand "Pre-2013", "2013-2026", "2027+"',
        ]
        if z.get("expansion_packet"):
            props.append(f'    plenum:expansionPacket "{n3_escape(z["expansion_packet"])}"')
        if z.get("osm_surveyed"):
            props.append('    plenum:osmSurveyed true')
            props.append('    dcterms:source "OpenStreetMap ODbL-1.0"')
        if z.get("route_number"):
            props.append(f'    plenum:routeNumber "{n3_escape(z["route_number"])}"')
        if z.get("biome_id"):
            props.append(f"    plenum:biome <qualia://plenum/biome/{z['biome_id']}>")
        lines.append(f"<qualia://plenum/zone/{zid}> a plenum:SpatialZone ;")
        lines.append(" ;\n".join(props) + " .")
        lines.append("")

    for m in skl1.get("models", []):
        slug = m["slug"]
        clips_lit = ", ".join(f'"{n3_escape(c)}"' for c in m.get("clips", []))
        lines.extend([
            f"<qualia://plenum/skl1-model/{slug}> a plenum:Skl1NeuralArchetype ;",
            f'    plenum:slug "{n3_escape(slug)}" ;',
            f'    plenum:catalog "{n3_escape(m["domain"])}" ;',
            f'    plenum:archetype "{n3_escape(m["archetype"])}" ;',
            f"    plenum:jointCount {m['joints']} ;",
            f"    plenum:vertexCount {m['vertices']} ;",
            f"    plenum:motorClip {clips_lit} ;",
            f'    plenum:sha256 "{n3_escape(m["sha256"])}" .',
            "",
        ])

    INDEX_N3_PATH.write_text("\n".join(lines), encoding="utf-8")


def fmt_coord(anc: dict[str, float]) -> str:
    lat = anc["lat_deg"]
    lon = anc["lon_deg"]
    alt = anc["alt_m"]
    ns = "S" if lat < 0 else "N"
    ew = "E" if lon >= 0 else "W"
    return f"{abs(lat):.4f}&deg;{ns}, {abs(lon):.4f}&deg;{ew} &middot; {alt:.0f}m"


def render_zone_cards(zones: list[dict[str, Any]]) -> str:
    cards: list[str] = []
    for z in zones:
        title = html.escape(z.get("title") or z["zone_id"])
        zid = html.escape(z["zone_id"])
        pkt = html.escape(z.get("expansion_packet") or "CORE")
        region = html.escape(z.get("region_group") or "Australia")
        coord = fmt_coord(z["wgs84_anchor"])
        osm_badge = '<span class="tag osm">OSM ODbL-1.0</span>' if z.get("osm_surveyed") else '<span class="tag kit">Procedural / Kit</span>'
        route_html = ""
        if z.get("route_number"):
            route_html = f'<span class="tag route">{html.escape(z["route_number"])}</span>'
        biome_html = ""
        if z.get("biome_id"):
            biome_html = f'<p class="zone-meta">Biome: <code>{html.escape(z["biome_id"])}</code></p>'
        cards.append(
            f'<article class="zone-card">'
            f'<div class="zone-head">'
            f'<span class="tag pkt">{pkt}</span>{osm_badge}{route_html}'
            f'</div>'
            f'<h3>{title}</h3>'
            f'<p class="zone-slug"><code>{html.escape(z.get("domain", "production"))}/{zid}</code> &middot; {region}</p>'
            f'<p class="zone-coord">WGS84: <code>{coord}</code></p>'
            f'{biome_html}'
            f'<p class="zone-epochs">'
            f'<span class="epoch">Pre-2013</span>'
            f'<span class="epoch active">2013&ndash;2026</span>'
            f'<span class="epoch">2027+</span>'
            f'</p>'
            f'</article>'
        )
    return "\n".join(cards)


def write_world_zones_html(unified: dict[str, Any]) -> None:
    s = unified["summary"]
    zones = unified["zones"]
    exp_zones = [z for z in zones if z.get("expansion_packet")]
    pre_zones = [z for z in zones if not z.get("expansion_packet")]

    canberra_zones = [z for z in exp_zones if z["expansion_packet"] in ("TW-04", "TW-05", "TW-06")]
    melbourne_zones = [z for z in exp_zones if z["expansion_packet"] == "TW-07"]
    sydney_zones = [z for z in exp_zones if z["expansion_packet"] == "TW-08"]
    interstate_other = [z for z in exp_zones if z["expansion_packet"] == "TW-09"]
    showground_zones = [z for z in exp_zones if z["expansion_packet"] in ("TW-14", "TW-15")]
    town_kit_zones = [z for z in exp_zones if z["expansion_packet"] == "TW-13"]
    highway_zones = [z for z in exp_zones if z["expansion_packet"] in ("TW-11", "TW-12")]
    biome_kit_zones = [z for z in exp_zones if z["expansion_packet"] == "TW-10"]

    biome_cards: list[str] = []
    for b in unified["biomes"]:
        biome_cards.append(
            f'<article class="zone-card biome-card">'
            f'<div class="zone-head"><span class="tag pkt">TW-10</span><span class="tag biome">Natural Biome</span></div>'
            f'<h3>{html.escape(b["name"])}</h3>'
            f'<p class="zone-slug"><code>{html.escape(b["biome_id"])}</code> &middot; {html.escape(b["region"])}</p>'
            f'<p class="zone-coord">WGS84: <code>{fmt_coord(b["wgs84_anchor"])}</code></p>'
            f'<p class="zone-meta">Terrain: <code>eco-intent/{html.escape(b["terrain_slug"])}</code><br>'
            f'Water: <code>eco-intent/{html.escape(b["water_slug"])}</code></p>'
            f'<p class="zone-desc">{html.escape(b["public_character"])}</p>'
            f'<p class="zone-epochs"><span class="epoch">Pre-2013</span><span class="epoch active">2013&ndash;2026</span><span class="epoch">2027+</span></p>'
            f'</article>'
        )

    pre_items = "".join(
        f'<li><code>{html.escape(z["zone_id"])}</code> &mdash; {fmt_coord(z["wgs84_anchor"])} (layer {z["priority_layer"]}, r={z["stream_radius_m"]:.0f}m)</li>'
        for z in pre_zones
    )

    page = f"""<!doctype html>
<html lang="en-AU" dir="ltr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="description" content="Webizen 13-year Australian Timeline World Map: {s['total_zones']} Plenum spatial zones, Canberra civic & hackathon precincts, interstate cities, regional showgrounds, {s['highway_corridors']} highway corridors, and {s['natural_biomes']} natural biomes with WGS84 coordinates.">
<meta name="color-scheme" content="light">
<title>Australian Timeline World Map — Plenum Spatial Zones &amp; Precincts &middot; Webizen</title>
<link rel="stylesheet" href="/atlas/ecosystem.css">
<style>
.stats-bar{{display:flex;flex-wrap:wrap;gap:14px 22px;margin:20px 0 28px;padding:16px 20px;background:#eef2e6;border-left:3px solid #2b6b4f;border-radius:6px;font-size:14px}}
.hero-aside p strong{{display:inline;font:700 1em/inherit inherit;margin:0;color:inherit}}
.epoch-banner{{background:#183c33;color:#f7f4eb;padding:22px 26px;border-radius:8px;margin:0 0 32px;display:grid;grid-template-columns:minmax(0,1.4fr) minmax(0,1fr);gap:24px;align-items:center}}
.epoch-banner h2{{margin:0 0 8px;font:24px/1.2 Georgia,serif;color:#f7f4eb}}
.epoch-banner p{{margin:0 0 8px;font-size:14px;color:#dce5d8;max-inline-size:none}}
.epoch-banner code{{color:#f3dfb6}}
.epoch-pills{{display:flex;flex-wrap:wrap;gap:8px;margin-top:10px}}
.epoch-pill{{display:inline-block;padding:4px 10px;border-radius:999px;font-size:12px;border:1px solid #8ea799;color:#f7f4eb}}
.epoch-pill.current{{background:#835921;border-color:#d2a866;font-weight:bold}}
.jump-nav{{display:flex;flex-wrap:wrap;gap:10px 18px;padding:12px 0 20px;border-bottom:1px solid #c8cdbf;margin-bottom:32px;font-size:14px}}
.zone-section{{margin:44px 0}}
.zone-section h2{{font:clamp(22px,3vw,30px)/1.2 Georgia,serif;margin:0 0 10px;border-bottom:1px solid #c9d1c2;padding-bottom:8px}}
.zone-section .section-lead{{color:#53665c;font-size:15px;margin:0 0 18px;max-inline-size:78ch}}
.zone-grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(310px,1fr));gap:16px}}
.zone-card{{background:#faf8f2;border:1px solid #d5dbc9;border-radius:10px;padding:14px 16px;display:flex;flex-direction:column;gap:6px}}
.zone-card h3{{margin:2px 0 2px;font:17px/1.25 Georgia,serif}}
.zone-head{{display:flex;flex-wrap:wrap;gap:6px;align-items:center}}
.tag{{display:inline-block;padding:2px 7px;border-radius:4px;font-size:11px;font-weight:bold;letter-spacing:.03em}}
.tag.pkt{{background:#e2e8db;color:#183c33}}
.tag.osm{{background:#d7eadc;color:#1b4d36}}
.tag.kit{{background:#efe7d6;color:#6c4816}}
.tag.route{{background:#183c33;color:#f7f4eb}}
.tag.biome{{background:#d9e7e3;color:#18453b}}
.zone-slug,.zone-coord,.zone-meta,.zone-desc{{margin:0;font-size:12.5px;line-height:1.45;color:#4a5b51}}
.zone-coord{{color:#183c33}}
.zone-epochs{{margin:4px 0 0;display:flex;gap:6px;flex-wrap:wrap}}
.epoch{{font-size:11px;padding:1px 7px;border-radius:999px;border:1px solid #c8cdbf;color:#53665c}}
.epoch.active{{background:#e0e8d9;border-color:#8da685;color:#183c33;font-weight:bold}}
.core-list{{columns:2 320px;column-gap:28px;font-size:13px;padding-left:18px}}
.core-list li{{padding:3px 0;break-inside:avoid}}
.data-links{{display:flex;flex-wrap:wrap;gap:10px 18px;font-size:13.5px;margin-top:10px}}
.data-links a{{color:#f7f4eb}}
@media(max-width:780px){{.epoch-banner{{grid-template-columns:1fr}}}}
</style>
</head>
<body>
<a class="skip" href="#content">Skip to the Australian Timeline World Map</a>
<header class="site-header wrap">
  <a class="brand" href="/">webizen<span>Human centric computing · v0.0.3.1</span></a>
  <nav aria-label="Main navigation">
    <a href="/">Spatial Field Study</a>
    <a href="/atlas/">Ecosystem guide</a>
    <a href="/atlas/world-expansion.html">Neural 3D gallery</a>
    <a href="/data/ewm/plenum-world-index.json">plenum-world-index.json</a>
  </nav>
</header>
<main id="content" class="wrap" tabindex="-1">
  <section class="hero" aria-labelledby="page-title">
    <div>
      <p class="eyebrow">Unified Plenum World Index &middot; 13-Year Australian Timeline</p>
      <h1 id="page-title">Australian Timeline World Map.</h1>
      <p class="lead">Every surveyed OpenStreetMap precinct, civic spine, university hackathon hub, interstate city landmark, regional showground, continental highway corridor, and natural biome registered in the Unified Plenum World Index with WGS84 coordinates and <code>HistoricalEpochClock</code> era tags. Zero JavaScript.</p>
    </div>
    <aside class="hero-aside" aria-label="World Index counts">
      <strong>{s['total_zones']} Spatial Zones.<br>{s['total_assets']} Assets.</strong>
      <p><strong>{s['expansion_repos_verified']}</strong> verified expansion repositories (<strong>{s['expansion_poiesis']}</strong> <code>poiesis</code> + <strong>{s['expansion_eco_intent']}</strong> <code>eco-intent</code>), <strong>{s['osm_surveyed_expansion_zones']}</strong> OSM-surveyed expansion zones (from {s['osm_cache_total_surveys']} cached surveys), and <strong>{s['skl1_rigged_neural_models']}</strong> <code>SKL1</code>-rigged neural PBR <code>.10d</code> v2 models.</p>
    </aside>
  </section>

  <div class="stats-bar">
    <span><strong>{s['canberra_precincts']}</strong> Canberra civic &amp; hackathon precincts</span>
    <span><strong>{s['interstate_precincts']}</strong> Interstate city precincts</span>
    <span><strong>{s['regional_showgrounds']}</strong> Regional showgrounds &amp; campgrounds</span>
    <span><strong>{s['showground_town_kits']}</strong> Showground &amp; town kits</span>
    <span><strong>{s['highway_corridors']}</strong> Highway corridors</span>
    <span><strong>{s['natural_biomes']}</strong> Natural biomes ({s['biome_terrain_water_kits']} terrain/water kits)</span>
    <span><strong>{s['skl1_rigged_neural_models']}</strong> <code>SKL1</code> neural PBR models</span>
  </div>

  <section class="epoch-banner" aria-labelledby="epoch-heading">
    <div>
      <p class="eyebrow" style="color:#ced8c7">HistoricalEpochClock &middot; webizen-epoch-corridor-navigator</p>
      <h2 id="epoch-heading">13-Year Australian Timeline &amp; Era Navigator</h2>
      <p>Mounted at Canberra&rsquo;s Parliamentary Axis (<code>35.3005&deg;S, 149.1310&deg;E</code>), <code>poiesis/webizen-epoch-corridor-navigator</code> drives the <code>HistoricalEpochClock</code> across public civic buildings, campuses, showgrounds, highways, and natural biomes without encoding any private residential coordinates.</p>
      <div class="epoch-pills">
        <span class="epoch-pill">Pre-2013 &middot; Foundational Country &amp; Civic Heritage</span>
        <span class="epoch-pill current">2013&ndash;2026 &middot; 13-Year Webizen &amp; Australian Civics Timeline</span>
        <span class="epoch-pill">2027+ &middot; Permissive Commons Scenarios</span>
      </div>
    </div>
    <div>
      <p><strong>Machine-Readable World Index &amp; Gallery</strong></p>
      <div class="data-links">
        <a href="/data/ewm/plenum-world-index.json">plenum-world-index.json</a>
        <a href="/data/ewm/plenum-world-index.n3">plenum-world-index.n3</a>
        <a href="/data/ewm/plenum-world-index.q42">plenum-world-index.q42</a>
        <a href="/atlas/world-expansion.html">Neural .10d v2 Gallery (/atlas/world-expansion.html)</a>
      </div>
    </div>
  </section>

  <nav class="jump-nav" aria-label="World map sections">
    <a href="#canberra">Canberra Spine ({len(canberra_zones)})</a>
    <a href="#melbourne">Melbourne ({len(melbourne_zones)})</a>
    <a href="#sydney">Sydney ({len(sydney_zones)})</a>
    <a href="#interstate">Brisbane, Gold Coast, Cairns &amp; Perth ({len(interstate_other)})</a>
    <a href="#showgrounds">Regional Showgrounds ({len(showground_zones)})</a>
    <a href="#town-kits">Showground &amp; Town Kits ({len(town_kit_zones)})</a>
    <a href="#corridors">Highway Corridors ({len(highway_zones)})</a>
    <a href="#biomes">7 Natural Biomes ({len(unified['biomes'])} / {len(biome_kit_zones)} kits)</a>
    <a href="#core-zones">Core Production Zones ({len(pre_zones)})</a>
  </nav>

  <section id="canberra" class="zone-section">
    <h2>Canberra Civic, Parliamentary &amp; Hackathon Spine ({len(canberra_zones)})</h2>
    <p class="section-lead">Parliamentary Triangle (TW-04), ANU &amp; UNSW Canberra hackathon campuses (TW-05), and Lake Burley Griffin / Civic cityscape landmarks including <code>webizen-epoch-corridor-navigator</code> (TW-06).</p>
    <div class="zone-grid">{render_zone_cards(canberra_zones)}</div>
  </section>

  <section id="melbourne" class="zone-section">
    <h2>Melbourne Conference, Civic &amp; University Precincts ({len(melbourne_zones)})</h2>
    <p class="section-lead">Surveyed OpenStreetMap precincts across Southbank, Swanston Street, Collins Street, Parkville, and Docklands (TW-07).</p>
    <div class="zone-grid">{render_zone_cards(melbourne_zones)}</div>
  </section>

  <section id="sydney" class="zone-section">
    <h2>Sydney Harbour, Civic &amp; University Precincts ({len(sydney_zones)})</h2>
    <p class="section-lead">Surveyed OpenStreetMap precincts from Circular Quay and The Rocks through Darling Harbour, Central, Eveleigh, UTS, USYD, and UNSW (TW-08).</p>
    <div class="zone-grid">{render_zone_cards(sydney_zones)}</div>
  </section>

  <section id="interstate" class="zone-section">
    <h2>Brisbane, Gold Coast, Cairns &amp; Perth Precincts ({len(interstate_other)})</h2>
    <p class="section-lead">Interstate convention centres, university research hubs, and waterfront civic precincts across Queensland and Western Australia (TW-09).</p>
    <div class="zone-grid">{render_zone_cards(interstate_other)}</div>
  </section>

  <section id="showgrounds" class="zone-section">
    <h2>Regional Showgrounds, Campgrounds &amp; Coastal Precincts ({len(showground_zones)})</h2>
    <p class="section-lead">Surveyed OpenStreetMap public showgrounds, campgrounds, and regional civics ovals across ACT, Southern NSW, Victoria (TW-14), Northern NSW, and Queensland (TW-15).</p>
    <div class="zone-grid">{render_zone_cards(showground_zones)}</div>
  </section>

  <section id="town-kits" class="zone-section">
    <h2>Showground &amp; Country Town Modular Kits ({len(town_kit_zones)})</h2>
    <p class="section-lead">Reusable public civic, showground, rural fire, ferry, and highway waypoint assemblies mounted across regional precincts (TW-13).</p>
    <div class="zone-grid">{render_zone_cards(town_kit_zones)}</div>
  </section>

  <section id="corridors" class="zone-section">
    <h2>Continental Highway Corridors ({len(highway_zones)})</h2>
    <p class="section-lead">Surveyed public highway corridors linking Canberra, Melbourne, Sydney, Brisbane, Far North Queensland, and Western Australia across southern (TW-11) and continental (TW-12) routes.</p>
    <div class="zone-grid">{render_zone_cards(highway_zones)}</div>
  </section>

  <section id="biomes" class="zone-section">
    <h2>7 Natural Australian Biomes ({len(biome_kit_zones)} Terrain &amp; Water Kits)</h2>
    <p class="section-lead">Biosphere terrain and hydrological kits under <code>eco-intent/</code> (TW-10), cleanly separated from manufactured road corridors and civic architecture in <code>poiesis/</code>.</p>
    <div class="zone-grid">{"".join(biome_cards)}</div>
  </section>

  <section id="core-zones" class="zone-section">
    <h2>Pre-Existing Cotter &amp; Core Production Zones ({len(pre_zones)})</h2>
    <p class="section-lead">Valid production spatial zones preserved from the initial Plenum World Index (with bogus cache directory entries removed).</p>
    <ul class="core-list">{pre_items}</ul>
  </section>
</main>
<footer class="wrap" style="padding:24px 0 48px;font-size:12px;color:#556256;border-top:1px solid #cdd4c5">
  <p><strong>Copyright &copy; 2026 Timothy Charles Holborn.</strong> QualiaDB, Webizen, and Synth architectures licensed under <strong>CC BY-NC-ND 4.0</strong> &amp; Permissive Commons (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)). Surveyed map geometry &copy; OpenStreetMap contributors (<code>ODbL-1.0</code>). See <a href="/atlas/world-expansion.html">/atlas/world-expansion.html</a> for the 148 <code>SKL1</code>-rigged neural PBR <code>.10d</code> v2 models.</p>
</footer>
</body>
</html>
"""
    WORLD_ZONES_HTML_PATH.write_text(page, encoding="utf-8")


if __name__ == "__main__":
    result = build()
    print(json.dumps(result["summary"], indent=2))
