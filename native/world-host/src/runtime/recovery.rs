//! Non-destructive WebGPU/WebGL2 `device.lost` recovery and diagnostics flag.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[derive(Default)]
pub(super) struct GraphicsRecoveryState {
    pub(super) in_flight: bool,
    pub(super) last_attempt_ms: f64,
    pub(super) attempts: u32,
}

thread_local! {
    pub(super) static GRAPHICS_RECOVERY_STATE: RefCell<GraphicsRecoveryState> =
        RefCell::new(GraphicsRecoveryState::default());
}

pub(super) fn diagnostics_requested() -> bool {
    let Some(win) = web_sys::window() else {
        return false;
    };
    if js_sys::Reflect::get(&win, &"__webizenDiag".into())
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return true;
    }
    win.location()
        .search()
        .ok()
        .map(|q| {
            q.trim_start_matches('?').split('&').any(|pair| {
                matches!(
                    pair,
                    "diag=1"
                        | "diag=true"
                        | "diagnostics=1"
                        | "diagnostics=true"
                        | "gpu-timing=1"
                        | "proof=1"
                )
            })
        })
        .unwrap_or(false)
}

fn clone_fresh_canvas_in_dom(old_canvas: &HtmlCanvasElement) -> HtmlCanvasElement {
    let Ok(el) = doc().create_element("canvas") else {
        return old_canvas.clone();
    };
    let Ok(fresh) = el.dyn_into::<HtmlCanvasElement>() else {
        return old_canvas.clone();
    };
    fresh.set_width(old_canvas.width().max(1));
    fresh.set_height(old_canvas.height().max(1));
    let names = old_canvas.get_attribute_names();
    for idx in 0..names.length() {
        if let Some(name) = names.get(idx).as_string() {
            if let Some(val) = old_canvas.get_attribute(&name) {
                let _ = fresh.set_attribute(&name, &val);
            }
        }
    }
    if let Some(parent) = old_canvas.parent_node() {
        let _ = parent.replace_child(&fresh, old_canvas);
    }
    fresh
}

pub(super) async fn recover_graphics_device(state: Shared) {
    while doc().hidden() {
        let sleep = js_sys::Promise::new(&mut |resolve, _reject| {
            if let Some(win) = web_sys::window() {
                let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 200);
            }
        });
        let _ = JsFuture::from(sleep).await;
    }

    let mut snapshot: Option<(HtmlCanvasElement, bool, Vec<textures::Texture>)> = None;
    for _ in 0..12 {
        if let Ok(w) = state.try_borrow() {
            snapshot = Some((
                w.canvas.clone(),
                w.portal.graphics_recovery_canvas_only(),
                w.scene.textures.clone(),
            ));
            break;
        }
        ewm_jobs::yield_macrotask().await;
    }

    let Some((old_canvas, canvas_only, scene_textures)) = snapshot else {
        GRAPHICS_RECOVERY_STATE.with(|st| st.borrow_mut().in_flight = false);
        return;
    };

    let canvas_id = old_canvas.id();
    let replaced_canvas = clone_fresh_canvas_in_dom(&old_canvas);
    let mut selected_backend = String::from("canvas2d");

    if !canvas_only {
        if let Ok(report) = graphics::initialise(replaced_canvas.clone()).await {
            if let Some(b) = report["selected_backend"].as_str() {
                if !b.is_empty() {
                    selected_backend = b.to_string();
                }
            }
        }
    }

    let active_canvas = if !canvas_id.is_empty() {
        doc()
            .get_element_by_id(&canvas_id)
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
            .unwrap_or(replaced_canvas)
    } else {
        replaced_canvas
    };

    let mut rebind_input = false;
    for _ in 0..16 {
        if let Ok(mut w) = state.try_borrow_mut() {
            let w_px = active_canvas.width().max(1);
            let h_px = active_canvas.height().max(1);
            w.canvas = active_canvas.clone();
            w.portal.complete_graphics_recovery(&selected_backend);
            let _ = w.portal.resize(active_canvas.clone(), w_px, h_px);
            rebind_input = true;
            break;
        }
        ewm_jobs::yield_macrotask().await;
    }

    if rebind_input {
        let _ = input::install_input(&state);
    }

    if matches!(selected_backend.as_str(), "webgpu" | "webgl2") {
        for _ in 0..16 {
            if state.try_borrow_mut().is_ok() {
                break;
            }
            ewm_jobs::yield_macrotask().await;
        }
        if !scene_textures.is_empty() {
            if let Ok(mut w) = state.try_borrow_mut() {
                let w_ref = &mut *w;
                let _ = textures::hydrate(&mut w_ref.portal, &w_ref.canvas, &scene_textures).await;
            }
        }
        for _ in 0..16 {
            if let Ok(mut w) = state.try_borrow_mut() {
                let settings = w.receipt["presentation_settings"].clone();
                if let Some(sun) = settings["sun"].as_array() {
                    if sun.len() >= 5 {
                        w.portal.set_lighting(
                            sun[0].as_f64().unwrap_or(-0.48) as f32,
                            sun[1].as_f64().unwrap_or(0.62) as f32,
                            sun[2].as_f64().unwrap_or(0.42) as f32,
                            sun[3].as_f64().unwrap_or(1.86) as f32,
                            sun[4].as_f64().unwrap_or(0.26) as f32,
                        );
                    }
                }
                if let Some(ev) = settings["exposure_ev"].as_f64() {
                    if ev.is_finite() {
                        w.portal
                            .set_exposure_compensation((ev as f32).clamp(-8.0, 8.0));
                    }
                }
                if let Some(celestial) = w.celestial_js_assets.clone() {
                    if let Ok(uploaded) = w.portal.load_scene_assets(&celestial) {
                        if let Ok(Some(s)) =
                            js_sys::JSON::stringify(&uploaded).map(|j| j.as_string())
                        {
                            if let Ok(val) = serde_json::from_str::<Value>(&s) {
                                w.upload = val;
                            }
                        }
                    }
                } else if let Some(resident) = w.resident_js_assets.clone() {
                    if let Ok(uploaded) = w.portal.load_scene_assets(&resident) {
                        if let Ok(Some(s)) =
                            js_sys::JSON::stringify(&uploaded).map(|j| j.as_string())
                        {
                            if let Ok(val) = serde_json::from_str::<Value>(&s) {
                                w.upload = val;
                            }
                        }
                    }
                }
                if let Some(ref mut ewm) = w.ewm {
                    ewm.enhancement_pending = true;
                }
                if !w.water_hidden_for_space {
                    if let Some(water) = w.scene.water.clone() {
                        let _ = apply_scene_water(&mut w.portal, &water, &settings);
                    }
                }
                instances::invalidate_fast_pack_cache();
                if !w.upload.is_null() {
                    let cam_xz = [w.camera.target[0] as f64, w.camera.target[2] as f64];
                    let scene_snap = w.scene.clone();
                    let upload_snap = w.upload.clone();
                    let macros_snap = w.macros.clone();
                    let _ = instances::bind_resident_culled_fast(
                        &mut w.portal,
                        &scene_snap,
                        &upload_snap,
                        macros_snap.as_ref(),
                        cam_xz,
                    );
                }
                let _ = set_camera(&mut w);
                w.receipt["graphics_backend"] = json!(selected_backend);
                break;
            }
            ewm_jobs::yield_macrotask().await;
        }
    }

    text(
        "native-world-status",
        &format!("3D scene restored ({selected_backend})."),
    );
    ui::emit_custom_event(
        "webizen:graphics-recover",
        &json!({"phase": "restored", "backend": selected_backend}),
    );
    GRAPHICS_RECOVERY_STATE.with(|st| st.borrow_mut().in_flight = false);
}
