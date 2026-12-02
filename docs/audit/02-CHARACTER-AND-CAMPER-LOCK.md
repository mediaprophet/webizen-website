# Audit 02 — Why the Person Appears Stuck in the Camper (Static Operator Meshes vs. Dead `character.rs`)

**Related Master Issues:** `CHR-01`, `CHR-02`, `CHR-03`, `CHR-04`  
**Primary Files:**
- `native/world-host/src/runtime/character.rs`
- `native/world-host/src/runtime/locomotion.rs`
- `native/world-host/src/runtime/play.rs`
- `native/world-host/src/runtime/macros.rs`
- `site/world/living-world.vibe`
- `data/ewm/camp-sequence.ttl`
- `c:\github\eco-intent\homo-sapiens\`

---

## 1. Symptom Observed by the User

1. Inside/beside the camper doorway at `[-19.35, 4.4909, 26.55]`, a human figure (`field-studio-operator-*`) is sitting at a camp desk with a laptop.
2. Whether the user clicks **Pack Camp**, **Hitch / Tow**, **Walk** (`2`), **Drive** (`3`), toggles **1st / 3rd Person** (`V`), or walks hundreds of metres away across the catchment, **that person never stands up, never walks, never enters the car, and never leaves the camper**.
3. When the user switches to **Walk** mode (`2`) and presses `V` for **3rd-Person View**, the camera pulls back `3.4 m`, revealing **nobody there**—no playable avatar mesh exists at the player's position, so the only human in the entire world is the frozen figure stuck back in the camper!
4. Clicking the **Anatomy** X-Ray button in the top HUD updates a status message (`"Anatomy X-Ray active"`), but visually changes nothing in the 3D scene.
5. In default **Observe** play mode (`w.play_mode == true`), trying to move or focus elsewhere is constantly fought by `play.rs::follow_camera`, which overwrites `w.camera.target` and `w.goal.target` back to the camper rig every frame.

---

## 2. Root Cause Analysis (With Exact Line Numbers)

### Root Cause CHR-01: `field-studio-operator-*` Is Baked as Static Seated Geometry with `delta: [0, 0, 0]` and Missing `SKL1` Clips

In `production/lush-woodland/scene.json` (and `scene.q42`), the human figure in the scene consists of 4 static `.10d` body/clothing meshes plus 2 furniture meshes:
- `field-studio-operator-opt` (body mesh)
- `field-studio-operator-shirt`
- `field-studio-operator-shorts`
- `field-studio-operator-hair`
- `field-studio-operator-desk`
- `field-studio-operator-laptop`

Look at how the `operator` group is configured in `site/world/living-world.vibe` (lines 234–245) and `data/ewm/camp-sequence.ttl` (lines 171–179):

```vibe
// site/world/living-world.vibe:234-245
{
  id: "operator",
  label: "Field Studio Operator",
  prefixes: ["field-studio-operator-"],
  origin: [-19.35, 4.4909, 26.55],
  delta: [0.0, 0.0, 0.0],
  scale_to: [1.0, 1.0, 1.0],
  start: 0.05,
  end: 0.22,
  phase: "pack",
  hint: "Operator leaves desk and walks to solar panels and hitch."
}
```

Look closely at those values:
- `delta: [0.0, 0.0, 0.0]` and `scale_to: [1.0, 1.0, 1.0]`! Even when `macros.rs` runs the `pack` phase from `0.0` to `1.0`, the `operator` group's translation delta is `[0, 0, 0]`, so the operator mesh **literally cannot move** via macro tweening!
- Worse, `prefixes: ["field-studio-operator-"]` groups the human body parts (`-opt`, `-shirt`, `-shorts`, `-hair`) **together with `-desk` and `-laptop`**! So if `operator` is moved as a group (for example when `unhitched_travel_groups: ["car", "operator"]` slides), the wooden desk and laptop slide across the dirt attached to the seated person!
- What about the skeletal animation clips declared in `data/ewm/camp-sequence.ttl` (lines 25–43)?
  ```turtle
  <https://webizen.au/camp/stage/walk-to-panels> <https://webizen.au/relation/clipId> "walk_to_panels" .
  <https://webizen.au/camp/stage/walk-to-hitch> <https://webizen.au/relation/clipId> "walk_to_hitch" .
  ```
  In `native/world-host/src/runtime/locomotion.rs` (lines 11–13 and 173–195), `sync_clip_to_portal` calls:
  ```rust
  let _ = w.portal.select_scene_animation_clip(joint, clip, CLIP_FADE_S);
  ```
  And look at the comment at the top of `locomotion.rs` (lines 11–13):
  > *"When the active camp stage changes, the runtime forwards the stage clip ID to `QualiaPortal::select_scene_animation_clip` for every operator part. Missing clips are ignored."*
  The `field-studio-operator-*` `.10d` files have **no `SKL1` skeletal animation section and no `"walk_to_panels"` or `"walk_to_hitch"` clips**. Calling `select_scene_animation_clip` is a silent no-op!

---

### Root Cause CHR-02: `character.rs` (1,457 Lines of 28-Joint `SKL2` Bipedal Character Controller) Is 100% Dead Code

Look at line 6 of `native/world-host/src/runtime/character.rs`:

```rust
// native/world-host/src/runtime/character.rs:1-7
//! Native Playable Human Character Controller (`homo-sapiens` HMC + 28-Joint `SKL2` IK)
//! for Webizen World (WEB-WP-16).
//! ...
#![allow(dead_code)]
```

`character.rs` implements everything needed for a playable character:
- `CharacterController` (line 804) with `CharacterVisualMode` (`HiddenFirstPerson`, `SurfaceThirdPerson`, `AnatomyXrayThirdPerson`, `SeatedDriver`).
- 28-joint `SKL2` skeleton hierarchy (`SKL2_JOINTS`, lines 183–470) with two-bone analytical leg IK (`solve_two_bone_leg_ik`, line 722) conforming left and right feet to terrain slopes.
- Procedural walking, jogging, sprinting, idle breathing, and seated driving poses (`step_on_foot`, `step_in_vehicle`, lines 928–1156).
- `active_lod_url()` and `camera_frame()` for 1st-person and 3rd-person cameras.

**However, a workspace-wide search for `character::` or `CharacterController` across `native/world-host/src/` shows ZERO callers outside `character.rs`'s own `#[cfg(test)]` module!**
- `boot.rs` never instantiates `CharacterController`.
- `play.rs` (`EwmLoopState`) has `pub(crate) locomotion: locomotion::LocomotionCore` and `pub(crate) vehicle: vehicle::VehicleRig`, **but no `character: character::CharacterController` field**!
- `locomotion.rs` never calls `character.rs`.
- `stream/mod.rs` never streams or uploads any `homo-sapiens` mesh.

---

### Root Cause CHR-03: Missing `homo-sapiens` `.10d` Files in `eco-intent/homo-sapiens/dist/`

Even if `character.rs` were wired up today, look at the asset URLs hardcoded in `native/world-host/src/runtime/character.rs` (lines 13–21):

```rust
pub const HOMO_SAPIENS_LOD0_URL: &str =
    "/intenteco/homo-sapiens/dist/lods/homo-sapiens-lod0.10d";
pub const HOMO_SAPIENS_LOD1_URL: &str =
    "/intenteco/homo-sapiens/dist/lods/homo-sapiens-lod1.10d";
pub const HOMO_SAPIENS_LOD2_URL: &str =
    "/intenteco/homo-sapiens/dist/lods/homo-sapiens-lod2.10d";
pub const HOMO_SAPIENS_ANATOMY_XRAY_URL: &str =
    "/intenteco/homo-sapiens/dist/lods/homo-sapiens-anatomy-xray.10d";
```

When we inspect `c:\github\eco-intent\homo-sapiens\dist\` on disk, the directory contains:
- `homo-sapiens.hmc`
- `homo-sapiens-bioelectric.emf`
- `homo-sapiens-bioelectric-slice.png`
- `homo-sapiens-cardiac.qac`
- `index.q42`
- `taxon.q42`

**There is NO `dist/lods/` directory and NO `.10d` files inside `c:\github\eco-intent\homo-sapiens\dist\`!**

---

### Root Cause CHR-04: `V` (3rd-Person) and `Anatomy` Buttons Only Toggle Booleans, and `play.rs::follow_camera` Hijacks the Camera

1. Look at what happens when the user presses `V` or clicks `1st Person` / `3rd Person` (`native/world-host/src/runtime/locomotion.rs`, lines 501–526):
   ```rust
   pub fn set_third_person(w: &mut World, enabled: bool) -> bool {
       let zoom = EWM_LOOP.with(|cell| {
           let mut br = cell.borrow_mut();
           let Some(st) = br.as_mut() else {
               return None;
           };
           st.locomotion.set_third_person(enabled);
           Some(st.locomotion.walk_zoom)
       });
       if let Some(z) = zoom {
           w.goal.zoom = z;
           if w.reduced {
               w.camera.zoom = z;
               let _ = super::set_camera(w);
           }
       }
       enabled
   }
   ```
   All it does is change `walk_zoom` from `0.15` to `3.4`! Because no character mesh is bound at `st.locomotion.pos`, pulling the camera back 3.4 metres just shows empty dirt.
2. Look at `set_anatomy_xray` in `native/world-host/src/runtime/locomotion.rs` (lines 534–547):
   ```rust
   pub fn set_anatomy_xray(w: &mut World, enabled: bool) -> bool {
       EWM_LOOP.with(|cell| {
           let mut br = cell.borrow_mut();
           if let Some(st) = br.as_mut() {
               st.locomotion.set_anatomy_xray(enabled);
           }
       });
       w.receipt["anatomy_xray_active"] = json!(enabled);
       enabled
   }
   ```
   All it does is set `st.locomotion.anatomy_xray = enabled` and write `"anatomy_xray_active": true` into `w.receipt`! It does not load any anatomy mesh, does not change any material opacity, and does not call `QualiaPortal`.
3. Look at `follow_camera` in `native/world-host/src/runtime/play.rs` (lines 1151–1171):
   ```rust
   fn follow_camera(w: &mut World) {
       if !w.play_mode {
           return;
       }
       if locomotion::current_mode() != locomotion::MovementMode::ObserveOrbit {
           return;
       }
       let focus = w.macros.focus_world();
       // ...
       w.goal.target = next;
       w.camera.target = next;
   }
   ```
   Whenever `w.play_mode` is true (which activates as soon as the user clicks Play or any camp action) and the mode is `ObserveOrbit`, `follow_camera` overwrites `w.camera.target` and `w.goal.target` on every animation frame back to `w.macros.focus_world()` (the camper/car origin), preventing free camera target panning.

---

## 3. Concrete Fix Instructions for Grok

### Step 1: Separate the Human Operator Meshes from the Desk & Laptop
1. In `site/world/living-world.vibe` (`camp_rig()`, lines 234–245) and `data/ewm/camp-sequence.ttl` (lines 171–179):
   - Split the `"operator"` group into two distinct groups:
     - `"camp_desk"`: `prefixes: ["field-studio-operator-desk", "field-studio-operator-laptop"]` (which folds/packs into the camper during the `pack` phase, `start: 0.05, end: 0.22`, `scale_to: [0.01, 0.01, 0.01]`, `delta: [-0.65, -0.45, 1.45]`).
     - `"operator"`: `prefixes: ["field-studio-operator-opt", "field-studio-operator-shirt", "field-studio-operator-shorts", "field-studio-operator-hair"]`.
   - Recompile `data/ewm/camp-sequence.ttl` into `data/ewm/camp-sequence.q42` via `synth_compile_q42` so the desk and laptop no longer travel attached to the human body!

### Step 2: Export or Bind the Playable Human Avatar Mesh (`homo-sapiens` / `field-studio-operator-*`)
Grok should do **both** of the following so the character works immediately and upgrades cleanly to the full `homo-sapiens` anatomical embodiment:
1. **Immediate Avatar Binding (Zero-Network-Wait using Resident `field-studio-operator-*` Parts)**:
   - The 4 human parts (`field-studio-operator-opt`, `-shirt`, `-shorts`, `-hair`) are already resident in the base scene (`production/lush-woodland/scene.q42`).
   - Their baked origin in world space is `O_0 = [-19.35, 4.4909217, 26.55]`.
   - When the user enters **`WalkExplore`** mode (`2`) or **`FlyFree`** mode (`4`):
     - Compute the avatar world transform from `CharacterController` (`character.rs`): position `st.locomotion.pos`, heading `st.locomotion.yaw_rad`, and procedural vertical bounce/stride pitch from `CharacterController::step_on_foot()`.
     - In `instances.rs`, transform the 4 `field-studio-operator-{opt,shirt,shorts,hair}` parts from their baked rest origin `O_0` to `st.locomotion.pos` with rotation `st.locomotion.yaw_rad` (leaving `-desk` and `-laptop` at the campsite).
     - When in **1st-person view** (`!st.locomotion.third_person`), hide the 4 avatar parts (or scale to `0.0`) so the camera doesn't clip inside the head; when in **3rd-person view** (`st.locomotion.third_person`, toggled via `V`), render the avatar at `st.locomotion.pos` in front of the 3rd-person chase camera!
   - When the user enters **`DriveVehicle`** mode (`3` / `F`):
     - Switch `CharacterController` to `CharacterVisualMode::SeatedDriver` (`step_in_vehicle`) and transform the 4 operator parts to the Passat B7 driver seat offset (`DRIVER_SEAT_LOCAL_OFFSET = [-0.42, 0.48, 0.15]` in `character.rs:42`—note: for right-hand-drive Australian Passat B7, use `[+0.42, 0.48, 0.15]`) multiplied by the live `VehicleRig` chassis matrix!
2. **Export the Missing `homo-sapiens` `.10d` LODs & Anatomy X-Ray Layer**:
   - Extract/compile `homo-sapiens-lod0.10d`, `homo-sapiens-lod1.10d`, `homo-sapiens-lod2.10d`, and `homo-sapiens-anatomy-xray.10d` (containing the 7 anatomical systems: skeletal, muscular, vascular, nervous, respiratory, visceral, and integumentary) into `c:\github\eco-intent\homo-sapiens\dist\lods\`.
   - Wire `set_anatomy_xray(w, enabled)` in `locomotion.rs` so that when `Anatomy` is toggled on, it automatically switches to 3rd-person view (`set_third_person(w, true)`), streams/binds `homo-sapiens-anatomy-xray.10d` at the character's position, and applies translucent skin/cutaway shading so the user can actually inspect the human anatomy in 3D!

### Step 3: Wire `CharacterController` (`character.rs`) Into `EwmLoopState` (`play.rs`)
1. Remove `#![allow(dead_code)]` from `native/world-host/src/runtime/character.rs`.
2. Add `pub(crate) character: character::CharacterController` to `EwmLoopState` in `native/world-host/src/runtime/play.rs` (line 804).
3. In `start_ewm_state_loop` (`play.rs`, lines 885–948):
   - When in `DriveVehicle` mode, call `br.character.step_in_vehicle(v_snap.chassis_pos, v_snap.yaw_rad, v_snap.pitch_rad, v_snap.roll_rad, v_snap.steer_angle_rad, dt_s, reduced)`.
   - When in `WalkExplore` / `ObserveOrbit` / `FlyFree` mode, call `br.character.step_on_foot(&l_snap, dt_s, reduced, |x, z| locomotion::terrain_datum_at(x, z))`.
   - Export `w.receipt["character"] = character::snapshot_to_json(&char_snap);` and trigger `rebind(&mut w)` whenever the character moves or changes visual mode.
4. Fix `play.rs::follow_camera` (lines 1151–1171) so it **only** tracks the camp rig while a macro stage transition (`w.macros.is_animating()`) is actively playing, rather than permanently locking the orbit camera target to the camper.
