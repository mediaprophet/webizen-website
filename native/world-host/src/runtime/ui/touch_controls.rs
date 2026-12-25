//! Touch driving pedal/steer controls and virtual movement thumbstick.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::events_sky::emit_custom_event;
use super::state::{button, TouchDriveState, TOUCH_DRIVE};

fn emit_touch_pedal_state() {
    let (throttle, brake, steer, l, r, b, a) = TOUCH_DRIVE.with(|t| {
        let st = t.borrow();
        let steer = (if st.right { 1.0_f64 } else { 0.0_f64 })
            - (if st.left { 1.0_f64 } else { 0.0_f64 });
        let throttle = if st.accel { 1.0_f64 } else { 0.0_f64 };
        let brake = if st.brake { 1.0_f64 } else { 0.0_f64 };
        (throttle, brake, steer, st.left, st.right, st.brake, st.accel)
    });
    let d = doc();
    for (id, pressed) in [
        ("native-drive-steer-left", l),
        ("native-drive-steer-right", r),
        ("native-drive-brake", b),
        ("native-drive-accel", a),
    ] {
        if let Some(el) = d.get_element_by_id(id) {
            let _ = el.set_attribute("aria-pressed", if pressed { "true" } else { "false" });
        }
    }
    emit_custom_event(
        "webizen:pedal-input",
        &json!({ "throttle": throttle, "brake": brake, "steer": steer }),
    );
}

pub(super) fn clear_drive_touch_inputs() {
    let had_any = TOUCH_DRIVE.with(|t| {
        let mut st = t.borrow_mut();
        let any = st.left || st.right || st.brake || st.accel;
        *st = TouchDriveState::default();
        any
    });
    if had_any {
        emit_touch_pedal_state();
    }
}

fn bind_drive_touch_button(btn: &Element, slot: usize) -> Result<(), JsValue> {
    let btn_down = btn.clone();
    event(btn.unchecked_ref(), "pointerdown", move |e| {
        e.prevent_default();
        e.stop_propagation();
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            let _ = btn_down.set_pointer_capture(p.pointer_id());
            TOUCH_DRIVE.with(|t| {
                let mut st = t.borrow_mut();
                st.pointers[slot] = Some(p.pointer_id());
                match slot {
                    0 => st.left = true,
                    1 => st.right = true,
                    2 => st.brake = true,
                    _ => st.accel = true,
                }
            });
            emit_touch_pedal_state();
        }
    })?;
    for ev_name in ["pointerup", "pointercancel", "lostpointercapture"] {
        let btn_up = btn.clone();
        event(btn.unchecked_ref(), ev_name, move |e| {
            e.stop_propagation();
            if let Ok(p) = e.dyn_into::<PointerEvent>() {
                let changed = TOUCH_DRIVE.with(|t| {
                    let mut st = t.borrow_mut();
                    if st.pointers[slot] == Some(p.pointer_id()) || st.pointers[slot].is_none() {
                        let _ = btn_up.release_pointer_capture(p.pointer_id());
                        st.pointers[slot] = None;
                        match slot {
                            0 => st.left = false,
                            1 => st.right = false,
                            2 => st.brake = false,
                            _ => st.accel = false,
                        }
                        true
                    } else {
                        false
                    }
                });
                if changed {
                    emit_touch_pedal_state();
                }
            }
        })?;
    }
    Ok(())
}

pub(super) fn install_drive_touch() -> Result<(), JsValue> {
    let root = element("native-drive-touch", "div")?;
    root.set_attribute("role", "group")?;
    root.set_attribute("aria-label", "Touch driving steering and pedals")?;
    root.set_attribute("hidden", "")?;
    root.set_text_content(None);

    let steer_group = doc().create_element("div")?;
    steer_group.set_class_name("drive-touch-steer");
    let left_btn = button(&steer_group, "◀ Left")?;
    left_btn.set_id("native-drive-steer-left");
    left_btn.set_class_name("native-pill drive-touch-btn");
    left_btn.set_attribute("aria-pressed", "false")?;
    left_btn.set_attribute("aria-label", "Steer left")?;
    bind_drive_touch_button(&left_btn, 0)?;

    let right_btn = button(&steer_group, "Right ▶")?;
    right_btn.set_id("native-drive-steer-right");
    right_btn.set_class_name("native-pill drive-touch-btn");
    right_btn.set_attribute("aria-pressed", "false")?;
    right_btn.set_attribute("aria-label", "Steer right")?;
    bind_drive_touch_button(&right_btn, 1)?;
    root.append_child(&steer_group)?;

    let pedal_group = doc().create_element("div")?;
    pedal_group.set_class_name("drive-touch-pedals");
    let brake_btn = button(&pedal_group, "Brake")?;
    brake_btn.set_id("native-drive-brake");
    brake_btn.set_class_name("native-pill drive-touch-btn drive-pedal-brake");
    brake_btn.set_attribute("aria-pressed", "false")?;
    brake_btn.set_attribute("aria-label", "Brake or reverse")?;
    bind_drive_touch_button(&brake_btn, 2)?;

    let accel_btn = button(&pedal_group, "Accel")?;
    accel_btn.set_id("native-drive-accel");
    accel_btn.set_class_name("native-pill drive-touch-btn drive-pedal-accel");
    accel_btn.set_attribute("aria-pressed", "false")?;
    accel_btn.set_attribute("aria-label", "Accelerate")?;
    bind_drive_touch_button(&accel_btn, 3)?;
    root.append_child(&pedal_group)?;

    Ok(())
}

pub(super) fn install_touch_joystick() -> Result<(), JsValue> {
    let joy = element("native-touch-joystick", "div")?;
    joy.set_attribute("role", "application")?;
    joy.set_attribute("aria-label", "Virtual movement thumbstick")?;
    joy.set_attribute("hidden", "")?;
    joy.set_text_content(None);
    let knob = doc().create_element("span")?;
    knob.set_id("native-touch-knob");
    knob.set_attribute("aria-hidden", "true")?;
    joy.append_child(&knob)?;

    let active_pointer: std::rc::Rc<std::cell::RefCell<Option<(i32, f64, f64)>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));

    let joy_down = joy.clone();
    let knob_down = knob.clone();
    let ptr_down = active_pointer.clone();
    event(joy.unchecked_ref(), "pointerdown", move |e| {
        e.stop_propagation();
        e.prevent_default();
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            let _ = joy_down.set_pointer_capture(p.pointer_id());
            let rect = joy_down.get_bounding_client_rect();
            let cx = rect.left() + rect.width() * 0.5;
            let cy = rect.top() + rect.height() * 0.5;
            *ptr_down.borrow_mut() = Some((p.pointer_id(), cx, cy));
            update_joystick_knob(
                &knob_down,
                p.client_x() as f64 - cx,
                p.client_y() as f64 - cy,
            );
        }
    })?;

    let knob_move = knob.clone();
    let ptr_move = active_pointer.clone();
    event(joy.unchecked_ref(), "pointermove", move |e| {
        e.stop_propagation();
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            if let Some((id, cx, cy)) = *ptr_move.borrow() {
                if id == p.pointer_id() {
                    update_joystick_knob(
                        &knob_move,
                        p.client_x() as f64 - cx,
                        p.client_y() as f64 - cy,
                    );
                }
            }
        }
    })?;

    for ev_name in ["pointerup", "pointercancel"] {
        let joy_end = joy.clone();
        let knob_end = knob.clone();
        let ptr_end = active_pointer.clone();
        event(joy.unchecked_ref(), ev_name, move |e| {
            e.stop_propagation();
            if let Ok(p) = e.dyn_into::<PointerEvent>() {
                if let Some((id, _, _)) = *ptr_end.borrow() {
                    if id == p.pointer_id() {
                        let _ = joy_end.release_pointer_capture(id);
                        *ptr_end.borrow_mut() = None;
                        let _ = knob_end.set_attribute("style", "transform:translate(0px,0px)");
                        super::super::locomotion::clear_joystick_input();
                    }
                }
            }
        })?;
    }

    Ok(())
}

fn update_joystick_knob(knob: &Element, dx: f64, dy: f64) {
    let max_r = super::super::locomotion::JOYSTICK_MAX_RADIUS_PX;
    let len = (dx * dx + dy * dy).sqrt();
    let (kx, ky) = if len > max_r && len > 1e-6 {
        (dx * max_r / len, dy * max_r / len)
    } else {
        (dx, dy)
    };
    let _ = knob.set_attribute(
        "style",
        &format!("transform:translate({kx:.1}px,{ky:.1}px)"),
    );
    super::super::locomotion::set_joystick_input(dx, dy, max_r);
}
