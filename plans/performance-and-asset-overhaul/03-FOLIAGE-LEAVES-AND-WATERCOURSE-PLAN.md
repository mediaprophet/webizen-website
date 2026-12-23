# 03 — Foliage Leaf & Bark Textures + Cotter River Watercourse Remediation Plan

**Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0**  
**Work Packets:** `WP-03`, `WP-08`, `WP-13`

---

## Part A: Why Tree Leaves (and Bark) Are Missing Textures & How to Fix Them (`WP-03`, `WP-08`)

### 1. Verified Four-Layer Root Cause of Untextured Leaves

Binary inspection of live `intenteco/*` botanical repositories (`eucalyptus-camaldulensis`, `acacia-pycnantha`, `banksia-integrifolia`, `eucalyptus-melliodora`, `eucalyptus-dalrympleana`, `eucalyptus-regnans`, `lomandra-longifolia`), `se-australia-catchment.q42`, `textures.rs`, and `QualiaPortal` (`0.0.41.6`) proved four compounding bugs:

1. **Bug `FOL-01` — LOD Compiler Stripped All PBR Leaf Texture Digests From Every `dist/lods/*.10d` Mesh:**
   - In `intenteco/eucalyptus-camaldulensis` and `intenteco/acacia-pycnantha`, **only** the root `dist/<species>.10d` (`12` container sections) and `dist/<species>-pbr.10d` contain the 32-byte `MAT` SHA-256 bindings to `dist/foliage-albedo.png` (`313f959c...`), `dist/foliage-normal.png` (`bdfdf4b7...`), and `dist/foliage-orm.png` (`c128b4f3...`).
   - **Every single LOD file** (`dist/lods/<species>-aboveground-lod1.10d` with `7` sections, `dist/lods/lod0.10d`, `dist/lods/lod1.10d`, and `dist/lods/lod2.10d`) was exported with **`base_color_texture == [0; 32]` (zero texture digests!)**, falling back to flat per-vertex colours.
2. **Bug `FOL-02` — `select_species_lod_asset` (`stream/mod.rs:1012-1020`) Forces Untextured `aboveground_lod1` at Every Distance (`0 m` to `300 m`):**
   ```rust
   if !is_animal_taxon(&species.taxon_uri, &species.slug) {
       if let Some(leafy) = species.aboveground_lod1.as_ref() {
           return Some(leafy); // <-- Short-circuits BEFORE `match target_lod`!
       }
   }
   ```
   - Even when the user walks `0.5 m` up to a River Red Gum or Golden Wattle on a `TierA` desktop GPU, `select_species_lod_asset` refuses to load `dist/<species>.10d` (`LOD0`) and unconditionally loads the untextured `aboveground_lod1.10d`!
   - Because `collect_10d_material_texture_refs` (`textures.rs:278`) skips `[0u8; 32]` slots, `fetch_catchment_textures` **never even downloads `dist/foliage-albedo.png`**, leaving every streamed tree and shrub across Cotter Valley with untextured solid-green leaf polygons!
3. **Bug `FOL-03` — Bark Textures Exported Only to `previews/bark-*.png` & Unbound in `MAT`, Plus Stale Hashed LOD URLs in `se-australia-catchment.q42`:**
   - Even inside root `dist/eucalyptus-camaldulensis.10d` and `dist/acacia-pycnantha.10d`, `bark-albedo.png` (`71a38dd5...`), `bark-normal.png`, and `bark-orm.png` were **never bound** to the trunk/branch submesh `MaterialRecord` and were written to `previews/bark-*.png` instead of `dist/` (where `textures.rs:339-346` only probes `foliage-*.png` and `surface-*.png`).
   - Meanwhile, `se-australia-catchment.q42` points to stale content-hashed filenames such as `eucalyptus-camaldulensis-aboveground_lod1-6d72dadb5d17.10d` and `lod0-0141fb5a63b3.10d`, whereas `intenteco/eucalyptus-camaldulensis` `HEAD` contains `668d39b7401a` and `78781f0010f5` (`HTTP 404` on hashed LOD paths!).
4. **Bug `FOL-04` — `foliage_lod.wgsl` & `sggx_microflake.wgsl` Exist in `etalon-render` (`7559e32`) But Are Unwired in `QualiaPortal`:**
   - `qualia-core-db` (`d0527ed`) has **zero** pipeline bindings to `etalon-render/src/shaders/foliage_lod.wgsl` or `sggx_microflake.wgsl` (triggering `FoliageShaderFallback` in `rdf_diagnostics.rs:438-445`). All flora renders through rigid `mesh.wgsl` without two-sided leaf subsurface transmittance, alpha-to-coverage mip preservation, or SGGX microflake canopy reflectance at grazing/distant angles.

---

### 2. Foliage Engineering Fix Plan (`WP-03`, `WP-08`)

#### Step 1 (`WP-03`, Day 1 Immediate Code Fix in `webizen-website`):
1. **Fix `select_species_lod_asset` (`native/world-host/src/runtime/stream/mod.rs:1012-1035`):**
   - Delete the unconditional `aboveground_lod1` short-circuit!
   - Route `LodLevel::Lod0` (close-up `< 28 m` on `TierA`, `< 12 m` focal trees on `TierB`) to the textured `species.primary_10d` (`dist/<species>.10d`) whenever `rhizosphere_active == false` (so close-up leaves immediately display `foliage-albedo.png`, `foliage-normal.png`, and `foliage-orm.png`!).
   - Route `LodLevel::Lod1` (`28–90 m`, or `TierB`/`TierC` mid-ground) to `lod1` / `aboveground_lod1`, and `LodLevel::Lod2` (`> 90 m` and `TierC`/`TierD` bulk) to `species.lod2`.
2. **Expand `textures::fetch_catchment_textures` Candidate Probing (`textures.rs:339-349`) & Sync `.q42` Hashes:**
   - Add `{dist_root}textures/{hex}.png`, `{dist_root}bark-{albedo,normal,orm}.png`, and `{repo_root}previews/bark-{albedo,normal,orm}.png` (transitional fallback until `WP-08` `.hmc` KTX2 repackaging completes), and rebuild `se-australia-catchment.q42` against current `intenteco/*` `HEAD` digests.

#### Step 2 (`WP-08`, `Synth` / `hypermedia-production` + `QualiaPortal` Foliage Pipeline Upgrade):
1. **Preserve Dual-Submesh PBR Materials (`Submesh 0 = Bark`, `Submesh 1 = Leaf Atlas`) Across All LODs (`LOD0`, `LOD1`, `LOD2`) + `IMPO`:**
   - Update the botanical LOD compiler in `hypermedia-production` (`botanical_anatomy` / `profile-authoring`) so:
     - **Submesh 0 (Trunk & Branches):** Binds `bark_logical_texture_id` (`albedo`, `normal`, `orm`, `OpacityMode::Opaque`) with continuous cylindrical/branch-arc UV coordinates preserved through QEM simplification across `LOD0 → LOD1 → LOD2`.
     - **Submesh 1 (Leaves / Fronds / Phyllodes):**
       - `LOD0` (`< 18–28 m`): Individual / twig-sprig leaf geometry mapped to high-detail botanical leaf atlas (`vein micro-normals`, `alpha_cutoff = 0.42`, `OpacityMode::Mask`, `double_sided = true`, `wind_animated = true`, `TXVR` `preserve_alpha_coverage = true`).
       - `LOD1` (`18–65 m`): Crossed branchlet cards (`8–16` leaves baked per card onto a clean `[0,1]^2` UV atlas) **retaining the exact `MAT4` `OpacityMode::Mask` leaf card KTX2 pyramid** so mid-distance canopies keep lacy eucalyptus/wattle silhouettes rather than solid blocks!
       - `LOD2` (`65–170 m`): Macro crown cluster shells with SGGX normal/alpha card KTX2 pyramid.
       - `IMPO` (`> 170 m`): `8×8` hemi-octahedral `ImpostorSectionV2` (`albedo+alpha` + `octahedral_normal+depth` compressed `BC7`/`ETC2` planes).
2. **Alpha-Coverage-Preserving KTX2 Mip Generation (`etalon-render/src/texture_mips.rs` + `texture_precomputed/`):**
   - Naive box-filter mip downsampling causes alpha-tested leaves (`alpha < cutoff`) to vanish and thin out at `50–150 m`! Enable `etalon-render`'s existing `AlphaCoverageDiagnostics` coverage-preserving alpha rescaling when generating KTX2 mip levels `1..11` for `OpacityMode::Mask` leaf textures so canopy density remains visually constant from `2 m` to `170 m` across `2048px`, `1024px`, and `512px` device tiers.
3. **Wire `foliage_lod.wgsl` + `sggx_microflake.wgsl` Into `QualiaPortal` (`qualia-core-db`):**
   - Dispatch submeshes flagged `material.wind_animated == true && material.opacity_mode == OpacityMode::Mask` (and `IMPO` sections) through `foliage_lod.wgsl` + `sggx_microflake.wgsl`:
     - Dual-lobe leaf Beer-Lambert subsurface transmission (`backlit warm chlorophyll glow` from `M64HoloRecord.spectral_spd_base` / `subsurface_roughness`);
     - Multi-frequency modal wind sway driven by `M64HoloRecord.natural_freq_omega` (trunk primary mode + branch secondary mode + leaf flutter) scaled down cleanly on `TierC`/`TierD`;
     - Smooth dithered Blue-Noise screen-door cross-fade (`4 m` transition band) between `LOD0 ↔ LOD1 ↔ LOD2 ↔ Impostor`.

---

## Part B: Cotter River Watercourse Complete Remediation (`WP-13`)

### 1. Summary of All 8 Verified Watercourse Defects (`RIV-01..08`)
1. **`RIV-01` (`72%` Dry Riverbed):** `lush-woodland-water.hmc` spans only `z ∈ [-85, +85] m` (`170 m`) inside a `600 m` (`z ∈ [-300, +300] m`) terrain valley while `stream/mod.rs:2122` suppresses `catchment-600m-water.10d`, leaving razor-sharp horizontal water cutoffs at `z = ±85 m` and a dry dirt trench through Community Grounds (`z = +148 m`, `/p/cotter-corridor/river-pontoon/`).
2. **`RIV-02` (`42.4%` Coarse Triangle Deletion Sawtooth):** `runtime.rs::apply_scene_water` shifts `y` to `0.60 m` and deletes `651 / 1,536` whole `3–5.5 m` triangles (`|x - river_x(z)| > 8.5 m` or camp `r < 22 m`) without clipping vertices, leaving jagged sawtooth teeth and dry gaps along both banks.
3. **`RIV-03` (Fake Bridge-Pier Whitewater Bow-Foam on Sawtooth Edges):** `WaterGpu::replace_geometry` computes `shore_distance` from open mesh edges; the 45° sawtooth cuts satisfy `abs(dot(flow_dir, bound_n)) > 0.45` in `water.wgsl:812-846`, painting bright white boulder/pier bow-waves along empty sawtooth edges!
4. **`RIV-04` (Sideways Flow Across S-Bends):** `water.wgsl:784` uses a single global `flowAngleRad = 1.111` (`63.6°`) across an S-meandering river, making ripples and foam flow sideways through the banks.
5. **`RIV-05` (Misaligned Analytical Boils):** `hydrology.q42` obstacles (`crownY ≈ 0.94–1.08 m`) were authored for `y = 0.94 m`, spawning boils over empty water instead of matching 3D boulders.
6. **`RIV-06` (Space-Orbit Return Flood):** `set_space_water_hidden(w, false)` (`runtime.rs:448`) uploads raw unclipped `y = 0.94 m` water, bypassing `apply_scene_water`.
7. **`RIV-07` (`2.10 MB` = `97.2%` Unused `.emf` + Unscaled `Cinematic` Shader):** `fields/water-optics.emf` (`2,102,424 B`) only contributes 2 metadata floats while eating `2.10 MB` of boot bandwidth & WASM RAM, and `qualityTier = 2` (`~120+` transcendentals/pixel + 2 full-screen texture copies) runs unscaled on iGPU laptops and phones.
8. **`RIV-08` (`cotter-bend-river-pbr.10d` `SKL2` Refusal — see [Plan 07](07-ANIMATION-WILDLIFE-AUDIO-AND-FRAME-LOOP.md)):** Direct binary inspection confirmed `cotter-bend-river-pbr.10d` embeds `SectionType::SkeletalAnimation = 16` (`288 B`) with magic `b"SKL2\x02\x00"`, which `SceneMeshAccum::append_asset_10d` (`qualiaDB` `scene_mesh.rs:152-158`) rejects via its `SKL1`-only parser (`assets_refused += 1`) whenever admitted through the scene-mesh path!

---

### 2. Watercourse Engineering Fix Architecture (`WP-13`)

```mermaid
flowchart LR
    M64["Rebuilt catchment-600m.m64 (Mode 0x02): surface_elevation_mm + surface_fluid_depth_mm + fluid_velocity_xy"] --> Ribbon["Synth Spline-Ribbon River Generator (z = -305..+305 m)"]
    Ribbon --> Skirt["Bank vertices extend +0.8 m laterally UNDER terrain banks -> natural depth-buffer shoreline (0 deleted triangles!)"]
    Ribbon --> Attrs["Per-vertex attributes: tangent (flow_x, flow_z), true signed shore_dist_m, local_depth_m"]
    Attrs --> HMC["cotter-bend-river.hmc (~45 KB web slice; 2.1 MB .emf lazy-gated via inline_envelope scalars)"]
    HMC --> WGSL["water.wgsl: TierA=Cinematic(2), TierB_iGPU=Balanced(1), TierC/D=Fast(0, no full-screen copies)"]
```

1. **Generate a Continuous `610 m` (`z ∈ [-305, +305] m`) Channel-Conforming Spline-Ribbon Mesh (`cotter-bend-river`):**
   - Derive the water surface ribbon directly from the authoritative `catchment-600m.m64` / terrain DEM thalweg centreline $(x_c(z), y_{\text{bed}}(z))$ with downstream hydraulic grade $y_{\text{water}}(z)$ decreasing monotonically from upstream riffles to downstream pools (zero uphill water, zero terrain bed protrusion `RiverTerrainOcclusion == 0`).
   - **Tucked Bank Skirts (Eliminates `apply_scene_water` Triangle Deletion Entirely):** Discretize `16` cross-channel subdivisions (`~1.1 m` spacing) along `z ∈ [-305, +305] m` (`~4,800` triangles, `~110 KB` `.10d`, plus a `1,200`-triangle `LOD1` for `TierC`/`TierD`). Extend the left and right outer ribbon edges `0.8 m` laterally *underneath* the rising terrain riverbanks where $y_{\text{terrain}} > y_{\text{water}} + 0.15\text{ m}$. The hardware depth buffer clips the shoreline smoothly against the actual 3D terrain contour with **zero open-water sawtooth teeth**—allowing `apply_scene_water`'s triangle-deletion hack (`runtime.rs:383-422`) to be deleted completely!
2. **Per-Vertex Channel-Tangent Flow Vectors & True Bank Distance (`WaterGpu` + `water.wgsl`):**
   - Bake per-vertex `(flow_dir_x, flow_dir_z, flow_speed_mps, true_bank_shore_dist_m)` into the water vertex stream (sampled from `M64StrataColumnRecord.fluid_velocity_xy` and exact Euclidean distance to the wet/dry `y_terrain == y_water` contour—**never** open-mesh boundary edges at `z = ±305 m`!).
   - Update `water.wgsl` (`etalon-render/src/shaders/water.wgsl:784-847`) to advect Gerstner waves, capillary normals, caustics, and foam streaks along interpolated per-pixel `v_flow_vec`, and trigger `cutout_bow_tilt` / `cutout_foam` **strictly** around true in-stream 3D boulder/pontoon obstacles (`obstacle_sdf < 0.8 m`), eliminating false bank bow-waves.
3. **Align 3D River Boulders, Pontoon Wake & Space-Return Path:**
   - Extract actual submerged/emergent rock positions & radii from `cotter-bend-roads.10d` / `river-pontoon` into `hydrology.q42` at the exact local water surface elevation $y_{\text{water}}(z)$.
   - Fix `set_space_water_hidden(w, false)` (`runtime.rs:448-452`) to restore the active calibrated water surface rather than raw uncalibrated bytes.
4. **Cut Boot Water Download by `98%` (`2.16 MB → ~45 KB`) & Scale `water.wgsl` by `DeviceTier`:**
   - Inline `epsilon_relative = 78.4` and `conductivity_s_per_m = 0.012` in `.hmc` `EmfField.inline_envelope` / `hydrology.q42` and stop fetching `fields/water-optics.emf` (`2.10 MB`) on web boot (dropping `World.scene.water.hydrology.optics_emf_raw`).
   - Bind `water.wgsl` `qualityTier` dynamically to `DeviceTier` & `PlenumQualityGovernor`:
     - `Tier 2 (Cinematic)` — `Tier0_Native` & `TierA_DiscreteWebGPU`: full spectral refraction (`water_opaque_copy` + `water_scene_depth`), dual-cascade caustics, analytical obstacle vortex streets.
     - `Tier 1 (Balanced)` — `TierB_IntegratedWebGPU` (Dell iGPU laptop): depth-based Beer-Lambert absorption + Fresnel sky reflection + 2-octave flow-advected normal KTX2 (`1024px BC5`) + shoreline foam (`55%` fewer ALU ops).
     - `Tier 0 (Mobile Fast)` — `TierC_MobileWebGPU` & `TierD_WebGL2`: single-pass alpha-blended Beer-Lambert depth tint + 1-octave flow normal (`512px EAC RG11`) + bank foam, **skipping both full-screen `water_opaque_copy` and `water_scene_depth` texture copies**!


---

## Wave-1 Execution Status (`2026-12-23`)

- **Delivered & Pushed in Wave 1:** Fixed `FOL-01` in `select_species_lod_asset_excluding` (`stream/mod.rs`) so close-up hero trees load canonical textured `<species>.10d` (`foliage-albedo.png`), added sRGB-linear alpha-coverage mip pyramid generation (`etalon` `b147359` `generate_rgba8_mip_chain_alpha_coverage`), fixed flora LOD decimation/aggregation to preserve dual-submesh bark + foliage texture digests (`hypermedia-production` `fc1a5ac` `flora_lod_textures.rs`), admitted `SKL2` without mesh refusal (`qualiaDB` `0e6d75ca`), scaled water quality by `DeviceTier` (`0/1/2`), extracted `.hmc` TOC `inline_envelope` (`78.4` / `0.012`) skipping `2.10 MB` `water-optics.emf` downloads, and implemented the `610 m` spline-ribbon Cotter River generator (`cotter_watercourse.rs`).
- **Remaining Track-A Polish -> [Plan 11](11-WAVE2-SEAM-COMPLETION-POLISH-AND-CLI-READINESS.md) (`WP-40`, `WP-46`, `WP-49`):** Fix `RIV-06` `set_space_water_hidden(w, false)` space-return water level (`runtime.rs:448`), decode per-vertex channel-tangent flow in `water.wgsl`, wire `FoliageLodPipelineGpu` (`foliage_lod.wgsl` + `sggx_microflake.wgsl`), and expose `synth build-cotter-watercourse` & `preserve_flora_lod_textures_10d` CLI entrypoints.
- **External-Credential Batch -> [Plan 12](12-LOCAL-SESSION-TRACK-B-FIRST-PROMPT.md):** Pushing regenerated `lush-woodland-water.hmc` to `intenteco/cotter-bend-river` and re-bound textured flora LODs to 63 `intenteco/*` repositories.
