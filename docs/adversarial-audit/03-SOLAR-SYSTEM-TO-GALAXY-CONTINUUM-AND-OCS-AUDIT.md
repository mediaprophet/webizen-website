<!-- Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 -->

# 03 — Solar System to Galaxy Continuum & OCS Forensic Audit

> **Attribution & Licensing**  
> Copyright (c) 2026 Timothy Charles Holborn | https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com | License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) preserving moral and material interests (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)).

**Audit Target:** `C:/github/webizen-website` (`HEAD 297924e` + uncommitted dirty working tree), `C:/github/eco-intent` (`celestial-*`, `earth-magnetosphere`), `C:/github/poiesis` (`ocs-star-taxi`, `orbital-*`, `starman-roadster-exhibit`), and upstream `C:/github/qualiaDB` cosmic/astronomy modules.  
**Audit Posture:** Strictly read-only forensic inspection of source code, call graphs outside `#[cfg(test)]`, binary headers/digests, and direct pixel inspection of headed browser PNG captures. No docstrings, `[x]` checklists, or closeout receipts were trusted.  
**Auditor:** Subagent 3 (Cosmos & Galaxy Auditor)

---

## Executive Verdict

`webizen-world` **cannot perform seamless Earth → Orbit → Solar System → Galaxy exploration or navigation**. Beneath extensive OCS v2.2.0 naming, Q42/N3 schemas, and multi-regime comments, the live runtime delivers:

1. **A hard discontinuous fake swap at 10–11.5 km**, replacing local flat-Earth catchment terrain with a **357 KB (`366,016 B`) UV-sphere marble textured at `1024×512` (`39.09 km/pixel`)** placed on a **fake 24–175 km projection shell** (`earth_r = 16,182.9 m` at `shell_dist = 34,982.4 m` when the HUD claims `"Earth WGS84 · 38.2 km"`). In [live-04-climb.png](file:///C:/github/webizen-website/evidence/space-camp/headed/live-04-climb.png), the viewer sees the **entire blurry globe (`673 px` horizontal span, `~55°` angular diameter)** instead of real Earth's `167.48°` curved horizon — a **393× radius shrink** and **3.04× angular distortion**.
2. **A broken, split-brain floating origin that does NOT rebase outside `LocalEnu` and does NOT rebase `Y` (altitude)**. `recenter_quantized_live_world` only executes inside `if in_local_enu` ([ewm_tick.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/ewm_tick.rs#L41-L201)), passes empty slices for terrain tiles, vehicles, and instance matrices, and fixes `anchor_m[1] = 0.0` ([origin.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/origin.rs#L261-L266)). Above 10 km, `space_camp.rs` mutates `convertible_craft.space_pos_m` while `locomotion/core_step.rs` independently mutates `core.pos` — the two coordinate systems are completely desynchronized.
3. **Zero 3D Galactic navigation whatsoever.** `hyg_star_dome` is **not** a 3D GPU star dome — it is a CPU-projected HTML `<svg id="hyg-star-dome-svg">` overlay ([projection.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/hyg_star_dome/projection.rs#L95-L246)) showing only **79 stars** (`0.066%` of HYG v4.2) while **dropping all 3D parsec coordinates (`hygX_pc`, `hygY_pc`, `hygZ_pc`, `distancePc`)**! You cannot fly to Alpha Centauri, Sirius, Orion, Sagittarius A*, exoplanets, or Milky Way spiral arms. Zero Gaia streaming exists (`0` hits in `native/world-host/src`). `ScaleRegime::GalacticCosmos` triggers prematurely at `1.0e12 m` (**`6.68 AU` — inside Saturn's orbit!**) and simply aliases to `HeliocentricIcrf` with a renamed HUD label.
4. **Even at maximum `MetricWarp` (`1,485,000,000 m/s ≈ 4.95c`), interstellar travel is mathematically impossible in real time**: reaching Alpha Centauri (`4.367 ly`) requires **322.0 continuous days**, Sagittarius A* (`26,670 ly`) requires **5,383.8 years**, and crossing the Milky Way (`100,000 ly`) requires **20,188.6 years**.

---

## Component Verdict Matrix

| Component | Path | Exact Verdict | Core Forensic Evidence |
|---|---|---|---|
| **OCS Frame Origin & Scale Thresholds** | [ocs_frames/origin.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/origin.rs#L1-L435) | `PARTIAL / BROKEN / REGRESSED` | Re-exports `OcsGalacticPose64`, `icrf_to_galactic_matrix`, `heliocentric_icrf_to_galactic_m`, `galactic_to_heliocentric_icrf_m`, `ecef_to_heliocentric_icrf_m`, `heliocentric_icrf_to_ecef_m` with **0 live callers**. Overrides `qualia-geospatial` thresholds downward by 8×–100× (`HELIOCENTRIC_TO_GALACTIC_M = 1.0e12` m = `6.68 AU`). `#![allow(dead_code)]` on [ocs_frames/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/mod.rs#L6). |
| **OCS Frame Tree (`OcsFrameTree`)** | [ocs_frames/tree.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/tree.rs#L1-L273) & [tree_q42.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/tree_q42.rs#L1-L227) | `HARDCODED RUST LOCK-IN (REQUIRES RECOMPILE)` | Default tree hardcodes 11 nodes (Milky Way root, Sun, Earth, Moon, Mars, Starman, 4 SE AU bioregions, Cotter) frozen at `JD 2461360.5` (`2026-11-16`). `merge_from_quin_index` IS wired in [bridge.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/bridge.rs#L204) and [cabin_hud.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/cabin_hud.rs#L97-L137), adding 14 Solar System bodies from `cosmos-catalog.q42`, **never** `hyg-bright-stars.q42`. |
| **OCS Co-located Stack** | [ocs_frames/colocated.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/colocated.rs#L1-L134) | `PARTIAL / BROKEN / REGRESSED` | Hardcodes check requiring `usri == "urn:omni:v1:physical:observable:standard:earth:wgs84"` ([colocated.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/colocated.rs#L74-L76)). Cannot represent off-Earth frames. |
| **OCS Cosmic Compass** | [ocs_frames/compass.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/compass.rs#L1-L224) | `WIRED & WORKING` | Live caller via [ui/compass.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ui/compass.rs#L129-L145) computing RA/Dec, Galactic `(l, b)`, and HEALPix sector strings from camera `(yaw, pitch)`. Direction-only (no 3D position). |
| **Live Floating Origin Rebaser** | [plenum_world/floating_origin.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_world/floating_origin.rs#L1-L131) | `PARTIAL / BROKEN / REGRESSED` | Called ONLY inside `if in_local_enu` ([ewm_tick.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/ewm_tick.rs#L41-L201)). Passes empty slices `&mut []` for terrain tiles, vehicles, and instance matrices ([floating_origin.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_world/floating_origin.rs#L102-L115)). Never rebases `Y` altitude (`anchor_m[1] = 0.0`). |
| **Celestial Body Catalog & Streamer** | [celestial_bodies/catalog.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/celestial_bodies/catalog.rs#L1-L258) & [celestial_stream.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/celestial_stream.rs#L1-L370) | `PARTIAL / BROKEN / REGRESSED` | Only 9 hardcoded entries in `CELESTIAL_ASSETS` (missing Mercury, Uranus, Neptune, Europa, Titan despite existing in `cosmos-catalog.ttl`). Explicitly **skips `MESH_EARTH_ATMOSPHERE`** ([celestial_stream.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/celestial_stream.rs#L150-L152)). 5 of 9 hardcoded fallback SHA-256 hashes are **stale** vs disk. `#![allow(dead_code)]` on [celestial_bodies/mod.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/celestial_bodies/mod.rs#L19). |
| **Celestial Body Placement & Frustum** | [celestial_bodies/placement.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/celestial_bodies/placement.rs#L1-L345) | `PARTIAL / BROKEN / REGRESSED` | `horizon_gpu_placement_with_spin` squashes every planet, Moon, Sun, and Starman onto a fake `[24 km, 175 km]` shell. `sidereal_spin_quat` uses arbitrary cartoon speeds (Earth day = `4.19 min`!). `recommended_camera_near_far_m`, `recommended_camera_far_plane_m`, `synthesize_cold_boot_globe_mesh`, and `visual_gpu_placement` have **0 non-test callers**. |
| **Space Camera & Depth Precision** | [play/space_camp_camera.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/space_camp_camera.rs#L1-L314) | `PARTIAL / BROKEN / REGRESSED` | Hardcodes `far_plane = 1.0e9` and `near_plane = 0.05` ([space_camp_camera.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/space_camp_camera.rs#L233-L270)) — **depth ratio `2.0e10 : 1`**, violating the `2.5e6 : 1` budget documented in dead `recommended_camera_near_far_m`. |
| **Celestial Sky Policy & Weather** | [celestial_sky/session.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/celestial_sky/session.rs#L1-L322) | `PARTIAL / BROKEN / REGRESSED` | `SkySession::tick` IS wired via [ui/events_sky.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ui/events_sky.rs#L143) from [ui/hud_sync.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ui/hud_sync.rs#L305), but only mutates clear color, directional sun, exposure, and CSS class `orbital-starfield`. Does NOT render a WebGPU skybox or 3D starfield. |
| **HYG Star Dome** | [hyg_star_dome/catalog.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/hyg_star_dome/catalog.rs#L1-L322) & [projection.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/hyg_star_dome/projection.rs#L1-L344) | `STUB / FAKE / VERIFICATION THEATER` | Named "3D HYG v4.2 Navigational Star Dome" with `#![allow(dead_code)]`, but actually emits a **2D HTML `<svg id="hyg-star-dome-svg">`** locked to camera `(yaw, pitch)` with `0` translation/parallax. Ignores `ocs:hygX_pc/Y_pc/Z_pc` during parse and **0 reads of `distance_pc`** outside `catalog.rs`. Only 79 stars. Invisible in [live-04-climb.png](file:///C:/github/webizen-website/evidence/space-camp/headed/live-04-climb.png) (`0` bright star pixels in left margin). |
| **Gaia / 3D Stellar Octree Streaming** | `native/world-host/src` | `STUB / FAKE / VERIFICATION THEATER` | **0 matches** for `gaia` anywhere in `native/world-host/src`. No stellar octree, no exoplanet systems, no nebula volumes, no spiral-arm dust, no Sagittarius A*. |
| **Space Paths (`PathPlayer`)** | [space_paths/player.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/space_paths/player.rs#L1-L365) | `PARTIAL / BROKEN / REGRESSED` | Loads 6 Solar System paths (`moon`, `sun`, `starman`, `mars`, `jupiter`, `saturn`) from `space-paths.q42`. Zero interstellar/Galactic paths. `waypoint_target` collapses heliocentric XZ onto a fixed `VIEW_XZ_M = 1.0e6 m` ring ([player.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/space_paths/player.rs#L18-L350)). |
| **Space Taxi & Convertible Craft** | [space_taxi/session.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/space_taxi/session.rs#L1-L372), [play/space_camp.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/space_camp.rs#L1-L434), [propulsion.rs](file:///C:/github/webizen-website/native/crates/webizen-kinematics/src/propulsion.rs#L1-L463) | `PARTIAL / BROKEN / REGRESSED` | `space_pos_m` and `core.pos` desynchronize above 10 km. `MetricWarp` hard-capped at `1.485e9 m/s` (`4.95c`). `taxi-park.n3` claims `745,600 B` & stale SHA-256 vs actual `122,048 B` `.10d` on disk. |
| **Star Taxi & Space Weather HUDs** | [star_taxi_hud/model.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/star_taxi_hud/model.rs#L1-L357), [space_weather_hud/state.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/instruments/space_weather_hud/state.rs#L1-L184) | `PARTIAL / BROKEN / REGRESSED` | Wired DOM overlays; Aurora Australis is a hardcoded CSS/SVG gradient curtain (`#webizen-aurora-australis`), not a volumetric/3D plasma render from the `.emf` field. `GalacticCosmos` only swaps badge text to `"Envelope · Milky Way Sector"`. |
| **Dirty Working Tree: Orbit Pitch Clamp** | [camera_ctrl.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/camera_ctrl.rs#L372-L377) (uncommitted diff vs `297924e`) | `PARTIAL / BROKEN / REGRESSED` | Uncommitted edit changed orbit `min_pitch` from `-1.45` rad (`HEAD`) to **`+0.05` rad (`+2.9°`)** unless `rhizosphere_xray_active()`, preventing users in `ObserveOrbit` from even tilting upward to view stars or sky! |
| **Upstream: `qualia-geospatial/src/ocs_geodesy.rs`** | [ocs_geodesy.rs](file:///C:/github/qualiaDB/crates/qualia-geospatial/src/ocs_geodesy.rs#L1-L442) | `REAL CODE, UNWIRED / DEAD` (for Galactic/ICRF) | Contains genuine `OcsGalacticPose64` split-precision Galactic representation avoiding `f64` 32.7 km ULP collapse, IAU pole matrix, and `80 km / 100 Mm / 1e14 m` thresholds — **re-exported but never invoked** by `webizen-website`. |
| **Upstream: `vibe/src/catalog/{cosmic,cosmic_ext}.rs` & `cosmic1..5.vibe`** | [cosmic.rs](file:///C:/github/qualiaDB/crates/vibe/src/catalog/cosmic.rs#L1-L271), [cosmic_ext.rs](file:///C:/github/qualiaDB/crates/vibe/src/catalog/cosmic_ext.rs#L1-L295) | `REAL CODE, UNWIRED / DEAD` | Real VibeScript `Cosmic.*` calculator kernels (WGS84, FLRW, fictional TNG/TOS warp, stardates, quantum wavelengths) exposed via `cosmic_bind.rs` & MCP `living_cosmic.rs`, but **not integrated** into `webizen-world` 3D navigation. |
| **Upstream: `vibe/src/cosmic/stardate.rs`** | [stardate.rs](file:///C:/github/qualiaDB/crates/vibe/src/cosmic/stardate.rs#L1-L135) | `REAL CODE, UNWIRED / DEAD` | Fictional Star Trek stardate math (`OCS §12.1`). Author's own unit test comments ([stardate.rs](file:///C:/github/qualiaDB/crates/vibe/src/cosmic/stardate.rs#L75-L83)) admit the TOS formula maps Stardate 1312.4 to year `2396.24` instead of `2265–2269`. |
| **Upstream: `qualia-client-core/src/chora/layers/starfield.rs`** | [starfield.rs](file:///C:/github/qualiaDB/crates/qualia-client-core/src/chora/layers/starfield.rs#L1-L573) | `STUB / FAKE / VERIFICATION THEATER` | 61 entries (60 unique HIPs — duplicate Altair `97649`) with **severely scrambled astronomical IDs & coordinates** (`Canopus` has Capella's HIP `24608` & Alpha Centauri's mag/B-V; `Arcturus` has Vega's B-V `-0.01`; `Rigel Kentaurus` has Canopus's HIP `30438`; `Hadar` has Rigil Kentaurus's HIP `71683`; `Alkaid` has Hadar's HIP `68702`; `Bellatrix` has Rigel's HIP `24436`). `generate_synthetic_starfield` is a seeded LCG random sphere. |
| **Upstream: `astro_and_diag_lenses.rs`** | [astro_and_diag_lenses.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/render/gpu/astro_and_diag_lenses.rs#L1-L419) | `REAL CODE, UNWIRED / DEAD` | Real Meeus/VSOP87/ELP2000-82 ephemeris, Hapke lunar BRDF, and 4D aurora emission RGB — **0 non-test callers** outside its own file in `qualiaDB`. |
| **Upstream: `astrometry_adapter.rs`** | [astrometry_adapter.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/domains/geospatial/adapters/astrometry_adapter.rs#L1-L70) | `PARTIAL / BROKEN / REGRESSED` | Registered in `canvas_defaults.rs` behind consent check, but builds malformed Horizons URL (`?format=json&START_TIME=...&STOP_TIME=...` missing `COMMAND`, `EPHEM_TYPE`, `MAKE_EPHEM`). |
| **Upstream: `poet_host/invoke/cosmic_bind.rs`** | [cosmic_bind.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/poet_host/invoke/cosmic_bind.rs#L1-L556) | `WIRED & WORKING` (in `qualiaDB`) / Dead in `webizen-website` | Wired via `dispatch_render_econ.rs:140-148` for VibeScript scalar math, with `#![allow(dead_code)]`. Zero live 3D rendering link. |
| **Upstream: `qualia-mcp/src/tools/living_cosmic.rs`** | [living_cosmic.rs](file:///C:/github/qualiaDB/crates/qualia-mcp/src/tools/living_cosmic.rs#L1-L414) | `WIRED & WORKING` (MCP JSON tool) | Validated MCP calculator wrapping `vibe::cosmic` (`celestial_profile`, `redshift`, `pulsar_dispersion`, `warp`, `healpix`, `usri_realm`). No star catalog or 3D scene output. |
| **Upstream: `webizen-studio` Astronomy Qapps** | [astronomy_qapp.rs](file:///C:/github/qualiaDB/crates/webizen-studio/src/components/astronomy_qapp.rs#L1-L13), [astrophysics_qapp.rs](file:///C:/github/qualiaDB/crates/webizen-studio/src/components/astrophysics_qapp.rs#L1-L13), [astrobiology_qapp.rs](file:///C:/github/qualiaDB/crates/webizen-studio/src/components/astrobiology_qapp.rs#L1-L13), [planetary_science_qapp.rs](file:///C:/github/qualiaDB/crates/webizen-studio/src/components/planetary_science_qapp.rs#L1-L13) | `STUB / FAKE / VERIFICATION THEATER` | All four files are identical **13-line wrapper stubs** delegating straight to generic `QAppEngine { ontology_id, title }`. |

---

## Forensic Proof A: Why Earth → Orbit Is a Jarring Fake Swap (Not Continuous Spherical Terrain)

### 1. Code Trace of the Discontinuous Swap at 10–11.5 km

There is **zero spherical terrain subdivision, clipmap-to-ellipsoid morphing, or cube-sphere / HEALPix planetary LOD** anywhere in `webizen-website`. Instead:

- Below `10,000 m` (hysteresis up-threshold `11,500 m` via `LOCAL_TO_PLANETARY_M * 1.15` in [origin.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/origin.rs#L40-L43)), [space_camp.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/space_camp.rs#L140-L156) executes `tick_space_camp_local_enu` against the flat ENU Cotter catchment heightfield.
- On crossing into `PlanetaryWgs84`, [space_camp.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/space_camp.rs#L105) calls `set_space_water_hidden(w, regime_now != ScaleRegime::LocalEnu)`, abandons `tick_space_camp_local_enu`, and executes [space_camp_camera.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/space_camp_camera.rs#L40-L41):
  - Calls `request_celestial_stream` ([celestial_stream.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/celestial_stream.rs#L22-L197)) which lazily fetches `celestial-earth.10d` **only after leaving `LocalEnu`**.
  - Explicitly **skips** `MESH_EARTH_ATMOSPHERE` at [celestial_stream.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/celestial_stream.rs#L150-L152):
    ```rust
    if spec.mesh_id != super::super::celestial_bodies::MESH_EARTH_ATMOSPHERE
        && !celestial_has_id(w, spec.mesh_id)
    ```
  - Calls `horizon_gpu_placement_with_spin` ([placement.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/celestial_bodies/placement.rs#L266-L345)), which **discards true metric placement** and projects every celestial body onto a fake shell bounded to `HORIZON_SHELL_MIN_M = 24_000.0` .. `HORIZON_SHELL_MAX_M = 175_000.0` ([placement.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/celestial_bodies/placement.rs#L22-L23)).
  - Resets `w.camera.target = [0.0, 0.45, 0.0]` ([space_camp_camera.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/space_camp_camera.rs#L199-L214)), instantaneously switching from terrain coordinates to a unit-origin chase camera staring at a toy sphere.

### 2. Exact Mathematical Proof vs `live-04-climb.png` (`Earth WGS84 · 38.2 km`)

At HUD-reported altitude $h = 38,200\text{ m}$ above Earth ($R_\oplus = 6,371,010\text{ m}$):

| Quantity | Real Physical Earth | `webizen-world` (`horizon_gpu_placement_with_spin`) | Error Factor |
|---|---|---|---|
| Planet radius | `6,371,010 m` | `16,182.9 m` (`visual_earth_radius_m(38200)`) | **393.7× too small** |
| Distance from camera to center | `6,409,210 m` | `34,982.4 m` (`shell_dist` on `[24, 175] km` shell) | **183.2× too close** |
| Distance to geometric horizon | `698.72 km` | `~31.0 km` | **22.5× compressed** |
| Apparent angular diameter ($2\arcsin(R/d)$) | **`167.48°`** (fills entire lower hemisphere!) | **`55.11°`** (fits as a marble in the window!) | **3.04× distorted** |
| Expected fraction of `54°` vertical FOV | `> 300%` (wraps behind horizon) | **`102.4%`** (spans top-to-bottom of frame) | — |
| Surface albedo resolution (`1024×512`) | Sub-metre GIS on ground | **`39.09 km / pixel`** (all of ACT `< 0.01 px`!) | **> 10⁵× blur jump** |

### 3. Direct Visual & Pixel Inspection of Headed PNG Evidence (`1600×900`)

Every screenshot under `C:/github/webizen-website/evidence/space-camp/headed/` was inspected directly via `read_file` and measured with Python/PIL:

- [live-01-camp.png](file:///C:/github/webizen-website/evidence/space-camp/headed/live-01-camp.png) (`Local ENU · 5.5 m`): Flat smooth green hills, Passat wagon, trailer, 3 solar panels, eucalypt tree.
- [live-02-board-e.png](file:///C:/github/webizen-website/evidence/space-camp/headed/live-02-board-e.png) (`Local ENU · 5.5 m`): Pressing `E` opens `"Operator — Things you can do with the Operator: Pack up / Set up here / Unhitch"` while the wagon and trailer disappear into flat ground stubs (roof pod + mattress).
- [live-03-climb.png](file:///C:/github/webizen-website/evidence/space-camp/headed/live-03-climb.png) (`Local ENU · 7.3 km`): **Completely empty flat blue-grey void** (`RGB(133, 156, 180)` center sample). No terrain, no Earth curvature, no clouds, no horizon, no stars.
- [live-04-climb.png](file:///C:/github/webizen-website/evidence/space-camp/headed/live-04-climb.png) (`Earth WGS84 · 38.2 km`): **Abrupt pop to a blurry floating toy globe** centered against solid dark navy `RGB(8, 29, 65)`. Pixel scan at `y=450` measures horizontal globe span **`673 px` of `1600` (`42.1%`)** and vertical center span `y=110..789` (**`679 px` of `900`, `75.4%`** clipped behind top HUD bar). Blocky pixelated diagonal UV texels are plainly visible across the ocean/continent edges. In the entire left sky margin (`x=40..420, y=185..720` = `203,300 px`), there are **`0` pixels** brighter than Manhattan RGB distance `60` from the background navy — **effectively zero visible stars**.
- [live-05-look-down.png](file:///C:/github/webizen-website/evidence/space-camp/headed/live-05-look-down.png) (`Earth WGS84 · 38.2 km`): **Severe polar starburst/pinch UV distortion** directly at the north/south pole of the low-res equirectangular UV sphere, accompanied by a dead UI popup reading `"This — Nothing to do with this yet."`.
- Offline studio stills [04-moon-look.png](file:///C:/github/webizen-website/evidence/space-camp/refs-non-headed/04-moon-look.png) and [05-sun-look.png](file:///C:/github/webizen-website/evidence/space-camp/refs-non-headed/05-sun-look.png) (`2048×2048` on flat grey — quarantined non-browser renders per [refs-non-headed/README.md](file:///C:/github/webizen-website/evidence/space-camp/refs-non-headed/README.md#L1-L15)) show the exact same low-res blocky noise textures and polar pinch artifacts.

---

## Forensic Proof B: Floating-Origin Rebasing, Precision Collapse & Hardcoded Limits

### 1. Why `floating_origin` Does NOT Rebase All Meshes Across Cosmic Scales

| Layer / System | Rebased in `LocalEnu`? | Rebased in `PlanetaryWgs84` / `HeliocentricIcrf` / `GalacticCosmos`? | Exact Defect |
|---|---|---|---|
| `br.floating_origin` ([ewm_tick.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/ewm_tick.rs#L41-L201)) | Horizontal XZ only (`512 m` threshold, `128 m` snap grid) | **NO — skipped completely** (`if in_local_enu` gate!) | Once altitude `>= 10 km`, `br.floating_origin` freezes permanently. |
| `Y` altitude axis ([origin.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/origin.rs#L261-L266)) | **NO** (`anchor_m: [anchor_enu[0], 0.0, anchor_enu[1]]`) | **NO** | Vertical altitude is NEVER rebased into `anchor_m[1]`. |
| Terrain tiles / vehicle origins / instance matrices ([floating_origin.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/plenum_world/floating_origin.rs#L102-L115)) | **NO** — passes empty slices `&mut []` | **NO** | `RebaseSceneFrame::recenter_quantized_live_world` literally creates `empty_tiles`, `empty_vehicles`, `empty_mats` and calls `shift_rebase_caches` on CPU `Vec` translations only (not GPU vertex buffers or physics colliders). |
| Celestial bodies ([instancing.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/celestial_bodies/instancing.rs#L132-L148)) | Empty | Subtracts throwaway `FloatingOrigin::new(camera_world, regime)` **then discarded** by `horizon_gpu_placement_with_spin` | True `f64 -> f32` metric translations are overwritten with `[24 km, 175 km]` fake shell coords. |
| Craft / camera state ([space_camp.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/space_camp.rs#L157-L320) vs [core_step.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/locomotion/core_step.rs#L414-L452)) | Single `core.pos` | **SPLIT-BRAIN** | `space_camp.rs` drives `br.convertible_craft.space_pos_m` while `core_step.rs` drives `core.pos`. `core.regime` still reads `core.altitude_m()` (`core.eye_y - core.ground_y()`), NOT `space_pos_m`! |
| Depth buffer near/far ([space_camp_camera.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/space_camp_camera.rs#L233-L270)) | `0.05` / `250,000 m` (`5.0e6:1`) | **`0.05` / `1.0e9 m` (`2.0e10 : 1`)** | 8,000× worse than the `2.5e6 : 1` budget in unused `recommended_camera_near_far_m`! Severe Z-fighting risk on WebGL2 / non-reverse-Z paths. |

### 2. Exact `f32` & `f64` ULP Precision Collapse & `MetricWarp` Travel-Time Table

Computed directly from IEEE-754 bit widths and the hardcoded `MetricWarp` ceiling `1,485,000,000 m/s` (`~4.95c`, [propulsion.rs](file:///C:/github/webizen-website/native/crates/webizen-kinematics/src/propulsion.rs#L231)):

| Scale / Destination | Distance (`m`) | Flat `f32` ULP (`m`) | Flat `f64` ULP (`m`) | Travel Time @ Max `MetricWarp` (`4.95c`) |
|---|---:|---:|---:|---:|
| Leaf / Ground detail | `1.00e-2` | `9.31e-10` | `1.73e-18` | `6.7e-12 s` |
| Rebase threshold | `5.12e+2` | `6.10e-5` | `1.14e-13` | `3.4e-7 s` |
| `LocalEnu` ceiling (10 km) | `1.00e+4` | `9.77e-4` | `1.82e-12` | `6.7e-6 s` |
| `live-04-climb.png` (38.2 km) | `3.82e+4` | `3.91e-3` | `7.28e-12` | `2.6e-5 s` |
| `PlanetaryWgs84` ceiling (10,000 km) | `1.00e+7` | **`1.00 m`** | `1.86e-9` | `6.7 ms` |
| Moon (384,400 km) | `3.84e+8` | **`32.0 m`** | `5.96e-8` | `0.26 s` |
| 1 AU (Earth–Sun) | `1.50e+11` | **`16.38 km`** | `3.05e-5` | `100.7 s` (`1.68 min`) |
| `HELIOCENTRIC_TO_GALACTIC_M` (`6.68 AU`) | `1.00e+12` | **`65.54 km`** | `1.22e-4` | `673.4 s` (`11.2 min`) |
| Neptune (`30.1 AU`) | `4.50e+12` | **`524.3 km`** | `9.77e-4` | `3,032 s` (`50.5 min`) |
| Alpha Centauri (`4.367 ly`) | `4.13e+16` | **`4.29e+9 m` (`4.29 Gm`)** | **`8.00 m`** | **`322.0 days` (`0.88 yr`)** |
| Sirius (`8.60 ly`) | `8.14e+16` | **`8.59e+9 m` (`8.59 Gm`)** | **`16.0 m`** | **`634.1 days` (`1.74 yr`)** |
| Orion Nebula (`1,344 ly`) | `1.27e+19` | **`1.10e+12 m` (`7.35 AU`)** | **`2.05 km`** | **`271.3 years`** |
| Sagittarius A* (`26,670 ly`) | `2.52e+20` | **`1.76e+13 m` (`117.6 AU`)** | **`32.77 km`** | **`5,383.8 years`** |
| Milky Way diameter (`100,000 ly`) | `9.46e+20` | **`7.04e+13 m` (`470.4 AU`)** | **`131.07 km`** | **`20,188.6 years`** |

*(Even `f64` loses `32.77 km` precision at Sagittarius A* and `131.07 km` across the Milky Way without `OcsGalacticPose64` — which `webizen-website` re-exports in [origin.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/origin.rs#L12) and never calls.)*

---

## Forensic Proof C: Why Galactic Navigation Does Not Exist

1. **2D Camera-Locked SVG Overlay Instead of 3D Starfield:**  
   [hyg_star_dome/projection.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/hyg_star_dome/projection.rs#L95-L246) renders `<svg id="hyg-star-dome-svg">` with `position:fixed;inset:0;z-index:1;pointer-events:none;mix-blend-mode:screen`. It reads **only `star.icrf_unit` (a unit direction)** and camera `(yaw, pitch)`. There is **zero camera position translation**, **zero stellar parallax**, and **zero ray-pick/targetable 3D star geometry**.
2. **3D Parsec Data Is Authored in RDF Then Thrown Away:**  
   [hyg-bright-stars.n3](file:///C:/github/webizen-website/data/ewm/space-camp/hyg-bright-stars.n3#L36-L38) actually ships `ocs:hygX_pc`, `ocs:hygY_pc`, `ocs:hygZ_pc`, and `ocs:distancePc` for all **79 stars** (`dist_pc = 1.3248..609.7561 pc`, `mag = -1.44..2.97`). Yet:
   - `hyg_star_dome/catalog.rs` never parses `hygX_pc`, `hygY_pc`, or `hygZ_pc`.
   - `HygStar.distance_pc` has **`0` non-test reads** anywhere in `native/world-host/src`.
   - [cabin_hud.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/play/cabin_hud.rs#L140-L152) never merges `hyg-bright-stars.q42` into `ocs_tree`.
3. **Zero Gaia, Zero Octree, Zero Deep-Sky Objects:**  
   Grep for `gaia` across all of `native/world-host/src` returns **`0` hits**. There is no Gaia DR3/EDR3 loader, no spatial octree or HEALPix stellar LOD streamer, no exoplanet catalog, no nebulae, no Milky Way spiral-arm density field, and no Sagittarius A* node.
4. **Premature `GalacticCosmos` Alias:**  
   [origin.rs](file:///C:/github/webizen-website/native/world-host/src/runtime/ocs_frames/origin.rs#L42) sets `HELIOCENTRIC_TO_GALACTIC_M = 1.0e12` (`6.68 AU`, inside Saturn's `9.58 AU` orbit!). Every match arm on `ScaleRegime::GalacticCosmos` in `celestial_bodies/catalog.rs:250`, `celestial_bodies/instancing.rs:90,159,183`, `celestial_sky/session.rs:124,274`, `play/celestial_placements.rs:41`, `play/space_camp.rs:171`, and `space_paths/player.rs:300,342` executes the **exact same `HeliocentricIcrf` code path**. Only the HUD badge strings change (`"Envelope · Milky Way Sector"`, `Gal l ... b ...`).
5. **Charted Paths Stop at Saturn:**  
   [charted-path.n3](file:///C:/github/webizen-website/data/ewm/space-camp/charted-path.n3#L30-L115) defines 6 routes: `moon`, `sun`, `starman`, `mars`, `jupiter`, `saturn`. Zero interstellar paths exist. Even `cosmos-catalog.ttl` contains only 14 nodes (Milky Way root + Sun + 8 planets + Moon + Europa + Titan + Starman).

---

## Binary Measurements, Asset Integrity & Digest Mismatches

### 1. `data/ewm/` Sealed Volumes & RDF Sources

| File | Bytes | Binary Header / Magic | Measured Content |
|---|---:|---|---|
| [hyg-bright-stars.n3](file:///C:/github/webizen-website/data/ewm/space-camp/hyg-bright-stars.n3) | `75,738` | UTF-8 N3 (`1,917 L`) | **79** `ocs:NavigationalStar` (`mag -1.44..2.97`, `dist 1.32..609.76 pc`), 79 `hygX/Y/Z_pc` triples |
| [hyg-bright-stars.q42](file:///C:/github/webizen-website/data/ewm/space-camp/hyg-bright-stars.q42) | `112,767` | `Q42\0 v4` (`0x3b`) | `sha256: 8bffde8b9634b09c...` (loaded into 2D SVG dome only) |
| [cosmos-catalog.ttl](file:///C:/github/webizen-website/data/ewm/cosmos-catalog.ttl) | `19,316` | UTF-8 Turtle (`424 L`) | **14** Solar System + Milky Way root nodes (zero stars/exoplanets) |
| [cosmos-catalog.q42](file:///C:/github/webizen-website/data/ewm/cosmos-catalog.q42) | `29,073` | `Q42\0 v4` (`0x3b`) | `sha256: d02c2c5a7746cf9e...` (matches cartridge YAML) |
| [charted-path.n3](file:///C:/github/webizen-website/data/ewm/space-camp/charted-path.n3) | `10,889` | UTF-8 N3 (`278 L`) | 6 paths (`moon`, `sun`, `starman`, `mars`, `jupiter`, `saturn`), 8 waypoints |
| [space-paths.q42](file:///C:/github/webizen-website/data/ewm/space-camp/space-paths.q42) | `11,700` | `Q42\0 v4` (`0x3b`) | Sealed copy of `charted-path.n3` |
| [orbital-catalog.n3](file:///C:/github/webizen-website/data/ewm/space-camp/orbital-catalog.n3) | `106,054` | UTF-8 N3 (`1,993 L`) | Orbital debris/satellite catalog (not streamed in `celestial_bodies`) |
| [orbital-catalog.q42](file:///C:/github/webizen-website/data/ewm/space-camp/orbital-catalog.q42) | `77,995` | `Q42\0 v4` (`0x3b`) | Sealed orbital catalog |
| [space-weather-coupling.n3](file:///C:/github/webizen-website/data/ewm/space-camp/space-weather-coupling.n3) | `10,533` | UTF-8 N3 (`160 L`) | Cycle 25 static benchmark (`Kp 9.0`, `Bz -14.8 nT`) |
| [space-weather-coupling.q42](file:///C:/github/webizen-website/data/ewm/space-camp/space-weather-coupling.q42) | `15,601` | `Q42\0 v4` (`0x1b`) | Sealed Cycle 25 benchmark |
| [taxi-park.n3](file:///C:/github/webizen-website/data/ewm/space-camp/taxi-park.n3) | `4,649` | UTF-8 N3 (`90 L`) | **FALSE METADATA:** claims `745,600 B` & `sha256: 4a0643b7...` (disk is `122,048 B` & `5b4367f0...`!) |
| [vectors.json](file:///C:/github/webizen-website/data/publications/aaa/space/vectors.json) | `11,266` | JSON (`121 L`) | Only **2 days** (`2026-11-16..17 TDB`) for Earth & Mars — static snapshot, no Keplerian/DE441 propagation |
| [moon-horizons.q42](file:///C:/github/webizen-website/data/ewm/frames/moon-horizons.q42) / [starman-horizons.q42](file:///C:/github/webizen-website/data/ewm/frames/starman-horizons.q42) | `6,184` / `6,267` | `Q42\0 v4` | Static epoch `JD 2461360.5` vectors |

### 2. `C:/github/eco-intent/celestial-*` & `C:/github/poiesis` Space Assets

| Package | `.10d` Bytes (`10d\0 v2.1`, secs) | `.hmc` Bytes (`QBDL v1`) | Albedo PNG (`W×H`) | Equatorial `km/px` | Disk SHA-256 vs Hardcoded `catalog.rs` |
|---|---:|---:|---|---:|---|
| `celestial-earth` | `366,016` (`10` sec) | `31,651,003` | `1024×512` (`1,115,363 B`) | **`39.09 km/px`** | Disk/YAML `fccfd409...` != `catalog.rs` `1f3d2c82...` (**STALE**) |
| `celestial-earth-atmosphere` | `112,448` (`5` sec) | (variant) | — | — | Disk/YAML `cc29e755...` != `catalog.rs` `e97fef44...` (**STALE & SKIPPED**) |
| `celestial-moon` | `366,016` (`10` sec) | `28,529,360` | `1024×512` (`881,506 B`) | `10.66 km/px` | Disk/YAML `a912267c...` != `catalog.rs` `54ebf5f7...` (**STALE**) |
| `celestial-sun` | `366,016` (`10` sec) | `29,192,901` | `1024×512` (`1,335,248 B`) | `4,268.76 km/px` | Disk/YAML `8d03a701...` != `catalog.rs` `728df3d1...` (**STALE**) |
| `celestial-venus` | `132,032` (`7` sec) | `14,223,356` | `512×512` (`151,199 B`) | `74.27 km/px` | Match (`c6af2f92...`) |
| `celestial-mars` | `139,456` (`7` sec) | `14,567,433` | `512×512` (`120,393 B`) | `41.60 km/px` | Match (`446445ed...`) |
| `celestial-jupiter` | `132,096` (`7` sec) | `14,243,875` | `512×512` (`148,438 B`) | **`857.94 km/px`** | Match (`7b7253c0...`) |
| `celestial-saturn` | `153,600` (`7` sec) | `15,214,608` | `512×512` (`152,832 B`) | `714.61 km/px` | Match (`c26fcc8c...`) |
| `celestial-sun-activity` | `84,288` | `11,942,321` | `512×512` (`130,369 B`) | — | Contains `heliosphere-coupling.emf` (`4,205,952 B`, `001b1c30...`) |
| `earth-magnetosphere` | `84,032` | `12,044,692` | `512×512` (`129,078 B`) | — | Not in `CELESTIAL_ASSETS` |
| `starman-roadster-exhibit` | `120,448` | `12,801,963` | — | — | Disk/YAML `9c909f3c...` != `catalog.rs` `22e78d77...` (**STALE**) |
| `ocs-star-taxi` | **`122,048`** | `12,937,065` | — | — | Disk `5b4367f0...` != `taxi-park.n3` `4a0643b7...` (**STALE 6.1× size!**) |
| `orbital-{comms-sat,cubesat,eo-sat,habitat,panel-debris,rocket-body,shard-debris}` | `19,456` – `71,296` | `9.07` – `10.98 MB` | — | — | Not in `CELESTIAL_ASSETS` |

> Note: `celestial-earth.10d`, `celestial-moon.10d`, and `celestial-sun.10d` are all **byte-for-byte identical in length (`366,016 B`, `10` sections)** — the exact same equirectangular UV sphere mesh topology.

---

## Prior Upstream Work in `C:/github/qualiaDB` — Audit Summary

Rather than reusing and unifying the strongest upstream math, `webizen-website` forked smaller constants and left real upstream engines unwired, while `qualiaDB` itself mixes valid math with corrupted star data and 13-line UI stubs:

1. **Worth Reusing (`REAL CODE, UNWIRED / DEAD`):**
   - [ocs_geodesy.rs](file:///C:/github/qualiaDB/crates/qualia-geospatial/src/ocs_geodesy.rs#L275-L303) — `OcsGalacticPose64` hierarchical split precision (`sun_galactic_offset_m` + `local_galactic_residual_m`), eliminating `32.77 km` `f64` ULP jitter at Sagittarius A*. Also sensible thresholds (`80 km`, `100 Mm`, `1e14 m`).
   - [astro_and_diag_lenses.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/render/gpu/astro_and_diag_lenses.rs#L202-L341) — Low-order VSOP87/NOAA solar + ELP2000-82 lunar ephemeris, Hapke lunar regolith BRDF, and physical altitude-banded 4D aurora emission RGB (`557.7 nm`, `630.0 nm`, `427.8 nm`). Currently 0 non-test callers outside its file.
   - [cosmic.rs](file:///C:/github/qualiaDB/crates/vibe/src/catalog/cosmic.rs#L1-L271), [cosmic_ext.rs](file:///C:/github/qualiaDB/crates/vibe/src/catalog/cosmic_ext.rs#L1-L295), [cosmic_bind.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/poet_host/invoke/cosmic_bind.rs#L1-L556), [living_cosmic.rs](file:///C:/github/qualiaDB/crates/qualia-mcp/src/tools/living_cosmic.rs#L1-L414), and fixtures [cosmic1..5*.vibe](file:///C:/github/qualiaDB/crates/vibe/fixtures/cosmic1_transforms.vibe#L1-L14) — working scalar calculator kernels, disconnected from 3D world rendering.
2. **Defective / Must NOT Be Reused As-Is:**
   - [starfield.rs](file:///C:/github/qualiaDB/crates/qualia-client-core/src/chora/layers/starfield.rs#L39-L529) — **corrupted `BRIGHT_STARS` catalog** (61 entries, duplicate HIP `97649` Altair, scrambled HIP IDs/names/RA/Dec/B-V between Canopus, Capella, Alpha Centauri, Arcturus, Vega, Hadar, Alkaid, Bellatrix, and Rigel).
   - [astrometry_adapter.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/domains/geospatial/adapters/astrometry_adapter.rs#L39-L42) — malformed JPL Horizons query string (missing `COMMAND`, `EPHEM_TYPE`, `MAKE_EPHEM`).
   - [stardate.rs](file:///C:/github/qualiaDB/crates/vibe/src/cosmic/stardate.rs#L75-L83) — fictional calendar math with admitted TOS formula mismatch.
   - [astronomy_qapp.rs](file:///C:/github/qualiaDB/crates/webizen-studio/src/components/astronomy_qapp.rs#L1-L13) & sibling `astrophysics_`, `astrobiology_`, `planetary_science_qapp.rs` — identical 13-line thin stubs delegating to `QAppEngine`.

---

## Minimal Root-Cause Architecture Needed for True Surface-to-Galaxy Continuity

1. **Single Authoritative 64-bit Split Pose (`OcsGalacticPose64`) Across All Regimes:** Replace the split-brain `core.pos` vs `space_pos_m` vs `br.floating_origin` state with one `OcsGalacticPose64` (plus `Y`-axis rebasing), and wire `recenter_quantized_live_world` outside `LocalEnu` across actual GPU instance/tile buffers and physics colliders.
2. **Continuous Spherical Planetary LOD (Cube-Sphere / HEALPix Quadtree):** Replace the `10 km` flat-to-`366 KB` UV-sphere swap and fake `[24 km, 175 km]` shell with real WGS84 radius `6,371 km` cube-sphere/HEALPix terrain streaming + Rayleigh/Mie atmosphere scattering shader (stop skipping `MESH_EARTH_ATMOSPHERE`). Remove polar-pinch equirectangular spheres.
3. **True Reverse-Z Infinite Perspective + Single-Owner Frustum:** Replace `near=0.05, far=1.0e9` (`2e10:1`) in `space_camp_camera.rs` with reverse-Z infinite depth and logarithmic depth for planetary/heliocentric shells.
4. **Real 3D Stellar & Galactic Engine (GPU Instanced + Octree Streaming):** Replace the 79-star 2D `<svg>` overlay with a GPU point/billboard shader consuming real 3D parsec vectors (`hygX_pc/Y_pc/Z_pc` first, then full HYG v4.2 119k + Gaia DR3 octree tiles + spiral-arm volumetric density + Sagittarius A* + exoplanet system nodes). Restore `HELIOCENTRIC_TO_GALACTIC_M >= 1.0e14 m` (or `1.0e16 m`), and add logarithmic/hyperbolic super-luminal warp speed scaling proportional to `min_dist` up to `kpc/s` so interstellar destinations are reachable in seconds, not centuries.
5. **Fix Dirty-Tree Regression & Stale Digests:** Revert the `camera_ctrl.rs` `min_pitch = 0.05` clamp blocking sky viewing in `ObserveOrbit`, re-seal `taxi-park.n3` to the real `122,048 B` `ocs-star-taxi.10d`, and synchronize hardcoded fallback SHA-256 hashes in `celestial_bodies/catalog.rs`.
