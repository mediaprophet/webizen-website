//! Opt-in spatial `.qac` vocalization planner, distance attenuation, and soundscape gain laws.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::entry::SpeciesCatalogEntry;
use super::guilds::is_non_fauna_kingdom;
use std::sync::atomic::{AtomicBool, Ordering};

const QAC_REF_DISTANCE_M: f32 = 3.0;
const QAC_MAX_DISTANCE_M: f32 = 120.0;

/// Global user-gesture audio opt-in gate (default `false` — never autoplays audio).
static AUDIO_OPT_IN_GRANTED: AtomicBool = AtomicBool::new(false);

pub fn set_audio_opt_in(granted: bool) {
    AUDIO_OPT_IN_GRANTED.store(granted, Ordering::SeqCst);
}

pub fn is_audio_opt_in_granted() -> bool {
    AUDIO_OPT_IN_GRANTED.load(Ordering::SeqCst)
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpatialAudioDispatch {
    pub qac_url: String,
    pub distance_m: f32,
    pub gain: f32,
    pub attenuation_db: f32,
    pub lowpass_hz: f32,
    pub audible: bool,
    pub user_gesture_required: bool,
    pub opt_in_granted: bool,
    pub status: String,
}

/// Compute distance attenuation (`gain`, `attenuation_db`, atmospheric `lowpass_hz`)
/// using inverse-distance rolloff with smooth taper to zero at 120 m.
pub fn compute_spatial_attenuation(distance_m: f32) -> (f32, f32, f32) {
    if !distance_m.is_finite() {
        return (0.0, -96.0, 5_000.0);
    }
    let d = distance_m.max(0.0);
    if d <= QAC_REF_DISTANCE_M {
        return (1.0, 0.0, 18_000.0);
    }
    if d >= QAC_MAX_DISTANCE_M {
        return (0.0, -96.0, 5_040.0);
    }
    let inv = QAC_REF_DISTANCE_M / d;
    let span_frac =
        ((d - QAC_REF_DISTANCE_M) / (QAC_MAX_DISTANCE_M - QAC_REF_DISTANCE_M)).clamp(0.0, 1.0);
    let taper = 1.0 - span_frac * span_frac;
    let gain = (inv * taper).clamp(0.0, 1.0);
    let attenuation_db = if gain > 1e-5 {
        20.0 * gain.log10()
    } else {
        -96.0
    };
    let lowpass_hz = 18_000.0 * (1.0 - 0.72 * (d / QAC_MAX_DISTANCE_M).clamp(0.0, 1.0));
    (gain, attenuation_db, lowpass_hz)
}

fn is_valid_qac_url(qac_url: &str) -> bool {
    let u = qac_url.trim();
    if u.is_empty() || u.contains("..") || u.contains('\\') || !u.ends_with(".qac") {
        return false;
    }
    u.starts_with("/intenteco/")
        || u.starts_with("/poiesis/")
        || u.starts_with("https://raw.githubusercontent.com/intenteco/")
        || u.starts_with("https://raw.githubusercontent.com/qualia-poiesis/")
}

/// Plan an opt-in spatial `.qac` vocalization with explicit opt-in status.
/// Never permits forced/autoplay audio when `opt_in_granted` is `false`.
pub fn vocalize_species_call_with_opt_in(
    qac_url: &str,
    distance_m: f32,
    opt_in_granted: bool,
) -> SpatialAudioDispatch {
    let d = if distance_m.is_finite() {
        distance_m.max(0.0)
    } else {
        QAC_MAX_DISTANCE_M
    };
    if !is_valid_qac_url(qac_url) {
        return SpatialAudioDispatch {
            qac_url: qac_url.to_string(),
            distance_m: d,
            gain: 0.0,
            attenuation_db: -96.0,
            lowpass_hz: 5_040.0,
            audible: false,
            user_gesture_required: true,
            opt_in_granted,
            status: "Refused invalid .qac sidecar URL".into(),
        };
    }
    let (gain, attenuation_db, lowpass_hz) = compute_spatial_attenuation(d);
    if !opt_in_granted {
        return SpatialAudioDispatch {
            qac_url: qac_url.to_string(),
            distance_m: d,
            gain: 0.0,
            attenuation_db,
            lowpass_hz,
            audible: false,
            user_gesture_required: true,
            opt_in_granted: false,
            status: "User-gesture audio opt-in required before playing .qac call".into(),
        };
    }
    let audible = gain > 0.001;
    let status = if audible {
        format!(
            "Opt-in spatial .qac call ready at {d:.1} m (gain {gain:.3}, {attenuation_db:.1} dB, LPF {lowpass_hz:.0} Hz)"
        )
    } else {
        format!("Caller beyond hearing horizon ({d:.1} m >= {QAC_MAX_DISTANCE_M:.0} m)")
    };
    SpatialAudioDispatch {
        qac_url: qac_url.to_string(),
        distance_m: d,
        gain,
        attenuation_db,
        lowpass_hz,
        audible,
        user_gesture_required: true,
        opt_in_granted: true,
        status,
    }
}

/// Opt-in spatial `.qac` vocalization trigger helper (`vocalize_species_call(qac_url, distance_m)`).
/// Enforces user-gesture opt-in (`is_audio_opt_in_granted()`) and applies distance attenuation.
pub fn vocalize_species_call(qac_url: &str, distance_m: f32) -> SpatialAudioDispatch {
    let dispatch = vocalize_species_call_with_opt_in(qac_url, distance_m, is_audio_opt_in_granted());
    #[cfg(target_arch = "wasm32")]
    if dispatch.audible {
        let url = dispatch.qac_url.clone();
        let gain = dispatch.gain;
        let lowpass_hz = dispatch.lowpass_hz;
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(e) = super::qac_wasm::play_qac_spatial_wasm(&url, gain, lowpass_hz, None).await
            {
                web_sys::console::warn_1(&e);
            }
        });
    }
    dispatch
}

/// Opt-in 3D HRTF spatial `.qac` vocalization at known world positions (`caller_pos`, `listener_pos`, `listener_yaw`).
pub fn vocalize_species_call_at(
    qac_url: &str,
    caller_pos: [f32; 3],
    listener_pos: [f32; 3],
    listener_yaw: f32,
) -> SpatialAudioDispatch {
    let dx = caller_pos[0] - listener_pos[0];
    let dy = caller_pos[1] - listener_pos[1];
    let dz = caller_pos[2] - listener_pos[2];
    let dist_m = (dx * dx + dy * dy + dz * dz).sqrt();
    let dispatch = vocalize_species_call_with_opt_in(qac_url, dist_m, is_audio_opt_in_granted());
    #[cfg(target_arch = "wasm32")]
    if dispatch.audible && dist_m < 95.0 {
        let url = dispatch.qac_url.clone();
        let gain = dispatch.gain;
        let lowpass_hz = dispatch.lowpass_hz;
        let pose = (caller_pos, listener_pos, listener_yaw);
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(e) =
                super::qac_wasm::play_qac_spatial_wasm(&url, gain, lowpass_hz, Some(pose)).await
            {
                web_sys::console::warn_1(&e);
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = listener_yaw;
    dispatch
}

/// Pure-Rust environmental soundscape gain law (`AUD-03`).
pub fn compute_bush_soundscape_gains(
    in_local_enu: bool,
    altitude_m: f64,
    river_distance_m: f64,
    base_gain: f64,
) -> (f64, f64, f64) {
    if !in_local_enu || !altitude_m.is_finite() || altitude_m >= 1_800.0 || base_gain <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let alt = altitude_m.max(0.0);
    let alt_t = ((alt - 250.0) / (1_800.0 - 250.0)).clamp(0.0, 1.0);
    let alt_smooth = 1.0 - alt_t * alt_t * (3.0 - 2.0 * alt_t);
    let master = (base_gain * alt_smooth).clamp(0.0, 0.25);

    let rdist = if river_distance_m.is_finite() {
        river_distance_m.abs()
    } else {
        250.0
    };
    let creek_dist_att = if rdist >= 180.0 {
        0.0
    } else {
        let inv = 1.0 / (1.0 + (rdist / 22.0).powi(2));
        let edge_t = ((rdist - 90.0) / 90.0).clamp(0.0, 1.0);
        inv * (1.0 - edge_t * edge_t)
    };
    let creek_alt_t = ((alt - 35.0) / 145.0).clamp(0.0, 1.0);
    let creek_layer = (creek_dist_att * (1.0 - creek_alt_t)).clamp(0.0, 1.0);
    let wind_layer = (0.75 + 0.25 * (alt / 180.0).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    (master, creek_layer, wind_layer)
}

/// Cabin enclosure low-pass cutoff (`1,150 Hz` inside enclosed vehicle / Star Taxi cabin,
/// `20,000 Hz` transparent outdoors, `WP-47`).
pub fn compute_cabin_lowpass_hz(enclosed_cabin: bool) -> f64 {
    if enclosed_cabin {
        1_150.0
    } else {
        20_000.0
    }
}

/// Narrator ducking linear gain (`-12.0 dB = 0.25118864` when `narrator_speaking == true`).
pub fn compute_narrator_duck_gain_linear(
    narrator_speaking: bool,
    clamped_spl_db: f64,
    ceiling_spl_db: f64,
) -> f64 {
    if !narrator_speaking {
        return 1.0;
    }
    let delta_db = (clamped_spl_db - ceiling_spl_db).min(-12.0);
    10.0_f64.powf(delta_db / 20.0).clamp(0.0, 1.0)
}

/// Bounding-sphere specimen standoff distance $d = \max(3.8, 1.25 R / \sin(22.5^\circ))$ (`WP-42`).
pub fn compute_species_framing_standoff_m(entry: &SpeciesCatalogEntry) -> (f32, f32, f32) {
    let slug_low = entry.slug.to_ascii_lowercase();
    let sci_low = entry.scientific_name.to_ascii_lowercase();
    let (r_m, agl_m) = if is_non_fauna_kingdom(&entry.kingdom) {
        let is_tall_tree = slug_low.starts_with("eucalyptus-")
            || slug_low.starts_with("casuarina-")
            || slug_low.starts_with("corymbia-")
            || slug_low.starts_with("angophora-")
            || slug_low.starts_with("araucaria-")
            || sci_low.starts_with("eucalyptus ")
            || sci_low.starts_with("casuarina ")
            || sci_low.starts_with("corymbia ");
        let is_groundcover = slug_low.starts_with("taraxacum-")
            || slug_low.starts_with("hypochaeris-")
            || slug_low.starts_with("lolium-")
            || slug_low.starts_with("plantago-")
            || slug_low.starts_with("trifolium-")
            || slug_low.starts_with("themeda-")
            || slug_low.starts_with("lomandra-")
            || slug_low.starts_with("poa-")
            || slug_low.starts_with("microlaena-")
            || slug_low.starts_with("viola-")
            || slug_low.starts_with("omphalotus-")
            || slug_low.starts_with("mycena-")
            || slug_low.starts_with("xanthoparmelia-")
            || slug_low.starts_with("sphagnum-");
        if is_tall_tree {
            (5.5_f32, 4.2_f32)
        } else if is_groundcover {
            (1.28_f32, 0.65_f32)
        } else {
            (3.0_f32, 2.1_f32)
        }
    } else {
        (1.38_f32, 0.95_f32)
    };
    let sin_half_fov = 22.5_f32.to_radians().sin();
    let standoff_m = (1.25_f32 * r_m / sin_half_fov).max(3.8_f32);
    (r_m, standoff_m, agl_m)
}
