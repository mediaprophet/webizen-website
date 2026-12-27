# Webizen Website `0.0.41.7` — Open-World Update Specification

> **Superseded by:** [`MASTER-REQUIREMENTS-AND-SOTA-SPEC-0.0.41.7.md`](MASTER-REQUIREMENTS-AND-SOTA-SPEC-0.0.41.7.md) (adds Wave-2 upstream SOTA reality matrix, anti-mock/skirting audit ledger + 12 hard enforcement rules, git regression forensics, visual/shader/PNG binary audit, and authoritative product requirements taxonomy).

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
Preserving the moral and material interests of the author (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)), human dignity, human agency, and Permissive Commons interoperability.

---

## Baseline Stack Pinned (`origin/0.0.41.7`)

| Repository | Branch | Commit SHA | Role in This Specification |
|---|---|---|---|
| `mediaprophet/license` | `0.0.41.7` | `f77bd0fee` | Rights & remuneration ontologies (`rights-instrument-model.ttl`) |
| `mediaprophet/anvil` | `0.0.41.7` | `821d20ff1` | `#![no_std]` hardware profiles (`H0`–`H6`), `hmc_streaming`, `p64_residency`, `maturity_gate` |
| `mediaprophet/etalon` | `0.0.41.7` | `e0f119916` | `etalon-render`, `etalon-wgsl-forge`, `etalon-sim`, `etalon-wasm`, `etalon-inference-kernel`, `prism` |
| `mediaprophet/qualiaDB` | `0.0.41.7` | `e72f772b3` | `qualia-core-db` (`portal`), `webizen-render`, `qualia-geospatial`, `qualia-p64-runtime`, `hmc-kit`, `qualia-audio`, `qualia-qdnf` |
| `mediaprophet/hypermedia-production` | `0.0.41.7` | `8a4e88217` | `asset-production-vibe` (1,300 morphisms), `geodesy-spatial-analysis`, `locus-geospatial-codecs`, `terrain-erosion-solvers`, `biosphere-authoring-forge` |
| `mediaprophet/synth` | `0.0.41.7` | `07ff7b3b5` | `qprod`, `cook-dag`, `upgrade-assets`, `build-cotter-watercourse`, `auto-realism`, `hero-materials`, `convert-3d`, `synth-p64-forge`, `h6-master-export` |
| `mediaprophet/webizen-website` | `0.0.41.7` | `c0dd9b056` | Target browser WASM runtime (`native/world-host`), `data-pack-builder`, `site/`, `tooling/` |

## Executive Verdict

Today, `webizen-website` on `0.0.41.7` **loses to a stock monolithic Three.js open-world app** on boot time, streaming smoothness, cross-browser visual fidelity, character/vehicle animation, and geographic reality — **even though the `0.0.41.7` stack beneath it already ships nearly every capability required to decisively beat Three.js.**

Two independent read-only adversarial audits and two `0.0.41.7` capability-exploration audits established the root cause: **integration gap, architectural theater, and packaging drift** rather than missing core engine math. Specifically:
1. The live browser app is a **single 600 m × 600 m hardcoded Cotter Bend sandbox** grounded on a synthetic sine-wave heightfield while 6 competing terrain/tile/clipmap modules sit dead or telemetry-only.
2. `world-host` rebuilds and re-uploads the **entire world GPU buffer** on every stream/LOD tick inside a **15.64 MiB uncompressed WASM** boot waterfall.
3. The **WebGL2 backend discards normal maps, ORM maps, KTX2, shadows, IBL, and GPU skinning** (capped at 512 px albedo + 11.8 FPS CPU skinning) while emitting telemetry claiming full WebGPU WGSL shaders are bound.
4. `SKL2` is metadata-only, GPU skinning hits a 128-joint global UBO wall, Explorer IK drops 6/13 joints on name mismatch, vehicle wheels are unarticulated rigid hulls, and wildlife runs frozen parametric ellipses.
5. **All 424 `.hmc` bundles across `eco-intent` and `poiesis` are already 4 KiB-aligned `QBDL` v1** (422/424 with embedded `KTX2`), yet `webizen-website` serves loose `.10d` files carrying 70–83% unused `SpatialIndex`/`Topology` wire bloat, stale `ecopunk.org` IRIs, broken cartridge SHA-256 digests, and `sha256: ""` verification bypasses.

This document specifies the **12-packet, 4-phase engineering plan (`WWS-01`–`WWS-12`)** to eliminate every defect and turn `webizen-website` into a genuinely Earth-scale, physically rigged, decentralized open-world browser platform.

---

## 1. Adversarial Defect Ledger (Verified Evidence on `0.0.41.7`)

### 1.1 Runtime, Boot & Rendering

| ID | Severity | Verified Evidence | Defect |
|---|---|---|---|
| `RT-01` | CRITICAL | `native/world-host/src/runtime/stream/catchment_fetch.rs:133-186`; `catchment_upload.rs:53`; `dynamic_world/loader_mesh.rs:69,116-207`; `qualiaDB/crates/qualia-core-db/src/render/portal/mod.rs:2325` → `scene_loader.rs:21-51` (`load_body_organs_colored`) | **Monolithic O(world) full re-decode & GPU rebuild on every stream/LOD/dynamic mount.** Every tick packs all resident `.10d` buffers into a JS `Array<Uint8Array>`, copies them back into Rust (`to_vec()`), re-decodes every `.10d`, concatenates the entire world into one buffer, resets all `SKL1` players, and re-uploads to GPU. On mount failure (`loader_mesh.rs:155,191`), rollback calls `load_scene_assets` a second time. |
| `RT-02` | CRITICAL | `native/world-host/src/runtime/stream/hooks.rs:228-276` | **Fake `WorkerAssetPool`.** Runs `fetch_verified_asset` and SHA-256 verification directly on the browser main thread instead of a real Web Worker (`etalon-wasm` `WorkerSteward`). |
| `RT-03` | CRITICAL | `site/pkg/native-world/webizen_world_bg.wasm` (**16,397,411 B / 15.64 MiB**) + `webizen_world.js` (435,257 B); `boot/mod.rs:28-235`; `boot/q42_admit.rs:48-197`; `graphics/init.rs:95-145`; `site/pkg/native-world/qualified/` (74 historical dirs, **1,521.79 MiB**) | **15.64 MiB uncompressed WASM + 15+ serial blocking boot fetches.** `boot()` serially awaits `resolve_boot_vibe` → `runtime-identity.q42.yaml` → cartridge index + boot cartridges → `publication/world.q42` → `spatial-graph.q42` → GPU init (up to 3.5 s WebGPU probe + 10 s cold budget) → `catalog.q42` → `species-catalog.q42` → `cosmos-catalog.q42` → `spatial-directory.q42` → `scene.q42` (1.2 MB) → `taxi-park.q42` → water → all textures → first-paint assets before frame 1. Also 1.52 GB local untracked `qualified/` bloat. |
| `RT-04` | CRITICAL | `boot/portal_init.rs:55-78`; `qualiaDB/.../portal/mod.rs:564`; `frame_loop.rs:144` | **Seconds-vs-milliseconds boot tick bug.** Boot calls `portal.tick(canvas, 0.016)` (seconds) on a method expecting `dt_ms: f32` (milliseconds), while `creation-loader` hides the scene until `w.frames == 2` and canvas sits in Tron holodeck mode (`set_sky_preset(0)`). |
| `RT-05` | CRITICAL | `qualiaDB/.../portal/texture_upload.rs:16,163-206`; `render/anatomy/webgl2_shaders.rs:10-220`; `scene_animation.rs:172-192`; `boot/portal_init.rs:116-143,173-204` | **Gutted WebGL2 backend + fabricated WGSL telemetry.** `WEBGL2_MAX_TEXTURE_DIMENSION = 512` downscales all textures to ≤512 px; normal maps (`role == 1`) and ORM maps (`role == 2`) return `Ok(true)` without uploading to GL (`u_base_tex` only); KTX2 returns `Ok(false)` (untextured fallback); zero shadow maps, zero IBL, zero SSAO, `tier_water_quality = 0`, zero GPU skinning. Yet `portal_init.rs:173-204` unconditionally reports `"mesh.wgsl+foliage_sggx+PROSPECT-D · water.wgsl+Q42EMF64 · sky.wgsl · emf_volumetric"` as bound. |
| `RT-06` | MAJOR | `native/world-host/src/shaders/etalon_tile_emf_v1_1.wgsl` (12,363 B, `world_grid/gpu_types.rs:12` → `wasm_stream.rs:69`); `runtime/plenum_holo_raymarch.wgsl` (4,049 B, `play/state.rs:164`) | **Dead uncompiled WGSL shipped in WASM for string telemetry.** Neither shader is compiled or bound to any GPU pipeline; runtime only calls `.len()` and `.contains("@builtin(frag_depth)")` to populate JSON telemetry. |
| `RT-07` | MAJOR | `runtime/instances/portal_fast.rs:17-46,51-259`; `portal_bind.rs:30-108,226` | **No frustum culling, CPU repacking, subterranean sentinels & `SPC-04` starvation.** `bind_resident_culled_fast` uses only 2D XZ radial culling, repacks all matrices on CPU, drops `bounding_radius_m` (`&Value::Null`), caps dense props at 65 m / small flora at 85 m, caps total instances at 10,000, hides culled assets at `(0, -500, 0)` scale `0.001`, and deducts full prototype triangle count **per instance** (`SPC-04`). |
| `RT-08` | MEDIUM | `runtime/textures/fetch.rs:147-197`; `textures/probe.rs:208-268` | **Sequential 14-URL 404 probing loop.** Missing `MAT1` digests probe up to 14 guessed URLs sequentially (`foliage/sporocarp/mycelium/thallus/frond/surface/bark` × `png/ktx2`) with 2 ms `sleep_ms` yields on the main async loop. |

### 1.2 Movement, Collision & Camera

| ID | Severity | Verified Evidence | Defect |
|---|---|---|---|
| `MV-01` | MAJOR | `runtime/frame_loop.rs:64-65`; `locomotion/core_step.rs:288-320`; `play/ewm_tick.rs:186-206` | **Zero-velocity collide-and-slide & 60 Hz step-up bounce.** `ewm_tick.rs` calls `slide_outside_dynamic_obstacles(..., 0.0, 0.0, ...)` (cannot slide tangentially, only teleports out of penetration). When `slide.stepped_up` lifts `core.pos[1]`, the next frame's `core_step.rs:318` snaps `self.pos[1] = ground_y`, producing 60 Hz vertical oscillation. |
| `MV-02` | MAJOR | `play/geometry_obstacles.rs:274-315`; `locomotion/terrain.rs:286-292`; `terrain_bvh.rs:152-177`; `ewm_tick.rs:69-92,102-119` | **Broken obstacle/slope/overhang/vehicle collision.** Obstacles are 8 m 2D cylinders matched by ~12 hardcoded English substrings (`take(96)`/asset); bridges, stairs, walls, and fences have zero collision. `slope_speed_factor` never returns `0.0` (85° cliffs walkable). `sample_exact_surface` returns highest `best_y` (cannot walk under bridges/arches). Vehicle slide passes `&[]` and hard-teleports backward at `DriveRegion` bounds. |
| `MV-03` | MAJOR | `locomotion/terrain.rs:119-227` (`REF_TERRAIN_MM`); `hmc_zone_loader/zone_streamer.rs:28-44`; `play/vehicle_placements.rs:34-37,73-77`; `site/realms/public-field-atlas.vibe:16-97` | **Hardcoded Cotter terrain & camp rectangle compiled into generic engine.** A 17×21 mm heightmap array for SHA-256 `bb895e81...` plus camp bounds `[-34..-8, 16..40]` and Jayco coordinates `(-14.6, 27.6)` pollute any other realm loaded within `[-305..305]`. The same trig heightfield is duplicated in `public-field-atlas.vibe`. |
| `MV-04` | MAJOR | `play/camera_sync.rs:14-16,48-77`; `camera_ctrl.rs:81-137`; `input/pointer.rs:133,146-160`; `input/keyboard.rs:126-131` | **Camera director double-eval & FOV clobber.** `apply_vehicle_camera_dt` calls `set_camera` (invoking transition with hardcoded `45.0°` FOV) then calls `apply_pose_with_transition` a second time with `frame.fov_deg`. `apply_vehicle_camera` hardcodes `1/60` dt. Terrain occlusion snaps instantaneously without spring damping. Pointer lock is hidden behind `M` instead of click-to-lock. |

### 1.3 Rigging, Animation & Living Actors

| ID | Severity | Verified Evidence | Defect |
|---|---|---|---|
| `RG-01` | CRITICAL | `qualiaDB/.../portal/scene_mesh.rs:607-621`; `scene_animation.rs:44,454-466` | **`SKL2` is metadata-only.** Zero `SKL2` sections are evaluated or skinned; only legacy `SKL1` constructs a `SkeletalPlayer`. |
| `RG-02` | CRITICAL | `qualiaDB/.../skeletal/gpu_skin_uniform.rs:11` (`MAX_GPU_SKIN_UNIFORM_JOINTS = 128`); `scene_mesh.rs:558-595`; `scene_animation.rs:180-189` | **128-joint global UBO cap → 11.8 FPS CPU skinning.** One shared 4,176 B `SkinningPaletteUniform` covers the entire scene. Beyond Explorer Male (17) + Female (17) + ~6 fauna species, actors silently drop to `gpu_joint_offset = None` and CPU-skin throttled to `0.085 s` (~11.8 FPS). Every WebGL2 actor runs 11.8 FPS CPU skinning. |
| `RG-03` | CRITICAL | `locomotion/effects.rs:51-98`; `webizen-kinematics/src/character/skl2_skeleton.rs:69-97`; `examples/fauna_skl1_rigger/explorer.rs:32-53`; `play/character_placement.rs:291-298` | **6/13 Explorer IK joints silently dropped.** IK targets 28-joint `SKL2` names (`pelvis_root`, `spine_lumbar`, `spine_thoracic`, `ribcage_sternum`, `toe_l`, `toe_r`), while baked `explorer-*-v3-skl1` rigs use 17-joint `SKL1` names (`explorer_male_root`, `spine_lower`, `spine_upper`). Without `pelvis_root`, hips cannot drop on slopes. Vehicle exit resets only 4 arm joints, leaving stale `head` deltas. |
| `RG-04` | CRITICAL | `play/vehicle_placements.rs:121-155`; `convertible_craft_placements.rs:188` | **Unarticulated rigid vehicle hulls.** `rig.wheels.spin_rad` and `rig.steer_rad` are never applied to `car-passat-b7--*`, `era-vehicle-*`, or `jayco-1980s-vintage-camper` wheel meshes (`spin_rad` only rotates a hover ring). |
| `RG-05` | CRITICAL | `play/wildlife_placements.rs:84-91,219-280`; `macros/biosphere.rs` (`#[allow(dead_code)]`) | **Parametric ellipses & frozen wildlife (`SPC-06`).** Fauna orbits hardcoded `home + (r*cos, 0.78*r*sin)` ellipses inside a 28 s cycle that is frozen 72% of the time; birds bob with `0.32 * sin(anim_s * 1.15)`. Generic flora wind sway and fauna FSM loops remain dead code. |

### 1.4 Earth Geodesy, GIS Data-Sources & Environment

| ID | Severity | Verified Evidence | Defect |
|---|---|---|---|
| `GI-01` | CRITICAL | `ocs_frames/origin.rs:370-431`; `play/ewm_tick.rs:142-145`; `plenum_world/floating_origin.rs:8-115`; `australia_map/mercator.rs:64-78` | **Telemetry-only floating origin & zero live WGS84→render transform.** `ecef_to_enu` has zero production callers. `recenter_quantized_if_needed` only increments `rebase_count` and stores a delta — never rebasing camera, GPU meshes, vehicles, or instances. Native and `wasm32` compile incompatible `ScaleRegime` enums. |
| `GI-02` | CRITICAL | `data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml:28` & `ocs_frames/tree.rs:257`; `data/ewm/world-tiles.q42.yaml:20-23`; `australia_map/types.rs:14-15`; `play/place_relocation.rs:159` | **Four contradictory Cotter datums (11.5 km horizontal / 96 m vertical drift).** `[-35.29, 149.07, 541 m]` (Molonglo) vs `[-35.326, 148.95, 445 m]` vs `[-35.3247, 148.9445, 532 m]` vs `[-35.3250, 148.9516, 528 m]`. |
| `GI-03` | CRITICAL | `australia_map/inspector_dom.rs:144-169`; `play/world_events.rs:335-375` | **Fake multi-place navigation.** Clicking any of 150 Australia `PlenumZone` pins calls `navigate_world_zone("earth-solar-orbit", ...)`. Clicking Talbingo (65 km away) silently teleports to Cotter `(18.5, 22.0)` while printing `"Talbingo / Jounama Pondage — streaming coordinate bookmark"`. `HistoryAlps1834` performs a hard full-page reload. |
| `GI-04` | CRITICAL | `data/ewm/world-tiles.q42.yaml`; `eco-intent/cotter-bend-terrain/dist/world-tiles/`; `plenum_world/zones.rs`; `boot/mod.rs:51-57`; `world_grid/clipmap.rs`; `stream/catchment_catalog.rs:88-90,176-184`; `terrain_grid.rs` | **Six competing terrain systems; real multi-tile & clipmap pipelines dead.** 8 real `1 km × 1 km` `.f32` tiles on disk have zero production callers (`tile_region`, `TileRegionRegistry`, `stream/tiles/scheduler.rs`). `SpatialZoneRegistry` is never populated. `DriveRegion` is disabled when `ewm_streaming` is on. Clipmap Rings 1–4 have zero GPU draw calls; Ring 0 spawns neutral grey `[0.52,0.52,0.52]` blocks on a `4.8 m × 4.8 m` patch. `ACTIVE_TERRAIN` holds only one mesh at a time. All 1,483 placements ground on sine-wave `catchment_height_at` rather than rendered GIS DEM. |
| `GI-05` | CRITICAL | `runtime/gis_ingest.rs`; `data/ewm/gis/ingest/fixtures/river-osm-overpass.json`; `data/ewm/datasets/cotter-gis/actmapi_cotter_buildings.geojson`; `stream/species_lod.rs:25-30`; `data/ewm/geospatial-layers.json`; `native/data-pack-builder/main.rs:8-14,30-35` | **Stub/empty GIS layers & non-portable builder.** `gis_ingest.rs` returns `false`/deferred with zero parsers. `actmapi_cotter_buildings.geojson` is 98 B (`"features": []`). `river-osm-overpass.json` is a 3-node fake line. `cotter-bend-roads.10d` is `#[allow(dead_code)]`. `drape_3d_terrain: true` has zero 3D draping code. `data-pack-builder` hardcodes a Canberra z13 proof box and absolute `C:/github/...` paths. |
| `GI-06` | MAJOR | `eco-intent/cotter-bend-terrain` (`terrain-albedo.png` 1024²); `water_apply.rs:42-56`; `boot/portal_init.rs:277-285`; `celestial_sky/session.rs:235-256`; `play/world_events.rs:144-166`; `gis_join/corridor.rs`; `hmc_zone_loader/zone_streamer.rs:28-40` | **Environment & biome quality defects.** Single `1024×1024` PNG covers `600 m × 600 m` (**`0.59 m/texel`**), zero triplanar/splat detail. Water uses hardcoded `flow_angle_rad = 1.111` & flat RGBA `[0.11,0.16,0.09,0.66]`. `celestial_sky` only tints clear color/sun — zero clouds, precipitation, or astronomical ephemeris (`time-of-day.vibe` is never evaluated). `gis_join/corridor.rs` is dead code. |

### 1.5 Assets & Decentralized Federation

| ID | Severity | Verified Evidence | Defect |
|---|---|---|---|
| `AS-01` | CRITICAL | `data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml` vs `c:\github\eco-intent` | **Boot cartridge SHA-256 drift.** Both pinned species fail verification: `casuarina-cunninghamiana-pbr.10d` (`81b2d133e5f0` vs disk `fcc1e32e00b7`) and `anas-superciliosa-pbr.10d` (`4267123176d2` vs disk `e02c129815d4`). *(Positive: `species-catalog.ttl` matches `168/168` `.10d` SHA-256 digests.)* |
| `AS-02` | CRITICAL | `eco-intent/{canberra-basin,snowy-high-country,fnq-daintree-coral,northern-rivers-caldera,nullarbor-bunda-karri,sandstone-harbour-coast,seq-noosa-wallum}-terrain` | **All 7 regional biome terrains are 43.8–55.1 KB untextured stubs** (`22 KB` `QuantizedMesh`, zero PNG/KTX2, zero `.f32` tiles, never loaded by `webizen-website`). |
| `AS-03` | CRITICAL | Binary scan of `eco-intent` (220 `.hmc`) & `poiesis` (204 `.hmc`) + 15 sampled `.10d` files | **Zero standalone `.ktx2`, 70–83% wire bloat, missing `AREF`/`SKL2`/`UV01`.** `0` standalone `.ktx2` files exist (though 422/424 `.hmc` bundles already embed KTX2 internally; `cotter-bend-terrain` and `cotter-bend-river` are the 2 missing KTX2 and carry spurious `SKL2`). `cotter-bend-terrain` LOD0 spends **5.17 MB / 7.38 MB (70%)** on `SpatialIndex`; `macropus-giganteus` & `casuarina` spend **83%** on `Topology`+`SpatialIndex`. Zero sampled `.10d` contain `AREF`/`IOVR`/`INST`/`IMPO`. `homo-sapiens-lod0.10d`, `eucalyptus-blakelyi.10d`, and `jayco-vintage-windup-camper.10d` lack `SKL2` and `UV01`. Only `5/204` `poiesis` assets have `neural-10d-v2` (vs `143/220` `eco-intent`). All `429` `manifest.q42.yaml` files still use legacy `ecopunk.org` IRIs (`0` on `ns.civics.au`). |
| `DF-01` | CRITICAL | `runtime/admission/url.rs:10-24,96-170`; `boot/q42_admit.rs:48,129-151`; `play/local_asset_streams.rs:94-116,173-174,250-258`; `data/ewm/realms/*.n3` | **Hardcoded `qualia://` rewrites, `sha256: ""` backdoors & cloned realms.** `qualia://` only string-rewrites 5 prefixes to hardcoded GitHub orgs. Baked hash filenames and `sha256: String::new()` bypass digest pinning on river/Jayco/explorer streams. All 4 realms duplicate ~3.43 MB `.n3` (~1.20 MB `.q42`) Cotter clones (`<1 KB` apart). |
| `DF-02` | MAJOR | `tooling/build_pages.py:24,30-35,42-45,307-313`; `wrangler.jsonc:19`; `tooling/cloudflare-worker/tile_proxy.mjs:6-8`; `runtime/http_fetch.rs:119-125`; `tooling/ewm_pack.py` | **Broken edge federation & downgrading Python packagers.** Cloudflare Worker only proxies `/tiles/*` (no R2 binding, no Range proxy for `/intenteco/*`, `/poiesis/*`, or `assets.webizen.au/*` under `COEP: require-corp`). `build_pages.py` omits `/intenteco/`, `/poiesis/`, `/tiles/`, and **silently deletes any asset >25 MiB** without updating manifests. `http_fetch.rs` prefers `raw.githubusercontent.com` over same-origin on non-localhost hosts. Python `ewm_pack.py` emits downgraded 64 B-aligned QBDL (`flags=0`, `inner_ranges: false`) despite all 424 repo `.hmc` bundles already being 4 KiB-aligned `QBDL` v1. |
| `HY-01` | MEDIUM | `data/ewm/` (23 duplicate `catalog-*.q42`, 9 `camp-*.q42`, 1.31 MB JSON); `site/index.html:6,72,117` (`v0.0.3.4+r7`); 12 parallel HTML entrypoints; dead `site/world/spatial-audio-bridge.js`; `data/ewm/plenum-world-index.q42.yaml` (707 KB / 20k lines) | **Workspace clutter, version drift & dead entrypoints.** Stale JSON/catalog duplicates remain checked in alongside `.q42`. `site/index.html` advertises `v0.0.3.4+r7` on branch `0.0.41.7`. `spatial-audio-bridge.js` is stripped from production builds by `build_pages.py:131`. |

### 1.6 Reconciliation Against Prior Audit Docs

| Prior Flagged ID | Status on `0.0.41.7` | Evidence |
|---|---|---|
| `SPC-05` dark `species_tint` | **FIXED** | `stream/species_lod.rs:403` returns `[1.0, 1.0, 1.0, 1.0]` |
| `SPC-03` canopy priority | **PARTIAL** | `species_lod.rs:312` adds `26 m` rank bonus, still starved by `SPC-04` |
| `SPC-04` per-instance tri deduction | **OPEN** | `instances/portal_bind.rs:97-105` still deducts full `cost` per instance |
| `SPC-06` dead fauna/flora anim | **OPEN** | `macros/biosphere.rs` functions all `#[allow(dead_code)]` |
| `SPC-01` / `GAM-02` `build_pages.py` | **OPEN** | Omits `eco-intent`, `poiesis`, `/tiles/` |
| `DRV-04` / `ECO-01` roads missing | **OPEN** | `cotter-bend-roads.10d` is `#[allow(dead_code)]` |
| `NAV-02` `travel_with_place` | **OPEN** | `camera_ctrl.rs:297` → `macros/host_api.rs:29` moves camp overlay |
| `P0-11` / `B6-02` coordinate-first GIS | **OPEN** | Single 600 m Cotter box; Talbingo/pins teleport or dump to orbit |
| `P1-06` live clouds / sky | **OPEN** | `celestial_sky/session.rs` only tints clear color and sun vector |
| `MASTER-HMC` `[x]G [x]A [x]B [x]S [x]C [x]H` | **OVERCLAIMED** | Checked `[x]` despite missing `AREF`/`INST`/`IMPO`, missing `SKL2`/`UV01` on hero assets, 43 KB stub biome terrains, and 70–83% wire bloat |

---

## 2. Architectural Strategy: Why `0.0.41.7` Beats Monolithic Three.js

| Axis | Stock Three.js Open-World App | `webizen-website` on Wired `0.0.41.7` Stack |
|---|---|---|
| **Boot & Streaming** | ~400 KB JS + whole `.glb` downloads, `O(new mesh)` scene graph | Incremental per-asset GPU residency + `WorkerSteward` (`SharedArrayBuffer` / Transferable) + `hmc-kit` 4 KiB Merkle-verified HTTP Range streaming governed by `anvil-core::hmc_streaming` (`16 MiB` `H0` → `2 GiB` `H5`) and `T-2.5s` Matryoshka prefetch |
| **WebGPU & WebGL2 Parity** | Divergent GLSL/TSL materials; loses compute/storage parity on WebGL2 | Single canonical WGSL/WESL compiled via `prism_webgl2` to WebGPU **and** GLSL ES 300 (`mesh_webgl2_fast.wgsl`, 2-cascade CSM, IBL cubemap, 128-DQ skinning, `<= 14` TU UBO/RGBA32UI parity, `OUT-05` Harding `< 3 Hz` flash guard) |
| **Planetary Earth / GIS** | `f32` local coordinates (jitter >10 km); bolting on Cesium + MapLibre + Troika | Canonical `f64` WGS84/GDA2020/ECEF→ENU floating-origin (`qualia-core-db::domains::geospatial` + `geodesy-spatial-analysis` Karney), `webizen-render::geo_viewport` CDLOD skirts + curved PMTiles/MVT labels + Rayleigh/Mie spherical limb, `locus-geospatial-codecs` (PMTiles v3, MVT, LAS LiDAR, LandXML), SLGA 6-horizon subsurface cutaways |
| **Scene & Material Fidelity** | Flat triangle soups, generic `MeshPhysicalMaterial`, external JS Basis transcoder | Holographic 10D v2 (`HOLO` `0x0306`) + two-tier `AREF`/`IOVR`/`INST` (up to 262k instances × 64 B) + watertight `MSHL` v2 meshlets + pure-Rust KTX2/SVT feedback streaming + PROSPECT-D 4-band leaf transmission & SGGX microflake canopies + 32 calibrated `hero-materials` |
| **Rigging & Living Actors** | Matrix-blend `AnimationMixer` (candy-wrapper collapse); no built-in IK/blend-spaces | `etalon-render::skeletal` (`SKL2` 128-DQ PGA `f64` motors, 16 morphs, 2-bone/FABRIK motor IK, Bowyer-Watson 2D Delaunay blend spaces, ABSM, root motion, Cosserat rods, VBD soft tissue) + `qualia-p64-runtime` rational 60 Hz shared-weight ethology mobs (`InstanceState64`) |
| **Physics & Acoustics** | Disjoint JS-marshalled Rapier/Ammo/Recast + generic WebAudio `PannerNode` | Deterministic 64 Hz `etalon-sim` (XPBD, GJK/EPA, SDF/64-wide BVH, `CharacterController`, `LandVehicle6Dof`, `ZeroHeapNavMesh`, Rothermel fire, wind) + `qualia-audio` fed directly by GPU foliage flutter energy + PGA listener occlusion |
| **Semantic Truth & Security** | Unverified CDN blobs; no ontology, logic, or maturity gate | Per-chunk `ML-DSA-65` Merkle proofs (`hmc-kit`), `M0`–`M3` fail-closed maturity gate (`anvil-core`), GPU semantic RDF IRI picking, embedded `.q42` OPFS byte-range ontologies + VibeScript/N3 logic + Schema 134 epistemic standpoints |
| **Decentralized Production** | Centralized HTTPS/CDN monolithic repo | Multi-origin `qualia://` federation (`qualia-qdnf` DID/PQC mutual auth + signed `.q42` mirror directory), immutable 4 KiB-aligned `.hmc` Master repos (`eco-intent`, `poiesis`) cooked on demand to `H0..H6` via `synth cook-dag` with `QECP` (`Ed25519 + ML-DSA-87`) receipts |

---

## 3. `0.0.41.7` Capability Adoption Map (Verified Ready vs Minor Prep)

| Source Repo / Crate | Exact Verified Capability | Browser WASM Status | Prep Required |
|---|---|---|---|
| `etalon` / `etalon-render` | `mesh_webgl2_fast.wgsl`, `prism_webgl2`, `IblCubemapGenerator`, `ShadowAtlasAllocator<16>`, `SGGX_MICROFLAKE_WGSL` + PROSPECT-D `MAT5`, `HolographicPipelineGpu`, `skeletal/*`, `slab_cull_gpu`, `meshlet_dag`, `froxel_fog`, `texture_codec/{ktx2,svt_*}` | **WASM-ready & tested** | Wire through `PortalGpu` / `QualiaPortal` |
| `etalon` / `etalon-sim` | `physics3d/*` (XPBD, GJK/EPA, `quad_bvh64`), `CharacterController`, `LandVehicle6Dof`, `ZeroHeapNavMesh`, `environment/*` | **WASM-ready & tested** | Add dep to `world-host/Cargo.toml` |
| `etalon` / `etalon-wasm` | `SharedArrayBufferRing`, `TransferableMessageTransport`, `WorkerSteward` | **WASM-ready** (already transitive) | Replace main-thread `WorkerAssetPool` |
| `etalon` / `etalon-inference-kernel` | `p64_multi_host` (`InstanceState64`, `ActiveCue64`, Q16.16 O-LoRA, Matryoshka LoD) | **WASM-ready & tested** (zero deps) | Optional browser ethology kernel |
| `qualiaDB` / `qualia-core-db` (`portal`) | `PortalGpu` SOTA-16 passes (`apply_anvil_profile`, skinning, slab cull, biome grass, meshlet DAG, SVT, froxel fog, DDGI, cohort wind, picking, observer lenses), `domains::geospatial::geodetic`, `container_10d` (`AREF`/`IOVR`/`INST`/`HOLO`/`SKL2`/`MSHL` v2), `q42::yaml_ld_q42` v2.1, `OpfsSliceRangeSource` | **WASM-ready & tested** (already linked) | Add incremental asset residency API (`WWS-01`); fix WebGL2 texture/skinning paths (`WWS-02`, `WWS-08`) |
| `qualiaDB` / `webizen-render` | `geo_viewport/*` (CDLOD skirts, curved MVT/PMTiles labels, sky limb), `ui_layout`, `ui_msdf_text`, `volumetric_hmc` | **WASM-ready & tested** | Add dep to `world-host/Cargo.toml` |
| `qualiaDB` / `qualia-geospatial` | `GeodeticFrame`, `xy_to_hilbert`, `decode_terrain_rgb_mm`, `compile_raster_to_m64`, `WmsTileStreamer`, `HermiteCorridorSegment` | **Needs 1-line feature fix** | Set `default-features = false` on its `qualia-core-db` dep before adding to `wasm32` |
| `qualiaDB` / `qualia-p64-runtime`, `hmc-kit`, `qualia-qdnf` | 60 Hz rational `EthologyMobScheduler`, 4 KiB `ML-DSA-65` Merkle chunk proofs, sans-IO `qualia://` DID/PQC + `Radix256Tree` | **`#![no_std]` WASM-ready & tested** | Add deps to `world-host/Cargo.toml` |
| `qualiaDB` / `qualia-audio` | `SpatialListener::from_pga_motor_blades`, `SpatialOcclusionBridge`, `FlutterQacSynthesizer`, FDN reverb | **WASM-ready** (`cpu-reference` default) | Connect to WebAudio `AudioWorklet` |
| `anvil` / `anvil-core`, `anvil-gpu`, `anvil-wasm` | `AnvilHwProfile` (`H0`–`H6`), `WasmProbe`, `hmc_streaming` 5-tier budgets, `p64_residency` `T-2.5s` prefetch, `maturity_gate` `M0`–`M3` | **`#![no_std]` WASM-ready & tested** | Move `anvil-core`/`anvil-gpu` out of `cfg(not(wasm32))`; add `anvil-wasm`; delete duplicated `anvil_output_guard` |
| `hypermedia-production` / domain crates | `geodesy-spatial-analysis` (Karney WGS84, SLGA cutaways, cut/fill), `locus-geospatial-codecs` (PMTiles v3, MVT, LAS, LandXML), `terrain-erosion-solvers`, `biosphere-authoring-forge`, `kinetics_skeletal_skl2`, `native_skin_bind`, `asset_upgrader`, `svt_dag_cook` | **Native authoring/build tools** | Drive via `synth` CLI/MCP & `data-pack-builder` *(Note: `vol3_pillar13a` attaches only a synthetic `6×6` proxy mesh — use `geodesy-spatial-analysis` + `locus-geospatial-codecs` + `terrain-erosion-solvers` for real DEM geometry)* |
| `synth` CLI/MCP | `qprod`, `cook-dag`, `upgrade-assets`, `build-cotter-watercourse`, `auto-realism`, `hero-materials`, `convert-3d`, `burst-offload`/`colab`, `h6-master-export`, `verify-outputs` | **Runnable today** (`synth-p64-forge` requires `--features p64-forge`) | Replace legacy Python packagers & enforce `qprod` Stage 9 + 4-view parity CI gates |

---

## 4. Phased Implementation Plan & Work Packets (`WWS-01`–`WWS-12`)

### Phase 1 — Runtime Core, Incremental Residency & True WebGPU/WebGL2 Parity

#### `WWS-01` — Incremental GPU Residency, Real Web Worker & Progressive Boot
- **Closes:** `RT-01`, `RT-02`, `RT-03`, `RT-04`, `RT-08`
- **Owners:** `qualiaDB/crates/qualia-core-db/src/render/portal/`, `webizen-website/native/world-host/src/runtime/{boot,stream,dynamic_world,textures}/`
- **Design:**
  1. Replace monolithic `load_body_organs_colored` re-concatenation with incremental `add_asset(id, bytes)` / `remove_asset(id)` / `swap_asset_lod(id, lod, bytes)` GPU buffer slots in `QualiaPortal` so dynamic mounts and LOD transitions are **O(delta)** and preserve running skeletal players. On failure, roll back only the failed slot (zero double-world rebuild).
  2. Replace main-thread `WorkerAssetPool` with `etalon-wasm::WorkerSteward` + `SharedArrayBufferRing` (with automatic `TransferableMessageTransport` fallback when COOP/COEP is absent) for off-thread HTTP Range fetch, SHA-256/Merkle verification, KTX2 transcoding, and `.10d`/`.q42` parsing.
  3. Parallelize independent boot fetches; render the first grounded frame as soon as the core cartridge + terrain tile + sky/IBL arrive (stream non-critical catalogs/species/props asynchronously behind the interactive view). Fix `portal.tick(canvas, 0.016)` → `16.0` ms (`portal_init.rs`).
  4. Replace the sequential 14-URL 404 texture probing loop (`textures/fetch.rs`, `textures/probe.rs`) with declarative digest-to-range lookups in each `.hmc`'s `qhmc:OntologicalIndex`.
  5. Purge the 74 untracked `site/pkg/native-world/qualified/` directories (1.52 GiB) from the workspace, audit WASM size with `twiggy` (strip dead WGSL/JSON/debug strings, enable Brotli/wasm-opt), and move to a lean boot WASM target.
- **Exit Gate:** Adding/swapping 1 `.10d` asset touches only 1 GPU slot (no full-world re-decode/re-upload); boot waterfall uses parallel fetches + real Worker; zero 404 texture probes in Network log; `portal.tick` receives milliseconds; WASM Brotli transfer ≤4 MiB (raw target ≤10 MiB).

#### `WWS-02` — WebGL2/WebGPU Parity, Real `Anvil` Gating, GPU Culling & Honest Telemetry
- **Closes:** `RT-05`, `RT-06`, `RT-07`, `SPC-04`
- **Owners:** `qualiaDB/crates/qualia-core-db/src/render/{portal,anatomy}/`, `webizen-website/native/world-host/{Cargo.toml,src/runtime/{anvil_output_guard,instances,boot/portal_init.rs}}`
- **Design:**
  1. Route WebGL2 rendering through `etalon-render`'s `mesh_webgl2_fast.wgsl` + `prism_webgl2` (`<= 14` TU, UBO/RGBA32UI parity): lift `WEBGL2_MAX_TEXTURE_DIMENSION = 512` to hardware `MAX_TEXTURE_SIZE` (capped by `AnvilHwProfile`), bind real normal maps (`role == 1`), ORM maps (`role == 2`), pure-Rust KTX2 transcoded mipmaps, 2-cascade CSM shadows, procedural sky IBL cubemaps, and 128-DQ GPU skinning.
  2. Move `anvil-core` and `anvil-gpu` out of `cfg(not(wasm32))` and add `anvil-wasm` in `world-host/Cargo.toml`. Delete the duplicated hand-rolled `AnvilHostProfile` mirror in `anvil_output_guard/` and wire `PortalGpu::apply_anvil_profile` + `OUT-05` ITU-R BT.1702 Harding `< 3 Hz` flash guard.
  3. Wire already-compiled `PortalGpu` passes: `SlabIndirectCullGpu` (real camera frustum + HZB occlusion culling, fixing `SPC-04` by budgeting *unique* mesh geometry + visible indirect instance count rather than full `cost × instances`), `set_biome_grass_scatter`, `IblCubemapGenerator`, `ShadowAtlasAllocator<16>`, `FroxelFogUniform`, `HolographicPipelineGpu`, and `poll_semantic_pick_with_metadata` (RDF IRI picking). Remove subterranean `(0, -500, 0)` sentinel hacks by supporting zero-count indirect draw groups.
  4. **Anti-theater rule:** Delete dead uncompiled `etalon_tile_emf_v1_1.wgsl` and `plenum_holo_raymarch.wgsl` (use `etalon-render`'s real compiled `holographic_standalone.wgsl` and WESL modules), and derive all `ShaderBound` / diagnostic telemetry strictly from actual compiled pipeline handles (zero fabricated WGSL strings on WebGL2).
- **Exit Gate:** WebGL2 renders normal/ORM/KTX2/CSM shadows/IBL/GPU skinning verified in headless/live browser screenshot; telemetry exactly matches active backend; zero culled sentinel instances at `y = -500`; `SPC-04` budget admits full Cotter canopy density.

#### `WWS-03` — Live Aero-Acoustic & PGA Spatial Audio (`qualia-audio`)
- **Closes:** `HY-01` (dead `spatial-audio-bridge.js`)
- **Owners:** `webizen-website/native/world-host/` + `site/audio/` worklet shim
- **Design:** Add `qualia-audio` (`cpu-reference`, no `cpal`) to `world-host`, feed `PortalGpu::readback_flutter_energy()` into `FlutterQacSynthesizer`, drive `SpatialListener::from_pga_motor_blades` from the live camera motor, and stream `.qac` ambisonic/spatial cues generated via `synth h6-master-export` into a minimal WebAudio `AudioWorklet`.
- **Exit Gate:** Live wind-through-canopy flutter energy measurably modulates synthesized audio; moving past Cotter River shifts binaural/Doppler attenuation; no dead `spatial-audio-bridge.js` left behind.

---

### Phase 2 — Unified Earth Geodesy, Live Multi-Tile GIS & Environment

#### `WWS-04` — Single Canonical Earth Geodesy & True Floating-Origin Spine
- **Closes:** `GI-01`, `GI-02`, `MV-03`
- **Owners:** `webizen-website/native/world-host/src/runtime/{ocs_frames,plenum_world,locomotion,hmc_zone_loader}/`, `data/ewm/`
- **Design:**
  1. Adopt **one canonical WGS84/GDA2020/AHD anchor** for Cotter Bend (verified against ACTmapi/GA surveyed datum at Cotter Reserve, e.g., `-35.3247°, 148.9445°`, verified AHD height) across `cotter-field-study.cartridge.q42.yaml`, `world-tiles.q42.yaml`, `ocs_frames/tree.rs`, `australia_map/types.rs`, and `place_relocation.rs` — eliminating the 11.5 km / 96 m drift.
  2. Replace ad-hoc flat equirectangular math with `qualia-core-db::domains::geospatial::geodetic` (`lat_lon_alt_to_ecef`, `ecef_to_enu`) and (after flipping `default-features = false` in `qualia-geospatial/Cargo.toml`) `qualia-geospatial::{GeodeticFrame, xy_to_hilbert}`.
  3. Unify native and `wasm32` `ScaleRegime` enums in `plenum_world/floating_origin.rs`. Make `recenter_quantized_if_needed` **actually rebase** camera pose, active terrain tile transforms, vehicle poses, character pose, and instance group origins when horizontal offset exceeds e.g. `2,048 m`.
  4. Delete `REF_TERRAIN_MM`, `catchment_height_at` sine-wave clamps, camp rectangle `[-34..-8, 16..40]`, `CG_LEGACY_ORIGIN` hack shifts, and `CAR_BAKED_ORIGIN`/`CAMPER_BAKED_ORIGIN` from the generic WASM engine binary (move site-specific placements strictly into declarative `.q42.yaml` / `.q42` realm data).
- **Exit Gate:** Single authoritative datum across all manifests (0 m drift); unit test drives camera >50 km from origin with `< 1 mm` floating-origin precision error and actual scene rebase; zero Cotter constants in generic `world-host` Rust code.

#### `WWS-05` — Real Multi-Scale GIS, PMTiles v3/MVT & Live Multi-Region Terrain Streaming
- **Closes:** `GI-03`, `GI-04`, `GI-05`, `AS-02`, `DRV-04`
- **Owners:** `webizen-website/native/{world-host,data-pack-builder}/`, `eco-intent/*-terrain/`, `tooling/`
- **Design:**
  1. Consolidate the 6 competing terrain systems into **one** architecture powered by `webizen-render::geo_viewport` (`select_cdlod_quadtree_nodes`, `build_terrain_patch_with_skirts`, `layout_glyphs_along_centerline`, `solve_screen_space_label_collisions`, `sky_atmosphere_limb`) + `tile_region` + populated `SpatialZoneRegistry`. Delete dead `DriveRegion` legacy mode and non-functional Ring 1–4 CPU-only clipmap code (plus grey `0.52` Ring 0 cubes).
  2. Immediately activate the 8 real `1 km × 1 km` `.f32` Cotter tiles already on disk in `eco-intent/cotter-bend-terrain/dist/world-tiles/`, wire `cotter-bend-roads.10d` into `catchment_plan.rs`, and **ground all 1,483 placements and structures by sampling the actual rendered GIS DEM height** (never sine-wave `catchment_height_at`).
  3. Upgrade `native/data-pack-builder` to remove hardcoded Canberra z13 bbox and absolute `C:/github/...` paths; integrate `hypermedia-production/crates/{geodesy-spatial-analysis, locus-geospatial-codecs, terrain-erosion-solvers}` to ingest real DEM/Terrain-RGB, ACT LiDAR (`.las`), LandXML civil alignments, real Overpass OSM waterways/roads/buildings (replacing the 3-node fake fixture and empty 98 B `actmapi_cotter_buildings.geojson`), and compile HTTP-Range **PMTiles v3 + MVT** archives + `M64` SLGA 6-horizon subsurface soil cutaways.
  4. Replace the 7 untextured `43–55 KB` regional biome terrain stubs in `eco-intent/*-terrain` with real DEM-derived multi-resolution `.hmc`/`.m64` terrain tiles + KTX2 splat maps (at minimum: Cotter/Canberra Basin, Snowy/Talbingo/Omeo High Country, Sydney Sandstone Coast, Daintree/Coral, Northern Rivers, Noosa Wallum, Nullarbor/Karri).
  5. Fix multi-place navigation (`inspector_dom.rs`, `world_events.rs`): clicking Talbingo, Sydney, Omeo 1834, or any Australia map pin **must stream that place's real WGS84 `.q42` realm + PMTiles/DEM terrain** — never teleport to Cotter `(18.5, 22.0)` or dump to `earth-solar-orbit`. Retire `NAV-02` `travel_with_place` camp-overlay hijacking.
- **Exit Gate:** Clicking 4 distinct Australian regions streams 4 genuinely distinct WGS84-anchored DEM terrains, roads, and biomes with smooth floating-origin transition (zero Cotter fallback); buildings/trees rest flush on real DEM (≤2 cm root/foundation gap).

#### `WWS-06` — Environment, Hydrology, Sky/Ephemeris & Surface Detail
- **Closes:** `GI-06`, `P1-06`
- **Owners:** `synth`, `eco-intent/cotter-bend-river`, `webizen-website/native/world-host/`
- **Design:**
  1. Replace `cotter-bend-river` using `synth build-cotter-watercourse` (610 m channel-conforming spline ribbon, 0.8 m tucked bank skirts, per-vertex `flow_dir_xz`, `flow_speed_mps`, `shore_dist_m`, `depth_m`, `EmfField` `eps_r=78.4`, plus `mobile_lod1`), pre-conditioned with `terrain-erosion-solvers` priority-flood/D8 hydrology. Sample water occlusion against real rendered DEM.
  2. Replace the single `1024×1024` (`0.59 m/texel`) terrain PNG with multi-scale triplanar + slope/elevation/moisture splat blending backed by `synth hero-materials` (32 calibrated materials) and `synth cook-dag` `H0..H6` KTX2 SVT pyramids.
  3. Enable `etalon-render`'s PROSPECT-D 4-band chlorophyll translucency + SGGX microflake velvet canopy LODs across Australian sclerophyll woodland flora, and couple foliage scatter to real moisture/canopy/slope rasters via `native_biome_scatter::scatter_biome_instances`.
  4. Upgrade `celestial_sky` with `biosphere-authoring-forge`'s 6-band Rayleigh/Mie/Ozone polarized sky (`Q42EMF64`), real astronomical solar/lunar ephemeris for `(lat, lon, utc_timestamp)`, volumetric/layered clouds, precipitation particles, and live evaluation of `site/world/time-of-day.vibe` (eliminating the 4-preset enum collapse).
- **Exit Gate:** Sub-decimeter close-up terrain detail with rock-slope cliffs and riparian banks; flowing river with shore depth absorption and bank contact; accurate sun/moon position & dynamic clouds for arbitrary date/location.

---

### Phase 3 — Physics, Movement, Camera & True `SKL2` Rigging / Ethology

#### `WWS-07` — `etalon-sim` Physics, True Collide-and-Slide, Articulated Vehicles & Fixed Camera
- **Closes:** `MV-01`, `MV-02`, `MV-04`, `RG-04`
- **Owners:** `webizen-website/native/world-host/` (retiring ad-hoc `webizen-kinematics` collision)
- **Design:**
  1. Integrate `etalon-sim` (`default-features = false`, WASM-ready) at a deterministic 64 Hz fixed step:
     - `CharacterController` (`step_character_3d`) with real tangential velocity collide-and-slide, slope walkability limit (block cliffs >42°), multi-layer `quad_bvh64`/SDF underpass & bridge clearance (replacing single highest-`best_y`), step-up persistence (zero 60 Hz bounce), and water swimming/buoyancy.
     - `physics3d` (`xpbd_solver`, `gjk_epa`, `sdf_collider`) generating real colliders from `.10d` `HOLO`/geometry bounds instead of 12 English substring cylinders.
     - `LandVehicle6Dof` driving **hierarchical child transforms** for Passat B7, era vehicles, and Jayco camper wheels (`spin_rad`, `steer_rad`, suspension compression per wheel).
     - `ZeroHeapNavMesh` with funnel string-pulling + ORCA avoidance for autonomous actors/vehicles.
  2. Fix `CameraDirector` (`camera_sync.rs`, `camera_ctrl.rs`): evaluate once per frame with real `dt_s` and actual requested `fov_deg`, add critically-damped spring smoothing on terrain-occlusion pull-in/recovery, and enable canvas click-to-lock pointer in 1st-person mode (plus touch joysticks for mobile).
- **Exit Gate:** Walk smoothly along walls (tangential slide), under a bridge without teleporting up, blocked by steep cliffs, zero vertical step-up bounce; vehicle wheels visibly spin, steer, and compress over terrain; camera transitions have zero double-eval or snap pop.

#### `WWS-08` — True `SKL2` Multi-Actor GPU Skinning, IK & 60 Hz Ethology
- **Closes:** `RG-01`, `RG-02`, `RG-03`, `RG-05`, `SPC-06`
- **Owners:** `qualiaDB/crates/qualia-core-db/src/render/`, `webizen-website/native/world-host/`, `eco-intent/` & `poiesis/` hero rigs
- **Design:**
  1. Implement live `SKL2` evaluation in `scene_mesh.rs`/`scene_animation.rs` backed by `etalon-render::skeletal` (`pga_f64` dual-quat motors, `gpu_morph`, `ik_motor`, `blend_space_2d` Bowyer-Watson Delaunay, `absm_machine`, `root_motion`, `cosserat_rod` for tails/stems, `vbd_soft_tissue`).
  2. Break the **128-joint global scene UBO cap** by using a per-actor / storage-buffer (WebGPU) or `RGBA32F` / `usampler2D` bone-matrix texture palette (WebGL2) supporting ≥2,048 active joints at 60 FPS — eliminating the 11.8 FPS CPU skinning fallback.
  3. Bind Explorer IK directly to canonical `SKL2` joint names (13/13 joint match including `pelvis_root` hip drop on slopes, foot grounding, toe roll); reset *all* overridden joints (including `head`) on vehicle exit.
  4. Replace `wildlife_placements.rs` frozen 28 s parametric ellipses and dead `macros/biosphere.rs` loops with `qualia-p64-runtime::EthologyMobScheduler` (rational 60 Hz clock, `InstanceState64`, biomechanical limits, `ActiveCue64`) driven by the `macropus_ethology` and `monaro_flora` `.n3`/`.p64` cartridges and `etalon-inference-kernel` (`p64_multi_host`), plus GPU structural cohort wind sway.
  5. Re-rig missing `SKL2`/`UV01` hero assets (`homo-sapiens-lod0`, `eucalyptus-blakelyi`, `jayco-vintage-windup-camper`) using `hypermedia-production` (`kinetics_skeletal_skl2` + `native_skin_bind` heat diffusion) and `synth colab` (`partcrafter_decompose_3d` + `unirig_auto_skeleton`) where needed. Retire `tooling/ewm_operator_skl1.py`.
- **Exit Gate:** ≥50 rigged `SKL2` actors skin on GPU at 60 FPS on both WebGPU and WebGL2 (zero 11.8 FPS fallback); Explorer IK matches 100% of rig joints with visible foot/pelvis grounding on slopes; wildlife moves continuously via `EthologyMobScheduler` & navmesh (zero frozen 72% ellipses).

---

### Phase 4 — Asset Corpus Hygiene & True Decentralized Federation

#### `WWS-09` — Slim Runtime `.10d` Wire Format & Two-Tier `AREF`/`IOVR`/`INST`
- **Closes:** `AS-03` (wire bloat, missing `AREF`/`INST`/`MSHL` v2)
- **Owners:** `hypermedia-production/crates/asset-production-vibe/`, `synth`, `qualiaDB`
- **Design:**
  1. Split offline authoring/audit sections (`SpatialIndex`, full `Topology`) out of runtime streaming `.10d` payloads (or place them in separately addressable optional `.hmc` range streams), cutting `cotter-bend-terrain`, `macropus-giganteus`, and `casuarina-cunninghamiana` download sizes by **70–83%**.
  2. Emit genuine two-tier constituency scenes (`AREF` Mode-A archetypes + compact `INST` 64 B transform batches + `IOVR` ontogenetic/physiological overrides), watertight `MSHL` v2 meshlet DAGs, `ImpostorAtlas` far LODs, and `TXVR 0x0412` hints.
  3. Cook device-tiered smallest-mip-first KTX2 v2.0 pyramids (`H0..H6`) via `synth cook-dag` without mutating immutable Master `.hmc` bundles.
- **Exit Gate:** Non-render metadata overhead inside runtime `.10d` streams ≤15%; Cotter woodland scene streams Mode-A archetypes once + `INST` batches rather than duplicated geometry.

#### `WWS-10` — Batch Corpus Migration (`eco-intent` + `poiesis`) & `qprod` CI Gates
- **Closes:** `AS-01`, `AS-03` (`ecopunk.org` IRIs, missing KTX2/neural PBR, spurious terrain `SKL2`)
- **Owners:** `synth`, `eco-intent` (220 `.hmc`), `poiesis` (204 `.hmc`), `webizen-website/data/ewm/`
- **Design:**
  1. Run `synth upgrade-assets` (with `.qar` cold backups) across all 220 `eco-intent` and 204 `poiesis` repos to migrate all `429` `manifest.q42.yaml` files from `ecopunk.org` to `https://ns.civics.au/`, strip spurious `SKL2` from `cotter-bend-terrain` and `cotter-bend-river`, cook missing KTX2 pyramids onto terrain/river, and seal `TXVR 0x0412` hints.
  2. Run `synth auto-realism` on priority `poiesis` vehicles/landmarks (closing the `5/204` vs `143/220` `neural-10d-v2` gap) and validate hero assets with `synth-p64-forge` (`--features p64-forge`) 4-view parity + N3 biological rules (rejecting conifer/humanoid substitutions).
  3. Regenerate `cotter-field-study.cartridge.q42.yaml` digests (fixing `casuarina` & `anas-superciliosa` SHA-256 failures) and populate `hmc_bundles` declaratively instead of hardcoding paths in Rust.
  4. Gate `publication/publish.py` on `synth qprod` Stage 9 acceptance + `synth verify-outputs` + `synth h6-master-export` Harding `< 3 Hz` check. Retire Python `ewm_pack.py`, `pack_civics_hmc.py`, and `apply_cotter_synth_v2_assets.py`.
- **Exit Gate:** `429/429` manifests on `ns.civics.au`; `424/424` `.hmc` bundles have embedded KTX2 + clean `OntologicalIndex`; `100%` boot cartridge SHA-256 pass; zero Python QBDL packagers left in production path.

#### `WWS-11` — True Decentralized `qualia://` Content-Addressed Streaming
- **Closes:** `DF-01`
- **Owners:** `webizen-website/native/world-host/src/runtime/admission/`, `qualiaDB` (`hmc-kit`, `qualia-qdnf`), `anvil` (`anvil-core`)
- **Design:**
  1. **Ban `sha256: ""` bypasses globally** — fail closed in `admission` whenever any `.10d`, `.hmc`, `.m64`, `.p64`, or `.q42` fetch lacks a verified 64-hex digest or Merkle root.
  2. Replace whole-file `.10d` fetches with `hmc-kit` **4 KiB-aligned Merkle-verified HTTP Range streaming** (`inner_ranges: true`) verified against each bundle's `ML-DSA-65` footer root *before* GPU upload.
  3. Drive byte-range residency with `anvil-core::hmc_streaming` (5-tier RAM budgets, `MeronymyScaleBand` micro-lens admission), `anvil-core::p64_residency` (`T-2.5s` Matryoshka prefetch), and `anvil-core::maturity_gate` (`M0`–`M3` fail-closed admission rejecting unattested sketches for scientific/commons slots).
  4. Replace the 5 hardcoded GitHub org string rewrites in `admission/url.rs` and Python-built `origins-allowlist.json` with a **signed `.q42` mirror directory** (with `QECP` `Ed25519 + ML-DSA-87` receipts) and `qualia-qdnf` `qualia://` URI/DID resolution (`Radix256Tree` diffing + PQC mutual-auth sessions over WebTransport/WebSocket, upgrading seamlessly to local port-4242 `qualia-peer` / `qualia-solid-bridge` when present).
- **Exit Gate:** Zero `sha256: ""` anywhere in `world-host`; Range request pulls `<15%` of a large `.hmc` on initial view with passing Merkle proof; disabling primary mirror cleanly fails over to secondary mirror using the signed `.q42` directory.

#### `WWS-12` — Edge Range Federation, Realm Unbundling & Workspace Hygiene
- **Closes:** `DF-02`, `HY-01`
- **Owners:** `webizen-website/{wrangler.jsonc, tooling/, data/ewm/, site/}`
- **Design:**
  1. Expand Cloudflare Worker (`tooling/cloudflare-worker/`) + bind an **R2 bucket** (or Range-caching proxy) serving `/intenteco/*`, `/poiesis/*`, `assets.webizen.au/*`, and `.pmtiles` archives with full `Accept-Ranges: bytes`, `206 Partial Content`, `ETag`, and `Cross-Origin-Resource-Policy: cross-origin` under `COEP: require-corp` — removing the hard browser dependency on `raw.githubusercontent.com` rate limits and external raster slippy PNG tiles.
  2. Fix `tooling/build_pages.py`: remove the silent `>25 MiB` asset deletion (route large `.hmc`/`.pmtiles` to R2/multi-mirror Range storage instead) and stop preferring `raw.githubusercontent.com` over same-origin edge caches.
  3. Unbundle the 4 byte-near-identical Cotter `.q42`/`.n3` realm clones into genuinely distinct, small, Earth-anchored realms referencing shared decentralized ontologies and remote `.hmc` bundles.
  4. Clean up `data/ewm/` (delete 23 stale `catalog-*.q42`, 9 `camp-*.q42`, and duplicate `se-australia-catchment.json`), consolidate the 12 parallel HTML entrypoints to a clean production set, delete unused `site/vendor/THREE-LICENSE.txt`, and update `site/index.html` version/identity metadata to `0.0.41.7`.
- **Exit Gate:** `wrangler` serves `.hmc`/`.pmtiles` with `206` + `CORP: cross-origin` under `COEP: require-corp`; zero silent build deletions; 4 distinct realm `.q42` graphs (<250 KB base each); clean `site/index.html` version stamp (`0.0.41.7`).

---

## 5. Non-Negotiable Anti-Theater & Quantitative Acceptance Gates

No work packet or release may be declared complete unless **every** applicable gate passes with real executed evidence (screenshots, network HAR, Cargo test output, or binary inspection — never self-reported JSON flags or mocked telemetry):

1. **Incremental Residency Gate (`WWS-01`):** Streaming a new prop or swapping a tree LOD executes in O(delta) CPU/GPU work without calling `load_body_organs_colored` over the whole world or resetting unrelated `SKL2` players.
2. **Boot & Delivery Gate (`WWS-01`, `WWS-12`):** Interactive grounded frame 1 renders without waiting on non-critical catalogs or full texture hydration; zero sequential 404 probes; Brotli WASM ≤4 MiB; zero silent `>25 MiB` asset drops.
3. **WebGL2/WebGPU Parity & Telemetry Honesty Gate (`WWS-02`):** Live WebGL2 and WebGPU screenshots both show normal-mapped/ORM PBR, KTX2 textures, shadows, sky IBL, and GPU skinning. Telemetry strings match the actual compiled shader backend (zero fabricated WGSL labels on WebGL2; zero uncompiled WGSL files in WASM).
4. **Planetary Earth & Multi-Place GIS Gate (`WWS-04`, `WWS-05`, `WWS-06`):** Single Cotter datum across all manifests (0 m drift). Floating-origin rebases actual scene/camera transforms (`< 1 mm` error at 50 km offset). Clicking Talbingo, Omeo 1834, Sydney Coast, and Nullarbor streams **distinct real WGS84 DEM terrains + PMTiles/MVT roads + region biomes** with zero Cotter teleport or orbit-dump. All placements sit flush on rendered DEM (`<= 2 cm` gap).
5. **Physics, Movement & Camera Gate (`WWS-07`):** Smooth tangential collide-and-slide along walls, cliff blocking (>42°), walking under a bridge without teleporting up, zero 60 Hz step-up bounce, single-pass `CameraDirector` with damped occlusion, and visible wheel spin/steer/suspension articulation on vehicles.
6. **Rigging & Living World Gate (`WWS-08`):** ≥50 `SKL2` actors skin on GPU at 60 FPS (zero 11.8 FPS CPU fallback), Explorer IK hits 100% of rig joints with hip drop on slopes, and wildlife runs continuous 60 Hz `EthologyMobScheduler` cues (zero frozen 72% ellipses).
7. **Wire Efficiency & Decentralized Provenance Gate (`WWS-09`, `WWS-10`, `WWS-11`):** Runtime `.10d` overhead ≤15%; `429/429` manifests on `ns.civics.au`; `424/424` `.hmc` bundles KTX2-ready; 100% boot cartridge SHA-256 pass; zero `sha256: ""` bypasses; verified 4 KiB Merkle Range proofs and automatic mirror failover from a signed `.q42` directory.
