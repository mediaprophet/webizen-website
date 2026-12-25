//! Bottom exploration mode bar, fly vertical controls, and mode/X-Ray UI synchronization.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::anatomy_drawer::{
    current_anatomy_organ, current_anatomy_subject_id, set_anatomy_drawer_open,
};
use super::events_sky::{dispatch_chora_inspect_dataset, emit_custom_event};
use super::hud_sync::sync_dynamic_hud;
use super::state::{
    button, is_driving_now, is_element_open, normalize_play_toggle_label, read_vehicle_active_js,
    HUD_UI,
};
use super::touch_controls::clear_drive_touch_inputs;

fn append_dock_sep(parent: &Element) -> Result<(), JsValue> {
    let sep = doc().create_element("span")?;
    sep.set_class_name("dock-sep");
    sep.set_attribute("aria-hidden", "true")?;
    parent.append_child(&sep)?;
    Ok(())
}

pub(super) fn install_mode_bar(state: &Shared) -> Result<(), JsValue> {
    use super::super::locomotion::MovementMode;

    let bar = element("native-mode-bar", "nav")?;
    bar.set_attribute("role", "toolbar")?;
    bar.set_attribute("aria-label", "Exploration modes, camera perspective, and X-Ray lenses")?;
    bar.set_text_content(None);

    let modes = [
        (
            "native-mode-observe",
            MovementMode::ObserveOrbit,
            "Observe",
            "1",
            "Observe orbit mode (key 1)",
            "Observe mode: drag to orbit, scroll to zoom, or select a tour stop.",
        ),
        (
            "native-mode-walk",
            MovementMode::WalkExplore,
            "Walk",
            "2",
            "Walk explore mode (key 2)",
            "Walk mode: WASD walk, M mouse free-look, F drive wagon, E inspect species.",
        ),
    ];
    for (id, mode, label, kbd, aria, status_copy) in modes {
        let b = button(&bar, label)?;
        b.set_id(id);
        b.set_class_name("native-pill");
        b.set_attribute("data-key", kbd)?;
        b.set_attribute("aria-label", aria)?;
        b.set_attribute(
            "aria-pressed",
            if mode == MovementMode::ObserveOrbit { "true" } else { "false" },
        )?;
        let s = state.clone();
        event(b.unchecked_ref(), "click", move |_| {
            let was_driving =
                is_driving_now() || super::super::play::is_convertible_craft_flying();
            if was_driving {
                clear_drive_touch_inputs();
                emit_custom_event(
                    "webizen:drive-toggle",
                    &json!({ "active": false, "source": "mode-bar", "target_mode": mode.as_str() }),
                );
            }
            {
                let mut w = s.borrow_mut();
                if let Err(e) = super::super::locomotion::set_mode(&mut w, mode) {
                    show_error(e);
                    return;
                }
                text("native-world-status", status_copy);
            }
            sync_dynamic_hud(&s);
        })?;
    }

    let drive_btn = button(&bar, "Drive")?;
    drive_btn.set_id("native-mode-drive");
    drive_btn.set_class_name("native-pill");
    drive_btn.set_attribute("data-key", "F")?;
    drive_btn.set_attribute("aria-pressed", "false")?;
    drive_btn.set_attribute("aria-label", "Drive touring wagon and camper (key F)")?;
    let s = state.clone();
    event(drive_btn.unchecked_ref(), "click", move |_| {
        let next_active = !(is_driving_now() || super::super::play::is_convertible_craft_flying());
        if !next_active {
            clear_drive_touch_inputs();
        }
        emit_custom_event(
            "webizen:drive-toggle",
            &json!({ "active": next_active, "source": "mode-bar" }),
        );
        sync_dynamic_hud(&s);
    })?;

    let fly_btn = button(&bar, "Fly")?;
    fly_btn.set_id("native-mode-fly");
    fly_btn.set_class_name("native-pill");
    fly_btn.set_attribute("data-key", "3")?;
    fly_btn.set_attribute("aria-pressed", "false")?;
    fly_btn.set_attribute("aria-label", "Fly glide mode (key 3)")?;
    let s = state.clone();
    event(fly_btn.unchecked_ref(), "click", move |_| {
        let was_driving = is_driving_now();
        if was_driving {
            clear_drive_touch_inputs();
            emit_custom_event(
                "webizen:drive-toggle",
                &json!({ "active": false, "source": "mode-bar", "target_mode": "fly" }),
            );
        }
        {
            let mut w = s.borrow_mut();
            if let Err(e) = super::super::locomotion::set_mode(&mut w, MovementMode::FlyGlide) {
                show_error(e);
                return;
            }
            text(
                "native-world-status",
                "Fly mode: Space ascend, Q/Ctrl descend, climb from creek to orbit.",
            );
        }
        sync_dynamic_hud(&s);
    })?;

    append_dock_sep(&bar)?;

    let view_btn = button(&bar, "1st/3rd")?;
    view_btn.set_id("native-view-toggle");
    view_btn.set_class_name("native-pill");
    view_btn.set_attribute("data-key", "V")?;
    view_btn.set_attribute("aria-pressed", "false")?;
    view_btn.set_attribute("title", "Toggle 1st / 3rd person perspective (V)")?;
    view_btn.set_attribute("aria-label", "Toggle 1st or 3rd person camera perspective (key V)")?;
    let s = state.clone();
    event(view_btn.unchecked_ref(), "click", move |_| {
        let first_person = {
            let mut w = s.borrow_mut();
            !super::super::locomotion::toggle_perspective(&mut w)
        };
        emit_custom_event(
            "webizen:camera-perspective-toggle",
            &json!({
                "first_person": first_person,
                "perspective": if first_person { "first-person" } else { "third-person-chase" }
            }),
        );
        sync_dynamic_hud(&s);
    })?;

    let freelook_btn = button(&bar, "Free-Look")?;
    freelook_btn.set_id("native-freelook-toggle");
    freelook_btn.set_class_name("native-pill dock-desktop-pill");
    freelook_btn.set_attribute("data-key", "M")?;
    freelook_btn.set_attribute("aria-pressed", "false")?;
    freelook_btn.set_attribute("title", "Lock mouse cursor for smooth mouselook (M, Esc to unlock)")?;
    freelook_btn.set_attribute("aria-label", "Toggle pointer-locked mouselook (key M)")?;
    let s = state.clone();
    event(freelook_btn.unchecked_ref(), "click", move |_| {
        let was_locked = doc().pointer_lock_element().is_some();
        {
            let w = s.borrow();
            let _ = super::super::input::toggle_pointer_lock(w.canvas.unchecked_ref());
        }
        let locked = doc().pointer_lock_element().is_some();
        if let Some(btn) = doc().get_element_by_id("native-freelook-toggle") {
            let _ = btn.set_attribute("aria-pressed", if locked { "true" } else { "false" });
        }
        if locked {
            text(
                "native-world-status",
                "Mouse Free-Look locked — move mouse to steer camera; press M or Esc to release.",
            );
        } else if was_locked {
            text("native-world-status", "Mouse cursor released.");
        }
    })?;

    append_dock_sep(&bar)?;

    let rhizo = button(&bar, "Rhizosphere")?;
    rhizo.set_id("native-rhizosphere-toggle");
    rhizo.set_class_name("native-pill");
    rhizo.set_attribute("data-key", "R")?;
    rhizo.set_attribute("aria-pressed", "false")?;
    rhizo.set_attribute("title", "Toggle Rhizosphere & Mycelium X-Ray Lens (R)")?;
    rhizo.set_attribute("aria-label", "Toggle Rhizosphere X-Ray Lens (key R)")?;
    let s = state.clone();
    event(rhizo.unchecked_ref(), "click", move |_| {
        let active = {
            let mut w = s.borrow_mut();
            super::super::locomotion::toggle_rhizosphere_xray(&mut w)
        };
        emit_custom_event("webizen:rhizosphere-toggle", &json!({ "active": active }));
        sync_dynamic_hud(&s);
    })?;

    let anatomy = button(&bar, "Anatomy")?;
    anatomy.set_id("native-anatomy-toggle");
    anatomy.set_class_name("native-pill");
    anatomy.set_attribute("aria-controls", "native-anatomy-drawer")?;
    anatomy.set_attribute("aria-expanded", "false")?;
    anatomy.set_attribute("aria-pressed", "false")?;
    anatomy.set_attribute("title", "Inspect Anatomy & Personal Wellbeing Dyad")?;
    anatomy.set_attribute(
        "aria-label",
        "Toggle subject-aware anatomy inspection and personal wellbeing dyad drawer",
    )?;
    let s = state.clone();
    event(anatomy.unchecked_ref(), "click", move |_| {
        let active = {
            let mut w = s.borrow_mut();
            super::super::locomotion::toggle_anatomy_xray(&mut w)
        };
        super::super::play::html_class(active, "anatomy-xray");
        set_anatomy_drawer_open(active);
        let subject = current_anatomy_subject_id();
        let organ = current_anatomy_organ();
        emit_custom_event(
            "webizen:anatomy-toggle",
            &json!({ "active": active, "subject": subject, "organ": organ }),
        );
        emit_custom_event("webizen:anatomy-xray-toggle", &json!({ "active": active }));
        sync_dynamic_hud(&s);
    })?;

    let inspect = button(&bar, "Inspect")?;
    inspect.set_id("native-inspect-action");
    inspect.set_class_name("native-pill");
    inspect.set_attribute("data-key", "E")?;
    inspect.set_attribute("title", "Inspect nearest species or exhibit (E)")?;
    inspect.set_attribute("aria-label", "Inspect nearest species or exhibit (key E)")?;
    let s = state.clone();
    event(inspect.unchecked_ref(), "click", move |_| {
        let mut w = s.borrow_mut();
        if let Err(e) = super::super::play::interact_nearest(&mut w) {
            show_error(e);
        } else {
            #[cfg(target_arch = "wasm32")]
            {
                let place_id = w.receipt["place"]
                    .as_str()
                    .unwrap_or("nearest")
                    .to_string();
                let payload = json!({
                    "source": "hud-inspect",
                    "place": place_id,
                })
                .to_string();
                dispatch_chora_inspect_dataset("inspect", &place_id, &payload);
            }
        }
    })?;

    if let Some(play_btn) = doc().get_element_by_id("native-play-toggle") {
        play_btn.set_class_name("native-pill native-play-dock-btn");
        bar.append_child(&play_btn)?;
        normalize_play_toggle_label(&doc());
        event(play_btn.unchecked_ref(), "click", move |_| {
            normalize_play_toggle_label(&doc());
        })?;
    }

    let fly_nav = element("native-fly-controls", "nav")?;
    fly_nav.set_attribute("aria-label", "Vertical flight controls")?;
    fly_nav.set_attribute("hidden", "")?;
    fly_nav.set_text_content(None);

    let up_btn = button(&fly_nav, "Ascend")?;
    up_btn.set_id("native-fly-up");
    up_btn.set_class_name("native-pill");
    up_btn.set_attribute("data-key", "Space")?;
    up_btn.set_attribute("aria-label", "Ascend in flight")?;
    event(up_btn.unchecked_ref(), "pointerdown", move |e| {
        e.stop_propagation();
        super::super::locomotion::set_vertical_input(Some(true), None);
    })?;
    for ev_name in ["pointerup", "pointercancel", "pointerleave"] {
        event(up_btn.unchecked_ref(), ev_name, move |_| {
            super::super::locomotion::set_vertical_input(Some(false), None);
        })?;
    }

    let down_btn = button(&fly_nav, "Descend")?;
    down_btn.set_id("native-fly-down");
    down_btn.set_class_name("native-pill");
    down_btn.set_attribute("data-key", "Q")?;
    down_btn.set_attribute("aria-label", "Descend in flight")?;
    event(down_btn.unchecked_ref(), "pointerdown", move |e| {
        e.stop_propagation();
        super::super::locomotion::set_vertical_input(None, Some(true));
    })?;
    for ev_name in ["pointerup", "pointercancel", "pointerleave"] {
        event(down_btn.unchecked_ref(), ev_name, move |_| {
            super::super::locomotion::set_vertical_input(None, Some(false));
        })?;
    }

    Ok(())
}

pub(in super::super) fn sync_mode_ui(
    mode: super::super::locomotion::MovementMode,
    rhizosphere: bool,
) {
    use super::super::locomotion::MovementMode;
    use super::super::play::html_class;

    let is_driving = mode == MovementMode::DriveVehicle
        || super::super::play::is_vehicle_active()
        || read_vehicle_active_js();
    let craft_flying = super::super::play::is_convertible_craft_flying();
    let anatomy = super::super::locomotion::anatomy_xray_active();
    let first_person = !super::super::locomotion::third_person_active();
    let mode_code = match mode {
        MovementMode::ObserveOrbit => 0,
        MovementMode::WalkExplore => 1,
        MovementMode::FlyGlide => 2,
        MovementMode::DriveVehicle => 3,
    };
    let sig = (
        mode_code,
        is_driving,
        craft_flying,
        rhizosphere,
        anatomy,
        first_person,
    );
    let d = doc();
    normalize_play_toggle_label(&d);
    let dom_ready = d.get_element_by_id("native-mode-bar").is_some();
    if dom_ready && HUD_UI.with(|h| h.borrow().last_mode_ui_sig == Some(sig)) {
        return;
    }

    html_class(mode == MovementMode::ObserveOrbit && !is_driving, "mode-observe");
    html_class(mode == MovementMode::WalkExplore && !is_driving, "mode-walk");
    html_class(mode == MovementMode::FlyGlide && !is_driving, "mode-fly");
    html_class(is_driving || craft_flying, "drive-mode");
    html_class(rhizosphere, "rhizosphere-xray");
    html_class(anatomy, "anatomy-xray");

    if let Some(reticle) = d.get_element_by_id("native-reticle") {
        let show_reticle = !is_driving
            && (mode == MovementMode::WalkExplore || mode == MovementMode::FlyGlide);
        if show_reticle {
            let _ = reticle.remove_attribute("hidden");
        } else {
            let _ = reticle.set_attribute("hidden", "");
        }
    }

    let mode_buttons = [
        (
            "native-mode-observe",
            mode == MovementMode::ObserveOrbit && !is_driving && !craft_flying,
        ),
        (
            "native-mode-walk",
            mode == MovementMode::WalkExplore && !is_driving && !craft_flying,
        ),
        ("native-mode-drive", is_driving || craft_flying),
        (
            "native-mode-fly",
            mode == MovementMode::FlyGlide && !is_driving && !craft_flying,
        ),
    ];
    for (id, active) in mode_buttons {
        if let Some(el) = d.get_element_by_id(id) {
            let _ = el.set_attribute("aria-pressed", if active { "true" } else { "false" });
        }
    }
    if let Some(focused) = d.active_element() {
        let focused_id = focused.id();
        if mode_buttons
            .iter()
            .any(|(id, active)| !*active && *id == focused_id)
        {
            if let Ok(html_el) = focused.dyn_into::<web_sys::HtmlElement>() {
                let _ = html_el.blur();
            }
        }
    }
    for (id, active) in [
        ("native-view-toggle", first_person),
        ("native-rhizosphere-toggle", rhizosphere),
        ("native-anatomy-toggle", anatomy),
    ] {
        if let Some(el) = d.get_element_by_id(id) {
            let _ = el.set_attribute("aria-pressed", if active { "true" } else { "false" });
        }
    }
    if let Some(anat_btn) = d.get_element_by_id("native-anatomy-toggle") {
        let drawer_open = is_element_open(&d, "native-anatomy-drawer");
        let _ = anat_btn.set_attribute("aria-expanded", if drawer_open { "true" } else { "false" });
    }
    if let Some(view_btn) = d.get_element_by_id("native-view-toggle") {
        let _ = view_btn.set_attribute(
            "aria-label",
            if first_person {
                "Camera view: 1st-person explorer (press V for 3rd-person)"
            } else {
                "Camera view: 3rd-person chase (press V for 1st-person)"
            },
        );
    }
    if let Some(joy) = d.get_element_by_id("native-touch-joystick") {
        if is_driving || mode == MovementMode::ObserveOrbit {
            let _ = joy.set_attribute("hidden", "");
            super::super::locomotion::clear_joystick_input();
        } else {
            let _ = joy.remove_attribute("hidden");
        }
    }
    if let Some(fly_nav) = d.get_element_by_id("native-fly-controls") {
        if !is_driving && mode == MovementMode::FlyGlide {
            let _ = fly_nav.remove_attribute("hidden");
        } else {
            let _ = fly_nav.set_attribute("hidden", "");
            super::super::locomotion::set_vertical_input(Some(false), Some(false));
        }
    }
    if let Some(cluster) = d.get_element_by_id("native-vehicle-cluster") {
        if is_driving || craft_flying {
            let _ = cluster.remove_attribute("hidden");
        } else {
            let _ = cluster.set_attribute("hidden", "");
        }
    }
    if let Some(drive_touch) = d.get_element_by_id("native-drive-touch") {
        if is_driving {
            let _ = drive_touch.remove_attribute("hidden");
        } else {
            let _ = drive_touch.set_attribute("hidden", "");
            clear_drive_touch_inputs();
        }
    }
    if dom_ready {
        HUD_UI.with(|h| h.borrow_mut().last_mode_ui_sig = Some(sig));
    }
}
