//! Pointer drag, hover hit-test, click selection, wheel zoom, and double-click zoom handlers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::canvas_painter::{hit_test_feature, schedule_redraw, update_bottom_telemetry};
use super::inspector_dom::{refresh_selected_card_dom, refresh_zone_list_dom};
use super::mercator::{
    lat_to_world_y, lon_to_world_x, screen_to_lat_lon, world_x_to_lon, world_y_to_lat,
};
use super::types::AUS_MAP;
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
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            st.dragging = true;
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

        let is_dragging = AUS_MAP.with(|m| m.borrow().dragging);
        if is_dragging {
            AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                let dx = pe.client_x() as f64 - st.last_ptr_x;
                let dy = pe.client_y() as f64 - st.last_ptr_y;
                if dx.hypot(dy) > 2.5 {
                    st.drag_moved = true;
                }
                st.last_ptr_x = pe.client_x() as f64;
                st.last_ptr_y = pe.client_y() as f64;
                let zoom = st.zoom;
                let wx = lon_to_world_x(st.center_lon, zoom) - dx;
                let wy = lat_to_world_y(st.center_lat, zoom) - dy;
                st.center_lon = ((world_x_to_lon(wx, zoom) + 540.0) % 360.0) - 180.0;
                st.center_lat = world_y_to_lat(wy, zoom).clamp(-78.0, 78.0);
                let (clat, clon) =
                    screen_to_lat_lon(sx, sy, st.center_lat, st.center_lon, zoom, cw, ch);
                st.cursor_lat = Some(clat);
                st.cursor_lon = Some(clon);
            });
            schedule_redraw();
        } else {
            let hit = hit_test_feature(sx, sy, cw, ch);
            let changed = AUS_MAP.with(|m| {
                let mut st = m.borrow_mut();
                let (clat, clon) =
                    screen_to_lat_lon(sx, sy, st.center_lat, st.center_lon, st.zoom, cw, ch);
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
                let (clat, clon, zm, bs) = AUS_MAP.with(|m| {
                    let s = m.borrow();
                    (s.center_lat, s.center_lon, s.zoom, s.base_style)
                });
                update_bottom_telemetry(clat, clon, zm, bs);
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
        AUS_MAP.with(|m| m.borrow_mut().dragging = false);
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
        let dy = we.delta_y();
        let step = (-dy * 0.0022).clamp(-0.85, 0.85);
        if step.abs() < 1e-4 {
            return;
        }
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            let old_z = st.zoom;
            let new_z = (old_z + step).clamp(3.3, 18.0);
            let (anchor_lat, anchor_lon) =
                screen_to_lat_lon(sx, sy, st.center_lat, st.center_lon, old_z, cw, ch);
            let ax_new = lon_to_world_x(anchor_lon, new_z);
            let ay_new = lat_to_world_y(anchor_lat, new_z);
            let cx_new = ax_new - (sx - cw * 0.5);
            let cy_new = ay_new - (sy - ch * 0.5);
            st.zoom = new_z;
            st.center_lon = ((world_x_to_lon(cx_new, new_z) + 540.0) % 360.0) - 180.0;
            st.center_lat = world_y_to_lat(cy_new, new_z).clamp(-78.0, 78.0);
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
        AUS_MAP.with(|m| {
            let mut st = m.borrow_mut();
            let (la, lo) = screen_to_lat_lon(sx, sy, st.center_lat, st.center_lon, st.zoom, cw, ch);
            st.center_lat = la;
            st.center_lon = lo;
            st.zoom = (st.zoom + 1.35).clamp(3.3, 18.0);
        });
        schedule_redraw();
    })?;

    Ok(())
}
