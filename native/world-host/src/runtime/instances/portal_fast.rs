//! Fast zero-JSON resident instance re-binding with camera-distance culling.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::epoch::{
    interned_placement_semantic_id, is_placement_visible_in_epoch, FastInstancePackScratch,
    ACTIVE_INSTANCED_DRAW_BUDGET, CACHED_UPLOAD_INDEX_COUNT, FAST_PACK_SCRATCH,
};
use super::portal_bind::{query_portal_index_count, validate_suffix_remainder};
use super::types::{is_stowed_scale, upload_index_cache_key};
use qualia_core_db::render::portal::slot_residency::SlotTransform;

/// Returns `true` for dynamic/hideable scene assets (flight/space craft, plumes, operators,
/// far-ring `#lod2` cohorts) whose empty `placements` list means hidden (zero instances),
/// rather than a static world-origin terrain/building mesh.
pub(super) fn is_dynamic_hideable_asset_id(part_id: &str) -> bool {
    part_id.ends_with("#lod2")
        || part_id.starts_with("stowed-")
        || part_id.starts_with("celestial-")
        || part_id.starts_with("ocs-star-taxi")
        || part_id.starts_with("eva-pilot")
        || part_id.starts_with("field-studio-operator-")
        || part_id.starts_with("humancentrichealth-")
        || part_id.contains("plume")
        || part_id.contains("thruster")
        || part_id.contains("warp-bubble")
        || part_id.contains("nav-guide")
        || part_id.contains("conversion-pods")
}

/// Generic species-agnostic cull radius (metres) computed from bounding radius and the active
/// Plenum quality scalar (`0.35..=1.0`), tuned so canopies and shrubs populate naturally across
/// the 600 m catchment (`REQ-RENDER-03`).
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
                1.2
            } else if placement_count > 12 {
                3.2
            } else {
                6.0
            }
        });
    let raw_r = super::super::plenum_actor::generic_cull_radius_m(bound_r, q);
    let max_cap_m = if bound_r <= 1.5 {
        120.0 * q.sqrt()
    } else if bound_r <= 4.5 {
        220.0 * q.sqrt()
    } else {
        360.0 * q.sqrt()
    };
    Some(raw_r.max(max_cap_m * 0.72).min(max_cap_m).max(48.0))
}

fn placement_to_slot_transform_with_overlay(
    translation: [f64; 3],
    rotation_q: [f64; 4],
    scale: [f64; 3],
    extra: [f64; 3],
    extra_scale: [f64; 3],
) -> SlotTransform {
    SlotTransform {
        translation: [
            (translation[0] + extra[0]) as f32,
            (translation[1] + extra[1]) as f32,
            (translation[2] + extra[2]) as f32,
        ],
        rotation: [
            rotation_q[0] as f32,
            rotation_q[1] as f32,
            rotation_q[2] as f32,
            rotation_q[3] as f32,
        ],
        scale: [
            (scale[0] * extra_scale[0]) as f32,
            (scale[1] * extra_scale[1]) as f32,
            (scale[2] * extra_scale[2]) as f32,
        ],
    }
}

/// Fast zero-JSON resident instance re-bind with camera-distance culling, prototype-scoped
/// budgeting (`SPC-04`: unique prototype mesh triangles charged ONCE + compact per-instance
/// struct cost, never `proto_tris * instance_count`), zero 3-tree eucalyptus cap, and complete
/// omission of hidden/culled placements (zero subterranean `[0, -500, 0]` sentinels).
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
    let proto_tri_budget = ACTIVE_INSTANCED_DRAW_BUDGET.with(|c| c.get());
    let max_inst_cap = super::super::stream::species_lod::MAX_SCENE_GPU_INSTANCES;
    let max_scene_instances = ((max_inst_cap as f64 * q.clamp(0.35, 1.0)) as usize).clamp(3_000, max_inst_cap);
    let is_incremental_slots =
        upload["loader"].as_str() == Some("QualiaPortal::incremental_slots");

    if is_incremental_slots {
        let mut remaining_proto_tris = proto_tri_budget;
        let mut remaining_instances = max_scene_instances;
        let mut dist_order: Vec<(f64, usize)> = Vec::with_capacity(256);

        for part in parts {
            let Some(part_id) = part["id"].as_str() else {
                continue;
            };
            let index_count = part["index_count"].as_u64().unwrap_or(0);
            if index_count == 0 {
                continue;
            }
            let part_tris = (index_count / 3).max(1);
            let asset = scene.assets.iter().find(|a| a.id == part_id);
            let placement_count = asset.map(|a| a.placements.len()).unwrap_or(0);
            let cull_r2 = runtime_cull_radius_m(part, placement_count, q).map(|r| r * r);
            let extra = overlay
                .map(|live| live.overlay(part_id, placement_count > 0))
                .unwrap_or([0.; 3]);
            let extra_scale = overlay
                .map(|live| live.overlay_scale(part_id))
                .unwrap_or([1.; 3]);

            let mut slot_transforms: Vec<SlotTransform> = Vec::new();
            if let Some(a) = asset.filter(|a| !a.placements.is_empty()) {
                if a.placements.len() == 1 {
                    let placement = &a.placements[0];
                    if !is_stowed_scale(placement.scale)
                        && is_placement_visible_in_epoch(&placement.id)
                        && remaining_instances > 0
                    {
                        slot_transforms.push(placement_to_slot_transform_with_overlay(
                            placement.translation,
                            placement.rotation,
                            placement.scale,
                            extra,
                            extra_scale,
                        ));
                        let cost = super::super::stream::species_lod::compute_prototype_scoped_budget(part_tris, 1);
                        remaining_proto_tris = remaining_proto_tris.saturating_sub(cost.effective_budget_units);
                        remaining_instances = remaining_instances.saturating_sub(cost.instance_count);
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
                    if !dist_order.is_empty() && remaining_proto_tris >= part_tris {
                        let emit_count = dist_order.len().min(remaining_instances);
                        let cost = super::super::stream::species_lod::compute_prototype_scoped_budget(part_tris, emit_count);
                        // Charge unique prototype geometry ONCE (`SPC-04`), never per instance.
                        remaining_proto_tris = remaining_proto_tris.saturating_sub(cost.effective_budget_units);
                        for &(_d2, p_idx) in dist_order.iter().take(emit_count) {
                            if remaining_instances == 0 {
                                break;
                            }
                            let placement = &a.placements[p_idx];
                            slot_transforms.push(placement_to_slot_transform_with_overlay(
                                placement.translation,
                                placement.rotation,
                                placement.scale,
                                extra,
                                extra_scale,
                            ));
                            remaining_instances = remaining_instances.saturating_sub(1);
                        }
                    }
                }
            } else if !is_stowed_scale(extra_scale)
                && !is_dynamic_hideable_asset_id(part_id)
                && remaining_instances > 0
            {
                slot_transforms.push(placement_to_slot_transform_with_overlay(
                    [0.0; 3],
                    [0.0, 0.0, 0.0, 1.0],
                    [1.0; 3],
                    extra,
                    extra_scale,
                ));
                remaining_proto_tris = remaining_proto_tris.saturating_sub(part_tris);
                remaining_instances = remaining_instances.saturating_sub(1);
            }

            let _ = portal.set_slot_instances(part_id, slot_transforms);
        }
        return Ok(());
    }

    // Legacy merged-mesh fast-pack path: prototype-scoped budgeting (no per_species_soft_cap)
    // and zero-count draw groups when a part has zero visible instances (zero -500 m sentinels).
    let mut remaining_proto_tris = proto_tri_budget;
    let mut remaining_instances = max_scene_instances;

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
                        && remaining_instances > 0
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
                        remaining_proto_tris = remaining_proto_tris.saturating_sub(part_tris);
                        remaining_instances = remaining_instances.saturating_sub(1);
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
                    if !dist_order.is_empty() && remaining_proto_tris >= part_tris {
                        // Charge unique prototype geometry ONCE (`SPC-04`); additional instances
                        // only consume compact 96-byte instance record slots.
                        remaining_proto_tris = remaining_proto_tris.saturating_sub(part_tris);
                        for &(_d2, p_idx) in &dist_order {
                            if remaining_instances == 0 {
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
                            remaining_instances = remaining_instances.saturating_sub(1);
                        }
                    }
                }
            } else if !is_stowed_scale(extra_scale)
                && !is_dynamic_hideable_asset_id(part_id)
                && remaining_instances > 0
            {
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
                remaining_proto_tris = remaining_proto_tris.saturating_sub(part_tris);
                remaining_instances = remaining_instances.saturating_sub(1);
            }
            let emitted = first_record - start_rec;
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
