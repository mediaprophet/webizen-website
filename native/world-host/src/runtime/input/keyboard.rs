//! Keyboard shortcuts, pointer-lock events, and window focus/blur listeners.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::locomotion::MovementMode;
use super::super::*;
use super::modality::{
    is_editable_target, is_interactive_control_target, is_pointer_locked,
    modality_for_pointer_type, set_active_input_modality, toggle_pointer_lock,
    ACTIVE_TOUCH_POINTERS, PINCH_GESTURE_ACTIVE,
};

pub(super) fn install_keyboard_handlers(
    state: &Shared,
    canvas_target: &web_sys::EventTarget,
) -> Result<(), JsValue> {
    let s = state.clone();
    event(canvas_target, "keydown", move |e| {
        if let Ok(e) = e.dyn_into::<KeyboardEvent>() {
            set_active_input_modality("keyboard");
            if super::super::locomotion::current_mode() != MovementMode::ObserveOrbit
                || super::super::play::is_vehicle_active()
            {
                return;
            }
            let input = match e.key().as_str() {
                "ArrowLeft" => Some(("orbit", 30., 0.)),
                "ArrowRight" => Some(("orbit", -30., 0.)),
                "ArrowUp" => Some(("orbit", 0., 25.)),
                "ArrowDown" => Some(("orbit", 0., -25.)),
                "+" | "=" => Some(("zoom", 0., -90.)),
                "-" => Some(("zoom", 0., 90.)),
                _ => None,
            };
            if let Some((kind, dx, dy)) = input {
                e.prevent_default();
                if let Err(e) = camera_input(&mut s.borrow_mut(), kind, dx, dy) {
                    show_error(e)
                }
            }
        }
    })?;

    // Global keyboard shortcuts (1/2/3 modes, M Free-Look, R Rhizosphere X-Ray, E Inspect) & fallback movement.
    if let Some(win) = web_sys::window() {
        event(win.unchecked_ref(), "pointermove", move |e| {
            if let Ok(p) = e.dyn_into::<PointerEvent>() {
                set_active_input_modality(modality_for_pointer_type(&p.pointer_type()));
            }
        })?;

        let s = state.clone();
        event(win.unchecked_ref(), "keydown", move |e| {
            let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
                return;
            };
            set_active_input_modality("keyboard");
            if is_editable_target(k.target()) {
                return;
            }
            let key = k.key();
            if !k.ctrl_key() && !k.meta_key() && !k.alt_key() {
                let exit_drive_if_needed = || {
                    if super::super::play::is_vehicle_active()
                        || super::super::play::is_convertible_craft_flying()
                    {
                        super::super::ui::emit_custom_event(
                            "webizen:drive-toggle",
                            &json!({ "active": false, "source": "keyboard-mode" }),
                        );
                    }
                };
                let handled = match key.as_str() {
                    "1" => {
                        k.prevent_default();
                        exit_drive_if_needed();
                        if is_pointer_locked() {
                            doc().exit_pointer_lock();
                        }
                        let mut w = s.borrow_mut();
                        if let Err(err) =
                            super::super::locomotion::set_mode(&mut w, MovementMode::ObserveOrbit)
                        {
                            show_error(err);
                        }
                        text(
                            "native-world-status",
                            "Observe mode: drag to orbit, scroll to zoom, or select a tour stop.",
                        );
                        true
                    }
                    "2" => {
                        k.prevent_default();
                        exit_drive_if_needed();
                        let mut w = s.borrow_mut();
                        if let Err(err) =
                            super::super::locomotion::set_mode(&mut w, MovementMode::WalkExplore)
                        {
                            show_error(err);
                        }
                        text(
                            "native-world-status",
                            "Walk mode: WASD walk, Shift sprint, Space hop, M free-look, F drive, E inspect.",
                        );
                        true
                    }
                    "3" => {
                        k.prevent_default();
                        if super::super::play::is_vehicle_active() {
                            exit_drive_if_needed();
                        }
                        let mut w = s.borrow_mut();
                        if let Err(err) =
                            super::super::locomotion::set_mode(&mut w, MovementMode::FlyGlide)
                        {
                            show_error(err);
                        }
                        text(
                            "native-world-status",
                            "Fly mode: Space ascend, C/Ctrl descend, WASD glide, climb to orbit.",
                        );
                        true
                    }
                    "m" | "M" => {
                        k.prevent_default();
                        let was_locked = is_pointer_locked();
                        {
                            let w = s.borrow();
                            let _ = toggle_pointer_lock(w.canvas.unchecked_ref());
                        }
                        let now_locked = is_pointer_locked();
                        if was_locked && !now_locked {
                            text("native-world-status", "Mouse cursor released.");
                        } else if now_locked {
                            text(
                                "native-world-status",
                                "Mouse Free-Look locked — move mouse to look smoothly; press M or Esc to release cursor.",
                            );
                        }
                        true
                    }
                    "r" | "R" => {
                        if !super::super::play::is_vehicle_active() {
                            k.prevent_default();
                            super::super::locomotion::toggle_rhizosphere_xray(&mut s.borrow_mut());
                            true
                        } else {
                            false
                        }
                    }
                    "e" | "E" => {
                        k.prevent_default();
                        let mut w = s.borrow_mut();
                        match super::super::space_taxi::handle_world_key(&mut w, &key, "KeyE") {
                            Ok(true) => true,
                            Ok(false) => {
                                if let Err(err) = super::super::play::interact_nearest(&mut w) {
                                    show_error(err);
                                }
                                true
                            }
                            Err(err) => {
                                show_error(err);
                                true
                            }
                        }
                    }
                    "f" | "F" => {
                        if super::super::space_taxi::is_boarded() {
                            k.prevent_default();
                            if let Err(err) = super::super::space_taxi::handle_world_key(
                                &mut s.borrow_mut(),
                                &key,
                                "KeyF",
                            ) {
                                show_error(err);
                            }
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                };
                if handled {
                    return;
                }
            }
            let code = k.code();
            let handled_by_play = matches!(
                code.as_str(),
                "KeyW"
                    | "KeyA"
                    | "KeyS"
                    | "KeyD"
                    | "ArrowUp"
                    | "ArrowDown"
                    | "ArrowLeft"
                    | "ArrowRight"
                    | "Space"
                    | "ShiftLeft"
                    | "ShiftRight"
                    | "KeyC"
                    | "KeyX"
                    | "KeyV"
                    | "ControlLeft"
                    | "ControlRight"
            );
            if !handled_by_play
                && !is_interactive_control_target(k.target())
                && super::super::locomotion::keydown_mods(
                    &mut s.borrow_mut(),
                    &key,
                    k.shift_key(),
                    k.ctrl_key(),
                )
            {
                k.prevent_default();
            }
        })?;

        let d = doc();
        event(d.unchecked_ref(), "pointerlockchange", move |_| {
            let locked = is_pointer_locked();
            super::super::play::html_class(locked, "pointer-locked");
            if let Some(btn) = doc().get_element_by_id("native-freelook-toggle") {
                let _ = btn.set_attribute("aria-pressed", if locked { "true" } else { "false" });
            }
            text(
                "native-world-status",
                if locked {
                    "Mouse Free-Look locked — move mouse to steer camera; press M or Esc to release."
                } else {
                    "Mouse cursor released."
                },
            );
        })?;
        event(d.unchecked_ref(), "pointerlockerror", move |_| {
            super::super::play::html_class(false, "pointer-locked");
            if let Some(btn) = doc().get_element_by_id("native-freelook-toggle") {
                let _ = btn.set_attribute("aria-pressed", "false");
            }
            text(
                "native-world-status",
                "Free-Look pointer lock unavailable — drag to steer camera.",
            );
        })?;

        let s = state.clone();
        event(win.unchecked_ref(), "keyup", move |e| {
            if let Ok(k) = e.dyn_into::<KeyboardEvent>() {
                if !is_editable_target(k.target()) {
                    let _ = super::super::locomotion::keyup(&mut s.borrow_mut(), &k.code());
                    let _ = super::super::locomotion::keyup(&mut s.borrow_mut(), &k.key());
                }
            }
        })?;
        event(win.unchecked_ref(), "blur", move |_| {
            ACTIVE_TOUCH_POINTERS.with(|tp| tp.borrow_mut().clear());
            PINCH_GESTURE_ACTIVE.with(|c| c.set(false));
            super::super::locomotion::clear_all_inputs();
        })?;
    }
    Ok(())
}
