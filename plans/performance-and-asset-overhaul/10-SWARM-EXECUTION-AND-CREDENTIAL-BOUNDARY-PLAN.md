# Plan 10 — Swarm Execution Plan, Independent Supervisor Protocol & Credential Boundary (`WP-01` → `WP-36`)

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`)

---

## 1. Verified Git Push & Credential Boundary

Direct `git push --dry-run` and toolchain probing confirmed the exact execution boundary for this remote session:

### 1.1 Track A — Full Read/Write/Compile/Test/Push Access Here (`mediaprophet/*`)
- **`mediaprophet/etalon`** (`branch: 0.0.41.6`) — **Full `git push` access**
- **`mediaprophet/qualiaDB`** (`branch: 0.0.41.6`) — **Full `git push` access**
- **`mediaprophet/hypermedia-production`** (`branch: 0.0.41.6`) — **Full `git push` access**
- **`mediaprophet/synth`** (`branch: 0.0.41.6`) — **Full `git push` access**
- **`mediaprophet/webizen-website`** (`branch: main`) — **Full `git push` access** (pushing `main` triggers GitHub Actions / Cloudflare Workers deployment to **`webizen.au`** and GitHub Pages!)
- **Toolchain Verified:** `rustc 1.100.0` (`wasm32-unknown-unknown` + `x86_64-unknown-linux-gnu`), `wasm-bindgen-cli = 0.2.129`, `wasm-opt` (`v133`), `cargo-nextest`, `python3 3.12`, `node`.

### 1.2 Track B — Local-Session Handoff (Requires External Org / Cloud Credentials)
The remote VM's GitHub OAuth token is scoped to `mediaprophet/*` and returns HTTP `403` on external GitHub organizations, and Cloudflare R2 bucket creation requires local Cloudflare admin credentials:
1. **External Asset Org Pushes (`HTTP 403` from remote VM):**
   - `intenteco/*` (`cotter-bend-river`, `cotter-bend-terrain`, and 63 flora/fauna repositories)
   - `qualia-poiesis/*` (67 made-world vehicle/building/camp/space repositories)
   - `humancentrichealth/*` (4 anatomical repositories)
   - `WebCivics/australian-history` (historical 1834–1866 assets)
2. **Cloudflare R2 Bucket Provisioning & Upload (`CLOUDFLARE_API_TOKEN` / `rclone`):**
   - Creating and syncing `assets.webizen.au` R2 bucket (`WP-10`).

> [!IMPORTANT]
> **Turnkey Local Handoff Strategy:** All compiler/packager code (`synth`, `hypermedia-production`) and batch regeneration scripts needed for Track B will be implemented, tested, Supervisor-audited, and pushed into `mediaprophet/*` during Track A, alongside runtime backward-compatibility fallbacks in `qualiaDB` and `webizen-website` so `webizen.au` works immediately against *existing* remote assets **and** automatically upgrades to KTX2 mip-pyramids, rebuilt `.m64`s, and `assets.webizen.au` as soon as Track B runs locally.

---

## 2. Complete Work-Packet Classification (`WP-01` → `WP-36`)

| Work Packet | Summary | Track | Swarm Wave & Owner |
| :--- | :--- | :---: | :--- |
| **`WP-01`** | 5-tier WebGPU `GPUAdapter` probing (`TierA_Discrete` vs `TierB_IntegratedLaptop`), laptop SSAO/DPR/water-tier fix, frame-loop `PlenumQualityGovernor` | **Track A** | Wave B1 (`world-host` Graphics/Boot Worker) |
| **`WP-02`** | Debounce `hmc_zone_loader` `force_tick` storm, per-texture RAF yields, skip `CpuBodyMesh::decimate` on GPU, gate `1 Hz` N3/JSON DOM serialization | **Track A** | Wave A2 (`qualiaDB`) + Wave B2 (`world-host` Stream Worker) |
| **`WP-03`** | Fix `select_species_lod_asset` (`aboveground_lod1` bug) so close-up trees load textured `<species>.10d` (`foliage-albedo.png`) & distant/mobile rings load `LOD2` | **Track A** | Wave B2 (`world-host` Stream Worker) |
| **`WP-04`** | `wasm-opt -Oz` build pipeline, single-LOD `.hmc` fetch (skipping unused `.emf`/`.m64`/`.qac` on web), prune `183 MB` `evidence/`+`migration/` from `_site`, immutable `Cache-Control` | **Track A** | Wave B2 + Wave B5 (`world-host` Build & Site Worker) |
| **`WP-05`** | `.10d` `TXVR` (`32 B/slot` UV texel density) section & `MAT4` `logical_texture_id` reader/writer support | **Track A** | Wave A2 (`qualiaDB`) + Wave C1 (`synth`/`hypermedia-production`) |
| **`WP-06`** | `.hmc` (`QBDL`) KTX2 prefix-range mip-pyramid (`bc.ktx2`/`mobile.ktx2` + `inline_envelope`) bundler & `etalon-render::texture_codec` wiring in `QualiaPortal` | **Track A** | Wave A1/A2 (`etalon`/`qualiaDB`) + Wave C1 (`synth`) |
| **`WP-07`** | Continuous `min(DeviceCeiling, ScreenSpaceDemand)` distance ring selector (`[lod0, lod1, lod2, impo]`) + retreat mip downgrade/eviction | **Track A** | Wave A2 (`qualiaDB`) + Wave B2 (`world-host` Stream Worker) |
| **`WP-08`** | Sub-allocated incremental `PortalGpu` mesh slabs (`append_organ_slot` / `free_organ_slot`) replacing full-world mesh rebuilds | **Track A** | Wave A1/A2 (`etalon` + `qualiaDB` Portal Worker) |
| **`WP-09`** | Single-copy WASM asset buffer lifecycle (dropping staging `Vec<u8>` bytes after GPU upload) | **Track A** | Wave B2 (`world-host` Stream Worker) |
| **`WP-10`** | First-party `assets.webizen.au` CDN URL resolver support (`world-host` Track A) + Cloudflare R2 bucket provisioning/sync (**Track B local creds**) | **Split A/B** | Wave B2 (URL resolver) + **Track B** (R2 upload) |
| **`WP-11`** | Flora LOD/bark KTX2 + alpha-coverage mip generator (`Track A` in `etalon`/`synth`) + pushing re-exported `.10d`/`.hmc` to 63 `intenteco/*` flora repos (**Track B**) | **Split A/B** | Wave A1/C1 (Code) + **Track B** (`intenteco/*` push) |
| **`WP-12`..`13`** | Channel-tangent water flow + `DeviceTier` `water.wgsl` scaling + `set_space_water_hidden` fix + spline-ribbon generator (`Track A`) + pushing `cotter-bend-river` `.hmc` (**Track B**) | **Split A/B** | Wave A1/B2/C1 (Code) + **Track B** (`intenteco/cotter-bend-river` push) |
| **`WP-14`..`15`** | Domain-authentic `.m64` (`Mode 0x01/0x02/0x04/0x05`) emitters in `synth`/`hypermedia-production` (`Track A`) + pushing `.m64` across 136 asset org repos (**Track B**) | **Split A/B** | Wave C1 (Generators) + **Track B** (Org repo pushes) |
| **`WP-16`** | Wire `M64Reader` decoder into `tile_region.rs` & `plenum_world.rs`; unify `(354, 56)` vs `CG_TERRACE_ANCHOR (52, 148)` & deduplicate camper uploads | **Track A** | Wave B4 (`world-host` World/Terrain/Physics Worker) |
| **`WP-17`** | Fix P0 WebGL2 cold-boot crash (`boot.rs:498` / `textures::hydrate`), add `AnatomyWebGl2` `a_uv` + `sampler2D` + instancing, fix `4 MiB` `PORTAL_TEXTURE_DECODE_LIMITS` | **Track A** | Wave A2 (`qualiaDB` WebGL2/Texture Worker) + Wave B1 (`boot.rs`) |
| **`WP-18`** | Wire `foliage_lod.wgsl`, `sggx_microflake.wgsl`, `cluster_light.wgsl` (headlights/lanterns/poles), `instance_cull_indirect.wgsl`, and `mip_generate.wgsl` in `PortalGpu` | **Track A** | Wave A2 (`qualiaDB` Render Pipeline Worker) |
| **`WP-19`** | Unify `AnvilHostProfile` (`H0–H5`) with `DeviceTier` & live `PortalGpu` pipeline overrides | **Track A** | Wave B1 (`world-host` Graphics/Anvil Worker) |
| **`WP-20`** | Wire `hmc_physics.rs` (OBB building collisions, `river-pontoon` buoyancy, wading, tree sway, ISO-Skid `BayBus`) into live tick & remove fake `world_grid.rs` boot probes | **Track A** | Wave B4 (`world-host` World/Terrain/Physics Worker) |
| **`WP-21`** | Reverse-Z Infinite-Depth projection in `etalon-render`/`PortalGpu` + `WGS84 ↔ ECEF ↔ ENU` floating origin (`ocs_frames.rs`), removing Cotter sine waves from generic controller | **Track A** | Wave A1/A2 (`etalon`/`qualiaDB`) + Wave B4 (`world-host`) |
| **`WP-22`** | Live WebGPU compilation & execution of `etalon_tile_emf_v1_1.wgsl` toroidal clipmap + selective `30 cm` neutral base-tile instancing | **Track A** | Wave A2 + Wave B4 (`world-host` World/Terrain Worker) |
| **`WP-23`** | Unified Four-Stratum Bitemporal Earth Clock (`ValidTime`, `TransactionTime`, `ScenarioBranch`, reversible `Mode 0x03` earthwork modifiers, `epistemic_grid.rs`) | **Track A** | Wave B4 (`world-host` World/Terrain Worker) |
| **`WP-24`** | Multi-biome Australian procedural/DEM `.m64` tile generator (`Track A` in `synth`/`world-host`) + global R2 planetary tile pack publication (**Track B**) | **Split A/B** | Wave B4/C1 (Code) + **Track B** (R2 tile pack upload) |
| **`WP-25`** | Wire GPU PGA-motor vertex skinning (`upload_rig_motor_palette`), delete `60 Hz` full-world `Aabb` CPU scan, skip hidden actors, stop invalidating async GPU picking | **Track A** | Wave A1/A2 (`etalon` + `qualiaDB` Animation Worker) |
| **`WP-26`** | Admit `SKL2` alongside `SKL1` (`0` mesh refusals!), wire `character.rs` 28-joint terrain/steering-wheel IK, fix root-joint matching & `fauna_skl1_rigger` tooling | **Track A** | Wave A2 (`qualiaDB`) + Wave B3 (`world-host` Gameplay Worker) |
| **`WP-27`** | Collapse 3 concurrent `60 Hz` RAF loops into 1 zero-heap scheduler (`Arc<OcsFrameTree>`, dirty-instance slice updates, `<= 0.0101` stowed culling) | **Track A** | Wave B3 (`world-host` Frame-Loop & Gameplay Worker) |
| **`WP-28`** | `.m64`-coupled fauna wet/dry boundaries & avian AGL flight altitudes, `reference_terrain_surface_y` walker fix, `DriveRegion` tap-to-walk & vehicle obstacles | **Track A** | Wave B3 (`world-host` Gameplay Worker) |
| **`WP-29`** | Zero-copy `Float32Array` `.qac` decode + LRU `AudioBuffer` cache, 3D HRTF `PannerNode` + `AudioListener` sync, SPL/ducking supervisor, orbit-aware silence (`Track A`; new org `.qac` pushes = `Track B`) | **Split A/B** | Wave A2 + Wave B5 (`species.rs` / audio) |
| **`WP-30`** | Aspect-adaptive `Hor+` portrait FOV (`>= 52°` horizontal FOV) + `QualiaPortal::set_camera_fov` across all modes & `window.resize` | **Track A** | Wave A1/A2 (`etalon`/`qualiaDB`) + Wave B3 (`CameraDirector`) |
| **`WP-31`** | Dynamic mouse/touch modality (fixing Dell touchscreen laptops), `100dvh` non-overlapping mobile HUD, 2-finger pinch-zoom, trackpad `wheel` norm, WebGPU `device.lost` auto-recovery & clamped `resize` | **Track A** | Wave B5 (`world-host` UI/Input/Lifecycle Worker) |
| **`WP-32`** | Fix `100%` clinical organ `-hero-v2-emf.10d` URLs, historical GIS map-plate `fetch`->Blob fallback, persistent compiled VibeScript modules, GPU `HardingFlashGuard` & Rhizosphere X-Ray, and broken `site/*.html` routes | **Track A** | Wave B5 (`world-host` Instruments & Site Worker) |
| **`WP-33`** | First-class 6-DOF camera pose (`set_camera_pose_6dof(eye, quat, fov_y, near)` + `screen_ray`) in `etalon-render` & `QualiaPortal`, deleting `runtime.rs:601`'s `.max(2.0)` clamp | **Track A** | Wave A1/A2 (`etalon` + `qualiaDB` Camera Worker) |
| **`WP-34`** | Single authoritative `CameraDirector` (`SE(3)` SLERP mode/place transitions, wrapped `[-π, +π]` yaw, restored `observer_saved`, yaw-aligned non-ratcheting orbit pan) | **Track A** | Wave B3 (`world-host` Camera & Gameplay Worker) |
| **`WP-35`** | 6 physical camera rigs (cursor-centric `0.25 m..400,000 km` orbit, zero-offset 1st-person head, over-shoulder 3rd-person + head-dither, chassis-parented cockpit/bonnet + `±115°` head-look, 6-DOF banking craft, bounding-sphere framing) | **Track A** | Wave B3 (`world-host` Camera & Gameplay Worker) |
| **`WP-36`** | 5-ray 3D spring-arm whisker camera occlusion solver against `.m64` terrain + `hmc_physics` OBB buildings/campers/trunks (zero wall blindness, zero `79°` pitch-whip) | **Track A** | Wave B3 + Wave B4 (`CameraDirector` + `hmc_physics`) |

---

## 3. Swarm Topology & Independent Supervisor Sign-Off Protocol

```mermaid
flowchart TD
    Coord["Coordinator Agent (Serial Git, Cross-Crate Integration & WASM Packaging)"] --> WaveA
    subgraph WaveA["Swarm Wave A — Engine Foundation (etalon + qualiaDB @ 0.0.41.6)"]
        WA1["Worker A1: etalon-render (6-DOF Reverse-Z Hor+ Camera, KTX2/Alpha-Mip Codec, Skeletal Bounds)"]
        WA2["Worker A2: qualia-core-db Render/Portal (WebGL2 UV/Tex/Instancing, 4 MiB Limit, GPU Motor Skinning, Non-Invalidating Pick, Incremental Slabs, Shaders, Zero-Copy .qac)"]
    end
    WaveA --> SupA["SUPERVISOR AGENT GATE 1: Diff Audit + Zero-Facade Check + cargo test/check (x86_64 & wasm32) -> Push etalon & qualiaDB 0.0.41.6"]
    SupA --> WaveB
    subgraph WaveB["Swarm Wave B — Disjoint Parallel Workers in webizen-website"]
        WB1["Worker B1: Hardware Probing, Anvil H0-H5 Unification, WebGL2 Boot & Frame Governor (graphics.rs, boot.rs, anvil_output_guard.rs, plenum_render_governor.rs)"]
        WB2["Worker B2: Adaptive Distance*Device Streaming, Single-LOD HMC, Leaf LOD0 Fix & Single-Copy RAM (stream/*, hmc_zone_loader.rs, textures.rs, dynamic_world.rs)"]
        WB3["Worker B3: Single 60 Hz Loop, CameraDirector + 6 Rigs + 3D Whisker Arm, Character IK & Fauna Continuity (camera_director.rs, camera_boundary.rs, locomotion.rs, vehicle_camera.rs, character.rs, play.rs, instances.rs)"]
        WB4["Worker B4: Live hmc_physics, M64Reader Ground Unification, GPU Clipmap & 4-Stratum Bitemporal Earth (hmc_physics.rs, tile_region.rs, plenum_world.rs, world_grid.rs, epistemic_grid.rs, celestial_bodies.rs)"]
        WB5["Worker B5: Compiled VibeScript, Zero-Copy 3D HRTF .qac Audio, Mobile/Laptop UI+Pinch, device.lost Recovery, Anatomy/History/Instruments & site/*.html + build_pages.py"]
    end
    WaveB --> WaveC["Swarm Wave C — Synth & Hypermedia-Production Packagers (KTX2 Mip-Prefix .hmc, Domain .m64 Emitters & Local Track-B Batch Script)"]
    WaveC --> SupFinal["SUPERVISOR AGENT GATE 2: Full Cross-Repo Audit + Unit Tests + Release WASM Build + wasm-opt -Oz + receipt.py + copy_aaa_review.py --check + build_pages.py"]
    SupFinal --> Push["Git Commit & Push: etalon, qualiaDB, hypermedia-production, synth (0.0.41.6) & webizen-website (main -> live webizen.au)"]
```

### Mandatory Supervisor Agent Sign-Off Checklist (Enforced at Every Gate)
The dedicated **`supervisor-auditor`** subagent operates independently of the authoring workers and **must reject any wave** that fails any of these 7 checks:
1. **Zero Receipt-Only Facades:** Every fixed subsystem must execute real GPU/WebAudio/physics/camera operations—writing JSON fields or DOM `data-*` attributes without mutating live renderer/simulation state is an automatic **FAIL**.
2. **Compilation & Target Parity:** `cargo check` and `cargo test` must pass on `x86_64-unknown-linux-gnu` **and** `cargo build --target wasm32-unknown-unknown --release` must compile cleanly with `0` errors.
3. **Regression Verification Against Reported Bugs:** Explicitly verify the code lines fixing `boot.rs:498` WebGL2 crash, `PORTAL_TEXTURE_DECODE_LIMITS` `4 MiB` trap, `runtime.rs:601` `.max(2.0)` camera clamp, `public-construct.vibe` yaw-aligned non-ratcheting pan, `runtime.rs:1298` wrapped yaw, `animated_upload.rs:128` `Aabb` scan & pick invalidation, `scene_mesh.rs:152` `SKL2` admission, `select_species_lod_asset` leaf texture fix, `play.rs:121` `-hero-v2-emf.10d` organs, single `60 Hz` RAF loop, `Hor+` portrait FOV, Dell laptop `TierB` + dynamic mouse/touch modality, and WebGPU `device.lost` recovery.
4. **Licensing & Human-Rights Vocabulary Compliance:** Verify `CC BY-NC-ND 4.0` headers (Timothy Charles Holborn) on new `mediaprophet/*` files, zero forbidden terminology (`"sovereign"` / `"self-sovereign"`), and no Co-Authored-By AI lines in git commits.
5. **WASM Binary & Asset Budget Gate:** Verify `wasm-bindgen 0.2.129` + `wasm-opt -Oz` output shrinks `webizen_world_bg.wasm` substantially below `25.13 MB`, `receipt.py` updates `runtime-identity.json` digests cleanly, `python3 tooling/copy_aaa_review.py --check` exits `0`, and `python3 tooling/build_pages.py` produces a pruned `_site` (`< 75 MiB`, zero `> 25 MiB` files, immutable `Cache-Control` on fingerprinted/content-addressed assets).
6. **Cross-Repo Pin Integrity:** When `etalon` and `qualiaDB` are pushed to `origin/0.0.41.6`, verify their exact pushed git SHA-1s are recorded accurately before building and pushing `webizen-website` `main`.
7. **Clean Git Working Trees:** `git status` across all 5 `mediaprophet/*` repositories must show zero untracked scratch artifacts or uncommitted changes prior to sign-off.

---

## 4. Wave-1 Execution Ledger & Wave-2 / Track-B Continuation (`2026-12-23`)

### 4.1 Pushed Wave-1 + `WP-37` Commits (`mediaprophet/*`)
- **`mediaprophet/etalon`** (`branch: 0.0.41.6`): `b147359` — Passed **Supervisor Gate 1A** (`240/240` unit tests, `wasm32` check, `clippy -D warnings`, `33/33` executed GitHub Actions CI jobs).
- **`mediaprophet/qualiaDB`** (`branch: 0.0.41.6`): `0e6d75ca` + `WP-37` follow-up — Passed **Supervisor Gate 1B** (`51/51` render/portal tests + all `6/6` GitHub Actions WASM capability profiles: `portal`, `webizen-lite-wasm`, `wasm-webcivics`, `wasm-logic`, `wasm-scientific`, `wasm-llm`).
- **`mediaprophet/hypermedia-production`** (`branch: 0.0.41.6`): `fc1a5ac` — Passed **Supervisor Gate 1B** (`33/33` domain `.m64`, `.hmc` TOC, flora LOD texture, Cotter watercourse & `1,186`-morphism catalog tests).
- **`mediaprophet/synth`** (`branch: 0.0.41.6`): `cba33bb` + `etalon` `b147359` pin — Passed **Supervisor Gate 1B** (`cargo check --lib` green; zero Track-B scripts or external-org mutations created in Wave 1).
- **`mediaprophet/webizen-website`** (`branch: main`): `fcd6c1b` (plan pack), `75e462f` (full runtime, static HTML fixes & `13.63 MB` WASM) + `WP-37` (`cloudflare.yml` job-env deploy fix & `/pkg/native-world/*` cache coherence) — Passed **Final Supervisor Gate 2** (`101/101` native unit tests, `copy_aaa_review.py --check`, `build_pages.py` `56.02 MiB` `_site` with `0` files `> 25 MiB`).

### 4.2 Continuation Plans
- **Remaining Pushable `mediaprophet/*` Seam Completions, Multi-Actor GPU Skinning/Compressed-KTX2/Cluster-Lights/Reverse-Z Polish & `synth` CLI Subcommands (`WP-38` → `WP-50`):** See **[Plan 11 — Post-Wave-1 Fresh-Eyes Audit, Seam Completion, GPU Polish & `synth` Track-B CLI Readiness](11-WAVE2-SEAM-COMPLETION-POLISH-AND-CLI-READINESS.md)**.
- **Turnkey Local-Session First Prompt & External-Credential Track-B Runbook (`intenteco/*`, `qualia-poiesis/*`, `humancentrichealth/*`, `WebCivics/australian-history`, Cloudflare R2 `assets.webizen.au`):** See **[Plan 12 — Local-Session First Prompt & Track-B Execution Runbook](12-LOCAL-SESSION-TRACK-B-FIRST-PROMPT.md)**.
