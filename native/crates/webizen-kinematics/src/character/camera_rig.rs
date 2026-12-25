//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! 1st-person / 3rd-person human explorer camera rig and avatar proximity ramps.

use super::skl2_skeleton::EYE_HEIGHT_M;

/// Minimum vertical clearance of the 3rd-person chase camera above terrain.
pub const THIRD_PERSON_TERRAIN_CLEARANCE_M: f32 = 0.35;

/// Default 3rd-person chase distance behind the right shoulder in metres.
pub const DEFAULT_CHASE_DISTANCE_M: f32 = 3.4;

/// Outer chase distance where smooth head-proximity fade/offset begins (`0.85 m`, `WP-43`).
pub const AVATAR_RAMP_OUTER_ZOOM_M: f32 = 0.85;

/// Inner chase distance where the avatar stows completely (`0.35 m`, `WP-43`).
pub const AVATAR_RAMP_INNER_ZOOM_M: f32 = 0.35;

/// Camera perspective for the playable human explorer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CameraPerspective {
    FirstPerson,
    #[default]
    ThirdPersonChase,
}

impl CameraPerspective {
    pub const fn toggle(self) -> Self {
        match self {
            Self::FirstPerson => Self::ThirdPersonChase,
            Self::ThirdPersonChase => Self::FirstPerson,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FirstPerson => "first-person",
            Self::ThirdPersonChase => "third-person-chase",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::FirstPerson => "1st Person",
            Self::ThirdPersonChase => "3rd Person",
        }
    }

    pub fn from_third_person_flag(third_person: bool) -> Self {
        if third_person {
            Self::ThirdPersonChase
        } else {
            Self::FirstPerson
        }
    }
}

/// Solved 1st-person or 3rd-person chase camera rig.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterCameraRig {
    pub perspective: CameraPerspective,
    pub eye_pos: [f32; 3],
    pub target_pos: [f32; 3],
    pub orbit_zoom: f32,
    pub terrain_clamped: bool,
}

/// Compute 1st-person eye position (`+1.65 m`) or 3rd-person chase camera
/// (behind & above right shoulder, clamped above `terrain_height(x, z) + 0.35 m`).
///
/// Uses `locomotion.rs` heading convention:
/// forward XZ = `[-sin(yaw), -cos(yaw)]`, right XZ = `[cos(yaw), -sin(yaw)]`.
pub fn compute_character_camera<F>(
    perspective: CameraPerspective,
    char_pos: [f32; 3],
    yaw: f32,
    pitch: f32,
    chase_distance_m: f32,
    terrain_height_fn: F,
) -> CharacterCameraRig
where
    F: Fn(f32, f32) -> f32,
{
    let sin_y = yaw.sin();
    let cos_y = yaw.cos();
    let fwd_x = -sin_y;
    let fwd_z = -cos_y;
    let right_x = cos_y;
    let right_z = -sin_y;

    match perspective {
        CameraPerspective::FirstPerson => {
            let eye_pos = [char_pos[0], char_pos[1] + EYE_HEIGHT_M, char_pos[2]];
            let cos_p = pitch.cos();
            let sin_p = pitch.sin();
            let target_pos = [
                eye_pos[0] + fwd_x * cos_p,
                eye_pos[1] - sin_p,
                eye_pos[2] + fwd_z * cos_p,
            ];
            CharacterCameraRig {
                perspective,
                eye_pos,
                target_pos,
                orbit_zoom: 0.05,
                terrain_clamped: false,
            }
        }
        CameraPerspective::ThirdPersonChase => {
            let dist = if chase_distance_m.is_finite() {
                chase_distance_m.clamp(0.45, 14.0)
            } else {
                DEFAULT_CHASE_DISTANCE_M
            };
            let shoulder_right_m = 0.36;
            let shoulder_up_m = EYE_HEIGHT_M - 0.10;
            let target_pos = [
                char_pos[0] + right_x * shoulder_right_m,
                char_pos[1] + shoulder_up_m,
                char_pos[2] + right_z * shoulder_right_m,
            ];

            let horiz = dist * pitch.cos().max(0.25);
            let cam_x = target_pos[0] - fwd_x * horiz;
            let cam_z = target_pos[2] - fwd_z * horiz;
            let raw_y = target_pos[1] + 0.42 + dist * pitch.sin().clamp(-0.65, 0.85);
            let terrain_y = terrain_height_fn(cam_x, cam_z);
            let min_y = if terrain_y.is_finite() {
                terrain_y + THIRD_PERSON_TERRAIN_CLEARANCE_M
            } else {
                raw_y
            };
            let terrain_clamped = raw_y < min_y;
            let cam_y = raw_y.max(min_y);

            CharacterCameraRig {
                perspective,
                eye_pos: [cam_x, cam_y, cam_z],
                target_pos,
                orbit_zoom: dist,
                terrain_clamped,
            }
        }
    }
}

/// Smooth `C^1` Hermite proximity `(scale_multiplier, vertical_offset_m)` ramp across
/// `0.85 m -> 0.35 m`, replacing the abrupt `< 0.62 m` binary avatar pop (`WP-43`).
/// Returns `(0.0, -0.55)` when `!third_person` or `active_walk_zoom <= 0.35 m`.
#[inline]
pub fn avatar_proximity_ramp_for_zoom(third_person: bool, active_walk_zoom: f32) -> (f32, f32) {
    if !third_person || !active_walk_zoom.is_finite() || active_walk_zoom <= AVATAR_RAMP_INNER_ZOOM_M {
        return (0.0, -0.55);
    }
    if active_walk_zoom >= AVATAR_RAMP_OUTER_ZOOM_M {
        return (1.0, 0.0);
    }
    let t = ((active_walk_zoom - AVATAR_RAMP_INNER_ZOOM_M)
        / (AVATAR_RAMP_OUTER_ZOOM_M - AVATAR_RAMP_INNER_ZOOM_M))
        .clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);
    (0.22 + 0.78 * smooth, -(1.0 - smooth) * 0.55)
}

/// Backward-compatible boolean visibility check (`true` when `avatar_proximity_ramp_for_zoom` > 0).
#[inline]
pub fn avatar_visibility_for_zoom(third_person: bool, active_walk_zoom: f32) -> bool {
    third_person && active_walk_zoom.is_finite() && active_walk_zoom >= 0.62
}
