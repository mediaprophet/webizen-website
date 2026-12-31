<!-- Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 -->

# Adversarial Audit 02 — Open Earth, GIS, OSM Slippy Tiles, and Multi-Layer Failures

**Attribution & License:**
Copyright (c) 2026 Timothy Charles Holborn | https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com | License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) preserving moral and material interests (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)).

**Audit Target:** `C:\github\webizen-website` at `HEAD` `297924e` **plus uncommitted dirty working-tree changes** (including `native/world-host/src/runtime/australia_map/tile_fetcher.rs`, `native/world-host/src/runtime/australia_map/types.rs`, and `native/world-host/src/runtime/stream/catchment_fetch.rs`), cross-referenced against sibling upstream repositories `C:\github\qualiaDB`, `C:\github\hypermedia-production`, and `C:\github\ecopunk`.

**Audit Date:** 2026-12-30  
**Mode:** Strictly read-only forensic inspection of source code, binary containers, git diff, and on-disk datasets. Zero builds, tests, edits, or network calls executed.

---

## Executive Verdict

`webizen-world` **completely fails** to deliver *"an open world, that's as navigatable on earth as google maps or openstreet map, with different layers."*

Beneath impressive module names, `#![allow(dead_code)]` silences, and telemetry JSON globals, the actual shipped runtime exhibits five fatal structural defects:

1. **Split-Brain 2D/3D Map Disconnect:** The "Australian GIS & OpenStreetMap Multi-Layer Atlas" is a standalone HTML 2D `<canvas>` drawer ([canvas_painter.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/canvas_painter.rs#L19-L154)) that renders hardcoded static coastline polygons, 5 rivers, 7 highways, 2 historical tracks, and 12 custodial country labels. In the **dirty working tree**, `offline_tiles` was flipped from `false` to `true` ([types.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/types.rs#L218-L218)), so by default it draws an **offline dark-green polygon outline of Australia** unless `window.__webizenTileProxy === true` or `data-live-tile-proxy="1"` is set ([tile_fetcher.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/tile_fetcher.rs#L96-L135)). Its explorer beacon **ignores** `active_region_lat_lon()` and hardcodes Cotter or Omeo 1834 ([mercator.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/mercator.rs#L66-L78)).
2. **Trapped in 600 m Baked Cotter + 4 Tiny Disconnected 1 km Squares (2 Synthetic):** There is **zero** global WGS84 slippy/quadtree/HEALPix/cubed-sphere multi-zoom (`z0..z20`) 3D terrain streaming. The 3D world consists solely of a `600 m × 600 m` baked Cotter catchment (`[-300..+300]`) wrapped in an `8`-tile `4 km × 2 km` Cotter DEM mosaic, plus **four disconnected `128×128` (`65,536 B`) `1 km × 1 km` squares** (`cotter`, `talbingo`, `omeo-1834`, `sydney`), of which `omeo-1834` and `sydney` explicitly admit in their manifests that they are `"Webizen Open Geomorphology Synthesis"` rather than measured DEMs ([index.json](file:///C:/github/webizen-website/data/ewm/datasets/regional-packs/index.json#L239-L295)).
3. **Catastrophic Zone Misrouting (Up to 2,949.2 km Wrong):** Clicking any of the 150 `plenum-world-index.q42.yaml` zones routes through `select_nearest_regional_pack()`, which silently collapses **74/150 zones (>50 km away)** and **56/150 zones (>200 km away)** onto the nearest of the 4 tiny 1 km squares — e.g., **Perth Convention Centre → `omeo-1834` (2,949.2 km wrong)** and **Daintree / Coral Sea → `sydney` (2,042.9 km wrong)** — while wiping all resident scene assets (`w.scene.assets.clear()`) and overwriting `ACTIVE_REGION_ANCHOR` with the pack's anchor instead of the requested coordinate ([zone_routing.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/zone_routing.rs#L124-L214), [regional_render.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/regional_render.rs#L148-L151), [regional_render.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/regional_render.rs#L397-L415)).
4. **Phantom "GPU CDLOD Quadtree" Telemetry:** `geo_cdlod.rs` computes `last_instances: Vec<CdlodNodeInstanceGpu>` from `select_cdlod_quadtree_nodes(...)`, then **never uploads a single CDLOD node or unit patch to the GPU**. Both `last_selected_cdlod_nodes()` and `build_cdlod_quadtree_heightfield_grid()` have **zero callers outside `#[cfg(test)]`**. Instead, `regional_render.rs` uploads a single flat uniform grid (`161×161` for Cotter, `129×129` for regional packs) while publishing phantom `cdlod_nodes_selected` and `cdlod_mesh_triangles` counts into `window.__webizenRegionState` and `window.__webizenTileDiagnostics` ([geo_cdlod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/geo_cdlod.rs#L291-L396), [regional_render.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/regional_render.rs#L156-L185)).
5. **Massive Ignored Upstream Geospatial Stack:** **158 files / 50,698 lines / 2,084,636 bytes (~2.09 MB)** of pure-Rust/WGSL geospatial engines across `qualia-geospatial`, `qualia-core-db/src/domains/geospatial`, `webizen-render/src/geo_viewport`, `locus-geospatial-codecs`, and `geodesy-spatial-analysis` sit largely unwired or excluded from `Cargo.toml`.

---

## 1. Component-by-Component Forensic Verdict Matrix

Every component is classified using the five mandatory verdicts:
- `WIRED & WORKING`
- `REAL CODE, UNWIRED / DEAD`
- `PARTIAL / BROKEN / REGRESSED`
- `HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)`
- `STUB / FAKE / VERIFICATION THEATER`

| Component / Module | Evidence Link(s) | Runtime Callers Outside `#[cfg(test)]` | Verdict |
|---|---|---|---|
| `australia_map/` 2D `<canvas>` slippy map & offline fallback | [canvas_painter.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/canvas_painter.rs#L19-L154), [tile_fetcher.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/tile_fetcher.rs#L26-L135), [types.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/types.rs#L218-L218) | Called via `ui/drawers.rs` on `#native-atlas-drawer` open | **PARTIAL / BROKEN / REGRESSED** (dirty working tree flipped `offline_tiles: true`, forcing green polygon fallback unless opt-in flag set; zero 3D sync) |
| `australia_map/features_data.rs` coastlines, rivers, highways, 1834 tracks, custodial labels | [features_data.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/features_data.rs#L1-L264) | Read by `canvas_painter.rs`, `overlays.rs`, `labels.rs` | **HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)** (const Rust slices: 50-vertex mainland, 8-vertex TAS, 5 rivers, 7 highways, 2 tracks, 12 country labels) |
| `australia_map/mercator.rs` `live_explorer_wgs84()` | [mercator.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/mercator.rs#L66-L78) | `controls.rs:319`, `overlays.rs:262` | **PARTIAL / BROKEN / REGRESSED** (ignores `active_region_lat_lon()`; snaps beacon to Cotter or hardcoded Omeo 1834 regardless of region) |
| `australia_map/inspector_dom.rs` `"Enter Regional 3D Terrain →"` | [inspector_dom.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/inspector_dom.rs#L140-L165) | DOM click handler dispatches `webizen:navigate-zone` | **PARTIAL / BROKEN / REGRESSED** (hands off to nearest-of-4 1 km pack router; up to 2,949.2 km wrong) |
| `world_grid/geo_cdlod.rs` CDLOD quadtree node selector & telemetry | [geo_cdlod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/geo_cdlod.rs#L118-L396), [regional_render.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/regional_render.rs#L156-L185) | `update_active_geo_cdlod` called for telemetry; `last_selected_cdlod_nodes()` & `build_cdlod_quadtree_heightfield_grid()` have **0** non-test callers | **STUB / FAKE / VERIFICATION THEATER** (publishes CDLOD node/triangle counts while actually uploading flat uniform `161×161` / `129×129` heightfields) |
| `world_grid/clipmap.rs` 5-ring toroidal clipmap | [clipmap.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/clipmap.rs#L16-L275), [wasm_stream.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/wasm_stream.rs#L356-L420) | `tick_world_grid_with_live_plenum_in_world` (`ewm_tick.rs:263`) | **PARTIAL / BROKEN / REGRESSED** (Rings 1–4 marked `gpu_cdlod_delegated = true` to non-rendered CDLOD; Ring 0 only samples a `4.8 m × 4.8 m` focus box inside Cotter) |
| `world_grid/zone_routing.rs` 150-zone router & 4 `OFFLINE_REGIONAL_PACKS` | [zone_routing.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/zone_routing.rs#L34-L214) | `world_events.rs:325,353,377,425` | **HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)** (4 hardcoded packs; `landxml_url` and `slga_cbor_url` never fetched at runtime; misroutes 74/150 zones >50 km) |
| `world_grid/geo_vectors.rs` PMTiles v3 → curved overlay mesh | [geo_vectors.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/geo_vectors.rs#L15-L119) | `geo_cdlod.rs:402` ← `regional_render.rs:329,368` | **PARTIAL / BROKEN / REGRESSED** (real PMTiles v3/MVT decoder, but hardcodes single `z14` tile per pack; 3 of 4 packs contain only 3 roads/2 creeks/1 water poly/3 buildings; Cotter async decode never even mounts its mesh slot to GPU!) |
| `world_grid/regional_render.rs` `mount_cotter_outer_splatted_terrain` / `apply_regional_pack_to_world` | [regional_render.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/regional_render.rs#L261-L482) | `wasm_stream.rs:76,81,168` | **PARTIAL / BROKEN / REGRESSED** (real terrain/water upload, but wipes all scene assets on non-Cotter switch, overwrites `ACTIVE_REGION_ANCHOR` with pack anchor, drops Cotter PMTiles mesh slot) |
| `world_grid/wasm_stream.rs` Cotter 8-tile `4 km × 2 km` boot | [wasm_stream.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/wasm_stream.rs#L36-L209) | `play/dynamic_packs.rs:66` | **PARTIAL / BROKEN / REGRESSED** (loads 8 static Cotter `.f32` tiles from hardcoded `COTTER_8_DEM_TILES`; zero global streaming) |
| `world_grid/gpu_types.rs` 64 B `SoilSpectralProfileGpu` / `TileInstance64` | [gpu_types.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/gpu_types.rs#L14-L75) | `clipmap.rs`, `wasm_stream.rs` | **HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)** (16 static spectral profiles; `TileInstance64` never bound to a WGSL compute/vertex instancing pass) |
| `plenum_world/floating_origin.rs` `recenter_quantized_live_world` | [floating_origin.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_world/floating_origin.rs#L26-L131) | `play/ewm_tick.rs:170` | **WIRED & WORKING** (shifts `f32` camera/goal/vehicles/DEM origin every `512 m` / `128 m`-snapped, though no streamer fetches new tiles when rebasing) |
| `plenum_world/live_singleton.rs` `catchment-600m.m64` streamer | [live_singleton.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_world/live_singleton.rs#L11-L222) | `locomotion/terrain.rs:312,458`, `geometry_obstacles.rs:121` | **PARTIAL / BROKEN / REGRESSED** (hardcoded single chunk `[-300..+300]`; silently falls back to analytical math outside 300 m) |
| `plenum_world/earth_strata.rs` Four-Stratum bitemporal evaluator | [earth_strata.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_world/earth_strata.rs#L156-L444) | `plenum_world/world.rs:112`, `live_singleton.rs:101` | **HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)** (5 hardcoded Cotter earthworks in `cotter_bend_default()`; 1912/1968/1975/2003 dates baked into Rust) |
| `plenum_world/zones.rs` `SpatialZoneRegistry::register_zone` | [zones.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_world/zones.rs#L78-L227) | **0** callers outside `plenum_world/tests.rs` | **REAL CODE, UNWIRED / DEAD** (`#![allow(dead_code)]` in `plenum_world/mod.rs:14`) |
| `plenum_world/m64_decoder.rs` `.m64` v1/v2/v3 strata decoder | [m64_decoder.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_world/m64_decoder.rs#L24-L45) | `live_singleton.rs:85` | **WIRED & WORKING** (fail-closed `m64\0` decoder, used only for the single `600 m` Cotter chunk) |
| `tile_region/` (`WorldTileIndex`, `loader_wasm.rs`) | [mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/tile_region/mod.rs#L9-L25), [loader_wasm.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/tile_region/loader_wasm.rs#L1-L108) | **0** callers outside `tile_region/tests_*.rs` and `stream/tiles/tests.rs` | **REAL CODE, UNWIRED / DEAD** (`#![allow(dead_code)]`) |
| `stream/tiles/scheduler.rs` `TileStreamScheduler` | [scheduler.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/tiles/scheduler.rs#L14-L381) | **0** callers outside `stream/tiles/tests.rs` | **REAL CODE, UNWIRED / DEAD** |
| `gis_join/tile_ring.rs` local `100 m` 3×3 tile ring | [tile_ring.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/gis_join/tile_ring.rs#L1-L45) | `stream/catchment_loop.rs:34`, `catchment_setup.rs:30,120`, `catchment_snapshot.rs:30,60` | **PARTIAL / BROKEN / REGRESSED** (local `100 m` ENU integer grid, not WGS84/slippy/quadtree; only tracks Cotter catchment slots) |
| `gis_ingest.rs` consent-gated `locus-geospatial-codecs` ingest | [gis_ingest.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/gis_ingest.rs#L6-L368) | Exported via `wasm_bindgen` (`webizen_world.js:3455-3497`), **0** internal Rust or site JS callers | **REAL CODE, UNWIRED / DEAD** (`#![allow(dead_code)]`; `wasm_ingest_opt_in_allowed() == false`; `gbif_live_parse_deferred() == true`) |
| `native/crates/world-gis-chunk/` (`webizen_gis_bg.wasm` = `702,105 B`) | [lib.rs](file:///C:/github/webizen-website/native/crates/world-gis-chunk/src/lib.rs#L1-L138), [webizen_gis.d.ts](file:///C:/github/webizen-website/site/pkg/native-world/webizen_gis.d.ts#L1-L87) | Loaded lazily only if `webizen_gis_*` JS exports are called (**0** site callers) | **REAL CODE, UNWIRED / DEAD** (shipped 702 KB WASM chunk with COG/JP2/LAZ/PMTiles/hydrology decoders never invoked by the app) |
| `data/ewm/geospatial-layers.json` (8 declared layers) | [geospatial-layers.json](file:///C:/github/webizen-website/data/ewm/geospatial-layers.json#L1-L167) | **0** runtime Rust or JS loaders (`consent.rs` references IDs only in `#[cfg(test)]`) | **REAL CODE, UNWIRED / DEAD** (declarative catalog ignored by runtime) |
| `tooling/cloudflare-worker/tile_proxy.mjs` & `worker/src/index.mjs` | [tile_proxy.mjs](file:///C:/github/webizen-website/tooling/cloudflare-worker/tile_proxy.mjs#L1-L120), [index.mjs](file:///C:/github/webizen-website/worker/src/index.mjs#L1-L400), [wrangler.jsonc](file:///C:/github/webizen-website/worker/wrangler.jsonc#L1-L43) | Configured for `/tiles/{osm,relief,topo,sat}/z/x/y`, **bypassed by default** due to `offline_tiles: true` | **PARTIAL / BROKEN / REGRESSED** (proxies 2D raster tiles only; no vector/PMTiles global endpoint; disabled offline by dirty diff; `MIRROR_ORIGINS: ""` empty) |
| `instruments/statistics_hud/` ABS SA2 `.q42` cubes | [mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/statistics_hud/mod.rs#L1-L120) | `#native-lab-statistics` panel (2 ACT SA2 cubes only) | **PARTIAL / BROKEN / REGRESSED** (tabular observer-standpoint panel only; **zero** map/choropleth/3D spatial overlay; WHO/WorldBank/OECD/WellFair not wired as map layers) |

Note the `#![allow(dead_code)]` suppressions masking unwired modules in:
- [world_grid/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/mod.rs#L9-L9)
- [plenum_world/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_world/mod.rs#L14-L14)
- [tile_region/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/tile_region/mod.rs#L9-L9)
- [gis_ingest.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/gis_ingest.rs#L6-L6)

---

## 2. Exact On-Disk GIS Datasets Audit (Byte Sizes, Feature Counts, Resolution Limits)

### 2.1 `data/ewm/datasets/cotter-gis/` (Cotter-Only Local Extract)

9 non-tile files totaling **4,162,378 bytes (4.16 MB)** plus 12 Terrarium PNGs totaling **1,049,910 bytes (1.05 MB)**:

| File | Bytes | Type | Exact Feature Count | Geometry Breakdown |
|---|---:|---|---:|---|
| `actmapi_cotter_buildings.geojson` | 10,780 | FeatureCollection | **12** | Polygon: 12 |
| `actmapi_cotter_mature_trees.geojson` | 660,392 | FeatureCollection | **2,000** | Point: 2,000 (API `resultRecordCount=2000` cap) |
| `actmapi_cotter_road_centrelines.geojson` | 60,130 | FeatureCollection | **20** | LineString: 19, MultiLineString: 1 |
| `actmapi_cotter_road_edges.geojson` | 331,282 | FeatureCollection | **96** | LineString: 95, MultiLineString: 1 |
| `actmapi_cotter_soil_landscapes.geojson` | 964,862 | FeatureCollection | **18** | Polygon: 18 |
| `actmapi_cotter_vegetation_2026.geojson` | 1,505,145 | FeatureCollection | **262** | Polygon: 262 |
| `actmapi_cotter_water_line.geojson` | 138,819 | FeatureCollection | **101** | LineString: 101 |
| `actmapi_cotter_water_poly.geojson` | 480,387 | FeatureCollection | **32** | Polygon: 31, MultiPolygon: 1 |
| `cotter-gis-receipts.json` | 10,581 | Receipt JSON | 20 receipts | **STALE:** lists `actmapi_cotter_buildings.geojson` as **98 bytes** ([cotter-gis-receipts.json](file:///C:/github/webizen-website/data/ewm/datasets/cotter-gis/cotter-gis-receipts.json#L168-L176)), vs **10,780 bytes** on disk |
| `terrarium_z14/14_14969..14972_9911..9913.png` | 1,049,910 | 12× PNG (`4×3` grid) | 12 tiles | Single zoom `z14` only (~9.5 m/px at 35°S), covering `148.926..-35.342` to `148.984..-35.308` (~5.3 km × 3.8 km) |

### 2.2 `data/ewm/datasets/raw/` (13 Files, 903,823 Bytes)

| File | Bytes | Contents / Truncation |
|---|---:|---|
| `actmapi_road_centrelines.geojson` | 34,944 | 40 LineStrings |
| `actmapi_vegetation_2026.geojson` | 137,602 | 30 Polygons |
| `actmapi_water_body_line.geojson` | 91,507 | 39 LineStrings, 1 MultiLineString |
| `nsw_fsdf_hydrology.geojson` | 102,122 | 80 LineStrings |
| `nsw_fsdf_roads.geojson` | 124,434 | 80 LineStrings |
| `ala_corridor_species_facets.json` | 8,292 | `occurrences: 0` (facet summary of 11,797 records) |
| `ala_corridor_target_taxa.json` | 148,003 | **60** sampled occurrences out of `totalRecords: 693` |
| `ala_regional_target_taxa.json` | 95,899 | **40** sampled occurrences out of `totalRecords: 70,881` |
| `data_act_sportsground_assets.json` | **161** | **EMPTY STUB:** literally 40 empty objects `[{},{},...,{}]` |
| `data_act_threatened_species.json` | 23,413 | List of 50 records |
| `data_act_tree_assets.json` | 41,973 | List of 50 records |
| `nsw_fsdf_elevation_meta.json` | 2,671 | ArcGIS REST metadata only (3 layers, zero pixels) |
| `nsw_seed_svtm_pct.json` | 92,802 | CKAN search metadata only (`result` dict, zero geometry) |

### 2.3 `data/ewm/datasets/regional-packs/` (4 Tiny 1 km × 1 km Squares)

Total across all 33 files: **2,456,814 bytes (2.46 MB)** — of which **2,016,032 bytes (82%)** is just the 8 Cotter `world-tiles/*.f32` files (`tile_m2_m1`..`tile_1_0`, each `252,004 B = 251×251` `f32le` at `4.0 m` spacing, covering `4 km × 2 km`).

Binary header inspection of all four `vectors.pmtiles` (PMTiles v3 `127 B` header + gzip MVT payloads) and `dem_1km.f32` (`65,536 B = 128×128` `f32le`, `~7.87 m` spacing over `1 km × 1 km`):

| Pack ID | `dem_1km.f32` (Bytes / Range AHD m) | DEM Provenance (`pack-manifest.json`) | `vectors.pmtiles` (Bytes / Tiles / Zoom) | Decompressed MVT Payload Contents | `contours.landxml` (B) | `slga_soil_horizons.cbor` (B) |
|---|---|---|---:|---|---:|---:|
| `cotter` | 65,536 B (`464.11–555.30 m`) + 8×252,004 B `world-tiles` (`461.48–667.86 m`) | Terrarium z14 / GA DEM | **29,439 B** (2 tiles, `z13–z14`) | Chunk 0: 42,273 B; Chunk 1: 39,047 B (ACTmapi roads, waterways, water polys, buildings) | 26,641 (unloaded) | 1,739 (6-entry point profile, unloaded) |
| `omeo-1834` | 65,536 B (`680.94–1,294.75 m`) | **SYNTHETIC:** `"Webizen Open Geomorphology Synthesis"` | **1,708 B** (2 tiles, `z13–z14`) | Chunk 0: 790 B; Chunk 1: 798 B — **3 roads, 2 creeks, 1 water poly, 3 buildings** | 26,053 (unloaded) | 1,739 (unloaded) |
| `sydney` | 65,536 B (`0.00–96.52 m`) | **SYNTHETIC:** `"Webizen Open Geomorphology Synthesis"` | **1,611 B** (2 tiles, `z13–z14`) | Chunk 0: 751 B; Chunk 1: 755 B — **3 roads** (`George St`, `Harbour Bridge`, `Circular Quay`), **2 water lines, 1 water poly, 3 buildings** | 25,337 (unloaded) | 1,740 (unloaded) |
| `talbingo` | 65,536 B (`385.00–1,180.00 m`) | Claimed GA ELVIS / Snowy `128×128` | **1,706 B** (2 tiles, `z13–z14`) | Chunk 0: 788 B; Chunk 1: 792 B — **3 roads, 2 creeks, 1 water poly, 3 buildings** | 25,985 (unloaded) | 1,725 (unloaded) |

**Total combined PMTiles vector data for all of Australia outside Cotter:** `1,708 + 1,611 + 1,706 = 5,025 bytes` (5.0 KB).

### 2.4 Index, Catalog, and Edge Worker Files

- `data/ewm/plenum-world-index.q42.yaml`: **696,933 B** (`plenum-world-index.q42`: **159,608 B**, `.n3`: **162,595 B**). Contains **150 zone blocks** (`lat: [-38.68, -16.25]`, `lon: [115.8538, 153.499]` — Australia only; **0** non-Australian zones). 95 zones declare `osm_surveyed: true` with `wgs84_bounds`, 30 declare `osm_surveyed: false`, 25 omit the field (220 total `osm_surveyed:` lines in the file counting sub-records).
- `data/ewm/world-tiles.q42.yaml`: **167,878 B**, 6,417 lines (`world-tiles.q42`: **104,910 B**, `.ttl`: **121,187 B**). Anchored solely to Cotter (`-35.325045, 148.951647, 480.12 m AHD`). **Never loaded** by `tile_region/loader_wasm.rs` (dead code).
- `data/ewm/geospatial-layers.json`: **7,753 B**, 8 declared layers (`3` local Geo-RDF + `5` external WMS/XYZ/GeoSPARQL). **Zero runtime loaders** in Rust or JS.
- `data/ewm/abs/` (6 data files + summary, 116,866 B total): 18 + 15 + 39 = **72** ACT-only observations.
- `data/ewm/international/` (6 data files + summary, 33,064 B total): 9 World Bank + 10 WHO + 8 DBnomics/OECD = **27** national scalar observations.
- `tooling/cloudflare-worker/tile_proxy.mjs` (**4,192 B**) & `worker/src/index.mjs` (**14,560 B**): Edge proxies for `/tiles/{osm,relief,topo,sat}/{z}/{x}/{y}.{png,jpg,jpeg}` (`z <= 19`) and R2 byte-range serving for `/*.pmtiles` + `/intenteco/*`, `/poiesis/*`, `/humancentrichealth/*`. Note `worker/wrangler.jsonc` line 25 sets `"MIRROR_ORIGINS": ""` (zero failover mirrors configured).

---

## 3. Proof of Core Architectural Failures

### 3.1 Split-Brain Disconnect: 2D HTML `<canvas>` Map vs 3D QualiaPortal Viewport

The repository advertises an *"Australian GIS & OpenStreetMap Multi-Layer Atlas"* ([controls.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/controls.rs#L42-L42)), but it is an **isolated 2D HTML `<canvas id="native-aus-map-canvas">`** drawer completely disconnected from the 3D WebGPU/WebGL2 `QualiaPortal` renderer:

1. **Dirty-Tree Offline Regression (Hardcoded Green Australia Polygon):** Uncommitted working-tree edits flipped `offline_tiles` from `false` to `true` in [types.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/types.rs#L218-L218) and added `live_tile_proxy_opted_in()` in [tile_fetcher.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/tile_fetcher.rs#L96-L135). Unless the page explicitly sets `window.__webizenTileProxy = true` or `<html data-live-tile-proxy="1">`, `draw_slippy_tiles()` immediately returns after painting `draw_offline_australia_fallback()` — a **50-point hardcoded polygon of mainland Australia + 8-point Tasmania + 6 straight-line state borders + 10° graticule** in dark green `#1f3a2e` ([features_data.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/features_data.rs#L172-L200)). Zero occurrences of `__webizenTileProxy` or `data-live-tile-proxy` exist anywhere in `site/`!
2. **Broken Explorer Beacon Sync:** `live_explorer_wgs84()` ([mercator.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/mercator.rs#L66-L78)) never calls `active_region_lat_lon()`. It only checks whether DOM attribute `data-default-epoch` contains `"1834"`, otherwise hardcoding `COTTER_ANCHOR_LAT, COTTER_ANCHOR_LON`. Visiting Sydney or Talbingo leaves the 2D map beacon stranded in Canberra!
3. **One-Way Coarse Handoff:** Clicking `"Enter Regional 3D Terrain →"` ([inspector_dom.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/inspector_dom.rs#L140-L165)) closes the drawer and emits `webizen:navigate-zone`, which does **not** load OSM tiles, satellite imagery, buildings, or terrain for that coordinate into 3D — it calls `route_plenum_zone_wgs84()` and switches to one of the 4 tiny 1 km squares.
4. **No Continuous Camera/Zoom Coupling:** Panning or zooming the 2D map between `z3.3` and `z18.0` never moves the 3D camera, and flying/zooming the 3D camera never loads slippy raster/vector tiles.

### 3.2 Trapped in a 600 m Baked Cotter Mesh + 4 Disconnected 1 km Squares

- The primary world is hardcoded to a `600 m × 600 m` Cotter chunk: `CATCHMENT_600M_MIN_XZ = [-300.0, -300.0]`, `CATCHMENT_600M_MAX_XZ = [300.0, 300.0]` ([live_singleton.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_world/live_singleton.rs#L12-L13)), with an analytical inner relief blended out at `295.0..460.0 m` ([terrain.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/locomotion/terrain.rs#L287-L297)).
- Around that sits the hardcoded 8-tile `COTTER_8_DEM_TILES` mosaic covering `[-2000..+2000] × [-1000..+1000] m` (`4 km × 2 km`) ([geo_cdlod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/geo_cdlod.rs#L54-L63)).
- Outside Cotter, **only 3 other `1 km × 1 km` squares exist** (`talbingo`, `omeo-1834`, `sydney`), each a `128×128` grid (`7.87 m` vertex spacing), two of them explicitly synthetic.
- **There is zero global WGS84 slippy-tile (`z0..z20`), quadtree, HEALPix, or cubed-sphere 3D terrain streamer** anywhere in `webizen-world-host`.
- **Cotter PMTiles Bug:** Even for Cotter, `mount_cotter_outer_splatted_terrain()` decodes `cotter/vectors.pmtiles` asynchronously ([regional_render.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/regional_render.rs#L323-L343)) and **only writes `pmtiles_vector_vertices` into `window.__webizenRegionState`** — it never calls `overlay_verts_to_slot_mesh()` or `w.portal.add_mesh_slot(REGIONAL_PMTILES_SLOT_ID, ...)`!

### 3.3 Exact Code Behavior Beyond ±295 m / 1 km, Clicking the 150 Zones, and Arbitrary Earth Coordinates

1. **Walking / Driving / Flying Past ±295 m (Cotter):**
   - At `d_edge = x.abs().max(z.abs()) <= 295.0`, `cotter_blended_dem_height()` returns `inner_y` (and carves a **`-4.5 m` underbias trench** inside `250..295 m` on the outer splatted mesh so it stays hidden underneath the inner mesh) ([terrain.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/locomotion/terrain.rs#L287-L291)).
   - From `295..460 m`, it smoothsteps from analytical `natural_height` to the `4 km × 2 km` Cotter `.f32` DEM ([terrain.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/locomotion/terrain.rs#L293-L296)).
   - At `±512 m` increments, `recenter_quantized_live_world()` shifts `f32` scene origins cleanly ([ewm_tick.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/ewm_tick.rs#L170-L195)), **but no tile streamer is triggered** (`TileStreamScheduler` and `tile_region::loader_wasm` are dead code).
   - Past `[-2000..2000] × [-1000..1000] m` (or past `±500 m` on any of the 3 regional 1 km squares), `ACTIVE_DEM_GRID` stops covering `(x, z)`, `PlenumWorld::has_m64_coverage_at` returns `false`, and `terrain_height_at()` silently falls through to **infinite procedural cosine/sine math `outer_height(x, z)`** ([terrain.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/locomotion/terrain.rs#L303-L323)).
2. **Clicking Any of the 150 `plenum-world-index` Zones:**
   - `world_events.rs` handles non-hardcoded zones via `route_plenum_zone_wgs84()` ([world_events.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/world_events.rs#L404-L447)), which calls `select_nearest_regional_pack()` ([zone_routing.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/zone_routing.rs#L124-L149)).
   - **Verified misrouting across all 150 zones in `plenum-world-index.q42.yaml`:**
     - Mapped to `cotter`: **73** zones
     - Mapped to `sydney`: **48** zones
     - Mapped to `omeo-1834`: **23** zones
     - Mapped to `talbingo`: **6** zones
     - Zones **>50 km** from their substituted 1 km terrain pack: **74 / 150 (49.3%)**
     - Zones **>200 km** from their substituted 1 km terrain pack: **56 / 150 (37.3%)**
     - Worst offenders:
       - `perth-convention-exhibition-centre` (`-31.957, 115.854`) → `omeo-1834` (**2,949.2 km wrong**)
       - `elizabeth-quay-footbridge-perth` (`-31.958, 115.858`) → `omeo-1834` (**2,948.9 km wrong**)
       - `corridor-sw-wa-karri-coast-highway` (`-34.600, 116.100`) → `omeo-1834` (**2,839.3 km wrong**)
       - `fnq-daintree-coral-terrain` / `coral-sea-lagoon-estuary` (`-16.250, 145.418`) → `sydney` (**2,042.9 km wrong**)
       - `port-douglas-sugar-wharf-pavilion` (`-16.483, 145.462`) → `sydney` (**2,016.7 km wrong**)
   - On arrival, `apply_regional_pack_to_world()` **clears all existing scene assets** (`w.scene.assets.clear()`), drops Cotter slots, uploads the 128×128 square + 1.6 KB PMTiles overlay, and **overwrites `ACTIVE_REGION_ANCHOR` with `(pack.anchor_lat, pack.anchor_lon)`** ([regional_render.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/regional_render.rs#L148-L151), [regional_render.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/regional_render.rs#L397-L469)).
3. **Requesting Arbitrary Earth Coordinates (e.g., Tokyo, London, New York, Uluru):**
   - Outside Australia, the 2D map shows empty ocean `#0c2233` (when offline) because only `AUS_MAINLAND_COAST` and `TAS_COAST` are embedded.
   - In 3D, `route_plenum_zone_wgs84()` computes geodesic distance to the 4 SE Australian packs and silently drops Tokyo/London/New York onto `sydney`, `omeo-1834`, or `cotter` while displaying the requested lat/lon in the status banner text ([world_events.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/world_events.rs#L440-L446)).

---

## 4. Inventory of Existing Upstream Geospatial Engines Ignored, Stubbed, or Unwired

Total measured source across the five upstream geospatial modules: **158 `.rs`/`.wgsl` files, 50,698 lines, 2,084,636 bytes (~2.09 MB)**.

| Upstream Crate / Directory | Size (Files / Lines / Bytes) | Rich Capabilities Already Built Upstream | Actual Usage in `webizen-world-host` | Verdict |
|---|---:|---|---|---|
| `qualiaDB/crates/qualia-geospatial/src/` | 15 / 3,128 / 135,647 B | `GeodeticFrame`, `WmsTileStreamer` (32-layer GPU 2D texture array LRU cache, [wms_streamer.rs](file:///C:/github/qualiaDB/crates/qualia-geospatial/src/wms_streamer.rs#L1-L102)), `geotiff.rs` (COG window + Terrarium/Terrain-RGB decode), `jp2_wavelet.rs` (HTJ2K 5/3 & 9/7 DWT), `hilbert.rs`, `corridor.rs`, `wfs.rs`, `isogloss.rs`, `ocs_geodesy.rs` | `Cargo.toml` pulls with `default-features = false` ([Cargo.toml](file:///C:/github/webizen-website/native/world-host/Cargo.toml#L40-L40)). Only `geodesic_inverse` + `OcsFloatingOrigin64` used. `WmsTileStreamer`, `geotiff`, `jp2_wavelet`, `wfs`, `corridor`, `isogloss` are **100% unused**. | **REAL CODE, UNWIRED / DEAD** |
| `qualiaDB/crates/qualia-core-db/src/domains/geospatial/` | 74 / 24,748 / 1,091,814 B | Full consent-gated Overpass `OsmAdapter` reconstructing nodes/ways/multipolygons + GeoSPARQL WKT ([osm_adapter.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/domains/geospatial/adapters/osm_adapter.rs#L78-L290)), zero-heap `pmtiles_mvt_io.rs` ([pmtiles_mvt_io.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/domains/geospatial/gis_io/pmtiles_mvt_io.rs#L1-L180)), `kml_gpx_gml_dxf_osm.rs` ([kml_gpx_gml_dxf_osm.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/domains/geospatial/gis_io/kml_gpx_gml_dxf_osm.rs#L1-L120)), `cog_wcs_wms_wmts.rs`, `datacube_zarr_netcdf_grib.rs`, `filegdb_gpkg_fgb.rs`, `lidar_copc_m64.rs`, `ogc_feature_services.rs`, `ogc_sensor_stac.rs`, `shp_parquet_geojson.rs`, `dggs_rtree_hot.rs`, `wgs84_karney.rs`, `gp_*` geoprocessing, `terrain/*` erosion, `wgsl_kernels/*` | Only `M64StrataCell` struct type imported in `world_grid/gpu_types.rs:6`. **All 73 other modules (Overpass OSM, PMTiles, WMS/WMTS/WFS, GeoParquet, COPC LiDAR, Zarr, DGGS R-tree, geoprocessing) are 100% unwired.** | **REAL CODE, UNWIRED / DEAD** |
| `qualiaDB/crates/webizen-render/src/geo_viewport/` | 15 / 3,531 / 144,346 B | `cdlod_pipeline.rs` + `cdlod_terrain.wgsl`, `vector_pipeline.rs` + `vector_overlay.wgsl`, `limb_pipeline.rs` + `atmosphere_limb.wgsl`, `mvt_pmtiles_curved_labels.rs` (curve-following centerline glyph placement + R-tree collision solver, [mvt_pmtiles_curved_labels.rs](file:///C:/github/qualiaDB/crates/webizen-render/src/geo_viewport/mvt_pmtiles_curved_labels.rs#L1-L119)) | Only CPU helper math called (`select_cdlod_quadtree_nodes`, `build_curved_polyline_overlay_mesh`, `evaluate_limb_optical_depth_cpu`). **No GPU CDLOD render pass, no curved-label glyph pass, no vector overlay WGSL pass, no atmosphere limb WGSL pass wired.** | **REAL CODE, UNWIRED / DEAD** |
| `hypermedia-production/crates/locus-geospatial-codecs/src/` | 46 / 12,854 / 493,196 B | Pure-Rust `unsafe`-free decoders for PMTiles v3, MVT, COG/GeoTIFF + BigTIFF + HTTP 206 range planner, JPEG 2000 (JP2/GeoJP2/GMLJP2), LAS/LAZ LiDAR, FileGDB, LandXML, MapInfo MIF/MID, KML, WKB, ADS-B aircraft, AIS vessels ([lib.rs](file:///C:/github/hypermedia-production/crates/locus-geospatial-codecs/src/lib.rs#L1-L65)) | `world-host` uses only PMTiles v3/MVT in `geo_vectors.rs` (and dead `gis_ingest.rs`). `world-gis-chunk` compiles COG/JP2/LAZ/PMTiles into `webizen_gis_bg.wasm` (702 KB) which has **zero callers**. FileGDB, MapInfo, ADS-B, AIS are **100% unused**. | **REAL CODE, UNWIRED / DEAD** |
| `hypermedia-production/crates/geodesy-spatial-analysis/src/` | 8 / 6,437 / 219,633 B | Karney WGS84 direct/inverse, DGGS, Tissot distortion, Ordinary Kriging, Horn slope/aspect/hillshade/marching-squares contours, Dijkstra/TSP/isochrones, topology validation, `SlgaSixHorizonProfile`, corridor cut-and-fill ([lib.rs](file:///C:/github/hypermedia-production/crates/geodesy-spatial-analysis/src/lib.rs#L1-L65)) | **Not even listed in `native/world-host/Cargo.toml`!** | **REAL CODE, UNWIRED / DEAD** |
| `ecopunk` (`docs/qa/implementation-2026-10-28/geography-libraries-review/`) | Spec & seam audit | Read-only adaptation package reviewing `EarthCraft` (MIT 3D globe), `nerthus` (MIT 182-node erosion), and `RustGIS` (Apache-2.0 16-format GIS) ([README.md](file:///C:/github/ecopunk/docs/qa/implementation-2026-10-28/geography-libraries-review/README.md#L1-L45)) | Zero code integrated into `webizen-world-host`; all `GEO-W1..W5` work packets explicitly marked `prepared_inactive`. | **REAL CODE, UNWIRED / DEAD** |

---

## 5. Status of Every Switchable Layer

| Layer Category | 2D Map (`australia_map`) Status | 3D Viewport (`QualiaPortal`) Status | Data Reality on Disk | Verdict |
|---|---|---|---|---|
| **OSM Roads, Buildings, POIs, Waterways** | Broken/offline by default (`offline_tiles: true`); 7 hardcoded highways & 5 rivers on fallback canvas | Cotter PMTiles decoded but **never mounted to GPU slot**; 3 other packs have only 3 roads/2 creeks/1 water poly/3 boxes each; 0 POIs | Cotter: 29 KB PMTiles + 12 GeoJSON buildings; others: 1.6–1.7 KB PMTiles | **PARTIAL / BROKEN / REGRESSED** |
| **Satellite / Aerial Imagery** | `"Satellite"` button exists ([controls.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/controls.rs#L104-L104)) pointing to `/tiles/sat/...` (Esri World Imagery proxy), **disabled offline by default** | **Zero** satellite/aerial drape in 3D (`WmsTileStreamer` unused; `actmapi-imagery-topo` in `geospatial-layers.json` never loaded) | Zero local satellite raster tiles | **PARTIAL / BROKEN / REGRESSED** |
| **Terrain Contours / Hillshade** | `"GIS Topo"` button exists pointing to `/tiles/relief/...`, **disabled offline by default**; zero contour lines | Flat uniform `161×161` / `129×129` heightfields only; **no contours or hillshade overlay** | `contours.landxml` (~26 KB × 4) exists on disk, **never fetched at runtime** | **PARTIAL / BROKEN / REGRESSED** |
| **SLGA 6-Horizon Soils** | No toggle or layer | Not fetched or rendered (`slga_cbor_url` dead field in `zone_routing.rs`) | 4× single-point 1.7 KB CBOR / 2.4 KB JSON profiles (not a gridded soil map); Cotter has 18 soil polygons unused at runtime | **REAL CODE, UNWIRED / DEAD** |
| **Hydrology** | 5 hardcoded polyline rivers ([features_data.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/features_data.rs#L202-L220)) | `33×33` coarse `DemHydrologyGrid` solved per active 1 km/4 km pack (`WATER_SURFACE_WGSL` / WebGL2 blend); **zero** continental drainage network | Cotter: 101 lines, 32 polys; raw NSW: 80 lines | **PARTIAL / BROKEN / REGRESSED** |
| **Biosphere Occurrences (ALA / GBIF)** | 7 hardcoded biome circles ([features_data.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/features_data.rs#L104-L169)); zero occurrence points | Static Cotter species placements only; `gbif_live_parse_deferred() == true` ([gis_ingest.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/gis_ingest.rs#L98-L100)) | ALA sampled 60/693 and 40/70,881 records; `data_act_sportsground_assets.json` = 40 empty `{}` | **PARTIAL / BROKEN / REGRESSED** |
| **ABS / OECD / WorldBank / WellFair Socioeconomic** | **Zero** map layer, choropleth, or toggle | **Zero** 3D spatial overlay; ABS HUD (`instruments/statistics_hud`) is a non-spatial text/comparison panel covering 2 ACT SA2s; WHO/WorldBank/OECD/WellFair have zero spatial bindings | 72 ACT ABS observations + 27 national scalar observations | **PARTIAL / BROKEN / REGRESSED** |
| **Civics / Custodianship Layers** | 12 hardcoded text labels (`CUSTODIAL_COUNTRY_LABELS`) gated by `layer_civics` ([labels.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/labels.rs#L44-L66)); **zero** boundary polygons or interactive governance records | **Zero** 3D boundary/custodianship overlay; `abs-iloc-indigenous-staged` explicitly `staged_not_published` | No polygon boundaries on disk | **HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)** |
| **Bitemporal 1788–2050 Historical Strata** | Era filter pills filter marker list + 2 hardcoded 1834/1835 dashed lines; **zero** historical map plates or raster overlays | `FourStratumEarthEvaluator::cotter_bend_default()` hardcodes 5 Cotter earthworks (1912–2028) & 2003 bushfire curve in Rust; `omeo-1834` is a synthetic 1 km heightfield | No 1788–2050 global historical tiles; 2026 static snapshot only | **HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)** |

---

## 6. Bottom-Line Conclusion

The current codebase has **extraordinary unused libraries** (`~2.09 MB` of real pure-Rust/WGSL geospatial code in `qualiaDB` and `hypermedia-production`) wrapped around a **fundamentally broken, hardcoded, offline-locked prototype** in `webizen-world-host`. Until:
1. The split-brain 2D `<canvas>` (`australia_map`) is replaced by or unified with a real WGS84 multi-zoom (`z0..z20`) GPU viewport (`webizen-render::geo_viewport` + `qualia-geospatial::WmsTileStreamer` + live PMTiles v3/MVT vector tiles),
2. `zone_routing.rs`'s 4-pack nearest-neighbor lie is eliminated in favor of real on-demand global DEM/COG/PMTiles streaming wired through `tile_region` and `TileStreamScheduler`,
3. `geo_cdlod.rs` actually binds and renders its CDLOD quadtree node instances instead of emitting phantom telemetry over a flat uniform grid, and
4. Unwired datasets (`contours.landxml`, `slga_soil_horizons`, `geospatial-layers.json`, Overpass `OsmAdapter`, ABS/OECD/WorldBank/WellFair spatial joins) are actually connected to live GPU and UI layers,

`webizen-world` cannot honestly claim to be an open, navigable, multi-layer Earth.
