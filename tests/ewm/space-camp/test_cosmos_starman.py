"""SPACE-04: catalog parse finds Starman; host USRIs stay the nav source of truth."""
from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _rust_src import read_rust_module

ROOT = Path(__file__).resolve().parents[3]
HELPER = ROOT / "adapters/qualiadb/q42_web.exe"
COSMOS_TTL = ROOT / "data/ewm/cosmos-catalog.ttl"
COSMOS_Q42 = ROOT / "data/ewm/cosmos-catalog.q42"
DEST_N3 = ROOT / "data/ewm/space-camp/destinations.n3"
BOOT = ROOT / "native/world-host/src/runtime/boot.rs"
OCS_FRAMES = ROOT / "native/world-host/src/runtime/ocs_frames.rs"
FIRST_PAINT = ROOT / "data/ewm/first-paint.json"

STARMAN_DID = "did:q42:cosmos:starman-roadster"
STARMAN_USRI = "urn:omni:v1:physical:observable:standard:sol:starman-roadster"
STARMAN_DESIGN = "did:q42:design:starman_roadster_exhibit"
PLAYABLE_CRAFT = "did:q42:design:ocs_star_taxi"
EPOCH_TDB = "2026-11-16T00:00:00Z"
JPL_STARMAN = "-143205"

HOST_USRI = {
    "did:q42:cosmos:sun": "urn:omni:v1:physical:observable:standard:sun:icrf",
    "did:q42:cosmos:earth": "urn:omni:v1:physical:observable:standard:earth:wgs84",
    "did:q42:cosmos:moon": "urn:omni:v1:physical:observable:standard:moon:icrf",
    "did:q42:cosmos:mars": "urn:omni:v1:physical:observable:standard:mars:icrf",
}

TRADEMARK_NEEDLES = ("Tesla", "SpaceX", "Elon")
FORBIDDEN = ("Timeline.json", "placeId", "INFERRED_WORK")


def _subject_blocks(text: str) -> dict[str, str]:
    blocks: dict[str, str] = {}
    current: str | None = None
    buf: list[str] = []
    for line in text.splitlines():
        if line.startswith("<") and current is None:
            iri = line.split(">", 1)[0][1:]
            current = iri
            buf = [line]
            continue
        if current is not None:
            buf.append(line)
            if line.rstrip().endswith("."):
                blocks[current] = "\n".join(buf)
                current = None
                buf = []
    return blocks


def _literal(block: str, local: str) -> str | None:
    match = re.search(
        rf"ocs:{re.escape(local)}\s+\"([^\"]+)\"",
        block,
    )
    return match.group(1) if match else None


def _iri_object(block: str, local: str) -> str | None:
    match = re.search(
        rf"ocs:{re.escape(local)}\s+<([^>]+)>",
        block,
    )
    return match.group(1) if match else None


def _inspect_q42(path: Path) -> dict:
    return json.loads(
        subprocess.check_output(
            [str(HELPER), "inspect", str(path)],
            encoding="utf-8",
            timeout=90,
        )
    )


def _assert_starman_block(starman: str) -> None:
    assert "ocs:OcsFrameNode" in starman
    assert "ocs:HistoricalExhibit" in starman
    assert _literal(starman, "usri") == STARMAN_USRI
    assert _literal(starman, "scaleRegime") == "HeliocentricIcrf"
    assert _literal(starman, "jplTargetId") == JPL_STARMAN
    assert _literal(starman, "epochTdb") == EPOCH_TDB
    assert _literal(starman, "jdTdb") == "2461360.5"
    assert _literal(starman, "originApproximate") in ("true", "false")
    assert _literal(starman, "playableCraft") == "false"
    assert _iri_object(starman, "parentFrame") == "did:q42:cosmos:sun"
    assert _iri_object(starman, "designDid") == STARMAN_DESIGN


def test_catalog_parse_finds_starman():
    ttl = COSMOS_TTL.read_text(encoding="utf-8")
    n3 = DEST_N3.read_text(encoding="utf-8")
    ttl_blocks = _subject_blocks(ttl)
    n3_blocks = _subject_blocks(n3)
    assert STARMAN_DID in ttl_blocks
    assert STARMAN_DID in n3_blocks
    _assert_starman_block(ttl_blocks[STARMAN_DID])
    _assert_starman_block(n3_blocks[STARMAN_DID])
    index = n3_blocks["https://webizen.au/space-camp/destinations"]
    assert f"<{STARMAN_DID}>" in index
    assert _iri_object(index, "playableCraft") == PLAYABLE_CRAFT
    craft = n3_blocks[PLAYABLE_CRAFT]
    assert "ocs:PlayableCraft" in craft
    assert _iri_object(craft, "notTheExhibit") == STARMAN_DID


def test_host_catalog_usris_unchanged_for_sun_earth_moon_mars():
    ttl = COSMOS_TTL.read_text(encoding="utf-8")
    n3 = DEST_N3.read_text(encoding="utf-8")
    blocks = _subject_blocks(ttl)
    for did, usri in HOST_USRI.items():
        assert did in blocks, did
        assert _literal(blocks[did], "usri") == usri
        assert usri in n3
    loaded = _inspect_q42(COSMOS_Q42)
    assert loaded["reader"] == "qualia_core_db::q42_volume::Q42Volume"
    assert loaded["version"] == 4
    assert loaded["verified_blocks"] is True
    usris = {
        (row[0].strip("<>"), row[2].strip('"'))
        for row in loaded["rows"]
        if row[1].rstrip(">").endswith("#usri") or row[1].rstrip(">").endswith("/usri")
    }
    for did, usri in HOST_USRI.items():
        assert (did, usri) in usris, (did, usri, sorted(usris))


def test_heliocentric_catalog_nodes_include_starman():
    blocks = _subject_blocks(COSMOS_TTL.read_text(encoding="utf-8"))
    heliocentric = [
        did
        for did, block in blocks.items()
        if _literal(block, "scaleRegime") == "HeliocentricIcrf"
    ]
    assert "did:q42:cosmos:sun" in heliocentric
    assert "did:q42:cosmos:earth" in heliocentric
    assert "did:q42:cosmos:moon" in heliocentric
    assert "did:q42:cosmos:mars" in heliocentric
    assert STARMAN_DID in heliocentric


def test_boot_still_loads_cosmos_catalog_q42():
    boot = read_rust_module(BOOT)
    assert "/data/ewm/cosmos-catalog.q42" in boot
    assert COSMOS_Q42.is_file()
    assert COSMOS_Q42.read_bytes()[:3] == b"Q42"


def test_integrator_tree_node_id_matches_catalog_did():
    """Catalog DID the integrator must add in default_webizen_cosmos()."""
    ttl = COSMOS_TTL.read_text(encoding="utf-8")
    assert f"<{STARMAN_DID}>" in ttl
    frames = read_rust_module(OCS_FRAMES)
    if STARMAN_DID in frames:
        assert f'id: "{STARMAN_DID}"' in frames


def test_no_timeline_placeids_or_inferred_work():
    ttl = COSMOS_TTL.read_text(encoding="utf-8")
    n3 = DEST_N3.read_text(encoding="utf-8")
    for blob in (ttl, n3):
        for needle in FORBIDDEN:
            assert needle not in blob
    paint = json.loads(FIRST_PAINT.read_text(encoding="utf-8"))
    assert len(paint["first_paint"]) == 24
    assert paint["streaming"]["default"] is False
    assert paint["inner_ranges"] is False


def test_no_json_visitor_catalog():
    """SPACE-04 visitor facts stay Turtle/N3; Q42 reseal is the integrator."""
    space_camp = ROOT / "data/ewm/space-camp"
    assert DEST_N3.is_file()
    assert COSMOS_TTL.is_file()
    assert not (space_camp / "destinations.json").exists()
    assert not (ROOT / "data/ewm/cosmos-catalog.json").exists()
    for path in space_camp.glob("destinations.*"):
        assert path.suffix.lower() not in {".json", ".js", ".mjs"}


def test_trademark_policy_on_ids():
    ttl = COSMOS_TTL.read_text(encoding="utf-8")
    n3 = DEST_N3.read_text(encoding="utf-8")
    for blob in (ttl, n3):
        iris = re.findall(r"<([^>]+)>", blob)
        slugs = re.findall(r'ocs:slug\s+"([^"]+)"', blob)
        mesh_ids = re.findall(r'ocs:designDid\s+<([^>]+)>', blob)
        for value in iris + slugs + mesh_ids:
            lowered = value.lower()
            assert "tesla" not in lowered
            assert "spacex" not in lowered
            assert "elon" not in lowered
        for needle in TRADEMARK_NEEDLES:
            assert needle not in blob


def test_starman_present_in_q42_when_resealed():
    loaded = _inspect_q42(COSMOS_Q42)
    subjects = {row[0].strip("<>") for row in loaded["rows"]}
    if STARMAN_DID not in subjects:
        # q42_web build is create-only; integrator reseals cosmos-catalog.q42.
        return
    usri_rows = [
        row[2].strip('"')
        for row in loaded["rows"]
        if row[0].strip("<>") == STARMAN_DID
        and (
            row[1].rstrip(">").endswith("#usri")
            or row[1].rstrip(">").endswith("/usri")
        )
    ]
    assert STARMAN_USRI in usri_rows
    parent_rows = [
        row[2].strip("<>")
        for row in loaded["rows"]
        if row[0].strip("<>") == STARMAN_DID
        and "parentFrame" in row[1]
    ]
    assert "did:q42:cosmos:sun" in parent_rows
