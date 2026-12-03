"""SPACE-05: pack JPL Horizons Moon 301 and Starman -143205 as N3.

Bounded download of the official Horizons VECTOR table (CSV_FORMAT, ICRF).
Parse the CSV between $$SOE and $$EOE only. Convert packed km to metres by
scale; do not run an orbital solver. Visitors never read N3. Seal to Q42VOL v4
with q42_web.exe (host inspect path). Do not write JSON ephemeris. Do not
rewrite Earth or Mars records in data/publications/aaa/space/vectors.json.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import math
import re
import subprocess
import sys
import tempfile
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FRAMES = ROOT / "data" / "ewm" / "frames"
VECTORS_JSON = ROOT / "data" / "publications" / "aaa" / "space" / "vectors.json"
HELPER = ROOT / "adapters" / "qualiadb" / "q42_web.exe"
FORBIDDEN_JSON = (
    FRAMES / "moon-horizons.json",
    FRAMES / "starman-horizons.json",
)
VOLUME_CAP = 16 * 1024 * 1024
PREFIX_RE = re.compile(r"^@prefix\s+(\w+):\s+<([^>]+)>\s*\.\s*$")
HORIZONS_API = "https://ssd.jpl.nasa.gov/api/horizons.api"
HORIZONS_HOME = "https://ssd.jpl.nasa.gov/"
HORIZONS_FAQ = "https://ssd.jpl.nasa.gov/faq.html"
EPOCH_TDB = "2026-11-16T00:00:00Z"
JD_TDB = 2461360.5
AU_KM = 149597870.7
MOON_MEAN_KM = 384400.0
MOON_TOL_KM = 20000.0
STARMAN_AU_MIN = 0.99
STARMAN_AU_MAX = 1.66
DOWNLOAD_CAP = 250_000
TIMEOUT_S = 45
TRADEMARK_RE = re.compile(r"tesla|spacex|elon", re.IGNORECASE)
NUMBER = re.compile(
    r'ocs:(icrf[XYZ]_m|icrfV[xyz]_m_s|jpl[XYZ]_km|jplV[xyz]_km_s|jdTdb)\s+"([^"]+)"\^\^xsd:double'
)
SHA_RE = re.compile(r'ocs:jplCsvSha256\s+"([0-9a-f]{64})"')
BOOL_RE = re.compile(r"ocs:originApproximate\s+(true|false)")
CENTRE_RE = re.compile(r'ocs:jplCentre\s+"([^"]+)"')
TARGET_RE = re.compile(r'ocs:jplTargetId\s+"([^"]+)"')

BODIES = (
    {
        "slug": "moon",
        "label": "Moon (Luna / JPL 301)",
        "did": "did:q42:cosmos:moon",
        "usri": "urn:omni:v1:physical:observable:standard:moon:icrf",
        "parent": "did:q42:cosmos:earth",
        "target_id": "301",
        "centre": "500@399",
        "scale_regime": "HeliocentricIcrf",
        "n3_name": "moon-horizons.n3",
        "q42_name": "moon-horizons.q42",
        "pack_iri": "https://webizen.au/data/ewm/frames/moon-horizons",
        "radius_m": 1_737_400.0,
    },
    {
        "slug": "starman",
        "label": "Starman Roadster exhibit (JPL -143205)",
        "did": "did:q42:cosmos:starman-roadster",
        "usri": "urn:omni:v1:physical:observable:standard:sol:starman-roadster",
        "parent": "did:q42:cosmos:sun",
        "target_id": "-143205",
        "centre": "500@10",
        "scale_regime": "HeliocentricIcrf",
        "n3_name": "starman-horizons.n3",
        "q42_name": "starman-horizons.q42",
        "pack_iri": "https://webizen.au/data/ewm/frames/starman-horizons",
        "radius_m": 4.0,
    },
)


def n3_path(body: dict) -> Path:
    return FRAMES / body["n3_name"]


def q42_path(body: dict) -> Path:
    return FRAMES / body["q42_name"]


def lit_double(value: float) -> str:
    if not math.isfinite(value):
        raise SystemExit("Non-finite Horizons number")
    return f'"{format(value, ".17g")}"^^xsd:double'


def horizons_url(target_id: str, centre: str) -> str:
    params = {
        "format": "json",
        "COMMAND": f"'{target_id}'",
        "MAKE_EPHEM": "'YES'",
        "EPHEM_TYPE": "'VECTORS'",
        "CENTER": f"'{centre}'",
        "START_TIME": "'2026-11-16'",
        "STOP_TIME": "'2026-11-17'",
        "STEP_SIZE": "'1 d'",
        "OUT_UNITS": "'KM-S'",
        "VEC_TABLE": "'2'",
        "REF_SYSTEM": "'ICRF'",
        "REF_PLANE": "'FRAME'",
        "TIME_TYPE": "'TDB'",
        "CSV_FORMAT": "'YES'",
    }
    return HORIZONS_API + "?" + urllib.parse.urlencode(params)


def fetch_horizons(target_id: str, centre: str) -> tuple[str, bytes, str]:
    url = horizons_url(target_id, centre)
    with urllib.request.urlopen(url, timeout=TIMEOUT_S) as response:
        raw = response.read(DOWNLOAD_CAP + 1)
    if len(raw) > DOWNLOAD_CAP:
        raise SystemExit(f"bounded download exceeded for {target_id}")
    # Official Horizons JSON envelope; the VECTOR table is the result text.
    import json

    data = json.loads(raw)
    if "error" in data:
        raise SystemExit(data["error"])
    text = data["result"]
    if "$$SOE" not in text or "$$EOE" not in text:
        raise SystemExit(f"Horizons result for {target_id} is not a VECTOR table")
    return url, raw, text


def parse_csv_table(text: str) -> tuple[str, list[dict]]:
    start = text.index("$$SOE")
    end = text.index("$$EOE") + len("$$EOE")
    csv_block = text[start:end]
    body = text.split("$$SOE", 1)[1].split("$$EOE", 1)[0].strip()
    rows = []
    for row in csv.reader(body.splitlines()):
        if len(row) < 8:
            raise SystemExit("Horizons CSV row is short")
        rows.append(
            {
                "jd_tdb": float(row[0]),
                "calendar_tdb": row[1].strip(),
                "position_km": [float(v) for v in row[2:5]],
                "velocity_km_s": [float(v) for v in row[5:8]],
            }
        )
    if not rows:
        raise SystemExit("Horizons CSV table is empty")
    return csv_block, rows


def epoch_row(rows: list[dict]) -> dict:
    for row in rows:
        if abs(row["jd_tdb"] - JD_TDB) < 1e-9:
            return row
    raise SystemExit(f"no Horizons row at JD {JD_TDB}")


def hypot3(vec: list[float]) -> float:
    return math.sqrt(vec[0] * vec[0] + vec[1] * vec[1] + vec[2] * vec[2])


def write_n3(body: dict, url: str, csv_block: str, row: dict) -> Path:
    FRAMES.mkdir(parents=True, exist_ok=True)
    pos_km = row["position_km"]
    vel_km_s = row["velocity_km_s"]
    pos_m = [v * 1000.0 for v in pos_km]
    vel_m_s = [v * 1000.0 for v in vel_km_s]
    csv_sha = hashlib.sha256(csv_block.encode("utf-8")).hexdigest()
    n3 = f"""@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .
@prefix dct:  <http://purl.org/dc/terms/> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix ocs:  <https://webizen.au/ontology/ocs#> .

<{body['pack_iri']}>
    a ocs:HorizonsVectorPack, prov:Entity ;
    rdfs:label "{body['label']} Horizons pack" ;
    dct:title "{body['label']} ICRF VECTOR pack" ;
    dct:source <{HORIZONS_HOME}> ;
    dct:license <{HORIZONS_FAQ}> ;
    dct:rights "JPL Solar System Dynamics FAQ identifies site data as public domain; credit NASA/JPL Horizons; no endorsement implied." ;
    prov:wasDerivedFrom <{url}> ;
    ocs:packedBy "SPACE-05" ;
    ocs:jplTargetId "{body['target_id']}" ;
    ocs:jplCentre "{body['centre']}" ;
    ocs:refSystem "ICRF" ;
    ocs:refPlane "FRAME" ;
    ocs:timeScale "TDB" ;
    ocs:outUnits "KM-S" ;
    ocs:epochTdb "{EPOCH_TDB}" ;
    ocs:jdTdb {lit_double(JD_TDB)} ;
    ocs:jplCsvSha256 "{csv_sha}" ;
    ocs:originApproximate false ;
    ocs:aboutFrame <{body['did']}> .

<{body['did']}>
    a ocs:OcsFrameNode, ocs:CelestialBody, ocs:HorizonsPackedOrigin ;
    rdfs:label "{body['label']}" ;
    ocs:scaleRegime "{body['scale_regime']}" ;
    ocs:usri "{body['usri']}" ;
    ocs:parentFrame <{body['parent']}> ;
    ocs:jplTargetId "{body['target_id']}" ;
    ocs:jplCentre "{body['centre']}" ;
    ocs:epochTdb "{EPOCH_TDB}" ;
    ocs:jdTdb {lit_double(JD_TDB)} ;
    ocs:jplX_km {lit_double(pos_km[0])} ;
    ocs:jplY_km {lit_double(pos_km[1])} ;
    ocs:jplZ_km {lit_double(pos_km[2])} ;
    ocs:jplVx_km_s {lit_double(vel_km_s[0])} ;
    ocs:jplVy_km_s {lit_double(vel_km_s[1])} ;
    ocs:jplVz_km_s {lit_double(vel_km_s[2])} ;
    ocs:icrfX_m {lit_double(pos_m[0])} ;
    ocs:icrfY_m {lit_double(pos_m[1])} ;
    ocs:icrfZ_m {lit_double(pos_m[2])} ;
    ocs:icrfVx_m_s {lit_double(vel_m_s[0])} ;
    ocs:icrfVy_m_s {lit_double(vel_m_s[1])} ;
    ocs:icrfVz_m_s {lit_double(vel_m_s[2])} ;
    ocs:radiusM {lit_double(body['radius_m'])} ;
    ocs:originApproximate false ;
    ocs:jplCsvSha256 "{csv_sha}" ;
    dct:source <{HORIZONS_HOME}> ;
    dct:license <{HORIZONS_FAQ}> ;
    prov:wasDerivedFrom <{url}> .
"""
    if TRADEMARK_RE.search(n3):
        raise SystemExit("trademark string leaked into Horizons N3")
    path = n3_path(body)
    path.write_text(n3, encoding="utf-8", newline="\n")
    return path


def parse_n3_doubles(text: str) -> dict[str, float]:
    values: dict[str, float] = {}
    for match in NUMBER.finditer(text):
        values[match.group(1)] = float(match.group(2))
    return values


def split_top_level(text: str, sep: str) -> list[str]:
    parts: list[str] = []
    buf: list[str] = []
    i = 0
    depth = 0
    in_str = False
    while i < len(text):
        ch = text[i]
        if in_str:
            buf.append(ch)
            if ch == "\\" and i + 1 < len(text):
                buf.append(text[i + 1])
                i += 2
                continue
            if ch == '"':
                in_str = False
            i += 1
            continue
        if ch == '"':
            in_str = True
            buf.append(ch)
            i += 1
            continue
        if ch == "<":
            depth += 1
            buf.append(ch)
            i += 1
            continue
        if ch == ">":
            depth = max(0, depth - 1)
            buf.append(ch)
            i += 1
            continue
        if depth == 0 and text.startswith(sep, i):
            parts.append("".join(buf).strip())
            buf = []
            i += len(sep)
            continue
        buf.append(ch)
        i += 1
    tail = "".join(buf).strip()
    if tail:
        parts.append(tail)
    return parts


def split_pred_obj(part: str) -> tuple[str, str]:
    depth = 0
    in_str = False
    i = 0
    while i < len(part):
        ch = part[i]
        if in_str:
            if ch == "\\" and i + 1 < len(part):
                i += 2
                continue
            if ch == '"':
                in_str = False
            i += 1
            continue
        if ch == '"':
            in_str = True
            i += 1
            continue
        if ch == "<":
            depth += 1
        elif ch == ">":
            depth = max(0, depth - 1)
        elif ch.isspace() and depth == 0:
            pred = part[:i].strip()
            obj = part[i:].strip()
            if not pred or not obj:
                raise SystemExit(f"N3 predicate/object split failed: {part[:120]}")
            return pred, obj
        i += 1
    raise SystemExit(f"N3 predicate has no object: {part[:120]}")


def expand_curie(term: str, prefixes: dict[str, str]) -> str:
    if term == "a":
        return "<" + prefixes["rdf"] + "type>"
    if term.startswith("<") and term.endswith(">"):
        return term
    if ":" in term:
        pfx, local = term.split(":", 1)
        if pfx in prefixes:
            return "<" + prefixes[pfx] + local + ">"
    raise SystemExit(f"cannot expand N3 term {term}")


def object_term(term: str, prefixes: dict[str, str]) -> str:
    term = term.strip()
    if term in ("true", "false"):
        return term
    if term.startswith("<") and term.endswith(">"):
        return term
    if term.startswith('"'):
        if "^^" in term:
            lit, typ = term.rsplit("^^", 1)
            return f"{lit}^^{expand_curie(typ, prefixes)}"
        return term
    return expand_curie(term, prefixes)


def n3_to_triples(text: str) -> list[list[str]]:
    prefixes: dict[str, str] = {}
    buf: list[str] = []
    statements: list[str] = []
    in_prefixes = True
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if in_prefixes and line.startswith("@prefix"):
            match = PREFIX_RE.match(line)
            if match is None:
                raise SystemExit(f"bad @prefix {line}")
            prefixes[match.group(1)] = match.group(2)
            continue
        in_prefixes = False
        buf.append(line)
        if line.endswith("."):
            statements.append(" ".join(buf))
            buf = []
    if buf:
        raise SystemExit("unterminated N3 statement")
    triples: list[list[str]] = []
    for stmt in statements:
        stmt = stmt.rstrip(".").strip()
        if not stmt.startswith("<"):
            raise SystemExit(f"N3 subject must be an IRI: {stmt[:80]}")
        end = stmt.index(">")
        subject = stmt[: end + 1]
        rest = stmt[end + 1 :].strip()
        for part in split_top_level(rest, ";"):
            if not part:
                continue
            pred, obj = split_pred_obj(part)
            predicate = expand_curie(pred, prefixes)
            objects = split_top_level(obj, ",") if pred == "a" else [obj]
            for item in objects:
                triples.append([subject, predicate, object_term(item, prefixes)])
    if not triples:
        raise SystemExit("N3 produced no triples")
    return triples


def inspect_q42(path: Path) -> dict:
    if not HELPER.is_file():
        raise SystemExit(f"Missing Q42 helper {HELPER}")
    run = subprocess.run(
        [str(HELPER), "inspect", str(path)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=90,
    )
    if run.returncode:
        raise SystemExit(
            run.stderr.strip() or run.stdout.strip() or f"q42_web inspect failed on {path}"
        )
    loaded = json.loads(run.stdout)
    if loaded.get("version") != 4:
        raise SystemExit(f"{path} is not Q42VOL v4")
    if loaded.get("verified_blocks") is not True:
        raise SystemExit(f"{path} SuperBlocks failed verification")
    if loaded.get("reader") != "qualia_core_db::q42_volume::Q42Volume":
        raise SystemExit(f"{path} is not a QualiaDB Q42 volume")
    return loaded


def seal_q42(body: dict, triples: list[list[str]]) -> dict:
    if not HELPER.is_file():
        raise SystemExit(f"Missing Q42 helper {HELPER}")
    dest = q42_path(body)
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="space05-q42-") as tmp:
        tmp_dir = Path(tmp)
        triple_path = tmp_dir / "triples.json"
        named = tmp_dir / body["q42_name"]
        triple_path.write_text(
            json.dumps(triples, ensure_ascii=False) + "\n", encoding="utf-8"
        )
        run = subprocess.run(
            [str(HELPER), "build", str(triple_path), str(named)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=90,
        )
        if run.returncode:
            raise SystemExit(run.stderr.strip() or run.stdout.strip() or "q42_web build failed")
        raw = named.read_bytes()
        if raw[:3] != b"Q42":
            raise SystemExit(f"{named} is not a Q42 volume")
        if len(raw) > VOLUME_CAP:
            raise SystemExit(f"{body['q42_name']} exceeds 16 MiB whole-volume cap")
        dest.write_bytes(raw)
    loaded = inspect_q42(dest)
    if loaded.get("total_quins") != len(triples):
        raise SystemExit(
            f"{dest} quin count {loaded.get('total_quins')} != {len(triples)} triples"
        )
    return loaded


def row_pred(pred: str) -> str:
    return pred.strip("<>").rsplit("#", 1)[-1].rsplit("/", 1)[-1]


def row_obj(obj: str) -> str:
    obj = obj.strip()
    if obj.startswith('"'):
        end = obj.find('"^^')
        if end > 0:
            return obj[1:end]
        if obj.endswith('"') and len(obj) >= 2:
            return obj[1:-1]
    return obj.strip("<>")


def verify_q42_rows(body: dict, loaded: dict, values: dict[str, float], csv_sha: str) -> None:
    rows = loaded.get("rows") or []
    blob = json.dumps(rows)
    if "ssd.jpl.nasa.gov" not in blob:
        raise SystemExit(f"{body['q42_name']} missing ssd.jpl.nasa.gov source URL")
    if csv_sha not in blob:
        raise SystemExit(f"{body['q42_name']} missing CSV SHA-256 provenance")
    if body["did"] not in blob:
        raise SystemExit(f"{body['q42_name']} missing {body['did']}")
    if body["centre"] not in blob:
        raise SystemExit(f"{body['q42_name']} missing centre {body['centre']}")
    by_pred: dict[str, list[str]] = {}
    for row in rows:
        if body["did"] not in row[0]:
            continue
        by_pred.setdefault(row_pred(row[1]), []).append(row_obj(row[2]))
    if "false" not in by_pred.get("originApproximate", []):
        raise SystemExit(f"{body['q42_name']} originApproximate is not false")
    required = (
        "icrfX_m",
        "icrfY_m",
        "icrfZ_m",
        "icrfVx_m_s",
        "icrfVy_m_s",
        "icrfVz_m_s",
        "jplX_km",
        "jplY_km",
        "jplZ_km",
    )
    for key in required:
        objs = by_pred.get(key, [])
        if not objs:
            raise SystemExit(f"{body['q42_name']} missing {key}")
        if abs(float(objs[0]) - values[key]) > max(0.01, abs(values[key]) * 1e-12):
            raise SystemExit(f"{body['q42_name']} {key} mismatch with N3")


def refuse_json_ephemeris() -> None:
    for path in FORBIDDEN_JSON:
        if path.exists():
            raise SystemExit(f"forbidden JSON ephemeris file present: {path}")


def verify_body(body: dict) -> dict:
    n3_file = n3_path(body)
    q42_file = q42_path(body)
    if not n3_file.is_file():
        raise SystemExit(f"missing {n3_file}")
    if not q42_file.is_file():
        raise SystemExit(f"missing {q42_file}")
    raw_q42 = q42_file.read_bytes()
    if raw_q42[:3] != b"Q42":
        raise SystemExit(f"{q42_file} is not a sealed Q42 volume")
    text = n3_file.read_text(encoding="utf-8")
    if TRADEMARK_RE.search(text):
        raise SystemExit(f"trademark string in {n3_file}")
    if "ssd.jpl.nasa.gov" not in text:
        raise SystemExit(f"{n3_file} missing ssd.jpl.nasa.gov source URL")
    if HORIZONS_FAQ not in text:
        raise SystemExit(f"{n3_file} missing Horizons licence URL")
    if "jplCsvSha256" not in text:
        raise SystemExit(f"{n3_file} missing CSV SHA-256 provenance")
    sha_match = SHA_RE.search(text)
    if not sha_match:
        raise SystemExit(f"{n3_file} CSV SHA-256 is not 64 hex chars")
    bools = BOOL_RE.findall(text)
    if not bools or any(flag != "false" for flag in bools):
        raise SystemExit(f"{n3_file} originApproximate must be false after pack")
    centre = CENTRE_RE.search(text)
    target = TARGET_RE.search(text)
    if centre is None or centre.group(1) != body["centre"]:
        raise SystemExit(f"{n3_file} jplCentre must be {body['centre']}")
    if target is None or target.group(1) != body["target_id"]:
        raise SystemExit(f"{n3_file} jplTargetId must be {body['target_id']}")
    if f'ocs:epochTdb "{EPOCH_TDB}"' not in text:
        raise SystemExit(f"{n3_file} epoch must be {EPOCH_TDB}")
    values = parse_n3_doubles(text)
    required = (
        "icrfX_m",
        "icrfY_m",
        "icrfZ_m",
        "icrfVx_m_s",
        "icrfVy_m_s",
        "icrfVz_m_s",
        "jplX_km",
        "jplY_km",
        "jplZ_km",
        "jdTdb",
    )
    missing = [key for key in required if key not in values]
    if missing:
        raise SystemExit(f"{n3_file} missing {missing}")
    if abs(values["jdTdb"] - JD_TDB) > 1e-9:
        raise SystemExit(f"{n3_file} jdTdb is not {JD_TDB}")
    for axis in ("X", "Y", "Z"):
        km = values[f"jpl{axis}_km"]
        metres = values[f"icrf{axis}_m"]
        scale_err = abs(metres - km * 1000.0)
        if scale_err > max(0.01, abs(metres) * 1e-12):
            raise SystemExit(f"{n3_file} {axis} m is not km * 1000")
    pos_km = [values["jplX_km"], values["jplY_km"], values["jplZ_km"]]
    distance_km = hypot3(pos_km)
    if body["slug"] == "moon":
        if abs(distance_km - MOON_MEAN_KM) > MOON_TOL_KM:
            raise SystemExit(
                f"Moon distance {distance_km:.3f} km outside {MOON_MEAN_KM} +/- {MOON_TOL_KM} km"
            )
    elif body["slug"] == "starman":
        au = distance_km / AU_KM
        if au < STARMAN_AU_MIN or au > STARMAN_AU_MAX:
            raise SystemExit(
                f"Starman heliocentric distance {au:.6f} AU outside {STARMAN_AU_MIN}-{STARMAN_AU_MAX} AU"
            )
    else:
        raise SystemExit(f"unknown body {body['slug']}")
    loaded = inspect_q42(q42_file)
    verify_q42_rows(body, loaded, values, sha_match.group(1))
    return {
        "did": body["did"],
        "n3": str(n3_file),
        "q42": str(q42_file),
        "q42_sha256": hashlib.sha256(raw_q42).hexdigest(),
        "q42_bytes": len(raw_q42),
        "q42_quins": loaded.get("total_quins"),
        "csv_sha256": sha_match.group(1),
        "distance_km": distance_km,
        "distance_au": distance_km / AU_KM,
        "origin_m": [
            values["icrfX_m"],
            values["icrfY_m"],
            values["icrfZ_m"],
        ],
        "velocity_m_s": [
            values["icrfVx_m_s"],
            values["icrfVy_m_s"],
            values["icrfVz_m_s"],
        ],
    }


def verify_vectors_json_untouched() -> None:
    if not VECTORS_JSON.is_file():
        raise SystemExit(f"missing {VECTORS_JSON}")
    text = VECTORS_JSON.read_text(encoding="utf-8")
    if '"body": "earth"' not in text or '"body": "mars"' not in text:
        raise SystemExit("Earth/Mars Horizons records missing from vectors.json")
    if "jpl-earth-20261116" not in text or "jpl-mars-20261116" not in text:
        raise SystemExit("Earth/Mars pack ids changed in vectors.json")


def pack_body(body: dict) -> Path:
    url, _raw, text = fetch_horizons(body["target_id"], body["centre"])
    csv_block, rows = parse_csv_table(text)
    row = epoch_row(rows)
    return write_n3(body, url, csv_block, row)


def seal_body(body: dict) -> dict:
    n3_file = n3_path(body)
    if not n3_file.is_file():
        raise SystemExit(f"missing {n3_file}; run --fetch first")
    triples = n3_to_triples(n3_file.read_text(encoding="utf-8"))
    return seal_q42(body, triples)


def cmd_fetch() -> int:
    refuse_json_ephemeris()
    written = []
    for body in BODIES:
        path = pack_body(body)
        loaded = seal_body(body)
        written.append(str(path))
        print(f"wrote {path}")
        print(f"sealed {q42_path(body)} quins={loaded['total_quins']}")
    verify_vectors_json_untouched()
    print("fetch complete; offline --verify next")
    for path in written:
        print(path)
    return 0


def cmd_seal() -> int:
    refuse_json_ephemeris()
    for body in BODIES:
        loaded = seal_body(body)
        print(f"sealed {q42_path(body)} quins={loaded['total_quins']}")
    return cmd_verify()


def cmd_verify() -> int:
    refuse_json_ephemeris()
    verify_vectors_json_untouched()
    reports = [verify_body(body) for body in BODIES]
    for report in reports:
        print(
            "{did} distance_km={distance_km:.6f} distance_au={distance_au:.6f} csv={csv_sha256} q42={q42_sha256} quins={q42_quins}".format(
                **report
            )
        )
    print("SPACE-05 offline verify pass")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--fetch",
        action="store_true",
        help="Download Horizons VECTOR CSV and write N3 packs (live network).",
    )
    parser.add_argument(
        "--seal",
        action="store_true",
        help="Seal existing N3 packs to Q42VOL v4 with q42_web.exe (offline).",
    )
    parser.add_argument(
        "--verify",
        action="store_true",
        help="Offline: read packed N3/Q42 only; no Horizons call; no JSON vectors.",
    )
    args = parser.parse_args()
    chosen = sum(bool(flag) for flag in (args.fetch, args.seal, args.verify))
    if chosen > 1:
        raise SystemExit("use one of --fetch, --seal, or --verify")
    if args.fetch:
        return cmd_fetch()
    if args.seal:
        return cmd_seal()
    return cmd_verify()


if __name__ == "__main__":
    raise SystemExit(main())
