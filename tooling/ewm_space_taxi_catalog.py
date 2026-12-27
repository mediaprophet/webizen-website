"""Park the OCS Star Taxi as a catalog Enhancement beside the Passat.

N3 is the producer RDF. Visitors never read N3. q42_web.exe seals
taxi-park.q42 (Q42VOL v4). attest.exe hash-compares before copy into
production/space-camp/. HTTP Range whole-entry static .10d.

Does not write first-paint.json, catalog.rs, field-study.vibe,
packages/current.json, destinations.n3, charted-path.n3, or space-paths.q42.
Four-tuple stays 24. streaming.default stays false. inner_ranges stays false.
Taxi is not a VehicleDescriptor. No JSON or JS under data/ewm/space-camp or
production/space-camp.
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
ATTEST = ROOT / "production/native-world/provenance/attest.exe"
FIRST_PAINT = ROOT / "data/ewm/first-paint.json"
SRC_10D = (Path(__file__).resolve().parents[1] / 'poiesis/ocs-star-taxi/dist/ocs-star-taxi.10d')
SRC_PBR = (Path(__file__).resolve().parents[1] / 'poiesis/ocs-star-taxi/dist/ocs-star-taxi-pbr.10d')
SRC_VIBE = (Path(__file__).resolve().parents[1] / 'poiesis/ocs-star-taxi/source/ocs-star-taxi.vibe')
N3_PATH = ROOT / "data/ewm/space-camp/taxi-park.n3"
Q42_PATH = ROOT / "data/ewm/space-camp/taxi-park.q42"
OUT_DIR = ROOT / "production/space-camp"
VEHICLES = ROOT / "data/ewm/vehicles"

BASE = "https://webizen.au/"
REL = BASE + "relation/"
CAT = BASE + "catalog/"
ASSET_NS = BASE + "scene/asset/"
SCENE_NS = BASE + "scene/"
PLACE_NS = SCENE_NS + "placement/"
PACK = CAT + "canberra-public-place"
FRAGMENT = CAT + "space-camp-taxi-park"
FRAGMENT_KIND = CAT + "EnhancementFragment"
ENTRY_KIND = CAT + "Entry"
ASSET_KIND = SCENE_NS + "asset"
PLACEMENT_KIND = SCENE_NS + "placement"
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
)

SCENE_ID = "ocs-star-taxi"
PLACEMENT_ID = "ocs-star-taxi"
DID = "did:q42:design:ocs_star_taxi"
ENTRY_ID = 200
URL = "/production/space-camp/ocs-star-taxi.10d"
PBR_URL = "/production/space-camp/ocs-star-taxi-pbr.10d"
PBR_ID = "ocs-star-taxi-pbr"

# vehicle.rs CAMPSITE_SPAWN; Passat faces +X east. Taxi CAD is +Z forward.
CAMPSITE_SPAWN_X = -22.0
CAMPSITE_SPAWN_Z = 28.0
CAMPSITE_SPAWN_YAW_RAD = -math.pi / 2.0
# ewm_camp_q42 GROUND_Y == catchment_height_at(-22, 28)
GROUND_Y = 4.4909216892549235
# Non-colliding pad offset: 4 m east, 3 m north of spawn (artefact ocs:spawnEnuM).
TAXI_X = -18.0
TAXI_Z = 31.0
TAXI_LENGTH_M = 4.20
TAXI_WIDTH_M = 1.92
TAXI_HEIGHT_M = 1.56
PASSAT_LENGTH_M = 4.77
PASSAT_WIDTH_M = 1.82
PASSAT_COLLISION_RADIUS_M = 1.15
JAYCO_LENGTH_M = 4.35
JAYCO_WIDTH_M = 2.08
JAYCO_HITCH_M = 2.35
VERTICES = 45694
TRIANGLES = 91128
VOLUME_CAP = 16 * 1024 * 1024
MEDIA_TYPE = "text/x-vibescript"


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def lit_int(value) -> str:
    return str(int(value))


def lit_float(value) -> str:
    n = float(value)
    if n != n or n in (float("inf"), float("-inf")):
        raise SystemExit("Non-finite taxi-park number")
    return json.dumps(n, ensure_ascii=False)


def lit_bool(value) -> str:
    return "true" if value else "false"


def catchment_height_at(x: float, z: float) -> float:
    """Pad of catchment_height_at: d <= 8 m is level with spawn ground."""
    d = math.hypot(x - CAMPSITE_SPAWN_X, z - CAMPSITE_SPAWN_Z)
    t = min(1.0, max(0.0, (d - 8.0) / 5.0))
    if t != 0.0:
        raise SystemExit(
            f"Taxi park ({x}, {z}) is off the campsite pad (d={d:.3f} m); "
            "keep the offset inside 8 m of CAMPSITE_SPAWN so Y is catchment_height_at"
        )
    return GROUND_Y


def yaw_quaternion(yaw_rad: float) -> tuple[float, float, float, float]:
    half = yaw_rad / 2.0
    return (0.0, math.sin(half), 0.0, math.cos(half))


def aabb_xz(cx: float, cz: float, length: float, width: float) -> tuple[float, float, float, float]:
    hx = length / 2.0
    hz = width / 2.0
    return (cx - hx, cz - hz, cx + hx, cz + hz)


def overlap(a: tuple[float, float, float, float], b: tuple[float, float, float, float]) -> bool:
    return not (a[2] <= b[0] or b[2] <= a[0] or a[3] <= b[1] or b[3] <= a[1])


def refuse_collision() -> None:
    taxi = aabb_xz(TAXI_X, TAXI_Z, TAXI_LENGTH_M, TAXI_WIDTH_M)
    passat = aabb_xz(CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_Z, PASSAT_LENGTH_M, PASSAT_WIDTH_M)
    jayco_x = CAMPSITE_SPAWN_X - (PASSAT_LENGTH_M / 2.0 + JAYCO_HITCH_M + JAYCO_LENGTH_M / 2.0)
    jayco = aabb_xz(jayco_x, CAMPSITE_SPAWN_Z, JAYCO_LENGTH_M, JAYCO_WIDTH_M)
    if overlap(taxi, passat):
        raise SystemExit("Taxi AABB collides with Passat")
    if overlap(taxi, jayco):
        raise SystemExit("Taxi AABB collides with Jayco")
    gap = math.hypot(TAXI_X - CAMPSITE_SPAWN_X, TAXI_Z - CAMPSITE_SPAWN_Z)
    taxi_r = math.hypot(TAXI_LENGTH_M / 2.0, TAXI_WIDTH_M / 2.0)
    if gap <= PASSAT_COLLISION_RADIUS_M + taxi_r:
        raise SystemExit("Taxi origin is inside Passat collision radius")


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
            raise SystemExit(f"SPACE-06 must not mint JSON/JS visitor files: {path}")


def load_first_paint() -> dict:
    catalog = json.loads(FIRST_PAINT.read_text(encoding="utf-8"))
    first_paint = list(catalog.get("first_paint") or [])
    if len(first_paint) != 24:
        raise SystemExit("Four-tuple first-paint must stay 24")
    if SCENE_ID in first_paint or PBR_ID in first_paint:
        raise SystemExit("Taxi must not join the woodland four-tuple")
    if catalog.get("streaming", {}).get("default") is True:
        raise SystemExit("Producer refused streaming.default true")
    if catalog.get("inner_ranges") is True:
        raise SystemExit("Producer refused inner_ranges true")
    return catalog


def attest_copy(src_10d: Path, dest: Path, source: Path) -> dict:
    if not src_10d.is_file():
        raise SystemExit(f"Missing SPACE-01 dist {src_10d}")
    if not source.is_file():
        raise SystemExit(f"Missing taxi source {source}")
    if not ATTEST.is_file():
        raise SystemExit(f"Missing attest helper {ATTEST}")
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="space06-attest-") as tmp:
        tmp_dir = Path(tmp)
        a = tmp_dir / "repeat-a.10d"
        b = tmp_dir / "repeat-b.10d"
        run_a = subprocess.run(
            [str(ATTEST), str(src_10d), str(source), str(a), MEDIA_TYPE],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=120,
        )
        already = "Already attested" in (run_a.stderr or "") or "Already attested" in (
            run_a.stdout or ""
        )
        if run_a.returncode != 0 and not already:
            raise SystemExit(run_a.stderr.strip() or run_a.stdout.strip() or "attest failed")
        if already:
            raw = src_10d.read_bytes()
            again = src_10d.read_bytes()
            if raw != again:
                raise SystemExit(f"Unstable read of already-attested {src_10d}")
            digest = hashlib.sha256(raw).hexdigest()
            if dest.is_file() and sha256(dest) == digest and dest.read_bytes() == raw:
                return {
                    "path": str(dest.relative_to(ROOT)).replace("\\", "/"),
                    "sha256": digest,
                    "bytes": len(raw),
                    "attested": True,
                    "already_attested_source": True,
                    "hash_compared": True,
                }
            dest.write_bytes(raw)
            if sha256(dest) != digest:
                raise SystemExit(f"Copy hash mismatch for {dest}")
            return {
                "path": str(dest.relative_to(ROOT)).replace("\\", "/"),
                "sha256": digest,
                "bytes": len(raw),
                "attested": True,
                "already_attested_source": True,
                "hash_compared": True,
            }
        run_b = subprocess.run(
            [str(ATTEST), str(src_10d), str(source), str(b), MEDIA_TYPE],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=120,
        )
        if run_b.returncode != 0:
            raise SystemExit(run_b.stderr.strip() or run_b.stdout.strip() or "attest repeat failed")
        raw_a = a.read_bytes()
        raw_b = b.read_bytes()
        if raw_a != raw_b:
            raise SystemExit(f"attest.exe was not deterministic for {src_10d.name}")
        digest = hashlib.sha256(raw_a).hexdigest()
        dest.write_bytes(raw_a)
        if sha256(dest) != digest:
            raise SystemExit(f"Copy hash mismatch for {dest}")
        return {
            "path": str(dest.relative_to(ROOT)).replace("\\", "/"),
            "sha256": digest,
            "bytes": len(raw_a),
            "attested": True,
            "already_attested_source": False,
            "hash_compared": True,
            "attest_stdout": (run_a.stdout or "").strip(),
        }


def compile_volume(triples: list[list[str]], n3: str) -> dict:
    if not HELPER.is_file():
        raise SystemExit(f"Missing Q42 helper {HELPER}")
    Q42_PATH.parent.mkdir(parents=True, exist_ok=True)
    N3_PATH.write_text(n3, encoding="utf-8")
    with tempfile.TemporaryDirectory(prefix="space06-q42-") as tmp:
        tmp_dir = Path(tmp)
        triple_path = tmp_dir / "taxi-park-triples.json"
        named = tmp_dir / "taxi-park.q42"
        triple_path.write_text(
            json.dumps(triples, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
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
            raise SystemExit("taxi-park.q42 is not a Q42 volume")
        if len(raw) > VOLUME_CAP:
            raise SystemExit("taxi-park.q42 exceeds 16 MiB whole-volume cap")
        Q42_PATH.write_bytes(raw)
        inspect = subprocess.run(
            [str(HELPER), "inspect", str(Q42_PATH)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=90,
        )
        if inspect.returncode:
            raise SystemExit(
                inspect.stderr.strip() or inspect.stdout.strip() or "q42_web inspect failed"
            )
        loaded = json.loads(inspect.stdout)
        if loaded.get("version") != 4:
            raise SystemExit("taxi-park.q42 is not Q42VOL v4")
        if loaded.get("total_quins") != len(triples):
            raise SystemExit("taxi-park quin count differs from authored triples")
        return loaded


def build_triples(mesh: dict, pbr: dict | None, taxi_y: float) -> list[list[str]]:
    triples: list[list[str]] = []
    qx, qy, qz, qw = yaw_quaternion(CAMPSITE_SPAWN_YAW_RAD)
    asset = ASSET_NS + SCENE_ID
    placement = PLACE_NS + PLACEMENT_ID
    entry = CAT + "entry/" + SCENE_ID
    tile = CAT + f"tile/{ENTRY_ID}/-1/0"

    def fact(s: str, p: str, o: str) -> None:
        triples.append([s, REL + p, o])

    fact(FRAGMENT, "kind", FRAGMENT_KIND)
    fact(FRAGMENT, "schema", "webizen.space-camp-taxi-park/v1")
    fact(FRAGMENT, "id", "taxi-park")
    fact(FRAGMENT, "innerRanges", lit_bool(False))
    fact(FRAGMENT, "streamingDefault", lit_bool(False))
    fact(FRAGMENT, "rangeMode", "whole-entry")
    fact(FRAGMENT, "notFirstPaint", lit_bool(True))
    fact(FRAGMENT, "hasAsset", asset)
    fact(FRAGMENT, "hasEnhancementAsset", asset)
    fact(FRAGMENT, "playableCraft", DID)
    fact(FRAGMENT, "placementId", PLACEMENT_ID)
    fact(FRAGMENT, "campsiteSpawnX", lit_float(CAMPSITE_SPAWN_X))
    fact(FRAGMENT, "campsiteSpawnZ", lit_float(CAMPSITE_SPAWN_Z))
    fact(FRAGMENT, "catchmentHeightM", lit_float(taxi_y))

    fact(PACK, "hasEntry", entry)
    fact(FIELD_STUDIO, "hasEnhancementAsset", asset)
    fact(WOODLAND, "hasAsset", asset)

    fact(entry, "kind", ENTRY_KIND)
    fact(entry, "entryId", lit_int(ENTRY_ID))
    fact(entry, "id", SCENE_ID)
    fact(entry, "sceneAsset", asset)
    fact(entry, "placeId", "field-studio")
    fact(entry, "forPlace", FIELD_STUDIO)
    fact(entry, "epistemicClass", "authored-artwork")
    fact(entry, "family", "TenD")
    fact(entry, "familyFrom", "inner-magic")
    fact(entry, "role", "Enhancement")
    fact(entry, "obligation", "Optional")
    fact(entry, "did", DID)
    fact(entry, "sha256", mesh["sha256"])
    fact(entry, "bytes", lit_int(mesh["bytes"]))
    fact(entry, "vertices", lit_int(VERTICES))
    fact(entry, "triangles", lit_int(TRIANGLES))
    fact(entry, "url", URL)
    fact(entry, "shard", "enhancement")
    fact(entry, "notVehicleDescriptor", lit_bool(True))
    fact(entry, "aabbMinX", lit_float(TAXI_X - TAXI_LENGTH_M / 2.0))
    fact(entry, "aabbMinY", lit_float(taxi_y))
    fact(entry, "aabbMinZ", lit_float(TAXI_Z - TAXI_WIDTH_M / 2.0))
    fact(entry, "aabbMaxX", lit_float(TAXI_X + TAXI_LENGTH_M / 2.0))
    fact(entry, "aabbMaxY", lit_float(taxi_y + TAXI_HEIGHT_M))
    fact(entry, "aabbMaxZ", lit_float(TAXI_Z + TAXI_WIDTH_M / 2.0))
    fact(entry, "hasTile", tile)
    fact(tile, "tileX", lit_int(-1))
    fact(tile, "tileZ", lit_int(0))

    fact(asset, "kind", ASSET_KIND)
    fact(asset, "index", lit_int(0))
    fact(asset, "id", SCENE_ID)
    fact(asset, "url", URL)
    fact(asset, "sha256", mesh["sha256"])
    fact(asset, "bytes", lit_int(mesh["bytes"]))
    fact(asset, "role", "Enhancement")
    fact(asset, "did", DID)
    fact(asset, "colourR", lit_float(1.0))
    fact(asset, "colourG", lit_float(1.0))
    fact(asset, "colourB", lit_float(1.0))
    fact(asset, "colourA", lit_float(1.0))
    fact(asset, "hasPlacement", placement)

    fact(placement, "kind", PLACEMENT_KIND)
    fact(placement, "index", lit_int(0))
    fact(placement, "id", PLACEMENT_ID)
    fact(placement, "translationX", lit_float(TAXI_X))
    fact(placement, "translationY", lit_float(taxi_y))
    fact(placement, "translationZ", lit_float(TAXI_Z))
    fact(placement, "rotationX", lit_float(qx))
    fact(placement, "rotationY", lit_float(qy))
    fact(placement, "rotationZ", lit_float(qz))
    fact(placement, "rotationW", lit_float(qw))
    fact(placement, "scaleX", lit_float(1.0))
    fact(placement, "scaleY", lit_float(1.0))
    fact(placement, "scaleZ", lit_float(1.0))

    if pbr:
        pbr_asset = ASSET_NS + PBR_ID
        fact(FRAGMENT, "hasAsset", pbr_asset)
        fact(pbr_asset, "kind", ASSET_KIND)
        fact(pbr_asset, "index", lit_int(1))
        fact(pbr_asset, "id", PBR_ID)
        fact(pbr_asset, "url", PBR_URL)
        fact(pbr_asset, "sha256", pbr["sha256"])
        fact(pbr_asset, "bytes", lit_int(pbr["bytes"]))
        fact(pbr_asset, "role", "Enhancement")
        fact(pbr_asset, "did", DID)

    triples = sorted({tuple(row) for row in triples})
    return [list(row) for row in triples]


def main() -> int:
    catalog = load_first_paint()
    refuse_collision()
    taxi_y = catchment_height_at(TAXI_X, TAXI_Z)
    first_paint_digest = sha256(FIRST_PAINT)

    mesh = attest_copy(SRC_10D, OUT_DIR / "ocs-star-taxi.10d", SRC_VIBE)
    pbr = None
    if SRC_PBR.is_file():
        pbr = attest_copy(SRC_PBR, OUT_DIR / "ocs-star-taxi-pbr.10d", SRC_VIBE)

    triples = build_triples(mesh, pbr, taxi_y)
    n3 = n3_dump(triples)
    refuse_forbidden(n3, "taxi-park.n3")
    refuse_forbidden(json.dumps(triples), "taxi-park triples")
    loaded = compile_volume(triples, n3)
    refuse_forbidden(Q42_PATH.read_bytes().decode("latin-1", errors="ignore"), "taxi-park.q42")
    refuse_json_js(N3_PATH.parent)
    refuse_json_js(OUT_DIR)

    if sha256(FIRST_PAINT) != first_paint_digest:
        raise SystemExit("SPACE-06 must not rewrite data/ewm/first-paint.json")
    if len(catalog["first_paint"]) != 24:
        raise SystemExit("Four-tuple first-paint must stay 24")

    kinds = {row[2] for row in loaded["rows"] if str(row[1]).endswith("/kind")}
    if FRAGMENT_KIND not in kinds:
        raise SystemExit("taxi-park missing EnhancementFragment")
    if ENTRY_KIND not in kinds:
        raise SystemExit("taxi-park missing catalog Entry")
    if CAT + "Catalog" in kinds:
        raise SystemExit("taxi-park must not mint a second Catalog kind")
    if SCENE_NS + "world" in kinds:
        raise SystemExit("taxi-park must not mint a second scene/world kind")
    paints = [row for row in loaded["rows"] if str(row[1]).endswith("/firstPaint")]
    if paints:
        raise SystemExit("taxi-park must not add firstPaint membership")
    streaming = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/streamingDefault")]
    if streaming != ["false"]:
        raise SystemExit("taxi-park streamingDefault must stay false")
    roles = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/role")]
    if not any("Enhancement" in str(r) for r in roles):
        raise SystemExit("taxi-park missing Enhancement role")
    dids = [row[2] for row in loaded["rows"] if str(row[1]).endswith("/did")]
    if not any(DID in str(d) for d in dids):
        raise SystemExit("taxi-park missing playable craft DID")

    print(
        json.dumps(
            {
                "n3": str(N3_PATH.relative_to(ROOT)).replace("\\", "/"),
                "q42": str(Q42_PATH.relative_to(ROOT)).replace("\\", "/"),
                "q42_sha256": sha256(Q42_PATH),
                "q42_bytes": Q42_PATH.stat().st_size,
                "quins": loaded["total_quins"],
                "placement_id": PLACEMENT_ID,
                "did": DID,
                "translation": [TAXI_X, taxi_y, TAXI_Z],
                "catchment_height_at": taxi_y,
                "campsite_spawn": [CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_Z],
                "mesh": mesh,
                "pbr": pbr,
                "first_paint": len(catalog["first_paint"]),
                "streaming_default": False,
                "inner_ranges": False,
                "encoding": "q42vol-v4-cbor-ld",
                "range_mode": "whole-entry",
            },
            indent=2,
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
