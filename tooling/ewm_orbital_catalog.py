"""Install orbital fleet, sun-activity overlay, and magnetosphere lens.

N3 is producer RDF. Visitors never read N3. q42_web.exe seals
orbital-catalog.q42 (Q42VOL v4). Hash-compare copy into
production/space-camp/. HTTP Range whole-entry static .10d/.emf.

Does not write first-paint.json, catalog.rs, celestial_bodies.rs,
field-study.vibe, packages/current.json, destinations.n3,
charted-path.n3, or space-paths.q42. Does not overwrite locked
celestial-sun.10d, heliosphere-coupling.emf, taxi, globes, or starman.
Four-tuple stays 24. streaming.default stays false. inner_ranges stays false.
No JSON or JS under data/ewm/space-camp or production/space-camp.
No Tesla/SpaceX/Elon/ISS/NASA trademarks in DIDs or slugs.

GPU admit of these meshes and the M-key EMF overlay is host work
(Gemini / celestial_bodies.rs). This producer only streams the files.
"""
from __future__ import annotations

import hashlib
import json
import math
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HELPER = ROOT / "adapters/qualiadb/q42_web.exe"
FIRST_PAINT = ROOT / "data/ewm/first-paint.json"
N3_PATH = ROOT / "data/ewm/space-camp/orbital-catalog.n3"
Q42_PATH = ROOT / "data/ewm/space-camp/orbital-catalog.q42"
OUT_DIR = ROOT / "production/space-camp"
POIESIS = (Path(__file__).resolve().parents[1] / 'poiesis')
SYNTH = (Path(__file__).resolve().parents[1] / 'synth/production')
EXPORT_TAG = "20261203-a"

BASE = "https://webizen.au/"
REL = BASE + "relation/"
CAT = BASE + "catalog/"
ASSET_NS = BASE + "scene/asset/"
SCENE_NS = BASE + "scene/"
PLACE_NS = SCENE_NS + "placement/"
PACK = CAT + "canberra-public-place"
FRAGMENT = CAT + "space-camp-orbital"
FRAGMENT_KIND = CAT + "EnhancementFragment"
ENTRY_KIND = CAT + "Entry"
ASSET_KIND = SCENE_NS + "asset"
PLACEMENT_KIND = SCENE_NS + "placement"
LENS_KIND = CAT + "InspectionLens"
FIELD_STUDIO = CAT + "place/field-studio"
WOODLAND = SCENE_NS + "lush-woodland"
NUMBER = re.compile(r"^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?$")
FORBIDDEN = (
    "Timeline.json",
    "INFERRED_WORK",
    "placeIds",
    "Tesla",
    "SpaceX",
    "Elon",
    "tesla",
    "spacex",
    "elon",
    "ISS",
    "NASA",
    "Starlink",
    "Hubble",
    "Falcon",
)
LOCKED_OUT = {
    "celestial-earth.10d",
    "celestial-earth-pbr.10d",
    "celestial-earth-atmosphere.10d",
    "celestial-earth-atmosphere-pbr.10d",
    "celestial-moon.10d",
    "celestial-moon-pbr.10d",
    "celestial-sun.10d",
    "celestial-sun-pbr.10d",
    "heliosphere-coupling.emf",
    "ocs-star-taxi.10d",
    "ocs-star-taxi-pbr.10d",
    "orbital-roadster-exhibit.10d",
    "orbital-roadster-exhibit-pbr.10d",
    "eva-pilot-seated.10d",
}

# Visual orrery: VISUAL_ORBIT_ZOOM 3600 * ~0.20. HUD keeps true altitude.
EARTH_R_VISUAL_M = 720.0
EARTH_R_KM = 6371.01
VOLUME_CAP = 16 * 1024 * 1024
ENTRY_BASE = 210

# Unique meshes. visual_scale is GPU instance scale next to the 720 m globe.
# Authored metres stay on the artefact. Habitat is the largest orbital object.
MESHES = [
    {
        "slug": "orbital-habitat",
        "did": "did:q42:design:orbital_habitat",
        "label": "Webizen High Harbor",
        "entry_id": 210,
        "visual_scale": 3.5,
        "length_m": 19.0,
        "width_m": 12.8,
        "height_m": 3.2,
        "has_emf": False,
        "lens_gated": False,
        "scale_from_node_radius": False,
    },
    {
        "slug": "orbital-comms-sat",
        "did": "did:q42:design:orbital_comms_sat",
        "label": "Webizen orbital comms satellite",
        "entry_id": 211,
        "visual_scale": 14.0,
        "length_m": 9.7,
        "width_m": 2.7,
        "height_m": 2.2,
        "has_emf": False,
        "lens_gated": False,
        "scale_from_node_radius": False,
    },
    {
        "slug": "orbital-eo-sat",
        "did": "did:q42:design:orbital_eo_sat",
        "label": "Webizen earth-observation satellite",
        "entry_id": 212,
        "visual_scale": 16.0,
        "length_m": 7.8,
        "width_m": 1.8,
        "height_m": 2.1,
        "has_emf": False,
        "lens_gated": False,
        "scale_from_node_radius": False,
    },
    {
        "slug": "orbital-cubesat",
        "did": "did:q42:design:orbital_cubesat",
        "label": "Webizen 3U cubesat",
        "entry_id": 213,
        "visual_scale": 90.0,
        "length_m": 0.30,
        "width_m": 0.44,
        "height_m": 0.28,
        "has_emf": False,
        "lens_gated": False,
        "scale_from_node_radius": False,
    },
    {
        "slug": "orbital-rocket-body",
        "did": "did:q42:design:orbital_rocket_body",
        "label": "Spent upper-stage rocket body",
        "entry_id": 214,
        "visual_scale": 12.0,
        "length_m": 8.3,
        "width_m": 3.4,
        "height_m": 3.4,
        "has_emf": False,
        "lens_gated": False,
        "scale_from_node_radius": False,
    },
    {
        "slug": "orbital-panel-debris",
        "did": "did:q42:design:orbital_panel_debris",
        "label": "Detached solar-array panel",
        "entry_id": 215,
        "visual_scale": 18.0,
        "length_m": 4.3,
        "width_m": 1.56,
        "height_m": 0.12,
        "has_emf": False,
        "lens_gated": False,
        "scale_from_node_radius": False,
    },
    {
        "slug": "orbital-shard-debris",
        "did": "did:q42:design:orbital_shard_debris",
        "label": "Irregular debris shard",
        "entry_id": 216,
        "visual_scale": 24.0,
        "length_m": 1.2,
        "width_m": 0.9,
        "height_m": 0.7,
        "has_emf": False,
        "lens_gated": False,
        "scale_from_node_radius": False,
    },
    {
        "slug": "celestial-sun-activity",
        "did": "did:q42:design:celestial_sun_activity",
        "label": "Celestial Sun activity overlay",
        "entry_id": 217,
        "visual_scale": EARTH_R_VISUAL_M * 1.6,
        "length_m": 2.0,
        "width_m": 2.0,
        "height_m": 2.0,
        "has_emf": True,
        "lens_gated": False,
        "scale_from_node_radius": True,
        "sibling_of": "celestial-sun",
    },
    {
        "slug": "earth-magnetosphere",
        "did": "did:q42:design:earth_magnetosphere",
        "label": "Earth magnetosphere lens",
        "entry_id": 218,
        "visual_scale": EARTH_R_VISUAL_M,
        "length_m": 30.0,
        "width_m": 24.0,
        "height_m": 24.0,
        "has_emf": True,
        "lens_gated": True,
        "lens_key": "M",
        "scale_from_node_radius": True,
    },
]


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def lit_int(value) -> str:
    return str(int(value))


def lit_float(value) -> str:
    n = float(value)
    if n != n or n in (float("inf"), float("-inf")):
        raise SystemExit("Non-finite orbital-catalog number")
    return json.dumps(n, ensure_ascii=False)


def lit_bool(value) -> str:
    return "true" if value else "false"


def n3_term(term: str) -> str:
    prefixes = (
        (CAT + "entry/", "entry:"),
        (CAT + "place/", "place:"),
        (CAT + "tile/", "tile:"),
        (PLACE_NS, "placement:"),
        (ASSET_NS, "asset:"),
        (SCENE_NS, "scene:"),
        (CAT, "cat:"),
        (REL, "rel:"),
        (BASE, "webizen:"),
    )
    if term.startswith("http://") or term.startswith("https://"):
        for iri, prefix in prefixes:
            if term.startswith(iri):
                rest = term[len(iri) :]
                if rest and all(ch.isalnum() or ch in "-_/" for ch in rest):
                    return prefix + rest
        return "<" + term + ">"
    if term in ("true", "false", "null") or NUMBER.match(term):
        return term
    return json.dumps(term, ensure_ascii=False)


def n3_dump(triples: list[list[str]]) -> str:
    lines = [
        "@prefix rel: <https://webizen.au/relation/> .",
        "@prefix cat: <https://webizen.au/catalog/> .",
        "@prefix entry: <https://webizen.au/catalog/entry/> .",
        "@prefix place: <https://webizen.au/catalog/place/> .",
        "@prefix tile: <https://webizen.au/catalog/tile/> .",
        "@prefix asset: <https://webizen.au/scene/asset/> .",
        "@prefix scene: <https://webizen.au/scene/> .",
        "@prefix placement: <https://webizen.au/scene/placement/> .",
        "@prefix webizen: <https://webizen.au/> .",
        "",
    ]
    for row in triples:
        lines.append(" ".join(n3_term(part) for part in row) + " .")
    return "\n".join(lines) + "\n"


def refuse_forbidden(text: str, label: str) -> None:
    for token in FORBIDDEN:
        if token in text:
            raise SystemExit(f"{label} contains forbidden token {token}")


def refuse_json_js(folder: Path) -> None:
    if not folder.is_dir():
        return
    for path in folder.rglob("*"):
        if not path.is_file():
            continue
        if path.suffix.lower() in {".json", ".js", ".mjs"}:
            raise SystemExit(f"Orbital catalog must not mint JSON/JS visitor files: {path}")


def load_first_paint() -> dict:
    catalog = json.loads(FIRST_PAINT.read_text(encoding="utf-8"))
    first_paint = list(catalog.get("first_paint") or [])
    if len(first_paint) != 24:
        raise SystemExit("Four-tuple first-paint must stay 24")
    for mesh in MESHES:
        if mesh["slug"] in first_paint or f"{mesh['slug']}-pbr" in first_paint:
            raise SystemExit(f"{mesh['slug']} must not join the woodland four-tuple")
    if catalog.get("streaming", {}).get("default") is True:
        raise SystemExit("Producer refused streaming.default true")
    if catalog.get("inner_ranges") is True:
        raise SystemExit("Producer refused inner_ranges true")
    return catalog


def export_dir(slug: str) -> Path:
    return SYNTH / f"{slug}-{EXPORT_TAG}"


def hash_copy(src: Path, dest: Path) -> dict:
    if not src.is_file():
        raise SystemExit(f"Missing sealed export {src}")
    if dest.name in LOCKED_OUT:
        raise SystemExit(f"Refusing to overwrite locked space-camp file {dest.name}")
    dest.parent.mkdir(parents=True, exist_ok=True)
    raw = src.read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if dest.is_file() and sha256(dest) == digest and dest.read_bytes() == raw:
        return {
            "path": str(dest),
            "sha256": digest,
            "bytes": len(raw),
            "copied": False,
        }
    dest.write_bytes(raw)
    if sha256(dest) != digest:
        raise SystemExit(f"Copy hash mismatch for {dest}")
    return {
        "path": str(dest),
        "sha256": digest,
        "bytes": len(raw),
        "copied": True,
    }


def install_mesh(mesh: dict) -> dict:
    slug = mesh["slug"]
    src_dir = export_dir(slug)
    dist = POIESIS / slug / "dist"
    previews = POIESIS / slug / "previews"
    dist.mkdir(parents=True, exist_ok=True)
    previews.mkdir(parents=True, exist_ok=True)

    files = {}
    ten = f"{slug}.10d"
    pbr = f"{slug}-pbr.10d"
    files["mesh"] = hash_copy(src_dir / ten, dist / ten)
    hash_copy(src_dir / ten, OUT_DIR / ten)
    files["pbr"] = hash_copy(src_dir / pbr, dist / pbr)
    hash_copy(src_dir / pbr, OUT_DIR / pbr)
    if mesh["has_emf"]:
        emf = f"{slug}.emf"
        files["emf"] = hash_copy(src_dir / emf, dist / emf)
        hash_copy(src_dir / emf, OUT_DIR / emf)

    for name in (
        "turnaround.png",
        "blueprint.svg",
        "spectral-slice.png",
        "surface-albedo.png",
        "surface-normal.png",
        "surface-orm.png",
    ):
        src = src_dir / name
        if src.is_file():
            hash_copy(src, previews / name)

    review = SYNTH / f"{slug}-{EXPORT_TAG}-review-0"
    if review.is_dir():
        for png in review.glob("*.png"):
            hash_copy(png, previews / png.name)
        receipt = review / "review-receipt.json"
        if receipt.is_file():
            hash_copy(receipt, previews / "review-receipt.json")
    return files


def visual_radius_m(altitude_km: float) -> float:
    return EARTH_R_VISUAL_M * (1.0 + float(altitude_km) / EARTH_R_KM)


def eci_visual(altitude_km: float, inclination_deg: float, raan_deg: float, anomaly_deg: float) -> tuple[float, float, float]:
    """Y-up visual orrery. Equatorial plane is XZ. Earth at origin."""
    r = visual_radius_m(altitude_km)
    i = math.radians(inclination_deg)
    raan = math.radians(raan_deg)
    nu = math.radians(anomaly_deg)
    x = r * (math.cos(raan) * math.cos(nu) - math.sin(raan) * math.sin(nu) * math.cos(i))
    z = r * (math.sin(raan) * math.cos(nu) + math.cos(raan) * math.sin(nu) * math.cos(i))
    y = r * (math.sin(nu) * math.sin(i))
    return (x, y, z)


def yaw_quaternion(yaw_rad: float) -> tuple[float, float, float, float]:
    half = yaw_rad / 2.0
    return (0.0, math.sin(half), 0.0, math.cos(half))


def named_and_junk_placements() -> list[dict]:
    rows: list[dict] = [
        {
            "id": "high-harbor",
            "slug": "orbital-habitat",
            "band": "LEO",
            "altitude_km": 420.0,
            "inclination_deg": 51.6,
            "raan_deg": 42.0,
            "anomaly_deg": 18.0,
        },
        {
            "id": "comms-geo-0",
            "slug": "orbital-comms-sat",
            "band": "GEO",
            "altitude_km": 35786.0,
            "inclination_deg": 0.0,
            "raan_deg": 0.0,
            "anomaly_deg": 148.0,
        },
        {
            "id": "comms-geo-1",
            "slug": "orbital-comms-sat",
            "band": "GEO",
            "altitude_km": 35786.0,
            "inclination_deg": 0.1,
            "raan_deg": 120.0,
            "anomaly_deg": 40.0,
        },
        {
            "id": "comms-geo-2",
            "slug": "orbital-comms-sat",
            "band": "GEO",
            "altitude_km": 35786.0,
            "inclination_deg": 0.2,
            "raan_deg": 240.0,
            "anomaly_deg": 275.0,
        },
        {
            "id": "eo-polar-0",
            "slug": "orbital-eo-sat",
            "band": "SSO",
            "altitude_km": 705.0,
            "inclination_deg": 98.2,
            "raan_deg": 10.0,
            "anomaly_deg": 55.0,
        },
        {
            "id": "eo-polar-1",
            "slug": "orbital-eo-sat",
            "band": "SSO",
            "altitude_km": 812.0,
            "inclination_deg": 98.7,
            "raan_deg": 190.0,
            "anomaly_deg": 210.0,
        },
        {
            "id": "cubesat-leo-0",
            "slug": "orbital-cubesat",
            "band": "LEO",
            "altitude_km": 510.0,
            "inclination_deg": 51.6,
            "raan_deg": 88.0,
            "anomaly_deg": 132.0,
        },
        {
            "id": "cubesat-leo-1",
            "slug": "orbital-cubesat",
            "band": "LEO",
            "altitude_km": 560.0,
            "inclination_deg": 97.4,
            "raan_deg": 301.0,
            "anomaly_deg": 6.0,
        },
    ]

    junk_meshes = ("orbital-rocket-body", "orbital-panel-debris", "orbital-shard-debris")
    for i in range(24):
        rows.append(
            {
                "id": f"junk-leo-{i:02d}",
                "slug": junk_meshes[i % 3],
                "band": "LEO",
                "altitude_km": 380.0 + (i * 37) % 820,
                "inclination_deg": 28.0 + (i * 7) % 70,
                "raan_deg": (i * 15.0) % 360.0,
                "anomaly_deg": (i * 37.0) % 360.0,
            }
        )
    for i in range(8):
        rows.append(
            {
                "id": f"junk-geo-{i:02d}",
                "slug": junk_meshes[i % 3],
                "band": "GEO",
                "altitude_km": 35786.0 + i * 42.0,
                "inclination_deg": (i % 5) * 1.6,
                "raan_deg": (i * 45.0) % 360.0,
                "anomaly_deg": (i * 51.0) % 360.0,
            }
        )
    for i in range(8):
        rows.append(
            {
                "id": f"junk-polar-{i:02d}",
                "slug": junk_meshes[(i + 1) % 3],
                "band": "POLAR",
                "altitude_km": 650.0 + i * 40.0,
                "inclination_deg": 90.0 + (i % 3) * 3.0,
                "raan_deg": (i * 22.5) % 360.0,
                "anomaly_deg": (i * 44.0) % 360.0,
            }
        )
    return rows


def sun_and_magnetosphere_placements() -> list[dict]:
    er = EARTH_R_VISUAL_M
    return [
        {
            "id": "sun-activity",
            "slug": "celestial-sun-activity",
            "band": "HELIOPHYSICS",
            "altitude_km": 0.0,
            "inclination_deg": 0.0,
            "raan_deg": 0.0,
            "anomaly_deg": 0.0,
            "translation": (-er * 4.6, er * 1.1, -er * 1.8),
            "visual_scale": er * 1.6,
            "regime": "HeliocentricIcrf",
        },
        {
            "id": "magnetosphere-shell",
            "slug": "earth-magnetosphere",
            "band": "MAGNETOSPHERE",
            "altitude_km": 0.0,
            "inclination_deg": 11.0,
            "raan_deg": 0.0,
            "anomaly_deg": 0.0,
            "translation": (0.0, 0.0, 0.0),
            "visual_scale": er,
            "regime": "PlanetaryWgs84",
            "lens_gated": True,
            "lens_key": "M",
        },
    ]


def compile_volume(triples: list[list[str]], n3: str) -> dict:
    if not HELPER.is_file():
        raise SystemExit(f"Missing Q42 helper {HELPER}")
    Q42_PATH.parent.mkdir(parents=True, exist_ok=True)
    N3_PATH.write_text(n3, encoding="utf-8")
    with tempfile.TemporaryDirectory(prefix="orbital-q42-") as tmp:
        tmp_dir = Path(tmp)
        triple_path = tmp_dir / "orbital-catalog-triples.json"
        named = tmp_dir / "orbital-catalog.q42"
        triple_path.write_text(
            json.dumps(triples, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        run = subprocess.run(
            [str(HELPER), "build", str(triple_path), str(named)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=120,
        )
        if run.returncode:
            raise SystemExit(run.stderr.strip() or run.stdout.strip() or "q42_web build failed")
        raw = named.read_bytes()
        if raw[:3] != b"Q42":
            raise SystemExit("orbital-catalog.q42 is not a Q42 volume")
        if len(raw) > VOLUME_CAP:
            raise SystemExit("orbital-catalog.q42 exceeds 16 MiB whole-volume cap")
        Q42_PATH.write_bytes(raw)
        inspect = subprocess.run(
            [str(HELPER), "inspect", str(Q42_PATH)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=120,
        )
        if inspect.returncode:
            raise SystemExit(
                inspect.stderr.strip() or inspect.stdout.strip() or "q42_web inspect failed"
            )
        loaded = json.loads(inspect.stdout)
        if loaded.get("version") != 4:
            raise SystemExit("orbital-catalog.q42 is not Q42VOL v4")
        if loaded.get("total_quins") != len(triples):
            raise SystemExit("orbital-catalog quin count differs from authored triples")
        return loaded


def build_triples(installed: dict[str, dict]) -> list[list[str]]:
    triples: list[list[str]] = []
    by_slug = {m["slug"]: m for m in MESHES}

    def fact(s: str, p: str, o: str) -> None:
        triples.append([s, REL + p, o])

    fact(FRAGMENT, "kind", FRAGMENT_KIND)
    fact(FRAGMENT, "schema", "webizen.space-camp-orbital/v1")
    fact(FRAGMENT, "id", "orbital-catalog")
    fact(FRAGMENT, "innerRanges", lit_bool(False))
    fact(FRAGMENT, "streamingDefault", lit_bool(False))
    fact(FRAGMENT, "rangeMode", "whole-entry")
    fact(FRAGMENT, "notFirstPaint", lit_bool(True))
    fact(FRAGMENT, "visualEarthRadiusM", lit_float(EARTH_R_VISUAL_M))
    fact(FRAGMENT, "visualOrbitZoomM", lit_float(3600.0))
    fact(FRAGMENT, "hostOverlay", "pending")
    fact(FRAGMENT, "doNotRebuildWasm", lit_bool(True))
    fact(FRAGMENT, "upstreamHeliosphereEmf", "/production/space-camp/heliosphere-coupling.emf")
    fact(FRAGMENT, "junkUniqueMeshes", lit_int(3))
    fact(FRAGMENT, "trackedObjectsNote", "thirty-thousand-plus-leo-catalog-objects-instanced-from-three-meshes")

    lens = CAT + "magnetosphere-lens"
    fact(FRAGMENT, "hasLens", lens)
    fact(lens, "kind", LENS_KIND)
    fact(lens, "id", "magnetosphere")
    fact(lens, "lensKey", "M")
    fact(lens, "precedentLens", "rhizosphere-xray")
    fact(lens, "precedentKey", "R")
    fact(lens, "fieldAsset", ASSET_NS + "earth-magnetosphere-emf")
    fact(lens, "shellAsset", ASSET_NS + "earth-magnetosphere")
    fact(lens, "hostOverlay", "pending")
    fact(lens, "regime", "PlanetaryWgs84")
    fact(lens, "label", "Earth magnetosphere EMF lens")

    placement_index = 0
    asset_index = 0

    for mesh in MESHES:
        slug = mesh["slug"]
        files = installed[slug]
        asset = ASSET_NS + slug
        entry = CAT + "entry/" + slug
        tile = CAT + f"tile/{mesh['entry_id']}/-1/0"
        url = f"/production/space-camp/{slug}.10d"
        pbr_id = slug + "-pbr"
        pbr_asset = ASSET_NS + pbr_id
        pbr_url = f"/production/space-camp/{pbr_id}.10d"

        fact(FRAGMENT, "hasAsset", asset)
        fact(FRAGMENT, "hasEnhancementAsset", asset)
        fact(PACK, "hasEntry", entry)
        fact(FIELD_STUDIO, "hasEnhancementAsset", asset)
        fact(WOODLAND, "hasAsset", asset)

        fact(entry, "kind", ENTRY_KIND)
        fact(entry, "entryId", lit_int(mesh["entry_id"]))
        fact(entry, "id", slug)
        fact(entry, "sceneAsset", asset)
        fact(entry, "placeId", "field-studio")
        fact(entry, "forPlace", FIELD_STUDIO)
        fact(entry, "epistemicClass", "authored-artwork")
        fact(entry, "family", "TenD")
        fact(entry, "familyFrom", "inner-magic")
        fact(entry, "role", "Enhancement")
        fact(entry, "obligation", "Optional")
        fact(entry, "did", mesh["did"])
        fact(entry, "sha256", files["mesh"]["sha256"])
        fact(entry, "bytes", lit_int(files["mesh"]["bytes"]))
        fact(entry, "url", url)
        fact(entry, "shard", "enhancement")
        fact(entry, "notVehicleDescriptor", lit_bool(True))
        fact(entry, "hasTile", tile)
        fact(entry, "label", mesh["label"])
        fact(tile, "tileX", lit_int(-1))
        fact(tile, "tileZ", lit_int(0))

        fact(asset, "kind", ASSET_KIND)
        fact(asset, "index", lit_int(asset_index))
        fact(asset, "id", slug)
        fact(asset, "url", url)
        fact(asset, "sha256", files["mesh"]["sha256"])
        fact(asset, "bytes", lit_int(files["mesh"]["bytes"]))
        fact(asset, "role", "Enhancement")
        fact(asset, "did", mesh["did"])
        fact(asset, "label", mesh["label"])
        fact(asset, "visualScale", lit_float(mesh["visual_scale"]))
        fact(asset, "scaleFromNodeRadius", lit_bool(mesh["scale_from_node_radius"]))
        fact(asset, "lengthM", lit_float(mesh["length_m"]))
        fact(asset, "widthM", lit_float(mesh["width_m"]))
        fact(asset, "heightM", lit_float(mesh["height_m"]))
        fact(asset, "colourR", lit_float(1.0))
        fact(asset, "colourG", lit_float(1.0))
        fact(asset, "colourB", lit_float(1.0))
        alpha = 0.28 if mesh["lens_gated"] else 1.0
        fact(asset, "colourA", lit_float(alpha))
        if mesh["lens_gated"]:
            fact(asset, "lensGated", lit_bool(True))
            fact(asset, "lensKey", mesh.get("lens_key", "M"))
        if mesh.get("sibling_of"):
            fact(asset, "siblingOf", ASSET_NS + mesh["sibling_of"])
            fact(asset, "doNotOverwrite", mesh["sibling_of"] + ".10d")

        asset_index += 1
        fact(FRAGMENT, "hasAsset", pbr_asset)
        fact(pbr_asset, "kind", ASSET_KIND)
        fact(pbr_asset, "index", lit_int(asset_index))
        fact(pbr_asset, "id", pbr_id)
        fact(pbr_asset, "url", pbr_url)
        fact(pbr_asset, "sha256", files["pbr"]["sha256"])
        fact(pbr_asset, "bytes", lit_int(files["pbr"]["bytes"]))
        fact(pbr_asset, "role", "Enhancement")
        fact(pbr_asset, "did", mesh["did"])
        asset_index += 1

        if mesh["has_emf"]:
            emf_id = slug + "-emf"
            emf_asset = ASSET_NS + emf_id
            emf_url = f"/production/space-camp/{slug}.emf"
            fact(FRAGMENT, "hasAsset", emf_asset)
            fact(emf_asset, "kind", ASSET_KIND)
            fact(emf_asset, "index", lit_int(asset_index))
            fact(emf_asset, "id", emf_id)
            fact(emf_asset, "url", emf_url)
            fact(emf_asset, "sha256", files["emf"]["sha256"])
            fact(emf_asset, "bytes", lit_int(files["emf"]["bytes"]))
            fact(emf_asset, "role", "Enhancement")
            fact(emf_asset, "did", mesh["did"])
            fact(emf_asset, "family", "Q42EMF64")
            fact(emf_asset, "formatProfile", "Q42EMF64-v4")
            if mesh["lens_gated"]:
                fact(emf_asset, "lensGated", lit_bool(True))
                fact(emf_asset, "lensKey", mesh.get("lens_key", "M"))
            asset_index += 1

    all_places = named_and_junk_placements() + sun_and_magnetosphere_placements()
    for place in all_places:
        mesh = by_slug[place["slug"]]
        asset = ASSET_NS + place["slug"]
        placement = PLACE_NS + place["id"]
        if "translation" in place:
            tx, ty, tz = place["translation"]
            scale = float(place["visual_scale"])
        else:
            tx, ty, tz = eci_visual(
                place["altitude_km"],
                place["inclination_deg"],
                place["raan_deg"],
                place["anomaly_deg"],
            )
            scale = float(mesh["visual_scale"])
        qx, qy, qz, qw = yaw_quaternion(math.radians(place["raan_deg"]))
        fact(asset, "hasPlacement", placement)
        fact(placement, "kind", PLACEMENT_KIND)
        fact(placement, "index", lit_int(placement_index))
        fact(placement, "id", place["id"])
        fact(placement, "asset", asset)
        fact(placement, "did", mesh["did"])
        fact(placement, "band", place["band"])
        fact(placement, "altitudeKm", lit_float(place["altitude_km"]))
        fact(placement, "inclinationDeg", lit_float(place["inclination_deg"]))
        fact(placement, "raanDeg", lit_float(place["raan_deg"]))
        fact(placement, "trueAnomalyDeg", lit_float(place["anomaly_deg"]))
        fact(placement, "translationX", lit_float(tx))
        fact(placement, "translationY", lit_float(ty))
        fact(placement, "translationZ", lit_float(tz))
        fact(placement, "rotationX", lit_float(qx))
        fact(placement, "rotationY", lit_float(qy))
        fact(placement, "rotationZ", lit_float(qz))
        fact(placement, "rotationW", lit_float(qw))
        fact(placement, "scaleX", lit_float(scale))
        fact(placement, "scaleY", lit_float(scale))
        fact(placement, "scaleZ", lit_float(scale))
        fact(placement, "visualScale", lit_float(scale))
        fact(placement, "regime", place.get("regime", "PlanetaryWgs84"))
        if place.get("lens_gated"):
            fact(placement, "lensGated", lit_bool(True))
            fact(placement, "lensKey", place.get("lens_key", "M"))
        hx = mesh["length_m"] * scale / 2.0
        hy = mesh["height_m"] * scale / 2.0
        hz = mesh["width_m"] * scale / 2.0
        fact(placement, "aabbMinX", lit_float(tx - hx))
        fact(placement, "aabbMinY", lit_float(ty - hy))
        fact(placement, "aabbMinZ", lit_float(tz - hz))
        fact(placement, "aabbMaxX", lit_float(tx + hx))
        fact(placement, "aabbMaxY", lit_float(ty + hy))
        fact(placement, "aabbMaxZ", lit_float(tz + hz))
        placement_index += 1

    fact(FRAGMENT, "placementCount", lit_int(placement_index))
    triples = sorted({tuple(row) for row in triples})
    return [list(row) for row in triples]


def main() -> int:
    catalog = load_first_paint()
    first_paint_digest = sha256(FIRST_PAINT)
    OUT_DIR.mkdir(parents=True, exist_ok=True)

    installed: dict[str, dict] = {}
    for mesh in MESHES:
        installed[mesh["slug"]] = install_mesh(mesh)

    for locked in LOCKED_OUT:
        path = OUT_DIR / locked
        if not path.is_file():
            raise SystemExit(f"Locked space-camp file missing after install: {locked}")

    triples = build_triples(installed)
    n3 = n3_dump(triples)
    refuse_forbidden(n3, "orbital-catalog.n3")
    refuse_forbidden(json.dumps(triples), "orbital-catalog triples")
    loaded = compile_volume(triples, n3)
    refuse_forbidden(Q42_PATH.read_bytes().decode("latin-1", errors="ignore"), "orbital-catalog.q42")
    refuse_json_js(N3_PATH.parent)
    refuse_json_js(OUT_DIR)

    if sha256(FIRST_PAINT) != first_paint_digest:
        raise SystemExit("Orbital catalog must not rewrite data/ewm/first-paint.json")
    if len(catalog["first_paint"]) != 24:
        raise SystemExit("Four-tuple first-paint must stay 24")

    kinds = {row[2] for row in loaded["rows"] if str(row[1]).endswith("/kind")}
    if FRAGMENT_KIND not in kinds:
        raise SystemExit("orbital-catalog missing EnhancementFragment")
    if ENTRY_KIND not in kinds:
        raise SystemExit("orbital-catalog missing catalog Entry")
    if LENS_KIND not in kinds:
        raise SystemExit("orbital-catalog missing InspectionLens")
    if CAT + "Catalog" in kinds:
        raise SystemExit("orbital-catalog must not mint a second Catalog kind")
    if SCENE_NS + "world" in kinds:
        raise SystemExit("orbital-catalog must not mint a second scene/world kind")
    paints = [row for row in loaded["rows"] if str(row[1]).endswith("/firstPaint")]
    if paints:
        raise SystemExit("orbital-catalog must not add firstPaint membership")
    streaming = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/streamingDefault")]
    if streaming != ["false"]:
        raise SystemExit("orbital-catalog streamingDefault must stay false")
    keys = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/lensKey")]
    if not any(str(k).strip('"') == "M" or k == "M" for k in keys):
        raise SystemExit("orbital-catalog missing magnetosphere lens key M")

    receipt = {
        "n3": str(N3_PATH.relative_to(ROOT)).replace("\\", "/"),
        "q42": str(Q42_PATH.relative_to(ROOT)).replace("\\", "/"),
        "q42_sha256": sha256(Q42_PATH),
        "q42_bytes": Q42_PATH.stat().st_size,
        "quins": loaded["total_quins"],
        "placement_count": len(named_and_junk_placements()) + len(sun_and_magnetosphere_placements()),
        "unique_meshes": len(MESHES),
        "meshes": {
            slug: {
                "did": next(m["did"] for m in MESHES if m["slug"] == slug),
                "sha256": files["mesh"]["sha256"],
                "bytes": files["mesh"]["bytes"],
                "pbr_sha256": files["pbr"]["sha256"],
                "pbr_bytes": files["pbr"]["bytes"],
                "emf_sha256": files.get("emf", {}).get("sha256"),
                "emf_bytes": files.get("emf", {}).get("bytes"),
            }
            for slug, files in installed.items()
        },
        "lens": {"id": "magnetosphere", "key": "M", "precedent": "R"},
        "first_paint": len(catalog["first_paint"]),
        "streaming_default": False,
        "inner_ranges": False,
        "encoding": "q42vol-v4-cbor-ld",
        "range_mode": "whole-entry",
        "locked_untouched": sorted(LOCKED_OUT),
        "host_overlay": "pending",
    }
    print(json.dumps(receipt, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
