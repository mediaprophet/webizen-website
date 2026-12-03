# SPACE later-track (SPACE-13)

Not in SPACE-12 acceptance. Named so reviewers do not treat these as missing.

## Shipped in SPACE-00..SPACE-12

Playable OCS Star Taxi (`did:q42:design:ocs_star_taxi`) parked as Enhancement; Starman exhibit (`did:q42:cosmos:starman-roadster`); Earth/Moon/Sun globes; Horizons Moon 301 and Starman -143205 packed as N3/Q42; board/alight FlyGlide; live HUD; charted USRI paths; NAV-04 Option A celestial GPU + sky. Visitor output is Vibe/N3/Q42/HMC/.10d/.emf. **Assets stream in** (HTTP Range whole-entry Enhancement `.10d`); they are not packaged into the wasm compile. Wasm is the generic player. `streaming.default` stays false. Four-tuple first-paint stays 24.

## Later

1. Q42EMF64 magnetic / non-visual HUD prosthetics from datasets. Cabin `.emf` already on the taxi. Earth magnetosphere Q42EMF64 + Shue shell produced 2026-12-03 (`did:q42:design:earth_magnetosphere`, files under `/production/space-camp/earth-magnetosphere.{10d,emf}`, N3 lens key **M** with Rhizosphere **R** as the toggle precedent). Host overlay / GPU admit of the orbital catalog is still later (Gemini / `celestial_bodies.rs`). Do not show the magnetosphere `.10d` as an always-on opaque shell.
2. Falcon Heavy / Starship story beats as visitable heliocentric exhibits (homage meshes, no trademarks in DIDs).
3. Live Grok API copilot behind an explicit opt-in (SPACE ships simulated local HUD lines).
4. Mars globe (SPACE-03 skipped it).
5. Horizons refresh cadence for Starman `-143205` and Moon `301` beyond the packed 2026-11-16 TDB epoch.
6. Flipping production `streaming.default` to true (EWM-10 / user accept; not SPACE).
7. Live headed browser capture of boarded HUD and non-blank orbit (SPACE-12 used native-review stills because Playwright MCP Chrome was busy).
8. EWM-00 `first-paint.json` / `plans/ewm/wasm-budget.json` still list 23.5 MiB; those files stay EWM-owned. Align them in an EWM packet if the programme wants one CI number.
