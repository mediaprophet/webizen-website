//! WASM WebAudio shared bus and 6-DOF `AudioListener` pose/filter/ducking sync.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::vocalization::{compute_cabin_lowpass_hz, compute_narrator_duck_gain_linear};
use crate::runtime::err;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

pub(super) struct SharedAudioState {
    pub(super) ctx: Option<JsValue>,
    pub(super) out_bus: Option<JsValue>,
    pub(super) cabin_filter: Option<JsValue>,
    pub(super) narrator_duck_gain: Option<JsValue>,
    pub(super) limiter: Option<JsValue>,
    pub(super) qac_cache: Vec<(String, JsValue)>,
    pub(super) ambient_gain: Option<JsValue>,
    pub(super) creek_gain: Option<JsValue>,
    pub(super) wind_gain: Option<JsValue>,
    pub(super) base_ambient_gain: f64,
    pub(super) ambient_sources: Vec<JsValue>,
    pub(super) lfo_osc: Option<JsValue>,
    pub(super) last_pose_9: [f32; 9],
    pub(super) has_6dof_pose: bool,
    pub(super) enclosed_cabin: bool,
    pub(super) narrator_speaking: bool,
}

impl Default for SharedAudioState {
    fn default() -> Self {
        Self {
            ctx: None,
            out_bus: None,
            cabin_filter: None,
            narrator_duck_gain: None,
            limiter: None,
            qac_cache: Vec::new(),
            ambient_gain: None,
            creek_gain: None,
            wind_gain: None,
            base_ambient_gain: 0.06,
            ambient_sources: Vec::new(),
            lfo_osc: None,
            last_pose_9: [0.0, 1.7, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0],
            has_6dof_pose: false,
            enclosed_cabin: false,
            narrator_speaking: false,
        }
    }
}

thread_local! {
    pub(super) static SHARED_AUDIO: RefCell<SharedAudioState> =
        RefCell::new(SharedAudioState::default());
}

pub(super) fn set_audio_param_value(node: &JsValue, param_name: &str, value: f64) {
    if let Ok(param) = js_sys::Reflect::get(node, &param_name.into()) {
        if param.is_object() {
            let _ = js_sys::Reflect::set(&param, &"value".into(), &JsValue::from_f64(value));
        }
    }
}

pub(super) fn ramp_audio_param_smooth(
    ctx: &JsValue,
    node: &JsValue,
    param_name: &str,
    target_val: f64,
    tau_s: f64,
) {
    let Ok(param) = js_sys::Reflect::get(node, &param_name.into()) else {
        return;
    };
    if !param.is_object() {
        return;
    }
    let now_t = js_sys::Reflect::get(ctx, &"currentTime".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    if let Ok(set_target) = js_sys::Reflect::get(&param, &"setTargetAtTime".into())
        .and_then(|v| v.dyn_into::<js_sys::Function>())
    {
        let _ = set_target.call3(
            &param,
            &JsValue::from_f64(target_val),
            &JsValue::from_f64(now_t),
            &JsValue::from_f64(tau_s),
        );
    } else {
        let _ = js_sys::Reflect::set(&param, &"value".into(), &JsValue::from_f64(target_val));
    }
}

pub(super) fn set_3d_audio_position(target: &JsValue, x: f32, y: f32, z: f32) {
    let has_pos_x = js_sys::Reflect::get(target, &"positionX".into())
        .map(|v| v.is_object())
        .unwrap_or(false);
    if has_pos_x {
        set_audio_param_value(target, "positionX", x as f64);
        set_audio_param_value(target, "positionY", y as f64);
        set_audio_param_value(target, "positionZ", z as f64);
    } else if let Ok(set_pos) = js_sys::Reflect::get(target, &"setPosition".into())
        .and_then(|v| v.dyn_into::<js_sys::Function>())
    {
        let _ = set_pos.call3(
            target,
            &JsValue::from_f64(x as f64),
            &JsValue::from_f64(y as f64),
            &JsValue::from_f64(z as f64),
        );
    }
}

fn apply_listener_6dof_to_ctx(ctx: &JsValue, pose_9: &[f32; 9]) {
    let Ok(listener) = js_sys::Reflect::get(ctx, &"listener".into()) else {
        return;
    };
    if !listener.is_object() {
        return;
    }
    set_3d_audio_position(&listener, pose_9[0], pose_9[1], pose_9[2]);
    let (fx, fy, fz) = (pose_9[3] as f64, pose_9[4] as f64, pose_9[5] as f64);
    let (ux, uy, uz) = (pose_9[6] as f64, pose_9[7] as f64, pose_9[8] as f64);
    let has_fwd_x = js_sys::Reflect::get(&listener, &"forwardX".into())
        .map(|v| v.is_object())
        .unwrap_or(false);
    if has_fwd_x {
        set_audio_param_value(&listener, "forwardX", fx);
        set_audio_param_value(&listener, "forwardY", fy);
        set_audio_param_value(&listener, "forwardZ", fz);
        set_audio_param_value(&listener, "upX", ux);
        set_audio_param_value(&listener, "upY", uy);
        set_audio_param_value(&listener, "upZ", uz);
    } else if let Ok(set_ori) = js_sys::Reflect::get(&listener, &"setOrientation".into())
        .and_then(|v| v.dyn_into::<js_sys::Function>())
    {
        let args = js_sys::Array::new();
        args.push(&JsValue::from_f64(fx));
        args.push(&JsValue::from_f64(fy));
        args.push(&JsValue::from_f64(fz));
        args.push(&JsValue::from_f64(ux));
        args.push(&JsValue::from_f64(uy));
        args.push(&JsValue::from_f64(uz));
        let _ = set_ori.apply(&listener, &args);
    }
}

fn sanitize_pose_9(pose_9: &[f32]) -> Option<[f32; 9]> {
    if pose_9.len() < 9 || !pose_9[..9].iter().all(|v| v.is_finite()) {
        return None;
    }
    let f_len = (pose_9[3] * pose_9[3] + pose_9[4] * pose_9[4] + pose_9[5] * pose_9[5]).sqrt();
    let (fx, fy, fz) = if f_len > 1e-5 {
        (pose_9[3] / f_len, pose_9[4] / f_len, pose_9[5] / f_len)
    } else {
        (0.0, 0.0, -1.0)
    };
    let u_len = (pose_9[6] * pose_9[6] + pose_9[7] * pose_9[7] + pose_9[8] * pose_9[8]).sqrt();
    let (ux, uy, uz) = if u_len > 1e-5 {
        (pose_9[6] / u_len, pose_9[7] / u_len, pose_9[8] / u_len)
    } else {
        (0.0, 1.0, 0.0)
    };
    Some([pose_9[0], pose_9[1], pose_9[2], fx, fy, fz, ux, uy, uz])
}

/// Continuously synchronize the WebAudio `AudioListener` 6-DOF pose (`WP-47`).
pub(crate) fn sync_audio_listener_pose_6dof(
    pose_9: &[f32],
    enclosed_cabin: bool,
    narrator_speaking: bool,
) {
    let valid_pose = sanitize_pose_9(pose_9);
    let sup = crate::runtime::plenum_choreography::HostFiduciarySafetySupervisor::default();
    let clamped_db = sup.clamp_qac_spl_db(sup.clamped_acoustic_db, narrator_speaking);
    let duck_linear =
        compute_narrator_duck_gain_linear(narrator_speaking, clamped_db, sup.clamped_acoustic_db);
    let cabin_lp_hz = compute_cabin_lowpass_hz(enclosed_cabin);

    SHARED_AUDIO.with(|a| {
        let mut st = a.borrow_mut();
        if let Some(p) = valid_pose {
            st.last_pose_9 = p;
            st.has_6dof_pose = true;
        }
        st.enclosed_cabin = enclosed_cabin;
        st.narrator_speaking = narrator_speaking;

        if let Some(ref ctx) = st.ctx {
            if st.has_6dof_pose {
                apply_listener_6dof_to_ctx(ctx, &st.last_pose_9);
            }
            if let Some(ref cf) = st.cabin_filter {
                ramp_audio_param_smooth(ctx, cf, "frequency", cabin_lp_hz, 0.08);
            }
            if let Some(ref dg) = st.narrator_duck_gain {
                ramp_audio_param_smooth(ctx, dg, "gain", duck_linear, 0.12);
            }
        }
    });
}

pub(super) fn sync_audio_listener_pose(ctx: &JsValue, listener_pos: [f32; 3], listener_yaw: f32) {
    let live_6dof = SHARED_AUDIO.with(|a| {
        let st = a.borrow();
        st.has_6dof_pose.then_some(st.last_pose_9)
    });
    if let Some(pose) = live_6dof {
        apply_listener_6dof_to_ctx(ctx, &pose);
    } else {
        let fallback_pose = [
            listener_pos[0],
            listener_pos[1],
            listener_pos[2],
            -listener_yaw.sin(),
            0.0,
            -listener_yaw.cos(),
            0.0,
            1.0,
            0.0,
        ];
        apply_listener_6dof_to_ctx(ctx, &fallback_pose);
    }
}

pub(super) fn acquire_shared_audio_output(
    create_if_missing: bool,
) -> Result<(JsValue, JsValue), JsValue> {
    if let Some((existing_ctx, existing_bus)) = SHARED_AUDIO.with(|a| {
        let st = a.borrow();
        match (&st.ctx, &st.out_bus) {
            (Some(c), Some(b)) => Some((c.clone(), b.clone())),
            _ => None,
        }
    }) {
        if let Ok(resume) = js_sys::Reflect::get(&existing_ctx, &"resume".into())
            .and_then(|v| v.dyn_into::<js_sys::Function>())
        {
            let _ = resume.call0(&existing_ctx);
        }
        return Ok((existing_ctx, existing_bus));
    }
    if !create_if_missing {
        return Err(err("AudioContext not started"));
    }
    let window = web_sys::window().ok_or_else(|| err("No window"))?;
    let audio_ctor = js_sys::Reflect::get(&window, &"AudioContext".into())
        .ok()
        .filter(|v| v.is_function())
        .or_else(|| {
            js_sys::Reflect::get(&window, &"webkitAudioContext".into())
                .ok()
                .filter(|v| v.is_function())
        })
        .ok_or_else(|| err("Web Audio API unavailable"))?;
    let ctor_fn: js_sys::Function = audio_ctor.dyn_into()?;
    let ctx = js_sys::Reflect::construct(&ctor_fn, &js_sys::Array::new())?;
    let dest = js_sys::Reflect::get(&ctx, &"destination".into())?;

    let limiter = if let Ok(create_comp) =
        js_sys::Reflect::get(&ctx, &"createDynamicsCompressor".into())
            .and_then(|v| v.dyn_into::<js_sys::Function>())
    {
        if let Ok(comp) = create_comp.call0(&ctx) {
            set_audio_param_value(&comp, "threshold", -6.0);
            set_audio_param_value(&comp, "knee", 6.0);
            set_audio_param_value(&comp, "ratio", 12.0);
            set_audio_param_value(&comp, "attack", 0.003);
            set_audio_param_value(&comp, "release", 0.15);
            if let Ok(conn) = js_sys::Reflect::get(&comp, &"connect".into())
                .and_then(|v| v.dyn_into::<js_sys::Function>())
            {
                let _ = conn.call1(&comp, &dest);
                comp
            } else {
                dest.clone()
            }
        } else {
            dest.clone()
        }
    } else {
        dest.clone()
    };

    let (init_enclosed, init_narrator, init_has_pose, init_pose) = SHARED_AUDIO.with(|a| {
        let st = a.borrow();
        (st.enclosed_cabin, st.narrator_speaking, st.has_6dof_pose, st.last_pose_9)
    });
    let sup = crate::runtime::plenum_choreography::HostFiduciarySafetySupervisor::default();
    let clamped_db = sup.clamp_qac_spl_db(sup.clamped_acoustic_db, init_narrator);
    let init_duck = compute_narrator_duck_gain_linear(init_narrator, clamped_db, sup.clamped_acoustic_db);
    let init_lp_hz = compute_cabin_lowpass_hz(init_enclosed);

    let mut narrator_duck_opt = None;
    let duck_target = if let Ok(create_gain) = js_sys::Reflect::get(&ctx, &"createGain".into())
        .and_then(|v| v.dyn_into::<js_sys::Function>())
    {
        if let Ok(dg) = create_gain.call0(&ctx) {
            set_audio_param_value(&dg, "gain", init_duck);
            if let Ok(conn) = js_sys::Reflect::get(&dg, &"connect".into())
                .and_then(|v| v.dyn_into::<js_sys::Function>())
            {
                let _ = conn.call1(&dg, &limiter);
                narrator_duck_opt = Some(dg.clone());
                dg
            } else {
                limiter.clone()
            }
        } else {
            limiter.clone()
        }
    } else {
        limiter.clone()
    };

    let mut cabin_filter_opt = None;
    let out_bus = if let Ok(create_flt) = js_sys::Reflect::get(&ctx, &"createBiquadFilter".into())
        .and_then(|v| v.dyn_into::<js_sys::Function>())
    {
        if let Ok(cf) = create_flt.call0(&ctx) {
            let _ = js_sys::Reflect::set(&cf, &"type".into(), &"lowpass".into());
            set_audio_param_value(&cf, "frequency", init_lp_hz);
            set_audio_param_value(&cf, "Q", 0.707);
            if let Ok(conn) = js_sys::Reflect::get(&cf, &"connect".into())
                .and_then(|v| v.dyn_into::<js_sys::Function>())
            {
                let _ = conn.call1(&cf, &duck_target);
                cabin_filter_opt = Some(cf.clone());
                cf
            } else {
                duck_target
            }
        } else {
            duck_target
        }
    } else {
        duck_target
    };

    if init_has_pose {
        apply_listener_6dof_to_ctx(&ctx, &init_pose);
    }

    SHARED_AUDIO.with(|a| {
        let mut st = a.borrow_mut();
        st.ctx = Some(ctx.clone());
        st.out_bus = Some(out_bus.clone());
        st.cabin_filter = cabin_filter_opt;
        st.narrator_duck_gain = narrator_duck_opt;
        st.limiter = Some(limiter);
    });
    Ok((ctx, out_bus))
}
