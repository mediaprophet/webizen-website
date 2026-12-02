# Audit 01 — Why the Driving Mode Doesn't Really Exist (Phantom Physics vs. Frozen 3D Meshes)

**Related Master Issues:** `DRV-01`, `DRV-02`, `DRV-03`, `DRV-04`  
**Primary Files:**
- `native/world-host/src/runtime/vehicle.rs`
- `native/world-host/src/runtime/play.rs`
- `native/world-host/src/runtime/instances.rs`
- `native/world-host/src/runtime/macros.rs`
- `native/world-host/src/runtime/locomotion.rs`
- `native/world-host/src/runtime/drive_region.rs`
- `site/world/living-world.vibe`
- `data/ewm/camp-sequence.ttl`

---

## 1. Symptom Observed by the User

When the user switches to **Drive** mode (by clicking the **Drive** pill in the top HUD, pressing `3`, or pressing `F` near the vehicle) and presses `W` / `A` / `S` / `D`:
1. The HUD speedometer (`0 km/h · G1`), gear indicator, and camera move as if a vehicle is accelerating and steering.
2. **However, the 3D Volkswagen Passat B7 (`car-passat-b7--*`) and Jayco Wind-Up Camper (`vintage-windup-camper--*`) meshes never move an inch!** They remain permanently frozen at the campsite clearing `(-22, 28)`.
3. As soon as you press `W`, the camera drives *out* of the frozen car mesh into empty space, sinking **1.64 metres below the ground surface** because the vehicle physics engine uses a different terrain elevation function (`y = 2.85 m`) than the rendered 3D terrain mesh (`y = 4.4909 m`).
4. There is **no road mesh** in the main woodland catchment scene (`/`), so even the phantom camera is driving over grass, trees, and underground dirt along an invisible mathematical curve.

---

## 2. Root Cause Analysis (With Exact Line Numbers)

### Root Cause DRV-01: `VehicleRig` Never Updates GPU Mesh Instance Transforms

In `native/world-host/src/runtime/vehicle.rs`, `VehicleRig` (lines 483–1083) is a full 1,630-line pure-Rust rigid-body vehicle and articulated trailer simulation:
- It computes `chassis_pos: [f64; 3]`, `yaw_rad`, `pitch_rad`, `roll_rad`, 4-wheel suspension heights, wheel spin, steering angles, and articulated trailer pose (`TrailerState` with hitch ball constraint, jackknife damping, and `pack_progress`).
- It even provides `VehicleSnapshot::chassis_matrix_col_major(&self) -> [f32; 16]` (line 368) and `TrailerSnapshot::matrix_col_major(&self) -> [f32; 16]` (line 301).

**Look at what happens in the frame loop in `native/world-host/src/runtime/play.rs` (`start_ewm_state_loop`, lines 874–949):**

```rust
// native/world-host/src/runtime/play.rs:885-947
let (loco_snap, vehicle_snap, is_driving) = {
    let mut br = state.borrow_mut();
    // ...
    let v_snap = br.vehicle.step_with_terrain(
        vehicle_input,
        dt_s,
        reduced,
        |x, z| drive_terrain_sample(&drive_region, x, z),
    );
    br.locomotion.pos = v_snap.chassis_pos;
    br.locomotion.yaw_rad = v_snap.yaw_rad;
    (l_snap, v_snap, driving)
};
// ...
if let Ok(mut w) = world_for_loop.try_borrow_mut() {
    if is_driving {
        apply_vehicle_camera(&mut w, &vehicle_snap);
    }
    w.receipt["locomotion"] = locomotion::snapshot_to_json(&loco_snap);
    w.receipt["vehicle"] = vehicle::snapshot_to_json(&vehicle_snap);
}
```

And look at `apply_vehicle_camera` in `native/world-host/src/runtime/play.rs` (lines 727–760):
- It computes a chase/hood/interior camera eye and look-at target from `snap.chassis_pos` and calls `let _ = super::set_camera(w);`.
- **It NEVER updates the instance transforms of `car-passat-b7--*` or `vintage-windup-camper--*` in `w.portal`, and NEVER calls `rebind(w)`!**

Now look at how GPU mesh instances are bound in `native/world-host/src/runtime/instances.rs` (`bind_parts`, lines 454–471):

```rust
// native/world-host/src/runtime/instances.rs:454-471
fn bind_parts<'a>(
    w: &World,
    ids: impl IntoIterator<Item = &'a str>,
    validate_all: bool,
) -> Result<Value, JsValue> {
    let mut groups = Vec::new();
    let mut summary = Vec::new();
    for id in ids {
        let Some(asset) = w.scene.assets.iter().find(|a| a.id == id) else {
            if validate_all {
                return Err(err(format!("Missing scene metadata for {id}")));
            }
            continue;
        };
        let rows = transforms(&w.macros, asset)?;
        summary.push(json!({"id":asset.id,"instances":rows.len() / 16}));
        groups.push(json!({"id":asset.id,"transforms":rows}));
    }
    let groups_js = js_sys::JSON::parse(&Value::Array(groups).to_string())?;
    let bound = w.portal.set_mesh_instance_groups(groups_js)?;
    Ok(json!({"groups":summary,"portal":js_json(bound)?}))
}
```

And look at `transforms(&w.macros, asset)` in `native/world-host/src/runtime/instances.rs` (lines 483–530):
- For every asset in `w.scene.assets`, it computes `base = compose(placement.translation, placement.rotation, placement.scale)` and multiplies it ONLY by `macros.overlay(&asset.id, &placement.id, base)`!
- **`instances.rs` has zero knowledge of `VehicleRig` (`vehicle.rs`)!**
- Moreover, in `src/runtime.rs` (lines 201–215), `rebind(&mut w)` is only called when `macros::tick(&mut w.macros, dt)` returns `true` (i.e., when a camp pack/unpack/hitch tween is actively running). When `DriveVehicle` mode is active, `rebind(&mut w)` is not even called!

---

### Root Cause DRV-02: `1.64 m` Vertical Heightfield Mismatch (`corridor_height_at` vs `catchment_height_at`)

When driving on the main page (`/`), `w.drive_region` is `None` (because `data-drive-region` is only set on `/cotter/index.html`).
Look at `drive_terrain_sample` in `native/world-host/src/runtime/play.rs` (lines 715–725):

```rust
// native/world-host/src/runtime/play.rs:715-725
fn drive_terrain_sample(
    region: &Option<Rc<drive_region::DriveRegion>>,
    x: f64,
    z: f64,
) -> (f64, [f64; 3], f64) {
    if let Some(r) = region.as_ref() {
        let h = r.height_at(x, z);
        let n = r.normal_at(x, z);
        let g = r.surface_grip(x, z);
        return (h, n, g);
    }
    (
        vehicle::corridor_height_at(x, z),
        vehicle::corridor_normal_at(x, z),
        1.0,
    )
}
```

Now compare `vehicle::corridor_height_at(-22.0, 28.0)` (`native/world-host/src/runtime/vehicle.rs`, lines 183–211) with `locomotion::catchment_height_at(-22.0, 28.0)` (`native/world-host/src/runtime/locomotion.rs`, lines 212–288) and `production/terrain-v2/terrain-manifest.json` (line 30):

| Function / Asset | Height `y` at Campsite `(-22.0, 28.0)` | Difference |
| :--- | :---: | :---: |
| `terrain-manifest.json` (`catchment-600m-lod0.10d`) | **`4.490922 m`** | Baseline rendered 3D terrain mesh |
| `production/lush-woodland/scene.json` (`ground_y`) | **`4.490922 m`** | Car & camper static placement height |
| `locomotion::catchment_height_at(-22.0, 28.0)` | **`4.490922 m`** | Used by `WalkExplore` mode |
| `vehicle::corridor_height_at(-22.0, 28.0)` | **`2.850000 m`** | **1.6409 m UNDERGROUND!** |

Because `vehicle::corridor_height_at` hardcodes:
```rust
// native/world-host/src/runtime/vehicle.rs:190-191
let camp_dist = ((x + 22.0).powi(2) + (z - 28.0).powi(2)).sqrt();
let camp_blend = (camp_dist / 16.0).clamp(0.0, 1.0);
// ...
base * camp_blend + 2.85 * (1.0 - camp_blend)
```
the entire vehicle simulation and its camera spawn at `y = 2.85 m` (+ `1.32 m` eye height = `4.17 m`), which is **below the rendered `4.4909 m` ground surface of the campsite clearing**!

---

### Root Cause DRV-03: Two Competing, Disconnected "Driving / Travel" Systems

The codebase contains two completely separate systems that both try to move the car/camper:

1. **System A — `macros.rs` (`Live` / `camp_rig` linear sliding in `ObserveOrbit`)**:
   - Defined in `site/world/living-world.vibe` (`camp_rig()`, lines 213–364) and `data/ewm/camp-sequence.ttl`, executed by `native/world-host/src/runtime/macros.rs`.
   - Groups meshes into `camper_body`, `camper_roof`, `solar`, `starlink`, `operator`, and `car` (`car-passat-b7*`).
   - Has a `steer_mode` (`macros.rs:427–468`) and `travel_with_place` (`macros.rs:407–424`) that adds a 2D linear translation offset `[travel_offset[0], 0.0, travel_offset[2]]` to either `unhitched_travel_groups: ["car", "operator"]` or `hitched_travel_groups: ["camper_body", "camper_roof", "solar", "starlink", "operator", "car"]`.
   - **Flaws in System A**:
     - It never rotates the car or camper (`rotation` is untouched, only `m[12] += dx; m[14] += dz;`). The car slides sideways and diagonally like a chess piece!
     - It has `dy = 0.0` hardcoded (`travel_offset[1] = 0.0`), so as soon as `travel_offset` moves away from the flat `(-22, 28)` clearing (`y = 4.4909 m`), the car and camper either float in the air over the creek (`y = 2.35 m`) or sink into the hills (`y = 14–59 m`)!
     - When `operator` is included in `unhitched_travel_groups`, the seated operator (and their desk/laptop!) slides across the ground outside the car at the camper offset `[-19.35, 4.49, 26.55]`.

2. **System B — `vehicle.rs` (`VehicleRig` in `DriveVehicle` mode)**:
   - Full 3D Ackermann steering, 4-wheel suspension, 6-speed gearbox, and articulated trailer physics.
   - Activated when pressing `3`, `F`, or clicking `Drive` in the top HUD.
   - **Flaws in System B**:
     - Completely disconnected from `instances.rs` (never moves the 3D car or trailer meshes).
     - Completely disconnected from `macros.rs` (does not read or update `macros.hitch_progress()`, `macros.pack_progress()`, or `macros.travel_offset`).

---

### Root Cause DRV-04: No Road Geometry in the Main Scene vs. Disconnected `/cotter/` Page

- In `vehicle.rs` (lines 72–112), `CORRIDOR_STOPS` defines 4 stops along a synthetic 400 m corridor:
  1. `field-studio` at `[-22.0, 2.85, 28.0]`
  2. `woodland-park` at `[105.0, 2.75, 18.0]`
  3. `corridor-rest` at `[230.0, 2.55, -8.0]`
  4. `community-grounds` at `[354.0, 2.10, -24.0]`
- However, in the main scene (`/`):
  - `catchment-600m-lod0.10d` (`production/terrain-v2/`) has **no road mesh or road texture** along `x = -22..354`.
  - Worse, `catchment-600m-lod0.10d` has bounds `[-300.0, 300.0]` (`terrain-manifest.json:8–11`), so `community-grounds` at `x = 354.0` is **54 metres off the edge of the terrain mesh**!
- Meanwhile, the actual authored road mesh (`cotter-road-81280d88542b.10d`) and `DriveRegion` heightfield (`cotter-height-0875c12b9118.f32`) are only loaded on `/cotter/` (`site/cotter/index.html`), where:
  - The car and camper `.10d` assets (`car-passat-b7--*`, `vintage-windup-camper--*`) **are not even included in `production/cotter-drive/scene.json`**! Look at `production/cotter-drive/scene.json`: it contains only 6 assets (`cotter-terrain`, `cotter-road`, `cotter-river`, `cotter-field-studio-waymarker`, `cotter-yellow-box-woodland`, `cotter-campground-camp-shelter`). There is **no car mesh** on `/cotter/` either!

---

## 3. Concrete Fix Instructions for Grok

### Step 1: Make `VehicleRig` Use the Actual Visual Terrain Heightfield (`locomotion::catchment_height_at` / `DriveRegion`)
1. In `native/world-host/src/runtime/play.rs` (`drive_terrain_sample`, lines 715–725):
   - When `region` is `Some(r)`, keep using `r.height_at(x, z)`, `r.normal_at(x, z)`, `r.surface_grip(x, z)`.
   - When `region` is `None` (the main `/` 600 m catchment scene), replace `vehicle::corridor_height_at(x, z)` and `vehicle::corridor_normal_at(x, z)` with `locomotion::catchment_height_at(x, z)` and a finite-difference surface normal computed from `locomotion::catchment_height_at`!
2. In `native/world-host/src/runtime/vehicle.rs`:
   - Update `FIELD_STUDIO_ORIGIN` (line 20) from `[-22.0, 2.85, 28.0]` to `[-22.0, 4.4909217, 28.0]` so the vehicle spawns on the exact campsite clearing surface instead of `1.64 m` underground.
   - Update `CORRIDOR_STOPS` (lines 72–112) so all 4 corridor stops lie within the `[-280, 280]` bounds of the 600 m catchment and use `catchment_height_at(x, z)` for their `pos[1]`.

### Step 2: Wire `VehicleRig` Matrices into `instances.rs` so the 3D Car & Camper Meshes Actually Move
1. Understand how the car and camper meshes are authored in `production/lush-woodland/scene.json`:
   - The 14 `car-passat-b7--*` assets (`gold`, `glass`, `chrome`, `trim`, `rubber`, `brake`, `alloy`, `red`, `lamp`, `plate`, `lamp-interior`, `projector`, `roofbox-base`, `roofbox`) and 13 `vintage-windup-camper--*` assets have their vertices baked in world-space around their rest origins in the campsite clearing:
     - Car rest origin (`car_anchor` in `camp-sequence.ttl:180` / `living-world.vibe:225`): `C_0 = [-14.2, 4.4909217, 25.4]`, rest yaw `psi_0` (check the authored car forward vector in `scene.json`).
     - Camper rest origin (`camper_anchor` in `camp-sequence.ttl:119`): `T_0 = [-20.0, 4.4909217, 28.0]`, rest yaw `psi_T0`.
2. To transform a mesh whose vertices are baked around rest pose `(P_0, psi_0)` into live world pose `(P_live, R_live)`:
   - Compute the delta transform matrix:
     $$M_{\text{delta}} = T(P_{\text{live}}) \cdot R_{\text{live}} \cdot R_y(-\psi_0) \cdot T(-P_0)$$
   - Multiply each part's base/macro matrix by $M_{\text{delta}}$.
3. Store the latest `VehicleSnapshot` inside `World` (e.g., `pub(crate) vehicle_snapshot: Option<vehicle::VehicleSnapshot>` on `World` in `src/runtime.rs`).
4. In `native/world-host/src/runtime/instances.rs` (`transforms`, lines 483–530):
   - Pass `w.vehicle_snapshot.as_ref()` into `transforms(...)`.
   - For any `asset.id.starts_with("car-passat-b7")` (and roof-mounted `starlink-mini--*` when packed): apply the car's $M_{\text{delta}}$ computed from `vehicle_snapshot.chassis_pos`, `yaw_rad`, `pitch_rad`, `roll_rad` relative to `C_0`.
   - For `car-passat-b7--rubber`, `car-passat-b7--alloy`, `car-passat-b7--brake`: either transform with the chassis or split/apply wheel steer & spin if sub-instances are available.
   - For any `asset.id.starts_with("vintage-windup-camper")` (and `solar-array-*` when packed): when `vehicle_snapshot.trailer.hitched` is `true` (or whenever the trailer has moved from `T_0`), apply the trailer's $M_{\text{delta}}$ computed from `vehicle_snapshot.trailer.pos`, `yaw_rad`, `pitch_rad`, `roll_rad` relative to `T_0` (composed with the roof-fold macro overlay from `w.macros`).
5. In `native/world-host/src/runtime/play.rs` (`start_ewm_state_loop`, line 935):
   - Whenever `is_driving` is true (or `vehicle_snap` position/angles changed since last frame), update `w.vehicle_snapshot = Some(vehicle_snap.clone());` and call `let _ = super::rebind(&mut w);` so `w.portal.set_mesh_instance_groups(...)` uploads the new matrices to Etalon/WebGPU every driving frame!

### Step 3: Unify `macros.rs` and `VehicleRig` Hitch/Pack State & Include the Car on `/cotter/`
1. Synchronize `w.macros` (`camp_rig`) and `br.vehicle` (`VehicleRig`):
   - When the user clicks **Hitch / Tow** or **Pack Camp** in the UI, synchronize `br.vehicle.trailer.hitched` and `br.vehicle.trailer.pack_progress` with `w.macros`, and vice versa when pressing `H` or `P` in `DriveVehicle` mode.
   - Remove the competing `tick_steer_mode` linear X/Z sliding from `macros.rs` so driving always uses `VehicleRig` with proper Ackermann rotation and terrain height alignment.
2. Add the `car-passat-b7--*` asset entries to `production/cotter-drive/scene.json` (or load them as part of the player vehicle bundle) so that when driving on `/cotter/`, the 3D car is actually rendered on the road!
