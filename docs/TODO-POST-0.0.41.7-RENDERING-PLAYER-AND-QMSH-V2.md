# Post-`0.0.41.7` To-Do & Work-Packet Register — Standardized Rendering Player, VibeScript Effects & `QMSH v2` (Track C)

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
Preserving the moral and material interests of the author (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)), human dignity, human agency, natural persons, sanctuary/selfhood, and Permissive Commons interoperability.

> **Provenance & Companion Specs:**  
> Distilled from locked planning session `338583bd-95e6-4db2-b4e1-5660282ce921` (Revision 6 — 10/10 Decisions Locked).  
> - Normative Player & VibeScript Effects Plan: [`RENDERING-PLAYER-AND-VIBESCRIPT-EFFECTS-PLAN.md`](RENDERING-PLAYER-AND-VIBESCRIPT-EFFECTS-PLAN.md)
> - Normative `QMSH v2` (`b"QMS2"`) Bit-Level Spec: [`QMSH-V2-BIT-LEVEL-SPEC.md`](QMSH-V2-BIT-LEVEL-SPEC.md)
> - Governing `0.0.41.7` Plan (Track A Cloud + Track B Local): [`IMPLEMENTATION-PLAN-0.0.41.7-SOTA.md`](IMPLEMENTATION-PLAN-0.0.41.7-SOTA.md)
> - Governing `0.0.41.7` Master Requirements Spec: [`MASTER-REQUIREMENTS-AND-SOTA-SPEC-0.0.41.7.md`](MASTER-REQUIREMENTS-AND-SOTA-SPEC-0.0.41.7.md)

---

## 0. Live Queue Status & Cloud-Safe Sequencing

These three files are added as **untracked companion documents** while the cloud agent actively commits to `origin/0.0.41.7` — zero conflict, zero tracked edits, zero push collision.

### 0.1 Snapshot Observed via Read-Only `git fetch origin 0.0.41.7` (2026-12-28)

| Track | Scope | Current Status |
|---|---|---|
| **Track A — Cloud (In Flight)** | `webizen-website` @ `cda986c` (`f825498` → `98396b1` → `a17b2ff` → `cda986c`) | **Landed:** Wave 0 (`SOTA-00`), Wave 1 (`SOTA-01A`–`01D`, `SOTA-02A`–`02D`), Wave 2 (`SOTA-03`–`05` + `REQ-CORE-07` / `ENF-13` VibeScript-for-CSS), Wave 3 `SOTA-06` (single GDA2020/AHD Cotter datum + `f64 → f32` floating origin).<br>**Still Running / Queued:** `SOTA-07`, `SOTA-08`, `SOTA-09`, `SOTA-10`, `SOTA-12`, `SOTA-13A`, `SOTA-14A`. |
| **Track B — Morning Local** | `eco-intent` (220 repos) + `poiesis` (204 repos) + live `HG-1`–`HG-4` | **Queued after Track A:** `SOTA-11`, `SOTA-13B`, `SOTA-14B`, `CP-5B`, human visual sign-off (`art_approval`). |
| **Track C — Post-`0.0.41.7` (`0.0.41.8` / `0.0.42.0`)** | **This Register:** `Phase R1`–`Phase R5` (28 packets) | **Queued strictly after `0.0.41.7` Track A + Track B close.** |

### 0.2 Post-Cloud Integration Checklist (Run Once Track A Finishes)
- [ ] Fast-forward local `0.0.41.7` branches after the cloud agent stops pushing (`git pull --ff-only`).
- [ ] Add a concise cross-reference pointer to `TODO-POST-0.0.41.7-RENDERING-PLAYER-AND-QMSH-V2.md`, `RENDERING-PLAYER-AND-VIBESCRIPT-EFFECTS-PLAN.md`, and `QMSH-V2-BIT-LEVEL-SPEC.md` inside `docs/IMPLEMENTATION-PLAN-0.0.41.7-SOTA.md` (no collision with active cloud edits).
- [ ] Re-verify `origin/0.0.41.7` shader/file line numbers touched by `SOTA-07`–`SOTA-14A` before kicking off `Phase R1`.
- [ ] Keep hardware tier vocabulary unified on **`Anvil H0–H6`** (`H6` = offline/exhibit master export, distinct from `H5` interactive workstation).

---

## 1. Ten Locked Architectural Invariants (Decisions #1–#10)

Every packet in `Phase R1`–`Phase R5` MUST enforce these locked invariants with zero regressions:

| # | Area | Locked Invariant | Primary Phase(s) |
|---|---|---|---|
| **1** | **Visitor Player Trust Boundary** | Strictly **100% trust-free** visitor player: built-in IRI capability catalog + bounded pure `surface.wesl_graph` DAGs only. Arbitrary raw WGSL/WESL stays strictly in `Etalon`/`Synth`/`Poet` studio tooling. | `R2`, `R4` |
| **2** | **`MAT6` / OpenPBR Slabs** | Fixed binary `.10d` `MAT6` slab array (`64 B`-aligned, `<= 4` slabs/material referencing `.m64` matter indices) + optional cold `CBLD` sidecar. Preserve `MAT5` (576 B) untouched. Zero runtime CBOR-LD parsing on hot path. | `R2` |
| **3** | **`Phase R3` Split** | **`R3a` → `R3b`:** ground surfaces, procedural instancing, quantized GPU vertices, Emissive v1, and NPR (`R3a`) *before* 3D/4D volumetric clouds, planar reflections, hydrology, and weather (`R3b`). | `R3a`, `R3b` |
| **4** | **Asset-Scope Lighting Isolation** | Strict Level-6 Asset-Scope AABB isolation. `look.preview_rig` is deterministically stripped whenever `scope == "realm"` is active. Assets can never override Realm sun, sky, fog, exposure, or LUT. | `R2` |
| **5** | **Procedural Instancing & Physics** | **3-class semantic split:** (1) Mode-B `INST` for persistent landmarks; (2) `~32–64 m` CPU active-ring integer-hash `quad_bvh64` + tombstone bitset for `collidable: true` (`min_spacing_m >= 1.5 m`); (3) GPU-only compute scatter for micro-ecology. | `R3a` |
| **6** | **Emissive Default Policy** | Mandatory **`appearance_only`** default on every `.hmc` emissive. Explicit opt-in for `direct_ltc` / `gi_only` / `full_coupled`, with `2–4` LTC cap/asset on `H0–H2`, flux/solid-angle auto-demotion, and `prefers-reduced-motion` / `OUT-05` strobe clamps. | `R2`, `R3a`, `R4` |
| **7** | **SVT / Emissive Binding Refactor** | **WebGPU/Native:** move SVT indirection to pass/scene `@group(1)`. **WebGL2:** pack `[BaseColor, Normal, ORM, Emissive]` into 1× 4-layer `RGBA8Unorm` `sampler2DArray` (Layer 0 MUST run explicit shader `srgb_to_linear()` decode; Layer 3 uses HDR `emissive_scale`). | `R1` |
| **8** | **Stylized / Cartoon Ownership** | **Single canonical `.10d` geometry** + declarative `look.style` ramps + **2–4 spare quantized GPU vertex bits** for `ink_crease` / `outline_suppress` hints (zero extra bytes/vertex; invisible to PBR). | `R3a` |
| **9** | **Native Bring-Up & `:4242` Offload** | Order: **`Vulkan + CUDA zero-copy` → `Metal unified-memory` → `DX12 Work Graphs`**. `:4242` discovery/handshake lands in `R2`; **live compute offload activates in `R4`**. | `R2`, `R4` |
| **10** | **`QMSH v2` (`b"QMS2"`) Codec** | `SectionType::QuantizedMeshV2 = 25`: 16-lane SIMD byte-delta + Oct/Quat/Exp post-filters + `0x00..=0xFF` FIFO/watermark triangle codec + bounded pure-Rust `#![no_std]` Zstd (`windowLog <= 17`, `<= 128 KiB` scratch) in `32–64` `CDAG` meshlet blocks + 3-mode `RAW_MMAP` / `QMSH_GPU` / `QMSH_ZSTD_WIRE`. | `R4` |

---

## 2. Track C Dependency DAG (`Phase R1`–`Phase R5`)

```mermaid
flowchart TD
    PREV["0.0.41.7 Track A (Cloud) + Track B (Local HG-1..HG-4)"]
    subgraph PR1["Phase R1: Unified FrameGraph, Slots, Reactive, Upsampler & Noise"]
        R1A["R1-A (Unified FrameGraph & Queue Metadata)"]
        R1B["R1-B (SVT/Emissive Fix & Reverse-Z Upsampler)"]
        R1C["R1-C (GPU u16 Indices & Split Shadow Cache)"]
        R1D["R1-D (post_optics, Reactive Mask, Diegetic, PSO)"]
        R1E["R1-E (Registry, Headless Step, PCG32/STBN, Shader Audit)"]
    end
    GR1["GR1: Dep + Adversarial MAJOR=0"]
    subgraph PR2["Phase R2: Zero-Trust VibeScript Effects ABI, MAT6 & :4242 Discovery"]
        R2A["R2-A (render_fx_sdk & Emissive Default Policy)"]
        R2B["R2-B (MAT6 64B Slabs & ParamSpec Schemas)"]
        R2C["R2-C (Scope Cascade, Version Skew, TDR & Exposure)"]
        R2D["R2-D (IOVR Variants, State Sort & :4242 Handshake)"]
    end
    GR2["GR2: Dep + Adversarial MAJOR=0"]
    subgraph PR3A["Phase R3a: Surfaces, Instancing, Quantized GPU, Emissive v1 & NPR"]
        R3aA["R3a-A (Surface-Grad Normals, Hex-Tile, RVT, Wetness)"]
        R3aB["R3a-B (Quantized GPU Verts & Full LOD Stack)"]
        R3aC["R3a-C (3-Level Cull & Cook-Time Cache/Overdraw Opt)"]
        R3aD["R3a-D (2-Stage Procedural Instancing & 3-Class Physics)"]
        R3aE["R3a-E (Emissive v1 LTC/DDGI/Fog & Cartoon NPR)"]
    end
    GR3A["GR3a: Dep + Adversarial MAJOR=0 + HR-1 Captures"]
    subgraph PR3B["Phase R3b: 3D/4D Clouds, Planar Refl, Hydrology, Weather & Optics"]
        R3bA["R3b-A (3D/4D Clouds & Planar Reflections)"]
        R3bB["R3b-B (GPU Tree Amplification & Impostors/Surfels)"]
        R3bC["R3b-C (Ocean FFT, Surf, Caustics & Wet Lens)"]
        R3bD["R3b-D (Weather, OIT, Lens Optics & .qac/.emf Bus)"]
    end
    GR3B["GR3b: Dep + Adversarial MAJOR=0 + HR-2 Captures"]
    subgraph PR4["Phase R4: QMSH v2, Native Bring-Up, Emissive v2 & WESL Sandbox"]
        R4A["R4-A (QMSH v2 b'QMS2' Codec, WGSL Unpack & Fuzz)"]
        R4B["R4-B (Vulkan+CUDA -> Metal -> DX12, :4242 Offload, Multi-GPU)"]
        R4C["R4-C (Emissive v2 MegaLights, VSM, VisBuffer, Radiance Cascades)"]
        R4D["R4-D (4D Wind, Geology/Erosion, Pyrolysis & thermal_emf)"]
        R4E["R4-E (SSSS/Hair/Cloth, DQS+PSD, XPBD/MPM/Boids)"]
        R4F["R4-F (Zero-Trust surface.wesl_graph & TDR Quarantine)"]
    end
    GR4["GR4: Dep + Adversarial MAJOR=0 + HR-3 Captures"]
    subgraph PR5["Phase R5: Tier-3 4D, Astro, Tensor-Core NTC & XR Frontiers"]
        R5A["R5-A (CoopMat/Tensor .p64 NTC, 3DGS/4DGS, Autodiff, H6)"]
        R5B["R5-B (4D I/P/B, Hamiltonian, Light Fields, FDTD & Stokes)"]
        R5C["R5-C (Astro/VSOP87/Aurora/Halos & Tech/Diagnostic Lenses)"]
        R5D["R5-D (VRS/VRRT, Stereo, Foveated, Warp & Fulldome/Quilt)"]
    end
    GR5["GR5 & HR-4: Final Adversarial MAJOR=0 & Human Sign-Off"]

    PREV --> R1A
    PREV --> R1B
    PREV --> R1C
    PREV --> R1D
    PREV --> R1E
    R1A --> GR1
    R1B --> GR1
    R1C --> GR1
    R1D --> GR1
    R1E --> GR1
    GR1 --> R2A
    GR1 --> R2B
    GR1 --> R2C
    GR1 --> R2D
    R2A --> GR2
    R2B --> GR2
    R2C --> GR2
    R2D --> GR2
    GR2 --> R3aA
    GR2 --> R3aB
    GR2 --> R3aC
    GR2 --> R3aD
    GR2 --> R3aE
    R3aA --> GR3A
    R3aB --> GR3A
    R3aC --> GR3A
    R3aD --> GR3A
    R3aE --> GR3A
    GR3A --> R3bA
    GR3A --> R3bB
    GR3A --> R3bC
    GR3A --> R3bD
    R3bA --> GR3B
    R3bB --> GR3B
    R3bC --> GR3B
    R3bD --> GR3B
    GR3B --> R4A
    GR3B --> R4B
    GR3B --> R4C
    GR3B --> R4D
    GR3B --> R4E
    GR3B --> R4F
    R4A --> GR4
    R4B --> GR4
    R4C --> GR4
    R4D --> GR4
    R4E --> GR4
    R4F --> GR4
    GR4 --> R5A
    GR4 --> R5B
    GR4 --> R5C
    GR4 --> R5D
    R5A --> GR5
    R5B --> GR5
    R5C --> GR5
    R5D --> GR5
```

---

## 3. Master Checkable Work-Packet To-Do Register (28 Packets)

All implementation work obeys `ENF-01`–`ENF-13`: **zero mocks, zero stubs, zero skipped WebGL2/WebGPU/Native parity, zero unexecuted claims, `< 500` LOC per new/refactored `.rs` file, `CC BY-NC-ND 4.0` headers (preserving upstream MIT/Apache-2.0 notices where required), and `#![no_std]`/`wasm32` compatibility on core crates.**

### Phase R1 — Unified FrameGraph, Slot Fixes, Reactive Mask, Upsampler, Shadow Caching, `u16` Indices & Seeded Noise (`etalon`, `qualiaDB`)

- [ ] **`R1-A` — Reconciled Unified `FrameGraph` (`etalon`, `qualiaDB`):** Reconcile `webizen-render::pipeline::frame_schedule` (`WebizenFrameScheduler`) with `etalon-render::frame_quality::frame_graph` (`>= 64` passes / `>= 96` resources, transient VRAM aliasing, topological sorting, fail-closed validation, `Anvil H0–H6` pruning, `ResolutionScale::{Full, Half, Quarter}`, atomic `fx.group` fallback transactions, and queue/affinity tags `Graphics` / `AsyncCompute` / `ExternalCudaInterop` / `MultiGpuAffinity`) to drive `PortalGpu::render_internal` directly (replacing imperative `settings.rs` toggle sprawl).
- [ ] **`R1-B` — SVT/Emissive Slot Fix & Shared Reverse-Z Joint Bilateral Upsampler (`etalon`, `qualiaDB`):** Fix `materials.rs:345-348` slot collision per Decision #7 (**WebGPU/Native:** move SVT page-table indirection & tile cache to `@group(1)` freeing `@group(2) @binding(5)` for `emissive_map`; **WebGL2:** pack `[0] BaseColor, [1] Normal, [2] ORM, [3] Emissive` into 1× 4-layer `RGBA8Unorm` `sampler2DArray` with mandatory shader `srgb_to_linear()` decode on Layer 0 and HDR `emissive_scale` on Layer 3). Implement shared **Reverse-Z-safe Joint Bilateral Depth/Normal Upsampler** and fix `froxel_composite.wgsl:48` (`raw_depth >= 0.99999` standard-Z bug) + eliminate fog silhouette halos.
- [ ] **`R1-C` — Native GPU `IndexFormat::Uint16` & Split Shadow Caching (`etalon`, `qualiaDB`):** Stop expanding `.10d` `FLAG_U16_INDICES` to `Uint32` globally in `PortalGpu` (50% index bandwidth cut for all `<= 65_536`-vertex submeshes/meshlets). Replace single global `shadow_map_dirty` with **Static vs. Dynamic Split Shadow Caching** (static terrain/buildings/trees invalidated only on sun-angle hysteresis `> Δθ` or chunk stream; dynamic actors/vehicles composited separately) plus **texel-snapped cascade staggering** (`C0` every frame, `C1` every 2nd, `C2–C3` every 4th–8th).
- [ ] **`R1-D` — `post_optics.wgsl`, Real `temporal_reactive.wgsl`, Diegetic/MSDF Split & Async PSO Cache (`etalon`, `qualiaDB`):** Compile & wire `post_optics.wgsl` (`MotionBlur` → `DOF` → `Bloom` → `AutoExposure` → `ColorGrade` → `DisplayTransform`). Replace constant stub `temporal_reactive.wgsl:26` with real per-pixel reactive masks written by water, cutout foliage, emissives, decals, particles, and diegetic quads + `reset_history`/disocclusion hooks in `RenderPatchBatch`. Enforce **Diegetic 3D UI** (`surface.diegetic_quad`, TAA-blur/bloom isolated) vs. **post-tonemap exposure-invariant MSDF overlays**. Add async PSO warm-up (`createRenderPipelineAsync` / `KHR_parallel_shader_compile`) and native `.etalon-pso-cache`.
- [ ] **`R1-E` — `RenderCapabilityRegistry`, Deterministic Headless Mode, Integer Noise/STBN & 22-Shader Audit (`etalon`, `qualiaDB`):** Build IRI-addressed `RenderCapabilityRegistry` + honest per-frame `CapabilityResolutionReport` (`ENF-08`: `requested_iri → resolved_iri | fallback_iri | pruned_reason`). Add **Deterministic Headless Frame-Stepping Mode** (locked `dt_s`, `frame_index`, Halton jitter, STBN, PCG32 seeds, ephemeris UTC, 16–64 sub-samples/frame for `Synth`/`Poet`/`qprod`/`h6-master-export`). Implement unified **Integer `PCG32` / `XXHash32` / `SplitMix64` Seeded-Generation + Procedural Noise & STBN Library** (4D Simplex/OpenSimplex2, Worley, Ridged/Billow fBm, Domain Warping, Curl, Gabor/Anisotropic, STBN — eliminating `sin(dot(...))` in `foliage_lod.wgsl`). Audit and register ABI/bind-group contracts for all **22 unwired/partially audited `etalon-render` `.wgsl` shaders** listed in §2.2 of `RENDERING-PLAYER-AND-VIBESCRIPT-EFFECTS-PLAN.md`.

### Phase R2 — Zero-Trust VibeScript Effects ABI, `MAT6`, Schemas/Presets, `IOVR` Variants & `:4242` Discovery (`qualiaDB`, `vibe-script`, `webizen-website`, `Aether`)

- [ ] **`R2-A` — `render_fx_sdk.rs` Zero-Trust Effects API & Emissive Default Policy (`qualiaDB`, `vibe-script`):** Mirror `ui_vec_sdk.rs` in `render_fx_sdk.rs` (`render.*`, `fx.*`, `look.*`, `material.*`, `fx.scatter_field`, calibrated QUDT `mat.emissive`, `fx.group`, `fx.preset`, `look.preview_rig`, `look.style` for Film/Game/Cartoon parity). Enforce Decision #6 (**locked `appearance_only` default**, `2–4` LTC cap/asset on `H0–H2`, flux/solid-angle auto-demotion) and Decision #4 (deterministically strip `look.preview_rig` when `scope == "realm"`). Add **backend-agnostic cartridge lint** (ban API branching like `"vulkan"`/`"cuda"`/`"webgl2"` inside `.vibe`). Deprecate untrusted raw WGSL in `surface.shader_fill`.
- [ ] **`R2-B` — Fixed Binary `.10d` `MAT6` Slabs & Single-Source `ParamSpec` Schemas (`qualiaDB`, `vibe-script`, `Aether`):** Add `.10d` `MAT6` slab array (`64 B`-aligned, `<= 4` slabs/material referencing `.m64` matter indices) + optional cold `CBLD` sidecar (Decision #2, preserving `MAT5` 576 B). Build single-source `ParamSpec` / `.q42.yaml` schemas (QUDT units, safe min/max clamps, defaults, allowed scope, compact 5–8 params/effect) driving (a) VibeScript validation, (b) `vibe-lsp` autocomplete/docs, (c) `Poet` auto-UI controls, and (d) `etalon-wgsl-forge::layout_verifier`.
- [ ] **`R2-C` — 6-Level Authority Cascade, Version Skew, TDR Quarantine & Exposure Guards (`qualiaDB`, `webizen-website`):** Enforce Asset Cartridge vs. Scene/Realm Cartridge scoping and the **6-Level Human-Safety-First Precedence Cascade** (`OUT-05` / `prefers-reduced-motion` / CVD / `VIS_ONLY` unoverridable at Level 1). Implement forward/backward semver **version-skew rules** (older `.hmc` auto-migrates; newer falls back cleanly to Layer-1 static truth). Add automatic **GPU TDR watchdog quarantine** isolating faulting third-party graphs, hard sandbox caps (`LUT <= 33³`, VRAM/origin, instance/emissive caps), percentile-trimmed top 2–5% outlier clamping in `auto_exposure_histogram.wgsl`, and `prefers-reduced-motion` emissive strobe caps.
- [ ] **`R2-D` — Zero-Duplication `IOVR` Variants, State Sort & `:4242` Capability Handshake (`qualiaDB`, `webizen-website`):** Wire runtime zero-duplication `IOVR` material-variant binding (sharing one resident archetype mesh across wet/dry/burnt/seasonal variants), draw-call state sorting `(Pipeline, MaterialBindGroup, MeshBuffer)`, and bounded uber-shader PSO keys. Implement **`:4242` local host capability discovery/handshake** (live compute offload activates in `R4-B` per Decision #9).

### Phase R3a — Surface Grounding, Procedural Instancing, Quantized GPU Vertices, Emissive v1 & Stylized NPR (`etalon`, `qualiaDB`, `hypermedia-production`, `synth`)

- [ ] **`R3a-A` — Terrain & Surface Grounding Upgrade (`etalon`, `qualiaDB`):** Upgrade `terrain.wgsl` existing triplanar/decal/shore base with Mikkelsen **Surface-Gradient Normals**, stochastic **hex-tiling**, Runtime Virtual Texturing (**RVT**), mesh-wide **DBuffer decals**, and **3-stage gravity wetness/puddles** across both WebGPU and WebGL2 parity.
- [ ] **`R3a-B` — End-to-End GPU-Resident Quantized Vertex Streams & Full LOD Stack (`etalon`, `qualiaDB`):** Eliminate `PortalGpu`'s 6 uncompressed `f32` vertex buffers (~72–96 B/vtx) in favor of packed GPU-resident `Compact16B` / `Standard24B` / `Skinned32B` layouts (~3×–4× VRAM/bandwidth cut; single-`fma` VS position dequant + branchless octahedral normal), reserving **2–4 spare attribute bits** for NPR `ink_crease` / `outline_suppress` (Decision #8). Add **Material/Shader LOD**, **Shadow-Caster LOD bias**, **blue-noise dithered LOD cross-fade**, and **Animation/Skinning LOD**.
- [ ] **`R3a-C` — 3-Level Cull Hierarchy & Mandatory Cook-Time Mesh Optimization (`etalon`, `qualiaDB`, `hypermedia-production`, `synth`):** Implement **3-level culling** (Coarse Chunk → Instance Frustum+HZB → Meshlet Normal-Cone & Sub-Pixel) independently per main camera, shadow cascade, and planar reflection view, plus SIMD CPU BVH culling on WebGL2. Add mandatory cook-time **vertex deduplication, Forsyth/tipsify post-transform cache, overdraw, and vertex-fetch reordering** in `synth qprod` / `hypermedia-production`.
- [ ] **`R3a-D` — Generalized 2-Stage GPU Procedural Instancing & 3-Class Physics Split (`etalon`, `qualiaDB`, `webizen-website`):** Build mask-driven GPU candidate scatter (elevation, slope, aspect, curvature, SLGA soil, moisture/water distance, road/building SDF exclusions, burn scar, canopy shade) with integer world-quantized `PCG32`/`XXHash32` seeds (*before* floating-origin rebase) and 3-stream indirect compaction (`MSHL` / `HOLO` / Impostor via MDI + WebGL2 chunk cache), bounded child-on-parent recursion (`max_depth <= 2`), shadow-frustum cull, `gi_participation` flags, `R32Uint` `(layer_id << 24 | instance_seed_id)` picking, and `Anvil H0–H6` caps (`H0:8k .. H5–H6:4M`). Implement **Decision #5 3-class physics split**: Mode-B `INST` landmarks, `~32–64 m` CPU active-ring integer-hash `quad_bvh64` + tombstone bitset for `collidable: true` (`min_spacing_m >= 1.5 m`), GPU-only micro-ecology.
- [ ] **`R3a-E` — Emissive Lighting v1 (`H0–H3`) & Stylized/Cartoon NPR Pass Set (`etalon`, `qualiaDB`):** Deliver QUDT luminance/Kelvin/spectral emissive units, GPU emission curves, submesh-to-LTC `rect`/`disk`/`tube` extraction across **WebGPU, WebGL2, and `terrain.wgsl`**, local/emissive froxel fog glow, and emissive-texture/card DDGI & reflection participation (honoring Decision #6 `appearance_only` default). Deliver full **Stylized/Cartoon NPR** parity (WebGL2 `stylized_ramp_map` cel shading, normal/depth/JFA ink outlines driven by spare vertex bits + optional `IOVR` spherical normals, object-tangent anti-swim hatching/halftone/painterly strokes) using single canonical `.10d` meshes.

### Phase R3b — 3D/4D Volumetric Clouds, Planar Reflections, Hydrology, Botanical Optics, Weather & Optical Finishing (`etalon`, `qualiaDB`, `synth`)

- [ ] **`R3b-A` — 3D/4D Volumetric Clouds & Planar Reflections (`etalon`, `qualiaDB`):** Implement Perlin-Worley raymarched 3D/4D clouds (dual-lobe Henyey-Greenstein, Beer-Powder, temporal reprojection, consuming `R1-B` half-res Reverse-Z Joint Bilateral Upsampler) and oblique-near-plane **Planar Reflections** (with wave-normal perturbation and reflection-frustum culling from `R3a-C`).
- [ ] **`R3b-B` — GPU Procedural Tree Amplification, Botanical Optics & Octahedral Impostors (`etalon`, `qualiaDB`, `synth`):** Implement Loop-Blinn quadratic Bézier leaf cutouts, isobilateral pendulous hang, heliotropism & turgor droop, epicuticular glaucous wax sheen, decorticating bark, diameter-cohort wind (`EI ∝ r⁴`), root-flare blending, and runtime view-interpolated **Octahedral Impostor & Surfel** depth/normal parallax shading with hysteresis cross-fade.
- [ ] **`R3b-C` — Hydrology Expansion (`etalon`, `qualiaDB`):** Add multi-cascade **Ocean FFT** (JONSWAP/TMA), Boussinesq plunging surf & shoreline swash with porous sand hysteresis, aerated Froude hydraulic jumps, tributary confluence sediment plumes, waterfall mist, dispersive RGB caustics, and **split wet/dry waterline camera meniscus + draining lens droplets**.
- [ ] **`R3b-D` — Dynamic Weather, OIT, Physical Lens Optics & `.qac`/`.emf` Field Bus (`etalon`, `qualiaDB`):** Add overhead-depth-occluded rain streaks/splashes/puddle ripples, blizzard spindrift, rime/glaze ice accretion with melt hysteresis, and ~30,000 K dielectric lightning + delayed `.qac` thunder (~343 m/s + terrain echo). Add **OIT** (Weighted Blended / Adaptive Voxel), **Physical Lens Optics** (starbursts, anamorphic flares, lateral/longitudinal CA, `cos⁴ θ` vignetting, halation, sensor dither/grain, Purkinje scotopic shift, ASC-CDL/OkLab, selectable ACES 2.0 / AgX / Khronos PBR Neutral — **toggleable off in Scientific mode**), and the shared **Visual ↔ `.qac` Audio / `.emf` ↔ `.m64` Thermal Field Bus**. *(Must prove standalone browser `WebGPU`/`WebGL2` budgets unmasked by `:4242`.)*

### Phase R4 — `QMSH v2`, VSM, Native Bring-Up (`Vulkan+CUDA` → `Metal` → `DX12`), Live `:4242` Offload, Multi-GPU, Emissive v2 & WESL Sandbox (`etalon`, `qualiaDB`, `hypermedia-production`, `synth`)

- [ ] **`R4-A` — Full `QMSH v2` (`b"QMS2"`, `SectionType = 25`) Codec, WGSL Unpack & Conformance Suite (`qualiaDB`, `etalon`, `hypermedia-production`, `synth`):** Implement [`QMSH-V2-BIT-LEVEL-SPEC.md`](QMSH-V2-BIT-LEVEL-SPEC.md) verbatim: 64 B `QmshV2SectionHeader`, 32 B `QmshV2BlockDirEntry` (`64 B` / `4 KiB` align, `bounds_sphere_f16` pre-fetch cull, CRC-32C), 32 B `QmshV2BlockHeader`, 16-lane SIMD Hillis-Steele byte-delta (`ZigZagByteDelta16` / `XorByteDelta16`) + `Oct`/`Quat`/`Exp` post-filters, exhaustive `0x00..=0xFF` FIFO/watermark triangle codec (`0xF8..=0xFF` fail-closed, max 3 B varint), bounded pure-Rust `#![no_std]` Zstd (`windowLog <= 17`, `<= 128 KiB` scratch + `32 KiB` FSE table bound), `32–64` `CDAG` meshlet blocks, 3-mode `RAW_MMAP` / `QMSH_GPU` (with WGSL `@compute` unpack) / `QMSH_ZSTD_WIRE` (`strip_zstd_to_qmsh_gpu()`), `qualia-seal-10d --qmsh-v2`, `assert_zero_alloc`, cross-ISA bit-identity (`scalar == wasm32 simd128 == AVX2 == NEON == WGSL`), HTTP `206` single-block Range test, and adversarial fuzz suite.
- [ ] **`R4-B` — Native Backend Bring-Up, Live `:4242` Offload & Multi-GPU `FrameGraph` (`etalon`, `qualiaDB`, `webizen-website`):** Execute in locked Decision #9 order:
  1. **Vulkan + Native CUDA Execution Owner** (`etalon-wgsl-forge::routing.rs:73`) with zero-copy `VK_KHR_external_memory_win32`/`fd` + timeline-semaphore interop.
  2. **Apple Silicon Metal Unified Memory** (`MTLStorageModeShared` zero-copy scatter/sim/`q42` updates + `emit_msl_kernel` + SIMDgroup ops).
  3. **Windows DX12 SM 6.8 Work Graphs** (`emit_hlsl_wave_kernel` + `dxc_cache` DXIL/SPIR-V).
  - Activate **live `:4242` browser-to-native compute offload** (paired with `QMSH v2` + CUDA owner). Wire `multi_gpu/scheduler.rs` and `cluster_sync/` to `FrameGraph` pass-affinity tags (`H5–H6`).
- [ ] **`R4-C` — Emissive Lighting v2, `VisBuffer`, VSM & Advanced GI (`etalon`, `qualiaDB`):** Upgrade `cluster_light.wgsl` (`128`-light cap) to **MegaLights / ReSTIR DI** over a GPU Emissive Triangle/Card Table; add dedicated **Emissive Proxy BVH / Light Tree** (lifting 4k-tri WASM DDGI cap) and **AVSM**; add **64-bit `VisBuffer`** runtime pass, **VSM dirty-page shadow caching**, PCSS + canopy solar-disk (`~0.53°`) dapple gobos, Radiance Cascades / ORCA / SVGF / path guiding (light portals) / incremental BLAS-TLAS refit / Smolder multi-scattering volumetrics.
- [ ] **`R4-D` — 4D Orographic Wind, Geology/Erosion, Fire/Pyrolysis/Ice/Snow & `thermal_emf` (`etalon`, `qualiaDB`, `hypermedia-production`):** Add Venturi ridge speedup, leeward rotor wakes, log vertical shear `u(z)`, Von Kármán/Dryden gusts, advected grass wind-waves, aeolian particulates; vertex displacement, 3D cliff overhangs/VDM, stratified bedding/jointing, orographic snow-lines & solar-aspect insolation, talus sorting, height-lerp crevices, multi-km horizon occlusion, GPU hydraulic/thermal erosion; Navier-Stokes/LBM combustion, Planck Kelvin blackbody, solid-fuel pyrolysis char state machine, spotting firebrands, Schlieren shimmer, parallax ice, deformable snow trails, sparkle glints; wire closed-loop `thermal_emf.wgsl` (`α(λ) = 1 − ρ − τ → ΔT`).
- [ ] **`R4-E` — Characters, Soft Bodies & Living Crowds (`etalon`, `qualiaDB`):** Add SSSS skin fallback (`H1–H3`) + Hybrid ReSTIR SSS (`H4–H6`), dual-lobe pore specular, ocular micro-optics, Marschner/Chiang hair/fur/plumage BSDF + GPU strand grooming, Irawan/Sadeghi woven cloth & knit, **DQS + PSD**, wired XPBD/FEM/Cosserat rods, MPM snow/mud continua, 4D Voronoi brittle fracture, GPU boids & continuum crowd fields.
- [ ] **`R4-F` — Zero-Trust Certified WESL Effect-Node IR (`surface.wesl_graph`) (`etalon`, `qualiaDB`):** Wire `etalon-wgsl-forge` (`wesl_linker`, `ir`, `certify`, `layout_verifier`) + `prism` + `prism_webgl2` to compile bounded pure node graphs (zero storage/texture writes, acyclic, static instruction/register/sample caps, per-backend cache, automatic TDR quarantine — zero per-asset trust required).

### Phase R5 — Tier-3 4D, Astronomical, Tensor-Core/CoopMat `.p64` NTC & XR Frontiers (`etalon`, `qualiaDB`, `hypermedia-production`, `synth`)

- [ ] **`R5-A` — Tensor-Core / SIMDgroup / CoopMat `.p64` NTC, 3DGS/4DGS, Autodiff & `H6` Export:** Accelerate `.p64` NTC latent material decoders, ORCA/NRC, 3DGS/4DGS splatting, differentiable/inverse rendering (`visbuffer_autodiff.wesl`), and **`H6` headless multi-GPU film export**.
- [ ] **`R5-B` — 4D Differential, Hamiltonian, Plenoptic, Wave & Stokes Transport:** Wire 4D differential I/P/B frame evaluation (`temporal_warp.wgsl`), Hamiltonian phase-space kinematics, 4D light fields / plenoptic volumes, coupled `.emf` + pressure + `.qac` FDTD/Doppler wave propagation, and unified hero-wavelength spectral + Stokes polarization transport.
- [ ] **`R5-C` — Astronomical, Atmospheric Optics & Technical/Diagnostic Lenses:** Add VSOP87/SPICE ephemeris, Hapke lunar regolith & Earthshine, Gaia PSF starfield & scintillation, 4D Aurora, mesospheric airglow, rainbows, 22° ice halos, coronae & glory; plus world-space MSDF 3D typography, `fwidth` wireframes, HLR, SDF cross-section caps + procedural hatching, JFA selection outlines, NDVI foliar health, structural stress & epistemic maturity (`epistemic.wgsl`) lenses.
- [ ] **`R5-D` — VRS/VRRT & Multi-View XR / Dome Projections:** Add Variable Rate Shading / Ray Tracing, multi-view stereo, foveated rendering, 6-DoF Asynchronous Frame Warp, and fulldome / equirectangular / plenoptic quilt projections.

---

## 4. Phase Gates & Verification Standards

| Gate | Required Automated & Adversarial Checks | Human Visual Sign-Off |
|---|---|---|
| **`GR1`** (End `R1`) | Unified `FrameGraph` tests (`>= 64` passes / `>= 96` resources), SVT+emissive dual-bind test (WebGPU `@group(1)` + WebGL2 `sampler2DArray` Layer-0 `srgb_to_linear()`), Reverse-Z fog upsample test, `u16` index binding check, split shadow cache hit-rate test, deterministic headless step reproducibility, `PCG32`/`XXHash32` cross-backend parity, **Adversarial `MAJOR = 0`**. | Automated technical gate |
| **`GR2`** (End `R2`) | `render_fx_sdk` schema validation, `MAT6` round-trip (`<= 4` slabs, `MAT5` intact), `look.preview_rig` stripped in realm scope, `appearance_only` default enforcement, 6-level cascade negative tests, version-skew downgrade test, backend-agnostic lint, `:4242` discovery mock-free handshake, **Adversarial `MAJOR = 0`**. | Automated technical gate |
| **`GR3a`** (End `R3a`) | WebGPU + WebGL2 parity for Surface-Gradient normals/hex-tiling/wetness, packed quantized vertex VRAM reduction (`>= 3×`), 3-class procedural instancing physics + tombstone bitset determinism across rebases, Emissive v1 LTC/DDGI/froxel glow, Cartoon NPR single-mesh parity, **Adversarial `MAJOR = 0`**. | **`HR-1`** (`art_approval`: WebGPU, WebGL2, mobile) |
| **`GR3b`** (End `R3b`) | Standalone browser `WebGPU`/`WebGL2` frame-budget proof (no `:4242` daemon!), 3D/4D clouds, planar reflections, Ocean FFT/swash/meniscus, rain/rime/lightning-to-`.qac` thunder, OIT, physical lens optics toggle-off in Scientific mode, **Adversarial `MAJOR = 0`**. | **`HR-2`** (`art_approval`: WebGPU, WebGL2, mobile) |
| **`GR4`** (End `R4`) | Full `QMSH v2` §8 conformance suite (`3 modes × 3 layouts × 2 deltas`, `assert_zero_alloc`, cross-ISA bit-identity, HTTP `206` Range, fuzz/negative tests), native `Vulkan+CUDA` zero-copy -> `Metal` -> `DX12` tests, live `:4242` offload, Emissive v2 MegaLights/BVH, VSM, `surface.wesl_graph` TDR quarantine, **Adversarial `MAJOR = 0`**. | **`HR-3`** (`art_approval`: Native + WebGPU + WebGL2) |
| **`GR5`** (End `R5`) | CoopMat/Tensor `.p64` NTC, `H6` headless multi-GPU reproducibility, 4D/FDTD/Stokes conservation checks, astro ephemeris/halo/aurora checks, MSDF/HLR/epistemic lenses, stereo/foveated/fulldome projection checks, **Adversarial `MAJOR = 0`**. | **`HR-4`** (`art_approval`: Final Track C release) |
