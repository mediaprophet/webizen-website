//! Native QualiaDB SKL1 Fauna Skeletal Rigger for Cotter Drive wildlife `.10d` assets.
//!
//! Uses `qualia_core_db::container_10d::skeletal_section::encode_skeletal_section_into`,
//! `skeletal_container::attach_skeletal_section_into`, and verifies every sealed `.10d`
//! through `SkeletalSection::parse` and `SkeletalPlayer::from_section_with_budget`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use std::fs;
use std::path::Path;

use qualia_core_db::container_10d::header::Container10dHeader;
use qualia_core_db::container_10d::mesh_section::decode_mesh_section;
use qualia_core_db::container_10d::section::{parse_section_table, SectionType};
use qualia_core_db::container_10d::skeletal_container::{
    attach_skeletal_section_into, read_skeletal_section,
};
use qualia_core_db::container_10d::skeletal_section::{
    encode_skeletal_section_into, ClipRecord, Counts, SkeletalData,
};
use qualia_core_db::q_hash;
use qualia_core_db::render::skeletal::{Joint, Key, Motor, SkinWeight, SkeletalPlayer, Track};

fn motor_t(t: [f64; 3]) -> Motor {
    Motor::from_translation(t[0], t[1], t[2]).normalize()
}

fn motor_euler_t(rx: f64, ry: f64, rz: f64, t: [f64; 3]) -> Motor {
    // q = qy * qx * qz in scalar-first [w, x, y, z]
    let (hx, hy, hz) = (rx * 0.5, ry * 0.5, rz * 0.5);
    let qx = [hx.cos(), hx.sin(), 0.0, 0.0];
    let qy = [hy.cos(), 0.0, hy.sin(), 0.0];
    let qz = [hz.cos(), 0.0, 0.0, hz.sin()];
    let q_mul = |a: [f64; 4], b: [f64; 4]| -> [f64; 4] {
        [
            a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
            a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
            a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
            a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
        ]
    };
    let q = q_mul(q_mul(qy, qx), qz);
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    let qn = [q[0] / n, q[1] / n, q[2] / n, q[3] / n];
    Motor::from_rotation_translation(qn, t).normalize()
}

struct JointSpec {
    name: &'static str,
    parent: Option<u16>,
    world_pos: [f64; 3],
}

fn build_joints(specs: &[JointSpec]) -> (Vec<Joint>, Vec<u64>, Vec<[f64; 3]>) {
    let mut joints = Vec::with_capacity(specs.len());
    let mut ids = Vec::with_capacity(specs.len());
    let mut locals = Vec::with_capacity(specs.len());
    let mut globals: Vec<Motor> = Vec::with_capacity(specs.len());

    for spec in specs {
        let local_t = match spec.parent {
            Some(p) => {
                let pp = specs[p as usize].world_pos;
                [
                    spec.world_pos[0] - pp[0],
                    spec.world_pos[1] - pp[1],
                    spec.world_pos[2] - pp[2],
                ]
            }
            None => spec.world_pos,
        };
        let rest_local = motor_t(local_t);
        let global = match spec.parent {
            Some(p) => globals[p as usize].mul(&rest_local).normalize(),
            None => rest_local,
        };
        let inverse_bind = global.conjugate().normalize();
        globals.push(global);
        locals.push(local_t);
        joints.push(Joint {
            parent: spec.parent,
            rest_local,
            inverse_bind,
        });
        ids.push(q_hash(spec.name));
    }
    (joints, ids, locals)
}

fn dist_point_segment(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let ab_len2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = if ab_len2 > 1e-10 {
        ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / ab_len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = a[0] + ab[0] * t - p[0];
    let cy = a[1] + ab[1] * t - p[1];
    let cz = a[2] + ab[2] * t - p[2];
    (cx * cx + cy * cy + cz * cz).sqrt()
}

fn capsule_weights(p: [f64; 3], capsules: &[(u16, [f64; 3], [f64; 3], f64)]) -> SkinWeight {
    let mut scores: Vec<(u16, f64)> = Vec::with_capacity(capsules.len());
    for &(joint, a, b, sigma) in capsules {
        let d = dist_point_segment(p, a, b);
        let w = (-0.5 * (d / sigma).powi(2)).exp();
        if let Some(existing) = scores.iter_mut().find(|(j, _)| *j == joint) {
            if w > existing.1 {
                existing.1 = w;
            }
        } else {
            scores.push((joint, w));
        }
    }
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    scores.truncate(4);
    let sum: f64 = scores.iter().map(|(_, w)| *w).sum();
    let mut joints = [0u16; 4];
    let mut weights = [0.0f32; 4];
    if sum <= 1e-12 {
        joints[0] = capsules[0].0;
        weights[0] = 1.0;
    } else {
        let mut total = 0.0f32;
        for (i, &(j, w)) in scores.iter().enumerate() {
            joints[i] = j;
            let wf = (w / sum) as f32;
            weights[i] = wf;
            total += wf;
        }
        // Absorb any f32 rounding error into the dominant weight so sum == 1.0 strictly
        weights[0] += 1.0 - total;
    }
    SkinWeight { joints, weights }
}

struct ClipBuilder {
    clips: Vec<ClipRecord>,
    tracks: Vec<Track>,
    keys: Vec<Key>,
}

impl ClipBuilder {
    fn new() -> Self {
        Self {
            clips: Vec::new(),
            tracks: Vec::new(),
            keys: Vec::new(),
        }
    }

    fn add_clip(
        &mut self,
        name: &str,
        duration: f64,
        looping: bool,
        joint_locals: &[[f64; 3]],
        keyframes: &[(f64, Vec<(usize, [f64; 3], [f64; 3])>)], // (time, [(joint_idx, euler_xyz, delta_t)])
    ) {
        let first_track = self.tracks.len() as u32;
        let num_joints = joint_locals.len();

        // Find all joints animated in this clip
        let mut animated = vec![false; num_joints];
        for (_, pose) in keyframes {
            for &(j, _, _) in pose {
                animated[j] = true;
            }
        }
        // Always include root joint 0 so every clip has at least 1 track
        animated[0] = true;

        for j in 0..num_joints {
            if !animated[j] {
                continue;
            }
            let first_key = self.keys.len() as u32;
            let base_t = joint_locals[j];
            for (t, pose) in keyframes {
                let (e, dt) = pose
                    .iter()
                    .find(|(idx, _, _)| *idx == j)
                    .map(|(_, e, dt)| (*e, *dt))
                    .unwrap_or(([0.0; 3], [0.0; 3]));
                let m = motor_euler_t(
                    e[0],
                    e[1],
                    e[2],
                    [base_t[0] + dt[0], base_t[1] + dt[1], base_t[2] + dt[2]],
                );
                self.keys.push(Key {
                    time: *t,
                    local: m,
                });
            }
            let key_count = ((self.keys.len() as u32) - first_key) as u16;
            self.tracks.push(Track {
                joint: j as u16,
                first_key,
                key_count,
            });
        }
        let track_count = (self.tracks.len() as u32) - first_track;
        self.clips.push(ClipRecord {
            id: q_hash(name),
            duration,
            first_track,
            track_count,
            looping,
        });
    }
}

fn decode_10d_positions(bytes: &[u8]) -> Vec<[f32; 3]> {
    let hdr = Container10dHeader::parse(bytes).expect("parse 10d header");
    let sections = parse_section_table(bytes, &hdr).expect("parse section table");
    let mesh_sec = sections
        .iter()
        .find(|s| s.typ() == Some(SectionType::QuantizedMesh))
        .expect("missing QuantizedMesh");
    let slice = &bytes[mesh_sec.byte_offset as usize
        ..(mesh_sec.byte_offset + mesh_sec.byte_length) as usize];
    let mesh = decode_mesh_section(slice).expect("decode mesh");
    mesh.positions
}

fn seal_and_verify(
    in_path: &Path,
    out_path: &Path,
    joints: &[Joint],
    joint_ids: &[u64],
    skin: &[SkinWeight],
    cb: &ClipBuilder,
) {
    let raw = fs::read(in_path).unwrap_or_else(|e| panic!("read {}: {e}", in_path.display()));
    let data = SkeletalData {
        joints,
        joint_ids,
        skin,
        clips: &cb.clips,
        tracks: &cb.tracks,
        keys: &cb.keys,
    };
    let counts = Counts {
        joints: joints.len(),
        vertices: skin.len(),
        clips: cb.clips.len(),
        tracks: cb.tracks.len(),
        keys: cb.keys.len(),
    };
    let skl_len = counts.encoded_len().expect("SKL1 encoded_len");
    let mut skl_buf = vec![0u8; skl_len];
    let written_skl = encode_skeletal_section_into(&data, &mut skl_buf).expect("encode SKL1");
    assert_eq!(written_skl, skl_len);

    // Attach SKL1 into a fresh copy of the .10d container (with generous headroom for section alignment)
    let mut out_buf = vec![0u8; raw.len() + skl_len + 4096];
    let written = attach_skeletal_section_into(&raw, &skl_buf, &mut out_buf)
        .expect("attach SKL1 section into 10d");
    out_buf.truncate(written);

    // Round-trip verify with QualiaDB's exact reader + Etalon SkeletalPlayer!
    let parsed = read_skeletal_section(&out_buf).expect("round-trip read_skeletal_section");
    let hdr = Container10dHeader::parse(&out_buf).expect("hdr");
    let sections = parse_section_table(&out_buf, &hdr).expect("sections");
    let mesh_sec = sections
        .iter()
        .find(|s| s.typ() == Some(SectionType::QuantizedMesh))
        .expect("mesh");
    let mesh = decode_mesh_section(
        &out_buf[mesh_sec.byte_offset as usize..(mesh_sec.byte_offset + mesh_sec.byte_length) as usize],
    )
    .expect("mesh decode");
    let normals = vec![[0.0f32, 1.0, 0.0]; mesh.positions.len()];
    let uvs = vec![[0.0f32; 2]; mesh.positions.len()];
    let indices: Vec<u32> = mesh.triangles.iter().flatten().copied().collect();
    let mut player = SkeletalPlayer::from_section_with_budget(
        &parsed,
        &mesh.positions,
        &normals,
        &uvs,
        &indices,
        42 * 1024 * 1024,
    )
    .expect("SkeletalPlayer admission");
    for step in 0..8 {
        player
            .advance(0.10, false)
            .unwrap_or_else(|e| panic!("player step {step} failed: {e:?}"));
    }

    fs::write(out_path, &out_buf).unwrap_or_else(|e| panic!("write {}: {e}", out_path.display()));
    println!(
        "SEALED SKL1 OK: {} ({} verts, {} joints, {} clips, {} B -> {} B, player {} KiB)",
        out_path.file_name().unwrap().to_string_lossy(),
        mesh.positions.len(),
        joints.len(),
        cb.clips.len(),
        raw.len(),
        out_buf.len(),
        player.allocated_bytes() / 1024
    );
}

fn rig_macropod(in_path: &Path, out_path: &Path, scale_factor: f64, root_name: &'static str) {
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
    //    Horizontal spring-loaded pendulum:
    //    - Near-horizontal streamlined spine (~10-18 deg above horizontal)
    //    - World-space stabilized level head (neck absorbs Frame 4 shock)
    //    - Shallow vertical bounce (-0.14 m compression to +0.20 m apex)
    //    - Brief elastic tendon recoil (no wind-up linger) + 4th-toe roll-off
    //    - Active 7-bone tail scissoring opposite hind legs (lowest at recoil,
    //      driving up at takeoff, highest U-curve at apex, sweeping down for impact)
    //    - Secondary overlap: forepaw wrist flop & ear dip 2 frames after impact,
    //      subtle wrist flick upward right after apex.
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
    // Frame 0/20: Impact (Contact) — long toes strike first ahead of hips, tail sweeping down
    let bound_k0 = b(
        0.0, -0.02, 0.58, 0.24, 0.14, -0.46, -0.50, -0.12,
        [-1.06, 0.0, 0.34, 0.18, -0.22],
        [-0.58, -0.52, 0.08],
        [-0.14, -0.08, -0.04, 0.02, 0.04, 0.04, 0.02],
    );
    let bound_keys = vec![
        bound_k0.clone(),
        // Frame 4: Max Compression (Recoil) — lowest Y, brief C-curve, heels hovering, tail lowest
        b(
            3.6, -0.14, 0.62, 0.28, 0.16, -0.52, -0.54, -0.14,
            [-1.20, 0.0, 0.92, -0.36, 0.10],
            [-0.62, -0.56, 0.14],
            [-0.28, -0.16, -0.06, 0.04, 0.08, 0.06, 0.04],
        ),
        // Frame 6: Secondary Overlap Peak + Recoil Snap-Out — wrists flop down, ears dip ~14 deg
        b(
            5.6, -0.05, 0.64, 0.24, 0.12, -0.48, -0.52, 0.24,
            [-0.78, 0.0, 0.44, 0.16, -0.28],
            [-0.66, -0.58, 0.42],
            [-0.04, -0.08, -0.08, -0.04, 0.02, 0.04, 0.04],
        ),
        // Frame 8: Takeoff (Propulsion) — violent hip/knee/ankle extension pushing off 4th toe, tail driving UP
        b(
            8.0, 0.05, 0.66, 0.18, 0.08, -0.44, -0.48, -0.22,
            [-0.18, 0.0, -0.22, 0.62, -0.48],
            [-0.72, -0.60, 0.12],
            [0.16, 0.10, 0.04, -0.02, -0.04, -0.04, -0.02],
        ),
        // Frame 11: Ascending Suspension — legs retracting under belly, tail sweeping upward
        b(
            11.0, 0.15, 0.62, 0.20, 0.10, -0.44, -0.48, -0.18,
            [-0.64, 0.0, 0.66, 0.48, 0.18],
            [-0.74, -0.62, 0.02],
            [0.22, 0.18, 0.12, 0.08, 0.06, 0.04, 0.02],
        ),
        // Frame 14: Apex (Suspension) — shallow highest Y, horizontal back, toes tucked under CoM, tail highest U-curve
        b(
            14.0, 0.20, 0.58, 0.22, 0.12, -0.44, -0.48, -0.12,
            [-1.16, 0.0, 0.88, 0.42, 0.24],
            [-0.70, -0.58, -0.14],
            [0.26, 0.22, 0.18, 0.14, 0.12, 0.10, 0.06],
        ),
        // Frame 17: Post-Apex Descent — legs extending forward, wrists flick upward, tail starting down-sweep
        b(
            17.0, 0.11, 0.58, 0.23, 0.13, -0.45, -0.49, -0.06,
            [-1.14, 0.0, 0.44, 0.22, 0.06],
            [-0.64, -0.56, -0.24],
            [0.06, 0.12, 0.14, 0.12, 0.10, 0.08, 0.06],
        ),
        // Frame 19: Pre-Contact Reach — knees extending ahead of chest, tail sweeping down for impact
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
    //    5-legged tripod-vault gait (Dawson, Milne & Warburton 2014 Fig. 5):
    //    - Frames 1-10: Plant forepaws + S-shape tail (Ca3-Ca5 flexed under pelvis
    //      toward CoM, Ca8-Ca13 extended flat into ground)
    //    - Frames 11-24: Steep rounded lumbar arch; lift BOTH hind feet simultaneously
    //      and swing forward outside planted forelimbs while Ca3-Ca13 uncurls to vault CoM
    //    - Frames 25-32: Plant flat hind soles beside/ahead of hands, transfer weight
    //    - Frames 33-40: Lift forepaws & tail to establish next tripod.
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
    // Frame 0: Tripod Plant — forepaws & Ca11-Ca13 tail pad firmly planted in S-shape
    let walk_k0 = w(
        0.0, -0.12, 0.62, 0.28, 0.24, -0.24, -0.30, [0.02, 0.14], [0.02, -0.14],
        [-0.62, 0.00, 0.28, -0.28, 0.00],
        [-0.48, 0.28, -0.55],
        [-0.68, -0.34, 0.34, 0.44, 0.26, 0.08, 0.02],
    );
    let walk_keys = vec![
        walk_k0.clone(),
        // Frame 9: Weight loaded onto tripod (forepaws + S-shaped tail) ready to lift hind feet
        w(
            9.0, -0.11, 0.65, 0.32, 0.25, -0.26, -0.32, [0.04, 0.18], [0.00, -0.10],
            [-0.56, 0.04, 0.34, -0.22, -0.08],
            [-0.44, 0.24, -0.52],
            [-0.72, -0.36, 0.36, 0.46, 0.28, 0.08, 0.02],
        ),
        // Frame 17: Mid-Vault — steep lumbar arch, BOTH hind legs lifted & swinging forward outside arms; tail uncurling
        w(
            17.0, -0.05, 0.68, 0.36, 0.26, -0.30, -0.34, [-0.04, 0.08], [-0.04, -0.08],
            [-1.16, 0.12, 0.76, 0.28, 0.15],
            [-0.32, 0.18, -0.46],
            [-0.38, -0.16, 0.18, 0.26, 0.16, 0.06, 0.02],
        ),
        // Frame 23: Late Vault — hind feet reaching forward beside wrists, tail straightening to shove CoM forward
        w(
            23.0, -0.07, 0.64, 0.32, 0.24, -0.28, -0.30, [0.00, -0.06], [0.02, 0.12],
            [-1.12, 0.10, 0.56, 0.04, -0.04],
            [-0.18, 0.16, -0.42],
            [-0.20, -0.06, 0.10, 0.14, 0.08, 0.04, 0.02],
        ),
        // Frame 29: Hind Foot Plant — flat hind soles drop onto ground beside/ahead of hands, weight to heels
        w(
            29.0, -0.10, 0.56, 0.26, 0.20, -0.22, -0.24, [0.04, 0.10], [0.02, -0.10],
            [-1.02, 0.04, 0.48, -0.14, 0.00],
            [-0.22, 0.10, -0.30],
            [-0.22, -0.08, 0.12, 0.16, 0.10, 0.04, 0.02],
        ),
        // Frame 35: Forelimb & Tail Release — hands step forward, proximal tail flexing back into next S-shape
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
    //    Tall tripod alert stance (flat hind soles + tail base), proud chest,
    //    independent 180-deg ear swivels, head scan, then smooth bow to graze
    //    native kangaroo grass and rise back upright.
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
        // Alert Tripod Scan Left — left ear swivels forward, right ear swivels back independently!
        g(
            0.16, 0.00, 0.01, 0.00, [-0.04, 0.20], [-0.04, 0.28],
            [-0.06, 0.55], [0.08, -0.85],
            [-0.02, 0.0, 0.03, -0.01, 0.0],
            [-0.12, -0.14, 0.08],
            [0.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00],
        ),
        // Alert Tripod Scan Right — ears swap sweep independently!
        g(
            0.32, 0.00, 0.02, 0.01, [-0.03, -0.18], [-0.03, -0.26],
            [0.08, 0.85], [-0.06, -0.55],
            [-0.03, 0.0, 0.04, -0.01, 0.0],
            [-0.10, -0.12, 0.06],
            [0.02, 0.00, 0.00, 0.00, 0.00, 0.00, 0.00],
        ),
        // Bow smoothly forward to graze native kangaroo grass (subtle S-tail brace)
        g(
            0.50, -0.09, 0.34, 0.28, [0.24, 0.04], [0.24, 0.06],
            [0.10, 0.25], [0.10, -0.35],
            [-0.24, 0.0, 0.34, -0.10, 0.0],
            [0.20, 0.14, -0.22],
            [-0.12, -0.06, 0.08, 0.10, 0.06, 0.02, 0.00],
        ),
        // Gentle nibble 1
        g(
            0.62, -0.10, 0.36, 0.30, [0.28, -0.06], [0.30, -0.08],
            [0.12, -0.20], [0.08, 0.30],
            [-0.26, 0.0, 0.36, -0.10, 0.0],
            [0.24, 0.16, -0.24],
            [-0.14, -0.06, 0.08, 0.10, 0.06, 0.02, 0.00],
        ),
        // Gentle nibble 2
        g(
            0.75, -0.09, 0.32, 0.26, [0.20, 0.10], [0.22, 0.12],
            [0.08, 0.40], [0.12, -0.15],
            [-0.22, 0.0, 0.32, -0.10, 0.0],
            [0.18, 0.12, -0.20],
            [-0.10, -0.04, 0.06, 0.08, 0.04, 0.02, 0.00],
        ),
        // Rise back to tall tripod alert stance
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

fn rig_wombat(in_path: &Path, out_path: &Path) {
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
                    if pf[0] < 0.0 { (3u16, wp(3), [-0.14, 0.02, -0.22], 0.12) }
                    else { (4u16, wp(4), [0.14, 0.02, -0.22], 0.12) }
                } else {
                    if pf[0] < 0.0 { (5u16, wp(5), [-0.15, 0.02, 0.20], 0.12) }
                    else { (6u16, wp(6), [0.15, 0.02, 0.20], 0.12) }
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
    let k0 = wf(0.00,  0.07, 0.000,  0.06, 0.04, -0.26,  0.26,  0.24, -0.24);
    let keys = vec![
        k0.clone(),
        wf(0.25,  0.00, 0.014,  0.00, 0.10,  0.00,  0.00,  0.00,  0.00),
        wf(0.50, -0.07, 0.000, -0.06, 0.04,  0.26, -0.26, -0.24,  0.24),
        wf(0.75,  0.00, 0.014,  0.00, 0.08,  0.00,  0.00,  0.00,  0.00),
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
        rkf(0.28, -0.008, 0.26,  0.14),
        rkf(0.55, -0.004, 0.22, -0.16),
        rkf(0.80,  0.002, 0.04,  0.08),
        (rest_dur, rk0.1),
    ];
    let mut cb = ClipBuilder::new();
    cb.add_clip("rest", rest_dur, true, &locals, &rest_keys);
    cb.add_clip("active", dur, true, &locals, &keys);
    seal_and_verify(in_path, out_path, &joints, &joint_ids, &skin, &cb);
}

fn rig_kookaburra(in_path: &Path, out_path: &Path) {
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

fn rig_platypus(in_path: &Path, out_path: &Path) {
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
    let k0 = pf(0.00,  0.10,  0.34, -0.34, -0.14, -0.18);
    let keys = vec![
        k0.clone(),
        pf(0.25,  0.00,  0.00,  0.00,  0.00, -0.10),
        pf(0.50, -0.10, -0.34,  0.34,  0.14,  0.18),
        pf(0.75,  0.00,  0.00,  0.00,  0.00,  0.10),
        (dur, k0.1),
    ];
    let mut cb = ClipBuilder::new();
    cb.add_clip("platypus_swim", dur, true, &locals, &keys);
    seal_and_verify(in_path, out_path, &joints, &joint_ids, &skin, &cb);
}

fn rig_ground_forager(in_path: &Path, out_path: &Path, scale: f64, root_name: &'static str) {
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
                    capsule_weights(pf, &[(0u16, wp(0), wp(4), 0.05 * s), (4u16, wp(4), [-0.032 * s, 0.0, 0.0], 0.05 * s)])
                } else {
                    capsule_weights(pf, &[(0u16, wp(0), wp(5), 0.05 * s), (5u16, wp(5), [ 0.032 * s, 0.0, 0.0], 0.05 * s)])
                }
            } else {
                capsule_weights(pf, &body_caps)
            }
        })
        .collect();

    let dur = 2.60;
    let gf = |f: f64, dy: f64, b_rx: f64, nk_rx: f64, hd_rx: f64, hd_ry: f64, hd_rz: f64, tb_rx: f64, ll: f64, rl: f64| {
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
    let k0 = gf(0.00,  0.000,  0.00,  0.00,  0.00,  0.00,  0.00,  0.00, -0.30,  0.30);
    let keys = vec![
        k0.clone(),
        // Confident alternating walking steps
        gf(0.14,  0.008,  0.04, -0.05, -0.04,  0.08,  0.00,  0.05,  0.30, -0.30),
        gf(0.28,  0.000,  0.02,  0.02,  0.00, -0.08,  0.00,  0.02, -0.30,  0.30),
        gf(0.40,  0.006,  0.03, -0.04, -0.02,  0.10,  0.00,  0.04,  0.24, -0.24),
        // Pause & tilt head sideways listening for grubs
        gf(0.54,  0.000,  0.06,  0.08,  0.10,  0.38,  0.24,  0.08,  0.00,  0.00),
        // Quick ground-probe peck
        gf(0.68, -0.022,  0.46,  0.32,  0.34,  0.05,  0.00,  0.36, -0.18, -0.18),
        // Proud upright carolling / calling head lift
        gf(0.84,  0.005, -0.08, -0.18, -0.20, -0.26,  0.00, -0.08,  0.00,  0.00),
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
        rgf(0.24, 0.02, -0.04,  0.34,  0.14,  0.04),
        rgf(0.54, 0.04,  0.04, -0.32, -0.10,  0.06),
        rgf(0.78, -0.05, -0.16,  0.08,  0.00, -0.05),
        (rest_dur, rk0.1),
    ];
    let mut cb = ClipBuilder::new();
    cb.add_clip("rest", rest_dur, true, &locals, &rest_keys);
    cb.add_clip("active", dur, true, &locals, &keys);
    seal_and_verify(in_path, out_path, &joints, &joint_ids, &skin, &cb);
}

fn rig_fairywren(in_path: &Path, out_path: &Path, root_name: &'static str) {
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
                    capsule_weights(pf, &[(0u16, wp(0), wp(3), 0.02), (3u16, wp(3), [-0.012, 0.0, 0.0], 0.02)])
                } else {
                    capsule_weights(pf, &[(0u16, wp(0), wp(4), 0.02), (4u16, wp(4), [ 0.012, 0.0, 0.0], 0.02)])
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
    let k0 = wf(0.00,  0.000,  0.00,  0.00,  0.00,  0.00,  0.00);
    let keys = vec![
        k0.clone(),
        // Quick crouch + cocked tail flick forward
        wf(0.14, -0.012,  0.16, -0.10,  0.32,  0.24, -0.25),
        // Sprightly double-foot bush hop!
        wf(0.30,  0.072,  0.22, -0.16,  0.20, -0.22,  0.38),
        // Perky landing + darting head glance right + tail bob
        wf(0.46, -0.006,  0.04, -0.04, -0.44,  0.28, -0.10),
        // Second quick hop
        wf(0.64,  0.064,  0.18, -0.14, -0.18, -0.20,  0.34),
        // Settle & quick insect peck / alert look left
        wf(0.82,  0.000,  0.10,  0.12,  0.42,  0.18,  0.00),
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
        rwf(0.28,  0.40, 0.20),
        rwf(0.62, -0.42, 0.12),
        rwf(0.84,  0.12, 0.24),
        (rest_dur, rk0.1),
    ];
    let mut cb = ClipBuilder::new();
    cb.add_clip("rest", rest_dur, true, &locals, &rest_keys);
    cb.add_clip("active", dur, true, &locals, &keys);
    seal_and_verify(in_path, out_path, &joints, &joint_ids, &skin, &cb);
}

/// Full 17-joint humanoid SKL1 rig with 10 full-range-of-motion clips:
/// `idle`, `walk`, `run`, `crouch`, `crouch_walk`, `sit`, `jump`, `interact`, `wave`, `seated`.
fn rig_explorer_human(in_path: &Path, out_path: &Path, is_female: bool, root_name: &'static str) {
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

fn main() {
    let synth = Path::new(r"C:\github\synth\production");
    let out = Path::new(r"C:\github\webizen-website\production\cotter-drive\skl1-rigged");
    fs::create_dir_all(out).expect("mkdir skl1-rigged");

    let roo_src = synth.join(r"cotter-v2-lod1-macropus\macropus-giganteus-v2-lod1.10d");
    rig_macropod(&roo_src, &out.join("macropus-giganteus-v2-skl1-graze.10d"), 1.0, "roo_graze_root");
    rig_macropod(&roo_src, &out.join("macropus-giganteus-v2-skl1-bound.10d"), 1.0, "roo_bound_root");

    let wallaby_src = synth.join(r"cotter-v2-lod1-wallabia\wallabia-bicolor-v2-lod1.10d");
    rig_macropod(&wallaby_src, &out.join("wallabia-bicolor-v2-skl1.10d"), 0.56, "wallaby_root");

    let wombat_src = synth.join(r"cotter-v2-lod1-vombatus\vombatus-ursinus-v2-lod1.10d");
    rig_wombat(&wombat_src, &out.join("vombatus-ursinus-v2-skl1.10d"));

    let kooka_src = synth.join(r"cotter-v2-lod1-dacelo\dacelo-novaeguineae-flight-v2-lod1.10d");
    rig_kookaburra(&kooka_src, &out.join("dacelo-novaeguineae-flight-v2-skl1.10d"));

    let cockatoo_src = synth.join(r"cotter-v2-cacatua-flight\cacatua-galerita-flight-v2.10d");
    rig_kookaburra(&cockatoo_src, &out.join("cacatua-galerita-flight-v2-skl1.10d"));

    let magpie_src = synth.join(r"cotter-v2-gymnorhina\gymnorhina-tibicen-v2.10d");
    rig_ground_forager(&magpie_src, &out.join("gymnorhina-tibicen-v2-skl1.10d"), 1.0, "magpie_root");

    let raven_src = synth.join(r"cotter-v2-corvus\corvus-coronoides-v2.10d");
    rig_ground_forager(&raven_src, &out.join("corvus-coronoides-v2-skl1.10d"), 1.22, "raven_root");

    let wren_m_src = synth.join(r"cotter-v2-malurus-male\malurus-cyaneus-male-v2.10d");
    rig_fairywren(&wren_m_src, &out.join("malurus-cyaneus-male-v2-skl1.10d"), "wren_male_root");

    let wren_f_src = synth.join(r"cotter-v2-malurus-female\malurus-cyaneus-female-v2.10d");
    rig_fairywren(&wren_f_src, &out.join("malurus-cyaneus-female-v2-skl1.10d"), "wren_female_root");

    let platy_src = synth.join(r"cotter-v2-lod1-ornithorhynchus\ornithorhynchus-anatinus-v2-lod1.10d");
    rig_platypus(&platy_src, &out.join("ornithorhynchus-anatinus-v2-skl1.10d"));

    let male_src = synth.join(r"webizen-explorer-male-v4b\explorer-male-v3.10d");
    rig_explorer_human(&male_src, &out.join("explorer-male-v3-skl1.10d"), false, "explorer_male_root");

    let female_src = synth.join(r"webizen-explorer-female-v3d\explorer-female-v3.10d");
    rig_explorer_human(&female_src, &out.join("explorer-female-v3-skl1.10d"), true, "explorer_female_root");

    println!("ALL 13 SKL1 SKELETAL RIGS (11 WILDLIFE + 2 PLAYABLE EXPLORERS) SEALED AND VERIFIED!");
}
