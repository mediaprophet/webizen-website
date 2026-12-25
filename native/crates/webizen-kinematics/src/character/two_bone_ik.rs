//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Analytic 2D two-bone inverse kinematics solver and seated/inspect arm IK helper.

use super::skl2_skeleton::{JointPose, ARM_LOWER_LENGTH_M, ARM_UPPER_LENGTH_M, SKL2_JOINT_COUNT};
use std::f32::consts::PI;

/// Result of an analytic two-bone IK solve in a 2D limb plane `(u, v)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwoBoneIk2dResult {
    /// Upper-segment angle in radians relative to straight-down `(0, -1)` (`+` toward `+u`).
    pub upper_angle_rad: f32,
    /// Mid-joint flexion angle in radians (`>= 0.0`, `0.0` = fully extended).
    pub mid_bend_rad: f32,
    /// Solved mid-joint `(u, v)` coordinates.
    pub mid_pos: [f32; 2],
    /// Solved end-joint `(u, v)` coordinates (clamped to reachable annulus).
    pub end_pos: [f32; 2],
    /// True when the requested target lies within the exact reachable envelope.
    pub reachable: bool,
}

/// Analytic 2D two-bone inverse kinematics solver (law of cosines).
///
/// In the sagittal `(z, y)` plane (`+z` forward, `+y` up):
/// - `bend_sign >= 0.0` bends the mid-joint toward `+z` (anterior knee flexion).
/// - `bend_sign < 0.0` bends the mid-joint toward `-z` (posterior elbow flexion).
pub fn solve_two_bone_ik_2d(
    root: [f32; 2],
    target: [f32; 2],
    upper_len: f32,
    lower_len: f32,
    bend_sign: f32,
) -> TwoBoneIk2dResult {
    let l1 = upper_len.max(1e-4);
    let l2 = lower_len.max(1e-4);
    let du = target[0] - root[0];
    let dv = target[1] - root[1];
    let raw_dist = (du * du + dv * dv).sqrt();

    let min_reach = (l1 - l2).abs() + 1e-4;
    let max_reach = (l1 + l2) - 1e-4;
    let reachable = raw_dist.is_finite() && raw_dist >= min_reach && raw_dist <= max_reach;
    let d = if raw_dist.is_finite() {
        raw_dist.clamp(min_reach, max_reach)
    } else {
        max_reach
    };

    let (ux, uy) = if raw_dist > 1e-6 && raw_dist.is_finite() {
        (du / raw_dist, dv / raw_dist)
    } else {
        (0.0, -1.0)
    };

    let cos_alpha = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let alpha = cos_alpha.acos();
    let cos_gamma = ((l1 * l1 + l2 * l2 - d * d) / (2.0 * l1 * l2)).clamp(-1.0, 1.0);
    let mid_bend_rad = (PI - cos_gamma.acos()).max(0.0);

    let sign = if bend_sign >= 0.0 { 1.0 } else { -1.0 };
    let sin_a = alpha.sin() * sign;
    let cos_a = alpha.cos();
    // Perpendicular to (ux, uy) is (-uy, ux): for (0, -1), (-uy, ux) = (+1, 0) = +Z anterior.
    let dir_u = ux * cos_a + (-uy) * sin_a;
    let dir_v = uy * cos_a + ux * sin_a;

    let mid_pos = [root[0] + dir_u * l1, root[1] + dir_v * l1];
    let end_pos = [root[0] + ux * d, root[1] + uy * d];
    let upper_angle_rad = dir_u.atan2(-dir_v);

    TwoBoneIk2dResult {
        upper_angle_rad,
        mid_bend_rad,
        mid_pos,
        end_pos,
        reachable,
    }
}

#[inline]
fn deg(d: f32) -> f32 {
    d.to_radians()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn solve_seated_arm_ik(
    joints: &mut [JointPose; SKL2_JOINT_COUNT],
    clavicle_i: usize,
    shoulder_i: usize,
    elbow_i: usize,
    wrist_i: usize,
    hand_i: usize,
    thumb_i: usize,
    target: [f32; 3],
    x_sign: f32,
) {
    let sh = joints[shoulder_i].local_pos_m;
    let dx = target[0] - sh[0];
    let dy = target[1] - sh[1];
    let dz = target[2] - sh[2];
    let planar_z = (dx * dx + dz * dz).sqrt();
    let yaw = dx.atan2(dz.max(1e-4));

    // Bend elbow downward/posteriorly (-1.0) in the arm reach plane.
    let ik = solve_two_bone_ik_2d(
        [0.0, sh[1]],
        [planar_z, target[1]],
        ARM_UPPER_LENGTH_M,
        ARM_LOWER_LENGTH_M,
        -1.0,
    );

    let cos_y = yaw.cos();
    let sin_y = yaw.sin();
    let elbow_pos = [
        sh[0] + ik.mid_pos[0] * sin_y,
        ik.mid_pos[1],
        sh[2] + ik.mid_pos[0] * cos_y,
    ];
    let wrist_pos = [
        sh[0] + ik.end_pos[0] * sin_y,
        ik.end_pos[1],
        sh[2] + ik.end_pos[0] * cos_y,
    ];

    joints[clavicle_i].rotation_rad = [0.0, deg(12.0 * x_sign), deg(4.0 * x_sign)];
    joints[shoulder_i].rotation_rad = [ik.upper_angle_rad, yaw, deg(-68.0 * x_sign)];
    joints[elbow_i].rotation_rad = [ik.mid_bend_rad, 0.0, deg(40.0 * x_sign)];
    joints[wrist_i].rotation_rad = [deg(-8.0), deg(5.0 * x_sign), 0.0];
    joints[hand_i].rotation_rad = [deg(55.0), 0.0, 0.0];
    joints[thumb_i].rotation_rad = [deg(38.0), deg(32.0 * x_sign), 0.0];

    joints[elbow_i].local_pos_m = elbow_pos;
    joints[wrist_i].local_pos_m = wrist_pos;
    let reach_norm = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-4);
    joints[hand_i].local_pos_m = [
        wrist_pos[0] + (dx / reach_norm) * 0.04,
        wrist_pos[1] + (dy / reach_norm) * 0.04,
        wrist_pos[2] + (dz / reach_norm) * 0.04,
    ];
    joints[thumb_i].local_pos_m = [
        joints[hand_i].local_pos_m[0] - 0.02 * x_sign,
        joints[hand_i].local_pos_m[1] + 0.02,
        joints[hand_i].local_pos_m[2] + 0.02,
    ];
}
