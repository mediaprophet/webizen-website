// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! OCS Star Taxi constants, receipts, and `SpaceTaxiSession` board/alight state machine.

use crate::runtime::locomotion::{
    terrain_height_at, ExplorerPosture, LocomotionCore, MovementMode, EYE_HEIGHT_M,
    SIT_EYE_HEIGHT_M,
};
use crate::runtime::ocs_frames::ScaleRegime;
use crate::runtime::stellar_octree::{
    format_warp_speed_label, log_speed_from_slider, superluminal_warp_speed_mps,
};
use serde_json::{json, Value};
use std::f32::consts::FRAC_PI_2;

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
    pub(super) boarded: bool,
    pub(super) walk_avatar_hidden: bool,
    pub(super) camera_parented_to_cabin: bool,
    pub(super) camera_flourish_skipped: bool,
    pub(super) last_local_enu: [f64; 3],
    pub(super) last_local_enu_yaw: f32,
    pub(super) pending_cabin_snap: bool,
    pub(super) warp_throttle_01: f64,
    pub(super) last_warp_speed_mps: f64,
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
            warp_throttle_01: 0.0,
            last_warp_speed_mps: 0.0,
        }
    }

    pub fn set_warp_throttle(&mut self, throttle_01: f64) {
        self.warp_throttle_01 = if throttle_01.is_finite() {
            throttle_01.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    pub fn warp_throttle(&self) -> f64 {
        self.warp_throttle_01
    }

    pub fn last_warp_speed_mps(&self) -> f64 {
        self.last_warp_speed_mps
    }

    /// Evaluate the smooth logarithmic/exponential super-luminal warp speed law (`10 m/s -> c -> kpc/s`).
    pub fn compute_warp_speed_mps(
        &mut self,
        nearest_body_dist_m: f64,
        sprint_boost: bool,
    ) -> f64 {
        let spd = superluminal_warp_speed_mps(
            self.warp_throttle_01,
            nearest_body_dist_m,
            sprint_boost,
        );
        self.last_warp_speed_mps = spd;
        spd
    }

    /// Set warp speed directly from a normalized logarithmic slider `[0, 1]` (`10 m/s -> kpc/s`).
    pub fn set_warp_speed_from_slider(&mut self, u01: f64) -> f64 {
        self.set_warp_throttle(u01);
        let spd = log_speed_from_slider(u01);
        self.last_warp_speed_mps = spd;
        spd
    }

    pub fn warp_speed_label(&self) -> String {
        format_warp_speed_label(self.last_warp_speed_mps)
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
        self.warp_throttle_01 = 0.0;
        self.last_warp_speed_mps = 0.0;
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
            "warp_throttle_01": self.warp_throttle_01,
            "warp_speed_mps": self.last_warp_speed_mps,
            "warp_speed_label": self.warp_speed_label(),
        })
    }
}

pub fn taxi_park_y() -> f64 {
    terrain_height_at(TAXI_PARK_X, TAXI_PARK_Z)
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

pub fn planar_distance(x0: f64, z0: f64, x1: f64, z1: f64) -> f64 {
    let dx = x0 - x1;
    let dz = z0 - z1;
    (dx * dx + dz * dz).sqrt()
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
