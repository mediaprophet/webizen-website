# 06 — Folding `C:\github\ecopunk` Roads, World Continuum, 3D Physics, Dismount Anywhere & Multi-Scale Anatomy Into `webizen-website`

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

---

## Executive Summary

During the audit of [`C:\github\ecopunk`](file:///c:/github/ecopunk/AGENTS.md), we found that `ecopunk` (`crates/ecopunk-terrain` and `vibe/ecopunk_continuum_drive.vibe`) already built and verified the exact high-grade road network, continuous multi-kilometer corridor spline, 3D XPBD physics coupling, *"Dismount Anywhere"* vehicle-to-foot transition, and 5-scale botanical/zoological anatomical systems that `webizen-website` is currently missing!

Why does `webizen-website` currently feel broken compared to `ecopunk`?
- **`webizen-website/native/world-host/Cargo.toml` does not even depend on `qualia-sim` or `qualia-geospatial` for its runtime world!** Instead of using `ecopunk`'s `RegionalCorridorWorld` (`qualia_geospatial::corridor::HermiteCorridorSegment`), `EcopunkSectorPhysicsWorld` (`qualia_sim::physics3d`), and `ContinuumExplorationSession`, `webizen-website` wrote small, isolated, uncoupled math stubs in `native/world-host/src/vehicle.rs`, `locomotion.rs`, and `character.rs` that aren't even connected to the GPU scene or to a real 3D road mesh.

This document gives Grok exact file-by-file, function-by-function instructions to fold `ecopunk`'s superior road geometry, continuous world corridor, 3D XPBD physics, seamless dismount/explore controller, and 5-scale anatomical containers directly into `webizen-website`, and upgrade all legacy vertex-colored `.10d` assets to full Holographic 10D v2 PBR packages.

---

## Issue `ECO-01`: Fold `ecopunk`'s Engineered Road Corridor & Roadside Infrastructure Into `webizen-website`

### What `ecopunk` Built in [`crates/ecopunk-terrain/src/cad_actors_corridor.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/cad_actors_corridor.rs#L361-L800)
While `webizen-website`'s main `/` catchment page has **no road mesh at all** (`DRV-04`) and `game-demo` has a 28-metre flat gray ribbon (`GAM-01`), `ecopunk` has a full parametric civil-engineering road generator in [`cad_actors_corridor::build_engineered_road_and_furniture`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/cad_actors_corridor.rs#L361-L800):
1. **Cambered Multi-Strip Highway Cross-Section (`240` Longitudinal Stations $\times$ `12` Cross-Section Profile Points, lines 379–506)**:
   - Evaluates a continuous Bishop-framed road spline (`corridor_road_center_x(z)`, `corridor_road_tangent_xz(z)`).
   - Lifts the road centerline via a parabolic camber crown (`crown_lift = (1.0 - (s / 3.55)^2).max(0.0) * 0.09 + 0.05`) above the carved terrain bench (`sample_terrain_height`), completely eliminating terrain z-fighting!
   - Emits **11 distinct material strips** across the `12.4 m` formation width (`offsets = [-6.2, -4.6, -3.55, -3.32, -3.14, -0.09, 0.09, 3.14, 3.32, 3.55, 4.6, 6.2]`):
     - Strips `0` & `10`: Graded earth drainage swales (`[-6.2..-4.6 m]` and `[4.6..6.2 m]`)
     - Strips `1` & `9`: Compacted red-ochre gravel shoulders (`[-4.6..-3.55 m]` and `[3.55..4.6 m]`)
     - Strips `2` & `8`: Bitumen outer seal margins (`[-3.55..-3.32 m]` and `[3.32..3.55 m]`)
     - Strips `3` & `7`: Crisp continuous white painted highway edge lines (`[-3.32..-3.14 m]` and `[3.14..3.32 m]`)
     - Strips `4` & `6`: Dark basalt-aggregate asphalt travel lanes (`[-3.14..-0.09 m]` and `[0.09..3.14 m]`)
     - Strip `5`: Procedurally dashed golden-yellow highway centerline (`[-0.09..0.09 m]`, alternating painted dashes and asphalt gaps every `5.5 m`)
2. **Swept W-Beam Galvanized Steel Safety Guardrails on River-Drop Curves (lines 508–566)**:
   - Sweeps a corrugated W-beam steel cross-section along the river-side shoulder (`offset = -3.88 m`), complete with galvanized steel I-beam support posts every `6 stations` and red retroreflective safety tabs.
3. **Australian Highway Reflector Guideposts (lines 568–604)**:
   - Places white flexible guideposts with black base collars along both outer shoulders (`±4.18 m`), with **red left** and **amber-white right** retroreflective strips oriented toward oncoming headlights.
4. **Upslope Cut-Bank Dressed Stone & Timber Retaining Crib Walls (lines 606–662)**:
   - Where the road cuts into steep valley slopes, builds stepped stone-and-hardwood retaining crib walls (`offset = +5.15 m`) with ironbark vertical soldier piles.
5. **Cross-Drainage Culvert Pipes & Concrete Wingwall Headwalls (lines 664–720)**:
   - Embeds cylindrical concrete/corrugated steel stormwater culverts (`z = -92, -28, +34, +96 m`) under the roadbed with angled concrete headwalls and dark inner culvert bores.
6. **Riparian Timber Viewing Deck & Solar Ecological Telemetry Station (lines 722–800)**:
   - Builds an elevated hardwood-plank ecological lookout boardwalk with timber piles, bearers, stainless steel cable balustrades, and an off-grid solar telemetry mast overlooking the river bend.

### Exact Fix Instructions for `ECO-01`
1. **Integrate `build_engineered_road_and_furniture` into `webizen-website`'s Catchment & Regional Corridor Pipeline**:
   - Port [`cad_actors_corridor::build_engineered_road_and_furniture`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/cad_actors_corridor.rs#L361-L800) into `webizen-website`'s asset generation / `world-host` corridor builder and compile it into sealed Holographic 10D v2 `.10d` road chunks (`cotter-road-corridor-surface-pbr.10d`, `cotter-road-corridor-guardrails-pbr.10d`, `cotter-road-corridor-guideposts-pbr.10d`, `cotter-road-corridor-culverts-pbr.10d`, `cotter-road-corridor-crib-walls-pbr.10d`, `cotter-road-corridor-lookout-deck-pbr.10d`).
2. **Route the Corridor Spline Through the Main Catchment Clearing (`x = -22, z = 28`)**:
   - Ensure the road spline passes directly alongside the campsite clearing (`[-22, 28]`), `made-workyard` (`[-18.8, 30.8]`, where a compacted gravel driveway spur branches into `commons-rig-workshop`), across the creek bridge approach, and out along the regional corridor toward the Cotter Dam / Talbingo study sites.
   - Carve the terrain heightfield along the spline using `ecopunk`'s cut-and-fill batter blending (see `ECO-02` below) so the terrain and road bench share one unified height function $h_{\text{terrain}}(x, z)$.

---

## Issue `ECO-02`: Fold `ecopunk`'s Continuous Multi-Kilometer `RegionalCorridorWorld` (`HermiteCorridorSegment`) Into `webizen-website`

### What `ecopunk` Built in [`crates/ecopunk-terrain/src/world_continuum.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/world_continuum.rs) and [`vibe/ecopunk_continuum_drive.vibe`](file:///c:/github/ecopunk/vibe/ecopunk_continuum_drive.vibe)
In [`world_continuum.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/world_continuum.rs#L1-L620), `ecopunk` defines `RegionalCorridorWorld` (backed by `qualia_geospatial::corridor::{CorridorKind, HermiteCorridorSegment, SplineControlPoint}` and `qualia_geospatial::hilbert::xy_to_hilbert`):
1. **Continuous Cubic Hermite Corridor Network (`HermiteCorridorSegment`)**:
   - Connects **8 real-world ecological study sites** across a continuous **26.5 km metric ENU world** (`world_continuum.rs:255-430`), plus hydrological river/creek corridors (`CorridorKind::RiverReach`) and walking tracks (`CorridorKind::WalkingTrack`).
2. **Zero-Heap Cut-and-Fill Roadbed Batter Blending (`sample_world_elevation_and_normal_zero_heap`, lines 625–745)**:
   - Evaluates the geological base elevation, carves hydrological river/creek beds, and smoothly blends the roadbed elevation (`proj.grade_elevation_m`) across the half-width (`proj.half_width_m`) and cut/fill batter slope (`proj.batter_width_m`) using a $C^2$ quintic smoothstep!
   - Because both the terrain mesh and the vehicle/character physics call the exact same `sample_world_elevation_and_normal_zero_heap(x, y)` function, **it is mathematically impossible for the vehicle to sink underground (`DRV-02`) or for the road to float/clip through hillside slopes!**
3. **10 Physical Surface Materials & 6-Layer SLGA Soil Stratigraphy (`SurfaceMaterialKind` & `SoilProfile`, lines 37–250)**:
   - Classifies every $(x, y)$ coordinate into one of 10 physical surface regimes (`RoadTarmac`, `FireTrailGravel`, `AlluvialLoam`, `RiverPebble`, `GraniteBedrock`, `LimestoneKarst`, `ForestHumusLoam`, `SubalpinePeatBog`, `SandstoneLedge`, `CoastalBasalt`), returning real traction coefficients $\mu \in [0.38, 0.92]$, rolling resistance, Bekker soil sinkage parameters, and 6-layer Soil and Landscape Grid of Australia (SLGA) soil horizons (`0–5 cm`, `5–15 cm`, `15–30 cm`, `30–60 cm`, `60–100 cm`, `100–200 cm`).
4. **4-Tier Hilbert-Indexed `.m64` Terrain Chunk Streaming (`TerrainLod::LOD0..LOD3`, lines 435–580)**:
   - Streams $64 \times 64$ metric height/material tiles indexed by 2D Hilbert curve keys (`xy_to_hilbert`) around the active vehicle or walker position.

### Exact Fix Instructions for `ECO-02`
1. Add `qualia-geospatial` and `qualia-sim` to [`webizen-website/native/world-host/Cargo.toml`](file:///c:/github/webizen-website/native/world-host/Cargo.toml).
2. Port [`world_continuum.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/world_continuum.rs) into `webizen-website/native/world-host/src/world_continuum.rs`, anchoring Site 0 at the main Catchment Clearing (`[-22.0, 28.0]`) and chaining the regional study sites (Casuarina Reach, Riparian Gallery, Granite Ridge, Cotter Bend Reserve, Dam Lookout, and the Talbingo / Yarrangobilly alpine corridor sites) along continuous `HermiteCorridorSegment` splines.
3. Replace both `corridor_height_at` and `catchment_height_at` in `webizen-website` with `RegionalCorridorWorld::sample_world_elevation_and_normal_zero_heap`, permanently resolving `DRV-02` and `NAV-01`..`03`.

---

## Issue `ECO-03`: Fold `ecopunk`'s *"Dismount Anywhere"* 4-Mode Exploration Controller & 3D XPBD Physics Into `webizen-website`

### What `ecopunk` Built in [`exploration_controller.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/exploration_controller.rs) and [`physics_continuum.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/physics_continuum.rs)
In `webizen-website`, the human character is permanently frozen inside a seated mesh cluster (`CHR-01`..`04`) and the vehicle cannot be exited or parked. In contrast, `ecopunk` already implemented the complete solution in [`exploration_controller.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/exploration_controller.rs#L1-L460) and [`physics_continuum.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/physics_continuum.rs#L1-L520):
1. **Seamless 4-Mode Exploration State Machine (`ContinuumExplorationSession`)**:
   - `ExplorationMode::RoverDriving`: 64 Hz 4-wheel Ackermann vehicle simulation with Bekker soil sinkage, odometer, surface traction readout, and road corridor telemetry.
   - `ExplorationMode::OnFootExploration` (**Dismount Anywhere**, lines 210–275):
     - Pressing **`E`** whenever the vehicle speed is `< 2.0 m/s` parks the vehicle at its exact 3D world pose (`self.parked_rover = Some(self.rover.state)`), computes the driver-side door offset `2.2 m` perpendicular to the vehicle heading (`door_x = rover.x - sin(yaw) * 2.2`, `door_y = rover.y + cos(yaw) * 2.2`), spawns the articulated 3D human walker on the ground beside the door, and transitions smoothly to on-foot third-person/first-person camera control!
     - While walking on foot, the parked vehicle remains rendered at `parked_rover` in the 3D world. Walking back within `3.5 m` of the parked vehicle and pressing **`E`** boards the vehicle and resumes driving from that exact spot!
   - `ExplorationMode::FieldStudySiteInspection`: Triggered automatically or via prompt within `25 m` of any ecological specimen or civics landmark.
   - `ExplorationMode::Interactive3dSpecimenLoupe`: Pressing **`F`** smoothly transitions the camera into a 5-scale orbital dissection & anatomical peeling loupe (see `ECO-04`).
2. **Water Wading, Swimming Buoyancy & Karst Cave Ceiling Collision (`exploration_controller.rs:58-92, 310-375`)**:
   - Tracks water surface elevation vs. ground bed elevation to transition the walker seamlessly between `SubmersionState::Dry`, `Wading` (depth $> 0.15\text{ m}$ with hydrodynamic drag), `Swimming` (depth $> 1.25\text{ m}$ with Archimedes buoyancy), and `Diving`.
   - Enforces karst cave / rock-overhang / indoor building ceiling height bounds so the walker can walk inside caves, under bridges (`timber-truss-footbridge`), and inside shelters (`community-civic-hall`, `cotter-picnic-shelter`, `commons-rig-workshop`).
3. **Full 3D XPBD Physics, Broadphase BVH & Analytical Landform SDF Colliders (`physics_continuum.rs`)**:
   - Uses `qualia_sim::physics3d` (`BroadphaseBvh`, `ColliderShape3D::Sdf`, `CharacterController::step_character_3d` with 3D capsule slide-and-collide and stair-stepping, `RoverState::step_3d` with 4-corner 3D sphere-cast wheel suspension probes, and `ContinuumBridge3D` coupling rigid bodies to Bekker soil sinkage, Gerstner water waves, and FSPM botanical stem bending when walking/driving through brush).

### Exact Fix Instructions for `ECO-03`
1. Port [`exploration_controller.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/exploration_controller.rs) and [`physics_continuum.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/physics_continuum.rs) into `webizen-website/native/world-host/src/`, replacing the dead `character.rs` / `locomotion.rs` stubs.
2. Wire the **`E`** key (and HUD *"Dismount / Board Vehicle"* button) to `ContinuumExplorationSession::toggle_mount_dismount()`, updating both the vehicle actor root (`parked_rover`) and the articulated human walker actor root (`homo-sapiens` / field ecologist walker) in `QualiaPortal` every frame.

---

## Issue `ECO-04`: Fold `ecopunk`'s 5-Scale Botanical & 3-Layer Vertebrate Anatomical Containers & Specimen Loupe Into `webizen-website`

### What `ecopunk` Built in [`botanical_anatomy.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/botanical_anatomy.rs), [`zoological_anatomy.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/zoological_anatomy.rs), and [`specimen/loupe.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/specimen/loupe.rs)
`webizen-website` has an "Anatomy X-Ray" button in its UI (`index.html`), but clicking it on most species only shows a flat single-mesh exterior because `webizen-website` never integrated `ecopunk`'s multi-scale living anatomical generators and interactive specimen loupe:
1. **4-Scale Botanical Living `.10d` Containers ([`botanical_anatomy.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/botanical_anatomy.rs#L1-L185), 3,633 lines)**:
   - **Scale 1 (`WholeOrganismAndRootArchitecture`)**: Above-ground architectural crown (Leonardo da Vinci pipe model $r_{\text{parent}}^{\eta} = \sum r_{\text{child}}^{\eta}$ with $\eta = 2.49$, Honda branching, phyllotaxis golden angle $137.507764^\circ$) + underground lignotuber (`PO:0025523`), taproot, and Runions space-colonization lateral root network (`PO:0009005`).
   - **Scale 2 (`PeelableStemAndBarkWedge`)**: 6 coaxial cylindrical tissue layers (`PO:0004518` rhytidome outer bark $\to$ `PO:0005043` phellogen $\to$ `PO:0005042` secondary phloem $\to$ `PO:0005597` vascular cambium $\to$ `PO:0005848` sapwood $\to$ `PO:0004525` heartwood) with a $65^\circ$ anatomical dissection wedge exposing microscopic vessel lumens and rays, plus `MRP1` peel targets allowing each bark/vascular layer to peel back interactively!
   - **Scale 3 (`ReproductiveOrganDissection`)**: Longitudinal cross-sectioned *Eucalyptus* hypanthium, woody capsule valves, 4-locule ovary with ovules, central style/stigma, multi-whorl staminal ring, and `MRP1` **operculum anthesis** (bud cap shedding + stamen unfurling + woody gumnut valve dehiscence).
   - **Scale 4 (`FoliarVenationAndCellularHistology`)**: Murray's Law ($\eta = 3.0$) hierarchical leaf venation + microscopic foliar cross-section block exposing waxy cuticle, upper/lower epidermis, guard-cell stomatal apparatus (`PO:0002000`) with substomatal cavity, isobilateral palisade mesophyll (`PO:0005645`), vascular bundle sheath, and schizogenous essential-oil secretory gland cavity (`PO:0025306`)!
2. **Scale 5 Comparative Vertebrate 3-Layer Anatomical `.10d` Containers ([`zoological_anatomy.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/zoological_anatomy.rs#L1-L210), 3,119 lines)**:
   - Covers all 13 Australian fauna archetypes (`MacropusGiganteus`, `OrnithorhynchusAnatinus`, `VombatusUrsinus`, `PhascolarctosCinereus`, `TachyglossusAculeatus`, `DaceloNovaeguineae`, `CacatuaGalerita`, `GymnorhinaTibicen`, `DromaiusNovaehollandiae`, `TiliquaScincoides`, `ChelodinaLongicollis`, `LitoriaCaerulea`, `MaccullochellaPeelii`).
   - Built on an **18-joint PGA Motor skeleton (`SKL2`)** with **3 concentric peelable anatomical layers**:
     - **Layer 0 (`Osteology`)**: Cranium, mandible, cervical/thoracic/lumbar/caudal spine, ribcage, pelvis, **marsupial epipubic bones**, scapula, humerus, radius/ulna, femur, tibia/fibula, calcaneus, and **syndactyl pes**.
     - **Layer 1 (`Myology`)**: Pectoralis, latissimus, biceps/triceps, gluteus, quadriceps, gastrocnemius, and the **elastic Achilles tendon energy-return spring** (for macropod hopping).
     - **Layer 2 (`Integument`)**: Countershaded pelage/plumage/scales with pinnae, rhinarium, and sensory vibrissae.
   - Includes `evaluate_anatomical_layer_peel_zero_heap(integument_peel, myology_peel, osteology_explode)` for real-time zero-heap layer peeling and skeletal explosion!
3. **Interactive 3D Specimen Loupe ([`specimen/loupe.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/specimen/loupe.rs#L1-L420))**:
   - Provides `SpecimenLoupeSession` with 5-scale camera presets (`WholeOrganism`, `RootAndSoilHorizons`, `StemBarkHistologyWedge`, `FloralAndFruitDissection`, `FoliarVenationAndStomata`), seasonal phenology slider (`month: 1..12` driving `EONT1` flowering/fruiting/bark-shedding weights), allometric growth slider (`Seedling`, `Sapling`, `Mature`, `VeteranHollowBearing`), and SHACL/N3 deontic custodial affordances (`InspectAndRecord`, `GuidedSeedCollection`, `FireSeasonRestriction`, `CulturalHeritageSanctuary`).

### Exact Fix Instructions for `ECO-04`
1. Port [`botanical_anatomy.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/botanical_anatomy.rs), [`zoological_anatomy.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/zoological_anatomy.rs), and [`specimen/loupe.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/specimen/loupe.rs) into `webizen-website` (or invoke them via the workspace build pipeline to emit the multi-scale `.10d` layers into each `C:\github\eco-intent\<species-slug>\dist\` package).
2. Connect `webizen-website`'s **Species Drawer** and **Anatomy X-Ray** toggle to `SpecimenLoupeSession` and `evaluate_anatomical_layer_peel_zero_heap`, adding the **5-Scale Botanical Selector (`Scale 1..4`)**, **3-Layer Vertebrate Peel Sliders (`Integument` / `Myology` / `Osteology Explode`)**, **Seasonal Phenology Slider (`Jan..Dec`)**, and **Growth Stage Slider (`Seedling..Veteran`)**.

---

## Issue `ECO-05`: Comprehensive Asset Upgrade Checklist (Fixing Low-Poly / Flat-Tinted `.10d` Containers Across `webizen-website`, `poiesis/*`, and `eco-intent/*`)

To ensure every asset in the unified `webizen-website` environment meets the **Holographic 10D v2 (`HOLO` `0x0306`) + PBR (`MAT1`/`MAT4` + `UV01`)** quality contract:

1. **Remove Muddy Runtime `species_tint` Multipliers on Vertex-Colored Assets (`SPC-05`)**:
   - In [`native/world-host/src/instances.rs`](file:///c:/github/webizen-website/native/world-host/src/instances.rs#L194-L246), stop multiplying pre-colored botanical/fauna `.10d` vertex colors by dark `[0.22, 0.36, 0.24]` instance tint vectors; pass `[1.0, 1.0, 1.0, 1.0]` for vertex-colored / PBR assets and use gentle $\pm 6\%$ per-instance hue/value variation for natural canopy diversity.
2. **Fix Per-Instance Triangle Budget Accounting (`SPC-04`)**:
   - In [`native/world-host/src/streaming.rs`](file:///c:/github/webizen-website/native/world-host/src/streaming.rs#L278-L320) (`bind_budgeted_resident`), deduct the prototype mesh's full triangle count **once** when the GPU prototype is resident, plus a small per-instance cost (`12` triangles) for instanced placements (`append_scene_placements`), and increase `DEFAULT_SCENE_TRIANGLE_BUDGET` from `360_000` to `2_500_000` on desktop WebGPU so all 30 species and 17 made-world assets render simultaneously.
3. **Compile & Deploy the Missing `homo-sapiens` Rigged `.10d` LODs (`CHR-03`)**:
   - Run the human anatomical & clothing generator (combining [`ecopunk/crates/ecopunk-terrain/src/cad_actors_corridor.rs`](file:///c:/github/ecopunk/crates/ecopunk-terrain/src/cad_actors_corridor.rs#L1520-L2154) and [`C:\github\eco-intent\homo-sapiens`](file:///c:/github/eco-intent/homo-sapiens)) to populate `C:\github\eco-intent\homo-sapiens\dist\homo-sapiens-pbr.10d` and `dist/lods/homo-sapiens-streaming-{high,mid,low,impostor}.10d` with the 18-joint `SKL2` locomotion skeleton (`locomotion.rs`).
4. **Upgrade All 30 `C:\github\eco-intent\*` Species Packages with Multi-Scale Anatomy & `SKL2` Rigging**:
   - Ensure every botanical package under `C:\github\eco-intent\<flora-slug>\dist\` includes the 4-scale `botanical_anatomy.rs` sub-meshes (`EONT1` Plant Ontology tags, `MRP1` bark-peel and operculum-anthesis morphs, and `SKL2` wind-sway joints driven by `evaluate_flora_wind_sway`).
   - Ensure every zoological package under `C:\github\eco-intent\<fauna-slug>\dist\` includes the 3-layer `zoological_anatomy.rs` sub-meshes (Layer 0 Osteology, Layer 1 Myology, Layer 2 Countershaded Integument) and 18-joint `SKL2` skeleton driven by `evaluate_fauna_behavior`.
5. **Verify Every Sealed Output with `synth_validate_model` & `synth_verify_outputs`**:
   - Confirm that every `.10d` in `_site/assets/models/`, `_site/poiesis/*/dist/`, and `_site/intenteco/*/dist/` carries `FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE = 0x0306` (`HOLO`), `MAT1`/`MAT4` PBR descriptors, `UV01`, and a companion `.q42` vault.
