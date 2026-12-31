// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Window and document keyboard capture-phase dispatch for drive controls and shortcuts.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn install_keyboard_listeners(state: &Shared, win: &web_sys::Window) -> Result<(), JsValue> {
    // Capture-phase keydown on `window` so drive inputs & shortcuts are received BEFORE
    // any canvas/locomotion bubble-phase listener can stop propagation.
    let s = state.clone();
    let win_keydown = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
            return;
        };
        if is_editable_target(k.target()) || k.ctrl_key() || k.meta_key() || k.alt_key() {
            return;
        };
        let code = k.code();
        let key = k.key();

        if code == "KeyM" || matches!(key.as_str(), "m" | "M") {
            k.prevent_default();
            k.stop_propagation();
            if let Ok(w) = s.try_borrow() {
                safe_toggle_pointer_lock(w.canvas.unchecked_ref());
            }
            return;
        }

        if code == "KeyT" || matches!(key.as_str(), "t" | "T") {
            if is_vehicle_active() || is_convertible_craft_flying() {
                k.prevent_default();
                toggle_convertible_craft_flight(&s, None);
                return;
            }
        }
        if code == "KeyB" || matches!(key.as_str(), "b" | "B") {
            if is_convertible_craft_flying() || super::super::space_taxi::is_boarded() {
                k.prevent_default();
                toggle_warp_drive(None);
                return;
            }
        }

        if code == "KeyF" || matches!(key.as_str(), "f" | "F") {
            k.prevent_default();
            k.stop_propagation();
            if is_convertible_craft_flying() {
                if super::super::locomotion::current_regime() == ScaleRegime::LocalEnu {
                    toggle_convertible_craft_flight(&s, Some(false));
                    set_vehicle_active(&s, Some(false));
                } else {
                    text(
                        "native-world-status",
                        "Return below 10 km altitude before alighting onto the ground (press T in LocalEnu for Road Mode).",
                    );
                }
                return;
            }
            if super::super::space_taxi::is_boarded() {
                if let Ok(mut w) = s.try_borrow_mut() {
                    match super::super::space_taxi::handle_world_key(&mut w, &key, &code) {
                        Ok(true) => return,
                        Err(err) => show_error(err),
                        Ok(false) => {}
                    }
                }
            }
            set_vehicle_active(&s, None);
            return;
        }
        // Wave emote bound to `Z` (non-conflicting) so `Q` cleanly descends in FlyGlide.
        if !is_vehicle_active() && (code == "KeyZ" || matches!(key.as_str(), "z" | "Z")) {
            k.prevent_default();
            k.stop_propagation();
            PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let until = br.wildlife_clock_s + 2.0;
                br.player_explorer.action_override = Some(("wave".into(), until));
            });
            text("native-world-status", "Waving hello.");
            return;
        }
        if code == "KeyE" || matches!(key.as_str(), "e" | "E") {
            k.prevent_default();
            k.stop_propagation();
            if is_vehicle_active() {
                set_vehicle_active(&s, Some(false));
                return;
            }
            if super::super::space_taxi::is_boarded() {
                if let Ok(mut w) = s.try_borrow_mut() {
                    match super::super::space_taxi::handle_world_key(&mut w, &key, &code) {
                        Ok(true) => return,
                        Err(err) => show_error(err),
                        Ok(false) => {}
                    }
                }
            }
            PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let until = br.wildlife_clock_s + 2.2;
                br.player_explorer.action_override = Some(("interact".into(), until));
            });
            if let Ok(mut w) = s.try_borrow_mut() {
                let _ = interact_nearest(&mut w);
            }
            return;
        }
        // `G` toggles trailer hitch on foot or driving; `H` toggles hitch while driving so `H` outside the car cleanly toggles Clean View!
        if code == "KeyG"
            || matches!(key.as_str(), "g" | "G")
            || (is_vehicle_active() && (code == "KeyH" || matches!(key.as_str(), "h" | "H")))
        {
            k.prevent_default();
            k.stop_propagation();
            let (was_hitched, too_far, attached, rig) = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let was_hitched = br.vehicle.trailer.hitch_attached;
                let dist_to_trailer = if !br.vehicle.trailer_present {
                    f64::INFINITY
                } else if br.vehicle.active {
                    br.vehicle.hitch_distance_m()
                } else {
                    let car_d = br.vehicle.hitch_distance_m();
                    if current_mode() == MovementMode::WalkExplore {
                        let (pos, _, _, _) = super::super::locomotion::walker_pose();
                        let walk_d = (pos[0] - br.vehicle.trailer.x)
                            .hypot(pos[2] - br.vehicle.trailer.z);
                        car_d.max(walk_d)
                    } else {
                        car_d
                    }
                };
                if !was_hitched && dist_to_trailer > 4.5 {
                    return (false, true, false, br.vehicle.clone());
                }
                let attached = br.vehicle.toggle_hitch();
                if attached && br.vehicle.camp_deployed {
                    br.vehicle.camp_deployed = false;
                }
                (was_hitched, false, attached, br.vehicle.clone())
            });
            if let Ok(mut w) = s.try_borrow_mut() {
                sync_vehicle_scene_placements(&mut w, &rig);
            }
            text(
                "native-world-status",
                if too_far || (!was_hitched && !attached) {
                    "Move closer to camper hitch."
                } else if attached {
                    "Camper trailer hitched — stabilizer jacks retracted (+4 cm clearance)."
                } else {
                    "Camper trailer unhitched — stabilizer jacks lowered."
                },
            );
            publish_vehicle_state(&rig);
            return;
        }
        if code == "KeyK" || matches!(key.as_str(), "k" | "K") {
            k.prevent_default();
            let (res, rig) = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let res = br.vehicle.toggle_camp_deploy();
                (res, br.vehicle.clone())
            });
            if let Ok(mut w) = s.try_borrow_mut() {
                sync_vehicle_scene_placements(&mut w, &rig);
            }
            match res {
                Ok(deployed) => {
                    text(
                        "native-world-status",
                        if deployed {
                            "Camp deployed — Jayco beds extended & Starlink online"
                        } else {
                            "Camp packed for travel — Jayco wound down & Starlink stowed"
                        },
                    );
                    super::super::ui::emit_custom_event(
                        "webizen:camp-deploy-toggle",
                        &json!({ "deployed": deployed, "bay_id": null, "blocked_reason": null }),
                    );
                }
                Err(reason) => {
                    text("native-world-status", reason);
                    super::super::ui::emit_custom_event(
                        "webizen:camp-deploy-toggle",
                        &json!({ "deployed": rig.camp_deployed, "bay_id": null, "blocked_reason": reason }),
                    );
                }
            }
            publish_vehicle_state(&rig);
            return;
        }

        if !is_vehicle_active() {
            // In ObserveOrbit, keep the visitor in ObserveOrbit: WASD smoothly pans the orbit
            // camera across the terrain (Shift = 2.5x speed) instead of hijacking into WalkExplore!
            // Arrow keys & +/- are handled by input/keyboard.rs.
            if current_mode() == MovementMode::ObserveOrbit {
                let speed = if k.shift_key() { 115.0 } else { 46.0 };
                let pan = match code.as_str() {
                    "KeyW" => Some((0.0, speed)),
                    "KeyS" => Some((0.0, -speed)),
                    "KeyA" => Some((speed, 0.0)),
                    "KeyD" => Some((-speed, 0.0)),
                    _ => None,
                };
                if let Some((dx, dy)) = pan {
                    k.prevent_default();
                    if let Ok(mut w) = s.try_borrow_mut() {
                        if let Err(err) = camera_input(&mut w, "pan", dx, dy) {
                            show_error(err);
                        }
                    }
                    return;
                }
                if code == "KeyQ" {
                    k.prevent_default();
                    if let Ok(mut w) = s.try_borrow_mut() {
                        let _ = camera_input(&mut w, "zoom", 0.0, 95.0);
                    }
                    return;
                }
                return;
            }
            // Authoritative capture-phase on-foot Explorer controls (works even if a HUD button has focus!).
            let is_move_key = matches!(
                code.as_str(),
                "KeyW" | "KeyA" | "KeyS" | "KeyD" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight"
            );
            let is_posture_key = matches!(
                code.as_str(),
                "Space" | "ShiftLeft" | "ShiftRight" | "KeyC" | "KeyX" | "KeyV" | "ControlLeft" | "ControlRight"
            );
            if is_move_key || is_posture_key {
                if let Ok(mut w) = s.try_borrow_mut() {
                    let token = if !code.is_empty() { code.as_str() } else { key.as_str() };
                    if super::super::locomotion::keydown_mods(&mut w, token, k.shift_key(), k.ctrl_key()) {
                        k.prevent_default();
                        // Status line feedback for posture & perspective toggles
                        if code == "KeyC" || code == "ControlLeft" || code == "ControlRight" {
                            let (_, _, _, _, _, posture, _) = super::super::locomotion::walker_full_state();
                            text(
                                "native-world-status",
                                if posture == super::super::locomotion::ExplorerPosture::Crouching {
                                    "Crouching. WASD to crouch-walk, C to stand, Shift to run."
                                } else {
                                    "Standing up."
                                },
                            );
                        } else if code == "KeyX" {
                            let (_, _, _, _, _, posture, _) = super::super::locomotion::walker_full_state();
                            text(
                                "native-world-status",
                                if posture == super::super::locomotion::ExplorerPosture::Sitting {
                                    "Sitting down. Press X or WASD to stand back up."
                                } else {
                                    "Standing up."
                                },
                            );
                        }
                    }
                }
            }
            return;
        }

        if code == "KeyR" || matches!(key.as_str(), "r" | "R") {
            k.prevent_default();
            let rig = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let ground_y = live_ground_at(
                    br.vehicle.x,
                    br.vehicle.z,
                    br.drive_region.as_deref(),
                );
                br.vehicle.recover_upright(ground_y);
                let rig = br.vehicle.clone();
                br.vehicle_camera.snap_to_rig(&rig);
                rig
            });
            text("native-world-status", "Vehicle gently uprighted.");
            publish_vehicle_state(&rig);
            return;
        }
        if code == "KeyG" || matches!(key.as_str(), "g" | "G") {
            k.prevent_default();
            PLAY_BRIDGE.with(|b| b.borrow_mut().vehicle.set_horn(true));
            super::super::ui::emit_custom_event("webizen:vehicle-horn", &json!({ "active": true }));
            return;
        }

        if code == "KeyL" || matches!(key.as_str(), "l" | "L") {
            k.prevent_default();
            let (on, rig) = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let on = br.vehicle.toggle_headlights();
                (on, br.vehicle.clone())
            });
            if let Ok(mut w) = s.try_borrow_mut() {
                w.receipt["vehicle_headlights"] = json!({
                    "on": on,
                    "vehicle_id": rig.descriptor.id,
                });
            }
            text(
                "native-world-status",
                if on {
                    "Headlights ON"
                } else {
                    "Headlights OFF"
                },
            );
            publish_vehicle_state(&rig);
            return;
        }
        if code == "KeyC" || matches!(key.as_str(), "c" | "C") {
            k.prevent_default();
            let prev_pose = s
                .try_borrow()
                .ok()
                .filter(|w| !w.reduced)
                .and_then(|w| super::super::camera_director::capture_portal_pose(&w.portal));
            let (mode, rig) = PLAY_BRIDGE.with(|b| {
                let mut br = b.borrow_mut();
                let _ = br.vehicle.cycle_camera_mode();
                let rig = br.vehicle.clone();
                let mode = br.vehicle_camera.prepare_mode_cycle(&rig);
                (mode, rig)
            });
            text("native-world-status", &format!("Drive camera: {}.", mode.as_str()));
            if let Ok(mut w) = s.try_borrow_mut() {
                if let Some((from_eye, from_quat)) = prev_pose {
                    super::super::camera_director::begin_mode_transition(
                        from_eye,
                        from_quat,
                        54.0,
                        crate::runtime::vehicle_camera::MODE_CYCLE_TRANSITION_MS as f32,
                    );
                }
                sync_vehicle_scene_placements(&mut w, &rig);
                apply_vehicle_camera(&mut w, &rig);
            }
            publish_vehicle_state(&rig);
            return;
        }

        if let Some(action) = match_drive_pedal_key(&code, &key) {
            k.prevent_default();
            set_drive_pedal_flag(action, true);
        }
    });
    let win_target: &web_sys::EventTarget = win.unchecked_ref();
    win_target.add_event_listener_with_callback_and_bool(
        "keydown",
        win_keydown.as_ref().unchecked_ref(),
        true,
    )?;
    win_keydown.forget();

    let s_up = state.clone();
    let win_keyup = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
            return;
        };
        let code = k.code();
        let key = k.key();
        if code == "KeyG" || matches!(key.as_str(), "g" | "G") {
            PLAY_BRIDGE.with(|b| b.borrow_mut().vehicle.set_horn(false));
            super::super::ui::emit_custom_event("webizen:vehicle-horn", &json!({ "active": false }));
            return;
        }
        if let Some(action) = match_drive_pedal_key(&code, &key) {
            set_drive_pedal_flag(action, false);
        }
        if !is_vehicle_active() {
            if let Ok(mut w) = s_up.try_borrow_mut() {
                let _ = super::super::locomotion::keyup(&mut w, &code);
                let _ = super::super::locomotion::keyup(&mut w, &key);
            }
        }
    });
    win_target.add_event_listener_with_callback_and_bool(
        "keyup",
        win_keyup.as_ref().unchecked_ref(),
        true,
    )?;
    win_keyup.forget();

    // Also mirror idempotent pedal keydown/keyup on `document` (capture phase) for
    // synthetic dispatchers that target `document` directly.
    let doc_el = doc();
    let doc_target: &web_sys::EventTarget = doc_el.unchecked_ref();
    let doc_keydown = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
            return;
        };
        if !is_vehicle_active()
            || is_editable_target(k.target())
            || k.ctrl_key()
            || k.meta_key()
            || k.alt_key()
        {
            return;
        }
        if let Some(action) = match_drive_pedal_key(&k.code(), &k.key()) {
            k.prevent_default();
            set_drive_pedal_flag(action, true);
        }
    });
    doc_target.add_event_listener_with_callback_and_bool(
        "keydown",
        doc_keydown.as_ref().unchecked_ref(),
        true,
    )?;
    doc_keydown.forget();

    let doc_keyup = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
            return;
        };
        if let Some(action) = match_drive_pedal_key(&k.code(), &k.key()) {
            set_drive_pedal_flag(action, false);
        }
    });
    doc_target.add_event_listener_with_callback_and_bool(
        "keyup",
        doc_keyup.as_ref().unchecked_ref(),
        true,
    )?;
    doc_keyup.forget();

    event(win.unchecked_ref(), "blur", move |_| {
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.vehicle_keys = VehicleKeyState::default();
            br.vehicle_pedal = VehicleInput::default();
        });
    })?;
    Ok(())
}
