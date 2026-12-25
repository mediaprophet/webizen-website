//! Shared skeletal math, capsule skin weighting, clip builder, and `.10d` SKL1 sealing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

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
use qualia_core_db::render::skeletal::{Joint, Key, Motor, SkeletalPlayer, SkinWeight, Track};

pub(crate) fn motor_t(t: [f64; 3]) -> Motor {
    Motor::from_translation(t[0], t[1], t[2]).normalize()
}

pub(crate) fn motor_euler_t(rx: f64, ry: f64, rz: f64, t: [f64; 3]) -> Motor {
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

pub(crate) struct JointSpec {
    pub(crate) name: &'static str,
    pub(crate) parent: Option<u16>,
    pub(crate) world_pos: [f64; 3],
}

pub(crate) fn build_joints(specs: &[JointSpec]) -> (Vec<Joint>, Vec<u64>, Vec<[f64; 3]>) {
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

pub(crate) fn capsule_weights(
    p: [f64; 3],
    capsules: &[(u16, [f64; 3], [f64; 3], f64)],
) -> SkinWeight {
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

pub(crate) struct ClipBuilder {
    pub(crate) clips: Vec<ClipRecord>,
    pub(crate) tracks: Vec<Track>,
    pub(crate) keys: Vec<Key>,
}

impl ClipBuilder {
    pub(crate) fn new() -> Self {
        Self {
            clips: Vec::new(),
            tracks: Vec::new(),
            keys: Vec::new(),
        }
    }

    pub(crate) fn add_clip(
        &mut self,
        name: &str,
        duration: f64,
        looping: bool,
        joint_locals: &[[f64; 3]],
        keyframes: &[(f64, Vec<(usize, [f64; 3], [f64; 3])>)],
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

pub(crate) fn decode_10d_positions(bytes: &[u8]) -> Vec<[f32; 3]> {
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

pub(crate) fn seal_and_verify(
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
