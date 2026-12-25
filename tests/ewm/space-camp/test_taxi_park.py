"""SPACE-06: Star Taxi parked at camp as a catalog Enhancement sidecar."""
from __future__ import annotations

import hashlib
import importlib.util
import json
import math
import subprocess
import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _rust_src import read_rust_module

ROOT = Path(__file__).resolve().parents[3]
HELPER = ROOT / "adapters/qualiadb/q42_web.exe"
N3 = ROOT / "data/ewm/space-camp/taxi-park.n3"
Q42 = ROOT / "data/ewm/space-camp/taxi-park.q42"
PROD = ROOT / "production/space-camp"
MESH = PROD / "ocs-star-taxi.10d"
PBR = PROD / "ocs-star-taxi-pbr.10d"
FIRST_PAINT = ROOT / "data/ewm/first-paint.json"
VEHICLE = ROOT / "data/ewm/vehicles/passat-b7-jayco.json"
VEHICLE_INDEX = ROOT / "data/ewm/vehicles/vehicles-index.json"
BOOT = ROOT / "native/world-host/src/runtime/boot.rs"
CATALOG_RS = ROOT / "native/world-host/src/runtime/catalog.rs"
VIBE = ROOT / "site/world/field-study.vibe"
PACKAGES = ROOT / "packages/current.json"
TOOL = ROOT / "tooling/ewm_space_taxi_catalog.py"
DID = "did:q42:design:ocs_star_taxi"
FORBIDDEN = ("Timeline.json", "INFERRED_WORK", "placeIds", "Tesla", "SpaceX", "Elon")
JSON_JS = {".json", ".js", ".mjs"}


def load_producer():
    spec = importlib.util.spec_from_file_location("ewm_space_taxi_catalog", TOOL)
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


def owned_files(folder: Path) -> list[Path]:
    if not folder.is_dir():
        return []
    skip = {"destinations.n3", "charted-path.n3", "space-paths.q42"}
    return [
        path
        for path in folder.rglob("*")
        if path.is_file() and path.name not in skip
    ]


def test_taxi_park_n3_and_q42_exist():
    assert N3.is_file(), N3
    assert Q42.is_file(), Q42
    n3 = N3.read_text(encoding="utf-8")
    assert n3.lstrip().startswith("@prefix")
    assert "@prefix rel:" in n3
    assert "ocs-star-taxi" in n3
    assert DID in n3
    assert "Enhancement" in n3
    assert "firstPaint" not in n3
    assert Q42.read_bytes()[:3] == b"Q42"
    for token in FORBIDDEN:
        assert token not in n3


def test_taxi_park_q42_volume():
    loaded = inspect_q42()
    assert loaded["reader"] == "qualia_core_db::q42_volume::Q42Volume"
    assert loaded["version"] == 4
    assert loaded["verified_blocks"] is True
    assert loaded["total_quins"] > 20
    kinds = {row[2] for row in loaded["rows"] if str(row[1]).endswith("/kind")}
    assert "https://webizen.au/catalog/EnhancementFragment" in kinds
    assert "https://webizen.au/catalog/Entry" in kinds
    assert "https://webizen.au/scene/placement" in kinds
    assert "https://webizen.au/catalog/Catalog" not in kinds
    assert "https://webizen.au/scene/world" not in kinds
    paints = [row for row in loaded["rows"] if str(row[1]).endswith("/firstPaint")]
    assert paints == []
    streaming = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/streamingDefault")]
    assert streaming == ["false"]
    inner = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/innerRanges")]
    assert inner == ["false"]
    roles = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/role")]
    assert any("Enhancement" in str(r) for r in roles)
    dids = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/did")]
    assert any(DID in str(d) for d in dids)
    ids = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/id")]
    assert any("ocs-star-taxi" in str(i) for i in ids)
    urls = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/url")]
    assert any("/production/space-camp/ocs-star-taxi.10d" in str(u) for u in urls)
    assert not any(str(row[2]).startswith("[") for row in loaded["rows"])


def test_placement_beside_passat_on_catchment():
    prod = load_producer()
    loaded = inspect_q42()

    def number(pred: str) -> float:
        values = [
            json.loads(row[2]) if str(row[2])[:1] in "-0123456789\"" else float(row[2])
            for row in loaded["rows"]
            if str(row[1]).endswith("/" + pred)
            and str(row[0]).endswith("/ocs-star-taxi")
            and "placement" in str(row[0])
        ]
        assert values, pred
        return float(values[0])

    x = number("translationX")
    y = number("translationY")
    z = number("translationZ")
    assert x == prod.TAXI_X
    assert z == prod.TAXI_Z
    assert abs(y - prod.catchment_height_at(x, z)) < 1e-12
    assert abs(y - prod.GROUND_Y) < 1e-12
    d = math.hypot(x - prod.CAMPSITE_SPAWN_X, z - prod.CAMPSITE_SPAWN_Z)
    assert 3.0 <= d <= 8.0
    prod.refuse_collision()
    ids = [
        json.loads(row[2]) if str(row[2]).startswith('"') else row[2]
        for row in loaded["rows"]
        if str(row[1]).endswith("/id") and "placement" in str(row[0])
    ]
    assert "ocs-star-taxi" in ids


def test_attested_static_10d_hash_matches_q42():
    assert MESH.is_file(), MESH
    assert MESH.stat().st_size >= 1000
    digest = sha256(MESH)
    loaded = inspect_q42()
    hashes = [
        json.loads(row[2]) if str(row[2]).startswith('"') else row[2]
        for row in loaded["rows"]
        if str(row[1]).endswith("/sha256") and "ocs-star-taxi" in str(row[0]) and "pbr" not in str(row[0])
    ]
    assert digest in hashes
    if PBR.is_file():
        pbr_digest = sha256(PBR)
        pbr_hashes = [
            json.loads(row[2]) if str(row[2]).startswith('"') else row[2]
            for row in loaded["rows"]
            if str(row[1]).endswith("/sha256") and "ocs-star-taxi-pbr" in str(row[0])
        ]
        assert pbr_digest in pbr_hashes


def test_first_paint_untouched_length_24():
    catalog = json.loads(FIRST_PAINT.read_text(encoding="utf-8"))
    assert len(catalog["first_paint"]) == 24
    assert "ocs-star-taxi" not in catalog["first_paint"]
    assert "ocs-star-taxi-pbr" not in catalog["first_paint"]
    assert catalog["streaming"]["default"] is False
    assert catalog["inner_ranges"] is False
    ids = {row["scene_id"] for row in catalog["entries"]}
    assert "ocs-star-taxi" not in ids


def test_no_json_js_under_space_camp_owned_globs():
    for folder in (N3.parent, PROD):
        for path in owned_files(folder):
            assert path.suffix.lower() not in JSON_JS, path
            blob = path.read_bytes()
            if path.suffix.lower() in {".n3", ".q42", ".10d", ".emf"}:
                text = blob.decode("latin-1", errors="ignore")
                for token in FORBIDDEN:
                    assert token not in text, (path, token)


def test_passat_jayco_vehicle_descriptor_untouched():
    vehicle = json.loads(VEHICLE.read_text(encoding="utf-8"))
    assert vehicle["schema"] == "webizen.vehicle-descriptor/v1"
    assert vehicle["id"] == "passat-b7-jayco"
    assert vehicle["rig_class"] == "car-camper-trailer"
    assert "ocs-star-taxi" not in json.dumps(vehicle)
    index = json.loads(VEHICLE_INDEX.read_text(encoding="utf-8"))
    blob = json.dumps(index)
    assert "ocs-star-taxi" not in blob
    assert DID not in blob


def test_space06_does_not_own_integrator_or_excluded_paths():
    producer = TOOL.read_text(encoding="utf-8")
    assert "first-paint.json" in producer
    assert "Does not write first-paint.json" in producer or "must not rewrite" in producer
    boot = read_rust_module(BOOT)
    # SPACE-12 closeout: integrator_route landed; boot loads the sidecar volume.
    assert "taxi-park.q42" in boot
    assert "/data/ewm/space-camp/taxi-park.q42" in boot
    catalog = read_rust_module(CATALOG_RS)
    assert "ocs-star-taxi" not in catalog
    vibe = VIBE.read_text(encoding="utf-8")
    assert "ocs-star-taxi" not in vibe
    packages = PACKAGES.read_text(encoding="utf-8")
    assert "ocs-star-taxi" not in packages
    assert 'if id == "car"' not in producer
    assert "camp.rs" not in producer
