//! Celestial globe placement updates, asset existence checks, and single placement upsert helper.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn apply_celestial_scene_placements(w: &mut World, space_clock_s: f64) -> bool {
    if w.upload.is_null() {
        return false;
    }
    if !w
        .scene
        .assets
        .iter()
        .any(|a| super::super::celestial_bodies::is_celestial_mesh_id(&a.id))
    {
        return false;
    }
    let regime = super::super::locomotion::current_regime();
    let (core_pos, altitude_m) = if current_mode() == MovementMode::ObserveOrbit {
        let alt = w
            .receipt
            .get("locomotion")
            .and_then(|l| l.get("altitude_m"))
            .and_then(Value::as_f64)
            .unwrap_or_else(|| (w.camera.target[1] as f64).max(0.0));
        ([0.0, alt, 0.0], alt)
    } else {
        super::super::locomotion::with_core_mut(|core| (core.pos, core.altitude_m()))
    };
    let instances = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        if regime == ScaleRegime::LocalEnu {
            Vec::new()
        } else {
            let camera_world = if (regime == ScaleRegime::HeliocentricIcrf
                || regime == ScaleRegime::GalacticCosmos)
                && br.convertible_craft.space_seeded_for_heliocentric
            {
                WorldPos64::new(
                    br.convertible_craft.space_pos_m[0],
                    br.convertible_craft.space_pos_m[1],
                    br.convertible_craft.space_pos_m[2],
                )
            } else if regime == ScaleRegime::PlanetaryWgs84
                && br.convertible_craft.space_seeded_for_planetary
            {
                WorldPos64::new(
                    br.convertible_craft.space_pos_m[0],
                    br.convertible_craft.space_pos_m[1],
                    br.convertible_craft.space_pos_m[2],
                )
            } else {
                super::super::celestial_bodies::chase_space_camera_world(&br.ocs_tree, core_pos, altitude_m)
                    .0
            };
            super::super::celestial_bodies::instance_celestial_bodies(&br.ocs_tree, camera_world, regime)
        }
    });
    let mut changed = false;
    for asset in &mut w.scene.assets {
        if !super::super::celestial_bodies::is_celestial_mesh_id(&asset.id) {
            continue;
        }
        let next = instances.iter().find(|inst| inst.mesh_id == asset.id).map(|inst| {
            super::super::celestial_bodies::horizon_gpu_placement_with_spin(
                inst,
                altitude_m,
                regime,
                space_clock_s,
            )
        });
        let (id, translation, rotation, scale) = match next {
            Some(p) => (p.id, p.translation, p.rotation, p.scale),
            None => (
                format!("stowed-{}", asset.id),
                [0.0, -500.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            ),
        };
        if asset.placements.is_empty() {
            asset.placements.push(super::super::instances::Placement {
                id,
                translation,
                rotation,
                scale,
            });
            changed = true;
        } else {
            let p = &mut asset.placements[0];
            if p.translation != translation || p.rotation != rotation || p.scale != scale {
                p.id = id;
                p.translation = translation;
                p.rotation = rotation;
                p.scale = scale;
                changed = true;
            }
        }
    }
    w.receipt["celestial_instances"] = json!(instances
        .iter()
        .map(|inst| inst.id)
        .collect::<Vec<_>>());
    w.receipt["celestial_regime"] = json!(regime.as_str());
    changed
}

#[cfg(target_arch = "wasm32")]
pub(super) fn celestial_has_id(w: &World, id: &str) -> bool {
    let Some(arr) = w.celestial_js_assets.as_ref() else {
        return false;
    };
    for idx in 0..arr.length() {
        let item = arr.get(idx);
        if let Ok(val) = js_sys::Reflect::get(&item, &JsValue::from_str("id")) {
            if val.as_string().as_deref() == Some(id) {
                return true;
            }
        }
    }
    false
}

/// Range-in celestial Enhancement `.10d` + live `ocs-star-taxi` when the visitor leaves LocalEnu.
/// Meshes are not part of the wasm compile and are not fetched at woodland boot.

pub(super) fn upsert_single_placement(
    asset: &mut Asset,
    placement_id: &str,
    translation: [f64; 3],
    rotation: [f64; 4],
    scale: [f64; 3],
) -> bool {
    if asset.placements.is_empty() {
        asset.placements.push(super::super::instances::Placement {
            id: placement_id.to_string(),
            translation,
            rotation,
            scale,
        });
        return true;
    }
    let p = &mut asset.placements[0];
    if p.translation != translation || p.rotation != rotation || p.scale != scale {
        p.id = placement_id.to_string();
        p.translation = translation;
        p.rotation = rotation;
        p.scale = scale;
        return true;
    }
    false
}


