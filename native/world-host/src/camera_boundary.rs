//! Ground-boundary enforcement for orbit, chase, walk, and low-altitude flight cameras.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Guarantees that in terrestrial `LocalEnu` scenes, the camera target, 5 sightline stations
//! (`t = 0.25, 0.50, 0.68, 0.85, 1.0`), and resolved camera eye `[x, y, z]` never clip below
//! the local ground/water surface elevation `ground_at(x, z) + min_clearance_m`.

/// Default minimum camera eye clearance above local terrain/water surface (metres).
pub const DEFAULT_CAMERA_GROUND_CLEARANCE_M: f64 = 0.55;

/// Reduced minimum clearance when Rhizosphere X-Ray cutaway is active (metres).
pub const RHIZOSPHERE_CAMERA_CLEARANCE_M: f64 = 0.18;

/// Maximum automatic upward pitch elevation used to clear rising hillslopes (radians, ~79 deg).
const MAX_SLOPE_CLEARANCE_PITCH_RAD: f64 = 1.38;

/// Resolved ground-safe orbit camera parameters matching `QualiaPortal::set_camera_target`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClampedOrbitCamera {
    pub target: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
    pub eye: [f64; 3],
    pub clamped: bool,
}

/// World-space eye `[x, y, z]` matching `QualiaPortal::set_camera_target` & `policy::Camera::place`.
#[inline]
pub fn orbit_eye_xyz(target: [f64; 3], yaw: f64, pitch: f64, distance: f64) -> [f64; 3] {
    let horiz = distance * pitch.cos();
    [
        target[0] + horiz * yaw.sin(),
        target[1] + distance * pitch.sin(),
        target[2] + horiz * yaw.cos(),
    ]
}

/// Enforce ground-boundary constraints on an orbit/chase/walk camera `(target, yaw, pitch, distance)`.
///
/// 1. Ensures `target[1] >= ground_at(target[0], target[2]) + target_clearance` (preventing pan/target
///    submergence into hills).
/// 2. Evaluates 5 sightline stations (`t = 0.25, 0.50, 0.68, 0.85, 1.0`) from `target` to `eye`,
///    smoothly raising `pitch` over rising slopes, cut-banks, and river boulders without altering
///    `distance` when pitching suffices.
/// 3. If an extreme cliff behind the camera exceeds `target[1] + distance * sin(MAX_SLOPE_CLEARANCE_PITCH_RAD)`,
///    lifts `target[1]` so `eye[1] >= ground_at(eye[0], eye[2]) + min_clearance_m` holds unconditionally.
pub fn clamp_orbit_camera_above_ground<F>(
    target: [f64; 3],
    yaw: f64,
    pitch: f64,
    distance: f64,
    min_clearance_m: f64,
    ground_at: F,
) -> ClampedOrbitCamera
where
    F: Fn(f64, f64) -> f64,
{
    let clearance = if min_clearance_m.is_finite() {
        min_clearance_m.max(0.05)
    } else {
        DEFAULT_CAMERA_GROUND_CLEARANCE_M
    };
    let yaw_f = if yaw.is_finite() { yaw } else { 0.0 };
    let mut pitch_f = if pitch.is_finite() {
        pitch.clamp(-1.35, 1.45)
    } else {
        0.18
    };
    let dist_f = if distance.is_finite() {
        distance.clamp(0.08, 10_000.0)
    } else {
        3.4
    };
    let tx = if target[0].is_finite() { target[0] } else { 0.0 };
    let mut ty = if target[1].is_finite() { target[1] } else { 1.65 };
    let tz = if target[2].is_finite() { target[2] } else { 0.0 };

    let mut clamped = false;

    // 1. Keep look-at target above local ground/water datum.
    let g_target = ground_at(tx, tz);
    let min_target_y = g_target + (clearance * 0.65).max(0.22);
    if g_target.is_finite() && ty < min_target_y {
        ty = min_target_y;
        clamped = true;
    }

    // 2. Multi-sample sightline ray & eye slope-clearance solver (3 fixed-point passes).
    let max_sin = MAX_SLOPE_CLEARANCE_PITCH_RAD.sin();
    for _ in 0..3 {
        let horiz = dist_f * pitch_f.cos();
        let mut req_pitch = pitch_f;
        for t in [0.25_f64, 0.50_f64, 0.68_f64, 0.85_f64, 1.0_f64] {
            let sx = tx + t * horiz * yaw_f.sin();
            let sz = tz + t * horiz * yaw_f.cos();
            let g = ground_at(sx, sz);
            if !g.is_finite() {
                continue;
            }
            let local_clear = clearance * (0.50 + 0.50 * t);
            let req_y = g + local_clear;
            let ray_y = ty + t * dist_f * pitch_f.sin();
            if ray_y + 1e-5 < req_y {
                clamped = true;
                let needed_sin = (req_y - ty) / (t * dist_f).max(0.05);
                let next_p = if needed_sin >= max_sin {
                    MAX_SLOPE_CLEARANCE_PITCH_RAD
                } else if needed_sin <= -max_sin {
                    -MAX_SLOPE_CLEARANCE_PITCH_RAD
                } else {
                    needed_sin.asin()
                };
                if next_p > req_pitch {
                    req_pitch = next_p;
                }
            }
        }
        if (req_pitch - pitch_f).abs() < 1e-5 {
            break;
        }
        pitch_f = req_pitch;
    }

    // 3. Unconditional final eye clearance guarantee for vertical escarpments/cliffs.
    let mut eye = orbit_eye_xyz([tx, ty, tz], yaw_f, pitch_f, dist_f);
    let g_eye = ground_at(eye[0], eye[2]);
    if g_eye.is_finite() && eye[1] + 1e-5 < g_eye + clearance {
        clamped = true;
        ty += (g_eye + clearance) - eye[1];
        eye = orbit_eye_xyz([tx, ty, tz], yaw_f, pitch_f, dist_f);
    }

    ClampedOrbitCamera {
        target: [tx, ty, tz],
        yaw: yaw_f,
        pitch: pitch_f,
        distance: dist_f,
        eye,
        clamped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn third_person_negative_pitch_clamps_above_flat_ground() {
        let res = clamp_orbit_camera_above_ground(
            [0.0, 1.65, 0.0],
            0.0,
            -0.85,
            4.2,
            DEFAULT_CAMERA_GROUND_CLEARANCE_M,
            |_, _| 0.0,
        );
        assert!(res.clamped);
        assert!(
            res.eye[1] >= DEFAULT_CAMERA_GROUND_CLEARANCE_M - 1e-4,
            "eye Y ({:.3}) must respect flat ground clearance",
            res.eye[1]
        );
    }

    #[test]
    fn intermediate_ridge_crest_between_target_and_eye_lifts_camera() {
        let ridge = |_x: f64, z: f64| {
            let d = (z - 6.0).abs();
            if d < 2.5 {
                4.8 * (1.0 - d / 2.5)
            } else {
                0.0
            }
        };
        let res = clamp_orbit_camera_above_ground(
            [0.0, 1.5, 0.0],
            0.0,
            0.08,
            12.0,
            DEFAULT_CAMERA_GROUND_CLEARANCE_M,
            ridge,
        );
        assert!(res.clamped, "intermediate ridge between target and eye must trigger clamp");
        assert!(res.pitch > 0.35, "camera must pitch above intermediate ridge, got {}", res.pitch);
        let g_eye = ridge(res.eye[0], res.eye[2]);
        assert!(res.eye[1] >= g_eye + DEFAULT_CAMERA_GROUND_CLEARANCE_M - 1e-4);
    }

    #[test]
    fn panned_underground_target_and_steep_escarpment_stay_above_terrain() {
        let escarpment = |x: f64, z: f64| 12.0 + 0.85 * x.max(0.0) + 0.65 * z.max(0.0);
        let res = clamp_orbit_camera_above_ground(
            [20.0, 2.0, 15.0],
            0.6,
            0.05,
            18.0,
            DEFAULT_CAMERA_GROUND_CLEARANCE_M,
            escarpment,
        );
        assert!(res.clamped);
        let g_tgt = escarpment(res.target[0], res.target[2]);
        let g_eye = escarpment(res.eye[0], res.eye[2]);
        assert!(
            res.target[1] >= g_tgt + 0.22 - 1e-3,
            "target Y ({:.2}) must rise above escarpment ({:.2})",
            res.target[1],
            g_tgt
        );
        assert!(
            res.eye[1] >= g_eye + DEFAULT_CAMERA_GROUND_CLEARANCE_M - 1e-3,
            "eye Y ({:.2}) must clear escarpment ({:.2})",
            res.eye[1],
            g_eye
        );
    }
}
