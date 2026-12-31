<!-- Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 -->

# Adversarial Forensic Audit 06 — `webizen-website` Data Packs, Artifacts, Routes, Adapters & Deployment Pipeline

**Attribution:** Copyright (c) 2026 Timothy Charles Holborn | https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com | License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) preserving moral and material interests (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)).

**Audit Target:** `C:\github\webizen-website` at HEAD `297924e` plus uncommitted dirty working-tree changes  
**Audit Scope:** Read-only forensic audit of non-Rust data packs (`data/ewm/**`, `data/publications/**`), binary artifacts (`artifacts/**`, `recipes/**`, `publication/generated/**`, `migration/**`), HTML/CSS/JS/locale routes (`site/**`, `_site/**`), QualiaDB reader adapter (`adapters/qualiadb/**`), local server (`tooling/world_server.py`), static bundler (`tooling/build_pages.py`, `tooling/build_pages.mjs`), Cloudflare Workers (`worker/src/index.mjs`, `tooling/cloudflare-worker/tile_proxy.mjs`, `wrangler.jsonc`), and CI/CD workflows (`.github/workflows/*`).  
**Prohibition Note:** No source, data, asset, test, or documentation file was modified, built, or deleted during this audit. All temporary analysis scripts and JSON dumps live exclusively under `C:\Users\Hp\.gemini\antigravity\brain\8b5ab492-5399-4883-9cf2-35e521906437\scratch\subagent-06\`.

---

## Executive Verdict Matrix

| # | Audited Component | Verdict | Key Forensic Finding |
|---|---|---|---|
| 1 | `wrangler.jsonc` + `tooling/cloudflare-worker/tile_proxy.mjs` vs `worker/src/index.mjs` | **PARTIAL / BROKEN / REGRESSED** | Production `wrangler.jsonc` routes `main` to legacy `tile_proxy.mjs` instead of `worker/src/index.mjs`, declares no `r2_buckets` binding, no `MIRROR_ORIGINS`, and sets `run_worker_first: ["/tiles/*"]` only — completely disabling `/intenteco/`, `/poiesis/`, `/humancentrichealth/`, and `.pmtiles` HTTP 206 Range proxying in production. |
| 2 | `worker/src/index.mjs` | **REAL CODE, UNWIRED / DEAD** | Implements RFC 7233 `parseByteRange`, R2 slicing (`WEBIZEN_ASSETS_R2`), federation failover (`MIRROR_ORIGINS`), hop-limit loop guard, and COEP/CORP/COOP stamping, but is **not referenced** by `wrangler.jsonc` or any workflow. |
| 3 | `data/ewm/packs-index.q42.yaml` | **PARTIAL / BROKEN / REGRESSED** | All **3 of 3** `pack.q42.yaml` SHA-256 digests and byte lengths have drifted from actual files on disk (while all 3 `.q42` ontology binaries still match). |
| 4 | `data/ewm/history-exhibit-01/*.q42` & `data/ewm/loadouts/tim-field-camp.q42` | **PARTIAL / BROKEN / REGRESSED** | **5 `.q42` files** fail `adapters/qualiadb/q42_web.exe inspect` with `{"error":"object missing from lexicon"}` (`exhibit_01_world_v24.q42`, `australian_history_core_v1.q42`, `georef_plates_v1.q42`, `stories_registry_v2.q42`, `tim-field-camp.q42`). Plus 3 byte-identical duplicate `.q42` files sit under `vaults/`. |
| 5 | `data/ewm/realms/*.n3` & `*.q42` | **PARTIAL / BROKEN / REGRESSED** | Massive copy-paste bloat: all 4 realm `.n3` files (~3.50 MiB, ~29,000 lines each) share **28,996 identical lines**. `field-studio-camp.n3` has only **1 unique line**, `cotter-community-grounds.n3` **7**, `public-field-atlas.n3` **7**, and `heliosphere-tour.n3` **8**. |
| 6 | `data/ewm/gis/cotter-region.q42.yaml` | **PARTIAL / BROKEN / REGRESSED** | **13 of 15** exact adjacent `url` + `sha256` pairs drift against sibling `C:\github\eco-intent\` and `C:\github\poiesis\` `.10d` assets on disk. |
| 7 | `data/ewm/cartridges/clinical-anatomy.cartridge.q42.yaml` | **REAL CODE, UNWIRED / DEAD** | All **13 of 13** `/humancentrichealth/...` URLs are missing locally and `tooling/world_server.py` does not resolve `/humancentrichealth/` in `_resolve_sibling_repo`. |
| 8 | `data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml` (dirty) & `index.q42.yaml` (dirty) | **WIRED & WORKING** | Dirty diff adds 6 `eucalyptus-camaldulensis` PBR texture digests; all **12 `texture_digests`** and all **25 `url`+`sha256` pairs** match local/sibling disk, and `index.q42.yaml` matches all 4 cartridges (`b34e2967773afa41...`). Minor issue: 6 of 44 `/intenteco/` URLs contain `/main/` GitHub raw path segments that do not exist locally. |
| 9 | `data/ewm/datasets/raw/data_act_sportsground_assets.json` | **STUB / FAKE / VERIFICATION THEATER** | 161 bytes containing literally **40 empty JSON objects** (`[{} ,{} ,...]`). |
| 10 | `data/ewm/gis/ingest/fixtures/river-osm-overpass.json` & `out/river/*` | **STUB / FAKE / VERIFICATION THEATER** | Fixture is 837 bytes (**4 elements**: 1 way + 3 nodes for Molonglo River); `catalog-row.json` and `ingest-receipt.json` point to missing `/packages/by-sha256/1724bb0e...`. |
| 11 | `data/ewm/datasets/regional-packs/*` | **PARTIAL / BROKEN / REGRESSED** | All manifest SHA-256 digests match files on disk, and Cotter's 8 `world-tiles/*.f32` correctly document a `+455 m` ENU-to-AHD offset. However, `omeo-1834` (1,708 B), `sydney` (1,611 B), and `talbingo` (1,706 B) `vectors.pmtiles` are 2-tile placeholders, all 4 `dem_1km.f32` are only 128×128 (65,536 B), and `omeo-1834`/`sydney` are synthetic geomorphological DEMs rather than measured rasters. |
| 12 | `data/ewm/datasets/cotter-gis/actmapi_cotter_buildings.geojson` | **PARTIAL / BROKEN / REGRESSED** | Valid GeoJSON, but contains only **12 Polygon features** (10,780 B) — sparse footprint coverage compared to vegetation (262) and trees (2,000). |
| 13 | `artifacts/**` (`.10d`, `.hmc`, `.emf`, `.m64`, WASM backup) | **REAL CODE, UNWIRED / DEAD** | Gitignored (0 tracked files) and **never referenced** by `native/world-host/src/`. `living-catchment.10d` (2,556,288 B, 7 sections) lacks `HOLO` (`0x0306`). `artifacts/track-b/stale-historical-wasm-backup/.../webizen_world_bg.wasm` is **26,235,075 B (25.02 MiB)**, exceeding the 25 MiB Cloudflare Pages cap. |
| 14 | `publication/generated/world.q42` vs `world-59fd421e74eb7b0f.q42` | **PARTIAL / BROKEN / REGRESSED** | Local `publication/generated/world.q42` (17,092 B, `71d716c6...`) is **stale** relative to `current.json` (`world-59fd421e74eb7b0f.q42`, 17,006 B, `bf2d3065...`). `tooling/world_server.py` only falls back when `world.q42` is missing, so local dev serves stale data. (`build_pages.py` overwrites `_site/publication/world.q42` correctly.) |
| 15 | `data/publications/aaa/**` & `data/ewm/gis/cotter-scene.json` | **PARTIAL / BROKEN / REGRESSED** | **5 missing local** `.10d`/`.hmc` refs in `catalogue.json` and `model-manifest.json`; **1 SHA-256 drift** in `scene.json` (`canberra-reference-terrain-bb895e81beaa.10d`: expect `0bb8f66404f0`, actual `c4f4b00a39b2`); **2 missing sibling PNGs** in `cotter-scene.json`. |
| 16 | `site/pkg/native-world/runtime-identity.q42.yaml` & `webizen_world_bg.wasm` | **WIRED & WORKING** | Current working tree matches disk (`14,551,060 B`, SHA-256 `73079d8153fedcf44e604b9120d810517771da2e4337039a29eda1a5189dec2c`), mirrored to `_site/`. **Caveat:** `site/pkg/native-world/qualified/` holds **1,479.94 MiB** (365 gitignored files), and `key_custody_mode` is `local-dev-deterministic`. |
| 17 | `site/*.html` & `site/world/*.css` (routes, mini-worlds, CSS, accessibility) | **PARTIAL / BROKEN / REGRESSED** | Divergent navbars and `aria-current="page"` copy-paste bugs on `cotter/index.html` and `p/cotter-corridor/community-grounds/index.html`. `statistics-sphere.html` leaves literal `href="${downloadHref}"` in DOM template. Heavy hardcoded CSS (`native.css`: 1,257 lines, 132 hex, 133 `rgba()`, 30 `!important`; `journey/index.html`: 35 inline `style=` attrs, 56 hex). `site/reading.html` is orphaned from primary nav. |
| 18 | `site/locales/*.json` | **PARTIAL / BROKEN / REGRESSED** | `en-AU.json` and `en.json` have 91 keys (100%). All 5 non-English packs are incomplete drafts: `ar` 49/91 (53.8%), `zh` 47/91 (51.6%), `es` 45/91 (49.5%), `fr` 44/91 (48.4%), `hi` 44/91 (48.4%). |
| 19 | `tooling/build_pages.py` & `_site/` | **PARTIAL / BROKEN / REGRESSED** | `_site/` totals **57.84 MiB (391 files)**; max single file is 13.88 MiB (<25 MiB). Drops 366 `site/` files (365 in `qualified/` + `.gitignore`). Stamps `_headers` for `/intenteco/*`, `/poiesis/*`, `/humancentrichealth/*`, `/assets.webizen.au/*` even though none exist in `_site/`. Generates bare 1-line `404.html`. |
| 20 | `tooling/world_server.py` | **WIRED & WORKING** | Implements real seek-based HTTP 206 Range streaming, COEP/CORP/COOP headers, mirror failover/tamper test endpoints, and local/remote fallback for `/intenteco/` and `/poiesis/`. **Gap:** does not resolve `/humancentrichealth/` and serves stale local `publication/generated/world.q42` if present. |
| 21 | `adapters/qualiadb/*` | **WIRED & WORKING** | `q42_web.rs` + `q42_web.exe` (2.46 MiB) + `graph_paths.py` genuinely wrap `qualia_core_db::q42_volume::Q42Volume` with block verification. Note: `q42_web.exe` and `.pdb`/`.o` build outputs are checked directly into `adapters/qualiadb/` (5.71 MiB). |
| 22 | `.github/workflows/{ci,cloudflare,pages}.yml` | **PARTIAL / BROKEN / REGRESSED** | `ci.yml` uses `continue-on-error: true` on `intenteco/cotter-bend-river` checkout. `cloudflare.yml` skips deploy silently if secrets are empty and runs **neither** `anti_mock_gate.py` nor `validate_open_world_schemas.py`. |
| 23 | `migration/baseline/routes.json` | **PARTIAL / BROKEN / REGRESSED** | Single tracked JSON file is **55,022,732 B (52.47 MiB)** — repository bloat (10 tracked files totaling 52.55 MiB under `migration/`). |

---

## 1. Binary & Content Forensic Audit of `data/ewm/**`

Total inventory under `data/ewm/`: **249 files, 38,304,560 bytes (36.53 MiB)** across 17 extensions (`.n3`: 42 / 15.12 MB, `.q42`: 65 / 8.53 MB, `.geojson`: 14 / 4.73 MB, `.f32`: 12 / 2.28 MB, `.emf`: 1 / 2.10 MB, `.ttl`: 9 / 1.75 MB, `.yaml`: 21 / 1.27 MB, `.json`: 45 / 1.17 MB, `.png`: 16 / 1.12 MB, `.landxml`: 4 / 104 KB, `.py`: 2 / 50 KB, `.vibe`: 7 / 35 KB, `.pmtiles`: 4 / 34 KB, `.cbor`: 4 / 7 KB, `.pyc`: 1 / 5 KB, `.md`: 1 / 3 KB, extensionless: 1).

> **Hygiene note:** Non-data Python source and bytecode live inside `data/ewm/`: `data/ewm/datasets/acquire_nsw_corridor.py` (42,811 B), `data/ewm/gis/ingest/check_job.py` (7,535 B), and `data/ewm/gis/ingest/__pycache__/check_job.cpython-313.pyc` (4,739 B).

### 1.1 `.q42` Vaults — Exact `Q42Volume` Triple (`NQuin`) Counts & Lexicon Failures

All inspected `.q42` files carry magic `Q42\x00` (`version = 4`). Exact counts were obtained read-only using [q42_web.exe](file:///C:/github/webizen-website/adapters/qualiadb/q42_web.exe) (`inspect` subcommand, calling `Q42Volume::verify_all_blocks()` + `lex_view()`):

| File | Bytes | `NQuin` Count | `verify_all_blocks` | Status / Verdict |
|---|---:|---:|:---:|---|
| [world-59fd421e74eb7b0f.q42](file:///C:/github/webizen-website/publication/generated/world-59fd421e74eb7b0f.q42) | 17,006 | 215 | `true` | Canonical per `current.json` |
| [replay-e58255cfde95.q42](file:///C:/github/webizen-website/publication/generated/replay-e58255cfde95.q42) | 17,006 | 215 | `true` | Matches |
| [world.q42](file:///C:/github/webizen-website/publication/generated/world.q42) | **17,092** | 215 | `true` | **STALE** (`71d716c6...` != `bf2d3065...`) |
| [spatial-graph.q42](file:///C:/github/webizen-website/data/ewm/spatial-graph.q42) | 29,285 | 642 | `true` | Valid |
| [spatial-directory.q42](file:///C:/github/webizen-website/data/ewm/spatial-directory.q42) | 16,467 | 363 | `true` | Valid |
| [catalog.q42](file:///C:/github/webizen-website/data/ewm/catalog.q42) | 101,970 | 2,701 | `true` | Valid |
| [species-catalog.q42](file:///C:/github/webizen-website/data/ewm/species-catalog.q42) | 164,652 | 3,171 | `true` | Valid |
| [cosmos-catalog.q42](file:///C:/github/webizen-website/data/ewm/cosmos-catalog.q42) | 29,073 | 408 | `true` | Valid |
| [camp.q42](file:///C:/github/webizen-website/data/ewm/camp.q42) | 22,046 | 675 | `true` | Valid |
| [journeys.q42](file:///C:/github/webizen-website/data/ewm/journeys.q42) | 55,784 | 1,249 | `true` | Valid |
| [world-tiles.q42](file:///C:/github/webizen-website/data/ewm/world-tiles.q42) | 104,910 | 2,618 | `true` | Valid |
| [plenum-world-index.q42](file:///C:/github/webizen-website/data/ewm/plenum-world-index.q42) | 159,608 | 4,303 | `true` | Valid |
| [se-australia-catchment.q42](file:///C:/github/webizen-website/data/ewm/places/se-australia-catchment.q42) | 1,582,442 | 33,473 | `true` | Valid |
| [public-field-atlas.q42](file:///C:/github/webizen-website/data/ewm/realms/public-field-atlas.q42) | 1,217,229 | 29,001 | `true` | Bloated duplicate base (see §1.2) |
| [cotter-community-grounds.q42](file:///C:/github/webizen-website/data/ewm/realms/cotter-community-grounds.q42) | 1,217,256 | 29,001 | `true` | Bloated duplicate base |
| [field-studio-camp.q42](file:///C:/github/webizen-website/data/ewm/realms/field-studio-camp.q42) | 1,216,315 | 28,995 | `true` | Bloated duplicate base |
| [heliosphere-tour.q42](file:///C:/github/webizen-website/data/ewm/realms/heliosphere-tour.q42) | 1,217,370 | 29,002 | `true` | Bloated duplicate base |
| [civics-welfare.q42](file:///C:/github/webizen-website/data/ewm/packs/civics-welfare/civics-welfare.q42) | 21,067 | 251 | `true` | Valid (hash matches `packs-index.q42.yaml`) |
| [ecopunk-biosphere.q42](file:///C:/github/webizen-website/data/ewm/packs/ecopunk-biosphere/ecopunk-biosphere.q42) | 9,961 | 134 | `true` | Valid (hash matches) |
| [qualiadb-showcase.q42](file:///C:/github/webizen-website/data/ewm/packs/qualiadb-showcase/qualiadb-showcase.q42) | 10,467 | 120 | `true` | Valid (hash matches) |
| [exhibit_01_world_v24.q42](file:///C:/github/webizen-website/data/ewm/history-exhibit-01/exhibit_01_world_v24.q42) | 380,559 | **FAIL** | — | **`object missing from lexicon`** |
| [australian_history_core_v1.q42](file:///C:/github/webizen-website/data/ewm/history-exhibit-01/australian_history_core_v1.q42) | 24,516 | **FAIL** | — | **`object missing from lexicon`** (+ duplicate in `vaults/`) |
| [georef_plates_v1.q42](file:///C:/github/webizen-website/data/ewm/history-exhibit-01/georef_plates_v1.q42) | 5,769 | **FAIL** | — | **`object missing from lexicon`** (+ duplicate in `vaults/`) |
| [stories_registry_v2.q42](file:///C:/github/webizen-website/data/ewm/history-exhibit-01/stories_registry_v2.q42) | 34,983 | **FAIL** | — | **`object missing from lexicon`** (+ duplicate in `vaults/`) |
| [tim-field-camp.q42](file:///C:/github/webizen-website/data/ewm/loadouts/tim-field-camp.q42) | 3,296 | **FAIL** | — | **`object missing from lexicon`** |
| [abs-cpi-canberra-quarterly.q42](file:///C:/github/webizen-website/data/ewm/abs/abs-cpi-canberra-quarterly.q42) | 23,141 | 634 | `true` | Valid |
| [abs-erp-asgs2016-act-sa2.q42](file:///C:/github/webizen-website/data/ewm/abs/abs-erp-asgs2016-act-sa2.q42) | 11,165 | 298 | `true` | Valid |
| [abs-erp-asgs2021-act-sa2.q42](file:///C:/github/webizen-website/data/ewm/abs/abs-erp-asgs2021-act-sa2.q42) | 9,910 | 250 | `true` | Valid |
| [statistical-instruments.q42](file:///C:/github/webizen-website/data/ewm/statistical-instruments.q42) | 4,110 | 31 | `true` | Valid |
| [statistics-catalog.q42](file:///C:/github/webizen-website/data/ewm/statistics-catalog.q42) | 6,495 | 83 | `true` | Valid |
| [human-anatomy.q42](file:///C:/github/webizen-website/data/ewm/human-anatomy.q42) | 33,956 | 693 | `true` | Valid |
| [world-grid-suite.q42](file:///C:/github/webizen-website/data/ewm/ontologies/world-grid-suite.q42) | 119,687 | 3,121 | `true` | Valid |
| [world-grid-shapes.shacl.q42](file:///C:/github/webizen-website/data/ewm/ontologies/world-grid-shapes.shacl.q42) | 6,380 | 175 | `true` | Valid |
| [schemaorg-30-current-https.q42](file:///C:/github/webizen-website/data/publications/aaa/schemaorg-30-current-https.q42) | 1,087,560 | 17,949 | `true` | Valid |
| [proof-metadata.q42](file:///C:/github/webizen-website/data/publications/aaa/proof-metadata.q42) | 11,717 | 153 | `true` | Valid |
| [module-narratives-88f0124a7a2d.q42](file:///C:/github/webizen-website/data/publications/aaa/modules/module-narratives-88f0124a7a2d.q42) | 42,406 | 402 | `true` | Valid |

**Duplicates & version clutter in `data/ewm/`:**
- **3 byte-identical duplicate pairs** (SHA-256 matched) between `data/ewm/history-exhibit-01/` and `data/ewm/history-exhibit-01/vaults/`:
  - `australian_history_core_v1.q42` (`2da69142bfe8...`, 24,516 B)
  - `georef_plates_v1.q42` (`d3df7eb76b0b...`, 5,769 B)
  - `stories_registry_v2.q42` (`258824f4cb13...`, 34,983 B)
- **Old hash-suffixed `.q42` clutter** under `data/ewm/places/`: 3 versions each of `canopy*.q42`, `commons*.q42`, `field-studio*.q42`, and `river*.q42` (12 files total where only 4 canonical names are needed).

### 1.2 Realm `.n3` Duplication Bloat (PARTIAL / BROKEN / REGRESSED)

All four realm `.n3` files are ~3.50 MB and ~29,000 lines — even `heliosphere-tour.n3`:

| File | Bytes | Non-Empty Lines | Unique Lines vs Intersection of All 4 |
|---|---:|---:|---:|
| [cotter-community-grounds.n3](file:///C:/github/webizen-website/data/ewm/realms/cotter-community-grounds.n3) | 3,496,410 | 29,003 | **7** |
| [field-studio-camp.n3](file:///C:/github/webizen-website/data/ewm/realms/field-studio-camp.n3) | 3,495,481 | 28,997 | **1** |
| [heliosphere-tour.n3](file:///C:/github/webizen-website/data/ewm/realms/heliosphere-tour.n3) | 3,496,463 | 29,004 | **8** |
| [public-field-atlas.n3](file:///C:/github/webizen-website/data/ewm/realms/public-field-atlas.n3) | 3,496,323 | 29,003 | **7** |

**28,996 lines are byte-identical across all 4 files**, inflating `_site/` by ~10.5 MB of redundant `.n3` + ~3.6 MB of redundant `.q42` (total ~14.1 MB duplicated across 4 realms).

### 1.3 Regional Packs: `.f32`, `.pmtiles`, `.landxml`, `.cbor`

| Region | `dem_1km.f32` (bytes / grid / AHD min–max) | `vectors.pmtiles` (bytes / ver / tiles / zoom) | `contours.landxml` (bytes / lines) | `slga_soil_horizons.cbor` |
|---|---|---|---|---|
| `cotter` | 65,536 B / `128×128` / 464.11–555.30 m (Terrarium z14 / GA) | 29,439 B / v3 / 2 tiles / z13..14 | 26,641 B / 755 lines | 1,739 B |
| `omeo-1834` | 65,536 B / `128×128` / 680.94–1,294.75 m (**synthetic geomorphological**) | **1,708 B** / v3 / 2 tiles / z13..14 | 26,053 B / 742 lines | 1,739 B |
| `sydney` | 65,536 B / `128×128` / 0.00–96.52 m, 3,744 zeros (**synthetic geomorphological**) | **1,611 B** / v3 / 2 tiles / z13..14 | 25,337 B / 740 lines | 1,740 B |
| `talbingo` | 65,536 B / `128×128` / 385.00–1,180.00 m (ELVIS / Snowy Mtns) | **1,706 B** / v3 / 2 tiles / z13..14 | 25,985 B / 742 lines | 1,725 B |

- **Cotter `world-tiles/` (8 files):** Each `tile_*.f32` is `252,004 B` (`251×251` float32, 0 NaNs, 0 zeros). While raw floats range `6.48–212.86`, [pack-manifest.json](file:///C:/github/webizen-website/data/ewm/datasets/regional-packs/cotter/pack-manifest.json) explicitly records a `+455.0 m` ENU-to-AHD offset (e.g., `tile_0_m1`: ENU `6.4759–107.2543 m` → AHD `461.48–562.25 m`). All 20 `regional-packs/index.json` and per-pack manifest SHA-256 digests match disk.
- **Standalone `.emf`:** [water-and-grade.emf](file:///C:/github/webizen-website/data/ewm/civics-grounds/water-and-grade.emf) is `2,104,640 B`, magic `Q42EMF64`, v4, 128-byte header.

### 1.4 GeoJSON & Stub JSON Fixtures

- [actmapi_cotter_buildings.geojson](file:///C:/github/webizen-website/data/ewm/datasets/cotter-gis/actmapi_cotter_buildings.geojson): **10,780 B, 12 Polygon features** (sparse vs `actmapi_cotter_vegetation_2026.geojson` 262 polygons / 1.51 MB and `actmapi_cotter_mature_trees.geojson` 2,000 points / 660 KB).
- [data_act_sportsground_assets.json](file:///C:/github/webizen-website/data/ewm/datasets/raw/data_act_sportsground_assets.json#L1-L40): **161 B, 40 empty objects** `[{} ,{} ,...]` — **STUB / FAKE / VERIFICATION THEATER**.
- [river-osm-overpass.json](file:///C:/github/webizen-website/data/ewm/gis/ingest/fixtures/river-osm-overpass.json#L1-L42): **837 B, 4 elements** (1 `way` + 3 `node` entries for Molonglo River, labeled `"public-consent-fixture"`). Companion [catalog-row.json](file:///C:/github/webizen-website/data/ewm/gis/ingest/out/river/catalog-row.json) and [ingest-receipt.json](file:///C:/github/webizen-website/data/ewm/gis/ingest/out/river/ingest-receipt.json) reference `/packages/by-sha256/1724bb0e9926c0ae18778f681b3b0ba40baf243102b9d7e3f2d93f2b1322b9c0`, which does **not exist** locally.

### 1.5 SHA-256 Drift Audit (Cartridges, Packs Index, GIS Region, Dirty Working Tree)

1. **`packs-index.q42.yaml` — 3/3 `pack.q42.yaml` DRIFTS** ([packs-index.q42.yaml](file:///C:/github/webizen-website/data/ewm/packs-index.q42.yaml#L21-L62)):
   - `civics-welfare/pack.q42.yaml`: manifest says `4dfa24016771...` (`37,585 B`), disk is `323e1d8036c4...` (`33,742 B`).
   - `ecopunk-biosphere/pack.q42.yaml`: manifest says `8de4cef7b819...` (`16,139 B`), disk is `04800585db10...` (`14,506 B`).
   - `qualiadb-showcase/pack.q42.yaml`: manifest says `66ba3f4627cd...` (`18,778 B`), disk is `bdcfef1c4e74...` (`16,694 B`).
   - All three `.q42` ontology binaries (`civics-welfare.q42`, `ecopunk-biosphere.q42`, `qualiadb-showcase.q42`) match their recorded SHA-256 and byte sizes.
2. **`data/ewm/gis/cotter-region.q42.yaml` — 13/15 DRIFTS** (sample at [cotter-region.q42.yaml](file:///C:/github/webizen-website/data/ewm/gis/cotter-region.q42.yaml#L3838-L3846)):
   - Drifted sibling `.10d` assets include `banksia-integrifolia-pbr.10d` (`420652f64ff4` vs `56bc461b005f`), `bursaria-spinosa-pbr.10d` (`cc820a99d79e` vs `9bf1ead25753`), `poa-labillardierei-pbr.10d` (`f19f658746b3` vs `a0831af3e75a`), `chrysocephalum-apiculatum-pbr.10d` (`6c2a3077a018` vs `932aa761dde6`), `community-civic-hall-pbr.10d` (`7a9b4d6a9c6b` vs `6f0af5412b59`), `community-grounds-growing-station-pbr.10d` (`58f42a23b48e` vs `65328583df99`), `farmers-market-harvest-stall-pbr.10d` (`2962d36981b6` vs `9c1d981303db`), `windpump-water-tank-tower-pbr.10d` (`f7428874fbc8` vs `2af573ad8a54`), `timber-storage-barn-pbr.10d` (`6a96d08d8cb8` vs `c3bc6ae8a5ce`), `foldout-camp-shelter-trailer-pbr.10d` (`af10f44fbbe3` vs `e6f355b9f3a5`).
3. **`data/ewm/world-tiles.q42.yaml` — 231/231 OK** (0 drift, 0 missing).
4. **Dirty Working-Tree Edits:**
   - [cotter-field-study.cartridge.q42.yaml](file:///C:/github/webizen-website/data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml#L213-L246) adds 6 `eucalyptus-camaldulensis` PBR texture digests; all 12 `texture_digests` and all 25 `url`+`sha256` pairs verified **OK** against sibling `C:\github\eco-intent\`. However, 6 of 44 sibling URLs contain `/main/dist/` or `/tree/main/dist` GitHub path segments (e.g., `/intenteco/anas-superciliosa/main/dist/anas-superciliosa.10d`) that do not map to local sibling files.
   - [index.q42.yaml](file:///C:/github/webizen-website/data/ewm/cartridges/index.q42.yaml#L35-L40) updates `cotter-field-study` SHA-256 to `b34e2967773afa4195b0bf6e45ec76523752517049ffe639560902a106df044f`; all **4 of 4** cartridges in `index.q42.yaml` match disk.
5. **[clinical-anatomy.cartridge.q42.yaml](file:///C:/github/webizen-website/data/ewm/cartridges/clinical-anatomy.cartridge.q42.yaml#L35-L80):** All **13 of 13** `/humancentrichealth/anatomyAtlas-*/main/dist/*.10d` URLs are **missing locally** (no sibling repo directory and no resolver in `world_server.py`).
6. **`data/ewm/gis/cotter-scene.json`:** **2 missing** sibling PNGs (`albedo-road-d4c0f9e2a1a3.png`, `albedo-river-08cb3b3769e4.png`).

---

## 2. Binary Audit of `artifacts/**`, `recipes/**`, `publication/generated/**`, `data/publications/**` & `migration/**`

### 2.1 `artifacts/**` (183 files, 52,349,251 B / 49.92 MiB — **GITIGNORED, UNWIRED**)

`artifacts/` is in `.gitignore` (`0` tracked files), omitted from `_site/`, and **has zero references** anywhere in `native/world-host/src/`.

- **`living-catchment.10d`** ([living-catchment.10d](file:///C:/github/webizen-website/artifacts/living-catchment-f9ce601f84e0/living-catchment.10d)): `2,556,288 B`, magic `10d\x00`, v2.1, 64-byte header, **7 sections** (24-byte descriptors at offset 64..232):
  - `sec[0]`: `0x0301`, off=256, len=167,086, CRC32=`0xacae4fe9`
  - `sec[1]`: `0x0107`, off=167,344, len=154, CRC32=`0x3b2beafa`
  - `sec[2]`: `0x0308`, off=167,552, len=45,772, CRC32=`0x4d5784a7`
  - `sec[3]`: `0x010a`, off=213,324, len=1,438,508, CRC32=`0x9bcf662f`
  - `sec[4]`: `0x030b`, off=1,651,840, len=903,964, CRC32=`0xb20470cf`
  - `sec[5]`: `0x030f`, off=2,555,840, len=352, CRC32=`0x9fc6592e`
  - `sec[6]`: `0x0312`, off=2,556,224, len=64, CRC32=`0xe4de5e98` (exact EOF)
  - **Defect:** `FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE = 0x0306` (`HOLO`) is **absent**.
- **`.hmc` bundles (18 files, 4,619,440 B):** All valid `QBDL` v1.1 containers with CBOR TOCs:
  - `living-catchment-f9ce601f84e0.hmc` (`3,162,856 B`, 5 entries, TOC 744 B at `3,162,112`: `inputs/landscape.obj`, `outputs/living-catchment.10d`, `synth/production.json`, `manifest/upgrade_provenance.json`, `manifest/ontological_index.cborld`).
  - `light-*.hmc` (2 × ~91 KB, 5 entries), `terrain-*.hmc` (3 × ~296 KB), `sound-*.hmc` (3 × ~66 KB), `path-*.hmc` (9 × ~21 KB).
- **`.emf` (2 files):** `light-6ca03686c173/field.emf` and `light-c13b962f9711/field.emf`, each `67,776 B`, `Q42EMF64` v4.
- **`.m64` (3 files):** `terrain-*/terrain.m64`, each `262,400 B`, magic `m64\x00`.
- **Oversized stale WASM backup:** `artifacts/track-b/stale-historical-wasm-backup/3309c7480277bea4e3b471d1ad9695e02bdc558aa756edfb8e658b9bb318dc19/webizen_world_bg.wasm` is **`26,235,075 B` (25.02 MiB)** — exceeds the 25 MiB Cloudflare Pages cap.

### 2.2 `recipes/**`, `publication/generated/**`, `data/publications/**` & `migration/**`

- **`recipes/` (2 files, 583,808 B):** `living-catchment.obj` (583,495 B) + `.vibe` (313 B). Copied into `_site/recipes/`, **0 references** in `native/world-host/src/`.
- **`publication/generated/` (15 files, 281,610 B):** [current.json](file:///C:/github/webizen-website/publication/generated/current.json#L1-L8) pins `world-59fd421e74eb7b0f.q42` (`17,006 B`, `bf2d3065...`). Local `world.q42` (`17,092 B`, `71d716c6...`) is **stale** relative to `current.json`.
- **`data/publications/` (40 files, 4,317,653 B):**
  - **5 missing local refs:** `catalogue.json` references missing `/data/publications/aaa/terrain/reference-terrain.10d` and `/data/publications/aaa/terrain-model-v2/reference-terrain-model.10d`; `model-manifest.json` references missing `/artifacts/terrain-model-713752c6c041/reference-terrain-model.10d`, `/artifacts/terrain-model-713752c6c041.hmc`, and `reference-terrain-model.10d`.
  - **1 sibling SHA-256 drift:** `data/publications/aaa/terrain-model-v2/scene.json` pins `canberra-reference-terrain-bb895e81beaa.10d` as `0bb8f66404f0...`, actual sibling file is `c4f4b00a39b2...`.
- **`migration/` (10 tracked files, 55,107,875 B / 52.55 MiB):** Dominated by **`migration/baseline/routes.json` (`55,022,732 B` / 52.47 MiB)** committed directly to git.

---

## 3. Route, HTML, CSS, Accessibility & Locale Audit (`site/**` & `_site/**`)

### 3.1 HTML Routes & Fragmented Mini-Worlds

| Route | Bytes | CSS Loaded | `<style>` / `style=` / Hex | Issues Found |
|---|---:|---|---|---|
| [site/index.html](file:///C:/github/webizen-website/site/index.html#L1-L59) | 5,000 | `native.css`, `loader.css` | 0 / 14 / 0 | Only page with `#creation-loader`; hardcodes `v0.0.41.7`; unique navbar labels (`Cotter Bend · Camp`, `Murrumbidgee Valley`, `Orbital · Earth–Sun`, `Alps & Omeo · 1834–1866`). |
| [site/cotter/index.html](file:///C:/github/webizen-website/site/cotter/index.html#L1-L20) | 2,464 | `native.css` | 0 / 0 / 0 | **BUG:** `aria-current="page"` is wrongly set on `Field Studio & Camp` (`/#field-studio`); omits `Alps & Omeo`. |
| [site/p/cotter-corridor/community-grounds/index.html](file:///C:/github/webizen-website/site/p/cotter-corridor/community-grounds/index.html#L1-L20) | 2,457 | `native.css` | 0 / 0 / 0 | **BUG:** Same copy-paste `aria-current="page"` on `Field Studio & Camp`; omits `Alps & Omeo`. |
| [site/p/field-studio/riparian-creek/index.html](file:///C:/github/webizen-website/site/p/field-studio/riparian-creek/index.html#L1-L20) | 2,410 | `native.css` | 0 / 0 / 0 | Divergent navbar labels vs `index.html`; omits `Alps & Omeo`. |
| [site/p/heliosphere/earth-orbit/index.html](file:///C:/github/webizen-website/site/p/heliosphere/earth-orbit/index.html#L1-L20) | 2,400 | `native.css` | 0 / 0 / 0 | **BUG:** `aria-current="page"` wrongly set on `Field Studio & Camp`; omits `Alps & Omeo`. |
| [site/lab/index.html](file:///C:/github/webizen-website/site/lab/index.html#L1-L20) | 2,457 | `native.css` | 0 / 0 / 0 | Divergent navbar labels vs `index.html`; omits `Alps & Omeo`. |
| [site/history-beyond-the-limits.html](file:///C:/github/webizen-website/site/history-beyond-the-limits.html#L1-L29) | 2,124 | `native.css` | 0 / 0 / 0 | Isolated mini-world (`data-ewm-streaming="0"`); unique 5-item navbar **omitting `Read`**. |
| [site/reading.html](file:///C:/github/webizen-website/site/reading.html#L1) | 3,373 | *(none)* | 1 / 0 / 3 | **Orphaned** duplicate reading page: primary nav + Rust host link to `/publication/reading.html` ([publication/generated/reading.html](file:///C:/github/webizen-website/publication/generated/reading.html#L1)), NOT `/reading.html`. Both are English-only single-line HTML with inline `<style>`. |
| [site/statistics-sphere.html](file:///C:/github/webizen-website/site/statistics-sphere.html#L1-L192) | 11,436 | *(none)* | 1 / 7 / 9 | **BUG:** Literal JS template `href="${downloadHref}"` flagged in `_site/` link scan (line 138); inline dark theme CSS decoupled from VibeScript tokens. |
| [site/journey/index.html](file:///C:/github/webizen-website/site/journey/index.html) | 9,237 | `lab.css`, `journey.css` | 0 / **35** / **56** | Severe REQ-CORE-07 / ENF-13 violation: 35 inline `style=` attributes & 56 hardcoded hex colors. |
| `site/atlas/index.html`, `world-expansion.html`, `world-zones.html` | 66–215 KB | `ecosystem.css` | 0–1 / 0–2 / 0–37 | `world-zones.html` embeds `<style>` with 37 hex colors; standalone HTML ecosystem outside the native canvas shell. |
| `site/inventory.html` | 78,697 | *(none)* | 1 / 0 / 10 | Standalone inline-styled inventory page. |

### 3.2 Hardcoded CSS Violations (`REQ-CORE-07` / `ENF-13`)

| Stylesheet | Bytes | Lines | Hex Colors | `rgba()` | `!important` |
|---|---:|---:|---:|---:|---:|
| [site/world/native.css](file:///C:/github/webizen-website/site/world/native.css#L1-L120) | 49,447 | 1,257 | **132** | **133** | **30** |
| [site/world/loader.css](file:///C:/github/webizen-website/site/world/loader.css#L1-L54) | 6,101 | 54 | 43 | 0 | 4 |
| [site/world/style.css](file:///C:/github/webizen-website/site/world/style.css) | 9,872 | 5 | 79 | 0 | 4 |
| [site/lab/lab.css](file:///C:/github/webizen-website/site/lab/lab.css) | 10,134 | 14 | 79 | 3 | 2 |
| [site/atlas/ecosystem.css](file:///C:/github/webizen-website/site/atlas/ecosystem.css) | 8,596 | 8 | 16 | 0 | 0 |
| [site/journey/journey.css](file:///C:/github/webizen-website/site/journey/journey.css) | 2,244 | 1 | 16 | 0 | 0 |

### 3.3 Locale Completeness (`site/locales/*.json`)

Against `en-AU.json` (91 leaf keys, 100%; `en.json` identical at 91/91):
- `ar.json`: **49/91 (53.8%)**, 42 missing (e.g., `aboutCopy`, `aboutGraph`, `aboutLimits`, `aboutTitle`, `atelierBody`)
- `zh.json`: **47/91 (51.6%)**, 44 missing
- `es.json`: **45/91 (49.5%)**, 46 missing
- `fr.json`: **44/91 (48.4%)**, 47 missing
- `hi.json`: **44/91 (48.4%)**, 47 missing
- `coverage.json` candidly flags all five as `"draft; native-language review required"`. Neither `site/reading.html` nor `publication/generated/reading.html` loads any locale pack (English-only accessible reading parity gap).

### 3.4 Runtime WASM Identity & `qualified/` Bloat

- [runtime-identity.q42.yaml](file:///C:/github/webizen-website/site/pkg/native-world/runtime-identity.q42.yaml#L1-L55) matches current disk `webizen_world_bg.wasm`: `14,551,060 B`, SHA-256 `73079d8153fedcf44e604b9120d810517771da2e4337039a29eda1a5189dec2c` (also copied to `_site/`).
- [wasm-chunk-pins.js](file:///C:/github/webizen-website/site/pkg/native-world/wasm-chunk-pins.js#L1-L10) and [wasm-chunks.js](file:///C:/github/webizen-website/site/world/wasm-chunks.js#L1-L26) operate with `KEY_CUSTODY_MODE = 'local-dev-deterministic'`.
- `site/pkg/native-world/qualified/` contains **365 gitignored files totaling 1,479.94 MiB** (inflating `site/` to `1,496.00 MiB`).

---

## 4. Server, Bundler, Adapter, Worker & CI/CD Pipeline Audit

### 4.1 Production Cloudflare Worker Miswiring (CRITICAL)

- [wrangler.jsonc](file:///C:/github/webizen-website/wrangler.jsonc#L1-L22):
  - Line 4: `"main": "tooling/cloudflare-worker/tile_proxy.mjs"` — deploys the **old tile-only proxy**, NOT [worker/src/index.mjs](file:///C:/github/webizen-website/worker/src/index.mjs#L1-L400)!
  - Line 15–21: `"assets": { "directory": "./_site", "binding": "ASSETS", "run_worker_first": ["/tiles/*"] }` — **omits** `/intenteco/*`, `/poiesis/*`, `/humancentrichealth/*`, `/assets.webizen.au/*`, and `*.pmtiles`.
  - **Missing bindings:** No `r2_buckets` (`WEBIZEN_ASSETS_R2`) and no `vars` (`MIRROR_ORIGINS`).
  - **Header conflict:** [tile_proxy.mjs](file:///C:/github/webizen-website/tooling/cloudflare-worker/tile_proxy.mjs#L36-L46) sets `Cross-Origin-Resource-Policy: same-origin` (no `COEP`, no `COOP`, no `Accept-Ranges`, no `Access-Control-Expose-Headers`), whereas `worker/src/index.mjs` sets `CORP: cross-origin` + `COEP: require-corp` + `COOP: same-origin` + `Accept-Ranges: bytes`.
  - **Runtime consequence:** On `webizen.au`, every `/intenteco/*`, `/poiesis/*`, `/humancentrichealth/*`, and `/assets.webizen.au/*` fetch falls through to static `./_site` (where none of those directories exist) and **returns 404**!

### 4.2 Static Bundler (`tooling/build_pages.py` & `_site/`)

- [build_pages.py](file:///C:/github/webizen-website/tooling/build_pages.py#L1-L451) + [build_pages.mjs](file:///C:/github/webizen-website/tooling/build_pages.mjs#L1-L22):
  - `_site/` total: **391 files, 60,648,515 B (57.84 MiB)**. Largest single file: `_site/pkg/native-world/webizen_world_bg.wasm` (**13.88 MiB**, well under the 25 MiB Cloudflare Pages cap).
  - Drops 366 files from `site/`: 365 under `site/pkg/native-world/qualified/` + `site/pkg/native-world/.gitignore`. **0** runtime JS/MJS files outside `qualified/` were dropped (all 8 live JS files are intact in `_site/`).
  - Lines 140–160 write `_headers` rules for `/packages/*`, `/intenteco/*`, `/poiesis/*`, `/humancentrichealth/*`, `/assets.webizen.au/*` — **dead rules** because none of those directories exist in `_site/`.
  - Lines 409–413 emit a bare single-line `404.html`: `<!doctype html><title>Not found</title><p>This path is not published on webizen.au.</p>`.

### 4.3 Local Review Server (`tooling/world_server.py`)

- [world_server.py](file:///C:/github/webizen-website/tooling/world_server.py#L1-L493):
  - Correctly implements seek-based HTTP 206 Range (`satisfiable_range`), `COEP: require-corp` + `COOP: same-origin` + `CORP: cross-origin`, CORS preflight, and deterministic `/mirror/{primary,primary-offline,secondary,tampered}/` failover endpoints.
  - Resolves `/intenteco/` → `C:\github\eco-intent` and `/poiesis/` → `C:\github\poiesis` (with GitHub raw fallback cache).
  - **Gap 1:** `_resolve_sibling_repo` (lines 90–120) does **not** resolve `/humancentrichealth/` even though `_is_cors_asset_path` (line 198) whitelists it.
  - **Gap 2:** Line 213 only falls back to `current.json` when `world.q42` does **not** exist — so locally it serves the stale `publication/generated/world.q42` (`17,092 B` instead of `17,006 B`).

### 4.4 QualiaDB Reader Adapter (`adapters/qualiadb/`)

- [q42_web.rs](file:///C:/github/webizen-website/adapters/qualiadb/q42_web.rs#L1-L41), [graph_paths.py](file:///C:/github/webizen-website/adapters/qualiadb/graph_paths.py#L1-L64), [build_reader.py](file:///C:/github/webizen-website/adapters/qualiadb/build_reader.py#L1-L12), [reader-build.json](file:///C:/github/webizen-website/adapters/qualiadb/reader-build.json#L1-L19): Genuine wrapper around `qualia_core_db::q42_volume::{UnifiedVolumeBuilder, Q42Volume}` with block verification and create-only build guard.
- Compiled Windows artifacts (`q42_web.exe` 2.46 MB, `q42_web.pdb` 3.33 MB, two `.rcgu.o` files) are stored directly inside `adapters/qualiadb/` (5.71 MiB total).

### 4.5 GitHub Actions Workflows (`.github/workflows/`)

- [ci.yml](file:///C:/github/webizen-website/.github/workflows/ci.yml#L1-L197): Runs `anti_mock_gate.py --strict-wave0`, `validate_open_world_schemas.py`, 25 MiB WASM check, Rust unit tests + 0-test guard, WASM checks, pytest, and Playwright E2E. **Weakness:** Uses `continue-on-error: true` on `Checkout sibling intenteco/cotter-bend-river fixture` (lines 72 & 157), silently masking missing sibling data in CI.
- [cloudflare.yml](file:///C:/github/webizen-website/.github/workflows/cloudflare.yml#L1-L47): Runs only `copy_aaa_review.py --check` + `npx wrangler deploy`; skips deploy silently when secrets are empty (line 46) and omits `anti_mock_gate.py` and schema checks.
- [pages.yml](file:///C:/github/webizen-website/.github/workflows/pages.yml#L1-L64): Runs `copy_aaa_review.py --check` + `tooling/build_pages.py` and deploys `./_site` to GitHub Pages (which cannot run Cloudflare Workers or serve `/intenteco/*` / `/poiesis/*` / `/tiles/*` at all).

---

## 5. Priority Remediation Order

1. **Rewire `wrangler.jsonc`** to `"main": "worker/src/index.mjs"`, bind `WEBIZEN_ASSETS_R2` (`r2_buckets`), configure `MIRROR_ORIGINS`, and expand `run_worker_first` to `["/tiles/*", "/intenteco/*", "/poiesis/*", "/humancentrichealth/*", "/assets.webizen.au/*", "*.pmtiles"]`.
2. **Fix stale hashes & lexicon-broken `.q42` files:** Refresh `data/ewm/packs-index.q42.yaml` (3/3 `pack.q42.yaml`), `data/ewm/gis/cotter-region.q42.yaml` (13/15 `.10d`), `data/publications/aaa/terrain-model-v2/scene.json`, and remove stale local `publication/generated/world.q42`. Rebuild the **5 `.q42` files** failing `q42_web.exe inspect` (`object missing from lexicon`).
3. **Deduplicate `data/ewm/realms/*.n3` / `.q42`** (currently 28,996 shared lines per realm) and delete duplicate `history-exhibit-01/vaults/*.q42` and stale `places/*-<hash>.q42` files.
4. **Fix HTML/route regressions:** Unify navbars, fix `aria-current="page"` on `cotter/index.html`, `p/cotter-corridor/community-grounds/index.html`, and `p/heliosphere/earth-orbit/index.html`, resolve `site/reading.html` vs `/publication/reading.html` duplication, and migrate hardcoded CSS (`native.css`, `journey/index.html`, `world-zones.html`) to VibeScript tokens (`REQ-CORE-07` / `ENF-13`).
5. **Purge repo/disk bloat & stubs:** Remove or externalize `migration/baseline/routes.json` (52.47 MiB tracked!), clear `site/pkg/native-world/qualified/` (1.45 GiB) and `artifacts/track-b/stale-historical-wasm-backup/` (25.02 MiB WASM), and replace empty `data_act_sportsground_assets.json` (40 `{}`) and 2-tile placeholder `.pmtiles` packs.
6. **Complete `/humancentrichealth/` mounting** or mark `clinical-anatomy.cartridge.q42.yaml` explicitly remote-only, and strip `/main/` path segments from local sibling URLs in `cotter-field-study.cartridge.q42.yaml`.
