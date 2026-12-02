# Webizen Open-World Host ↔ UI Bridge Contract (`OW-00`)

> **Frozen Contract Version:** `2026-12-02.1`
> All Rust WASM modules (`native/world-host`) and browser UI modules (`site/world/*.js`) communicate exclusively through the `window` globals and `CustomEvent` names documented below. Existing `webizen:*` events are preserved backward-compatibly.

---

## 1. Read-Only Window Telemetry Mirrors (Owned by `world-host` / Boot Telemetry)

### `window.__webizenBootPhases` (`OW-01`)
```ts
interface WebizenBootPhases {
  startedMs: number;
  selectedBackend: "webgpu" | "webgl2" | "fallback";
  webgpuProbeMs: number | null;
  webgpuFallbackReason: string | null;
  firstFrameMs: number | null;
  phases: Array<{ name: string; ms: number; note?: string }>;
}
```

### `window.__webizenVehicleState` (Extended from existing `play.rs` / `drive-atlas.js`)
```ts
interface WebizenVehicleState {
  // Existing fields (preserved)
  x: number;                    // ENU East meters
  z: number;                    // ENU North/South meters (world Z)
  y: number;                    // Elevation meters
  heading_rad: number;
  speed_kmh: number;
  gear: string;                 // "P" | "R" | "N" | "D1".."D6"
  surface: "bitumen" | "gravel" | "grass" | "silt" | "creek_bank";
  driving: boolean;
  hitched: boolean;
  headlights: boolean;
  camera_mode: "ChaseFollow" | "WideTowChase" | "BonnetHood" | "CockpitDriver";

  // Extended multi-rig, towing & camp deployment fields (OW-04)
  rig_id: string;               // e.g. "passat-b7-jayco", "campervan-hiace", "4wd-caravan"
  rig_class: "solo-car" | "car-camper-trailer" | "campervan" | "4wd-caravan" | "4wd-rooftop-tent";
  trailer_present: boolean;
  trailer_x: number | null;
  trailer_z: number | null;
  trailer_heading_rad: number | null;
  articulation_deg: number;     // signed hitch angle; |angle| > 55 triggers jackknife warning
  jackknife_warning: boolean;
  rear_mirror_occluded: boolean;
  grade_percent: number;
  coolant_temp_c: number;
  oil_temp_c: number;
  thermal_warning: boolean;
  camp_deployed: boolean;
  solar_watts: number;
  battery_pct: number;
  water_pct: number;
  active_tile_id: string | null;
  floating_origin_enu: [number, number];
}
```

---

## 2. Preserved Existing `CustomEvent`s (Do Not Break)

| Event Name | Direction | Detail Payload |
| --- | --- | --- |
| `webizen:drive-toggle` | UI → Host | `{ source?: string, force?: boolean }` |
| `webizen:hitch-toggle` | UI → Host | `{ source?: string }` |
| `webizen:headlights-toggle` | UI → Host | `{ source?: string }` |
| `webizen:drive-camera-toggle` | UI → Host | `{ mode?: "ChaseFollow" \| "WideTowChase" \| "BonnetHood" \| "CockpitDriver" }` |
| `webizen:pedal-input` | UI → Host | `{ throttle?: number, brake?: number, steer?: number, handbrake?: boolean }` |
| `webizen:time-of-day` | UI ↔ Host | `{ preset: "dawn" \| "morning" \| "midday" \| "golden" \| "dusk" \| "night", hour?: number }` |
| `webizen:tour-stop` | UI → Host | `{ id: string }` |
| `webizen:species-discovered` | Host → UI | `{ taxon_id: string, scientific_name: string, common_name: string }` |

---

## 3. New Open-World, Towing, Geospatial & Multi-Pack `CustomEvent`s

| Event Name | Direction | Detail Payload |
| --- | --- | --- |
| `webizen:rig-select` | UI → Host | `{ rig_id: string, spawn_id?: string }` |
| `webizen:camp-deploy-toggle` | UI ↔ Host | `{ deployed?: boolean, bay_id?: string \| null, blocked_reason?: string \| null }` |
| `webizen:vehicle-recover` | UI → Host | `{ reason?: "upright" \| "road-reset" }` (`R` key) |
| `webizen:vehicle-horn` | UI → Host | `{ active: boolean }` (`G` key) |
| `webizen:waypoint-set` | UI ↔ Host | `{ id?: string, label: string, enu: [number, number], route_enu?: Array<[number, number]>, distance_m?: number } \| { clear: true }` |
| `webizen:map-toggle` | UI ↔ Host | `{ open: boolean }` (`M` key) |
| `webizen:fast-travel` | UI → Host | `{ spawn_id: string, keep_rig?: boolean }` |
| `webizen:layer-toggle` | UI ↔ Host | `{ layer_id: string, enabled: boolean, consented: boolean, opacity?: number, drape_3d?: boolean }` |
| `webizen:geo-pins-updated` | UI → UI/Host | `{ layer_id: string, pins: Array<{ id: string, title: string, category: string, enu: [number, number], iri?: string, summary?: string }> }` |
| `webizen:pack-select` | UI ↔ Host | `{ pack_id: string }` (`P` Pack Switcher: `civics-welfare`, `qualiadb-showcase`, `ecopunk-biosphere`, `free-roam`, or custom) |
| `webizen:role-select` | UI ↔ Host | `{ pack_id: string, role_id: string, perspective: string, rig_id?: string, life_chapter?: object }` |
| `webizen:decision-propose` | UI → Host | `{ pack_id: string, scenario_id: string, node_id: string, choice_id: string, action_iri: string }` |
| `webizen:decision-receipt` | Host → UI | `{ seq: number, pack_id: string, scenario_id: string, choice_id: string, verdict: "accepted" \| "held" \| "refused", logic_gates: string[], why: string, effects: Array<object>, ledgers: object }` |
| `webizen:activity-state` | Host → UI | `{ pack_id: string, active_scenario?: string, objective?: string, distance_m?: number, station_id?: string, toast?: string }` |
| `webizen:scanner-toggle` | UI ↔ Host | `{ active: boolean, target_taxon?: string \| null }` (`B` key) |
| `webizen:journal-toggle` | UI ↔ Host | `{ open: boolean }` (`J` key) |
| `webizen:journal-update` | Host → UI | `{ discovered_places: string[], scanned_species: string[], completed_scenarios: string[], event_count: number }` |
| `webizen:audio-toggle` | UI ↔ Host | `{ enabled: boolean, volume?: number }` (always muted until explicit user gesture) |

---

## 4. Keybinding Registry (Non-Conflicting)

| Key | Action | Context |
| --- | --- | --- |
| `W A S D` / Arrows | Walk / Drive (Throttle, Brake/Reverse, Steer) | World |
| `F` | Enter / Exit nearest vehicle | World |
| `H` | Hitch / Unhitch camper-trailer or caravan | Driving or near hitch |
| `K` | Deploy / Pack Camp (awning/pop-top/solar/stabilisers) | Parked (`< 1 km/h`) |
| `C` | Cycle camera (`ChaseFollow` → `WideTowChase` → `BonnetHood` → `CockpitDriver`) | Driving |
| `R` | Gentle upright / road recovery | Driving |
| `G` | Polite horn | Driving |
| `L` | Headlights & camp lanterns | Driving / Camp |
| `T` | Cycle Time-of-Day (`Dawn` → `Day` → `Golden Hour` → `Dusk` → `Night`) | World |
| `M` | Toggle Fullscreen Interactive Map (GPS routing, WMS & Geo-RDF layers) | Global |
| `P` | Toggle Semantic World Pack & Role Switcher (Civics / QualiaDB / Ecopunk) | Global |
| `J` | Toggle Local OPFS Field Journal & Decision Replay Ledger | Global |
| `B` | Toggle Binoculars / Ecological & Semantic Scanner | On-foot |
| `Esc` | Close active overlay / modal without losing world state | Global |
