"""Fetch and normalize live ABS SDMX 2.1 CSV slices into N3 (qb: + obs: + sense: + prov:).

Writes edition-scoped N3 datasets under C:/github/webizen-website/data/ewm/abs/
and a starter statistics catalog manifest under data/ewm/statistics-catalog.n3.

Copyright (c) 2026 Timothy Charles Holborn.
Licensed under CC BY-NC-ND 4.0.
"""
from __future__ import annotations

import csv
import hashlib
import io
import json
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT_DIR = ROOT / "data" / "ewm" / "abs"
OUT_DIR.mkdir(parents=True, exist_ok=True)

USER_AGENT = "Webizen-AI-Synth/0.1 (https://github.com/mediaprophet/synth)"

PILOT_DATASETS = [
    {
        "slug": "abs-erp-asgs2016-act-sa2",
        "title": "ABS Estimated Resident Population — ACT SA2 (ASGS 2016 Edition 2)",
        "provider": "ABS",
        "dataflow": "ABS:ABS_ANNUAL_ERP_ASGS2016(1.2.0)",
        "spatial_edition": "ASGS_2016",
        "spatial_prefix": "https://linked.data.gov.au/dataset/asgs2016/SA2/",
        "url": "https://data.api.abs.gov.au/rest/data/ABS,ABS_ANNUAL_ERP_ASGS2016,1.2.0/ERP.SA2.801051053+801051054+801051055.A?startPeriod=2016&endPeriod=2021&format=csv",
        "licence": "https://creativecommons.org/licenses/by/4.0/",
        "review_lane": "open_cc_by",
    },
    {
        "slug": "abs-erp-asgs2021-act-sa2",
        "title": "ABS Estimated Resident Population — ACT SA2 (ASGS 2021 Edition 3)",
        "provider": "ABS",
        "dataflow": "ABS:ABS_ANNUAL_ERP_ASGS2021(1.2.0)",
        "spatial_edition": "ASGS_2021",
        "spatial_prefix": "https://linked.data.gov.au/dataset/asgsed3/SA2/",
        "url": "https://data.api.abs.gov.au/rest/data/ABS,ABS_ANNUAL_ERP_ASGS2021,1.2.0/ERP.SA2.801051053+801051054+801051055.A?startPeriod=2021&endPeriod=2025&format=csv",
        "licence": "https://creativecommons.org/licenses/by/4.0/",
        "review_lane": "open_cc_by",
    },
    {
        "slug": "abs-cpi-canberra-quarterly",
        "title": "ABS Consumer Price Index — Canberra All Groups Quarterly",
        "provider": "ABS",
        "dataflow": "ABS:CPI(1.1.0)",
        "spatial_edition": "ABS_CPI_REGION_2021",
        "spatial_prefix": "https://linked.data.gov.au/dataset/asgsed3/GCCSA/",
        "url": "https://data.api.abs.gov.au/rest/data/ABS,CPI,1.1.0/1.10001.10.8.Q?startPeriod=2016-Q1&endPeriod=2025-Q4&format=csv",
        "licence": "https://creativecommons.org/licenses/by/4.0/",
        "review_lane": "open_cc_by",
    },
]


def parse_time_interval(period: str) -> tuple[str, str]:
    p = period.strip()
    if len(p) == 4 and p.isdigit():
        return f"{p}-01-01T00:00:00Z", f"{p}-12-31T23:59:59Z"
    if "-Q" in p:
        y, q = p.split("-Q", 1)
        q_map = {
            "1": ("01-01", "03-31"),
            "2": ("04-01", "06-30"),
            "3": ("07-01", "09-30"),
            "4": ("10-01", "12-31"),
        }
        s, e = q_map.get(q, ("01-01", "12-31"))
        return f"{y}-{s}T00:00:00Z", f"{y}-{e}T23:59:59Z"
    if len(p) == 7 and p[4] == "-":
        y, m = p.split("-", 1)
        return f"{y}-{m}-01T00:00:00Z", f"{y}-{m}-28T23:59:59Z"
    return f"{p}T00:00:00Z", f"{p}T23:59:59Z"


def map_conf_status(code: str) -> str:
    c = (code or "").strip().upper()
    if c in ("C", "N", "CONFIDENTIAL", "SUPPRESSED"):
        return "stat:SuppressedForPrivacy"
    if c in ("P", "PERTURBED", "PROVISIONAL"):
        return "stat:Perturbed"
    if c in ("E", "ESTIMATED", "MODELLED"):
        return "stat:ModelledEstimate"
    return "stat:Public"


def fetch_and_emit(spec: dict) -> dict:
    req = urllib.request.Request(spec["url"], headers={"User-Agent": USER_AGENT})
    raw = urllib.request.urlopen(req, timeout=30).read()
    sha256 = hashlib.sha256(raw).hexdigest()
    retrieved_at = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    text = raw.decode("utf-8-sig")
    reader = csv.DictReader(io.StringIO(text))
    rows = list(reader)

    ds_iri = f"<https://data.webizen.au/statistics/{spec['slug']}>"
    lines = [
        "@prefix rdf:     <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .",
        "@prefix rdfs:    <http://www.w3.org/2000/01/rdf-schema#> .",
        "@prefix xsd:     <http://www.w3.org/2001/XMLSchema#> .",
        "@prefix skos:    <http://www.w3.org/2004/02/skos/core#> .",
        "@prefix qb:      <http://purl.org/linked-data/cube#> .",
        "@prefix sdmx-d:  <http://purl.org/linked-data/sdmx/2009/dimension#> .",
        "@prefix sdmx-m:  <http://purl.org/linked-data/sdmx/2009/measure#> .",
        "@prefix sdmx-a:  <http://purl.org/linked-data/sdmx/2009/attribute#> .",
        "@prefix prov:    <http://www.w3.org/ns/prov#> .",
        "@prefix dcterms: <http://purl.org/dc/terms/> .",
        "@prefix sense:   <https://ns.webcivics.net/sense/> .",
        "@prefix obs:     <https://ns.webcivics.net/observer/> .",
        "@prefix stat:    <https://ns.webcivics.net/statistics/> .",
        "",
        f"# Generated from live ABS SDMX 2.1 API ({spec['dataflow']})",
        f"# Source SHA-256: {sha256}",
        "",
        f"{ds_iri} a qb:DataSet ;",
        f'    dcterms:title "{spec["title"]}"@en ;',
        f'    dcterms:publisher "{spec["provider"]}" ;',
        f'    dcterms:license <{spec["licence"]}> ;',
        f'    stat:dataflow "{spec["dataflow"]}" ;',
        f'    stat:spatialEdition "{spec["spatial_edition"]}" ;',
        f'    stat:reviewLane "{spec["review_lane"]}" ;',
        f'    prov:wasDerivedFrom <{spec["url"]}> ;',
        f'    prov:generatedAtTime "{retrieved_at}"^^xsd:dateTime ;',
        f'    stat:sourceSha256 "{sha256}" .',
        "",
    ]

    valid_min = None
    valid_max = None
    obs_count = 0

    for idx, row in enumerate(rows):
        val_raw = (row.get("OBS_VALUE") or "").strip()
        if not val_raw:
            continue
        period = (row.get("TIME_PERIOD") or "").strip()
        if not period:
            continue
        t_start, t_end = parse_time_interval(period)
        if valid_min is None or t_start < valid_min:
            valid_min = t_start
        if valid_max is None or t_end > valid_max:
            valid_max = t_end

        area_code = (
            row.get("ASGS_2016")
            or row.get("ASGS_2021")
            or row.get("REGION")
            or row.get("REF_AREA")
            or "AUS"
        ).strip()
        area_iri = f"<{spec['spatial_prefix']}{area_code}>"
        unit = (row.get("UNIT_MEASURE") or "UNIT").strip()
        freq = (row.get("FREQ") or "A").strip()
        conf = map_conf_status(row.get("OBS_STATUS") or row.get("CONF_STATUS") or "")
        measure = (row.get("MEASURE") or "OBS").strip()

        obs_iri = f"<https://data.webizen.au/statistics/{spec['slug']}/obs/{idx}>"
        int_iri = f"<https://data.webizen.au/statistics/{spec['slug']}/interval/{idx}>"
        lines.extend([
            f"{int_iri} a sense:EffectivityInterval ;",
            f'    stat:timePeriod "{period}" ;',
            f'    stat:validFrom "{t_start}"^^xsd:dateTime ;',
            f'    stat:validTo "{t_end}"^^xsd:dateTime .',
            f"{obs_iri} a qb:Observation ;",
            f"    qb:dataSet {ds_iri} ;",
            f"    sdmx-d:refArea {area_iri} ;",
            f'    sdmx-d:timePeriod "{period}" ;',
            f"    sense:validDuring {int_iri} ;",
            f'    stat:spatialEdition "{spec["spatial_edition"]}" ;',
            f'    stat:frequency "{freq}" ;',
            f'    stat:measureCode "{measure}" ;',
            f'    stat:unitMeasure "{unit}" ;',
            f'    sdmx-m:obsValue "{val_raw}"^^xsd:double ;',
            f"    sdmx-a:confStatus {conf} ;",
            f'    prov:generatedAtTime "{retrieved_at}"^^xsd:dateTime .',
            "",
        ])
        obs_count += 1

    out_n3 = OUT_DIR / f"{spec['slug']}.n3"
    out_n3.write_text("\n".join(lines), encoding="utf-8")
    return {
        "slug": spec["slug"],
        "title": spec["title"],
        "provider": spec["provider"],
        "dataflow": spec["dataflow"],
        "spatial_edition": spec["spatial_edition"],
        "valid_min": valid_min,
        "valid_max": valid_max,
        "published_at": retrieved_at,
        "source_sha256": sha256,
        "licence": spec["licence"],
        "review_lane": spec["review_lane"],
        "observations": obs_count,
        "n3_path": str(out_n3),
    }


def main() -> None:
    summaries = []
    for spec in PILOT_DATASETS:
        info = fetch_and_emit(spec)
        summaries.append(info)
        print(f"OK {info['slug']}: {info['observations']} obs, edition={info['spatial_edition']}, {info['valid_min']}..{info['valid_max']}")

    meta_path = OUT_DIR / "pilot-ingest-summary.json"
    meta_path.write_text(json.dumps(summaries, indent=2), encoding="utf-8")
    print(f"Wrote {meta_path}")


if __name__ == "__main__":
    main()
