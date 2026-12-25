//! `SE(3)` quaternion SLERP, smoothstep, and 6-DOF pose reconstruction math.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

/// Default smooth `SE(3)` mode / perspective transition duration in milliseconds (`WP-42`).
pub const DEFAULT_TRANSITION_DURATION_MS: f32 = 380.0;

/// Outer distance (metres from camera eye to explorer head pivot) where avatar dither fade begins.
#[cfg(test)]
pub const AVATAR_PROXIMITY_FADE_OUTER_M: f32 = 0.85;

/// Inner distance (metres from camera eye to explorer head pivot) where avatar is fully hidden.
#[cfg(test)]
pub const AVATAR_PROXIMITY_FADE_INNER_M: f32 = 0.35;

/// Evaluated 6-DOF camera pose at a given animation timestamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampledPose6Dof {
    pub eye: [f32; 3],
    pub quat: [f32; 4],
    pub fov_y_deg: f32,
    pub progress_u: f32,
    pub active: bool,
}

/// C1-continuous cubic Hermite smoothstep $3u^2 - 2u^3$ on $[0, 1]$ with zero endpoint velocity.
#[inline]
pub fn smoothstep_c1(u: f32) -> f32 {
    if !u.is_finite() {
        return 1.0;
    }
    let t = u.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth C1 avatar proximity opacity factor (`0.0` at `<= 0.35 m`, `1.0` at `>= 0.85 m`).
#[cfg(test)]
#[inline]
pub fn avatar_proximity_fade_alpha(camera_to_head_dist_m: f32) -> f32 {
    if !camera_to_head_dist_m.is_finite() {
        return 1.0;
    }
    let span = (AVATAR_PROXIMITY_FADE_OUTER_M - AVATAR_PROXIMITY_FADE_INNER_M).max(1.0e-4);
    smoothstep_c1((camera_to_head_dist_m - AVATAR_PROXIMITY_FADE_INNER_M) / span)
}

/// Normalize a quaternion `[qx, qy, qz, qw]`, falling back to identity `[0, 0, 0, 1]`.
#[inline]
pub fn normalize_quat_xyzw(q: [f32; 4]) -> [f32; 4] {
    if q.iter().any(|v| !v.is_finite()) {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let n2 = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
    if !n2.is_finite() || n2 <= 1.0e-12 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let inv = 1.0 / n2.sqrt();
    [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv]
}

/// Shortest-arc unit quaternion SLERP on $S^3 / \{\pm 1\} \cong SO(3)$.
/// Negates `q1` whenever `dot(q0, q1) < 0.0` so transitions never spin `360 deg` the long way.
#[inline]
pub fn slerp_quat_shortest_arc(q0: [f32; 4], q1: [f32; 4], t: f32) -> [f32; 4] {
    let a = normalize_quat_xyzw(q0);
    let mut b = normalize_quat_xyzw(q1);
    let s = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        1.0
    };
    if s <= 0.0 {
        return a;
    }
    if s >= 1.0 {
        let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
        if dot < 0.0 {
            b = [-b[0], -b[1], -b[2], -b[3]];
        }
        return b;
    }

    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }

    if dot > 0.9995 {
        return normalize_quat_xyzw([
            a[0] + (b[0] - a[0]) * s,
            a[1] + (b[1] - a[1]) * s,
            a[2] + (b[2] - a[2]) * s,
            a[3] + (b[3] - a[3]) * s,
        ]);
    }

    let theta = dot.clamp(-1.0, 1.0).acos();
    let sin_theta = theta.sin();
    if sin_theta.abs() <= 1.0e-6 {
        return a;
    }
    let w0 = ((1.0 - s) * theta).sin() / sin_theta;
    let w1 = (s * theta).sin() / sin_theta;
    normalize_quat_xyzw([
        a[0] * w0 + b[0] * w1,
        a[1] * w0 + b[1] * w1,
        a[2] * w0 + b[2] * w1,
        a[3] * w0 + b[3] * w1,
    ])
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn normalize3(v: [f32; 3]) -> Option<[f32; 3]> {
    if v.iter().any(|x| !x.is_finite()) {
        return None;
    }
    let n2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if !n2.is_finite() || n2 <= 1.0e-12 {
        return None;
    }
    let inv = 1.0 / n2.sqrt();
    Some([v[0] * inv, v[1] * inv, v[2] * inv])
}

/// Reconstructs a right-handed unit camera quaternion `[qx, qy, qz, qw]` from world-space
/// `(forward, up)` vectors (where identity `[0, 0, 0, 1]` looks along `-Z` with `+Y` up and `+X` right).
pub fn quat_from_forward_up_rh(forward: [f32; 3], up: [f32; 3]) -> Option<[f32; 4]> {
    let fwd = normalize3(forward)?;
    let up_hint = normalize3(up).unwrap_or([0.0, 1.0, 0.0]);
    let right = normalize3(cross3(fwd, up_hint))
        .or_else(|| normalize3(cross3(fwd, [0.0, 0.0, 1.0])))
        .or_else(|| normalize3(cross3(fwd, [1.0, 0.0, 0.0])))?;
    let cam_up = normalize3(cross3(right, fwd))?;
    let back = [-fwd[0], -fwd[1], -fwd[2]];

    // Orthonormal columns: col0 = right, col1 = cam_up, col2 = back
    let (m00, m10, m20) = (right[0], right[1], right[2]);
    let (m01, m11, m21) = (cam_up[0], cam_up[1], cam_up[2]);
    let (m02, m12, m22) = (back[0], back[1], back[2]);

    let trace = m00 + m11 + m22;
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [(m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s]
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        [0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s]
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        [(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s]
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        [(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s]
    };
    Some(normalize_quat_xyzw(q))
}

/// Extracts `(eye_xyz, quat_xyzw)` from a 9-float `[eye_x, eye_y, eye_z, fwd_x, fwd_y, fwd_z, up_x, up_y, up_z]` slice.
pub fn pose_from_camera_vectors(pose_9: &[f32]) -> Option<([f32; 3], [f32; 4])> {
    if pose_9.len() < 9 || pose_9[..9].iter().any(|v| !v.is_finite()) {
        return None;
    }
    let eye = [pose_9[0], pose_9[1], pose_9[2]];
    let forward = [pose_9[3], pose_9[4], pose_9[5]];
    let up = [pose_9[6], pose_9[7], pose_9[8]];
    let quat = quat_from_forward_up_rh(forward, up)?;
    Some((eye, quat))
}

/// Converts an orbit camera `(target, yaw, pitch, zoom)` into an exact 6-DOF `(eye_xyz, quat_xyzw)` pair
/// matching `QualiaPortal::set_camera_target` & `camera_boundary::pose_6dof_quat_from_yaw_pitch_roll`.
#[inline]
pub fn orbit_camera_to_pose_6dof(
    target: [f32; 3],
    yaw: f32,
    pitch: f32,
    zoom: f32,
) -> ([f32; 3], [f32; 4]) {
    let y = if yaw.is_finite() { yaw } else { 0.0 };
    let p = if pitch.is_finite() {
        pitch.clamp(-1.48, 1.48)
    } else {
        0.18
    };
    let d = if zoom.is_finite() {
        zoom.max(0.04)
    } else {
        3.4
    };
    let horiz = d * p.cos();
    let eye = [
        target[0] + horiz * y.sin(),
        target[1] + d * p.sin(),
        target[2] + horiz * y.cos(),
    ];
    let (sy, cy) = (0.5 * y).sin_cos();
    let (sp, cp) = (0.5 * (-p)).sin_cos();
    let quat = normalize_quat_xyzw([cy * sp, sy * cp, -sy * sp, cy * cp]);
    (eye, quat)
}
