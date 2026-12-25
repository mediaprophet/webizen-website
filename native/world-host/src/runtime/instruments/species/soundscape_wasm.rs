//! WASM procedural bush soundscape (creek & canopy breeze) with altitude/distance modulation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::audio_wasm::{
    acquire_shared_audio_output, ramp_audio_param_smooth, set_audio_param_value, SHARED_AUDIO,
};
use super::fauna_fsm::splitmix64_hash;
use super::vocalization::{compute_bush_soundscape_gains, set_audio_opt_in};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

fn stop_ambient_nodes() {
    SHARED_AUDIO.with(|a| {
        let mut st = a.borrow_mut();
        for src in st.ambient_sources.drain(..) {
            if let Ok(stop_fn) = js_sys::Reflect::get(&src, &"stop".into())
                .and_then(|v| v.dyn_into::<js_sys::Function>())
            {
                let _ = stop_fn.call0(&src);
            }
            if let Ok(disc_fn) = js_sys::Reflect::get(&src, &"disconnect".into())
                .and_then(|v| v.dyn_into::<js_sys::Function>())
            {
                let _ = disc_fn.call0(&src);
            }
        }
        if let Some(osc) = st.lfo_osc.take() {
            if let Ok(stop_fn) = js_sys::Reflect::get(&osc, &"stop".into())
                .and_then(|v| v.dyn_into::<js_sys::Function>())
            {
                let _ = stop_fn.call0(&osc);
            }
        }
        for gain_opt in [st.creek_gain.take(), st.wind_gain.take(), st.ambient_gain.take()] {
            if let Some(gain) = gain_opt {
                if let Ok(disc_fn) = js_sys::Reflect::get(&gain, &"disconnect".into())
                    .and_then(|v| v.dyn_into::<js_sys::Function>())
                {
                    let _ = disc_fn.call0(&gain);
                }
            }
        }
        if let Some(ref ctx) = st.ctx {
            if let Ok(suspend_fn) = js_sys::Reflect::get(ctx, &"suspend".into())
                .and_then(|v| v.dyn_into::<js_sys::Function>())
            {
                let _ = suspend_fn.call0(ctx);
            }
        }
    });
}

fn ramp_gain_node_smooth(ctx: &JsValue, gain_node: &JsValue, target_val: f64) {
    ramp_audio_param_smooth(ctx, gain_node, "gain", target_val, 0.18);
}

pub(super) fn modulate_bush_soundscape_wasm(
    in_local_enu: bool,
    altitude_m: f64,
    river_distance_m: f64,
) {
    SHARED_AUDIO.with(|a| {
        let st = a.borrow();
        let (Some(ref ctx), Some(ref master_node)) = (&st.ctx, &st.ambient_gain) else {
            return;
        };
        let (master_val, creek_val, wind_val) = compute_bush_soundscape_gains(
            in_local_enu,
            altitude_m,
            river_distance_m,
            st.base_ambient_gain,
        );
        ramp_gain_node_smooth(ctx, master_node, master_val);
        if let Some(ref cg) = st.creek_gain {
            ramp_gain_node_smooth(ctx, cg, creek_val);
        }
        if let Some(ref wg) = st.wind_gain {
            ramp_gain_node_smooth(ctx, wg, wind_val);
        }
    });
}

fn start_procedural_bush_soundscape(reduced_motion: bool) -> Result<(), JsValue> {
    stop_ambient_nodes();
    let (ctx, out_bus) = acquire_shared_audio_output(true)?;
    let sample_rate = js_sys::Reflect::get(&ctx, &"sampleRate".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(44_100.0)
        .clamp(8_000.0, 96_000.0);
    let len = (sample_rate * 3.0) as usize;
    let create_buf: js_sys::Function =
        js_sys::Reflect::get(&ctx, &"createBuffer".into())?.dyn_into()?;
    let buf = create_buf.call3(
        &ctx,
        &JsValue::from_f64(1.0),
        &JsValue::from_f64(len as f64),
        &JsValue::from_f64(sample_rate),
    )?;
    let get_channel: js_sys::Function =
        js_sys::Reflect::get(&buf, &"getChannelData".into())?.dyn_into()?;
    let ch_val = get_channel.call1(&buf, &JsValue::from_f64(0.0))?;
    let f32_arr: js_sys::Float32Array = ch_val.dyn_into()?;

    let mut pcm = vec![0.0_f32; len];
    let mut rng = 0x51a7_9921_u64;
    let mut acc = 0.0_f64;
    for sample in pcm.iter_mut() {
        rng = splitmix64_hash(rng);
        let white = ((rng >> 11) as f64 / ((1u64 << 53) as f64)) * 2.0 - 1.0;
        acc = (acc * 0.96 + white * 0.04).clamp(-1.0, 1.0);
        *sample = acc as f32;
    }
    let fade = (sample_rate * 0.08) as usize;
    for i in 0..fade.min(len / 4) {
        let w = i as f32 / fade as f32;
        pcm[i] *= w;
        pcm[len - 1 - i] *= w;
    }
    f32_arr.copy_from(&pcm);

    let create_gain: js_sys::Function =
        js_sys::Reflect::get(&ctx, &"createGain".into())?.dyn_into()?;
    let master_gain = create_gain.call0(&ctx)?;
    let base_gain = if reduced_motion { 0.04 } else { 0.06 };
    let in_local_enu = crate::runtime::locomotion::current_regime()
        == crate::runtime::ocs_frames::ScaleRegime::LocalEnu;
    let initial_master = if in_local_enu { base_gain } else { 0.0 };
    set_audio_param_value(&master_gain, "gain", initial_master);
    js_sys::Reflect::get(&master_gain, &"connect".into())?
        .dyn_into::<js_sys::Function>()?
        .call1(&master_gain, &out_bus)?;

    let create_src: js_sys::Function =
        js_sys::Reflect::get(&ctx, &"createBufferSource".into())?.dyn_into()?;
    let create_filter: js_sys::Function =
        js_sys::Reflect::get(&ctx, &"createBiquadFilter".into())?.dyn_into()?;

    let creek_src = create_src.call0(&ctx)?;
    js_sys::Reflect::set(&creek_src, &"buffer".into(), &buf)?;
    js_sys::Reflect::set(&creek_src, &"loop".into(), &JsValue::TRUE)?;
    let creek_flt = create_filter.call0(&ctx)?;
    js_sys::Reflect::set(&creek_flt, &"type".into(), &"lowpass".into())?;
    set_audio_param_value(&creek_flt, "frequency", 420.0);
    let creek_gain = create_gain.call0(&ctx)?;
    set_audio_param_value(&creek_gain, "gain", if in_local_enu { 0.75 } else { 0.0 });
    js_sys::Reflect::get(&creek_src, &"connect".into())?
        .dyn_into::<js_sys::Function>()?
        .call1(&creek_src, &creek_flt)?;
    js_sys::Reflect::get(&creek_flt, &"connect".into())?
        .dyn_into::<js_sys::Function>()?
        .call1(&creek_flt, &creek_gain)?;
    js_sys::Reflect::get(&creek_gain, &"connect".into())?
        .dyn_into::<js_sys::Function>()?
        .call1(&creek_gain, &master_gain)?;
    js_sys::Reflect::get(&creek_src, &"start".into())?
        .dyn_into::<js_sys::Function>()?
        .call0(&creek_src)?;

    let wind_src = create_src.call0(&ctx)?;
    js_sys::Reflect::set(&wind_src, &"buffer".into(), &buf)?;
    js_sys::Reflect::set(&wind_src, &"loop".into(), &JsValue::TRUE)?;
    let wind_flt = create_filter.call0(&ctx)?;
    js_sys::Reflect::set(&wind_flt, &"type".into(), &"bandpass".into())?;
    let wind_freq = js_sys::Reflect::get(&wind_flt, &"frequency".into())?;
    js_sys::Reflect::set(&wind_freq, &"value".into(), &JsValue::from_f64(260.0))?;
    set_audio_param_value(&wind_flt, "Q", 1.4);
    let wind_gain = create_gain.call0(&ctx)?;
    set_audio_param_value(&wind_gain, "gain", if in_local_enu { 0.85 } else { 0.0 });
    js_sys::Reflect::get(&wind_src, &"connect".into())?
        .dyn_into::<js_sys::Function>()?
        .call1(&wind_src, &wind_flt)?;
    js_sys::Reflect::get(&wind_flt, &"connect".into())?
        .dyn_into::<js_sys::Function>()?
        .call1(&wind_flt, &wind_gain)?;
    js_sys::Reflect::get(&wind_gain, &"connect".into())?
        .dyn_into::<js_sys::Function>()?
        .call1(&wind_gain, &master_gain)?;
    js_sys::Reflect::get(&wind_src, &"start".into())?
        .dyn_into::<js_sys::Function>()?
        .call0(&wind_src)?;

    let mut lfo_osc_opt = None;
    if !reduced_motion {
        if let Ok(create_osc) = js_sys::Reflect::get(&ctx, &"createOscillator".into())
            .and_then(|v| v.dyn_into::<js_sys::Function>())
        {
            if let Ok(osc) = create_osc.call0(&ctx) {
                set_audio_param_value(&osc, "frequency", 0.08);
                let lfo_gain = create_gain.call0(&ctx)?;
                set_audio_param_value(&lfo_gain, "gain", 85.0);
                let _ = js_sys::Reflect::get(&osc, &"connect".into())?
                    .dyn_into::<js_sys::Function>()?
                    .call1(&osc, &lfo_gain);
                let _ = js_sys::Reflect::get(&lfo_gain, &"connect".into())?
                    .dyn_into::<js_sys::Function>()?
                    .call1(&lfo_gain, &wind_freq);
                let _ = js_sys::Reflect::get(&osc, &"start".into())?
                    .dyn_into::<js_sys::Function>()?
                    .call0(&osc);
                lfo_osc_opt = Some(osc);
            }
        }
    }

    SHARED_AUDIO.with(|a| {
        let mut st = a.borrow_mut();
        st.ambient_gain = Some(master_gain);
        st.creek_gain = Some(creek_gain);
        st.wind_gain = Some(wind_gain);
        st.base_ambient_gain = base_gain;
        st.ambient_sources = vec![creek_src, wind_src];
        st.lfo_osc = lfo_osc_opt;
    });
    Ok(())
}

/// Toggle opt-in bush soundscape (`Muted` by default; activates only on explicit user gesture).
pub(crate) fn set_bush_soundscape(enabled: bool, reduced_motion: bool) -> bool {
    set_audio_opt_in(enabled);
    if enabled {
        if let Err(e) = start_procedural_bush_soundscape(reduced_motion) {
            web_sys::console::warn_1(&e);
            set_audio_opt_in(false);
            stop_ambient_nodes();
            return false;
        }
        true
    } else {
        stop_ambient_nodes();
        false
    }
}
