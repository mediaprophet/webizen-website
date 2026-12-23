//! Unified `SE(3)` Quaternion-SLERP Camera Transition Director (`WP-42` / `WP-34`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Eliminates single-frame camera hard-cuts across mode transitions
//! (`ObserveOrbit <-> WalkExplore <-> FlyGlide <-> DriveVehicle`) and perspective
//! switches (`1st-Person <-> 3rd-Person` `V`-key) by blending camera `eye` along a
//! C1 cubic smoothstep (`3u^2 - 2u^3`) and camera orientation via shortest-arc
//! unit-quaternion SLERP (`dot < 0 -> negate q1`), honouring `prefers-reduced-motion`
//! (`0 ms` instant snap when `reduced_motion == true`).

use std::cell::RefCell;

#[cfg(feature = "qualia-runtime")]
use qualia_core_db::QualiaPortal;

/// Default smooth `SE(3)` mode / perspective transition duration in milliseconds (`WP-42`).
pub const DEFAULT_TRANSITION_DURATION_MS: f32 = 380.0;

/// Outer distance (metres from camera eye to explorer head pivot) where avatar dither fade begins.
pub const AVATAR_PROXIMITY_FADE_OUTER_M: f32 = 0.85;

/// Inner distance (metres from camera eye to explorer head pivot) where avatar is fully hidden.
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

#[derive(Clone, Copy, Debug)]
struct ActiveTransition {
    from_eye: [f32; 3],
    from_quat: [f32; 4],
    from_fov_deg: f32,
    duration_ms: f32,
    start_stamp_ms: Option<f64>,
}

/// Stateful `SE(3)` camera transition director.
#[derive(Clone, Debug, Default)]
pub struct CameraDirector {
    active: Option<ActiveTransition>,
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

/// Deterministic screen-space Blue-Noise / Interleaved Gradient Noise threshold in `[0.0, 1.0)`
/// for dithered `0.85 m -> 0.35 m` avatar proximity cross-fade (`WP-42`).
#[inline]
pub fn avatar_blue_noise_threshold(px_x: u32, px_y: u32) -> f32 {
    let x = px_x as f32;
    let y = px_y as f32;
    let magic = 0.067_110_56 * x + 0.005_837_15 * y;
    (52.982_918 * magic.fract()).fract()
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

impl CameraDirector {
    pub const fn new() -> Self {
        Self { active: None }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    #[inline]
    pub fn clear(&mut self) {
        self.active = None;
    }

    pub fn begin_transition(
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
            45.0
        };
        self.active = Some(ActiveTransition {
            from_eye,
            from_quat: normalize_quat_xyzw(from_quat),
            from_fov_deg: safe_fov,
            duration_ms: duration_ms.clamp(16.0, 5_000.0),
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
            45.0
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

thread_local! {
    static DIRECTOR: RefCell<CameraDirector> = const { RefCell::new(CameraDirector::new()) };
}

/// Starts a smooth `SE(3)` SLERP transition on the runtime singleton director (`380 ms` default).
pub fn begin_mode_transition(
    from_eye: [f32; 3],
    from_quat: [f32; 4],
    from_fov_deg: f32,
    duration_ms: f32,
) {
    DIRECTOR.with(|d| {
        d.borrow_mut()
            .begin_transition(from_eye, from_quat, from_fov_deg, duration_ms);
    });
}

/// Returns `true` when an `SE(3)` mode or perspective transition is currently in progress.
pub fn is_transition_active() -> bool {
    DIRECTOR.with(|d| d.borrow().is_active())
}

/// Clears any active transition on the runtime singleton director.
#[allow(dead_code)]
pub fn clear_mode_transition() {
    DIRECTOR.with(|d| d.borrow_mut().clear());
}

/// Captures `(eye_xyz, quat_xyzw)` from `portal.camera_pose_vectors()`.
#[cfg(feature = "qualia-runtime")]
pub fn capture_portal_pose(portal: &QualiaPortal) -> Option<([f32; 3], [f32; 4])> {
    let pose_9 = portal.camera_pose_vectors();
    pose_from_camera_vectors(&pose_9)
}

/// Evaluates the active `SE(3)` transition (or instant pose when `reduced_motion == true` / idle)
/// and drives `portal.set_camera_pose_6dof(...)` smoothly without single-frame hard-cuts.
#[cfg(feature = "qualia-runtime")]
pub fn apply_pose_with_transition(
    portal: &mut QualiaPortal,
    stamp_ms: f64,
    target_eye: [f32; 3],
    target_quat: [f32; 4],
    target_fov_deg: f32,
    near_m: f32,
    reduced_motion: bool,
) {
    let sampled = DIRECTOR.with(|d| {
        d.borrow_mut().evaluate(
            stamp_ms,
            target_eye,
            target_quat,
            target_fov_deg,
            reduced_motion,
        )
    });
    portal.set_camera_pose_6dof(
        sampled.eye[0],
        sampled.eye[1],
        sampled.eye[2],
        sampled.quat[0],
        sampled.quat[1],
        sampled.quat[2],
        sampled.quat[3],
        sampled.fov_y_deg,
        near_m,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quat_rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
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

    #[test]
    fn shortest_arc_slerp_negates_antipodal_quaternion_without_360_flip() {
        // q0 = +10 deg yaw around +Y; q1 = -10 deg yaw encoded in the antipodal hemisphere (-q1)
        let a0 = 10.0_f32.to_radians() * 0.5;
        let a1 = -10.0_f32.to_radians() * 0.5;
        let q0 = [0.0, a0.sin(), 0.0, a0.cos()];
        let q1_antipodal = [0.0, -a1.sin(), 0.0, -a1.cos()]; // dot(q0, q1_antipodal) < 0!
        let raw_dot = q0[0] * q1_antipodal[0]
            + q0[1] * q1_antipodal[1]
            + q0[2] * q1_antipodal[2]
            + q0[3] * q1_antipodal[3];
        assert!(raw_dot < 0.0, "test setup requires negative dot product");

        let mid = slerp_quat_shortest_arc(q0, q1_antipodal, 0.5);
        // Midpoint between +10 deg and -10 deg yaw MUST look straight along -Z (0 deg), NOT +Z (180 deg)!
        let fwd_mid = quat_rotate(mid, [0.0, 0.0, -1.0]);
        assert!(
            fwd_mid[0].abs() < 1.0e-5 && (fwd_mid[2] - (-1.0)).abs() < 1.0e-5,
            "shortest-arc midpoint forward must be [0, 0, -1], got {:?}",
            fwd_mid
        );
    }

    #[test]
    fn c1_endpoint_continuity_and_transition_completion() {
        let mut dir = CameraDirector::new();
        let e0 = [-22.0_f32, 6.14, 28.0];
        let e1 = [-10.0_f32, 14.5, 42.0];
        let (_, q0) = orbit_camera_to_pose_6dof(e0, 0.2, 0.15, 3.4);
        let (_, q1) = orbit_camera_to_pose_6dof(e1, -0.6, 0.35, 16.0);

        dir.begin_transition(e0, q0, 45.0, 380.0);
        assert!(dir.is_active());

        // u = 0.0 at t = 1000.0 ms
        let s0 = dir.evaluate(1000.0, e1, q1, 52.0, false);
        assert!(s0.active);
        assert!((s0.progress_u - 0.0).abs() < 1.0e-6);
        for i in 0..3 {
            assert!((s0.eye[i] - e0[i]).abs() < 1.0e-5);
        }
        assert!((s0.fov_y_deg - 45.0).abs() < 1.0e-5);

        // Near-zero derivative at endpoints: step 0.38 ms (du = 0.001) -> ds = ~3e-6
        let s_eps = dir.evaluate(1000.38, e1, q1, 52.0, false);
        let v_start = ((s_eps.eye[0] - s0.eye[0]) / 0.001).abs();
        assert!(
            v_start < 0.05,
            "C1 start velocity should vanish near u=0, got {v_start}"
        );

        // Midpoint u = 0.5 at t = 1190.0 ms -> smoothstep(0.5) = 0.5
        let s_mid = dir.evaluate(1190.0, e1, q1, 52.0, false);
        assert!(s_mid.active);
        for i in 0..3 {
            let expected = 0.5 * (e0[i] + e1[i]);
            assert!((s_mid.eye[i] - expected).abs() < 1.0e-4);
        }

        // u = 1.0 at t = 1380.0 ms -> reaches target & clears active transition
        let s1 = dir.evaluate(1380.0, e1, q1, 52.0, false);
        assert!(!s1.active);
        assert!(!dir.is_active());
        for i in 0..3 {
            assert!((s1.eye[i] - e1[i]).abs() < 1.0e-5);
        }
        assert!((s1.fov_y_deg - 52.0).abs() < 1.0e-5);
    }

    #[test]
    fn reduced_motion_snaps_instantly_and_clears_transition() {
        let mut dir = CameraDirector::new();
        dir.begin_transition([0.0, 2.0, 0.0], [0.0, 0.0, 0.0, 1.0], 45.0, 380.0);
        assert!(dir.is_active());

        let target_eye = [12.0, 5.5, -18.0];
        let (_, target_quat) = orbit_camera_to_pose_6dof(target_eye, 1.1, 0.25, 4.0);
        let snapped = dir.evaluate(1000.0, target_eye, target_quat, 48.0, true);
        assert!(!snapped.active);
        assert!(!dir.is_active());
        assert_eq!(snapped.eye, target_eye);
        assert!((snapped.fov_y_deg - 48.0).abs() < 1.0e-6);
    }

    #[test]
    fn pose_from_camera_vectors_round_trips_arbitrary_6dof_orientations() {
        for &(yaw, pitch) in &[
            (0.0_f32, 0.0_f32),
            (0.63, 0.18),
            (-1.25, -0.42),
            (2.4, 0.95),
        ] {
            let (eye, q) = orbit_camera_to_pose_6dof([3.0, 4.0, -5.0], yaw, pitch, 8.0);
            let fwd = quat_rotate(q, [0.0, 0.0, -1.0]);
            let up = quat_rotate(q, [0.0, 1.0, 0.0]);
            let pose_9 = [
                eye[0], eye[1], eye[2], fwd[0], fwd[1], fwd[2], up[0], up[1], up[2],
            ];
            let (rec_eye, rec_q) = pose_from_camera_vectors(&pose_9).expect("valid pose_9");
            for i in 0..3 {
                assert!((rec_eye[i] - eye[i]).abs() < 1.0e-5);
            }
            let dot = (rec_q[0] * q[0] + rec_q[1] * q[1] + rec_q[2] * q[2] + rec_q[3] * q[3]).abs();
            assert!(
                (dot - 1.0).abs() < 1.0e-4,
                "reconstructed quaternion must represent identical 3D orientation (|dot|={dot})"
            );
        }
    }

    #[test]
    fn avatar_proximity_fade_ramps_smoothly_between_035_and_085_metres() {
        assert_eq!(avatar_proximity_fade_alpha(0.20), 0.0);
        assert_eq!(avatar_proximity_fade_alpha(0.35), 0.0);
        let mid = avatar_proximity_fade_alpha(0.60);
        assert!((mid - 0.5).abs() < 1.0e-5);
        assert_eq!(avatar_proximity_fade_alpha(0.85), 1.0);
        assert_eq!(avatar_proximity_fade_alpha(3.40), 1.0);
    }
}
