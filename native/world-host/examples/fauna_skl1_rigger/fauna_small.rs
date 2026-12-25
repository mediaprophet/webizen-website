//! Wombat (`Vombatus ursinus`) and platypus (`Ornithorhynchus anatinus`) SKL1 riggers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::fs;
use std::path::Path;

use qualia_core_db::render::skeletal::SkinWeight;

use crate::rig_math::{
    build_joints, capsule_weights, decode_10d_positions, seal_and_verify, ClipBuilder, JointSpec,
};

pub(crate) fn rig_wombat(in_path: &Path, out_path: &Path) {
    let positions = decode_10d_positions(&fs::read(in_path).expect("read wombat"));
    let specs = vec![
        JointSpec { name: "wombat_root",    parent: None,    world_pos: [ 0.00, 0.26, -0.16] }, // 0
        JointSpec { name: "spine",          parent: Some(0), world_pos: [ 0.00, 0.29,  0.08] }, // 1
        JointSpec { name: "head",           parent: Some(1), world_pos: [ 0.00, 0.31,  0.30] }, // 2
        JointSpec { name: "left_hip",       parent: Some(0), world_pos: [-0.14, 0.22, -0.22] }, // 3
        JointSpec { name: "right_hip",      parent: Some(0), world_pos: [ 0.14, 0.22, -0.22] }, // 4
        JointSpec { name: "left_shoulder",  parent: Some(1), world_pos: [-0.15, 0.22,  0.20] }, // 5
        JointSpec { name: "right_shoulder", parent: Some(1), world_pos: [ 0.15, 0.22,  0.20] }, // 6
    ];
    let (joints, joint_ids, locals) = build_joints(&specs);
    let wp = |i: usize| specs[i].world_pos;
    let body_caps = [
        (0u16, [0.0, 0.25, -0.45], wp(1), 0.22),
        (1u16, wp(1), wp(2), 0.20),
        (2u16, wp(2), [0.0, 0.30, 0.56], 0.18),
    ];
    let skin: Vec<SkinWeight> = positions
        .iter()
        .map(|p| {
            let pf = [p[0] as f64, p[1] as f64, p[2] as f64];
            if pf[1] < 0.20 && pf[0].abs() > 0.07 {
                let leg = if pf[2] < 0.0 {
                    if pf[0] < 0.0 {
                        (3u16, wp(3), [-0.14, 0.02, -0.22], 0.12)
                    } else {
                        (4u16, wp(4), [0.14, 0.02, -0.22], 0.12)
                    }
                } else if pf[0] < 0.0 {
                    (5u16, wp(5), [-0.15, 0.02, 0.20], 0.12)
                } else {
                    (6u16, wp(6), [0.15, 0.02, 0.20], 0.12)
                };
                let parent = if leg.0 <= 4 { 0u16 } else { 1u16 };
                capsule_weights(pf, &[(parent, wp(parent as usize), leg.1, 0.14), leg])
            } else {
                capsule_weights(pf, &body_caps)
            }
        })
        .collect();

    let dur = 1.20;
    let wf = |f: f64, roll: f64, dy: f64, sp_ry: f64, hd_rx: f64, fl: f64, fr: f64, hl: f64, hr: f64| {
        (
            f * dur,
            vec![
                (0, [0.0, 0.0, roll], [0.0, dy, 0.0]),
                (1, [0.0, sp_ry, 0.0], [0.0; 3]),
                (2, [hd_rx, -sp_ry * 0.6, 0.0], [0.0; 3]),
                (3, [hl, 0.0, 0.0], [0.0; 3]),
                (4, [hr, 0.0, 0.0], [0.0; 3]),
                (5, [fl, 0.0, 0.0], [0.0; 3]),
                (6, [fr, 0.0, 0.0], [0.0; 3]),
            ],
        )
    };
    let k0 = wf(0.00, 0.07, 0.000, 0.06, 0.04, -0.26, 0.26, 0.24, -0.24);
    let keys = vec![
        k0.clone(),
        wf(0.25, 0.00, 0.014, 0.00, 0.10, 0.00, 0.00, 0.00, 0.00),
        wf(0.50, -0.07, 0.000, -0.06, 0.04, 0.26, -0.26, -0.24, 0.24),
        wf(0.75, 0.00, 0.014, 0.00, 0.08, 0.00, 0.00, 0.00, 0.00),
        (dur, k0.1),
    ];
    // Calm wombat rest/sniff in long grass (4.20 s, feet planted)
    let rest_dur = 4.20;
    let rkf = |f: f64, dy: f64, hd_rx: f64, hd_ry: f64| {
        (
            f * rest_dur,
            vec![
                (0, [0.0, 0.0, 0.0], [0.0, dy, 0.0]),
                (1, [0.03, 0.0, 0.0], [0.0; 3]),
                (2, [hd_rx, hd_ry, 0.0], [0.0; 3]),
                (3, [0.0; 3], [0.0; 3]),
                (4, [0.0; 3], [0.0; 3]),
                (5, [0.0; 3], [0.0; 3]),
                (6, [0.0; 3], [0.0; 3]),
            ],
        )
    };
    let rk0 = rkf(0.00, 0.000, 0.14, 0.00);
    let rest_keys = vec![
        rk0.clone(),
        rkf(0.28, -0.008, 0.26, 0.14),
        rkf(0.55, -0.004, 0.22, -0.16),
        rkf(0.80, 0.002, 0.04, 0.08),
        (rest_dur, rk0.1),
    ];
    let mut cb = ClipBuilder::new();
    cb.add_clip("rest", rest_dur, true, &locals, &rest_keys);
    cb.add_clip("active", dur, true, &locals, &keys);
    seal_and_verify(in_path, out_path, &joints, &joint_ids, &skin, &cb);
}

pub(crate) fn rig_platypus(in_path: &Path, out_path: &Path) {
    let positions = decode_10d_positions(&fs::read(in_path).expect("read platypus"));
    let specs = vec![
        JointSpec { name: "pelvis_root",    parent: None,    world_pos: [ 0.00, 0.07, -0.04] }, // 0
        JointSpec { name: "head",           parent: Some(0), world_pos: [ 0.00, 0.08,  0.12] }, // 1
        JointSpec { name: "left_shoulder",  parent: Some(0), world_pos: [-0.07, 0.05,  0.06] }, // 2
        JointSpec { name: "right_shoulder", parent: Some(0), world_pos: [ 0.07, 0.05,  0.06] }, // 3
        JointSpec { name: "tail_base",      parent: Some(0), world_pos: [ 0.00, 0.06, -0.14] }, // 4
        JointSpec { name: "tail_tip",       parent: Some(4), world_pos: [ 0.00, 0.05, -0.25] }, // 5
    ];
    let (joints, joint_ids, locals) = build_joints(&specs);
    let wp = |i: usize| specs[i].world_pos;
    let caps = [
        (0u16, wp(4), wp(1), 0.09),
        (1u16, wp(1), [0.0, 0.06, 0.25], 0.07),
        (2u16, wp(2), [-0.16, 0.03, 0.08], 0.06),
        (3u16, wp(3), [ 0.16, 0.03, 0.08], 0.06),
        (4u16, wp(4), wp(5), 0.07),
        (5u16, wp(5), [0.0, 0.05, -0.34], 0.07),
    ];
    let skin: Vec<SkinWeight> = positions
        .iter()
        .map(|p| capsule_weights([p[0] as f64, p[1] as f64, p[2] as f64], &caps))
        .collect();

    let dur = 1.60;
    let pf = |f: f64, head_ry: f64, lp: f64, rp: f64, tb_ry: f64, tt_ry: f64| {
        (
            f * dur,
            vec![
                (0, [0.0, 0.0, 0.0], [0.0; 3]),
                (1, [0.0, head_ry, 0.0], [0.0; 3]),
                (2, [0.0, lp, 0.0], [0.0; 3]),
                (3, [0.0, rp, 0.0], [0.0; 3]),
                (4, [0.0, tb_ry, 0.0], [0.0; 3]),
                (5, [0.0, tt_ry, 0.0], [0.0; 3]),
            ],
        )
    };
    let k0 = pf(0.00, 0.10, 0.34, -0.34, -0.14, -0.18);
    let keys = vec![
        k0.clone(),
        pf(0.25, 0.00, 0.00, 0.00, 0.00, -0.10),
        pf(0.50, -0.10, -0.34, 0.34, 0.14, 0.18),
        pf(0.75, 0.00, 0.00, 0.00, 0.00, 0.10),
        (dur, k0.1),
    ];
    let mut cb = ClipBuilder::new();
    cb.add_clip("platypus_swim", dur, true, &locals, &keys);
    seal_and_verify(in_path, out_path, &joints, &joint_ids, &skin, &cb);
}
