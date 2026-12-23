# 05 — Unwired Shaders, WebGL2 Fatal Boot Crash, Receipt Facades & Dead Subsystems Audit & Plan

**Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0**  
**Work Packets:** `WP-17`, `WP-18`, `WP-19`, `WP-20`

---

## 1. P0 Fatal Cold-Boot Crash on All WebGL2 Devices & `4 MiB` Texture Ceiling Trap (`WP-17`)

### 1.1 Bug `WEBGL-01` — 100% Cold-Boot Crash on Non-WebGPU / WebGL2 Devices
Tracing `boot.rs` → `textures.rs` → `QualiaPortal::load_texture_encoded` exposed a **hard cold-boot crash** affecting every browser/device without WebGPU (iOS < 18, older Android phones, Firefox without WebGPU flags, and fallback laptops):
1. When WebGPU is unavailable, `graphics::initialize_portal_graphics` binds `AnatomyWebGl2` (`self.anatomy_webgl2 = Some(...)`) while `self.gpu` (`Option<PortalGpu>`) remains `None`.
2. At **`boot.rs:498`**, the runtime unconditionally executes:
   ```rust
   let texture_receipts = super::textures::hydrate(&mut portal, &scene.textures).await?;
   ```
3. Inside `QualiaPortal::load_texture_encoded` (`qualiaDB` `0.0.41.6` `portal/texture_upload.rs:15-52`), the docstring explicitly states *"Returns false for an unavailable GPU backend ... (mesh still draws)"*, and line 44 returns:
   ```rust
   let Some(gpu) = self.gpu.as_mut() else {
       return Ok(false);
   };
   ```
4. However, **`textures::hydrate` (`textures.rs:54-65`) treats `Ok(false)` as a fatal boot failure**:
   ```rust
   if !uploaded {
       return Err(err(format!("Native material texture could not be admitted: {}", texture.url)));
   }
   ```
   **Result:** Every WebGL2 or CPU-fallback device downloads the first texture and immediately aborts boot before Frame 1 can render!

### 1.2 Bug `WEBGL-02` — `AnatomyWebGl2` Has Zero PBR `sampler2D` Texture Sampling, Water, Shadows, or Skinning
Even once `boot.rs:498` is unblocked, `qualia-core-db/src/render/anatomy/webgl2.rs` (`#version 300 es` `FRAGMENT_SHADER`) has:
- **Zero `in vec2 v_uv;` vertex attributes and zero `uniform sampler2D` material textures!** Instead, it guesses whether a triangle is water, rock, foliage, or timber from vertex RGB thresholds (`bool is_foliage = v_color.g > 0.25 && ...`) and perturbs normals with procedural `sin(v_world.x * 12.0)` / Voronoi math.
- **Zero `WaterGpu` surface rendering, zero directional shadow map, and zero `SKL2` skeletal skinning** (while `boot.rs` and `stream/mod.rs` still waste cellular bandwidth downloading megabytes of PNG textures that `AnatomyWebGl2` completely ignores!).

### 1.3 Bug `TEX-04` — `PORTAL_TEXTURE_DECODE_LIMITS` `4 MiB` Trap Blocks All `2048px+` Textures
In `qualiaDB` (`0.0.41.6` `portal_load_textures.rs:18-23`):
```rust
pub const PORTAL_TEXTURE_DECODE_LIMITS: TextureDecodeLimits = TextureDecodeLimits {
    max_encoded_bytes: 4 * 1024 * 1024,
    max_width: 4096,
    max_height: 4096,
    max_decoded_bytes: 4 * 1024 * 1024, // <-- 1024 x 1024 x 4 = 4,194,304 bytes!
};
```
Although `max_width` and `max_height` claim `4096` (and `TierA` claims `max_texture_dim: 2048`), `max_decoded_bytes` is capped at **`4 MiB` (`1024 × 1024 × 4` bytes)**! Any `2048 × 2048` (`16 MiB` RGBA8) or `4096 × 4096` (`64 MiB` RGBA8) texture immediately fails closed with `TextureDecodeError::DecodedBytesExceeded` (and `textures.rs:45` fetches up to `16 MiB` encoded PNGs only for `portal/texture_upload.rs:25` to reject any encoded file `> 4 MiB`!).

---

## 2. Complete Inventory of Unwired WGSL Shaders Across `etalon-render` & `qualia-core-db` (`WP-18`)

Cross-referencing all **33 WGSL shaders** in `etalon/crates/etalon-render/src/shaders/` (`7559e32`) and **40 WGSL shaders** in `qualiaDB/crates/` (`d0527ed`) against `PortalGpu::render_internal` (`portal_gpu/render_frame.rs`) proved that **18 of 33 `etalon-render` shaders (`54.5%`) have ZERO references in `qualia-core-db/src/render/`**:

| Unwired WGSL Shader (`etalon-render`) | Status in `etalon` / `QualiaPortal` | Real Runtime Impact of Being Unwired |
| :--- | :--- | :--- |
| **`foliage_lod.wgsl`** | In `lighting/foliage.rs`; **`0` refs in `QualiaPortal`** | All trees/plants fall back to rigid `mesh.wgsl` (`FoliageShaderFallback` violation); no leaf subsurface transmittance, modal wind flutter, or octahedral impostor cross-fade. |
| **`sggx_microflake.wgsl`** | Dead `include_str!` (`shaders/mod.rs` only) | Distant/grazing tree crowns and rough foliage lose anisotropic SGGX microflake reflectance. |
| **`instance_cull_indirect.wgsl`** & **`tile_compaction.wgsl`** | In `etalon` `indirect_cull/`; **`0` refs in `QualiaPortal`** | `PortalGpu::render_internal` loops over every draw range on the **Rust CPU** (`pass.draw_indexed(...)`) instead of GPU frustum + Hi-Z occlusion culling + `draw_indexed_indirect`. |
| **`cluster_light.wgsl`** | In `etalon` `lighting/cluster.rs`; **`0` refs in `QualiaPortal`** | **Zero dynamic point or spot lights work in the world!** Car headlights, camper interior lights, camp lanterns, Community Grounds light poles, and campfires emit **no light** (only 1 directional sun light exists). |
| **`mip_generate.wgsl`** | In `etalon` `texture_mips.rs`; **`0` refs in `QualiaPortal`** | Every PNG texture generates its full mip chain **synchronously on the WASM CPU** during upload instead of `< 0.1 ms` on the GPU. |
| **`swe_solver.wgsl`** | Dead `include_str!` (`shaders/mod.rs` only) | 2D Shallow-Water Equations solver is never dispatched; river flow/depth is static geometry + constant global flow angle. |
| **`hydrologic_optics.wgsl`** | Dead `include_str!` (`shaders/mod.rs` only) | Physical water column suspended-sediment (`fluid_sediment_load_ppm`) & CDOM spectral scattering is unused. |
| **`precipitation.wgsl`** | Dead `include_str!` (`shaders/mod.rs` only) | Rain, mist, and alpine snow weather systems cannot render on GPU. |
| **`surfel_instanced.wgsl`** | Dead `include_str!` (`shaders/mod.rs` only) | `.10d` `surfel_section` and `.m64` `Mode 0x00` LiDAR/planetary `M64PointRecord` clouds cannot render as splatted surfels. |
| **`acoustic_voxel_cone.wgsl`** | Dead `include_str!` (`shaders/mod.rs` only) | `.qac` bird calls, creek rapids, and vehicle audio have zero 3D terrain/building occlusion or reverb cone tracing. |
| **`shadow_receiver.wgsl`**, **`ao_generate.wgsl`**, **`temporal_depth.wgsl`**, **`temporal_warp.wgsl`**, **`output_composite.wgsl`**, **`holographic_standalone.wgsl`**, **`emf_opponent_decode.wgsl`** | **`0` refs in `QualiaPortal`** | Half of Etalon's modular frame-graph passes are bypassed by older monolithic `PortalGpu` pipelines (`ao_prepass`, `temporal_resolve`, `projector`). |

*(In addition, `qualia-core-db/src/shaders/` contains `fluid_dynamics.wgsl`, `spring_damper_grid.wgsl`, `pga_sclerp_eval.wgsl`, `hud_glass_blur.wgsl`, `wave_interference.wgsl`, and `diffusion.wgsl`, none of which are wired into `PortalGpu`.)*

---

## 3. Three "Receipt-Only" Facade Subsystems & `~7,100` Lines of Uncalled Runtime Code (`WP-19`, `WP-20`)

Auditing all **86 Rust modules** in `webizen-website/native/world-host/src/` uncovered a critical anti-pattern: **subsystems written to pass automated JSON receipt / string-assertion gates without being wired to the GPU or live simulation loop**.

### 3.1 Three "Paper-Only" Receipt Facades
1. **`anvil_output_guard.rs` (`2,341` lines) + `wesl_forge_hud.rs` (`~500` lines) — Unwired `H0–H5` Hardware Specialization:**
   - Defines a rich 6-tier hardware profile model (`H0WebGl2Safe`, `H1WebGpuCompat`, `H2MobileTile`, `H3DesktopIntegrated`, `H4DesktopDiscrete`, `H5WorkstationUltra`), 18 `ETALON_ANVIL_OVERRIDE_NAMES` WESL specialization constants, and an interactive HUD selector (`"Run Anvil Specialization & Publish Receipt"`).
   - **Verified `0` calls to `w.portal.*`!** Selecting `"H3 Desktop Integrated"` or `"H2 Mobile Tile"` only sets `<canvas data-anvil-profile="...">` (`runtime.rs:1445`) and writes `w.receipt["anvil_output_guard"]` (`runtime.rs:1447`). Not a single GPU shader constant, render pass, DPR cap, texture unit limit, or triangle budget changes—while `graphics.rs` runs a completely separate, broken 3-tier `DeviceTier` classifier!
2. **`world_grid.rs` (`472` lines) + `etalon_tile_emf_v1_1.wgsl` (`WORLD_GRID_WGSL_SOURCE`):**
   - `boot_world_grid_runtime` (`world_grid.rs:260-420`, called at `play.rs:3917`) fetches `world-grid-suite.q42` and `environment-resolver.vibe`, runs **10 hardcoded dummy `.vibe` unit-test probes**, downloads 8 neutral `.10d` base tiles (`flat-level.10d`, `coastal-sea-cliff.10d`, etc.) **and drops their bytes without uploading to `QualiaPortal`**, records `wgsl_bytes: WORLD_GRID_WGSL_SOURCE.len()` **without ever compiling `etalon_tile_emf_v1_1.wgsl` onto the GPU**, and publishes `window.__webizenWorldGrid`!
3. **`PLENUM_HOLO_RAYMARCH_WGSL` (`plenum_render_governor.rs:25`, `play.rs:294`):**
   - Embeds `plenum_holo_raymarch.wgsl` into the WASM binary solely so `play.rs:294` can evaluate `PLENUM_HOLO_RAYMARCH_WGSL.contains("@builtin(frag_depth)")` for a JSON receipt—never compiled or dispatched on WebGPU!

### 3.2 `~7,100` Lines of Uncalled Production Modules in `world-host` (`0` Live Callers)
1. **`hmc_physics.rs` (`2,877` lines — `0` production callers!):** Implements full `ZoneWaterField` (`Afloat` river-pontoon buoyancy + wave heave + player load sink + walkable pontoon deck + `Dry`/`Wading`/`Swimming` transitions), rotated OBB `StaticStop` building collisions with wall sliding, damped `RootedSway` tree trunk collisions (`ω = 3.4 rad/s`), `Breakable` props, ISO-Skid 6-bay (`0.90 m` pitch) rack seating & `BayBus` net `thermal_export_kw` solver, and `zone.vibe` / `actuation.vibe` evaluation. Because it is never called from `play.rs` or `runtime.rs`, **players walk/drive straight through Community Grounds buildings, the river pontoon does not float physically, trees do not sway on contact, and ISO skids do not solve `BayBus` power/heat!**
2. **`tile_region.rs` (`1,768` lines) + `stream/tiles.rs` (`745` lines) (`0` production callers, yet `pub mod tile_region;` in `runtime.rs:49` keeps code exported in WASM!):** Implements multi-tile terrain ring streaming (`WorldTileIndex`, `TileRegionRegistry`), completely disconnected from `boot.rs` and `stream/mod.rs`.
3. **`plenum_world_expansion.rs` (`939` lines — `0` production callers, force-exported via `pub mod` in `lib.rs:49`!):** Implements loaders for the 150-zone `UnifiedWorldIndex`, `HistoricalEpochClock`, `EraFleetRegistry`, `BuddyCompanionProfile`, and `AudioCueRegistry` (still pointing to legacy `.json` paths).
4. **`epistemic_grid.rs` (`774` lines) & `gis_ingest.rs` (`236` lines) (`0` production callers):** Dead modules compiled into `world-host`.

---

## 4. Remediation Plan (`WP-17` → `WP-20`)

1. **`WP-17` — Fix WebGL2 Cold-Boot Crash, Add `H0` WebGL2 Texture Atlas Sampling & Fix `PORTAL_TEXTURE_DECODE_LIMITS`:**
   - Immediately change `textures::hydrate` (`textures.rs:54-66`) and `boot.rs:498` to skip WebGPU-only `load_texture_encoded` (or route to WebGL2 texture upload) when `portal.graphics_backend() != "webgpu"`, eliminating the 100% WebGL2 boot crash on Day 1.
   - Upgrade `AnatomyWebGl2` (`anatomy/webgl2.rs`) to bind `v_uv` + `OUT-06` `H0WebGl2Safe` `ETC2`/`RGBA8` `sampler2D` albedo/alpha-mask textures (`<= 14` texture units) and planar/flow-mapped water so WebGL2 mobile/Firefox browsers render textured leaves, bark, vehicles, buildings, and river water instead of untextured vertex colours.
   - Raise `PORTAL_TEXTURE_DECODE_LIMITS.max_decoded_bytes` (`portal_load_textures.rs:22`) from `4 MiB` (`1024px` cap) to `16 MiB` (`2048px` RGBA8 fallback) on `TierA` and bypass RGBA8 decode ceiling completely for `PassthroughCompressed` `BC7`/`BC5`/`ETC2`/`ASTC` KTX2 mip slices (`<= 5.6 MiB` for full `2048px` + mips!).
2. **`WP-18` — Wire High-Value `etalon-render` Shaders Into `PortalGpu` & Retire Dead Duplicate WGSL Files:**
   - Wire **`foliage_lod.wgsl` + `sggx_microflake.wgsl`** (textured alpha-cutout leaves, subsurface chlorophyll glow, modal wind, octahedral impostors — see Plan 03);
   - Wire **`instance_cull_indirect.wgsl`** (`indirect_cull/pipeline.rs` + `mesh_slab/`) on `Tier0`/`TierA`/`TierB` WebGPU so frustum + distance + Hi-Z culling runs on the GPU via `draw_indexed_indirect` instead of CPU draw loops;
   - Wire **`cluster_light.wgsl`** (`lighting/cluster.rs`, capped at `32` lights on `TierB`, `128` on `TierA`, `0` or `4` analytic lights on `TierC`/`TierD`) so vehicle headlights, camper lights, camp lanterns, and Community Grounds poles actually illuminate the night/dusk world;
   - Wire **`mip_generate.wgsl`** for any fallback PNG/JPEG texture lacking pre-baked KTX2 mips, removing synchronous CPU mip generation;
   - Explicitly archive or gate experimental non-render compute shaders (`fourier_mellin_sync`, `huber_scratch_erasure`, `sauvola_retinex`, `tps_dewarp_d4`, `acoustic_voxel_cone`) behind non-default Cargo features so they do not bloat `webizen_world_bg.wasm`.
3. **`WP-19` — Unify `AnvilHostProfile` (`H0–H5`) With `DeviceTier` & Actually Specialize `QualiaPortal`:**
   - Merge `AnvilHostProfile` (`H0`..`H5` in `anvil_output_guard.rs`) and `DeviceTier` (`graphics.rs`) into **one single hardware capability authority** (`H0 = WebGL2`, `H1 = WebGPU Compat`, `H2 = Mobile WebGPU`, `H3 = Laptop Integrated WebGPU`, `H4 = Desktop Discrete WebGPU`, `H5 = Native Etalon Ultra`).
   - Make `AnvilOutputRuntime` and `wesl_forge_hud` actually apply WGSL pipeline `override` constants (`FIDELITY_TIER`, `MAX_VOLUMETRIC_STEPS`, `COLOR_OUTPUT_ENCODING`) and `PortalGpu` pass/DPR/VRAM settings rather than writing cosmetic JSON receipts!
4. **`WP-20` — Wire `hmc_physics.rs` Into Live Gameplay & Remove Fake Receipt Boot Probes:**
   - Integrate `hmc_physics.rs` into `play.rs` / `runtime.rs` so Community Grounds OBB building collisions, `river-pontoon` `Afloat` buoyancy, `Dry`/`Wading`/`Swimming` river states, damped tree sway, and ISO-Skid `BayBus` actuation actually run in the live world!
   - Remove `pub mod` WASM root exports on unused internal modules (`lib.rs:49`, `runtime.rs:36,49,54`) and delete the dummy boot-time `.vibe`/`.10d` throwaway downloads in `boot_world_grid_runtime` (`world_grid.rs:281-380`), replacing them with genuine GPU terrain rendering in Plan 06.


---

## Wave-1 Execution Status (`2026-12-23`)

- **Delivered & Pushed in Wave 1:** Fixed the P0 WebGL2 cold-boot crash (`boot.rs`, `textures.rs`), added `AnatomyWebGl2` `#version 300 es` `a_uv` + `sampler2D u_base_tex` + alpha-cutout `discard` + `drawElementsInstanced` (`qualiaDB` `0e6d75ca`), raised `PORTAL_TEXTURE_DECODE_LIMITS` to `64 MiB`, confirmed `mip_generate.wgsl` active, unified `AnvilHostProfile` (`H0–H5`) with live `QualiaPortal` policies (`anvil_output_guard.rs` + `runtime.rs`), stopped `world_grid.rs`'s 10 cold-boot `.vibe` unit tests & 8 discarded `.10d` HTTP fetches, and wired `hmc_physics` walker/camera OBB collision hooks.
- **Remaining Track-A Polish -> [Plan 11](11-WAVE2-SEAM-COMPLETION-POLISH-AND-CLI-READINESS.md) (`WP-38`, `WP-44`, `WP-46`):** Apply `hmc_physics::step_pontoon_and_sway`'s `updated_placements` and `supported_deck_y` (preventing floating-pontoon riverbed sink) + `register_live_hmc_collider`, populate `PortalGpu.scene_lights` (`cluster_light.wgsl`) via `QualiaPortal::set_scene_lights`, and populate `PortalGpu.indirect_slab` (`instance_cull_indirect.wgsl`).
