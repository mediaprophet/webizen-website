// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! `requestAnimationFrame` loop, telemetry emission, picking, and adaptive pacing.

use super::recovery::{
    diagnostics_requested, recover_graphics_device, should_attempt_recovery, GRAPHICS_RECOVERY_STATE,
};
use super::*;

fn frame(state: &Shared, stamp: f64) -> Result<bool, JsValue> {
    if doc().hidden() {
        return Ok(false);
    }
    if GRAPHICS_RECOVERY_STATE.with(|st| st.borrow().in_flight) {
        return Ok(false);
    }
    let Ok(mut w) = state.try_borrow_mut() else {
        return Ok(false);
    };
    let is_webgpu = w.receipt["graphics_backend"]
        .as_str()
        .or_else(|| w.receipt["backend"].as_str())
        .or_else(|| w.receipt["renderer"].as_str())
        .is_some_and(|b| b.eq_ignore_ascii_case("webgpu"));
    if w.frames == 0 {
        w.portal.set_reverse_z_infinite(true);
        camera_director::set_portal_reverse_z_active(w.portal.is_reverse_z_infinite());
    }
    let interval = stamp - w.last_frame;
    let dt_s = crate::boot_policy::clamp_frame_dt_seconds(interval);
    let dt = crate::boot_policy::frame_dt_s_to_portal_ms(dt_s);
    camera_director::begin_frame(f64::from(dt_s), stamp);
    w.last_frame = stamp;
    if w.benchmarking {
        return Ok(false);
    }

    if locomotion::current_mode() == locomotion::MovementMode::ObserveOrbit
        && !play::is_vehicle_active()
    {
        let c = w.goal.clone();
        let blend = if w.reduced {
            1.
        } else {
            1. - (-dt * 0.018).exp()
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
    let cpu_elapsed_ms = now() - submission_start;
    w.timings.record(cpu_elapsed_ms, interval);
    if cpu_elapsed_ms.is_finite() && (0.1..=2500.0).contains(&cpu_elapsed_ms) && !doc().hidden() {
        play::step_frame_quality_governor(&mut w, cpu_elapsed_ms);
    }

    if w.portal.graphics_recovery_requested() {
        let should_spawn = GRAPHICS_RECOVERY_STATE.with(|st| {
            let mut st = st.borrow_mut();
            if !should_attempt_recovery(st.in_flight, stamp, st.last_attempt_ms) {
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
        return Ok(false);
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
    if w.frames <= 4 || (diag_on && w.frames % 60 == 0) {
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
        let backend = crate::boot_policy::resolve_live_backend(
            w.receipt["graphics_backend"].as_str(),
            w.receipt["renderer"].as_str(),
        );
        graphics::mark_first_frame(backend);
    }
    let terrain_ring0_ready = w.upload["parts"]
        .as_array()
        .map(|parts| {
            parts.iter().any(|p| {
                p["id"]
                    .as_str()
                    .is_some_and(|id| id.contains("terrain") || id.contains("catchment-600m"))
            })
        })
        .unwrap_or(false)
        || stream::upload_has_catchment_terrain(&w.upload);
    let core_hero_ready = w.upload["organs_loaded"]
        .as_u64()
        .or_else(|| w.upload["assets_loaded"].as_u64())
        .is_some_and(|n| n > 0)
        && w.upload["organs_refused"].as_u64().unwrap_or(0) == 0;
    let sky_lighting_ready = w.receipt["sky_lighting_ready"].as_bool().unwrap_or(false);
    if crate::boot_policy::should_dismiss_loading_curtain(
        terrain_ring0_ready,
        core_hero_ready,
        sky_lighting_ready,
        w.frames,
    ) {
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
    let cam_val = serde_json::to_value(&w.camera).map_err(err)?;
    w.receipt["camera"] = cam_val;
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
            let win = web_sys::window().unwrap();
            js_sys::Reflect::set(&win, &"__webizenNativeDebug".into(), &debug)?;
            js_sys::Reflect::set(&win, &"__webizenShaderPipeline".into(), &shader_js)?;
        }
        let evicted_count = w.portal.residency_metrics().slots_evicted;
        w.receipt["evicted_count"] = json!(evicted_count);
        w.receipt["ewm_evicted_total"] = json!(evicted_count);
        let parsed = js_sys::JSON::parse(&w.receipt.to_string())?;
        let win = web_sys::window().unwrap();
        stream::hooks::attach_evict_lru_handles(&state, Some(&parsed), evicted_count);
        js_sys::Reflect::set(&win, &"__webizenNativeWorld".into(), &parsed)?;
    } else if let Some(win) = web_sys::window() {
        if let Ok(world_obj) = js_sys::Reflect::get(&win, &"__webizenNativeWorld".into()) {
            if world_obj.is_object() && !world_obj.is_null() {
                if let Ok(cam_js) = js_sys::JSON::parse(&w.receipt["camera"].to_string()) {
                    let _ = js_sys::Reflect::set(&world_obj, &"camera".into(), &cam_js);
                }
            }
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
    Ok(is_webgpu)
}

pub(super) fn start_frames(state: Shared) -> Result<(), JsValue> {
    if let Ok(w) = state.try_borrow() {
        recovery::install_context_lost_listener(&w.canvas, &state);
    }
    let closure = Rc::new(RefCell::new(None::<Closure<dyn FnMut(f64)>>));
    let keep = closure.clone();
    *closure.borrow_mut() = Some(Closure::new(move |stamp: f64| {
        let submitted_webgpu = match frame(&state, stamp) {
            Ok(flag) => flag,
            Err(e) => {
                let post_boot = state
                    .try_borrow()
                    .map(|w| w.frames > 0)
                    .unwrap_or(false);
                if post_boot {
                    web_sys::console::warn_1(&format!("[webizen::raf] recoverable tick error: {e:?}").into());
                    if let Ok(mut w) = state.try_borrow_mut() {
                        w.receipt["last_tick_warning"] = json!(e.as_string().unwrap_or_else(|| format!("{e:?}")));
                    }
                    false
                } else {
                    fail(&e);
                    return;
                }
            }
        };
        if let Some(cb) = keep.borrow().as_ref() {
            if submitted_webgpu {
                graphics::request_next_webgpu_frame(cb.as_ref().unchecked_ref());
            } else {
                graphics::request_next_webgl2_frame(cb.as_ref().unchecked_ref());
            }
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
        let _ = a.set_attribute(
            "style",
            "position:fixed;left:50%;bottom:64px;transform:translateX(-50%);z-index:40;",
        );
        a.set_text_content(Some("Continue with the accessible reading view"));
    }
}
