// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use std::cell::{Cell, RefCell};

use wasm_bindgen::JsValue;

use super::super::macros::{self, DEFAULT_HITCH_RADIUS_M};
use super::super::ocs_frames::ScaleRegime;
use super::core::{LocomotionCore, LocomotionMirror};
use super::effects::sync_locomotion_receipt;
use super::terrain::safe_walk_ground_height;
use super::types::{wrap_yaw_pi, ExplorerPosture, MovementMode, EYE_HEIGHT_M};

thread_local! {
    pub(super) static ENGINE: RefCell<LocomotionCore> = RefCell::new(LocomotionCore::new());
    static MIRROR: Cell<LocomotionMirror> = Cell::new(LocomotionMirror::default());
}

#[inline]
pub(super) fn sync_mirror(core: &LocomotionCore) {
    MIRROR.with(|m| m.set(LocomotionMirror::from_core(core)));
}

#[inline]
fn read_mirror() -> LocomotionMirror {
    ENGINE.with(|e| match e.try_borrow() {
        Ok(core) => {
            let snap = LocomotionMirror::from_core(&core);
            MIRROR.with(|m| m.set(snap));
            snap
        }
        Err(_) => MIRROR.with(Cell::get),
    })
}

pub fn current_mode() -> MovementMode {
    read_mirror().mode
}

pub fn rhizosphere_xray_active() -> bool {
    read_mirror().rhizosphere_xray
}

pub fn anatomy_xray_active() -> bool {
    read_mirror().anatomy_xray
}

pub fn third_person_active() -> bool {
    read_mirror().third_person
}

pub fn active_walk_zoom() -> f32 {
    read_mirror().walk_zoom
}

pub fn set_walk_pitch_override(w: &mut super::super::World, pitch_rad: f32) {
    ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        core.pitch = pitch_rad.clamp(-1.2, 1.2);
        w.camera.pitch = core.pitch;
        w.goal.pitch = core.pitch;
        sync_mirror(&core);
    });
}

/// Place the on-foot explorer at an exact world coordinate (e.g. beside the car door on exit).
pub fn place_walker_at(w: &mut super::super::World, x: f64, y: f64, z: f64, yaw: f32, third_person: bool) {
    let safe_y = safe_walk_ground_height(x, z, y);
    ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        core.pos = [x, safe_y, z];
        core.eye_y = safe_y + EYE_HEIGHT_M;
        core.vel_y = 0.0;
        core.grounded = true;
        core.yaw = wrap_yaw_pi(yaw);
        core.pitch = 0.16;
        core.last_speed_mps = 0.0;
        core.walk_goal = None;
        core.clear_inputs();
        core.set_third_person(third_person);
        core.mode = MovementMode::WalkExplore;
        core.smoothed_cam_target = core.desired_walk_target_f64();
        w.camera.yaw = core.yaw;
        w.camera.pitch = core.pitch;
        w.camera.zoom = core.active_zoom();
        w.camera.target = core.eye_target();
        w.goal = w.camera.clone();
        core.last_camera_target = w.camera.target;
        sync_mirror(&core);
    });
    let (vw, vh) = super::super::camera_director::canvas_viewport_dims(&w.canvas);
    let (fov_y, _) = super::super::camera_director::resolve_hor_plus_fov(vw, vh, 45.0);
    w.portal.set_camera_fov(fov_y);
    let _ = super::super::set_camera(w);
    sync_locomotion_receipt(w);
    super::super::ui::sync_mode_ui(MovementMode::WalkExplore, rhizosphere_xray_active());
}

pub fn walker_pose() -> ([f64; 3], f32, f64, bool) {
    let m = read_mirror();
    (m.pos, m.yaw, m.last_speed_mps, m.keys_sprint)
}

pub fn walker_full_state() -> ([f64; 3], f32, f64, bool, bool, ExplorerPosture, [f64; 2]) {
    let m = read_mirror();
    (
        m.pos,
        m.yaw,
        m.last_speed_mps,
        m.keys_sprint,
        m.grounded,
        m.posture,
        m.last_move_dir,
    )
}

pub fn current_regime() -> ScaleRegime {
    read_mirror().regime
}

pub fn with_core_mut<R>(f: impl FnOnce(&mut LocomotionCore) -> R) -> R {
    ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        let res = f(&mut core);
        sync_mirror(&core);
        res
    })
}

pub fn set_posture(posture: ExplorerPosture) {
    with_core_mut(|core| core.set_posture(posture));
}

pub fn toggle_crouch() -> ExplorerPosture {
    with_core_mut(LocomotionCore::toggle_crouch)
}

pub fn toggle_sit() -> ExplorerPosture {
    with_core_mut(LocomotionCore::toggle_sit)
}

pub fn trigger_jump() {
    with_core_mut(LocomotionCore::trigger_hop);
}

pub fn ensure_walk_mode(w: &mut super::super::World) {
    if current_mode() != MovementMode::WalkExplore {
        let _ = set_mode(w, MovementMode::WalkExplore);
    }
}

pub fn set_mode(w: &mut super::super::World, next: MovementMode) -> Result<bool, JsValue> {
    let prior_pose = if !w.reduced && current_mode() != next {
        super::super::camera_director::capture_portal_pose(&w.portal)
    } else {
        None
    };
    let (vw, vh) = super::super::camera_director::canvas_viewport_dims(&w.canvas);
    let (fov_y, _) = super::super::camera_director::resolve_hor_plus_fov(vw, vh, 45.0);
    let changed = ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        let changed = core.set_mode(
            next,
            w.camera.yaw,
            w.camera.pitch,
            w.camera.zoom,
            w.camera.target,
        );
        if changed {
            if next == MovementMode::ObserveOrbit {
                let (yaw, pitch, zoom, target) = core.take_restored_observer_camera();
                w.goal.yaw = yaw;
                w.goal.pitch = pitch;
                w.goal.zoom = zoom;
                w.goal.target = target;
                w.camera = w.goal.clone();
                core.last_camera_target = w.goal.target;
            } else if next != MovementMode::DriveVehicle {
                w.camera.yaw = core.yaw;
                w.camera.pitch = core.pitch;
                w.camera.zoom = core.active_zoom();
                w.camera.target = core.eye_target();
                w.goal = w.camera.clone();
                core.last_camera_target = w.camera.target;
            }
        }
        sync_mirror(&core);
        changed
    });
    if changed {
        if let Some((from_eye, from_quat)) = prior_pose {
            super::super::camera_director::begin_mode_transition(
                from_eye,
                from_quat,
                fov_y,
                super::super::camera_director::DEFAULT_TRANSITION_DURATION_MS,
            );
        }
        if next != MovementMode::DriveVehicle {
            w.portal.set_camera_fov(fov_y);
        }
        if matches!(
            next,
            MovementMode::WalkExplore | MovementMode::FlyGlide | MovementMode::ObserveOrbit
        ) {
            super::super::set_camera(w)?;
        }
        sync_locomotion_receipt(w);
        super::super::ui::sync_mode_ui(next, rhizosphere_xray_active());
    }
    Ok(changed)
}

pub fn toggle_perspective(w: &mut super::super::World) -> bool {
    let third = !third_person_active();
    set_perspective(w, third)
}

pub fn set_perspective(w: &mut super::super::World, third_person: bool) -> bool {
    let was_third = third_person_active();
    let prior_pose = if !w.reduced && was_third != third_person {
        super::super::camera_director::capture_portal_pose(&w.portal)
    } else {
        None
    };
    let (vw, vh) = super::super::camera_director::canvas_viewport_dims(&w.canvas);
    let (fov_y, _) = super::super::camera_director::resolve_hor_plus_fov(vw, vh, 45.0);
    let (active, zoom, target, mode) = ENGINE.with(|e| {
        let mut core = e.borrow_mut();
        let active = core.set_third_person(third_person);
        let t = core.eye_target();
        if matches!(core.mode, MovementMode::WalkExplore | MovementMode::FlyGlide) {
            core.last_camera_target = t;
        }
        sync_mirror(&core);
        (active, core.active_zoom(), t, core.mode)
    });
    if let Some((from_eye, from_quat)) = prior_pose {
        super::super::camera_director::begin_mode_transition(
            from_eye,
            from_quat,
            fov_y,
            super::super::camera_director::DEFAULT_TRANSITION_DURATION_MS,
        );
    }
    if matches!(mode, MovementMode::WalkExplore | MovementMode::FlyGlide) {
        w.camera.zoom = zoom;
        w.camera.target = target;
        w.goal.zoom = zoom;
        w.goal.target = target;
        w.portal.set_camera_fov(fov_y);
        let _ = super::super::set_camera(w);
    }
    sync_locomotion_receipt(w);
    let msg = if active {
        "Camera perspective: 3rd-person over-shoulder view."
    } else {
        "Camera perspective: 1st-person explorer view."
    };
    super::super::text("native-world-status", msg);
    active
}

pub fn toggle_anatomy_xray(w: &mut super::super::World) -> bool {
    let active = !anatomy_xray_active();
    set_anatomy_xray(w, active)
}

pub fn set_anatomy_xray(w: &mut super::super::World, active: bool) -> bool {
    with_core_mut(|core| {
        core.set_anatomy_xray(active);
    });
    sync_locomotion_receipt(w);
    let msg = if active {
        "Human Anatomy X-Ray active: osteology, myology, cardiac & pulmonary layers revealed."
    } else {
        "Human Anatomy X-Ray off: explorer integument restored."
    };
    super::super::text("native-world-status", msg);
    active
}

pub fn toggle_rhizosphere_xray(w: &mut super::super::World) -> bool {
    let active = !rhizosphere_xray_active();
    set_rhizosphere_xray(w, active)
}

pub fn set_rhizosphere_xray(w: &mut super::super::World, active: bool) -> bool {
    with_core_mut(|core| {
        core.rhizosphere_xray = active;
    });
    let _ = w
        .portal
        .set_ground_cutaway_opacity(if active { 0.28 } else { 1.0 });
    sync_locomotion_receipt(w);
    super::super::ui::sync_mode_ui(current_mode(), active);
    let msg = if active {
        "Rhizosphere X-Ray Lens active: subterranean root systems & bio-electric fields revealed."
    } else {
        "Rhizosphere X-Ray Lens off: surface landscape view restored."
    };
    super::super::text("native-world-status", msg);
    active
}

#[allow(dead_code)]
pub fn hitch_radius_m(w: &super::super::World) -> f32 {
    w.macros
        .as_ref()
        .map(macros::Live::hitch_radius_m)
        .unwrap_or(DEFAULT_HITCH_RADIUS_M)
}
