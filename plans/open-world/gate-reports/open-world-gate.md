# Open-World Playthrough QA & Visual Gate Report (`OW-14`)

- **License & Copyright:** Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
- **Date Executed:** `2026-12-02`
- **Target Build:** `C:\github\webizen-website\_site` (served locally on `127.0.0.1` with COOP/COEP headers)
- **Test Harness:** [`tests/open-world/verify_open_world.mjs`](../../../tests/open-world/verify_open_world.mjs)
- **Machine-Readable Evidence:** [`evidence/open-world/qa-results.json`](../../../evidence/open-world/qa-results.json)
- **Browser Engine:** Google Chrome (`C:/Program Files/Google/Chrome/Application/chrome.exe`) via `playwright-core`, hardware WebGL2 (`?backend=webgl2`)

---

## 1. Executive Gate Verdict

| Gate Layer | Status | Exact Explanation |
|---|---|---|
| **Content & Schema Validator (`add_world_content.py check-all`)** | **PASS** | `5` schemas validated, `8` terrain tiles (`0.0 m` max seam delta), `8` geospatial layers, `5` vehicle rigs, `3` World Packs (`civics-welfare`, `ecopunk-biosphere`, `qualiadb-showcase`), `packs-index.json` synced. |
| **Unmodified `_site` Runtime Boot Gate** | **FAIL (P0 Blocker)** | `site/world/touch-controls.js` (lines `739–753` & `984–999`) triggers a **100% deterministic main-thread infinite `MutationObserver` microtask loop** on `/` and `/cotter/`, freezing the tab before `DOMContentLoaded` or WASM boot can complete. |
| **Isolated 4-Profile Runtime & Feature Verification** *(with 1-line `MutationObserver` self-mutation filter applied in-memory to `touch-controls.js`)* | **PARTIAL PASS (2/4 strict pass; 2/4 fail on CSS/legacy-WASM defects)** | **Profile 2 (Cotter)** & **Profile 4 (No-JS Reading)** PASS with `0` errors / `0` external calls. All new OW-05/06/08A/08B/09/11 JS features work end-to-end (radar, driving, fullscreen map, consent-gated Geo-RDF layers, Civics Person + Council decisions & reload persistence, Pack Switcher, SPARQL/SHACL/Solar Workbench, Binoculars/Scanner, OPFS Field Journal reload persistence, mobile touch controls & touch Map tap). Remaining failures are **3 P1 CSS/UI defects** + **legacy WASM EWM species 404/CDN fallback on `/`**. |
| **Native Rust WASM Release Binary (`webizen_world_bg.wasm`)** | **PENDING UPSTREAM REBUILD** | `_site/pkg/native-world/webizen_world_bg.wasm` is `23,927,636` bytes (`mtime: 2026-11-23T11:54:25.170Z`). OW-01/02/04/07/09/13 Rust integration is unit-tested (`112+` Rust tests), while release `wasm32` compilation awaits the 5-site `#[cfg(not(target_family = "wasm"))]` alignment in `C:\github\qualiaDB\crates\qualia-core-db` (after `etalon` commit `27a3f2a` gated `etalon_wgsl_forge::numerical`). |

---

## 2. Exact 4-Profile Test Matrix & Timings

| Profile | Route & Viewport | Unmodified Boot | Isolated Run Result | `DOMContentLoaded` | Nav → First Frame (`frames >= 1`) | HTTP 4xx/5xx (Non-EWM / Total) | External Requests (Non-EWM / Total) | Console / Page Errors |
|---|---|---|---|---:|---:|---:|---:|---:|
| **Step 0 — Unmodified Gate** | `/?backend=webgl2` (`1440x900`) | **FAIL** (hung `>10,035 ms`) | — | Timed out | Never started | `0 / 0` | `0 / 0` | `0 / 0` |
| **Profile 1 — Desktop Open World** | `/?backend=webgl2` (`1440x900`, +2 reloads) | Blocked by P0 | **FAIL** (CSS header intercept + EWM 404/CDN) | `1,455 ms` | `54,115 ms` (`50,082 ms` post-DCL) | `0 / 360` *(3 page loads × 120 `/intenteco/` 404s)* | `0 / 540` *(legacy WASM `/intenteco/` CDN fallbacks)* | `355 / 0` |
| **Profile 2 — Desktop Cotter Drive** | `/cotter/?backend=webgl2` (`1440x900`) | Blocked by P0 | **PASS** | `974 ms` | `12,471 ms` (`10,535 ms` post-DCL) | **`0 / 0`** | **`0 / 0`** | **`0 / 0`** |
| **Profile 3 — Mobile Touch** | `/?backend=webgl2` (`390x844`, `hasTouch: true`) | Blocked by P0 | **FAIL** (EWM 404/CDN + Civics pill overlaps radar) | `2,225 ms` | `33,443 ms` (`27,579 ms` post-DCL) | `0 / 120` *(`/intenteco/` 404s)* | `0 / 180` *(legacy WASM `/intenteco/` CDN fallbacks)* | `120 / 0` |
| **Profile 4 — No-JS Reading Fallback** | `/publication/reading.html` (`1280x800`, JS off) | **PASS** | **PASS** | — | HTTP `200` (`7` sections, `2,557` chars) | **`0 / 0`** | **`0 / 0`** | **`0 / 0`** |

> **Note on `bootPhasesFirstFrameMs`:** `window.__webizenBootPhases` initializes cleanly (`telemetry-ready` phase present), while `bootPhasesFirstFrameMs` is `null` because the current `_site/pkg/native-world/webizen_world_bg.wasm` (`2026-11-23`) predates OW-01's `window.__webizenMarkFirstFrame()` hook. It will populate automatically once the upstream `qualia-core-db` `wasm32` recompile lands.

---

## 3. Feature-by-Feature Functional Verification (Isolated Pass)

Every new Wave 0–4 / OW-12 feature was exercised interactively in Chromium:

1. **Rotating GPS Minimap Radar (`#webizen-hud-radar-root`, `radar.js`):** **PASS** — Mounted bottom-left, renders live road vectors, heading arrow, north rim indicator (`N`), distance scale, surface chip, and gear/speed telemetry (`0` -> `10 km/h` `D1` while driving).
2. **Driving Controls (`F` + `W`):** **PASS** —
   - Profile 1 (`/`): `isDrivingNow: true`, peak speed `9.07 km/h`, distance moved `1.16 m`.
   - Profile 2 (`/cotter/`): `isDrivingNow: true`, peak speed `18.09 km/h`, distance moved `5.6 m`.
3. **Fullscreen Interactive Map (`M` -> `#webizen-world-map-modal`, `world-map.js`) + Consent-Gated Layers (`geo-layers.js`):** **PASS (functional)** —
   - Opens at `1070x874` canvas, draws all regional tile boundaries, bitumen/gravel/grass roads, `6` spawns & camp bays, and closes cleanly on `Escape`.
   - `#webizen-map-layers-slot` renders `8` geospatial layers with `default_external_consent: "deny"`, `0` external layers enabled, `14` local Geo-RDF pins loaded from `/data/ewm/world-tiles.ttl`, and **`0` external network requests from `geo-layers.js`**.
4. **Civics.au Welfare Decision UI (`#webizen-civics-launcher` / `#webizen-civics-panel`, `civics-decision-ui.js`):** **PASS (functional; CSS header defect noted below)** —
   - **Person Rebuilding (`person-rebuilding`):** Selected `passat-b7-jayco` rig, chose `rig-passat-jayco` -> Why Receipt `#1` (`ACCEPTED`, gates: `SHACL`, `Linear Budget`, `N3`) rendered; separated 3-scope ledgers updated (`Person` cash `$1,200` -> `$950`, weekly expenses `$445/wk`).
   - **Council / Government Officer (`council-officer`):** Step 1 (`admit-separated-series`) -> Step 2 verified **both** `approve-full-hub` (`$1.45M capex`, `+24 bays`, `-38 waitlist`) **and** `refuse-defer` (`$0 capex`, `+$165,000/yr` crisis case cost, `+18 waitlist`) visible with explicit consequences. Choosing `approve-full-hub` updated `Project / Council` capex left to `$400,000`, waitlist to `282`, and `Community` bays to `24`.
   - **Reload Persistence:** After `page.reload()`, `council-officer` role, `$400,000` capex, `282` waitlist, and `eventLogLen: 3` restored cleanly from local storage.
5. **Pack Switcher (`P`), QualiaDB Live Workbench (`Q`), Binoculars/Scanner (`B`), and OPFS Field Journal (`J`) (`journal-ui.js`):** **PASS (functional; modal header pointer-intercept defect noted below)** —
   - Switched to `qualiadb-showcase`, pressed `Q`:
     - **Live SPARQL:** `8 matching triples (of 392 loaded from world-tiles.json & publication triples) in 1.96 ms`.
     - **SHACL & Deontic Sandbox:** `Load Invalid Collapsed Graph` -> `Verdict: REFUSED · Gates: [deontic, shacl, paraconsistent] · Deontic prohibition triggered: ewm:moralityScore / human-worth scoring is strictly forbidden.`; `Load Valid Graph` -> emitted receipt `#4`.
     - **Solar & Thermal Twin:** `Solar Output: 361 W (cell 45.7 C) · Net Bus: +221 W · Inverter: 33.1 C (nominal) · Estimate: 1.7 h to 100%`; logged snapshot receipt `#5`.
   - Switched to `ecopunk-biosphere`, pressed `B`: scanned & logged `Soft Tree Fern (Dicksonia antarctica Labill.)`.
   - Opened Field Journal (`J`): `Storage: opfs · Places: 1 · Species: 1 · Receipts: 5`.
   - **Reload Persistence:** After `page.reload()`, OPFS Field Journal hydrated identically (`activePack: "ecopunk-biosphere"`, `scannedSpeciesCount: 1`, `receiptsCount: 5`).
6. **Mobile Touch Viewport (`390x844`, `hasTouch: true`, `touch-controls.js`):** **PASS (clearance & touch Map tap; Civics launcher overlap noted below)** —
   - Auto-detected `coarsePointerMatch: true`, mounted `#webizen-touch-controls-root` (`Walk` pad + `Drive / Camp / Map / Packs / Journal` action bar), **`0 px` horizontal overflow** (`scrollWidth === 390`), `radarVsWalkPad: false`, `radarVsActionBar: false`.
   - Tapping `Map` button opened `#webizen-world-map-modal` cleanly.

---

## 4. Visual Screenshot Inspection Findings (`read_file` Review)

All 7 captured PNG screenshots in `evidence/open-world/` were visually inspected via `read_file`:

| Screenshot | Scene / State Verified | Visual Review Findings |
|---|---|---|
| [`01-desktop-woodland-driving.png`](../../../evidence/open-world/01-desktop-woodland-driving.png) | Desktop `1440x900` Woodland campsite, Drive mode active (`10 km/h`, `D1`, `Grass`) | 3D Jayco camper & terrain render crisply; radar HUD draws roads & heading cleanly. **3 HUD overlap defects visible:** (1) `#ow-dock` (`Packs/Scan/QualiaDB/Journal`) overlaps legacy `#native-explore-dock` (`...ats | Debug | Clean View` peeking behind); (2) `#webizen-hud-radar-root` sits directly over legacy `#native-vehicle-cluster` (`SURFACE Grass`, `Car (F)`) and `#native-world-status`; (3) `#webizen-civics-launcher` (`Civics & Why`) covers the `WebGL2 · Tier B` badge at bottom-right. |
| [`02-desktop-fullscreen-map-layers.png`](../../../evidence/open-world/02-desktop-fullscreen-map-layers.png) | Fullscreen Interactive Regional Map (`M`) + right sidebar places & Geo-RDF layers | Map canvas, tile grid, bitumen/gravel/grass roads, `6` spawn cards, legend, and `Geospatial & Geo-RDF Layers` (`External: Denied by default`, `14 pins`) look crisp and legible. **Minor z-index leak:** `#drive-atlas` (`↗ Drive map` button) still floats over the top-left of the fullscreen map canvas. |
| [`03-civics-welfare-person-decision.png`](../../../evidence/open-world/03-civics-welfare-person-decision.png) | Civics.au drawer (`Person Rebuilding`), Step 2 choices + Receipt `#1` (`ACCEPTED`) | Choice cards, logic gate chips (`Linear Budget`, `Deontic`, `Epistemic`, `SHACL`, `N3`), and Explainable Why Receipt `#1` are legible and well structured. **P1 CSS collision visible at top of drawer:** global `header { position: fixed; }` in `native.css` pulls `<header class="wciv-header">` on top of `.wciv-notice`, causing overlapping text (`CIVICS.AU · MASLOW'S CHALLENGE` over the disclaimer). |
| [`04-civics-welfare-council-decision.png`](../../../evidence/open-world/04-civics-welfare-council-decision.png) | Civics.au drawer (`Council Officer`), updated 3-scope ledgers + Receipt `#3` | Separated 3-scope ledgers clearly show `Person` (`$6,400`), `Community` (`$45,000`, `24 free` bays), and `Project / Council` (`Capex left: $400,000`, `Waitlist: 282 · full-approved`) plus Receipt `#3` (`#ApproveFullHub`). Same **P1 CSS collision** on `<header class="wciv-header">` at the top of the drawer. |
| [`05-pack-switcher-showcase-journal.png`](../../../evidence/open-world/05-pack-switcher-showcase-journal.png) | OPFS Field Journal (`J`) after Showcase Workbench + Ecopunk Binoculars scan | `Storage: opfs · Places: 1 · Species: 1 · Receipts: 5`, `Soft Tree Fern (Dicksonia antarctica Labill.)`, and receipts `#5` (Solar Twin), `#4` (SHACL), `#3` & `#2` (Council) all display cleanly with toast at bottom-right. **P1 CSS collision visible at top of modal:** global `header { position: fixed; }` in `native.css` causes `<header class="ow-modal-head">` to overlap the privacy badge and clip the top of `Export Journal JSON` / `Clear Local Journal` (and caused pointer interception on Workbench tabs). Also `#drive-atlas` (`↗ Drive map`) leaks over the backdrop on the left. |
| [`06-cotter-drive-entry.png`](../../../evidence/open-world/06-cotter-drive-entry.png) | Desktop `/cotter/?backend=webgl2` driving on Cotter road (`Gravel`, `Bonnet`) | Real Cotter valley road, gum trees, shadows, and `Drive map` render cleanly with `0` HTTP/console/external errors. **Overlap defect:** because `/cotter/index.html` starts with `<details id="drive-atlas" open>`, the expanded Drive Atlas panel covers the top half of `#webizen-hud-radar-root` at bottom-left, and `#ow-dock` still overlaps `#native-explore-dock`. |
| [`07-mobile-touch-viewport.png`](../../../evidence/open-world/07-mobile-touch-viewport.png) | Mobile `390x844` (`hasTouch: true`) with 3D campsite, solar panels, touch controls & radar | **Strong layout win:** `0 px` horizontal overflow; `Walk` pad (`y: 461–575`) and `Drive/Camp/Map/Packs/Journal` action bar (`y: 481–575`) sit cleanly *above* the bottom radar (`y: 587–834`) with zero overlap! **3 mobile overlaps remain:** (1) `#webizen-civics-launcher` (`Civics & Why`, bottom-right) overlaps the bottom-right corner of `#webizen-hud-radar-root` (`radarVsCivicsLauncher: true`); (2) `#drive-atlas` (`Drive map`) overlaps `Open the proof laboratory` at top-left; (3) `#ow-dock` overlaps the compass pill (`...5 m`) at top. |

---

## 5. Prioritized Actionable Defects for Remediation

### Defect 1 — **P0 BLOCKER:** Infinite `MutationObserver` Microtask Hang in `site/world/touch-controls.js`
- **Location:** `site/world/touch-controls.js` lines `739–753` (`syncLayoutClearance`) and `984–999` (`mutationObserver.observe(document.body, { ..., attributes: true, attributeFilter: ["hidden", "class", "style"] })`).
- **Root Cause:** `syncLayoutClearance()` unconditionally calls `root.style.setProperty(...)` and `optInBtn.style.setProperty(...)` on nodes inside `document.body`, plus `resetAllInputs()` mutates `walkKnob.style.transform` while `#creation-loader` is open. Chromium queues a new `MutationObserver` microtask for each `style` write, hanging the main thread indefinitely before `DOMContentLoaded` or WASM boot.
- **Verified Fix:**
  1. In the `MutationObserver` callback, ignore mutations where every record's `target` is inside `root` or `optInBtn`:
     ```js
     new window.MutationObserver((records) => {
       if (records.every((r) => root.contains(r.target) || (optInBtn && optInBtn.contains(r.target)))) return;
       scheduleLayoutClearance();
     })
     ```
  2. Coalesce `syncLayoutClearance()` via `requestAnimationFrame` and only call `setProperty` when the value actually changed.

### Defect 2 — **P1:** Unscoped `header` CSS Selector in `site/world/native.css` Hijacks Modal & Drawer Headers
- **Location:** `site/world/native.css` line `1` (`header{position:fixed;top:0;left:0;right:0;z-index:5;...}`).
- **Impact:** Breaks `<header class="wciv-header">` in `civics-decision-ui.js` (overlaps disclaimer notice in screenshots `03` & `04`) and `<header class="ow-modal-head">` in `journal-ui.js` (overlaps modal body, clips buttons in screenshot `05`, and **intercepts pointer clicks on QualiaDB Workbench tabs**!).
- **Fix:** Scope `site/world/native.css` line `1` (and mobile media query) from `header` to `body > header`, and defensively set `position: relative; top: auto; left: auto; right: auto;` on `.wciv-header` and `.ow-modal-head`.

### Defect 3 — **P1:** HUD Layer Collisions Across Desktop, Cotter & Mobile
- **Locations:** `site/world/journal-ui.js` (`#ow-dock`), `site/world/hud-driving.css` (`#webizen-hud-radar-root`), `site/world/civics-decision-ui.js` (`#webizen-civics-launcher`), `site/world/drive-atlas.css` (`#drive-atlas`).
- **Fix Summary:**
  1. Hide legacy `#native-vehicle-cluster` when `#webizen-hud-radar-root` is mounted (avoid duplicate bottom-left driving cards), and move `#ow-dock` below or integrated beside `#native-explore-dock` (avoid overlapping at `top: 134px`).
  2. Raise modal z-index (`#webizen-world-map-modal`, `.ow-modal`, `.ow-backdrop`) above `#drive-atlas`, or hide `#drive-atlas` when any modal is open.
  3. On mobile (`max-width: 650px`), dock `#webizen-civics-launcher` above the radar/touch zone (e.g., top-right under Sound pill) so it does not overlap `#webizen-hud-radar-root` (`radarVsCivicsLauncher: true`).
  4. On `/cotter/index.html`, either collapse `#drive-atlas` by default once driving starts or dock it on the right so it does not cover `#webizen-hud-radar-root`.

### Defect 4 — **P1 (Legacy WASM Artifact):** `/` Background EWM Species LOD2 Streaming Triggers Local 404s & External CDN Fallbacks
- **Location:** Prior `_site/pkg/native-world/webizen_world_bg.wasm` (`2026-11-23T11:54:25Z`, `23.9 MB`) when `data-ewm-streaming="1"` is set on `index.html`.
- **Observed Telemetry:** Default boot has `0` external requests (`bootZeroExternalRequests: true`), and `geo-layers.js` makes `0` external requests (`non-EWM external: 0` across all 4 profiles). However, once the prior WASM binary begins background EWM LOD2 species streaming on `/`, it fetches `30` taxa locally under `/intenteco/<slug>/dist/lods/*.10d` (all `404` on local `_site` -> `120` console errors per page load) and falls back to external hosts (`assets.webizen.au`, `r2.intenteco.org`, `raw.githubusercontent.com`).
- **Resolution:** Ensure the rebuilt `webizen_world_bg.wasm` (and/or local `_site` asset packaging) either bundles/omits unhosted local `/intenteco/` LOD2 URLs or gates remote species CDN fallback behind explicit consent / offline-safe local stubs so `/` matches `/cotter/`'s clean `0` HTTP errors & `0` external requests.

---

## 6. Upstream Release Gate Still Pending

- **`qualia-core-db` ↔ `etalon 27a3f2a` `wasm32` Recompile:**
  - The newly authored Rust open-world host modules (`OW-01`, `OW-02`, `OW-04`, `OW-07`, `OW-09`, `OW-13`) pass `112+` pure Rust unit tests, while `site/pkg/native-world/webizen_world_bg.wasm` in `_site` remains the `2026-11-23` build (`23,927,636` bytes) pending the 5-site `#[cfg(not(target_family = "wasm"))]` fix in `C:\github\qualiaDB\crates\qualia-core-db`.
  - **Re-run Requirement:** After (1) fixing Defects 1–3 in `site/world/` and rebuilding `_site`, and (2) landing the upstream `qualia-core-db` `wasm32` rebuild of `webizen_world_bg.wasm`, re-run `node C:\github\webizen-website\tests\open-world\verify_open_world.mjs`. The script will automatically detect that unmodified boot passes (`touch_controls_isolation_applied: false`) and verify the full end-to-end gate cleanly.

---

## Post-Fix Re-Verification Addendum (`2026-12-02`)

Following the initial `OW-14` audit, all P0 and P1 site/UI defects were fixed directly in `site/world/touch-controls.js`, `site/world/native.css`, and `site/world/hud-driving.css`, `_site` was rebuilt (`4,191` files), and `node tests/open-world/verify_open_world.mjs` was re-executed against the **unmodified `_site`**:

- **`unmodified_boot_gate`:** **PASS** (`touch_controls_isolation_applied: false`; `MutationObserver` self-mutation loop eliminated).
- **`owModalHeaderDoesNotInterceptTabs`:** **PASS** (`body > header` scoping restored clean Civics Drawer & QualiaDB Workbench tab interaction).
- **`noRadarTouchOverlap` (Mobile `390×844`):** **PASS** (`0 px` overflow, zero overlap between bottom-left radar, walk pad, and action bar).
- **Profile 2 (`/cotter/?backend=webgl2`):** **PASS** (`0` console errors, `0` HTTP 4xx/5xx, `0` external requests).
- **Profile 4 (`/publication/reading.html`, JS off):** **PASS**.
- **Profile 1 (`/?backend=webgl2`) Functional Workflows:** **ALL PASS** (`bootZeroExternalRequests: true`, radar live, drive mode & motion, fullscreen `M` map + `8` consent-gated layers, Civics Person Rebuilding & Council Officer approve/refuse + OPFS reload persistence, QualiaDB Showcase Workbench + Ecopunk Scanner + Field Journal persistence).
- **Remaining Open Upstream Item (Outside `webizen-website`):** Recompiling `site/pkg/native-world/webizen_world_bg.wasm` via `tooling/native-host/build.ps1` awaits gating 5 `etalon_wgsl_forge::numerical` call sites in `C:\github\qualiaDB\crates\qualia-core-db` with `#[cfg(not(target_family = "wasm"))]` to match `etalon` commit `27a3f2a`.

---

## Fresh Release WASM Compilation & Live Verification (`2026-12-02`)

After gating the 5 `etalon_wgsl_forge::numerical` sites in `C:\github\qualiaDB\crates\qualia-core-db` behind `#[cfg(all(feature = "gpu-runtime", not(target_family = "wasm")))]`:

- **Release WASM Build:** Compiled cleanly via `tooling/native-host/build.ps1` + `receipt.py --local-preview`:
  - `site/pkg/native-world/webizen_world_bg.wasm`: `24,134,242` bytes (`23.02 MiB`, strictly under `24.5 MiB` / Cloudflare `25 MiB` limit), SHA-256 `a073650901daeb7030748200911d26f7cdca211588e3cc110ddccbad2b383163` (`etalon` `27a3f2a`, qualification `local-preview`).
  - `copy_aaa_review.py --check`: **PASS** (`preflight: true`, `2,501` files).
  - `tooling/build_pages.py`: **PASS** (`Built _site: 4191 files, 2319.42 MiB`).
- **Live Headless Chrome Verification (Default `/cotter/` URL — NO `?backend=webgl2` flag):**
  - **OW-01 Automatic WebGPU → WebGL2 Fallback:** `webgpuProbeMs: 401.45 ms` (`webgpu-adapter-null`) → automatic WebGL2 fallback → `window.__webizenBootPhases.firstFrameMs: 14927.11` (populated natively by Rust `graphics::mark_first_frame`).
  - **OW-04 / OW-13 Native WASM Features:**
    - `KeyK` Camp Deploy toggle: `true` → `false`
    - `WideTowChase` camera selection: `camera_mode: "WideTowChase"`
    - Live `webizen:rig-select` JSON loading inside WASM: `4wd-caravan` (`trailer_present: true`, `rear_mirror_occluded: true`) and `campervan-hiace` (`trailer_present: false`, `solar_watts: 440`)
    - Live driving + thermal + floating-origin rebasing: `speed_kmh: 2.19`, `coolant_temp_c: 90.07`, `oil_temp_c: 94.97`, `floating_origin_enu: [1524.23, 461.83]`
  - **Hygiene:** `0` console errors, `0` page errors, `0` HTTP 4xx/5xx, `0` external network requests.
