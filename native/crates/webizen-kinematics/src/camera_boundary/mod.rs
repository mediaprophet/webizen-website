//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Ground-boundary and 3D spring-arm occlusion enforcement for orbit, chase, walk, and flight cameras.
//!
//! Pulls camera `distance` smoothly inward along the sightline when terrain slopes, cliffs,
//! buildings, camper trailers, or tree trunks intersect the spring-arm ray — preserving the
//! user's `pitch` and `target` without violent overhead pitch-whip or inside-wall blindness.

pub mod constraints;

#[cfg(test)]
mod tests;

pub use constraints::{
    clamp_orbit_camera_above_ground, resolve_spring_arm_occlusion, CameraObstacle3d,
};

/// Default minimum camera eye clearance above local terrain/water surface for 3rd-person/orbit rigs (metres).
pub const DEFAULT_CAMERA_GROUND_CLEARANCE_M: f64 = 0.50;

/// Reduced minimum clearance when Rhizosphere X-Ray cutaway is active (metres).
pub const RHIZOSPHERE_CAMERA_CLEARANCE_M: f64 = 0.18;

/// Minimal safety floor for 1st-person eye and rigid vehicle cockpit/bonnet mounts (metres).
pub const FIRST_PERSON_SAFETY_CLEARANCE_M: f64 = 0.12;

/// Minimum pulled-in spring-arm distance before gentle pitch assist engages (metres).
pub const MIN_SPRING_ARM_DISTANCE_M: f64 = 0.35;

/// Sphere-cast whisker padding around the camera lens against 3D solid obstacles (metres).
pub const SPRING_ARM_WHISKER_RADIUS_M: f64 = 0.22;

/// Outer distance (metres) where 3rd-person avatar Blue-Noise proximity fade begins (`WP-42`).
pub const AVATAR_PROXIMITY_FADE_OUTER_M: f32 = 0.85;

/// Inner distance (metres) where 3rd-person avatar proximity fade reaches zero opacity (`WP-42`).
pub const AVATAR_PROXIMITY_FADE_INNER_M: f32 = 0.35;

/// Resolved ground- and obstacle-safe orbit camera parameters matching `QualiaPortal::set_camera_target`.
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

/// Build a unit 6-DOF camera quaternion `[qx, qy, qz, qw]` from `(yaw, pitch, roll)` in radians,
/// matching `QualiaPortal::set_camera_pose_6dof` (`identity` looks along `-Z`, `+Y` up, `+X` right;
/// positive `pitch` elevates eye above target looking downward, positive `roll` banks right wing down).
#[inline]
pub fn pose_6dof_quat_from_yaw_pitch_roll(yaw: f32, pitch: f32, roll: f32) -> [f32; 4] {
    let y = if yaw.is_finite() { yaw } else { 0.0 };
    let p = if pitch.is_finite() { -pitch } else { 0.0 };
    let r = if roll.is_finite() { -roll } else { 0.0 };
    let (sy, cy) = (0.5 * y).sin_cos();
    let (sp, cp) = (0.5 * p).sin_cos();
    let (sr, cr) = (0.5 * r).sin_cos();
    // Intrinsic q = q_y(y) * q_x(-pitch) * q_z(-roll)
    let qx = cy * sp * cr + sy * cp * sr;
    let qy = sy * cp * cr - cy * sp * sr;
    let qz = cy * cp * sr - sy * sp * cr;
    let qw = cy * cp * cr + sy * sp * sr;
    let n2 = qx * qx + qy * qy + qz * qz + qw * qw;
    if n2.is_finite() && n2 > 1.0e-12 {
        let inv = 1.0 / n2.sqrt();
        [qx * inv, qy * inv, qz * inv, qw * inv]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// C1 cubic smoothstep $3u^2 - 2u^3$ on $[0, 1]$.
#[inline]
pub fn smoothstep_c1_f32(u: f32) -> f32 {
    if !u.is_finite() {
        return 1.0;
    }
    let t = u.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth C1 avatar proximity opacity factor (`0.0` at `<= 0.35 m`, `1.0` at `>= 0.85 m`).
#[inline]
pub fn avatar_proximity_fade_alpha(camera_to_head_dist_m: f32) -> f32 {
    if !camera_to_head_dist_m.is_finite() {
        return 1.0;
    }
    let span = (AVATAR_PROXIMITY_FADE_OUTER_M - AVATAR_PROXIMITY_FADE_INNER_M).max(1.0e-4);
    smoothstep_c1_f32((camera_to_head_dist_m - AVATAR_PROXIMITY_FADE_INNER_M) / span)
}

/// Shortest-arc unit quaternion SLERP (`dot < 0 -> negate q1`) preventing `360 deg` flips (`WP-42`).
#[inline]
pub fn slerp_quat_shortest_arc(q0: [f32; 4], q1: [f32; 4], t: f32) -> [f32; 4] {
    let norm = |q: [f32; 4]| -> [f32; 4] {
        if q.iter().any(|v| !v.is_finite()) {
            return [0.0, 0.0, 0.0, 1.0];
        }
        let n2 = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
        if !n2.is_finite() || n2 <= 1.0e-12 {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            let inv = 1.0 / n2.sqrt();
            [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv]
        }
    };
    let a = norm(q0);
    let mut b = norm(q1);
    let s = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    if s <= 0.0 {
        return a;
    }
    if s >= 1.0 {
        return b;
    }
    if dot > 0.9995 {
        return norm([
            a[0] + (b[0] - a[0]) * s,
            a[1] + (b[1] - a[1]) * s,
            a[2] + (b[2] - a[2]) * s,
            a[3] + (b[3] - a[3]) * s,
        ]);
    }
    let theta = dot.clamp(-1.0, 1.0).acos();
    let sin_t = theta.sin();
    if sin_t.abs() <= 1.0e-6 {
        return a;
    }
    let w0 = ((1.0 - s) * theta).sin() / sin_t;
    let w1 = (s * theta).sin() / sin_t;
    norm([
        a[0] * w0 + b[0] * w1,
        a[1] * w0 + b[1] * w1,
        a[2] * w0 + b[2] * w1,
        a[3] * w0 + b[3] * w1,
    ])
}
