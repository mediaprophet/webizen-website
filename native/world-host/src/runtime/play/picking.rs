// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Canvas picking, epistemic badge lookup, asset kind classification, and context menu dispatch.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(crate) fn consume_pick(w: &mut World) -> Result<bool, JsValue> {
    let hex = w.portal.selected_semantic_id();
    if hex.is_empty() {
        return Ok(false);
    }
    w.receipt["picked_semantic_id"] = json!(hex);
    let Some((placement_id, asset_id)) = placement_for_semantic(w, &hex) else {
        return Ok(true);
    };
    // Keep the Poet Radial Context Orb as the sole click popup; `#native-play-toolbox`
    // opens only when the visitor explicitly chooses "Inspect" inside the orb or presses `E`.
    close_toolbox();
    w.receipt["play_pick"] = json!("gpu");
    w.receipt["picked_asset"] = json!(asset_id);
    w.receipt["picked_placement"] = json!(placement_id);
    Ok(true)
}

pub(super) fn epistemic_badge_for_asset(asset_id: &str) -> (&'static str, &'static str) {
    let lower = asset_id.to_ascii_lowercase();
    if lower.contains("ocs-star-taxi")
        || lower.contains("star-taxi")
        || lower.contains("warp-bubble")
        || lower.contains("ion-plume")
        || lower.contains("thruster")
        || lower.starts_with("tidal-vessel")
        || lower.starts_with("observatory--")
        || lower.starts_with("memory-frond")
    {
        return (
            "FICTIONAL",
            "Speculative or creative world construct authored in Webizen",
        );
    }
    if lower.contains("counterfactual") || lower.starts_with("scenario-") {
        return (
            "COUNTERFACTUAL",
            "Counterfactual civic or ecological scenario branch",
        );
    }
    if lower.starts_with("poiesis-")
        || lower.contains("rhizosphere")
        || lower.contains("proposal")
        || lower.contains("hypothesis")
        || lower.starts_with("biology--")
    {
        return (
            "HYPOTHESIS",
            "Analytical hypothesis or community proposal layer",
        );
    }
    if lower == "jayco-1980s-vintage-camper"
        || lower.starts_with("vintage-windup-camper")
        || lower.starts_with("car-passat-b7")
        || lower.starts_with("era-vehicle-")
        || lower.starts_with("starlink-mini")
        || lower.starts_with("solar-array")
        || lower.starts_with("field-studio-")
        || lower.starts_with("cotter-cg-")
        || lower.starts_with("cotter-dome-tent")
        || lower.starts_with("cotter-river-access-steps")
        || lower.starts_with("footbridge")
        || lower.starts_with("humancentrichealth-")
        || is_explorer_tim_subject(&lower)
    {
        return (
            "MODEL ESTIMATE",
            "Parametric 10D engineering or anatomical reconstruction",
        );
    }
    (
        "EMPIRICAL",
        "Empirically anchored SE Australia GIS, hydrology, or biosphere record",
    )
}

pub(super) fn classify_picked_asset_kind(w: &World, asset_id: &str) -> &'static str {
    let lower = asset_id.to_ascii_lowercase();
    if lower == "jayco-1980s-vintage-camper"
        || lower.starts_with("vintage-windup-camper")
        || lower.contains("camper")
        || lower.contains("jayco")
    {
        return "camper";
    }
    if lower.starts_with("car-passat-b7")
        || lower.starts_with("era-vehicle-")
        || lower == "ocs-star-taxi"
        || lower.contains("vehicle")
        || lower.contains("taxi")
    {
        return "vehicle";
    }
    if lower.starts_with("starlink-mini")
        || lower.starts_with("solar-array")
        || lower.starts_with("field-studio-")
        || lower.contains("awning")
        || lower.contains("desk")
        || lower.contains("laptop")
    {
        return "camp-gear";
    }
    if is_explorer_tim_subject(&lower)
        || lower.contains("explorer")
        || lower.contains("pilot")
        || lower.starts_with("humancentrichealth-")
    {
        return "explorer";
    }
    let norm = lower.strip_suffix("-rhizosphere").unwrap_or(&lower);
    let species_kingdom = PLAY_BRIDGE.with(|b| {
        b.borrow()
            .species_entries
            .iter()
            .find(|s| s.slug == norm || s.slug == lower)
            .map(|s| s.kingdom.clone())
    });
    if let Some(kingdom) = species_kingdom {
        if kingdom.eq_ignore_ascii_case("Animalia") || kingdom.to_ascii_lowercase().contains("fauna") {
            return "fauna";
        }
        return "flora";
    }
    if species_for_asset(w, asset_id).is_some() {
        if lower.contains("kangaroo")
            || lower.contains("platypus")
            || lower.contains("wombat")
            || lower.contains("magpie")
            || lower.contains("kookaburra")
            || lower.contains("cockatoo")
            || lower.contains("rosella")
            || lower.contains("echidna")
            || lower.contains("wallaby")
            || lower.contains("koala")
            || lower.contains("possum")
            || lower.contains("galah")
            || lower.contains("emu")
        {
            return "fauna";
        }
        return "flora";
    }
    if lower.starts_with("ambient-")
        || lower.contains("kangaroo")
        || lower.contains("platypus")
        || lower.contains("wombat")
        || lower.contains("magpie")
        || lower.contains("kookaburra")
        || lower.contains("bird")
        || lower.contains("fish")
        || lower.contains("frog")
    {
        return "fauna";
    }
    if lower.contains("eucalyptus")
        || lower.contains("acacia")
        || lower.contains("casuarina")
        || lower.contains("banksia")
        || lower.contains("grevillea")
        || lower.contains("callistemon")
        || lower.contains("lomandra")
        || lower.contains("tree")
        || lower.contains("shrub")
        || lower.contains("grass")
        || lower.contains("fern")
        || lower.contains("rhizosphere")
    {
        return "flora";
    }
    "structure"
}

pub(super) fn display_label_for_picked_asset(w: &World, asset_id: &str) -> String {
    if matches!(asset_id, "vintage-windup-camper-1980s" | "jayco-1980s-vintage-camper") {
        return "1980s Vintage Camper".to_string();
    }
    if asset_id.starts_with("car-passat-b7") {
        return "Station Wagon Field Car".to_string();
    }
    if asset_id == "ocs-star-taxi" {
        return "OCS Star Taxi".to_string();
    }
    if asset_id.starts_with("starlink-mini") {
        return "Portable LEO Field Terminal".to_string();
    }
    if asset_id.starts_with("solar-array") {
        return "Solar Array".to_string();
    }
    if is_explorer_tim_subject(asset_id) {
        return EXPLORER_TIM_SUBJECT_LABEL.to_string();
    }
    if let Some(lbl) = w
        .macros
        .as_ref()
        .and_then(|live| live.group_id_for_asset(asset_id).and_then(|g| live.group_label_for(g)))
    {
        return lbl.to_string();
    }
    let norm = asset_id.strip_suffix("-rhizosphere").unwrap_or(asset_id);
    if let Some(sp_lbl) = PLAY_BRIDGE.with(|b| {
        b.borrow()
            .species_entries
            .iter()
            .find(|s| s.slug == norm || s.slug == asset_id)
            .map(|s| {
                if s.vernacular_name.is_empty() {
                    s.scientific_name.clone()
                } else {
                    s.vernacular_name.clone()
                }
            })
    }) {
        return sp_lbl;
    }
    let base = asset_id.split("--").next().unwrap_or(asset_id);
    base.split('-')
        .filter(|p| !p.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Secondary-button (right-click) context menu: opens object information and activatable actions,
/// or a place/ground context menu if right-clicking open terrain.
pub(crate) fn open_context_menu_at(
    w: &mut World,
    x: f32,
    y: f32,
    width: u32,
    height: u32,
) -> Result<(), JsValue> {
    if nearest_asset(w, x, y, width, height).is_some() {
        return pick_at(w, x, y, width, height);
    }
    close_toolbox();
    let rect = w.canvas.get_bounding_client_rect();
    let client_x = rect.left() + (x as f64) * rect.width() / (width.max(1) as f64);
    let client_y = rect.top() + (y as f64) * rect.height() / (height.max(1) as f64);
    super::super::ui::emit_custom_event(
        "webizen:radial-orb-open",
        &json!({
            "x": client_x,
            "y": client_y,
            "asset_id": "cotter-bend-terrain",
            "label": "Cotter Bend · Murrumbidgee Valley",
            "kind": "place",
            "epistemic": "E1",
            "epistemic_note": "Real-world WGS-84 / LocalEnu catchment terrain. Left-click terrain to walk there; right-click any object for its actions & semantic info.",
            "ocs_coords": "-35.3250°, 148.9516° · LocalEnu",
        }),
    );
    w.receipt["play_pick"] = json!("context-place");
    w.receipt["picked_pixel"] = json!([x, y]);
    Ok(())
}

/// Primary-button (left-click) interaction in Observe / Walk modes (never in Drive or Fly):
/// - Clicking terrain or a distant object (> 5.5 m) moves the character smoothly to that location.
/// - Clicking a nearby object (<= 5.5 m) opens its semantic information and activatable actions.
#[allow(dead_code)]
pub(crate) fn navigate_or_inspect_at(
    w: &mut World,
    x: f32,
    y: f32,
    width: u32,
    height: u32,
) -> Result<(), JsValue> {
    if let Some((placement_id, asset_id)) = nearest_asset(w, x, y, width, height) {
        let obj_pos = w
            .scene
            .assets
            .iter()
            .find(|a| a.id == asset_id)
            .and_then(|a| {
                a.placements
                    .iter()
                    .find(|p| p.id == placement_id)
                    .or_else(|| a.placements.first())
            })
            .map(|p| [p.translation[0], p.translation[2]]);
        let cam_xz = [w.camera.target[0] as f64, w.camera.target[2] as f64];
        let dist_m = obj_pos
            .map(|p| (p[0] - cam_xz[0]).hypot(p[1] - cam_xz[1]))
            .unwrap_or(0.0);
        if dist_m > 5.5 && super::super::locomotion::current_mode() == super::super::locomotion::MovementMode::WalkExplore {
            if let Some([tx, tz]) = obj_pos {
                close_toolbox();
                super::super::locomotion::set_walk_goal_world(tx, tz);
                let label = display_label_for_picked_asset(w, &asset_id);
                text(
                    "native-world-status",
                    &format!("Walking to {label}. Click when near or right-click anytime for actions & info."),
                );
                w.receipt["play_pick"] = json!("walk-to-object");
                return Ok(());
            }
        }
        return pick_at(w, x, y, width, height);
    }
    if super::super::locomotion::current_mode() == super::super::locomotion::MovementMode::ObserveOrbit {
        if super::super::locomotion::tap_terrain_at(w, x, y, width, height) {
            let _ = super::super::locomotion::set_mode(w, super::super::locomotion::MovementMode::WalkExplore);
            close_toolbox();
            w.receipt["play_pick"] = json!("tap-walk");
            text(
                "native-world-status",
                "Walking to clicked location. Right-click any object for actions & info.",
            );
            return Ok(());
        }
    } else if super::super::locomotion::current_mode() == super::super::locomotion::MovementMode::WalkExplore
        && super::super::locomotion::tap_terrain_at(w, x, y, width, height)
    {
        close_toolbox();
        w.receipt["play_pick"] = json!("tap-walk");
        text(
            "native-world-status",
            "Walking to clicked location. Right-click any object for actions & info.",
        );
        return Ok(());
    }
    close_toolbox();
    w.play_focus_group = None;
    Ok(())
}

pub(crate) fn pick_at(w: &mut World, x: f32, y: f32, width: u32, height: u32) -> Result<(), JsValue> {
    if !w.pending_pick {
        if let Err(e) = w.portal.select_node_at(x, y, width, height) {
            show_error(e);
        }
        w.pending_pick = true;
        w.pending_pick_age = 0;
    }
    if let Some((_placement_id, asset_id)) = nearest_asset(w, x, y, width, height) {
        close_toolbox();
        let rect = w.canvas.get_bounding_client_rect();
        let client_x = rect.left() + (x as f64) * rect.width() / (width.max(1) as f64);
        let client_y = rect.top() + (y as f64) * rect.height() / (height.max(1) as f64);
        let display_label = display_label_for_picked_asset(w, &asset_id);
        let kind = classify_picked_asset_kind(w, &asset_id);
        let (epistemic_code, epistemic_note) = epistemic_badge_for_asset(&asset_id);
        super::super::ui::emit_custom_event(
            "webizen:radial-orb-open",
            &json!({
                "x": client_x,
                "y": client_y,
                "asset_id": asset_id,
                "label": display_label,
                "kind": kind,
                "epistemic": epistemic_code,
                "epistemic_note": epistemic_note,
                "ocs_coords": "-35.3250°, 148.9516° · LocalEnu",
            }),
        );
        w.receipt["play_pick"] = json!("cpu");
        w.receipt["picked_pixel"] = json!([x, y]);
        return Ok(());
    }
    if super::super::locomotion::current_mode() == super::super::locomotion::MovementMode::WalkExplore
        && super::super::locomotion::tap_terrain_at(w, x, y, width, height)
    {
        close_toolbox();
        w.receipt["play_pick"] = json!("tap-walk");
        w.receipt["picked_pixel"] = json!([x, y]);
        text("native-world-status", "Walking toward tapped point. Tap an object or press E to inspect.");
        return Ok(());
    }
    // Empty sky/ground click: close any open toolbox silently (no "This: Nothing to do with this yet." popup).
    close_toolbox();
    w.play_focus_group = None;
    w.receipt["play_pick"] = json!("cpu-miss");
    w.receipt["picked_pixel"] = json!([x, y]);
    w.receipt["play_toolbox"] = json!({
        "group": Value::Null,
        "placement": Value::Null,
        "asset": Value::Null,
        "sparql_hits": 0,
        "actions": []
    });
    Ok(())
}
