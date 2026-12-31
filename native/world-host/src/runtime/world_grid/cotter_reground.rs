// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Ground-rooting classification, rigid multi-part assembly re-grounding, and
//! non-tautological DEM surface gap diagnostics for Cotter world assets.

use super::geo_cdlod::ACTIVE_GEO_CDLOD;
use super::regional_render::publish_js_global;
use crate::runtime::World;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) fn is_ground_rooted_asset(id: &str, url: &str) -> bool {
    let id_l = id.to_ascii_lowercase();
    for skip in [
        "terrain", "water", "roads", "rhizosphere", "orbital", "star",
        "homo-sapiens", "explorer", "anas", "gymnorhina", "macropus",
        "passat", "station-wagon", "jayco", "vintage-windup-camper",
        "volvo", "rover", "subaru", "footbridge",
    ] {
        if id_l.contains(skip) {
            return false;
        }
    }
    if url.starts_with("/intenteco/") {
        return true;
    }
    url.starts_with("/poiesis/")
        || id_l.contains("grounds-kit")
        || id_l.contains("building")
        || id_l.contains("observatory")
        || id_l.contains("tidal-vessel")
        || id_l.contains("canopy--")
        || id_l.contains("memory-frond")
        || id_l.contains("biology--")
        || id_l.contains("field-studio-operator")
        || id_l.contains("solar-array")
        || id_l.contains("portable-folding-solar-array")
        || id_l.contains("portable-leo-field-terminal")
        || id_l.contains("tent")
        || id_l.contains("awning")
        || id_l.starts_with("poiesis-")
        || id_l.starts_with("cotter-")
}

/// Group multi-part `/poiesis/` assemblies (`prefix--part`, `field-studio-operator-*`)
/// so every sub-part shares one rigid vertical DEM shift.
fn assembly_group(id: &str) -> Option<&str> {
    if let Some((prefix, _)) = id.split_once("--") {
        if !prefix.is_empty() {
            return Some(prefix);
        }
    }
    if id.starts_with("field-studio-operator-") {
        return Some("field-studio-operator");
    }
    None
}

fn ground_height_at(x: f64, z: f64) -> f64 {
    crate::runtime::sample_active_terrain_height(x, z)
        .or_else(|| crate::runtime::locomotion::sample_active_dem_height(x, z))
        .unwrap_or_else(|| crate::runtime::locomotion::terrain_height_at(x, z))
}

fn sample_footprint_min_ground(x: f64, z: f64, r: f64) -> f64 {
    let mut min_g = ground_height_at(x, z);
    if r > 0.01 {
        let d = r * std::f64::consts::FRAC_1_SQRT_2;
        for (ox, oz) in [
            (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r),
            (d, d), (-d, d), (d, -d), (-d, -d),
        ] {
            let h = ground_height_at(x + ox, z + oz);
            if h.is_finite() {
                min_g = min_g.min(h);
            }
        }
    }
    min_g
}

fn is_plinth_group(g: &str) -> bool {
    matches!(g, "observatory" | "canopy" | "tidal-vessel")
}

fn footprint_radius_and_sink(id: &str, url: &str) -> (f64, f64) {
    let id_l = id.to_ascii_lowercase();
    if id_l.contains("boulder")
        || id_l.contains("cobble")
        || id_l.contains("ironstone")
        || id_l.contains("rock")
    {
        (0.35, 0.26)
    } else if id_l.contains("dome-tent") || id_l.contains("bbq-shelter") || id_l.contains("tent") {
        (1.05, 0.04)
    } else if url.starts_with("/intenteco/")
        && ["eucalyptus", "casuarina", "acacia", "bursaria", "banksia", "dicksonia"]
            .iter()
            .any(|t| id_l.contains(t))
    {
        (0.70, 0.10)
    } else {
        (0.0, 0.0)
    }
}

fn world_aabb_centroid_and_min_y(
    p: &crate::runtime::instances::Placement,
    aabb: Option<([f32; 3], [f32; 3])>,
) -> (f64, f64, f64) {
    if let Some((mn, mx)) = aabb {
        let wx = p.translation[0] + 0.5 * (mn[0] + mx[0]) as f64 * p.scale[0];
        let wz = p.translation[2] + 0.5 * (mn[2] + mx[2]) as f64 * p.scale[2];
        let wy = p.translation[1] + mn[1] as f64 * p.scale[1];
        (wx, wy, wz)
    } else {
        (p.translation[0], p.translation[1], p.translation[2])
    }
}

fn assembly_bucket(grp: &str, p: &crate::runtime::instances::Placement, wx: f64, wz: f64) -> (String, i64, i64) {
    // World-baked single sculptures (identity origin) stay strictly in one rigid cluster.
    if p.translation[0].abs() < 1.0e-4 && p.translation[2].abs() < 1.0e-4 {
        (grp.to_string(), 0, 0)
    } else {
        (grp.to_string(), (wx / 24.0).round() as i64, (wz / 24.0).round() as i64)
    }
}

/// Non-tautological ground-gap measurement comparing resident ground-rooted placements directly
/// against the raw mounted `.10d`/`.f32` surface grid (plus 5x5 locomotion conformity).
pub(super) fn measure_scene_ground_gap_m(w: &World) -> f64 {
    let aabbs = crate::runtime::stream::slot_sync::with_slot_tracker_mut(|t| t.local_aabbs());
    let mut group_min_y: BTreeMap<(String, i64, i64), f64> = BTreeMap::new();
    for asset in &w.scene.assets {
        if !is_ground_rooted_asset(&asset.id, &asset.url) {
            continue;
        }
        let Some(grp) = assembly_group(&asset.id) else {
            continue;
        };
        let aabb = aabbs.get(&asset.id).copied();
        for p in &asset.placements {
            if aabb.is_none() && p.translation[0].abs() < 1.0e-4 && p.translation[2].abs() < 1.0e-4 { continue; }
            let (wx, wy, wz) = world_aabb_centroid_and_min_y(p, aabb);
            let key = assembly_bucket(grp, p, wx, wz);
            group_min_y.entry(key).and_modify(|y| *y = y.min(wy)).or_insert(wy);
        }
    }

    let mut worst = 0.0f64;
    for asset in &w.scene.assets {
        if !is_ground_rooted_asset(&asset.id, &asset.url) {
            continue;
        }
        let grp = assembly_group(&asset.id);
        let aabb = aabbs.get(&asset.id).copied();
        let (rad, sink) = footprint_radius_and_sink(&asset.id, &asset.url);
        for p in &asset.placements {
            if grp.is_some() && aabb.is_none() && p.translation[0].abs() < 1.0e-4 && p.translation[2].abs() < 1.0e-4 { continue; }
            let (wx, wy, wz) = world_aabb_centroid_and_min_y(p, aabb);
            let Some(surface_y) = crate::runtime::sample_active_terrain_height(wx, wz)
                .or_else(|| crate::runtime::locomotion::sample_active_dem_height(wx, wz))
            else {
                continue;
            };
            let min_surf = if rad > 0.01 {
                sample_footprint_min_ground(wx, wz, rad)
            } else {
                surface_y
            };
            let ref_y = if let Some(g) = grp {
                let key = assembly_bucket(g, p, wx, wz);
                group_min_y.get(&key).copied().unwrap_or(wy)
            } else {
                wy + sink
            };
            let target_y = if grp.is_some_and(is_plinth_group) {
                sample_footprint_min_ground(wx, wz, 1.85) - 0.08
            } else {
                min_surf
            };
            let gap = (ref_y - target_y).abs();
            if gap.is_finite() {
                worst = worst.max(gap);
            }
        }
    }
    for iz in -2..=2 {
        for ix in -2..=2 {
            let (x, z) = (ix as f64 * 120.0, iz as f64 * 120.0);
            let h_loc = crate::runtime::locomotion::terrain_height_at(x, z);
            if let Some(h_ref) = crate::runtime::sample_active_terrain_height(x, z)
                .or_else(|| crate::runtime::locomotion::sample_active_dem_height(x, z))
            {
                let gap = (h_loc - h_ref).abs();
                if gap.is_finite() {
                    worst = worst.max(gap);
                }
            }
        }
    }
    (worst * 10_000.0).round() / 10_000.0
}

pub(crate) fn refresh_cotter_ground_gap(w: &mut World) {
    let gap = measure_scene_ground_gap_m(w);
    w.receipt["ground_gap_max_m"] = json!(gap);
    if let Some(obj) = w.receipt["tile_diagnostics"].as_object_mut() {
        obj.insert("max_ground_gap_m".to_string(), json!(gap));
        let snapshot = Value::Object(obj.clone());
        publish_js_global("__webizenTileDiagnostics", &snapshot);
    }
}

pub(crate) fn reground_cotter_world_and_caches(
    w: &mut World,
    species_placements: Option<&mut BTreeMap<String, Vec<crate::runtime::instances::Placement>>>,
    ring_partitions: Option<
        &mut BTreeMap<
            String,
            (
                Vec<crate::runtime::instances::Placement>,
                Vec<crate::runtime::instances::Placement>,
            ),
        >,
    >,
) {
    ACTIVE_GEO_CDLOD.with(|cell| {
        let _ = cell.borrow().register_composite_into_locomotion();
    });
    // Ensure world-baked unplaced /poiesis/ assemblies receive an identity placement so Pass 1/2 seat them.
    for asset in &mut w.scene.assets {
        if asset.placements.is_empty()
            && is_ground_rooted_asset(&asset.id, &asset.url)
            && assembly_group(&asset.id).is_some()
        {
            asset.placements.push(crate::runtime::instances::Placement {
                id: format!("{}-baked", asset.id),
                translation: [0.0, 0.0, 0.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0, 1.0, 1.0],
            });
        }
    }
    if let Some(sp_map) = species_placements {
        for list in sp_map.values_mut() {
            for p in list.iter_mut() {
                p.translation[1] = ground_height_at(p.translation[0], p.translation[2]);
            }
        }
    }
    if let Some(rp_map) = ring_partitions {
        for (near_ps, far_ps) in rp_map.values_mut() {
            for p in near_ps.iter_mut().chain(far_ps.iter_mut()) {
                p.translation[1] = ground_height_at(p.translation[0], p.translation[2]);
            }
        }
    }

    let aabbs = crate::runtime::stream::slot_sync::with_slot_tracker_mut(|t| t.local_aabbs());

    // Pass 1: find one rigid (anchor_xz, min_world_y) datum per multi-part assembly cluster.
    let mut group_anchor: BTreeMap<(String, i64, i64), (f64, f64, f64)> = BTreeMap::new();
    for asset in &w.scene.assets {
        if !is_ground_rooted_asset(&asset.id, &asset.url) {
            continue;
        }
        let Some(grp) = assembly_group(&asset.id) else {
            continue;
        };
        let aabb = aabbs.get(&asset.id).copied();
        for p in &asset.placements {
            if aabb.is_none() && p.translation[0].abs() < 1.0e-4 && p.translation[2].abs() < 1.0e-4 { continue; }
            let (wx, wy, wz) = world_aabb_centroid_and_min_y(p, aabb);
            let key = assembly_bucket(grp, p, wx, wz);
            group_anchor
                .entry(key)
                .and_modify(|entry| {
                    if wy < entry.1 {
                        *entry = (wx, wy, wz);
                    }
                })
                .or_insert((wx, wy, wz));
        }
    }
    let group_delta: BTreeMap<(String, i64, i64), f64> = group_anchor
        .into_iter()
        .map(|(k, (ax, min_y, az))| {
            let target_y = if is_plinth_group(&k.0) {
                sample_footprint_min_ground(ax, az, 1.85) - 0.08
            } else {
                ground_height_at(ax, az)
            };
            (k, target_y - min_y)
        })
        .collect();

    // Pass 2: apply exact ground height or shared rigid assembly delta_y and sync GPU slots.
    let mut moved_slots: Vec<(String, Vec<crate::runtime::instances::Placement>)> = Vec::new();
    for asset in &mut w.scene.assets {
        if !is_ground_rooted_asset(&asset.id, &asset.url) {
            continue;
        }
        let grp = assembly_group(&asset.id).map(ToString::to_string);
        let aabb = aabbs.get(&asset.id).copied();
        let (rad, sink) = footprint_radius_and_sink(&asset.id, &asset.url);
        let mut changed = false;
        for p in &mut asset.placements {
            let new_y = if let Some(ref g) = grp {
                if aabb.is_none() && p.translation[0].abs() < 1.0e-4 && p.translation[2].abs() < 1.0e-4 { continue; }
                let (wx, _wy, wz) = world_aabb_centroid_and_min_y(p, aabb);
                let key = assembly_bucket(g, p, wx, wz);
                let dy = group_delta.get(&key).copied().unwrap_or(0.0);
                p.translation[1] + dy
            } else {
                let min_g = sample_footprint_min_ground(p.translation[0], p.translation[2], rad);
                let local_min_y = aabb.map(|(mn, _)| (mn[1] as f64).clamp(-0.35, 2.5) * p.scale[1]).unwrap_or(0.0);
                min_g - sink - local_min_y
            };
            if (new_y - p.translation[1]).abs() > 1.0e-5 {
                p.translation[1] = new_y;
                changed = true;
            }
        }
        if changed {
            moved_slots.push((asset.id.clone(), asset.placements.clone()));
        }
    }
    if !moved_slots.is_empty() {
        crate::runtime::stream::slot_sync::with_slot_tracker_mut(|tracker| {
            for (slot_id, placements) in &moved_slots {
                if tracker.get(slot_id).is_some() {
                    let _ = tracker.set_instances(&mut w.portal, slot_id, placements);
                }
            }
        });
    }
}
