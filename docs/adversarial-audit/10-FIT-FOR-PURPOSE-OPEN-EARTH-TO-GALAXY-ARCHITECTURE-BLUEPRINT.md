<!-- Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 -->

# 10 — Fit-for-Purpose Open Earth-to-Galaxy Architecture Blueprint

**Copyright (c) 2026 Timothy Charles Holborn | https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com | License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) preserving moral and material interests (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)).**

**Human-Rights Vocabulary Note:** This blueprint strictly uses human-rights agreement vocabulary (*human rights, human dignity, human agency, natural person, moral and material interests of the author, sanctuary / selfhood, Permissive Commons*) and omits prohibited political-absolutism terminology.

**Purpose:** Concrete, zero-shortcut architectural specification resolving every systemic defect documented in Reports [`00`](file:///C:/github/webizen-website/docs/adversarial-audit/00-EXECUTIVE-SYNTHESIS-AND-PIPELINE-FAILURE-MAP.md)–[`09`](file:///C:/github/webizen-website/docs/adversarial-audit/09-VERIFICATION-THEATER-FALSE-GATES-AND-UPSTREAM-SEAM-AUDIT.md). This document defines how to replace the hardcoded, recompile-locked Cotter Bend diorama with:
1. **A true zero-recompile, data-driven Construct runtime** shared across Browser WASM and Native `Aether` + `Etalon` + `Poet` (`.qap`).
2. **A Google Maps / OpenStreetMap-grade, multi-layer continuous Open Earth** spanning zoom `z0`–`z20` globally.
3. **A seamless `1 cm` → `6,371 km` Earth → Solar System → 3D Milky Way Galaxy continuum** with real parallax, Gaia/HYG octree streaming, and split-precision floating origin.
4. **Authentic visual/asset pipelines and non-theater acceptance gates** that make it impossible to ship headless stumps, tilted sheds, stretched mannequins, or `gate_passed: false` receipts under green badges.

---

## 1. Pillar 1 — Zero-Recompile Dynamic Construct Runtime (Eliminating Rust Lock-In)

**Fixes:** Reports [`01`](file:///C:/github/webizen-website/docs/adversarial-audit/01-RUST-RECOMPILE-LOCKIN-AND-PACKAGED-DIORAMA-PATHOLOGY.md), [`05`](file:///C:/github/webizen-website/docs/adversarial-audit/05-RUNTIME-SUBSYSTEMS-UNWIRED-CODE-STUBS-AND-UX-FAILURES.md), [`06`](file:///C:/github/webizen-website/docs/adversarial-audit/06-WEBIZEN-WEBSITE-DATA-PACKS-ARTIFACTS-AND-SITE-AUDIT.md).

### 1.1 Architectural Separation: Compile-Once Engine vs. Live Data & VibeScript

The compiled Rust binary (`WorldCanvasCore` + thin WASM or Native `Aether` shell) MUST know **zero place names, zero species slugs, zero vehicle brands, zero asset SHA-256 arrays, zero texture UV boxes, zero regional pack anchors, and zero Cotter height formulas**.

```mermaid
flowchart LR
    subgraph Engine["Compile-Once Engine (WorldCanvasCore — Zero Scene Facts)"]
        Core["OCS + Floating Origin + Render Graph\n+ XPBD Physics + SKL2 GPU Skinning\n+ VibeScript PoetSnapshot VM\n+ Q42/HMC/PMTiles/COG Streaming"]
        TA["Immutable Root Trust Anchor ONLY\n(Ed25519 + ML-DSA-87 Root Pubkey)\nReal KMS/Offline Custody in Release"]
    end

    subgraph Data["Live Editable World Data (Zero Rust Recompile)"]
        Dir["Signed Mirror Directory (.q42)\nResolves quala://, /intenteco/, /poiesis/,\nR2 CDN, Local :4242, Peer Pods"]
        Cart["Cartridge / Construct Manifest (.q42.yaml / .q42)\nReal fetch & mount of q42_volumes,\nhmc_bundles, vibe_scripts, layer stacks"]
        Vibe["Live .vibe / .vbc Scripts\nEvaluated via PoetSnapshot\n(HUD, Camera Rules, Simulation, Realism Rig)"]
        HMC["Content-Addressed .hmc / .10d / .pmtiles / .m64\nVerified via Directory/Manifest Merkle Root"]
    end

    TA --> Dir --> Cart
    Cart --> Vibe --> Core
    Cart --> HMC --> Core
```

### 1.2 Mandatory Deletions & Refactors
1. **Delete all hardcoded digest & scene tables from Rust:**
   - Remove `IN_REPO_MANIFEST_DIGESTS` (`manifest_pins.rs`), `COMMUNITY_GROUNDS_DIGESTS` (`era_vehicles.rs`), `CLINICAL_ANATOMY_PINNED_DIGESTS` (`anatomy_atlas.rs`), `COTTER_8_DEM_TILES` (`wasm_stream.rs`), `OFFLINE_REGIONAL_PACKS` (`zone_routing.rs`), `CELESTIAL_ASSETS` (`celestial_bodies/catalog.rs`), `features_data.rs` const slices, `vehicle_placements.rs` `include_str!` YAML, and untracked `slot_sync_canopy.rs`.
   - Replace `build_default_signed_directory()` (ephemeral in-RAM self-signing) with a **signed external `.q42` directory** signed by an offline/KMS-held release key — keeping *only* the public root trust anchor in the engine (supporting key-rotation certificates signed by the root without recompiling!).
   - Stop hashing all `native/*.rs` into `runtime-identity.q42.yaml` for content updates; decouple **engine build identity** (versioned rarely) from **world/cartridge/asset publication signatures** (updated live at any time).
2. **Make `load_boot_cartridges` actually load cartridges:**
   - Fetch, verify (Merkle/SHA-256 from the cartridge signed under the root trust chain), and mount **every** declared `q42_volumes`, `hmc_bundles` (TOC-first via HTTP `206` Range — never downloading 630 MB eagerly!), and `vibe_scripts` — not just `realism-rig`.
   - Pass **all 12 `realism_rig` fields + `harding_flash_guard_hz_max`** into `QualiaPortal` (not just 2 fields).
   - Remove `include_str!` baking of `drive-simulation.vibe`, `hud-layout.vibe`, and `hud-style.vibe` so live edits take effect on reload or hot-swap via `PoetSnapshot`.
   - Delete remaining string-scraping (`extract_number_after("let f0 =")` in `hmc_physics/actuation.rs`, `strip_prefix` YAML parsers in `vehicle_placements.rs` and `zone_routing.rs`).
3. **Collapse duplicate subsystems into ONE canonical owner per responsibility:**
   - **Physics:** One deterministic 64 Hz `etalon-sim` (`XPBD` + `QuadBvh64` + `CharacterController` + `LandVehicle6Dof` + `navmesh/funnel`) — retire duplicate `hmc_physics`, `play/physics`, and dead `scatter_physics_ring.rs`.
   - **Vehicles & Dismount:** Reuse `poiesis/game-demo`'s 8-point PGA `Motor` hitch/wheel contact binding (`drive_contacts.rs`) + `rig_workshop.rs` + `ecopunk`'s `ContinuumExplorationSession` ("Dismount Anywhere") fed strictly by `.hmc`/`.q42` vehicle descriptors (zero hardcoded Passat/Jayco IDs).
   - **Camera:** One single-owner `CameraDirector` evaluated once per frame with `SE(3)` SLERP, Reverse-Z infinite frustum, 5-ray spring-arm collision, and `0 m` eye-pivot hiding the avatar in 1st-person — retire the 4 competing writers (`camera_ctrl`, `camera_sync`, `interaction_camera`, `space_camp_camera` mutations).
   - **Streaming:** One `HmcChunkStreamer` using `webizen_worker_bg.wasm` *for HTTP `206` Range too* (removing the skip in `asset-worker.js:182-184`) and wiring `webizen_gis_bg.wasm` for actual COG/JP2/LAZ/PMTiles decoding.
   - **Native + WASM Parity (`REQ-CORE-03`):** Extract platform-free `world-canvas-core` with zero `web_sys`/`js_sys`/`wasm_bindgen` imports so the identical core compiles natively inside `Aether` + `Etalon` + `Poet` (`.qap`) and mounts `webizen-browser`'s `place-studio` / `scenario-studio` authoring workflows directly.
4. **Fix production edge serving (`wrangler.jsonc`):**
   - Switch `main` in [wrangler.jsonc](file:///C:/github/webizen-website/worker/wrangler.jsonc) from `tooling/cloudflare-worker/tile_proxy.mjs` to [worker/src/index.mjs](file:///C:/github/webizen-website/worker/src/index.mjs), bind `WEBIZEN_ASSETS_R2`, populate `MIRROR_ORIGINS`, and expand `run_worker_first` to cover `/tiles/*`, `/intenteco/*`, `/poiesis/*`, `/humancentrichealth/*`, `/assets.webizen.au/*`, and `*.pmtiles`/`*.hmc` byte-range routes with COEP/CORP/COOP headers.
   - Fix `tooling/world_server.py` to resolve `/humancentrichealth/` and avoid serving stale `publication/generated/world.q42` ahead of `current.json`.

---

## 2. Pillar 2 — Google Maps / OpenStreetMap-Grade Multi-Layer Open Earth

**Fixes:** Reports [`02`](file:///C:/github/webizen-website/docs/adversarial-audit/02-OPEN-EARTH-GIS-OSM-SLIPPY-TILES-AND-LAYER-FAILURES.md), [`06`](file:///C:/github/webizen-website/docs/adversarial-audit/06-WEBIZEN-WEBSITE-DATA-PACKS-ARTIFACTS-AND-SITE-AUDIT.md), [`08`](file:///C:/github/webizen-website/docs/adversarial-audit/08-POIESIS-225-REPO-MADE-WORLD-CORRIDORS-AND-ORBITAL-AUDIT.md).

### 2.1 One Unified 3D Planetary Globe & Multi-Zoom Tile Engine (Kill the 2D/3D Split-Brain)

Retire the isolated 2D HTML `<canvas>` map (`australia_map`) as a separate disconnected engine. Render **one unified WGS84 / GDA2020 ellipsoidal Earth** that operates seamlessly both as a top-down Google Maps / OSM-style map (`tilt = 0°`, curved vector labels, search/bookmarks, layer stack) and as an eye-level 3D world (`tilt = 90°`, terrain, roads, buildings, trees, water).

| Zoom / Altitude Band | Spatial Addressing | Elevation / Terrain Source | Vector / Feature Source | Renderer / Streaming Owner |
|---|---|---|---|---|
| **Global (`z0`–`z8`, `> 25 km`)** | 6-face **Cubed-Sphere / HEALPix** quadtree (reusing `vibe::cosmic::nested`) | Global **GEBCO bathymetry + Copernicus GLO-30 / SRTM** `.pmtiles`/`.m64` pyramid | Global coastlines, borders, major rivers, cities, biomes (`PMTiles v3` + `MVT`) | `PortalGpu` spherical CDLOD + Rayleigh/Mie limb sky |
| **Regional (`z9`–`z14`, `1 km`–`25 km`)** | **Web Mercator / WGS84 quadtree** projected onto ECEF ellipsoid | **GA ELVIS 5 m / 1 m DEM** (Australia) / **Copernicus 30 m** (Global) streamed via HTTP `206` Range (`COG`/`GeoTIFF`/`Terrarium`) | **Real OSM / Overture / ACTmapi / NSW FSDF `PMTiles v3` (`MVT`)** roads, rail, waterways, landuse, buildings, POIs | Real **GPU CDLOD quadtree** (`webizen-render::geo_viewport` + `locus-geospatial-codecs`) — **no phantom counts** |
| **Local Street / Site (`z15`–`z20`, `0`–`1 km`)** | Local Tangent **ENU (`f64 → f32`)** anchored at exact requested `(lat, lon, h)` | `1 m` LiDAR DEM + selective near-field `30 cm` `.m64` morphology + `HermiteCorridorSegment` cut-and-fill batter blending | Curved road ribbons, sidewalks, curbs, bridges, culverts, guardrails, extruded/`.hmc` buildings, trees, parcels | `geodesy-spatial-analysis` + `ecopunk` `build_engineered_road_and_furniture` + `AREF`/`IOVR`/`INST` `.hmc` kits |

### 2.2 Reuse the 158 Files / 50,698 Lines of Existing Upstream Geospatial Code
Do **not** write new duplicate GIS parsers. Wire the already-built pure-Rust engines:
- **`qualia-geospatial`:** `corridor.rs`, `geotiff.rs`, `jp2_wavelet.rs`, `hilbert.rs`, `raster_m64/`, `wms_streamer.rs`, `wfs.rs`, `ocs_geodesy.rs`.
- **`hypermedia-production/crates/locus-geospatial-codecs`:** `tiles/pmtiles/archive.rs`, `tiles/mvt/proto.rs`, `geotiff/cog.rs`, `jpeg2000/`, `formats/lidar/laz.rs`, `formats/landxml.rs`, `formats/kml.rs`, `telemetry/{aircraft,vessels}.rs`.
- **`hypermedia-production/crates/geodesy-spatial-analysis`:** Add to `Cargo.toml` for `cut_and_fill_corridor.rs`, `corridor_geomorphology.rs`, `morphometry.rs`, `network_topology.rs`, `kriging.rs`.
- **`qualia-core-db/crates/webizen-render/src/geo_viewport/mvt_pmtiles_curved_labels.rs`:** Real curved road/river/place labeling projected onto the 3D viewport and top-down map mode.
- **`world-gis-chunk` (`webizen_gis_bg.wasm`):** Actually invoke its lazy decoders from `geo_cdlod.rs` / `tile_region` when panning/zooming.

### 2.3 Real Composable Layer Stack (Toggleable Without Recompile, Consent-Gated)
Drive layers declaratively from a signed `geospatial-layers.q42` catalog (default-deny `0` external requests pre-consent, showing host, license, and attribution before opt-in):
1. **Base Maps:** OSM Vector Streets (`PMTiles v3`/`MVT`), Satellite/Aerial (`COG`/`WMTS`), Topo/Hillshade + Contours (computed on GPU from live DEM).
2. **Physical Earth:** Hydrology (`water.bin` + flow lines + `DualSurfaceHydroColumn`), SLGA 6-Horizon Soils (`slga_soil_horizons.cbor`), Geology/Lithology, Space Weather / Auroral / `.emf` Spectral Overlays.
3. **Biosphere:** Live ALA/GBIF occurrence heatmaps + biome ranges, Vegetation (`ACTmapi` / `SVTM`), Fire scars & recovery (`Mode 0x02` deltas).
4. **Civic, Civics & Socioeconomic:** Real spatial choropleths joining `data/ewm/abs/` (SA2 CPI/ERP), `international/` (OECD, World Bank, WHO), and WellFair indicators directly onto ASGS/boundary polygons; `civics.au` community grounds, custodianship charters, and SHACL-gated social-group **Semantic Bookmarks**.
5. **Bitemporal Time Slider (`1788..2050`):** Evaluates the 4-stratum bitemporal clock (`valid_time_tai_s`, `tx_time_s`, `branch_q`), removing modern roads/dams in `1834` and showing counterfactual commons in `2050` — eliminating the fake `y = -500 m` prop-stowing hack and eliminating the 74/150 zone misrouting (`Perth` loads **Perth** real DEM + OSM, never `omeo-1834`!).

---

## 3. Pillar 3 — Seamless Surface → Orbit → Solar System → 3D Galaxy Continuum

**Fixes:** Report [`03`](file:///C:/github/webizen-website/docs/adversarial-audit/03-SOLAR-SYSTEM-TO-GALAXY-CONTINUUM-AND-OCS-AUDIT.md).

### 3.1 Split-Precision Hierarchical OCS Coordinate Engine (Zero Fake Shells, Zero Scale Walls)

Wire `qualia-geospatial/src/ocs_geodesy.rs` (`OcsGalacticPose64` + IAU J2000→Galactic matrix) and fix every scale threshold to physically real astronomical distances:

| Regime | Real Spatial Scale | Canonical Frame | Precision Strategy (`f64` / Split `i64+f32` → Camera-Relative `f32`) |
|---|---|---|---|
| **Local ENU** | `10^-2 m` – `10^4 m` | Tangent ENU at `(lat, lon, h_ellipsoid)` | Subtract camera `f64` **XYZ** (including `Y` altitude!) before GPU `f32` cast; rebase **all** meshes, terrain tiles, vehicles, physics bodies, and particles atomically — not just empty slices! |
| **Planetary WGS84** | `10^4 m` – `10^8 m` | Geocentric ECEF (`R⊕ = 6,371,010 m`) | Continuous spherical CDLOD subdivision — **zero swap to a `366 KB` UV sphere, zero `[24, 175] km` shell compression, zero hiding `MESH_EARTH_ATMOSPHERE`**. Smoothly curve horizon up to real `167.48°` at `38.2 km`. |
| **Heliocentric ICRF** | `10^8 m` – `10^{15} m` (`~0.1 ly` / Oort inner) | Sun-centered J2000 ICRF | Real **Meeus / VSOP87 / ELP2000-82** positions from `astro_and_diag_lenses.rs` (plus fixed `astrometry_adapter.rs` Horizons URL); planets at real radii/distances rendered cleanly via **Reverse-Z Infinite `Depth32Float`** (`z_ndc = near / z_view`, single frustum from `0.05 m` leaf to `384,400 km` Moon to `AU` planets). |
| **Galactic / Interstellar** | `10^{15} m` (`~0.1 ly`) – `10^{21} m` (`~32 kpc`) | Galactic Barycentric (`OcsGalacticPose64`: `i64` parsec/cell + `f64` intra-cell offset) | **Fix `HELIOCENTRIC_TO_GALACTIC_M` from `1.0e12 m` (`6.68 AU`!) to `~1.0e16 m` (`~1.06 ly`)**! Logarithmic / exponential warp propulsion (`v(t)` scaling smoothly from `10 m/s` → `c` → `kpc/s`) so traveling to Alpha Centauri (`4.37 ly`) or Sagittarius A* (`26.67 kly`) takes seconds, not 20,188 years! |

### 3.2 Real 3D Galactic Navigation (Replacing the 79-Star 2D `<svg>` Dome)
1. **Retire `<svg id="hyg-star-dome-svg">` as the primary star renderer.** Move star rendering to a **GPU instanced point/billboard shader** consuming true 3D Cartesian parsec coordinates `(x_pc, y_pc, z_pc)` relative to the camera's `OcsGalacticPose64` — giving genuine 3D parallax as you fly past Alpha Centauri, Sirius, Vega, Betelgeuse, and Orion!
2. **Stream a real 3D HEALPix Stellar Octree** (HTTP `206` Range-addressable `.q42`/binary shards):
   - Level 0–1 (boot, `< 200 KB`): HYG v4.2 bright stars (~`10,000` stars with verified HIP IDs, B-V temperature, luminosity, distance, spectral class — **replacing the scrambled 61-star `starfield.rs` table!**).
   - Level 2–5 (on-demand interstellar zoom): Gaia DR3 / Hipparcos + NASA Exoplanet Archive catalogs as consented streamed octree tiles.
3. **Render real Galactic Structure:** Procedural/data-grounded Milky Way spiral-arm dust/density volumetric layer (`astro_and_diag_lenses.rs` + Etalon raymarch pass), Sagittarius A* landmark frame, constellation 3D depth-lines toggle, ecliptic/galactic coordinate grids, and clickable 3D star-system entry (`Select Star → Warp → Enter Star's Heliocentric ICRF Frame → Descend to Exoplanet`).
4. **Fix dirty `camera_ctrl.rs` pitch clamp:** Restore sky look-up in `ObserveOrbit` (`min_pitch = -1.45` rad, not `+0.05` rad!).

---

## 4. Pillar 4 — Authentic Visual Pipeline, Asset Remediation & Non-Theater Gates

**Fixes:** Reports [`04`](file:///C:/github/webizen-website/docs/adversarial-audit/04-RENDERING-PIPELINE-SHADERS-AND-VISUAL-QUALITY-AUTOPSY.md), [`07`](file:///C:/github/webizen-website/docs/adversarial-audit/07-ECO-INTENT-225-REPO-ASSET-AND-BIOSPHERE-CORPUS-AUDIT.md), [`08`](file:///C:/github/webizen-website/docs/adversarial-audit/08-POIESIS-225-REPO-MADE-WORLD-CORRIDORS-AND-ORBITAL-AUDIT.md), [`09`](file:///C:/github/webizen-website/docs/adversarial-audit/09-VERIFICATION-THEATER-FALSE-GATES-AND-UPSTREAM-SEAM-AUDIT.md).

### 4.1 Immediate Rendering & Visual Defect Fixes
1. **Trees & Foliage:** Revert/delete dirty `slot_sync_canopy.rs` heuristic; author real multi-material bark + drooping lanceolate alpha-cutout eucalypt cards inside `eco-intent` `.10d` assets (zero disconnected vertex deletion!). Wire `wind_field.rs` and `cohort_deform.rs` for real GPU canopy wind sway.
2. **Vehicles, Campers & Buildings:** Revert dirty charcoal-black clamp in `slot_sync_materials.rs`; expand `catchment_fetch.rs` to fetch PBR textures for **all** admitted vehicles/buildings/props (not only species!). Enforce plumb structure orientation (`rotX = rotZ = 0` or authored upright) inside `portal_bind.rs` & `portal_fast.rs` (not just `slot_sync.rs`).
3. **Water, Roads, Sky & Shadows:** Route `catchment-600m-water.10d` through `portal.set_water_geometry` (`WATER_SURFACE_WGSL`) instead of an opaque static mesh slot; lift/conform road ribbons cleanly with depth bias to eliminate black seam cracks; expose `celestial_sky::set_weather_regime` so sky clouds/weather actually vary (replacing fixed `sun_radiance = 1.65`); restore directional ground contact shadows across both backends.
4. **Skeletal Rigging (`SKL2`):** Store and load **real authored rest poses and inverse-bind matrices** in `qualia-core-db` `skl2_runtime.rs` and `webizen-website` `skl2_palette.rs` (deleting synthetic `+Y` stacked bones & sine hacks!). Replace `build_crowd_mesh_geometry` 4-sided origami pillars with real asset meshes. Hide the Explorer avatar mesh when `third_person == false` in `character_placement.rs`. Unify WebGL2 bone palette capacity (`2,048` vs `4,096`).
5. **Wire Already-Fixed Upstream Passes (Or Delete Dead Shaders):** Wire `svt_feedback`, `volumetric_fog`, `wind_field`, `indirect_slab_cull`, `meshlet_dag_gpu`, `cohort_deform`, and `prism_webgl2` in `world-host` / `PortalGpu`, feed `slot_buffers` into `DdgiRuntimeGpu::ensure_bvh_updated`, and delete duplicate uncompiled `plenum_holo_raymarch.wgsl` / `etalon_tile_emf_v1_1.wgsl`.

### 4.2 Asset Corpus Remediation (`eco-intent` + `poiesis`)
1. **Replace stub cohorts (never rubber-stamp with structural CRCs):**
   - Replace `18/18` `eco-intent` layer-cake/line terrain & river repos with real DEM/hydrology `.m64` + `.pmtiles` pipelines (not standalone toy discs!).
   - Replace `22/22` `poiesis` `504 m` pancake highway corridor stubs with real `HermiteCorridorSegment` spline definitions consuming OSM/FSDF centerlines and live terrain batter blending (`geodesy-spatial-analysis`).
   - Replace `1`-keyframe static `SKL1` sections (`323/323`!) with real multi-frame animation clips (walk/hop/fly/swim/forage/idle) or explicitly remove spurious `SKL2` from static buildings, utilities, sculptures, and planets.
   - Transcode `681/681` uncompressed raw RGBA8 KTX2 textures into real compressed BasisU/UASTC/ETC1S mip pyramids (`>= 1024²`–`2048²` for heroes, stripping bloated `256²` stubs and `90%` `TOPO`/`SPAT` wire overhead).
   - Remove trademarked brand slugs (`REQ-GOV-03`), fix the watermarked unused `celestial-earth/previews/surface-albedo.png`, repair the 5 lexicon-broken `.q42` vaults (`history-exhibit-01`, `tim-field-camp.q42`), replace empty `data_act_sportsground_assets.json` (`40 × {}`), deduplicate the 4× `28,996`-line `realms/*.n3` files, and author genuine per-domain `source/actuation.vibe` scripts (zero `asset_class: "flora"` on Sun/Earth/Kangaroo; zero `morph_respiratory_or_service` on spacecraft!).
   - Seal genuine distinct **Film / Open-World Game / Cartoon** derivatives (zero byte-identical copies!) and complete missing `source/custodianship.n3` + `L0..L6QuantumPhysics` declarations + `https://ns.civics.au/` migration.

### 4.3 Non-Theater Verification Gates (Mandatory Before Any Future `PASS` or `[x]`)
1. **`anti_mock_gate.py`:** Parse linked JSON receipts and **fail closed** if `gate_passed != true`, `violations_count > 0`, `receipt_sha256` mismatches, or row `all_gates_passed != true`. Close `_EMPTY_SHA256_RUST_RE` gaps (`Default::default()`, `String::from("")`, `[0u8; 32]`). Enforce receipt-to-current-WASM SHA-256 freshness!
2. **Corpus Gate (`verify_corpus_hmc.py`):** Gate real `clip_keyframes > 1` for articulated assets, `0` spurious `SKL2` on static/celestial assets, compressed KTX2 (`supercompression != 0`), hero texture resolution `>= 1024²`, non-identical derivative digests, `non_render_ratio <= 0.15`, `min_y` datum tolerance, unique non-boilerplate `.vibe` hashes, and `"human_review_status" != "unreviewed_publish_as_is"`.
3. **Live Browser Gates (`verify_*.mjs`):**
   - Assert `externalRequests.length === 0` **at the end of the entire run** (never 600 ms boot!).
   - Update camera telemetry on every frame (even without `?diag=1`) and assert real `WASD`, drag `pitch`, wheel `zoom`, and `driveState.mode === "drive"` deltas.
   - Enforce realistic FPS floors, `cooked_10d_meshes > 0`, `palette_uploads > 0`, `m64_cells > 0`, `Field Guide` populated (`> 0` / drawer row count), mobile chrome coverage `< 25%`, bone-length stretch ratio `<= 1.15×`, and plumb upright buildings.
   - Add end-to-end **Open Earth** tests (load `>= 4` globally separated coordinates — e.g. Cotter, Perth, Daintree, London — proving distinct real elevation profiles, OSM vector tiles, layer toggles, and zero fallback to `omeo-1834`) and **Earth → Orbit → Solar System → Galaxy** tests (continuous horizon curvature at `38.2 km`, real 3D parallax moving past Alpha Centauri, non-zero star pixels, and `OcsGalacticPose64` precision).
   - Keep `"art_approval": "PENDING_HUMAN_REVIEW"` strictly blocked until Timothy reviews fresh rendered captures from the exact SHA-256-matched WASM build.

---

## 5. Recommended Execution Sequence (Phases 0 → 5)

| Phase | Goal | Unblocks |
|---|---|---|
| **Phase 0: Stop the Bleeding** | Fix `anti_mock_gate.py` JSON parsing; revert harmful dirty hacks (`slot_sync_canopy.rs`, charcoal camper clamp, `offline_tiles: true`, `min_pitch = +0.05`); delete stale `world.q42` & fix `wrangler.jsonc` → `worker/src/index.mjs`; fix `skl2_runtime.rs`/`skl2_palette.rs` real IBMs + hide Walk avatar in 1st person. | Honest gates, working prod edge routing, no stumps/charcoal camper/tilted sheds/stretched mannequins. |
| **Phase 1: Zero-Recompile Runtime** | Remove `manifest_pins.rs` & duplicate SHA-256 Rust tables; wire real `load_boot_cartridges` for `q42_volumes` + TOC-first `hmc_bundles` + all 12 `realism_rig` fields; collapse duplicate physics/vehicle/camera/streaming stacks into single canonical owners; wire `poiesis/game-demo` vehicle/journal systems. | Adding places/assets/layers/scripts never requires recompiling Rust. |
| **Phase 2: Open Earth (`z0..z20`)** | Wire `qualia-geospatial` + `locus-geospatial-codecs` + `geodesy-spatial-analysis` + `webizen-render::geo_viewport` + `webizen_gis_bg.wasm`; replace isolated 2D `australia_map` + 4 `1 km` squares with one continuous WGS84 cubed-sphere/quadtree globe streaming real DEM + OSM `PMTiles v3`/`MVT`; wire full toggleable layer stack & bitemporal `1788..2050`. | Navigable Google Maps / OSM-grade open Earth anywhere on the planet. |
| **Phase 3: Earth → Solar System → 3D Galaxy** | Wire `OcsGalacticPose64`, fix `HELIOCENTRIC_TO_GALACTIC_M` (`1e16 m`), rebase XYZ atomically across all regimes, implement Reverse-Z infinite frustum & continuous spherical planet rendering (no `366 KB` marble swap), replace `<svg>` star dome with GPU 3D HYG/Gaia HEALPix octree + Milky Way structure + log-warp navigation. | True seamless navigation from a leaf at Cotter to Alpha Centauri & Sagittarius A*. |
| **Phase 4: Asset Corpus & Upstream Pass Wiring** | Wire upstream `svt_feedback`, `volumetric_fog`, `wind_field`, `indirect_slab_cull`, `meshlet_dag_gpu`, `cohort_deform`, `prism_webgl2`; route water through `WATER_SURFACE_WGSL`; replace stub terrains/corridors, 1-keyframe `SKL1`s, raw `256²` KTX2s, boilerplate `.vibe`s, watermarked Earth albedo, and 5 broken `.q42` vaults. | Authentic visual realism & semantic integrity across all 450 asset repos. |
| **Phase 5: Native `.qap` Unification & Human Sign-Off** | Decouple `world-canvas-core` from `web_sys`/`js_sys` so identical Constructs mount natively in `Aether` + `Etalon` + `Poet` (`.qap`); run non-theater dual-backend WebGPU/WebGL2/mobile + Open Earth + Galaxy gates; present fresh SHA-locked captures for human visual acceptance. | Production-ready human-centric Webizen platform. |
