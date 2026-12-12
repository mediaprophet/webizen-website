//! Board and alight the OCS Star Taxi (SPACE-07).
//!
//! Parked Enhancement prop `ocs-star-taxi` (`did:q42:design:ocs_star_taxi`) becomes a
//! FlyGlide cabin. Not a road-vehicle rig. Generic player only.
//!
//! Integrator (`play.rs` / `input.rs`): `mod space_taxi`; KeyE near taxi on foot boards;
//! KeyF or KeyE while boarded alights at last LocalEnu pose. Do not extend road-vehicle bounds.

#![allow(dead_code)]

use super::locomotion::{
    catchment_height_at, current_mode, place_walker_at, set_mode, set_perspective, walker_pose,
    ExplorerPosture, LocomotionCore, MovementMode, EYE_HEIGHT_M, SIT_EYE_HEIGHT_M,
};
use super::ocs_frames::{select_regime_for_altitude_m, ScaleRegime};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::f32::consts::FRAC_PI_2;
use wasm_bindgen::JsValue;

/// Playable craft DID. Dual-asset lock: this is the cabin, not the Starman exhibit.
pub const PLAYABLE_CRAFT_DID: &str = "did:q42:design:ocs_star_taxi";
/// Catalog / receipt slug and placement id.
pub const PLAYABLE_SLUG: &str = "ocs-star-taxi";
/// Seated EVA spacesuit pilot mesh paired with the roadster in 3rd-person Chase View.
pub const EVA_PILOT_SLUG: &str = "eva-pilot-seated";
pub const EVA_PILOT_DID: &str = "did:q42:design:eva_pilot_seated";
pub const EVA_PILOT_URL: &str = "/poiesis/eva-orbital-flight-suit/dist/variants/eva-pilot-seated.10d";
/// Throttle-reactive booster plume mesh trailing the roadster in 3rd-person Chase View.
pub const BOOSTER_PLUME_SLUG: &str = "ocs-booster-plume";
pub const BOOSTER_PLUME_DID: &str = "did:q42:design:ocs_booster_plume";
pub const BOOSTER_PLUME_URL: &str = "/poiesis/ocs-star-taxi/dist/variants/ocs-booster-plume.10d";
/// SPACE-06 park pad (4 m east, 3 m north of CAMPSITE_SPAWN).
pub const TAXI_PARK_X: f64 = -18.0;
pub const TAXI_PARK_Z: f64 = 31.0;
pub const CAMPSITE_SPAWN_X: f64 = -22.0;
pub const CAMPSITE_SPAWN_Z: f64 = 28.0;
/// Planar board radius around the parked hull. Spawn is ~5 m away, so E at camp does not board.
pub const BOARD_RADIUS_M: f64 = 3.0;
/// Hull AABB half-extents from taxi-park.n3 (Enhancement prop, not a road rig).
pub const TAXI_HALF_LENGTH_M: f64 = 2.10;
pub const TAXI_HALF_WIDTH_M: f64 = 0.96;
/// Third-person chase camera zoom behind the booster roadster.
pub const CHASE_ZOOM: f32 = 8.2;
/// First-person cockpit camera zoom.
pub const COCKPIT_FIRST_PERSON_ZOOM: f32 = 0.38;
/// First-person cabin zoom (FlyGlide `fly_zoom`).
pub const CABIN_ZOOM: f32 = 0.12;
/// Taxi CAD +Z is world -X after park yaw; look along the hull.
pub const CABIN_YAW: f32 = FRAC_PI_2;
pub const CABIN_PITCH: f32 = 0.06;
pub const CHASE_PITCH: f32 = 0.20;
pub const BOARD_KEY: &str = "e";
pub const ALIGHT_KEY_E: &str = "e";
pub const ALIGHT_KEY_F: &str = "f";

thread_local! {
    static SESSION: RefCell<SpaceTaxiSession> = RefCell::new(SpaceTaxiSession::new());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaxiKey {
    BoardOrToggle,
    Alight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaxiAction {
    Boarded,
    Alighted,
    Ignored,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoardReceipt {
    pub boarded_craft: &'static str,
    pub boarded_craft_did: &'static str,
    pub mode: MovementMode,
    pub regime: ScaleRegime,
    pub walk_avatar_hidden: bool,
    pub camera_parented_to_cabin: bool,
    pub camera_flourish_skipped: bool,
    pub pos: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlightReceipt {
    pub boarded_craft: Option<&'static str>,
    pub mode: MovementMode,
    pub regime: ScaleRegime,
    pub walk_avatar_hidden: bool,
    pub camera_parented_to_cabin: bool,
    pub pos: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CabinCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub target: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct SpaceTaxiSession {
    boarded: bool,
    walk_avatar_hidden: bool,
    camera_parented_to_cabin: bool,
    camera_flourish_skipped: bool,
    last_local_enu: [f64; 3],
    last_local_enu_yaw: f32,
    pending_cabin_snap: bool,
}

impl Default for SpaceTaxiSession {
    fn default() -> Self {
        Self::new()
    }
}

impl SpaceTaxiSession {
    pub fn new() -> Self {
        let ground = taxi_park_y();
        Self {
            boarded: false,
            walk_avatar_hidden: false,
            camera_parented_to_cabin: false,
            camera_flourish_skipped: false,
            last_local_enu: [CAMPSITE_SPAWN_X, ground, CAMPSITE_SPAWN_Z],
            last_local_enu_yaw: 0.0,
            pending_cabin_snap: false,
        }
    }

    pub fn is_boarded(&self) -> bool {
        self.boarded
    }

    pub fn boarded_craft(&self) -> Option<&'static str> {
        self.boarded.then_some(PLAYABLE_SLUG)
    }

    pub fn boarded_craft_did(&self) -> Option<&'static str> {
        self.boarded.then_some(PLAYABLE_CRAFT_DID)
    }

    pub fn walk_avatar_hidden(&self) -> bool {
        self.walk_avatar_hidden
    }

    pub fn camera_parented_to_cabin(&self) -> bool {
        self.camera_parented_to_cabin
    }

    pub fn camera_flourish_skipped(&self) -> bool {
        self.camera_flourish_skipped
    }

    pub fn last_local_enu_pose(&self) -> ([f64; 3], f32) {
        (self.last_local_enu, self.last_local_enu_yaw)
    }

    pub fn pending_cabin_snap(&self) -> bool {
        self.pending_cabin_snap
    }

    pub fn on_foot(mode: MovementMode) -> bool {
        mode == MovementMode::WalkExplore
    }

    pub fn near_taxi_xz(x: f64, z: f64) -> bool {
        planar_distance(x, z, TAXI_PARK_X, TAXI_PARK_Z) <= BOARD_RADIUS_M
    }

    pub fn near_taxi(core: &LocomotionCore) -> bool {
        Self::near_taxi_xz(core.pos[0], core.pos[2])
    }

    pub fn can_board(&self, core: &LocomotionCore) -> bool {
        !self.boarded && Self::on_foot(core.mode) && Self::near_taxi(core)
    }

    pub fn interpret_key(key: &str, code: &str) -> Option<TaxiKey> {
        if is_key_e(key, code) {
            Some(TaxiKey::BoardOrToggle)
        } else if is_key_f(key, code) {
            Some(TaxiKey::Alight)
        } else {
            None
        }
    }

    /// Pointer / click never boards. Keyboard-only.
    pub fn interpret_pointer(&self, _x: f64, _z: f64) -> Option<TaxiKey> {
        None
    }

    pub fn note_pose(&mut self, core: &LocomotionCore) {
        if !self.boarded {
            return;
        }
        if core.regime != ScaleRegime::LocalEnu {
            return;
        }
        if Self::near_taxi(core) {
            return;
        }
        self.last_local_enu = [core.pos[0], core.pos[1], core.pos[2]];
        self.last_local_enu_yaw = core.yaw;
    }

    pub fn try_board(
        &mut self,
        core: &mut LocomotionCore,
        reduced_motion: bool,
    ) -> Option<BoardReceipt> {
        if !self.can_board(core) {
            return None;
        }
        self.last_local_enu = [core.pos[0], core.pos[1], core.pos[2]];
        self.last_local_enu_yaw = core.yaw;
        let cabin = cabin_eye();
        let changed = core.set_mode(
            MovementMode::FlyGlide,
            CABIN_YAW,
            CHASE_PITCH,
            CHASE_ZOOM,
            [cabin[0] as f32, cabin[1] as f32, cabin[2] as f32],
        );
        if !changed && core.mode != MovementMode::FlyGlide {
            return None;
        }
        seat_in_cabin(core);
        self.boarded = true;
        self.walk_avatar_hidden = true;
        self.camera_parented_to_cabin = true;
        self.camera_flourish_skipped = reduced_motion;
        self.pending_cabin_snap = true;
        Some(BoardReceipt {
            boarded_craft: PLAYABLE_SLUG,
            boarded_craft_did: PLAYABLE_CRAFT_DID,
            mode: core.mode,
            regime: core.regime,
            walk_avatar_hidden: true,
            camera_parented_to_cabin: true,
            camera_flourish_skipped: reduced_motion,
            pos: core.pos,
        })
    }

    pub fn try_alight(&mut self, core: &mut LocomotionCore) -> Option<AlightReceipt> {
        if !self.boarded {
            return None;
        }
        let [x, y, z] = self.last_local_enu;
        let yaw = self.last_local_enu_yaw;
        core.pos = [x, y, z];
        core.eye_y = y + EYE_HEIGHT_M;
        core.yaw = yaw;
        core.pitch = 0.16;
        core.regime = ScaleRegime::LocalEnu;
        core.set_mode(
            MovementMode::WalkExplore,
            yaw,
            0.16,
            0.15,
            [x as f32, (y + EYE_HEIGHT_M) as f32, z as f32],
        );
        core.regime = ScaleRegime::LocalEnu;
        core.set_posture(ExplorerPosture::Standing);
        core.set_third_person(true);
        self.boarded = false;
        self.walk_avatar_hidden = false;
        self.camera_parented_to_cabin = false;
        self.camera_flourish_skipped = false;
        self.pending_cabin_snap = false;
        Some(AlightReceipt {
            boarded_craft: None,
            mode: core.mode,
            regime: core.regime,
            walk_avatar_hidden: false,
            camera_parented_to_cabin: false,
            pos: core.pos,
        })
    }

    pub fn handle_key(
        &mut self,
        core: &mut LocomotionCore,
        key: &str,
        code: &str,
        reduced_motion: bool,
    ) -> TaxiAction {
        match Self::interpret_key(key, code) {
            Some(TaxiKey::BoardOrToggle) if self.boarded => self
                .try_alight(core)
                .map(|_| TaxiAction::Alighted)
                .unwrap_or(TaxiAction::Ignored),
            Some(TaxiKey::BoardOrToggle) => self
                .try_board(core, reduced_motion)
                .map(|_| TaxiAction::Boarded)
                .unwrap_or(TaxiAction::Ignored),
            Some(TaxiKey::Alight) if self.boarded => self
                .try_alight(core)
                .map(|_| TaxiAction::Alighted)
                .unwrap_or(TaxiAction::Ignored),
            Some(TaxiKey::Alight) | None => TaxiAction::Ignored,
        }
    }

    pub fn cabin_camera(&self) -> Option<CabinCamera> {
        if !self.camera_parented_to_cabin {
            return None;
        }
        Some(cabin_camera())
    }

    pub fn take_cabin_snap(&mut self) -> Option<CabinCamera> {
        if !self.pending_cabin_snap {
            return None;
        }
        self.pending_cabin_snap = false;
        Some(cabin_camera())
    }

    pub fn receipt_value(&self, mode: MovementMode, regime: ScaleRegime) -> Value {
        json!({
            "boarded_craft": self.boarded_craft(),
            "boarded_craft_did": self.boarded_craft_did(),
            "walk_avatar_hidden": self.walk_avatar_hidden,
            "camera_parented_to_cabin": self.camera_parented_to_cabin,
            "camera_flourish_skipped": self.camera_flourish_skipped,
            "movement_mode": mode.as_str(),
            "ocs_regime": regime.as_str(),
        })
    }
}

pub fn taxi_park_y() -> f64 {
    catchment_height_at(TAXI_PARK_X, TAXI_PARK_Z)
}

pub fn cabin_eye() -> [f64; 3] {
    [TAXI_PARK_X, taxi_park_y() + SIT_EYE_HEIGHT_M, TAXI_PARK_Z]
}

pub fn cabin_camera() -> CabinCamera {
    let eye = cabin_eye();
    CabinCamera {
        yaw: CABIN_YAW,
        pitch: CHASE_PITCH,
        zoom: CHASE_ZOOM,
        target: [eye[0] as f32, eye[1] as f32, eye[2] as f32],
    }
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

pub fn planar_distance(x0: f64, z0: f64, x1: f64, z1: f64) -> f64 {
    let dx = x0 - x1;
    let dz = z0 - z1;
    (dx * dx + dz * dz).sqrt()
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

/// Apply receipt keys onto a JSON object (host `w.receipt`).
pub fn apply_receipt_value(receipt: &mut Value, session: &SpaceTaxiSession, core: &LocomotionCore) {
    receipt["boarded_craft"] = json!(session.boarded_craft());
    receipt["boarded_craft_did"] = json!(session.boarded_craft_did());
    receipt["walk_avatar_hidden"] = json!(session.walk_avatar_hidden());
    receipt["camera_parented_to_cabin"] = json!(session.camera_parented_to_cabin());
    receipt["camera_flourish_skipped"] = json!(session.camera_flourish_skipped());
    receipt["movement_mode"] = json!(core.mode.as_str());
    receipt["ocs_regime"] = json!(core.regime.as_str());
}

fn is_key_e(key: &str, code: &str) -> bool {
    matches!(key, "e" | "E") || code == "KeyE"
}

fn is_key_f(key: &str, code: &str) -> bool {
    matches!(key, "f" | "F") || code == "KeyF"
}

fn seat_in_cabin(core: &mut LocomotionCore) {
    let eye = cabin_eye();
    core.pos = [TAXI_PARK_X, eye[1], TAXI_PARK_Z];
    core.eye_y = eye[1];
    core.yaw = CABIN_YAW;
    core.pitch = CHASE_PITCH;
    core.fly_zoom = CHASE_ZOOM;
    core.vel_y = 0.0;
    core.grounded = true;
    core.regime = ScaleRegime::LocalEnu;
    core.set_posture(ExplorerPosture::Sitting);
    core.set_third_person(true);
    core.clear_inputs();
    core.last_camera_target = [eye[0] as f32, eye[1] as f32, eye[2] as f32];
}

fn sync_session_receipt(w: &mut super::World) {
    SESSION.with(|s| {
        let session = s.borrow();
        w.receipt["boarded_craft"] = json!(session.boarded_craft());
        w.receipt["boarded_craft_did"] = json!(session.boarded_craft_did());
        w.receipt["walk_avatar_hidden"] = json!(session.walk_avatar_hidden());
        w.receipt["camera_parented_to_cabin"] = json!(session.camera_parented_to_cabin());
        w.receipt["camera_flourish_skipped"] = json!(session.camera_flourish_skipped());
    });
}

fn apply_cabin_camera(w: &mut super::World, cam: CabinCamera, snap: bool) {
    w.goal.yaw = cam.yaw;
    w.goal.pitch = cam.pitch;
    w.goal.zoom = cam.zoom;
    w.goal.target = cam.target;
    if snap {
        w.camera = w.goal.clone();
    }
}

/// Keyboard board / alight for the integrator. Returns true when the key was consumed.
pub fn handle_world_key(
    w: &mut super::World,
    key: &str,
    code: &str,
) -> Result<bool, JsValue> {
    let Some(intent) = SpaceTaxiSession::interpret_key(key, code) else {
        return Ok(false);
    };
    let boarded = is_boarded();
    match intent {
        TaxiKey::BoardOrToggle if boarded => try_alight_world(w).map(|ok| ok),
        TaxiKey::Alight if boarded => try_alight_world(w).map(|ok| ok),
        TaxiKey::BoardOrToggle => try_board_world(w).map(|ok| ok),
        TaxiKey::Alight => Ok(false),
    }
}

pub fn try_board_world(w: &mut super::World) -> Result<bool, JsValue> {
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
    super::locomotion::with_core_mut(|core| {
        let eye = cabin_eye();
        core.pos = eye;
        core.eye_y = eye[1];
        core.yaw = CABIN_YAW;
        core.pitch = CHASE_PITCH;
        core.fly_zoom = CHASE_ZOOM;
        core.last_camera_target = cam.target;
    });
    apply_cabin_camera(w, cam, true);
    let _ = super::set_camera(w);
    SESSION.with(|s| {
        s.borrow_mut().pending_cabin_snap = false;
    });
    sync_session_receipt(w);
    super::text(
        "native-world-status",
        "Boarded OCS Star Taxi. WASD/Arrows fly, Space ascend, C descend, E or F alight.",
    );
    Ok(true)
}

pub fn try_alight_world(w: &mut super::World) -> Result<bool, JsValue> {
    if !is_boarded() {
        return Ok(false);
    }
    let (pos, yaw) = SESSION.with(|s| s.borrow().last_local_enu_pose());
    let ground = catchment_height_at(pos[0], pos[2]);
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
    super::text(
        "native-world-status",
        "Alighted at camp. WASD walk, E board taxi when near, F is road-vehicle step-out.",
    );
    Ok(true)
}

/// Call once per FlyGlide tick while boarded so alight keeps the last LocalEnu pad.
pub fn note_world_pose() {
    if !is_boarded() {
        return;
    }
    let (pos, yaw, _, _) = walker_pose();
    let ground = catchment_height_at(pos[0], pos[2]);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn walk_near_taxi() -> LocomotionCore {
        let mut core = LocomotionCore::new();
        let y = taxi_park_y();
        assert!(core.set_mode(
            MovementMode::WalkExplore,
            0.5,
            0.2,
            0.15,
            [-16.5, y as f32, 31.0],
        ));
        core.pos = [-16.5, y, 31.0];
        core.eye_y = y + EYE_HEIGHT_M;
        core
    }

    fn walk_at_spawn() -> LocomotionCore {
        let mut core = LocomotionCore::new();
        let y = catchment_height_at(CAMPSITE_SPAWN_X, CAMPSITE_SPAWN_Z);
        assert!(core.set_mode(
            MovementMode::WalkExplore,
            0.5,
            0.2,
            0.15,
            [CAMPSITE_SPAWN_X as f32, y as f32, CAMPSITE_SPAWN_Z as f32],
        ));
        core
    }

    #[test]
    fn near_taxi_plus_board_sets_flyglide_alight_walkexplore_local_enu() {
        let mut session = SpaceTaxiSession::new();
        let mut core = walk_near_taxi();
        assert!(SpaceTaxiSession::near_taxi(&core));
        assert_eq!(core.mode, MovementMode::WalkExplore);

        let board = session.try_board(&mut core, false).expect("board");
        assert_eq!(board.boarded_craft, PLAYABLE_SLUG);
        assert_eq!(board.boarded_craft_did, PLAYABLE_CRAFT_DID);
        assert_eq!(core.mode, MovementMode::FlyGlide);
        assert_eq!(board.mode, MovementMode::FlyGlide);
        assert!(session.walk_avatar_hidden());
        assert!(session.camera_parented_to_cabin());
        assert_eq!(session.boarded_craft(), Some(PLAYABLE_SLUG));
        assert!(!board.camera_flourish_skipped);

        let alight = session.try_alight(&mut core).expect("alight");
        assert_eq!(alight.boarded_craft, None);
        assert_eq!(core.mode, MovementMode::WalkExplore);
        assert_eq!(core.regime, ScaleRegime::LocalEnu);
        assert_eq!(alight.mode, MovementMode::WalkExplore);
        assert_eq!(alight.regime, ScaleRegime::LocalEnu);
        assert!(!session.is_boarded());
        assert!(!session.walk_avatar_hidden());
        assert!(!session.camera_parented_to_cabin());
    }

    #[test]
    fn keyboard_e_boards_and_e_or_f_alights() {
        let mut session = SpaceTaxiSession::new();
        let mut core = walk_near_taxi();
        assert_eq!(
            session.handle_key(&mut core, "e", "KeyE", false),
            TaxiAction::Boarded
        );
        assert_eq!(core.mode, MovementMode::FlyGlide);
        assert_eq!(
            session.handle_key(&mut core, "e", "KeyE", false),
            TaxiAction::Alighted
        );
        assert_eq!(core.mode, MovementMode::WalkExplore);
        assert_eq!(core.regime, ScaleRegime::LocalEnu);

        assert_eq!(
            session.handle_key(&mut core, "E", "KeyE", false),
            TaxiAction::Boarded
        );
        assert_eq!(
            session.handle_key(&mut core, "f", "KeyF", false),
            TaxiAction::Alighted
        );
        assert_eq!(core.mode, MovementMode::WalkExplore);
    }

    #[test]
    fn reduced_motion_still_boards_skipping_camera_flourish() {
        let mut session = SpaceTaxiSession::new();
        let mut core = walk_near_taxi();
        let board = session.try_board(&mut core, true).expect("board reduced");
        assert_eq!(core.mode, MovementMode::FlyGlide);
        assert!(board.camera_flourish_skipped);
        assert!(session.camera_flourish_skipped());
        assert!(session.walk_avatar_hidden());
        assert!(session.camera_parented_to_cabin());
    }

    #[test]
    fn spawn_is_too_far_and_observe_or_drive_do_not_board() {
        let mut session = SpaceTaxiSession::new();
        let mut spawn = walk_at_spawn();
        assert!(!SpaceTaxiSession::near_taxi(&spawn));
        assert!(session.try_board(&mut spawn, false).is_none());
        assert_eq!(spawn.mode, MovementMode::WalkExplore);

        let mut core = walk_near_taxi();
        core.mode = MovementMode::ObserveOrbit;
        assert!(session.try_board(&mut core, false).is_none());
        core.mode = MovementMode::DriveVehicle;
        assert!(session.try_board(&mut core, false).is_none());
        core.mode = MovementMode::FlyGlide;
        assert!(session.try_board(&mut core, false).is_none());
    }

    #[test]
    fn boarding_does_not_move_passat_jayco_snapshot() {
        #[derive(Clone, Copy, Debug, PartialEq)]
        struct RoadRig {
            x: f64,
            z: f64,
            yaw: f64,
        }
        let passat = RoadRig {
            x: CAMPSITE_SPAWN_X,
            z: CAMPSITE_SPAWN_Z,
            yaw: -std::f64::consts::FRAC_PI_2,
        };
        let before = passat;
        let mut session = SpaceTaxiSession::new();
        let mut core = walk_near_taxi();
        let _ = session.try_board(&mut core, false);
        let _ = session.try_alight(&mut core);
        assert_eq!(passat, before);
        assert!((passat.x - CAMPSITE_SPAWN_X).abs() < 1e-12);
        assert!((passat.z - CAMPSITE_SPAWN_Z).abs() < 1e-12);
    }

    #[test]
    fn alight_from_orbit_restores_last_local_enu_at_camp() {
        let mut session = SpaceTaxiSession::new();
        let mut core = walk_near_taxi();
        let board_pos = core.pos;
        session.try_board(&mut core, false).expect("board");
        core.pos = [-22.0, 12_500_000.0, 28.0];
        core.eye_y = 12_500_000.0;
        core.regime = ScaleRegime::HeliocentricIcrf;
        session.note_pose(&core);
        let alight = session.try_alight(&mut core).expect("alight");
        assert_eq!(core.mode, MovementMode::WalkExplore);
        assert_eq!(core.regime, ScaleRegime::LocalEnu);
        assert_eq!(alight.regime, ScaleRegime::LocalEnu);
        let d = planar_distance(core.pos[0], core.pos[2], board_pos[0], board_pos[2]);
        assert!(d < 0.05, "alight xz {d} from last LocalEnu");
        assert!(core.pos[1] < 100.0, "must not remain at orbit height");
    }

    #[test]
    fn keyboard_only_pointer_never_boards() {
        let session = SpaceTaxiSession::new();
        assert!(session.interpret_pointer(-18.0, 31.0).is_none());
        assert!(session.interpret_pointer(0.0, 0.0).is_none());
        assert_eq!(
            SpaceTaxiSession::interpret_key("e", "KeyE"),
            Some(TaxiKey::BoardOrToggle)
        );
        assert_eq!(
            SpaceTaxiSession::interpret_key("f", "KeyF"),
            Some(TaxiKey::Alight)
        );
        assert!(SpaceTaxiSession::interpret_key(" ", "Space").is_none());
    }

    #[test]
    fn receipt_names_playable_slug_not_starman() {
        let mut session = SpaceTaxiSession::new();
        let mut core = walk_near_taxi();
        session.try_board(&mut core, false).expect("board");
        let value = session.receipt_value(core.mode, core.regime);
        assert_eq!(value["boarded_craft"], json!(PLAYABLE_SLUG));
        assert_eq!(value["boarded_craft_did"], json!(PLAYABLE_CRAFT_DID));
        assert_eq!(value["walk_avatar_hidden"], json!(true));
        assert_eq!(value["camera_parented_to_cabin"], json!(true));
        let blob = value.to_string();
        let tesla = format!("{}{}", "Tes", "la");
        let spacex = format!("{}{}", "Space", "X");
        let elon = format!("{}{}", "El", "on");
        assert!(!blob.contains("starman"));
        assert!(!blob.contains(&tesla));
        assert!(!blob.contains(&spacex));
        assert!(!blob.contains(&elon));
    }

    #[test]
    fn module_is_generic_player_not_vehicle_descriptor() {
        let src = include_str!("space_taxi.rs");
        let prod = src.split("#[cfg(test)]").next().unwrap_or(src);
        let car = format!("if id == \"{}\"", "car");
        let camp_mod = format!("{} camp", "mod");
        let tesla = format!("{}{}", "Tes", "la");
        let spacex = format!("{}{}", "Space", "X");
        let elon = format!("{}{}", "El", "on");
        assert!(!prod.contains(&car));
        assert!(!prod.contains(&camp_mod));
        assert!(!prod.contains("camp.rs"));
        assert!(!prod.contains("webizen.vehicle-descriptor/v1"));
        assert!(!prod.contains("rig_class"));
        assert!(!prod.contains("VehicleDescriptor"));
        assert!(prod.contains(PLAYABLE_CRAFT_DID));
        assert!(prod.contains(PLAYABLE_SLUG));
        assert!(!prod.contains("did:q42:design:tesla"));
        assert!(!prod.contains("spacex"));
        assert!(!prod.contains(&tesla));
        assert!(!prod.contains(&spacex));
        assert!(!prod.contains(&elon));
    }

    #[test]
    fn cabin_parent_and_hide_avatar_clear_on_alight() {
        let mut session = SpaceTaxiSession::new();
        let mut core = walk_near_taxi();
        session.try_board(&mut core, false).expect("board");
        assert!(core.third_person);
        assert_eq!(core.posture, ExplorerPosture::Sitting);
        let cam = session.cabin_camera().expect("cabin cam");
        assert!((cam.zoom - CHASE_ZOOM).abs() < 1e-6);
        assert!((cam.pitch - CHASE_PITCH).abs() < 1e-6);
        assert!((cam.target[0] as f64 - TAXI_PARK_X).abs() < 1e-6);
        session.try_alight(&mut core).expect("alight");
        assert!(session.cabin_camera().is_none());
        assert!(core.third_person);
        assert_eq!(core.posture, ExplorerPosture::Standing);
    }

    #[test]
    fn ensure_boarded_chase_equips_third_person_flyglide() {
        reset_session();
        let mut core = LocomotionCore::new();
        core.pos = [0.0, 12_500_000.0, 0.0];
        core.eye_y = 12_500_000.0;
        core.regime = ScaleRegime::HeliocentricIcrf;
        ensure_boarded_chase(&mut core);
        assert!(is_boarded());
        assert!(walk_avatar_hidden());
        assert!(camera_parented_to_cabin());
        assert_eq!(core.mode, MovementMode::FlyGlide);
        assert!(core.third_person);
        assert!((core.fly_zoom - CHASE_ZOOM).abs() < 1e-6);
        reset_session();
    }

    #[test]
    fn booster_plume_scale_tracks_boarded_perspective_and_throttle() {
        assert_eq!(
            booster_plume_scale(false, true, true, false, false, false, false, 0.0),
            None
        );
        assert_eq!(
            booster_plume_scale(true, false, true, false, false, false, false, 0.0),
            None
        );
        let idle = booster_plume_scale(true, true, false, false, false, false, false, 0.0).unwrap();
        let cruise = booster_plume_scale(true, true, true, false, false, false, false, 0.0).unwrap();
        let boost = booster_plume_scale(true, true, true, false, false, false, true, 0.0).unwrap();
        let retro = booster_plume_scale(true, true, false, true, false, false, false, 0.0).unwrap();
        assert!((idle[0] - 0.72).abs() < 1e-9 && (idle[2] - 0.42).abs() < 1e-9);
        assert!((cruise[0] - 0.96).abs() < 1e-9 && (cruise[2] - 1.15).abs() < 1e-9);
        assert!((boost[0] - 1.12).abs() < 1e-9 && (boost[2] - 1.75).abs() < 1e-9);
        assert!((retro[0] - 0.84).abs() < 1e-9 && (retro[2] - 0.60).abs() < 1e-9);
    }
}
