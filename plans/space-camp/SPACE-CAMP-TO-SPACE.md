# Camp-to-space playable (SPACE-00+)

Specialised programme beside EWM v1, living-world (LW), and AAA overhaul. Id series **SPACE-00+**. Do not reuse A00–A27, N01–N09, EWM-00+, LW-00+, WR-00+, OW-*, or WEB-WP-*.

EWM v1 already streams whole HMC entries over same-origin HTTP Range and keeps `streaming.default` false. The OCS frame tree already parents camp LocalEnu → Earth → Sun → Milky Way. FlyGlide already climbs LocalEnu → PlanetaryWgs84 → HeliocentricIcrf. **Orbit still renders a blank navy screen (NAV-04).** There is no boardable spacecraft, no celestial mesh, no Starman node, and no charted USRI path player.

This programme makes a **playable camp-to-space visitor path** on the existing OCS/USRI grid.

## Visitor goal

A visitor on webizen-website woodland camp can:

1. See the OCS Star Taxi parked in the clearing beside the Passat/Jayco.
2. Walk up, press E, enter the cabin; Grok HUD shows regime LocalEnu and camp USRI.
3. Fly (WASD / arrows / Space) or pick a charted path (`camp-to-moon`, `camp-to-sun`, `camp-to-starman`).
4. Cross 10 km into PlanetaryWgs84 and see a WGS84 Earth globe with atmosphere.
5. Cross 10 000 km into HeliocentricIcrf and look at the Moon, the Sun, and the Starman exhibit at packed Horizons poses.
6. HUD updates regime, USRI, path, and copilot lines without a produce rebuild.
7. Alight back at camp. Passat/Jayco and first-paint 24 stay intact. `streaming.default` stays false.

## Locked architecture

Dual-asset, original Webizen craft:

- **Playable cabin:** OCS Star Taxi / Webizen starliner (`did:q42:design:ocs_star_taxi`, slug `ocs-star-taxi`). Stainless hull, heat-tile belly, wraparound canopy, retractable wheels, two seats, Grok HUD copilot. Parked at camp as a scene prop. Boarding switches locomotion to FlyGlide plus a diegetic HUD overlay. It is not stuffed into `webizen.vehicle-descriptor/v1` road-car bounds.
- **Visitable exhibit:** Starman Roadster homage (`did:q42:cosmos:starman-roadster`, USRI `urn:omni:v1:physical:observable:standard:sol:starman-roadster`, JPL Horizons `-143205`). Cherry-red convertible + dummy IVA suit + Falcon Heavy second-stage remnant on a heliocentric ellipse. Not the cabin you fly. No Tesla/SpaceX trademarks in DIDs, slugs, or mesh ids. Starman is a mannequin (no Elon likeness).
- **Grid:** existing OCS v2.2.0 / USRI. Host catalog is the navigation source of truth (`sun:icrf`, `earth:wgs84`, `moon:icrf`). Do not invent a coordinate system. Do not prefer Synth `celestial_profile` nested `sol:sun` paths over the host catalog.
- **Copilot:** simulated Grok on the HUD from local vibe/N3 first. Live xAI API is later-track.
- **NAV-04 Option A:** when `ScaleRegime != LocalEnu`, GPU-instance Earth globe + atmosphere, Moon, Sun, and Starman, rebased with `ocs_frames::rebase_to_camera_f32`. Orbit is never a blank navy screen. Option B (teleport the tour stop down to 420 m) is rejected.

## Already on disk (do not redo)

- `OcsFrameTree::default_webizen_cosmos()` in `native/world-host/src/runtime/ocs_frames.rs`: milky-way → sun → earth/mars, earth → moon, earth → snowy-mountains-alpine → canberra-public-reference. Earth/Mars ICRF packed. Moon origin is a 384 400 km X placeholder. Starman absent.
- `data/ewm/cosmos-catalog.ttl` + `.q42` has Sun/Earth/Moon/Mars. Boot loads the q42.
- FlyGlide climb tests in `locomotion.rs`. `play.rs` maps regimes to earth/sun/milky-way DIDs.
- VehicleRig Passat/Jayco at `(-22, 28)`. Road-only `vehicles-index.json`.
- Star Taxi artefact `C:\github\poiesis\ocs-star-taxi\` produced 2026-12-02 (`ocs-star-taxi-20261202-215909`, 944 tris, production16, domain `made_world` fiction). Destinations N3 and charted-path N3 written. CAD is a readable lozenge; concept stills in `refs/` are the densify target.
- WEB-WP-06 landed the OCS tree + floating origin. Earth globe handoff is still a listed visual deliverable.

## Playability blocker

Regime switch is real. Celestial geometry lives as Enhancement `.10d` under `/production/space-camp/` and Ranges in when `ScaleRegime != LocalEnu`. Taxi parks at camp the same way. Wasm is the player, not a packaged world.

## Architecture (do not fork)

- **Synth** is the development tool (produce/preview/compile). **QualiaPortal + world-host** is the visitor runtime. Synth MCP / `synth.project.json` / produce receipts may be JSON; that is tooling, not visitor output.
- **Visitor output is the QualiaDB stack only:** VibeScript, N3, Turtle, Q42, HMC, `.10d`, `.emf`. Do not mint authored JavaScript or JSON scene, catalog, ephemeris, path, HUD, or placement files under `data/ewm`, `production/space-camp`, or poiesis ontology. Host reads Q42/HMC/`.10d`.
- Made-world assets live as slugs under `C:\github\poiesis`. Produce through Synth MCP `synth_produce_present` (`quality_profile=production16`). `SYNTH_INPUT_ROOT=C:\github`, `SYNTH_OUTPUT_ROOT=C:\github\synth\production`.
- Craft CAD: loft/extrude/revolve/`sweep_assembly_profile`/`compile_10d_pbr`. Do **not** call `compile_vertebrate_anatomy_10d`. Seal with `attest.exe`.
- Scenes, environments, animations: HMC / Q42 / Vibe. One generic player (`macros.rs`). No `camp.rs`. No `if id == "car"`. Charted paths are N3 facts sealed to `space-paths.q42`, played by `space_paths.rs`.
- Author logic as **N3**. Visitors never read N3/Turtle.
- **Assets stream in. They are not packaged into the wasm compile.** The wasm is the generic player (OCS, FlyGlide, HUD, logic-sequence). Taxi, Earth, Moon, Sun, and Starman are Enhancement `.10d` under `/production/space-camp/`, admitted by HTTP Range whole-entry when the visitor needs them (camp for the taxi, `ScaleRegime != LocalEnu` for celestial globes). Do not `include_bytes` meshes. Do not fetch every celestial `.10d` at woodland boot.
- Add assets as **external HMC/.10d/.q42** without a host rebuild: catalog Enhancement row + static file + Range. Four-tuple first-paint stays **24** (the woodland four-tuple is untouched).
- Specialists add **new modules** (`space_taxi.rs`, `star_taxi_hud.rs`, `space_paths.rs`, `celestial_bodies.rs`, `celestial_sky.rs`). Integrator routes parent files (`play.rs`, `ui.rs`, `boot.rs`, `ocs_frames.rs`) then compiles the player wasm.
- `streaming.default` stays **false** (no QDNF ProtectedSession). `inner_ranges` stays **false**. HTTP Range is whole-entry on static `/packages/`, `/production/`, and `/data/ewm/`.
- Wasm is the player binary, not the world. Cloudflare static-asset cap is **25 MiB**. EWM CI still lists 23.5 MiB on EWM-00 files. SPACE does not grow wasm to hold globes. Website wasm `CARGO_TARGET_DIR=C:\github\webizen-website\target-production-core-wasm`. `RUSTFLAGS --cfg getrandom_backend="wasm_js"`. Offline locked `-j 1`. Integrator compiles; specialists do not parallel cargo the host. Do not flip `data/ewm/first-paint.json` (EWM-00).
- Do not kill Synth MCP or world_server `:8800`. Do not rebuild synth `target` / `target-studio`. Do not commit unless the user asks.
- Timeline.json never enters git, `_site`, HMC, or Q42. No exact private campsite pins, Timeline `placeId`s, or `INFERRED_WORK`/home. Public OCS home remains `canberra-public-reference`.

## Wave graph

| Wave | Title | Packets | Live |
| --- | --- | --- | --- |
| wave-0 | Programme contract | SPACE-00 | 0 + integrator |
| wave-1 | Made-world assets | SPACE-01, SPACE-02, SPACE-03 | 3 + integrator |
| wave-2 | Catalog, ephemeris, camp park | SPACE-04, SPACE-05, SPACE-06 | 3 + integrator |
| wave-3 | Board, live HUD, charted paths | SPACE-07, SPACE-08, SPACE-09 | 3 + integrator |
| wave-4 | NAV-04 cosmos render | SPACE-10, SPACE-11 | 2 + integrator |
| wave-5 | Closeout then later-track spec | SPACE-12, then SPACE-13 | 0 + integrator |

File ownership, `owned_paths`, EWM/LW handoff, and later-track live in `plans/space-camp/work-packets.json` and `plans/space-camp/file-ownership.json`. Specialists edit owned_paths only. Integrator routes parent files then compiles wasm into `target-production-core-wasm`. SPACE-00 does not change runtime behaviour.

## EWM / LW handoff

- `ocs_frames.rs` stays an EWM-11 / WEB-WP-06 / A06 carve-out. SPACE integrator patches Starman node + packed Moon/Starman origins only.
- `macros.rs` stays LW-01. SPACE-09 is a new module.
- `catalog.rs` stays LW-04. SPACE-06 uses a sidecar catalog fragment; integrator hook only if required.
- `living-world.vibe` stays LW-03. Untouched.
- `first-paint.json` stays EWM-00 length 24.
- `flag.rs` EWM-09, `wrangler.jsonc` EWM-05, `packages/current.json` EWM-10. Untouched.
- Qualification tests: EWM-08 keeps `tests/ewm/qualification/**`. SPACE tests live under `tests/ewm/space-camp/**`.
- `vehicle.rs` road bounds stay. Taxi is not a VehicleDescriptor.

## Later-track (not this swarm)

Q42EMF64 magnetic / non-visual HUD prosthetics from datasets; Falcon Heavy / Starship story beats as visitable exhibits; live Grok API copilot behind explicit opt-in; Mars globe if skipped in SPACE-03; Horizons refresh cadence; flipping `streaming.default`. See `plans/space-camp/LATER-TRACK.md` (SPACE-13 expands it; SPACE-00 names the list).

## Workflow

`C:\github\.grok\workflows\space-camp-swarm.rhai`. Smoke-check `mode=validate` before a live run. Launch `mode=run`, `start_wave=0`, `stop_wave=5`, `agent_budget=80`. Attach swarm-pulse before the live run. Max 3 specialists plus integrator. Production `streaming.default` stays false. SPACE-00 does not change runtime behaviour.
