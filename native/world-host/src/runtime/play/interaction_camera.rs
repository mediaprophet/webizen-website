//! Nearest-object interaction, follow camera framing, and toolbox refresh.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(crate) fn interact_nearest(w: &mut World) -> Result<bool, JsValue> {
    let origin = w.camera.target;
    let uploaded = uploaded_ids(w);
    let mut best_priority: Option<(f32, String, String)> = None;
    let mut best_any: Option<(f32, String, String)> = None;

    for asset in &w.scene.assets {
        if asset.id == "gpu-suffix"
            || asset.id == "habitat-terrain"
            || asset.id.starts_with("catchment-600m-")
        {
            continue;
        }
        if let Some(ids) = uploaded.as_ref() {
            if !ids.contains(asset.id.as_str()) {
                continue;
            }
        }
        let has_placement = !asset.placements.is_empty();
        let extra = w
            .macros
            .as_ref()
            .map(|live| live.overlay(&asset.id, has_placement))
            .unwrap_or([0.; 3]);
        let is_priority = w
            .macros
            .as_ref()
            .and_then(|live| live.group_id_for_asset(&asset.id))
            .is_some()
            || species_for_asset(w, &asset.id).is_some();

        let check_pos = |pos: [f32; 3],
                         placement_id: String,
                         best_priority: &mut Option<(f32, String, String)>,
                         best_any: &mut Option<(f32, String, String)>| {
            let dx = pos[0] - origin[0];
            let dy = pos[1] - origin[1];
            let dz = pos[2] - origin[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist > 28.0 {
                return;
            }
            let slot = if is_priority { best_priority } else { best_any };
            if slot.as_ref().map(|(d, _, _)| dist < *d).unwrap_or(true) {
                *slot = Some((dist, placement_id, asset.id.clone()));
            }
        };

        if has_placement {
            for placement in &asset.placements {
                check_pos(
                    [
                        (placement.translation[0] + extra[0]) as f32,
                        (placement.translation[1] + extra[1]) as f32,
                        (placement.translation[2] + extra[2]) as f32,
                    ],
                    placement.id.clone(),
                    &mut best_priority,
                    &mut best_any,
                );
            }
        } else {
            check_pos(
                [extra[0] as f32, extra[1] as f32, extra[2] as f32],
                asset.id.clone(),
                &mut best_priority,
                &mut best_any,
            );
        }
    }

    if let Some((_, placement_id, asset_id)) = best_priority.or(best_any) {
        fill_toolbox(w, &placement_id, &asset_id)?;
        return Ok(true);
    }

    // Search the 317 SE Australia catchment species placements in PLAY_BRIDGE.
    let nearest_catchment = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        find_nearest_catchment_placement(origin, &br.placements, 35.0)
            .or_else(|| find_nearest_catchment_placement(origin, &br.placements, 120.0))
            .map(|(dist, idx)| (dist, br.placements[idx].clone()))
    });
    if let Some((_, placement_ref)) = nearest_catchment {
        fill_toolbox(w, &placement_ref.id, &placement_ref.slug)?;
        return Ok(true);
    }

    if let Some(places) = w.graph.places.as_array() {
        let mut best_place: Option<(f32, &Value)> = None;
        for p in places {
            let Some(pos) = p.get("position").and_then(Value::as_array) else {
                continue;
            };
            if pos.len() < 3 {
                continue;
            }
            let px = pos[0].as_f64().unwrap_or(0.0) as f32;
            let py = pos[1].as_f64().unwrap_or(0.0) as f32;
            let pz = pos[2].as_f64().unwrap_or(0.0) as f32;
            let dist = ((px - origin[0]).powi(2) + (py - origin[1]).powi(2) + (pz - origin[2]).powi(2)).sqrt();
            if dist <= 40.0 && best_place.as_ref().map(|(d, _)| dist < *d).unwrap_or(true) {
                best_place = Some((dist, p));
            }
        }
        if let Some((_, place_val)) = best_place {
            let id = place_val["id"].as_str().unwrap_or("exhibit");
            let title = place_val["title"].as_str().unwrap_or(id);
            let desc = place_val["description"].as_str().unwrap_or("");
            if let Some(box_el) = doc().get_element_by_id("native-play-toolbox") {
                box_el.remove_attribute("hidden")?;
                text("native-play-toolbox-title", title);
                text("native-play-toolbox-copy", desc);
                text("native-world-status", &format!("Inspecting {title}."));
                if let Some(nav) = doc().get_element_by_id("native-play-toolbox-actions") {
                    nav.set_text_content(None);
                }
            }
            w.receipt["inspected_exhibit"] = json!({"id": id, "title": title});
            return Ok(true);
        }
    }

    text(
        "native-world-status",
        "No species or exhibit within reach. Walk or fly closer, then press E or tap Inspect.",
    );
    Ok(false)
}

pub(crate) fn follow_camera(w: &mut World) -> Result<(), JsValue> {
    if is_vehicle_active()
        || !w.play_mode
        || w.drag.is_some()
        || super::super::locomotion::current_mode() != super::super::locomotion::MovementMode::ObserveOrbit
        || super::super::locomotion::current_regime() != ScaleRegime::LocalEnu
    {
        return Ok(());
    }
    let Some(live) = w.macros.as_ref() else {
        return Ok(());
    };
    let target = live.focus_world();
    if !target.iter().all(|v| v.is_finite()) {
        return Ok(());
    }
    // Respect manual Shift+Drag / middle-drag panning (`CAM-05`): only re-lock onto `live.focus_world()`
    // if the macro travelling party itself actively moved (`> 1 mm`), never fighting user pan!
    let should_follow = PLAY_BRIDGE.with(|b| {
        let Ok(mut br) = b.try_borrow_mut() else {
            return false;
        };
        let focus_moved = match br.last_macro_focus {
            Some(prev) => {
                (prev[0] - target[0]).abs()
                    + (prev[1] - target[1]).abs()
                    + (prev[2] - target[2]).abs()
                    > 1.0e-3
            }
            None => false,
        };
        br.last_macro_focus = Some(target);
        if focus_moved {
            br.manual_pan_active = false;
            true
        } else {
            !br.manual_pan_active
        }
    });
    if !should_follow {
        return Ok(());
    }
    if w.camera.target == target && w.goal.target == target {
        return Ok(());
    }
    w.camera.target = target;
    w.goal.target = target;
    set_camera(w)
}

pub(crate) fn refresh_toolbox(w: &mut World) -> Result<(), JsValue> {
    let Some(group_id) = w.play_focus_group.clone() else {
        return Ok(());
    };
    let asset = w
        .receipt
        .get("play_toolbox")
        .and_then(|v| v.get("asset"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let placement = w
        .receipt
        .get("play_toolbox")
        .and_then(|v| v.get("placement"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if asset.is_empty() {
        render_toolbox(&group_id, w.macros.as_ref().and_then(|l| l.group_label_for(&group_id)).unwrap_or(group_id.as_str()), &[], 0)?;
        return Ok(());
    }
    let _ = group_id;
    fill_toolbox(w, &placement, &asset)
}


