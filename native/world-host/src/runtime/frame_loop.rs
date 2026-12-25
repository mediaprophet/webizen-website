//! `requestAnimationFrame` loop, telemetry emission, picking, and adaptive pacing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::recovery::{diagnostics_requested, recover_graphics_device, GRAPHICS_RECOVERY_STATE};
use super::*;

fn frame(state: &Shared, stamp: f64) -> Result<(), JsValue> {
    if doc().hidden() {
        return Ok(());
    }
    if GRAPHICS_RECOVERY_STATE.with(|st| st.borrow().in_flight) {
        return Ok(());
    }
    let Ok(mut w) = state.try_borrow_mut() else {
        return Ok(());
    };
    let interval = stamp - w.last_frame;
    let dt = interval.clamp(0., 50.) as f32;
    w.last_frame = stamp;
    if w.benchmarking {
        return Ok(());
    }

    if locomotion::current_mode() == locomotion::MovementMode::ObserveOrbit
        && !play::is_vehicle_active()
    {
        let c = w.goal.clone();
        let blend = if w.reduced {
            1.
        } else {
            1. - (-dt * 0.0065).exp()
        };
        let old = w.camera.clone();
        let yaw_delta = wrap_angle_pi_f32(c.yaw - w.camera.yaw);
        w.camera.yaw = wrap_angle_pi_f32(w.camera.yaw + yaw_delta * blend);
        w.camera.pitch += (c.pitch - w.camera.pitch) * blend;
        w.camera.zoom += (c.zoom - w.camera.zoom) * blend;
        for i in 0..3 {
            w.camera.target[i] += (c.target[i] - w.camera.target[i]) * blend;
        }
        if camera_director::is_transition_active()
            || wrap_angle_pi_f32(old.yaw - w.camera.yaw).abs()
                + (old.pitch - w.camera.pitch).abs()
                + (old.zoom - w.camera.zoom).abs()
                + old
                    .target
                    .iter()
                    .zip(w.camera.target)
                    .map(|(a, b)| (a - b).abs())
                    .sum::<f32>()
                > 0.00001
        {
            w.portal.set_camera_fov(45.0);
            set_camera(&mut w)?;
        }
    }

    let canvas = w.canvas.clone();
    let submission_start = now();
    locomotion::tick(&mut w, dt)?;
    play::tick_ewm_and_vehicles(state, &mut w, stamp, dt)?;
    play::tick_space_camp(state, &mut w, dt)?;
    macros::tick(&mut w, dt)?;
    if w.play_mode {
        play::follow_camera(&mut w)?;
    }
    let cam_alt_m = locomotion::with_core_mut(|core| core.altitude_m())
        .max((w.camera.target[1] as f64 + w.camera.zoom as f64).max(0.0));
    let (near_m, far_m) = celestial_bodies::recommended_camera_near_far_m(cam_alt_m);
    let _ = w.portal.set_camera_near_plane(near_m);
    w.portal.set_camera_far_plane(far_m);
    if w.frames % 3 == 0 {
        let pose_9 = w.portal.camera_pose_vectors();
        if pose_9.len() == 9 {
            let _ = instruments::species::sync_audio_listener_pose_6dof(
                &pose_9,
                play::is_vehicle_active(),
                false,
            );
        }
    }
    let tick_res = w.portal.tick(canvas, dt);
    w.timings.record(now() - submission_start, interval);
    if interval.is_finite() && (1.0..=2500.0).contains(&interval) && !doc().hidden() {
        play::step_frame_quality_governor(&mut w, interval);
    }

    if w.portal.graphics_recovery_requested() {
        let should_spawn = GRAPHICS_RECOVERY_STATE.with(|st| {
            let mut st = st.borrow_mut();
            if st.in_flight || (stamp - st.last_attempt_ms) < 750.0 {
                false
            } else {
                st.in_flight = true;
                st.last_attempt_ms = stamp;
                st.attempts = st.attempts.saturating_add(1);
                true
            }
        });
        if should_spawn {
            text(
                "native-world-status",
                "Graphics surface interrupted — automatically restoring 3D scene...",
            );
            ui::emit_custom_event(
                "webizen:graphics-recover",
                &json!({"phase": "recovering", "stamp_ms": stamp}),
            );
            let recover_state = state.clone();
            spawn_local(async move {
                recover_graphics_device(recover_state).await;
            });
        }
        return Ok(());
    }
    tick_res?;

    w.frames += 1;
    let diag_on = diagnostics_requested();
    anvil_output_guard::with_shared_runtime_mut(|rt| {
        rt.evaluate_world_frame(&mut w, stamp, interval);
        if w.frames == 1 {
            let _ = w
                .canvas
                .set_attribute("data-anvil-profile", rt.overrides.profile.as_str());
        }
    });
    if w.frames == 1 || (diag_on && w.frames % 60 == 0) {
        let place_id = w
            .ewm
            .as_ref()
            .map(|e| e.selection.place_id.clone())
            .unwrap_or_default();
        let regime = format!("{:?}", locomotion::current_regime());
        let rendered_assets = w.scene.assets.len();
        rdf_diagnostics::with_timeline_mut(|tl| {
            tl.update_attention(stamp, w.camera.target, &regime, &place_id, rendered_assets);
        });
        rdf_diagnostics::publish_dom_n3(stamp);
    }
    if w.frames == 1 {
        let backend = w.receipt["graphics_backend"].as_str();
        graphics::mark_first_frame(backend);
    }
    if w.frames == 2 {
        creation_loader::finish(false);
    }
    if w.pending_pick {
        if w.play_mode {
            if play::consume_pick(&mut w)? {
                w.pending_pick = false;
                w.pending_pick_age = 0;
            } else {
                w.pending_pick_age = w.pending_pick_age.saturating_add(1);
                if w.pending_pick_age >= 12 {
                    w.pending_pick = false;
                    w.pending_pick_age = 0;
                }
            }
        } else {
            let index = w.portal.selected_node_index();
            if index >= 0 {
                let selected = w
                    .graph
                    .places
                    .as_array()
                    .unwrap()
                    .get(index as usize)
                    .and_then(|p| p["id"].as_str())
                    .map(String::from);
                if let Some(id) = selected {
                    place(&mut w, &id)?;
                    w.receipt["picked_place"] = json!(id);
                    w.pending_pick = false;
                }
            }
            let id = w.portal.selected_semantic_id();
            if !id.is_empty() {
                w.receipt["picked_semantic_id"] = json!(id);
                let selected = w
                    .graph
                    .places
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|p| {
                        format!(
                            "{:016x}",
                            qualia_core_db::mini_parser::hash_token(p["uri"].as_str().unwrap_or(""))
                        ) == id
                    })
                    .and_then(|p| p["id"].as_str())
                    .map(String::from);
                if let Some(id) = selected {
                    place(&mut w, &id)?;
                }
                w.pending_pick = false;
            }
        }
    }
    if w.frames <= 2 || stamp - w.last_receipt >= 1000. {
        w.last_receipt = stamp;
        w.receipt["frames"] = json!(w.frames);
        let _ = w
            .canvas
            .set_attribute("data-rendered-frames", &w.frames.to_string());
        anvil_output_guard::with_shared_runtime_mut(|rt| {
            let _ = w
                .canvas
                .set_attribute("data-anvil-profile", rt.overrides.profile.as_str());
            w.receipt["anvil_output_guard"] = rt.to_receipt_json();
        });
        if w.frames <= 2 || diag_on {
            let timing = w.timings.summary();
            w.receipt["frame_timing"] = json!({"sample_count":timing.sample_count,"total_frames":timing.total_frames,"window_capacity":64,"quantile_method":"nearest rank","tick_cpu_submission_ms":{"p50":timing.tick_p50_ms,"p95":timing.tick_p95_ms},"raf_interval_ms":{"p50":timing.interval_p50_ms,"p95":timing.interval_p95_ms},"gpu_duration_measured":false,"scope":"Elapsed successful portal.tick CPU/submission call, not GPU execution duration; raw RAF intervals exclude benchmark-paused frames"});
            w.receipt["gpu_pass_timing"] = match w.portal.gpu_pass_timings() {
                Ok(snapshot) => js_sys::JSON::stringify(&snapshot)
                    .ok()
                    .and_then(|s| s.as_string())
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_else(|| json!({"available":false,"gpu_duration_measured":false,"reason":"Invalid native GPU timing snapshot"})),
                Err(e) => json!({"available":false,"gpu_duration_measured":false,"reason":e.as_string().unwrap_or("GPU timing snapshot unavailable".into())}),
            };
            let receipt = w.portal.scene_render_receipt()?;
            let report = js_sys::JSON::stringify(&receipt)?
                .as_string()
                .unwrap_or_default();
            w.receipt["scene"] = serde_json::from_str(&report).unwrap_or(Value::Null);
            w.receipt["camera"] = serde_json::to_value(&w.camera).map_err(err)?;
            let debug = w.portal.debug_scene_snapshot()?;
            let debug_report = js_sys::JSON::stringify(&debug)?
                .as_string()
                .unwrap_or_default();
            w.receipt["scene_debug"] = serde_json::from_str(&debug_report).unwrap_or(Value::Null);
            let shader_js = w.portal.shader_pipeline_receipt();
            if let Ok(shader_str) = js_sys::JSON::stringify(&shader_js) {
                if let Some(s) = shader_str.as_string() {
                    let _ = w.canvas.set_attribute("data-shader-pipeline", &s);
                    w.receipt["shader_pipeline"] = serde_json::from_str(&s).unwrap_or(Value::Null);
                }
            }
            let parsed = js_sys::JSON::parse(&w.receipt.to_string())?;
            let win = web_sys::window().unwrap();
            js_sys::Reflect::set(&win, &"__webizenNativeWorld".into(), &parsed)?;
            js_sys::Reflect::set(&win, &"__webizenNativeDebug".into(), &debug)?;
            js_sys::Reflect::set(&win, &"__webizenShaderPipeline".into(), &shader_js)?;
        }
    }
    let job = ewm_jobs::take_ewm_tile_job(&mut w)?;
    drop(w);
    if let Some(job) = job {
        let state = state.clone();
        spawn_local(async move {
            ewm_jobs::run_ewm_tile_job(state, job).await;
        });
    }
    Ok(())
}

pub(super) fn start_frames(state: Shared) -> Result<(), JsValue> {
    let closure = Rc::new(RefCell::new(None::<Closure<dyn FnMut(f64)>>));
    let keep = closure.clone();
    let prev_stamp = Rc::new(std::cell::Cell::new(0.0_f64));
    *closure.borrow_mut() = Some(Closure::new(move |stamp: f64| {
        let last = prev_stamp.replace(stamp);
        let raf_gap_ms = if last > 0.0 && stamp > last {
            stamp - last
        } else {
            16.7
        };
        let frame_t0 = now();
        if let Err(e) = frame(&state, stamp) {
            fail(&e);
            return;
        }
        let cpu_ms = now() - frame_t0;
        let tab_hidden = doc().hidden();
        let gpu_paced_ms = if !tab_hidden {
            raf_gap_ms.min(600.0)
        } else {
            cpu_ms
        };
        let effective_ms = cpu_ms.max(gpu_paced_ms);
        if cpu_ms > 12.0 || effective_ms > 28.0 {
            let yield_ms = if effective_ms > 55.0 {
                (cpu_ms * 0.90).max(effective_ms * 0.72).clamp(32.0, 320.0) as i32
            } else {
                (cpu_ms * 0.65).max(effective_ms * 0.45).clamp(20.0, 260.0) as i32
            };
            let keep_delayed = keep.clone();
            let cb = Closure::once(move || {
                if let Some(raf_cb) = keep_delayed.borrow().as_ref() {
                    if let Some(win) = web_sys::window() {
                        let _ = win.request_animation_frame(raf_cb.as_ref().unchecked_ref());
                    }
                }
            });
            if let Some(win) = web_sys::window() {
                let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                    cb.as_ref().unchecked_ref(),
                    yield_ms,
                );
            }
            cb.forget();
        } else if let Some(cb) = keep.borrow().as_ref() {
            let _ = web_sys::window()
                .unwrap()
                .request_animation_frame(cb.as_ref().unchecked_ref());
        }
    }));
    web_sys::window()
        .unwrap()
        .request_animation_frame(closure.borrow().as_ref().unwrap().as_ref().unchecked_ref())?;
    Ok(())
}

pub fn fail(error: &JsValue) {
    web_sys::console::error_1(error);
    let message = error
        .as_string()
        .unwrap_or("The native world could not start".into());
    if let Ok(e) = element("native-world-status", "p") {
        e.set_text_content(Some(&message));
    }
    creation_loader::on_failed(&message);
    if let Ok(a) = element("native-fallback", "a") {
        let _ = a.set_attribute("href", "/publication/reading.html");
        a.set_text_content(Some("Continue with the accessible reading view"));
    }
}
