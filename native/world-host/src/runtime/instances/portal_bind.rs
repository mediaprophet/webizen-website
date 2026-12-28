//! Full and budgeted QualiaPortal mesh instance group binding.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::epoch::{
    interned_placement_semantic_id, invalidate_fast_pack_cache, is_placement_visible_in_epoch,
};
use super::portal_fast::{is_dynamic_hideable_asset_id, runtime_cull_radius_m};
use super::types::{is_stowed_scale, Placement};
use qualia_core_db::render::portal::slot_residency::SlotTransform;

pub(in super::super) fn bind(
    portal: &mut QualiaPortal,
    scene: &Scene,
    upload: &Value,
    overlay: Option<&super::super::macros::Live>,
) -> Result<Value, JsValue> {
    let empty = BTreeSet::new();
    bind_parts(portal, scene, upload, false, overlay, &empty)
}

/// Rebuild instance groups from the resident uploaded set (EWM first-paint).
pub(in super::super) fn bind_resident(
    portal: &mut QualiaPortal,
    scene: &Scene,
    upload: &Value,
    overlay: Option<&super::super::macros::Live>,
) -> Result<Value, JsValue> {
    let empty = BTreeSet::new();
    bind_parts(portal, scene, upload, true, overlay, &empty)
}

/// Limit submitted instances using prototype-scoped budgeting (`SPC-04`): unique prototype mesh
/// triangles are charged ONCE per prototype (`upload["total_triangles"]`), while additional
/// hardware copies only consume compact 96-byte instance-record slots (capped at `10_000` max).
/// Hidden or culled parts are omitted cleanly (empty placement slice, zero `-500 m` sentinels).
pub(in super::super) fn bind_budgeted_resident(
    portal: &mut QualiaPortal,
    scene: &Scene,
    upload: &Value,
    overlay: Option<&super::super::macros::Live>,
    target: [f32; 3],
    triangle_budget: u64,
) -> Result<Value, JsValue> {
    let parts = upload["parts"]
        .as_array()
        .ok_or(err("Missing native prototype index spans"))?;
    let triangles: std::collections::BTreeMap<&str, u64> = parts
        .iter()
        .filter_map(|part| Some((part["id"].as_str()?, part["index_count"].as_u64()? / 3)))
        .collect();
    let max_instances: usize = if triangle_budget >= 3_000_000 {
        10_000
    } else if triangle_budget >= 1_000_000 {
        6_000
    } else {
        3_000
    };
    let mut remaining_instances = max_instances;
    let mut view = scene.clone();
    let mut candidates = Vec::new();
    let mut culled_empty: BTreeSet<&str> = BTreeSet::new();
    let mut omitted = 0usize;
    for (idx, asset) in scene.assets.iter().enumerate() {
        let Some(&cost) = triangles.get(asset.id.as_str()) else {
            continue;
        };
        if asset.placements.is_empty() || cost == 0 {
            continue;
        }
        let cull_r2 = runtime_cull_radius_m(
            &serde_json::Value::Null,
            asset.placements.len(),
            super::super::play::plenum_quality_scalar(),
        )
        .map(|r| r * r);
        let mut ordered: Vec<_> = asset
            .placements
            .iter()
            .filter(|place| {
                if is_stowed_scale(place.scale) || !is_placement_visible_in_epoch(&place.id) {
                    return false;
                }
                let dx = place.translation[0] - f64::from(target[0]);
                let dz = place.translation[2] - f64::from(target[2]);
                let d2 = dx * dx + dz * dz;
                cull_r2.map_or(true, |r2| d2 <= r2)
            })
            .map(|place| {
                let dx = place.translation[0] - f64::from(target[0]);
                let dz = place.translation[2] - f64::from(target[2]);
                (dx * dx + dz * dz, place)
            })
            .collect();
        if ordered.is_empty() {
            // Omit hidden/culled species cleanly with empty placements (zero subterranean sentinels).
            view.assets[idx].placements.clear();
            culled_empty.insert(asset.id.as_str());
            continue;
        }
        ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
        view.assets[idx].placements = vec![ordered[0].1.clone()];
        remaining_instances = remaining_instances.saturating_sub(1);
        for (distance, place) in ordered.into_iter().skip(1) {
            candidates.push((distance, idx, place));
        }
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, idx, place) in candidates {
        if remaining_instances > 0 {
            view.assets[idx].placements.push(place.clone());
            remaining_instances -= 1;
        } else {
            omitted += 1;
        }
    }
    let mut receipt = bind_parts(portal, &view, upload, true, overlay, &culled_empty)?;
    receipt["draw_triangle_budget"] = json!(triangle_budget);
    receipt["instance_slot_budget"] = json!(max_instances);
    receipt["placements_deferred_by_draw_budget"] = json!(omitted);
    Ok(receipt)
}

fn bind_parts(
    portal: &mut QualiaPortal,
    scene: &Scene,
    upload: &Value,
    resident: bool,
    overlay: Option<&super::super::macros::Live>,
    culled_empty: &BTreeSet<&str>,
) -> Result<Value, JsValue> {
    invalidate_fast_pack_cache();
    if !resident && scene.assets.iter().all(|a| a.placements.is_empty()) {
        return Ok(Value::Null);
    }
    let parts = upload["parts"]
        .as_array()
        .ok_or(err("Missing native prototype index spans"))?;
    if !resident && parts.len() != scene.assets.len() {
        return Err(err("Native prototype part admission mismatch"));
    }
    if !resident {
        for (asset, part) in scene.assets.iter().zip(parts.iter()) {
            if part["id"] != asset.id {
                return Err(err(
                    "Native prototype order differs from its source manifest",
                ));
            }
        }
    }

    if upload["loader"].as_str() == Some("QualiaPortal::incremental_slots") {
        let mut total_visible = 0usize;
        let mut unique_proto_tris = 0u64;
        for part in parts {
            let part_id = part["id"]
                .as_str()
                .ok_or(err("Native prototype part missing id"))?;
            let index_count = part["index_count"].as_u64().unwrap_or(0);
            if index_count == 0 {
                continue;
            }
            let asset = scene.assets.iter().find(|a| a.id == part_id);
            let mut slot_transforms = Vec::new();
            if !culled_empty.contains(part_id) {
                if let Some(a) = asset.filter(|a| !a.placements.is_empty()) {
                    let extra = overlay
                        .map(|live| live.overlay(part_id, true))
                        .unwrap_or([0.; 3]);
                    let extra_scale = overlay
                        .map(|live| live.overlay_scale(part_id))
                        .unwrap_or([1.; 3]);
                    for placement in &a.placements {
                        if is_stowed_scale(placement.scale)
                            || !is_placement_visible_in_epoch(&placement.id)
                        {
                            continue;
                        }
                        slot_transforms.push(SlotTransform {
                            translation: [
                                (placement.translation[0] + extra[0]) as f32,
                                (placement.translation[1] + extra[1]) as f32,
                                (placement.translation[2] + extra[2]) as f32,
                            ],
                            rotation: [
                                placement.rotation[0] as f32,
                                placement.rotation[1] as f32,
                                placement.rotation[2] as f32,
                                placement.rotation[3] as f32,
                            ],
                            scale: [
                                (placement.scale[0] * extra_scale[0]) as f32,
                                (placement.scale[1] * extra_scale[1]) as f32,
                                (placement.scale[2] * extra_scale[2]) as f32,
                            ],
                        });
                    }
                } else if !is_dynamic_hideable_asset_id(part_id) {
                    let extra = overlay
                        .map(|live| live.overlay(part_id, false))
                        .unwrap_or([0.; 3]);
                    let extra_scale = overlay
                        .map(|live| live.overlay_scale(part_id))
                        .unwrap_or([1.; 3]);
                    if !is_stowed_scale(extra_scale) {
                        slot_transforms.push(SlotTransform {
                            translation: [extra[0] as f32, extra[1] as f32, extra[2] as f32],
                            rotation: [0.0, 0.0, 0.0, 1.0],
                            scale: [
                                extra_scale[0] as f32,
                                extra_scale[1] as f32,
                                extra_scale[2] as f32,
                            ],
                        });
                    }
                }
            }
            if !slot_transforms.is_empty() {
                unique_proto_tris = unique_proto_tris.saturating_add(index_count / 3);
                total_visible = total_visible.saturating_add(slot_transforms.len());
            }
            let _ = portal.set_slot_instances(part_id, slot_transforms);
        }
        return Ok(json!({
            "prototype_groups": parts.len(),
            "source_instances": total_visible,
            "visible_instances": total_visible,
            "ecology_placements": total_visible,
            "packed_record_bytes": total_visible * 96,
            "source_geometry_triangles": upload["total_triangles"].clone(),
            "unique_prototype_triangles": unique_proto_tris,
            "resident_subset": resident,
            "frame": "preserved authored coordinates",
            "transform_provider": "QualiaPortal::set_slot_instances (SPC-04 prototype-scoped, zero sentinels)",
        }));
    }

    let mut transforms = Vec::new();
    let mut ids = Vec::new();
    let mut groups = Vec::with_capacity(parts.len() * 4 + 4);
    let mut semantic_ids = BTreeSet::new();
    let mut first_record = 0u32;
    let mut expanded = 0u64;
    let mut covered_indices = 0u32;
    for part in parts {
        let part_id = part["id"]
            .as_str()
            .ok_or(err("Native prototype part missing id"))?;
        let asset = scene.assets.iter().find(|a| a.id == part_id);
        let first_index = part["first_index"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(err("Invalid native first index"))?;
        let index_count = part["index_count"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(err("Invalid native index count"))?;
        if index_count == 0 {
            continue;
        }
        covered_indices = covered_indices.max(first_index.saturating_add(index_count));
        let start_rec = first_record;
        if !culled_empty.contains(part_id) {
            let identity = Placement {
                id: part_id.to_string(),
                translation: [0.; 3],
                rotation: [0., 0., 0., 1.],
                scale: [1.; 3],
            };
            let placements: &[Placement] = match asset {
                Some(a) if !a.placements.is_empty() => &a.placements,
                _ if is_dynamic_hideable_asset_id(part_id) => &[],
                _ => std::slice::from_ref(&identity),
            };
            for placement in placements {
                if is_stowed_scale(placement.scale) || !is_placement_visible_in_epoch(&placement.id) {
                    continue;
                }
                let offset = overlay
                    .map(|live| {
                        live.overlay(
                            part_id,
                            !asset.map(|a| a.placements.is_empty()).unwrap_or(true),
                        )
                    })
                    .unwrap_or([0.; 3]);
                let sc_mul = overlay
                    .map(|live| live.overlay_scale(part_id))
                    .unwrap_or([1.; 3]);
                if is_stowed_scale(sc_mul) {
                    continue;
                }
                push_instance(
                    &mut transforms,
                    &mut ids,
                    &mut semantic_ids,
                    placement,
                    offset,
                    sc_mul,
                )?;
                first_record += 1;
            }
        }
        let emitted = first_record - start_rec;
        groups.extend([first_index, index_count, start_rec, emitted]);
        expanded += u64::from(index_count / 3) * u64::from(emitted);
    }
    if resident {
        if let Some(remainder) = suffix_indices(portal, covered_indices)? {
            let identity = Placement {
                id: "urn:webizen:placement:gpu-suffix".into(),
                translation: [0.; 3],
                rotation: [0., 0., 0., 1.],
                scale: [1.; 3],
            };
            groups.extend([covered_indices, remainder, first_record, 1]);
            expanded += u64::from(remainder / 3);
            push_instance(
                &mut transforms,
                &mut ids,
                &mut semantic_ids,
                &identity,
                [0.; 3],
                [1.; 3],
            )?;
        }
    }
    let count = ids.len() / 2;
    if count == 0 {
        return Err(err("Native prototype instance groups are empty"));
    }
    if count > 10_000 {
        return Err(err("Native prototype scene exceeds 10,000 source records"));
    }
    if !resident {
        if let Some(expected) = scene.expanded_triangle_count {
            if expected != expanded {
                return Err(err(
                    "Expanded prototype triangle count differs from its actual source geometry",
                ));
            }
        }
    }
    let mut packed = vec![0u8; count * portal.mesh_instance_record_stride() as usize];
    portal.pack_mesh_instance_records(&transforms, &ids, &mut packed)?;
    let result =
        portal.set_mesh_instance_groups(portal.mesh_instance_record_version(), &groups, &packed)?;
    let mut receipt: Value = serde_json::from_str(
        &js_sys::JSON::stringify(&result)?
            .as_string()
            .ok_or(err("Invalid native instance receipt"))?,
    )
    .map_err(err)?;
    receipt["ecology_placements"] = json!(if resident {
        parts
            .iter()
            .filter_map(|part| part["id"].as_str())
            .filter_map(|id| scene.assets.iter().find(|a| a.id == id))
            .map(|a| a.placements.len())
            .sum::<usize>()
    } else {
        scene
            .assets
            .iter()
            .map(|a| a.placements.len())
            .sum::<usize>()
    });
    receipt["packed_record_bytes"] = json!(packed.len());
    receipt["source_geometry_triangles"] = upload["total_triangles"].clone();
    receipt["resident_subset"] = json!(resident);
    receipt["expanded_triangles"] = json!(expanded);
    receipt["transform_provider"] = json!(
        "QualiaDB / Etalon Hamilton quaternion matrix and native ABI inverse-transpose frames"
    );
    Ok(receipt)
}

pub(super) fn query_portal_index_count(portal: &QualiaPortal) -> Result<u32, JsValue> {
    let admitted = portal.scene_render_receipt()?;
    let gpu_indices = js_sys::Reflect::get(&admitted, &"index_count".into())?
        .as_f64()
        .unwrap_or(0.) as u64;
    Ok(u32::try_from(gpu_indices).unwrap_or(0))
}

pub(super) fn validate_suffix_remainder(
    gpu_indices: u32,
    covered: u32,
) -> Result<Option<u32>, JsValue> {
    if gpu_indices <= covered {
        return Ok(None);
    }
    let remainder = gpu_indices - covered;
    if remainder % 3 != 0 {
        return Err(err(
            "instance group partition leaves unowned geometry or records",
        ));
    }
    Ok(Some(remainder))
}

fn suffix_indices(portal: &QualiaPortal, covered: u32) -> Result<Option<u32>, JsValue> {
    let gpu_indices = query_portal_index_count(portal)?;
    validate_suffix_remainder(gpu_indices, covered)
}

fn push_instance(
    transforms: &mut Vec<f32>,
    ids: &mut Vec<u32>,
    semantic_ids: &mut BTreeSet<u64>,
    placement: &Placement,
    extra: [f64; 3],
    extra_scale: [f64; 3],
) -> Result<(), JsValue> {
    if placement
        .translation
        .iter()
        .chain(placement.scale.iter())
        .chain(extra_scale.iter())
        .any(|v| !v.is_finite())
        || placement.scale.iter().any(|v| v.abs() < 1e-8)
        || extra_scale.iter().any(|v| v.abs() < 1e-8)
    {
        return Err(err("Invalid authored prototype placement"));
    }
    let [qx, qy, qz, qw] = placement.rotation;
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
    .map_err(|e| err(format!("Invalid native placement quaternion for {}: {e:?}", placement.id)))?;
    for col in 0..3 {
        for row in 0..3 {
            transforms.push((rotation[row][col] * placement.scale[col] * extra_scale[col]) as f32);
        }
        transforms.push(0.);
    }
    transforms.extend([
        (placement.translation[0] + extra[0]) as f32,
        (placement.translation[1] + extra[1]) as f32,
        (placement.translation[2] + extra[2]) as f32,
    ]);
    transforms.push(1.);
    let semantic = interned_placement_semantic_id(&placement.id);
    if !semantic_ids.insert(semantic) {
        return Err(err("Duplicate native placement identity"));
    }
    ids.extend([semantic as u32, (semantic >> 32) as u32]);
    Ok(())
}
