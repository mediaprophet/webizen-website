# Plan 12 — Local-Session First Prompt & Track-B Execution Runbook (External GitHub Orgs + Cloudflare R2 `assets.webizen.au`)

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`)

---

## How to Use This Document

All Track-A engineering across the 5 `mediaprophet/*` repositories (**Wave 1 + Wave 2 `Plan 11` `WP-01` → `WP-49`**, including the new `synth build-cotter-watercourse` and upgraded `synth upgrade-assets` CLI subcommands) is **100% completed, supervisor-audited, and pushed to GitHub**.

Copy the fenced prompt in **Section 2** directly as your **first prompt in a local Antigravity / agent session** where your machine holds:
1. Git push credentials for the four external asset organizations (`intenteco/*`, `qualia-poiesis/*`, `humancentrichealth/*`, and `WebCivics/australian-history`), and
2. Cloudflare credentials (`wrangler` / `CLOUDFLARE_API_TOKEN` + `CLOUDFLARE_ACCOUNT_ID` or `rclone`) to provision and sync the `assets.webizen.au` Cloudflare R2 bucket.

---

## 1. Verified Remote Baseline (`mediaprophet/*` — Wave 1 + Wave 2 Pushed)

- **`mediaprophet/etalon`** (`branch: 0.0.41.6`, `08692d68dfcf3017c57196ddb680480165305b47`): 6-DOF quaternion `SO(3)` camera math, `Hor+` portrait FOV (`>= 52°`), Reverse-Z infinite projection (`perspective_rh_reverse_z_infinite`, `pose_6dof_view_projection_reverse_z`, `orbit_view_projection_hor_plus_reverse_z`), dual-convention `unproject_screen_ray`, PGA `Motor` tangent skinning + conservative AABBs, sRGB-linear alpha-coverage mip pyramids (`generate_rgba8_mip_chain_alpha_coverage`), and meandering S-bend channel-tangent `water.wgsl` flow + `RIV-03` false sawtooth foam gating.
- **`mediaprophet/qualiaDB`** (`branch: 0.0.41.6`, `983330604fce6b1ccbb7a9356ca31bd6408ea1b2`): Multi-actor palette-offset GPU PGA motor skinning (`SceneMeshAccum` + `stage_rig_motor_palette_slice_f64` + single-UBO `flush_rig_motor_palette`), native hardware compressed `BC1/3/5/7`/`ETC2`/`EAC`/`ASTC 4x4` KTX2 GPU texture residency (`4–8×` VRAM reduction) + `64 MiB` tier-clamped transcode fallback, `.10d` `TXVR` (`0x0412`) reader, `AnatomyWebGl2` `a_uv` + `sampler2D` + `drawElementsInstanced`, `SKL2` non-refusal, stowed-sentinel CSM shadow culling, `QualiaPortal::{set_scene_lights_packed, clear_scene_lights, camera_pose_vectors, set_camera_near_plane, set_ground_cutaway_opacity, update_mesh_instance_slice}`, zero-copy `.qac` `Float32Array` extraction, and all 6 WASM capability CI profiles green.
- **`mediaprophet/hypermedia-production`** (`branch: 0.0.41.6`, `e6ae57955ad7bdbfe0aaf9a3bbb2a21552220e35`):
  - `m64_domain_emitters` (`Mode 0x00` Celestial, `Mode 0x01` Flora `M64HoloRecord`, `Mode 0x02` positive-AHD Cotter Bend `catchment-600m.m64`, `Mode 0x04` Made-World `M64ShellRecord`, `Mode 0x05` Fauna/Clinical `M64BioTissueRecord`, + `validate_domain_m64_bytes`),
  - `ktx2_hmc_cooker` & `upgrade_hmc` (cooks `.hmc` PNG/JPEG textures into alpha-coverage KTX2 v2.0 mip pyramids, seals CBOR TOC `mip_prefix_lengths` + `inline_envelope`, and upgrades embedded `.m64` chunks),
  - `flora_lod_textures` & `upgrade_10d` (restores donor bark + foliage `MAT5` PBR texture digests and seals `TXVR` `0x0412` across `dist/lods/*.10d`),
  - `cotter_watercourse::build_cotter_river_water_hmc` (`610 m` `z = -305..+305 m` spline-ribbon river `.hmc` with `0.8 m` tucked bank skirts, channel-tangent flow vectors, `0` `SKL2`, `0` deleted triangles, and TOC `inline_envelope`).
- **`mediaprophet/synth`** (`branch: 0.0.41.6`, `6fdfa171267c7ef1573662f3385a768181731deb`):
  - `synth build-cotter-watercourse --out-hmc <PATH> [--out-catchment-m64 <PATH>] [--hydrology-q42 <PATH>] [--water-optics-emf <PATH>] [--chunks-per-axis <1..16>]`
  - `synth upgrade-assets --root <DIR> [--dry-run] [--subject-domain <living-taxon|manufactured-property>] [--archive-dir <DIR>] [--exclude-glob <GLOB>]... [--report-json <FILE>]` (with fixed `discover.rs` detecting missing `.hmc` TOC `mip_prefix_lengths`/KTX2, untextured flora `lods/*.10d`, and corrupt `16,512 B` `Mode 0x02` dirt-stamp `.m64` files!).
- **`mediaprophet/webizen-website`** (`branch: main`): Rebuilt `wasm-opt -Oz` `webizen_world_bg.wasm`, `56 MiB` `_site`, `CameraDirector` `380 ms` `SE(3)` SLERP transitions across all 6 camera rigs, live `hmc_physics` floating-pontoon deck & tree sway, live `PlenumWorld` `.m64` + 4-stratum `1834..2050` ground & `world_grid` `TileInstance64` placements, `RIV-06` space-return water fix, `(52, 148)` vehicle road/oval unification + uniform Jayco camper + 28-joint character/driver IK + dusk/night clustered headlights/lanterns/poles, concurrent `[slug, slug#lod2]` flora distance rings, `20 Hz` 6-DOF `AudioListener` + `.qac` `audio-cues.json`, bilateral SHA-256 `"lungs"`/`"kidneys"`, live Rhizosphere ground cutaway, and fixed `cloudflare.yml` live deploy workflow.

---

## 2. Copy-Paste First Prompt for Your Local Session

````markdown
# Mission: Execute Webizen.au Track-B External-Org Asset Regeneration, Cloudflare R2 `assets.webizen.au` Publication & SHA-256 Pin Sync (With Independent Supervisor Sign-Off)

You are running in my local environment with git push access across `mediaprophet/*`, `intenteco/*` (`C:\github\eco-intent\*` or sibling checkouts), `qualia-poiesis/*` (`C:\github\poiesis\*`), `humancentrichealth/*`, and `WebCivics/australian-history`, plus local Cloudflare (`wrangler` / R2) credentials.

All Track-A runtime, shader, GPU skinning, compressed KTX2, camera, audio, and `synth` CLI prerequisites (`Wave 1` + `Wave 2 Plan 11`, `WP-01` → `WP-49`) have ALREADY been completed, supervisor-audited, and pushed to GitHub on the `mediaprophet/*` repositories.

## 1. Mandatory Setup & Rules to Honor First
1. Pull the latest pushed commits across all 5 `mediaprophet/*` repositories before building or running `synth`:
   - `mediaprophet/etalon` -> branch `0.0.41.6` (`>= 08692d68dfcf3017c57196ddb680480165305b47`)
   - `mediaprophet/qualiaDB` -> branch `0.0.41.6` (`>= 983330604fce6b1ccbb7a9356ca31bd6408ea1b2`)
   - `mediaprophet/hypermedia-production` -> branch `0.0.41.6` (`>= e6ae57955ad7bdbfe0aaf9a3bbb2a21552220e35`)
   - `mediaprophet/synth` -> branch `0.0.41.6` (`>= 6fdfa171267c7ef1573662f3385a768181731deb`)
   - `mediaprophet/webizen-website` -> branch `main`
2. Build the `synth` CLI binary into a dedicated target directory (per `synth/GEMINI.md`, do NOT clobber `target`, `target-studio`, or any live running `synth-mcp.exe` process — use e.g. `CARGO_TARGET_DIR=C:\github\synth\target-trackb cargo build --release --bin synth`).
3. Read `webizen-website/plans/performance-and-asset-overhaul/{README.md, 03-FOLIAGE-LEAVES-AND-WATERCOURSE-PLAN.md, 04-M64-CORPUS-AND-WORLD-CONTINUITY-PLAN.md, 11-WAVE2-SEAM-COMPLETION-POLISH-AND-CLI-READINESS.md, 12-LOCAL-SESSION-TRACK-B-FIRST-PROMPT.md}` and honor all `AGENTS.md` invariants:
   - Preserve `Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0`.
   - Never use `"sovereign"` or `"self-sovereign"` anywhere in code, metadata, ontologies, or commit messages (use human-rights, fiduciary, human-agency, and Permissive Commons vocabulary).
   - Never add `Co-Authored-By` lines to git commits.
   - Never commit `.10d`, `.hmc`, `.glb`, `.bin`, `.f32`, `production/`, `packages/`, or `_site/` inside `webizen-website` (`python tooling/copy_aaa_review.py --check` must pass).
   - Use a parallel subagent swarm with disjoint repo ownership **and** require an independent **`supervisor-auditor`** subagent to verify real binary contents (`BundleReader`, `M64Reader`, `decode_10d_mesh`, CRC-32C/BLAKE3/SHA-256, HTTP `200`/`206` + CORS/CORP headers) before signing off on commits and pushes.

---

## 2. Track-B External-Org Asset Regeneration & Git Push Jobs (`WP-50`)

### Job B1 — `intenteco/cotter-bend-river` & `intenteco/cotter-bend-terrain` (`WP-12`, `WP-13`, `WP-14`)
1. Run the newly pushed `synth build-cotter-watercourse` CLI command:
   ```bash
   synth build-cotter-watercourse \
     --out-hmc <path-to-cotter-bend-river>/dist/variants/lush-woodland-water.hmc \
     --out-catchment-m64 <path-to-cotter-bend-terrain>/dist/catchment-600m.m64 \
     --hydrology-q42 <path-to-cotter-bend-river>/dist/hydrology.q42
   ```
   *(Pass `--hydrology-q42` and `--water-optics-emf` if existing files are present in `cotter-bend-river/dist/`.)*
2. Verify outputs:
   - `catchment-600m.m64` is `Mode 0x02` (`M64StrataColumnRecord`) with positive AHD river-pool datum (`elevation_datum[0] == 531.40`, `surface_elevation_mm > 525_000`), populated 6-layer soil/bedrock horizons, `bulk_shear_strength_kpa > 0`, `(52, 148)` Community Grounds pad, and S-meandering Cotter channel depth + channel-tangent `fluid_velocity_xy`.
   - `lush-woodland-water.hmc` is 4096-byte page-aligned, carries `geometry/water-surface.10d` (`610 m` `z = -305..+305 m` continuous spline ribbon, `0.8 m` tucked bank skirts, channel-tangent flow hints, `0` `SKL2`, `0` deleted triangles) and CBOR TOC `inline_envelope` (`epsilon_relative = 78.4`, `conductivity_s_per_m = 0.012`), and ensure `dist/cotter-bend-river-pbr.10d` has no `SKL2` on static water.
3. Commit and push `intenteco/cotter-bend-terrain` (`main`) and `intenteco/cotter-bend-river` (`main`).

### Job B2 — 63 `intenteco/*` Flora & Fauna Repositories (`WP-06`, `WP-11`, `WP-15`, `WP-26`)
1. Run `synth upgrade-assets` across each `intenteco/<species-slug>` repository (`--subject-domain living-taxon`):
   ```bash
   synth upgrade-assets \
     --root <path-to-eco-intent>/<species-slug> \
     --subject-domain living-taxon \
     --report-json <scratch-dir>/<species-slug>-upgrade.json
   ```
2. Verify via `supervisor-auditor`:
   - **Flora (`eucalyptus-*`, `acacia-*`, `banksia-*`, `callistemon-*`, `casuarina-*`, `lomandra-*`, `poa-*`, `dicksonia-*`, etc.):** Every `dist/lods/*-{lod1,aboveground-lod1,lod2}.10d` has restored non-zero `bark-*` and `foliage-*` `MAT5` texture digests (`0` zeroed `[0; 32]` base-color slots) + `TXVR` (`0x0412`) UV texel density hints; `.hmc` bundles carry cooked alpha-coverage KTX2 v2.0 mip pyramids + TOC `mip_prefix_lengths`; and every `16,512 B` `Mode 0x02` dirt-stamp `.m64` is replaced by a `BLAKE3`-sealed **`Mode 0x01` (`M64HoloRecord`)** `.m64`.
   - **Fauna & `homo-sapiens` (`macropus-giganteus`, `vombatus-ursinus`, `phascolarctos-cinereus`, `ornithorhynchus-anatinus`, `gymnorhina-tibicen`, `dacelo-novaeguineae`, `cacatua-galerita`, `dromaius-novaehollandiae`, `homo-sapiens`, etc.):** `SKL1`/`SKL2` skeletal sections remain intact on `dist/*-pbr.10d` and LODs, `.hmc` TOCs carry KTX2 `mip_prefix_lengths`, and `Mode 0x02` dirt-stamp `.m64` files are replaced by **`Mode 0x05` (`M64BioTissueRecord`)** `16×16×16` `LRM3` Hilbert bricks.
3. Commit and push each `intenteco/*` repository cleanly.

### Job B3 — 67 `qualia-poiesis/*` Made-World, 4 `humancentrichealth/*` Clinical & `WebCivics/australian-history` Repositories (`WP-06`, `WP-15`, `INST-01`, `INST-02`)
1. **`qualia-poiesis/*`:** Run `synth upgrade-assets --root <path-to-poiesis>/<thing-slug> --subject-domain manufactured-property --report-json <scratch-dir>/<thing-slug>-upgrade.json` so `.hmc` bundles gain KTX2 mip pyramids + TOC `mip_prefix_lengths`, `.10d` meshes gain `TXVR`, and `16,512 B` `Mode 0x02` dirt-stamp `.m64` files are replaced by **`Mode 0x04` (`M64ShellRecord`)** watertight B-Rep shells (`Mode 0x00` `M64PointRecord` for celestial bodies). Commit and push each `qualia-poiesis/*` repo.
2. **`humancentrichealth/*` (`anatomyAtlas-heart`, `anatomyAtlas-brain`, `anatomyAtlas-lungs`, `anatomyAtlas-viscera-skeleton`):** Run `synth upgrade-assets --root <repo> --subject-domain living-taxon` so `heart.m64` and sibling organ `.m64` files become **`Mode 0x05` (`M64BioTissueRecord`)** anatomical tissue bricks, cook `.hmc` KTX2 mip pyramids, record exact SHA-256 digests for every `dist/*-hero-v2-emf.10d` organ file (including bilateral `lung-left`/`lung-right` and `kidney-left`/`kidney-right`), commit, and push.
3. **`WebCivics/australian-history` (`INST-02`):** Publish/verify all 11 archival GIS map plates (`1834`–`1876`) under `exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/*.png` so `history_dossier.rs` Tab 2 (`"11 GIS Maps"`) loads all 11 PNGs with HTTP `200` (`0` 404s).

---

## 3. Job B4 — Provision & Sync Cloudflare R2 CDN (`https://assets.webizen.au`) (`WP-10`)

> **CRITICAL `COEP: require-corp` REQUIREMENT:** `webizen.au` serves `Cross-Origin-Embedder-Policy: require-corp`. Browsers block **100%** of WASM `fetch()` Range requests and `<img crossorigin="anonymous">` loads from `https://assets.webizen.au` unless BOTH CORS (`Range`/`Content-Range`) and `Cross-Origin-Resource-Policy: cross-origin` are served by `assets.webizen.au`!

1. Provision Cloudflare R2 bucket `webizen-assets` bound to custom domain `https://assets.webizen.au`.
2. Apply R2 Bucket CORS Policy:
   ```json
   [
     {
       "AllowedOrigins": [
         "https://webizen.au",
         "https://www.webizen.au",
         "https://mediaprophet.github.io",
         "http://localhost:8080",
         "http://127.0.0.1:8080"
       ],
       "AllowedMethods": ["GET", "HEAD"],
       "AllowedHeaders": ["Range", "If-None-Match", "Accept"],
       "ExposeHeaders": ["Content-Length", "Content-Range", "Accept-Ranges", "ETag"],
       "MaxAgeSeconds": 86400
     }
   ]
   ```
3. Configure Cloudflare Response Header Transform Rule for `hostname eq "assets.webizen.au"`:
   - `Cross-Origin-Resource-Policy: cross-origin`
   - `Cache-Control: public, max-age=31536000, immutable`
   - `X-Content-Type-Options: nosniff`
4. Sync verified `dist/` trees to R2 preserving canonical prefixes:
   - `intenteco/<slug>/dist/...` -> `s3://webizen-assets/intenteco/<slug>/dist/...`
   - `poiesis/<slug>/dist/...` -> `s3://webizen-assets/poiesis/<slug>/dist/...`
   - `humancentrichealth/<slug>/dist/...` -> `s3://webizen-assets/humancentrichealth/<slug>/dist/...`
   - `WebCivics/australian-history/...` -> `s3://webizen-assets/WebCivics/australian-history/...`
5. Verify live HTTP/3 + Range + COEP headers:
   ```bash
   curl -I -H "Origin: https://webizen.au" -H "Range: bytes=0-4095" \
     https://assets.webizen.au/intenteco/cotter-bend-river/dist/variants/lush-woodland-water.hmc
   ```
   Must return `206 Partial Content`, `Access-Control-Allow-Origin: https://webizen.au`, `Access-Control-Expose-Headers: ... Content-Range ...`, and `Cross-Origin-Resource-Policy: cross-origin`.

---

## 4. Job B5 — Sync Updated SHA-256 Digests & Activate `data-asset-cdn` in `mediaprophet/webizen-website`

1. Update all regenerated `.10d` / `.hmc` / `.m64` / `.q42` SHA-256 digests and byte lengths across `webizen-website`:
   - `data/ewm/catalog.q42`, `data/ewm/species-catalog.q42`, `data/ewm/realms/*.{n3,q42}`, `data/publications/aaa/terrain-model-v2/scene.json`, `evidence/aaa-data/handoff.json`, `tooling/native-host/production-handoff.json`, `native/world-host/src/lib.rs` (update canonical `lush-woodland-water.hmc` vertex/triangle count assertion to match the `610 m` spline-ribbon mesh), and discrete clinical organ SHA-256 pins in `native/world-host/src/runtime/play.rs` (`humancentrichealth_asset_spec`).
2. Add `data-asset-cdn="https://assets.webizen.au"` on `<canvas id="native-world">` across `site/index.html` and sibling world pages (retaining automatic `raw.githubusercontent.com` fallback).
3. Run full verification:
   - `cargo test --manifest-path native/world-host/Cargo.toml --lib --locked`
   - Rebuild WASM + `wasm-opt -Oz` + `receipt.py` if any Rust files in `native/world-host/src` were updated
   - `python tooling/copy_aaa_review.py --check`
   - `python tooling/build_pages.py` (then clean `_site/`)
4. Have the independent **`supervisor-auditor`** verify every org push, R2 `206` + `CORP: cross-origin` header, `.m64` mode/CRC, `.hmc` TOC `mip_prefix_lengths`/`inline_envelope`, and `webizen-website` SHA-256 pin before committing and pushing `mediaprophet/webizen-website` `main`.
````
