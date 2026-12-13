use super::locomotion::MovementMode;
use super::*;
use std::cell::Cell;

thread_local! {
    static RIGHT_DRAGGED: Cell<bool> = const { Cell::new(false) };
}

fn is_editable_target(target: Option<web_sys::EventTarget>) -> bool {
    let Some(el) = target.and_then(|t| t.dyn_into::<Element>().ok()) else {
        return false;
    };
    let tag = el.tag_name();
    tag.eq_ignore_ascii_case("INPUT")
        || tag.eq_ignore_ascii_case("SELECT")
        || tag.eq_ignore_ascii_case("TEXTAREA")
        || el.has_attribute("contenteditable")
}

fn is_interactive_control_target(target: Option<web_sys::EventTarget>) -> bool {
    let Some(el) = target.and_then(|t| t.dyn_into::<Element>().ok()) else {
        return false;
    };
    let tag = el.tag_name();
    tag.eq_ignore_ascii_case("BUTTON")
        || tag.eq_ignore_ascii_case("A")
        || tag.eq_ignore_ascii_case("SUMMARY")
        || is_editable_target(Some(el.into()))
}

pub(super) fn is_pointer_locked() -> bool {
    doc().pointer_lock_element().is_some()
}

pub(super) fn toggle_pointer_lock(canvas: &Element) -> bool {
    let d = doc();
    if d.pointer_lock_element().is_some() {
        d.exit_pointer_lock();
        false
    } else {
        canvas.request_pointer_lock();
        true
    }
}

fn route_look_delta(w: &mut World, dx: f32, dy: f32, pan_modifier: bool) {
    if dx.abs() < 0.01 && dy.abs() < 0.01 {
        return;
    }
    if super::play::apply_drive_mouse_orbit(dx, dy) {
        return;
    }
    match super::locomotion::apply_look_input(w, dx, dy) {
        Ok(true) => {}
        Ok(false) => {
            let kind = if pan_modifier { "pan" } else { "orbit" };
            if let Err(e) = camera_input(w, kind, dx, dy) {
                show_error(e);
            }
        }
        Err(e) => show_error(e),
    }
}

pub(super) fn install_input(state: &Shared) -> Result<(), JsValue> {
    let canvas = state.borrow().canvas.clone();
    canvas.set_attribute("tabindex", "0")?;
    canvas.set_attribute(
        "aria-label",
        "Interactive native world. Press 1 Observe, 2 Walk, 3 Fly, F Drive, T Convert Flight, M Free-Look, E Inspect, ? Controls.",
    )?;
    canvas.set_attribute("style", "touch-action:none")?;

    // Always suppress browser context menu on the 3D canvas so secondary-button (right-click)
    // cleanly owns the in-world object/scene context & action menu without browser popups.
    event(canvas.unchecked_ref(), "contextmenu", move |e| {
        e.prevent_default();
        RIGHT_DRAGGED.with(|c| c.set(false));
    })?;

    let s = state.clone();
    event(canvas.unchecked_ref(), "pointerdown", move |e| {
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            if is_pointer_locked() {
                return;
            }
            if p.button() == 2 {
                RIGHT_DRAGGED.with(|c| c.set(false));
            }
            let mut w = s.borrow_mut();
            let _ = w.canvas.set_pointer_capture(p.pointer_id());
            w.drag = Some((
                p.pointer_id(),
                p.client_x() as f32,
                p.client_y() as f32,
                p.client_x() as f32,
                p.client_y() as f32,
            ));
        }
    })?;

    let s = state.clone();
    event(canvas.unchecked_ref(), "pointermove", move |e| {
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            if is_pointer_locked() {
                return;
            }
            let mut w = s.borrow_mut();
            if let Some((id, x, y, sx, sy)) = w.drag {
                if id != p.pointer_id() || now() - w.last_input < 10. {
                    return;
                }
                let nx = p.client_x() as f32;
                let ny = p.client_y() as f32;
                if (nx - sx).abs() + (ny - sy).abs() > 6.0 && (p.buttons() & 2) != 0 {
                    RIGHT_DRAGGED.with(|c| c.set(true));
                }
                w.drag = Some((id, nx, ny, sx, sy));
                w.last_input = now();
                route_look_delta(&mut w, nx - x, ny - y, p.shift_key() || (p.buttons() & 4) != 0);
            }
        }
    })?;

    // Pointer-Lock Free-Look `mousemove` (`M` key toggles lock; `Escape` releases)
    let s = state.clone();
    event(canvas.unchecked_ref(), "mousemove", move |e| {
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
    event(canvas.unchecked_ref(), "pointerup", move |e| {
        if let Ok(p) = e.dyn_into::<PointerEvent>() {
            if is_pointer_locked() {
                if p.button() == 2 {
                    if let Ok(mut w) = s.try_borrow_mut() {
                        let width = w.canvas.width();
                        let height = w.canvas.height();
                        let cx = width as f32 * 0.5;
                        let cy = height as f32 * 0.5;
                        let _ = super::play::open_context_menu_at(&mut w, cx, cy, width, height);
                    }
                }
                return;
            }
            let mut w = s.borrow_mut();
            if let Some((id, _, _, sx, sy)) = w.drag.take() {
                let _ = w.canvas.release_pointer_capture(id);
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
                    if let Err(e) =
                        super::play::open_context_menu_at(&mut w, x as f32, y as f32, width, height)
                    {
                        show_error(e);
                    }
                } else if p.button() == 0 {
                    let mode = super::locomotion::current_mode();
                    let driving_or_flying = mode == MovementMode::DriveVehicle
                        || mode == MovementMode::FlyGlide
                        || super::play::is_vehicle_active()
                        || super::play::is_convertible_craft_flying();
                    if !driving_or_flying {
                        if let Err(e) = super::play::navigate_or_inspect_at(
                            &mut w,
                            x as f32,
                            y as f32,
                            width,
                            height,
                        ) {
                            show_error(e);
                        }
                    }
                }
            }
        }
    })?;

    // Accessibility keyboard-only click handler (`detail == 0` so mouse/touch taps never fire twice!)
    let s = state.clone();
    event(canvas.unchecked_ref(), "click", move |e| {
        if let Ok(m) = e.dyn_into::<MouseEvent>() {
            if m.detail() != 0 {
                return;
            }
            let mut w = s.borrow_mut();
            if w.receipt["presentation_settings"]["scene_mode"] == "reference-model" {
                return;
            }
            let width = w.canvas.width();
            let height = w.canvas.height();
            let cx = width as f32 * 0.5;
            let cy = height as f32 * 0.5;
            let interactive_mode =
                w.play_mode || super::locomotion::current_mode() != MovementMode::ObserveOrbit;
            if interactive_mode {
                let _ = super::play::pick_at(&mut w, cx, cy, width, height);
            } else if w.portal.select_node_at(cx, cy, width, height).is_ok() {
                w.pending_pick = true;
                w.pending_pick_age = 0;
            }
        }
    })?;

    let s = state.clone();
    event(canvas.unchecked_ref(), "pointercancel", move |_| {
        s.borrow_mut().drag = None
    })?;

    let s = state.clone();
    event(canvas.unchecked_ref(), "wheel", move |e| {
        e.prevent_default();
        if let Ok(e) = e.dyn_into::<WheelEvent>() {
            let dy = e.delta_y().clamp(-400., 400.) as f32;
            if super::play::apply_drive_wheel_zoom(dy) {
                return;
            }
            let mut w = s.borrow_mut();
            match super::locomotion::apply_zoom_input(&mut w, dy) {
                Ok(true) => {}
                Ok(false) => {
                    if let Err(e) = camera_input(&mut w, "zoom", 0., dy) {
                        show_error(e)
                    }
                }
                Err(e) => show_error(e),
            }
        }
    })?;

    let s = state.clone();
    event(canvas.unchecked_ref(), "keydown", move |e| {
        if let Ok(e) = e.dyn_into::<KeyboardEvent>() {
            if super::locomotion::current_mode() != MovementMode::ObserveOrbit
                || super::play::is_vehicle_active()
            {
                return;
            }
            let input = match e.key().as_str() {
                "ArrowLeft" => Some(("orbit", -30., 0.)),
                "ArrowRight" => Some(("orbit", 30., 0.)),
                "ArrowUp" => Some(("orbit", 0., -25.)),
                "ArrowDown" => Some(("orbit", 0., 25.)),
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
        let s = state.clone();
        event(win.unchecked_ref(), "keydown", move |e| {
            let Ok(k) = e.dyn_into::<KeyboardEvent>() else {
                return;
            };
            if is_editable_target(k.target()) {
                return;
            }
            let key = k.key();
            if !k.ctrl_key() && !k.meta_key() && !k.alt_key() {
                let exit_drive_if_needed = || {
                    if super::play::is_vehicle_active() || super::play::is_convertible_craft_flying()
                    {
                        super::ui::emit_custom_event(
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
                            super::locomotion::set_mode(&mut w, MovementMode::ObserveOrbit)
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
                            super::locomotion::set_mode(&mut w, MovementMode::WalkExplore)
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
                        if super::play::is_vehicle_active() {
                            exit_drive_if_needed();
                        }
                        let mut w = s.borrow_mut();
                        if let Err(err) =
                            super::locomotion::set_mode(&mut w, MovementMode::FlyGlide)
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
                        let locked = {
                            let w = s.borrow();
                            toggle_pointer_lock(w.canvas.unchecked_ref())
                        };
                        text(
                            "native-world-status",
                            if locked {
                                "Mouse Free-Look locked — move mouse to look smoothly; press M or Esc to release cursor."
                            } else {
                                "Mouse cursor released."
                            },
                        );
                        true
                    }
                    "r" | "R" => {
                        if !super::play::is_vehicle_active() {
                            k.prevent_default();
                            super::locomotion::toggle_rhizosphere_xray(&mut s.borrow_mut());
                            true
                        } else {
                            false
                        }
                    }
                    "e" | "E" => {
                        k.prevent_default();
                        let mut w = s.borrow_mut();
                        match super::space_taxi::handle_world_key(&mut w, &key, "KeyE") {
                            Ok(true) => true,
                            Ok(false) => {
                                if let Err(err) = super::play::interact_nearest(&mut w) {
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
                        if super::space_taxi::is_boarded() {
                            k.prevent_default();
                            if let Err(err) = super::space_taxi::handle_world_key(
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
                && super::locomotion::keydown_mods(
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
            super::play::html_class(locked, "pointer-locked");
            if let Some(btn) = doc().get_element_by_id("native-freelook-toggle") {
                let _ = btn.set_attribute("aria-pressed", if locked { "true" } else { "false" });
            }
        })?;

        let s = state.clone();
        event(win.unchecked_ref(), "keyup", move |e| {
            if let Ok(k) = e.dyn_into::<KeyboardEvent>() {
                if !is_editable_target(k.target()) {
                    let _ = super::locomotion::keyup(&mut s.borrow_mut(), &k.code());
                    let _ = super::locomotion::keyup(&mut s.borrow_mut(), &k.key());
                }
            }
        })?;
        event(win.unchecked_ref(), "blur", move |_| {
            super::locomotion::clear_all_inputs();
        })?;
    }
    Ok(())
}
