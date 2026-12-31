<!-- Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 -->

# Adversarial Forensic Audit 08 — Poiesis 225-Repo Made-World Corpus, Highway Corridors, Vehicles, Orbital Assets & `game-demo` Integration

**Copyright (c) 2026 Timothy Charles Holborn | https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com | License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) preserving moral and material interests (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)).**

- **Audit Mode:** Strictly read-only forensic inspection (zero source, data, asset, or repo modifications).
- **Auditor:** Subagent 8 — Poiesis 225-Repo Made-World Auditor.
- **Target Scope:** All `225` directories under `C:\github\poiesis\*` (`220` asset repos + `5` non-asset/tooling dirs), cross-referenced against `C:\github\webizen-website` (`HEAD` `297924ea701d78a0b073b9e29abe25415d6bb2ee` + dirty working tree).
- **Raw Machine Artifacts (scratch):**
  - [scan_poiesis.py](file:///C:/Users/Hp/.gemini/antigravity/brain/8b5ab492-5399-4883-9cf2-35e521906437/scratch/subagent-08/scan_poiesis.py)
  - [poiesis_scan_summary.json](file:///C:/Users/Hp/.gemini/antigravity/brain/8b5ab492-5399-4883-9cf2-35e521906437/scratch/subagent-08/poiesis_scan_summary.json)
  - [poiesis_scan_full.json](file:///C:/Users/Hp/.gemini/antigravity/brain/8b5ab492-5399-4883-9cf2-35e521906437/scratch/subagent-08/poiesis_scan_full.json)
  - [analyze_poiesis.py](file:///C:/Users/Hp/.gemini/antigravity/brain/8b5ab492-5399-4883-9cf2-35e521906437/scratch/subagent-08/analyze_poiesis.py)
  - [deep_checks.py](file:///C:/Users/Hp/.gemini/antigravity/brain/8b5ab492-5399-4883-9cf2-35e521906437/scratch/subagent-08/deep_checks.py)

---

## Executive Verdict Matrix

Every audited component is classified using the five mandatory verdicts: `WIRED & WORKING`, `REAL CODE, UNWIRED / DEAD`, `PARTIAL / BROKEN / REGRESSED`, `HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)`, and `STUB / FAKE / VERIFICATION THEATER`.

| Component / Subsystem | Verdict | Core Forensic Evidence |
|---|---|---|
| `[x]` Gate Marks in [MASTER-HMC-AND-WORLD-MIGRATION-TODO.md](file:///C:/github/webizen-website/docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md) vs. Receipt & Reality | **STUB / FAKE / VERIFICATION THEATER** | Every row in Priorities A–D claims `[x]G [x]A [x]B [x]S [x]C [x]H`, yet [final-corpus-receipt.json](file:///C:/github/webizen-website/evidence/ewm-v2/final-corpus-receipt.json) itself records `"gate_passed": false`, `"track_b_corpus_complete": false`, `"violations_count": 58`; `202/220` repos have `"human_review_status": "unreviewed_publish_as_is"` (`0/220` human-reviewed); `0/220` have `.impo` files or `IMPO` Sec 19; `0/204` primary `-pbr.10d` files have `AREF`/`IOVR`/`INST` (`0x0301..0x0303`). |
| 22 `corridor-*` Highway Repos + `civil-corridor-base-tiles` | **STUB / FAKE / VERIFICATION THEATER** | All `22` `corridor-*` repos are tiny `504.0 × 8.48–36.28 × 504.0 m` pancake stub discs (e.g., 840 km Hume M31 and 1,675 km Eyre A1 are both `504 × 504 m`, `1,808` tris, `918` verts), z-fighting in preview PNGs, sharing only `2` copy-pasted `actuation.vibe` templates (`12` + `10`), and **0/22** are referenced anywhere in `native/world-host/src`, `site/realms/*.vibe`, `data/ewm/realms/*.n3`, or `data/ewm/cartridges/*.yaml`. |
| `cotter-road-corridor` | **PARTIAL / BROKEN / REGRESSED** | Only corridor referenced in active Rust ([era_vehicles.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/era_vehicles.rs)), spans `2,576.61 × 114.70 × 1,106.55 m` (`3,600` tris), **floating datum `min_y = +21.87 m`**, uses generic `39c3d37529af7103` boilerplate `actuation.vibe`, and renders as a hairline black ribbon in a grey void in [three-quarter-view-assumed.png](file:///C:/github/poiesis/cotter-road-corridor/previews/three-quarter-view-assumed.png). |
| Corpus Wiring into `webizen-website` Active Runtime | **PARTIAL / BROKEN / REGRESSED** | Only **`46 / 220` (`20.9%`)** poiesis asset repos appear in `native/world-host/src`, `site/realms/*.vibe`, `site/world/*.vibe`, `data/ewm/realms/*.n3`, or `data/ewm/cartridges/*.yaml`. The remaining **`174 / 220` (`79.1%`)** are orphaned on disk (only mentioned as static HTML text cards in `site/atlas/world-expansion.html` / `world-zones.html` or unread `plenum-world-index.q42.yaml`). |
| `jayco-vintage-windup-camper` (geometry & `actuation.vibe`) | **PARTIAL / BROKEN / REGRESSED** | Strongest visual prop in sample (recognizable pop-up canvas bed-ends, drawbar, jockey wheel, jacks, roof vent) and **real** 130-line `actuation.vibe` pack/unpack state machine ([actuation.vibe](file:///C:/github/poiesis/jayco-vintage-windup-camper/source/actuation.vibe#L1-L130)). However, carries trademarked `"jayco"` slug & decal (`REQ-GOV-03` violation), non-uniform `scale_x/y/z` cheat, only `12` quins in `artefact.q42`, and `39.15 MB` `.hmc` (`1.23 MB` `.10d` inside). |
| Converted Real-Car Fleet (`audi`, `volvo`, `peugeot`, `subaru`) | **PARTIAL / BROKEN / REGRESSED** | Visually catastrophic melted/crumpled meshes. `audi-a4-avant-2009-silver` and `volvo-xc70-2006-grey` share the **same broken hull silhouette & same `actuation.vibe` template (`c316f8038d9d716d`)** with z-fighting window rectangles and floating headlights; `peugeot-306-cabriolet-red` has floating windshield & crumpled door; `subaru-liberty-wagon-1996-white` is a shattered origami wedge with a steering wheel poking through the windshield. `volvo` `.hmc` is `75.12 MB` (`1.99 MB` `.10d`); `subaru` `.hmc` is `73.72 MB` (`2.39 MB` `.10d`). All 4 violate `REQ-GOV-03` brand naming. |
| Orbital Spacecraft & Exhibits (`ocs-star-taxi`, `orbital-*`, `starman-roadster-exhibit`, `eva-orbital-flight-suit`) | **STUB / FAKE / VERIFICATION THEATER** | `9 / 10` repos share the exact same generic `39c3d37529af7103` `actuation.vibe` template containing `morph_respiratory_or_service`, `phenology_or_epoch_blend`, and `satiety_or_load_01` (copied from an organism template!). Visually: `ocs-star-taxi` has detached floating wheels; `orbital-habitat` is 2 white capsules + 4 flat blue slabs + 2 yellow slabs; `eva-orbital-flight-suit` is a primitive low-poly snowman; `starman-roadster-exhibit` couples a crude red convertible to a grey soda-can cylinder. |
| Vehicle Offsets & Brand-Keyed Placement in `world-host` | **HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)** | [vehicle_placements.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/vehicle_placements.rs#L10-L15) bakes `include_str!("../../../../../data/ewm/cartridges/cotter-vehicle-offsets.q42.yaml")` at compile time and hardcodes `"car-passat-b7"` / `"passat-b7-jayco"` ([vehicle_placements.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/vehicle_placements.rs#L65-L71)). [terrain_grid.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/terrain_grid.rs#L49-L66) hardcodes Passat B7 and Jayco footprints. |
| `REQ-GOV-03` Trademark Hygiene & Namespace Migration | **PARTIAL / BROKEN / REGRESSED** | **`9` repo slugs** contain trademarked brand names (`audi`, `jayco`, `passat`, `peugeot`, `starlink`, `starman`, `subaru`, `telstra`, `volvo`), plus `webizen-epoch-corridor-navigator` references 5 of them in content. **`202 / 220` (`91.8%`)** asset repos retain legacy un-migrated namespaces in `ontology/*.n3` (`https://ecopunk.org/` in `199`, `https://qualiadb.org/` in `170`). |
| `15` Colonial / Historical Asset Repos + `showground-talbingo-tumut` | **PARTIAL / BROKEN / REGRESSED** | **`16 / 220` asset repos have ZERO `.hmc` and ZERO `.10d` files**, confirmed in [final-corpus-receipt.json](file:///C:/github/webizen-website/evidence/ewm-v2/final-corpus-receipt.json) (`violations_count: 58`). |
| `poiesis/game-demo` (`rolling-commons-shell` + `pack-export`) | **REAL CODE, UNWIRED / DEAD** | Contains working QualiaDB-native Rust systems (`drive_contacts.rs` 8-point PGA `Motor` hitch/wheel sampling, `session_journal.rs` `.q42j` `MutableQ42Session` transaction journal, `pack_validation.rs` cold-path `BundleReader`/`.10d`/`SKL2` verifier, `vehicle_cabins.rs`, `rig_workshop.rs`, `workshop_assembly.rs`, `variant_resolver.rs`, `talbingo_scenes.rs`). **Zero** modules imported or reused by `webizen-website/native/`. |
| Binary Container Structure (`QBDL` v1, `.10d` v2, `HOLO 0x0306`, `MAT5`, `TXVR`, `UV01`) | **WIRED & WORKING** (structurally only — not visual/semantic) | All `204` sealed `.hmc` bundles are 4 KB-aligned `QBDL` v1 with `manifest/ontological_index.cborld` and `KTX2` entries; all `204` primary `-pbr.10d` files have valid `.10d` v2 headers, `HOLO 0x0306` CRC-verified payloads, `MAT5`, `TXVR 0x0412`, `UV01` (Sec 14), and `EONT` (Sec 17). Note: `152/157` static buildings/utilities/sculptures still carry spurious `SKL2` (Sec 16), and non-`-pbr` `.10d` files suffer **`22.47%` (`33.14 / 147.47 MB`)** `TOPOLOGY` + `SPATIAL_INDEX` wire-bloat (up to **`90.43%`**). |

---

## 1. Full 225-Repo Inventory & Categorization

All `225` directories under `C:\github\poiesis\*` were scanned directly on disk via [scan_poiesis.py](file:///C:/Users/Hp/.gemini/antigravity/brain/8b5ab492-5399-4883-9cf2-35e521906437/scratch/subagent-08/scan_poiesis.py).

| Category | Total Dirs | With `.hmc` | Missing `.hmc` | Notes |
|---|---:|---:|---:|---|
| Civic landmarks, buildings & precincts | `88` | `84` | `4` | Includes `showground-*` (`24` dirs, `23` w/ `.hmc`), capitals, universities, convention centres, historic cottages |
| Community grounds kits & utilities | `64` | `63` | `1` | `skid-*` (`19`), `community-*` (`16`), camp/farm/off-grid props; missing: `colonial-expedition-tent-1834` |
| Highway corridors | `24` | `24` | `0` | `22` `corridor-*` + `cotter-road-corridor` + `civil-corridor-base-tiles` |
| Vehicles, trailers, campers & vessels | `16` | `13` | `3` | Missing: `colonial-barque-ship-1834`, `colonial-whaling-rowboat-1834`, `lhotsky-1834-cart` |
| Sculptures, exhibits, signage & emblems | `11` | `10` | `1` | Missing: `lhotsky-brass-pocket-watch-1834` |
| Orbital spacecraft & exhibits | `10` | `10` | `0` | `7` `orbital-*` + `ocs-star-taxi` + `starman-roadster-exhibit` + `eva-orbital-flight-suit` |
| Other figures / colonial personas | `7` | `0` | `7` | All `7` unsealed (raw 3D + `.q42` only): `colonial-mounted-police-1838`, `colonial-soldier-1834`, `dr-john-lhotsky-1834`, `james-macfarlane-1836`, `ngarigu-family-woman-1834`, `ngarigu-guide-1834`, `scottish-settler-1834` |
| Non-asset / tooling siblings | `5` | `1` (`game-demo`) | `4` | `__pycache__`, `_albedo-src`, `game-demo` (3 `.hmc` in `web/assets/`), `webizen-os-shell`, `website` |
| **Total** | **`225`** | **`205`** (`204` asset + `1` `game-demo`) | **`20`** (`16` asset + `4` non-asset) | `220` standalone made-world asset repos |

**Missing `.hmc` / `.10d` asset repos (`16 / 220`):**
`bilgalera-whaling-cottage-1842`, `colonial-barque-ship-1834`, `colonial-expedition-tent-1834`, `colonial-mounted-police-1838`, `colonial-soldier-1834`, `colonial-whaling-rowboat-1834`, `dr-john-lhotsky-1834`, `james-macfarlane-1836`, `lhotsky-1834-cart`, `lhotsky-brass-pocket-watch-1834`, `monaro-slab-hut-1834`, `ngarigu-family-woman-1834`, `ngarigu-guide-1834`, `omeo-log-gaol-1858`, `scottish-settler-1834`, `showground-talbingo-tumut` (only `1` file total!).

---

## 2. Binary Container Measurements Across All 220 Asset Repos

### 2.1 `.hmc` Bundles (`204` primary `dist/<slug>.hmc` files)
- **Format:** `204 / 204` are `QBDL` v1 (`BUNDLE_FLAG_PAGE_ALIGN_4096` set on `204 / 204`).
- **Total primary `.hmc` disk footprint:** **`2,837.21 MiB`** (`2,970.4 MiB` across all `208` `.hmc` files in `C:\github\poiesis` including `game-demo`).
- **`manifest/ontological_index.cborld` present:** `204 / 204`.
- **`KTX2` embedded inside `.hmc`:** `204 / 204` (note: **`0 / 220`** have standalone `.ktx2` files on disk under `dist/`).
- **Raw `.png` still embedded inside `.hmc`:** `204 / 204` (previews/turnarounds/rasters packed alongside KTX2).
- **Extreme texture bloat examples:**
  - `field-studio-explorer-kit/dist/field-studio-explorer-kit.hmc`: **`131.89 MiB`** (`28` entries, `6` KTX2, `2` PNG), yet embedded `.10d` total is only **`0.25 MiB`** (`99.8%` textures/overhead!).
  - `volvo-xc70-2006-grey/dist/volvo-xc70-2006-grey.hmc`: **`75.12 MiB`** (`1.99 MiB` `.10d` inside) — for a melted, visually broken hull.
  - `subaru-liberty-wagon-1996-white/dist/subaru-liberty-wagon-1996-white.hmc`: **`73.72 MiB`** (`2.39 MiB` `.10d` inside) — for a shattered origami mesh.
  - `jayco-vintage-windup-camper/dist/jayco-vintage-windup-camper.hmc`: **`39.15 MiB`** (`1.23 MiB` `.10d` inside).

### 2.2 `.10d` Containers (`1,121` `dist/**/*.10d` files excl. `variants/`, `204` primary `-pbr.10d`)
| Binary Feature / Section | Present in Primary `-pbr.10d` (`n=204`) | Finding |
|---|---:|---|
| `.10d` v2 header (`10d\0`) | `204 / 204` | All v2 |
| `HOLO` (`0x0306`) valid CRC-32C payload | `204 / 204` | Structurally valid |
| `MAT5` (Section `13`) | `204 / 204` | Note: `previews/review-receipt.json` was rendered from legacy `dist/<slug>.10d` (`canonical-MAT1`, `texture_coordinates: "absent"`!) |
| `TXVR` (`0x0412`) valid records | `204 / 204` | Present |
| `UV01` (Section `14`) | `204 / 204` | Present in `-pbr.10d` |
| `EONT` (Section `17`) | `204 / 204` | Present |
| `AREF` (`0x0301`) / `IOVR` (`0x0302`) / `INST` (`0x0303`) | **`0 / 204`** | Zero two-tier constituency despite `[x]S` marks! |
| `IMPO` (Section `19`) & `dist/**/*.impo` | **`0 / 204`** (`0 / 220` on disk) | Zero octahedral impostors despite `[x]G` marks! |
| `CLUSTER_DAG` (Section `23`) | **`0 / 204`** | Absent across entire corpus |
| `SKL2` (Section `16`) | `174 / 204` | **Spurious on static assets:** `80/84` (`95.2%`) civic buildings/precincts, `62/63` (`98.4%`) community grounds/utilities, `10/10` (`100%`) sculptures/emblems carry `SKL2`! (`0/24` highway corridors — solely because `verify_corpus_hmc.py` flags corridors/roads.) |

### 2.3 `TOPOLOGY` (Sec 10) + `SPATIAL_INDEX` (Sec 11) Wire-Bloat (`1,121` `dist/**/*.10d` files)
Across all `1,121` `dist/**/*.10d` files (`147.47 MiB` total), **`33.14 MiB` (`22.47%`)** is non-render `TOPOLOGY` (`21.38 MiB`) + `SPATIAL_INDEX` (`11.76 MiB`):

| `.10d` Variant Tier | File Count | Total MiB | `TOPOLOGY` + `SPATIAL_INDEX` MiB | Wire-Bloat % |
|---|---:|---:|---:|---:|
| `*-pbr.10d` | `204` | `24.22` | `0.00` | `0.00%` |
| base (`dist/<slug>.10d`) | `207` | `28.40` | `1.11` | `3.92%` |
| `dist/lods/lod0.10d` | `204` | `42.74` | `10.76` | **`25.19%`** |
| `dist/lods/lod1.10d` | `204` | `12.88` | `4.08` | **`31.70%`** |
| `dist/lods/lod2.10d` | `204` | `9.22` | `2.86` | **`31.03%`** |
| `other` (`space-camp/`, `derivatives/`, `impostor.10d`) | `98` | `30.01` | `14.32` | **`47.71%`** |

Worst individual wire-bloat offenders:
- `passat-mib-aero-kit/dist/space-camp/passat-warp-bubble.10d`: **`90.43%`** (`433,184 + 286,768` of `796,160 B`)
- `passat-mib-aero-kit/dist/space-camp/passat-mib-pods.10d`: **`87.60%`** (`196,688 + 134,944` of `378,560 B`)
- `unimelb-old-quadrangle/dist/lods/lod2.10d`: **`87.11%`** (`408,736 + 287,056` of `798,784 B`)
- `unimelb-melbourne-connect/dist/lods/lod2.10d`: **`87.07%`**
- `canberra-parliament-house/dist/lods/lod2.10d`: **`86.79%`**
- `subaru-liberty-wagon-1996-white/dist/lods/impostor.10d`: **`84.63%`** (`1,441,880` of `1,703,840 B` — an impostor bloated with topology!)
- `jayco-vintage-windup-camper/dist/derivatives/jayco-vintage-windup-camper-film-h5.10d`: **`84.55%`**

### 2.4 AABB Ground Datum (`min_y` from `HOLO 0x0306`)
Of `204` primary `-pbr.10d` files: `191` satisfy `|min_y| <= 0.01 m`, **`4` float**, and **`9` sink**:
- **Floating:** `cotter-road-corridor` (`+21.8700 m`), `biology-helix-sculpture` (`+3.8255 m`), `field-observatory-dome` (`+1.1650 m`), `electric-canal-narrowboat` (`+0.0200 m`).
- **Sunken:** `orbital-rocket-body` (`-1.7200 m`), `orbital-comms-sat` (`-1.3900 m`), `orbital-habitat` (`-1.2200 m`), `orbital-eo-sat` (`-0.9200 m`), `orbital-shard-debris` (`-0.4247 m`), `natural-pool` (`-0.0800 m`), `orbital-panel-debris` (`-0.0600 m`), `orbital-cubesat` (`-0.0520 m`), `canberra-metro-lrv-tram` (`-0.0159 m`). (Orbital craft are center-pivoted rather than `base_centered_ground_contact`.)

### 2.5 `.q42` Volumes — Exact Quin Counts (LZ4 SuperBlock Decoded)
Decoding all `672` `.q42` files using the exact `<QII` `block_dir` entry layout in [q42_volume.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/q42/q42_volume.rs#L1480-L1515) (**`0` parse errors**):
- **`index.q42` (`n=204`):** bytes min `1,350`, median `2,555`, max `3,262`; **quins min `3`, median `12`, max `18`**. (`peugeot-306-cabriolet-red` and `subaru-liberty-wagon-1996-white` hold just **`3` quins**!)
- **`artefact.q42` (`n=204`):** bytes min `1,868`, median `6,258`, max `21,764`; **quins min `8`, median `69`, max `436`**. (`peugeot` = `8` q, `cotter-road-corridor` = `11` q, `jayco-vintage-windup-camper` = `12` q, `corridor-hume-highway-m31` = `60` q.)
- **`other` `.q42` (`n=60`):** bytes min `2,145`, median `2,524`, max `74,032`; **quins min `11`, median `11`, max `1,671`** (`webizen-epoch-corridor-navigator/dist/epochs-and-corridors.q42` = `972` q).
- **`*-gtop.q42` (`n=204`):** **NOT** `Q42\0` RDF volumes! Their binary magic is `GTOP\x01\x00\x00\x00` (geometric topology blob wearing a `.q42` file extension).

### 2.6 Sidecars & Maturity Tiers
- Disk presence across `220` asset repos: `.m64` = `204`, `.emf` = `204`, `.qac` = `202`, `.vbc` = `202`, `.impo` = **`0`**, `.ktx2` = **`0`**.
- `manifest.q42.yaml` `maturity_tier`: **`197` at `M0` (`89.5%`)**, only **`12` at `M1` (`5.5%`)** (`canberra-parliament-house`, `community-grounds-kit`, `field-studio-explorer-kit`, `jayco-vintage-windup-camper`, `passat-mib-aero-kit`, `rover-field-utility-4wd`, `state-library-victoria`, `station-wagon-field-car`, `subaru-liberty-wagon-1996-white`, `unimelb-melbourne-connect`, `unimelb-old-quadrangle`, `volvo-xc70-2006-grey`).
- `dossier/claims.json` `human_review_status`: **`202` = `"unreviewed_publish_as_is"`**, `16` = missing `claims.json`, `2` = missing field — **`0 / 220` human-reviewed**.

---

## 3. Boilerplate / Copy-Paste Detection (`actuation.vibe` & `custodianship-charter.n3`)

Normalizing slugs, route strings, floats, and 4-digit years across all `204` `source/actuation.vibe` files collapses **`204` files into only `62` unique templates**:

| Normalized SHA-256 Prefix | Repo Count | Lines / Bytes | Template Evidence |
|---|---:|---|---|
| **`39c3d37529af7103`** | **`90`** | `69 L / 2,382 B` | Generic stub returning `morph_respiratory_or_service`, `phenology_or_epoch_blend`, and `satiety_or_load_01` — applied identically to `ocs-star-taxi`, all `7` `orbital-*` craft, `starman-roadster-exhibit`, `canberra-parliament-house`, `cotter-road-corridor`, `civil-corridor-base-tiles`, `station-wagon-field-car`, `touring-campervan`, `passat-mib-aero-kit`, all `19` `skid-*` units, and `community-*` kits! ([ocs-star-taxi/source/actuation.vibe](file:///C:/github/poiesis/ocs-star-taxi/source/actuation.vibe#L1-L69)) |
| **`0d0698bd65cd06e2`** | `13` | `65 L / 2,363 B` | `showground-*` + `campground-talbingo-jounama` |
| **`ba86dc4fcb885f96`** | **`12`** | `69 L / 2,501 B` | Highway corridor stub #1 (`beacon_flash = 0.5 + 0.5 * math.sin(...)`, `trigger_wildlife_dusk_advisory`) ([corridor-hume-highway-m31/source/actuation.vibe](file:///C:/github/poiesis/corridor-hume-highway-m31/source/actuation.vibe#L1-L69)) |
| **`458265d359dc32b4`** | **`10`** | `70 L / 2,695 B` | Highway corridor stub #2 (other 10 `corridor-*` repos) |
| **`b6cdf5d34f04abe8`** | `7` | `65 L / 2,653 B` | Coastal/QLD precincts (`airlie-beach`, `noosa`, `mossman-gorge`, etc.) |
| **`1a5c8bcd90b347d1`** | `6` | `65 L / 2,491 B` | Convention centres / universities (`brisbane`, `cairns`, `perth`, `qut`, `griffith`) |
| **`e100eded0e95b4bc`** | `6` | `65 L / 2,621 B` | Northern NSW `showground-*` batch |
| **`03e8f8b6b3697ecc`** | `3` | `65 L / 2,373 B` | Canberra civic buildings |
| **`c316f8038d9d716d`** | `2` | `74 L / 2,944 B` | `audi-a4-avant-2009-silver` & `volvo-xc70-2006-grey` (identical template!) |

- **`ontology/custodianship-charter.n3`:** **`197 / 204` (`96.6%`)** share the **single normalized template hash `5c43b154aea1a622`**.
- **Copy-pasted semantic mismatch (corridor example):** [corridor-hume-highway-m31/manifest.q42.yaml](file:///C:/github/poiesis/corridor-hume-highway-m31/manifest.q42.yaml#L20-L27) assigns `L1: "skl2_articulated_joint_tree"`, `L2: "soft_tissue_or_mechanism_mrp1"`, and `L4: "cellular_or_service_hygiene_layer"` to a highway; [corridor-hume-highway-m31/ontology/index.n3](file:///C:/github/poiesis/corridor-hume-highway-m31/ontology/index.n3#L11-L14) assigns `"skl2_door_louvre_flag_joint_tree"`, `"night_window_glow_and_louvre_mrp1"`, and `"public_foyer_hygiene_and_access"`; [corridor-hume-highway-m31/ontology/artefact.n3](file:///C:/github/poiesis/corridor-hume-highway-m31/ontology/artefact.n3#L10-L27) gives the Hume Highway `made:curbMassKg "140000.0"`, `made:WalkInPortal`, `poiesis:PlantingSocket`, and `poiesis:StockingSocket`, while [corridor-hume-highway-m31/ontology/shapes.shacl.ttl](file:///C:/github/poiesis/corridor-hume-highway-m31/ontology/shapes.shacl.ttl#L6-L9) checks the mismatched namespace `poiesis:curbMassKg`!

---

## 4. Deep-Dive: All 24 Highway Corridor Repos

**Verdict:** `STUB / FAKE / VERIFICATION THEATER` for all `22` `corridor-*` repos + `civil-corridor-base-tiles`; `PARTIAL / BROKEN / REGRESSED` for `cotter-road-corridor`.

Despite titles claiming `"OSM Surveyed"` major Australian highways (e.g., Hume Highway M31 ~840 km, Eyre Highway A1 ~1,675 km, Pacific Highway M1 ~790 km, Bruce Highway A1 ~1,679 km), **every single one of the `22` `corridor-*` repos is a `504 m × 504 m` flat pancake stub disc** with `maturity_tier: "M0"`, copy-pasted building/organism `L1/L2/L4` strata, `2` boilerplate `actuation.vibe` scripts, and **ZERO references in active Webizen Rust/Vibe/N3/cartridge code**.

| Repo Slug | `.hmc` Bytes | `-pbr.10d` Bytes | Dimensions (m) | `HOLO` / `MAT5` / `UV01` | `actuation.vibe` | `webizen-website` Active Runtime Wiring |
|---|---:|---:|---|---|---|---|
| `civil-corridor-base-tiles` | `8,138,752` | `36,800` | `1.76 × 0.24 × 1.75` (`1,008` tris) | Yes / Yes / Yes | `39c3d37529af7103` | **None** (`rt=0`, `data=0`) |
| `corridor-barton-highway-a25` | `10,383,360` | `69,696` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only (`world-expansion.html`, `world-zones.html`) |
| `corridor-bruce-highway-north-a1` | `10,174,464` | `57,472` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `458265d359dc32b4` | Static HTML brochure only |
| `corridor-bruxner-highway-b60` | `10,186,752` | `53,376` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `458265d359dc32b4` | Static HTML brochure only |
| `corridor-captain-cook-highway-fnq` | `10,186,752` | `53,440` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `458265d359dc32b4` | Static HTML brochure only |
| `corridor-eyre-highway-nullarbor-a1` | `10,174,464` | `57,536` | `504.0 × 8.48 × 504.0` (`1,808` tris) | Yes / Yes / Yes | `458265d359dc32b4` | Static HTML brochure only |
| `corridor-federal-highway-m23` | `10,174,464` | `57,408` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only |
| `corridor-great-ocean-road-b100` | `11,902,976` | `181,632` | `504.0 × 8.48 × 504.0` (`7,632` tris) | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only |
| `corridor-gwydir-highway-b76` | `10,186,752` | `53,312` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `458265d359dc32b4` | Static HTML brochure only |
| `corridor-hume-highway-m31` | `10,170,368` | `57,344` | `504.0 × 8.48 × 504.0` (`1,808` tris) | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only |
| `corridor-kings-highway-b52` | `10,240,000` | `61,440` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only |
| `corridor-maroondah-high-country-b300` | `10,186,752` | `53,504` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only |
| `corridor-monaro-highway-b23` | `10,174,464` | `57,408` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only |
| `corridor-new-england-highway-a15` | `10,174,464` | `57,472` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `458265d359dc32b4` | Static HTML brochure only |
| `corridor-newell-highway-a39` | `10,174,464` | `57,408` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `458265d359dc32b4` | Static HTML brochure only |
| `corridor-northbourne-commonwealth-axis` | `12,603,392` | `201,984` | `504.0 × 36.28 × 504.0` (`20,560` tris) | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only |
| `corridor-olympic-highway-a41` | `12,595,200` | `201,792` | `504.0 × 14.78 × 504.0` | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only |
| `corridor-pacific-highway-m1` | `10,600,448` | `86,016` | `504.0 × 8.48 × 504.0` (`3,152` tris) | Yes / Yes / Yes | `458265d359dc32b4` | Static HTML brochure only |
| `corridor-princes-highway-south-a1` | `12,447,744` | `200,960` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only |
| `corridor-snowy-mountains-highway-b72` | `11,038,720` | `118,976` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only |
| `corridor-sturt-highway-a20` | `12,201,984` | `198,592` | `504.0 × 14.78 × 504.0` | Yes / Yes / Yes | `ba86dc4fcb885f96` | Static HTML brochure only |
| `corridor-sunshine-motorway-mary-valley` | `10,309,632` | `65,728` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `458265d359dc32b4` | Static HTML brochure only |
| `corridor-sw-wa-karri-coast-highway` | `10,174,464` | `57,536` | `504.0 × 8.48 × 504.0` | Yes / Yes / Yes | `458265d359dc32b4` | Static HTML brochure only |
| `cotter-road-corridor` | `9,990,144` | `88,896` | `2,576.61 × 114.70 × 1,106.55` (`3,600` tris) | Yes / Yes / Yes | `39c3d37529af7103` | `era_vehicles.rs` (floating `min_y=+21.87m`) |

---

## 5. Exact Runtime Wiring Audit (`webizen-website` vs. `C:\github\poiesis\*`)

Cross-referencing all `225` directory names strictly against active executable/boot files in `C:\github\webizen-website`:

| Active Webizen Layer | Distinct Poiesis Asset Repos Referenced | Sample / Key Finding |
|---|---:|---|
| `native/world-host/src/**/*.rs` | **`37`** (`38` raw minus `"website"` word hit) | Zero `corridor-*`, zero `showground-*`, zero civic/university landmarks, zero `orbital-*` (only `ocs-star-taxi`, `starman-roadster-exhibit`, `eva-orbital-flight-suit`, `cotter-road-corridor`, Cotter camp props, selected `skid-*`, `community-*`, vehicles) |
| `site/realms/*.vibe` + `site/world/*.vibe` | **`5`** | `community-grounds-kit`, `river-pontoon`, `skid-iso-20-plant`, `skid-mod-compute`, `station-wagon-field-car` |
| `data/ewm/realms/*.n3` | **`17`** | `biology-helix-sculpture`, `canopy-timber-pavilion`, `commons-rig-workshop`, `community-civic-hall`, `community-grounds-growing-station`, `community-grounds-kit`, `community-mesh-comms-mast`, `field-observatory-dome`, `field-studio-explorer-kit`, `jayco-vintage-windup-camper`, `memory-frond-sculpture`, `portable-folding-solar-array`, `starlink-mini-field-terminal`, `station-wagon-field-car`, `tidal-vessel-sculpture`, `timber-storage-barn`, `timber-truss-footbridge` |
| `data/ewm/cartridges/*.yaml` | **`3`** | `community-grounds-kit`, `starman-roadster-exhibit`, `station-wagon-field-car` |
| `data/ewm/construct-graph.q42` | **DOES NOT EXIST** | Referenced by [MASTER-HMC-AND-WORLD-MIGRATION-TODO.md](file:///C:/github/webizen-website/docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md#L466) as verified! |
| **Union (active runtime + realms + cartridges)** | **`46 / 220` (`20.9%`)** | **`174 / 220` (`79.1%`) ORPHANED from live Webizen runtime** |

Note: `site/atlas/world-expansion.html` and `site/atlas/world-zones.html` contain **zero** `<canvas>`, **zero** `wasm`, **zero** `fetch`, and **zero** `.hmc` URLs — they are static HTML listing brochures. Neither `plenum-world-index.q42` nor `plenum-world-index.q42.yaml` is referenced anywhere inside `native/world-host/src`, `site/realms/*.vibe`, or `data/ewm/cartridges/*.yaml`.

---

## 6. `REQ-GOV-03` Trademark Brand Leaks & Legacy Namespace Audit

### 6.1 Trademarked Brand Identifiers
- **`9` repo slugs** contain trademarked brand names directly:
  1. `audi-a4-avant-2009-silver` (`audi`)
  2. `jayco-vintage-windup-camper` (`jayco`, plus `"Jayco Swan"` in `actuation.vibe` and visible `"JAY..."` decal in preview PNG!)
  3. `passat-mib-aero-kit` (`passat`, plus `"car-passat-b7"` / `"passat-b7-jayco"` hardcoded in [vehicle_placements.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/vehicle_placements.rs#L65-L71) and [terrain_grid.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/terrain_grid.rs#L49-L66))
  4. `peugeot-306-cabriolet-red` (`peugeot`)
  5. `starlink-mini-field-terminal` (`starlink`)
  6. `starman-roadster-exhibit` (`starman`)
  7. `subaru-liberty-wagon-1996-white` (`subaru`)
  8. `telstra-tower-black-mountain` (`telstra`)
  9. `volvo-xc70-2006-grey` (`volvo`)
- Additional content hits: `webizen-epoch-corridor-navigator` references `audi`, `peugeot`, `subaru`, `telstra`, `volvo`; `ocs-star-taxi` references `starman`.

### 6.2 Legacy Un-Migrated Namespaces
`verify_corpus_hmc.py` only enforces `https://ns.civics.au/` on top-level `manifest.q42.yaml`, leaving **`202 / 220` (`91.8%`)** asset repos carrying legacy un-migrated namespaces in `ontology/*.n3`:
- `https://ecopunk.org/`: **`199` repos** (e.g., [corridor-hume-highway-m31/ontology/custodianship-charter.n3](file:///C:/github/poiesis/corridor-hume-highway-m31/ontology/custodianship-charter.n3#L1-L5))
- `https://qualiadb.org/`: **`170` repos** (e.g., [corridor-hume-highway-m31/ontology/index.n3](file:///C:/github/poiesis/corridor-hume-highway-m31/ontology/index.n3#L1-L16))
- Prohibited political-absolutism terminology hits across scanned `manifest.q42.yaml`, `source/actuation.vibe`, and `ontology/*.n3/.ttl`: **`0`**.

---

## 7. Direct Visual Inspection Report (`read_file` on `previews/three-quarter-view-assumed.png`)

All `16` inspected previews are `2048×2048` native offscreen renders of the legacy `dist/<slug>.10d` (`canonical-MAT1`, untextured vertex/material fallback). Honest pixel-level quality assessment:

| Repo Preview PNG | Visual Verdict | Honest Pixel Description |
|---|---|---|
| [corridor-hume-highway-m31](file:///C:/github/poiesis/corridor-hume-highway-m31/previews/three-quarter-view-assumed.png) | **Unusable stub** | Flat grey/green pancake disc with severe diagonal z-fighting striping, one straight brown road ribbon, and a single tiny teal box. |
| [corridor-pacific-highway-m1](file:///C:/github/poiesis/corridor-pacific-highway-m1/previews/three-quarter-view-assumed.png) | **Broken / mangled** | Flat z-fighting pancake disc with exploded dark triangular shards floating across an orange slab. |
| [cotter-road-corridor](file:///C:/github/poiesis/cotter-road-corridor/previews/three-quarter-view-assumed.png) | **Unusable** | Hairline-thin black squiggly spline floating in a blank grey void; no roadbed width, verges, or terrain visible. |
| [audi-a4-avant-2009-silver](file:///C:/github/poiesis/audi-a4-avant-2009-silver/previews/three-quarter-view-assumed.png) | **Severely broken** | Melted grey blob, solid black grille/skirt, floating yellow/cyan rectangles for headlights, z-fighting teal side window blotches. |
| [volvo-xc70-2006-grey](file:///C:/github/poiesis/volvo-xc70-2006-grey/previews/three-quarter-view-assumed.png) | **Severely broken (clone)** | Dark slate-blue clone of the exact same melted hull silhouette, grille, floating beige headlights, orange corners, and z-fighting side windows as `audi-a4-avant-2009-silver`. |
| [peugeot-306-cabriolet-red](file:///C:/github/poiesis/peugeot-306-cabriolet-red/previews/three-quarter-view-assumed.png) | **Severely broken** | Imploded red body shell with floating flat cyan windshield, crumpled protruding door, detached rear wheel arch, and floating boot flap. |
| [subaru-liberty-wagon-1996-white](file:///C:/github/poiesis/subaru-liberty-wagon-1996-white/previews/three-quarter-view-assumed.png) | **Severely broken** | Shattered white origami wedge with steering wheel poking through the windshield, disconnected brown rear gap, floating mirror, detached black bottom rail. |
| [jayco-vintage-windup-camper](file:///C:/github/poiesis/jayco-vintage-windup-camper/previews/three-quarter-view-assumed.png) | **Good stylized asset** | Crisp, recognizable pop-up windup camper with cantilevered canvas bed-ends, A-frame drawbar, jockey wheel, stabiliser jacks, fold-out step, roof vent, and visible `"JAY..."` decal (brand leak). |
| [station-wagon-field-car](file:///C:/github/poiesis/station-wagon-field-car/previews/three-quarter-view-assumed.png) | **Clean toy blockout** | Chunky Lego-like SUV with rounded untextured blue windows and flat blue roof slab; clean topology but strictly stylized low-poly toy grade. |
| [touring-campervan](file:///C:/github/poiesis/touring-campervan/previews/three-quarter-view-assumed.png) | **Clean toy blockout** | Stylized orange/cream retro van with awning on two thin poles and flat brown table slab; clean but untextured. |
| [canberra-parliament-house](file:///C:/github/poiesis/canberra-parliament-house/previews/three-quarter-view-assumed.png) | **Crude z-fighting blockout** | Recognizable boomerang grassed roof and flagpole mast, but heavy z-fighting on curved walls/forecourt and circular pancake disc cut-off. |
| [canberra-old-parliament-house](file:///C:/github/poiesis/canberra-old-parliament-house/previews/three-quarter-view-assumed.png) | **Crude z-fighting blockout** | Flat extruded white/teal box on a z-fighting circular pancake disc. |
| [showground-epic-canberra](file:///C:/github/poiesis/showground-epic-canberra/previews/three-quarter-view-assumed.png) | **Crude z-fighting blockout** | Flat pancake disc with striped z-fighting green/grey ground and low rectangular sheds. |
| [sydney-central-clocktower-concourse](file:///C:/github/poiesis/sydney-central-clocktower-concourse/previews/three-quarter-view-assumed.png) | **Crude z-fighting blockout** | Plain rectangular obelisk peg for the clocktower and extruded beige/teal slabs on a z-fighting pancake disc. |
| [community-civic-hall](file:///C:/github/poiesis/community-civic-hall/previews/three-quarter-view-assumed.png) | **Clean toy blockout** | Charming low-poly hall with teal roof, bell cupola, potted cones, flat blue windows, and untextured surfaces. |
| [timber-truss-footbridge](file:///C:/github/poiesis/timber-truss-footbridge/previews/three-quarter-view-assumed.png) | **Clean toy blockout** | Recognizable timber planks, trusses, yellow post caps, and grey concrete abutments; crisp but untextured. |
| [ocs-star-taxi](file:///C:/github/poiesis/ocs-star-taxi/previews/three-quarter-view-assumed.png) | **Primitive / broken** | Smooth black teardrop hull with **two tiny detached floating black wheels** underneath and a jagged blue blotch canopy. |
| [orbital-habitat](file:///C:/github/poiesis/orbital-habitat/previews/three-quarter-view-assumed.png) | **Primitive blockout** | Literally 2 white capsules, 1 grey cylinder, 4 flat blue rectangles, 2 flat yellow rectangles, and 1 blue sphere. |
| [starman-roadster-exhibit](file:///C:/github/poiesis/starman-roadster-exhibit/previews/three-quarter-view-assumed.png) | **Primitive blockout** | Low-poly red convertible with floating headlights and white head-blob coupled to a grey soda-can cylinder upper stage. |
| [eva-orbital-flight-suit](file:///C:/github/poiesis/eva-orbital-flight-suit/previews/three-quarter-view-assumed.png) | **Primitive blockout** | Low-poly white snowman/Minecraft astronaut: tube legs, boxy torso with seam gap, bent-tube arms, jagged brown visor blotch, flat shoe slabs. |
| [starlink-mini-field-terminal](file:///C:/github/poiesis/starlink-mini-field-terminal/previews/three-quarter-view-assumed.png) | **Clean prop (floating cable)** | Recognizable flat white dish and roof mount bracket with a stiff vertical black cable dangling into empty space. |
| [passat-mib-aero-kit](file:///C:/github/poiesis/passat-mib-aero-kit/previews/three-quarter-view-assumed.png) | **Unfinished untextured kit** | Floating brown-grey aerodynamic pods, discs, and curved spoiler arc in mid-air. |

*(Total `22` preview PNGs directly inspected via `read_file`.)*

---

## 8. Working Capabilities in `C:\github\poiesis\game-demo` Never Integrated

**Verdict:** `REAL CODE, UNWIRED / DEAD`

`C:\github\poiesis\game-demo\crates\rolling-commons-shell` ([Cargo.toml](file:///C:/github/poiesis/game-demo/crates/rolling-commons-shell/Cargo.toml#L1-L28)) and `pack-export` contain substantive, QualiaDB-native Rust systems (`qualia-core-db`, `qualia-geospatial`, `qualia-sim`, `vibe`, `vibe-wasm`) with **zero** reuse in `C:\github\webizen-website\native\`:

1. **8-point PGA `Motor` vehicle + trailer hitch terrain sampling:** [drive_contacts.rs](file:///C:/github/poiesis/game-demo/crates/rolling-commons-shell/src/drive_contacts.rs#L1-L88) (`fl/fr/rl/rr` + `tfl/tfr/trl/trr` + 3 road camber heights).
2. **Offline-first `.q42j` transactional session journal:** [session_journal.rs](file:///C:/github/poiesis/game-demo/crates/rolling-commons-shell/src/session_journal.rs#L1-L90) (`MutableQ42Session` committing `NQuin` geospatial waypoints with Lamport clock and XOR parity).
3. **Cold-path `.hmc`/`.10d`/`SKL2` verifier over `qualia_core_db::bundle::BundleReader`:** [pack_validation.rs](file:///C:/github/poiesis/game-demo/crates/rolling-commons-shell/src/pack_validation.rs#L1-L90).
4. **Additional un-integrated simulation modules:** `vehicle_cabins.rs` (`20,111 B`), `drive_session.rs` (`20,835 B`), `rig_workshop.rs` (`17,182 B`), `workshop_assembly.rs` (`17,822 B`), `variant_resolver.rs` (`14,275 B`), `fauna_animation.rs` (`9,446 B`), `quadruped_animation.rs` (`7,277 B`), `resident_animation.rs` (`13,632 B`), `talbingo_scenes.rs` (`24,372 B`), `talbingo_vegetation.rs` (`17,661 B`), `taxon_bindings.rs` (`14,525 B`), and `continuum_bridge.rs` (`47,143 B`).

The only overlap in `C:\github\webizen-website\native\` is two hardcoded `"talbingo"` coordinate tuples in `native/data-pack-builder/regional_pack.rs` (`L58`, `L208`).

---

## 9. Verification-Theater Mechanism Identified

In [verify_fleet_completion.py](file:///C:/github/poiesis/website/tools/verify_fleet_completion.py#L48-L100), automated "fleet completion" checks merely test whether `previews/turnaround.png` *exists* on disk and whether regexes match `L0:`..`L6_` tokens in `manifest.q42.yaml`. Meanwhile, [final-corpus-receipt.json](file:///C:/github/webizen-website/evidence/ewm-v2/final-corpus-receipt.json) itself reports `"gate_passed": false`, `"track_b_corpus_complete": false`, and **`"violations_count": 58`**, while [MASTER-HMC-AND-WORLD-MIGRATION-TODO.md](file:///C:/github/webizen-website/docs/MASTER-HMC-AND-WORLD-MIGRATION-TODO.md) checks `[x]` on every single repository row across all six `[G][A][B][S][C][H]` gates.
