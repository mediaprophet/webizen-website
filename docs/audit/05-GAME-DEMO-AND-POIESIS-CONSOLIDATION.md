# 05 — Folding `C:\github\poiesis\game-demo` & `C:\github\poiesis\*` Into `webizen-website`

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

---

## Executive Summary

The repository [`C:\github\poiesis\game-demo`](file:///c:/github/poiesis/game-demo/README.md) (*"Maslows Challenge — Rolling Commons"*) was built as an earlier WASM/WebGPU prototype of the touring, workshop, and community-grounds civics experience, while [`C:\github\poiesis\*`](file:///c:/github/poiesis) contains **17 standalone high-grade made-world asset repositories** (`qualia-poiesis`).

Right now, both `game-demo` and `webizen-website` suffer from a split-brain problem:
1. **`game-demo` looks and plays poorly as a standalone app** because almost all of its 578 `.10d` scene objects in [`crates/rolling-commons-shell/src/`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/lib.rs) are procedurally stacked out of crude `Primitive::Box`, `Cylinder`, and `Sphere` blockouts, its road in [`talbingo_scenes.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/talbingo_scenes.rs#L10-L33) is a **28-metre-long clamped ribbon** (`x = -5.65..22.15 m`), and its UI is split across two disconnected pages (`game.html` for an abstract RTS grid and `talbingo.html` for 6 tiny `64 m × 44 m` diorama boxes).
2. **Yet `game-demo` and `C:\github\poiesis\*` contain essential working systems and 13 high-grade made-world assets that were never folded into `webizen-website`!**
   - Specifically, `game-demo` **actually solves the vehicle and wheel skeletal animation problem** (`DRV-01`) via [`QualiaPortal::set_scene_actor_root`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/drive_session.rs#L351-L361) and [`set_scene_joint_delta`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/vehicle_animation.rs#L186-L246).
   - It implements **4 selectable touring rigs** with articulated trailer hitches, **VibeScript thermal/mechanical/hazard/mirror simulation** ([`drive-simulation.vibe`](file:///c:/github/poiesis/game-demo/web/fixtures/drive-simulation.vibe)), **workshop maintenance & roadworthiness** ([`rig_workshop.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/rig_workshop.rs)), and **SHACL-gated cooperative civics scenarios** ([`campaign_simulation.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/campaign_simulation.rs), [`character_simulation.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/character_simulation.rs), [`community-grounds-v1.json`](file:///c:/github/poiesis/game-demo/web/fixtures/scenarios/community-grounds-v1.json)).
   - Meanwhile, **13 of the 17 standalone `C:\github\poiesis\<thing-slug>` repositories are completely unreferenced in `webizen-website`**, and neither [`tooling/world_server.py`](file:///c:/github/webizen-website/tooling/world_server.py) nor [`tooling/build_pages.py`](file:///c:/github/webizen-website/tooling/build_pages.py) mounts `/poiesis/`!

This document gives Grok the complete technical blueprint to fold `game-demo` and all 17 `poiesis/*` asset repositories into `webizen-website`, discarding `game-demo`'s low-poly primitive blockouts while upgrading and integrating every one of its functional systems.

---

## Issue `GAM-01`: Why `poiesis/game-demo` Looks Terrible (And What Must NOT Be Copied Over)

Before folding `game-demo` into `webizen-website`, note the three architectural defects in `game-demo` that must be **replaced** by `webizen-website` + `ecopunk` + `poiesis/*` high-grade assets rather than copied:

1. **Primitive Box/Cylinder Soup in `rolling-commons-shell`**:
   - In [`talbingo_scenes.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/talbingo_scenes.rs#L215-L305), the human bushwalker is literally compiled at runtime from 8 flat-colored primitives: a cylinder hat brim (`walker-hat-brim`), cylinder hat crown (`walker-hat-crown`), sphere head (`walker-head`), cylinder coat (`walker-coat`), cylinder legs (`walker-legs`), two box boots (`walker-boot-left`, `walker-boot-right`), and a cylinder staff (`walker-staff`) bound to a 1-joint translation motor (`rc:rig/talbingo-walker`).
   - Similarly, [`vehicles.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/vehicles.rs), [`fauna.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/fauna.rs), [`flora.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/flora.rs), [`camp_home.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/camp_home.rs), and [`workshop.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/workshop.rs) synthesize blockout `.10d` primitives on the fly.
   - **Rule for Grok**: Never use `game-demo`'s runtime primitive-box mesh generators (`vehicles.rs`, `fauna.rs`, `flora.rs`, `talbingo_scenes.rs` bushwalker). Always load the sealed Holographic 10D v2 (`HOLO` `0x0306` + `MAT1`/`MAT4` PBR) `.10d` and `.hmc` packages from `C:\github\poiesis\<thing-slug>\dist\` and `C:\github\eco-intent\<species-slug>\dist\`.
2. **The 28-Metre Clamped Road Ribbon (`x = -5.65..22.15 m`)**:
   - In [`talbingo_scenes.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/talbingo_scenes.rs#L10-L33) (`road_points`) and [`web/fixtures/drive-simulation.vibe`](file:///c:/github/poiesis/game-demo/web/fixtures/drive-simulation.vibe#L119-L125), `game-demo`'s road is a `1.62 m`-wide ribbon spanning only `x = -5.8 m` to `x = 22.3 m` (~28 metres total!), where driving stops dead at `at_end = crossing_x <= -5.65 || crossing_x >= 22.15`.
   - **Rule for Grok**: Replace `game-demo`'s 28-metre `crossing_x` coordinate clamp with `ecopunk`'s continuous multi-kilometer `HermiteCorridorSegment` arc-length coordinate $s \in [0, L_{\text{corridor}}]$ and 3D world pose $(x, y, z, \psi)$ (see [`06-ECOPUNK-ROADS-PHYSICS-AND-ASSET-UPGRADE.md`](file:///c:/github/webizen-website/docs/audit/06-ECOPUNK-ROADS-PHYSICS-AND-ASSET-UPGRADE.md)).
3. **Disconnected 2-HTML App Split (`game.html` vs `talbingo.html`) & 6 Isolated `64 m × 44 m` Dioramas**:
   - `game-demo` splits its experience across `game.html` (Kestrel Flats / Saltwind Reach RTS overview) and `talbingo.html` (6 isolated `64 m × 44 m` campsite boxes: The Pines `site=0`, Humes Crossing `site=1`, Jounama Creek `site=2`, Yarrangobilly Village `site=3`, O'Hares Rest Area `site=4`, Three Mile Dam `site=5`).
   - **Rule for Grok**: Unify all sites as continuous regional destinations along the connected road corridor inside `webizen-website`'s single `QualiaPortal` canvas.

---

## Issue `GAM-02`: 13 of the 17 Standalone Made-World Repositories in `C:\github\poiesis\*` Are Missing From `webizen-website`

Every standalone made-world repository in `C:\github\poiesis\<thing-slug>` already contains a complete, sealed Holographic 10D v2 asset distribution under `dist/`:
- `dist/<slug>-pbr.10d` (Master PBR + `HOLO` `0x0306` container)
- `dist/lods/<slug>-streaming-{high,mid,low,impostor}.10d` (4 streaming LOD tiers)
- `dist/<slug>-field.emf` & `dist/<slug>-material.m64`
- `dist/artefact.q42` (Sealed 48-byte `NQuin48` semantic ontology vault)
- `dist/<slug>.hmc` (Complete HMC package)

### Audit of All 17 `C:\github\poiesis\*` Repositories Against `webizen-website`

| # | Repository (`C:\github\poiesis\<slug>`) | Category / Role | Status in `webizen-website` | Where It Must Be Wired in `webizen-website` |
|---|---|---|---|---|
| 1 | [`camp-route-marker`](file:///c:/github/poiesis/camp-route-marker/manifest.q42.yaml) | Wayfinding / Route Marker Post | **MISSING** | Along the catchment approach road, trailheads, and campsite turnoffs |
| 2 | [`commons-rig-workshop`](file:///c:/github/poiesis/commons-rig-workshop/manifest.q42.yaml) | Touring Rig Maintenance & Repair Workshop | **MISSING** | `made-workyard` (`[-18.8, 30.8]`) & Cotter Workshop node (powers the `workshop-repair` civics scenario & rig servicing) |
| 3 | [`community-civic-hall`](file:///c:/github/poiesis/community-civic-hall/manifest.q42.yaml) | Timber & Stone Community Hall | Present (`community-civic-hall-*`) | Upgrade from legacy split sub-parts in `assets/models/` to full PBR + `.q42` package |
| 4 | [`community-grounds-growing-station`](file:///c:/github/poiesis/community-grounds-growing-station/manifest.q42.yaml) | Nursery & Permaculture Growing Station | Present (`community-grounds-growing-station-*`) | Bind to the `fruit-harvest` and `shared-meal` civics scenarios |
| 5 | [`community-mesh-comms-mast`](file:///c:/github/poiesis/community-mesh-comms-mast/manifest.q42.yaml) | Off-Grid Mesh Telemetry & Solar Comms Mast | Present (`community-mesh-comms-mast-*`) | Bind to `community-mesh` place (`[-19.8, 25.0]`) and telemetry HUD |
| 6 | [`cotter-picnic-shelter`](file:///c:/github/poiesis/cotter-picnic-shelter/manifest.q42.yaml) | Riverbend Timber Picnic Shelter | **MISSING** | Place at `campsite-clearing` (`[-22.0, 28.0]`) and Cotter Reserve day-use area (`shared-meal` & `community-conversation` scenarios) |
| 7 | [`cotter-road-corridor`](file:///c:/github/poiesis/cotter-road-corridor/manifest.q42.yaml) | Engineered Road Corridor Asset Package | **MISSING** | Currently only copied into `/cotter/assets/models/`; **missing from main `/` catchment scene** (causes `DRV-04`) |
| 8 | [`electric-canal-narrowboat`](file:///c:/github/poiesis/electric-canal-narrowboat/manifest.q42.yaml) | Solar-Electric Reservoir & Canal Narrowboat | **MISSING** | Moor at the river/reservoir jetty (`river-jetty` / Talbingo Reservoir / Cotter Dam landing) as the waterborne trade & survey vessel from `game-demo` |
| 9 | [`farmers-market-harvest-stall`](file:///c:/github/poiesis/farmers-market-harvest-stall/manifest.q42.yaml) | Cooperative Produce & Harvest Market Stall | **MISSING** | Place adjacent to `community-civic-hall` & `community-grounds-growing-station` (powers the `fruit-harvest` and cooperative exchange scenario) |
| 10 | [`foldout-camp-shelter-trailer`](file:///c:/github/poiesis/foldout-camp-shelter-trailer/manifest.q42.yaml) | Articulated Fold-Out Camp Shelter Trailer | **MISSING** | Towable trailer for Rig 1 (`rover-field-utility-4wd` + trailer) and deployed campsite shelter |
| 11 | [`offgrid-solar-battery-station`](file:///c:/github/poiesis/offgrid-solar-battery-station/manifest.q42.yaml) | Community Microgrid Solar & Battery Bank | **MISSING** | Place at `made-workyard` / `community-mesh` to power the off-grid camp & workshop energy telemetry |
| 12 | [`rover-field-utility-4wd`](file:///c:/github/poiesis/rover-field-utility-4wd/manifest.q42.yaml) | 4WD Field Research & Towing Utility Vehicle | **MISSING** | Primary drivable 4WD vehicle (Rig 1 & Rig 3) — replaces static decorative car placements! |
| 13 | [`station-wagon-field-car`](file:///c:/github/poiesis/station-wagon-field-car/manifest.q42.yaml) | Touring Station Wagon Field Car | **MISSING** | Drivable touring wagon (Rig 2, paired with `vintage-windup-camper` / `foldout-camp-shelter-trailer`) |
| 14 | [`timber-storage-barn`](file:///c:/github/poiesis/timber-storage-barn/manifest.q42.yaml) | Community Timber & Equipment Storage Barn | Present (`timber-storage-barn-*`) | Connect to `housekeeping-practice` and materials inventory |
| 15 | [`timber-truss-footbridge`](file:///c:/github/poiesis/timber-truss-footbridge/manifest.q42.yaml) | Creek Crossing Timber Truss Footbridge | **MISSING** | Referenced in [`terrain-manifest.json`](file:///c:/github/webizen-website/assets/Catchment/terrain-manifest.json#L28) (`timber-truss-footbridge` at `[0.0, 2.38, -2.0]`), **but its `.10d` is missing from `scene-manifest.json`!** |
| 16 | [`touring-campervan`](file:///c:/github/poiesis/touring-campervan/manifest.q42.yaml) | Drivable High-Roof Touring Campervan | **MISSING** | Drivable Campervan (Rig 0) — replaces the static unrigged campervan at the clearing |
| 17 | [`windpump-water-tank-tower`](file:///c:/github/poiesis/windpump-water-tank-tower/manifest.q42.yaml) | Galvanized Windpump & Elevated Water Tank | **MISSING** | Place beside `community-grounds-growing-station` & `made-workyard` for catchment water storage |

### Exact Fix Instructions for `GAM-02`
1. **Mount `/poiesis/` in [`tooling/world_server.py`](file:///c:/github/webizen-website/tooling/world_server.py) and [`tooling/build_pages.py`](file:///c:/github/webizen-website/tooling/build_pages.py)**:
   - In [`tooling/world_server.py`](file:///c:/github/webizen-website/tooling/world_server.py#L22-L26), add `POIESIS_ROOT = Path("C:/github/poiesis")` alongside `ECO_INTENT_ROOT`, and serve `/poiesis/<slug>/dist/...` directly from `C:/github/poiesis/<slug>/dist/...`.
   - In [`tooling/build_pages.py`](file:///c:/github/webizen-website/tooling/build_pages.py), copy each `C:/github/poiesis/<slug>/dist/` (including `*-pbr.10d`, `lods/*.10d`, `artefact.q42`, and `*.hmc`) into `_site/poiesis/<slug>/dist/`.
   - In [`native/world-host/src/io.rs`](file:///c:/github/webizen-website/native/world-host/src/io.rs#L170-L207) (`local_mirror_for_github_raw`), map `https://raw.githubusercontent.com/qualia-poiesis/<slug>/main/dist/<rest>` to `/poiesis/<slug>/dist/<rest>`.
2. **Add All 17 `poiesis` Made-World Packages to [`assets/Catchment/scene-manifest.json`](file:///c:/github/webizen-website/assets/Catchment/scene-manifest.json) and [`assets/Catchment/world-manifest.json`](file:///c:/github/webizen-website/assets/Catchment/world-manifest.json)**:
   - Wire every repository's `dist/<slug>-pbr.10d`, `dist/lods/<slug>-streaming-*.10d`, and `dist/artefact.q42` so that clicking any building, vehicle, bridge, solar station, windpump, or market stall in the 3D world inspects its real `.q42` provenance and triggers its civics affordances.

---

## Issue `GAM-03`: Fold `game-demo`'s Working PGA Motor Vehicle & Trailer Rigging Into `webizen-website`

### How `game-demo` Solved Live Vehicle, Wheel & Trailer Animation
While `webizen-website` computes vehicle physics in [`native/world-host/src/vehicle.rs`](file:///c:/github/webizen-website/native/world-host/src/vehicle.rs) and throws the transform away (`DRV-01`), `game-demo` has a clean, working PGA `Motor` binding in:
- [`crates/rolling-commons-shell/src/drive_session.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/drive_session.rs#L335-L437) (`apply_talbingo_drive_Fact_pose`)
- [`crates/rolling-commons-shell/src/vehicle_animation.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/vehicle_animation.rs#L162-L255) (`apply_vehicle_rig_kinematics` & `apply_talbingo_walker_pose`)

Specifically, in [`drive_session.rs:350-416`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/drive_session.rs#L350-L416):
```rust
let root = Motor::from_translation(world_x, world_y, world_z).mul(&heading).mul(&pitch_roll);
let _ = portal.inner.set_scene_actor_root(group, root);
let _ = portal.inner.set_scene_joint_delta(group, "root", Motor::identity());
if spec.has_trailer {
    let hitch = Motor::from_axis_angle([0.0, 0.0, 1.0], hitch_yaw_rad);
    let _ = portal.inner.set_scene_joint_delta(group, "trailer-hitch", hitch);
}
for (idx, joint) in spec.wheel_joints.iter().enumerate() {
    let travel = self.rig_kinematics.suspension_travel_m[idx % 4] + bounce;
    let spin = Motor::from_axis_angle([0.0, 1.0, 0.0], -self.rig_kinematics.wheel_spin_rad);
    let steer = if idx < 2 {
        Motor::from_axis_angle([0.0, 0.0, 1.0], self.rig_kinematics.steer_angle_rad)
    } else {
        Motor::identity()
    };
    let delta = Motor::from_translation(0.0, travel, 0.0).mul(&steer).mul(&spin);
    let _ = portal.inner.set_scene_joint_delta(group, joint, delta);
}
```

### Exact Fix Instructions for `GAM-03`
1. **Port the 4 Selectable Touring Rigs from `game-demo` into `webizen-website` Using the Real `C:\github\poiesis\*` PBR Assets**:
   - **Rig 0 (`touring-campervan`)**: [`C:\github\poiesis\touring-campervan\dist\touring-campervan-pbr.10d`](file:///c:/github/poiesis/touring-campervan)
   - **Rig 1 (`4wd-caravan`)**: [`C:\github\poiesis\rover-field-utility-4wd`](file:///c:/github/poiesis/rover-field-utility-4wd) towing [`C:\github\poiesis\foldout-camp-shelter-trailer`](file:///c:/github/poiesis/foldout-camp-shelter-trailer) via `"trailer-hitch"` joint
   - **Rig 2 (`car-camper`)**: [`C:\github\poiesis\station-wagon-field-car`](file:///c:/github/poiesis/station-wagon-field-car) towing [`C:\github\poiesis\foldout-camp-shelter-trailer`](file:///c:/github/poiesis/foldout-camp-shelter-trailer) (or `vintage-windup-camper`)
   - **Rig 3 (`4wd-roof-tent`)**: [`C:\github\poiesis\rover-field-utility-4wd`](file:///c:/github/poiesis/rover-field-utility-4wd) with roof-top tent configuration
2. **Drive Actor & Joint Motors Every Frame in `webizen-website`**:
   - In [`native/world-host/src/vehicle.rs`](file:///c:/github/webizen-website/native/world-host/src/vehicle.rs) / [`instances.rs`](file:///c:/github/webizen-website/native/world-host/src/instances.rs), bind the active touring rig's `group` (`actor_root`), `"trailer-hitch"`, and `"wheel-0-left".."wheel-3-right"` joints using `set_scene_actor_root` and `set_scene_joint_delta` (or `refresh_dynamic_instances`), updating the GPU instance buffer every frame.
   - Allow switching between the 4 touring rigs at the `commons-rig-workshop` or via the Drive HUD selector (`rig = 0..3`).

---

## Issue `GAM-04`: Fold `game-demo`'s VibeScript Driving Thermal, Mechanical, Mirror & Wildlife Hazard Systems Into `webizen-website`

### What `game-demo` Implemented in [`web/fixtures/drive-simulation.vibe`](file:///c:/github/poiesis/game-demo/web/fixtures/drive-simulation.vibe) and [`rig_workshop.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/rig_workshop.rs)
In `game-demo`, driving is not just empty $x/z$ motion—it evaluates [`web/fixtures/drive-simulation.vibe`](file:///c:/github/poiesis/game-demo/web/fixtures/drive-simulation.vibe#L1-L320) inside a live `VibeSession` (`drive_session.rs:116-245`) coupled with [`rig_workshop.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/rig_workshop.rs):
1. **Engine Thermal Load & Uphill Grade Physics**:
   - Tracks `grade_pct`, `thermal_load`, `coolant_c`, `oil_c`, `transmission_c`, and `cooling_efficiency` (derived from workshop servicing of the radiator, oil, and tyre pressure).
   - Towing a heavy caravan up an alpine grade without servicing the cooling system causes `engine_overheat` (`coolant_c >= 108°C`), requiring a cool-down pullover or workshop service at `commons-rig-workshop`.
2. **Towing Rear-View Mirror Occlusion & Curve Reveal**:
   - Computes `mirror_blocked` when towing a wide trailer straight ahead, and `mirror_reveal` on curves when the trailer hitch yaw angle (`hitch_deg`) opens a sightline behind the trailer, revealing any following traffic queue (`traffic_queue`).
   - Prompts the driver to use road turnouts/laybys to let queued regional traffic pass (cooperative road etiquette).
3. **Dawn / Dusk / Night Wildlife Corridor Hazard Detection**:
   - Evaluates `day_phase` (`0 = Day`, `1 = Dusk/Dawn`, `2 = Night`), headlamp beam range (`beam_range_m`), stopping distance (`stop_distance_m`), and dynamic wildlife crossings (`Macropus giganteus`, `Vombatus ursinus`, `Wallabia bicolor` near creek crossings).
   - Emits `hazard_near`, `safe_stop`, `emergency_stop`, or `wildlife_impact` events, teaching safe dusk/night driving speeds through wildlife corridors.

### Exact Fix Instructions for `GAM-04`
1. Port [`web/fixtures/drive-simulation.vibe`](file:///c:/github/poiesis/game-demo/web/fixtures/drive-simulation.vibe) into `webizen-website/assets/vibe/drive-simulation.vibe` (replacing the 28-metre `crossing_x` limits with the continuous corridor arc-length `corridor_s_m` and real terrain grade `grade_pct` sampled from the corridor spline).
2. Port [`rig_workshop.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/rig_workshop.rs) into `webizen-website/native/world-host/src/rig_workshop.rs` and connect it to the [`commons-rig-workshop`](file:///c:/github/poiesis/commons-rig-workshop) building at `made-workyard` (`[-18.8, 30.8]`), so players can inspect and service tyres, suspension, radiator/coolant, brakes, solar battery bank, and trailer hitch before driving steep mountain grades.
3. Surface the thermal gauges (`coolant_c`, `oil_c`, `grade_pct`), rear-view mirror / traffic queue indicator, and dusk/night wildlife hazard telemetry in `webizen-website`'s Drive HUD.

---

## Issue `GAM-05`: Fold `game-demo`'s Civics Scenarios, Character Roster, SHACL Action Gates & Replay Journal Into `webizen-website`

### What `game-demo` Implemented in `campaign_simulation.rs`, `character_simulation.rs`, and `community-grounds-v1.json`
`game-demo` contains a rich, working people-led **civics** and cooperative commons engine that was intended to bring the campsite, growing station, civic hall, market stall, and workshop to life:
1. **5 Interactive Civics Scenario Modules ([`web/fixtures/scenarios/community-grounds-v1.json`](file:///c:/github/poiesis/game-demo/web/fixtures/scenarios/community-grounds-v1.json))**:
   - `community-conversation` (*Community Hall Yarn & Listening Circle* at `community-civic-hall` / `cotter-picnic-shelter`)
   - `fruit-harvest` (*Orchard & Growing Station Cooperative Harvest* at `community-grounds-growing-station` / `farmers-market-harvest-stall`)
   - `workshop-repair` (*Commons Rig & Tool Maintenance* at `commons-rig-workshop`)
   - `shared-meal` (*Camp Kitchen & Picnic Shelter Shared Meal* at `cotter-picnic-shelter`)
   - `housekeeping-practice` (*Camp & Barn Stewardship / Leave-No-Trace Practice* at `timber-storage-barn` / `campsite-clearing`)
2. **Embodied Character Roster & Traits ([`character_simulation.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/character_simulation.rs) & [`protagonist-presets-v1.json`](file:///c:/github/poiesis/game-demo/web/fixtures/characters/protagonist-presets-v1.json))**:
   - Models natural-person protagonists and community companions with skills, fatigue/energy, hydration, moral/custodial commitments, and cooperative role assignments.
3. **SHACL-Gated Action Proposals with Player-Facing *"Why?"* Explanations ([`lib.rs:285-355`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/lib.rs#L285-L355))**:
   - Every civics/cooperative order (`action_validate_shacl`) is validated against SHACL shapes (`validate_shacl_turtle`) and deontic rules (`evaluate_n3_rules`).
   - When an action violates a community agreement, ecological care constraint, or safety rule, the UI displays a transparent, human-readable **"Why?"** explanation card citing the specific agreement/shape rather than silently failing.
4. **Bilateral Micro-Commons Treasury vs. Personal Custody & Event-Sourced OPFS Replay ([`session_journal.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/session_journal.rs))**:
   - Distinguishes each participant's personal custody wallet from the shared committee/cooperative project treasury (`C:\github\cooperative-projects` / `C:\github\wellfair` alignment), with deterministic event-sourced save/load via `OpfsVfs`.

### Exact Fix Instructions for `GAM-05`
1. Port [`campaign_simulation.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/campaign_simulation.rs), [`character_simulation.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/character_simulation.rs), and [`session_journal.rs`](file:///c:/github/poiesis/game-demo/crates/rolling-commons-shell/src/session_journal.rs) into `webizen-website/native/world-host/src/`, and copy `web/fixtures/scenarios/community-grounds-v1.json` and `web/fixtures/characters/protagonist-presets-v1.json` into `webizen-website/assets/scenarios/`.
2. Bind each of the 5 civics scenario modules to its physical 3D made-world landmark in the catchment clearing (`community-civic-hall`, `community-grounds-growing-station`, `farmers-market-harvest-stall`, `commons-rig-workshop`, `cotter-picnic-shelter`, `timber-storage-barn`), so walking up to a landmark on foot (or selecting it in the Place drawer) opens its interactive civics scenario, SHACL *"Why?"* agreement inspector, and cooperative contribution ledger.
