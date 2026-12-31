// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pointer pan, Shift/right-drag tilt (`0°..90°`), cursor-anchored wheel zoom (`z0..z20`),
//! click selection, and double-click fly-to routed through `open_earth_viewport`.

use super::canvas_painter::{hit_test_feature, schedule_redraw, update_bottom_telemetry};
use super::inspector_dom::{refresh_selected_card_dom, refresh_zone_list_dom};
use super::mercator::screen_to_lat_lon;
use super::types::AUS_MAP;
use crate::runtime::world_grid::open_earth_viewport::{
    open_earth_fly_to, open_earth_telemetry, OPEN_EARTH_VIEWPORT,
};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{Element, Event, HtmlElement, MouseEvent, PointerEvent, WheelEvent};

pub(super) fn install_canvas_interactions(canvas: &Element) -> Result<(), JsValue> {
    let c_down = canvas.clone();
    super::super::event(canvas.unchecked_ref(), "pointerdown", move |ev: Event| {
        ev.stop_propagation();
        let Ok(pe) = ev.dyn_into::<PointerEvent>() else {
            return;
        };
        if let Ok(he) = c_down.clone().dyn_into::<HtmlElement>() {
            let _ = he.set_pointer_capture(pe.pointer_id());
        }
        let tilt_gesture = pe.shift_key() || pe.button() == 2;
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.dragging = true;
            st.drag_tilt = tilt_gesture;
            st.drag_moved = false;
            st.last_ptr_x = pe.client_x() as f64;
            st.last_ptr_y = pe.client_y() as f64;
        });
    })?;

    let c_move = canvas.clone();
    super::super::event(canvas.unchecked_ref(), "pointermove", move |ev: Event| {
        ev.stop_propagation();
        let Ok(pe) = ev.dyn_into::<PointerEvent>() else {
            return;
        };
        let rect = c_move.get_bounding_client_rect();
        let sx = pe.client_x() as f64 - rect.left();
        let sy = pe.client_y() as f64 - rect.top();
        let cw = rect.width().max(320.0);
        let ch = rect.height().max(260.0);

        let (is_dragging, is_tilt) = AUS_MAP.with(|m| {
            let s = m.borrow();
            (s.dragging, s.drag_tilt)
        });
        if is_dragging {
            let (dx, dy) = AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                let dx = pe.client_x() as f64 - st.last_ptr_x;
                let dy = pe.client_y() as f64 - st.last_ptr_y;
                if dx.hypot(dy) > 2.5 {
                    st.drag_moved = true;
                }
                st.last_ptr_x = pe.client_x() as f64;
                st.last_ptr_y = pe.client_y() as f64;
                (dx, dy)
            });
            OPEN_EARTH_VIEWPORT.with(|cell| {
                let mut vp = cell.borrow_mut();
                if is_tilt {
                    let next_tilt = vp.tilt_deg - dy * 0.25;
                    vp.set_tilt_deg(next_tilt);
                } else {
                    vp.pan_by_screen_delta(dx, dy);
                }
            });
            let vp_now = open_earth_telemetry();
            let (clat, clon) = screen_to_lat_lon(sx, sy, vp_now.lat, vp_now.lon, vp_now.zoom, cw, ch);
            AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                st.cursor_lat = Some(clat);
                st.cursor_lon = Some(clon);
            });
            schedule_redraw();
        } else {
            let vp_now = open_earth_telemetry();
            let hit = hit_test_feature(sx, sy, cw, ch);
            let changed = AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                let (clat, clon) =
                    screen_to_lat_lon(sx, sy, vp_now.lat, vp_now.lon, vp_now.zoom, cw, ch);
                st.cursor_lat = Some(clat);
                st.cursor_lon = Some(clon);
                if st.hovered_id != hit {
                    st.hovered_id = hit.clone();
                    true
                } else {
                    false
                }
            });
            let _ = c_move.set_attribute(
                "style",
                if hit.is_some() {
                    "cursor:pointer;"
                } else {
                    "cursor:grab;"
                },
            );
            if changed {
                schedule_redraw();
            } else {
                let bs = AUS_MAP.with(|m| m.borrow().base_style);
                update_bottom_telemetry(vp_now.lat, vp_now.lon, vp_now.zoom, bs);
            }
        }
    })?;

    let c_up = canvas.clone();
    super::super::event(canvas.unchecked_ref(), "pointerup", move |ev: Event| {
        ev.stop_propagation();
        let Ok(pe) = ev.dyn_into::<PointerEvent>() else {
            return;
        };
        if let Ok(he) = c_up.clone().dyn_into::<HtmlElement>() {
            let _ = he.release_pointer_capture(pe.pointer_id());
        }
        let was_click = AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            let click = st.dragging && !st.drag_moved;
            st.dragging = false;
            st.drag_tilt = false;
            click
        });
        if was_click {
            let rect = c_up.get_bounding_client_rect();
            let sx = pe.client_x() as f64 - rect.left();
            let sy = pe.client_y() as f64 - rect.top();
            if let Some(hit_id) =
                hit_test_feature(sx, sy, rect.width().max(320.0), rect.height().max(260.0))
            {
                AUS_MAP.with(|m| {
                    m.borrow_mut().selected_id = Some(hit_id);
                });
                refresh_zone_list_dom();
                refresh_selected_card_dom();
                schedule_redraw();
            }
        }
    })?;

    super::super::event(canvas.unchecked_ref(), "pointercancel", move |_| {
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.dragging = false;
            st.drag_tilt = false;
        });
    })?;

    let c_wheel = canvas.clone();
    super::super::event(canvas.unchecked_ref(), "wheel", move |ev: Event| {
        ev.prevent_default();
        ev.stop_propagation();
        let Ok(we) = ev.dyn_into::<WheelEvent>() else {
            return;
        };
        let rect = c_wheel.get_bounding_client_rect();
        let sx = we.client_x() as f64 - rect.left();
        let sy = we.client_y() as f64 - rect.top();
        let cw = rect.width().max(320.0);
        let ch = rect.height().max(260.0);
        let step = (-we.delta_y() * 0.0022).clamp(-0.9, 0.9);
        if step.abs() < 1e-4 {
            return;
        }
        OPEN_EARTH_VIEWPORT.with(|cell| {
            cell.borrow_mut().zoom_around_cursor(sx, sy, cw, ch, step);
        });
        schedule_redraw();
    })?;

    let c_dbl = canvas.clone();
    super::super::event(canvas.unchecked_ref(), "dblclick", move |ev: Event| {
        ev.prevent_default();
        ev.stop_propagation();
        let Ok(me) = ev.dyn_into::<MouseEvent>() else {
            return;
        };
        let rect = c_dbl.get_bounding_client_rect();
        let sx = me.client_x() as f64 - rect.left();
        let sy = me.client_y() as f64 - rect.top();
        let cw = rect.width().max(320.0);
        let ch = rect.height().max(260.0);
        let vp_now = open_earth_telemetry();
        let (la, lo) = screen_to_lat_lon(sx, sy, vp_now.lat, vp_now.lon, vp_now.zoom, cw, ch);
        let _ = open_earth_fly_to(la, lo, vp_now.zoom + 1.35, vp_now.tilt_deg);
    })?;

    Ok(())
}
