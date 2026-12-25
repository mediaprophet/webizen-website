//! 17-joint humanoid explorer SKL1 rigger with 10 full-range-of-motion clips.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::fs;
use std::path::Path;

use qualia_core_db::render::skeletal::SkinWeight;

use crate::rig_math::{
    build_joints, capsule_weights, decode_10d_positions, seal_and_verify, ClipBuilder, JointSpec,
};

/// Full 17-joint humanoid SKL1 rig with 10 full-range-of-motion clips:
/// `idle`, `walk`, `run`, `crouch`, `crouch_walk`, `sit`, `jump`, `interact`, `wave`, `seated`.
pub(crate) fn rig_explorer_human(
    in_path: &Path,
    out_path: &Path,
    is_female: bool,
    root_name: &'static str,
) {
    let positions = decode_10d_positions(
        &fs::read(in_path).unwrap_or_else(|e| panic!("read {}: {e}", in_path.display())),
    );
    let stature = if is_female { 1.66 } else { 1.85 };
    let s = stature / 1.74;
    let hip_w = if is_female { 0.104 * s } else { 0.114 * s };
    let sh_w = if is_female { 0.178 * s } else { 0.232 * s };
    let elb_dx = if is_female { 0.048 * s } else { 0.064 * s };
    let wr_dx = if is_female { 0.068 * s } else { 0.084 * s };

    let specs = vec![
        JointSpec { name: root_name,     parent: None,     world_pos: [ 0.0,           0.93 * s,  0.000] }, // 0 pelvis
        JointSpec { name: "spine_lower", parent: Some(0),  world_pos: [ 0.0,           1.08 * s,  0.000] }, // 1
        JointSpec { name: "spine_upper", parent: Some(1),  world_pos: [ 0.0,           1.28 * s,  0.000] }, // 2
        JointSpec { name: "neck",        parent: Some(2),  world_pos: [ 0.0,           1.45 * s,  0.003 * s] }, // 3
        JointSpec { name: "head",        parent: Some(3),  world_pos: [ 0.0,           1.55 * s,  0.010 * s] }, // 4
        // Left arm (+X)
        JointSpec { name: "shoulder_l",  parent: Some(2),  world_pos: [ sh_w,          1.36 * s,  0.000] }, // 5
        JointSpec { name: "elbow_l",     parent: Some(5),  world_pos: [ sh_w + elb_dx, 1.135 * s, -0.010 * s] }, // 6
        JointSpec { name: "wrist_l",     parent: Some(6),  world_pos: [ sh_w + wr_dx,  0.890 * s,  0.034 * s] }, // 7
        // Right arm (-X)
        JointSpec { name: "shoulder_r",  parent: Some(2),  world_pos: [-sh_w,          1.36 * s,  0.000] }, // 8
        JointSpec { name: "elbow_r",     parent: Some(8),  world_pos: [-(sh_w + elb_dx), 1.135 * s, -0.010 * s] }, // 9
        JointSpec { name: "wrist_r",     parent: Some(9),  world_pos: [-(sh_w + wr_dx),  0.890 * s,  0.034 * s] }, // 10
        // Left leg (+X)
        JointSpec { name: "hip_l",       parent: Some(0),  world_pos: [ hip_w,         0.86 * s,  0.000] }, // 11
        JointSpec { name: "knee_l",      parent: Some(11), world_pos: [ hip_w,         0.50 * s,  0.012 * s] }, // 12
        JointSpec { name: "ankle_l",     parent: Some(12), world_pos: [ hip_w,         0.11 * s, -0.004 * s] }, // 13
        // Right leg (-X)
        JointSpec { name: "hip_r",       parent: Some(0),  world_pos: [-hip_w,         0.86 * s,  0.000] }, // 14
        JointSpec { name: "knee_r",      parent: Some(14), world_pos: [-hip_w,         0.50 * s,  0.012 * s] }, // 15
        JointSpec { name: "ankle_r",     parent: Some(15), world_pos: [-hip_w,         0.11 * s, -0.004 * s] }, // 16
    ];
    let (joints, joint_ids, locals) = build_joints(&specs);
    let wp = |i: usize| specs[i].world_pos;

    let torso_r = if is_female { 0.14 * s } else { 0.21 * s };
    let torso_caps = [
        (0u16, [0.0, 0.80 * s, 0.0], wp(1), torso_r),
        (1u16, wp(1), wp(2), torso_r),
        (2u16, wp(2), wp(3), if is_female { 0.16 * s } else { 0.21 * s }),
        (3u16, wp(3), wp(4), 0.075 * s),
        (4u16, wp(4), [0.0, 1.78 * s, 0.0], 0.125 * s),
    ];
    let larm_caps = [
        (2u16, [sh_w * 0.55, 1.35 * s, 0.0], wp(5), 0.078 * s),
        (5u16, wp(5), wp(6), 0.072 * s),
        (6u16, wp(6), wp(7), 0.060 * s),
        (7u16, wp(7), [sh_w + wr_dx + 0.006 * s, 0.74 * s, 0.050 * s], 0.058 * s),
    ];
    let rarm_caps = [
        (2u16, [-sh_w * 0.55, 1.35 * s, 0.0], wp(8), 0.078 * s),
        (8u16, wp(8), wp(9), 0.072 * s),
        (9u16, wp(9), wp(10), 0.060 * s),
        (10u16, wp(10), [-(sh_w + wr_dx + 0.006 * s), 0.74 * s, 0.050 * s], 0.058 * s),
    ];
    let leg_r = if is_female { 0.095 * s } else { 0.112 * s };
    let lleg_caps = [
        (0u16, wp(0), wp(11), leg_r),
        (11u16, wp(11), wp(12), leg_r * 0.94),
        (12u16, wp(12), wp(13), 0.082 * s),
        (13u16, wp(13), [hip_w, 0.02 * s, 0.08 * s], 0.088 * s),
    ];
    let rleg_caps = [
        (0u16, wp(0), wp(14), leg_r),
        (14u16, wp(14), wp(15), leg_r * 0.94),
        (15u16, wp(15), wp(16), 0.082 * s),
        (16u16, wp(16), [-hip_w, 0.02 * s, 0.08 * s], 0.088 * s),
    ];

    let skin: Vec<SkinWeight> = positions
        .iter()
        .map(|p| {
            let pf = [p[0] as f64, p[1] as f64, p[2] as f64];
            let (x, y) = (pf[0], pf[1]);
            let arm_thresh = if is_female || y >= 1.23 * s {
                sh_w - 0.014 * s
            } else {
                0.243 * s
            };
            let leg_y_top = if is_female { 0.84 * s } else { 0.87 * s };
            if y >= 0.70 * s && y <= 1.43 * s && x.abs() > arm_thresh {
                if x > 0.0 {
                    capsule_weights(pf, &larm_caps)
                } else {
                    capsule_weights(pf, &rarm_caps)
                }
            } else if y < leg_y_top {
                if x >= 0.0 {
                    capsule_weights(pf, &lleg_caps)
                } else {
                    capsule_weights(pf, &rleg_caps)
                }
            } else {
                capsule_weights(pf, &torso_caps)
            }
        })
        .collect();

    // Helper: full 17-joint pose frame (+X = Left, -X = Right, +Z = Forward).
    // Around +X axis: negative rx pitches limbs FORWARD (+Z), positive rx pitches BACKWARD (-Z).
    let pose = |t: f64,
                p_dy: f64,
                p_ry: f64,
                sp1_rx: f64,
                sp2_rx: f64,
                sp2_ry: f64,
                hd_rx: f64,
                hd_ry: f64,
                sl: [f64; 3],
                el_rx: f64,
                sr: [f64; 3],
                er_rx: f64,
                hl_rx: f64,
                kl_rx: f64,
                al_rx: f64,
                hr_rx: f64,
                kr_rx: f64,
                ar_rx: f64| {
        (
            t,
            vec![
                (0,  [0.0, p_ry, 0.0], [0.0, p_dy * s, 0.0]),
                (1,  [sp1_rx, 0.0, 0.0], [0.0; 3]),
                (2,  [sp2_rx, sp2_ry, 0.0], [0.0; 3]),
                (3,  [hd_rx * 0.35, hd_ry * 0.35, 0.0], [0.0; 3]),
                (4,  [hd_rx * 0.65, hd_ry * 0.65, 0.0], [0.0; 3]),
                (5,  sl, [0.0; 3]),
                (6,  [el_rx, 0.0, 0.0], [0.0; 3]),
                (7,  [0.0; 3], [0.0; 3]),
                (8,  sr, [0.0; 3]),
                (9,  [er_rx, 0.0, 0.0], [0.0; 3]),
                (10, [0.0; 3], [0.0; 3]),
                (11, [hl_rx, 0.0, 0.0], [0.0; 3]),
                (12, [kl_rx, 0.0, 0.0], [0.0; 3]),
                (13, [al_rx, 0.0, 0.0], [0.0; 3]),
                (14, [hr_rx, 0.0, 0.0], [0.0; 3]),
                (15, [kr_rx, 0.0, 0.0], [0.0; 3]),
                (16, [ar_rx, 0.0, 0.0], [0.0; 3]),
            ],
        )
    };

    let mut cb = ClipBuilder::new();

    // 1. IDLE (3.60 s): calm breathing, subtle shoulder relax & attentive bush look-around
    let d_idle = 3.60;
    let i0 = pose(0.0, 0.000, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, [0.02, 0.0, 0.08], -0.10, [0.02, 0.0, -0.08], -0.10, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let idle_keys = vec![
        i0.clone(),
        pose(0.28 * d_idle,  0.008,  0.02, -0.02, -0.02,  0.03, -0.03,  0.22, [0.04, 0.0, 0.09], -0.12, [0.00, 0.0, -0.09], -0.12, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        pose(0.62 * d_idle, -0.004, -0.02,  0.01,  0.01, -0.03,  0.02, -0.24, [0.00, 0.0, 0.08], -0.10, [0.04, 0.0, -0.08], -0.10, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        (d_idle, i0.1),
    ];
    cb.add_clip("idle", d_idle, true, &locals, &idle_keys);

    // 2. WALK (1.04 s): full natural bipedal gait (opposite arm/leg swing, knee bend, pelvis bob)
    let d_walk = 1.04;
    let w0 = pose(0.0, -0.015, -0.08, 0.04, 0.03,  0.10, -0.04, 0.0, [ 0.36, 0.0, 0.06], -0.22, [-0.42, 0.0, -0.06], -0.34, -0.44, 0.14,  0.12,  0.34, 0.20, -0.12);
    let walk_keys = vec![
        w0.clone(),
        pose(0.25 * d_walk,  0.022,  0.00, 0.03, 0.02,  0.00, -0.03, 0.0, [ 0.00, 0.0, 0.06], -0.18, [ 0.00, 0.0, -0.06], -0.18, -0.06, 0.10,  0.00, -0.18, 0.68, -0.14),
        pose(0.50 * d_walk, -0.015,  0.08, 0.04, 0.03, -0.10, -0.04, 0.0, [-0.42, 0.0, 0.06], -0.34, [ 0.36, 0.0, -0.06], -0.22,  0.34, 0.20, -0.12, -0.44, 0.14,  0.12),
        pose(0.75 * d_walk,  0.022,  0.00, 0.03, 0.02,  0.00, -0.03, 0.0, [ 0.00, 0.0, 0.06], -0.18, [ 0.00, 0.0, -0.06], -0.18, -0.18, 0.68, -0.14, -0.06, 0.10,  0.00),
        (d_walk, w0.1),
    ];
    cb.add_clip("walk", d_walk, true, &locals, &walk_keys);

    // 3. RUN (0.68 s): athletic forward-leaning jog/run with high knee drive & pumping elbows
    let d_run = 0.68;
    let r0 = pose(0.0, -0.020, -0.14, 0.12, 0.10,  0.18, -0.14, 0.0, [ 0.68, 0.0, 0.04], -1.15, [-0.78, 0.0, -0.04], -1.25, -0.78, 0.26,  0.18,  0.62, 0.42, -0.24);
    let run_keys = vec![
        r0.clone(),
        pose(0.25 * d_run,  0.055,  0.00, 0.10, 0.08,  0.00, -0.12, 0.0, [ 0.00, 0.0, 0.04], -1.10, [ 0.00, 0.0, -0.04], -1.10, -0.12, 0.24,  0.00, -0.42, 1.18, -0.20),
        pose(0.50 * d_run, -0.020,  0.14, 0.12, 0.10, -0.18, -0.14, 0.0, [-0.78, 0.0, 0.04], -1.25, [ 0.68, 0.0, -0.04], -1.15,  0.62, 0.42, -0.24, -0.78, 0.26,  0.18),
        pose(0.75 * d_run,  0.055,  0.00, 0.10, 0.08,  0.00, -0.12, 0.0, [ 0.00, 0.0, 0.04], -1.10, [ 0.00, 0.0, -0.04], -1.10, -0.42, 1.18, -0.20, -0.12, 0.24,  0.00),
        (d_run, r0.1),
    ];
    cb.add_clip("run", d_run, true, &locals, &run_keys);

    // 4. INTERACT (2.00 s): crouch / lean forward and reach with both hands to inspect/work
    let d_int = 2.00;
    let n0 = pose(0.0, 0.0, 0.0, 0.04, 0.04, 0.0, 0.0, 0.0, [0.02, 0.0, 0.08], -0.12, [0.02, 0.0, -0.08], -0.12, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let int_keys = vec![
        n0.clone(),
        pose(0.32 * d_int, -0.22, 0.0, 0.28, 0.26,  0.06, -0.26,  0.08, [-0.92, -0.16, 0.08], -0.58, [-0.96,  0.16, -0.08], -0.62, -0.68, 1.18, -0.46, -0.62, 1.12, -0.44),
        pose(0.68 * d_int, -0.24, 0.0, 0.30, 0.28, -0.06, -0.28, -0.08, [-0.98, -0.12, 0.08], -0.72, [-0.88,  0.12, -0.08], -0.52, -0.70, 1.22, -0.48, -0.64, 1.14, -0.44),
        (d_int, n0.1),
    ];
    cb.add_clip("interact", d_int, true, &locals, &int_keys);

    // 5. WAVE (1.80 s): friendly overhead right-arm greeting wave
    let d_wave = 1.80;
    let v0 = pose(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, [0.02, 0.0, 0.08], -0.12, [0.02, 0.0, -0.08], -0.12, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let wave_keys = vec![
        v0.clone(),
        pose(0.24 * d_wave, 0.01, 0.04, -0.03, -0.03, 0.06, -0.05, -0.10, [0.04, 0.0, 0.10], -0.14, [-0.20, 0.0, -2.55], -0.45, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        pose(0.46 * d_wave, 0.01, 0.04, -0.03, -0.03, 0.08, -0.05, -0.10, [0.04, 0.0, 0.10], -0.14, [-0.20, 0.0, -2.85], -0.25, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        pose(0.68 * d_wave, 0.01, 0.04, -0.03, -0.03, 0.06, -0.05, -0.10, [0.04, 0.0, 0.10], -0.14, [-0.20, 0.0, -2.45], -0.52, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        (d_wave, v0.1),
    ];
    cb.add_clip("wave", d_wave, true, &locals, &wave_keys);

    // 6. SEATED (2.40 s): seated driver posture (hips flexed ~88 deg, knees bent ~84 deg, hands on wheel)
    let d_seat = 2.40;
    let s0 = pose(0.0, -0.34, 0.0, -0.08, -0.06, 0.0, 0.08,  0.00, [-0.88, -0.22, 0.12], -0.52, [-0.88,  0.22, -0.12], -0.52, -1.52, 1.44, 0.12, -1.52, 1.44, 0.12);
    let seat_keys = vec![
        s0.clone(),
        pose(0.50 * d_seat, -0.34, 0.0, -0.08, -0.06, 0.02, 0.06, 0.08, [-0.90, -0.20, 0.14], -0.54, [-0.86, 0.24, -0.10], -0.50, -1.52, 1.44, 0.12, -1.52, 1.44, 0.12),
        (d_seat, s0.1),
    ];
    cb.add_clip("seated", d_seat, true, &locals, &seat_keys);

    // 7. CROUCH (2.80 s): grounded field crouch (pelvis lowered -0.34 m, bent knees, balanced arms)
    let d_crouch = 2.80;
    let c0 = pose(0.0, -0.33, 0.0, 0.24, 0.20, 0.0, -0.34, 0.0, [-0.36, 0.0, 0.12], -0.68, [-0.36, 0.0, -0.12], -0.68, -1.04, 1.62, -0.54, -0.96, 1.54, -0.52);
    let crouch_keys = vec![
        c0.clone(),
        pose(0.35 * d_crouch, -0.345,  0.02, 0.26, 0.22,  0.03, -0.36,  0.16, [-0.38, 0.0, 0.13], -0.72, [-0.34, 0.0, -0.13], -0.66, -1.06, 1.65, -0.55, -0.98, 1.56, -0.52),
        pose(0.70 * d_crouch, -0.325, -0.02, 0.23, 0.19, -0.03, -0.32, -0.18, [-0.34, 0.0, 0.12], -0.66, [-0.38, 0.0, -0.12], -0.72, -1.03, 1.60, -0.53, -0.95, 1.52, -0.51),
        (d_crouch, c0.1),
    ];
    cb.add_clip("crouch", d_crouch, true, &locals, &crouch_keys);

    // 8. CROUCH_WALK (1.16 s): stealth crouched bush walk keeping pelvis low
    let d_cw = 1.16;
    let cw0 = pose(0.0, -0.32, -0.06, 0.26, 0.22,  0.08, -0.36, 0.0, [-0.14, 0.0, 0.10], -0.62, [-0.56, 0.0, -0.10], -0.76, -1.26, 1.56, -0.32, -0.72, 1.48, -0.64);
    let cw_keys = vec![
        cw0.clone(),
        pose(0.25 * d_cw, -0.29,  0.00, 0.24, 0.20,  0.00, -0.34, 0.0, [-0.34, 0.0, 0.10], -0.68, [-0.34, 0.0, -0.10], -0.68, -0.98, 1.56, -0.52, -1.10, 1.82, -0.58),
        pose(0.50 * d_cw, -0.32,  0.06, 0.26, 0.22, -0.08, -0.36, 0.0, [-0.56, 0.0, 0.10], -0.76, [-0.14, 0.0, -0.10], -0.62, -0.72, 1.48, -0.64, -1.26, 1.56, -0.32),
        pose(0.75 * d_cw, -0.29,  0.00, 0.24, 0.20,  0.00, -0.34, 0.0, [-0.34, 0.0, 0.10], -0.68, [-0.34, 0.0, -0.10], -0.68, -1.10, 1.82, -0.58, -0.98, 1.56, -0.52),
        (d_cw, cw0.1),
    ];
    cb.add_clip("crouch_walk", d_cw, true, &locals, &cw_keys);

    // 9. SIT (3.20 s): relaxed seated rest on ground/verandah/camp bench (hands on knees/lap)
    let d_sit = 3.20;
    let sit0 = pose(0.0, -0.48, 0.0, 0.04, 0.04, 0.0, -0.04,  0.00, [-0.46, -0.12, 0.12], -0.82, [-0.46,  0.12, -0.12], -0.82, -1.48, 1.42, 0.10, -1.48, 1.42, 0.10);
    let sit_keys = vec![
        sit0.clone(),
        pose(0.35 * d_sit, -0.485, 0.0, 0.06, 0.05,  0.03, -0.05,  0.20, [-0.48, -0.12, 0.12], -0.84, [-0.44,  0.12, -0.12], -0.80, -1.48, 1.42, 0.10, -1.48, 1.42, 0.10),
        pose(0.70 * d_sit, -0.478, 0.0, 0.03, 0.03, -0.03, -0.02, -0.22, [-0.44, -0.12, 0.12], -0.80, [-0.48,  0.12, -0.12], -0.84, -1.48, 1.42, 0.10, -1.48, 1.42, 0.10),
        (d_sit, sit0.1),
    ];
    cb.add_clip("sit", d_sit, true, &locals, &sit_keys);

    // 10. JUMP (0.90 s): athletic leap with knee tuck and balanced upward arms
    let d_jump = 0.90;
    let j0 = pose(0.0, 0.04, 0.0, 0.10, 0.08, 0.0, -0.08, 0.0, [-0.95, 0.0, 0.24], -0.62, [-0.95, 0.0, -0.24], -0.62, -0.76, 1.18, 0.22, -0.58, 0.96, 0.18);
    let jump_keys = vec![
        j0.clone(),
        pose(0.50 * d_jump, 0.08, 0.0, 0.12, 0.10, 0.0, -0.10, 0.0, [-1.12, 0.0, 0.30], -0.52, [-1.12, 0.0, -0.30], -0.52, -0.88, 1.32, 0.26, -0.72, 1.12, 0.22),
        (d_jump, j0.1),
    ];
    cb.add_clip("jump", d_jump, true, &locals, &jump_keys);

    seal_and_verify(in_path, out_path, &joints, &joint_ids, &skin, &cb);
}
