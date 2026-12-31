// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Upright plumb yaw-only transform normalization, DEM ground-contact snapping for
//! architectural structures, and shared packed-instance matrix emission (`F-10`).

#[cfg(target_arch = "wasm32")]
use qualia_core_db::render::portal::slot_residency::SlotTransform;
#[cfg(target_arch = "wasm32")]
use std::collections::BTreeSet;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;

/// Returns `true` when `id` names an architectural structure that must remain plumb upright
/// (zero hillside pitch/roll tilt) and grounded onto the active DEM heightfield.
pub(super) fn is_architectural_plumb_asset_id(id: &str) -> bool {
    let l = id.to_ascii_lowercase();
    if l.contains("camper") || l.contains("caravan") || l.contains("rhizosphere") {
        return false;
    }
    if [
        "windpump",
        "building",
        "parliament",
        "library",
        "pavilion",
        "shelter",
        "bridge",
        "jetty",
        "kiosk",
        "house",
        "pump",
    ]
    .iter()
    .any(|tok| l.contains(tok))
    {
        return true;
    }
    l.split(|c: char| !c.is_ascii_alphanumeric()).any(|tok| {
        matches!(
            tok,
            "barn" | "hut" | "camp" | "tent" | "shed" | "hall" | "arch"
        )
    })
}

/// Normalize a quaternion `[x, y, z, w]` to unit length, defaulting to identity if degenerate.
#[inline]
pub(super) fn sanitize_unit_quaternion_f32(q: [f32; 4]) -> [f32; 4] {
    let n2 = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
    if n2.is_finite() && n2 > 1.0e-12 {
        let inv = 1.0 / n2.sqrt();
        [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// Extract yaw around `+Y` from any quaternion `[x, y, z, w]` and return a pure upright
/// yaw-only quaternion `[0.0, sin(yaw/2), 0.0, cos(yaw/2)]` with `pitch = 0, roll = 0`.
pub(super) fn plumb_yaw_only_quaternion(q: [f32; 4]) -> [f32; 4] {
    let [x, y, z, w] = sanitize_unit_quaternion_f32(q);
    let sinp_cosy = 2.0 * (w * y + x * z);
    let cosp_cosy = 1.0 - 2.0 * (x * x + y * y);
    let yaw = sinp_cosy.atan2(cosp_cosy);
    if !yaw.is_finite() {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let (sy, cy) = (yaw * 0.5).sin_cos();
    [0.0, sy, 0.0, cy]
}

/// Normalize a placement into a GPU [`SlotTransform`]. Architectural structures receive pure
/// upright yaw-only rotation and DEM ground-contact Y snapping (`sample_active_terrain_height`)
/// so buildings never tilt into slopes or float above soil.
#[cfg(target_arch = "wasm32")]
pub(super) fn normalize_placement_transform(
    part_id: &str,
    translation: [f64; 3],
    rotation: [f64; 4],
    scale: [f64; 3],
) -> SlotTransform {
    let plumb = is_architectural_plumb_asset_id(part_id);
    let raw_q = [
        rotation[0] as f32,
        rotation[1] as f32,
        rotation[2] as f32,
        rotation[3] as f32,
    ];
    let final_q = if plumb {
        plumb_yaw_only_quaternion(raw_q)
    } else {
        sanitize_unit_quaternion_f32(raw_q)
    };
    let final_y = if plumb {
        crate::terrain_grid::sample_active_terrain_height(translation[0], translation[2])
            .filter(|y| y.is_finite())
            .unwrap_or(translation[1])
    } else {
        translation[1]
    };
    SlotTransform {
        translation: [translation[0] as f32, final_y as f32, translation[2] as f32],
        rotation: final_q,
        scale: [scale[0] as f32, scale[1] as f32, scale[2] as f32],
    }
}

/// Pack a normalized instance transform matrix + 64-bit semantic ID into the legacy merged-mesh
/// instance record buffers shared by `portal_bind.rs` and `portal_fast.rs`.
#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments)]
pub(super) fn push_packed_instance_checked(
    transforms: &mut Vec<f32>,
    ids: &mut Vec<u32>,
    seen_insert: impl FnOnce(u64) -> bool,
    semantic: u64,
    part_id: &str,
    label_id: &str,
    translation: [f64; 3],
    rotation_q: [f64; 4],
    scale: [f64; 3],
    extra: [f64; 3],
    extra_scale: [f64; 3],
) -> Result<(), JsValue> {
    if translation
        .iter()
        .chain(scale.iter())
        .chain(extra_scale.iter())
        .any(|v| !v.is_finite())
        || scale.iter().any(|v| v.abs() < 1e-8)
        || extra_scale.iter().any(|v| v.abs() < 1e-8)
    {
        return Err(crate::runtime::err("Invalid authored prototype placement"));
    }
    let norm = normalize_placement_transform(
        part_id,
        [
            translation[0] + extra[0],
            translation[1] + extra[1],
            translation[2] + extra[2],
        ],
        rotation_q,
        [
            scale[0] * extra_scale[0],
            scale[1] * extra_scale[1],
            scale[2] * extra_scale[2],
        ],
    );
    let unit_q = [
        norm.rotation[0] as f64,
        norm.rotation[1] as f64,
        norm.rotation[2] as f64,
        norm.rotation[3] as f64,
    ];
    let rotation = qualia_core_db::audio::qac::spatial_dsp::wigner_rotation::rotation_matrix_from_quaternion_f64(
        unit_q,
    )
    .map_err(|e| {
        crate::runtime::err(format!("Invalid native placement quaternion for {label_id}: {e:?}"))
    })?;
    for col in 0..3 {
        for row in 0..3 {
            transforms.push((rotation[row][col] * (norm.scale[col] as f64)) as f32);
        }
        transforms.push(0.0);
    }
    transforms.extend_from_slice(&norm.translation);
    transforms.push(1.0);
    if !seen_insert(semantic) {
        return Err(crate::runtime::err("Duplicate native placement identity"));
    }
    ids.extend([semantic as u32, (semantic >> 32) as u32]);
    Ok(())
}

/// Convenience wrapper for `BTreeSet<u64>` callers (`portal_bind.rs`).
#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments)]
pub(super) fn push_packed_instance_btree(
    transforms: &mut Vec<f32>,
    ids: &mut Vec<u32>,
    seen_semantics: &mut BTreeSet<u64>,
    semantic: u64,
    part_id: &str,
    label_id: &str,
    translation: [f64; 3],
    rotation_q: [f64; 4],
    scale: [f64; 3],
    extra: [f64; 3],
    extra_scale: [f64; 3],
) -> Result<(), JsValue> {
    push_packed_instance_checked(
        transforms,
        ids,
        |s| seen_semantics.insert(s),
        semantic,
        part_id,
        label_id,
        translation,
        rotation_q,
        scale,
        extra,
        extra_scale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_architectural_structures_and_excludes_campers_and_flora() {
        for id in [
            "poiesis-red-barn",
            "cotter-green-windpump",
            "old-parliament-house",
            "timber-bridge",
            "field-camp-shelter",
            "community-hall",
            "stone-arch",
        ] {
            assert!(is_architectural_plumb_asset_id(id), "expected plumb: {id}");
        }
        for id in [
            "vintage-windup-camper-1980s",
            "car-passat-b7--body",
            "eucalyptus-camaldulensis-rhizosphere",
            "monarch-butterfly",
        ] {
            assert!(!is_architectural_plumb_asset_id(id), "expected non-plumb: {id}");
        }
    }

    #[test]
    fn plumb_yaw_only_strips_hillside_pitch_and_roll_while_keeping_yaw() {
        let yaw = 0.75_f32;
        let tilt = 0.61_f32; // ~35 deg hillside tilt
        let (sy, cy) = (yaw * 0.5).sin_cos();
        let (sp, cp) = (tilt * 0.5).sin_cos();
        let tilted = [cy * sp, sy * cp, -sy * sp, cy * cp];
        let plumb = plumb_yaw_only_quaternion(tilted);
        assert!(plumb[0].abs() < 1e-6 && plumb[2].abs() < 1e-6);
        let recovered_yaw = (2.0 * (plumb[3] * plumb[1])).atan2(1.0 - 2.0 * plumb[1] * plumb[1]);
        assert!((recovered_yaw - yaw).abs() < 1e-3);
    }
}
