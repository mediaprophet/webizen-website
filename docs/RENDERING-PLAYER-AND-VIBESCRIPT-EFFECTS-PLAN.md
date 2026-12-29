# Standardized 3D/4D Rendering Player & VibeScript Effects Architecture Plan — Revision 6 (Architecture Locked — All 10 Decisions Resolved)

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
Preserving the moral and material interests of the author (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)), human dignity, human agency, natural persons, sanctuary/selfhood, and Permissive Commons interoperability.

> **Scope Notice:** **DOCUMENTATION ONLY.** No files inside any local ecosystem repository were edited, built, pulled, or committed. All remote observations were collected via read-only `git fetch origin` and `git show`/`git ls-tree`/`git grep` against `origin/0.0.41.7` so the concurrent cloud agent is completely undisturbed.
>
> **Revision 6 Changelog (Architecture Locked — 10/10 Decisions Resolved):** Locks all remaining architectural decisions (#1–#9 alongside #10 `QMSH v2`): strictly trust-free visitor player; binary `MAT6` `64 B` slabs (`<= 4`/material) + cold `CBLD` sidecar; **`Phase R3` split into `R3a` (Surface/Instancing/Emissive v1/NPR) → `R3b` (3D/4D Volumetric Clouds/Planar Reflections/Hydrology/Weather)**; strict Asset-Scope lighting isolation + ignored-in-scene `look.preview_rig`; **3-class procedural instancing physics split** (active-ring CPU integer-hash `quad_bvh64` + tombstone bitset); mandatory `appearance_only` emissive default + flux/solid-angle pruning; **WebGPU `@group(1)` SVT + WebGL2 4-layer `RGBA8Unorm` `sampler2DArray` refactor** (with shader `srgb_to_linear()` decode on Layer 0); canonical `.10d` + **2–4 spare quantized vertex bits** for NPR `ink_crease`/`outline_suppress`; and native bring-up order (**`Vulkan+CUDA` → `Metal` → `DX12`**) with `:4242` discovery in `R2` and live compute offload in `R4`.
>
> **Revision 5 Changelog:** (1) **Decision #10 resolved & adopted:** `QMSH v2` (`b"QMS2"`, 32-byte zero-padding header) with **16-lane SIMD byte-delta coding** (over cross-triangle parallelogram prediction as default), **bounded-window `#![no_std]` Zstd** (`windowLog <= 17`, `<= 128 KiB` caller arena scratch; replacing Brotli inside `.10d`), **`32–64`-meshlet `CDAG` block framing** for 4 KiB Byte-Range streaming, and **3-mode `RAW_MMAP` / `QMSH_GPU` / `QMSH_ZSTD_WIRE` split** (§7.3). (2) Adds **§5.7 — Schema-Driven VibeScript Parameter, Preset & Poet-Auto-UI Model** keeping the `.vibe` authoring surface compact, unit-calibrated, and upgrade-safe.
>
> **Revision 4 Changelog:** Adds **§7 — Real-Time Optimization & Memory/Bandwidth Budget Architecture** auditing all 10 requested optimization pillars against `origin/0.0.41.7` — flagging critical bottlenecks (`shadow_map_dirty` invalidated every frame by wind/skinning, `froxel_composite.wgsl` missing depth-aware bilateral upsampling + standard-Z `raw_depth >= 0.99999` bug at `L48`, `PortalGpu` expanding `.10d` `u16` indices to `Uint32` and 6 uncompressed `f32` vertex buffers on upload, and missing cook-time vertex-cache/mesh-compression passes). Expands open decisions from 9 to 10.
>
> **Revision 3 Changelog:** (1) Cleanly separates **Zero-Trust Built-In Capabilities & Bounded Node Graphs** (CSS model packaged with Asset & Scene Cartridges — zero per-asset trust prompts for visitor playback) from studio-only raw shader authoring. (2) Adds **§6 — Local Native Processing Architecture** (`Vulkan`, `CUDA` zero-copy interop, `Metal` unified memory, `DX12` Work Graphs, Multi-GPU `FrameGraph` pass affinity, and the `:4242` local host offload bridge) grounded in `etalon-wgsl-forge::routing`, `etalon-hal`, and `qualia-core-db::render::gpu::{multi_gpu,cluster_sync}`.
>
> **Revision 2 Changelog (Post-Adversarial Audit):** Incorporates Timothy's two requested additions (**Procedural Instancing**, **Emissive Lighting**) and every verified finding from the independent read-only adversarial audit — correcting 9 factual/wiring discrepancies against `origin/0.0.41.7`, closing 26 omissions/glosses against §§1–22 of *Comprehensive 3D & 4D Rendering Techniques, Shaders & Pipeline Reference*, adding 7 standardized-player infrastructure blind spots, and expanding open decisions from 4 to 9.
>
> **Evidence Discipline:** Throughout this document, **source presence** (a shader, struct, or crate exists), **wiring** (connected to `PortalGpu::render_internal` or a host caller), **runtime execution** (verified passing in native/WASM/browser), and **human visual acceptance** (`art_approval`) are kept strictly distinct.

---

## 1. Executive Summary & Live `origin/0.0.41.7` Status

### 1.1 Cloud-Agent Progress Verified on `origin/0.0.41.7`

The concurrent cloud agent is executing Track A of the two-track plan pushed from conversation `19d7ab64-81cb-49c7-9a9b-47455a3f9576` — defined in [IMPLEMENTATION-PLAN-0.0.41.7-SOTA.md](IMPLEMENTATION-PLAN-0.0.41.7-SOTA.md) and [MASTER-REQUIREMENTS-AND-SOTA-SPEC-0.0.41.7.md](MASTER-REQUIREMENTS-AND-SOTA-SPEC-0.0.41.7.md).

| Wave / Packet | Repository & `origin/0.0.41.7` Commit | Verified Landed Scope |
|---|---|---|
| **Wave 0 (`SOTA-00`)** | `webizen-website` @ `f825498` | Anti-mock purge, portable CI gates, `VerifiedSha256`, and `Gate A0` PASS. |
| **Wave 1 (`SOTA-01A`, `SOTA-02A`)** | `etalon` @ `f1bd650` → `9bd1fec` | Wave 1 shader fixes, WebGL2 parity, BasisU/Zstd KTX2, 6-stage bloom, GPU `SKL2`, `quad_bvh64`, funnel navmesh, and grass scatter midpoint parity between WebGPU and WebGL2. |
| **Wave 1 (`SOTA-01B`, `01C`, `01D`) + CSS-Replacement VibeScript** | `qualiaDB` @ `2675f2b` → `3711fad77` *(+ CI bot benchmarks to `21b102c9b`)* | `PortalGpu` updates (`indirect_slab_hzb`, `msaa_foliage`, `render_frame_bloom`, `water_snapshot`, `volumetric_fog_plume`, `slot_buffers`, `slot_residency`, `skl2_runtime`, WebGL2 recovery), `qualia-geospatial` WASM support, `webizen-render::geo_viewport` GPU CDLOD/vector/limb pipelines, and **new VibeScript CSS-replacement stdlib & ABI** (`ui.tokens`, `ui.media`, `ui.rule`, `ui.stylesheet`, `ui.avoid_overlap` in `ui_vec_sdk.rs` + `ui_vec_surface/`). |
| **Wave 1 (`SOTA-02B`, `SOTA-02C`)** | `hypermedia-production` @ `e8c843a` | LAZ/PMTiles v3/MVT codecs, DEM watercourse, real `vol2`/`vol3` engines, and canonical `MID2`/`HOLO`. |
| **Wave 1 (`SOTA-02D`)** | `synth` @ `937ab30c` | Auto-realism foliage cards (`sprig_bake`, `sprig_raster`), ZIP Deflate upgrader, pinned CP-1 SHAs. |
| **Wave 2 (`SOTA-03..05` + `REQ-CORE-07` / `ENF-13`)** | `webizen-website` @ `98396b1` → `a17b2ff` | Incremental `slot_sync`, real `WorkerGlobalScope` asset-worker, daylight boot, curtain gate, ML-DSA migration, **VibeScript-for-CSS HUD** (`site/world/hud-style.vibe` + `site/world/hud-layout.vibe` via `vibe_hud.rs`), QECP-signed WASM (`4,132,280 B` Brotli-11), reported `CP-2` `MAJOR = 0` *(with `art_approval: PENDING_HUMAN_REVIEW`)*. |
| **Wave 3 (In Progress)** | `webizen-website` @ `cda986c` | **`SOTA-06`:** single GDA2020/AHD Cotter datum (`0.0 m` drift), unified `f64 → f32` floating origin, Wave 3 crate wiring, CP-2 HUD layout polish. |

**Unchanged / Still Queued (do not collide):**
- **Track A remaining (Cloud):** Wave 3 (`SOTA-07`, `SOTA-08`), Wave 4 (`SOTA-09`, `SOTA-10`), Wave 5A (`SOTA-12`, `SOTA-13A`, `SOTA-14A`).
- **Track B (Local Workstation):** `SOTA-11` (hero asset realism overhaul across `eco-intent`/`poiesis`), `SOTA-13B` (424-repo batch corpus migration & cartridge re-seal), `SOTA-14B` (external `VerifiedSha256`, R2 upload, live multi-mirror failover), and separate human visual acceptance gates (`HG-1`–`HG-4`).
- Note on hardware tier vocabulary: the 3D/4D Reference Doc cites `Anvil H0–H5`, whereas live `anvil-core` and the `0.0.41.7` specs govern **`Anvil H0–H6`** (`H6` covers offline/exhibit master export budgets and must stay distinct from `H5` interactive workstation budgets).

> [!IMPORTANT]
> **Adversarial Audit Corrections & Additions Summary (Verified Against `origin/0.0.41.7`)**
> - **FrameGraph owner correction:** `qualiaDB:crates/webizen-render/src/pipeline/frame_schedule.rs` (`WebizenFrameScheduler`, `WebizenFramePlan`, `temporal_submission_schedule`) **already wraps `FrameGraphBuilder` and `CompiledSchedule`** — Revision 1 missed this existing owner. Reconcile it with `etalon-render::frame_graph` rather than duplicating. (`PortalGpu::render_internal` itself still runs imperatively, controlled by **62 `pub fn` methods** in `settings.rs` plus toggles in `sota16_bundle.rs`, `anvil_profile.rs`, and `post_optics/mod.rs`.)
> - **`post_optics.wgsl` is 100% unwired:** `POST_OPTICS_WGSL` (DOF + velocity motion blur + CAS) has **0 callers** in `qualiaDB`; `post_optics/mod.rs` only compiles `AUTO_EXPOSURE_HISTOGRAM_WGSL`, and `output_adapt.rs` compiles `OUTPUT_ADAPTATION_WGSL` (`output_adaptation_out01_06.wgsl`).
> - **`gi_gbuf.wgsl` IS wired:** Compiled and dispatched via `gi_reflections_pipelines.rs:15` (`build_gbuf_pipeline`) and tracked in `verification.rs:656`.
> - **`temporal_reactive.wgsl:26` is a constant stub:** Currently writes a flat scalar `vec4(params.weights.w, 0, 0, 1)` across the whole viewport rather than a per-pixel reactive mask.
> - **Hard SVT-vs-Emissive slot collision (`materials.rs:345-348`):** SVT virtual `base_color` hijacks the `emissive_map` binding slot (`@group(2) @binding(5)`) for its GPU page-table indirection texture — any SVT-textured asset physically cannot bind an authored emissive map today.
> - **Existing shader features Revision 1 missed:** `mesh.wgsl` already implements `eval_ltc_area_rect` (`L1867-1990`), `stylized_ramp_map` cel shading (`L1474`), Kaplanyan/Toksvig specular AA (`L1379`), `gtao.bent_normal` (`L1517`), Kulla-Conty `multi_scatter_comp` (`L1572`), and world-scale micro-detail normals (`L1254+`); `terrain.wgsl` already has triplanar cliffs (`L202-260`, `L712`), projected decals (`L770-793`, up to 16), and shoreline capillary wetness (`L796-809`); `vec_type_3d.rs:216` already defines `surface.diegetic_quad`. The real gaps are **WebGL2/terrain parity, emissive-to-LTC extraction, container/VibeScript exposure, and upgrading those bases** (not rewriting them from scratch).

### 1.2 Direct Answers to Your Two Architectural Questions

1. **What else must be implemented in the standardized player?**
   - **Keystone first:** Reconcile `webizen-render::pipeline::frame_schedule` with `etalon-render::frame_graph` (`>= 64` passes / `>= 96` resources, transient VRAM aliasing, atomic `fx.group` fallback transactions) to drive `PortalGpu::render_internal` directly, backed by an IRI-addressed `RenderCapabilityRegistry`, async PSO warm-up, real per-pixel reactive masks + history invalidation, diegetic/overlay pass splits, deterministic headless stepping, and a shared `.qac`/`.m64` field event bus.
   - **First-class systems added in Revision 2:** **Generalized GPU Procedural Instancing** (§3) and **Physically Grounded Emissive Lighting** (§4) alongside the full tiered gap matrix (§2).
2. **Should we update VibeScript (`CSS → Vibe`) for dynamic effects in portable HMC containers?**
   - **Yes — via a Zero-Trust 3-Layer Hybrid Architecture packaged in Asset & Scene Cartridges (extending `REQ-CORE-07`):** **Built-in engine capabilities (covering ~95–99% of the 3D/4D reference doc) require ZERO per-asset trust**, identical to CSS in a web browser. Static physical truth lives in `.10d`/`.hmc`/`.q42` (`MAT5`/`MM64`/phenomena) so assets render cleanly with zero scripts. VibeScript (`render.*`, `fx.*`, `look.*`, `material.*`) declaratively emits validated `RenderEffectSheet` + incremental `RenderPatchBatch` records (including `fx.scatter_field`, calibrated QUDT `mat.emissive` roles, `fx.group`, and `look.style` for Film/Game/Cartoon parity). The standardized player applies **automatic browser-like clamping (`Anvil H0–H6`) + scope isolation (Asset Cartridge vs. Scene/Realm Cartridge) + a 6-level Human-Safety-First Authority Cascade**, routes work automatically onto the best local backend (`Vulkan`, `CUDA` interop, `Metal`, `DX12`, Multi-GPU, `WebGPU`, or `WebGL2` — §6), and restricts custom shader math to bounded pure **Certified WESL Effect-Node Graphs** (`surface.wesl_graph`, also zero-trust). Arbitrary raw WGSL/WESL remains strictly an engine/studio authoring feature (`Etalon`/`Synth`/`Poet`).

---

## 2. Full Technique-by-Technique Gap Audit Matrix

Cross-reference of *Comprehensive 3D & 4D Rendering Techniques, Shaders & Pipeline Reference* (§§1–22) against `origin/0.0.41.7` (`etalon@9bd1fec`, `qualiaDB@21b102c9b`, `webizen-website@cda986c`).

### 2.1 Bucket 1 — Implemented & Wired in `PortalGpu` (or Closing in Active `0.0.41.7` Waves 3–4)

| Reference Technique (§) | `origin/0.0.41.7` Owner / Shader / Container | Verified Status & Parity Caveat |
|---|---|---|
| GGX PBR, normal/roughness/ORM, Fresnel, **specular AA (Kaplanyan/Toksvig)**, **Kulla-Conty `multi_scatter_comp`**, **bent normals**, **micro-detail normals** (§1, §4, §5) | `etalon-render`: `mesh.wgsl` (`L1254+`, `L1379`, `L1517`, `L1572`), `mesh_webgl2_fast.wgsl`, `terrain.wgsl` | Wired on WebGPU; **parity gap:** specular AA, bent normals, Kulla-Conty, multi-bounce GTAO, specular occlusion, and micro-detail normals are missing from `mesh_webgl2_fast.wgsl` / partial on `terrain.wgsl`. |
| **LTC Rectangular Area Light** math (§5) | `mesh.wgsl:1807-1990` (`eval_ltc_area_rect`) | Present in `mesh.wgsl`; **not** extended to tube/disk emitters, `mesh_webgl2_fast.wgsl`, `terrain.wgsl`, or automatic emissive-mesh extraction (§4). |
| **Stylized / Cel Ramp Shading** (§18, `REQ-ASSET-01`) | `mesh.wgsl:1474` (`stylized_ramp_map`, bands `0.20 / 0.62 / 1.0`) | Present on WebGPU; missing WebGL2 parity, ink outlines, anti-swim hatching, and declarative `look.style` exposure. |
| Extended optical material slabs & `.emf`↔`.m64` (§4, §21) | `qualia-core-db`: `material_mat5.rs` (`MAT5`, 576 B), `material_m64_emf.rs` (`MM64`, 256 B) | Container codecs strict-validated; runtime shader parity across *all* `MAT5` fields on WebGL2 and OpenPBR vertical slab compositing remain follow-on work. |
| Foliage SSS (PROSPECT-D) & MSAA A2C (§4, §9) | `mesh.wgsl`, `msaa_foliage.rs`, `alpha_coverage.rs` | Wired in `PortalGpu` (WebGPU MSAA A2C; WebGL2 parity subset). |
| Soft Directional Shadows (CSM + Local Atlas + Vogel PCF) (§1, §5) | `sun_shadow.wgsl`, `terrain_shadow.wgsl`, `slab_shadow.wgsl`, `shadow_math_local.rs` | Wired; VSM, RT solar-disk cones, and canopy solar-disk (`~0.53°`) dapple gobos remain Bucket 3 Tier 2. |
| AO (GTAO + multi-bounce + specular occlusion + temporal denoise) (§1, §5) | `ao_prepass.wgsl`, `ao_generate.wgsl`, `ao_temporal_denoise.wgsl`, `terrain_ao_prepass.wgsl`, `slab_ao_prepass.wgsl` | Wired on WebGPU (`mesh.wgsl:2458`, `terrain.wgsl:282`); WebGL2 parity and RTAO/SDF AO remain gaps. |
| IBL Cubemaps (GPU + CPU fallback) (§1, §5) | `ibl_cubemap_gpu.rs` | Wired for WebGPU compute and WebGL2 CPU fallback (`SHD-05`). |
| DDGI, `gi_gbuf.wgsl` & BVH/Ray-Query GI (§5, §13) | `gi_gbuf.wgsl` (`gi_reflections_pipelines.rs:15`), `ddgi_trace.wgsl`, `ddgi_blend.wgsl`, `rt_bvh_gi.wgsl`, `rt_ray_query_gi.wgsl` | Wired on compute tiers; **emissive blind spot:** `gi_ddgi_atlas.rs` ignores emissive textures/blended meshes/procedural instances and caps WASM BVH at `4,096` tris (§4). |
| Clustered Forward+ Direct Lights (§13) | `cluster_light.wgsl` | Wired (`128`-light cap; MegaLights/ReSTIR DI needed for many emitters). |
| Froxel Volumetric Fog (§1, §5, §7) | `froxel_volumetric_fog.wgsl`, `froxel_composite.wgsl`, `volumetric_fog_plume.rs` | Wired for directional sun + wind plume only; **zero local/emissive light scattering** (`L34-41`). |
| Terrain Triplanar Cliffs, Projected Decals & Shore Wetness (§6, §10) | `terrain.wgsl` (`L202-260`, `L712`, `L770-793`, `L796-809`) | Existing base supports triplanar cliffs, up to 16 decals, and capillary shore wetness; missing hex-tiling, RVT, mesh-wide DBuffer decals, surface-gradient normals, and 3-stage gravity puddles. |
| Multi-Regime Water, Snell's Window, Caustics, Kelvin Wake & Bio-Optics (§1, §6) | `water.wgsl` (`L686`, `L705`, `L1182`), `water_snapshot.rs`, `hydrologic_optics.wgsl` | 10 regimes, basic Kelvin wakes, raindrop rings, underwater meniscus line, CASE-2 bio-optics. Real DEM watercourse finishes in Wave 3 (`SOTA-08`). Missing split wet/dry lens meniscus + draining droplets, dispersive RGB caustics, confluence sediment plumes, and porous sand hysteresis. |
| `.emf` 4-Lane Spectral Sky & 2D Clouds (§1, §5, §7) | `sky.wgsl` | Rayleigh/Mie/Ozone + PCG2D cirrus/cumulus. True 3D/4D cloud raymarching is Bucket 3 Tier 1. |
| Wind Field (`16×8×16`), Grass Scatter, Cohorts, Meshlet Cut, HZB Cull (§2, §7, §9, §13) | `wind_field.wgsl`, `biome_grass.wgsl`, `cohort_deform.wgsl`, `meshlet_cut.wgsl`, `hzb_depth.wgsl`, `slab_cull_indirect.wgsl` | Wired; **grass-only scatter** (not general procedural instancing, §3) and coarse `16×8×16` wind grid (no Venturi/rotor/shear/aeolian particulates). |
| SSR (Hi-Z) & Glass Refraction (§6, §13) | `ssr_hiz.wgsl`, `refraction_glass.wgsl` | Wired behind tier gates; Planar Reflections remain Bucket 3 Tier 1. |
| Holographic 10D Raymarcher (§2, §15) | `holographic_standalone.wgsl`, `holographic.wgsl` | Wired in `PortalGpu::record_holographic`. |
| 6-Stage HDR Bloom, TAA, Auto-Exposure & Tonemap (§1, §8) | `bloom.wgsl`, `temporal_resolve.wgsl`, `temporal_motion.wgsl`, `auto_exposure_histogram.wgsl`, `temporal_output.wgsl` | Wired; AgX Punchy default, opt-in PBR Neutral, Rec.2020 PQ + dither. **Caveat:** `temporal_reactive.wgsl:26` is a constant stub! |
| Cross-Spectrum Observer Lenses & `OUT-07`/`OUT-05` (§14, §18) | `observer_lenses.rs` (6 modes), `output_adaptation_out07.wgsl`, `harding_readback.rs` | Wired; `HardingFlashGuard` pixel readback added in Wave 2. |
| GPU `SKL2` Skinning (`>= 2,048` joints) (§17) | `skin_morph_parity.wgsl`, `skl2_runtime.rs`, `etalon-render::skeletal` | Runtime foundation landed Wave 1; full 13/13 Explorer IK & ethology close in Wave 4 (`SOTA-10`). |
| Planetary CDLOD, Vector Overlay & Horizon Limb (§10) | `webizen-render::geo_viewport`: `cdlod_terrain.wgsl`, `vector_overlay.wgsl`, `atmosphere_limb.wgsl` | Pipelines landed Wave 1; live multi-region Earth wiring finishes in Wave 3 (`SOTA-07`). |

### 2.2 Bucket 2 — Present in Source / Shaders / Tooling, NOT Wired to a Unified Player Pass Graph

| Asset / Module | Verified Reality on `origin/0.0.41.7` | Required Integration Step |
|---|---|---|
| `webizen-render::pipeline::frame_schedule` (`WebizenFrameScheduler`) + `etalon-render::frame_quality::frame_graph` (`MAX_PASSES=16`, `MAX_RESOURCES=24`) | `webizen-render` already wraps `FrameGraphBuilder` for temporal scheduling, **but `PortalGpu::render_internal` still executes imperatively** (62 `pub fn` methods in `settings.rs` + scattered toggles). | **Keystone (`Phase R1`):** Reconcile into a single zero-heap `FrameGraph` owner (`>= 64` passes / `>= 96` resources, transient VRAM aliasing, atomic `fx.group` transactions). |
| `post_optics.wgsl` (CoC DOF, 3D velocity motion blur, `32³` tetrahedral LUT, CAS) | **100% unwired** (`git grep POST_OPTICS_WGSL` in `qualiaDB` = **0 callers**; `post_optics/mod.rs` only compiles `AUTO_EXPOSURE_HISTOGRAM_WGSL`, `output_adapt.rs` compiles `OUTPUT_ADAPTATION_WGSL`). | Compile & wire `post_optics.wgsl` inside `FrameGraph` (`MotionBlur` → `DepthOfField` → `Bloom` → `AutoExposure` → `ColorGrade` → `DisplayTransform`). |
| `temporal_reactive.wgsl` | **Constant stub** (`L26`: writes `vec4(params.weights.w, 0, 0, 1)` across whole viewport). | Replace with real per-pixel reactive mask written by water, foliage cutout, emissives, decals, particles, and diegetic quads. |
| Unwired / partially audited `etalon-render/src/shaders/*.wgsl` *(70+ files total)* | **Full set needing formal wiring/contract audit:** `swe_solver.wgsl`, `precipitation.wgsl`, `sggx_microflake.wgsl`, `epistemic.wgsl`, `acoustic_voxel_cone.wgsl`, `surfel_instanced.wgsl`, `deferred_resolve.wgsl`, `vbd_spatial_filter.wgsl`, `foliage_lod.wgsl`, `instance_cull_indirect.wgsl`, `temporal_warp.wgsl`, `thermal_emf.wgsl`, `spectral.wgsl`, `tile_compaction.wgsl`, `emf_volumetric.wgsl`, `emf_opponent_decode.wgsl`, `sauvola_retinex.wgsl`, `fourier_mellin_sync.wgsl`, `tps_dewarp_d4.wgsl`, `huber_scratch_erasure.wgsl`, `projector.wgsl`, `slab_mesh.wgsl`. | Audit each shader's ABI & bind-group contract; register active passes in `RenderCapabilityRegistry` with explicit resource I/O and `Anvil H0..H6` floors. |
| `etalon-wgsl-forge`: `wesl_linker`, `wesl_sota` (`visbuffer_autodiff.wesl`, `wavefront_restir.wesl`), `wesl_domains` (10 domain WESL modules) | Library-level IR, multi-backend linker (WGSL/SPIR-V/HLSL/MSL/GLSL ES 300), and certification harnesses exist; not yet wired as the player's runtime effect-node compiler. | Wire in `Phase R4` (Certified WESL sandbox) and `Phase R5` (`visbuffer_autodiff` inverse rendering). |
| `vibescript-abi::ui_vec_sdk` / `vec_type_3d.rs` (`surface.shader_fill`, `surface.viewport_10d`, `surface.diegetic_quad`, `scene3d.camera/light/instance_pga/backend_profile`) | Pure record-returning helpers without live `PortalGpu` binders (only `scene3d.terrain_height`/`terrain_normal` and `ui.stylesheet` are live-bridged). | Extend into `render_fx_sdk.rs` (`Phase R2`); deprecate untrusted raw WGSL in `surface.shader_fill`. |

### 2.3 Bucket 3 — Missing / Incomplete High-Impact Techniques (Closing All 26 Audited Reference Gaps)

| Priority Tier | Techniques from Reference Doc (§) |
|---|---|
| **Tier 1 — Immediate Realism, Core Missing Systems & Multi-Target Parity** | • **Generalized GPU Procedural Instancing (§3)** — 2-stage mask-driven compute scatter, integer PCG32 world-quantized seeds, 3-stream compaction (`MSHL`/`HOLO`/Octahedral Impostors), WebGL2 chunk cache fallback, shadow/GI/physics/picking parity<br>• **Physically Grounded Emissive Lighting v1 (§4)** — fix `materials.rs:345` SVT-vs-emissive slot collision, QUDT luminance/Kelvin/spectral units, submesh-to-LTC extraction across WebGPU/WebGL2/terrain, local/emissive froxel fog glow, emissive-texture/card DDGI & reflection participation, percentile-trimmed auto-exposure<br>• **Unified GPU Procedural Noise & STBN Blue-Noise Library (§3)** — 4D Simplex/OpenSimplex2, Worley, Ridged/Billow fBm, Domain Warping, Curl, Gabor/Anisotropic, Spatio-Temporal Blue Noise (STBN)<br>• **Stylized / Cartoon NPR Pass Set (`REQ-ASSET-01`, §18)** — WebGL2 cel-ramp parity, normal/depth/JFA ink outlines, object-tangent anti-swim hatching/halftone/painterly strokes<br>• **3D/4D Volumetric Clouds (§1, §7)** — Perlin-Worley raymarching, dual-lobe Henyey-Greenstein, Beer-Powder, temporal reprojection<br>• **Planar Reflections Pass (§1, §6)** — oblique near-plane clip mirror camera + wave-normal perturbation<br>• **Terrain & Cliff Upgrade Stack (§4, §10)** — stochastic hex-tiling, RVT, mesh-wide DBuffer decals, Surface-Gradient Normals, 3-stage gravity wetness (building on existing `terrain.wgsl` triplanar/decal/shore base)<br>• **GPU Procedural Tree Amplification & Botanical Optics (§9)** — Loop-Blinn quadratic Bézier leaf cutouts, isobilateral pendulous hang, heliotropism & turgor droop, epicuticular glaucous wax sheen, decorticating bark, diameter-cohort wind (`EI ∝ r⁴`), root-flare blending<br>• **Hydrology Expansion (§6)** — Multi-cascade Ocean FFT (JONSWAP/TMA), Boussinesq plunging surf & shoreline swash with porous sand hysteresis, aerated Froude hydraulic jumps, tributary confluence sediment plumes, waterfall mist, dispersive RGB caustics, **split wet/dry waterline camera meniscus & draining lens droplets**<br>• **Dynamic Weather & Precipitation (§7)** — overhead-depth-occluded rain streaks/splashes/puddle ripples, blizzard spindrift, **rime/glaze ice accretion** with melt hysteresis, **dielectric breakdown lightning (~30,000 K sheet glow) + delayed `.qac` thunder (~343 m/s + terrain echo)**<br>• **Order-Independent Transparency (OIT)** (§13) — Weighted Blended / Adaptive Voxel OIT<br>• **Unified Scene-Linear Post-Optics & Physical Lens Imperfections (§8, §14)** — wire `post_optics.wgsl`, real `temporal_reactive.wgsl`, sub-frame curved/rotational motion blur, Purkinje scotopic shift, ASC-CDL + OkLab colour grading, selectable ACES 2.0 / AgX / Khronos PBR Neutral, **aperture diffraction starbursts, anamorphic lens flares, lateral/longitudinal CA, `cos⁴ θ` vignetting, photochemical halation, organic sensor dither/grain** *(toggleable off in Scientific mode)*<br>• **Octahedral Impostor & Surfel Runtime Shading (§2, §9)** — view-interpolated depth/normal parallax, cross-fade dither, hysteresis (`impostor_section.rs`, `surfel_instanced.wgsl`) |
| **Tier 2 — Many-Emitter GI, Pyro, Geology, Characters, Wind & Kinematics** | • **Emissive Lighting v2 (§4, §5, §13)** — MegaLights / ReSTIR DI GPU Emissive Triangle/Card Table, dedicated Emissive Proxy BVH (lifting 4k-tri WASM DDGI cap), Radiance Cascades / Split Radiance Cascades, ORCA/NRC, SVGF/NRD denoiser, **path guiding (light portals)**, **incremental BLAS/TLAS refit**, **Adaptive Volumetric Shadow Maps (AVSM)**, **Smolder multi-scattering volumetrics**<br>• **64-bit Visibility Buffer (`VisBuffer`)** runtime pass (§13)<br>• **Shadows Upgrade (§5)** — Virtual Shadow Maps (VSM), PCSS contact hardening, canopy solar-disk (`~0.53°`) dapple gobos<br>• **4D Atmospheric Boundary-Layer Wind Multi-Physics (§7)** — orographic Venturi ridge speedup, leeward rotor wakes, log vertical shear `u(z)`, Von Kármán/Dryden pressure-trough gusts, **advected grassland wind-waves**, **aeolian particulates** (dust, pollen, spindrift, sea-spray, falling leaves)<br>• **Geology & Erosion (§2, §3, §10)** — real **vertex displacement mapping**, 3D cliff overhangs (multi-layer heightfields/VDM), **3D stratified bedding planes & tectonic jointing**, **orographic snow-lines & solar-aspect insolation**, **talus sorting**, **height-lerp crevice splatting**, multi-km horizon occlusion maps, GPU compute **analytical/hydraulic/thermal erosion**<br>• **Fire, Pyrolysis, Ice & Snow (§12)** — Navier-Stokes/LBM combustion + vorticity confinement, Planck Kelvin blackbody emission, heterogeneous smoke free-flight tracking, **solid-fuel pyrolysis char state machine** (moisture → outgas → incandescent alligator-char → ash), slope/wind firefront spread + spotting firebrands, **Schlieren heat shimmer**, flickering firelight GI, discrete microfacet **sparkle glints**, **multi-layer Beer-Lambert parallax ice & deformable snow trails**<br>• **Characters & Soft Bodies (§11, §17)** — **pre-integrated / Screen-Space SSS fallback (`H1`–`H3`)** + Hybrid ReSTIR SSS (`H4`–`H6`), dual-lobe skin pore specular, ocular micro-optics, Marschner/Chiang hair/fur/plumage BSDF + GPU strand grooming, micro-cylinder woven cloth & knit (Irawan/Sadeghi), **Dual-Quaternion Skinning (DQS) + Pose-Space Deformation (PSD)**, wired **XPBD/FEM/Cosserat rods**, MPM snow/mud continua, 4D Voronoi brittle fracture, **GPU boids, continuum crowd fields & instanced fauna cohorts**<br>• **Closed-Loop `.emf`↔`.m64` Thermal Feedback (§21)** — wire `thermal_emf.wgsl` (`α(λ) = 1 − ρ − τ → ΔT`) into LWIR lens, `wind_field.wgsl` buoyancy, and pyrolysis ignition |
| **Tier 3 — 4D, Astronomical, Diagnostic, Compression & XR Frontiers** | • **4D Differential I/P/B Frame Evaluation** (building on `temporal_warp.wgsl`) & **Hamiltonian phase-space kinematics** (`EI ∝ r⁴` splines) (§2)<br>• **4D Light Fields / Plenoptic Volumes** (`L(x,y,z,θ,φ,t)`) (§15)<br>• **Differentiable & Inverse Rendering** (wiring `visbuffer_autodiff.wesl`) (§15)<br>• **Coupled 4D Wave-Propagation** (`.emf` + pressure + `.qac` FDTD/Doppler/wind-refraction) (§15)<br>• **Full Hero-Wavelength Spectral + Stokes Polarization** unification (§15)<br>• **Astronomical & Optical Phenomena (§16)** — VSOP87/SPICE ephemeris, Hapke lunar regolith & Earthshine, Gaia PSF starfield & scintillation, 4D Aurora, **mesospheric airglow**, rainbows, 22° ice halos, **coronae & glory**<br>• **Technical & Diagnostic Shaders (§18)** — world-space MSDF 3D typography, `fwidth` wireframes, **Hidden-Line Removal (HLR)**, SDF cross-section caps + **procedural hatching**, JFA selection outlines, **NDVI foliar health, structural stress & epistemic maturity (`epistemic.wgsl`) lenses**<br>• **`.p64` NTC latent material decoders** (§4, §21), **3DGS / 4DGS splatting** (§2), **VRS / VRRT** (§13), **Multi-view stereo, foveated, 6-DoF Asynchronous Frame Warp, fulldome/equirectangular/plenoptic quilt projections** (§19) |

### 2.4 Bucket 4 — Missing Standardized Player Infrastructure (All 7 Audited Blind Spots)

1. **Reconciled Data-Driven `FrameGraph`:** Unify `webizen-render::pipeline::frame_schedule` and `etalon-render::frame_graph` (`>= 64` passes / `>= 96` resources, transient VRAM aliasing, topological sorting, fail-closed validation, `Anvil H0..H6` pruning, and **atomic `fx.group` fallback transactions** so dependent passes degrade as a unit).
2. **IRI-Addressed `RenderCapabilityRegistry`, Version Skew & Honest Fallback Telemetry:** Canonical IRIs with resource I/O, feature/tier floors, cost budgets, fallback chains, **forward/backward semver skew rules** (older `.hmc` auto-migrates; newer `.hmc` falls back cleanly to Layer-1 static truth without aborting load), and per-frame `CapabilityResolutionReport` (`ENF-08`: `requested_iri → resolved_iri | fallback_iri | pruned_reason`).
3. **Async PSO / Shader Compilation Warm-Up & Permutation Budgeting:** Asynchronous pipeline creation during curtain/zone load (`createRenderPipelineAsync` / `KHR_parallel_shader_compile`), persistent native `.etalon-pso-cache`, strict specialization key budgets, and deterministic fallback rendering while optional custom WESL graphs compile asynchronously.
4. **Real Per-Pixel Reactive Mask & Temporal History Invalidation:** Replace stub `temporal_reactive.wgsl` with per-pixel masks written by water, cutout foliage, emissives, decals, particles, and diegetic UI; wire `reset_history` / localized disocclusion hooks into `RenderPatchBatch` for camera cuts, Look Sheet swaps, scatter updates, and emissive toggles.
5. **Diegetic 3D UI (`surface.diegetic_quad`) & Post-Tonemap MSDF Overlay Boundary:** World-embedded gauges/signs render depth-tested inside the 3D scene with **TAA-blur & excessive-bloom isolation** plus exposure compensation; analytical HUD overlays and MSDF cartographic labels render **post-tonemap & exposure-invariant** so LUTs/DOF/motion blur never corrupt legibility or WCAG contrast.
6. **Deterministic Headless Frame-Stepping Mode (`Synth`/`Poet`/`qprod`/`h6-master-export`):** Run the **exact same `FrameGraph` + VibeScript Look Sheet** with fixed virtual `dt_s`, locked `frame_index` (Halton jitter, STBN, PCG32 seeds, wind, fluid, ephemeris UTC), and multi-subframe accumulation (16–64 sub-samples/frame) for reproducible Film masters and CI pixel regression gates.
7. **Visual ↔ `.qac` Audio & `.emf` ↔ `.m64` Thermal Field Bus + TDR Watchdog Quarantine:** Shared frame event bus driving distance-delayed `.qac` thunder, `FlutterQacSynthesizer` canopy flutter, rapids roar, and fire crackle alongside radiative-to-thermal `ΔT` feedback; automatic **GPU TDR watchdog quarantine** isolating any third-party WESL graph that triggers `device.lost`, plus hard caps on LUT resolution (`<= 33³`), custom texture VRAM per origin, procedural instance counts, and emissive light extractions.

---

## 3. Generalized Procedural Instancing Architecture

### 3.1 Why Current Code Is Not Generalized Procedural Instancing
Verified on `origin/0.0.41.7`:
- `biome_scatter.rs` + `biome_grass.wgsl` is hardcoded solely to curved cubic Bézier grass blades (`MAX_BIOME_GRASS_BLADES = 65_536`, `MAX_TERRAIN_SCATTER_SAMPLES = 16_384`).
- `foliage_lod.wgsl` is an unwired compute shader generating flat `BladeVertex` buffers at `y = 0.0` with non-deterministic `sin(dot(...))` hashing.
- `instance_cull_indirect.wgsl` + `AREF`/`IOVR`/`INST` (`archetype_ref_section.rs`, `MAX_INSTANCE_BATCH_RECORDS = 262_144`) only consume **pre-authored explicit instance lists**, not GPU-generated procedural populations (rocks, shrubs, logs, bark litter, pebbles, wildflowers, fenceposts, boulders, debris, fauna cohorts).
- `procedural_synthesis.rs` (`PROC`, 64 B) encodes per-asset micro-growth parameters, not spatial scatter distribution rules.

### 3.2 Target Two-Stage Standardized Player Pipeline
1. **Stage 1 — Mask-Driven GPU Candidate Generation (`@compute`):** Tile/chunk-scoped Poisson-disk / blue-noise (Halton/R2/integer PCG32) scatter sampling shared masks: **elevation, slope, solar aspect, curvature, SLGA soil layer, moisture/distance-to-water, road/building exclusion SDFs, burn-scar/disturbance mask, and canopy shade**.
2. **Stage 2 — Frustum + 2-Phase HZB Cull, LOD/Impostor Routing & Indirect Compaction (`@compute`):** Reuse and generalize `instance_cull_indirect.wgsl`'s 3-stream compaction (**Stream 0:** LOD0–LOD2 `MSHL`/mesh indirect; **Stream 1:** `HOLO` SDF proxy; **Stream 2:** Octahedral Impostor / Surfel far-field) via `multi_draw_indexed_indirect` on Native/WebGPU and a **deterministic CPU chunk-tile cache + instanced `draw_indexed` fallback on WebGL2**.
3. **Cross-GPU & Floating-Origin Deterministic Seeds:** **Ban `sin()`/`fract()` hashes.** Seed every instance via **integer PCG32 / XXHash32 over quantized canonical world coordinates `(tile_q_x, tile_q_z, cell_u32, layer_id, archetype_q_hash)`** in `f64`/fixed-point space *before* `f64 → f32` floating-origin rebase — zero popping or swimming across GPUs or 512 m origin rebases.
4. **Extended Per-Instance Variation & Bounded Recursion:** 64–80 B aligned records carrying PGA motor, `AREF` archetype ID, albedo/chlorophyll tint, ontogenetic age/scale (`EONT`), wind phase & flexural stiffness, char/damage/wetness factor, snow/moss top-mask, and LOD cross-fade dither. Support child-on-parent scatter (`max_depth <= 2`: boulders → moss, logs → fungi, crowns → blossoms).
5. **Shadow, GI, Physics & Picking Coherence:**
   - **Shadows:** Separate shadow-frustum cull feeding Stream 0/2 indirect draws into `sun_shadow` CSM/VSM (so behind-camera trees/rocks still cast shadows into view).
   - **GI & Reflections:** Explicit `gi_participation` flag opting major classes (trees, boulders) into DDGI/Radiance Cascades/Planar Reflections while excluding micro-clutter.
   - **Physics — Locked 3-Class Semantic Split (Decision #5):**
     1. *Persistent / Stateful / Destructible Landmarks:* explicit Mode-B `INST` tables (heritage trees, destructible structures, narrative boulders).
     2. *Structural Collidable Scatter (`collidable: true`, `min_spacing_m >= 1.5 m`):* on-demand CPU execution of the identical integer `PCG32`/`XXHash32` scatter over **quantized integer DEM/slope/exclusion grids** within a `3×3` or `5×5` active ring (`~32–64 m` radius) around active actors/vehicles into a fixed `etalon-sim::quad_bvh64` ring slice. Runtime felled/excavated instances record `(layer_id, instance_seed_id)` in a compact **tombstone bitset/filter** skipped by both GPU compaction and CPU `quad_bvh64`.
     3. *High-Density Micro-Ecology (`collidable: false`):* GPU-only compute scatter (grasses, sedges, pebbles, bark litter, wildflowers) reacting visually to actor capsule repulsion fields in VS/compute with zero physics BVH nodes.
   - **Picking:** Write `(layer_id << 24 | instance_seed_id)` into `R32Uint` picking so clicking any scattered plant resolves its `.q42` taxon and local `.m64` state without storing 1M CPU entities.
6. **Sandboxing Caps (Unoverridable by `.hmc`):** Hard player-enforced caps per `Anvil` tier (`H0: 8k`, `H1: 32k`, `H2: 64k`, `H3: 256k`, `H4: 1M`, `H5–H6: 4M`), `max_scatter_layers <= 32`, `max_recursion_depth <= 2`, and **Level-6 asset-scope AABB containment** (an `.hmc` may only scatter inside its own bounds).

---

## 4. Physically Grounded Emissive Lighting Architecture

**Critical Distinction:** Today's codebase delivers **emissive appearance** (adding `material.emissive.rgb * emissive_sample` to feed bloom). It does **not** yet deliver **emissive lighting** (emissive surfaces illuminating neighboring geometry, specular reflections, shadows, and participating media).

### 4.1 Four Hard Blockers Verified on `origin/0.0.41.7`
1. **SVT / Emissive Texture Slot Collision (`materials.rs:345-348`):** SVT binds its GPU indirection page table into `emissive_map` (`@group(2) @binding(5)`), forbidding any SVT-textured asset from having an emissive texture. **Must be fixed in `Phase R1`.**
2. **Unitless Emissive (`material_section.rs:17,590`):** Validated only against `0.0..=65_504.0` (fp16 max) with no physical unit (`cd/m²`/nits, `lm`, Kelvin `K`, or `.emf` spectral band via `qudt_units.rs`), breaking calibrated exposure across midday sun (`~100,000 lux`) vs. night interiors (`~10 lux`).
3. **DDGI / RT GI Emissive Blind Spots (`gi_ddgi_atlas.rs:124-225`):** `extract_mesh_bvh_tris` reads only flat scalar `mat.emissive` — ignoring `emissive_texture`, animated emissive curves, `OpacityMode::Blend` flames/holograms/glowing glass, procedural instances, and slabs — and caps WASM BVH at **`4,096` triangles** (`65,536` native).
4. **Zero Local/Emissive Participation in Froxel Fog (`froxel_volumetric_fog.wgsl:34-41`):** Binds only `sun_cascade` + `sun_shadow_csm` + `wind_plume_grid`, so headlights, campfires, glowing windows, and lightning produce zero volumetric cones or local fog scatter.

### 4.2 Target Standardized Player Emissive Pipeline (`H0`–`H6`)
1. **Calibrated QUDT Units & Dynamic Curves:** Declare emission in **nits (`cd/m²`)**, **Kelvin blackbody (`K` → Planck spectral/.emf)**, or **spectral `.emf` radiance**, converted deterministically to EV100 working units. Animate fire flicker, headlights/brake lights, bioluminescence, lightning decay, and diegetic luminance via GPU curves (zero per-frame VibeScript).
2. **Explicit `emissive_role` Policy (Locked Default — Decision #6):** Mandatory default for every `.hmc` emissive material is **`appearance_only`** (safe zero-cost glow + bloom). Promotion to `direct_ltc | gi_only | full_coupled` requires explicit opt-in and passes Scene/Realm & `Anvil H0–H6` safeguards: per-asset emitter caps (`2–4` extracted LTC area proxies per `.hmc` instance on `H0`–`H2`), screen solid-angle / radiant-flux auto-demotion (`luminance_nits × area_m2 / dist_m2 < threshold` → `appearance_only`), and `prefers-reduced-motion` / `OUT-05` strobe clamps.
3. **Locked SVT / Emissive Binding Refactor (`materials.rs:345`, Decision #7):**
   - **WebGPU / Native (`H2`–`H6`):** Move SVT GPU page-table indirection and physical tile-cache textures out of per-material `@group(2)` into the pass/scene bind group (`@group(1)`), dedicating `@group(2) @binding(5)` unambiguously to `emissive_map` (and future `MAT6` slab textures).
   - **WebGL2 (`H0`–`H1`):** Pack `[0] BaseColor, [1] Normal, [2] ORM, [3] Emissive` into a single 4-layer `RGBA8Unorm` `texture_2d_array` (`sampler2DArray` in GLSL ES 300), collapsing 4 sampler units to **1** so SVT indirection, emissive, CSM, IBL, and 3D grading LUTs fit inside 14 fragment units. **Invariant:** Because all 4 layers share `RGBA8Unorm`, Layer 0 (`BaseColor`) MUST apply explicit shader `srgb_to_linear()` decode, and Layer 3 (`Emissive`) multiplies by uniform HDR `emissive_scale`.
3. **Tiered Illumination Ladder:**
   - **Direct (`H0`–`H3`):** Submesh-to-LTC analytical area-light extraction (`rect` / `disk` / `tube`, extending `mesh.wgsl:1867`'s `eval_ltc_area_rect` to `mesh_webgl2_fast.wgsl` and `terrain.wgsl`) for any mesh/submesh with `emissive_lighting = true` and `L × A > ε`.
   - **Many-Emitter Direct (`H3`–`H6`):** Upgrade `cluster_light.wgsl` (`128`-light cap) to **MegaLights / ReSTIR DI** stochastic reservoir sampling over a GPU Emissive Triangle/Card Table (thousands of embers, windows, lamps, bioluminescence).
   - **Indirect GI Bounce:** Inject pre-integrated emissive-texture mips/atlases and emissive cards into **DDGI** (`H2`–`H3`) and **Radiance Cascades / ORCA / ReSTIR GI** (`H4`–`H6`), backed by a dedicated compact **Emissive Proxy BVH / Light Tree** (lifting the 4k-tri WASM cap).
   - **Participating Media & Reflections:** Bind clustered lights + top-K emissive proxies into `froxel_volumetric_fog.wgsl`, and capture emissive surfaces in Planar Reflections, pre-tonemap Hi-Z SSR (firefly-clamped), real-time IBL probe updates (for major dynamic emitters like fire/lightning), and RT reflections.
4. **Safety & Exposure Guards:** Rate-limit animated/strobing emissives at curve evaluation under `prefers-reduced-motion` and enforce `OUT-05` post-tonemap pixel readback (`< 3.0 Hz`, `<= 2.95 Hz` duty-of-care). Trim the top 2–5% outlier pixels in `auto_exposure_histogram.wgsl` so tiny ultra-bright emitters (lightning/headlights) never plunge dark scenes into black.

---

## 5. Architectural Decision: Zero-Trust VibeScript (`CSS → Vibe`) & Cartridge Packaging

Built-in engine capabilities (**covering ~95–99% of the 3D/4D reference doc**) require **zero per-asset trust**, identical to how a browser renders `backdrop-filter: blur()`, `box-shadow`, or `@media` from any webpage without prompting the user to trust the site. Instead of trust prompts, the player enforces **automatic `Anvil H0–H6` clamping**, **scope isolation (Asset Cartridge vs. Scene/Realm Cartridge)**, and the **6-level Human-Safety-First Authority Cascade**.

### 5.1 Comparing Four Approaches for Portable HMC Rendering Effects

| Criterion | Option A: Imperative VibeScript GPU API | Option B: Pure Static `.10d`/`.q42` Only | Option C: Raw WGSL Inside `.hmc` (`surface.shader_fill`) | **Option D (Recommended): Zero-Trust 3-Layer Hybrid** |
|---|---|---|---|---|
| **Per-Asset Trust Needed?** | Yes (script safety) | No | **Yes** (TDR DoS, OOB, leaks) | **No** — built-in IRIs + bounded pure node graphs are zero-trust |
| **Zero-Script Portability & Permanence** | Poor — breaks without script | High | Poor — WGSL/bindings rot | **High** — `.10d`/`.hmc` renders cleanly with zero scripts |
| **Dynamic Effects / Scatter / Looks** | High (costly) | Low | Medium (no pass ordering) | **High** — declarative rules react to time/weather/tier/epistemic state |
| **Multi-Backend Parity (`Vulkan`/`CUDA`/`Metal`/`DX12`/`WebGPU`/`WebGL2`)** | Poor | High | Poor | **High** — automatic `Anvil H0–H6` + Native Backend Router (§6) |
| **Zero-Heap 60 FPS Performance** | Poor | High | High | **High** — VibeScript emits `RenderPatchBatch` only on change |
| **Human Safety & Agency** | Bypassable | Enforceable | Bypassable | **Unoverridable** — 6-level Authority Cascade above cartridge scope |
| **Alignment with `REQ-CORE-07`** | Contradicts | Drops expressiveness | Bypasses validation | **Exact match** (`ui.*` → `render.*` / `fx.*` / `look.*` / `material.*`) |

### 5.2 Packaging Model: Asset Cartridges, Scene/Realm Cartridges & Player Shell

Aligns directly with existing repository packaging (`data/ewm/cartridges/*.cartridge.q42.yaml` + `.hmc` `QBDL` v1 bundles):

| Package Level | What It Carries | Scope of Declarative `.vibe` Effects | Trust Requirement |
|---|---|---|---|
| **Asset Cartridge** (`.hmc` in `eco-intent` / `poiesis`) | `.10d` (`MAT5`/`MM64`/`HOLO`/`SKL2`) + optional asset `look.vibe` | **Self-scoped only:** own material curves (wetness, char, turgor), `emissive_role`, stylized ramp overrides, AABB-local procedural detail (e.g., moss/bark). Cannot hijack Realm sky, LUT, camera, or safety floor. Renders cleanly with zero script via Layer-1 `.10d` physical truth. | **Zero trust** |
| **Scene / Realm Cartridge** (`.hmc` / `.cartridge.q42.yaml`) | References Asset Cartridges (`AREF`/URI) + realm `atmosphere.vibe` / `look.vibe` | **Scene-wide:** sky/ephemeris, 3D clouds, volumetric fog, water/rapids regime, terrain/biome procedural scatter fields, emissive lighting policy, Film/Game/Cartoon post-optics stack. | **Zero trust** *(automatic clamping & fallbacks)* |
| **Standardized Player / User Shell** (`Aether` native, `webizen-website` WASM, `Synth`/`Poet`) | Built-in capability catalog + `FrameGraph` + `Anvil H0–H6` + Native Backend Router (§6) + user preferences | Applies all requested capabilities automatically, enforces safety/accessibility floor, routes compute/render to the best local hardware lane, and reports fallback resolutions transparently. | **User-trusted local runtime** |

### 5.3 3-Layer Hybrid Architecture Diagram

```mermaid
flowchart TD
    subgraph L1["Layer 1: Physical Truth in Asset / Scene Cartridge (.10d / .hmc / .q42)"]
        MAT["MAT5 / MM64 / OpenPBR Slabs + QUDT Emission Units"]
        PHN["Phenomenon Tags, AREF/IOVR/INST & KTX2/HOLO v2"]
    end

    subgraph L2["Layer 2: Declarative VibeScript Effect & Look Sheets (.vibe in Cartridge)"]
        VS["render.* / fx.* / look.* / material.* / fx.scatter_field"]
        WESLN["Optional surface.wesl_graph (Bounded Pure Node IR — Zero Trust)"]
        SHEET["Validated RenderEffectSheet + RenderPatchBatch (incl. History Invalidations)"]
        VS --> SHEET
        WESLN --> SHEET
    end

    subgraph L3["Layer 3: Standardized Player (Native Aether / Browser WASM / :4242 Local Offload / Headless Synth)"]
        CASC["6-Level Authority & Safety Precedence Cascade"]
        GOV["Anvil H0-H6 Governor, Version-Skew Resolver & Sandbox Caps"]
        REG["IRI RenderCapabilityRegistry + Atomic fx.group Transactions"]
        PSO["Async PSO Warm-Up & Cache + TDR Watchdog Quarantine"]
        ROUTE["Multi-Backend Native Router (Vulkan / CUDA Interop / Metal / DX12 / Multi-GPU / WebGPU / WebGL2)"]
        LINK["etalon-wgsl-forge wesl_linker + routing + prism + prism_webgl2"]
        FG["Unified FrameGraph (webizen-render + etalon-render, Queue/GPU Affinity & Transient Aliasing)"]
        SCAT["2-Stage Procedural Scatter + 3-Stream Indirect Compaction"]
        EMIT["Emissive Proxy/LTC/MegaLights + Emissive BVH + Froxel Injection"]
        PGPU["Backend Execution (Scene Linear -> Diegetic 3D -> Reactive TAA -> Post-Optics -> MSDF Overlay)"]
        BUS["Shared Frame Event Bus (.qac Audio + .emf<->.m64 Thermal)"]
        GUARD["OUT-05 Harding Pixel Readback + CapabilityResolutionReport"]

        CASC --> GOV --> REG --> FG
        PSO --> FG
        ROUTE --> LINK --> PGPU
        FG --> ROUTE
        FG --> SCAT --> PGPU
        FG --> EMIT --> PGPU
        PGPU --> BUS
        PGPU --> GUARD
    end

    MAT --> CASC
    PHN --> CASC
    SHEET --> CASC
```

### 5.4 Illustrative VibeScript v0.02 API Sketch (Extended)

```vibe
module cotter_autumn_atmosphere;

import "vibe:0.2/render" as render;
import "vibe:0.2/fx" as fx;
import "vibe:0.2/look" as look;
import "vibe:0.2/material" as mat;

pure fn river_sheet(ctx: Record) -> Record {
    let caps = render.capabilities(ctx);

    // Atomic group: shadow + volumetric fog degrade together if either cannot run
    let atmosphere = fx.group("cotter.atmosphere", [
        fx.pass("https://ns.civics.au/render/fx#volumetric-clouds-4d",
                { coverage: 0.42, anvil_shear: 0.18, wind_ref: "env.wind_grid" }),
        fx.pass("https://ns.civics.au/render/fx#froxel-volumetric-fog",
                { include_local_lights: true, density: 0.008 })
    ], fallback: [
        fx.pass("https://ns.civics.au/render/fx#sky-2d-domain-clouds", { coverage: 0.42 })
    ]);

    // Generalized GPU procedural instancing (integer world-quantized PCG32 seeds)
    let granite_cobbles = fx.scatter_field("cotter.bank_cobbles", {
        archetype_ref: "qualia://eco-intent/river-cobble-cluster",
        masks: { slope_max_deg: 28.0, dist_to_water_m: [0.0, 6.5], exclude_sdf: "roads.all" },
        density_per_m2: 1.8, min_spacing_m: 0.45,
        collidable: false, gi_participation: false,
        tier_density_scale: { H0: 0.15, H1: 0.35, H2: 0.6, H3: 1.0, H4: 1.0 }
    });

    // Calibrated QUDT emissive lighting (distinct from bloom-only glow)
    let campfire_embers = mat.emissive("mat.campfire_bed", {
        unit: "K", value: 1450.0, luminance_nits: 1800.0,
        role: "full_coupled", // appearance_only | direct_ltc | gi_only | full_coupled
        curve_ref: "env.combustion_intensity",
        reduced_motion_hz_cap: 1.0
    });

    // Multi-target look + style parity (Photoreal Film/Game OR Cartoon)
    let look_stack = look.stack([
        look.style({ mode: ctx.requested_style, // "photoreal" | "cartoon_cel"
                     ink_outline: ctx.requested_style == "cartoon_cel",
                     hatch_field: false }),
        look.motion_blur({ shutter_angle_deg: 180.0, clamp_reduced_motion: true }),
        look.bloom({ mode: "dual_kawase_threshold_free", strength: 0.03 }),
        look.lens_optics({ halation: 0.08, vignette: 0.12, scientific_disable: true }),
        look.color_grade({ lut: "urn:webizen:lut:cotter-autumn-32", space: "oklab" }),
        look.tonemap({ curve: "agx_punchy", scientific_override: "pbr_neutral" })
    ]);

    return fx.stylesheet(
        { scope: "realm", min_profile: "H1", caps_token: caps.digest },
        [atmosphere, granite_cobbles, campfire_embers, look_stack]
    );
}
```

### 5.5 Mandatory 6-Level Authority & Safety Precedence Cascade

| Priority (Highest Wins) | Layer | Authority & Non-Negotiable Limits |
|---|---|---|
| **1 (Unoverridable)** | **Human Safety & Epistemic Floor** | `OUT-05` Harding `< 3.0 Hz` pixel readback guard, `prefers-reduced-motion` (clamps blur, camera shake, lightning/emissive strobe), CVD Okabe-Ito palettes, `Schema 134 VIS_ONLY` standpoint gate. |
| **2** | **User / Observer Lens & Quality Override** | Active `ObserverLensMode`, scientific `Khronos PBR Neutral` toggle (disables artistic lens imperfections), user quality/power/style preference. |
| **3** | **Host Shell / Standardized Player Policy** | `AnvilHwProfile` (`H0`–`H6`) budgets, backend caps (`Vulkan`/`CUDA`/`Metal`/`DX12`/`WebGPU`/`WebGL2`), procedural instance & emissive light caps, TDR quarantine, untrusted-origin sandboxing. |
| **4** | **Construct / Realm Global Look Sheet (Scene Cartridge)** | Active Realm's `.vibe` atmosphere, clouds, fog, global colour grade LUT, default tonemapper, Realm scatter rules. |
| **5** | **Local Zone / Weather / Event Overrides** | Spatially scoped valley mist, bushfire pyrolysis plume, underwater Snell's window + lens meniscus, vehicle cockpit optics. |
| **6 (Most Restricted)** | **Asset Cartridge Scope (`.hmc` / `.10d`)** | Own `MAT5`/`MM64` slabs, local wetness/char/turgor curves, AABB-bounded scatter, `emissive_role` requests — **strictly forbidden** from mutating global post-processing, lighting authority, or safety gates. |

### 5.6 Certified WESL Effect-Node IR (`surface.wesl_graph`) — Zero-Trust Novel Effects
Built on `etalon-wgsl-forge` (`wesl_linker`, `ir`, `certify`, `layout_verifier`) + `prism` + `prism_webgl2`: bounded, pure-function WESL node vocabulary (like MaterialX / Blender shader nodes) with typed pins, **zero** storage/texture writes, **zero** unbounded loops, static instruction/register/sample budgets, per-backend caching, and automatic TDR quarantine. Because it is statically bounded, **`surface.wesl_graph` requires zero per-asset trust**. Arbitrary raw custom WGSL/WESL code is kept **strictly** as an engine/studio authoring feature (`Etalon`/`Synth`/`Poet`), keeping the standardized visitor player **100% trust-free**.

### 5.7 Schema-Driven VibeScript Parameter, Preset & Poet-Auto-UI Model
Across 40+ rendering capabilities, exposing raw shader uniforms in `.vibe` would cause author fatigue and break old cartridges whenever algorithms change. Four rules keep the authoring surface small, readable, and future-proof:

1. **Physical / Artistic Intent in `.vibe` (QUDT units) vs. Hardware/Algorithm Knobs in `Anvil H0–H6`:** Cartridges specify *what the world is* in calibrated units (`m`, `K`, `cd/m²` nits, `deg`, `0..1`, `s` via `vibescript-abi/src/qudt_units.rs`), never GPU/algorithm knobs (`froxel_dims`, `shadow_res`, `ray_spp`, cascade stagger cadence, bilateral kernel radius). Swapping DDGI → Radiance Cascades never breaks existing cartridges.
2. **Zero-Config Physical Defaults + Composable Presets (`fx.preset` / `look.tokens`):** Every parameter is optional with a calibrated physical default (`fx.pass("...#volumetric-clouds-4d", {})` works immediately). Versioned presets paired with `morphism.compose_args` collapse ~80% of authoring work to 1–3 overrides (mirroring `ui.tokens` in `hud-style.vibe`).
3. **Compact Per-Effect Surface (Typically 5–8 Parameters Each):**
   - **Volumetric Clouds (6):** `coverage`, `base_altitude_m`, `thickness_m`, `density`, `anvil_shear`, `wind_ref`
   - **Volumetric Fog (5):** `density`, `height_falloff_m`, `anisotropy_g`, `albedo`, `include_local_lights`
   - **Water / Hydrology (7):** `regime`, `flow_speed_m_s`, `clarity_m`, `cdom_tannin`, `sediment`, `wind_fetch_m`, `foam_threshold`
   - **Procedural Scatter (7):** `archetype_ref`, `density_per_m2`, `min_spacing_m`, `masks` (`slope`, `elevation`, `aspect`, `dist_to_water`, `exclude_sdf`), `scale_range`, `collidable`, `seed_salt`
   - **Emissive Lighting (6):** `unit` (`nits | K | spectral`), `value`, `color_tint`, `role` (`appearance_only | direct_ltc | gi_only | full_coupled`), `curve_ref`, `reduced_motion_hz_cap`
   - **Camera / Post-Optics (8):** `shutter_angle_deg`, `f_stop`, `focal_distance_m`, `bloom_strength`, `lut`, `grade_space`, `tonemap_curve`, `lens_imperfections`
   - **Stylized / Cartoon (5):** `mode`, `ramp_uri`, `ink_outline_px`, `outline_color`, `hatch_density`
4. **Single Schema Source of Truth (`vibescript-abi` `ParamSpec` + `.q42.yaml`):** Each capability registers one declarative schema (name, QUDT unit, type, safe min/max clamp, default, allowed Cartridge scope) driving four consumers automatically: (a) VibeScript compile/runtime fail-closed validation, (b) `vibe-lsp` autocomplete/hover docs, (c) `Poet` visual sliders/pickers writing clean `.vibe`, and (d) `etalon-wgsl-forge::layout_verifier` GPU uniform checks.

---

## 6. Local Native Processing Architecture (`Vulkan`, `CUDA`, `Metal`, `DX12`, Multi-GPU & `:4242` Bridge)

### 6.1 Verified Native Substrate on `origin/0.0.41.7`
- **`etalon-hal` + `prism`:** Native `Vulkan` (SPIR-V), `DX12` (HLSL/DXC), `Metal` (MSL), `GLES`, plus browser `WebGPU` (WGSL) and `WebGL2` (`prism_webgl2`).
- **`etalon-wgsl-forge` (`routing.rs`, `emit/*`, `wesl_linker`):** `emit_routed_shader` implements `RoutePreference::{Portable, PreferCuda, RequireCuda}` and `CudaRouteSupport`, emitting CUDA-C/PTX (`emit/cuda_c.rs`, `cuda_kernels.rs`, `nvcc.rs`), HLSL Wave / DXC SPIR-V (`hlsl_wave.rs`, `dxc.rs`, `dxc_cache.rs`), Metal MSL (`msl.rs`, `msl_kernels.rs`), Cooperative Matrix / Tensor Cores (`coopmat.rs`), and WGSL (`wgsl.rs`).
  - **Verified gap (`routing.rs:73`):** *"CUDA-C output still requires compilation and a native execution owner."* Today CUDA-C emission exists, but the native runtime execution owner + zero-copy Vulkan↔CUDA interop layer still needs to be built.
- **`qualia-core-db`:** `render/gpu/multi_gpu/{mod.rs,residency.rs,scheduler.rs}` and `render/gpu/cluster_sync/{coordinator.rs,packet.rs}` already provide multi-GPU scheduling and cluster-sync foundations for `H5`–`H6` workstations and local clusters.

### 6.2 Three Harmonized Execution Modes (`REQ-CORE-03` — One Portable Cartridge Everywhere)

| Execution Mode | Runtime Stack | Native APIs & Memory Envelope | Best Use Cases |
|---|---|---|---|
| **1. Native In-Process** | `Aether` + `Etalon` + `QualiaPortal` (`webizen-os-shell`, `Poet`, `Synth`) | Direct local `Vulkan`/`DX12`/`Metal` + native `CUDA` compute lane (`H3`–`H6`), full VRAM, hardware RT, mesh shaders / Work Graphs, CoopMat / Tensor Cores, `.etalon-pso-cache`, zero WASM/JS ceiling. | Daily native Webizen desktop, authoring in Poet/Synth, `H5`–`H6` mastering & film export. |
| **2. Connected Authorized Local Host (`:4242` Bridge)** | Browser WASM UI + user's local native Qualia daemon | Optional offload of heavy compute (`.p64` NTC decoding/inference, GPU hydraulic erosion, Ocean FFT/fluid/pyrolysis solvers, differentiable fitting, `H6` multi-subframe renders) onto local `Vulkan`/`CUDA`/`Metal`/`DX12`. Preserves 100% standalone mode when disconnected. | Rich browser UX backed by local workstation GPU muscle. |
| **3. Standalone Browser WASM** | `webizen-website` WASM | `WebGPU` primary, `WebGL2` automatic fallback (`H0`–`H3`). Runs the identical Asset & Scene Cartridges with automatic clamping & fallback chains. | Zero-install public web visitors. |

### 6.3 Dual-Lane Native Execution & Per-API Fast Paths
- **Backend-Agnostic Cartridges (Hard Rule):** Portable `.vibe` look sheets **never** branch on `"vulkan"`, `"cuda"`, `"metal"`, `"dx12"`, or `"webgl2"`. The player's Backend Router (`etalon-wgsl-forge::routing` + `Anvil` + `RenderCapabilityRegistry`) maps every pass IRI onto the best local hardware lane automatically.
- **Graphics / Render Lane (`Vulkan` / `DX12` / `Metal`):** Async compute queues, hardware ray queries (`VK_KHR_ray_query`, DXR 1.1, Metal RT), `multi_draw_indexed_indirect` / mesh shaders, `f16` & subgroup/wave ops, VRS, and native HDR Rec.2020 PQ scanout.
- **CUDA Compute Execution Owner & Zero-Copy Interop (Windows/Linux NVIDIA, `H4`–`H6`):** Implement the missing native CUDA execution owner (`routing.rs:73`) paired with **zero-copy Vulkan↔CUDA external memory & timeline-semaphore interop** (`VK_KHR_external_memory_win32`/`fd`, `VK_KHR_external_semaphore`) so CUDA/Tensor-Core workloads (`.p64` NTC decoders, ORCA/NRC neural radiance cache, combustion/MPM/erosion compute, inverse rendering, `H6` multi-subframe accumulation) operate directly on shared `FrameGraph` buffers with zero PCIe CPU readback stalls.
- **Apple Silicon Metal Unified-Memory Fast Path:** Exploit `MTLStorageModeShared` unified memory to eliminate CPU↔GPU staging copies for `etalon-sim`, `.q42` updates, and procedural scatter buffers; route compute through `emit_msl_kernel` + SIMDgroup/matrix ops; calibrate `Anvil` budgets to unified-memory envelopes.
- **Windows DX12 Native Fast Path:** Route `emit_hlsl_wave_kernel`, Shader Model 6.8 **Work Graphs** (ideal for GPU procedural tree/geometry amplification), and cached DXIL/SPIR-V (`dxc_cache`).
- **Multi-GPU `FrameGraph` Pass Affinity (`H5`–`H6`):** Wire `multi_gpu/scheduler.rs` and `cluster_sync/` directly to `FrameGraph` queue/GPU affinity tags so dual-GPU workstations can run Stage-1 4D physics, combustion, neural `.p64`, or GI path tracing on GPU 1 (CUDA or secondary Vulkan compute) while GPU 0 runs `VisBuffer`, post-optics, and display scanout.

---

## 7. Real-Time Optimization & Memory/Bandwidth Budget Architecture

### 7.1 Ten-Pillar Optimization Audit & Target Contract (`origin/0.0.41.7` Verified)

| Optimization Pillar | Verified `origin/0.0.41.7` Reality | Key Bottleneck / Gap Found | Standardized Player Target Design & `Anvil H0–H6` Scaling |
|---|---|---|---|
| **1. GPU Instancing** | `AREF`/`IOVR`/`INST` (`MAX_INSTANCE_BATCH_RECORDS = 262_144`), `instance_cull_indirect.wgsl`, `slab_cull_indirect.wgsl`, grass-only `biome_grass_gpu.rs`. | No general procedural scatter; per-slot draw loops instead of `multi_draw_indexed_indirect` (MDI); no WebGL2 chunk-instanced fallback; no instanced shadow-frustum culling. | Unified 3-stream indirect MDI compaction (`H2`–`H6`) + deterministic CPU chunk-instanced fallback (`H0`–`H1` / WebGL2), 64–80 B aligned GPU instance buffers (§3). |
| **2. Shadow Caching** | Single global `self.shadow_map_dirty` (`lighting_passes.rs:64,144`). | **Zero effective caching in living scenes:** flipped `true` every frame by any wind cohort (`render_frame_hdr.rs:66`), skinned actor (`skinning.rs:352`), or camera move. | **Static vs. Dynamic Split Shadow Caching** (cache static terrain/buildings/trees; invalidate only on sun-angle hysteresis `> Δθ` or chunk stream; composite lightweight dynamic actors/vehicles separately), **texel-snapped cascade staggering** (`C0` every frame, `C1` every 2nd, `C2–C3` every 4th–8th), and **VSM dirty-page caching** (`H3`–`H6`). |
| **3. Level of Detail (LOD)** | 4-tier `LOD0..LOD3` with 10% hysteresis (`instance_cull_indirect.wgsl`), `MSHL` v2 Cluster-DAG (`meshlet_cut.wgsl`), `impostor_section.rs`, CDLOD terrain (`cdlod_terrain.wgsl`). | Missing **Material/Shader LOD** (disabling POM, micro-detail, clearcoat, iridescence, multi-bounce SSS at distance), **Shadow-Caster LOD Bias**, **dithered LOD cross-fade** (anti-pop), and **Animation/Skinning LOD**. | Pair geometry/meshlet LOD with distance-driven Shader/Material LOD, Shadow-Caster LOD bias (`LOD1`/`LOD2` or impostor depth proxies), blue-noise dithered cross-fade, and reduced-cadence bone/skinning updates for distant actors. |
| **4. Half-Resolution Fog** *(+ Clouds, Pyro, AO, SSR)* | Coarse 3D froxel grid (`froxel_fog_dims` per `Anvil` tier); half-res AO with `bilateral_upsample_quad_weights` (`ao_quality.rs`). | **Two bugs/gaps in `froxel_composite.wgsl`:** raw trilinear sampling with **no depth-aware bilateral upsampling** (edge halos around foreground trees/silhouettes), AND `if (raw_depth >= 0.99999)` (`L48` — standard-Z assumption that breaks under `REQ-RENDER-04` Reverse-Z!). No shared half/quarter-res buffer for clouds/pyro/SSR/WebGL2 fog. | Add `ResolutionScale::{Full, Half, Quarter}` to `FrameGraph::ResourceDesc` + a shared **Joint Bilateral Depth/Normal Upsampler** (Reverse-Z safe) driving fog, 3D clouds, pyro, AO, and SSR across `H0`–`H6`. |
| **5. Frustum Culling** *(+ HZB & Meshlet Cone)* | GPU 6-plane frustum + 2-phase HZB (`instance_cull_indirect.wgsl`, `slab_cull_indirect.wgsl`); single-instance AABB shadow clip (`lighting_passes.rs`, only when `count == 1`). | No coarse hierarchical tile/chunk frustum pre-cull; no per-meshlet normal-cone backface or sub-pixel triangle culling in `meshlet_cut.wgsl`; no instanced shadow-cascade or planar-reflection frustum cull; no SIMD CPU BVH cull on WebGL2. | **3-level cull hierarchy** (Coarse Chunk → Instance Frustum+HZB → Meshlet Cone/Sub-pixel) executed independently per main camera, shadow cascade, and planar reflection view, plus SIMD CPU BVH culling on WebGL2. |
| **6. Vertex Indexing** | `.10d` `mesh_section.rs` supports `FLAG_U16_INDICES` (`<= 65_536` vertices). | **`PortalGpu` (`render_frame_hdr.rs`) binds `IndexFormat::Uint32` globally**, doubling GPU index bandwidth/VRAM for every `<= 65k` asset! Missing cook-time cache/overdraw index optimization. | Preserve **`IndexFormat::Uint16` natively on GPU** for all `<= 65k` submeshes/meshlets (50% index bandwidth cut) + mandatory cook-time (`synth qprod` / `hypermedia-production`) **vertex deduplication, Forsyth/tipsify post-transform cache, overdraw, and vertex-fetch reordering**. |
| **7. Material Variants** | `IOVR` (`OVERRIDE_FLAG_MATERIAL_VARIANT`, `OVERRIDE_FLAG_PHYSIOLOGICAL_EMF`), 512 B dynamic UBOs (`materials/mod.rs`), `missing_material_maps` pipeline toggle. | No runtime zero-duplication `IOVR` material-variant binding (sharing one resident archetype mesh across wet/dry/burnt/seasonal/colour variants); PSO explosion risk across `MAT5` + stylized flags; incomplete draw-call state sorting. | Resident archetype mesh sharing + lightweight `IOVR` material-override slots, bounded uber-shader feature masks / pipeline-library keys, and draw sorting by `(Pipeline, MaterialBindGroup, MeshBuffer)`. |
| **8. Mesh Quantization** *(Disk AND GPU-Resident)* | `.10d` `mesh_section.rs` quantizes on-disk positions to `u16 × 3` (6 B/vtx) within AABB. | **`PortalGpu` expands on upload into 6 uncompressed `f32` vertex buffers** (`vertex_buf`, `color_buf`, `normal_buf`, `tangent_buf`, `uv_buf`, `skin_morph_buf` — ~72–96 B/vtx in VRAM!). | **End-to-End GPU-Resident Quantized Vertex Layout (`~20–24 B/vtx`, 3×–4× VRAM & bandwidth cut):** `UNORM16×3` local-AABB position (`6–8 B`, dequantized via single `fma` in VS), octahedral `SNORM8×2`/`SNORM16×2` normal + tangent angle/sign (`4–8 B`), `UNORM16×2`/`f16×2` UV0 (`4 B`), `UNORM8×4` colour/weights (`4 B`). **Decision #8:** Reserve **2–4 spare attribute bits** inside the packed stride for optional per-vertex NPR `ink_crease` / `outline_suppress` weights (zero extra bytes, invisible to PBR shaders; paired with optional `IOVR` spherical-normal blend factors). |
| **9. Mesh Compression** *(Wire & Storage — **Adopted: `QMSH v2`**)* | Deterministic 16-bit position quantization + CRC-32C (`mesh_section.rs`), Deflate ZIP upgrader (`SOTA-02D`), KTX2/BasisU/Zstd textures (`SOTA-01A`). | No pure-Rust spatial/topological pre-filter or entropy codec inside `.10d`/`QBDL`; raw LZ77/Zstd alone yields only ~1.2×–1.6× on quantized arrays. | **Adopted `QMSH v2` (`QMS2`, §7.3):** 16-lane SIMD byte-delta + attribute post-filters (octahedral/quaternion/shared-exponent) + high-watermark / 16-entry FIFO triangle coding + **bounded-window pure-Rust `#![no_std]` Zstd (`windowLog <= 17`, `<= 128 KiB` scratch)** framed in **32–64 `CDAG` meshlet blocks** with **3-mode `RAW_MMAP` / `QMSH_GPU` / `QMSH_ZSTD_WIRE` split** (~2.2×–4.0× stream reduction; zero C++ Draco dep). |
| **10. Seeded Generation** | 64-bit seed in `PROC` (`procedural_synthesis.rs`), `deterministic_cell_hash` (`biome_scatter.rs`). | **Non-determinism bug:** `foliage_lod.wgsl` uses `sin(dot(...))` trig hashing (differs across NVIDIA/AMD/Intel/Apple/ANGLE). | Unified **integer-only `PCG32` / `XXHash32` / `SplitMix64` contract** across CPU (`etalon-sim`/`Synth`/`Poet`), all GPU backends (`Vulkan`/`CUDA`/`Metal`/`DX12`/`WebGPU`/`WebGL2`), and VibeScript (`fx.scatter_field`, `PROC`), hierarchically derived (`realm → tile → layer → archetype_q_hash → cell`) in canonical `f64`/fixed-point world coordinates *before* floating-origin rebase. |

### 7.2 Integration with `FrameGraph` & `Anvil H0–H6`
- `FrameGraph::ResourceDesc` carries `ResolutionScale::{Full, Half, Quarter}` so fog, 3D clouds, pyro, AO, and SSR automatically share the single Reverse-Z-safe **Joint Bilateral Upsampler** without per-pass boilerplate.
- `Anvil H0–H6` transparently governs cascade update staggering, Material/Shader LOD cutoffs, volumetric resolution scales, procedural instance caps, and shadow-caster LOD bias — **zero optimization branching required inside portable `.vibe` cartridges**.

### 7.3 Adopted `QMSH v2` (`QMS2`) Zero-Heap Codec & 3-Mode Transport/GPU Specification

> **Companion Bit-Level Spec:** Full `SectionType = 25` envelope, Byte-Range directory, 16B/24B/32B vertex layouts, 16-lane SIMD residual coding, `0x00..=0xFF` triangle opcode table, and conformance suite: [QMSH-V2-BIT-LEVEL-SPEC.md](QMSH-V2-BIT-LEVEL-SPEC.md).

**Decision #10 Resolved:** Adopt **`QMSH v2`** (`meshoptimizer`-style spatial/topological pre-filtering wrapped in bounded-window `#![no_std]` Zstd) rather than Zstd/Brotli alone over raw quantized `MeshSection` arrays. General-purpose LZ77/FSE treats low-order quantized vertex bytes and climbing triangle indices as near-noise (~1.2×–1.6×), whereas `QMSH v2` shrinks connectivity to **~5–8 bits/triangle** and overall `.10d` streams by **~2.2×–4.0×** with ~4–6 KiB of filter decoder code.

**Four Adopted Engineering Refinements:**
1. **16-Lane SIMD Linear/XOR Byte-Delta + Post-Filters as Universal Default:** Prefer `meshoptimizer` (`KHR_meshopt_compression`)-style **16-element SIMD lane byte-delta coding** over vertex-fetch-linearized arrays instead of cross-triangle parallelogram prediction (which serializes decoding along triangle traversal). Pair with post-filters: **octahedral** unit vectors (normals), **quaternion** packing (`SKL2`/tangents), and **shared-exponent** channel redistribution (`.emf` `[c0, c1, c2]`). Runs cleanly on `wasm32 simd128`, AVX2, NEON, and WGSL `@compute`. *(Reserve `Mode::ParallelogramPos16` solely as an opt-in ultra-low-bandwidth sub-mode if later justified.)*
2. **Bounded-Window Pure-Rust `#![no_std]` Zstd Over Brotli Inside `.10d`:** Pure-Rust Zstd avoids Brotli's `alloc-no-stdlib` allocator glue, cuts WASM decoder size (~25–45 KiB vs. ~70+ KiB), and decodes binary streams ~2×–4× faster for nearly identical ratio over `QMSH` residuals. Cap **`windowLog <= 17` (`<= 128 KiB` caller-provided scratch arena)** for deterministic zero-heap execution (well inside the 42 MiB `SlgArena`), with optional pre-shared Zstd dictionaries for tiny `<= 16 KiB` Semantic Token Crests. *(HTTP servers may still apply outer Brotli transparently for legacy web transit.)*
3. **`CDAG` Meshlet-Batch Framing (32–64 Meshlets per Block):** Never compress an entire `.10d` `MeshSection` as one monolithic Zstd stream (breaks zero-copy `mmap` and 4 KiB-aligned `.hmc` Byte-Range `KLOD3 → KLOD0` streaming). Batch **32–64 spatially clustered `CDAG` meshlets (~16–64 KiB uncompressed)** per independently addressable `QMS2` block.
4. **3-Mode Transport / GPU Storage Split (`codec_flags[1:0]`):**
   - `0x00` **`RAW_MMAP`**: Uncompressed 64 B-aligned quantized arrays for local NVMe zero-copy `mmap` hot cache.
   - `0x01` **`QMSH_GPU`**: `QMSH` bit-packed meshlets *without* outer Zstd (~1.7×–2.2× smaller in PCIe/VRAM; **unpackable directly on-GPU in an Etalon WGSL `@compute` meshlet-cull/amplification pass**).
   - `0x02` **`QMSH_ZSTD_WIRE`**: Full `QMSH v2` + bounded-window Zstd for `.hmc`, QDNF QUIC, and HTTP Byte-Range delivery; IO worker strips only Zstd to upload `QMSH_GPU` straight to VRAM (`H2`–`H6`) or decodes fully to `RAW_MMAP` (`H0`–`H1`/WebGL2).

**Zero-Heap `#![no_std]` Header & Decoder Contract (`32 bytes`, zero implicit padding):**

```rust
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct QmshV2BlockHeader {
    pub magic: [u8; 4],           // b"QMS2"
    pub codec_flags: u16,         // [1:0] 0=Raw, 1=QmshOnly, 2=QmshZstd; [4:2] PostFilter (Oct/Quat/Exp)
    pub vertex_stride: u16,       // Quantized target stride in bytes (e.g., 16B or 24B, multiple of 4)
    pub meshlet_count: u16,       // Typically 32..64 self-contained meshlets per Range-fetchable block
    pub window_log2: u8,          // Max Zstd window (<= 17 => max 128 KiB scratch)
    pub reserved: u8,
    pub vertex_count: u32,
    pub triangle_count: u32,
    pub compressed_vertices_len: u32,
    pub compressed_indices_len: u32,
    pub uncompressed_crc32c: u32, // Fast deterministic integrity check post-decode
}

/// Tier-1 HotZeroHeap compliant: zero Vec/Box allocations; caller supplies fixed arena slices.
pub fn decode_qmsh_v2_block(
    hdr: &QmshV2BlockHeader,
    payload: &[u8],
    zstd_scratch: &mut [u8],      // Caller-sliced arena buffer (>= (1 << hdr.window_log2) + FSE tables)
    out_vertices: &mut [u8],      // Exact length: hdr.vertex_count as usize * hdr.vertex_stride as usize
    out_triangles: &mut [u8],     // 3 bytes (u8x3 local meshlet indices) or u16x3 per triangle
) -> Result<(), QmshDecodeError>;
```

---

## 8. Amended Post-`0.0.41.7` Implementation Roadmap (`0.0.41.8` / `0.0.42.0`)

Sequenced strictly **after** `0.0.41.7` Track A and local Track B (`SOTA-11`, `13B`, `14B`, `HG-1..HG-4`) complete:

| Phase | Target Repos | Key Deliverables & Exit Verification |
|---|---|---|
| **Phase R1 — Unified FrameGraph, Slot Fixes, Reactive Mask, Half-Res Upsampler, Shadow Caching, `u16` Indices & Native Queue Metadata** | `etalon`, `qualiaDB` (`webizen-render`, `qualia-core-db`) | Reconcile `webizen-render::frame_schedule` with `etalon-render::frame_graph` (`>= 64` passes / `>= 96` resources, transient VRAM aliasing, `ResolutionScale::{Full, Half, Quarter}`, atomic `fx.group`, and **queue/affinity metadata**: `Graphics` / `AsyncCompute` / `ExternalCudaInterop` / `MultiGpuAffinity`). **Add shared Reverse-Z-safe Joint Bilateral Upsampler** (fixing `froxel_composite.wgsl:48` Reverse-Z bug + adding bilateral fog upsampling). **Preserve GPU `IndexFormat::Uint16`** for `<= 65k` submeshes. Add **Static/Dynamic Split Shadow Caching** + texel-snapped cascade staggering. **Fix `materials.rs:345` SVT-vs-emissive slot collision** (WebGPU/Native `@group(1)` SVT bind group + WebGL2 4-layer `RGBA8Unorm` `sampler2DArray` with Layer-0 shader `srgb_to_linear()` decode). Compile & wire `post_optics.wgsl`. Replace stub `temporal_reactive.wgsl` with real per-pixel reactive mask + history invalidation hooks. Add async PSO warm-up + native `.etalon-pso-cache`. Freeze Diegetic 3D UI vs. post-tonemap MSDF overlay split. Add **Deterministic Headless Stepping Mode**, native backend capability probing, unified **Integer `PCG32`/`XXHash32` Seeded-Generation + Procedural Noise & STBN Library**, and `CapabilityResolutionReport` (`ENF-08`). |
| **Phase R2 — Zero-Trust VibeScript `render.*`/`fx.*`/`look.*`/`material.*` ABI, `MAT6`, Schema/Presets, Variants & `:4242` Discovery** | `qualiaDB` (`vibescript-abi`, `vibe`, `container_10d`), `vibe-script`, `webizen-website`, `Aether` | Mirror `ui_vec_sdk.rs` in `render_fx_sdk.rs` with `fx.scatter_field`, calibrated QUDT `mat.emissive` (**locked `appearance_only` default**, `2–4` LTC cap on `H0`–`H2`, flux/solid-angle auto-demotion), `fx.group`, `fx.preset`, `look.preview_rig` (stripped when `scope == "realm"`), and `look.style` (Film/Game/Cartoon). Define **fixed binary `.10d` `MAT6` slab array** (`64 B`-aligned, `<= 4` slabs/material) + cold `CBLD` sidecar. Implement **single-source `ParamSpec`/`.q42.yaml` capability schemas** driving VibeScript validation, `vibe-lsp`, `Poet` auto-UI, and `layout_verifier` (§5.7). Add **draw-call state sorting** `(Pipeline, MaterialBindGroup, MeshBuffer)`, bounded uber-shader PSO keys, and **zero-duplication runtime `IOVR` material-variant binding**. Implement Asset vs. Scene Cartridge scoping, 6-level Authority Cascade, **backend-agnostic cartridge lint**, **`:4242` capability handshake/discovery** (live compute offload deferred to `R4`), forward/backward **version-skew rules**, **TDR auto-quarantine**, percentile-trimmed auto-exposure outlier clamping, and `prefers-reduced-motion` emissive strobe caps. Deprecate untrusted raw WGSL in `surface.shader_fill`. |
| **Phase R3a — Surface Grounding, Procedural Instancing, Quantized GPU Vertices, Emissive v1 & Stylized NPR** | `etalon`, `qualiaDB`, `hypermedia-production`, `synth` | **Mikkelsen Surface-Gradient Normals + Stochastic Hex-Tiling + Triplanar / 3-Stage Wetness upgrade** (grounding surfaces on both WebGL2 & WebGPU first). **End-to-End GPU-Resident Quantized Vertex Streams** (`~20–24 B/vtx`, incl. 2–4 spare NPR `ink_crease` / `outline_suppress` bits). **Full LOD Stack** (Material/Shader LOD, Shadow-Caster LOD bias, dithered cross-fade, Animation LOD). **3-Level Frustum/HZB/Meshlet-Cone Culling** + cook-time **vertex deduplication + Forsyth/tipsify cache + overdraw + vertex-fetch optimization**. **Generalized 2-stage GPU Procedural Instancing** (3-class physics split: `INST` landmarks, `~32–64 m` CPU active-ring integer-hash `quad_bvh64` + tombstone bitset, GPU-only micro-clutter; WebGL2 chunk cache; `R32Uint` picking). **Emissive Lighting v1 (`H0`–`H3`)** + **Stylized/Cartoon NPR passes** (canonical `.10d` + spare-bit ink hints + WebGL2 cel parity). Metal unified-memory zero-copy scatter/terrain & DX12 Wave/Vulkan subgroup optimizations. |
| **Phase R3b — 3D/4D Volumetric Clouds, Planar Reflections, Hydrology, Botanical, Weather & Optical Finishing** | `etalon`, `qualiaDB`, `synth` | **3D/4D Volumetric Clouds & Planar Reflections** (immediately consuming `R1`'s Reverse-Z Joint Bilateral Upsampler & `R3a`'s reflection-frustum culling). Plus: GPU Tree Amplification + Loop-Blinn Bézier/pendulous/glaucous optics, Multi-Cascade Ocean FFT/Boussinesq/hydraulic jumps/dispersive caustics/split lens meniscus, OIT, Physical Lens Optics (§14), overhead-depth-occluded rain/rime ice/lightning-to-`.qac` thunder, Octahedral Impostors, and **Visual ↔ `.qac` Audio / `.emf` ↔ `.m64` Thermal Bus**. *(Proves standalone browser `WebGPU`/`WebGL2` budgets unmasked by `:4242` daemon.)* |
| **Phase R4 — `QMSH v2`, VSM Caching, Native Bring-Up (`Vulkan+CUDA` → `Metal` → `DX12`), Live `:4242` Offload, Multi-GPU, Emissive v2 & WESL Sandbox** | `etalon` (`etalon-wgsl-forge`, `etalon-render`), `qualiaDB`, `hypermedia-production` | **Adopted `QMSH v2` (`QMS2`, §7.3)** (16-lane SIMD byte-delta + post-filters + FIFO triangle coding + bounded-window `#![no_std]` Zstd `<= 128 KiB` in 32–64 `CDAG` meshlet blocks + `RAW_MMAP`/`QMSH_GPU`/`QMSH_ZSTD_WIRE`). **VSM dirty-page shadow caching.** **Native bring-up order:** (1) **Vulkan + Native CUDA Execution Owner** (`routing.rs:73`, zero-copy `VK_KHR_external_memory`/timeline semaphores) → (2) **Apple Silicon Metal Unified Memory** (`MTLStorageModeShared`) → (3) **Windows DX12 SM 6.8 Work Graphs**. **Activate live `:4242` browser-to-native compute offload** (paired with `QMSH v2` + CUDA owner). **`multi_gpu/scheduler.rs` `FrameGraph` pass-affinity wiring (`H5`–`H6`).** **Emissive Lighting v2 (`H3`–`H6`)** (MegaLights/ReSTIR DI Emissive Table, Emissive Proxy BVH lifting 4k-tri WASM cap, AVSM). `VisBuffer` runtime pass; PCSS + canopy solar-disk dapple; Radiance Cascades/ORCA/SVGF/Path Guiding/BLAS-TLAS refit/Smolder; 4D orographic wind; 3D strata/jointing/vertex displacement/overhangs/horizon shadows/GPU erosion; pyrolysis char state machine/parallax ice/snow trails/glints/Schlieren; SSSS skin fallback + Marschner/ocular/cloth; PSD + GPU Cosserat/XPBD/boids; closed-loop `thermal_emf.wgsl` feedback; and **zero-trust Certified WESL Effect-Node IR (`surface.wesl_graph`)**. |
| **Phase R5 — Tier-3 4D, Astronomical, Tensor-Core/CoopMat `.p64` NTC & XR Frontiers** | `etalon`, `qualiaDB`, `hypermedia-production`, `synth` | CUDA Tensor-Core / Metal SIMDgroup / Vulkan CoopMat acceleration for `.p64` NTC decoders, ORCA/NRC, 3DGS/4DGS, differentiable/inverse rendering (`visbuffer_autodiff.wesl`), and **`H6` headless multi-GPU film export**. Plus: 4D differential I/P/B frame evaluation (`temporal_warp.wgsl`), Hamiltonian kinematics, 4D light fields/plenoptic volumes, coupled `.emf`+`.qac` FDTD/Doppler wave propagation, VSOP87/Hapke/Gaia/Aurora/airglow/halos/coronae/glory, MSDF 3D typography + HLR + hatching + NDVI/stress/epistemic lenses, VRS/VRRT, Stereo/Foveated/Fulldome/Quilt/6-DoF Frame Warp, unified hero-wavelength spectral + Stokes transport. |

---

## 9. Locked Architectural Decisions Registry (10/10 Resolved)

| # | Decision Area | Locked Choice | Key Engineering Invariant | Owning Phase |
|---|---|---|---|---|
| **1** | **Visitor Player Trust Boundary** | **Strictly 100% trust-free visitor player** (built-in IRI catalog + bounded pure `surface.wesl_graph` DAGs only; raw WGSL/WESL restricted to `Etalon`/`Synth`/`Poet` studio tooling). | Zero arbitrary storage/texture writes, acyclic, static instruction/sample caps; studio promotion graduates raw shaders to `surface.wesl_graph` or versioned built-in IRIs. | `R2`, `R4` |
| **2** | **`MAT6` / OpenPBR Slabs** | **Fixed binary `.10d` `MAT6` slab array (`64 B`-aligned)** for runtime GPU upload + optional cold `CBLD` CBOR-LD authoring/provenance sidecar. | Preserve `MAT5` (576 B) untouched; cap `<= 4` slabs/material referencing `.m64` matter indices; zero runtime CBOR-LD parsing on hot path. | `R2` |
| **3** | **Tier-1 Priority (`Phase R3`)** | **Split into `Wave R3a` → `Wave R3b`:** `R3a` (`Surface-Gradient Normals + Hex-Tiling + Wetness`, `Procedural Instancing`, `Emissive v1`, `NPR`) → `R3b` (`3D/4D Volumetric Clouds`, `Planar Reflections`, hydrology/weather). | Ground surfaces and normal blending across WebGL2 & WebGPU *before* tuning raymarched clouds and planar reflections. | `R3a`, `R3b` |
| **4** | **Asset-Scope Lighting Isolation** | **Strict Level-6 Asset-Scope isolation** (AABB-bounded local emissives/volumes only) + optional `look.preview_rig` for standalone `Poet` inspection. | Deterministically strip `look.preview_rig` whenever `scope == "realm"` is active; assets can never override Realm sun, sky, fog, exposure, or LUT. | `R2` |
| **5** | **Procedural Instancing & Physics** | **3-class semantic split:** Mode-B `INST` for persistent landmarks; `~32–64 m` CPU active-ring integer-hash `quad_bvh64` for `collidable: true` (`spacing >= 1.5 m`); GPU-only for micro-ecology. | Identical `PCG32`/`XXHash32` + quantized integer DEM/slope/exclusion sampling on CPU & GPU; compact `(layer_id, instance_seed_id)` tombstone bitset for felled/excavated items. | `R3a` |
| **6** | **Emissive Default Policy** | **Mandatory `appearance_only` default** on `.hmc` emissives; explicit opt-in required for `direct_ltc` / `gi_only` / `full_coupled`. | Enforce `2–4` LTC proxies/asset on `H0`–`H2`, flux/solid-angle auto-demotion (`L × A / d² < ε`), and `prefers-reduced-motion` / `OUT-05` strobe clamps. | `R2`, `R3a`, `R4` |
| **7** | **SVT / Emissive Binding Refactor** | **WebGPU/Native:** move SVT indirection to pass/scene `@group(1)`. **WebGL2:** pack `[BaseColor, Normal, ORM, Emissive]` into 1× 4-layer `RGBA8Unorm` `sampler2DArray`. | Eliminates `@group(2) @binding(5)` collision; collapses 4 WebGL2 samplers to 1 (fits inside 14 units); **Layer 0 MUST run explicit shader `srgb_to_linear()` decode**. | `R1` |
| **8** | **Stylized / Cartoon Ownership** | **Single canonical `.10d` geometry** + declarative `look.style` ramps + **2–4 spare quantized GPU vertex bits** for optional `ink_crease` / `outline_suppress` hints. | Zero duplicate cartoon `.10d` meshes, zero extra bytes/vertex, exact physics/picking silhouette parity; optional `IOVR` spherical-normal blend factors. | `R3a` |
| **9** | **Native Priority & `:4242` Offload** | **Order:** `Vulkan + CUDA zero-copy` → `Metal unified-memory` → `DX12 Work Graphs`. **`:4242`:** discovery/handshake in `R2`, **live compute offload in `R4`**. | `R3a`/`R3b` prove standalone browser WASM budgets honestly; `R4` pairs live offload with both the CUDA execution owner and `QMSH v2` payloads. | `R2`, `R3a`, `R4` |
| **10** | **Mesh Wire Compression** | **Adopted `QMSH v2` (`b"QMS2"`, §7.3):** 16-lane SIMD byte-delta + post-filters + 16-entry FIFO / high-watermark indices + bounded `#![no_std]` Zstd (`<= 128 KiB`). | `32–64` `CDAG` meshlet blocks for 4 KiB Byte-Range streaming; 3-mode `RAW_MMAP` / `QMSH_GPU` (WGSL `@compute` unpack) / `QMSH_ZSTD_WIRE`. | `R4` |

*(Companion bit-level specification drafted: [QMSH-V2-BIT-LEVEL-SPEC.md](QMSH-V2-BIT-LEVEL-SPEC.md).)*
