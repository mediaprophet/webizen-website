# Webizen Open-World, Composable Semantic Modes & Peaceful Driving — Master Subagent Plan

> **Copyright (c) 2026 Timothy Charles Holborn** — `CC BY-NC-ND 4.0` (`LICENSE`, `LICENSE-QUALIA`).
> **Scope:** `C:\github\webizen-website` (primary), coordinating read-only references to `C:\github\qualiaDB`, `C:\github\poiesis\game-demo`, `C:\github\civics.au`, `C:\github\eco-intent`, `C:\github\poiesis`, and `C:\github\synth`.
> **Execution Rule:** Plan-first, subagent-ready, zero unrequested commits/pushes, preserve all pre-existing uncommitted work.

---

## 1. Mission & Measurable End Goal

Transform `webizen.au` (`C:\github\webizen-website`) into **one unified, continuously growable, non-violent open world** where **multiple scriptable and semantically defined environments / game packs** can be loaded, combined, or switched onto the same seamless world substrate without recompiling Rust.

### One Open World — Three Flagship Semantic Packs (+ Unlimited Future Packs)
1. **Flagship Welfare & Civics Pack — *Gamified `civics.au` / Maslow's Challenge*** (grounded in `C:\github\civics.au` and `C:\github\poiesis\game-demo`):
   - **Multi-Perspective Playable Roles & `LifeChapter` Onboarding:**
     - **Person Rebuilding (e.g., recently made unhoused / Walkabout participant):** Starts with modest means (tent, car, or camper trailer; Australian concession baseline `~$600/wk`, `$15/night` ground option), navigating practical choices—shelter stability, solar/water/connectivity, repair skills, voluntary community-ground participation, fair agreements, and building up step-by-step. No trauma disclosure required; no worth or morality score.
     - **Council / Government Officer (Civic Decision-Maker):** Reviews proposals to allocate land, approve/fund a Community Ground or early-intervention pathway, adjust budget/capex/opex, set safety/microgrid terms, **or refuse/defer**—observing real `civics.au` financial-model budgets, case-cost implications, social-housing waitlist pressures, and downstream consequences on residents and communities.
     - **Community Steward / Cooperative Builder:** Proposes projects, stewards committee treasuries with earmarks, negotiates fair contributor terms, manages shared infrastructure/maintenance rotas, and handles dissent/quorum transparently.
   - **Multi-Scope Explainable Consequences:** Every choice runs through declarative **N3 / SHACL / Deontic** rules with a readable **"Why" Receipt Panel** separating **Person**, **Community**, and **Project** budgets, obligations, and delayed implications (`civics.au` `community-opportunity.ttl` + `poiesis/game-demo` `24-character-behaviour-and-logic-mechanics.md`).
2. **Technology Showcase Pack — *QualiaDB Ecosystem Live Demonstrator***:
   - In-world interactive demonstration stations and live workbench panels proving what the QualiaDB / Etalon / VibeScript / `.10d` / `.q42` stack computes natively in-browser: live SPARQL/GeoSPARQL queries over the world graph, SHACL & Deontic validation receipts, VibeScript cells, physical digital-twin calculations (solar/battery/thermal), and `.10d` asset inspection.
3. **Biosphere Pack — *Ecopunk / Ecosphere Field Survey***:
   - Catchment ecological exploration using Binoculars/Scanner (`B`) to identify `intenteco` flora/fauna, inspect species ontology/rhizosphere/anatomy cards, toggle consent-gated biodiversity/land-cover WMS & Geo-RDF layers, relocate camp along Cotter Road, and drive peacefully with wildlife yield.
4. **Peaceful Open-World Driving, Towing & Camper-Living Substrate (Always Available Across Packs):**
   - **GTA 5-style peaceful driving (zero violence) for both normal cars AND touring/living rigs:** Walk (`WASD`) anywhere, approach any vehicle and press `F` to drive—supporting **normal solo driving** (sedan/wagon) alongside the full `civics.au` rig lineup (**campervan**, **car + camper-trailer** e.g. VW Passat B7 + Jayco, **4WD + caravan**, and **4WD + roof-top-tent**).
   - **Towing, Reversing & Camp Deployment (`H`, `K`, `C`):** Critically-damped chase camera (`C` cycles `ChaseFollow`, `WideTowChase` framed for caravans/trailers, `BonnetHood`, `CockpitDriver`), articulated trailer kinematics with reversing guide & jackknife warning, hill-climb engine/coolant thermal load & braking distance scaled by tow mass/GVM/GCM, hitch/unhitch (`H`), and **Deploy / Pack Camp (`K`)** (awning/pop-top/solar/stabilisers when parked on a Community Ground bay or campsite).
   - **Navigation & World Controls:** Corner rotating GPS radar, fullscreen `M` interactive map with Dijkstra road routing & waypoint drop, time-of-day (`T`) with automatic headlights/lanterns, gentle non-violent deflection, and mobile touch pedals.
   - **Continuous Zero-Rebuild Growth:** Grow the world forever—better `.10d` v2 / `.hmc` assets, new `1 km` terrain/road tiles, live opt-in WMS/WMTS & Geo-RDF/GeoSPARQL layers, new vehicles/trailers/caravans, and new semantic game packs—via `tooling/add_world_content.py` without touching Rust.

### Definition of Done (Program Acceptance Gate `OW-14`)
The plan is complete when all 7 measurable criteria pass in automated dual-backend Chrome QA + visual screenshot review:
1. **Fast Reliable Boot:** Default `/` reaches interactive first frame in `< 4s` on WebGPU and `< 6s` on automatic WebGL2 fallback, with `0` console errors and `0` HTTP `4xx/5xx`.
2. **Seamless Chunked World:** Driving from the Woodland Camp (`0,0`) out onto Cotter Road and Cotter Bend crosses `>= 2` terrain/road tiles seamlessly with floating-origin rebasing (`f64 -> f32`), zero vertex jitter, and smooth LRU chunk streaming.
3. **GTA-Style Peaceful Driving & Radar:** Smooth speed-reactive chase camera (`C`), bottom-left rotating GPS radar, fullscreen `M` map with clickable road routing & waypoint guidance, hitch/unhitch (`H`), soft non-violent collision deflection, and mobile touch controls (`390×844`).
4. **Consent-Gated Live Geospatial:** Zero third-party requests on default boot; toggling an opt-in WMS/WMTS raster layer (ACTmapi / Geoscience Australia / OSM) or Geo-RDF / GeoSPARQL overlay renders attributed tiles and clickable semantic pins on both the `M` map and 3D world.
5. **Composable Multi-Pack Switching (`P`):** Visitor can switch between **Civics.au Welfare**, **QualiaDB Ecosystem Showcase**, **Ecopunk / Ecosphere**, and **Free Roam** cleanly on the same open world.
6. **Playable Civics.au Welfare Loop:** Visitor can select either **Person Rebuilding** (budget/shelter/setup path) or **Council / Gov Officer** (approve/fund vs. refuse Community Ground with explicit `civics.au` capex/opex & implications), commit choices validated by SHACL/Deontic rules with visible multi-scope receipts, and persist state + event replay locally in OPFS across reload.
7. **Zero-Rebuild World Growth:** Running `python tooling/add_world_content.py` adds a new asset/tile/layer/scenario pack and validates cleanly in the live runtime without recompiling Rust; all `_site` files stay under Cloudflare's `25 MiB` cap.

---

## 2. Existing Assets & Subsystems We Reuse (Do Not Re-Implement)

| Existing Source | Already Implemented | How This Plan Extends It |
| --- | --- | --- |
| `native/world-host/src/runtime/vehicle.rs` (61.8 KB) | VW Passat B7 + articulated 1980s Jayco camper, 4-wheel suspension, 5 surfaces (`BitumenRoad`..`CreekBank`), 6-speed auto, Ackermann steering, hitch/unhitch + jackknife clamp | Add GTA chase camera spring/FOV/look-ahead, gentle non-violent deflection, auto-right (`R`), horn (`G`), and `vehicle-descriptor/v1` multi-vehicle loader (`OW-04`) |
| `native/world-host/src/runtime/drive_region.rs` (9 KB) | Single static JSON heightfield (`<= 512×512`, `<= 24` roads, `<= 12` scenery clusters) | Generalize into chunked multi-tile `TileRegionRegistry` streamed from `data/ewm/world-tiles.q42` (`OW-02`, `OW-03`) |
| `native/world-host/src/runtime/stream/*` & `admission.rs` | Distance + frustum culling, Tier A/B/C budgets, SHA-256 admission | Add terrain/road/scenery tile streaming family with hysteresis & LRU eviction (`OW-02`) |
| `native/world-host/src/runtime/ocs_frames.rs` | WGS84, ENU, ICRF transforms | Drive camera-relative floating-origin rebasing across multi-km drives (`OW-02`) |
| `native/world-host/src/runtime/play.rs`, `ui.rs`, `macros.rs` | `F` drive, `H`/`T` hitch, `C` camera, `L` lights, `webizen:*` events, generic N3/Q42 stage runner | Wire `world-pack/v1`, `LifeChapter` role state, SHACL/Deontic decision receipts, OPFS replay & Journal (`OW-07`, `OW-13`) |
| `native/world-host/src/runtime/consent.rs` & `gis_ingest.rs` | Default-deny GIS consent & bbox guards | Gate live opt-in WMS/WMTS/XYZ & remote Geo-RDF/GeoSPARQL endpoints (`OW-06`) |
| `C:\github\poiesis\game-demo` (`docs/schemas/community-scenario-module.v1.schema.json`, `05-narrative-onboarding.md`, `23-playable-characters-and-first-person.md`, `24-character-behaviour-and-logic-mechanics.md`) | Proven non-judgmental `LifeChapter`, Person/Community/Project scopes, SHACL/Deontic/N3 "Why" receipts, event-sourced replay, community scenario module schema | Align `world-pack/v1` and Civics Welfare Pack (`OW-00`, `OW-07`, `OW-08A`) directly to these contracts instead of inventing conflicting schemas |
| `C:\github\civics.au` (`ontology/community-opportunity.ttl`, `walkabout.html`, `setup.html`, `community-grounds.html`, `assets/model-data.json`) | Australian concession baseline (`~$600/wk`), `$15/night` ground pricing, Canberra Project capex/opex financial model, social-housing & microgrid ontology | Ground the Civics Welfare Pack's participant budgets and council/government approval/refusal cost-implication tables in real `civics.au` structures (`OW-08A`) |
| `site/world/drive-atlas.js` & `site/cotter/index.html` | Existing Cotter map drawer and standalone Cotter drive entry | Upgrade into always-on corner rotating GPS radar + fullscreen `M` interactive map (`OW-05`) and unify `/` with `/cotter/` spawn alias (`OW-12`) |

---

## 3. Target Open-World & Multi-Pack Architecture

```mermaid
flowchart TB
    subgraph Growth["Zero-Rebuild Content & Pack Growth (No Rust Rebuild)"]
        G1["Assets (.10d v2 / .hmc)\neco-intent & poiesis"]
        G2["Terrain & Roads\n1 km DEM + OSM/ACTmapi Tiles"]
        G3["Geospatial Layers\nOpt-In WMS/WMTS + Geo-RDF"]
        G4["Semantic World Packs (.q42/.n3/.vibe)\n1. Civics.au Welfare  2. QualiaDB Demos\n3. Ecopunk Ecosphere  4. Custom Packs"]
    end

    subgraph Runtime["Unified Webizen Open-World Runtime (Rust/WASM + QualiaPortal)"]
        R1["Fast Dual-Backend Boot\nWebGPU <= 3.5s -> WebGL2"]
        R2["Chunked TileRegionRegistry\nFloating-Origin f64->f32 + Streamer"]
        R3["GTA Peaceful Driving & Walk\nPassat+Jayco, Chase Cam, Yield"]
        R4["Generic World-Pack & Logic Engine\nLifeChapter, Budgets, SHACL/Deontic Receipts,\nEvent-Sourced OPFS Replay & Journal"]
    end

    subgraph UI["HUD, Map & Mode Overlays (HTML/JS/CSS Bridge)"]
        U1["Corner Rotating GPS Radar\n+ Fullscreen M Map & Routing"]
        U2["Opt-In WMS / Geo-RDF\nLayer & Attribution Drawer"]
        U3["Pack Switcher (P) + Civics Decision/\nBudget Board + Why Receipt Panel"]
        U4["QualiaDB Live Workbench +\nEcopunk Scanner (B) & Journal (J)"]
        U5["Mobile Touch Pedals &\nAccessible Controls"]
    end

    G1 & G2 --> R2
    G3 --> U2 --> R2
    G4 --> R4
    R1 --> R2 & R3 & R4
    R2 --> R3 & U1
    R3 --> U1 & U5
    R4 --> U3 & U4
```

---

## 4. Subagent Roster & Model Tiering

| Role ID | Model Tier | Ownership & Strengths |
| --- | --- | --- |
| **`coordinator`** | **Strong (`inherit`)** | `OW-00` schema & event contract freeze, `OW-12` unified `/` & `/cotter/` entry + `build_pages.py`, `OW-13` Rust glue (`boot.rs`, `runtime.rs`, `play.rs`, `ui.rs`, `Cargo.toml`) & serial `tooling/native-host/build.ps1` WASM builds. |
| **`rust-world-streaming`** | **Strong (`inherit`)** | `OW-01` bounded WebGPU→WebGL2 fallback, `OW-02` chunked `TileRegionRegistry`, `ocs_frames.rs` floating-origin rebasing, `stream/tiles.rs` incremental streaming. |
| **`rust-driving-sim`** | **Strong (`inherit`)** | `OW-04` GTA chase camera/handling/soft deflection/multi-vehicle contract, `OW-07` generic `world-pack/v1` runtime, `LifeChapter` role/budget state, SHACL/Deontic decision receipts, OPFS replay & Journal. |
| **`ux-radar-hud`** | **Fast (`flash`)** | `OW-05` corner rotating GPS radar, fullscreen `M` map with Dijkstra routing & driving HUD, `OW-11` mobile touch steering/pedals & accessibility. |
| **`geospatial-wms-rdf`** | **Fast (`flash`)** | `OW-03` `1 km` Woodland+Cotter terrain/road tile packager, `OW-06` consent-gated WMS/WMTS/XYZ & Geo-RDF/GeoSPARQL layer engine. |
| **`content-assets-activities`** | **Fast (`flash`)** | `OW-08A` Flagship Civics.au Welfare Pack & Decision/Budget UI, `OW-08B` QualiaDB Ecosystem Showcase Pack + Ecopunk Ecosphere Pack & `B`/`J` UI, `OW-09` time-of-day / opt-in `.qac` audio / wildlife yield, `OW-10` zero-rebuild Grow-the-World CLI & docs. |
| **`qa-open-world-gate`** | **Strong (`inherit`)** | `OW-14` independent 4-profile Playwright QA suite (Desktop WebGPU, Desktop WebGL2, Mobile Touch, No-GPU fallback), full Civics + Driving + Geospatial + Zero-Rebuild playthrough gate & screenshot report. |

---

## 5. Wave Graph & Work Packets (`OW-00`–`OW-14`, 16 Packets)

```mermaid
flowchart LR
    W0["Wave 0 (Serial)\nOW-00 Contracts & Schemas"]
    W1["Wave 1 (Parallel)\nOW-01 Fast Boot Fallback\nOW-02 Chunked Tile Engine\nOW-03 1km Tile Packager"]
    W2["Wave 2 (Parallel)\nOW-04 GTA Driving & Cam\nOW-05 GPS Radar & M Map\nOW-06 Opt-In WMS & Geo-RDF"]
    W3["Wave 3 (Parallel)\nOW-07 Pack/Role/Logic Engine\nOW-08A Civics.au Welfare Pack\nOW-08B QualiaDB & Ecopunk Packs\nOW-09 Time-of-Day, Audio & Yield"]
    W4["Wave 4 (Parallel)\nOW-10 Zero-Rebuild Growth CLI\nOW-11 Mobile Touch & A11y"]
    W5["Wave 5 (Serial Gate)\nOW-12 Unified Entry & Packaging\nOW-13 Coordinator WASM Build\nOW-14 4-Profile Open-World QA"]

    W0 --> W1 --> W2 --> W3 --> W4 --> W5
```

### Wave 0 — Programme Contracts & Schemas (Serial Foundation)
- **`OW-00` — Open-World, Multi-Pack & Bridge Event Contract Freeze (`coordinator`, Strong)**
  - Freeze 5 JSON Schemas (Draft 2020-12) under `schemas/open-world/`:
    1. `world-tile-index.schema.json` (`webizen.world-tile-index/v1`)
    2. `geospatial-layer.schema.json` (`webizen.geospatial-layer/v1`)
    3. `world-pack.schema.json` (`webizen.world-pack/v1`: composable scenario/mode packs supporting `civics-welfare`, `qualiadb-showcase`, `ecopunk-biosphere`, `free-roam`, compatible with `poiesis/game-demo` `community-scenario-module.v1` and `civics.au` `community-opportunity.ttl`)
    4. `life-chapter-role.schema.json` (`webizen.life-chapter-role/v1`: private-local starting character/role, budgets, separated Person/Community/Project scopes, commitments, no worth/morality score)
    5. `vehicle-descriptor.schema.json` (`webizen.vehicle-descriptor/v1`: supports solo passenger cars, campervans, car + camper-trailers, 4WD + caravans, and 4WD + roof-top-tents — including GVM/GCM/towball limits, hitch offsets, berth/solar/water/battery specs, deployable camp states, thermal/braking curves, and weekly running-cost hooks for Civics)
  - Freeze `schemas/open-world/bridge-events.md` (`webizen:pack-select`, `webizen:role-select`, `webizen:decision-propose`, `webizen:decision-receipt`, `webizen:waypoint-set`, `webizen:map-toggle`, `webizen:layer-toggle`, `webizen:time-of-day`, `webizen:scanner-toggle`, `webizen:journal-update`).
  - **Exit gate:** `python tooling/validate_open_world_schemas.py` passes cleanly.

### Wave 1 — Seamless Open-World Foundation & Fast Boot (Parallel)
- **`OW-01` — Fast WebGPU Boot Timeout & Automatic WebGL2 Fallback (`rust-world-streaming`, Strong)**
  - Bounded `3500 ms` WebGPU adapter/device probe timeout in `graphics.rs` with immediate WebGL2 fallback and `window.__webizenBootPhases` timing telemetry.
  - **Exit gate:** `/` renders first frame in `< 4s` (WebGPU) and `< 6s` (WebGL2 fallback); zero stalls.
- **`OW-02` — Unified Chunked `TileRegionRegistry` & Floating-Origin Streamer (`rust-world-streaming`, Strong)**
  - Multi-tile heightfield, road-surface, and scenery registry (`tile_region.rs`, `stream/tiles.rs`) with `ocs_frames.rs` camera-relative `f64 -> f32` rebasing and hysteresis LRU load/evict.
  - **Exit gate:** `12+` pure Rust unit tests pass; removes legacy `512×512` and `24`-road ceilings.
- **`OW-03` — Multi-Tile Terrain & Road Packager (`geospatial-wms-rdf`, Fast)**
  - `tooling/build_world_tiles.py` merges Woodland camp + Cotter Road + Cotter Bend + Stromlo gateway into `1 km × 1 km` tiles (`< 4 MiB` each, SHA-256 pinned) indexed by `data/ewm/world-tiles.q42`.
  - **Exit gate:** Adjacent tile seam delta `< 0.05 m`; all tiles validated against `world-tile-index.schema.json`.

### Wave 2 — GTA-Style Peaceful Driving (Cars, Campers, Trailers & Caravans), Radar & Geospatial Layers (Parallel)
- **`OW-04` — GTA-Style Peaceful Driving, Multi-Rig Towing & Camp Deployment (`rust-driving-sim`, Strong)**
  - Supports **normal solo driving** plus the full `civics.au` / `game-demo` touring rig classes via `vehicle-descriptor/v1` (`data/ewm/vehicles/`): **solo car** (Passat B7), **car + camper-trailer** (Passat + Jayco Swan), **campervan**, **4WD + caravan**, and **4WD + roof-top-tent**.
  - **Camera & Handling:** Critically-damped GTA chase camera (`ChaseFollow`, `WideTowChase` auto-framing long caravan/trailer rigs, `BonnetHood`, `CockpitDriver` via `C`), speed-reactive FOV (`54° -> 68°`), turn look-ahead, `2.2s` auto-recenter, gentle non-violent collision deflection, auto-right (`R`), horn (`G`), brake/headlight emissives (`L`).
  - **Towing, Thermal Load & Camp Mode (`H`, `K`):** Articulated hitch/unhitch (`H`), trailer-reversing articulation/jackknife guard, tow-weight GVM/GCM braking & hill-climb oil/coolant thermal load (aligned with `poiesis/game-demo` `drive-simulation.vibe`), rear-mirror trailer occlusion state, and **Deploy / Pack Camp (`K`)** when parked (locks drive with friendly pack-up reminder and activates live off-grid solar/battery/water state for Civics bays).
- **`OW-05` — Corner Rotating GPS Radar, Fullscreen `M` Map & Adaptive Driving/Towing HUD (`ux-radar-hud`, Fast)**
  - Always-on bottom-left rotating GPS minimap radar (showing vehicle + articulated trailer icon), fullscreen interactive `M` map with click-to-waypoint Dijkstra road routing, rig-clearance/bay indicators & fast-travel to discovered camps/sites, speedometer/gear/surface/hitch cluster, **contextual towing telemetry** (articulation/jackknife arc, coolant/oil temp badge on climbs, camp solar/water status when deployed), and `P` Pack Switcher badge.
- **`OW-06` — Consent-Gated Live WMS / WMTS & Geo-RDF / GeoSPARQL Layer Engine (`geospatial-wms-rdf`, Fast)**
  - Strict default-deny on boot; opt-in layer drawer for OGC WMS/WMTS/XYZ rasters (ACTmapi, Geoscience Australia, OSM, ESA WorldCover) with OPFS/Cache API caching & attribution + local `.q42` and opt-in remote Geo-RDF/GeoSPARQL WKT pin overlays.

### Wave 3 — Composable Semantic World Packs & Living World (Parallel)
- **`OW-07` — Generic World-Pack (`world-pack/v1`), Multi-Role Budget/Decision & QualiaDB Logic Engine (`rust-driving-sim`, Strong)**
  - Implements `activity.rs`, `civics_sim.rs`, and `journal.rs`:
    - Loads any `world-pack/v1` (`.q42` + `.n3` + `.vibe`) dynamically at runtime with **zero hardcoded story/mission IDs in Rust**.
    - Manages **Person / Community / Project** distinct ledgers (personal wallet & weekly cashflow, committee treasury with earmarks, council capex/opex budget, housing/service capacity, and delayed obligations).
    - Evaluates player decisions through **QualiaDB SHACL / Deontic / N3 rule gates**, emitting structured **"Why" Receipts** (what changed materially, which agreement/policy permitted or blocked it, community distribution, and delayed consequences) into a local OPFS/IndexedDB event-sourced replay log & Field Journal.
- **`OW-08A` — Flagship Civics.au Welfare Scenario Pack & Role/Budget Decision UI (`content-assets-activities`, Fast)**
  - Authors `data/ewm/packs/civics-welfare/` (`.n3`, `.q42`, `.vibe`, `pack.json`) + `site/world/civics-decision-ui.js`:
    - **Role 1 — Person Rebuilding (Recently Unhoused / Walkabout Participant):** Optional non-judgmental `LifeChapter` setup selecting living/driving setup (**tent + solo car**, **campervan**, **car + camper-trailer**, or **4WD + caravan** with `civics.au/setup.html` towing-weight/payload/berth/fit-out & `~$600/wk` concession baseline), driving and parking/deploying camp (`K`) at a `$15/night` Community Ground bay vs. unserviced site, solar/water/connectivity fit-out, voluntary contribution placements (with fair-terms safeguards), and gradual rebuilding toward stability.
    - **Role 2 — Council / Government Officer (Civic Decision-Maker):** Reviews a regional Community Ground & early-intervention housing-pathway proposal grounded in `civics.au` Canberra Project figures—choosing to **approve & fund** (full microgrid/water/safety hub), **stage a smaller pilot**, **impose conditions**, or **refuse/defer**—observing transparent capex/opex budgets, case-cost records, social-housing waitlist pressure, local worker impact, and community outcomes.
    - **Role 3 — Community Steward / Cooperative Builder:** Manages shared grounds proposals, committee earmarks, maintenance rotas, and fair-credit repair contracts (inspired by `poiesis/game-demo` relay/grounds arcs).
    - **UI (`site/world/civics-decision-ui.js`):** Role & `LifeChapter` picker, live Person/Community/Project Budget & Implications drawer, Choice cards showing known/likely/uncertain effects before commit, and the explainable **"Why" Logic Receipt** viewer.
- **`OW-08B` — QualiaDB Ecosystem Showcase Pack, Ecopunk Biosphere Pack & Scanner/Journal UI (`content-assets-activities`, Fast)**
  - Authors two additional composable packs proving "one open world, many games/modes":
    1. **`data/ewm/packs/qualiadb-showcase/`:** In-world interactive demonstration stations (Solar/Battery Digital Twin station, Live SPARQL & GeoSPARQL Query kiosk, N3/SHACL/Deontic Rule Sandbox, VibeScript Live Cell & `.10d` Holographic Inspector) that let visitors experience QualiaDB's capabilities directly inside the 3D world.
    2. **`data/ewm/packs/ecopunk-biosphere/`:** Cotter Camp Relocation (hitch Jayco → drive to Cotter Bend → deploy camp), Catchment Field Survey (`B` Scanner/Binoculars for `intenteco` flora/fauna ontology/anatomy cards), and Scenic Eco-Drive.
  - Builds `site/world/journal-ui.js` for the Pack Switcher (`P`), Binoculars/Scanner (`B`), QualiaDB Demo Workbench (`Q`), and OPFS Field Journal (`J`).
- **`OW-09` — Dynamic Time-of-Day, Opt-In Spatial `.qac` Audio & Peaceful Wildlife Yield (`content-assets-activities`, Fast)**
  - Dawn/Day/Golden Hour/Dusk/Night presets (`T`) with automatic Passat headlights & camp lanterns; opt-in WebAudio engine/tyre + `intenteco` `.qac` birdsong soundscape; peaceful wildlife spline avoidance (`wildlife_yield.rs`).

### Wave 4 — Zero-Rebuild Growth Pipeline & Mobile UX (Parallel)
- **`OW-10` — "Grow the World" Content & Pack CLI (`content-assets-activities`, Fast)**
  - `tooling/add_world_content.py` with 5 subcommands: `add-asset`, `add-region`, `add-layer`, `add-vehicle`, and `add-pack` (compiles & registers any new Civics, Demo, Ecopunk, or custom semantic world pack into `data/ewm/packs-index.q42` with SHA-256 pinning, 25 MiB guard, and anti-monolith check).
  - Operator guide at `docs/GROW-THE-WORLD.md`.
- **`OW-11` — Mobile Touch Driving, On-Foot Joysticks & Accessibility (`ux-radar-hud`, Fast)**
  - Responsive touch steering/walk pad, throttle/brake pedals, quick `F`/`H`/`C`/`M`/`P`/`J` buttons, auto-hide on desktop, `prefers-reduced-motion`, and keyboard/ARIA accessibility for decision boards & maps.

### Wave 5 — Unified Entry, Integration Build & Dual-Backend QA Gate (Serial)
- **`OW-12` — Unified `/` Entry, `/cotter/` Alias & Static Packaging (`coordinator`, Strong)**
  - Wire `site/index.html` to the unified chunked world, Pack Switcher (`P`), Civics Decision Board, QualiaDB/Ecopunk overlays, Radar/Map, WMS/Geo-RDF drawer, and touch controls; keep `/cotter/` as a clean spawn-point alias; update `build_pages.py` & `copy_aaa_review.py`.
- **`OW-13` — Coordinator Rust Integration & Release WASM Build (`coordinator`, Strong)**
  - Wire all new Rust modules into `runtime.rs`, `boot.rs`, `play.rs`, `ui.rs`, `Cargo.toml`; run `tooling/native-host/build.ps1` (`webizen_world_bg.wasm <= 24.5 MiB`); update `runtime-identity.json`; rebuild `_site`.
- **`OW-14` — 4-Profile Dual-Backend Open-World Playthrough QA Gate (`qa-open-world-gate`, Strong)**
  - `tests/open-world/verify_open_world.mjs` across 4 profiles (Desktop WebGPU, Desktop WebGL2, Mobile Touch WebGL2, No-GPU Reading Fallback) testing:
    - Fast boot (`< 4s` / `< 6s`), `0` errors
    - Seamless camp → Cotter Road drive across tile boundary + radar/map routing
    - Opt-in WMS & Geo-RDF layer toggle (`0` external calls before consent)
    - **Civics.au Welfare playthrough** (both Person Rebuilding & Council/Gov Officer approve/refuse decision with visible budget impact & SHACL/Deontic receipt + OPFS persistence across reload)
    - **Pack switch** to QualiaDB Showcase & Ecopunk Scanner (`B`)
    - Zero-rebuild `add_world_content.py` smoke test
    - Visual screenshots in `evidence/open-world/` & PASS/REJECT report in `plans/open-world/gate-reports/open-world-gate.md`.

---

## 6. Hard Guardrails & Invariants
1. **Non-Violent & Dignified by Construction:** No weapons, violence, crash damage, wildlife harm, or moral/human-worth scoring. Civics scenarios model practical arrangements, budgets, agreements, and remedies—never diagnosing, ranking, or giving real-world legal/medical/financial advice.
2. **Privacy & Consent First:** Default boot makes **zero** third-party WMS/SPARQL calls; `LifeChapter`, Civics decisions, and Field Journal remain 100% local in browser OPFS/IndexedDB unless explicitly exported by the user; private data (`Timeline.json`) never enters repo, `_site`, `.q42`, or `.hmc`.
3. **Human-Rights Agreement Vocabulary & Licensing:** Honor `CC BY-NC-ND 4.0` (`LICENSE`, `LICENSE-QUALIA`) and human-rights vocabulary (**human rights**, **human dignity**, **human agency**, **natural person**, **moral rights**, **Permissive Commons**).
4. **Anti-Monolith Asset Discipline:** Never copy heavy `eco-intent`, `poiesis`, or `civics.au` raw bundles into `webizen-website`; point to pinned SHA-256 content-addressed mirrors/LODs and compact `.q42` packs (`< 25 MiB` per file).
5. **Serial Shared-Glue Ownership & No Unrequested Commits:** Only `coordinator` edits shared Rust/HTML/build glue or runs `build.ps1`; no commits, pushes, or deployments without explicit user instruction.
