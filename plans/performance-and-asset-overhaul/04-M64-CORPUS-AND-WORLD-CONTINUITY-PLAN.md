# 04 — Matter-64 (`.m64`) 136-Repo Corpus Regeneration & World Continuity Plan

**Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0**  
**Work Packets:** `WP-12`, `WP-14`, `WP-15`, `WP-16`

---

## 1. Scope & Corpus Audit Findings

Binary inspection of all **136 active asset repositories** referenced by `webizen.au` (`65` `intenteco/*`, `67` `qualia-poiesis/*`, `4` `humancentrichealth/*`) plus `cotter-bend-river` established that:
1. **7 active packages have `0` `.m64` files:** `lush-woodland-water.hmc`, `intenteco/homo-sapiens`, `bilgalera-whaling-cottage-1842`, `lhotsky-1834-cart`, `lhotsky-brass-pocket-watch-1834`, `monaro-slab-hut-1834`, and `omeo-log-gaol-1858` (plus `qualia-poiesis/starlink-mini-terminal` which `404`s and must be updated to `starlink-mini-field-terminal`).
2. **`catchment-600m.m64` (`intenteco/cotter-bend-terrain/dist/variants/catchment-600m.m64`, `262,400 B`, `v3`, `64×64 = 4,096` cells) is corrupted:**
   - Geodetic origin `(-35.3000, 149.0567)` is `~10 km` east in Woden instead of Cotter Bend `(-35.3240, 148.9480)`;
   - `elevation_datum = [-300.0, 1.0]` puts all `4,096` elevations underground at `-301.5 m .. -241.7 m` below sea level;
   - `100%` of cells have `layer_thickness_mm = (0,0,0,0,0,0)`, `layer_lut_index = (0,0,0,0,0,0)`, `bulk_shear_strength_kpa = 0`, `surface_fluid_depth_mm = 0`, and `fluid_velocity_xy = (0,0)`.
3. **~120+ Non-Terrain Repositories Carry Copy-Pasted `Mode 0x02` Geological Dirt-Patch Boilerplate (`16,512 B` or `4,224 B`):**
   - `humancentrichealth/anatomyAtlas-heart` (`heart.m64`) and `adult-male.m64` contain `8×8` `Mode 0x02` topsoil/clay/basalt/bedrock columns instead of `Mode 0x05: M64BioTissueRecord`;
   - All ~62 `qualia-poiesis/*` vehicles (`station-wagon-field-car`), campers (`jayco-vintage-windup-camper`), buildings (`canberra-parliament-house`), pontoons (`river-pontoon`), and orbital spacecraft (`orbital-cubesat`) contain `16×16` `Mode 0x02` Cotter Bend soil/bedrock patches (many byte-for-byte identical clones) instead of `Mode 0x04: M64ShellRecord` B-Rep shells;
   - All ~28 `intenteco/*` fauna (`macropus-giganteus`, `trichoglossus-moluccanus`, etc.) and 6 `celestial-*` planets contain flat `16×16` `Mode 0x02` dirt patches;
   - All ~29 `intenteco/*` flora species lack standalone `Mode 0x01: M64HoloRecord` wind-eigenfrequency & morphogenesis files.
4. **Runtime Wiring Disconnect & 3-Way Terrain Desynchronization:**
   - `tile_region.rs:1224-1229` rejects `.m64` tiles (`"requires an m64 decoder"`); `plenum_world.rs:258` ignores `.m64`; and `hmc_zone_loader.rs:768` downloads `.m64` blobs into WASM RAM without ever reading `m64_entries`.
   - `VehicleRig::step` (`vehicle.rs:826, 1640`) runs against `corridor_height_at` (`2.85 m` at camp, oval at `(354, 56)`), `sample_footprint_plane` (`play.rs:1299`) renders the car against `catchment_height_at` (`4.49 m` at camp — a `1.64 m` vertical split), `hmc_zone_loader.rs:34` places Community Grounds (`CG_TERRACE_ANCHOR`) at `(52, 148)` (`315 m` away from `(354, 56)`!), and `macros::travel_with_place` (`macros.rs:675`) slides camp furniture horizontally at `Δy = 0`.

---

## 2. Authoritative Catchment `Mode 0x02` `.m64` Rebuild (`WP-12`)

Rebuild `intenteco/cotter-bend-terrain/dist/variants/catchment-600m.m64` (and multi-tile `world-tiles.q42` neighbors) in `Synth` (`geodesy.compile_m64` v2/v3) with:
1. **Calibrated Datum & Multi-Resolution Chunking:**
   - `spatial_origin = [-35.324001, 148.947998]` (Cotter Bend ACT);
   - `elevation_datum = [531.40, 1.0]` (true AHD river-pool datum, with explicit `scene_local_y_offset_m = -531.40` in `M64LocalMetricHeader` / `se-australia-catchment.q42` so `scene_y = ahd_m - 531.40` matches `.10d` mesh coordinates to `< 1 mm`!).
   - Partition into `64×64` spatial chunks (`1.0 m` cells across the `600 m × 600 m` valley = `360,000` records, compressed or chunk-streamed via HTTP `206 Range` at `~256 KB` per active `64 m × 64 m` chunk, plus `30 cm` high-density `Mode 0x02` sub-chunks for the Campsite and Community Grounds excavation/growing-station zones).
2. **Coupled Hydrology & ASC Soil/Roadbase Stratigraphy (`soil-strata-substrate.n3`):**
   - **River Channel (`|x - thalweg_x(z)| <= half_width(z)`):** Populate `surface_fluid_depth_mm` (`180–1,850 mm` across riffles and pools), 2D channel-tangent `fluid_velocity_xy` (`250–1,450 mm/s` satisfying 1D/2D shallow-water continuity $Q = A \cdot \bar{v}$), `fluid_sediment_load_ppm` (`12–45 ppm` clear montane baseflow), Manning's `surface_roughness_mm` (`35–110 mm` alluvial cobble/boulder bed), and benthic gravel/cobble `layer_lut_index`.
   - **Riparian Alluvial Terrace & Woodland Slopes:** Populate ASC 3rd Ed. `Rudosol` / `Tenosol` / `Kurosol` / `Dermosol` 6-layer horizons (`O/A1 Topsoil`, `A2 Eluvial Sand/Silt`, `B Clay Subsoil`, `Alluvial Cobble Gravel`, `Weathered Silurian Saprolite`, `Palaeozoic Granite/Dacite Bedrock`), phreatic `water_table_depth_mm` rising smoothly to `0 mm` at the river shoreline, and `root_cohesion_kpa` (`7–25 kPa` under riparian *Casuarina* and *Eucalyptus camaldulensis* stands).
   - **Road Corridor & Community Grounds (`ConstructedSubstrate`):** Stamp compacted crushed-rock roadbase + sealed bitumen wearing course (`bulk_shear_strength_kpa = 950`, `layer_compaction_pct = 245`), gravel loop apron (`bulk_shear_strength_kpa = 210`), and OGC MUDDI buried water/power/fibre conduit protection flags (`layer_artefact_mask` bit `7`) across Community Grounds.

---

## 3. Domain-Correct `.m64` Corpus Regeneration & Lazy Web Streaming (`WP-14`)

### 3.1 Per-Domain `.m64` Compiler Dispatch in `Synth` / `hypermedia-production`
Remove the fallback that invokes `geodesy.compile_m64` (`Mode 0x02`) on non-geological repositories, and enforce strict domain-to-mode compilation & `synth_validate_model` gating:

| Repository Cohort | Count | Target `.m64` Filename & Mode | Required Compiler Pipeline & Validation Gate |
| :--- | :---: | :--- | :--- |
| **`intenteco/*` Flora Taxa** | `29` | `dist/<slug>-holo.m64` (`Mode 0x01: M64HoloRecord`) + optional `dist/<slug>-rhizosphere.m64` (`Mode 0x02`) | Fit hierarchical `M64HoloRecord` tree segments (`metric_variety = 2`), natural wind eigen-frequencies `natural_freq_omega` from stem taper/Young's modulus, `tropism_sensitivity`, and 6-band leaf/bark `spectral_spd_base`. Reject if all `sdf_harmonics` or `natural_freq_omega` are default constants. |
| **`intenteco/*` Fauna + `homo-sapiens`** | `29` | `dist/<slug>-tissue.m64` (`Mode 0x05: M64BioTissueRecord`) + `dist/<slug>-holo.m64` (`Mode 0x01`) | Voxelize `SKL2`-bound anatomical shells (`periosteum_capsule [0..0.08] → skeletal_muscle → fascia → dermis_epidermis [0.92..1.0]`) into `16×16×16` `LRM3` Hilbert bricks with non-zero tissue classes, orthotropic moduli, and fiber directions (`per-record CRC-32C`). |
| **`humancentrichealth/anatomyAtlas-*`** | `4` | `dist/<organ>-tissue.m64` (`Mode 0x05: M64BioTissueRecord`) | Replace `4,224 B` `Mode 0x02` dirt files! `heart-tissue.m64` must encode `TISSUE_CLASS_MYOCARDIUM (7)`, `LUMEN (10)`, `EPICARDIAL_FAT (11)`, helical myocardial `fiber_dir_oct16`, and `perfusion_metabolic_q16`. |
| **`qualia-poiesis/*` Vehicles, Campers, Buildings, Skids, Pontoons, Craft & 1834–1858 Heritage** | `72` | `dist/<slug>-shell.m64` (`Mode 0x04: M64ShellRecord`) + optional `Mode 0x03` foundation cuts | Compile watertight Radial-Edge B-Rep shell faces (`hypermedia.manifold.radial_euler`) with face normals, centroids, crease angles, structural material flags, and enclosed displacement volume (for `river-pontoon` & vehicle wading buoyancy). Reject if `chunk_record_mode == 0x02` on non-earthwork items! |
| **`intenteco/celestial-*`** | `6` | `dist/<body-slug>-geodetic.m64` (`Mode 0x00: M64PointRecord` or `Mode 0x01`) | Encode spherical geodetic altimetry + 8-band planetary albedo/thermal `spectral_sig` (`SRID` planetary frame). |

### 3.2 Web vs. Native `.m64` Streaming Policy
- **Always Streamed in Local World (`LocalEnu`):** Only the active `64 m × 64 m` spatial chunks of the terrain/catchment `Mode 0x02` `.m64` (`~64–256 KB` around the camera/vehicle) and compact flora `Mode 0x01` wind-eigenfrequency headers (`<= 4 KB` per active species).
- **Lazy On-Demand Only (`0 bytes` during normal visual browsing on laptops/phones):** Entity `Mode 0x04` B-Rep shells (`qualia-poiesis/*`) and `Mode 0x05` `BioTissue` bricks (`humancentrichealth/*`, `intenteco/*` fauna) stay inside `.hmc` on R2 and are range-fetched **only** when the user activates an anatomical cutaway/clinical lens, Poet CAD B-Rep editing, or localized structural physics simulation.

---

## 4. Unified `.m64` Runtime Decoder & World Coordinate Continuity (`WP-15`, `WP-16`)

### 4.1 Single Ground, Hydrology & Surface-Grip Truth (`WP-15`)
1. **Implement `LoadedTile::from_m64` in `native/world-host/src/runtime/tile_region.rs` (`lines 1224–1249`):**
   - Decode `M64Header` + `M64ChunkDirectoryEntry` + `M64StrataColumnRecord` cells via `qualia_core_db::q42::m64_matter::M64Reader` (verifying header and per-record `CRC-32C`).
   - Expose O(1) bilinear/bicubic queries at any world `(x, z)`:
     - `ground_height_m(x, z)` (`surface_elevation_mm * 1e-3 + scene_local_y_offset_m`),
     - `water_surface_and_flow(x, z)` (`surface_fluid_depth_mm`, `fluid_velocity_xy`), and
     - `soil_surface_mechanics(x, z)` (`bulk_shear_strength_kpa`, `layer_lut_index[0]`, `layer_moisture_pct[0]` → exact `SurfaceType`, rolling resistance, and wet/dry tyre friction $\mu$!).
2. **Retire Divergent Sine-Wave Height Formulas:**
   - Route `VehicleRig::step_with_terrain` (`vehicle.rs:1640`), `sample_footprint_plane` (`play.rs:1286`), `live_ground_at` (`play.rs:1268`), `plenum_world::SpatialZoneRegistry::sample_ground_height` (`plenum_world.rs:258`), wildlife ground clamping, and **non-play `macros::travel_with_place` (`macros.rs:675`)** through the single composite sampler (`LoadedTile::from_m64` → fallback `sample_active_terrain_height` from `.10d` triangles → analytical fallback only while tile 0 is still downloading).
   - Fix `macros::travel_with_place` so each individual member of `"made-camp"` (car, camper, chairs, table, solar panels, seated operator) settles onto `ground_height_m(member_x, member_z)` + local contact normal rather than sliding rigidly at `Δy = 0` through hills or mid-air!

### 4.2 Coordinate Alignment & Camper Deduplication (`WP-16`)
1. **Unify Community Grounds Coordinates (`vehicle.rs:852-877` vs `hmc_zone_loader.rs:34`):**
   - Align `vehicle.rs`'s road corridor and Community Grounds cleared gravel loop (`currently hardcoded at (354.0, 56.0)`) with the actual streamed `cotter-community-grounds.q42` / `CG_TERRACE_ANCHOR (52.0, 148.0)` road geometry in `cotter-bend-roads.10d` so driving along the visual road matches road grip (`SurfaceType::BitumenRoad` / `GravelTrack`) and arrives directly at the mounted Community Grounds buildings!
2. **Remove Duplicate 11-Part Modern Camper Upload & Fix Non-Uniform Trailer Stretch (`play.rs:2200-2288`):**
   - Do not download or upload the 11 `vintage-windup-camper--*` `.10d` prototypes (`stowed at y - 500 m`) when `jayco-1980s-vintage-camper` is the active loadout trailer (saving 11 prototype draw groups and ~1.5 MB of geometry).
   - Separate `jayco-1980s-vintage-camper` into rigid sub-nodes (`chassis_and_wheels`, `pop_top_roof`, `front_bed_slide`, `rear_bed_slide`, `canvas_walls`) so camp deployment (`K`) raises the roof vertically and slides the beds outward **without** non-uniformly squashing the chassis and wheels (`scale = [0.82, 0.54, 0.64]`).


---

## Wave-1 Execution Status (`2026-12-23`)

- **Delivered & Pushed in Wave 1:** Implemented domain-authentic `.m64` emitters across all 5 modes (`0x00` Celestial, `0x01` Flora `M64HoloRecord`, `0x02` positive-AHD Cotter Bend `catchment-600m.m64`, `0x04` Made-World `M64ShellRecord`, `0x05` Fauna/Clinical `M64BioTissueRecord`) + fail-closed `validate_domain_m64_bytes` (`hypermedia-production` `fc1a5ac`, `synth` `cba33bb`), and implemented the native CRC-32C `m64\0` (`v1/v2/v3`) decoder with legacy subterranean datum rebasing in `plenum_world.rs` & `tile_region.rs` (`webizen-website` `75e462f`).
- **Remaining Track-A Polish -> [Plan 11](11-WAVE2-SEAM-COMPLETION-POLISH-AND-CLI-READINESS.md) (`WP-39`, `WP-41`, `WP-49`):** Instantiate `PlenumWorld` inside `PlayBridge` and mount `catchment-600m.m64` into `live_ground_at`, unify `vehicle.rs` road/oval surfaces & obstacles from `(354, 56)` to `CG_TERRACE_ANCHOR (52, 148)`, deduplicate 11-part `vintage-windup-camper--*` uploads & uniform Jayco scale, and wire `AssetArtifactKind::M64` into `synth upgrade-assets`.
- **External-Credential Batch -> [Plan 12](12-LOCAL-SESSION-TRACK-B-FIRST-PROMPT.md):** Pushing regenerated domain-authentic `.m64` files across `intenteco/cotter-bend-terrain` and all 136 external asset repositories.
