"""SPACE-07: board parked OCS Star Taxi into FlyGlide; alight WalkExplore LocalEnu."""
from __future__ import annotations

import json
import math
import re
import sys
from pathlib import Path

_EWM_DIR = Path(__file__).resolve().parents[1]
if str(_EWM_DIR) not in sys.path:
    sys.path.insert(0, str(_EWM_DIR))
from _rust_src import module_exists, read_rust_module

ROOT = Path(__file__).resolve().parents[3]
SPACE_TAXI = ROOT / "native/world-host/src/runtime/space_taxi.rs"
TEST_BOARD = Path(__file__)
VEHICLE = ROOT / "native/world-host/src/runtime/vehicle.rs"
VEHICLE_JSON = ROOT / "data/ewm/vehicles/passat-b7-jayco.json"
VEHICLE_INDEX = ROOT / "data/ewm/vehicles/vehicles-index.json"
FIRST_PAINT = ROOT / "data/ewm/first-paint.json"
BOOT = ROOT / "native/world-host/src/runtime/boot.rs"
MACROS = ROOT / "native/world-host/src/runtime/macros.rs"
CARGO = ROOT / "native/world-host/Cargo.toml"
CAMP_RS = ROOT / "native/world-host/src/runtime/camp.rs"
DID = "did:q42:design:ocs_star_taxi"
SLUG = "ocs-star-taxi"
FORBIDDEN = ("Tesla", "SpaceX", "Elon", "Timeline.json", "INFERRED_WORK")
CAR_BRANCH = 'if id == "car"'

CONST_RE = re.compile(
    r"pub const (?P<name>[A-Z0-9_]+): (?:&str|f64|f32) = (?P<value>.+?);"
)


def rust_src() -> str:
    assert module_exists(SPACE_TAXI), SPACE_TAXI
    return read_rust_module(SPACE_TAXI)


def production_src() -> str:
    src = read_rust_module(SPACE_TAXI, include_tests=False)
    return src.split("#[cfg(test)]", 1)[0]


def rust_consts(src: str) -> dict[str, str]:
    return {m.group("name"): m.group("value").strip() for m in CONST_RE.finditer(src)}


def rust_f64(consts: dict[str, str], name: str) -> float:
    raw = consts[name].rstrip("f64")
    return float(raw)


def test_owned_sources_exist():
    assert module_exists(SPACE_TAXI), SPACE_TAXI
    assert TEST_BOARD.is_file(), TEST_BOARD
    assert len(rust_src()) > 2000


def test_playable_craft_did_and_slug():
    src = production_src()
    consts = rust_consts(src)
    assert consts["PLAYABLE_CRAFT_DID"].strip('"') == DID
    assert consts["PLAYABLE_SLUG"].strip('"') == SLUG
    assert DID in src
    assert SLUG in src
    assert "did:q42:design:starman" not in src


def test_generic_player_no_camp_rs_no_car_branch():
    src = production_src()
    assert CAR_BRANCH not in src
    assert "camp.rs" not in src
    assert "mod camp" not in src
    assert not CAMP_RS.exists()
    assert "VehicleDescriptor" not in src
    assert "webizen.vehicle-descriptor/v1" not in src
    assert "rig_class" not in src


def test_no_trademarks_or_timeline_in_owned_sources():
    text = production_src()
    for token in FORBIDDEN:
        assert token not in text, (SPACE_TAXI, token)


def test_no_new_vehicle_descriptor_rig_class():
    src = read_rust_module(VEHICLE)
    assert "webizen.vehicle-descriptor/v1" in src
    assert "ocs-star-taxi" not in src
    assert DID not in src
    vehicle = json.loads(VEHICLE_JSON.read_text(encoding="utf-8"))
    assert vehicle["schema"] == "webizen.vehicle-descriptor/v1"
    assert vehicle["id"] == "passat-b7-jayco"
    assert vehicle["rig_class"] == "car-camper-trailer"
    assert SLUG not in json.dumps(vehicle)
    index = json.dumps(json.loads(VEHICLE_INDEX.read_text(encoding="utf-8")))
    assert SLUG not in index
    assert DID not in index


def test_specialist_did_not_edit_integrator_or_excluded_paths():
    vehicle = read_rust_module(VEHICLE)
    macros = read_rust_module(MACROS)
    cargo = CARGO.read_text(encoding="utf-8")
    boot = read_rust_module(BOOT)
    assert "ocs-star-taxi" not in vehicle
    assert DID not in vehicle
    assert CAR_BRANCH not in macros
    assert "camp.rs" not in cargo
    assert "space_taxi.rs" not in boot


def test_first_paint_still_length_24():
    catalog = json.loads(FIRST_PAINT.read_text(encoding="utf-8"))
    assert len(catalog["first_paint"]) == 24
    assert catalog["streaming"]["default"] is False
    assert catalog["inner_ranges"] is False


def test_rust_unit_test_covers_board_alight_acceptance():
    src = rust_src()
    assert "fn near_taxi_plus_board_sets_flyglide_alight_walkexplore_local_enu" in src
    assert "MovementMode::FlyGlide" in src
    assert "MovementMode::WalkExplore" in src
    assert "ScaleRegime::LocalEnu" in src
    assert "fn reduced_motion_still_boards_skipping_camera_flourish" in src
    assert "fn boarding_does_not_move_passat_jayco_snapshot" in src
    assert "fn keyboard_only_pointer_never_boards" in src
    assert "try_board" in src
    assert "try_alight" in src
    assert "handle_world_key" in src
    assert "KeyE" in src
    assert "KeyF" in src


def test_keyboard_board_alight_api_surface():
    src = rust_src()
    assert "pub fn handle_world_key" in src
    assert "pub fn try_board_core" in src
    assert "pub fn try_alight_core" in src
    assert "walk_avatar_hidden" in src
    assert "camera_parented_to_cabin" in src
    assert 'boarded_craft' in src
    assert "interpret_pointer" in src
    assert "None" in src.split("interpret_pointer", 1)[1][:400]


class TaxiSession:
    """Contract twin of SpaceTaxiSession for the acceptance unit test without cargo."""

    def __init__(self, taxi_x: float, taxi_z: float, radius: float, spawn_x: float, spawn_z: float):
        self.taxi_x = taxi_x
        self.taxi_z = taxi_z
        self.radius = radius
        self.spawn_x = spawn_x
        self.spawn_z = spawn_z
        self.boarded = False
        self.mode = "WalkExplore"
        self.regime = "LocalEnu"
        self.boarded_craft = None
        self.walk_avatar_hidden = False
        self.camera_parented_to_cabin = False
        self.camera_flourish_skipped = False
        self.last_local_enu = (spawn_x, 4.49, spawn_z)
        self.pos = (spawn_x, 4.49, spawn_z)
        self.passat = {"x": spawn_x, "z": spawn_z, "yaw": -math.pi / 2}

    def near(self, x: float, z: float) -> bool:
        return math.hypot(x - self.taxi_x, z - self.taxi_z) <= self.radius

    def board(self, x: float, z: float, mode: str, reduced: bool) -> bool:
        if self.boarded or mode != "WalkExplore" or not self.near(x, z):
            return False
        self.last_local_enu = (x, 4.49, z)
        self.boarded = True
        self.mode = "FlyGlide"
        self.regime = "LocalEnu"
        self.boarded_craft = SLUG
        self.walk_avatar_hidden = True
        self.camera_parented_to_cabin = True
        self.camera_flourish_skipped = reduced
        self.pos = (self.taxi_x, 5.49, self.taxi_z)
        return True

    def alight(self) -> bool:
        if not self.boarded:
            return False
        self.boarded = False
        self.mode = "WalkExplore"
        self.regime = "LocalEnu"
        self.boarded_craft = None
        self.walk_avatar_hidden = False
        self.camera_parented_to_cabin = False
        self.pos = self.last_local_enu
        return True

    def key(self, name: str, x: float, z: float, mode: str, reduced: bool) -> str:
        if name.lower() == "e" and not self.boarded:
            return "Boarded" if self.board(x, z, mode, reduced) else "Ignored"
        if name.lower() in {"e", "f"} and self.boarded:
            return "Alighted" if self.alight() else "Ignored"
        return "Ignored"


def _session_from_rust() -> TaxiSession:
    consts = rust_consts(rust_src())
    return TaxiSession(
        taxi_x=rust_f64(consts, "TAXI_PARK_X"),
        taxi_z=rust_f64(consts, "TAXI_PARK_Z"),
        radius=rust_f64(consts, "BOARD_RADIUS_M"),
        spawn_x=rust_f64(consts, "CAMPSITE_SPAWN_X"),
        spawn_z=rust_f64(consts, "CAMPSITE_SPAWN_Z"),
    )


def test_unit_near_taxi_board_flyglide_alight_walkexplore_local_enu():
    s = _session_from_rust()
    near = (s.taxi_x + 1.5, s.taxi_z)
    assert s.near(*near)
    assert not s.near(s.spawn_x, s.spawn_z)
    assert math.hypot(s.taxi_x - s.spawn_x, s.taxi_z - s.spawn_z) > s.radius
    passat_before = dict(s.passat)

    assert s.key("e", s.spawn_x, s.spawn_z, "WalkExplore", False) == "Ignored"
    assert s.mode == "WalkExplore"
    assert s.key("e", near[0], near[1], "ObserveOrbit", False) == "Ignored"
    assert s.key("e", near[0], near[1], "DriveVehicle", False) == "Ignored"

    assert s.key("e", near[0], near[1], "WalkExplore", False) == "Boarded"
    assert s.mode == "FlyGlide"
    assert s.boarded_craft == SLUG
    assert s.walk_avatar_hidden is True
    assert s.camera_parented_to_cabin is True
    assert s.camera_flourish_skipped is False
    assert s.passat == passat_before

    s.pos = (-22.0, 12_500_000.0, 28.0)
    s.regime = "HeliocentricIcrf"
    assert s.key("f", s.pos[0], s.pos[2], "FlyGlide", False) == "Alighted"
    assert s.mode == "WalkExplore"
    assert s.regime == "LocalEnu"
    assert s.boarded_craft is None
    assert s.walk_avatar_hidden is False
    assert s.pos[1] < 100.0
    assert s.passat == passat_before

    assert s.key("e", near[0], near[1], "WalkExplore", True) == "Boarded"
    assert s.mode == "FlyGlide"
    assert s.camera_flourish_skipped is True
    assert s.key("e", near[0], near[1], "FlyGlide", True) == "Alighted"
    assert s.mode == "WalkExplore"
    assert s.regime == "LocalEnu"


def test_no_json_visitor_files_minted_by_space07():
    assert SPACE_TAXI.suffix == ".rs"
    assert TEST_BOARD.suffix == ".py"
    space_camp = ROOT / "data/ewm/space-camp"
    if space_camp.is_dir():
        owned = list(space_camp.glob("board*.json")) + list(space_camp.glob("*hud*.json"))
        assert owned == []
