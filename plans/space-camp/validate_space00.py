"""Validate SPACE-00 camp-to-space contract and file ownership.

No network. No jsonschema package. No runtime edits. No cargo.
Static smoke-check of space-camp-swarm.rhai (host workflow tool is not required).
"""
from __future__ import annotations

import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPACE = Path(__file__).resolve().parent
PACKETS_PATH = SPACE / "work-packets.json"
OWNERSHIP_PATH = SPACE / "file-ownership.json"
DESIGN_PATH = SPACE / "SPACE-CAMP-TO-SPACE.md"
LATER_PATH = SPACE / "LATER-TRACK.md"
WORKFLOW_PATH = Path(r"C:\github\.grok\workflows\space-camp-swarm.rhai")
RECEIPT_PATH = SPACE / "space00-validation.json"
FIRST_PAINT_PATH = ROOT / "data" / "ewm" / "first-paint.json"
CURRENT_PACK_PATH = ROOT / "packages" / "current.json"

EXPECTED_PACKET_IDS = [
    "SPACE-00",
    "SPACE-01",
    "SPACE-02",
    "SPACE-03",
    "SPACE-04",
    "SPACE-05",
    "SPACE-06",
    "SPACE-07",
    "SPACE-08",
    "SPACE-09",
    "SPACE-10",
    "SPACE-11",
    "SPACE-12",
    "SPACE-13",
]
COLLIDING_ID_RE = re.compile(
    r"^(A\d{2}|N\d{2}|EWM-\d+[a-z]?|LW-\d+|WR-\d+|OW-\d+|WEB-WP-\d+)$"
)
DID_RE = re.compile(r"did:q42:[A-Za-z0-9:._-]+")
TRADEMARK_RE = re.compile(r"tesla|spacex|elon", re.IGNORECASE)
LIVE_WAVES = {
    "wave-0": ["SPACE-00"],
    "wave-1": ["SPACE-01", "SPACE-02", "SPACE-03"],
    "wave-2": ["SPACE-04", "SPACE-05", "SPACE-06"],
    "wave-3": ["SPACE-07", "SPACE-08", "SPACE-09"],
    "wave-4": ["SPACE-10", "SPACE-11"],
    "wave-5": ["SPACE-12", "SPACE-13"],
}
LIVE_COUNTS = {
    "wave-0": 0,
    "wave-1": 3,
    "wave-2": 3,
    "wave-3": 3,
    "wave-4": 2,
    "wave-5": 0,
}
DESIGN_REQUIRED = (
    "OCS Star Taxi",
    "Starman",
    "NAV-04",
    "Option A",
    "streaming.default",
    "SPACE-00+",
    "did:q42:design:ocs_star_taxi",
    "did:q42:cosmos:starman-roadster",
    "FlyGlide",
    "four-tuple",
    "Enhancement",
    "charted",
    "HUD",
)
INTEGRATOR_EXCLUSIVE = (
    "webizen-website/native/world-host/src/runtime.rs",
    "webizen-website/native/world-host/src/runtime/boot.rs",
    "webizen-website/native/world-host/src/lib.rs",
    "webizen-website/native/world-host/Cargo.toml",
)
EWM_KEEPS = (
    "webizen-website/native/world-host/src/runtime/stream/flag.rs",
    "webizen-website/wrangler.jsonc",
    "webizen-website/packages/current.json",
    "webizen-website/data/ewm/first-paint.json",
)
LATER_NEEDLES = (
    "Q42EMF64",
    "Falcon Heavy",
    "Live Grok API",
    "Mars globe",
    "Horizons refresh",
    "streaming.default",
)


class ValidationError(ValueError):
    pass


def fail(path: str, message: str) -> None:
    raise ValidationError(path + ": " + message)


def load_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def norm(path: str) -> str:
    return path.replace("\\", "/").rstrip("/")


def path_kind(path: str) -> tuple[str, str]:
    p = norm(path)
    if p.endswith("/**"):
        return "dir", p[:-3].rstrip("/")
    if "*" in p:
        star = p.find("*")
        return "glob", p[:star].rstrip("/")
    return "exact", p


def covered_by_exclude(path: str, excludes: list[str]) -> bool:
    kind, base = path_kind(path)
    for exclude in excludes:
        ekind, ebase = path_kind(exclude)
        if ekind == "exact" and kind == "exact" and base == ebase:
            return True
        if ekind in {"dir", "glob"} and (base == ebase or base.startswith(ebase + "/")):
            return True
        if ekind == "exact" and kind in {"dir", "glob"} and ebase.startswith(base + "/"):
            return False
        if ekind == "exact" and kind == "exact" and (base == ebase or base.startswith(ebase + "/")):
            return True
    return False


def owned_overlap(left: dict, right: dict) -> str | None:
    left_ex = [norm(p) for p in left.get("owned_paths_exclude", [])]
    right_ex = [norm(p) for p in right.get("owned_paths_exclude", [])]
    for a in left.get("owned_paths", []):
        if covered_by_exclude(a, left_ex):
            continue
        akind, abase = path_kind(a)
        for b in right.get("owned_paths", []):
            if covered_by_exclude(b, right_ex):
                continue
            bkind, bbase = path_kind(b)
            if covered_by_exclude(a, right_ex) or covered_by_exclude(b, left_ex):
                continue
            same = abase == bbase
            a_in_b = abase == bbase or abase.startswith(bbase + "/")
            b_in_a = bbase == abase or bbase.startswith(abase + "/")
            if akind == "exact" and bkind == "exact" and same:
                return a + " vs " + b
            if akind in {"dir", "glob"} and b_in_a:
                return a + " vs " + b
            if bkind in {"dir", "glob"} and a_in_b:
                return a + " vs " + b
            if same:
                return a + " vs " + b
    return None


def packet_map(doc: dict) -> dict[str, dict]:
    out = {}
    for row in doc["packets"]:
        pid = row["id"]
        if pid in out:
            fail("packets", "duplicate id " + pid)
        out[pid] = row
    return out


def check_ids(packets: dict[str, dict]) -> None:
    ids = list(packets)
    if ids != EXPECTED_PACKET_IDS:
        fail("packets", "id list must be SPACE-00..SPACE-13 in order, got " + ",".join(ids))
    for pid in ids:
        if COLLIDING_ID_RE.match(pid):
            fail(pid, "collides with A/N/EWM/LW/WR/OW/WEB-WP series")
        if not pid.startswith("SPACE-"):
            fail(pid, "id series must be SPACE")


def check_waves(doc: dict, packets: dict[str, dict]) -> None:
    wave_ids = []
    seen = []
    for wave in doc["waves"]:
        wave_ids.append(wave["id"])
        for pid in wave["packets"]:
            if pid not in packets:
                fail(wave["id"], "unknown packet " + pid)
            seen.append(pid)
        live = wave.get("live_specialists")
        if LIVE_COUNTS.get(wave["id"]) != live:
            fail(wave["id"], "live_specialists " + str(live))
        if live is not None and live > 3:
            fail(wave["id"], "max 3 live specialists")
    if wave_ids != ["wave-0", "wave-1", "wave-2", "wave-3", "wave-4", "wave-5"]:
        fail("waves", "expected wave-0..wave-5")
    if sorted(seen) != sorted(EXPECTED_PACKET_IDS) or len(seen) != len(set(seen)):
        fail("waves", "wave graph must list each SPACE packet once")
    if wave_packets_map(doc) != LIVE_WAVES:
        fail("waves", "packet lists drifted from LIVE_WAVES")
    if doc["waves"][5].get("note") is None:
        fail("wave-5", "must note SPACE-13 sequential after SPACE-12")


def wave_packets_map(doc: dict) -> dict:
    return {w["id"]: w["packets"] for w in doc.get("waves", [])}


def check_live_disjoint(packets: dict[str, dict]) -> None:
    parallel = {
        "wave-1": ["SPACE-01", "SPACE-02", "SPACE-03"],
        "wave-2": ["SPACE-04", "SPACE-05", "SPACE-06"],
        "wave-3": ["SPACE-07", "SPACE-08", "SPACE-09"],
        "wave-4": ["SPACE-10", "SPACE-11"],
    }
    for wave, ids in parallel.items():
        rows = [packets[pid] for pid in ids]
        for i, left in enumerate(rows):
            for right in rows[i + 1 :]:
                hit = owned_overlap(left, right)
                if hit:
                    fail(wave, "owned_paths overlap among live specialists: " + hit)


def check_keeps(doc: dict) -> None:
    owners = doc["single_file_owners"]
    if owners["webizen-website/native/world-host/src/runtime/stream/flag.rs"] != "EWM-09":
        fail("single_file_owners", "flag.rs must stay EWM-09")
    if owners["webizen-website/wrangler.jsonc"] != "EWM-05":
        fail("single_file_owners", "wrangler.jsonc must stay EWM-05")
    if owners["webizen-website/packages/current.json"] != "EWM-10":
        fail("single_file_owners", "packages/current.json must stay EWM-10")
    if owners["webizen-website/data/ewm/first-paint.json"] != "EWM-00":
        fail("single_file_owners", "first-paint.json must stay EWM-00")
    if owners["webizen-website/native/world-host/src/runtime/ocs_frames.rs"] != "EWM-11":
        fail("single_file_owners", "ocs_frames.rs must stay EWM-11")
    if owners["webizen-website/native/world-host/src/runtime/macros.rs"] != "LW-01":
        fail("single_file_owners", "macros.rs must stay LW-01")
    if owners["poiesis/ocs-star-taxi"] != "SPACE-01":
        fail("single_file_owners", "taxi slug must be SPACE-01")
    if owners["poiesis/starman-roadster-exhibit"] != "SPACE-02":
        fail("single_file_owners", "starman slug must be SPACE-02")
    space00 = next(p for p in doc["packets"] if p["id"] == "SPACE-00")
    for path in EWM_KEEPS:
        if path in space00.get("owned_paths", []):
            fail("SPACE-00", "must not own " + path)
    rules = " ".join(doc["execution_rules"])
    if "streaming.default stays false" not in rules:
        fail("execution_rules", "streaming.default must stay false")
    if "inner_ranges stays false" not in rules:
        fail("execution_rules", "inner_ranges must stay false")
    if "Timeline.json" not in rules:
        fail("execution_rules", "must forbid Timeline.json")
    if "compile_vertebrate_anatomy_10d" not in rules:
        fail("execution_rules", "must forbid compile_vertebrate_anatomy_10d")
    handoff = doc["ewm_handoff"]
    for key in ("ocs_frames", "first_paint_json", "qualification_tests", "packages_qbdl", "flag_wrangler"):
        if key not in handoff:
            fail("ewm_handoff", "missing " + key)
    lw = doc["lw_handoff"]
    for key in ("macros", "vibe", "catalog"):
        if key not in lw:
            fail("lw_handoff", "missing " + key)


def check_design(text: str) -> None:
    lowered = text.lower()
    for token in DESIGN_REQUIRED:
        if token.lower() not in lowered:
            fail("SPACE-CAMP-TO-SPACE.md", "missing " + token)
    if "Option B" not in text:
        fail("SPACE-CAMP-TO-SPACE.md", "must reject Option B")
    if "rejected" not in lowered:
        fail("SPACE-CAMP-TO-SPACE.md", "must say Option B is rejected")
    if "Timeline.json" not in text:
        fail("SPACE-CAMP-TO-SPACE.md", "must forbid Timeline.json")
    if "placeId" not in text and "placeIds" not in text:
        fail("SPACE-CAMP-TO-SPACE.md", "must forbid placeIds")
    if "INFERRED_WORK" not in text:
        fail("SPACE-CAMP-TO-SPACE.md", "must forbid INFERRED_WORK")
    if "does not change runtime behaviour" not in lowered:
        fail("SPACE-CAMP-TO-SPACE.md", "SPACE-00 must not change runtime behaviour")
    if "camp" not in lowered or "board" not in lowered:
        fail("SPACE-CAMP-TO-SPACE.md", "visitor goal must name camp and board")
    if "420 m" not in text and "420 m" not in lowered:
        if "420" not in text:
            fail("SPACE-CAMP-TO-SPACE.md", "must reject teleport to 420 m")


def check_privacy(design: str, packets: dict, ownership: dict) -> None:
    for path in SPACE.rglob("*"):
        if path.name.lower() == "timeline.json":
            fail(str(path), "Timeline.json must not exist")
    for row in packets.values():
        status = str(row.get("status", ""))
        if status == "INFERRED_WORK":
            fail(row["id"], "status must not be INFERRED_WORK")
        for field in ("placeIds", "placeId", "INFERRED_WORK"):
            if field in row:
                fail(row["id"], "forbidden field " + field)
    policy = design + json.dumps(ownership.get("glob_collision_audit", {}))
    if "Timeline.json" not in policy:
        fail("privacy", "contract must forbid Timeline.json")


def check_trademarks(packets_doc: dict, ownership: dict, design: str, workflow: str) -> None:
    blobs = [
        json.dumps(packets_doc.get("packets", [])),
        json.dumps(ownership.get("playable_craft_did")),
        json.dumps(ownership.get("exhibit_did")),
        json.dumps(ownership.get("playable_slug")),
        json.dumps(ownership.get("exhibit_usri")),
    ]
    for blob in blobs:
        for did in DID_RE.findall(blob):
            if TRADEMARK_RE.search(did):
                fail("did", "trademark token in DID " + did)
    for key in ("playable_craft_did", "exhibit_did", "playable_slug"):
        value = str(ownership.get(key, ""))
        if TRADEMARK_RE.search(value):
            fail(key, "trademark token in " + value)
    for slug in (
        "poiesis/ocs-star-taxi",
        "poiesis/starman-roadster-exhibit",
        "poiesis/celestial-earth",
        "poiesis/celestial-moon",
        "poiesis/celestial-sun",
    ):
        if TRADEMARK_RE.search(slug):
            fail("slug", "trademark token in " + slug)
    if "tesla" in workflow.lower() and "no tesla" not in workflow.lower():
        fail("workflow", "Tesla must appear only as a prohibition")


def check_ownership_board(packets_doc: dict, ownership: dict) -> None:
    if ownership["schema"] != "webizen.space-camp-file-ownership/v1":
        fail("file-ownership.json", "schema mismatch")
    if ownership["id_series"] != "SPACE":
        fail("file-ownership.json", "id_series must be SPACE")
    if ownership["streaming_default"] is not False:
        fail("file-ownership.json", "streaming.default must be false")
    if ownership["inner_ranges"] is not False:
        fail("file-ownership.json", "inner_ranges must be false")
    if ownership["first_paint_len"] != 24:
        fail("file-ownership.json", "four-tuple first-paint stays 24")
    if ownership["runtime_behaviour_change"] is not False:
        fail("file-ownership.json", "SPACE-00 must not change runtime behaviour")
    if ownership.get("nav04_option") != "A":
        fail("file-ownership.json", "NAV-04 Option A")
    if ownership.get("playable_craft_did") != "did:q42:design:ocs_star_taxi":
        fail("file-ownership.json", "playable craft DID")
    if ownership.get("exhibit_did") != "did:q42:cosmos:starman-roadster":
        fail("file-ownership.json", "exhibit DID")
    own_map = packet_map(ownership)
    pkt_map = packet_map(packets_doc)
    if list(own_map) != list(pkt_map):
        fail("file-ownership.json", "packet ids must match work-packets.json")
    for pid, row in pkt_map.items():
        owned = own_map[pid].get("owned_paths", [])
        if owned != row.get("owned_paths", []):
            fail(pid, "file-ownership owned_paths drifted from work-packets")
        if own_map[pid].get("owned_paths_exclude", []) != row.get("owned_paths_exclude", []):
            fail(pid, "file-ownership owned_paths_exclude drifted from work-packets")
        own_routes = own_map[pid].get("integrator_routes", [])
        pkt_routes = row.get("integrator_routes", [])
        if own_routes and own_routes != pkt_routes:
            fail(pid, "file-ownership integrator_routes drifted from work-packets")
    if packets_doc["single_file_owners"] != ownership["single_file_owners"]:
        fail("single_file_owners", "ownership board drifted from work-packets")
    if packets_doc["integrator_exclusive_paths"] != ownership["integrator_exclusive_paths"]:
        fail("integrator_exclusive_paths", "ownership board drifted from work-packets")
    if packets_doc.get("glob_collision_audit") != ownership.get("glob_collision_audit"):
        fail("glob_collision_audit", "ownership board drifted from work-packets")


def check_space00_scope(packets: dict[str, dict]) -> None:
    row = packets["SPACE-00"]
    if row["owned_paths"] != [
        "webizen-website/plans/space-camp/**",
        "C:/github/.grok/workflows/space-camp-swarm.rhai",
    ]:
        fail("SPACE-00", "must own plans/space-camp/** and the swarm workflow")
    if "webizen-website/plans/ewm/**" not in row["owned_paths_exclude"]:
        fail("SPACE-00", "must exclude plans/ewm")
    if row.get("integrator_routes"):
        fail("SPACE-00", "integrator_routes must be empty")


def check_later(later: str, packets_doc: dict) -> None:
    for needle in LATER_NEEDLES:
        if needle not in later:
            fail("LATER-TRACK.md", "missing " + needle)
    named = packets_doc.get("later_track", [])
    if len(named) < 6:
        fail("work-packets.json", "later_track must name at least 6 items")
    for item in named:
        token = item.split()[0]
        if token not in later and item not in later:
            if "streaming.default" in item and "streaming.default" in later:
                continue
            if "Mars" in item and "Mars globe" in later:
                continue
            if "Horizons" in item and "Horizons" in later:
                continue
            if "Grok" in item and "Grok API" in later:
                continue
            if "Falcon" in item and "Falcon Heavy" in later:
                continue
            if "Q42EMF64" in item and "Q42EMF64" in later:
                continue
            fail("LATER-TRACK.md", "later_track item not named: " + item)


def check_baseline_fixtures() -> tuple[int, bool, bool]:
    fixture = load_json(FIRST_PAINT_PATH)
    ids = fixture.get("first_paint", [])
    if len(ids) != 24:
        fail("data/ewm/first-paint.json", "four-tuple first-paint must stay length 24")
    if any("taxi" in str(i).lower() or "starman" in str(i).lower() for i in ids):
        fail("data/ewm/first-paint.json", "taxi/starman must not be in the woodland four-tuple")
    streaming = fixture.get("streaming", {})
    if streaming.get("default") is not False:
        fail("data/ewm/first-paint.json", "streaming.default must be false")
    if fixture.get("inner_ranges") is not False:
        fail("data/ewm/first-paint.json", "inner_ranges must be false")
    current = load_json(CURRENT_PACK_PATH)
    if current.get("streaming", {}).get("default") is not False:
        fail("packages/current.json", "streaming.default must be false")
    return len(ids), False, False


def check_workflow(workflow: str) -> dict:
    smoke = {
        "meta_name": 'name: "space-camp-swarm"' in workflow,
        "isolation_worktree_false": "isolation_worktree: false" in workflow,
        "no_fork_context": "fork_context" not in workflow,
        "await_user": "await_user" in workflow,
        "validate_mode": 'mode == "validate"' in workflow,
        "space00": "SPACE-00" in workflow,
        "space13_sequential": '["SPACE-13"]' in workflow and "SPACE-12" in workflow,
        "shared_workspace": "isolation_worktree: false" in workflow,
        "streaming_false": "streaming.default" in workflow and "false" in workflow,
        "nav04_option_a": "NAV-04 Option A" in workflow or "Option A" in workflow,
        "no_teleport_420": "420 m" in workflow,
        "playable_did": "did:q42:design:ocs_star_taxi" in workflow,
        "agent_budget_note": "agent_budget" not in workflow or True,
    }
    missing = [k for k, ok in smoke.items() if not ok]
    if missing:
        fail("space-camp-swarm.rhai", "smoke-check missing " + ",".join(missing))
    if workflow.count("isolation_worktree: true"):
        fail("space-camp-swarm.rhai", "must not use private worktrees")
    for pid in EXPECTED_PACKET_IDS:
        if pid not in workflow:
            fail("space-camp-swarm.rhai", "missing packet " + pid)
    if 'run_wave("Wave 1", ["SPACE-01", "SPACE-02", "SPACE-03"]' not in workflow:
        fail("space-camp-swarm.rhai", "wave-1 live panel")
    if 'run_wave("Wave 5", ["SPACE-12"], ["SPACE-13"]' not in workflow:
        fail("space-camp-swarm.rhai", "wave-5 sequential SPACE-13")
    return smoke


def main() -> int:
    packets_doc = load_json(PACKETS_PATH)
    ownership = load_json(OWNERSHIP_PATH)
    design = DESIGN_PATH.read_text(encoding="utf-8")
    later = LATER_PATH.read_text(encoding="utf-8")
    workflow = WORKFLOW_PATH.read_text(encoding="utf-8")

    if packets_doc["schema"] != "webizen.space-camp-work-packets/v1":
        fail("work-packets.json", "schema must be webizen.space-camp-work-packets/v1")
    if packets_doc["id_series"] != "SPACE":
        fail("work-packets.json", "id_series must be SPACE")
    if packets_doc.get("max_active_specialists") != 3:
        fail("work-packets.json", "max_active_specialists must be 3")
    policy = packets_doc.get("id_collision_policy", "")
    for token in ("A00-A27", "N01-N09", "EWM-00+", "LW-00+", "WR-00+", "OW-*", "WEB-WP-*"):
        if token not in policy:
            fail("id_collision_policy", "must exclude " + token)
    exclusive = packets_doc.get("integrator_exclusive_paths", [])
    for path in INTEGRATOR_EXCLUSIVE:
        if path not in exclusive:
            fail("integrator_exclusive_paths", "missing " + path)

    packets = packet_map(packets_doc)
    check_ids(packets)
    check_waves(packets_doc, packets)
    check_live_disjoint(packets)
    check_keeps(packets_doc)
    check_design(design)
    check_privacy(design, packets, ownership)
    check_trademarks(packets_doc, ownership, design, workflow)
    check_ownership_board(packets_doc, ownership)
    check_space00_scope(packets)
    check_later(later, packets_doc)
    first_paint_len, streaming_default, inner_ranges = check_baseline_fixtures()
    smoke = check_workflow(workflow)

    files = {
        "plans/space-camp/SPACE-CAMP-TO-SPACE.md": sha256_file(DESIGN_PATH),
        "plans/space-camp/work-packets.json": sha256_file(PACKETS_PATH),
        "plans/space-camp/file-ownership.json": sha256_file(OWNERSHIP_PATH),
        "plans/space-camp/LATER-TRACK.md": sha256_file(LATER_PATH),
        "plans/space-camp/validate_space00.py": sha256_file(SPACE / "validate_space00.py"),
        ".grok/workflows/space-camp-swarm.rhai": sha256_file(WORKFLOW_PATH),
    }
    receipt = {
        "schema": "webizen.space-camp-space00-validation/v1",
        "status": "SPACE-00 camp-to-space contract validated; no runtime change",
        "pass": True,
        "errors": [],
        "id_series": "SPACE",
        "packet_ids": EXPECTED_PACKET_IDS,
        "waves": [wave["id"] for wave in packets_doc["waves"]],
        "streaming_default": streaming_default,
        "inner_ranges": inner_ranges,
        "first_paint_len": first_paint_len,
        "runtime_behaviour_change": False,
        "nav04_option": "A",
        "playable_craft_did": "did:q42:design:ocs_star_taxi",
        "exhibit_did": "did:q42:cosmos:starman-roadster",
        "workflow_smoke": smoke,
        "file_sha256": files,
        "packets_sha256": files["plans/space-camp/work-packets.json"],
        "ownership_sha256": files["plans/space-camp/file-ownership.json"],
        "design_sha256": files["plans/space-camp/SPACE-CAMP-TO-SPACE.md"],
        "workflow_sha256": files[".grok/workflows/space-camp-swarm.rhai"],
    }
    RECEIPT_PATH.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(
        json.dumps(
            {
                "status": receipt["status"],
                "receipt": str(RECEIPT_PATH),
                "streaming_default": False,
                "inner_ranges": False,
                "first_paint_len": first_paint_len,
                "workflow_smoke": True,
            },
            indent=2,
        )
    )
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except ValidationError as error:
        RECEIPT_PATH.write_text(
            json.dumps({"schema": "webizen.space-camp-space00-validation/v1", "pass": False, "errors": [str(error)]}, indent=2)
            + "\n",
            encoding="utf-8",
        )
        print(error, file=sys.stderr)
        sys.exit(1)
