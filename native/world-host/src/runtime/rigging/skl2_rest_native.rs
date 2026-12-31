// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Native `#[cfg(test)]` fallback for landmark-pinned `SKL2` rest-joint resolution;
//! `wasm32` builds call `qualia_core_db::render::portal::slot_residency::skl2_runtime::compute_rest_world_joint_positions`.

use qualia_core_db::container_10d::skeletal_section::{SkeletalSectionPayload, SKL2_NONE_INDEX};

pub(super) fn compute_rest_world_joint_positions(
    payload: &SkeletalSectionPayload,
    positions: &[[f32; 3]],
    triangles: &[[u32; 3]],
) -> Vec<[f64; 3]> {
    let mut out = vec![[0.0f64; 3]; payload.joints.len()];
    for (i, j) in payload.joints.iter().enumerate() {
        if let Some(lm) = payload.landmarks.iter().find(|l| usize::from(l.attached_joint) == i) {
            if let Some(tri) = triangles.get(lm.face_index as usize) {
                if let (Some(pa), Some(pb), Some(pc)) = (
                    positions.get(tri[0] as usize),
                    positions.get(tri[1] as usize),
                    positions.get(tri[2] as usize),
                ) {
                    let (u, v) = (
                        f64::from(lm.bary_u_q16) / 65_535.0,
                        f64::from(lm.bary_v_q16) / 65_535.0,
                    );
                    let w = 1.0 - u - v;
                    out[i] = [
                        w * f64::from(pa[0]) + u * f64::from(pb[0]) + v * f64::from(pc[0]),
                        w * f64::from(pa[1]) + u * f64::from(pb[1]) + v * f64::from(pc[1]),
                        w * f64::from(pa[2]) + u * f64::from(pb[2]) + v * f64::from(pc[2]),
                    ];
                    continue;
                }
            }
        }
        let len = f64::from(j.bone_length_m.max(0.05));
        if j.parent_index != SKL2_NONE_INDEX && usize::from(j.parent_index) < i {
            let p = out[usize::from(j.parent_index)];
            out[i] = [p[0], p[1] + len, p[2]];
        } else {
            out[i] = [0.0, len, 0.0];
        }
    }
    out
}
