//! Fast zero-JSON resident instance re-binding with camera-distance culling.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::epoch::{
    interned_placement_semantic_id, interned_sentinel_semantic_id, is_placement_visible_in_epoch,
    FastInstancePackScratch, ACTIVE_INSTANCED_DRAW_BUDGET, CACHED_UPLOAD_INDEX_COUNT,
    FAST_PACK_SCRATCH,
};
use super::portal_bind::{query_portal_index_count, validate_suffix_remainder};
use super::types::{is_stowed_scale, upload_index_cache_key};

/// Generic species-agnostic cull radius (metres) computed purely from bounding radius
/// and the active Plenum quality scalar (`0.15..=1.0`).
/// Returns `None` for single world-spanning terrain/road/hero meshes.
pub(super) fn runtime_cull_radius_m(
    part: &Value,
    placement_count: usize,
    quality_scalar: f64,
) -> Option<f64> {
    if placement_count <= 1 {
        return None;
    }
    let q = quality_scalar.clamp(0.35, 1.0);
    let bound_r = part["bounding_radius_m"]
        .as_f64()
        .filter(|r| r.is_finite() && *r > 0.05)
        .unwrap_or_else(|| {
            if placement_count > 64 {
                0.75
            } else if placement_count > 12 {
                2.2
            } else {
                4.0
            }
        });
    let raw_r = super::super::plenum_actor::generic_cull_radius_m(bound_r, q);
    let max_cap_m = if placement_count > 80 && bound_r <= 2.2 {
        65.0 * q.sqrt()
    } else if bound_r <= 1.5 {
        85.0 * q.sqrt()
    } else if bound_r <= 4.5 {
        145.0 * q.sqrt()
    } else {
        235.0 * q.sqrt()
    };
    Some(raw_r.min(max_cap_m).max(24.0))
}

/// Fast zero-JSON, zero-String-alloc resident instance re-bind with camera-distance culling,
/// tier-budgeted nearest-first triangle admission, and complete omission of stowed placements (`scale <= 0.0105`).
/// Skips `set_mesh_instance_groups` automatically when the packed transform/group buffers are bit-identical.
pub(in super::super) fn bind_resident_culled_fast(
    portal: &mut QualiaPortal,
    scene: &Scene,
    upload: &Value,
    overlay: Option<&super::super::macros::Live>,
    cam_xz: [f64; 2],
) -> Result<(), JsValue> {
    let Some(parts) = upload["parts"].as_array() else {
        return Ok(());
    };
    let q = super::super::play::plenum_quality_scalar();
    let tri_budget = ACTIVE_INSTANCED_DRAW_BUDGET.with(|c| c.get());

    // Pre-account single-instance pinned parts so multi-instance species cohorts share the remaining budget fairly.
    let mut base_single_tris: u64 = 0;
    let mut multi_part_count: u64 = 0;
    for part in parts {
        let Some(part_id) = part["id"].as_str() else {
            continue;
        };
        let tris = part["index_count"].as_u64().unwrap_or(0) / 3;
        let p_cnt = scene
            .assets
            .iter()
            .find(|a| a.id == part_id)
            .map(|a| a.placements.len())
            .unwrap_or(0);
        if p_cnt <= 1 {
            base_single_tris = base_single_tris.saturating_add(tris);
        } else if tris > 0 {
            multi_part_count = multi_part_count.saturating_add(1);
        }
    }
    let mut remaining_multi_tris = tri_budget.saturating_sub(base_single_tris);
    let per_species_soft_cap = if multi_part_count > 0 {
        (remaining_multi_tris / multi_part_count.min(10)).max(75_000)
    } else {
        remaining_multi_tris
    };

    FAST_PACK_SCRATCH.with(|scratch| {
        let mut ws = scratch.borrow_mut();
        let FastInstancePackScratch {
            ref mut transforms,
            ref mut ids,
            ref mut groups,
            ref mut packed,
            ref mut seen_semantics,
            ref mut last_groups,
            ref mut last_packed,
        } = *ws;

        transforms.clear();
        ids.clear();
        groups.clear();
        seen_semantics.clear();

        let mut first_record = 0u32;
        let mut covered_indices = 0u32;
        let mut first_index_sum = 0u64;
        let mut dist_order: Vec<(f64, usize)> = Vec::with_capacity(256);

        for part in parts {
            let Some(part_id) = part["id"].as_str() else {
                continue;
            };
            let asset = scene.assets.iter().find(|a| a.id == part_id);
            let first_index = part["first_index"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(0);
            let index_count = part["index_count"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(0);
            if index_count == 0 {
                continue;
            }
            let part_tris = u64::from(index_count / 3).max(1);
            first_index_sum = first_index_sum.wrapping_add(u64::from(first_index));
            covered_indices = covered_indices.max(first_index.saturating_add(index_count));
            let placement_count = asset.map(|a| a.placements.len()).unwrap_or(0);
            let cull_r2 = runtime_cull_radius_m(part, placement_count, q).map(|r| r * r);
            let has_placements = placement_count > 0;
            let extra = overlay
                .map(|live| live.overlay(part_id, has_placements))
                .unwrap_or([0.; 3]);
            let extra_scale = overlay
                .map(|live| live.overlay_scale(part_id))
                .unwrap_or([1.; 3]);

            let start_rec = first_record;
            if let Some(a) = asset.filter(|a| !a.placements.is_empty()) {
                if a.placements.len() == 1 {
                    let placement = &a.placements[0];
                    if !is_stowed_scale(placement.scale)
                        && is_placement_visible_in_epoch(&placement.id)
                    {
                        let sem = interned_placement_semantic_id(&placement.id);
                        push_instance_with_semantic(
                            transforms,
                            ids,
                            seen_semantics,
                            sem,
                            &placement.id,
                            placement.translation,
                            placement.rotation,
                            placement.scale,
                            extra,
                            extra_scale,
                        )?;
                        first_record += 1;
                    }
                } else {
                    dist_order.clear();
                    for (p_idx, placement) in a.placements.iter().enumerate() {
                        if is_stowed_scale(placement.scale)
                            || !is_placement_visible_in_epoch(&placement.id)
                        {
                            continue;
                        }
                        let dx = (placement.translation[0] + extra[0]) - cam_xz[0];
                        let dz = (placement.translation[2] + extra[2]) - cam_xz[1];
                        let d2 = dx * dx + dz * dz;
                        if let Some(r2) = cull_r2 {
                            if d2 > r2 {
                                continue;
                            }
                        }
                        dist_order.push((d2, p_idx));
                    }
                    dist_order.sort_unstable_by(|x, y| x.0.total_cmp(&y.0));
                    let mut species_used_tris: u64 = 0;
                    for &(_d2, p_idx) in &dist_order {
                        if remaining_multi_tris < part_tris
                            || (species_used_tris > 0
                                && species_used_tris.saturating_add(part_tris)
                                    > per_species_soft_cap)
                        {
                            break;
                        }
                        let placement = &a.placements[p_idx];
                        let sem = interned_placement_semantic_id(&placement.id);
                        push_instance_with_semantic(
                            transforms,
                            ids,
                            seen_semantics,
                            sem,
                            &placement.id,
                            placement.translation,
                            placement.rotation,
                            placement.scale,
                            extra,
                            extra_scale,
                        )?;
                        first_record += 1;
                        remaining_multi_tris = remaining_multi_tris.saturating_sub(part_tris);
                        species_used_tris = species_used_tris.saturating_add(part_tris);
                    }
                }
            } else if !is_stowed_scale(extra_scale) {
                let sem = interned_placement_semantic_id(part_id);
                push_instance_with_semantic(
                    transforms,
                    ids,
                    seen_semantics,
                    sem,
                    part_id,
                    [0.0; 3],
                    [0.0, 0.0, 0.0, 1.0],
                    [1.0; 3],
                    extra,
                    extra_scale,
                )?;
                first_record += 1;
            }
            let emitted = if first_record == start_rec {
                // Preserve QualiaPortal's contiguous [0..indices.len()] partition invariant
                // when all placements of a resident part are stowed or outside cull_r2.
                let sem = interned_sentinel_semantic_id(part_id);
                if !seen_semantics.insert(sem) {
                    return Err(err("Duplicate native placement identity"));
                }
                transforms.extend_from_slice(&[
                    0.001, 0.0, 0.0, 0.0, 0.0, 0.001, 0.0, 0.0, 0.0, 0.0, 0.001, 0.0, 0.0, -500.0,
                    0.0, 1.0,
                ]);
                ids.extend([sem as u32, (sem >> 32) as u32]);
                first_record += 1;
                1
            } else {
                first_record - start_rec
            };
            groups.extend([first_index, index_count, start_rec, emitted]);
        }

        let cache_key = upload_index_cache_key(parts.len(), first_index_sum, covered_indices);
        if let Some(remainder) = suffix_indices_cached(portal, covered_indices, cache_key)? {
            let sem = interned_placement_semantic_id("urn:webizen:placement:gpu-suffix");
            groups.extend([covered_indices, remainder, first_record, 1]);
            push_instance_with_semantic(
                transforms,
                ids,
                seen_semantics,
                sem,
                "urn:webizen:placement:gpu-suffix",
                [0.0; 3],
                [0.0, 0.0, 0.0, 1.0],
                [1.0; 3],
                [0.0; 3],
                [1.0; 3],
            )?;
        }

        let count = ids.len() / 2;
        if count == 0 {
            return Ok(());
        }
        let byte_len = count * portal.mesh_instance_record_stride() as usize;
        packed.resize(byte_len, 0u8);
        portal.pack_mesh_instance_records(transforms, ids, packed)?;
        if groups == last_groups && packed == last_packed {
            return Ok(());
        }
        let _ =
            portal.set_mesh_instance_groups(portal.mesh_instance_record_version(), groups, packed)?;
        last_groups.clone_from(groups);
        last_packed.clone_from(packed);
        Ok(())
    })
}

fn suffix_indices_cached(
    portal: &QualiaPortal,
    covered: u32,
    cache_key: (usize, u64),
) -> Result<Option<u32>, JsValue> {
    let gpu_indices = if let Some((k, cached)) = CACHED_UPLOAD_INDEX_COUNT.with(|c| c.get()) {
        if k == cache_key {
            cached
        } else {
            let fresh = query_portal_index_count(portal)?;
            CACHED_UPLOAD_INDEX_COUNT.with(|c| c.set(Some((cache_key, fresh))));
            fresh
        }
    } else {
        let fresh = query_portal_index_count(portal)?;
        CACHED_UPLOAD_INDEX_COUNT.with(|c| c.set(Some((cache_key, fresh))));
        fresh
    };
    validate_suffix_remainder(gpu_indices, covered)
}

#[allow(clippy::too_many_arguments)]
fn push_instance_with_semantic(
    transforms: &mut Vec<f32>,
    ids: &mut Vec<u32>,
    seen_semantics: &mut std::collections::HashSet<u64>,
    semantic: u64,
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
        return Err(err("Invalid authored prototype placement"));
    }
    let [qx, qy, qz, qw] = rotation_q;
    let q_norm_sq = qx * qx + qy * qy + qz * qz + qw * qw;
    let unit_q = if q_norm_sq.is_finite() && q_norm_sq > 1e-12 {
        let inv = 1.0 / q_norm_sq.sqrt();
        [qx * inv, qy * inv, qz * inv, qw * inv]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    let rotation = qualia_core_db::audio::qac::spatial_dsp::wigner_rotation::rotation_matrix_from_quaternion_f64(
        unit_q,
    )
    .map_err(|e| err(format!("Invalid native placement quaternion for {label_id}: {e:?}")))?;
    for col in 0..3 {
        for row in 0..3 {
            transforms.push((rotation[row][col] * scale[col] * extra_scale[col]) as f32);
        }
        transforms.push(0.);
    }
    transforms.extend([
        (translation[0] + extra[0]) as f32,
        (translation[1] + extra[1]) as f32,
        (translation[2] + extra[2]) as f32,
    ]);
    transforms.push(1.);
    if !seen_semantics.insert(semantic) {
        return Err(err("Duplicate native placement identity"));
    }
    ids.extend([semantic as u32, (semantic >> 32) as u32]);
    Ok(())
}
