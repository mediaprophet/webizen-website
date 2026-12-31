<!-- Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 -->

# Forensic Adversarial Audit 05 — Runtime Subsystems, Unwired Code, Stubs, 3-Chunk WASM Reality & UX Failures

> **Attribution & License**  
> Copyright (c) 2026 Timothy Charles Holborn | https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com | License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) preserving moral and material interests (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)).

- **Audit Scope:** Strictly read-only forensic audit of ALL `.rs` files in `C:\github\webizen-website\native\world-host` and `C:\github\webizen-website\native\crates\*` (`webizen-cartridge`, `webizen-kinematics`, `webizen-plenum`, `world-gis-chunk`, `world-worker-chunk`), plus `site/world/wasm-chunks.js`, `site/world/asset-worker.js`, `site/pkg/native-world/runtime-identity.q42.yaml`, dirty working-tree diffs over `HEAD 297924e`, `evidence/ewm-v2/*.json`, and rendered PNG screenshots.
- **Auditor:** Subagent 5 (Runtime, Physics & UX Auditor)
- **Baseline:** `HEAD 297924e` + dirty working tree (20 modified `.rs` files under `native/world-host/src/runtime/` + 1 untracked file `slot_sync_canopy.rs`; 608 insertions / 242 deletions in `runtime/`).
- **Evidence Rules:** Zero reliance on docstrings, `[x]` checklists, or JSON pass counts. All counts computed directly via AST/regex inventory scripts saved in the assigned scratch directory.

---

## Executive Summary & Headline Verdict Matrix

Out of **563 `.rs` files / 145,340 total LOC** audited across `world-host` and the 5 workspace crates:

- **38 file/module-level `#![allow(dead_code)]` attributes hide 211 `.rs` files / 50,945 LOC** (**35.0%** of the entire audited Rust codebase) from compiler dead-code diagnostics.
- **101 item-level `#[allow(dead_code)]` attributes** span 33 files covering **~1,401 item LOC**.
- **256 `pub` / `pub(crate)` / `pub(super)` functions** have **0 non-test callers** in any other file and `<= 1` self-file reference.
- **167 of `world-host`'s `.rs` files (50,632 LOC)** directly reference `web_sys` (391 refs), `js_sys` (713 refs), `wasm_bindgen` (123 refs), or DOM APIs (616 ops). Because `mod runtime` is gated behind `#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]` in [lib.rs](file:///C:/github/webizen-website/native/world-host/src/lib.rs#L36-L37), **a native non-WASM build of `webizen-world-host` with default features compiles zero runtime loop**.
- **The 3-chunk WASM split is 94.5% core monolith:** `webizen_world_bg.wasm` = **14,551,060 B** (13.88 MiB raw, 3,683,503 B Brotli q11) vs `webizen_gis_bg.wasm` = **702,105 B** (4.6%) and `webizen_worker_bg.wasm` = **142,324 B** (0.9%). HTTP `206` ranged fetches **skip** worker WASM inspection completely.
- **Verification Theater in `ux-controls-receipt.json`:** Claims `"assertions_passed": 75` while `obsBefore`, `obsAfterWasd`, `obsAfterDragUp`, `obsAfterZoom`, `walkState.camera`, and `driveState.camera` ALL report the exact same frozen frame-2 camera (`[-13.0, 7.4, 19.0], yaw=-0.48, pitch=0.16, zoom=27.0`), and `driveState.mode` reports `"observe"` while `drivePressed: true`.

| Audited Component | Primary Location | LOC (Files) | Verdict |
|---|---|---:|---|
| Dead-code suppression (`#![allow(dead_code)]`) | 38 `mod.rs` / `.rs` files | 50,945 (211f) | `REAL CODE, UNWIRED / DEAD` |
| `scatter_physics_ring.rs` (Decision #5 scatter) | [scatter_physics_ring.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/scatter_physics_ring.rs#L1-L431) | 431 (1f) | `REAL CODE, UNWIRED / DEAD` |
| `port_4242_offload_r4.rs` (R4 compute offload) | [port_4242_offload_r4.rs](file:///C:/github/webizen-website/native/world-host/src/port_4242_offload_r4.rs#L1-L448) | 448 (1f) | `REAL CODE, UNWIRED / DEAD` |
| `port_4242_bridge.rs` + `native_accelerator.rs` | [port_4242_bridge.rs](file:///C:/github/webizen-website/native/world-host/src/port_4242_bridge.rs#L1-L456) | 2,317 (8f) | `REAL CODE, UNWIRED / DEAD` |
| `webizen-plenum` (`plenum_render_governor`, `safety`, `world_expansion`) | [lib.rs](file:///C:/github/webizen-website/native/crates/webizen-plenum/src/lib.rs#L1-L8) | 2,806 (15f of 16f) | `REAL CODE, UNWIRED / DEAD` |
| `hmc_physics` vs `play/physics` vs `webizen-kinematics` | [hmc_physics/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/hmc_physics/mod.rs#L1-L51) | 14,555 (57f) | `PARTIAL / BROKEN / REGRESSED` |
| Parallel Vehicle & Locomotion stacks | [locomotion/core.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/locomotion/core.rs#L64-L115) | 8,768 (34f) | `PARTIAL / BROKEN / REGRESSED` |
| 5 Competing Camera Systems | [camera_ctrl.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/camera_ctrl.rs#L362-L418) | 4,311 (13f) | `PARTIAL / BROKEN / REGRESSED` |
| 6 Overlapping Streaming & Zone Engines | [stream/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/mod.rs#L1-L35) | 21,508 (76f) | `PARTIAL / BROKEN / REGRESSED` |
| 3-Chunk WASM Split (`core` / `gis` / `worker`) | [wasm-chunks.js](file:///C:/github/webizen-website/site/world/wasm-chunks.js#L1-L741) | 1,762 (8f Rust) | `PARTIAL / BROKEN / REGRESSED` |
| `output_guard_hud/harding_sim.rs` (OUT-05 UI) | [harding_sim.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/output_guard_hud/harding_sim.rs#L60-L120) | 225 (1f) | `STUB / FAKE / VERIFICATION THEATER` |
| `anvil_output_guard/wasm_portal_bridge.rs` (runtime guard) | [wasm_portal_bridge.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/anvil_output_guard/wasm_portal_bridge.rs#L291-L397) | 397 (1f) | `WIRED & WORKING` (CPU 2D canvas blit caveat) |
| Dirty `slot_sync_canopy.rs` + `slot_sync_materials.rs` | [slot_sync_canopy.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/slot_sync_canopy.rs#L1-L465) | 465+ (untracked) | `HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)` |
| `slot_sync.rs` plumb structure whitelist | [slot_sync.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/slot_sync.rs#L44-L48) | — | `HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)` |
| `Field Guide · 0/32` & `2 species loaded · 109 placements` | [field_guide_wasm.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/species/field_guide_wasm.rs#L140-L160) | 328 (1f) | `PARTIAL / BROKEN / REGRESSED` |
| `ux-controls-receipt.json` (75 assertions passed) | [ux-controls-receipt.json](file:///C:/github/webizen-website/evidence/ewm-v2/ux-controls-receipt.json#L1-L147) | 147 (JSON) | `STUB / FAKE / VERIFICATION THEATER` |
| `instruments/species/rhizosphere_lens.rs` | [rhizosphere_lens.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/species/rhizosphere_lens.rs#L1-L220) | 497 (1f) | `WIRED & WORKING` (binary-verified; fails visibly when missing) |
| `play/anatomy_stream.rs` (Anatomy Peel) | [anatomy_stream.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/anatomy_stream.rs#L1-L180) | 480 (1f) | `PARTIAL / BROKEN / REGRESSED` |
| `story_studio_hud.rs` (QECP-87 consent) | [story_studio_hud.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/story_studio_hud.rs#L36-L65) | 493 (1f) | `PARTIAL / BROKEN / REGRESSED` |
| `wesl_forge_hud.rs` (256-archetype catalog) | [wesl_forge_hud.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/wesl_forge_hud.rs#L52-L160) | 445 (1f) | `HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)` |
| `statistics_hud` (ABS `.q42` cubes) | [statistics_hud/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/statistics_hud/mod.rs#L30-L55) | 855 (3f) | `WIRED & WORKING` (hardcoded 2 cube descriptors) |
| `civics_sim` (6f) | [civics_sim/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/civics_sim/mod.rs#L1-L28) | 1,385 (6f) | `REAL CODE, UNWIRED / DEAD` |
| `civics_kit_hud` (7f) | [presets.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/civics_kit_hud/presets.rs#L1-L80) | 1,759 (7f) | `HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)` |
| `space_weather_hud` (4f) & `star_taxi_hud` (4f) | [state.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/space_weather_hud/state.rs#L1-L80) | 1,808 (8f) | `HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)` |
| `world-host` Native Decoupling (`REQ-CORE-03`) | [lib.rs](file:///C:/github/webizen-website/native/world-host/src/lib.rs#L36-L120) | 122,794 (`runtime/`) | `PARTIAL / BROKEN / REGRESSED` |

---

## 1. Systematic Codebase Inventory & Dead-Code Accounting

### 1.1 Total Audited Corpus by Crate

| Crate | `.rs` Files | Total LOC | Inline Prod LOC | Inline `#[cfg(test)]` LOC | `#![allow(dead_code)]` | `#[allow(dead_code)]` | `web_sys` Refs | `js_sys` Refs | `wasm_bindgen` Refs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `native/world-host` | 495 | 130,078 | 127,837 | 2,241 | 32 | 101 | 391 | 713 | 123 |
| `native/crates/webizen-cartridge` | 9 | 2,016 | 2,014 | 2 | 0 | 0 | 0 | 0 | 0 |
| `native/crates/webizen-kinematics` | 35 | 8,670 | 8,483 | 187 | 3 | 0 | 0 | 0 | 0 |
| `native/crates/webizen-plenum` | 16 | 2,814 | 2,806 | 8 | 3 | 0 | 0 | 0 | 0 |
| `native/crates/world-gis-chunk` | 5 | 980 | 978 | 2 | 0 | 0 | 0 | 1 | 10 |
| `native/crates/world-worker-chunk` | 3 | 782 | 780 | 2 | 0 | 0 | 0 | 1 | 5 |
| **TOTAL** | **563** | **145,340** | **142,898** | **2,442** | **38** | **101** | **391** | **715** | **138** |

*Note: Many unit tests reside in standalone `tests.rs` / `tests_*.rs` files rather than inline `#[cfg(test)]` blocks, so inline `#[cfg(test)]` LOC undercounts total test code.*

### 1.2 Complete Inventory of All 38 `#![allow(dead_code)]` Module/File Attributes

These 38 inner attributes silence compiler dead-code warnings across **211 unique `.rs` files totaling 50,945 LOC** (35.0% of the entire audited codebase):

| # | File & Line | Scope Covered | Files | LOC | Attribute |
|---:|---|---|---:|---:|---|
| 1 | [instruments/species/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/species/mod.rs#L10-L10) | `instruments/species/` | 18 | 5,235 | `#![allow(dead_code)]` |
| 2 | [webizen-kinematics/src/vehicle/mod.rs](file:///C:/github/webizen-website/native/crates/webizen-kinematics/src/vehicle/mod.rs#L19-L19) | `webizen-kinematics/src/vehicle/` | 14 | 3,473 | `#![allow(dead_code)]` |
| 3 | [world_grid/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/world_grid/mod.rs#L9-L9) | `world_grid/` | 10 | 3,436 | `#![allow(dead_code)]` |
| 4 | [hmc_zone_loader/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/hmc_zone_loader/mod.rs#L11-L11) | `hmc_zone_loader/` | 12 | 3,044 | `#![allow(dead_code)]` |
| 5 | [plenum_world/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_world/mod.rs#L13-L13) | `plenum_world/` | 10 | 2,536 | `#![allow(dead_code)]` |
| 6 | [tile_region/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/tile_region/mod.rs#L9-L9) | `tile_region/` | 8 | 1,963 | `#![allow(dead_code)]` |
| 7 | [ocs_frames/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/mod.rs#L6-L6) | `ocs_frames/` | 8 | 1,954 | `#![allow(dead_code)]` |
| 8 | [dynamic_world/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/dynamic_world/mod.rs#L12-L12) | `dynamic_world/` | 9 | 1,951 | `#![allow(dead_code)]` |
| 9 | [civics_kit_hud/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/civics_kit_hud/mod.rs#L9-L9) | `instruments/civics_kit_hud/` | 7 | 1,759 | `#![allow(dead_code)]` |
| 10 | [instances/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instances/mod.rs#L6-L6) | `instances/` | 8 | 1,671 | `#![allow(dead_code)]` |
| 11 | [celestial_sky/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/celestial_sky/mod.rs#L13-L13) | `celestial_sky/` | 7 | 1,533 | `#![allow(dead_code)]` |
| 12 | [celestial_bodies/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/celestial_bodies/mod.rs#L19-L19) | `celestial_bodies/` | 6 | 1,395 | `#![allow(dead_code)]` |
| 13 | [civics_sim/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/civics_sim/mod.rs#L9-L9) | `civics_sim/` | 6 | 1,385 | `#![allow(dead_code)]` |
| 14 | [stream/selection/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/selection/mod.rs#L18-L18) | `stream/selection/` | 4 | 1,207 | `#![allow(dead_code)]` |
| 15 | [proximity_scheduler/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/proximity_scheduler/mod.rs#L16-L16) | `proximity_scheduler/` | 5 | 1,177 | `#![allow(dead_code)]` |
| 16 | [activity/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/activity/mod.rs#L9-L9) | `activity/` | 5 | 1,173 | `#![allow(dead_code)]` |
| 17 | [webizen-kinematics/src/vehicle_camera/mod.rs](file:///C:/github/webizen-website/native/crates/webizen-kinematics/src/vehicle_camera/mod.rs#L15-L15) | `webizen-kinematics/src/vehicle_camera/` | 4 | 1,093 | `#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]` |
| 18 | [space_taxi/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/space_taxi/mod.rs#L12-L12) | `space_taxi/` | 4 | 1,075 | `#![allow(dead_code)]` |
| 19 | [webizen-plenum/src/plenum_render_governor/mod.rs](file:///C:/github/webizen-website/native/crates/webizen-plenum/src/plenum_render_governor/mod.rs#L11-L11) | `plenum_render_governor/` | 5 | 1,049 | `#![allow(dead_code)]` |
| 20 | [star_taxi_hud/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/star_taxi_hud/mod.rs#L11-L11) | `instruments/star_taxi_hud/` | 4 | 1,040 | `#![allow(dead_code)]` |
| 21 | [plenum_choreography/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_choreography/mod.rs#L17-L17) | `plenum_choreography/` | 5 | 1,035 | `#![allow(dead_code)]` |
| 22 | [webizen-plenum/src/plenum_world_expansion/mod.rs](file:///C:/github/webizen-website/native/crates/webizen-plenum/src/plenum_world_expansion/mod.rs#L13-L13) | `plenum_world_expansion/` | 5 | 994 | `#![allow(dead_code)]` |
| 23 | [gis_join/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/gis_join/mod.rs#L8-L8) | `gis_join/` | 5 | 975 | `#![allow(dead_code)]` |
| 24 | [epistemic_grid/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/epistemic_grid/mod.rs#L14-L14) | `epistemic_grid/` | 5 | 916 | `#![allow(dead_code)]` |
| 25 | [stream/unload/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/unload/mod.rs#L11-L11) | `stream/unload/` | 3 | 888 | `#![allow(dead_code)]` |
| 26 | [hyg_star_dome/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/hyg_star_dome/mod.rs#L8-L8) | `hyg_star_dome/` | 4 | 838 | `#![allow(dead_code)]` |
| 27 | [space_weather_hud/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/space_weather_hud/mod.rs#L10-L10) | `instruments/space_weather_hud/` | 4 | 768 | `#![allow(dead_code)]` |
| 28 | [webizen-plenum/src/plenum_safety/mod.rs](file:///C:/github/webizen-website/native/crates/webizen-plenum/src/plenum_safety/mod.rs#L11-L11) | `plenum_safety/` | 5 | 763 | `#![allow(dead_code)]` |
| 29 | [webizen-kinematics/src/wildlife_yield/mod.rs](file:///C:/github/webizen-website/native/crates/webizen-kinematics/src/wildlife_yield/mod.rs#L10-L10) | `wildlife_yield/` | 4 | 734 | `#![allow(dead_code)]` |
| 30 | [stream/tiles/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/tiles/mod.rs#L11-L11) | `stream/tiles/` | 3 | 701 | `#![allow(dead_code)]` |
| 31 | [creation_loader/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/creation_loader/mod.rs#L12-L12) | `creation_loader/` | 4 | 697 | `#![allow(dead_code)]` |
| 32 | [journal/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/journal/mod.rs#L9-L9) | `journal/` | 4 | 642 | `#![allow(dead_code)]` |
| 33 | [gis_ingest.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/gis_ingest.rs#L6-L6) | `gis_ingest.rs` | 1 | 456 | `#![allow(dead_code)]` |
| 34 | [plenum_events.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_events.rs#L9-L9) | `plenum_events.rs` | 1 | 447 | `#![allow(dead_code)]` |
| 35 | [plenum_actor.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_actor.rs#L10-L10) | `plenum_actor.rs` | 1 | 435 | `#![allow(dead_code)]` |
| 36 | [cartridge_bridge.rs](file:///C:/github/webizen-website/native/world-host/src/cartridge_bridge.rs#L6-L6) | `cartridge_bridge.rs` | 1 | 211 | `#![allow(dead_code)]` |
| 37 | [consent.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/consent.rs#L4-L4) | `consent.rs` | 1 | 197 | `#![allow(dead_code)]` |
| 38 | [verified_digest.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/verified_digest.rs#L3-L3) | `verified_digest.rs` | 1 | 99 | `#![allow(dead_code)]` |

**Notable Outer `#[allow(dead_code)]` Items (101 total across 33 files, ~1,401 item LOC):**
- Largest: [wasm_portal_bridge.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/anvil_output_guard/wasm_portal_bridge.rs#L163-L282) (`sync_world`, 119 LOC) and [wasm_portal_bridge.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/anvil_output_guard/wasm_portal_bridge.rs#L291-L396) (`evaluate_world_frame`, 105 LOC) — **note both ARE actually called from `frame_loop.rs:129` and `boot/mod.rs:439,444` on `wasm32`**, so the attributes are stale leftovers masking native builds.
- [terrain_grid.rs](file:///C:/github/webizen-website/native/world-host/src/terrain_grid.rs#L32-L130) (`register_terrain_height_grid_from_10d`, 98 LOC) — note **two distinct `terrain_grid.rs` files** exist (`src/terrain_grid.rs`, 211 LOC, and `src/runtime/terrain_grid.rs`, 214 LOC).
- [stream/admit_fetch.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/admit_fetch.rs#L195-L275) (`fetch_verified_asset`, 80 LOC), [play/picking.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/picking.rs#L276-L341) (`navigate_or_inspect_at`, 65 LOC), [hmc_physics/water_field.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/hmc_physics/water_field.rs#L268-L318) (`sample_water_hydrology`, 50 LOC), [macros/biosphere.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/macros/biosphere.rs#L59-L89) (`step_fauna_behavioral_loop`, 30 LOC).

### 1.3 Live Wired vs Unwired/Dead Module Distribution

Across the 67 top-level modules under `native/world-host/src/runtime/`:
- **0 non-test external callers (`REAL CODE, UNWIRED / DEAD`):**
  - `scatter_physics_ring.rs` (431 LOC) — zero external non-test references anywhere in `world-host` or `native/crates/*`. Re-exported in [lib.rs](file:///C:/github/webizen-website/native/world-host/src/lib.rs#L105-L105) and [runtime/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/mod.rs#L58-L58) only.
  - `port_4242_offload_r4.rs` (448 LOC) — zero external non-test references anywhere.
  - `render_policy/` (5 files, 1,397 LOC) — referenced only inside `lib.rs` re-export.
  - `gis_ingest.rs` (456 LOC) — referenced only inside `lib.rs` re-export; its 4 `#[wasm_bindgen]` exports have **zero callers** in Rust or JS (see Section 3).
  - `plenum_choreography/` (5 files, 1,035 LOC) — only 1 runtime consumer (`instruments/species/audio_wasm.rs`).
  - `tile_region/` (8 files, 1,963 LOC) — only 1 non-test external consumer (`stream/tiles/scheduler.rs`).
  - `civics_sim/` (6 files, 1,385 LOC) — referenced only by `dynamic_world/host.rs` and `journal/model.rs`; never driven by `frame_loop.rs` or `boot/`.
  - `epistemic_grid/` (5 files, 916 LOC) — only `world_grid/clipmap.rs` touches it.
- **256 unreferenced `pub` / `pub(crate)` / `pub(super)` functions** (0 other non-test files, `<=1` self ref), concentrated in `runtime/stream` (19), `crates/webizen-plenum` (17), `runtime/gis_ingest.rs` (14), `runtime/epistemic_grid` (14), `runtime/plenum_choreography` (11), `runtime/render_policy` (11), `crates/webizen-kinematics` (11), `runtime/federation` (10), `runtime/world_grid` (10).

---

## 2. Duplicate & Competing Parallel Subsystems

### 2.1 Physics (4 Competing Layers + External `etalon-sim`) — `PARTIAL / BROKEN / REGRESSED`

| Subsystem | Files / LOC | Callers (Non-Test Ext Files) | Reality |
|---|---:|---:|---|
| [hmc_physics/](file:///C:/github/webizen-website/native/world-host/src/runtime/hmc_physics/mod.rs#L1-L51) | 17f / 4,200 | 7 (`camera_ctrl`, `history_dossier`, `hmc_zone_loader`, `play/ewm_tick`, `water_apply`, `world_grid`) | Custom OBB/cylinder/pontoon buoyancy solver (`RootedSway`, `StaticStop`, `YieldThenStop`) duplicating collision & hydrology. |
| [play/physics/](file:///C:/github/webizen-website/native/world-host/src/runtime/play/physics/mod.rs#L1-L60) | 5f / 1,685 | 7 (`camera_ctrl`, `locomotion/core_step`, `locomotion/input`, `play/camera_sync`, `character_placement`, `ewm_tick`, `geometry_obstacles`) | Separate `etalon-sim` `QuadBvh64` trimesh + XPBD rigid bodies + `WorldNavMeshController`. |
| `webizen-kinematics` | 35f / 8,670 | 11 | Pure-Rust kinematics crate with 5,300 LOC under `#![allow(dead_code)]` (`vehicle/`, `vehicle_camera/`, `wildlife_yield/`). |
| [scatter_physics_ring.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/scatter_physics_ring.rs#L1-L90) | 1f / 431 | **0** | **`REAL CODE, UNWIRED / DEAD`**. XXHash32 + PCG32 ring collider matching `procedural_scatter.wgsl`, completely uncalled. |
| `etalon-sim` (git dep) | external | 10 runtime modules | Used simultaneously by `ethology`, `locomotion`, `play/physics`, `play/vehicles`, `rigging`, and `play/geometry_obstacles`. |

**Forensic Finding:** `camera_ctrl.rs` and `play/ewm_tick.rs` call **both** `hmc_physics` AND `play/physics` on the same world state, producing split collision authority between OBB cylinders and `QuadBvh64` trimeshes.

### 2.2 Vehicles & Locomotion (5 Overlapping Paths) — `PARTIAL / BROKEN / REGRESSED`

| Subsystem | Files / LOC | Callers (Non-Test Ext Files) | Reality |
|---|---:|---:|---|
| [locomotion/](file:///C:/github/webizen-website/native/world-host/src/runtime/locomotion/core.rs#L64-L115) | 12f / 3,100 | 78 | Primary walker/fly state machine; **hardcodes spawn coordinates `(-28.0, ground, 36.0)`** in dirty diff! |
| [play/vehicles/](file:///C:/github/webizen-website/native/world-host/src/runtime/play/vehicles/mod.rs#L1-L60) | 6f / 1,815 | 6 | `etalon_sim::LandVehicle6Dof` wrapper with articulated trailer hitch and VibeScript thermal eval. |
| `webizen-kinematics::vehicle` | 14f / 3,473 | 3 explicit + 17 `vehicle::` | Entire module suppressed with `#![allow(dead_code)]`; `play/vehicles` mixes `VehicleRig` with `LandVehicle6Dof`. |
| `macros/steer.rs` | 1f / 156 | 13 (`steer` token) | Legacy macro steering path coexisting with `locomotion::input` and `play/vehicles`. |
| [drive_region.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/drive_region.rs#L1-L60) | 1f / 224 | 20 | Compatibility shim holding its own `Vec<f32>` heightfield alongside `world_grid` CDLOD and `terrain_grid.rs`. |

**Live Bug Verified in Screenshot Receipt:** In [ux-controls-receipt.json](file:///C:/github/webizen-website/evidence/ewm-v2/ux-controls-receipt.json#L41-L57), `driveState` reports `"mode": "observe"` while `"drivePressed": true` — conflicting locomotion vs vehicle UI authority.

### 2.3 Cameras (5 Competing Owners + Telemetry Freeze) — `PARTIAL / BROKEN / REGRESSED`

| Subsystem | Files / LOC | Callers (Non-Test Ext Files) | Reality |
|---|---:|---:|---|
| [camera_ctrl.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/camera_ctrl.rs#L362-L418) | 1f / 418 | Direct (`super::camera_ctrl`) | Mutates `w.goal` directly (dirty diff stopped setting `w.camera` directly unless `w.reduced`). |
| [camera_director/](file:///C:/github/webizen-website/native/world-host/src/runtime/camera_director/mod.rs#L1-L80) | 5f / 1,653 | `frame_loop.rs:32`, `camera_sync.rs`, `interaction_camera.rs`, `space_camp_camera.rs` | Claims `"Single-Owner 6-DOF CameraDirector"` in docstrings, but **actually only records telemetry & computes helpers** while `camera_ctrl`, `camera_sync`, `frame_loop`, and `GtaChaseCamera` all write `w.camera` / `w.goal` independently! |
| [play/camera_sync.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/camera_sync.rs#L1-L120) | 1f / 444 | `play/mod.rs` | Calls `GtaChaseCamera::step_for_rig_with_obstacles(&[], ...)` then writes `w.camera` & `w.goal` directly. |
| [play/interaction_camera.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/interaction_camera.rs#L1-L45) | 1f / 389 | 2 (`play/mod.rs`, `vehicle_events.rs`) | Directly overwrites `w.camera` & `w.goal` for specimen framing. |
| [play/space_camp_camera.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/space_camp_camera.rs#L1-L45) | 1f / 314 | 1 (`play/mod.rs`) | Separate orbital / Star Taxi camera writer. |
| `webizen-kinematics::vehicle_camera` | 4f / 1,093 | 17 | Suppressed with `#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]`. |

**Visual Failure:** In [ux-03-walk-view.png](file:///C:/github/webizen-website/evidence/ewm-v2/ux-03-walk-view.png), the Walk camera spawns literally jammed inside/behind the humanoid avatar's right arm seam (showing a detached gap between upper arm and forearm).

### 2.4 Streaming & Zones (6 Overlapping Engines, 21,508 LOC) — `PARTIAL / BROKEN / REGRESSED`

| Subsystem | Files / LOC | Callers (Non-Test Ext Files) | Reality |
|---|---:|---:|---|
| [stream/](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/mod.rs#L1-L35) | 32f / 9,937 | 43 | Primary catchment streamer; contains `#![allow(dead_code)]` on `selection/`, `unload/`, and `tiles/`. |
| [hmc_zone_loader/](file:///C:/github/webizen-website/native/world-host/src/runtime/hmc_zone_loader/zone_streamer.rs#L1-L120) | 12f / 3,044 | 6 | Separate Community Grounds `.hmc` loop sleeping 500 ms with its own `DynamicWorldHost`. |
| `dynamic_world/` | 9f / 1,951 | 14 | Own pack loader/host duplicating `stream/` and `cartridge_mount.rs`. |
| `tile_region/` | 8f / 1,963 | **1** (`stream/tiles/scheduler.rs`) | Nearly orphaned under `#![allow(dead_code)]`. |
| `world_grid/` | 10f / 3,436 | 9 | Separate CDLOD/clipmap renderer + `wasm_stream.rs` + `regional_render.rs`. |
| `proximity_scheduler/` | 5f / 1,177 | 9 | Polled by both `stream/` and `hmc_zone_loader/` with `#![allow(dead_code)]`. |

---

## 3. Forensic Audit of the 3-Chunk WASM Split

Measured directly from [runtime-identity.q42.yaml](file:///C:/github/webizen-website/site/pkg/native-world/runtime-identity.q42.yaml#L20-L50):

| Chunk | Artifact | Raw Bytes | Brotli q11 Bytes | Share of Total Raw | Actual Runtime Usage |
|---|---|---:|---:|---:|---|
| `core` | `webizen_world_bg.wasm` | **14,551,060 B** | **3,683,503 B** | **94.5%** | Eager boot via [wasm-chunks.js](file:///C:/github/webizen-website/site/world/wasm-chunks.js#L640-L645). Holds virtually the entire app. |
| `gis` | `webizen_gis_bg.wasm` | **702,105 B** | **226,256 B** | **4.6%** | **UNWIRED AT RUNTIME.** `ensure_chunk_loaded(WasmChunkKind::Gis)` is called ONLY in [gis_ingest.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/gis_ingest.rs#L318-L359) inside 4 `#[wasm_bindgen]` JS exports (`webizen_gis_decode_pmtiles`, `webizen_gis_decode_lidar`, `webizen_gis_inspect_cog`, `webizen_gis_solve_dem_hydrology`), which have **0 callers anywhere in Rust or JS**. |
| `worker` | `webizen_worker_bg.wasm` | **142,324 B** | **48,190 B** | **0.9%** | **PARTIAL / BYPASSED ON RANGE REQUESTS.** `ensure_chunk_loaded(WasmChunkKind::Worker)` is **never called in Rust**. Only [asset-worker.js](file:///C:/github/webizen-website/site/world/asset-worker.js#L121-L185) loads it for full-file `.10d`, `.hmc`, and `ktx2` checks; on HTTP `206` ranged fetches (`fetched.ranged === true`, line 182–184), it **skips worker WASM entirely** and returns `wasmWorkerActive: false`. |

**Additional Defect in [worker_bridge.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/worker_bridge.rs#L67-L70):**
```rust
        let transport_label = match transport_mode {
            etalon_wasm::TransportMode::SharedArrayBufferRing => "transferable".to_string(),
            etalon_wasm::TransportMode::TransferableArrayBuffer => "transferable".to_string(),
        };
```
Even when `SharedArrayBufferRing` is selected, telemetry unconditionally lies and reports `"transferable"`. Furthermore, [stream/hooks.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/hooks.rs#L137-L202) exposes global `window.__webizenStreamHooks` and `window.__webizenStreamCmd` mutation surfaces on the browser main thread with `.forget()` closures.

**Verdict for 3-Chunk WASM Split:** `PARTIAL / BROKEN / REGRESSED`.

---

## 4. HUD, Instruments, Controls, Visual Evidence & Native Decoupling

### 4.1 Live Screenshot Forensic Verification

1. **[01-desktop-webgpu.png](file:///C:/github/webizen-website/evidence/ewm-v2/01-desktop-webgpu.png):**
   - Shows bare hillside with **zero trees**, sparse vertical grass spikes, brown wagon + dark camper.
   - Bottom status caption claims: *"Quiet bush clearing — a magpie family and eastern grey kangaroos have come out to forage and play."* **Zero magpies and zero kangaroos are visible.**
   - Top bar displays `Field Guide · 0/32` and `Commons 0/6`.
2. **[ux-01-spawn-observe.png](file:///C:/github/webizen-website/evidence/ewm-v2/ux-01-spawn-observe.png):**
   - Shows **`600 m catchment · 2 species loaded · 109 placements submitted.`**
   - Trees render as **truncated flat-topped brown stump columns with disconnected floating green leaf clusters suspended in mid-air** well above the cut-off trunk tops, plus a jagged black seam line cutting across the ground.
   - Top bar still shows `Field Guide · 0/32`.
3. **[ux-02-living-eucalypt-canopy.png](file:///C:/github/webizen-website/evidence/ewm-v2/ux-02-living-eucalypt-canopy.png):**
   - Boxy capsule-head humanoid next to wagon; right-side tree trunks are flat-topped brown columns with no branches attaching to the floating foliage sprays.
   - `Show HUD [U]` button is highlighted green **even though the entire HUD is visible**.
4. **[ux-03-walk-view.png](file:///C:/github/webizen-website/evidence/ewm-v2/ux-03-walk-view.png):**
   - Camera is **jammed directly inside/behind the avatar's right arm**, exposing an open seam gap between the upper arm and forearm.
5. **[ux-04-drive-view.png](file:///C:/github/webizen-website/evidence/ewm-v2/ux-04-drive-view.png):**
   - Red shed is tilted and half-sunk into the left hillside; solar panels hover awkwardly on thin legs; camper is tilted/crushed; floating canopies hang above truncated trunks.
   - `driveState` in [ux-controls-receipt.json](file:///C:/github/webizen-website/evidence/ewm-v2/ux-controls-receipt.json#L41-L57) reports `"mode": "observe"` while `"drivePressed": true`.

### 4.2 Why `"Field Guide · 0/32"` and `"2 species loaded · 109 placements submitted"` Appear

- **`"Field Guide · 0/32"`:** [field_guide_wasm.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/species/field_guide_wasm.rs#L156-L156) formats `Field Guide · {discovered}/{total_species}`. Base defaults in [tour_atmosphere.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/species/tour_atmosphere.rs#L108-L110) are `TOTAL_INTENTECO_SPECIES = 17` (`11` flora + `6` fauna), which `merge_supplemental_riparian_entries` ([entry.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/species/entry.rs#L455-L457)) inflates to **32**. Auto-discovery in [field_guide_wasm.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/species/field_guide_wasm.rs#L305-L312) only fires when a placement is within **14.0 m** of `cam_target`, so at spawn (`[-13.0, 7.4, 19.0]`) it reads `0/32`.
- **`"2 species loaded · 109 placements submitted"`:** [catchment_upload.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/catchment_upload.rs#L448-L458) outputs `confirmed_species.len()` — only 2 species are mounted at initial observe spawn (expanding to 26 species / 880 placements after entering Walk, per [ux-controls-receipt.json](file:///C:/github/webizen-website/evidence/ewm-v2/ux-controls-receipt.json#L38-L38)).

### 4.3 Frozen-Camera Verification Theater (`ux-controls-receipt.json`)

In [frame_loop.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/frame_loop.rs#L224-L250), `w.receipt["camera"]` is **only updated when `w.frames <= 2 || diag_on`**. Consequently, [ux-controls-receipt.json](file:///C:/github/webizen-website/evidence/ewm-v2/ux-controls-receipt.json#L12-L103) records the **identical frozen camera** across `initialState`, `walkState`, `driveState`, `obsBefore`, `obsAfterWasd`, `obsAfterDragUp`, and `obsAfterZoom`, yet still declares `"assertions_passed": 75`. **Verdict:** `STUB / FAKE / VERIFICATION THEATER`.

### 4.4 Instruments & HUD Forensic Verdicts

- **`output_guard_hud/harding_sim.rs` (`STUB / FAKE / VERIFICATION THEATER`):** Lines 65–94 construct synthetic 4×4 hardcoded pixel arrays (`vec![[c, c, c, 1.0]; 16]`) to simulate strobes. Zero real GPU pixels are read.
- **`anvil_output_guard/wasm_portal_bridge.rs` (`WIRED & WORKING` with architectural caveat):** Contrary to its stale `#[allow(dead_code)]` attribute on [wasm_portal_bridge.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/anvil_output_guard/wasm_portal_bridge.rs#L291-L397), `evaluate_world_frame` **IS** called every frame in [frame_loop.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/frame_loop.rs#L129-L129) and [boot/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/boot/mod.rs#L444-L444). However, [harding_readback.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/anvil_output_guard/harding_readback.rs#L307-L330) reads back the framebuffer via a **main-thread 2D canvas `drawImage` + `getImageData` CPU stall**, not an async GPU compute downsample.
- **`instruments/species/rhizosphere_lens.rs` (`WIRED & WORKING`):** Real binary parser requiring `10d\0`, `Q42EMF64`, and 64-byte CRC-32C `M64StrataCell` buffers checked against `VerifiedSha256`; explicitly reports `missing_digest` / `fabricated_telemetry: false` on failure.
- **`play/anatomy_stream.rs` (`PARTIAL / BROKEN / REGRESSED`):** Streams a single hardcoded asset path `/intenteco/homo-sapiens/dist/lods/homo-sapiens-anatomy-xray.10d` ([anatomy_stream.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/anatomy_stream.rs#L59-L60)) and swaps out hero placements via `thread_local!` caches when `peel < 0.85`.
- **`story_studio_hud.rs` (`PARTIAL / BROKEN / REGRESSED`):** No literal `SANDBOX_PREVIEW_SEED` string remains in Rust, **but** [story_studio_hud.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/story_studio_hud.rs#L36-L65) derives throwaway `QecpSecretKey87` keys from an ephemeral browser `crypto.getRandomValues` seed stored in `thread_local!` (not persisted personal key custody).
- **`wesl_forge_hud.rs` (`HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)`):** Hardcodes all 11 domain entries (`DOMAIN_CATALOG`) and 2 SOTA entries as static Rust string constants ([wesl_forge_hud.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/wesl_forge_hud.rs#L59-L160)); acts as a read-only catalog inspector, not a live shader forge.
- **`statistics_hud/` (`WIRED & WORKING` with hardcoded descriptors):** Evaluates real sealed ABS `.q42` cubes, but hardcodes the 2 `CUBES` descriptors in Rust ([statistics_hud/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/statistics_hud/mod.rs#L30-L50)).
- **`civics_sim/` (`REAL CODE, UNWIRED / DEAD`):** 1,385 LOC under `#![allow(dead_code)]`, only referenced by `dynamic_world/host.rs` and `journal/model.rs`, never ticked by `frame_loop.rs`.
- **`civics_kit_hud/` (`HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)`):** 1,759 LOC under `#![allow(dead_code)]` with Rust-baked presets.
- **`space_weather_hud/` & `star_taxi_hud/` (`HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)`):** 1,808 LOC combined under `#![allow(dead_code)]`, hardcoding copilot lines, URIs, and benchmark defaults in Rust source ([star_taxi_hud/model.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/star_taxi_hud/model.rs#L24-L52)).
- **`port_4242_*` & `native_accelerator*` (`REAL CODE, UNWIRED / DEAD`):** 2,317 LOC across 8 files; `port_4242_offload_r4.rs` has **0 callers**, and `port_4242_bridge.rs` is referenced only by `federation/sanctuary_peer.rs` and `federation/wasm_hooks.rs`.

### 4.5 `web-sys` / `wasm-bindgen` Entanglement Blocking Native `REQ-CORE-03`

- **166 of 465 files (50,163 LOC of 122,794 LOC = 40.9%)** inside `native/world-host/src/runtime/` directly reference `web_sys`, `js_sys`, `wasm_bindgen`, or DOM ops (`get_element_by_id` / `create_element` / `query_selector`). **110 of those 166 files lack internal `#[cfg(target_arch = "wasm32")]` guards** because the entire `mod runtime` tree is locked behind `#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]` in [lib.rs](file:///C:/github/webizen-website/native/world-host/src/lib.rs#L36-L37).
- Top DOM-entangled hotspots: `ui/dash_phone.rs` (41 DOM ops), `australia_map/controls.rs` (32), `ui/explore_hud.rs` (32), `history_dossier/navigator.rs` (27), `history_dossier/drawer.rs` (27), `ui/controls.rs` (25), `ui/stats_drawer.rs` (25), `instruments/star_taxi_hud/dom.rs` (21), `ui/vehicle_hud.rs` (21).
- The pure-Rust sibling crates (`webizen-cartridge`, `webizen-kinematics`, `webizen-plenum`) have **0 `web_sys` refs** — meaning clean native Aether + Etalon + Poet `.qap` mounting **cannot reuse `world-host/src/runtime/`** without extracting the 72,631 LOC of pure-Rust runtime files out from under `wasm32`-only DOM modules.

---

## 5. Audit of Dirty Working-Tree Changes in `native/world-host/src/runtime/`

Uncommitted modifications against `HEAD 297924e` touch **20 files (+608 / -242 lines)** plus **1 untracked file (`slot_sync_canopy.rs`, 465 LOC)**:

1. **[slot_sync_canopy.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/slot_sync_canopy.rs#L1-L465) (untracked) & [catchment_fetch.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/catchment_fetch.rs#L243-L251):**
   - **Verdict:** `HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)`.
   - Hardcodes 6 SHA-256 digests (`EUCALYPT_FOLIAGE_CUTOUT_DIGEST`, etc.) and 3 UV crop rects (`EUCALYPT_BRANCHLET_UVS`), force-injects them whenever `base_id` contains `"eucalyptus"`, strips subterranean roots and legacy leaf blobs, and attaches flat crossed cards to sampled vertices — **directly causing the floating canopies over truncated stump trunks in `ux-01`, `ux-02`, and `ux-04`**.
2. **[slot_sync_materials.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/slot_sync_materials.rs#L28-L55) & [slot_sync.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/stream/slot_sync.rs#L44-L48):**
   - **Verdict:** `HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)`.
   - Expands brittle substring matchers (`"jayco"`, `"camper"`, `"passat"`, `"poiesis-timber-storage-"`, `"cotter-bbq-shelter"`) to force upright Y-yaw and material overrides instead of reading metadata from `.10d` / `.q42`.
   - Also changes `slot_sync.rs` to **unconditionally neutralize ALL SKL1 / non-SKL2 `skin_morph` vertices** to `static_neutral()`, silently disabling legacy skeletal animation!
3. **[camera_ctrl.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/camera_ctrl.rs#L362-L418) & [frame_loop.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/frame_loop.rs#L41-L45):**
   - Changed `camera_input` to mutate `w.goal` instead of `w.camera` (with smoothing rate raised from `0.0065` to `0.018`), clamped pitch floor to `0.05` unless Rhizosphere is active, and still left `w.receipt["camera"]` gated behind `diag_on`.
4. **[locomotion/core.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/locomotion/core.rs#L64-L115) & [play/keyboard_dispatch.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/keyboard_dispatch.rs#L239-L245):**
   - Hardcoded new spawn coordinates `(-28.0, ground, 36.0)` and yaw `-0.65`, and removed automatic `ObserveOrbit -> WalkExplore` switching on WASD.
5. **[australia_map/tile_fetcher.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/australia_map/tile_fetcher.rs#L96-L135) & `types.rs`:**
   - Flipped default `offline_tiles: true` requiring explicit `window.__webizenTileProxy = true` or `data-live-tile-proxy="1"` opt-in.
6. **[radial_orb.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ui/radial_orb.rs#L12-L335) & [hud_listeners.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ui/hud_listeners.rs#L171-L235):**
   - Added capture-phase outside-click / Escape / wheel / blur dismissal handlers and button auto-blur back to `#native-world`.
7. **[boot/portal_init.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/boot/portal_init.rs#L145-L159):**
   - Guards pure-black `[0, 0, 0]` environment fallback radiance by clamping daylight presets to `[0.26, 0.32, 0.40]`.
8. **[play/vehicle_placements.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/vehicle_placements.rs#L170-L175):**
   - Gates `rig_heave` on `rig.active` and deletes the hardcoded 3-cable `solar-dc-cable-{a,b,c}` placement injection (good cleanup, though previously hardcoded).

---

*End of Audit 05. All findings derived directly from read-only inspection of source files, binary manifests, receipts, and rendered PNG pixels.*
