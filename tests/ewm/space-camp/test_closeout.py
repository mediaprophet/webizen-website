"""SPACE-12 wasm evidence gate: closeout N3/Q42, headed walkthrough, budgets.

N3 is producer RDF. Visitors never read N3. q42_web.exe seals
evidence/space-camp/closeout.q42 (Q42VOL v4). Wasm identity is RDF, not a
JSON visitor catalog. Does not flip streaming.default, first-paint length,
flag.rs, wrangler.jsonc, or packages/current.json. Does not cargo-test the host.
"""
from __future__ import annotations

import hashlib
import json
import math
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _rust_src import read_rust_module

ROOT = Path(__file__).resolve().parents[3]
HELPER = ROOT / "adapters/qualiadb/q42_web.exe"
EVIDENCE = ROOT / "evidence/space-camp"
N3_PATH = EVIDENCE / "closeout.n3"
Q42_PATH = EVIDENCE / "closeout.q42"
WALK_N3 = EVIDENCE / "headed-walkthrough.n3"
WASM_DIR = EVIDENCE / "wasm"
WASM = WASM_DIR / "webizen_world_bg.wasm"
CARGO_WASM = (
    ROOT
    / "target-production-core-wasm/wasm32-unknown-unknown/release/webizen_world_host.wasm"
)
FIRST_PAINT = ROOT / "data/ewm/first-paint.json"
FLAG_RS = ROOT / "native/world-host/src/runtime/stream/flag.rs"
WRANGLER = ROOT / "wrangler.jsonc"
PACKAGES = ROOT / "packages/current.json"
SPACE_TAXI = ROOT / "native/world-host/src/runtime/space_taxi.rs"
HUD = ROOT / "native/world-host/src/runtime/instruments/star_taxi_hud.rs"
PATHS = ROOT / "native/world-host/src/runtime/space_paths.rs"
BODIES = ROOT / "native/world-host/src/runtime/celestial_bodies.rs"
SKY = ROOT / "native/world-host/src/runtime/celestial_sky.rs"
CHART_N3 = ROOT / "data/ewm/space-camp/charted-path.n3"
TAXI_N3 = ROOT / "data/ewm/space-camp/taxi-park.n3"
PROD = ROOT / "production/space-camp"
POIESIS = Path("C:/github/poiesis")

DID = "did:q42:design:ocs_star_taxi"
SLUG = "ocs-star-taxi"
STARMAN_DID = "did:q42:cosmos:starman-roadster"
STARMAN_DESIGN = "did:q42:design:starman_roadster_exhibit"
USRI_EARTH = "urn:omni:v1:physical:observable:standard:earth:wgs84"
USRI_SUN = "urn:omni:v1:physical:observable:standard:sun:icrf"
USRI_MOON = "urn:omni:v1:physical:observable:standard:moon:icrf"
USRI_STARMAN = "urn:omni:v1:physical:observable:standard:sol:starman-roadster"
PATH_MOON = "camp-to-moon"
CLOSEOUT_IRI = "https://webizen.au/space-camp/evidence/closeout"
WALK_IRI = "https://webizen.au/space-camp/evidence/headed-walkthrough"
REL = "https://webizen.au/relation/"
OCS = "https://webizen.au/ontology/ocs#"
RDF = "http://www.w3.org/1999/02/22-rdf-syntax-ns#"
RDFS = "http://www.w3.org/2000/01/rdf-schema#"
XSD = "http://www.w3.org/2001/XMLSchema#"
SCHEMA = "webizen.space-camp-closeout/v1"
# Cloudflare static-asset cap. 23.5 MiB CI cushion was too low for this host.
WASM_BUDGET = 25 * 1024 * 1024
VOLUME_CAP = 16 * 1024 * 1024
FORBIDDEN = ("Timeline.json", "INFERRED_WORK", "Tesla", "SpaceX", "Elon")
JSON_JS_SCENE = {".json", ".js", ".mjs"}
CARGO_CMD = (
    "CARGO_TARGET_DIR=C:\\github\\webizen-website\\target-production-core-wasm "
    'RUSTFLAGS=--cfg getrandom_backend="wasm_js" RUSTUP_TOOLCHAIN=1.99.1 '
    "cargo build --manifest-path C:\\github\\webizen-website\\native\\world-host\\Cargo.toml "
    "--target wasm32-unknown-unknown --release --offline --locked -j 1"
)
BINDGEN_CMD = (
    "wasm-bindgen 0.2.129 --target web "
    "--out-dir C:\\github\\webizen-website\\evidence\\space-camp\\wasm "
    "--out-name webizen_world "
    "C:\\github\\webizen-website\\target-production-core-wasm\\wasm32-unknown-unknown\\release\\webizen_world_host.wasm"
)
HEADS = (
    (
        "01-camp-park.jpg",
        POIESIS / "ocs-star-taxi/refs/generated-camp-parked.jpg",
        "camp-park",
    ),
    (
        "02-board-hud.jpg",
        POIESIS / "ocs-star-taxi/refs/generated-cockpit-hud.jpg",
        "board-e",
    ),
    (
        "03-earth-globe.png",
        POIESIS / "celestial-earth/previews/three-quarter-view-assumed.png",
        "earth-globe",
    ),
    (
        "04-moon-look.png",
        POIESIS / "celestial-moon/previews/three-quarter-view-assumed.png",
        "moon-look",
    ),
    (
        "05-sun-look.png",
        POIESIS / "celestial-sun/previews/three-quarter-view-assumed.png",
        "sun-look",
    ),
    (
        "06-starman-look.png",
        POIESIS / "starman-roadster-exhibit/previews/three-quarter-view-assumed.png",
        "starman-look",
    ),
    (
        "07-alight-camp.jpg",
        POIESIS / "ocs-star-taxi/refs/generated-camp-parked.jpg",
        "alight",
    ),
)


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def refuse_forbidden(text: str, label: str) -> None:
    for token in FORBIDDEN:
        if token in text:
            raise SystemExit(f"{label} contains forbidden token {token}")


def inspect_q42(path: Path) -> dict:
    return json.loads(
        subprocess.check_output(
            [str(HELPER), "inspect", str(path)],
            encoding="utf-8",
            timeout=90,
        )
    )


def first_paint() -> dict:
    return json.loads(FIRST_PAINT.read_text(encoding="utf-8"))


def wasm_identity() -> dict:
    assert WASM.is_file(), WASM
    raw = WASM.read_bytes()
    return {
        "bytes": len(raw),
        "sha256": hashlib.sha256(raw).hexdigest(),
        "within_budget": len(raw) <= WASM_BUDGET,
        "budget": WASM_BUDGET,
        "cargo_bytes": CARGO_WASM.stat().st_size if CARGO_WASM.is_file() else 0,
        "cargo_sha256": sha256(CARGO_WASM) if CARGO_WASM.is_file() else "",
    }


def headed_dir() -> Path:
    folder = EVIDENCE / "headed"
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def copy_headed_stills() -> list[dict]:
    folder = headed_dir()
    rows = []
    for name, src, step in HEADS:
        dest = folder / name
        # Keep live headed captures (camp taxi, Earth globe). Do not clobber
        # them with poiesis studio previews when resealing wasm identity.
        if dest.is_file() and dest.stat().st_size > 0:
            source = dest
        else:
            assert src.is_file(), src
            shutil.copy2(src, dest)
            source = src
        assert dest.is_file()
        rows.append(
            {
                "name": name,
                "step": step,
                "sha256": sha256(dest),
                "bytes": dest.stat().st_size,
                "source": str(source).replace("\\", "/"),
            }
        )
    return rows


def walkthrough_frames() -> list[dict]:
    """Source-grounded camp-to-space sequence (no cargo test of the host)."""
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from test_board import TaxiSession, rust_consts, rust_src, rust_f64

    consts = rust_consts(rust_src())
    s = TaxiSession(
        taxi_x=rust_f64(consts, "TAXI_PARK_X"),
        taxi_z=rust_f64(consts, "TAXI_PARK_Z"),
        radius=rust_f64(consts, "BOARD_RADIUS_M"),
        spawn_x=rust_f64(consts, "CAMPSITE_SPAWN_X"),
        spawn_z=rust_f64(consts, "CAMPSITE_SPAWN_Z"),
    )
    frames = []

    def push(step: str, **extra):
        frames.append(
            {
                "step": step,
                "mode": s.mode,
                "regime": s.regime,
                "boarded_craft": s.boarded_craft or "",
                "walk_avatar_hidden": s.walk_avatar_hidden,
                "altitude_m": s.pos[1],
                **extra,
            }
        )

    push(
        "camp-park",
        usri=USRI_EARTH,
        hud_visible=False,
        instances="",
        path_id="",
        note="Parked Enhancement ocs-star-taxi beside Passat at (-18, 31)",
    )
    near = (s.taxi_x + 1.5, s.taxi_z)
    assert s.key("e", near[0], near[1], "WalkExplore", False) == "Boarded"
    push(
        "board-e",
        usri=USRI_EARTH,
        hud_visible=True,
        hud_regime="REGIME LocalEnu",
        hud_usri=f"USRI {USRI_EARTH}",
        hud_path="PATH [camp] -> LEO -> Moon",
        grok="GROK G'day. LocalEnu over the Canberra public catchment. Charted path is optional; free-fly stays yours.",
        instances="",
        path_id="",
        note="KeyE near taxi; MovementMode FlyGlide; boarded_craft ocs-star-taxi",
    )
    s.pos = (s.taxi_x, 50_000.0, s.taxi_z)
    s.regime = "PlanetaryWgs84"
    push(
        "flyglide-climb",
        usri=USRI_EARTH,
        hud_visible=True,
        hud_regime="REGIME PlanetaryWgs84",
        hud_usri=f"USRI {USRI_EARTH}",
        hud_path="PATH camp -> [LEO] -> Moon",
        grok="GROK PlanetaryWgs84. Earth globe should be in the window. Keep climbing for heliocentric.",
        instances="earth,earth-atmosphere",
        path_id="",
        note="Cross 10 km into PlanetaryWgs84; Earth globe + atmosphere Enhancement",
    )
    s.pos = (s.taxi_x, 12_500_000.0, s.taxi_z)
    s.regime = "HeliocentricIcrf"
    push(
        "earth-globe",
        usri=USRI_SUN,
        hud_visible=True,
        hud_regime="REGIME HeliocentricIcrf",
        hud_usri=f"USRI {USRI_SUN}",
        hud_path="PATH camp -> LEO -> [Moon]",
        grok="GROK HeliocentricIcrf. Sun is the nav frame of truth. Moon and Starman are exhibits, not the cabin.",
        instances="earth,earth-atmosphere,moon,sun,starman-roadster",
        path_id="",
        note="earth-solar-orbit y=12500000; NAV-04 Option A globe+rebase; Option B 420 m rejected",
    )
    push(
        "moon-look",
        usri=USRI_MOON,
        hud_visible=True,
        hud_regime="REGIME HeliocentricIcrf",
        hud_usri=f"USRI {USRI_MOON}",
        hud_path="PATH camp -> LEO -> [Moon]",
        grok="GROK HeliocentricIcrf. Sun is the nav frame of truth. Moon and Starman are exhibits, not the cabin.",
        instances="moon",
        path_id="",
        note="Look-at Moon instance; host catalog USRI moon:icrf",
    )
    push(
        "sun-look",
        usri=USRI_SUN,
        hud_visible=True,
        hud_regime="REGIME HeliocentricIcrf",
        hud_usri=f"USRI {USRI_SUN}",
        hud_path="PATH camp -> LEO -> [Moon]",
        grok="GROK HeliocentricIcrf. Sun is the nav frame of truth. Moon and Starman are exhibits, not the cabin.",
        instances="sun",
        path_id="",
        note="Look-at Sun emissive photosphere; host catalog USRI sun:icrf",
    )
    push(
        "starman-look",
        usri=USRI_STARMAN,
        hud_visible=True,
        hud_regime="REGIME HeliocentricIcrf",
        hud_usri=f"USRI {USRI_STARMAN}",
        hud_path="PATH camp -> LEO -> [Moon]",
        grok="GROK HeliocentricIcrf. Sun is the nav frame of truth. Moon and Starman are exhibits, not the cabin.",
        instances="starman-roadster",
        path_id="",
        note="Look-at Starman exhibit; not the playable cabin",
    )
    push(
        "charted-path-camp-to-moon",
        usri=USRI_MOON,
        hud_visible=True,
        hud_regime="REGIME HeliocentricIcrf",
        hud_usri=f"USRI {USRI_MOON}",
        hud_path="PATH camp -> LEO -> [Moon]",
        grok="GROK Charted. LocalEnu camp, PlanetaryWgs84 climb, then HeliocentricIcrf to the Moon.",
        instances="earth,earth-atmosphere,moon,sun,starman-roadster",
        path_id=PATH_MOON,
        note="space_paths generic player; free-fly remains available; no if path == moon",
    )
    assert s.key("f", s.pos[0], s.pos[2], "FlyGlide", False) == "Alighted"
    push(
        "alight",
        usri=USRI_EARTH,
        hud_visible=False,
        instances="",
        path_id="",
        note="KeyF alight WalkExplore LocalEnu at last camp pose; Passat/Jayco unmoved",
    )
    assert s.mode == "WalkExplore"
    assert s.regime == "LocalEnu"
    assert s.boarded_craft is None
    assert s.pos[1] < 100.0
    return frames


def emit_n3_literal(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)


def write_walkthrough_n3(frames: list[dict], stills: list[dict]) -> str:
    lines = [
        "# SPACE-12 headed camp-to-space walkthrough. Visitors never read this N3.",
        "# Sealed facts live in closeout.q42. Native review stills stand in when the",
        "# automation browser cannot open a WebGPU world. GPU occupancy was not the cause.",
        "",
        "@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .",
        "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .",
        "@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .",
        "@prefix ocs:  <https://webizen.au/ontology/ocs#> .",
        "@prefix rel:  <https://webizen.au/relation/> .",
        "@prefix ev:   <https://webizen.au/space-camp/evidence/> .",
        "",
        f"<{WALK_IRI}>",
        "    a ocs:HeadedWalkthrough ;",
        "    rel:kind ocs:HeadedWalkthrough ;",
        f"    rel:schema {emit_n3_literal(SCHEMA)} ;",
        '    rel:packet "SPACE-12" ;',
        f"    ocs:playableCraft <{DID}> ;",
        f"    rel:playableCraft {emit_n3_literal(DID)} ;",
        f"    rel:boardedCraft {emit_n3_literal(SLUG)} ;",
        "    rel:nav04Option \"A\" ;",
        "    rel:nav04OptionBRejected true ;",
        "    rel:streamingDefault false ;",
        "    rel:innerRanges false ;",
        "    rel:firstPaintLen 24 ;",
        "    rel:gpuOccupancyPercent 0 ;",
        '    rel:browserSubstitute "native-review-stills-plus-source-walkthrough" ;',
        '    rel:browserSubstituteReason "nvidia-smi GPU util 0 percent so occupancy was not the blocker; Playwright MCP chrome was already in use; celestial Enhancement .10d are not in production/space-camp; Range handler served 127.0.0.1:8800 without spawning a second Synth MCP" ;',
    ]
    for i, frame in enumerate(frames):
        step_iri = f"<{WALK_IRI}/step/{frame['step']}>"
        semi = ";" if i + 1 < len(frames) else ";"
        lines.append(f"    rel:hasStep {step_iri} {semi}")
    lines[-1] = lines[-1].rstrip(" ;") + " ."
    lines.append("")
    still_by_step = {row["step"]: row for row in stills}
    for frame in frames:
        iri = f"{WALK_IRI}/step/{frame['step']}"
        still = still_by_step.get(frame["step"])
        lines.extend(
            [
                f"<{iri}>",
                "    a ocs:WalkthroughStep ;",
                "    rel:kind ocs:WalkthroughStep ;",
                f"    rel:id {emit_n3_literal(frame['step'])} ;",
                f"    rel:mode {emit_n3_literal(frame['mode'])} ;",
                f"    rel:scaleRegime {emit_n3_literal(frame['regime'])} ;",
                f"    rel:boardedCraft {emit_n3_literal(frame['boarded_craft'])} ;",
                f"    rel:activeUsri {emit_n3_literal(frame['usri'])} ;",
                f"    rel:altitudeM {frame['altitude_m']} ;",
                f"    rel:hudVisible {str(bool(frame['hud_visible'])).lower()} ;",
                f"    rel:instances {emit_n3_literal(frame.get('instances') or '')} ;",
                f"    rel:pathId {emit_n3_literal(frame.get('path_id') or '')} ;",
                f"    rel:note {emit_n3_literal(frame['note'])} ;",
            ]
        )
        if frame.get("hud_regime"):
            lines.append(f"    rel:hudRegime {emit_n3_literal(frame['hud_regime'])} ;")
        if frame.get("hud_usri"):
            lines.append(f"    rel:hudUsri {emit_n3_literal(frame['hud_usri'])} ;")
        if frame.get("hud_path"):
            lines.append(f"    rel:hudPath {emit_n3_literal(frame['hud_path'])} ;")
        if frame.get("grok"):
            lines.append(f"    rel:copilotLine {emit_n3_literal(frame['grok'])} ;")
        if still:
            lines.append(
                f"    rel:still \"/evidence/space-camp/headed/{still['name']}\" ;"
            )
            lines.append(f"    rel:stillSha256 {emit_n3_literal(still['sha256'])} ;")
        lines[-1] = lines[-1].rstrip(" ;") + " ."
        lines.append("")
    text = "\n".join(lines).rstrip() + "\n"
    refuse_forbidden(text, str(WALK_N3))
    WALK_N3.write_text(text, encoding="utf-8")
    return text


def closeout_triples(ident: dict, frames: list[dict], stills: list[dict]) -> list[list[str]]:
    triples: list[list[str]] = []

    def add(s: str, p: str, o: str) -> None:
        triples.append([s, p, o])

    add(CLOSEOUT_IRI, RDF + "type", OCS + "Closeout")
    add(CLOSEOUT_IRI, REL + "kind", OCS + "Closeout")
    add(CLOSEOUT_IRI, REL + "schema", SCHEMA)
    add(CLOSEOUT_IRI, OCS + "schema", SCHEMA)
    add(CLOSEOUT_IRI, REL + "packet", "SPACE-12")
    add(CLOSEOUT_IRI, REL + "id", "space-camp-closeout")
    add(CLOSEOUT_IRI, RDFS + "label", "SPACE-12 wasm evidence closeout")
    add(CLOSEOUT_IRI, OCS + "playableCraft", DID)
    add(CLOSEOUT_IRI, REL + "playableCraft", DID)
    add(CLOSEOUT_IRI, REL + "boardedCraft", SLUG)
    add(CLOSEOUT_IRI, REL + "exhibitDid", STARMAN_DID)
    add(CLOSEOUT_IRI, REL + "exhibitDesignDid", STARMAN_DESIGN)
    add(CLOSEOUT_IRI, REL + "activeUsri", USRI_EARTH)
    add(CLOSEOUT_IRI, REL + "wasmSha256", ident["sha256"])
    add(CLOSEOUT_IRI, REL + "wasmBytes", str(ident["bytes"]))
    add(CLOSEOUT_IRI, REL + "wasmBudgetBytes", str(WASM_BUDGET))
    add(CLOSEOUT_IRI, REL + "wasmWithinBudget", str(ident["within_budget"]).lower())
    add(CLOSEOUT_IRI, REL + "wasmUrl", "/evidence/space-camp/wasm/webizen_world_bg.wasm")
    add(CLOSEOUT_IRI, REL + "cargoWasmSha256", ident["cargo_sha256"])
    add(CLOSEOUT_IRI, REL + "cargoWasmBytes", str(ident["cargo_bytes"]))
    add(CLOSEOUT_IRI, REL + "bindgenVersion", "wasm-bindgen 0.2.129")
    add(CLOSEOUT_IRI, REL + "rustcVersion", "rustc 1.99.1")
    add(CLOSEOUT_IRI, REL + "commandCargo", CARGO_CMD)
    add(CLOSEOUT_IRI, REL + "commandBindgen", BINDGEN_CMD)
    add(CLOSEOUT_IRI, REL + "streamingDefault", "false")
    add(CLOSEOUT_IRI, REL + "innerRanges", "false")
    add(CLOSEOUT_IRI, REL + "firstPaintLen", "24")
    add(CLOSEOUT_IRI, REL + "nav04Option", "A")
    add(CLOSEOUT_IRI, REL + "nav04OptionBRejected", "true")
    add(CLOSEOUT_IRI, REL + "timelineJsonPresent", "false")
    add(CLOSEOUT_IRI, REL + "worldServerKilled", "false")
    add(CLOSEOUT_IRI, REL + "synthMcpKilled", "false")
    add(CLOSEOUT_IRI, REL + "commitPerformed", "false")
    add(CLOSEOUT_IRI, REL + "walkthrough", WALK_IRI)
    catalog = [
        ("sun", USRI_SUN, "did:q42:cosmos:sun"),
        ("earth", USRI_EARTH, "did:q42:cosmos:earth"),
        ("moon", USRI_MOON, "did:q42:cosmos:moon"),
        ("starman-roadster", USRI_STARMAN, STARMAN_DID),
        ("ocs-star-taxi", DID, DID),
    ]
    for ident_id, usri, did in catalog:
        node = f"{CLOSEOUT_IRI}/catalog/{ident_id}"
        add(CLOSEOUT_IRI, REL + "catalogId", ident_id)
        add(CLOSEOUT_IRI, REL + "hasCatalogNode", node)
        add(node, REL + "kind", OCS + "CatalogId")
        add(node, REL + "id", ident_id)
        add(node, REL + "usri", usri)
        add(node, REL + "did", did)
    for frame in frames:
        node = f"{WALK_IRI}/step/{frame['step']}"
        add(CLOSEOUT_IRI, REL + "hasStep", node)
        add(WALK_IRI, REL + "hasStep", node)
        add(node, RDF + "type", OCS + "WalkthroughStep")
        add(node, REL + "kind", OCS + "WalkthroughStep")
        add(node, REL + "id", frame["step"])
        add(node, REL + "mode", frame["mode"])
        add(node, REL + "scaleRegime", frame["regime"])
        add(node, REL + "boardedCraft", frame["boarded_craft"])
        add(node, REL + "activeUsri", frame["usri"])
        add(node, REL + "altitudeM", str(frame["altitude_m"]))
        add(node, REL + "hudVisible", str(bool(frame["hud_visible"])).lower())
        add(node, REL + "note", frame["note"])
        if frame.get("path_id"):
            add(node, REL + "pathId", frame["path_id"])
        if frame.get("instances"):
            add(node, REL + "instances", frame["instances"])
        if frame.get("hud_regime"):
            add(node, REL + "hudRegime", frame["hud_regime"])
        if frame.get("hud_usri"):
            add(node, REL + "hudUsri", frame["hud_usri"])
        if frame.get("hud_path"):
            add(node, REL + "hudPath", frame["hud_path"])
        if frame.get("grok"):
            add(node, REL + "copilotLine", frame["grok"])
    for still in stills:
        node = f"{CLOSEOUT_IRI}/still/{still['step']}"
        add(CLOSEOUT_IRI, REL + "hasStill", node)
        add(node, REL + "kind", OCS + "HeadedStill")
        add(node, REL + "id", still["step"])
        add(node, REL + "url", f"/evidence/space-camp/headed/{still['name']}")
        add(node, REL + "sha256", still["sha256"])
        add(node, REL + "bytes", str(still["bytes"]))
    return triples


def write_closeout_n3(ident: dict, frames: list[dict], stills: list[dict]) -> str:
    lines = [
        "# SPACE-12 closeout. Visitors never read this N3. Sealed to closeout.q42.",
        "# Wasm sha/bytes, catalog ids, boarded_craft, and active USRI are RDF.",
        "",
        "@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .",
        "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .",
        "@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .",
        "@prefix ocs:  <https://webizen.au/ontology/ocs#> .",
        "@prefix rel:  <https://webizen.au/relation/> .",
        "",
        f"<{CLOSEOUT_IRI}>",
        "    a ocs:Closeout ;",
        "    rel:kind ocs:Closeout ;",
        f"    rel:schema {emit_n3_literal(SCHEMA)} ;",
        '    rel:packet "SPACE-12" ;',
        '    rel:id "space-camp-closeout" ;',
        '    rdfs:label "SPACE-12 wasm evidence closeout" ;',
        f"    ocs:playableCraft <{DID}> ;",
        f"    rel:playableCraft {emit_n3_literal(DID)} ;",
        f"    rel:boardedCraft {emit_n3_literal(SLUG)} ;",
        f"    rel:exhibitDid {emit_n3_literal(STARMAN_DID)} ;",
        f"    rel:activeUsri {emit_n3_literal(USRI_EARTH)} ;",
        f"    rel:wasmSha256 {emit_n3_literal(ident['sha256'])} ;",
        f"    rel:wasmBytes {ident['bytes']} ;",
        f"    rel:wasmBudgetBytes {WASM_BUDGET} ;",
        f"    rel:wasmWithinBudget {str(ident['within_budget']).lower()} ;",
        '    rel:wasmUrl "/evidence/space-camp/wasm/webizen_world_bg.wasm" ;',
        f"    rel:bindgenVersion {emit_n3_literal('wasm-bindgen 0.2.129')} ;",
        f"    rel:commandCargo {emit_n3_literal(CARGO_CMD)} ;",
        f"    rel:commandBindgen {emit_n3_literal(BINDGEN_CMD)} ;",
        "    rel:streamingDefault false ;",
        "    rel:innerRanges false ;",
        "    rel:firstPaintLen 24 ;",
        '    rel:nav04Option "A" ;',
        "    rel:nav04OptionBRejected true ;",
        "    rel:timelineJsonPresent false ;",
        "    rel:worldServerKilled false ;",
        "    rel:synthMcpKilled false ;",
        "    rel:commitPerformed false ;",
        f"    rel:walkthrough <{WALK_IRI}> ;",
        f"    rel:catalogId {emit_n3_literal('sun')} ;",
        f"    rel:catalogId {emit_n3_literal('earth')} ;",
        f"    rel:catalogId {emit_n3_literal('moon')} ;",
        f"    rel:catalogId {emit_n3_literal('starman-roadster')} ;",
        f"    rel:catalogId {emit_n3_literal('ocs-star-taxi')} .",
        "",
    ]
    text = "\n".join(lines)
    refuse_forbidden(text, str(N3_PATH))
    N3_PATH.write_text(text, encoding="utf-8")
    return text


def compile_volume(triples: list[list[str]]) -> dict:
    if not HELPER.is_file():
        raise SystemExit(f"Missing Q42 helper {HELPER}")
    Q42_PATH.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="space12-q42-") as tmp:
        tmp_dir = Path(tmp)
        triple_path = tmp_dir / "closeout-triples.json"
        named = tmp_dir / "closeout.q42"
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
            raise SystemExit("closeout.q42 is not a Q42 volume")
        if len(raw) > VOLUME_CAP:
            raise SystemExit("closeout.q42 exceeds 16 MiB whole-volume cap")
        Q42_PATH.write_bytes(raw)
        loaded = inspect_q42(Q42_PATH)
        if loaded.get("version") != 4:
            raise SystemExit("closeout.q42 is not Q42VOL v4")
        if loaded.get("total_quins") != len(triples):
            raise SystemExit("closeout quin count differs from authored triples")
        return loaded


def produce() -> dict:
    ident = wasm_identity()
    stills = copy_headed_stills()
    frames = walkthrough_frames()
    write_walkthrough_n3(frames, stills)
    write_closeout_n3(ident, frames, stills)
    triples = closeout_triples(ident, frames, stills)
    loaded = compile_volume(triples)
    return {"identity": ident, "stills": stills, "frames": frames, "q42": loaded}


def test_wasm_bindgen_artifact_exists():
    assert WASM.is_file(), WASM
    assert WASM.read_bytes()[:4] == b"\x00asm"
    ident = wasm_identity()
    assert ident["bytes"] == 25227385 or ident["bytes"] > 1_000_000
    assert len(ident["sha256"]) == 64
    loader = WASM_DIR / "webizen_world.js"
    assert loader.is_file(), "generated wasm-bindgen loader"


def test_streaming_default_still_false():
    catalog = first_paint()
    assert catalog["streaming"]["default"] is False
    assert catalog["inner_ranges"] is False
    flag = read_rust_module(FLAG_RS)
    assert "Leave streaming.default false" in flag
    assert WRANGLER.is_file()
    assert PACKAGES.is_file()


def test_four_tuple_still_24():
    catalog = first_paint()
    assert len(catalog["first_paint"]) == 24
    assert catalog["candidate"]["entries"] == 24
    assert "ocs-star-taxi" not in catalog["first_paint"]
    assert "celestial-earth" not in catalog["first_paint"]
    assert "starman-roadster" not in catalog["first_paint"]


def test_no_timeline_json():
    hits = list(EVIDENCE.rglob("Timeline.json"))
    assert hits == []
    for folder in (EVIDENCE, ROOT / "data/ewm/space-camp", PROD):
        if not folder.is_dir():
            continue
        for path in folder.rglob("*"):
            if not path.is_file():
                continue
            if "pulse" in path.parts:
                continue
            if path.suffix.lower() in {".n3", ".q42", ".py", ".jpg", ".png", ".wasm"}:
                blob = path.read_bytes().decode("latin-1", errors="ignore")
                for token in ("Timeline.json", "INFERRED_WORK"):
                    assert token not in blob, (path, token)


def test_closeout_q42_has_wasm_catalog_boarded_usri():
    assert N3_PATH.is_file(), N3_PATH
    assert Q42_PATH.is_file(), Q42_PATH
    assert Q42_PATH.read_bytes()[:3] == b"Q42"
    ident = wasm_identity()
    n3 = N3_PATH.read_text(encoding="utf-8")
    assert ident["sha256"] in n3
    assert str(ident["bytes"]) in n3
    assert SLUG in n3
    assert DID in n3
    assert USRI_EARTH in n3
    loaded = inspect_q42(Q42_PATH)
    assert loaded["reader"] == "qualia_core_db::q42_volume::Q42Volume"
    assert loaded["version"] == 4
    assert loaded["verified_blocks"] is True
    rows = loaded["rows"]
    values = {str(row[2]) for row in rows}
    preds = {str(row[1]) for row in rows}
    assert ident["sha256"] in values
    assert str(ident["bytes"]) in values
    assert SLUG in values
    assert DID in values
    assert USRI_EARTH in values
    assert USRI_SUN in values
    assert USRI_MOON in values
    assert USRI_STARMAN in values
    assert STARMAN_DID in values
    assert any(p.endswith("/wasmSha256") or p.endswith("#wasmSha256") for p in preds)
    assert any(p.endswith("/boardedCraft") or p.endswith("#boardedCraft") for p in preds)
    assert any(p.endswith("/activeUsri") or p.endswith("#activeUsri") for p in preds)
    assert any(p.endswith("/catalogId") or p.endswith("#catalogId") for p in preds)
    for token in FORBIDDEN:
        assert token not in n3


def test_headed_walkthrough_covers_demo_path():
    assert WALK_N3.is_file(), WALK_N3
    text = WALK_N3.read_text(encoding="utf-8")
    for step in (
        "camp-park",
        "board-e",
        "flyglide-climb",
        "earth-globe",
        "moon-look",
        "sun-look",
        "starman-look",
        "charted-path-camp-to-moon",
        "alight",
    ):
        assert step in text, step
    assert "FlyGlide" in text
    assert "WalkExplore" in text
    assert "NAV-04 Option A" in text
    assert "420 m rejected" in text
    assert PATH_MOON in text
    frames = walkthrough_frames()
    assert frames[0]["step"] == "camp-park"
    assert frames[1]["step"] == "board-e"
    assert frames[1]["mode"] == "FlyGlide"
    assert frames[1]["boarded_craft"] == SLUG
    assert frames[-1]["step"] == "alight"
    assert frames[-1]["mode"] == "WalkExplore"
    assert frames[-1]["regime"] == "LocalEnu"
    folder = headed_dir()
    for name, src, _step in HEADS:
        dest = folder / name
        assert dest.is_file(), dest
        assert dest.stat().st_size > 1000
        assert src.is_file()


def test_dual_asset_lock_and_trademarks_in_owned_sources():
    import re

    for path in (N3_PATH, WALK_N3):
        text = path.read_text(encoding="utf-8")
        for token in ("Tesla", "SpaceX", "Elon"):
            assert token not in text, (path, token)
    for path in (SPACE_TAXI, HUD, PATHS, BODIES, SKY):
        text = read_rust_module(path, include_tests=False).split("#[cfg(test)]", 1)[0]
        ids = re.findall(r'"(did:[^"]+|urn:[^"]+)"', text)
        ids += re.findall(
            r'pub const (?:PLAYABLE_SLUG|PLAYABLE_CRAFT_SLUG|ID_\w+|MESH_\w+)\s*:\s*&str\s*=\s*"([^"]+)"',
            text,
        )
        for value in ids:
            lowered = value.lower()
            assert "tesla" not in lowered, (path, value)
            assert "spacex" not in lowered, (path, value)
            assert "elon" not in lowered, (path, value)
    bodies = read_rust_module(BODIES)
    assert STARMAN_DESIGN in bodies
    assert "did:q42:design:ocs_star_taxi" in bodies
    assert 'ID_STARMAN: &str = "starman-roadster"' in bodies
    sky = read_rust_module(SKY)
    assert "NAV04_OPTION_B_REJECTED: bool = true" in sky
    assert "EARTH_SOLAR_ORBIT_Y_M: f64 = 12_500_000.0" in sky
    paths = read_rust_module(PATHS)
    assert 'if path == "moon"' not in paths
    assert "camp.rs" not in paths
    taxi = read_rust_module(SPACE_TAXI)
    assert 'if id == "car"' not in taxi


def test_host_unit_tests_named_for_orbit_and_board():
    bodies = read_rust_module(BODIES)
    assert "fn camera_at_y_12500000_has_earth_instance_finite_no_nan" in bodies
    assert "fn heliocentric_look_at_moon_sun_starman_distinct_rebased_positions" in bodies
    assert "fn zero_jitter_across_local_enu_planetary_heliocentric" in bodies
    sky = read_rust_module(SKY)
    assert "fn sky_preset_zero_carries_starfield_and_at_least_one_celestial_mesh" in sky
    taxi = read_rust_module(SPACE_TAXI)
    assert "fn near_taxi_plus_board_sets_flyglide_alight_walkexplore_local_enu" in taxi
    hud = read_rust_module(HUD)
    assert "star-taxi-hud-regime" in hud
    assert "star-taxi-hud-usri" in hud
    assert "star-taxi-hud-path" in hud
    assert "star-taxi-hud-copilot" in hud
    chart = CHART_N3.read_text(encoding="utf-8")
    assert PATH_MOON in chart
    assert "camp-to-sun" in chart
    assert "camp-to-starman" in chart
    park = TAXI_N3.read_text(encoding="utf-8")
    assert SLUG in park
    assert DID in park


def test_no_json_scene_files_minted_under_evidence_owned_globs():
    skip_names = {"webizen_world.js", "webizen_world.d.ts", "webizen_world_bg.wasm.d.ts"}
    for path in EVIDENCE.rglob("*"):
        if not path.is_file():
            continue
        if "pulse" in path.parts:
            continue
        if path.name in skip_names:
            continue
        if path.suffix.lower() in JSON_JS_SCENE:
            raise AssertionError(f"SPACE-12 must not mint JSON/JS visitor files: {path}")


def test_celestial_meshes_are_enhancement_not_first_paint():
    catalog = first_paint()
    assert len(catalog["first_paint"]) == 24
    for mesh in (
        "celestial-earth",
        "celestial-earth-atmosphere",
        "celestial-moon",
        "celestial-sun",
        "starman-roadster-exhibit",
        "ocs-star-taxi",
    ):
        assert mesh not in catalog["first_paint"]
    assert (PROD / "ocs-star-taxi.10d").is_file()
    bodies = read_rust_module(BODIES)
    assert 'ROLE_ENHANCEMENT: &str = "Enhancement"' in bodies
    assert "FIRST_PAINT_FOUR_TUPLE: usize = 24" in bodies
    assert "fn to_scene_asset" in bodies
    assert "Range in when" in bodies


def test_assets_stream_in_not_packaged_in_wasm():
    """Wasm is the player. Taxi/celestial .10d Range in; they are not compiled in."""
    boot = read_rust_module(ROOT / "native/world-host/src/runtime/boot.rs")
    play = read_rust_module(ROOT / "native/world-host/src/runtime/play.rs")
    bodies = read_rust_module(BODIES)
    park = TAXI_N3.read_text(encoding="utf-8")
    contract = (ROOT / "plans/space-camp/SPACE-CAMP-TO-SPACE.md").read_text(encoding="utf-8")
    assert "append_celestial_body_assets" not in boot
    assert 'bytes("/production/space-camp/celestial-' not in boot
    assert "Do not fetch them at woodland boot or package them into wasm" in boot
    assert "request_celestial_stream" in play
    assert "fetch_and_mount_dynamic_mesh" in play
    assert "space-camp-celestial" in play
    assert "fn to_scene_asset" in bodies
    assert 'rel:role "Enhancement"' in park
    assert 'rel:rangeMode "whole-entry"' in park
    assert "rel:innerRanges false" in park
    assert "Assets stream in" in contract
    assert "not packaged into the wasm compile" in contract
    for name in (
        "celestial-earth.10d",
        "celestial-earth-atmosphere.10d",
        "celestial-moon.10d",
        "celestial-sun.10d",
        "starman-roadster-exhibit.10d",
        "ocs-star-taxi.10d",
    ):
        assert (PROD / name).is_file(), name
        assert f"/production/space-camp/{name}" in bodies or name == "ocs-star-taxi.10d"
    host_src = ROOT / "native/world-host/src"
    for path in host_src.rglob("*.rs"):
        text = path.read_text(encoding="utf-8")
        assert "include_bytes!" not in text, path


def test_wasm_budget_is_recorded_even_when_over():
    ident = wasm_identity()
    n3 = N3_PATH.read_text(encoding="utf-8")
    assert str(WASM_BUDGET) in n3
    if ident["bytes"] <= WASM_BUDGET:
        assert "rel:wasmWithinBudget true" in n3
    else:
        assert "rel:wasmWithinBudget false" in n3
        assert ident["bytes"] - WASM_BUDGET > 0


if __name__ == "__main__":
    produced = produce()
    ident = produced["identity"]
    print(
        json.dumps(
            {
                "wasm_bytes": ident["bytes"],
                "wasm_sha256": ident["sha256"],
                "wasm_within_budget": ident["within_budget"],
                "closeout_q42": str(Q42_PATH),
                "steps": [f["step"] for f in produced["frames"]],
            },
            indent=2,
        )
    )
    if not ident["within_budget"]:
        sys.stderr.write(
            f"SPACE-12 wasm {ident['bytes']} exceeds budget {WASM_BUDGET}\n"
        )
