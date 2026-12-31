// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pointer, touch pinch/pan, mousemove free-look, click/pick, and wheel handlers.

use super::super::locomotion::MovementMode;
use super::super::*;
use super::modality::{
    is_pointer_locked, modality_for_pointer_type, normalize_wheel_delta_y, route_look_delta,
    route_zoom_delta, set_active_input_modality, ACTIVE_TOUCH_POINTERS, PINCH_GESTURE_ACTIVE,
    RIGHT_DRAGGED,
};
use std::cell::Cell;

thread_local! {
    static ORB_DISMISS_POINTER_ID: Cell<Option<i32>> = const { Cell::new(None) };
}

/// Right-Drag rotates camera (smooth mouse look); Middle-Drag or Shift+Drag pans.
pub(super) fn is_pan_modifier(buttons: u16, shift_key: bool) -> bool {
    (buttons & 4) != 0 || (shift_key && ((buttons & 2) != 0 || (buttons & 1) != 0))
}

pub(super) fn install_pointer_handlers(
    state: &Shared,
    canvas_target: &web_sys::EventTarget,
) -> Result<(), JsValue> {
    // Always suppress browser context menu on the 3D canvas so secondary-button (right-click)
    // cleanly owns the in-world object/scene context & action menu without browser popups.
    event(canvas_target, "contextmenu", move |e| {
        e.prevent_default();
        RIGHT_DRAGGED.with(|c| c.set(false));
    })?;

    let s = state.clone();
    event(canvas_target, "pointerdown", move |e| {
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            let ptype = p.pointer_type();
            set_active_input_modality(modality_for_pointer_type(&ptype));
            if is_pointer_locked() {
                return;
            }
            if super::super::ui::is_radial_orb_open() {
                super::super::ui::mark_orb_dismissed();
                super::super::ui::close_radial_orb();
                ORB_DISMISS_POINTER_ID.with(|c| c.set(Some(p.pointer_id())));
            } else {
                ORB_DISMISS_POINTER_ID.with(|c| c.set(None));
            }
            if p.button() == 2 {
                RIGHT_DRAGGED.with(|c| c.set(false));
            }
            let px = p.client_x() as f32;
            let py = p.client_y() as f32;
            let pid = p.pointer_id();
            let mut w = s.borrow_mut();
            let _ = w.canvas.set_pointer_capture(pid);

            if ptype.eq_ignore_ascii_case("touch") {
                let touch_count = ACTIVE_TOUCH_POINTERS.with(|tp| {
                    let mut list = tp.borrow_mut();
                    if let Some(slot) = list.iter_mut().find(|(id, _, _)| *id == pid) {
                        slot.1 = px;
                        slot.2 = py;
                    } else if list.len() < 2 {
                        list.push((pid, px, py));
                    } else {
                        list[1] = (pid, px, py);
                    }
                    list.len()
                });
                if touch_count >= 2 {
                    PINCH_GESTURE_ACTIVE.with(|c| c.set(true));
                    w.drag = None;
                    return;
                }
                PINCH_GESTURE_ACTIVE.with(|c| c.set(false));
            }
            w.drag = Some((pid, px, py, px, py));
        }
    })?;

    let s = state.clone();
    event(canvas_target, "pointermove", move |e| {
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            let ptype = p.pointer_type();
            set_active_input_modality(modality_for_pointer_type(&ptype));
            if is_pointer_locked() {
                return;
            }
            let pid = p.pointer_id();
            let nx = p.client_x() as f32;
            let ny = p.client_y() as f32;

            if ptype.eq_ignore_ascii_case("touch") {
                let pinch_step = ACTIVE_TOUCH_POINTERS.with(|tp| {
                    let mut list = tp.borrow_mut();
                    if list.len() >= 2 {
                        let p0 = list[0];
                        let p1 = list[1];
                        let prev_dist = (p1.1 - p0.1).hypot(p1.2 - p0.2).max(8.0);
                        let prev_mid = ((p0.1 + p1.1) * 0.5, (p0.2 + p1.2) * 0.5);
                        let Some(slot) = list.iter_mut().find(|(id, _, _)| *id == pid) else {
                            return None;
                        };
                        slot.1 = nx;
                        slot.2 = ny;
                        let n0 = list[0];
                        let n1 = list[1];
                        let new_dist = (n1.1 - n0.1).hypot(n1.2 - n0.2).max(8.0);
                        let new_mid = ((n0.1 + n1.1) * 0.5, (n0.2 + n1.2) * 0.5);
                        let ratio = (prev_dist / new_dist).clamp(0.5, 2.0);
                        let zoom_dy = (ratio.ln() * 1000.0).clamp(-320.0, 320.0);
                        let mid_dx = new_mid.0 - prev_mid.0;
                        let mid_dy = new_mid.1 - prev_mid.1;
                        Some((zoom_dy, mid_dx, mid_dy))
                    } else {
                        if let Some(slot) = list.iter_mut().find(|(id, _, _)| *id == pid) {
                            slot.1 = nx;
                            slot.2 = ny;
                        }
                        None
                    }
                });
                if let Some((zoom_dy, mid_dx, mid_dy)) = pinch_step {
                    let mut w = s.borrow_mut();
                    w.drag = None;
                    w.last_input = now();
                    route_zoom_delta(&mut w, zoom_dy);
                    if mid_dx.abs() >= 0.25 || mid_dy.abs() >= 0.25 {
                        if super::super::locomotion::current_mode() == MovementMode::ObserveOrbit
                            && !super::super::play::is_vehicle_active()
                        {
                            let _ = camera_input(&mut w, "pan", mid_dx, mid_dy);
                        } else {
                            route_look_delta(&mut w, mid_dx, mid_dy, true);
                        }
                    }
                    return;
                }
                if PINCH_GESTURE_ACTIVE.with(Cell::get) {
                    return;
                }
            }

            let mut w = s.borrow_mut();
            if let Some((id, x, y, sx, sy)) = w.drag {
                if id != pid {
                    return;
                }
                if (nx - sx).abs() + (ny - sy).abs() > 6.0 {
                    if super::super::ui::is_radial_orb_open() {
                        super::super::ui::close_radial_orb();
                    }
                    if (p.buttons() & 2) != 0 {
                        RIGHT_DRAGGED.with(|c| c.set(true));
                    }
                }
                w.drag = Some((id, nx, ny, sx, sy));
                w.last_input = now();
                // Right-Drag = Smooth Mouse Look; Middle-Drag or Shift+Right/Left-Drag = Pan.
                let pan_mod = is_pan_modifier(p.buttons(), p.shift_key());
                route_look_delta(&mut w, nx - x, ny - y, pan_mod);
            }
        }
    })?;

    // Pointer-Lock Free-Look `mousemove` (`M` key toggles lock; `Escape` releases)
    let s = state.clone();
    event(canvas_target, "mousemove", move |e| {
        if !is_pointer_locked() {
            return;
        }
        if let Ok(m) = e.dyn_into::<MouseEvent>() {
            let dx = m.movement_x() as f32;
            let dy = m.movement_y() as f32;
            if dx == 0.0 && dy == 0.0 {
                return;
            }
            if let Ok(mut w) = s.try_borrow_mut() {
                route_look_delta(&mut w, dx * 0.85, dy * 0.85, m.shift_key());
            }
        }
    })?;

    // Authoritative pointer tap/click routing:
    // - Secondary button (right-click, button == 2): open object/scene action & info menu
    // - Primary button (left-click, button == 0): in Observe/Walk (NOT Drive/Fly), walk to
    //   clicked terrain/object location, or inspect/activate if already within reach.
    let s = state.clone();
    event(canvas_target, "pointerup", move |e| {
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            let pid = p.pointer_id();
            let was_pinch = if p.pointer_type().eq_ignore_ascii_case("touch") {
                let remaining = ACTIVE_TOUCH_POINTERS.with(|tp| {
                    let mut list = tp.borrow_mut();
                    list.retain(|(id, _, _)| *id != pid);
                    list.len()
                });
                let pinched = PINCH_GESTURE_ACTIVE.with(Cell::get);
                if remaining == 0 {
                    PINCH_GESTURE_ACTIVE.with(|c| c.set(false));
                }
                pinched
            } else {
                false
            };

            if is_pointer_locked() {
                if p.button() == 2 {
                    if let Ok(mut w) = s.try_borrow_mut() {
                        let width = w.canvas.width();
                        let height = w.canvas.height();
                        let cx = width as f32 * 0.5;
                        let cy = height as f32 * 0.5;
                        let _ =
                            super::super::play::open_context_menu_at(&mut w, cx, cy, width, height);
                    }
                }
                return;
            }
            let mut w = s.borrow_mut();
            let _ = w.canvas.release_pointer_capture(pid);
            if was_pinch {
                w.drag = None;
                return;
            }
            if let Some((id, _, _, sx, sy)) = w.drag.take() {
                if id != pid {
                    return;
                }
                let dismissed_orb = ORB_DISMISS_POINTER_ID.with(|c| {
                    let prev = c.get();
                    if prev == Some(pid) {
                        c.set(None);
                        true
                    } else {
                        false
                    }
                });
                if dismissed_orb || super::super::ui::was_orb_just_dismissed() {
                    RIGHT_DRAGGED.with(|c| c.set(false));
                    return;
                }
                let is_tap =
                    (p.client_x() as f32 - sx).abs() + (p.client_y() as f32 - sy).abs() < 10.;
                if !is_tap
                    || w.receipt["presentation_settings"]["scene_mode"] == "reference-model"
                {
                    return;
                }
                let rect = w.canvas.get_bounding_client_rect();
                let width = w.canvas.width();
                let height = w.canvas.height();
                let x =
                    (p.client_x() as f64 - rect.left()) * width as f64 / rect.width().max(1.0);
                let y =
                    (p.client_y() as f64 - rect.top()) * height as f64 / rect.height().max(1.0);
                if p.button() == 2 {
                    if !RIGHT_DRAGGED.with(Cell::get) {
                        if let Err(e) = super::super::play::open_context_menu_at(
                            &mut w,
                            x as f32,
                            y as f32,
                            width,
                            height,
                        ) {
                            show_error(e);
                        }
                    }
                    RIGHT_DRAGGED.with(|c| c.set(false));
                } else if p.button() == 0 {
                    // Primary left-click NEVER opens the radial orb menu.
                    // In WalkExplore, a terrain tap moves smoothly toward that point;
                    // in ObserveOrbit, left-click/drag is pure camera control.
                    let mode = super::super::locomotion::current_mode();
                    let in_walk = mode == MovementMode::WalkExplore
                        && !super::super::play::is_vehicle_active()
                        && !super::super::play::is_convertible_craft_flying();
                    if in_walk
                        && super::super::locomotion::tap_terrain_at(
                            &mut w,
                            x as f32,
                            y as f32,
                            width,
                            height,
                        )
                    {
                        w.receipt["play_pick"] = json!("tap-walk");
                        text(
                            "native-world-status",
                            "Walking to clicked location. Right-click any object for actions & info.",
                        );
                    }
                }
            }
        }
    })?;

    // Note: Do NOT attach a `detail == 0` canvas `click` listener that pops `#native-radial-orb`:
    // pressing Space/Enter while `#native-world` has focus fires a synthetic `click` with `detail == 0`.
    // Keyboard inspection uses dedicated `E` (`play::interact_nearest`).

    let s = state.clone();
    event(canvas_target, "pointercancel", move |e| {
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            let pid = p.pointer_id();
            let remaining = ACTIVE_TOUCH_POINTERS.with(|tp| {
                let mut list = tp.borrow_mut();
                list.retain(|(id, _, _)| *id != pid);
                list.len()
            });
            if remaining == 0 {
                PINCH_GESTURE_ACTIVE.with(|c| c.set(false));
            }
        } else {
            ACTIVE_TOUCH_POINTERS.with(|tp| tp.borrow_mut().clear());
            PINCH_GESTURE_ACTIVE.with(|c| c.set(false));
        }
        s.borrow_mut().drag = None;
    })?;

    let s = state.clone();
    event(canvas_target, "wheel", move |e| {
        e.prevent_default();
        if let Ok(e) = e.dyn_into::<WheelEvent>() {
            set_active_input_modality("mouse");
            let dy = normalize_wheel_delta_y(&e);
            let mut w = s.borrow_mut();
            route_zoom_delta(&mut w, dy);
        }
    })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_pan_modifier;

    #[test]
    fn right_drag_looks_while_middle_or_shift_drag_pans() {
        assert!(!is_pan_modifier(1, false)); // Left-drag = orbit/look
        assert!(!is_pan_modifier(2, false)); // Right-drag = smooth mouse look
        assert!(is_pan_modifier(4, false));  // Middle-drag = pan
        assert!(is_pan_modifier(2, true));   // Shift+Right-drag = pan
        assert!(is_pan_modifier(1, true));   // Shift+Left-drag = pan
        assert!(!is_pan_modifier(0, true));  // No button pressed
    }
}
