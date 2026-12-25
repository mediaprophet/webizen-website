//! Avian SKL1 riggers: kookaburra/cockatoo flight, magpie/raven forager, and fairywren.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::fs;
use std::path::Path;

use qualia_core_db::render::skeletal::SkinWeight;

use crate::rig_math::{
    build_joints, capsule_weights, decode_10d_positions, seal_and_verify, ClipBuilder, JointSpec,
};

pub(crate) fn rig_kookaburra(in_path: &Path, out_path: &Path) {
    let positions = decode_10d_positions(&fs::read(in_path).expect("read kookaburra"));
    let specs = vec![
        JointSpec { name: "pelvis_root",     parent: None,    world_pos: [ 0.00, 0.30,  0.00] }, // 0
        JointSpec { name: "head",            parent: Some(0), world_pos: [ 0.00, 0.39,  0.02] }, // 1
        JointSpec { name: "tail_base",       parent: Some(0), world_pos: [ 0.00, 0.19, -0.04] }, // 2
        JointSpec { name: "left_shoulder",   parent: Some(0), world_pos: [-0.05, 0.31,  0.00] }, // 3
        JointSpec { name: "left_elbow",      parent: Some(3), world_pos: [-0.22, 0.31,  0.00] }, // 4
        JointSpec { name: "right_shoulder",  parent: Some(0), world_pos: [ 0.05, 0.31,  0.00] }, // 5
        JointSpec { name: "right_elbow",     parent: Some(5), world_pos: [ 0.22, 0.31,  0.00] }, // 6
    ];
    let (joints, joint_ids, locals) = build_joints(&specs);
    let wp = |i: usize| specs[i].world_pos;
    let lwing_caps = [
        (0u16, wp(0), wp(3), 0.05),
        (3u16, wp(3), wp(4), 0.07),
        (4u16, wp(4), [-0.46, 0.31, 0.0], 0.08),
    ];
    let rwing_caps = [
        (0u16, wp(0), wp(5), 0.05),
        (5u16, wp(5), wp(6), 0.07),
        (6u16, wp(6), [0.46, 0.31, 0.0], 0.08),
    ];
    let body_caps = [
        (0u16, [0.0, 0.22, -0.02], wp(1), 0.08),
        (1u16, wp(1), [0.0, 0.42, 0.14], 0.07),
        (2u16, wp(2), [0.0, 0.06, -0.18], 0.07),
    ];
    let skin: Vec<SkinWeight> = positions
        .iter()
        .map(|p| {
            let pf = [p[0] as f64, p[1] as f64, p[2] as f64];
            if pf[0] < -0.048 {
                capsule_weights(pf, &lwing_caps)
            } else if pf[0] > 0.048 {
                capsule_weights(pf, &rwing_caps)
            } else {
                capsule_weights(pf, &body_caps)
            }
        })
        .collect();

    // Realistic flight rhythm: 3 smooth wingbeats followed by a graceful thermal glide (2.40 s)
    let dur = 2.40;
    let kf = |f: f64, dy: f64, in_rz: f64, out_rz: f64, tail_rx: f64| {
        (
            f * dur,
            vec![
                (0, [0.0, 0.0, 0.0], [0.0, dy, 0.0]),
                (2, [tail_rx, 0.0, 0.0], [0.0; 3]),
                // Left wing (+X is right, -X is left): +rz lifts right wing UP, -rz lifts left wing UP
                (3, [0.0, 0.0, -in_rz],  [0.0; 3]),
                (4, [0.0, 0.0, -out_rz], [0.0; 3]),
                (5, [0.0, 0.0,  in_rz],  [0.0; 3]),
                (6, [0.0, 0.0,  out_rz], [0.0; 3]),
            ],
        )
    };
    let k0 = kf(0.00, 0.00,  0.08,  0.05,  0.00);
    let keys = vec![
        k0.clone(),
        // Wingbeat 1 upstroke / downstroke
        kf(0.08, -0.02,  0.42,  0.24,  0.05),
        kf(0.18,  0.04, -0.46, -0.22, -0.06),
        // Wingbeat 2
        kf(0.28, -0.02,  0.42,  0.24,  0.05),
        kf(0.38,  0.04, -0.46, -0.22, -0.06),
        // Wingbeat 3
        kf(0.48, -0.02,  0.38,  0.20,  0.04),
        kf(0.58,  0.03, -0.36, -0.16, -0.04),
        // Smooth soaring dihedral glide
        kf(0.75,  0.01,  0.14,  0.08,  0.02),
        kf(0.90,  0.00,  0.10,  0.06,  0.01),
        (dur, k0.1),
    ];
    let mut cb = ClipBuilder::new();
    cb.add_clip("kookaburra_flap_glide", dur, true, &locals, &keys);
    seal_and_verify(in_path, out_path, &joints, &joint_ids, &skin, &cb);
}

pub(crate) fn rig_ground_forager(
    in_path: &Path,
    out_path: &Path,
    scale: f64,
    root_name: &'static str,
) {
    let positions = decode_10d_positions(&fs::read(in_path).expect("read ground bird"));
    let s = scale;
    let specs = vec![
        JointSpec { name: root_name,     parent: None,    world_pos: [ 0.000,      0.200 * s, -0.010 * s] }, // 0
        JointSpec { name: "neck",        parent: Some(0), world_pos: [ 0.000,      0.270 * s,  0.095 * s] }, // 1
        JointSpec { name: "head",        parent: Some(1), world_pos: [ 0.000,      0.320 * s,  0.145 * s] }, // 2
        JointSpec { name: "tail_base",   parent: Some(0), world_pos: [ 0.000,      0.185 * s, -0.100 * s] }, // 3
        JointSpec { name: "left_hip",    parent: Some(0), world_pos: [-0.032 * s,  0.155 * s, -0.010 * s] }, // 4
        JointSpec { name: "right_hip",   parent: Some(0), world_pos: [ 0.032 * s,  0.155 * s, -0.010 * s] }, // 5
    ];
    let (joints, joint_ids, locals) = build_joints(&specs);
    let wp = |i: usize| specs[i].world_pos;
    let body_caps = [
        (0u16, wp(3), wp(1), 0.075 * s),
        (1u16, wp(1), wp(2), 0.055 * s),
        (2u16, wp(2), [0.0, 0.32 * s, 0.26 * s], 0.065 * s),
        (3u16, wp(3), [0.0, 0.14 * s, -0.26 * s], 0.060 * s),
    ];
    let skin: Vec<SkinWeight> = positions
        .iter()
        .map(|p| {
            let pf = [p[0] as f64, p[1] as f64, p[2] as f64];
            if pf[1] < 0.145 * s {
                if pf[0] < 0.0 {
                    capsule_weights(
                        pf,
                        &[
                            (0u16, wp(0), wp(4), 0.05 * s),
                            (4u16, wp(4), [-0.032 * s, 0.0, 0.0], 0.05 * s),
                        ],
                    )
                } else {
                    capsule_weights(
                        pf,
                        &[
                            (0u16, wp(0), wp(5), 0.05 * s),
                            (5u16, wp(5), [0.032 * s, 0.0, 0.0], 0.05 * s),
                        ],
                    )
                }
            } else {
                capsule_weights(pf, &body_caps)
            }
        })
        .collect();

    let dur = 2.60;
    let gf = |f: f64,
              dy: f64,
              b_rx: f64,
              nk_rx: f64,
              hd_rx: f64,
              hd_ry: f64,
              hd_rz: f64,
              tb_rx: f64,
              ll: f64,
              rl: f64| {
        (
            f * dur,
            vec![
                (0, [b_rx,  0.0,   0.0],   [0.0, dy * s, 0.0]),
                (1, [nk_rx, 0.0,   0.0],   [0.0; 3]),
                (2, [hd_rx, hd_ry, hd_rz], [0.0; 3]),
                (3, [tb_rx, 0.0,   0.0],   [0.0; 3]),
                (4, [ll,    0.0,   0.0],   [0.0; 3]),
                (5, [rl,    0.0,   0.0],   [0.0; 3]),
            ],
        )
    };
    let k0 = gf(0.00, 0.000, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00, -0.30, 0.30);
    let keys = vec![
        k0.clone(),
        // Confident alternating walking steps
        gf(0.14,  0.008,  0.04, -0.05, -0.04,  0.08, 0.00,  0.05,  0.30, -0.30),
        gf(0.28,  0.000,  0.02,  0.02,  0.00, -0.08, 0.00,  0.02, -0.30,  0.30),
        gf(0.40,  0.006,  0.03, -0.04, -0.02,  0.10, 0.00,  0.04,  0.24, -0.24),
        // Pause & tilt head sideways listening for grubs
        gf(0.54,  0.000,  0.06,  0.08,  0.10,  0.38, 0.24,  0.08,  0.00,  0.00),
        // Quick ground-probe peck
        gf(0.68, -0.022,  0.46,  0.32,  0.34,  0.05, 0.00,  0.36, -0.18, -0.18),
        // Proud upright carolling / calling head lift
        gf(0.84,  0.005, -0.08, -0.18, -0.20, -0.26, 0.00, -0.08,  0.00,  0.00),
        (dur, k0.1),
    ];
    // Calm perched/standing alert look (3.80 s, feet still)
    let rest_dur = 3.80;
    let rgf = |f: f64, b_rx: f64, hd_rx: f64, hd_ry: f64, hd_rz: f64, tb_rx: f64| {
        (
            f * rest_dur,
            vec![
                (0, [b_rx, 0.0, 0.0], [0.0; 3]),
                (1, [b_rx * 0.4, 0.0, 0.0], [0.0; 3]),
                (2, [hd_rx, hd_ry, hd_rz], [0.0; 3]),
                (3, [tb_rx, 0.0, 0.0], [0.0; 3]),
                (4, [0.0; 3], [0.0; 3]),
                (5, [0.0; 3], [0.0; 3]),
            ],
        )
    };
    let rk0 = rgf(0.00, 0.00, 0.00, 0.00, 0.00, 0.00);
    let rest_keys = vec![
        rk0.clone(),
        rgf(0.24, 0.02, -0.04, 0.34, 0.14, 0.04),
        rgf(0.54, 0.04, 0.04, -0.32, -0.10, 0.06),
        rgf(0.78, -0.05, -0.16, 0.08, 0.00, -0.05),
        (rest_dur, rk0.1),
    ];
    let mut cb = ClipBuilder::new();
    cb.add_clip("rest", rest_dur, true, &locals, &rest_keys);
    cb.add_clip("active", dur, true, &locals, &keys);
    seal_and_verify(in_path, out_path, &joints, &joint_ids, &skin, &cb);
}

pub(crate) fn rig_fairywren(in_path: &Path, out_path: &Path, root_name: &'static str) {
    let positions = decode_10d_positions(&fs::read(in_path).expect("read fairywren"));
    let specs = vec![
        JointSpec { name: root_name,     parent: None,    world_pos: [ 0.000, 0.072, -0.006] }, // 0
        JointSpec { name: "head",        parent: Some(0), world_pos: [ 0.000, 0.112,  0.042] }, // 1
        JointSpec { name: "tail_base",   parent: Some(0), world_pos: [ 0.000, 0.076, -0.042] }, // 2
        JointSpec { name: "left_hip",    parent: Some(0), world_pos: [-0.012, 0.048, -0.005] }, // 3
        JointSpec { name: "right_hip",   parent: Some(0), world_pos: [ 0.012, 0.048, -0.005] }, // 4
    ];
    let (joints, joint_ids, locals) = build_joints(&specs);
    let wp = |i: usize| specs[i].world_pos;
    let body_caps = [
        (0u16, wp(2), wp(1), 0.032),
        (1u16, wp(1), [0.0, 0.125, 0.088], 0.028),
        (2u16, wp(2), [0.0, 0.188, -0.098], 0.025),
    ];
    let skin: Vec<SkinWeight> = positions
        .iter()
        .map(|p| {
            let pf = [p[0] as f64, p[1] as f64, p[2] as f64];
            if pf[1] < 0.045 {
                if pf[0] < 0.0 {
                    capsule_weights(
                        pf,
                        &[(0u16, wp(0), wp(3), 0.02), (3u16, wp(3), [-0.012, 0.0, 0.0], 0.02)],
                    )
                } else {
                    capsule_weights(
                        pf,
                        &[(0u16, wp(0), wp(4), 0.02), (4u16, wp(4), [0.012, 0.0, 0.0], 0.02)],
                    )
                }
            } else {
                capsule_weights(pf, &body_caps)
            }
        })
        .collect();

    let dur = 1.40;
    let wf = |f: f64, dy: f64, b_rx: f64, hd_rx: f64, hd_ry: f64, tb_rx: f64, leg: f64| {
        (
            f * dur,
            vec![
                (0, [b_rx,  0.0,   0.0], [0.0, dy, 0.0]),
                (1, [hd_rx, hd_ry, 0.0], [0.0; 3]),
                (2, [tb_rx, 0.0,   0.0], [0.0; 3]),
                (3, [leg,   0.0,   0.0], [0.0; 3]),
                (4, [leg,   0.0,   0.0], [0.0; 3]),
            ],
        )
    };
    let k0 = wf(0.00, 0.000, 0.00, 0.00, 0.00, 0.00, 0.00);
    let keys = vec![
        k0.clone(),
        // Quick crouch + cocked tail flick forward
        wf(0.14, -0.012, 0.16, -0.10, 0.32, 0.24, -0.25),
        // Sprightly double-foot bush hop!
        wf(0.30, 0.072, 0.22, -0.16, 0.20, -0.22, 0.38),
        // Perky landing + darting head glance right + tail bob
        wf(0.46, -0.006, 0.04, -0.04, -0.44, 0.28, -0.10),
        // Second quick hop
        wf(0.64, 0.064, 0.18, -0.14, -0.18, -0.20, 0.34),
        // Settle & quick insect peck / alert look left
        wf(0.82, 0.000, 0.10, 0.12, 0.42, 0.18, 0.00),
        (dur, k0.1),
    ];
    // Calm perched cocked-tail look-around (3.00 s, feet still)
    let rest_dur = 3.00;
    let rwf = |f: f64, hd_ry: f64, tb_rx: f64| {
        (
            f * rest_dur,
            vec![
                (0, [0.0; 3], [0.0; 3]),
                (1, [0.0, hd_ry, 0.0], [0.0; 3]),
                (2, [tb_rx, 0.0, 0.0], [0.0; 3]),
                (3, [0.0; 3], [0.0; 3]),
                (4, [0.0; 3], [0.0; 3]),
            ],
        )
    };
    let rk0 = rwf(0.00, 0.00, 0.08);
    let rest_keys = vec![
        rk0.clone(),
        rwf(0.28, 0.40, 0.20),
        rwf(0.62, -0.42, 0.12),
        rwf(0.84, 0.12, 0.24),
        (rest_dur, rk0.1),
    ];
    let mut cb = ClipBuilder::new();
    cb.add_clip("rest", rest_dur, true, &locals, &rest_keys);
    cb.add_clip("active", dur, true, &locals, &keys);
    seal_and_verify(in_path, out_path, &joints, &joint_ids, &skin, &cb);
}
