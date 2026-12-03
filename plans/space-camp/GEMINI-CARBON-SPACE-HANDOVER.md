# Camp-to-space handover for Gemini Carbon

Date: 2026-12-03. Author: Grok session on webizen-website. Purpose: give another model enough truth to steer the next space work without redoing architecture or breaking the woodland camp.

Play URL (local world_server, do not kill it):

`http://127.0.0.1:8800/native.html?ewm=1`

Hard-refresh after any wasm copy. Chrome needs WebGPU.

This is a **playable first session**, not a finished starliner. The user has seen camp + Earth. They have not yet had a polished cabin, atmosphere shell, or live Moon/Sun/Starman stills from this host.

---

## 1. What the visitor is supposed to do

Woodland camp on webizen-website → walk to a parked craft → board → FlyGlide up the existing OCS/USRI grid → look at Earth, then Moon, Sun, and the Starman exhibit → alight back at camp.

The Passat B7 and Jayco stay on the grass. They are the road rig. They are not the spacecraft.

---

## 2. Dual-asset lock (do not blur)

| Role | Identity | What it is |
| --- | --- | --- |
| **Playable cabin** | `did:q42:design:ocs_star_taxi`, slug `ocs-star-taxi` | Original Webizen starliner / “OCS Star Taxi”. Parked at camp as an Enhancement prop. Boarding switches locomotion to FlyGlide + HUD. **Not** a `webizen.vehicle-descriptor/v1` road car. |
| **Visitable exhibit** | `did:q42:cosmos:starman-roadster`, USRI `urn:omni:v1:physical:observable:standard:sol:starman-roadster` | Heliocentric homage: cherry-red convertible + dummy IVA suit. You look at it. You do not fly it. |

Forbidden in DIDs, slugs, mesh ids, N3, Q42: `Tesla`, `SpaceX`, `Elon`. Starman is a mannequin. No likeness.

Copilot is **simulated Grok on the HUD** from local vibe/N3. Live xAI API is later-track.

---

## 3. Hard constraints (treat as law)

Visitor output is the **QualiaDB stack only**: VibeScript, N3, Turtle, Q42, HMC, `.10d`, `.emf`.

- Synth MCP / produce receipts may be JSON. That is tooling.
- Do **not** mint authored JS or JSON scene/catalog/ephemeris/path/HUD/placement files under `data/ewm`, `production/space-camp`, or poiesis ontology.
- **Assets stream in.** Wasm is a lean host/player. Do not `include_bytes` globes or the taxi. Do not compile world assets into wasm.
- HTTP Range is **whole-entry**. `streaming.default` stays **false**. `inner_ranges` stays **false**. First-paint four-tuple stays **24**.
- Cloudflare wasm cap **25 MiB** (26,214,400 B). Per-mesh envelope cap **16 MiB**.
- Do not kill Synth MCP. Do not kill `world_server` on `127.0.0.1:8800`. Do not rebuild the synth `target` / `target-studio`. Do not commit unless the user asks.
- `Timeline.json` never enters git, `_site`, HMC, or Q42.
- Generic player only. New space behaviour lives in new modules. No `camp.rs`. No `if id == "car"`. Taxi is not stuffed into Passat/Jayco road bounds.

Programme plan: `plans/space-camp/SPACE-CAMP-TO-SPACE.md`. Packets SPACE-00..SPACE-13. Swarm: `C:\github\.grok\workflows\space-camp-swarm.rhai`.

---

## 4. Navigation grid (already existed; space rides it)

OCS v2.2.0 / USRI. Do not invent a coordinate system. Host catalog is nav truth, not Synth `celestial_profile`.

Scale regimes with 15% hysteresis:

| Regime | Altitude | Active frame |
| --- | --- | --- |
| LocalEnu | 0.01–10 km | `canberra-public-reference` |
| PlanetaryWgs84 | 10 km–10,000 km | `did:q42:cosmos:earth`, USRI `earth:wgs84` |
| HeliocentricIcrf | 1e7–1e12 m | `did:q42:cosmos:sun`, USRI `sun:icrf` |
| GalacticCosmos | > 1e12 m | `did:q42:cosmos:milky-way` |

World is f64 (`WorldPos64`); GPU is f32 floating origin. NAV-04 **Option A**: globe + `rebase_to_camera_f32`. Option B (teleport the tour stop to 420 m) is **rejected**.

HUD / OCS keep **true** altitude and USRI. The GPU cannot.

---

## 5. Why Earth is a visual orrery (do not “fix” this by true-scaling)

QualiaPortal (`etalon-render`) camera:

- `CAMERA_FAR_PLANE` = 15,000 m
- `CAMERA_MAX_ZOOM` = 5,000 m
- `CAMERA_NEAR_PLANE` = 0.05 m

A true-radius 6,371 km Earth does not fit that frustum. First attempts put the camera inside the globe or past far-clip → navy clear colour even after the mesh admitted.

**Shipped GPU placement** (`celestial_bodies.rs`):

- `VISUAL_ORBIT_ZOOM` = 3,600 m
- Earth visual radius ≈ `0.30 * zoom` at low Planetary altitude, easing to `0.16 * zoom` toward heliocentric
- Moon / Sun / Starman are laid out around that visual Earth
- In **PlanetaryWgs84**, non-Earth bodies are scaled to 0.01 (effectively hidden) so the climb shows Earth first
- After celestial GPU admit, camera target rebases to origin at `VISUAL_ORBIT_ZOOM`, with a little pitch if the view was flat

True-scale `CelestialInstance::as_placement` still exists for receipts/tests. GPU uses `visual_gpu_placement`.

Raising portal far-plane / max-zoom is an etalon-render change, not a SPACE packet, and would fight the wasm budget. Do not silently revert to 6,371 km instance scale.

---

## 6. What is actually playable today

### Camp (LocalEnu)

- Woodland catchment streams as before (30 species, ~73 placements).
- **OCS Star Taxi** parks at ENU `x = -18`, `z = 31` (about 5 m from walker spawn `-22, 28`, so E at the table does not board).
- Passat + Jayco sit on catchment soil (~4.49 m), not the 2.85 m corridor pad. That burial was a heightfield mismatch; wheels now sample the same soil as walkers/taxi. Four-wheel pitch/roll on slopes. Tree trunks stay vertical; rhizosphere plates pitch to the normal and sink by `sin(slope) * radius + 8 cm`.
- Taxi CAD is still crude: dark lozenge, wheels can read as floating. SHA lives in `data/ewm/space-camp/taxi-park.n3` / `.q42`, so the mesh can be re-produced and the sidecar resealed **without a wasm rebuild**.

### Board / fly

| Input | Action |
| --- | --- |
| **2** or Walk | WalkExplore |
| **3** or Fly | FlyGlide (Earth climb works even without boarding) |
| **E** | Board if WalkExplore **and** within 3 m of taxi; otherwise Operator/Inspect |
| **F** or **E** while boarded | Alight at last LocalEnu pose |
| **Space** / Ascend | Climb |
| **C** or **Ctrl** / Descend | Down |
| Drag canvas | Orbit the globe |

Playwright often misses the board: click-to-walk hits sand/trees, then E opens Inspect (“Things you can do with the Three-panel solar array”). Humans can WASD to the dark capsule by the solar panels.

### Orbit

- Cross ~10 km → `PlanetaryWgs84`. Earth `.10d` Ranges in, SHA-matches, `uploaded_to_portal: true`.
- Headed still `evidence/space-camp/headed/live-04-climb.png` / `03-earth-globe.png`: full globe, Australia, oceans, cloud, HUD `Earth WGS84 · 38.2 km`.
- Keep climbing toward 10,000 km for Heliocentric Moon / Sun / Starman. Visual placements exist; **this session did not recapture those stills on the GPU**. Older `04-moon-look.png` etc. are poiesis studio previews, not live host frames.

Atmosphere mesh is on disk but **skipped on GPU**. `compile_10d_pbr` shell has no alpha; colour `[1,1,1,1]` would wrap Earth in opaque white.

---

## 7. Streaming / GPU admit (bugs already fixed — do not regress)

Three stacked failures made orbit a navy void:

1. **EWM `resident_js_assets` is None.** `ewm=1` `load_first_paint` never stores the JS organ array on `World.resident_js_assets`. `fetch_and_mount_dynamic_mesh` therefore skipped GPU upload. Taxi still showed because catchment `load_scene_assets` uses a local array.
   - Fix: celestial meshes (`owner_id == "space-camp-celestial"`) use `World.celestial_js_assets` and `load_scene_assets` on **that array alone**.

2. **True-scale globe vs 15 km far plane.** See §5.

3. **Catchment race.** An in-flight woodland `load_scene_assets` after celestial admit replaced Earth with a 600 m terrain tile (looked like a river square in navy).
   - Fix: skip catchment GPU upload when `ScaleRegime != LocalEnu` **or** `celestial_js_assets` is `Some`. Returning to LocalEnu forces a catchment rebuild (`paused_for_space`).

QualiaPortal `load_scene_assets` rebuilds the **whole** GPU mesh set. Celestial and woodland cannot share one upload without one wiping the other.

---

## 8. Host modules (SPACE added these)

| Module | Job |
| --- | --- |
| `native/world-host/src/runtime/space_taxi.rs` | Park, board, alight, cabin camera. Not a road VehicleDescriptor. |
| `native/world-host/src/runtime/instruments/star_taxi_hud.rs` | Simulated Grok HUD: regime, USRI, path, copilot line. |
| `native/world-host/src/runtime/space_paths.rs` | Generic Q42 logic-sequence player for charted USRI paths. No `if path == moon`. |
| `native/world-host/src/runtime/celestial_bodies.rs` | Catalog specs, true-scale receipts, **visual GPU placements**. |
| `native/world-host/src/runtime/celestial_sky.rs` | Space sky weight from altitude/regime. |
| Integrator hooks | `play.rs`, `dynamic_world.rs`, `stream/mod.rs`, `boot.rs`, `runtime.rs` |

Charted paths (N3 → Q42): `camp-to-moon`, `camp-to-sun`, `camp-to-starman` under `data/ewm/space-camp/`. Free-fly stays available.

---

## 9. Installed Enhancement meshes

Directory: `C:\github\webizen-website\production\space-camp\`

Poiesis sources: `C:\github\poiesis\ocs-star-taxi`, `starman-roadster-exhibit`, `celestial-earth`, `celestial-moon`, `celestial-sun`.

`quality_profile=production16`. Domain `made_world` fiction for taxi/starman. `compile_10d_pbr` albedo, no camera, no `source_10d`, spherical UV on globes. `FLAG_DEFAULT_DISPOSITION_REFUSE` + ProvenanceSidecar.

| File | Bytes | SHA-256 |
| --- | --- | --- |
| `celestial-earth.10d` | 2,304,256 | `bb30379966a4e60a260c44a3e77591385ab3c4791261054fac6f5e0533898a3e` |
| `celestial-earth-atmosphere.10d` | 1,314,560 | `e97fef44e63f886d51a3c80447a46b75dc603c1b074392d32066605691956b3b` |
| `celestial-moon.10d` | 2,304,256 | `e175464504f27ad5980b0b608ab1f25d30fd942939faca5a0ccbb670042f27af` |
| `celestial-sun.10d` | 2,304,256 | `572cde9e61fe840c6f71553a72766830bdf7f34a87869179949fca92df68748c` |
| `ocs-star-taxi.10d` | 1,234,752 | `4fdb3c9880f2e06aa8b3b48cb1a84a7784120aa693806790f4d1fa4b0e6ffc06` |
| `starman-roadster-exhibit.10d` | 124,608 | `e56a3049688f6e322b4ac3cd7966141f79095623554c1a0a4f61276b3f14b41a` |

Earth mesh: QuantizedMesh `nv=8322 nt=16640`, ProvenanceSidecar PRV1, FieldSidecar NRM1, Topology, SpatialIndex, SurfaceReading SRD1, TextureCoordinates UV01 (16-byte header, count=8322), MID2, PROC. Albedo is **1024×512** — continents read, polar UV pinches.

Taxi has MAT4 + SRD, **no UV**. Atmosphere has no SRD/UV/MAT.

Catalog sidecar: `data/ewm/space-camp/taxi-park.n3` (and sealed `.q42`). Change taxi bytes → update `rel:sha256` / `rel:bytes` there. Wasm does not embed the mesh.

---

## 10. Wasm identity

Player crate: `native/world-host`, bindgen out `site/pkg/native-world`.

```
CARGO_TARGET_DIR=C:\github\webizen-website\target-production-core-wasm
RUSTFLAGS=--cfg getrandom_backend="wasm_js"
RUSTUP_TOOLCHAIN=1.99.1
cargo build --target wasm32-unknown-unknown --release --offline --locked -j 1
wasm-bindgen 0.2.129 --target web --out-dir site/pkg/native-world --out-name webizen_world
python tooling/native-host/receipt.py --output site/pkg/native-world --bindgen <wasm-bindgen 0.2.129>
```

Do **not** use `tooling/native-host/build.ps1` (wrong `CARGO_TARGET_DIR`).

Live served wasm (after soil-contact + celestial admit), 2026-12-03:

- `site/pkg/native-world/webizen_world_bg.wasm` **25,267,970 B** (24.10 MiB)
- SHA-256 `5bc4948a70c33c6b4e4c37c5bb9642f9eb7ea97f911e0ce7f3d8a25e3447cdf8`
- Under 25 MiB.

`evidence/space-camp/closeout.n3` may lag (last reseal was the previous globe wasm `5075ffaa…` / 25,250,256 B). Reseal with `python tests/ewm/space-camp/test_closeout.py` after copying site wasm into `evidence/space-camp/wasm/`. That helper must **not** clobber live headed stills with poiesis studio previews.

Host unit tests are behind `#![cfg(target_arch = "wasm32")]` on `native/world-host/src/lib.rs`. Native `cargo test --lib` runs **zero** host tests. SPACE qualification is `tests/ewm/space-camp/**` (Python). Do not cargo-test the host as a SPACE closeout step.

---

## 11. Quality: lock vs iterate

**Lock for this first play**

- Earth globe on screen with continents/ocean/cloud at Planetary.
- Taxi visible at camp; Passat/Jayco on soil.
- Stream-in Enhancement path; wasm under cap.
- Dual-asset lock; no trademark strings.

**Iterate without wasm (preferred)**

- Taxi CAD: densify from `poiesis/ocs-star-taxi/refs/` concept stills (stainless hull, heat-tile belly, wraparound canopy, retractable wheels, two seats). Produce new `.10d`, attest, copy to `production/space-camp/ocs-star-taxi.10d`, reseal `taxi-park.q42`. User asked for a craft you get *into*.
- Earth albedo: higher than 1024×512 if it still fits 16 MiB; fix polar UV pinch.
- Moon / Sun / Starman: same produce path; live GPU stills at Heliocentric (hold climb past 10,000 km, or add a charted-path play that actually drives the camera).

**Needs host + wasm**

- Atmosphere GPU only when the shell has real alpha.
- Boarding UX: WalkExplore proximity is correct; click-to-walk and Inspect-on-E fight it. Do not widen `BOARD_RADIUS_M` so E at the table boards.
- Heliocentric layout of Moon/Sun/Starman is a visual orrery; if the user wants them *in frame* earlier, change `visual_gpu_placement` / Planetary hide (`scale = 0.01`), not true AU.

**Later-track (SPACE-13, not this round)**

Q42EMF64 magnetic/non-visual HUD; Falcon Heavy / Starship exhibits; live Grok API behind opt-in; Mars globe; Horizons refresh; flipping `streaming.default`. See `plans/space-camp/LATER-TRACK.md`.

---

## 12. Suggested direction for Gemini Carbon

The architecture is done enough to stop re-litigating Range vs wasm, Option A vs B, and “is the taxi a Passat”. Spend the next pass on **visitor-facing craft and cosmos quality**:

1. **Cabin you can believe.** Re-produce `ocs-star-taxi` to match the concept stills. Parked prop and boarded cockpit should read as the same ship. Keep slug/DID. Update taxi-park SHA only.
2. **Get the user into it.** Reliable board from Walk at the pad (WASD, not Playwright click). HUD must show craft + regime + USRI + a Grok line the moment they are in.
3. **Heliocentric look-at.** After Earth, the Moon, Sun, and Starman exhibit should actually occupy the frame. Recapture live stills into `evidence/space-camp/headed/04-moon-look.png`, `05-sun-look.png`, `06-starman-look.png`.
4. **Atmosphere** only with alpha. Do not GPU-admit the current opaque white shell.
5. Leave woodland first-paint, `flag.rs`, `wrangler.jsonc`, `packages/current.json`, and `living-world.vibe` alone.

If a change would put meshes inside wasm, mint JSON for visitors, kill :8800, rebuild synth, or instance Earth at 6,371 km in this portal, it is the wrong change.

---

## 13. Key paths

| What | Path |
| --- | --- |
| Programme plan | `C:\github\webizen-website\plans\space-camp\SPACE-CAMP-TO-SPACE.md` |
| Packets / ownership | `plans/space-camp/work-packets.json`, `file-ownership.json` |
| Taxi park RDF | `data/ewm/space-camp/taxi-park.n3` |
| Charted paths | `data/ewm/space-camp/charted-path.n3` |
| Cosmos catalog | `data/ewm/cosmos-catalog.ttl` |
| Meshes | `production/space-camp/*.10d` |
| Evidence stills | `evidence/space-camp/headed/` |
| Closeout | `evidence/space-camp/closeout.n3`, `closeout.q42` |
| SPACE tests | `tests/ewm/space-camp/` |
| Poiesis CAD | `C:\github\poiesis\ocs-star-taxi`, `celestial-earth`, `celestial-moon`, `celestial-sun`, `starman-roadster-exhibit` |
