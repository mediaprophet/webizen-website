// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Thread-local session store, booster plume kinematics, and `World` keyboard/camera bridge.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::session::{
    AlightReceipt, BoardReceipt, SpaceTaxiSession, TaxiAction, CHASE_ZOOM,
    COCKPIT_FIRST_PERSON_ZOOM,
};
#[cfg(target_arch = "wasm32")]
use super::session::{cabin_camera, cabin_eye, CabinCamera, TaxiKey, CABIN_YAW, CHASE_PITCH};
use crate::runtime::locomotion::{ExplorerPosture, LocomotionCore, MovementMode};
#[cfg(target_arch = "wasm32")]
use crate::runtime::locomotion::{
    terrain_height_at, current_mode, place_walker_at, set_mode, set_perspective, walker_pose,
    with_core_mut,
};
use crate::runtime::ocs_frames::ScaleRegime;
#[cfg(target_arch = "wasm32")]
use crate::runtime::ocs_frames::select_regime_for_altitude_m;
#[cfg(target_arch = "wasm32")]
use crate::runtime::{set_camera, text, World};
use serde_json::{json, Value};
use std::cell::RefCell;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;

thread_local! {
    static SESSION: RefCell<SpaceTaxiSession> = RefCell::new(SpaceTaxiSession::new());
}

/// Ensure the player is boarded in 3rd-person Chase View when jumping directly to
/// `earth-solar-orbit` or climbing past 10 km into space.
pub fn ensure_boarded_chase(core: &mut LocomotionCore) {
    SESSION.with(|s| {
        let mut session = s.borrow_mut();
        if !session.boarded {
            if core.regime == ScaleRegime::LocalEnu {
                session.last_local_enu = [core.pos[0], core.pos[1], core.pos[2]];
                session.last_local_enu_yaw = core.yaw;
            }
            session.boarded = true;
            session.walk_avatar_hidden = true;
            session.camera_parented_to_cabin = true;
            session.camera_flourish_skipped = false;
            session.pending_cabin_snap = false;
            core.set_third_person(true);
        }
    });
    core.mode = MovementMode::FlyGlide;
    core.fly_zoom = if core.third_person {
        CHASE_ZOOM
    } else {
        COCKPIT_FIRST_PERSON_ZOOM
    };
    core.set_posture(ExplorerPosture::Sitting);
}

/// Throttle-reactive booster plume scale in 3rd-person Chase View.
/// Returns `None` when unboarded or in 1st-person cockpit view (`V`).
pub fn booster_plume_scale(
    boarded: bool,
    third_person: bool,
    thrust_fwd: bool,
    thrust_back: bool,
    thrust_up: bool,
    thrust_down: bool,
    boost_sprint: bool,
    sim_seconds: f64,
) -> Option<[f64; 3]> {
    if !boarded || !third_person {
        return None;
    }
    let t = if sim_seconds.is_finite() { sim_seconds } else { 0.0 };
    let flutter = 1.0 + 0.06 * (t * 28.0).sin();
    let forward_or_up = thrust_fwd || thrust_up;
    let scale = if boost_sprint && forward_or_up {
        [1.12, 1.12, 1.75 * flutter]
    } else if forward_or_up {
        [0.96, 0.96, 1.15 * flutter]
    } else if thrust_back || thrust_down {
        [0.84, 0.84, 0.60 * flutter]
    } else {
        [0.72, 0.72, 0.42 * flutter]
    };
    Some(scale)
}

pub fn is_boarded() -> bool {
    SESSION.with(|s| s.borrow().is_boarded())
}

pub fn boarded_craft() -> Option<&'static str> {
    SESSION.with(|s| s.borrow().boarded_craft())
}

pub fn walk_avatar_hidden() -> bool {
    SESSION.with(|s| s.borrow().walk_avatar_hidden())
}

pub fn camera_parented_to_cabin() -> bool {
    SESSION.with(|s| s.borrow().camera_parented_to_cabin())
}

pub fn reset_session() {
    SESSION.with(|s| *s.borrow_mut() = SpaceTaxiSession::new());
}

pub fn with_session<R>(f: impl FnOnce(&SpaceTaxiSession) -> R) -> R {
    SESSION.with(|s| f(&s.borrow()))
}

pub fn near_visitor(x: f64, z: f64) -> bool {
    SpaceTaxiSession::near_taxi_xz(x, z)
}

pub fn try_board_core(core: &mut LocomotionCore, reduced_motion: bool) -> Option<BoardReceipt> {
    SESSION.with(|s| s.borrow_mut().try_board(core, reduced_motion))
}

pub fn try_alight_core(core: &mut LocomotionCore) -> Option<AlightReceipt> {
    SESSION.with(|s| s.borrow_mut().try_alight(core))
}

pub fn handle_key_core(
    core: &mut LocomotionCore,
    key: &str,
    code: &str,
    reduced_motion: bool,
) -> TaxiAction {
    SESSION.with(|s| s.borrow_mut().handle_key(core, key, code, reduced_motion))
}

pub fn note_core_pose(core: &LocomotionCore) {
    SESSION.with(|s| s.borrow_mut().note_pose(core));
}

pub fn set_warp_throttle(throttle_01: f64, nearest_body_dist_m: f64, sprint_boost: bool) -> f64 {
    SESSION.with(|s| {
        let mut session = s.borrow_mut();
        session.set_warp_throttle(throttle_01);
        session.compute_warp_speed_mps(nearest_body_dist_m, sprint_boost)
    })
}

pub fn current_warp_speed_mps() -> f64 {
    SESSION.with(|s| s.borrow().last_warp_speed_mps())
}

pub fn current_warp_speed_label() -> String {
    SESSION.with(|s| s.borrow().warp_speed_label())
}

/// Apply receipt keys onto a JSON object (host `w.receipt`).
pub fn apply_receipt_value(receipt: &mut Value, session: &SpaceTaxiSession, core: &LocomotionCore) {
    receipt["boarded_craft"] = json!(session.boarded_craft());
    receipt["boarded_craft_did"] = json!(session.boarded_craft_did());
    receipt["walk_avatar_hidden"] = json!(session.walk_avatar_hidden());
    receipt["camera_parented_to_cabin"] = json!(session.camera_parented_to_cabin());
    receipt["camera_flourish_skipped"] = json!(session.camera_flourish_skipped());
    receipt["movement_mode"] = json!(core.mode.as_str());
    receipt["ocs_regime"] = json!(core.regime.as_str());
    receipt["warp_throttle_01"] = json!(session.warp_throttle());
    receipt["warp_speed_mps"] = json!(session.last_warp_speed_mps());
    receipt["warp_speed_label"] = json!(session.warp_speed_label());
}

#[cfg(target_arch = "wasm32")]
fn sync_session_receipt(w: &mut World) {
    SESSION.with(|s| {
        let session = s.borrow();
        w.receipt["boarded_craft"] = json!(session.boarded_craft());
        w.receipt["boarded_craft_did"] = json!(session.boarded_craft_did());
        w.receipt["walk_avatar_hidden"] = json!(session.walk_avatar_hidden());
        w.receipt["camera_parented_to_cabin"] = json!(session.camera_parented_to_cabin());
        w.receipt["camera_flourish_skipped"] = json!(session.camera_flourish_skipped());
    });
}

#[cfg(target_arch = "wasm32")]
fn apply_cabin_camera(w: &mut World, cam: CabinCamera, snap: bool) {
    w.goal.yaw = cam.yaw;
    w.goal.pitch = cam.pitch;
    w.goal.zoom = cam.zoom;
    w.goal.target = cam.target;
    if snap {
        w.camera = w.goal.clone();
    }
}

/// Keyboard board / alight for the integrator. Returns true when the key was consumed.
#[cfg(target_arch = "wasm32")]
pub fn handle_world_key(w: &mut World, key: &str, code: &str) -> Result<bool, JsValue> {
    let Some(intent) = SpaceTaxiSession::interpret_key(key, code) else {
        return Ok(false);
    };
    let boarded = is_boarded();
    match intent {
        TaxiKey::BoardOrToggle if boarded => try_alight_world(w),
        TaxiKey::Alight if boarded => try_alight_world(w),
        TaxiKey::BoardOrToggle => try_board_world(w),
        TaxiKey::Alight => Ok(false),
    }
}

#[cfg(target_arch = "wasm32")]
pub fn try_board_world(w: &mut World) -> Result<bool, JsValue> {
    if is_boarded() {
        return Ok(false);
    }
    if current_mode() != MovementMode::WalkExplore {
        return Ok(false);
    }
    let (pos, yaw, _, _) = walker_pose();
    if !SpaceTaxiSession::near_taxi_xz(pos[0], pos[2]) {
        return Ok(false);
    }
    let reduced = w.reduced;
    SESSION.with(|s| {
        let mut session = s.borrow_mut();
        session.last_local_enu = pos;
        session.last_local_enu_yaw = yaw;
        session.boarded = true;
        session.walk_avatar_hidden = true;
        session.camera_parented_to_cabin = true;
        session.camera_flourish_skipped = reduced;
        session.pending_cabin_snap = true;
    });
    let _ = set_mode(w, MovementMode::FlyGlide)?;
    set_perspective(w, true);
    let cam = cabin_camera();
    with_core_mut(|core| {
        let eye = cabin_eye();
        core.pos = eye;
        core.eye_y = eye[1];
        core.yaw = CABIN_YAW;
        core.pitch = CHASE_PITCH;
        core.fly_zoom = CHASE_ZOOM;
        core.last_camera_target = cam.target;
    });
    apply_cabin_camera(w, cam, true);
    let _ = set_camera(w);
    SESSION.with(|s| {
        s.borrow_mut().pending_cabin_snap = false;
    });
    sync_session_receipt(w);
    text(
        "native-world-status",
        "Boarded OCS Star Taxi. WASD/Arrows fly, Space ascend, C descend, E or F alight.",
    );
    Ok(true)
}

#[cfg(target_arch = "wasm32")]
pub fn try_alight_world(w: &mut World) -> Result<bool, JsValue> {
    if !is_boarded() {
        return Ok(false);
    }
    let (pos, yaw) = SESSION.with(|s| s.borrow().last_local_enu_pose());
    let ground = terrain_height_at(pos[0], pos[2]);
    place_walker_at(w, pos[0], ground, pos[2], yaw, true);
    SESSION.with(|s| {
        let mut session = s.borrow_mut();
        session.boarded = false;
        session.walk_avatar_hidden = false;
        session.camera_parented_to_cabin = false;
        session.camera_flourish_skipped = false;
        session.pending_cabin_snap = false;
    });
    sync_session_receipt(w);
    text(
        "native-world-status",
        "Alighted at camp. WASD walk, E board taxi when near, F is road-vehicle step-out.",
    );
    Ok(true)
}

/// Call once per FlyGlide tick while boarded so alight keeps the last LocalEnu pad.
#[cfg(target_arch = "wasm32")]
pub fn note_world_pose() {
    if !is_boarded() {
        return;
    }
    let (pos, yaw, _, _) = walker_pose();
    let ground = terrain_height_at(pos[0], pos[2]);
    let alt = (pos[1] - ground).max(0.0);
    let regime = select_regime_for_altitude_m(alt);
    SESSION.with(|s| {
        let mut session = s.borrow_mut();
        if regime != ScaleRegime::LocalEnu {
            return;
        }
        if SpaceTaxiSession::near_taxi_xz(pos[0], pos[2]) {
            return;
        }
        session.last_local_enu = pos;
        session.last_local_enu_yaw = yaw;
    });
}
