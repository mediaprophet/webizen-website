# Webizen.au Living World — Update Planning & To-Do List (`v0.0.3.x` → `v0.0.4.0`)

**Copyright (c) 2026 Timothy Charles Holborn** — `CC BY-NC-ND 4.0` + Permissive Commons (`UDHR Art. 27(2)` / `ICESCR Art. 15(1)(c)`).  
**Last Updated:** 2026-12-11  
**Versioning Policy:** Keep the release version number fixed (e.g. `v0.0.3.4`) until a full release milestone is completed and verified; use a separate iteration suffix (`+r1`, `+r2`, …) or commit SHA for incremental builds in between.  
**Baseline Deployed:** `v0.0.3.4` (`webizen-website` `main` @ `6acb18f`, `266 / 266` standalone repos live on `intenteco` & `qualia-poiesis`, `148 / 148` neural PBR Holographic `.10d` v2 models `SKL1`-rigged, `150` Plenum spatial zones indexed).

---

## 1. Immediate Visual, Terrain & Animation Fixes (`v0.0.3.2`)

### 1.1 Kangaroo Locomotion (Fix Ground Sliding)
- [x] **Saltatorial hop arc (`proximity_scheduler.rs`):** Add a real parabolic vertical lift (`hop_y = 0.65 * sin(pi * hop_u)`) plus subtle takeoff/landing pitch to `roo_play_placements` (currently pinned flat at `y = gy` while looping).
- [x] **Step-locked emergence:** Replace continuous per-frame linear interpolation of `roo_base_r` / `roo_base_f` during the `6.2 s` emergence window (`e: 0 -> 1`) with stride/hop-locked progression so kangaroos only advance horizontally during airborne hop or pentapedal tripod-vault windows — zero foot sliding during ground contact.
- [ ] **Verify `SKL1` clip playback:** Confirm both `walk` (pentapedal) and `active` / `bound` (saltatorial) skeletal clips visibly deform limbs on WebGL2 and WebGPU.

### 1.2 Field Studio River, Lake / Billabong Pool & Riparian Detail
- [x] **Replace dry beige sandbar with reflective river + lake pool (`production/lush-woodland/`):** Widened and raised `water.bin` (`+0.32 m` to `y = 0.40 m`, `~21 m` wide billabong/lake pool behind the camper, `1,536` triangles, camp pad `+4.09 m` dry, 4-way `water_sha256` parity verified across `water.bin`, `scene.json`, `scene.ttl`, and `scene.q42`).
- [ ] **Animated running river & whitewater bubbles around rocks:** Add directional downstream flow animation to the water shader/surface, plus aerated whitewater foam, riffles, and bubbles swirling around submerged and emergent river rocks.
- [x] **Darker tannin / iron-rich Australian river water colour:** Shift water absorption and base tint to realistic darker eucalyptus-tannin / iron-rich tea-amber & deep olive-brown tones (with crisp sky Fresnel reflection on the surface) rather than pale/flat blue-grey. _(Applied in `boot.rs` `set_water_surface` with lively ripple `amp=0.048`, `freq=2.1`, `quality=2`; widening `water.bin` pool mesh & rock-foam bubbles remain below.)_
- [ ] **Realistic river rock colours & dense pebble/cobble beds:** Replace pale/washed-out river boulders with weathered Australian granite/ironstone/basalt colouring (warm ochre, iron-stained grey-brown, darkened wet waterlines, moss/lichen) and populate the shallows, banks, and riffles with dense smooth river pebbles and cobble bars.
- [ ] **Wet shoreline & riparian framing:** Darken/dampen the immediate shoreline terrain band, add riverside boulders/reeds cleanly along the new water margin, and confirm camp props and wildlife stay cleanly on dry ground (`dry_ground_spot`).

### 1.3 Eucalyptus / Gum-Tree Foliage Quality Upgrade
- [ ] **Upgrade gum-tree (`Eucalyptus`) leaves & canopies:** Replace the current flat/sparse-looking Field Studio gum-tree foliage with fuller, properly rotated drooping lanceolate eucalyptus leaf-sprays (`AREF`/`INST` terminal sprays, sage/blue-green/olive-silver colour variation, natural canopy clumping, and sunlit leaf translucency).

### 1.4 Live HUD, Timeline World Map Visibility & Terrain Grounding Polish
- [x] **Expose Timeline & 150-Zone World Map directly in the live `webizen.au/` HUD (`ui.rs`):** Added direct **World Map** button in the top HUD bar (`Places | World Map | Field Guide | World Guide | Controls`) and **150-Zone Australian Timeline Map** + **148-Model World Expansion Gallery** links in the `Places` drawer. _(Interactive in-canvas Australia mini-map overlay remains in Section 2.2.)_
- [x] **Visible `v0.0.3.2` badge in live WASM HUD (`ui.rs`):** Displayed directly inside the live top HUD status pill (`native-hud-ver`).
- [ ] **Vehicle wheel grounding on sloped terrain:** Inspect the parked touring wagon / camper wheels in the foreground hillside (noted slightly sunken into the slope during Wave 2A QA) and adjust wheel-contact ground offset / slope alignment.
- [ ] **Fix local `/intenteco/.../*.10d` 404 fallback noise:** Either bundle or point the 16 catchment flora LOD1 URLs cleanly so the landing scene loads with `0` local 404s before GitHub fallback.
- [ ] **GitHub Pages (`pages.yml`) artifact check:** Investigate why `Deploy Webizen Website to GitHub Pages` (`48661540688`) failed on step 2 (transient contention vs. GitHub Pages 1 GB artifact cap) while `Deploy webizen.au` (Cloudflare) succeeded.

### 1.5 Coordinate-First Continuous World & High-Fidelity Real-World GIS — Cotter (ACT) & Talbingo (NSW)
- [ ] **Coordinate-First World Rendering (Retire Hardcoded Named Scene Buckets):** Render the environment strictly from real WGS84 / ENU coordinates rather than separate hardcoded `"Field Studio & Camp"` vs `"Cotter & Community Grounds"` scenes. Represent place names and tags (`Cotter Campground`, `Field Studio`, `Talbingo`, etc.) as **Semantic Hypermedia Bookmarks** referencing `(lat, lon, alt, epoch, optional realm overlay)`.
- [ ] **Cotter Reserve / Cotter Campground / Cotter–Murrumbidgee Confluence (ACT, `-35.325045, 148.951647`):**
  - Source directly from **ACTmapi Open Data** (`https://actmapi-actgov.opendata.arcgis.com/maps/8c12c8e2e9f340908164d4aab9355e28/explore?location=-35.325045%2C148.951647%2C16`) + Geoscience Australia ELVIS 1 m–2 m LiDAR DEM + full hydrography.
  - Match the **real Cotter reference photography** (`media_1796956060748_29476d16.webp`, `media_1796956060755_f1d74fed.webp`, `media_1796956060757_4f007c34.webp`, `media_1796956060765_bd6db30b.webp`):
    - Clear shallow running **tannin/olive-amber river** with visible submerged smooth cobbles/pebbles, rock riffles & whitewater ripples, widening into a reflective swimming-hole pool with a gentle sandy cove and Pacific Black Ducks.
    - Dominant **River She-oaks (*Casuarina cunninghamiana*)** overhanging the water alongside tall white-barked gums and steep forested gorge walls.
    - Real Cotter Campground paved loop road lined with dark weathered granite/basalt border boulders, skillion-roof galvanised BBQ shelters on concrete slabs, weatherboard ranger office with satellite dish & noticeboard, and concrete amenities block.
- [ ] **Talbingo / Jounama Pondage / Tumut River Valley (NSW):**
  - Fetch **NSW Spatial Services / Geoscience Australia ELVIS 1 m–2 m LiDAR DEM** + full **OpenStreetMap / NSW Hydrography** for **Talbingo** (`Jounama Pondage` lake shoreline & water elevation, `Tumut 3 Power Station` penstocks/tailrace, `Talbingo Dam` / `Blowering` corridor, `Snowy Mountains Highway B72`, Talbingo town streets, caravan/holiday park, boat ramp, and steep surrounding Snowy Mountains valley walls).
  - Rebuild `poiesis/showground-talbingo-tumut` and the Talbingo terrain/water `.m64` + `.10d` zone so the lake, steep forested ridges, highway descent, and town/campground match the real Talbingo site.

---

### 1.6 Clouds, Dynamic Weather Patterns, Atmospheric Pressure & Wind Physics
- [ ] **Full Cloud Spectrum (`celestial_sky.rs` / sky shader & cloud layers):** Render the complete progression of clouds — high-altitude wispy cirrus, fair-weather fluffy cumulus, layered altocumulus/stratus, and towering dark stormy cumulonimbus — with realistic solar scattering, overcast lighting transitions, and moving cloud shadows across the valley.
- [ ] **Dynamic Weather States (Rain, Thunder & Safety-Clamped Lightning):**
  - Implement smooth weather transitions: clear sky → fair cumulus → building front → drizzle/rain/heavy storm → clearing rainbow/sunbreak.
  - Render directional rain precipitation, wet surface roughness/sheen on terrain, rocks, roads, and vehicles, spatial thunder audio cues (enforcing `AcousticSPLCap <= -6.0 dBFS`), and lightning illumination strictly governed by `PhotosensitiveEnvelope` (`<= 3.0 Hz`, soft-glow safe clamp).
- [ ] **Barometric Pressure & Wind Field Physics Impacting World Objects:**
  - Model atmospheric pressure gradients and directional wind vectors (steady breeze, frontal gusts, ridge updrafts, pre-storm lulls).
  - Couple live wind/pressure forces to world objects: `SKL1` flora `sway` amplitude & speed on gum trees and wattles, grass/reed bending, river/lake surface ripple & chop intensity, angled rain streaks, campfire/hearth smoke drift, and wildlife behaviour shifts (birds taking shelter in storms, Wedge-tailed Eagles riding ridge updrafts).

### 1.7 Live Browser Audit Defects Observed in `v0.0.3.4+r1` (Must Fix Before Release Bump)
- [ ] **Hide driver inside car + enter/exit door animation (`play.rs`):** Play a brief enter/exit animation beside the driver door, then set `hide = true` for Explorer Tim across **all** Drive camera modes once seated inside the vehicle (never render him clipping/peeking through the roof or windshield).
- [ ] **Fix water rendering so it stops looking like a flat opaque solid (`etalon-render` / `qualia-core-db` water shader + `lush-woodland`):** Replace the solid-looking flat ribbed sheet with real translucent/reflective, flowing dark Australian eucalyptus-tannin water with depth-based darkening, animated downstream flow, Fresnel sky reflections, and whitewater foam/bubbles around rocks.
- [ ] **Gum-tree trunk bases, bark & canopy overhaul:** Fix the abrupt conical faceted brown bases and smooth pale polygonal trunks visible on the Field Studio eucalypts, and upgrade their canopies to lush drooping lanceolate eucalyptus leaf-sprays.
- [ ] **Camp prop collision (`vehicle.rs` / `play.rs`):** Prevent the car from driving through the folding wooden camp chair, laptop table, camper trailer, and solar panels.
- [ ] **Drive cameras & live Sat-Nav wiring (`vehicle_camera.rs` / `ui.rs` / `play.rs`):** Eliminate `WideTowChase` brief rear-cabin clipping, add bonnet/dashboard reference in `Cockpit` view, and wire `webizen:select-era-vehicle` and `webizen:select-weather-regime` events from `Sat-Nav` to live 3D vehicle-swapping and live sky/cloud/rain rendering.

## 2. Live Landing Scene — Neural Heroes, Buddy, Era Fleet & Spatial Audio (`v0.0.3.3`)

### 2.1 Bring New Neural `SKL1` Heroes into Default `webizen.au/` Spawn
- [ ] **Wire `*-neural-skl1-*.10d` into Field Studio & Community Grounds landing zones:** Right now `cotter-drive/scene.json` and `world-tiles.json/.q42` carry all `37` `neural-skl1` hero refs, while the default `field-studio` landing view still streams legacy procedural wildlife. Update the default `field-studio` / `community-grounds` ambient encounter & zone policy so these appear right at spawn:
  - [ ] **Buddy** (`canis-lupus-familiaris-border-collie`) greeting & play-bowing near the Field Studio camp pad (wired to `buddy-companion-profile.json`).
  - [ ] **Australian Magpie families** (`gymnorhina-tibicen`) playing and foraging in multiple clearings around camp.
  - [ ] **Superb Fairy-wren families** (`malurus-cyaneus`) darting around Acacia wattle bushes.
  - [ ] **Camp & bushland bird variety:** Pied Currawongs, Australian Ravens, Satin Bowerbirds, Crimson & Eastern Rosellas, Rainbow Lorikeets, Galahs, Sulphur-crested & Gang-gang Cockatoos, Laughing Kookaburras, soaring Wedge-tailed Eagles, Black Swans on the river/lake.
  - [ ] **Marsupials & monotremes:** Eastern Grey & Red Kangaroos, Koalas in eucalypts, nocturnal Common Brushtail Possum (with joey) & Ringtail Possum, Short-beaked Echidna, Dingo on the ridge.

### 2.2 Driving Mode Overhaul, Mini-Map, Dashboard Phone & Car-to-Destination Travel
- [ ] **Overhaul Driving Mode physics & handling (`vehicle.rs`, `vehicle_camera.rs`, per `docs/audit/01-DRIVING-AND-VEHICLE-PHYSICS.md`):**
  - Fix wheel-to-terrain suspension & ground contact on sloped hillsides (no sunken or floating wheels).
  - Tune Ackermann steering feel, speed-sensitive turn radius, acceleration/braking/reverse curves, hill-climb torque, and paved-road vs. gravel/grass traction.
  - Smooth 3rd-person chase camera & 1st-person RHD cockpit view (`socket_driver_tim_v4`) with clean collision/terrain clamping.
- [ ] **Character Enter/Exit Car Animation (Tim + Buddy):**
  - Animate Tim walking to the right-hand-drive driver door, opening/boarding into `socket_driver_tim_v4`, and Buddy hopping into `socket_passenger_buddy` (Peugeot 306 Cabriolet) or `socket_wagon_dog_bay` (Liberty / XC70 / A4 Avant).
- [x] **In-World Mini-Map & Simulated Dashboard Phone (Sat-Nav):** Added compact toggleable Corner Mini-Map (`#native-minimap`, 128×128 SVG with live heading arrow + Expand 150-Zone Map link) and Dashboard Phone Sat-Nav (`#native-dash-phone`, Era Vehicle selector, Buddy status, Weather Regime selector, Destination quick-jump) in `ui.rs`.
- [ ] **Mode-Adaptive Mini-Map (`Drive` vs `Walk` vs `Fly` vs `Space`):** Automatically switch the mini-map visual style & telemetry to match the active movement mode:
  - **Drive mode:** Road / street / campground-loop sat-nav map with heading-up routing.
  - **Walk mode:** High-detail topographic / trail & ecology compass map (contour lines, riverbanks, footbridges, nearby species/camp features at 50–150 m scale).
  - **Fly mode:** Aviation VFR / terrain-relief & compass-rose map with AGL/ASL altitude & pitch/bank cues.
  - **Space / Orbital mode:** Planetary globe / orbital ground-track & heliospheric ephemeris map.
- [ ] **Seamless Travel Transition to Next Destination (Drive or Fly):**
  - When picking a distant destination on the dashboard phone or mini-map, support both driving along the spline corridor AND a smooth **get-in-car → aerial/convertible flight transition → arrival** sequence to the chosen destination (e.g., Field Studio → Cotter → Talbingo → Melbourne / Sydney / Cairns).
- [ ] **Wire `era-fleet-descriptors.json` into Drive mode (`F`):** Allow switching between all 4 personal era vehicles right from the Field Studio camp pad (with Ackermann steering, ground clearance, and riding sockets):
  - [ ] Red Peugeot 306 Cabriolet (articulated folding soft-top + `socket_passenger_buddy` shotgun seat)
  - [ ] 1996 White Subaru Liberty Wagon (AWD, opening tailgate + `socket_wagon_dog_bay`)
  - [ ] 2006 Grey Volvo XC70 Cross Country (AWD, `209 mm` clearance, `1,800 kg` tow hitch)
  - [ ] 2009 Silver Audi A4 Avant (highway cruiser)

### 2.3 Live Spatial Audio Playback (`audio-cues.json`)
- [x] **Connect WebAudio / `.qac` playback to `AudioCueRegistry`:** Added `AcousticSPLCap`-safe (`<= -6.0 dBFS`, `-12 dB` narrator ducking) `site/world/spatial-audio-bridge.js` wired to `/production/world-expansion-neural/audio/audio-cues.json`, and updated `/world/ambient-encounters.vibe` to load our `SKL1`-rigged 2K PBR neural Magpie & Kangaroo `.10d` v2 models right at Field Studio spawn.

---

## 3. Multi-Zone Timeline World & Regional Showgrounds → Community Grounds Gameplay (`v0.0.3.4`)

### 3.1 Multi-Zone Navigation & Epoch Clock
- [ ] **Connect `Places` menu to `UnifiedWorldIndex` (`plenum-world-index.q42`, `150` zones):** Let visitors jump/drive across Canberra civic & hackathon precincts (APH, OPH, Tent Embassy, EMC, ANU, UNSW), Melbourne, Sydney, Brisbane/SEQ, Northern Rivers, FNQ/Cairns/Daintree, Perth/Nullarbor, 24 regional showgrounds, and 22 highway corridors.
- [ ] **`HistoricalEpochClock` UI switcher (`Pre-2013` / `2013–2026` / `2027+`):** Bind `webizen-epoch-corridor-navigator` so era vehicles, landmarks (e.g., Canberra Metro Light Rail `>= 2019`), and story markers shift cleanly by epoch.

### 3.2 Real-World Regional Showgrounds → Community Grounds Gameplay (`dev.civics.au`)
Map playable Community Grounds progression directly onto **real-world regional showgrounds and under-utilised camping reserves** (which often sit mostly empty between annual shows and currently have only basic toilets or cold/hot showers):
- [ ] **Real-World Baseline Site State:** Each of the `24` mapped regional showgrounds (e.g., Queanbeyan, Bungendore, Braidwood, Captains Flat, Yass, Tumbarumba, Talbingo/Tumut, Moruya, Eden, Coffs/Bellingen, Lismore, Casino, Mullumbimby, etc.) starts reflecting its **existing real-world amenities** (e.g. toilets only, cold shower, bare oval/pavilion, no hearth) so players see the real gap and transform it step by step.
- [ ] **Playable Site-Improvement & Construction Loop:** Let players plan, fund/contribute labour & materials, and construct Community Grounds facilities on the live showground map:
  - [ ] **Dignity & Core Infrastructure:** Toilets/ablutions, `65°C` heat-recovered hot showers (AERMP), laundry block, BBQ & camp kitchen, `-48V DC` solar/battery microgrid, potable water & dump point, and a sheltered community gathering/socialisation space.
  - [ ] **Communal Fireplace / Hearth ("Sharing the Fire"):** Build an engineered, bushfire-safe communal fire hearth as a foundational civic/cultural anchor — respecting Indigenous Lore (camping with fire, *"sharing the fire"* as welcoming and community gathering), managing real Australian fire-safety/ban constraints responsibly, and reflecting fire's practical role in insect/disease management, warmth, and social cohesion.
  - [ ] **Community Jobs & Contribution Board (`community-noticeboard`):** Interactive local noticeboard where townsfolk post tasks (e.g. seasonal fruit picking, landcare, fencing, facility building, market help) that campers/travellers/backpackers can accept — opening up new local gameplay loops and contributing skills/credit toward upgrading the grounds.
  - [ ] **Food, Workshop & Commons Modules:** Placeable and upgradeable **community gardens** (`market-garden-bed`), **chicken coops**, **2-bay DIY vehicle & camper repair workshop** (`commons-rig-workshop`), farmers market harvest stalls, and serviced IMA pads.
- [ ] **`civics.au` Branch A vs. Branch B Counterfactual & Custodianship Charters:** Mount `production/civics-au/civics-au-counterfactual.q42` so visitors can compare Branch A (Administrative Observation Loop) vs. Branch B (Community Grounds deployment) on the same municipal budget and inspect/adopt any of the 4 Pluralistic Custodianship Charter profiles (Cooperative, Community Land Trust, Conditional Civic Handover with Revert Trigger, Federated Mobile Fleet).

### 3.3 Place & Object Dataset Inspection (Botany, Cooperative Funding & Public Statistics)
- [ ] **Structured `.q42` / JSON-LD Dataset Inspector (`E Inspect` / Click):** Every place, species, or cooperative asset exposes rich inspectable datasets:
  - **Botany & Ecology:** Taxonomy, ALA/AusTraits dimensions, habitat, fire/water ecology, and cultural notes.
  - **Cooperative Asset Provenance & Funding Ledger:** Who contributed or funded an asset, total cost, live cooperative crowdfunding progress toward new infrastructure (e.g., funding more toilets, `65°C` AERMP showers, laundry, hearth), material/labour pledges, and Custodianship Charter status.
  - **Place Demographics & Public Statistics:** ABS / public regional demographics, housing/camping capacity, and local statistics associated with a town, showground, or electorate.
- [x] **Chora Companion Delegation Hook:** Emit clean structured inspection events (`webizen:inspect-dataset` in `ui.rs::dispatch_chora_inspect_dataset`) so when running standalone in a web browser, the in-app drawer displays the dataset, and when running inside **Chora**, Chora can seamlessly take over the data UI/UX (including routing it to a second device such as a **tablet** while keeping the computer's 3D world canvas uncluttered).

---

## 4. Human-Centric Informatics, Natural Person Cosmos & Decentralised Realms (`v0.0.3.5`)

**Core Principle — Human-Centric Informatics (Strictly Oriented to the Natural Person):**
- Use **human-centric informatics** (distinct from extractive "human-centred" data-harvesting paradigms that model a person in order to consume their data).
- Always distinguish the **natural person** (the living human being) from a legal *person* (incorporated entity / *persona ficta*).
- Everything a **natural person** explores, discovers, bookmarks, or contributes to forms part of **their own personal knowledge graph and living world / cosmos** — held strictly in their personal sanctuary (`LocalFieldJournal` / local-private OPFS `.q42` vault, portable via W3C Solid Exit, never covertly harvested or consumed by third parties).

### 4.1 The Natural Person's Cosmos (`LocalFieldJournal` + Personal `.q42`)
- [ ] **Exploration → Natural-Person Knowledge Accumulation:** Visiting a place (Field Studio, Cotter, Talbingo, regional showgrounds, highway corridors), observing a species in the Field Guide, inspecting a structure, or participating in a Community Grounds project records a private provenance entry owned solely by the **natural person** in their personal `.q42` cosmos (with full human agency to annotate, keep, share selectively, or forget).
- [ ] **Natural-Person Cosmos & Social Continuity:** The natural person's world view reflects what they have explored and chosen to keep — their visited map/timeline, discovered species, personal notes/reflections, saved realms, and trusted social/community links — growing organically as they travel through the living world.

### 4.2 Decentralised Realms, `civics.au` Sub-Domain & Semantic Bookmarks in Chora
Demonstrate the genuinely decentralised architecture of Webizen & Chora — separating the shared foundational world from independently governed, ontologically defined Realms and Manifolds:
- [ ] **Foundational World (`webizen.au`):** Serves as the shared open empirical realm (Australian geography, rivers, roads, showgrounds, biosphere, and main living-world demo under `manifold:CivicEmpirical`).
- [x] **Dedicated `civics.au` Sub-Domain Realm (`dev.civics.au` / `grounds.civics.au`):** Authored and sealed `production/civics-au/community-grounds-realm.{json,n3,q42}` (`1,066` quins, `27` regional showgrounds/hubs, `14` upgradeable Community Grounds modules including the communal hearth *"sharing the fire"*, `54` localized jobs-board tasks, cooperative funding ledgers, ABS/regional demographic hooks, and Semantic Bookmark / `ManifoldGatePolicy` header).
- [ ] **Ontologically Defined Construct / Realm / Manifold Attributes & Admission Gates:** Bind admission, participation, and governance rules directly to any Construct, Realm, or Manifold via `.q42` / N3Logic / SHACL + `ManifoldGatePolicy` (evaluated locally before GPU/asset admission), supporting diverse real-world requirements:
  - **Licensing & Agreement Instruments:** Commercial/creative licensing (e.g., licensed story realms), Permissive Commons terms, or explicit bilateral/multilateral **Agreement Instruments**.
  - **Cultural & Tribal Protocols:** Initiation, custodianship, or cultural observance requirements defined by an Indigenous mob or community realm.
  - **Age & Capacity Gates:** e.g., `18+` age-gated spaces or guardian-mediated access (`GuardianshipProposal`).
  - **Electorate & Residency Proofs for Local Democracy:** Verifiable proof that a natural person lives in a specific electorate to participate in local civics / democratic engagement with their local Member of Parliament (preventing external/foreign interference while preserving privacy via zero-identifier commitments).
  - **Organisational & Community Roles:** Verifiable credentials proving a natural person holds a specific role with a particular organisation, cooperative, or civic body.
- [ ] **Semantic Bookmarks, Semantic Instruments & Layer Switcher in Chora:**
  - [ ] Support **Semantic Bookmarks** (beyond plain URLs — structured `.q42` / N3 records linking a Realm/Construct/Manifold together with its associated **Semantic Instruments**, **Agreement Instruments**, and credential/protocol bindings inside the natural person's sanctuary).
  - [ ] Provide a **Realm Layer Switcher** in Chora / Webizen allowing the natural person to toggle semantically bookmarked realms ON/OFF as live composable layers over the foundational world (e.g., activating the `civics.au` Community Grounds realm layer directly over the real-world showgrounds in `webizen.au`), with strict epistemic and credential isolation (`BifurcationContext64` + `ManifoldGatePolicy`).

## 5. Webizen Plenum Runtime Closeout (`v0.0.4.0` — Phases B–F Live Wiring)

- [ ] **Commit & finalize active `webizen-world-host` Phase B edits (`play.rs`, `hmc_zone_loader.rs`, `instances.rs`, `ocs_frames.rs`, `proximity_scheduler.rs`):** Finish stripping hardcoded species IDs/fallback hashes and wire `CompiledActorProgramCache` + `WorldEventBus` + `EontAffordanceIndex` into the live tick loop.
- [ ] **Phase C GPU Pipeline:** Wire `PlenumQualityGovernor`, `MeshSlabArenaGpu`, `IndirectCullPipelineGpu`, `GpuJointMotorPair` dual-quaternion skinning, and depth-writing `plenum_holo_raymarch.wgsl` into live render passes; remove `culled-sentinel-*` and `10_000` cap.
- [ ] **Phase E Live Wiring:** Connect `FiduciarySafetySupervisor` (`plenum_safety.rs`) into the live render/audio/input loop (`PhotosensitiveEnvelope <= 3 Hz`, `AcousticSPLCap`, single-key `pulse::SafeExit <= 400 ms` to `wellfair:DefaultCalmClearing`, pre-GPU `ManifoldGate`).
- [ ] **Phase F Live Wiring:** Connect `plenum_choreography.rs` (3 Observer Modalities, Attention/Proxemics solver, `InspectStructure` `.10d` explode, pedagogical auras) into interactive story beats.
- [ ] **Full WASM Rebuild & Receipt Check:** Rebuild `site/pkg/native-world/webizen_world_bg.wasm` (`< 32 MiB`), verify `receipt.py`, and run end-to-end headless + visual QA.

---

## 6. Mandatory Pre-Handover 3D Browser Defect Audit & Fix Gate
- [ ] **Run full Antigravity browser 3D defect audit AFTER updates are built (prior to handover):** Systematically navigate `https://webizen.au/` (Field Studio, Cotter, Talbingo, Driving Mode, Dashboard Phone, World Map/Timeline, and the activated `civics.au` Community Grounds realm overlay), inspect all angles for visual/terrain/water/foliage/animation/UI/404 defects, fix every defect found, and re-verify in-browser before final handover.

## 7. Companion & Asset Quality Backlog (Future / Optional)
- [ ] **Buddy `SKL2` / `MRP1` Hero Upgrade:** 4-paw `terrain_plant` IK, gaze tracking, `BuddyHerdingCrouch` & `BuddyGoldenHourSmile` morphs, and riding animations inside the Peugeot 306 Cabriolet / wagons.
- [ ] **Colab Profile B (83 GB High-RAM CPU):** Optional national ALA / BioPortal / GIS `.q42` + `.qar` ontology shard compilation.
- [ ] **Additional User Observations (Add Below as You Explore `webizen.au`):**
  - _(Ready for your next notes...)_

---

## 8. Cross-Thread Handoff — Browser / Chora Dev Thread (`c51f0dea-b092-46d6-9369-3429262745d3`)

All browser-chrome, sanctuary, and Realm-mounting work below is owned by the browser dev thread ([c51f0dea-b092-46d6-9369-3429262745d3](conversation://c51f0dea-b092-46d6-9369-3429262745d3)) so there is zero overlap with `webizen-website` world/asset/GIS/weather development:

1. **Semantic Bookmarks & Sanctuary Persistence (Human-Centric Informatics):**
   - Implement **Semantic Bookmarks** stored in the **natural person's** personal sanctuary (`LocalFieldJournal` / local-private OPFS `.q42`, portable via W3C Solid Exit — strictly human-centric informatics, never extractive data harvesting, and explicitly distinguishing natural person from legal *person* / *persona ficta*).
   - A Semantic Bookmark binds a Construct / Realm / Manifold URI (`qualia://` or HTTPS `.hmc`/`.q42`) together with its **Semantic Instruments**, **Agreement Instruments**, and protocol/credential proofs.
2. **Composable Realm Layer Switcher in Chora:**
   - Enable the natural person to toggle semantically bookmarked Realms ON/OFF as live composable layers over the foundational `webizen.au` world (first reference overlay: the `civics.au` sub-domain Community Grounds gameplay Realm Pack; also supporting local Indigenous mob/community realms and licensed commercial story realms).
   - Isolate each Realm layer via `BifurcationContext64` so governance rules, fictional lore, and commercial terms never pollute `manifold:CivicEmpirical` or other realms.
3. **Ontologically Defined Construct / Manifold Admission Gates (`ManifoldGatePolicy`):**
   - Evaluate `.q42` / N3Logic / SHACL admission requirements locally before GPU/asset admission (pre-GPU zero-leakage gate): licensing & agreement instruments, cultural/tribal initiation & protocols, age/capacity gates (`18+`), electorate/residency proofs for local MP democracy (preventing external interference without exposing identity), and organisational/community role credentials.
4. **Natural-Person Cosmos View:**
   - Surface the natural person's accumulated personal knowledge graph (places explored, species observed in Field Guide, realms bookmarked, Community Grounds contributions, personal notes) as their living personal cosmos.
5. **Host Fiduciary Safety Supervisor Chrome Integration:**
   - Wire global `pulse::SafeExit` (`<= 400 ms` -> `wellfair:DefaultCalmClearing`), `PhotosensitiveEnvelope` (`<= 3.0 Hz` clamp for storm lightning), and `AcousticSPLCap` (`<= -6.0 dBFS` + `-12 dB` narrator ducking) above world scripts, reusing `webizen-world-host/src/runtime/plenum_safety.rs`.
6. **Chora Data UI/UX Takeover & Multi-Device Companion Surface (Computer + Tablet):**
   - Intercept structured `webizen:inspect-dataset` events (botany/species sheets, cooperative asset funding/provenance ledgers, place demographics & public statistics, Semantic Bookmarks, Realm Layer Switcher) so Chora can take over data presentation outside the 3D app viewport — enabling a natural person to run the 3D world on their **computer** while browsing/interacting with datasets and cooperative funding on their **tablet** via Chora.
