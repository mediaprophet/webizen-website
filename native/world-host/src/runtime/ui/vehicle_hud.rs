//! Touring wagon and aero-orbital instrument cluster (`#native-vehicle-cluster`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::events_sky::emit_custom_event;
use super::hud_sync::sync_dynamic_hud;
use super::state::button;
use super::touch_controls::clear_drive_touch_inputs;

pub(super) fn install_vehicle_cluster(state: &Shared) -> Result<(), JsValue> {
    let cluster = element("native-vehicle-cluster", "aside")?;
    cluster.set_attribute("role", "region")?;
    cluster.set_attribute(
        "aria-label",
        "Touring wagon and aero-orbital instrument cluster",
    )?;
    cluster.set_attribute("hidden", "")?;
    cluster.set_text_content(None);

    let head = doc().create_element("div")?;
    head.set_class_name("veh-cluster-head");
    let stage_badge = doc().create_element("span")?;
    stage_badge.set_id("native-veh-stage-badge");
    stage_badge.set_class_name("veh-stage-badge");
    stage_badge.set_attribute("data-stage", "ground-drive")?;
    stage_badge.set_text_content(Some("ROAD DRIVE"));
    head.append_child(&stage_badge)?;
    let speed_bar = doc().create_element("div")?;
    speed_bar.set_class_name("veh-speed-bar");
    speed_bar.set_attribute("aria-hidden", "true")?;
    let speed_fill = doc().create_element("span")?;
    speed_fill.set_id("native-veh-speed-fill");
    speed_fill.set_class_name("veh-speed-fill");
    speed_bar.append_child(&speed_fill)?;
    head.append_child(&speed_bar)?;
    cluster.append_child(&head)?;

    let row = doc().create_element("div")?;
    row.set_class_name("veh-telemetry-row");

    let speed_box = doc().create_element("div")?;
    speed_box.set_class_name("veh-metric veh-speed-box");
    let speed_val = doc().create_element("span")?;
    speed_val.set_id("native-veh-speed");
    speed_val.set_class_name("veh-speed-val");
    speed_val.set_text_content(Some("0"));
    let speed_unit = doc().create_element("span")?;
    speed_unit.set_id("native-veh-speed-unit");
    speed_unit.set_class_name("veh-speed-unit");
    speed_unit.set_text_content(Some("km/h"));
    speed_box.append_child(&speed_val)?;
    speed_box.append_child(&speed_unit)?;
    row.append_child(&speed_box)?;

    let gear_box = doc().create_element("div")?;
    gear_box.set_class_name("veh-metric veh-gear-box");
    let gear_lbl = doc().create_element("span")?;
    gear_lbl.set_class_name("veh-label");
    gear_lbl.set_text_content(Some("REGIME"));
    let gear_val = doc().create_element("span")?;
    gear_val.set_id("native-veh-gear");
    gear_val.set_class_name("veh-gear-val");
    gear_val.set_text_content(Some("P"));
    gear_box.append_child(&gear_lbl)?;
    gear_box.append_child(&gear_val)?;
    row.append_child(&gear_box)?;

    let incline_box = doc().create_element("div")?;
    incline_box.set_class_name("veh-metric veh-incline-box");
    let inc_lbl = doc().create_element("span")?;
    inc_lbl.set_class_name("veh-label");
    inc_lbl.set_text_content(Some("ATTITUDE"));
    let inc_vals = doc().create_element("span")?;
    inc_vals.set_class_name("veh-incline-vals");
    let pitch_el = doc().create_element("span")?;
    pitch_el.set_id("native-veh-pitch");
    pitch_el.set_text_content(Some("+0.0°"));
    let slash = doc().create_element("span")?;
    slash.set_text_content(Some(" / "));
    let roll_el = doc().create_element("span")?;
    roll_el.set_id("native-veh-roll");
    roll_el.set_text_content(Some("+0.0°"));
    inc_vals.append_child(&pitch_el)?;
    inc_vals.append_child(&slash)?;
    inc_vals.append_child(&roll_el)?;
    incline_box.append_child(&inc_lbl)?;
    incline_box.append_child(&inc_vals)?;
    row.append_child(&incline_box)?;

    let traction_box = doc().create_element("div")?;
    traction_box.set_class_name("veh-metric veh-traction-box");
    let tr_lbl = doc().create_element("span")?;
    tr_lbl.set_class_name("veh-label");
    tr_lbl.set_text_content(Some("MEDIUM"));
    let tr_val = doc().create_element("span")?;
    tr_val.set_id("native-veh-traction");
    tr_val.set_class_name("veh-traction-val");
    tr_val.set_attribute("data-surface", "Bitumen")?;
    tr_val.set_text_content(Some("Bitumen"));
    traction_box.append_child(&tr_lbl)?;
    traction_box.append_child(&tr_val)?;
    row.append_child(&traction_box)?;

    cluster.append_child(&row)?;

    let actions = doc().create_element("div")?;
    actions.set_class_name("veh-actions-row");
    actions.set_attribute("role", "group")?;
    actions.set_attribute("aria-label", "Vehicle, conversion, and warp quick actions")?;

    let mib_btn = button(&actions, "Aero-Flight")?;
    mib_btn.set_id("native-veh-mib");
    mib_btn.set_class_name("native-pill veh-action-pill veh-convert-pill");
    mib_btn.set_attribute("data-key", "T")?;
    mib_btn.set_attribute("aria-pressed", "false")?;
    mib_btn.set_attribute(
        "aria-label",
        "Toggle road-to-aero-orbital flight conversion (key T)",
    )?;
    let s = state.clone();
    event(mib_btn.unchecked_ref(), "click", move |_| {
        emit_custom_event(
            "webizen:craft-convert-toggle",
            &json!({ "source": "vehicle-cluster" }),
        );
        sync_dynamic_hud(&s);
    })?;

    let warp_btn = button(&actions, "Warp")?;
    warp_btn.set_id("native-veh-warp");
    warp_btn.set_class_name("native-pill veh-action-pill veh-warp-pill");
    warp_btn.set_attribute("data-key", "B")?;
    warp_btn.set_attribute("aria-pressed", "false")?;
    warp_btn.set_attribute(
        "aria-label",
        "Engage or disengage Alcubierre warp bubble above 2.5 km altitude (key B)",
    )?;
    let s = state.clone();
    event(warp_btn.unchecked_ref(), "click", move |_| {
        emit_custom_event(
            "webizen:warp-toggle",
            &json!({ "source": "vehicle-cluster" }),
        );
        sync_dynamic_hud(&s);
    })?;

    let hitch_btn = button(&actions, "Hitch")?;
    hitch_btn.set_id("native-veh-hitch");
    hitch_btn.set_class_name("native-pill veh-action-pill");
    hitch_btn.set_attribute("data-key", "G")?;
    hitch_btn.set_attribute("aria-pressed", "false")?;
    hitch_btn.set_attribute(
        "aria-label",
        "Hitch or unhitch camper trailer (key G, or H while driving)",
    )?;
    let s = state.clone();
    event(hitch_btn.unchecked_ref(), "click", move |_| {
        emit_custom_event("webizen:hitch-toggle", &json!({ "source": "vehicle-cluster" }));
        sync_dynamic_hud(&s);
    })?;

    let lights_btn = button(&actions, "Lights")?;
    lights_btn.set_id("native-veh-lights");
    lights_btn.set_class_name("native-pill veh-action-pill");
    lights_btn.set_attribute("data-key", "L")?;
    lights_btn.set_attribute("aria-pressed", "false")?;
    lights_btn.set_attribute("aria-label", "Toggle headlights (key L)")?;
    let s = state.clone();
    event(lights_btn.unchecked_ref(), "click", move |_| {
        emit_custom_event(
            "webizen:headlights-toggle",
            &json!({ "source": "vehicle-cluster" }),
        );
        sync_dynamic_hud(&s);
    })?;

    let cam_btn = button(&actions, "Cam: Chase")?;
    cam_btn.set_id("native-veh-cam");
    cam_btn.set_class_name("native-pill veh-action-pill");
    cam_btn.set_attribute("data-key", "C")?;
    cam_btn.set_attribute(
        "aria-label",
        "Cycle driving camera: Chase, Bonnet, or Cockpit (key C)",
    )?;
    let s = state.clone();
    event(cam_btn.unchecked_ref(), "click", move |_| {
        emit_custom_event(
            "webizen:drive-camera-toggle",
            &json!({ "source": "vehicle-cluster" }),
        );
        sync_dynamic_hud(&s);
    })?;

    let exit_btn = button(&actions, "Exit")?;
    exit_btn.set_id("native-veh-exit");
    exit_btn.set_class_name("native-pill veh-action-pill veh-exit-pill");
    exit_btn.set_attribute("data-key", "F")?;
    exit_btn.set_attribute("aria-label", "Exit vehicle (key F)")?;
    let s = state.clone();
    event(exit_btn.unchecked_ref(), "click", move |_| {
        clear_drive_touch_inputs();
        emit_custom_event(
            "webizen:drive-toggle",
            &json!({ "active": false, "source": "vehicle-cluster" }),
        );
        sync_dynamic_hud(&s);
    })?;

    cluster.append_child(&actions)?;
    Ok(())
}
