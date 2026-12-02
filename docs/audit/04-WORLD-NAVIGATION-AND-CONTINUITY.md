# Audit 04 — Why It Is Not Set Up Like a Navigable World (Spatial Compression, Disjoint Coordinate Frames & Competing UIs)

**Related Master Issues:** `NAV-01`, `NAV-02`, `NAV-03`, `NAV-04`  
**Primary Files:**
- `site/world/living-world.vibe`
- `site/index.html`
- `site/cotter/index.html`
- `site/world/drive-atlas.js`
- `native/world-host/src/runtime/ui.rs`
- `native/world-host/src/runtime/play.rs`
- `native/world-host/src/runtime/macros.rs`
- `native/world-host/src/runtime/locomotion.rs`
- `native/world-host/src/runtime/instruments/species.rs`
- `native/world-host/src/runtime/ocs_frames.rs`
- `production/terrain-v2/terrain-manifest.json`
- `production/cotter-drive/region.json`

---

## 1. Symptom Observed by the User

1. **"It's not set up like a 'world' that can be navigated presently"**:
   - All 7 core "Places" (`Field studio`, `River view`, `Canopy walk`, `Commons`, `Synth atelier`, `Earth and sky`, `Living systems`) are clustered inside a **35-metre radius** of the campsite clearing (`(-22, 28)` to `(17, -37)`), even though the catchment terrain (`catchment-600m-lod0`) spans `600 m x 600 m` (`[-300, 300]`) with distinct geomorphic zones (wet-sclerophyll gully at `[-160, -116]`, northern granite ridge at `[165, -265]`, eastern coastal headland at `[255, 80]`, kangaroo meadow at `[86, 30]`).
   - Worse, when you click one of those 7 places in the left panel while in default `Observe` mode, **`macros::travel_with_place` slides the car, camper, and seated operator across the dirt to that spot**, rather than moving *you* (the observer/avatar) to a distinct landmark in the world!
2. **Three Competing, Unsynchronized Navigation Menus**:
   - The top HUD bar has a **`Places`** button (`#native-tour-toggle`), a **`Drive map`** button (`#drive-atlas-open`), and a **`Show panel`** button (`#native-panel-toggle`) which opens a side drawer containing another **`Places`** list (`#native-place-list`).
   - All three lists show **different destinations with different names, different coordinates, and different behaviors**!
3. **Fractured Scenes & Hard Browser Page Reloads (`/cotter/`)**:
   - Clicking **Cotter River**, **Mount Stromlo**, or **Tidbinbilla** in the Drive Map does not let you drive or travel there in the world; it triggers `window.location.assign("./cotter/?stop=...")`, doing a full browser page reload into `site/cotter/index.html`.
   - `/cotter/` has `data-ewm-streaming="0"` (disabling the Q42 knowledge graph, disabling the 30-species biosphere, and disabling the Field Guide), has no car or camper meshes in its `scene.json`, and uses a completely different coordinate system (`spawn = [1524.2, 461.8]`, `y = 134.4 m`).
4. **No Physical World Boundaries, Trails, Wayfinding, or Collision**:
   - In `Walk` mode (`2`), you can walk straight through the solid car, camper, trees, and rocks (zero object collision), there are no visible footpaths or waymarkers connecting the places in the main catchment, and if you walk past `±300 m` you walk off the edge of the `catchment-600m-lod0` terrain mesh into empty sky.
5. **Empty "Fly to Orbit" / Cosmic Scale Regimes**:
   - Selecting `Earth & Solar Orbit` (`earth-solar-orbit`) or flying above `10 km` transitions `OcsFrameTree` (`ocs_frames.rs`) from `LocalEnu` to `PlanetaryWgs84` / `HeliocentricIcrf` and turns the sky background dark blue (`sky_preset = 0`), but **renders zero planetary or celestial geometry**. At `y = 12,500,000 m`, the 600 m terrain patch disappears into a single sub-pixel point, leaving the user staring at a completely blank screen.

---

## 2. Root Cause Analysis (With Exact Line Numbers)

### Root Cause NAV-01: 7 World Places Crammed Into a 35 m Radius + `travel_with_place` Dragging the Campsite

Look at `site/world/living-world.vibe` (lines 107–117):

```vibe
// site/world/living-world.vibe:107-117
places: [
  { id: "field-studio", label: "Field studio",    chapter: "overview",    target: [-21.0,  5.74,  28.0], yaw:  0.503, pitch: 0.168, zoom: 21.84 },
  { id: "river",        label: "River view",      chapter: "world",       target: [  0.0,  2.20,  16.0], yaw:  0.18,  pitch: 0.20,  zoom: 26.0  },
  { id: "canopy",       label: "Canopy walk",     chapter: "architecture",target: [-20.0, 14.00, -16.0], yaw:  0.88,  pitch: 0.12,  zoom: 30.0  },
  { id: "commons",      label: "Commons",         chapter: "human",       target: [-17.0,  4.80,   6.0], yaw: -0.52,  pitch: 0.20,  zoom: 22.0  },
  { id: "atelier",      label: "Synth atelier",   chapter: "create",      target: [ 20.0,  6.50,  -7.0], yaw: -1.15,  pitch: 0.22,  zoom: 25.0  },
  { id: "observatory",  label: "Earth and sky",   chapter: "verification",target: [-15.0, 18.00, -32.0], yaw:  0.42,  pitch: 0.42,  zoom: 46.0  },
  { id: "biology",      label: "Living systems",  chapter: "biology",     target: [ 17.0,  5.50, -37.0], yaw: -0.78,  pitch: 0.24,  zoom: 24.0  }
]
```

And look at what happens when the user clicks one of these places (`native/world-host/src/runtime/play.rs`, `sync_place_travel`, lines 1134–1149, and `macros.rs`, `travel_with_place`, lines 407–424):

```rust
// native/world-host/src/runtime/macros.rs:407-424
pub fn travel_with_place(&mut self, id: &str, target: [f32; 3], reduced: bool) {
    let dest = if id == "field-studio" {
        [0.0, 0.0, 0.0]
    } else {
        [
            ((target[0] - self.focus[0]) * 0.62).clamp(-26.0, 26.0),
            0.0,
            ((target[2] - self.focus[2]) * 0.62).clamp(-26.0, 26.0),
        ]
    };
    // ... sets self.travel_goal = dest;
}
```

**Why this breaks world navigation:**
1. All 7 places are within a `40 m x 65 m` box around the origin (`x in [-21, 20]`, `z in [-37, 28]`), leaving the remaining `98%` of the `600 m x 600 m` catchment (`[-300, 300]`) completely unused by the place graph!
2. When `w.play_mode` is active and the user clicks a place (e.g., `River view` at `[0, 2.2, 16]`), `travel_with_place` sets `travel_goal` to `62%` of the vector from `field-studio` to `target`, which **slides the car and operator (or the entire hitched campsite) across the grass toward the creek**! A campsite should stay pitched at the campsite clearing unless the user is actively driving the vehicle.

---

### Root Cause NAV-02: Three Competing Navigation UIs With Different Places & Coordinates

Compare the three separate "Place" lists currently rendered in the DOM:

| UI Surface | DOM Trigger / Container | Source of Truth | Listed Places & Coordinates | Behavior on Click |
| :--- | :--- | :--- | :--- | :--- |
| **1. Side Panel "Places"** | `#native-panel-toggle` ("Show panel") $\to$ `#native-place-list` | `site/world/living-world.vibe` (`places`, lines 107–117) & `ui.rs:583` | 7 items: `Field studio` `[-21, 5.7, 28]`, `River view` `[0, 2.2, 16]`, `Canopy walk` `[-20, 14, -16]`, `Commons` `[-17, 4.8, 6]`, `Synth atelier` `[20, 6.5, -7]`, `Earth and sky` `[-15, 18, -32]`, `Living systems` `[17, 5.5, -37]` | Calls `select_place(&mut w, id)`: orbits camera + slides `camp_rig` via `travel_with_place` + changes narrative chapter. |
| **2. Top HUD "Places" Drawer** | `#native-tour-toggle` ("Places") $\to$ `#native-tour-drawer` | `instruments/species.rs` (`ECOLOGICAL_TOUR_STOPS`, lines 1235–1326) & `ui.rs:424` | 6 items: `Campsite Clearing` `[-22, 5.5, 28]`, `River Red Gum & Platypus Creek` `[16.8, 2.2, 18.3]`, `Mountain Ash Canopy` `[-67.4, 14.5, -60.1]`, `Rhizosphere X-Ray` `[6.7, 2.5, -19.9]`, `Kangaroo Meadow` `[86.1, 13.8, 30.7]`, `Earth & Solar Orbit` `[0, 12500000, 0]` | Calls `activate_ecological_tour_stop(&mut w, stop_id)` (`ui.rs:286`): switches `MovementMode` (`observe`/`walk`/`fly`), teleports `LocomotionCore`, optionally activates Rhizosphere X-Ray. |
| **3. Top HUD "Drive map" Modal** | `#drive-atlas-open` ("Drive map") $\to$ `#drive-atlas` | `site/index.html` (lines 142–188) & `site/world/drive-atlas.js` | 8 items: `1. Campsite Field Studio` `[-22, 2.85, 28]`, `2. Woodland Park` `[105, 2.75, 18]`, `3. Corridor Rest` `[230, 2.55, -8]`, `4. Community Grounds` `[354, 2.1, -24]`, `5. Cotter River Reserve` (`/cotter/?stop=cotter`), `6. Mount Stromlo Observatory` (`/cotter/?stop=stromlo`), `7. Tidbinbilla Sanctuary` (`/cotter/?stop=tidbinbilla`), `8. Deep Space CDSCC` (`/cotter/?stop=deep-space`) | Stops 1–4 dispatch `webizen:corridor-stop` (`teleport_to_corridor_stop` in `play.rs:1066`, using `corridor_height_at` `y = 2.1–2.85 m`!). Stops 5–8 trigger `window.location.assign("./cotter/?stop=...")`! |

Look at the contradictions across these three menus:
- Both button #1 and button #2 are literally titled **"Places"**, yet they open completely different menus with different locations!
- In menu #3 (`Drive map`), stops 2, 3, and 4 (`Woodland Park` at `x = 105`, `Corridor Rest` at `x = 230`, `Community Grounds` at `x = 354`) use the `vehicle.rs` synthetic corridor heights (`y = 2.75 m`, `2.55 m`, `2.10 m`), whereas the actual 600 m catchment terrain (`catchment_height_at`) at `[105, 18]` is at **`y = 14.8 m`** (so teleporting to `Woodland Park` buries you **12 metres underground**!), and `[354, -24]` is **54 metres outside the `±300 m` terrain mesh**!

---

### Root Cause NAV-03: `/cotter/` Is a Disconnected Non-Streaming Page With Incompatible Coordinates

Look at `site/cotter/index.html` (lines 38–46) and `production/cotter-drive/region.json` (lines 1–23):
- `site/cotter/index.html` mounts `#native-world` with:
  - `data-scene="/production/cotter-drive/scene.json"`
  - `data-drive-region="/production/cotter-drive/region.json"`
  - `data-ewm-streaming="0"`
- Because `data-ewm-streaming="0"` is set:
  - `boot.rs` skips `stream::load_first_paint` and skips `stream::spawn_catchment_streaming_loop`.
  - None of the 30 `/intenteco/` species, Q42 species cards, Rhizosphere X-Ray layers, or spatial `.qac` calls are loaded.
  - Even worse, `production/cotter-drive/scene.json` contains **only 6 static meshes**: `cotter-terrain`, `cotter-road`, `cotter-river`, `cotter-field-studio-waymarker`, `cotter-yellow-box-woodland` (22 trees total!), and `cotter-campground-camp-shelter`.
  - **Neither the VW Passat B7 (`car-passat-b7--*`), nor the Jayco Camper (`vintage-windup-camper--*`), nor the human operator is in `production/cotter-drive/scene.json`!**
- And its coordinate frame (`spawn = [1524.23, 461.83]`, `y = 134.4 m`, terrain grid `[-1650..2574, -1350..1218]`) has no spatial transform or portal connecting it to the main `[-300..300]` catchment scene.

---

### Root Cause NAV-04: Flying to Orbit (`OcsFrameTree` Above 10 km) Renders a Blank Screen

Look at `ECOLOGICAL_TOUR_STOPS[5]` (`"earth-solar-orbit"`, `instruments/species.rs:1311–1325`):
```rust
EcologicalTourStop {
    id: "earth-solar-orbit",
    title: "Earth & Solar Orbit",
    zone_label: "Fly · OcsFrameTree",
    target: [0.0, 12_500_000.0, 0.0],
    yaw: 0.65,
    pitch: 0.42,
    zoom: 18.0,
    movement_mode: "fly",
    activate_rhizosphere: false,
    ocs_regime: "HeliocentricIcrf",
    altitude_m: Some(12_500_000.0),
    focus_species_slug: None,
    summary_en_au: "Orbital altitude in OcsFrameTree (Earth WGS84 / JPL 399 to Sun ICRF J2000) with starfield cue.",
}
```
When the user clicks **Earth & Solar Orbit** in the Places drawer (or flies up in `Fly` mode above `10,000 m`):
1. `ui::activate_ecological_tour_stop` (`ui.rs:286–340`) teleports `LocomotionCore.pos` and `w.goal.target` to `[0.0, 12_500_000.0, 0.0]` (`12,500 km` straight up along `+Y`).
2. At `y = 12,500,000 m`, the camera is `12,500 km` away from the `600 m x 600 m` terrain mesh at `y = 0..59 m` (which is also clipped by the camera far plane or shrinks to `< 0.001` pixels).
3. `resolve_atmosphere_for_altitude` sets `sky_preset = 0` and `clear_color = [0.02, 0.03, 0.07, 1.0]`.
4. Because **no planetary globe mesh (Earth WGS84 sphere/ellipsoid), atmosphere rim, Moon, or Sun mesh is loaded in `w.scene.assets`**, the entire viewport turns into a solid dark navy-blue rectangle with nothing visible at all!

---

## 3. Concrete Fix Instructions for Grok

### Step 1: Anchor All Places & Corridor Stops to Actual Geomorphic Landmarks on the 600 m Catchment Terrain
1. Look at `production/terrain-v2/terrain-manifest.json` (`landmarks_m`, lines 45–106), which already defines the true geomorphic landmarks of the 600 m catchment and their exact heights on `catchment-600m-lod0.10d`:
   - `campsite-field-studio`: `[-22.0, 4.4909, 28.0]`
   - `river-view` (Platypus Creek & Footbridge): `[0.0, 2.3569, 16.0]` (and `[16.8, 2.20, 18.3]`)
   - `commons` (Alluvial Terrace Commons): `[-17.0, 2.6889, 6.0]`
   - `atelier` (Box-Gum Woodland Slope): `[48.0, 8.45, -18.0]` (move out of the campsite shadow to the eastern woodland bench)
   - `canopy` (Wet-Sclerophyll Mountain Ash Gully): `[-110.0, 11.2, -88.0]` (or `[-67.4, 14.5, -60.1]`, where `eucalyptus-regnans`, `dicksonia-antarctica`, and `phascolarctos-cinereus` actually live!)
   - `biology` (Kangaroo Meadow & Rhizosphere Guild): `[86.1, 13.8, 30.7]` (where `macropus-giganteus` and box-gum flora are placed!)
   - `observatory` (North Granite Ridge Lookout): `[165.0, 39.4375, -265.0]` (or East Headland `[255.0, 49.4312, 80.0]`, giving a panoramic view across the entire valley and sky!)
2. Update `places` in `site/world/living-world.vibe` (lines 107–117) and recompile `production/lush-woodland/scene.q42` so the 7 Places span the actual geomorphic zones of the 600 m catchment instead of being clustered within 30 m of the tent.
3. In `native/world-host/src/runtime/play.rs` (`sync_place_travel`, lines 1134–1149):
   - **Remove `w.macros.travel_with_place(&w.place, place.target, w.reduced)` when clicking a place!** Clicking a place in `Places` should move the **observer camera / playable character** to that landmark while leaving the campsite pitched at `(-22, 28)` (unless the user is in `DriveVehicle` mode and drives the car there).
4. In `native/world-host/src/runtime/vehicle.rs` (`CORRIDOR_STOPS`, lines 72–112) and `site/world/drive-atlas.js`:
   - Re-anchor the local catchment drive stops (`field-studio`, `woodland-park`, `corridor-rest`, `community-grounds`) inside the `[-260, 260]` bounds of the 600 m catchment using `locomotion::catchment_height_at(x, z)` for their `y` elevation so teleporting or driving to `Woodland Park` (`[86.0, 13.8, 30.0]`), `Corridor Rest` (`[-110.0, 11.2, -88.0]`), or `Community Grounds` (`[165.0, 39.4, -265.0]`) places the vehicle **on the actual terrain surface** instead of 12 m underground or 54 m off the mesh!

### Step 2: Consolidate the Three Competing Place / Tour / Drive Map Menus
1. In `site/index.html` and `native/world-host/src/runtime/ui.rs`:
   - Merge the top HUD **`Places`** drawer (`ECOLOGICAL_TOUR_STOPS`) and the side panel **`Places`** list (`#native-place-list`) into a single unified **World Places & Ecological Stops** registry so clicking a place from either the top HUD pill or the side panel selects the exact same landmark, updates the chapter narrative, and synchronizes active state (`aria-current="true"`).
   - Keep **`Drive map`** (`#drive-atlas`) specifically for **Vehicle Fast-Travel & Regional Corridor Stops**, and ensure its local stops (`1–4`) share the exact same coordinates and surface heights as the unified Place registry.

### Step 3: Make `/cotter/` a Complete Drivable Experience (and Connect It Cleanly to `/`)
1. In `production/cotter-drive/scene.json`:
   - Add the 14 `car-passat-b7--*` assets (and `vintage-windup-camper--*` trailer assets + `field-studio-operator-*` driver avatar) from `production/lush-woodland/scene.json` so that on `/cotter/`, the player's 3D Passat B7 and camper trailer actually exist in the scene and drive along `cotter-road` using the `VehicleRig` transform binding from **Audit 01**!
2. On the main catchment scene (`/`), add a drivable track/road ribbon mesh (or waymarkers connecting the 4 catchment stops to a "Cotter Corridor Gate" at the edge of the catchment) so the user has a visible road to drive on in `/` and a natural spatial transition to Cotter Reserve.

### Step 4: Fix `earth-solar-orbit` & High-Altitude `Fly` Mode So It Never Shows a Blank Void
1. In `native/world-host/src/runtime/instruments/species.rs` (`ECOLOGICAL_TOUR_STOPS`, line 1311) and `locomotion.rs`:
   - Until a dedicated planetary WGS84 Earth globe `.10d` mesh is added to `w.scene.assets`, do **not** teleport the camera target to `y = 12,500,000 m` where the 600 m catchment terrain is invisible (`< 0.001 px`).
   - Either:
     - **(Option A — Recommended)**: Add a procedural or `.10d` WGS84 Earth globe + atmosphere shell asset that scales/rebases via `ocs_frames::rebase_to_camera_f32` whenever `ScaleRegime != ScaleRegime::LocalEnu` (`altitude_m >= 10,000.0`), **OR**
     - **(Option B — High-Altitude Catchment Overlook)**: Set the `earth-solar-orbit` / `observatory` tour stop camera to a high-altitude regional overlook (`y = 420.0 m`, `pitch = 0.65`, `zoom = 180.0`) with the starfield/dusk atmosphere active so the entire 600 m catchment, meandering river, mountain ridges, and starfield are simultaneously visible in the viewport while the HUD displays the live `OcsFrameTree` (`LocalEnu -> PlanetaryWgs84 -> HeliocentricIcrf`) telemetry!
