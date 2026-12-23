# 02 — Runtime Streaming, Laptop Hang Elimination, Mobile RAM & CDN Plan

**Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0**  
**Work Packets:** `WP-02`, `WP-04`, `WP-09`, `WP-10`, `WP-11`

---

## 1. Root-Cause Recap of Browser Hangs & Mobile Tab Crashes

1. **`O(K × N)` Monolithic Main-Thread World Rebuilds (`qualia-core-db` `portal/mod.rs:1906-1958, 2403-2445`):** `QualiaPortal::load_scene_assets` has no incremental mesh slot upload. Mounting a single `.10d` asset re-copies **all `N` resident `.10d` buffers** across the JS/WASM boundary (`Vec<u8> → Uint8Array → Vec<u8>`), re-runs whole-file CRC-32C + vertex dequantization on the entire valley (`115,200`-triangle terrain + roads + vehicles + trees + buildings), **unconditionally runs `CpuBodyMesh::decimate` on the CPU even when WebGPU succeeded (`line 2420`)**, and allocates brand-new monolithic GPU buffers.
2. **Triple-Loop Boot Storm (`hmc_zone_loader.rs:1361, 1499-1518`, `dynamic_world.rs:1039`):** Default campsite spawn `(-20, 28)` is `139.9 m` from `CG_TERRACE_ANCHOR (52, 148)` (`<= 245.0 m` trigger), causing `run_ewm_tile_job`, `spawn_catchment_streaming_loop`, and `spawn_community_grounds_hmc_streamer` to collide at boot. `mount_10d_into_world` sets `window.__webizenStreamCmd = "force_tick"` **after every single leaf `.hmc` kit**, triggering `15–25+` full-world rebuilds back-to-back!
3. **Unwired Dynamic Frame-Time Governor (`play.rs:2406`, `boot.rs:323`):** `enable_ssao` checks `!is_mobile` (forcing full-res SSAO onto every laptop), while `PlenumQualityGovernor::record_frame_ms` is never called outside `play_mode` wildlife ticks and never modulates DPR, SSAO, CIE-XYZ temporal resolve, shadows, or `water.wgsl` `qualityTier`.
4. **4× WASM Linear-Memory Duplication & `.hmc` Over-Fetching (`hmc_zone_loader.rs:408-524`):** `plan_selective_hmc_fetches` downloads `Holo10d` + `Lod0` + `Lod1` + `Lod2` + `Primary10d` + `<= 6 MiB` `.emf` + `.m64` + `.qac` per `.hmc`, while identical `.10d` bytes remain cloned in `FIRST_PAINT_VERIFIED_CACHE`, `verified_cache`, `HMC_PACKAGE_CACHE`, and `CpuBodyMesh`.
5. **Unoptimized `25.13 MB` WASM + `max-age=0` + `183 MB` `_site` Bloat + Cross-Origin `raw.githubusercontent.com` `Range` Preflights (`Cargo.toml:80`, `build_pages.py:33-50`, `stream/mod.rs:461`).**

---

## 2. Immediate Main-Thread & GPU Stabilization (`WP-02`, `WP-04`)

### 2.1 Eliminate `force_tick` Storms & Yield Across Frame Boundaries (`WP-02`)
1. **Batch Wave Admission in `hmc_zone_loader.rs` (`lines 1499–1518`):**
   - Remove the `window.__webizenStreamCmd = "force_tick"` write from `mount_10d_into_world` (`dynamic_world.rs:1039`) when called inside multi-asset batch loaders.
   - Instead, admit all verified `.10d` kits in a distance ring into a pending staging queue and set a **debounced `dirty_since_ms` timestamp** (`500 ms` coalescing window, or immediate flush once all in-flight wave promises settle). This cuts boot GPU rebuilds from **`15–25+` down to `2` (`first_paint` + `coalesced_ring_1`)** even before `WP-09` lands!
2. **Skip `CpuBodyMesh::decimate` Whenever Hardware GPU Is Active (`qualia-core-db` `portal/mod.rs:2420`):**
   - Guard `CpuBodyMesh::from_accum` / `CpuBodyMesh::decimate` behind `if !self.has_hardware_gpu()` (`TierC_CpuFallback` only). Hardware WebGPU and WebGL2 sessions must allocate **0 bytes** and spend **0 ms** on software rasterizer decimation meshes.
3. **Time-Sliced Texture Decode/Upload Budget (`stream/mod.rs:2671-2678`, `textures.rs:42-70`):**
   - Never decode/upload more than **one texture (or `4 ms` wall-clock budget) per animation frame** during background streaming; drop the `RefCell` borrow and `await next_animation_frame()` between textures so user input and `60 fps` camera motion remain silky smooth.
4. **Always-On Frame-Loop `PlenumQualityGovernor` (`runtime.rs:1325-1340`):**
   - Move `quality_governor.record_frame_ms(raf_interval_ms)` into `runtime.rs::frame` so it protects **all** modes (reading overlay, orbit inspection, walking, driving, space camp).
   - Map `quality_governor` step-down rungs directly to `QualiaPortal` pipeline toggles with hysteresis (`>= 45` slow frames `> 22 ms` to step down; `>= 180` fast frames `< 12 ms` to step up, never exceeding `DeviceTier` ceiling):
     - **Rung 4 (`q = 1.0`, `TierA` default):** `DPR = 1.5`, `SSAO = on`, `Temporal CIE-XYZ = on`, `Dual Shadows = on`, `Water = Tier 2`.
     - **Rung 3 (`q = 0.80`):** `SSAO = off`, `Water = Tier 1` (eliminates 2 full-screen passes).
     - **Rung 2 (`q = 0.60`, `TierB` iGPU initial ceiling):** `DPR = 1.0`, `Single Shadow Cascade`, `Flora cull scalar = 0.65`.
     - **Rung 1 (`q = 0.35`, `TierC`/`TierD` emergency floor):** `Temporal History = off (Direct SDR)`, `Water = Tier 0` (no `water_opaque_copy` / `water_scene_depth` screen copies!), `Flora cull scalar = 0.40`.
5. **Zero-Cost Production Diagnostics (`runtime.rs:1341-1457`, `rdf_diagnostics.rs:722`):**
   - Update only the lightweight `#native-asset-pill-label` text (throttled to `4 Hz` while `pending > 0`, `0 Hz` once `ready`).
   - Run `tl.to_n3()`, `<script id="qualia-diagnostic-timeline">` DOM writes, `#native-asset-drawer` innerHTML rebuilds, and the 4 `JSON.stringify`/`serde_json` receipt round-trips **only** when the asset drawer is open (`!drawer.has_attribute("hidden")`) or `?diag=1` / `window.__webizenEnableDiagnostics === true` is set.

### 2.2 Selective Single-LOD `.hmc` Fetching, WASM Size Shrink & HTTP Caching (`WP-04`)
1. **Strict Single-Representation `.hmc` Range Plan (`hmc_zone_loader.rs:408-524`):**
   - Pass `(device_tier, backend_formats, camera_dist_m, active_instruments_mask)` into `plan_selective_hmc_fetches`.
   - Select **at most ONE** geometry entry (`Impostor` or `Lod2` or `Lod1` or `Lod0`) + matching texture mip-tail prefixes + compact runtime `actuation.vbc` / `place.q42`.
   - **Never** fetch `.emf`, `.m64` (`Mode 0x04`/`0x05`), or `.qac` during visual scene streaming unless the corresponding multispectral standpoint, physics/anatomy tool, or spatial audio trigger requests it!
   - **HTTP `200` Full-Body Amplification Guard (`hmc_zone_loader.rs:618`):** In `fetch_byte_range`, inspect `resp.status()` and `Content-Length` *before* awaiting `resp.array_buffer()`. If a server ignores `Range` and returns `HTTP 200` for an archive `> 512 KB`, fetch the archive **at most once** per URL (coalesced via an in-flight `Promise` map) rather than re-downloading the full multi-megabyte `.hmc` 12 times for 12 TOC slices!
2. **Shrink `webizen_world_bg.wasm` from `25.13 MB` to `~13–16 MB` (`native/world-host/Cargo.toml`):**
   - Enable `wasm-opt = ["-Oz", "--enable-bulk-memory", "--enable-nontrapping-float-to-int", "--strip-debug", "--strip-producers"]` in `[package.metadata.wasm-pack.profile.release]`.
   - Audit optional non-web crates pulled into `qualia-core-db`'s `portal` feature so server/CLI-only tables are excluded on `wasm32`, regaining comfortable headroom under Cloudflare's `25 MiB` static file limit.
3. **Prune `_site` Bundle (`252 MB → ~45 MB`) & Enable Immutable Caching (`tooling/build_pages.py`):**
   - Remove `("evidence", "evidence")` (`128 MB`), `("migration", "migration")` (`53 MB`), and `("plans", "plans")` (`2.5 MB`) from `MOUNT_DIRS` in production builds (`WEBIZEN_INCLUDE_DEV_MOUNTS=1` opt-in for local review servers only).
   - Replace global `Cache-Control: public, max-age=0, must-revalidate` with:
     - `/index.html`, `/*/*.html`, `/publication/current.json`, `/publication/world.q42`: `public, max-age=60, stale-while-revalidate=300`
     - `/pkg/native-world/*.wasm`, `/pkg/native-world/*.js` (append `?v=<git_sha>` in `rewrite_html`), `/*.10d`, `/*.hmc`, `/*.ktx2`, `/publication/generated/world-*.q42`: `public, max-age=31536000, immutable`

---

## 3. Incremental GPU Geometry Slab Streaming & Zero-Copy WASM Memory (`WP-09`)

### 3.1 Sub-Allocated `PortalGpu` Mesh Slab Arena (`qualia-core-db` + `etalon-render/src/mesh_slab/`)
Notice `etalon/crates/etalon-render/src/mesh_slab/` (`mod.rs`, `range.rs`, `residency.rs`) **already implements range-allocated GPU mesh slab primitives**! Wire `PortalGpu` onto `mesh_slab` with two persistent sub-allocated GPU buffers (`vertex_slab_buffer`, `index_slab_buffer`) sized by `DeviceTier` (`16 MiB` on `TierC`/`TierD`, `48 MiB` on `TierB`, `128 MiB` on `TierA`):

```mermaid
flowchart LR
    Fetch["Web Worker / Async Fetch: Single .10d (e.g. 180 KB)"] --> Verify["SHA-256 + CRC-32C + Decode Vertices/Indices (Single Scratch Buffer)"]
    Verify --> Slab["PortalGpu::mount_organ_slot(asset_id, vertices, indices, materials)"]
    Slab --> Write["queue.write_buffer() ONLY delta bytes into free MeshSlab range (< 0.4 ms!)"]
    Write --> Drop["Drop raw .10d Vec<u8> immediately from WASM RAM!"]
    Evict["PortalGpu::unmount_organ_slot(asset_id)"] --> Free["Coalesce free range in MeshSlab residency ledger (0 buffer reallocations)"]
```

- **Complexity Reduction:** Mounting 1 kit drops from **`O(N_total_world_triangles)` (`~120–450 ms` main-thread stall)** to **`O(N_kit_triangles)` (`< 0.5 ms` `queue.write_buffer`)**.
- **Single-Copy WASM Heap Lifecycle:** Delete `FIRST_PAINT_VERIFIED_CACHE` (`stream/mod.rs:47`), raw-byte retention in `verified_cache` (`stream/mod.rs:1951`), and `HMC_PACKAGE_CACHE` raw `.10d` `Vec<u8>` fields (`hmc_zone_loader.rs:183`). Once `mount_organ_slot` writes vertices/indices to `PortalGpu`, WASM holds **only** a `128-byte` `ResidentSlotHandle` (bounding box, triangle count, `logical_texture_ids`, slab byte range). The browser's disk-backed `Cache` API (`cache_put`) handles zero-network re-reads if an evicted zone is revisited later—cutting peak WASM linear memory on mobile by **`60%–75%`**.

---

## 4. First-Party Content-Addressed Asset CDN on Cloudflare R2 (`WP-10`, `WP-11`)

1. **Replace Cross-Origin `raw.githubusercontent.com` Priority (`stream/mod.rs:460-462`):**
   - Publish all verified `/intenteco/<slug>/dist/*`, `/poiesis/<slug>/dist/*`, and `/humancentrichealth/<slug>/dist/*` `.hmc`, `.10d`, `.ktx2`, `.m64`, and `.q42` artifacts into a content-addressed Cloudflare R2 bucket mounted at **`https://assets.webizen.au/`** (or same-origin `/cdn/` Worker route on `webizen.au`).
   - Configure R2 / Worker response headers:
     - `Accept-Ranges: bytes` (native HTTP/2 & HTTP/3 `206 Partial Content` at edge POPs in Sydney/Melbourne/Canberra, `< 15 ms` TTFB vs `250–600 ms` trans-Pacific GitHub Raw + CORS `OPTIONS` preflights!);
     - `Cross-Origin-Resource-Policy: same-site` (satisfies `Cross-Origin-Embedder-Policy: require-corp` natively);
     - `Access-Control-Allow-Origin: https://webizen.au` + `Access-Control-Allow-Headers: Range` + `Access-Control-Max-Age: 86400`;
     - `Cache-Control: public, max-age=31536000, immutable`.
   - Retain `raw.githubusercontent.com/<org>/<repo>/<pinned_commit_sha>/...` (pinned commit/tag, **never** mutable `main`!) strictly as Tier-2 disaster-recovery fallback (`priority 1`, behind same-site `priority 0`).
2. **Reproducible Cross-Repo Build Pinning (`WP-11`):**
   - Fast-forward or tag `qualiaDB` and `etalon` release milestones (`0.0.41.x`), sanitize workspace-relative paths in `runtime-identity.json` (stripping `C:\github\...` host prefixes via `--remap-path-prefix`), and enforce SHA verification of `webizen_world_bg.wasm` in CI.

---

## 5. Acceptance Metrics & Regression Gates

| Metric | Current Baseline (`b03f634`) | Target Gate After `WP-02`..`WP-10` |
| :--- | :---: | :---: |
| **Dell iGPU Laptop Boot Main-Thread Long Tasks (`> 50 ms`)** | `15–25+` stalls (`300–1,800 ms` each; browser hang) | **`0` tasks `> 50 ms` after WASM compile; `< 16 ms` streaming ticks** |
| **Dell iGPU Laptop Steady-State Frame Time (`1080p`)** | `45–180+ ms` / GPU TDR hang | **`<= 16.6 ms` (`60 fps` at `TierB`, `1024px BC7`, `SSAO off`)** |
| **Mobile (`TierC`/`TierD`) Cold-Boot Transfer Before Frame 1** | `~34+ MB` (`25.1 MB` WASM + `2.16 MB` water + 18 master PNGs) | **`<= 15.5 MB` (`~14 MB` `wasm-opt` WASM / `~4.8 MB` Brotli + `12 KB` coarse mip tails + `45 KB` water)** |
| **Mobile Peak WASM Linear Memory + VRAM** | `350–650+ MB` (tab crash risk) | **`<= 110 MB` WASM heap + `<= 96 MB` compressed GPU VRAM** |
| **Production `_site` Static Bundle Size** | `~252 MB` (`183 MB` dev evidence/migration) | **`<= 48 MB`** |


---

## Wave-1 Execution Status (`2026-12-23`)

- **Delivered & Pushed in Wave 1:** `hmc_zone_loader` wave `force_tick` coalescing (`450 ms`), single-LOD `.hmc` range planning skipping `.emf`/`.m64`/`.qac` on web mount, per-texture RAF yields outside `RefCell` borrows, skipping `CpuBodyMesh::decimate` when hardware GPU admits meshes, dropping raw `.hmc` / `FIRST_PAINT_VERIFIED_CACHE` `Vec<u8>` buffers into `AdmittedAssetReceipt`, `PlenumQualityGovernor::step_frame_budget` (`SSAO -> water -> DPR -> temporal`), `wasm-opt -Oz` shrinking `webizen_world_bg.wasm` **`25.13 MB → 13.63 MB` (`-45.8%`)**, `build_pages.py` shrinking `_site` **`195.74 MiB → 56.02 MiB` (`-71.4%`)**, immutable binary `Cache-Control` + `/pkg/native-world/*.{js,wasm}` revalidation coherence (`WP-37`), and `<canvas data-asset-cdn="https://assets.webizen.au">` R2 priority resolver.
- **Remaining Track-A Polish -> [Plan 11](11-WAVE2-SEAM-COMPLETION-POLISH-AND-CLI-READINESS.md) (`WP-44`):** Wiring incremental `PortalGpu.indirect_slab` (`append_organ_10d` / `evict_organ_10d`) to eliminate monolithic `load_scene_assets` re-merges and drop retained JS `World.resident_js_assets` `Uint8Array`s.
- **External-Credential Batch -> [Plan 12](12-LOCAL-SESSION-TRACK-B-FIRST-PROMPT.md):** Provisioning & syncing Cloudflare R2 `https://assets.webizen.au` with `COEP: require-corp` CORS + `Cross-Origin-Resource-Policy: cross-origin` headers.
