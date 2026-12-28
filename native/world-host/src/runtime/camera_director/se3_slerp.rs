// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! `SE(3)` shortest-arc quaternion SLERP, C1 cubic smoothstep, `Hor+` aspect-adaptive FOV,
//! and Reverse-Z `Depth32Float` infinite far-plane projection math (`REQ-SIM-03`, `REQ-RENDER-04`).

/// Default smooth `SE(3)` mode / perspective transition duration in milliseconds (`350..=650 ms`).
pub const DEFAULT_TRANSITION_DURATION_MS: f32 = 420.0;
/// Minimum clamped smooth `SE(3)` transition duration (when `reduced_motion == false`).
pub const MIN_TRANSITION_DURATION_MS: f32 = 350.0;
/// Maximum clamped smooth `SE(3)` transition duration.
pub const MAX_TRANSITION_DURATION_MS: f32 = 650.0;
/// Minimum horizontal FOV preserved on portrait viewports (`>= 52°`, `REQ-SIM-03`).
pub const DEFAULT_MIN_HORIZ_FOV_DEG: f32 = 52.0;
/// Default landscape vertical FOV in degrees.
pub const DEFAULT_BASE_FOV_Y_DEG: f32 = 45.0;
/// Outer distance (m) where 3rd-person avatar proximity fade begins.
pub const AVATAR_PROXIMITY_FADE_OUTER_M: f32 = 0.85;
/// Inner distance (m) where 3rd-person avatar proximity fade reaches zero opacity.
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

/// Wraps an angle in radians cleanly into `[-PI, +PI]` (shortest-arc yaw canonicalization).
#[inline]
pub fn wrap_angle_pi_f32(a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Wraps an `f64` angle in radians cleanly into `[-PI, +PI]`.
#[inline]
pub fn wrap_angle_pi_f64(a: f64) -> f64 {
    if !a.is_finite() {
        return 0.0;
    }
    (a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
}

/// Shortest-arc signed angular delta `target - current` in `[-PI, +PI]`.
#[inline]
pub fn shortest_arc_yaw_delta(from: f32, to: f32) -> f32 {
    wrap_angle_pi_f32(to - from)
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
#[inline]
pub fn avatar_proximity_fade_alpha(camera_to_head_dist_m: f32) -> f32 {
    if !camera_to_head_dist_m.is_finite() {
        return 1.0;
    }
    let span = (AVATAR_PROXIMITY_FADE_OUTER_M - AVATAR_PROXIMITY_FADE_INNER_M).max(1.0e-4);
    smoothstep_c1((camera_to_head_dist_m - AVATAR_PROXIMITY_FADE_INNER_M) / span)
}

/// Normalizes a quaternion `[qx, qy, qz, qw]`, falling back to identity `[0, 0, 0, 1]`.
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

/// Rotates a 3D vector by unit quaternion `[qx, qy, qz, qw]`.
#[inline]
pub fn quat_rotate_vec3(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let [qx, qy, qz, qw] = q;
    let tx = 2.0 * (qy * v[2] - qz * v[1]);
    let ty = 2.0 * (qz * v[0] - qx * v[2]);
    let tz = 2.0 * (qx * v[1] - qy * v[0]);
    [
        v[0] + qw * tx + (qy * tz - qz * ty),
        v[1] + qw * ty + (qz * tx - qx * tz),
        v[2] + qw * tz + (qx * ty - qy * tx),
    ]
}

/// Shortest-arc unit quaternion SLERP on $S^3 / \{\pm 1\} \cong SO(3)$.
/// Negates `q1` whenever `dot(q0, q1) < 0.0` so transitions never spin `360 deg` the long way.
#[inline]
pub fn slerp_quat_shortest_arc(q0: [f32; 4], q1: [f32; 4], t: f32) -> [f32; 4] {
    let a = normalize_quat_xyzw(q0);
    let mut b = normalize_quat_xyzw(q1);
    let s = if t.is_finite() { t.clamp(0.0, 1.0) } else { 1.0 };
    if s <= 0.0 {
        return a;
    }
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    if s >= 1.0 {
        return b;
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

/// Reconstructs right-handed unit camera quaternion `[qx, qy, qz, qw]` from `(forward, up)`.
pub fn quat_from_forward_up_rh(forward: [f32; 3], up: [f32; 3]) -> Option<[f32; 4]> {
    let fwd = normalize3(forward)?;
    let up_hint = normalize3(up).unwrap_or([0.0, 1.0, 0.0]);
    let right = normalize3(cross3(fwd, up_hint))
        .or_else(|| normalize3(cross3(fwd, [0.0, 0.0, 1.0])))
        .or_else(|| normalize3(cross3(fwd, [1.0, 0.0, 0.0])))?;
    let cam_up = normalize3(cross3(right, fwd))?;
    let back = [-fwd[0], -fwd[1], -fwd[2]];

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

/// Extracts `(eye_xyz, quat_xyzw)` from `[eye_x, eye_y, eye_z, fwd_x, fwd_y, fwd_z, up_x, up_y, up_z]`.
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

/// Converts an orbit camera `(target, yaw, pitch, zoom)` into a 6-DOF `(eye_xyz, quat_xyzw)` pair.
#[inline]
pub fn orbit_camera_to_pose_6dof(
    target: [f32; 3],
    yaw: f32,
    pitch: f32,
    zoom: f32,
) -> ([f32; 3], [f32; 4]) {
    let y = wrap_angle_pi_f32(yaw);
    let p = if pitch.is_finite() {
        pitch.clamp(-1.535_889_7, 1.535_889_7)
    } else {
        0.18
    };
    let d = if zoom.is_finite() { zoom.max(0.0) } else { 3.4 };
    let horiz = d * p.cos();
    let eye = [
        target[0] + horiz * y.sin(),
        target[1] + d * p.sin(),
        target[2] + horiz * y.cos(),
    ];
    let quat = webizen_kinematics::camera_boundary::pose_6dof_quat_from_yaw_pitch_roll(y, p, 0.0);
    (eye, quat)
}

/// Computes `Hor+` vertical FOV (degrees) preserving `>= min_horiz_fov_deg` (`52°`) horizontal FOV
/// on portrait viewports (e.g., `390x844` mobile) while keeping desktop landscape unchanged.
#[inline]
pub fn compute_hor_plus_fov_y_deg(
    base_fov_y_deg: f32,
    min_horiz_fov_deg: f32,
    viewport_w: f32,
    viewport_h: f32,
) -> f32 {
    let base_y = if base_fov_y_deg.is_finite() {
        base_fov_y_deg.clamp(20.0, 115.0)
    } else {
        DEFAULT_BASE_FOV_Y_DEG
    };
    if !viewport_w.is_finite() || !viewport_h.is_finite() || viewport_w <= 1.0 || viewport_h <= 1.0 {
        return base_y;
    }
    let aspect = (viewport_w / viewport_h).max(0.15);
    if aspect >= 1.0 {
        return base_y;
    }
    let min_hx = if min_horiz_fov_deg.is_finite() {
        min_horiz_fov_deg.clamp(35.0, 120.0)
    } else {
        DEFAULT_MIN_HORIZ_FOV_DEG
    };
    let tan_half_x = (0.5 * min_hx.to_radians()).tan();
    let req_tan_half_y = tan_half_x / aspect;
    let req_fov_y = (2.0 * req_tan_half_y.atan()).to_degrees();
    base_y.max(req_fov_y).clamp(20.0, 118.0)
}

/// Computes resulting horizontal FOV (degrees) for a given vertical FOV (degrees) and viewport aspect.
#[inline]
pub fn compute_horizontal_fov_deg(fov_y_deg: f32, aspect: f32) -> f32 {
    let tan_y = (0.5 * fov_y_deg.clamp(10.0, 120.0).to_radians()).tan();
    (2.0 * (tan_y * aspect.max(0.15)).atan()).to_degrees()
}

/// Right-handed Reverse-Z infinite far-plane projection matrix (`Depth32Float`, `near -> 1.0`,
/// `infinity -> 0.0`), eliminating Z-fighting from `0.05 m` leaves to `384,400 km` Moon (`REQ-RENDER-04`).
#[inline]
pub fn reverse_z_infinite_perspective_rh(
    tan_half_fov_y: f32,
    aspect: f32,
    near_m: f32,
) -> [[f32; 4]; 4] {
    let f = 1.0 / tan_half_fov_y.max(1e-4);
    let a = aspect.max(0.05);
    let n = near_m.max(1e-4);
    // Column-major: z_clip = n, w_clip = -z_view => z_ndc = n / (-z_view) = n / dist.
    [
        [f / a, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, 0.0, -1.0],
        [0.0, 0.0, n, 0.0],
    ]
}

/// Evaluates Reverse-Z NDC depth (`n / distance_m`) for a world distance in metres.
#[inline]
pub fn reverse_z_ndc_depth(near_m: f32, distance_m: f32) -> f32 {
    if !near_m.is_finite() || !distance_m.is_finite() || distance_m <= near_m {
        return 1.0;
    }
    (near_m / distance_m).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug)]
struct ActiveTransition {
    from_eye: [f32; 3],
    from_quat: [f32; 4],
    from_fov_deg: f32,
    duration_ms: f32,
    start_stamp_ms: Option<f64>,
}

/// Stateful `SE(3)` shortest-arc SLERP transition interpolator (`350..=650 ms`, `0 ms` reduced-motion).
#[derive(Clone, Debug, Default)]
pub struct Se3TransitionState {
    active: Option<ActiveTransition>,
}

impl Se3TransitionState {
    pub const fn new() -> Self {
        Self { active: None }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    #[inline]
    pub fn duration_ms(&self) -> f32 {
        self.active.map(|a| a.duration_ms).unwrap_or(0.0)
    }

    #[inline]
    pub fn clear(&mut self) {
        self.active = None;
    }

    pub fn begin(
        &mut self,
        from_eye: [f32; 3],
        from_quat: [f32; 4],
        from_fov_deg: f32,
        duration_ms: f32,
    ) {
        if from_eye.iter().any(|v| !v.is_finite()) || !duration_ms.is_finite() || duration_ms <= 0.0
        {
            self.active = None;
            return;
        }
        let safe_fov = if from_fov_deg.is_finite() {
            from_fov_deg.clamp(10.0, 120.0)
        } else {
            DEFAULT_BASE_FOV_Y_DEG
        };
        // Clamp smooth mode transitions to the ergonomic 350..=650 ms window (`REQ-SIM-03`).
        let clamped_dur = duration_ms.clamp(MIN_TRANSITION_DURATION_MS, MAX_TRANSITION_DURATION_MS);
        self.active = Some(ActiveTransition {
            from_eye,
            from_quat: normalize_quat_xyzw(from_quat),
            from_fov_deg: safe_fov,
            duration_ms: clamped_dur,
            start_stamp_ms: None,
        });
    }

    pub fn evaluate(
        &mut self,
        stamp_ms: f64,
        target_eye: [f32; 3],
        target_quat: [f32; 4],
        target_fov_deg: f32,
        reduced_motion: bool,
    ) -> SampledPose6Dof {
        let tgt_quat = normalize_quat_xyzw(target_quat);
        let tgt_fov = if target_fov_deg.is_finite() {
            target_fov_deg.clamp(10.0, 120.0)
        } else {
            DEFAULT_BASE_FOV_Y_DEG
        };
        if reduced_motion {
            self.active = None;
            return SampledPose6Dof {
                eye: target_eye,
                quat: tgt_quat,
                fov_y_deg: tgt_fov,
                progress_u: 1.0,
                active: false,
            };
        }
        let Some(mut tr) = self.active else {
            return SampledPose6Dof {
                eye: target_eye,
                quat: tgt_quat,
                fov_y_deg: tgt_fov,
                progress_u: 1.0,
                active: false,
            };
        };
        let start_ms = match tr.start_stamp_ms {
            Some(s) => s,
            None => {
                let s = if stamp_ms.is_finite() { stamp_ms } else { 0.0 };
                tr.start_stamp_ms = Some(s);
                self.active = Some(tr);
                s
            }
        };
        let elapsed_ms = if stamp_ms.is_finite() {
            (stamp_ms - start_ms).max(0.0)
        } else {
            tr.duration_ms as f64
        };
        let u = (elapsed_ms / (tr.duration_ms as f64)).clamp(0.0, 1.0) as f32;
        if u >= 1.0 {
            self.active = None;
            return SampledPose6Dof {
                eye: target_eye,
                quat: tgt_quat,
                fov_y_deg: tgt_fov,
                progress_u: 1.0,
                active: false,
            };
        }
        let s = smoothstep_c1(u);
        let eye = [
            tr.from_eye[0] + (target_eye[0] - tr.from_eye[0]) * s,
            tr.from_eye[1] + (target_eye[1] - tr.from_eye[1]) * s,
            tr.from_eye[2] + (target_eye[2] - tr.from_eye[2]) * s,
        ];
        let quat = slerp_quat_shortest_arc(tr.from_quat, tgt_quat, s);
        let fov_y_deg = tr.from_fov_deg + (tgt_fov - tr.from_fov_deg) * s;
        SampledPose6Dof {
            eye,
            quat,
            fov_y_deg,
            progress_u: u,
            active: true,
        }
    }
}
