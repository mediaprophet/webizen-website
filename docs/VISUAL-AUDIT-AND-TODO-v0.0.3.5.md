# Webizen Living World (`https://webizen.au/`) — Full Visual Audit & Prioritized Master To-Do List (`v0.0.3.5`)

**Copyright (c) 2026 Timothy Charles Holborn** — CC BY-NC-ND 4.0 / Permissive Commons (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)).  
**Audited Build:** `v0.0.3.4+r4` (`6623992`, `1280×800` live WebGPU browser audit `65d939e4`).  
**Architecture Principle:** **Streaming-First Runtime** — `.10d` assets, `.q42` scene manifests, and `.vibe` behaviours stream dynamically over HTTP at runtime without recompiling `webizen_world_bg.wasm`.

---

## Executive Summary of Live Audit Findings

| Area | Status | Core Defects Found |
| --- | --- | --- |
| **1. Terrain, Tree Roots, Water, Rocks & Flora** | **P0 Fail** | Floating tree roots on slopes (`Eucalyptus regnans`, `E. camaldulensis`, `E. dalrympleana`, `Dicksonia antarctica`); `scene.q42` manifest pointer stale so dark boulders/She-oaks/ducks didn't load; pale clearing swallows Tim waist-deep; sandbar buries mid-creek; `E. dalrympleana` LOD1 HTTP 404. |
| **2. Community Grounds (`#community-grounds`)** | **P0 Fail** | Navigating to `#community-grounds` / Cotter Campground lands on empty green grass looking back at Field Studio — zero BBQ shelters, loop road, dome tent, amenities, River Access steps, fire hearth, or community grounds structures render. |
| **3. Space (`#earth-solar-orbit`) & Star Taxi** | **P0 Fail** | Camera rigs under flat red belly; no `Thruster` view button; 3 opaque white thruster cones clip rear spoiler & detach floating in space (and appear sideways on grass in ground Drive `Cam: Bonnet`); `1st-person (V)` is empty starfield; `Drive (F)` faces wagon grille; `Aero-Orbital Nav` occludes vehicle cluster. |
| **4. Atlas & Place Navigation** | **P0/P1 Fail** | 11 navigation links (`Ecosystem`, `World Map`, `Expand 150-Zone Map →`, `Talbingo / Jounama →`, `150-Zone Timeline Map`, `148-Model Neural Gallery`, etc.) kick the visitor out to static HTML pages instead of streaming & navigating inside the 3D world browser. |
| **5. Subject-Aware Anatomy (`#native-anatomy-drawer`)** | **P0 Fail** | Drawer & minimap auto-hide work, but Walk mode misclassifies `explorer-tim` as an `intenteco` species; clicking `Heart`/organs reverts drawer or fails to update; Tim's opaque clothed avatar remains visible with no 3D X-ray / `humancentrichealth` écorché reveal. |
| **6. Hero Vehicles & Camper Fidelity** | **Ready to Stream** | New **1980s Vintage Jayco Wind-Up Camper** (no roof AC, yellow/lime-green stripes, tan canvas, front/rear cantilevered beds, rear spare, black steel wheels — keeping existing modern camper untouched) + upgraded **2011 VW Passat B7 Wagon** (Cashmere Brown Metallic, 4-slat chrome grille, 5-twin-spoke alloys, ruby taillights) minted & verified (`V1`/`V2`), ready to stream live with zero WASM recompile. |

---

## Prioritized Master To-Do List

### Immediate Streaming-Only Update (Zero WASM Recompile — Executing Now)
- [ ] **S-01**: Wire newly minted **1980s Vintage Jayco Wind-Up Camper** (`jayco-1980s-vintage-camper-36903009079c.10d`) as the active demo camper in `lush-woodland` & `cotter-drive` while **preserving all 16 existing modern camper `.10d` files untouched**.
- [ ] **S-02**: Wire all 14 upgraded **2011 VW Passat B7 Wagon** (`passat-b7-upgraded-*.10d`) parts in place across `lush-woodland` & `cotter-drive` (Cashmere Brown Metallic `#b2a288`, chrome grille & roof rails, bright silver 5-twin-spoke alloys, ruby-red taillights).
- [ ] **S-03**: Fix **floating tree roots on sloped hillsides** across `lush-woodland/scene.json` & `scene-mobile.json` by sinking all tree & tree-fern placements (`Eucalyptus regnans`, `E. camaldulensis`, `E. dalrympleana`, `Dicksonia antarctica`, etc.) cleanly into the terrain slope (`-0.45 m` to `-0.75 m` depending on trunk radius/slope) so zero root columns/lobes hang in mid-air.
- [ ] **S-04**: Re-seal `production/lush-woodland/scene.q42` AND update `data/ewm/first-paint.json` (and any cached scene pointer) so the live runtime actually streams the freshly sealed `scene.q42` — activating the **dark weathered granite/ironstone boulders**, **River She-oaks**, **Pacific Black Ducks**, **1980s Jayco Camper**, **Cashmere Brown Passat B7**, and **grounded tree roots** immediately without recompiling WASM.

---

### Batch 4 (`v0.0.3.5-rc1`) — Community Grounds 3D Scene, In-World 3D Atlas & Anatomy Fix
- [ ] **B4-01 (P0 — Real Community Grounds / Cotter Campground 3D Scene)**: When navigating to `#community-grounds` or `Places -> Cotter Campground`, dynamically stream & mount the full **Cotter Campground / Community Grounds** scene (`cotter-drive/scene.json` + Cotter loop road, galvanised BBQ shelters, pre-January grey/orange dome tent, River Access timber steps & bollard, caretaker office, concrete amenities block, granite border boulders, communal *"sharing the fire"* hearth, jobs board, community garden, and `civics.au` cooperative upgrade stations) instead of showing empty green grass.
- [ ] **B4-02 (P0 — In-World 3D Atlas / Place Navigator)**: Convert `World Map`, `Expand 150-Zone Map →`, `Talbingo / Jounama →`, `150-Zone Timeline Map`, and `Ecosystem` inside the 3D world browser into an **in-world 3D Zone & Bookmark Navigator drawer** that streams the selected coordinate zone directly inside `#native-world` (keeping static HTML pages only as optional external reference links with explicit "Open Reference Doc ↗" badges).
- [ ] **B4-03 (P0 — Subject-Aware Anatomy Dyad Fix)**:
  - Fix `explorer-tim` species misclassification in `play.rs` (`Walk` mode must recognize `"explorer-tim"` as `homo-sapiens-male`, never `intenteco` species).
  - Fix organ button selection (`Heart`, `Brain`, `Lungs`, `Liver`, `Kidneys`, `Spine`, `Ribcage`, `Pelvis`) so clicking an organ updates `active_anatomy_organ`, keeps the drawer in Tim's personal dyad view, and visibly highlights the active organ.
  - When Anatomy is active on Tim, hide/stow Tim's opaque clothed mesh (`explorer-male-v3-skl1`) and render the streamed `humancentrichealth` zero-RGBA `Q42EMF64` v4 écorché / selected organ `.10d` in place at Tim's exact pose so the 3D anatomical layers are genuinely visible!
- [ ] **B4-04 (P0 — Pale Clearing Terrain/Collider Sync & Sandbar Creek Cutoff)**:
  - Diagnose why the pale beige flat behind the camper sits above `safe_walk_ground_height` (burying Tim chest-deep in `step_58_shot_3`) and why it buries the middle section of Platypus Creek (`step_400.png`); sculpt/lower the creek channel cut cleanly through the sandbar and match the walker ground height to the actual rendered terrain surface (`0` sink).
- [ ] **B4-05 (P1 — Fix `Eucalyptus dalrympleana` LOD1 404 & Missing Field Guide Entries)**:
  - Fix `GET /intenteco/eucalyptus-dalrympleana/dist/lods/eucalyptus-dalrympleana-aboveground-lod1.10d` 404.
  - Add **River She-oak (*Casuarina cunninghamiana*)** and **Pacific Black Duck (*Anas superciliosa*)** to the Field Guide catalog.

---

### Batch 5 (`v0.0.3.5-rc2`) — Space Taxi Flight Rig, Thruster VFX & HUD Polish
- [ ] **B5-01 (P0 — Star Taxi 6-DOF Flight Camera & Controls)**:
  - Re-rig the Space (`#earth-solar-orbit`) camera as a true **3D flight chase / orbital camera** positioned cleanly above and behind the Star Taxi tail (never underneath the flat red belly!).
  - Fix `W/A/S/D` + `Space`/`Q` + mouse pitch/yaw so the Star Taxi flies, banks, and pitches smoothly without flipping the camera beneath the chassis.
  - Fix `Drive (F)` in Space so it enters the Star Taxi flight deck (never the ground touring wagon grille!).
- [ ] **B5-02 (P0 — Thruster View & Translucent Plasma Plume)**:
  - Replace the 3 giant opaque solid-white cones with proper translucent glowing blue-violet ion/plasma plumes attached strictly to the Star Taxi rear thruster nozzles (and completely hidden/stowed in ground Drive mode so no thruster pod ever sits sideways on the grass!).
  - Add a dedicated **`Thruster`** camera angle button to `Star Taxi Cabin` + cycle `Chase` → `Thruster` → `Cockpit` (with real 3D cockpit canopy/dashboard framing in `1st-person (V)`!).
- [ ] **B5-03 (P1 — Remaining HUD & Layout Polish at `1280×800`)**:
  - Prevent `Aero-Orbital Nav` (`Heliosphere & Space Weather`) from occluding the bottom-left vehicle instrument cluster.
  - Offset `Ascend`/`Descend` flight buttons cleanly above `#native-minimap` in both `FLY · VFR` and `ORBIT · SPACE`.
  - Fix `Controls (?)` / compass pill / `Explorer · Tim` (`...er · Tim`) overlap and `Laboratory` right-edge clipping at `1280×800`.
  - Prevent clicking empty ground/sky from opening `"This: Nothing to do with this yet."` over the minimap or tall uncloseable tree modals.

---

### Batch 6 (`v0.0.3.5` Release Candidate) — Visual Quality Leap & Real GIS Terrain
- [ ] **B6-01**: Eucalyptus bark collar Z-fighting fix & fuller natural leaf-cluster foliage (replacing oversized flat floating leaf cards).
- [ ] **B6-02**: Coordinate-first real ACTmapi Cotter (`-35.3250°, 148.9516°`) & NSW Talbingo/Jounama (`-35.5850°, 148.3000°`) DEM terrain & river-gorge geometry.
- [ ] **B6-03**: `PlenumQualityGovernor` + GPU indirect-cull FPS optimization (`P0-02`) for smooth `30–60 FPS` across Observe, Walk, Drive, Fly, and Space.
- [ ] **B6-04**: Final end-to-end live browser verification across all modes, then bump release version cleanly to **`v0.0.3.5`**.
