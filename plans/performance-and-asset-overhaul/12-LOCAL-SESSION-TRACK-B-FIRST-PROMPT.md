# Plan 12 — Local-Session First Prompt & Track-B Execution Runbook (External GitHub Orgs + Cloudflare R2 `assets.webizen.au`)

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`)

---

## How to Use This Document

Copy the fenced prompt in **Section 2** directly as your **first prompt in a local Antigravity / agent session** where your machine holds:
1. Git push credentials for the four external asset organizations (`intenteco/*`, `qualia-poiesis/*`, `humancentrichealth/*`, and `WebCivics/australian-history`), and
2. Cloudflare credentials (`wrangler` / `CLOUDFLARE_API_TOKEN` + `CLOUDFLARE_ACCOUNT_ID` or `rclone`) to provision and sync the `assets.webizen.au` Cloudflare R2 bucket.

> [!IMPORTANT]
> **Recommended Sequence Before Running Track B Locally:**
> Run **[Plan 11 (`WP-38` → `WP-50`)](11-WAVE2-SEAM-COMPLETION-POLISH-AND-CLI-READINESS.md)** in the remote `mediaprophet/*` swarm first (or let the local session execute `WP-49`/`WP-50` first if starting immediately locally). Specifically, `WP-49` fixes `synth/src/upgrade_assets/discover.rs` (which otherwise classifies existing `WP-SOTA-23` `.hmc` and untextured `lods/*.10d` files as `UpToDate`) and wires `build_cotter_river_water_hmc`, `preserve_flora_lod_textures_10d`, PNG→KTX2 mip-prefix cooking, and `m64_domain_emitters` directly into `synth` CLI subcommands! The prompt below explicitly handles **both** cases (whether `Plan 11` has already been pushed or not).

---

## 1. Current Verified Remote Baseline (`mediaprophet/*`)

All 5 `mediaprophet/*` repositories have already completed Wave 1 (with independent `supervisor-auditor` sign-off and passing CI/deploy checks):
- **`mediaprophet/etalon`** (`branch: 0.0.41.6`, `b147359`+): 6-DOF quaternion `SO(3)` camera math, `Hor+` portrait FOV (`>= 52°`), planetary screen-ray unprojection, PGA `Motor` linear tangent skinning + conservative AABBs, and sRGB-linear alpha-coverage mip-chain generation (`generate_rgba8_mip_chain_alpha_coverage`).
- **`mediaprophet/qualiaDB`** (`branch: 0.0.41.6`, `0e6d75ca`+): `64 MiB` texture decode limit, device-tier texture downsampling & KTX2 mip-window transcode (`BC1/3/5/7`, `ETC2`, `EAC RG11`, `ASTC 4x4`), `evict_texture`, `AnatomyWebGl2` `a_uv` + `sampler2D` + hardware instancing, `SKL2` non-refusal, subrange-only `Aabb` without GPU pick invalidation, 6-DOF `Hor+` `QualiaPortal` camera APIs, zero-copy `.qac` `Float32Array` extraction, and all 6 WASM capability CI profiles green.
- **`mediaprophet/hypermedia-production`** (`branch: 0.0.41.6`, `fc1a5ac`):
  - `crates/asset-production-vibe/src/m64_domain_emitters/` (`Mode 0x00` Celestial, `Mode 0x01` Flora `M64HoloRecord`, `Mode 0x02` positive-AHD Cotter Bend `catchment-600m.m64` `M64StrataColumnRecord`, `Mode 0x04` Made-World `M64ShellRecord`, `Mode 0x05` Fauna/Clinical `M64BioTissueRecord`, plus fail-closed `validate_domain_m64_bytes`),
  - `crates/asset-production-vibe/src/hmc_toc_metadata.rs` (`.hmc` `QBDL` CBOR TOC `mip_prefix_lengths`, `mip_prefix_sha256`, `uv_texels_per_meter`, freshwater `inline_envelope` `epsilon_relative = 78.4` / `conductivity_s_per_m = 0.012`, and `.10d` `TXVR` `0x0412` codec),
  - `crates/asset-production-vibe/src/flora_lod_textures.rs` + `foliage_aggregate.rs` + `boolean_and_simplify.rs` (preserving bark + foliage `MAT5` texture digests and UVs across `lod1`/`aboveground-lod1`/`lod2`),
  - `crates/asset-production-vibe/src/cotter_watercourse.rs` (`build_cotter_river_water_hmc`: `610 m` `z = -305..+305 m` spline-ribbon river mesh with `0.8 m` tucked bank skirts, channel-tangent flow vectors, `0` `SKL2`, `0` deleted triangles, and TOC `inline_envelope`).
- **`mediaprophet/synth`** (`branch: 0.0.41.6`, `cba33bb`+): Enriched `.hmc` TOC packaging (`src/production/package.rs`) and fail-closed domain `.m64` validation (`src/model_validation.rs`).
- **`mediaprophet/webizen-website`** (`branch: main`, `75e462f`+): Rebuilt `13.63 MB` (`-45.8%`) `webizen_world_bg.wasm`, `56.02 MiB` (`-71.4%`) `_site`, `<canvas data-asset-cdn="https://assets.webizen.au">` R2 HTTP/3 priority with automatic `raw.githubusercontent.com` fallback, single-LOD `.hmc` range streaming, `TierB` laptop / `TierC` mobile scaling, 6-DOF camera rigs, dynamic laptop/mobile input, zero-copy 3D HRTF `.qac` audio, `-hero-v2-emf.10d` clinical organs, and fixed `cloudflare.yml` live deploy workflow.

---

## 2. Copy-Paste First Prompt for Your Local Session

````markdown
# Mission: Execute Webizen.au Track-B External-Org Asset Regeneration, Cloudflare R2 `assets.webizen.au` Publication & SHA-256 Pin Sync (With Independent Supervisor Sign-Off)

You are running in my local environment with git push access across `mediaprophet/*`, `intenteco/*` (`C:\github\eco-intent\*` or sibling checkouts), `qualia-poiesis/*` (`C:\github\poiesis\*`), `humancentrichealth/*`, and `WebCivics/australian-history`, plus local Cloudflare (`wrangler` / R2) credentials.

## 1. Mandatory Context & Rules to Read First
1. Pull the latest branches across the 5 core `mediaprophet/*` repositories before touching any code or assets:
   - `mediaprophet/etalon` -> branch `0.0.41.6`
   - `mediaprophet/qualiaDB` -> branch `0.0.41.6`
   - `mediaprophet/hypermedia-production` -> branch `0.0.41.6`
   - `mediaprophet/synth` -> branch `0.0.41.6`
   - `mediaprophet/webizen-website` -> branch `main`
2. Read the master planning pack in `webizen-website/plans/performance-and-asset-overhaul/`:
   - `README.md`
   - `03-FOLIAGE-LEAVES-AND-WATERCOURSE-PLAN.md`
   - `04-M64-CORPUS-AND-WORLD-CONTINUITY-PLAN.md`
   - `10-SWARM-EXECUTION-AND-CREDENTIAL-BOUNDARY-PLAN.md`
   - `11-WAVE2-SEAM-COMPLETION-POLISH-AND-CLI-READINESS.md`
   - `12-LOCAL-SESSION-TRACK-B-FIRST-PROMPT.md`
3. Honor every `AGENTS.md` rule across all workspaces:
   - Preserve `Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0`.
   - Never use `"sovereign"` or `"self-sovereign"` anywhere in code, metadata, ontologies, or commit messages (use human-rights, fiduciary, human-agency, and Permissive Commons vocabulary).
   - Never add `Co-Authored-By` lines to git commits.
   - Never commit `.10d`, `.hmc`, `.glb`, `.bin`, `.f32`, `production/`, `packages/`, or `_site/` inside `webizen-website` (`python tooling/copy_aaa_review.py --check` must pass).
   - Use a parallel subagent swarm with disjoint repo/file ownership **and** require an independent **`supervisor-auditor`** subagent to verify real binary contents (`BundleReader`, `M64Reader`, `decode_10d_mesh`, CRC-32C/BLAKE3/SHA-256, HTTP `200`/`206` + CORS/CORP headers) before signing off on commits and pushes.

---

## 2. Step 0 — Verify or Complete `synth` CLI Plumbing (`Plan 11` `WP-49` & `WP-50`)
Check whether `Plan 11` (`WP-49` & `WP-50`) has already landed on `mediaprophet/synth` (`0.0.41.6`) and `mediaprophet/hypermedia-production` (`0.0.41.6`). If not yet landed, implement and test `WP-49` first in `synth` + `hypermedia-production`:
1. **`synth/src/upgrade_assets/discover.rs` (`inspect_hmc_state`, `inspect_10d_state`, `AssetArtifactKind::M64`):**
   - Do NOT classify an `.hmc` bundle as `UpToDate` unless its CBOR TOC carries `hmc_toc_metadata` (`mip_prefix_lengths` on `.ktx2` texture entries and `inline_envelope` on `.emf` entries) AND its textures include KTX2 mip pyramids (`bc.ktx2` + `mobile.ktx2`).
   - Do NOT classify a flora `dist/lods/*.10d` file as `UpToDate` if its `MAT5` `base_color_texture` digest is `[0; 32]` while sibling `dist/<species>.10d` or `dist/<species>-pbr.10d` carries non-zero bark/foliage texture digests.
2. **Wire the Already-Pushed `hypermedia-production` (`fc1a5ac`) Builders into `synth` CLI:**
   - `asset_production_vibe::cotter_watercourse::build_cotter_river_water_hmc` -> expose via `synth` CLI to regenerate `cotter-bend-river/dist/variants/lush-woodland-water.hmc` (`610 m` spline-ribbon watercourse, `0.8 m` tucked bank skirts, channel-tangent flow vectors, `0` `SKL2`, `0` deleted triangles, TOC `inline_envelope` `epsilon_relative = 78.4` / `conductivity_s_per_m = 0.012`).
   - `asset_production_vibe::m64_domain_emitters::{build_cotter_bend_catchment_m64, build_flora_holo_m64, build_fauna_or_anatomy_bio_tissue_m64, build_made_world_shell_m64, build_celestial_point_m64, validate_domain_m64_bytes}` -> emit & validate domain-authentic `.m64` files (replacing all copy-pasted `16,512 B` `Mode 0x02` dirt-patch `.m64` stamps on non-terrain entities!).
   - `asset_production_vibe::flora_lod_textures::preserve_flora_lod_textures_10d` + `etalon_render::texture_mips::generate_rgba8_mip_chain_alpha_coverage` -> restore bark + foliage PBR textures and alpha-coverage KTX2 mip pyramids (`bc.ktx2` + `mobile.ktx2`) across all flora LODs and `.hmc` bundles.
   *(Note: per `synth/GEMINI.md`, build into a dedicated target dir without clobbering any running MCP binary.)*

---

## 3. Track-B External-Org Asset Regeneration & Git Push Jobs

### Job B1 — `intenteco/cotter-bend-river` & `intenteco/cotter-bend-terrain` (`WP-12`, `WP-13`, `WP-14`)
1. **`intenteco/cotter-bend-terrain`:**
   - Regenerate `dist/catchment-600m.m64` (`Mode 0x02`: `M64StrataColumnRecord`) via `build_cotter_bend_catchment_m64` with positive AHD river-pool datum (`elevation_datum = [531.40, 1.0]`, `surface_elevation_mm > 525_000`, `< 1 mm` scene parity with `catchment-600m-lod0.10d`), populated 6-layer ASC soil/gravel/saprolite/bedrock horizons, `bulk_shear_strength_kpa > 0`, sealed roadbase corridors + `(52, 148)` Community Grounds pad, and S-meandering Cotter channel `surface_fluid_depth_mm` + channel-tangent `fluid_velocity_xy`.
   - Cook catchment terrain textures into KTX2 mip-prefix `.hmc` entries if bundled.
   - Verify via `validate_domain_m64_bytes`, commit, and push to `intenteco/cotter-bend-terrain` `main`.
2. **`intenteco/cotter-bend-river`:**
   - Regenerate `dist/variants/lush-woodland-water.hmc` (and `dist/cotter-bend-river-pbr.10d` without `SKL2` on static water) via `build_cotter_river_water_hmc` (`610 m` `z = -305..+305 m` continuous spline ribbon, `0.8 m` tucked bank skirts, monotonic downstream hydraulic grade with `0` riverbed terrain pokes, downstream channel-tangent flow vectors, true lateral `shore_dist_m`, and TOC `inline_envelope` so web clients download `~45 KB` instead of `2.16 MB`).
   - Verify with `BundleReader::parse` + `decode_10d_mesh`, commit, and push to `intenteco/cotter-bend-river` `main`.

### Job B2 — 63 `intenteco/*` Flora & Fauna Repositories (`WP-06`, `WP-11`, `WP-15`, `WP-26`)
1. **Flora repositories (`eucalyptus-*`, `acacia-*`, `banksia-*`, `callistemon-*`, `casuarina-*`, `lomandra-*`, `poa-*`, `dicksonia-*`, etc.):**
   - Run `preserve_flora_lod_textures_10d` across `dist/lods/*-{lod1,aboveground-lod1,lod2}.10d` so every LOD retains dual-submesh `bark-{albedo,normal,orm}` and `foliage-{albedo,normal,orm}` digests (`0` zeroed `[0; 32]` base-color slots) and `TXVR` (`0x0412`) UV density records.
   - Generate sRGB-linear alpha-coverage mip pyramids (`generate_rgba8_mip_chain_alpha_coverage`, `alpha_cutoff = 0.35..0.50`) and cook `bc.ktx2` + `mobile.ktx2` inside each repo's `.hmc` (`QBDL`) bundle with enriched `hmc_toc_metadata` (`mip_prefix_lengths` + `mip_prefix_sha256`).
   - Replace every `16,512 B` `Mode 0x02` dirt-stamp `.m64` with a domain-authentic **`Mode 0x01` (`M64HoloRecord`)** `.m64` (`<= 4 KB`, `BLAKE3`-sealed wood modulus, modal sway frequencies, 6-band chlorophyll/NIR reflectance).
2. **Fauna & `homo-sapiens` repositories (`macropus-giganteus`, `vombatus-ursinus`, `phascolarctos-cinereus`, `ornithorhynchus-anatinus`, `gymnorhina-tibicen`, `dacelo-novaeguineae`, `cacatua-galerita`, `dromaius-novaehollandiae`, `homo-sapiens`, etc.):**
   - Ensure `dist/*-pbr.10d` / LODs preserve `SKL1`/`SKL2` skeletal sections (`fauna_skl1_rigger` where stripped), cook KTX2 mip-prefix `.hmc` TOCs, and replace `Mode 0x02` dirt-stamp `.m64` files with **`Mode 0x05` (`M64BioTissueRecord`)** `16×16×16` `LRM3` Hilbert bricks (`validate_domain_m64_bytes` passing).
   - Commit and push each `intenteco/*` repository cleanly.

### Job B3 — 67 `qualia-poiesis/*` Made-World, 4 `humancentrichealth/*` Clinical & `WebCivics/australian-history` Repositories (`WP-06`, `WP-15`, `INST-01`, `INST-02`)
1. **`qualia-poiesis/*` (vehicles, campers, buildings, Community Grounds kits, heritage artifacts, spacecraft):**
   - Cook `bc.ktx2` + `mobile.ktx2` mip-prefix pyramids + `hmc_toc_metadata` into `.hmc` bundles and `.10d` `TXVR` sections.
   - Replace all `16,512 B` `Mode 0x02` geological dirt-stamp `.m64` files with watertight **`Mode 0x04` (`M64ShellRecord`)** Radial-Edge B-Rep shells (`river-pontoon` buoyant hull displacement volume, vehicle/building shell moduli, thermal conductivity; `Mode 0x00` `M64PointRecord` on planetary/celestial bodies).
   - Commit and push each `qualia-poiesis/*` repository.
2. **`humancentrichealth/*` (`anatomyAtlas-heart`, `anatomyAtlas-brain`, `anatomyAtlas-lungs`, `anatomyAtlas-viscera-skeleton` / organs):**
   - Replace `16,512 B` `Mode 0x02` dirt-stamp `.m64` files (e.g. `heart.m64`) with **`Mode 0x05` (`M64BioTissueRecord`)** anatomical tissue bricks (`LUMEN -> helical MYOCARDIUM -> EPICARDIAL_FAT -> pericardial FASCIA`, etc.), enrich `.hmc` KTX2 mip-prefix TOCs, record exact SHA-256 digests for every `dist/*-hero-v2-emf.10d` organ file, commit, and push.
3. **`WebCivics/australian-history` (`INST-02`):**
   - Publish/verify the 11 archival GIS map plates (`1834`–`1876`) under `exhibits/beyond_the_limits_lhotsky_mcfarlane/assets/plates/*.png` so `history_dossier.rs` Tab 2 (`"11 GIS Maps"`) loads all 11 PNGs with HTTP `200` (`0` console 404 fallbacks).

---

## 4. Job B4 — Provision & Sync Cloudflare R2 CDN (`https://assets.webizen.au`) (`WP-10`)

> **CRITICAL `COEP: require-corp` REQUIREMENT:** `webizen.au` serves `Cross-Origin-Embedder-Policy: require-corp`. Browsers will block **100%** of WASM `fetch()` Range requests and `<img crossorigin="anonymous">` loads from `https://assets.webizen.au` unless BOTH CORS and `Cross-Origin-Resource-Policy: cross-origin` are configured on the R2 custom domain!

1. Create/configure Cloudflare R2 bucket `webizen-assets` bound to custom domain `https://assets.webizen.au`.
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
5. Verify live HTTP/3 + Range + COEP headers with `curl -I -H "Origin: https://webizen.au" -H "Range: bytes=0-4095" https://assets.webizen.au/intenteco/cotter-bend-river/dist/variants/lush-woodland-water.hmc` (must return `HTTP/2` or `HTTP/3 206`, `Access-Control-Allow-Origin: https://webizen.au`, `Access-Control-Expose-Headers: ... Content-Range ...`, and `Cross-Origin-Resource-Policy: cross-origin`).

---

## 5. Job B5 — Sync Updated SHA-256 Digests & Activate `data-asset-cdn` in `mediaprophet/webizen-website`

1. Update all changed `.10d` / `.hmc` / `.m64` / `.q42` SHA-256 digests and byte lengths across `webizen-website`:
   - `data/ewm/catalog.q42`, `data/ewm/species-catalog.q42`, `data/ewm/realms/*.{n3,q42}`, `data/publications/aaa/terrain-model-v2/scene.json`, `evidence/aaa-data/handoff.json`, `tooling/native-host/production-handoff.json`, `native/world-host/src/lib.rs` (canonical `lush-woodland-water.hmc` vertex/triangle count assertion if changed!), and discrete clinical organ SHA-256 pins in `native/world-host/src/runtime/play.rs`.
2. Add `data-asset-cdn="https://assets.webizen.au"` on `<canvas id="native-world">` across `site/index.html` and sibling world pages (retaining automatic `raw.githubusercontent.com` fallback).
3. Run full verification:
   - `cargo test --manifest-path native/world-host/Cargo.toml --lib --locked`
   - Rebuild WASM + `wasm-opt -Oz` + `receipt.py` ONLY if Rust source files in `native/world-host/src` changed
   - `python tooling/copy_aaa_review.py --check`
   - `python tooling/build_pages.py` (then clean `_site/`)
4. Have the independent **`supervisor-auditor`** verify every org push, R2 `206` + `CORP: cross-origin` header, `.m64` mode/CRC, `.hmc` TOC `mip_prefix_lengths`/`inline_envelope`, and `webizen-website` SHA-256 pin before committing and pushing `mediaprophet/webizen-website` `main`.
````
