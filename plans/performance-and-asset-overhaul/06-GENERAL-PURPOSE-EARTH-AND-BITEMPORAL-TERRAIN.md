# 06 — General-Purpose Planetary Earth & Four-Stratum Bitemporal Environment Architecture

**Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0**  
**Work Packets:** `WP-21`, `WP-22`, `WP-23`, `WP-24`

---

## 1. Why "Earth" Is Currently a Bespoke Single-Valley Diorama Instead of a General-Purpose Planet

Auditing `ocs_frames.rs`, `celestial_bodies.rs`, `locomotion.rs`, `world_grid.rs`, `tile_region.rs`, `plenum_world_expansion.rs`, `computational-grid.n3`, `base-tile-morphology.n3`, and `plenum-world-index.n3` revealed **six structural flaws** that prevent Earth from functioning as a general-purpose environment across space and time:

1. **Two Disconnected Objects Separated by a `15 km` Camera Far-Plane Wall (`celestial_bodies.rs:88-95`, `locomotion.rs:32`):**
   - Below `10 km` (`ScaleRegime::LocalEnu`), Earth is **not** a planet: it is a single flat `600 m × 600 m` baked mesh (`catchment-600m-lod0.10d`, hard-clamped at `CATCHMENT_HALF_SPAN_M = 298.0 m`) floating in empty void.
   - Above `10 km` (`PlanetaryWgs84` / `HeliocentricIcrf`), `QualiaPortal`'s camera has a hardcoded `CAMERA_FAR_PLANE = 15 km` and `CAMERA_MAX_ZOOM = 5 km` (`celestial_bodies.rs:88-91`)—which **cannot hold a `6,371 km`-radius Earth**! Instead, `celestial_bodies.rs` fakes orbital views at `VISUAL_ORBIT_ZOOM = 3,600 m` using a rigid unit-sphere `celestial-earth.10d` while hiding local water (`set_space_water_hidden`). There is **zero continuous spherical-to-regional-to-local terrain**: you cannot descend from orbit into any chosen place on Earth, nor even drive `400 m` outside the Cotter campsite box!
2. **Cotter Bend's Specific Creek Sine-Wave Is Hardcoded Into the Generic Player & Vehicle Engines (`locomotion.rs:109-150`, `vehicle.rs:817-858`):**
   - Despite `locomotion.rs:3` claiming *"Generic player only: no per-scene or per-species hardcoding"*, line 109 hardcodes `catchment_river_x(z) = (z * 0.044).sin() * 10.0 + ...` and `core_height(x, z)` directly into the universal player controller! Stepping onto any other coastline, plain, city, alpine ridge, or desert on Earth still evaluates Cotter Bend's river valley!
3. **150 Australian Zones & 7 Biomes Sit in `plenum-world-index.n3` With No Continuous Earth Underneath Them:**
   - `plenum-world-index.n3` declares 150 WGS84-anchored zones and 7 biomes (`Canberra Basin`, `Snowy High Country`, `Daintree & Coral Coast`, `Noosa Wallum`, `Northern Rivers Caldera`, `Sydney Harbour`, `Nullarbor & Bunda Cliffs`) plus highway corridors (`Hume`, `Pacific`, `Bruce`, `Great Ocean Road`, `Monaro`, `Eyre`), yet `world-tiles.q42` only indexes Cotter Bend, `tile_region.rs` + `stream/tiles.rs` have `0` runtime callers, and `world_grid.rs` only runs a dummy boot receipt without rendering a single tile!
4. **Coordinate Frame & Datum Fragmentation (`+Z = South` vs `+Z = North`, AHD vs Local `y = 0`):**
   - `computational-grid.n3` specifies `EPSG:7844` (GDA2020) + `EPSG:5711` (AHD) with `+X = East, +Y = Up, +Z = South`, whereas individual `.10d` and `.m64` exports mix raw GIS metres, shifted local `y = 0` origins, `-300 m` corrupted datums (`catchment-600m.m64`), and `315 m`-misaligned zone coordinates (`(354, 56)` vs `(52, 148)`).
5. **Time Is Modelled as Binary Prop Stowing (`y = -500 m`) Rather Than a Bitemporal Earth Substrate (`instances.rs:55-63, 576-595`):**
   - Three incompatible epoch vocabularies coexist (`"present"/"nearFuture"`, `"Pre-2013"/"2013-2026"/"2027+"`, and calendar years `1834`/`1855`/`1920`/`1980s`/`2026`/`2050`).
   - Switching epochs **only** hides/shows discrete placed props by stowing them `500 m` underground (`instances.rs:587`), while **modern 21st-century road cuts, cleared camp pads, regulated river levels, soil compaction, fire scars, and tree ages remain frozen in 2026**!

---

## 2. Target Architecture: One Continuous General-Purpose Planet Earth (`WP-21`, `WP-22`)

```mermaid
flowchart TD
    Globe["Level 0-8 Planetary WGS84 / HEALPix-Cubed-Sphere Shell (6,371 km -> ~2 km cells: Global GEBCO Bathymetry + Copernicus/SRTM DEM + Bioregion Priors)"] --> Regional["Level 9-14 Regional GPU Toroidal Clipmap (2 km -> 1.2 m cells out to 40 km horizon: GA ELVIS 1m/5m LiDAR DEM + Hydrography)"]
    Regional --> Near["Level 15-17 Near-Field 30 cm Computational Lattice (1.20 m -> 0.60 m -> 0.30 m within 0-96 m: 38 Instanced Neutral .10d Base Tiles + M64 Mode 0x02/0x03 Micro-Morphology)"]
    Near --> Kits["Placed Biosphere (.hmc Flora/Fauna) & Poiesis Made-World (.hmc Buildings, Roads, Vehicles) Anchored in WGS84 + Camera-Relative f64->f32 Floating Origin"]
```

### 2.1 Reverse-Z Infinite Depth + Camera-Relative `f64 → f32` Floating Origin (`WP-21`)
1. **Eliminate the `15 km` Camera Far-Plane Cliff (`QualiaPortal` + `celestial_bodies.rs`):**
   - Switch `PortalGpu`'s `Depth32Float` projection matrix to **Reverse-Z Infinite Far Plane** ($z_{\text{ndc}} = \text{near} / z_{\text{view}}$, mapping $\text{near} = 0.05\text{ m} \to 1.0$ and $\infty \to 0.0$).
   - Because IEEE-754 `f32` has logarithmic exponent precision near `0.0`, Reverse-Z `Depth32Float` resolves **`0.05 m` foreground leaves AND the `12,756 km` WGS84 Earth limb AND the `384,400 km` Moon in a single unified frustum with zero Z-fighting and zero `VISUAL_ORBIT_ZOOM = 3,600 m` scale fakery!**
2. **Universal `WGS84 (lat, lon, h_ellipsoid)` ↔ `ECEF (f64)` ↔ `Camera-Relative Local Tangent ENU (f32)` Pipeline (`ocs_frames.rs`):**
   - Every place, terrain chunk, `.m64` brick, and `.hmc` placement on Earth is canonically addressed in **WGS84 / ITRF (`f64` ECEF or `(healpix_cell_64, local_mm)` / `(lat_deg, lon_deg, ahd_offset_m)`)**.
   - On the CPU (`f64`), subtract the camera's `f64` ECEF origin **before** casting vertex/instance translations to `f32` (`rebase_to_camera_f32` in `ocs_frames.rs`), smoothly rotating the local `"Up"` gravity vector $\hat{\mathbf{u}}(\phi, \lambda)$ to the WGS84 ellipsoid surface normal as the traveler drives, flies, or orbits anywhere on Earth!

### 2.2 Continuous Three-Tier Planetary Terrain & Ocean Substrate (`WP-22`)
Every point on Earth—whether an authored showcase site like Cotter Bend or an unvisited coastline in Tasmania, Africa, or Europe—must render a valid, walkable, drivable natural environment automatically from base planetary tiles, progressively enriched wherever finer GIS/`.m64`/`.hmc` data is available:

1. **Planetary Shell (`> 25 km` to Orbit — Cubed-Sphere / HEALPix Quadtree Tiles):**
   - Subdivide the WGS84 ellipsoid into a 6-face Cubed-Sphere (or 12-root HEALPix, reusing `vibe::cosmic::nested::compute_healpix_index`) `.m64` / `.ktx2` elevation + bathymetry + spectral-albedo tile pyramid (`Levels 0..8`).
   - Renders real continents, ocean bathymetry, Rayleigh/Mie limb atmosphere (`sky.wgsl`), and live solar terminator from orbit seamlessly down into regional flight!
2. **Regional Horizon (`96 m` to `40 km` — GPU Toroidal Geometry Clipmap):**
   - Implement `computational-grid.n3`'s `grid:PrimitiveToroidalClipmap` as a real `PortalGpu` render pass (`6–8` nested `128×128` toroidal vertex rings snapping on `2 * cell_size` boundaries with continuous `0.85..1.0` outer-perimeter vertex morphing so zero T-junction cracks or LOD pops occur).
   - Feeds directly from streamed `Mode 0x02` `.m64` regional elevation/soil/water tiles (Geoscience Australia ELVIS `1 m`/`5 m` DEM over Australia; global `30 m` Copernicus DEM elsewhere), draped by `etalon_tile_emf_v1_1.wgsl` (`WORLD_GRID_WGSL_SOURCE`—actually compiled and executed in `PortalGpu`!).
3. **Near-Field Interactive Ground (`0 m` to `96 m` — `30 cm` Computational Grid & Dual-Surface Hydrology):**
   - Only within `96 m` of the camera (scaled down to `32 m` on `TierB` iGPU laptops and `16 m` or clipmap-only on `TierC`/`TierD` mobile!), instantiate the **38 neutral `.10d` `30 cm` base-tile archetypes** (`base-tile-morphology.n3`: river cut-banks, kerbs, drains, beach swash, rock ledges, burrows, trenches) wherever terrain curvature, road kerbs, riverbanks, or `Mode 0x03` excavations depart from smooth clipmap height!
   - Smooth planar/undulating ground stays on the ultra-fast GPU clipmap (`2` triangles per `1.2 m` cell instead of flooding mobile GPUs with `100,000` flat `30 cm` tile instances!).
   - Dual-surface columns (`grid:DualSurfaceHydroColumn`) automatically emit both the submerged benthic bed (`iy_bed`) and the free water surface (`iy_surface`: river grade, lake level, or tidal ocean elevation) from the same `.m64` cell.

---

## 3. Four-Stratum Bitemporal Earth Model: Invariance + Continuous Change Over Time (`WP-23`, `WP-24`)

Earth persists continuously across time while specific physical, ecological, and human layers evolve at vastly different rates. Replace binary prop-hiding (`is_placement_visible_in_epoch`) with a **Unified Bitemporal Earth Clock (`valid_time_tai_s`, `transaction_time_unix_s`, `branch_id q`)** driving **Four Composable Temporal Strata**:

| Stratum | Physical Domain & Characteristic Timescale | Storage & Representation | How It Evaluates at Query Time $t$ (e.g., `1788` vs `1834` vs `1980s` vs `2026` vs `2050`) |
| :--- | :--- | :--- | :--- |
| **Stratum 0: Planetary & Geological Base** | Continents, mountain ranges, bedrock lithology (`65+` kyr – Myr; invariant on human timescales) | Base Cubed-Sphere / Regional `Mode 0x02` `.m64` bedrock + saprolite + base DEM | **Always present at every $t$.** Provides continuous walkable/flyable Earth topography everywhere with zero holes when historical human layers are absent. |
| **Stratum 1: Geomorphic, Fluvial & Climate Regime** | River morphology (*chains of ponds* vs incised channel), dam inundation, sea-level/tides, soil horizons (`Years – Millennia`) | Sparse bitemporal `.m64` `Mode 0x02` delta patches (`valid_from_tai .. valid_to_tai`) | Composes onto Stratum 0: e.g., pre-`1850` restores swampy *chains-of-ponds* valley floor (`chains_of_ponds_1834.m64`); post-Cotter Dam raises reservoir pool elevation and alters downstream baseflow `surface_fluid_depth_mm`. |
| **Stratum 2: Living Biosphere, Ontogeny & Disturbance** | Tree germination/growth/senescence, seasonal flowering, bushfire char & epicormic recovery, diurnal/tidal cycles (`Seconds – Centuries`) | Cohort seed records `(species, pos, germinated_t, senesced_t)` + `M64HoloRecord` allometric growth curve + disturbance events (e.g. `2003` ACT bushfire mask) | Continuous function of $t$, **never** binary pop-in: age $a = t - t_{\text{germ}}$ drives continuous height/trunk-girth/crown scale via `M64HoloRecord.scale_bounds`; `t = 2003.2` applies `soil:fireCharState01` + thinning; seasonal day-of-year modulates leaf phenology, river discharge, and sun declination. |
| **Stratum 3: Human Earthworks, Infrastructure & Artefacts** | Road cut-and-fill grading, pads, trenches, buried MUDDI utilities, buildings, vehicles, civics counterfactuals (`Seconds – Centuries`, `branch q`) | Time-bounded **Terrain Modifiers** (`Mode 0x03` `M64PhaseJunctureRecord` + spline cut/fill + `ConstructedSubstrate` material override) + `.hmc` kit placements `[valid_from, valid_to, branch_q]` | **Reversible earthworks!** In `1834`, the modern Cotter Road grading modifier (`valid_from = 1936`, sealed `1968`) and cleared campground pad do **not** evaluate—so the hillside and riverbank retain their unbroken natural woodland slope and `GrassClearing`/`Loam` soil mechanics! In `2026` (`q = 0`), road grading flattens the corridor and sets `BitumenRoad`; in `2050` (`q = 1` cooperative commons counterfactual), microgrid skids and phytoremediation wetlands evaluate cleanly. |

---

## 4. Implementation Sequence & Verification Gates (`WP-21` → `WP-24`)

1. **`WP-21` — Reverse-Z Infinite Projection & Unified `WGS84 ↔ ECEF ↔ ENU` Floating Origin (`QualiaPortal` + `ocs_frames.rs` + `locomotion.rs`):**
   - Implement Reverse-Z `Depth32Float` in `PortalGpu`, remove `VISUAL_ORBIT_ZOOM = 3,600 m` scale fakery, and purge Cotter-specific `catchment_river_x` / `core_height` sine-wave formulas from `locomotion.rs` and `vehicle.rs` (moving analytical fallback strictly into a Cotter-only test fixture).
   - **Gate:** Continuous uninterrupted flight from `1.5 m` eye height at Cotter Bend (`-35.3240°, 148.9480°`) up to `12,500 km` orbit and back down into Sydney Harbour (`-33.8568°, 151.2153°`) or Snowy High Country (`-36.4559°, 148.2636°`) with zero scene-cut teleport, zero `15 km` far-plane clipping, and `< 1 mm` floating-origin jitter.
2. **`WP-22` — GPU Toroidal Terrain Clipmap + Selective Near-Field `30 cm` Base-Tile Instancing (`PortalGpu` + `world_grid.rs` + `tile_region.rs`):**
   - Compile and bind `etalon_tile_emf_v1_1.wgsl` (`WORLD_GRID_WGSL_SOURCE`) inside `PortalGpu` driving a 7-ring GPU Toroidal Clipmap fed by `tile_region.rs` + `stream/tiles.rs` `.m64` chunks, and promote the 38 neutral `30 cm` `.10d` base tiles **only** onto high-curvature/kerb/cut-bank/excavation cells within `0–96 m` (`TierA`) / `0–32 m` (`TierB`).
   - **Gate:** Drive `5 km` continuously past the old `±298 m` boundary along the Cotter → Canberra Basin corridor (`plenum-world-index.n3`) at `60 fps` on `TierB` iGPU laptop with constant VRAM residency.
3. **`WP-23` — Unified Bitemporal TAI Clock & Reversible Terrain Grading Modifiers (`instances.rs` + `plenum_choreography.rs` + `Mode 0x03` `.m64`):**
   - Unify the three conflicting epoch string systems onto a single canonical bitemporal coordinate `(valid_time_tai_s, tx_time_s, branch_q)` with named historical bookmarks (`Pre-1788`, `1834`, `1855`, `1920`, `1984`, `2026`, `2050`).
   - Evaluate road corridors, camp pads, and Community Grounds gravel loops as time-bounded `Mode 0x03` terrain cut/fill & `ConstructedSubstrate` modifiers over Stratum 0/1 `.m64` terrain rather than permanently baking them into the base DEM.
   - **Gate:** Scrub timeline `1834 → 1984 → 2026 → 2050` at Cotter Bend: verify `1834` removes modern road grading/bitumen and restores natural creek slope + `44 yr` younger tree cohorts; `1984` activates gravel road + vintage Jayco camp; `2026` activates sealed bitumen road; `2050` activates Community Grounds microgrid skids & wetland restoration.
4. **`WP-24` — Planetary Fallback Coverage for All 150 `plenum-world-index.n3` Zones & Global Coordinates:**
   - Package a compact global `Levels 0..6` planetary `.m64`/`.ktx2` base globe (`~18 MB` total on R2 CDN, range-streamed in `~64 KB` quadtree tiles) + Australian `Levels 7..13` regional tiles covering all 7 biomes and 150 zones in `plenum-world-index.n3` so teleporting or flying to *any* coordinates on Earth always lands on valid geodetic ground, coastline, atmosphere, and biome flora priors.


---

## Wave-1 Execution Status (`2026-12-23`)

- **Delivered & Pushed in Wave 1:** Implemented `BitemporalEarthClock` (`1788/1834..=2050`), `FourStratumEarthEvaluator` (reversible road/pad earthwork cuts, historical Cotter dam discharge regimes, 2003 Canberra bushfire canopy recovery), `EpistemicConfidence`, 5-ring `ToroidalClipmapState`, and altitude-ramped `250 km` `set_camera_far_plane` (`webizen-website` `75e462f`, `qualiaDB` `0e6d75ca`).
- **Remaining Track-A Polish -> [Plan 11](11-WAVE2-SEAM-COMPLETION-POLISH-AND-CLI-READINESS.md) (`WP-39`, `WP-48`):** Mount `PlenumWorld` live into `PlayBridge` / `history_dossier::apply_time_band_to_world` + spawn `stream_lazy_requested_morphology_tiles`, enable true Reverse-Z Infinite-Depth (`CompareFunction::GreaterEqual`, clear `0.0`) across `PortalGpu` for `6,371 km` Earth / `384,400 km` Moon scale, and decouple generic `locomotion.rs` from Cotter Bend `±298 m` sine waves.
- **External-Credential Batch -> [Plan 12](12-LOCAL-SESSION-TRACK-B-FIRST-PROMPT.md):** Publishing planetary/regional `.m64` tile packs to Cloudflare R2 `https://assets.webizen.au`.
