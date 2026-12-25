//! 28-joint anatomical macropod SKL1 rigger (`Macropus giganteus` / `Wallabia bicolor`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::fs;
use std::path::Path;

use qualia_core_db::render::skeletal::SkinWeight;

use crate::rig_math::{
    build_joints, capsule_weights, decode_10d_positions, seal_and_verify, ClipBuilder, JointSpec,
};

pub(crate) fn rig_macropod(
    in_path: &Path,
    out_path: &Path,
    scale_factor: f64,
    root_name: &'static str,
) {
    let positions = decode_10d_positions(
        &fs::read(in_path).unwrap_or_else(|e| panic!("read {}: {e}", in_path.display())),
    );
    let s = scale_factor;
    // 28-joint anatomical macropod skeleton (Macropus giganteus / Wallabia bicolor):
    // - Root pivot at Pelvis/CoM (0)
    // - Axial spine (1..4) + independent rotating pinnae/ears (5..6)
    // - 3-segment hind legs with 4 joints each: Hip -> Knee (stifle) -> Ankle (hock) -> MTP Ball/Toe (7..14)
    // - Forelimbs with Shoulder -> Elbow -> Wrist (15..20) for chest tuck, wrist overlap & pentapedal tripod plant
    // - 7-bone anatomical caudal tail (Ca3 -> Ca5 transitional -> Ca8 -> Ca11 -> Ca13 ground-contact -> Ca16 -> Ca20)
    //   per Dawson, Milne & Warburton (2014) Australian Journal of Zoology 62:177-185.
    let specs = vec![
        JointSpec { name: root_name,        parent: None,     world_pos: [ 0.000 * s, 0.650 * s, -0.110 * s] }, // 0  pelvis / CoM
        JointSpec { name: "spine",          parent: Some(0),  world_pos: [ 0.000 * s, 0.875 * s, -0.062 * s] }, // 1  lumbar spine
        JointSpec { name: "chest",          parent: Some(1),  world_pos: [ 0.000 * s, 1.158 * s,  0.062 * s] }, // 2  thoracic chest
        JointSpec { name: "neck",           parent: Some(2),  world_pos: [ 0.000 * s, 1.366 * s,  0.142 * s] }, // 3  cervical neck
        JointSpec { name: "head",           parent: Some(3),  world_pos: [ 0.000 * s, 1.508 * s,  0.180 * s] }, // 4  cranium
        JointSpec { name: "left_ear",       parent: Some(4),  world_pos: [-0.046 * s, 1.545 * s,  0.196 * s] }, // 5  left pinna
        JointSpec { name: "right_ear",      parent: Some(4),  world_pos: [ 0.046 * s, 1.545 * s,  0.196 * s] }, // 6  right pinna
        JointSpec { name: "left_hip",       parent: Some(0),  world_pos: [-0.125 * s, 0.630 * s, -0.045 * s] }, // 7  L hip
        JointSpec { name: "left_knee",      parent: Some(7),  world_pos: [-0.168 * s, 0.428 * s,  0.088 * s] }, // 8  L stifle
        JointSpec { name: "left_ankle",     parent: Some(8),  world_pos: [-0.168 * s, 0.034 * s, -0.154 * s] }, // 9  L hock
        JointSpec { name: "left_toe",       parent: Some(9),  world_pos: [-0.162 * s, 0.021 * s,  0.135 * s] }, // 10 L MTP ball/toe
        JointSpec { name: "right_hip",      parent: Some(0),  world_pos: [ 0.125 * s, 0.630 * s, -0.045 * s] }, // 11 R hip
        JointSpec { name: "right_knee",     parent: Some(11), world_pos: [ 0.168 * s, 0.428 * s,  0.088 * s] }, // 12 R stifle
        JointSpec { name: "right_ankle",    parent: Some(12), world_pos: [ 0.168 * s, 0.034 * s, -0.154 * s] }, // 13 R hock
        JointSpec { name: "right_toe",      parent: Some(13), world_pos: [ 0.162 * s, 0.021 * s,  0.135 * s] }, // 14 R MTP ball/toe
        JointSpec { name: "left_shoulder",  parent: Some(2),  world_pos: [-0.088 * s, 1.158 * s,  0.068 * s] }, // 15 L shoulder
        JointSpec { name: "left_elbow",     parent: Some(15), world_pos: [-0.126 * s, 0.988 * s,  0.082 * s] }, // 16 L elbow
        JointSpec { name: "left_wrist",     parent: Some(16), world_pos: [-0.105 * s, 0.894 * s,  0.214 * s] }, // 17 L wrist/manus
        JointSpec { name: "right_shoulder", parent: Some(2),  world_pos: [ 0.088 * s, 1.158 * s,  0.068 * s] }, // 18 R shoulder
        JointSpec { name: "right_elbow",    parent: Some(18), world_pos: [ 0.126 * s, 0.988 * s,  0.082 * s] }, // 19 R elbow
        JointSpec { name: "right_wrist",    parent: Some(19), world_pos: [ 0.105 * s, 0.894 * s,  0.214 * s] }, // 20 R wrist/manus
        JointSpec { name: "tail_ca3",       parent: Some(0),  world_pos: [ 0.000 * s, 0.620 * s, -0.184 * s] }, // 21 Ca3 proximal base
        JointSpec { name: "tail_ca5",       parent: Some(21), world_pos: [ 0.000 * s, 0.506 * s, -0.330 * s] }, // 22 Ca5 transitional
        JointSpec { name: "tail_ca8",       parent: Some(22), world_pos: [ 0.000 * s, 0.323 * s, -0.477 * s] }, // 23 Ca8 mid-proximal
        JointSpec { name: "tail_ca11",      parent: Some(23), world_pos: [ 0.000 * s, 0.151 * s, -0.623 * s] }, // 24 Ca11 contact start
        JointSpec { name: "tail_ca13",      parent: Some(24), world_pos: [ 0.000 * s, 0.067 * s, -0.770 * s] }, // 25 Ca13 primary pad
        JointSpec { name: "tail_ca16",      parent: Some(25), world_pos: [ 0.000 * s, 0.054 * s, -0.916 * s] }, // 26 Ca16 distal mid
        JointSpec { name: "tail_ca20",      parent: Some(26), world_pos: [ 0.000 * s, 0.038 * s, -1.062 * s] }, // 27 Ca20 distal tip
    ];
    let (joints, joint_ids, locals) = build_joints(&specs);
    let wp = |i: usize| specs[i].world_pos;

    let left_ear_caps = [
        (4u16, wp(4), wp(5), 0.045 * s),
        (5u16, wp(5), [-0.079 * s, 1.690 * s, 0.215 * s], 0.055 * s),
    ];
    let right_ear_caps = [
        (4u16, wp(4), wp(6), 0.045 * s),
        (6u16, wp(6), [ 0.079 * s, 1.690 * s, 0.215 * s], 0.055 * s),
    ];
    let tail_caps = [
        (0u16,  wp(0),  wp(21), 0.115 * s),
        (21u16, wp(21), wp(22), 0.105 * s),
        (22u16, wp(22), wp(23), 0.100 * s),
        (23u16, wp(23), wp(24), 0.095 * s),
        (24u16, wp(24), wp(25), 0.090 * s),
        (25u16, wp(25), wp(26), 0.088 * s),
        (26u16, wp(26), wp(27), 0.088 * s),
        (27u16, wp(27), [0.0, 0.025 * s, -1.200 * s], 0.095 * s),
    ];
    let left_leg_caps = [
        (0u16,  wp(0),  wp(7),  0.105 * s),
        (7u16,  wp(7),  wp(8),  0.115 * s),
        (8u16,  wp(8),  wp(9),  0.095 * s),
        (9u16,  wp(9),  wp(10), 0.078 * s),
        (10u16, wp(10), [-0.162 * s, 0.017 * s, 0.280 * s], 0.072 * s),
    ];
    let right_leg_caps = [
        (0u16,  wp(0),  wp(11), 0.105 * s),
        (11u16, wp(11), wp(12), 0.115 * s),
        (12u16, wp(12), wp(13), 0.095 * s),
        (13u16, wp(13), wp(14), 0.078 * s),
        (14u16, wp(14), [ 0.162 * s, 0.017 * s, 0.280 * s], 0.072 * s),
    ];
    let left_arm_caps = [
        (2u16,  wp(2),  wp(15), 0.085 * s),
        (15u16, wp(15), wp(16), 0.075 * s),
        (16u16, wp(16), wp(17), 0.068 * s),
        (17u16, wp(17), [-0.092 * s, 0.840 * s, 0.285 * s], 0.065 * s),
    ];
    let right_arm_caps = [
        (2u16,  wp(2),  wp(18), 0.085 * s),
        (18u16, wp(18), wp(19), 0.075 * s),
        (19u16, wp(19), wp(20), 0.068 * s),
        (20u16, wp(20), [ 0.092 * s, 0.840 * s, 0.285 * s], 0.065 * s),
    ];
    let axial_caps = [
        (0u16, wp(0), wp(1), 0.165 * s),
        (1u16, wp(1), wp(2), 0.165 * s),
        (2u16, wp(2), wp(3), 0.135 * s),
        (3u16, wp(3), wp(4), 0.105 * s),
        (4u16, wp(4), [0.0, 1.480 * s, 0.420 * s], 0.135 * s),
    ];

    let skin: Vec<SkinWeight> = positions
        .iter()
        .map(|p| {
            let pf = [p[0] as f64, p[1] as f64, p[2] as f64];
            let (x, y, z) = (pf[0], pf[1], pf[2]);
            if y > 1.540 * s && x.abs() > 0.032 * s && z > 0.165 * s && z < 0.245 * s {
                if x < 0.0 {
                    capsule_weights(pf, &left_ear_caps)
                } else {
                    capsule_weights(pf, &right_ear_caps)
                }
            } else if z < -0.165 * s && y < 0.720 * s && x.abs() < 0.125 * s {
                capsule_weights(pf, &tail_caps)
            } else if y < 0.760 * s && (x.abs() > 0.095 * s || y < 0.480 * s) {
                if x < 0.0 {
                    capsule_weights(pf, &left_leg_caps)
                } else {
                    capsule_weights(pf, &right_leg_caps)
                }
            } else if y >= 0.760 * s
                && y <= 1.240 * s
                && z > 0.055 * s
                && (x.abs() > 0.080 * s || z > 0.175 * s)
            {
                if x < 0.0 {
                    capsule_weights(pf, &left_arm_caps)
                } else {
                    capsule_weights(pf, &right_arm_caps)
                }
            } else {
                capsule_weights(pf, &axial_caps)
            }
        })
        .collect();

    // Helper: full 28-joint macropod pose constructor.
    // Right-handed +X pitch: +rx pitches upward segments forward (+Z) and raises caudal tail UP (+Y);
    // -rx swings downward limbs forward (+Z) and flexes proximal tail downward under pelvis.
    let pose = |t: f64,
                p_dy: f64,
                p_rx: f64,
                sp_rx: f64,
                ch_rx: f64,
                nk: [f64; 2],   // [rx, ry]
                hd: [f64; 2],   // [rx, ry]
                ear_l: [f64; 2], // [rx, ry]
                ear_r: [f64; 2], // [rx, ry]
                leg: [f64; 5],  // [hip_rx, hip_abd_rz, knee_rx, ankle_rx, toe_rx]
                arm: [f64; 3],  // [sh_rx, el_rx, wr_rx]
                tail: [f64; 7]| {
        (
            t,
            vec![
                (0,  [p_rx,    0.0,      0.0], [0.0, p_dy * s, 0.0]),
                (1,  [sp_rx,   0.0,      0.0], [0.0; 3]),
                (2,  [ch_rx,   0.0,      0.0], [0.0; 3]),
                (3,  [nk[0],   nk[1],    0.0], [0.0; 3]),
                (4,  [hd[0],   hd[1],    0.0], [0.0; 3]),
                (5,  [ear_l[0], ear_l[1], 0.0], [0.0; 3]),
                (6,  [ear_r[0], ear_r[1], 0.0], [0.0; 3]),
                (7,  [leg[0],  0.0,  leg[1]],  [0.0; 3]),
                (8,  [leg[2],  0.0,      0.0], [0.0; 3]),
                (9,  [leg[3],  0.0,      0.0], [0.0; 3]),
                (10, [leg[4],  0.0,      0.0], [0.0; 3]),
                (11, [leg[0],  0.0, -leg[1]],  [0.0; 3]),
                (12, [leg[2],  0.0,      0.0], [0.0; 3]),
                (13, [leg[3],  0.0,      0.0], [0.0; 3]),
                (14, [leg[4],  0.0,      0.0], [0.0; 3]),
                (15, [arm[0],  0.0,      0.0], [0.0; 3]),
                (16, [arm[1],  0.0,      0.0], [0.0; 3]),
                (17, [arm[2],  0.0,      0.0], [0.0; 3]),
                (18, [arm[0],  0.0,      0.0], [0.0; 3]),
                (19, [arm[1],  0.0,      0.0], [0.0; 3]),
                (20, [arm[2],  0.0,      0.0], [0.0; 3]),
                (21, [tail[0], 0.0,      0.0], [0.0; 3]),
                (22, [tail[1], 0.0,      0.0], [0.0; 3]),
                (23, [tail[2], 0.0,      0.0], [0.0; 3]),
                (24, [tail[3], 0.0,      0.0], [0.0; 3]),
                (25, [tail[4], 0.0,      0.0], [0.0; 3]),
                (26, [tail[5], 0.0,      0.0], [0.0; 3]),
                (27, [tail[6], 0.0,      0.0], [0.0; 3]),
            ],
        )
    };

    // -------------------------------------------------------------------------
    // 1. HIGH-SPEED BIPEDAL SALTATION ("active") — 20-frame @ 30 fps (0.667 s)
    // -------------------------------------------------------------------------
    let bound_dur = if s > 0.75 { 0.667 } else { 0.567 };
    let b = |frame: f64,
             p_dy: f64,
             p_rx: f64,
             sp_rx: f64,
             ch_rx: f64,
             nk_rx: f64,
             hd_rx: f64,
             ear_rx: f64,
             leg: [f64; 5],
             arm: [f64; 3],
             tail: [f64; 7]| {
        pose(
            (frame / 20.0) * bound_dur,
            p_dy,
            p_rx,
            sp_rx,
            ch_rx,
            [nk_rx, 0.0],
            [hd_rx, 0.0],
            [ear_rx, -0.10],
            [ear_rx,  0.10],
            leg,
            arm,
            tail,
        )
    };
    let bound_k0 = b(
        0.0, -0.02, 0.58, 0.24, 0.14, -0.46, -0.50, -0.12,
        [-1.06, 0.0, 0.34, 0.18, -0.22],
        [-0.58, -0.52, 0.08],
        [-0.14, -0.08, -0.04, 0.02, 0.04, 0.04, 0.02],
    );
    let bound_keys = vec![
        bound_k0.clone(),
        b(
            3.6, -0.14, 0.62, 0.28, 0.16, -0.52, -0.54, -0.14,
            [-1.20, 0.0, 0.92, -0.36, 0.10],
            [-0.62, -0.56, 0.14],
            [-0.28, -0.16, -0.06, 0.04, 0.08, 0.06, 0.04],
        ),
        b(
            5.6, -0.05, 0.64, 0.24, 0.12, -0.48, -0.52, 0.24,
            [-0.78, 0.0, 0.44, 0.16, -0.28],
            [-0.66, -0.58, 0.42],
            [-0.04, -0.08, -0.08, -0.04, 0.02, 0.04, 0.04],
        ),
        b(
            8.0, 0.05, 0.66, 0.18, 0.08, -0.44, -0.48, -0.22,
            [-0.18, 0.0, -0.22, 0.62, -0.48],
            [-0.72, -0.60, 0.12],
            [0.16, 0.10, 0.04, -0.02, -0.04, -0.04, -0.02],
        ),
        b(
            11.0, 0.15, 0.62, 0.20, 0.10, -0.44, -0.48, -0.18,
            [-0.64, 0.0, 0.66, 0.48, 0.18],
            [-0.74, -0.62, 0.02],
            [0.22, 0.18, 0.12, 0.08, 0.06, 0.04, 0.02],
        ),
        b(
            14.0, 0.20, 0.58, 0.22, 0.12, -0.44, -0.48, -0.12,
            [-1.16, 0.0, 0.88, 0.42, 0.24],
            [-0.70, -0.58, -0.14],
            [0.26, 0.22, 0.18, 0.14, 0.12, 0.10, 0.06],
        ),
        b(
            17.0, 0.11, 0.58, 0.23, 0.13, -0.45, -0.49, -0.06,
            [-1.14, 0.0, 0.44, 0.22, 0.06],
            [-0.64, -0.56, -0.24],
            [0.06, 0.12, 0.14, 0.12, 0.10, 0.08, 0.06],
        ),
        b(
            19.0, 0.02, 0.58, 0.24, 0.14, -0.46, -0.50, -0.08,
            [-1.10, 0.0, 0.30, 0.16, -0.10],
            [-0.60, -0.54, -0.04],
            [-0.08, -0.02, 0.02, 0.06, 0.06, 0.06, 0.04],
        ),
        (bound_dur, bound_k0.1),
    ];

    // -------------------------------------------------------------------------
    // 2. SLOW PENTAPEDAL WALK ("walk") — 40-frame @ 30 fps (1.333 s)
    // -------------------------------------------------------------------------
    let walk_dur = if s > 0.75 { 1.333 } else { 1.100 };
    let w = |frame: f64,
             p_dy: f64,
             p_rx: f64,
             sp_rx: f64,
             ch_rx: f64,
             nk_rx: f64,
             hd_rx: f64,
             ear_l: [f64; 2],
             ear_r: [f64; 2],
             leg: [f64; 5],
             arm: [f64; 3],
             tail: [f64; 7]| {
        pose(
            (frame / 40.0) * walk_dur,
            p_dy,
            p_rx,
            sp_rx,
            ch_rx,
            [nk_rx, 0.0],
            [hd_rx, 0.0],
            ear_l,
            ear_r,
            leg,
            arm,
            tail,
        )
    };
    let walk_k0 = w(
        0.0, -0.12, 0.62, 0.28, 0.24, -0.24, -0.30, [0.02, 0.14], [0.02, -0.14],
        [-0.62, 0.00, 0.28, -0.28, 0.00],
        [-0.48, 0.28, -0.55],
        [-0.68, -0.34, 0.34, 0.44, 0.26, 0.08, 0.02],
    );
    let walk_keys = vec![
        walk_k0.clone(),
        w(
            9.0, -0.11, 0.65, 0.32, 0.25, -0.26, -0.32, [0.04, 0.18], [0.00, -0.10],
            [-0.56, 0.04, 0.34, -0.22, -0.08],
            [-0.44, 0.24, -0.52],
            [-0.72, -0.36, 0.36, 0.46, 0.28, 0.08, 0.02],
        ),
        w(
            17.0, -0.05, 0.68, 0.36, 0.26, -0.30, -0.34, [-0.04, 0.08], [-0.04, -0.08],
            [-1.16, 0.12, 0.76, 0.28, 0.15],
            [-0.32, 0.18, -0.46],
            [-0.38, -0.16, 0.18, 0.26, 0.16, 0.06, 0.02],
        ),
        w(
            23.0, -0.07, 0.64, 0.32, 0.24, -0.28, -0.30, [0.00, -0.06], [0.02, 0.12],
            [-1.12, 0.10, 0.56, 0.04, -0.04],
            [-0.18, 0.16, -0.42],
            [-0.20, -0.06, 0.10, 0.14, 0.08, 0.04, 0.02],
        ),
        w(
            29.0, -0.10, 0.56, 0.26, 0.20, -0.22, -0.24, [0.04, 0.10], [0.02, -0.10],
            [-1.02, 0.04, 0.48, -0.14, 0.00],
            [-0.22, 0.10, -0.30],
            [-0.22, -0.08, 0.12, 0.16, 0.10, 0.04, 0.02],
        ),
        w(
            35.0, -0.11, 0.60, 0.27, 0.22, -0.24, -0.28, [0.02, 0.12], [0.02, -0.12],
            [-0.80, 0.00, 0.36, -0.22, 0.00],
            [-0.62, 0.14, 0.10],
            [-0.52, -0.26, 0.26, 0.34, 0.20, 0.06, 0.02],
        ),
        (walk_dur, walk_k0.1),
    ];

    // -------------------------------------------------------------------------
    // 3. TRIPOD ALERT STANCE + CALM GRAZING ("rest") — 4.80 s looping
    // -------------------------------------------------------------------------
    let graze_dur = 4.80;
    let g = |frac: f64,
             p_dy: f64,
             sp_rx: f64,
             ch_rx: f64,
             nk: [f64; 2],
             hd: [f64; 2],
             ear_l: [f64; 2],
             ear_r: [f64; 2],
             leg: [f64; 5],
             arm: [f64; 3],
             tail: [f64; 7]| {
        pose(
            frac * graze_dur,
            p_dy,
            0.0,
            sp_rx,
            ch_rx,
            nk,
            hd,
            ear_l,
            ear_r,
            leg,
            arm,
            tail,
        )
    };
    let graze_k0 = g(
        0.00, 0.00, 0.03, 0.02, [-0.02, 0.00], [-0.02, 0.00],
        [0.00, 0.15], [0.00, -0.15],
        [-0.03, 0.0, 0.05, -0.02, 0.0],
        [-0.08, -0.10, 0.06],
        [0.02, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00],
    );
    let graze_keys = vec![
        graze_k0.clone(),
        g(
            0.16, 0.00, 0.01, 0.00, [-0.04, 0.20], [-0.04, 0.28],
            [-0.06, 0.55], [0.08, -0.85],
            [-0.02, 0.0, 0.03, -0.01, 0.0],
            [-0.12, -0.14, 0.08],
            [0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00],
        ),
        g(
            0.32, 0.00, 0.02, 0.01, [-0.03, -0.18], [-0.03, -0.26],
            [0.08, 0.85], [-0.06, -0.55],
            [-0.03, 0.0, 0.04, -0.01, 0.0],
            [-0.10, -0.12, 0.06],
            [0.02, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00],
        ),
        g(
            0.50, -0.09, 0.34, 0.28, [0.24, 0.04], [0.24, 0.06],
            [0.10, 0.25], [0.10, -0.35],
            [-0.24, 0.0, 0.34, -0.10, 0.0],
            [0.20, 0.14, -0.22],
            [-0.12, -0.06, 0.08, 0.10, 0.06, 0.02, 0.00],
        ),
        g(
            0.62, -0.10, 0.36, 0.30, [0.28, -0.06], [0.30, -0.08],
            [0.12, -0.20], [0.08, 0.30],
            [-0.26, 0.0, 0.36, -0.10, 0.0],
            [0.24, 0.16, -0.24],
            [-0.14, -0.06, 0.08, 0.10, 0.06, 0.02, 0.00],
        ),
        g(
            0.75, -0.09, 0.32, 0.26, [0.20, 0.10], [0.22, 0.12],
            [0.08, 0.40], [0.12, -0.15],
            [-0.22, 0.0, 0.32, -0.10, 0.0],
            [0.18, 0.12, -0.20],
            [-0.10, -0.04, 0.06, 0.08, 0.04, 0.02, 0.00],
        ),
        g(
            0.90, -0.02, 0.07, 0.04, [0.00, 0.04], [0.00, 0.04],
            [0.00, 0.20], [0.00, -0.20],
            [-0.06, 0.0, 0.09, -0.03, 0.0],
            [-0.04, -0.06, 0.04],
            [0.02, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00],
        ),
        (graze_dur, graze_k0.1),
    ];

    let mut cb = ClipBuilder::new();
    // Always start in calm tripod alert / grazing rest; runtime crossfades to "walk" (pentapedal)
    // during slow grazing travel and "active" (saltatorial hop) during bounding bursts!
    cb.add_clip("rest", graze_dur, true, &locals, &graze_keys);
    cb.add_clip("walk", walk_dur, true, &locals, &walk_keys);
    cb.add_clip("active", bound_dur, true, &locals, &bound_keys);
    seal_and_verify(in_path, out_path, &joints, &joint_ids, &skin, &cb);
}
