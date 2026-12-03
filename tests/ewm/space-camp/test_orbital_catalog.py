"""Orbital fleet, sun-activity overlay, and magnetosphere lens catalog."""
from __future__ import annotations

import hashlib
import importlib.util
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HELPER = ROOT / "adapters/qualiadb/q42_web.exe"
N3 = ROOT / "data/ewm/space-camp/orbital-catalog.n3"
Q42 = ROOT / "data/ewm/space-camp/orbital-catalog.q42"
PROD = ROOT / "production/space-camp"
FIRST_PAINT = ROOT / "data/ewm/first-paint.json"
TOOL = ROOT / "tooling/ewm_orbital_catalog.py"
FORBIDDEN = (
    "Timeline.json",
    "INFERRED_WORK",
    "placeIds",
    "Tesla",
    "SpaceX",
    "Elon",
    "ISS",
    "NASA",
    "Starlink",
    "Hubble",
    "Falcon",
)
JSON_JS = {".json", ".js", ".mjs"}
LOCKED = {
    "celestial-sun.10d",
    "celestial-sun-pbr.10d",
    "heliosphere-coupling.emf",
    "ocs-star-taxi.10d",
    "starman-roadster-exhibit.10d",
    "celestial-earth.10d",
    "celestial-moon.10d",
}
MESHES = (
    "orbital-habitat",
    "orbital-comms-sat",
    "orbital-eo-sat",
    "orbital-cubesat",
    "orbital-rocket-body",
    "orbital-panel-debris",
    "orbital-shard-debris",
    "celestial-sun-activity",
    "earth-magnetosphere",
)
DIDS = (
    "did:q42:design:orbital_habitat",
    "did:q42:design:orbital_comms_sat",
    "did:q42:design:orbital_eo_sat",
    "did:q42:design:orbital_cubesat",
    "did:q42:design:orbital_rocket_body",
    "did:q42:design:orbital_panel_debris",
    "did:q42:design:orbital_shard_debris",
    "did:q42:design:celestial_sun_activity",
    "did:q42:design:earth_magnetosphere",
)


def load_producer():
    spec = importlib.util.spec_from_file_location("ewm_orbital_catalog", TOOL)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inspect_q42() -> dict:
    return json.loads(
        subprocess.check_output(
            [str(HELPER), "inspect", str(Q42)],
            encoding="utf-8",
            timeout=90,
        )
    )


def test_orbital_n3_and_q42_exist():
    assert N3.is_file(), N3
    assert Q42.is_file(), Q42
    n3 = N3.read_text(encoding="utf-8")
    assert n3.lstrip().startswith("@prefix")
    assert "orbital-habitat" in n3
    assert "earth-magnetosphere" in n3
    assert "celestial-sun-activity" in n3
    assert "high-harbor" in n3
    assert "junk-leo-00" in n3
    assert "lensKey" in n3
    assert "did:q42:design:orbital_habitat" in n3
    assert "Enhancement" in n3
    assert "firstPaint" not in n3
    assert Q42.read_bytes()[:3] == b"Q42"
    for token in FORBIDDEN:
        assert token not in n3


def test_orbital_q42_volume():
    loaded = inspect_q42()
    assert loaded["reader"] == "qualia_core_db::q42_volume::Q42Volume"
    assert loaded["version"] == 4
    assert loaded["verified_blocks"] is True
    assert loaded["total_quins"] > 200
    kinds = {row[2] for row in loaded["rows"] if str(row[1]).endswith("/kind")}
    assert "https://webizen.au/catalog/EnhancementFragment" in kinds
    assert "https://webizen.au/catalog/Entry" in kinds
    assert "https://webizen.au/scene/placement" in kinds
    assert "https://webizen.au/catalog/InspectionLens" in kinds
    assert "https://webizen.au/catalog/Catalog" not in kinds
    assert "https://webizen.au/scene/world" not in kinds
    paints = [row for row in loaded["rows"] if str(row[1]).endswith("/firstPaint")]
    assert paints == []
    streaming = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/streamingDefault")]
    assert streaming == ["false"]
    inner = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/innerRanges")]
    assert inner == ["false"]
    dids = [str(row[2]) for row in loaded["rows"] if str(row[1]).endswith("/did")]
    for did in DIDS:
        assert any(did in d for d in dids), did
    keys = [str(row[2]).strip('"') for row in loaded["rows"] if str(row[1]).endswith("/lensKey")]
    assert "M" in keys
    ids = [str(row[2]).strip('"') for row in loaded["rows"] if str(row[1]).endswith("/id")]
    assert "high-harbor" in ids
    assert "junk-leo-23" in ids
    assert "junk-geo-07" in ids
    assert "junk-polar-07" in ids
    assert "magnetosphere-shell" in ids
    assert "sun-activity" in ids


def test_static_10d_and_emf_hash_match_q42():
    loaded = inspect_q42()
    for slug in MESHES:
        mesh = PROD / f"{slug}.10d"
        assert mesh.is_file(), mesh
        digest = sha256(mesh)
        hashes = [
            json.loads(row[2]) if str(row[2]).startswith('"') else row[2]
            for row in loaded["rows"]
            if str(row[1]).endswith("/sha256")
            and slug in str(row[0])
            and "pbr" not in str(row[0])
            and "emf" not in str(row[0])
        ]
        assert digest in hashes, slug
        pbr = PROD / f"{slug}-pbr.10d"
        assert pbr.is_file(), pbr
    for slug in ("celestial-sun-activity", "earth-magnetosphere"):
        emf = PROD / f"{slug}.emf"
        assert emf.is_file(), emf
        assert emf.stat().st_size > 1_000_000
        digest = sha256(emf)
        hashes = [
            json.loads(row[2]) if str(row[2]).startswith('"') else row[2]
            for row in loaded["rows"]
            if str(row[1]).endswith("/sha256") and f"{slug}-emf" in str(row[0])
        ]
        assert digest in hashes, slug


def test_locked_celestial_files_untouched():
    prod = load_producer()
    sun = PROD / "celestial-sun.10d"
    assert sun.is_file()
    assert sha256(sun) == "572cde9e61fe840c6f71553a72766830bdf7f34a87869179949fca92df68748c"
    coupling = PROD / "heliosphere-coupling.emf"
    assert coupling.is_file()
    taxi = PROD / "ocs-star-taxi.10d"
    assert taxi.is_file()
    activity = PROD / "celestial-sun-activity.10d"
    assert activity.is_file()
    assert sha256(activity) != sha256(sun)
    assert "celestial-sun.10d" in prod.LOCKED_OUT
    assert "heliosphere-coupling.emf" in prod.LOCKED_OUT


def test_junk_instances_share_three_meshes():
    prod = load_producer()
    places = prod.named_and_junk_placements()
    junk = [p for p in places if p["id"].startswith("junk-")]
    assert len(junk) == 40
    slugs = {p["slug"] for p in junk}
    assert slugs == {
        "orbital-rocket-body",
        "orbital-panel-debris",
        "orbital-shard-debris",
    }
    leo = [p for p in junk if p["band"] == "LEO"]
    geo = [p for p in junk if p["band"] == "GEO"]
    polar = [p for p in junk if p["band"] == "POLAR"]
    assert len(leo) == 24
    assert len(geo) == 8
    assert len(polar) == 8
    harbor = next(p for p in places if p["id"] == "high-harbor")
    assert harbor["altitude_km"] == 420.0
    assert harbor["inclination_deg"] == 51.6


def test_first_paint_untouched_length_24():
    catalog = json.loads(FIRST_PAINT.read_text(encoding="utf-8"))
    assert len(catalog["first_paint"]) == 24
    for slug in MESHES:
        assert slug not in catalog["first_paint"]
    assert catalog["streaming"]["default"] is False
    assert catalog["inner_ranges"] is False


def test_no_json_js_or_trademarks_under_space_camp():
    skip = {"destinations.n3", "charted-path.n3", "space-paths.q42"}
    for folder in (N3.parent, PROD):
        for path in folder.rglob("*"):
            if not path.is_file() or path.name in skip:
                continue
            assert path.suffix.lower() not in JSON_JS, path
            if path.suffix.lower() in {".n3", ".q42"}:
                text = path.read_bytes().decode("latin-1", errors="ignore")
                for token in FORBIDDEN:
                    assert token not in text, (path, token)


def test_producer_does_not_touch_host():
    producer = TOOL.read_text(encoding="utf-8")
    assert "celestial_bodies.rs" in producer
    assert "Does not write first-paint.json" in producer or "does not overwrite" in producer.lower()
    assert "Do not overwrite locked" in producer or "Does not overwrite locked" in producer
