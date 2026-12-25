//! WASM `.qac` audio decoding, LRU cache, and 3D HRTF spatial playback.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::audio_wasm::{
    acquire_shared_audio_output, set_3d_audio_position, set_audio_param_value,
    sync_audio_listener_pose, SHARED_AUDIO,
};
use crate::runtime::{bytes, err};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

const MAX_QAC_LRU_BUFFERS: usize = 24;
const ACOUSTIC_SPL_CAP_LINEAR: f64 = 0.501187; // -6.0 dBFS peak headroom

fn lookup_cached_qac_buffer(qac_url: &str) -> Option<JsValue> {
    SHARED_AUDIO.with(|a| {
        let mut st = a.borrow_mut();
        if let Some(idx) = st.qac_cache.iter().position(|(k, _)| k == qac_url) {
            let entry = st.qac_cache.remove(idx);
            let buf = entry.1.clone();
            st.qac_cache.push(entry);
            Some(buf)
        } else {
            None
        }
    })
}

fn store_cached_qac_buffer(qac_url: &str, buf: &JsValue) {
    SHARED_AUDIO.with(|a| {
        let mut st = a.borrow_mut();
        st.qac_cache.retain(|(k, _)| k != qac_url);
        if st.qac_cache.len() >= MAX_QAC_LRU_BUFFERS {
            st.qac_cache.remove(0);
        }
        st.qac_cache.push((qac_url.to_string(), buf.clone()));
    });
}

async fn get_or_decode_qac_audio_buffer(ctx: &JsValue, qac_url: &str) -> Result<JsValue, JsValue> {
    if let Some(cached) = lookup_cached_qac_buffer(qac_url) {
        return Ok(cached);
    }
    let raw = bytes(qac_url, 16 * 1024 * 1024).await?;
    let mut reader = qualia_core_db::QualiaPortal::new_qac_reader();
    let meta_js = reader.load_qac(&raw, 0)?;
    let sr_hz = reader.qac_sample_rate_hz();
    let sample_rate = (if sr_hz > 0 { sr_hz as f64 } else { 44_100.0 }).clamp(8_000.0, 192_000.0);
    let record_count = js_sys::Reflect::get(&meta_js, &"record_count".into())
        .ok()
        .and_then(|v| {
            v.as_f64()
                .map(|n| n as u64)
                .or_else(|| v.as_string().and_then(|s| s.parse::<u64>().ok()))
        })
        .unwrap_or(48_000 * 12)
        .min(48_000 * 12) as u32;
    if record_count == 0 {
        return Err(err("QAC call contains zero audio records"));
    }
    let samples = reader.qac_samples_f32("0", record_count, 0)?;
    if samples.is_empty() {
        return Err(err("QAC call yielded empty PCM f32 slice"));
    }

    let create_buf: js_sys::Function =
        js_sys::Reflect::get(ctx, &"createBuffer".into())?.dyn_into()?;
    let buf = create_buf.call3(
        ctx,
        &JsValue::from_f64(1.0),
        &JsValue::from_f64(samples.len() as f64),
        &JsValue::from_f64(sample_rate),
    )?;
    if let Ok(copy_to_ch) = js_sys::Reflect::get(&buf, &"copyToChannel".into())
        .and_then(|v| v.dyn_into::<js_sys::Function>())
    {
        let view = unsafe { js_sys::Float32Array::view(&samples) };
        let _ = copy_to_ch.call2(&buf, &view, &JsValue::from_f64(0.0));
    } else {
        let get_channel: js_sys::Function =
            js_sys::Reflect::get(&buf, &"getChannelData".into())?.dyn_into()?;
        let ch_val = get_channel.call1(&buf, &JsValue::from_f64(0.0))?;
        let f32_arr: js_sys::Float32Array = ch_val.dyn_into()?;
        f32_arr.copy_from(&samples);
    }
    store_cached_qac_buffer(qac_url, &buf);
    Ok(buf)
}

pub(super) async fn play_qac_spatial_wasm(
    qac_url: &str,
    gain: f32,
    lowpass_hz: f32,
    spatial_pose: Option<([f32; 3], [f32; 3], f32)>,
) -> Result<(), JsValue> {
    let (ctx, out_bus) = acquire_shared_audio_output(true)?;
    let buf = get_or_decode_qac_audio_buffer(&ctx, qac_url).await?;

    let create_src: js_sys::Function =
        js_sys::Reflect::get(&ctx, &"createBufferSource".into())?.dyn_into()?;
    let src = create_src.call0(&ctx)?;
    js_sys::Reflect::set(&src, &"buffer".into(), &buf)?;

    let create_filter: js_sys::Function =
        js_sys::Reflect::get(&ctx, &"createBiquadFilter".into())?.dyn_into()?;
    let filter = create_filter.call0(&ctx)?;
    js_sys::Reflect::set(&filter, &"type".into(), &"lowpass".into())?;
    set_audio_param_value(&filter, "frequency", lowpass_hz as f64);

    let create_gain: js_sys::Function =
        js_sys::Reflect::get(&ctx, &"createGain".into())?.dyn_into()?;
    let gain_node = create_gain.call0(&ctx)?;

    js_sys::Reflect::get(&src, &"connect".into())?
        .dyn_into::<js_sys::Function>()?
        .call1(&src, &filter)?;

    let mut routed_3d = false;
    if let Some((caller_pos, listener_pos, listener_yaw)) = spatial_pose {
        sync_audio_listener_pose(&ctx, listener_pos, listener_yaw);
        if let Ok(create_panner) = js_sys::Reflect::get(&ctx, &"createPanner".into())
            .and_then(|v| v.dyn_into::<js_sys::Function>())
        {
            if let Ok(panner) = create_panner.call0(&ctx) {
                let _ = js_sys::Reflect::set(&panner, &"panningModel".into(), &"HRTF".into());
                let _ = js_sys::Reflect::set(&panner, &"distanceModel".into(), &"inverse".into());
                let _ = js_sys::Reflect::set(&panner, &"refDistance".into(), &JsValue::from_f64(4.0));
                let _ = js_sys::Reflect::set(&panner, &"maxDistance".into(), &JsValue::from_f64(95.0));
                let _ = js_sys::Reflect::set(&panner, &"rolloffFactor".into(), &JsValue::from_f64(1.0));
                set_3d_audio_position(&panner, caller_pos[0], caller_pos[1], caller_pos[2]);

                let dx = caller_pos[0] - listener_pos[0];
                let dy = caller_pos[1] - listener_pos[1];
                let dz = caller_pos[2] - listener_pos[2];
                let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                let horizon_t = ((dist - 4.0) / (95.0 - 4.0)).clamp(0.0, 1.0);
                let horizon_taper = (1.0 - horizon_t * horizon_t) as f64;
                set_audio_param_value(&gain_node, "gain", ACOUSTIC_SPL_CAP_LINEAR * horizon_taper);

                js_sys::Reflect::get(&filter, &"connect".into())?
                    .dyn_into::<js_sys::Function>()?
                    .call1(&filter, &panner)?;
                js_sys::Reflect::get(&panner, &"connect".into())?
                    .dyn_into::<js_sys::Function>()?
                    .call1(&panner, &gain_node)?;
                routed_3d = true;
            }
        }
    }

    if !routed_3d {
        set_audio_param_value(
            &gain_node,
            "gain",
            (gain as f64 * ACOUSTIC_SPL_CAP_LINEAR).clamp(0.0, ACOUSTIC_SPL_CAP_LINEAR),
        );
        js_sys::Reflect::get(&filter, &"connect".into())?
            .dyn_into::<js_sys::Function>()?
            .call1(&filter, &gain_node)?;
    }

    js_sys::Reflect::get(&gain_node, &"connect".into())?
        .dyn_into::<js_sys::Function>()?
        .call1(&gain_node, &out_bus)?;

    let start_fn: js_sys::Function = js_sys::Reflect::get(&src, &"start".into())?.dyn_into()?;
    start_fn.call0(&src)?;
    Ok(())
}
