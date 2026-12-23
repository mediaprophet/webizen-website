# 01 — Adaptive Distance × Device-Capability Asset & Texture Scaling Plan

**Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0**  
**Work Packets:** `WP-01`, `WP-05`, `WP-06`, `WP-07`

---

## 1. Core Architectural Principle: `Quality = min(DeviceCeiling, ScreenSpaceDemand)`

Asset geometry (`LOD0`, `LOD1`, `LOD2`, `Impostor`) and texture resolution (`4096px` down to `64px`) must **never** be static per session or static per species:
1. **Distance / Screen-Space Demand Applies on *Every* Machine:** Even on a high-powered Native workstation or discrete desktop GPU (`Tier0` / `TierA`), a tree, building, or vehicle `180 m` away projects to `< 25` screen pixels. Loading `LOD0` geometry (`40,000` triangles) or `2048×2048` `mip 0` textures for distant objects wastes bandwidth, vertex throughput, and VRAM cache lines while causing specular/normal aliasing. Distant assets must drop to `Impostor` / `LOD2` and coarse `64×64`–`128×128` mip tails on **all** machines.
2. **Up-Close Inspection Upgrades Smoothly — Clamped Strictly to Device Capability:** When the user walks or drives up close (`d < 10 m`), geometry and texture mips progressively refine (`RequestMip`), **clamped by the hardware capability ceiling of the host device** so integrated-GPU laptops and mobile phones achieve sharp, responsive close-ups within their memory and fill-rate budgets without hanging or crashing.
3. **Symmetrical Retreat Downgrade & Eviction:** When the user moves away from a previously inspected object (`d` increases past hysteresis exit thresholds), fine mips (`mip 0`, `mip 1`) and `LOD0` slots are released back to the slab allocator so sustained open-world travel across `600 m → multi-km` corridors operates in bounded constant VRAM.

---

## 2. Five-Tier Device Capability Taxonomy & Hardware Probing (`WP-01`)

### 2.1 Fixing `probe_webgpu_adapter_bounded` (`native/world-host/src/runtime/graphics.rs`)
Currently, `probe_webgpu_adapter_bounded()` (`graphics.rs:826-908`) discards the `GPUAdapter` without inspecting `adapter.info` or `adapter.limits`, classifying every Dell laptop with an Intel UHD / Iris Xe or AMD integrated GPU (`viewport >= 1024×640`, `!is_mobile`) as workstation `TierA_DesktopWebGPU`.

**Required Probing Contract:**
1. Request WebGPU adapter and read:
   - `adapter.info.vendor`, `adapter.info.architecture`, `adapter.info.description`, and `adapter.info.isFallbackAdapter` (or `adapter.isFallbackAdapter`);
   - `adapter.features` (`texture-compression-bc`, `texture-compression-etc2`, `texture-compression-astc`, `timestamp-query`, `shader-f16`);
   - `adapter.limits` (`maxBufferSize`, `maxStorageBufferBindingSize`, `maxTextureDimension2D`, `maxColorAttachmentBytesPerSample`);
   - Host hints: `navigator.deviceMemory` (GiB, Chromium), `navigator.hardwareConcurrency`, viewport CSS dimensions, `devicePixelRatio`, and coarse-pointer media query.
2. **Classification Rules:**
   - **`isFallbackAdapter == true` (WARP / SwiftShader software GPU):** Reject WebGPU (`TierA`/`TierB`) immediately and fall back to hardware WebGL2 (`TierD_WebGL2`) or explicit `CpuFallback` rather than running full HDR/SSAO WGSL shaders on CPU emulation!
   - **Integrated Laptop/Desktop GPU Detection (`TierB_IntegratedWebGPU`):** Classify as `TierB_IntegratedWebGPU` whenever:
     - `vendor` is `"intel"` (unless discrete Arc `architecture` `"xe-hpg"` / `"xe2-hpg"` with `maxBufferSize >= 1 GiB` and `deviceMemory >= 8`), or
     - `vendor` is `"amd"` with integrated APU architectures (`"gcn-5"`, `"rdna-2"`/`"rdna-3"` iGPU strings `"radeon(tm) graphics"` / `"780m"` / `"680m"` / `"vega"`), or
     - `vendor` is `"qualcomm"` / `"arm"` / `"imagination"` on Windows-on-ARM / Chromebook laptops, or
     - `navigator.deviceMemory < 8` or `maxStorageBufferBindingSize < 256 MiB`.

### 2.2 Five-Tier Capability Ceilings

| Capability Parameter | `Tier0_Native` (Desktop Aether/Etalon dGPU) | `TierA_DiscreteWebGPU` (Desktop/Laptop dGPU, Apple M-Pro/Max) | `TierB_IntegratedWebGPU` (Dell Intel/AMD iGPU, Apple base M-air) | `TierC_MobileWebGPU` (iOS 18+ / Android WebGPU) | `TierD_WebGL2` (Legacy Desktop/Mobile WebGL2) |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Max DPR Cap** | Native (`2.0`) | `1.5` | **`1.15`** (`1.0` if `>1080p`) | **`1.0`** | **`1.0`** |
| **Max Texture Ceiling (`first_resident_mip` floor)** | `4096px` (`mip 0` of 4K) | `2048px` (`mip 0` of 2K) | **`1024px` (`mip >= 1` of 2K)** | **`512px` (`mip >= 2` of 2K)** | **`512px` (`mip >= 2` of 2K)** |
| **Preferred GPU Block Format** | `BC7` + `BC5` | `BC7` + `BC5` | **`BC7` + `BC5`** | **`ASTC 4×4` / `ETC2`+`EAC`** | **`ETC2` / `ASTC` / `BPTC`** (`RGBA8` fallback) |
| **Geometry LOD Ceiling (Close-Up `< 15 m`)** | `LOD0` + `HOLO` | `LOD0` | **`LOD0` hero (`< 12 m`) / `LOD1` bulk** | **`LOD1` (`< 10 m`) / `LOD2` bulk** | **`LOD1` hero (`< 8 m`) / `LOD2` bulk** |
| **Terrain Mesh Variant** | `lod0` + `.m64` tess | `catchment-600m-lod0` (`115k` tri) | **`catchment-600m-lod1` (`28.8k` tri)** | **`catchment-600m-lod2` (`7.2k` tri)** | **`catchment-600m-lod2` (`7.2k` tri)** |
| **Max Resident Texture VRAM Pool** | `1,536 MiB` | `384 MiB` | **`160 MiB`** | **`96 MiB`** | **`64 MiB`** |
| **Max Prototype / Instanced Draw Triangles** | `2.5M` / `15M` | `650k` / `5.0M` | **`250k` / `1.5M`** | **`140k` / `650k`** | **`90k` / `350k`** |
| **SSAO / Temporal CIE-XYZ / Water Tier** | Full / On / `Tier 2` | Full / On / `Tier 2` | **Off / Half-history / `Tier 1`** | **Off / Direct SDR / `Tier 0`** | **Off / Direct SDR / `Tier 0`** |

---

## 3. Continuous Screen-Space LOD & Texture Mip Selection Law (`WP-06`, `WP-07`)

### 3.1 Screen-Space Projected Pixel Size & Per-Instance Multi-LOD Rings (`WP-07`)
**Current Bug:** `World.scene.assets` mounts **one single `.10d` mesh per species** (chosen from the single nearest tree `min_dist_m`). If one `eucalyptus-camaldulensis` is `6 m` from the camera, all `45` trees across `300 m` render at `LOD0`—or with the current `aboveground_lod1` short-circuit (`stream/mod.rs:1018`), all `45` render untextured `LOD1`!

**Fix — Multi-Ring Sub-Allocation per Archetype:**
For every multi-instance archetype $A$ with bounding sphere radius $R_A$ (metres), compute the projected screen diameter in physical pixels for each placement $i$ at distance $d_i = \max(\lVert \mathbf{p}_i - \mathbf{c} \rVert, 0.1)$:
$$S_{\text{px}}(i) = \frac{2 R_A \cdot H_{\text{px}}}{2 d_i \tan(\text{fov}_y / 2)}$$

Assign each placement $i$ into one of four **concurrently resident** LOD buckets (`[A#lod0, A#lod1, A#lod2, A#impo]`), clamped by `DeviceTier::min_lod_index` and stabilized by a `±12%` hysteresis deadband on $S_{\text{px}}$:
- **`LOD0` (Close-up Hero Detail — Textured 3D Leaves, Bark Crevices, Full Interior/Trim):** $S_{\text{px}} \ge 220\text{ px}$ (approx. $d < 18\text{ m}$ for a $12\text{ m}$ tree; $d < 6\text{ m}$ for a $2\text{ m}$ shrub). Clamped to `LOD1` on `TierC`/`TierD` unless marked `is_focal_inspection_subject`.
- **`LOD1` (Mid-Ground Textured Cards & Simplified Branching):** $70\text{ px} \le S_{\text{px}} < 220\text{ px}$ (approx. $18\text{–}65\text{ m}$).
- **`LOD2` (Far Low-Poly Textured Cluster Crown):** $22\text{ px} \le S_{\text{px}} < 70\text{ px}$ (approx. $65\text{–}170\text{ m}$).
- **`Impostor` (Octahedral `IMPO` Billboard Card via `foliage_lod.wgsl`):** $S_{\text{px}} < 22\text{ px}$ ($d > 170\text{ m}$, `2` triangles per tree!).
- **Lazy Prototype Hydration:** If **zero** visible placements of species $A$ fall inside the `LOD0` ring ($S_{\text{px}} \ge 220\text{ px}$), `A#lod0.10d` is **not fetched over the network and not resident in GPU slabs**! Only when the user walks within range of an instance does the streamer range-fetch `lod0.10d` from `A.hmc` and hot-swap that single instance's index span from `A#lod1` to `A#lod0`.

### 3.2 Continuous Distance-Driven Texture Mip Streaming & Retreat Downgrade (`WP-06`)
Using `etalon_render::texture_codec::stream_policy::TextureStreamDemand` and the `.10d` `TXVR` `uv_texels_per_meter` metadata ($\rho_{\text{uv}}$ texels/metre at `mip 0` dimension $D_0$):

1. For each `logical_texture_id` $T$, track the **minimum camera distance $d_{\min}(T)$ across all currently visible frustum-admitted instances** referencing $T$ (with a `1.5×` distance penalty for instances outside the view frustum).
2. Compute the desired finest mip index $m^*(T)$:
   $$m_{\text{screen}}(T) = \left\lfloor \log_2\!\left( \max\!\left(1.0,\; \frac{\rho_{\text{uv}}(T) \cdot 2 d_{\min}(T) \tan(\text{fov}_y / 2)}{H_{\text{px}} \cdot \text{aniso\_bias}} \right) \right) \right\rfloor$$
   $$m^*(T) = \text{clamp}\!\big(m_{\text{screen}}(T),\; m_{\text{floor}}(\text{DeviceTier}, T),\; M_T - 1\big)$$
   where $m_{\text{floor}}$ enforces the hardware ceiling (`0` for `2048px` on `TierA`, `1` for `1024px` on `TierB` iGPU laptop, `2` for `512px` on `TierC`/`TierD` mobile, plus `+1` during fast camera motion `ProximityState::Moving` / vehicle speed `> 25 km/h` so high-speed driving never stalls on close-up `2048px` texture bursts!).
3. **Coarse-First Boot + Progressive Upgrade + Retreat Trim:**
   - **Cold Boot / First Sight (`< 200 ms`):** Always fetch the tiny **`mip 4..11` (`128×128` → `1×1`, `~12 KB`)** prefix of the `.ktx2` entry first so materials never pop in white/untextured!
   - **Approach (`m^*(T) < resident_finest_mip` for `>= 250 ms`):** Issue HTTP `206 Range` fetch for the contiguous mip prefix `0..level_end(m^*)` (or incremental mip slices `[level_start(m^*) .. level_end(resident - 1)]` cached in Cache API) and re-create the `PortalGpu` `ResidentMipWindow { first_resident_mip: m^* }` view cleanly on the next frame boundary.
   - **Retreat (`m^*(T) >= resident_finest_mip + 2` for `>= 3.0 s`, or VRAM pool `> 85%` of `TierBudget`):** Rebuild the GPU texture from the already-resident coarse mip tail (`first_resident_mip = m^*(T)`) and drop the large `mip 0..m^*-1` GPU allocation (`EvictFineMips`), immediately freeing `75%–93.75%` of that texture's VRAM!

---

## 4. Hybrid `.hmc` (`QBDL`) + `.10d` (`MAT4`/`TXVR`) Container Specification (`WP-05`)

### 4.1 Why Payloads Live in `.hmc` (`QBDL`) and Only a `32 B/slot` Seam Lives in `.10d`
- `.10d` files remain compact (`15–400 KB`), platform-independent, and atomically verified (`CRC-32C` + `SHA-256`).
- `MaterialRecord.*_texture: [u8; 32]` in `MAT4` is preserved **unchanged** as the **`logical_texture_id`** (100% backward-compatible with existing `.10d` files and `PortalGpu::ResidentTextureMap`).
- **New Optional `.10d` Section `TXVR` (`0x0412`, `32 bytes` per bound texture slot):**
  ```rust
  #[repr(C)]
  pub struct TextureVariantHintRecord {
      pub logical_id_prefix_u64: u64, // First 8 bytes of MAT4 32-byte logical_texture_id
      pub material_index: u16,
      pub slot_index: u8,             // 0=BaseColor, 1=Normal, 2=MetalRough, 3=Occlusion, 4=Emissive, 5=Ramp
      pub semantic_kind: u8,          // 0=ColorSrgb, 1=NormalRg, 2=OrmLinear, 3=AlphaMaskSrgb, 4=SingleChannelR
      pub authored_width: u16,
      pub authored_height: u16,
      pub authored_mip_count: u8,
      pub alpha_cutoff_unorm8: u8,
      pub uv_texels_per_meter: f32,   // 90th-percentile world-space UV density (px/m at mip 0)
      pub flags: u32,                 // bit 0: preserve_alpha_coverage, bit 1: tileable_detail
      pub reserved: [u8; 6],
  }
  ```

### 4.2 `.hmc` (`QBDL`) KTX2 Prefix-Range Mip Pyramids & Typed CBOR TOC
For each `logical_texture_id`, `Synth` / `hypermedia-production` (`BundleWriter`) packages **two** supercompression-free (or per-level independent) `.ktx2` files inside `.hmc` (or inside a shared `realm-materials.hmc` pack for cross-asset materials):
1. `textures/ktx2/<logical_hex>/bc.ktx2` — `BC7` (sRGB albedo/alpha, linear ORM) or `BC5` (2-channel tangent-space normal, reconstructed $n_z = \sqrt{\max(0, 1 - n_x^2 - n_y^2)}$ in WGSL). Encoded via `etalon-render::texture_codec::{block_encode_simd, gpu_block_encode}`.
2. `textures/ktx2/<logical_hex>/mobile.ktx2` — `ETC2 RGBA8` + `EAC RG11` (universal native hardware support on 100% of iOS Metal/WebGPU/WebGL2 and Android Vulkan/GLES3/WebGPU/WebGL2), with optional `astc4x4.ktx2` for flagship hero assets.

Because KTX2 §3.9 orders level payloads **smallest-to-largest (`1×1` at start of data section → `2048×2048` at end of file)**, every coarse mip tail `mip r..(M-1)` plus the 80-byte KTX2 header/DFD/level-index is a **single contiguous byte prefix `[entry.offset .. entry.offset + mip_prefix_len[r]]`!**

**Typed `.hmc` CBOR TOC Metadata (`HmcEntryCapabilityMeta`):**
```json
{
  "role": "texture_pyramid",
  "logical_texture_id": "313f959cb7a39ff93051902a3af761845a71de2d0f6a178f701078896f02185a",
  "codec_family": "bc7_srgb",
  "base_width": 2048,
  "base_height": 2048,
  "mip_count": 12,
  "mip_prefix_lengths": [5592560, 1398256, 349680, 87536, 22000, 5616],
  "mip_prefix_sha256": ["<sha_mip0..11>", "<sha_mip1..11>", "<sha_mip2..11>", "<sha_mip3..11>", "<sha_mip4..11>", "<sha_mip5..11>"]
}
```
- **Verification Invariant:** Any partial HTTP `206 Range` prefix fetched for `first_resident_mip = r` is SHA-256 verified against `mip_prefix_sha256[r]` (and structurally checked via `Ktx2Document::parse_truncated_prefix(bytes, r)`) before GPU upload—preserving end-to-end cryptographic admission at every resolution tier!

---

## 5. Implementation Seams & Verification Gates

| File / Crate | Concrete Change | Verification Gate |
| :--- | :--- | :--- |
| `etalon/crates/etalon-render/src/texture_codec/ktx2.rs` | Add `Ktx2Document::parse_mip_tail_prefix(bytes, first_resident_mip)` allowing borrowed validation of prefix-sliced KTX2 buffers where `level 0..r-1` bytes are intentionally omitted. | Unit test slicing a `2048px` 12-mip `BC7` & `ETC2` KTX2 at `r = 1, 2, 4` and asserting zero-heap mip slice extraction + rejection of tampered level bounds. |
| `qualiaDB/crates/qualia-core-db/src/render/portal_load_textures.rs` | Replace `SkippedTranscode` with `PortalTextureIngest::CompressedMips` uploading `Bc7`/`Bc5`/`Etc2`/`Eac`/`Astc` directly via `PortalGpu::upload_resident_compressed_mip_window(logical_id, window)` and zero-heap `transcode.rs` `RGBA8` fallback on legacy WebGL2 without `BPTC`. | GPU pixel test asserting identical sRGB/normal shading across `BC7` (`r=0`, `r=1`), `ETC2` (`r=2`), and `RGBA8` fallback under `logical_texture_id`. |
| `webizen-website/native/world-host/src/runtime/graphics.rs` | Upgrade `probe_webgpu_adapter_bounded` to inspect `adapter.info`, `features`, `limits`, `isFallbackAdapter`, and `deviceMemory`; emit 5-tier `DeviceTier` + compressed format support bitmask. | Automated unit + headless browser matrix verifying Intel Iris Xe / UHD → `TierB_IntegratedWebGPU`, WARP → `TierD_WebGL2`, iPhone → `TierC`/`TierD`, RTX/M-Pro → `TierA`. |
| `webizen-website/native/world-host/src/runtime/stream/` & `instances.rs` | Partition multi-instance archetypes into `[lod0, lod1, lod2, impo]` distance rings and drive `TextureStreamDemand` (`RequestMip` on approach, `EvictFineMips` on retreat). | Walk camera `200 m → 2 m → 200 m` from a River Red Gum: verify `Impostor (12 KB mip4)` → `LOD0 (2.8 MB mip0 on TierA / 700 KB mip1 on TierB / 175 KB mip2 on TierC)` → `Impostor` with VRAM returning within `5%` of baseline! |


---

## Wave-1 Execution Status (`2026-12-23`)

- **Delivered & Pushed in Wave 1:** 5-tier WebGPU `GPUAdapter` probing (`TierA` discrete vs `TierB` integrated laptop vs `TierC` mobile/WebGL2 in `graphics.rs`), `PORTAL_TEXTURE_DECODE_LIMITS = 64 MiB`, `QualiaPortal::set_max_texture_dimension` downsampling & CPU KTX2 mip-window transcode (`BC1/3/5/7`, `ETC2`, `EAC RG11`, `ASTC 4x4` via `etalon-render::texture_codec`), `QualiaPortal::evict_texture` on far-ring assets, `0.92/1.08` distance × device-ceiling hysteresis (`selection.rs`), and `.hmc` (`QBDL`) CBOR TOC `mip_prefix_lengths` + `.10d` `TXVR` (`0x0412`) codecs (`hypermedia-production` `fc1a5ac`, `synth` `cba33bb`).
- **Remaining Track-A Polish -> [Plan 11](11-WAVE2-SEAM-COMPLETION-POLISH-AND-CLI-READINESS.md) (`WP-45`, `WP-49`):** Native compressed GPU texture upload (`PortalTextureIngest::CompressedMips` avoiding `RGBA8` VRAM expansion), live `TextureStreamDemand` approach upgrade / retreat fine-mip eviction, concurrent multi-LOD `[A#lod0..A#impo]` species ring instances, and `synth upgrade-assets` PNG→KTX2 cooking.
- **External-Credential Batch -> [Plan 12](12-LOCAL-SESSION-TRACK-B-FIRST-PROMPT.md):** Pushing cooked `bc.ktx2`/`mobile.ktx2` `.hmc` bundles across `intenteco/*`, `qualia-poiesis/*`, and `humancentrichealth/*`.
