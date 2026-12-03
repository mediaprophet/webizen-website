# Orbital assets for Gemini Carbon (host overlay)

Date: 2026-12-03. Grok produced streamable meshes and an N3/Q42 catalog while host code is yours. Do **not** rebuild wasm for these files. Range them in as Enhancement, same as globes/taxi.

Play URL stays `http://127.0.0.1:8800/native.html?ewm=1`. Do not kill 8800. Do not overwrite locked globes/taxi/starman/`celestial-sun.10d`/`heliosphere-coupling.emf`.

## What landed (visitor files only)

Catalog: `data/ewm/space-camp/orbital-catalog.n3` + `orbital-catalog.q42` (Q42VOL v4, 1983 quins, sha256 `137e1f08dc1aa01a3910e9a2dca17ea1347f6a94f3be1bee463c28df451df837`).

Installer (replay): `python tooling/ewm_orbital_catalog.py`

All unique meshes live under `/production/space-camp/`. 50 placements instance **9** meshes. Space junk is three unique meshes × 40 placements (24 LEO + 8 GEO + 8 polar), not 40 unique `.10d` files.

| slug | DID | `.10d` SHA | bytes | notes |
| --- | --- | --- | --- | --- |
| orbital-habitat | `did:q42:design:orbital_habitat` | `5c1b3203561ba922dd7634e51906c8365a744f24f284870a51b095eb4ddc7281` | 56768 | “Webizen High Harbor”. ISS-like 420 km / 51.6°, no ISS/NASA in DIDs. Placement `high-harbor`. visualScale 3.5 |
| orbital-comms-sat | `did:q42:design:orbital_comms_sat` | `4340bfe07d4a7767a5f31ab697f9348957c02f2a853ee53fb0e21392680a660f` | 44096 | 3 GEO placements. visualScale 14 |
| orbital-eo-sat | `did:q42:design:orbital_eo_sat` | `11742936bed5c09a0d8a0d93f41938b8386a776f94ffc8f6c5eb9fbeb29e17cb` | 26944 | 2 SSO placements. visualScale 16 |
| orbital-cubesat | `did:q42:design:orbital_cubesat` | `f3fad72bb419989f26efba29dd7c01e6407969669bca04c85409715c23615417` | 15936 | 2 LEO. visualScale 90 |
| orbital-rocket-body | `did:q42:design:orbital_rocket_body` | `36a9668ba964ec780db03626991953d9dfee5d2d509657c5c6bf095b56082d7f` | 19072 | junk family |
| orbital-panel-debris | `did:q42:design:orbital_panel_debris` | `11c2bab00356ce82154aeb0846ca8e1159e77127f5c2212f73eb540967c3ea16` | 13248 | junk family |
| orbital-shard-debris | `did:q42:design:orbital_shard_debris` | `0e2d78dd7d3b9047f070c99c7f5e610de89fb46bfd9a0d06afe103c29f12fa48` | 12352 | junk family |
| celestial-sun-activity | `did:q42:design:celestial_sun_activity` | `8bc90e4e352311bfa4fba70f7cf3325d4d48b3bbfe0fd7cef581685005d4f45c` | 270016 | **Sibling overlay.** Do not clobber `celestial-sun.10d` (`572cde9e…`). EMF `6e859deb…` 4206528 B |
| earth-magnetosphere | `did:q42:design:earth_magnetosphere` | `ed7a0f56ed8c06266812c1947cf17a7362252f82938f81ca091e4d3341a6d848` | 56384 | Shue teardrop + dipole lobes. **Lens-gated.** EMF `481ea89a…` 4206784 B |

Each mesh has a `-pbr.10d` sibling. PBR is optional for first GPU admit.

## Visual orrery (same contract as globes)

N3 carries **true-physics** (`altitudeKm`, `inclinationDeg`, `raanDeg`, `trueAnomalyDeg`) **and** visual translations around Earth at origin, `EARTH_R_VISUAL_M = 720` (`VISUAL_ORBIT_ZOOM` 3600 × ~0.20).

- LEO / habitat sit ~1.08 Re on the visual globe (~770 m radius).
- GEO ring ~6.6 Re (~4760 m), inside the 15 km far plane.
- Sun-activity uses the same translation as the Sun globe: `[-4.6, 1.1, -1.8] * earth_r`, scale `1.6 * earth_r`.
- Magnetosphere shell is at Earth origin, scale = `visual_earth_radius_m`, authored in Earth radii.

HUD / OCS keep true altitude. GPU stays in the visual orrery. In PlanetaryWgs84, hide heliocentric overlays the same way Moon/Sun/Starman are scaled to 0.01 today.

## Magnetosphere lens (key M)

Precedent: Rhizosphere X-Ray is **R** (`toggle_rhizosphere_xray` in `input.rs`).

N3:

- `cat:magnetosphere-lens` `kind` `InspectionLens`
- `lensKey` `"M"`
- `precedentKey` `"R"` / `precedentLens` `"rhizosphere-xray"`
- `fieldAsset` `asset:earth-magnetosphere-emf`
- `shellAsset` `asset:earth-magnetosphere`
- `hostOverlay` `"pending"`

The `.10d` shell is **opaque blue** in native-review (same `compile_10d_pbr` no-alpha limit as the atmosphere globe). Do **not** always-on GPU the shell. Gate it behind M, prefer the `.emf` field overlay, colourA 0.28 if a shell is shown at all.

Upstream heliosphere field is already `heliosphere-coupling.emf`. Leave it. Magnetosphere is the Earth-local lens.

## Host work (yours)

1. Admit the nine unique meshes as Enhancement when `ScaleRegime != LocalEnu` (same `celestial_js_assets` / `load_scene_assets` path as globes). SHA-match the table above.
2. Instance junk placements from the three debris meshes. Do not fetch a `.10d` per object.
3. Bind key **M** like **R**: toggle EMF overlay + optional translucent Shue shell around visual Earth.
4. Place sun-activity as a sibling of `celestial-sun` in HeliocentricIcrf only.
5. Keep first-paint 24, `streaming.default` false, `inner_ranges` false, no JSON/JS visitor files, no Tesla/SpaceX/Elon/ISS/NASA in DIDs.

Producer tests: `tests/ewm/space-camp/test_orbital_catalog.py` (8/8 PASS via importlib; pytest is not installed on this machine).
