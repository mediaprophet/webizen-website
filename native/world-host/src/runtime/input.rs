use super::locomotion::MovementMode;
use super::*;
use std::cell::{Cell, RefCell};

thread_local! {
    static RIGHT_DRAGGED: Cell<bool> = const { Cell::new(false) };
    static LAST_INPUT_MODALITY: Cell<&'static str> = const { Cell::new("") };
    static ACTIVE_TOUCH_POINTERS: RefCell<Vec<(i32, f32, f32)>> = const { RefCell::new(Vec::new()) };
    static PINCH_GESTURE_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

fn set_active_input_modality(modality: &'static str) {
    let changed = LAST_INPUT_MODALITY.with(|m| {
        if m.get() == modality {
            false
        } else {
            m.set(modality);
            true
        }
    });
    if changed {
        if let Some(root) = doc().document_element() {
            let _ = root.set_attribute("data-active-input", modality);
        }
    }
}

fn modality_for_pointer_type(pointer_type: &str) -> &'static str {
    if pointer_type.eq_ignore_ascii_case("touch") {
        "touch"
    } else {
        "mouse"
    }
}

fn detect_initial_input_modality() -> &'static str {
    let Some(win) = web_sys::window() else {
        return "mouse";
    };
    let fine_hover = win
        .match_media("(any-hover: hover) and (any-pointer: fine)")
        .ok()
        .flatten()
        .map(|m| m.matches())
        .unwrap_or(false);
    if fine_hover {
        "mouse"
    } else {
        let coarse_only = win
            .match_media("(pointer: coarse)")
            .ok()
            .flatten()
            .map(|m| m.matches())
            .unwrap_or(false);
        if coarse_only {
            "touch"
        } else {
            "mouse"
        }
    }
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

/// Request or exit pointer lock safely without uncaught Promise rejections on touch/mobile devices.
/// Returns `true` only if pointer lock is synchronously active; asynchronous lock acquisition updates
/// HUD state via the `pointerlockchange` / `pointerlockerror` listeners.
pub(super) fn toggle_pointer_lock(canvas: &Element) -> bool {
    let d = doc();
    if d.pointer_lock_element().is_some() {
        d.exit_pointer_lock();
        return false;
    }
    if LAST_INPUT_MODALITY.with(Cell::get) == "touch" {
        return false;
    }
    if let Ok(req_fn) = js_sys::Reflect::get(canvas, &"requestPointerLock".into())
        .and_then(|v| v.dyn_into::<js_sys::Function>())
    {
        if let Ok(ret) = req_fn.call0(canvas) {
            if ret.is_object() {
                if let Ok(catch_fn) = js_sys::Reflect::get(&ret, &"catch".into())
                    .and_then(|v| v.dyn_into::<js_sys::Function>())
                {
                    let noop = Closure::<dyn FnMut(JsValue)>::new(|_err: JsValue| {
                        text(
                            "native-world-status",
                            "Free-Look pointer lock unavailable — drag to steer camera.",
                        );
                    });
                    let _ = catch_fn.call1(&ret, noop.as_ref().unchecked_ref());
                    noop.forget();
                }
            }
        }
    }
    d.pointer_lock_element().is_some()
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

fn route_zoom_delta(w: &mut World, dy: f32) {
    if !dy.is_finite() || dy.abs() < 0.01 {
        return;
    }
    if super::play::apply_drive_wheel_zoom(dy) {
        return;
    }
    match super::locomotion::apply_zoom_input(w, dy) {
        Ok(true) => {}
        Ok(false) => {
            if let Err(e) = camera_input(w, "zoom", 0., dy) {
                show_error(e);
            }
        }
        Err(e) => show_error(e),
    }
}

fn normalize_wheel_delta_y(e: &WheelEvent) -> f32 {
    let mut dy = e.delta_y();
    match e.delta_mode() {
        1 => dy *= 24.0,  // DOM_DELTA_LINE
        2 => dy *= 320.0, // DOM_DELTA_PAGE
        _ => {}
    }
    if e.ctrl_key() {
        dy *= 6.5;
    }
    dy.clamp(-400.0, 400.0) as f32
}

pub(super) fn install_input(state: &Shared) -> Result<(), JsValue> {
    set_active_input_modality(detect_initial_input_modality());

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
            let ptype = p.pointer_type();
            set_active_input_modality(modality_for_pointer_type(&ptype));
            if is_pointer_locked() {
                return;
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
    event(canvas.unchecked_ref(), "pointermove", move |e| {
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
                        if super::locomotion::current_mode() == MovementMode::ObserveOrbit
                            && !super::play::is_vehicle_active()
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
                if (nx - sx).abs() + (ny - sy).abs() > 6.0 && (p.buttons() & 2) != 0 {
                    RIGHT_DRAGGED.with(|c| c.set(true));
                }
                w.drag = Some((id, nx, ny, sx, sy));
                w.last_input = now();
                let pan_mod = p.shift_key() || (p.buttons() & 4) != 0 || (p.buttons() & 2) != 0;
                route_look_delta(&mut w, nx - x, ny - y, pan_mod);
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
                        let _ = super::play::open_context_menu_at(&mut w, cx, cy, width, height);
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
                        if let Err(e) = super::play::open_context_menu_at(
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
    event(canvas.unchecked_ref(), "pointercancel", move |e| {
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
    event(canvas.unchecked_ref(), "wheel", move |e| {
        e.prevent_default();
        if let Ok(e) = e.dyn_into::<WheelEvent>() {
            set_active_input_modality("mouse");
            let dy = normalize_wheel_delta_y(&e);
            let mut w = s.borrow_mut();
            route_zoom_delta(&mut w, dy);
        }
    })?;

    let s = state.clone();
    event(canvas.unchecked_ref(), "keydown", move |e| {
        if let Ok(e) = e.dyn_into::<KeyboardEvent>() {
            set_active_input_modality("keyboard");
            if super::locomotion::current_mode() != MovementMode::ObserveOrbit
                || super::play::is_vehicle_active()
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
            super::play::html_class(false, "pointer-locked");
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
                    let _ = super::locomotion::keyup(&mut s.borrow_mut(), &k.code());
                    let _ = super::locomotion::keyup(&mut s.borrow_mut(), &k.key());
                }
            }
        })?;
        event(win.unchecked_ref(), "blur", move |_| {
            ACTIVE_TOUCH_POINTERS.with(|tp| tp.borrow_mut().clear());
            PINCH_GESTURE_ACTIVE.with(|c| c.set(false));
            super::locomotion::clear_all_inputs();
        })?;
    }
    Ok(())
}
