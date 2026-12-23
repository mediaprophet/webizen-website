# Plan 07 — GPU Skeletal Animation (`SKL1`/`SKL2`), Fauna Habitat Continuity, `.qac` Spatial Audio & Unified `60 Hz` Frame Loop

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`)

---

## 1. Executive Summary & Newly Verified Root Causes

Auditing the skeletal animation pipeline (`qualiaDB` + `etalon-render`), wildlife & human avatar runtime (`play.rs`, `character.rs`, `wildlife_yield.rs`, `proximity_scheduler.rs`, `locomotion.rs`), and `.qac` spatial audio bridge (`instruments/species.rs`, `spatial-audio-bridge.js`, `audio-cues.json`) uncovered **16 severe performance and correctness bugs** that compound Dell laptop browser hangs, drain mobile battery, break mouse/tap picking, turn fauna into water-walking statues, and stall the main thread whenever an animal vocalizes.

### 1.1 Skeletal Animation & Per-Frame CPU Stall Defects (`ANIM-01` → `ANIM-07`)

| ID | Location | Verified Defect | Runtime Impact |
| :--- | :--- | :--- | :--- |
| **`ANIM-01`** | `qualiaDB` `render/portal/scene_mesh.rs:152-158, 317-348` & `skeletal_container.rs:72-75` | **`QualiaPortal` refuses every `.10d` asset containing an `SKL2` section (`SectionType::SkeletalAnimation = 16`, magic `b"SKL2"`).** `SceneMeshAccum::append_asset_10d` calls `read_skeletal_section` (`SKL1`-only parser), returning `Err(SkeletalSectionError::Header)`, incrementing `assets_refused`, and dropping the entire mesh (confirmed on `cotter-bend-river-pbr.10d`, which carries a `288 B` `SKL2` v2 section!). Meanwhile `SKL2` (`skeletal_section/skl2.rs`) holds biomechanical joint/landmark metadata with **zero skin weights and zero keyframe tracks**. | Any asset upgraded to `SKL2` disappears completely at admission instead of rendering! |
| **`ANIM-02`** | `qualiaDB` `render/gpu/animated_upload.rs:15-137`, `portal_gpu/render_frame.rs:281-286`, `etalon-render` `skeletal/player.rs:713-761` | **Zero GPU vertex skinning runs in `QualiaPortal` (`PortalGpu::upload_rig_motor_palette` has `0` callers).** Every `60 Hz` frame — **even when the `SKL1` explorer avatar is hidden underground at `scale = 0.001` in 1st-person or driving mode!** — `QualiaPortal::tick` skins all vertices on the CPU, recomputes MikkTSpace/UV tangents across every triangle on the CPU, executes 3 `queue.write_buffer` uploads, **scans every vertex of the entire merged world (`Aabb::from_points(&mesh.cpu_positions)` — hundreds of thousands of terrain/tree/building vertices!) on the CPU once per actor per frame**, and forces `self.last_visibility_key = None; self.shadow_map_dirty = true;`! (`plenum_render_governor.rs:223` `gpu_skinned: true` and `play.rs:293` `supports_gpu_dq_skinning: true` are pure telemetry facades.) | Massive `60 Hz` CPU main-thread burn + forced directional shadow-map re-render and full frustum re-cull every single frame on Dell iGPU laptops and mobile phones! |
| **`ANIM-03`** | `qualiaDB` `render/gpu/animated_upload.rs:133-134` & `portal/mod.rs:506, 2870-2879` | **`SKL1` animation breaks async GPU object picking every frame.** `QualiaPortal::tick` (`mod.rs:506`) calls `write_mesh_animated_frames`, which runs `self.pick_readback.invalidate(true); self.pick_semantic_result = None;` **before** `paint_frame` (`mod.rs:2870`) polls the previous frame's async GPU pick readback! | Async GPU picking times out after 12 frames (`runtime.rs:1364-1368`), falling back to inaccurate 2D point-projection slop (`nearest_asset`). |
| **`ANIM-04`** | `qualiaDB` `render/anatomy/webgl2.rs:25-37, 586-592` & `portal/mod.rs:1770-1810` | **WebGL2 lacks hardware mesh instancing (`gl.drawElementsInstanced`).** `QualiaPortal::set_mesh_instance_groups` errors with `"webgpu_mesh_instance_stream_unavailable"` when `self.gpu.is_none()`, so all instanced scene placements are ignored and each prototype draws once at `[0, 0, 0]`. | WebGL2 fallback collapses multi-tree/building placements to `[0, 0, 0]`. |
| **`ANIM-05`** | `tooling/build_construct_graph.py:228-254`, `install_neural_skl1_camp_heroes.py:76-93`, `play.rs:2511-2515`, `character.rs:1-1458` | **Pipeline stripped `SKL1` rigs from fauna & `character.rs` (`1,458` lines) is 100% dead code.** `cotter-scene.json` (`49` `*-pbr.10d`), `world-tiles.json` (`85` `*-pbr.10d`), and `ambient-encounters.vibe` point fauna to unrigged `-pbr.10d` files; `install_neural_skl1_camp_heroes.py` renames unrigged `output-archetype.10d` to `*-neural-skl1-*.10d` without running `fauna_skl1_rigger`; `play.rs:2511` hashes `asset.id` (`"vombatus-ursinus"`) instead of actual `fauna_skl1_rigger` root joints (`"wombat_root"`, `"pelvis_root"`, `"magpie_root"`); and `character.rs` (`homo-sapiens` 28-joint rig + 2-bone leg/steering IK) has `0` callers. | Kangaroos, wombats, platypuses, and birds slide/hop as **frozen rigid statues** without bone articulation; drivers disappear underground (`let hide = true;` at `play.rs:2720`) instead of sitting at the wheel. |
| **`ANIM-06`** | `play.rs:1268-1284, 2395-2397, 2555-2585, 4960`, `proximity_scheduler.rs:607-650` | **Fauna habitat & elevation collapse bugs:** (1) `sample_ground` ignores `home[1]`, **snapping flying cockatoos/eagles and tree-perched koalas/kookaburras flat onto the ground**. (2) Blind `3.2..5.4 m` ellipse wander has zero water/bank boundary check, walking platypuses onto dry banks and terrestrial animals into the creek. (3) `live_ground_at` clamps terrain height to `h.max(0.94)`, defeating `dry_ground_spot`'s `gy < 0.80` creek check so emergent kangaroos and magpies **spawn and walk across the river water surface (`y = 0.94 m`)**! (4) Both `WildlifeFleet::step` (`play.rs:4960`) and `VBC1` `tick_vbc1_actor_pooled` (`play.rs:2530`) discard their computed actor positions! | Birds crawl on dirt, platypuses walk on dry grass, and kangaroos walk across the Cotter River surface! |
| **`ANIM-07`** | `locomotion.rs:217-320, 1457-1537`, `play.rs:4773-4780, 4916-4917`, `instances.rs:755-758` | **Walker, vehicle, culling & Star Taxi bugs:** (1) `safe_walk_ground_height` never calls `reference_terrain_surface_y` (`0` live callers), sinking the player `0.78 m` underground behind the camper at `(-18, 8)` (and failing `locomotion.rs:2236`'s own test!). (2) `tap_terrain_at` ray-marches only inside `[-298..298]`, breaking tap-to-walk on GIS `DriveRegion` places. (3) `DriveRegion` driving passes `&[]` obstacles (`play.rs:4916`), letting cars drive straight through campers/tents/trees. (4) `instances.rs:756` culls strictly `< 0.01`, so every mesh stowed by `play.rs` at `[0.01, 0.01, 0.01]` (`y = -500 m`) is packed, uploaded, and drawn every frame! (5) `webizen:star-taxi-camera` snaps `w.camera.target` to `[0, 0.45, 0]` (`36 m` away from parked taxi at `(-18, y, 31)` in `LocalEnu`). | Sinking player feet, broken tap-to-walk, ghosting cars, wasted GPU draw calls on stowed props, and broken Star Taxi camera presets. |

### 1.2 Triple Concurrent `60 Hz` `requestAnimationFrame` Storm (`LOOP-01` → `LOOP-03`)

- **`LOOP-01` — Three Independent `60 Hz` RAF Loops (`180` Callbacks/Sec on Main Thread):**
  1. [`runtime::start_frames`](file:///home/antigravity/mediaprophet/webizen-website/native/world-host/src/runtime.rs#L1468) (primary render loop);
  2. [`play::start_ewm_state_loop`](file:///home/antigravity/mediaprophet/webizen-website/native/world-host/src/runtime/play.rs#L4878) (vehicle, wildlife, avatar, and EWM telemetry loop);
  3. [`ui::start_hud_sync_loop`](file:///home/antigravity/mediaprophet/webizen-website/native/world-host/src/runtime/ui.rs#L5363) (HUD global-polling loop — which never even stops after `runtime::fail`!).
- **`LOOP-02` — Per-Frame Heap Allocations & Full-Scene Instance Re-Packing (`60 Hz`):**
  - `play::tick_space_camp` (`play.rs:7052`) executes `let tree = br.ocs_tree.clone();` **cloning the entire `BTreeMap<String, OcsNode>` planetary frame tree every `16.6 ms`**, plus 10–12 `serde_json::Value` allocations into `w.receipt`.
  - Driving (`vehicle_active`) stringifies and `js_sys::JSON::parse`s a 28-field `window.__webizenVehicleState` object at **`60 Hz`** (`play.rs:5159`) and triggers `flush_resident_instances` -> `bind_resident_culled_fast` (`instances.rs:688-914`), which allocates fresh `Vec`s, `BTreeSet<u64>`, and `format!("urn:webizen:placement:{}")` `String`s for **every single tree/rock/building instance in the world** at `60 Hz`! (Animated thruster plumes also trigger `local_dirty = true` every frame via `(space_clock_s * 18.0).sin()`.)
- **`LOOP-03` — `HygStarDome` Per-Frame JS FFI & SVG Rebuild (`hyg_star_dome.rs:365-396`):**
  - Queries `window.innerWidth`/`innerHeight` via JS FFI every `60 Hz` frame in `LocalEnu` and recreates all 79 SVG DOM nodes whenever camera yaw/pitch shifts by `> 0.002 rad` (`~0.11°`) at dusk/night.

### 1.3 `.qac` Spatial Audio & Bioacoustic Defects (`AUD-01` → `AUD-05`)

| ID | Location | Verified Defect | Runtime Impact |
| :--- | :--- | :--- | :--- |
| **`AUD-01`** | `site/world/spatial-audio-bridge.js`, `tooling/build_pages.py:103-105`, `site/index.html`, `data/ewm/plenum/audio-cues.json` | **`spatial-audio-bridge.js` is deleted from `_site` by `build_pages.py:103` (`ignore_filter` strips all `.js` except `webizen_world.js`), never `<script>`-imported in `site/index.html`, listens for mismatched event names (`webizen:ambient-audio-toggle` vs `ui.rs:3970` `webizen:audio-toggle`), never updates `AudioListener` camera pose, and `audio-cues.json` points to 8 `dist/audio/*.wav` URLs that 100% return HTTP 404 on GitHub!** | Complete dead/broken JS audio bridge + 100% 404 `.wav` manifest. |
| **`AUD-02`** | `instruments/species.rs:1041-1118` (`play_qac_spatial_wasm`) | **Main-thread JSON-stringify PCM bomb + uncached HTTP re-downloads + mono 2D output:** Every fauna call re-fetches `~0.87–1.04 MB` `.qac` over HTTP (zero cache), then **serializes up to `576,000` PCM floats via `js_sys::JSON::stringify(&win_js)` (`~8 MB` UTF-16 string) and re-parses via `serde_json::from_str` (`~18 MB` `Vec<Value>` heap spike) on the main thread**, playing through a mono 2D gain node with **zero 3D HRTF `PannerNode` azimuth**! | `80–250 ms` frame freeze every time a bird/platypus vocalizes; no directional 3D audio! |
| **`AUD-03`** | `instruments/species.rs:2240-2365` (`start_procedural_bush_soundscape`) | **Static 2D filtered brown-noise loop (`420 Hz` "creek" + `260 Hz` "wind") ignores world position, river distance, interior occlusion, weather, and `ScaleRegime`.** | Visitors still hear Cotter creek babbling and eucalypt wind while `35,786 km` up in outer space (`earth-solar-orbit`)! |
| **`AUD-04`** | `etalon-render/src/shaders/acoustic_voxel_cone.wgsl`, `plenum_choreography.rs:301` | **`acoustic_voxel_cone.wgsl` (3D occlusion/RT60 reverb) and `clamp_qac_spl_db` (`-6 dBFS` SPL cap + `-12 dB` narrator ducking) have `0` runtime callers.** | No canyon/interior acoustic occlusion or enforced SPL limiter/ducking on `SHARED_AUDIO`. |
| **`AUD-05`** | `intenteco/*`, `qualia-poiesis/*`, `species-catalog.ttl` | **Only 6 of 25+ fauna species have `.qac` sidecars.** Canberra birds (`gymnorhina-tibicen`, `malurus-cyaneus`, `strepera-graculina`, `cacatua-galerita`, `corvus-coronoides`), `Buddy` (`canis-lupus-familiaris-border-collie`), Murray Cod, river riffles, `.m64` surface footsteps, and era vehicles lack `.qac` containers. | Silent birds, footsteps, river rapids, and vehicles. |

---

## 2. Target Architecture & Engineering Fixes

### 2.1 GPU Dual-Quaternion / PGA Motor Skinning & Zero-Stall `QualiaPortal` Animation (`WP-25`)
1. **Wire `PortalGpu::upload_rig_motor_palette` (`qualiaDB` + `etalon-render`):**
   - Extend `PortalGpu`'s skinned vertex pipeline with vertex buffer slots `5` (`JOINTS_0: vec4<u16>`) and `6` (`WEIGHTS_0: vec4<f32>`) plus a storage buffer `@binding(N) var<storage, read> rig_motors: array<GpuJointMotorPair>;` indexed by `instance.palette_base_joint + joint_idx`.
   - Each instance of a kangaroo, magpie, or human explorer evaluates its **own independent clip phase** on CPU (`11–28` joint motors = `< 1 KB` per actor!) and uploads **only joint motor palettes** (`upload_rig_motor_palette`)—**zero CPU vertex skinning, zero CPU MikkTSpace tangent rebuilds, and lockstep-free per-instance animation**!
   - **Device-Tier & Distance Scaling (`Plan 01` integration):**
     - `d < R_lod0`: Full `28`-joint (`SKL2`/`SKL1`) GPU motor skinning at `60 Hz`;
     - `R_lod0 <= d < R_lod1`: Simplified `11`-joint LOD1 skeleton evaluated at `30 Hz` (interpolated on GPU);
     - `R_lod1 <= d < R_lod2`: Rigid/shader-sway or baked vertex-animation texture (VAT) at `15 Hz`;
     - **Culled / Hidden (`scale <= 0.01` or off-frustum):** **Skip `SkeletalPlayer::advance` completely!**
2. **Eliminate the Full-World `Aabb::from_points` Scan, Shadow Thrash & Pick Invalidation:**
   - Precompute each `SKL1`/`SKL2` clip's conservative local-space bounding box (`clip_max_aabb` inflated by `1.15×` max bone reach) at container build/load time. Never call `Aabb::from_points(&mesh.cpu_positions)` (`animated_upload.rs:128`) during `tick_scene_animation`!
   - Only mark directional `shadow_map_dirty = true` for cascade `0` when an *in-frustum, visible* animated actor moves by `> 2 cm`, leaving distant cascades cached.
   - **Never call `self.pick_readback.invalidate(true)` (`animated_upload.rs:133`) during bone updates!** Semantic object IDs (`organ_id` / `instance_id`) are invariant under bone deformation; only topology slab add/remove (`append_organ_slot` / `free_organ_slot`) may invalidate pending pick IDs after draining the completed `map_async` result.
3. **Add `ANGLE_instanced_arrays` / WebGL2 `gl.drawElementsInstanced` Support (`AnatomyWebGl2`):**
   - Implement an instance transform VBO (`divisor = 1`, `mat4` columns in locations `3..6`) in [`webgl2.rs`](file:///home/antigravity/mediaprophet/qualiaDB/crates/qualia-core-db/src/render/anatomy/webgl2.rs) so `set_mesh_instance_groups` works identically on WebGL2 (`Tier0_WebGL2Compat`).

### 2.2 Reconciling `SKL1` & `SKL2` (`SectionType::SkeletalAnimation = 16`) + Wiring `character.rs` (`WP-26`)
1. **Dual-Magic Dispatch in `SceneMeshAccum::append_asset_10d` (`scene_mesh.rs:152-158`):**
   - Replace `read_skeletal_section` with `read_skeletal_section_payload(&bytes)`:
     - `SkeletalPayload::Skl1(skl1)` → register playable `SceneActor` + GPU joint weights & bind motors;
     - `SkeletalPayload::Skl2(skl2)` → admit mesh geometry normally (`0` refusals!) and attach `Skl2BiomechRig` metadata (`landmarks`, `actuation_pathways`, `dof_limits`).
   - Define **`SKL2` v2.1 Unified Extension** (optional trailing `SkinWeights` + `MotorClips` sub-tables when `flags & SKL2_HAS_SKIN_AND_CLIPS != 0`) so a single `.10d` section 16 carries **both** biomechanical joint/tendon descriptors and GPU skinning weights/clips.
2. **Restore Rigged Fauna `.10d` / `.hmc` Outputs & Canonical Root-Joint Resolution:**
   - Fix `build_construct_graph.py`, `install_neural_skl1_camp_heroes.py`, and `Synth` species packaging so every fauna LOD0/LOD1 `.10d` runs through `fauna_skl1_rigger` (embedding real `SKL1` weights + `"rest"`, `"walk"`, `"active"`, `"swim"`/`"flight"` clips).
   - Resolve actor IDs in `QualiaPortal` by `organ_id` / `asset_slot_id` (rather than guessing `q_hash(asset.id)` vs `"wombat_root"` / `"pelvis_root"`).
3. **Wire `character.rs` (`1,458` Lines) Into Live Gameplay:**
   - Connect `ExplorerCharacter` + `evaluate_character_pose_with_phases` (`character.rs:830`) to the GPU motor palette upload so foot placement uses 2-bone terrain IK on uneven Cotter banks, seated camp postures align to chairs, and driving (`VehicleCameraMode::DriverCabin` / `OrbitInspect`) seats the articulated driver in the cabin with 2-bone steering-wheel hand IK (`solve_arm_ik_to_wheel`) instead of hiding the human underground (`let hide = true`).

### 2.3 Unified Single `60 Hz` Frame Scheduler & Zero-Heap Dirty-Instance Delta Updates (`WP-27`)
1. **Collapse All 3 `requestAnimationFrame` Loops Into One (`runtime::frame`):**
   - Remove the standalone RAF registrations in `play::start_ewm_state_loop` (`play.rs:4878`) and `ui::start_hud_sync_loop` (`ui.rs:5363`).
   - Drive physics/locomotion, vehicle/space-camp simulation, dirty instance flushes, `QualiaPortal::paint_frame`, and throttled (`4–10 Hz`) HUD/telemetry sync sequentially inside **one** `runtime::frame` tick—eliminating `RefCell` borrow contention and cutting browser RAF overhead by `3×`.
2. **Eliminate Per-Frame Clones, String Formatting & Full-Scene Instance Rebuilds:**
   - Store `OcsFrameTree` inside `Arc<OcsFrameTree>` (eliminating `br.ocs_tree.clone()` at `play.rs:7052`).
   - Pre-intern `placement_id -> u64` hashes at scene load (eliminating per-frame `format!("urn:webizen:placement:{}")` allocations in `instances.rs:911`).
   - Add **`PortalGpu::update_instance_slice(slot_idx, &[GpuInstanceTransform])`** so moving 1 car + 4 wheels + 1 avatar + 12 fauna writes **only `18 × 64 B = 1,152 B`** via `queue.write_buffer` instead of repacking all `500+` static trees/rocks/buildings!
   - Move thruster plume oscillation `(time * 18.0).sin()` into the plume WGSL vertex shader uniform (`time_s`), preventing `60 Hz` instance dirtying.
   - Change `instances.rs:756` cull predicate from `< 0.01` to `<= 0.0101` (and standardize stowed scale to `[0.0, 0.0, 0.0]`) so `100%` of stowed props are skipped on CPU and GPU.
   - Gate `window.__webizenVehicleState`, `window.__webizenEwmState`, and `publish_dom_n3` behind explicit listener subscription or `?diag=1` (`<= 4 Hz` when HUD is open, `0 Hz` otherwise), and migrate `HygStarDome` from `79` SVG DOM nodes to a lightweight GPU point/billboard pass.

### 2.4 Ecologically Truthful Fauna Habitat, Walker Ground & Vehicle Obstacle Continuity (`WP-28`)
1. **`.m64`-Coupled Habitat Constraints & AGL Preservation (`play.rs` + `proximity_scheduler.rs`):**
   - Query the unified `Mode 0x02` `.m64` sampler (`Plan 04`: `(ground_y_m, water_depth_m, soil_class, canopy_height_m)`) for every wildlife actor:
     - **Obligate/Riparian Aquatic (`ornithorhynchus-anatinus`, `maccullochella-peelii`, `anas-superciliosa`):** Constrain trajectories to cells with `water_depth_m >= min_swim_depth_m` (`0.25 m` platypus/duck, `0.45 m` Murray Cod) at `y = water_surface_y - submergence_offset_m`, driving live `set_water_wakes_packed` directly from actual swimming fauna world coordinates (deleting the phantom hardcoded sine-wave wakes in `locomotion.rs:1816-1838`!).
     - **Terrestrial Macropods/Fossorial (`macropus-giganteus`, `wallabia-bicolor`, `vombatus-ursinus`, `Buddy`):** Constrain `dry_ground_spot` and wander splines strictly to `water_depth_m == 0.0` (never testing raw `gy < 0.80` against `h.max(0.94)`!).
     - **Avian & Arboreal (`cacatua-galerita`, `gymnorhina-tibicen`, `dacelo-novaeguineae`, `phascolarctos-cinereus`):** Preserve authored `agl_offset_m = home[1] - ground_y(home.xz)` for perched/soaring states, transitioning smoothly along 3D perch-to-perch / soar trajectories.
   - Unify `WildlifeFleet` (`wildlife_yield.rs`) and `VBC1` (`actor_bank`) into **one** authoritative fauna state table that directly drives 3D instance transforms and `SKL1` gait-phase speed matching.
2. **Walker, Tap-to-Walk, Vehicle & Star Taxi Fixes:**
   - Wire `reference_terrain_surface_y` (and then the unified `.m64` height sampler) into `safe_walk_ground_height` (`locomotion.rs:284`) so `locomotion.rs:2236`'s camper-clearing unit test passes and feet never sink.
   - Remove the `[-298..298]` clamp in `tap_terrain_at` / `set_walk_goal_world` so tap-to-walk ray-casts against the active `.m64` / `DriveRegion` heightfield anywhere on Earth.
   - Populate `DriveRegion` spatial-hash obstacles from placed `.hmc` / `.q42` OBB footprints (`hmc_physics.rs`) so cars collide properly with campers, tents, buildings, and trees in all regions.
   - Fix `webizen:star-taxi-camera` (`play.rs:4773`) to target the actual Star Taxi world translation (`(-18.0, taxi_y + 1.4, 31.0)` in `LocalEnu`).

### 2.5 Zero-Copy 3D HRTF `.qac` Spatial Audio & Regime-Aware Soundscape (`WP-29`)
1. **Zero-Copy `.qac` WASM-to-WebAudio Decode + LRU `AudioBuffer` Cache (`qualiaDB` + `species.rs`):**
   - Add `QacReader::decode_pcm_f32_slice(&raw) -> Result<(u32 /* sample_rate_hz */, &[f32]), QacError>` returning a direct WASM linear-memory `js_sys::Float32Array::view`—**completely deleting the `js_sys::JSON::stringify` -> `serde_json::from_str` 18 MB main-thread allocation spike** (`< 0.3 ms` decode vs `80–250 ms` stall!).
   - Cache decoded `web_sys::AudioBuffer` handles in a bounded (`<= 16 MiB`) LRU map keyed by `qac_url` so repeated bird/platypus/vehicle cues trigger zero network or decode work.
2. **True 3D HRTF Spatialization, `AudioListener` Sync & SPL/Ducking Supervisor:**
   - Delete the orphaned `site/world/spatial-audio-bridge.js` and broken `.wav` `audio-cues.json` manifest; run **one** unified Rust/WASM WebAudio graph (`runtime/audio.rs`) enforcing `plenum_choreography::clamp_qac_spl_db` (`<= -6.0 dBFS` dynamics limiter + `-12 dB` narrator ducking).
   - Route every spatial `.qac` cue through a `PannerNode` (`panningModel = "HRTF"`, `distanceModel = "inverse"`) + distance-driven air-absorption `BiquadFilterNode` (`lowpass`), and update `AudioContext.listener` (`positionX/Y/Z`, `forwardX/Y/Z`, `upX/Y/Z`) from `w.camera` at `20 Hz`.
3. **Position-, Interior-, Weather- & Orbit-Aware Environmental Soundscape + Complete `.qac` Corpus:**
   - Attenuate river riffle/babble audio by true `.m64` nearest-water-cell distance + discharge $Q(t)$; scale canopy wind by `celestial_sky` barometric wind speed + local tree-canopy density; apply low-pass interior muffling inside buildings/campers/cabins (and optional `acoustic_voxel_cone.wgsl` RT60 convolution on `Tier3`/`Tier4`); and **cross-fade atmospheric creek/wind audio smoothly to `0.0` above `2,000 m` altitude (`PlanetaryWgs84` / `HeliocentricIcrf` outer space = vacuum silence outside cabin!)**.
   - Mint and seal canonical `.qac` (`qac\0`) sidecars in `Synth` for all Canberra birds, `Buddy`, Murray Cod, `.m64` material footsteps (gravel, dry grass, timber deck, shallow water wade), and vehicle idle/tire-roll loops.

---

## 3. Verification & Acceptance Gates

1. **Frame-Loop & GPU Skinning Gate:** `window.requestAnimationFrame` count drops from `3` concurrent loops (`180/s`) to `1` (`60/s`); `Aabb::from_points` and CPU `skin_vertices_into` consume `0.00 ms/frame` in Chrome DevTools Performance trace on Dell Intel Iris Xe laptop; hidden avatar (`1st-person` / driving) advances `0` bones; async GPU object picking succeeds in `1–2` frames while animated actors move nearby.
2. **`SKL1`/`SKL2` & Fauna Habitat Gate:** `0` `.10d` assets refused for `SKL2` magic; `cotter-bend-river-pbr.10d` and all 25+ fauna admit cleanly; kangaroos, wombats, birds, platypuses, and human explorers animate via independent per-instance GPU joint palettes; `0` terrestrial placements enter cells with `water_depth_m > 0.05 m`; `0` aquatic placements leave water; perched/flying birds retain `agl_offset_m > 0`.
3. **`.qac` Audio Gate:** Triggering any fauna `.qac` call takes `< 0.5 ms` main-thread time (`0` JSON PCM stringifications), pans accurately left/right in 3D HRTF headphones as the camera rotates, respects `-6.0 dBFS` ceiling, and fades creek/wind completely to silence when ascending to orbit.


---

## Wave-1 Execution Status (`2026-12-23`)

- **Delivered & Pushed in Wave 1:** Precomputed bind tangents + single-pass PGA `Motor` tangent rotation + conservative local bounds in `SkeletalPlayer` (`etalon` `b147359`), eliminated `60 Hz` full-world `Aabb::from_points` CPU vertex scans and stopped invalidating async GPU pick readbacks during animation (`qualiaDB` `0e6d75ca`), skipped hidden `scale <= 0.0101` actors, admitted `SKL2` with `0` refusals, retired standalone `start_ewm_state_loop` into `runtime::frame`, culled `<= 0.0105` stowed placements with interned hashes, fixed walker terrain sinking (`reference_terrain_surface_y`) & fauna wet/dry/AGL habitat bounds, and replaced `JSON.stringify` `.qac` decoding with zero-copy `Float32Array` + 24-clip LRU `AudioBuffer` cache + 3D HRTF `PannerNode` + orbit soundscape silence (`webizen-website` `75e462f`).
- **Remaining Track-A Polish -> [Plan 11](11-WAVE2-SEAM-COMPLETION-POLISH-AND-CLI-READINESS.md) (`WP-43`, `WP-44`, `WP-47`):** Extract `GpuSkinMorphVertex` in `SceneMeshAccum` & bind multi-actor `upload_rig_motor_palette` SSBO so all visible `SKL1`/`SKL2` actors skin on GPU (not just single-actor UBO), pass `character.rs` 28-joint foot/steering-wheel IK deltas into `set_scene_joint_delta`, cache static `index_count` in Rust + `update_instance_slice`, sync 6-DOF `AudioListener` `(eye, forward, up)` continuously at `20 Hz` with `-12 dB` narrator ducking, and migrate `audio-cues.json`'s 8 `.wav` references.
