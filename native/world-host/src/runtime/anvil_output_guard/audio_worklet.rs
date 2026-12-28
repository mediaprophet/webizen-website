// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Opt-in, muted-by-default `qualia-audio` WebAudio `AudioWorklet` engine (`REQ-SIM-04`).
//! Couples `SpatialListener::from_pga_motor_blades`, `FlutterQacSynthesizer`, and
//! spatial `.qac` water/fauna `SpatialEmitter` voices to `/world/audio-worklet.js`.

use qualia_audio::aero_acoustics::{
    CohortFlutterFrame, FlutterQacSynthesizer, DEFAULT_RADIATION_EFFICIENCY,
    DEFAULT_SERENE_CEILING_LINEAR, FLUTTER_ENERGY_COHORT_SLOTS,
};
use qualia_audio::{mix_spatial_voice_into, DistanceModel, SpatialEmitter, SpatialListener};
use serde::{Deserialize, Serialize};

pub const AUDIO_WORKLET_QUANTUM_FRAMES: usize = 128;
pub const DEFAULT_AUDIO_SAMPLE_RATE_HZ: f32 = 48_000.0;
pub const AUDIO_WORKLET_SCRIPT_URL: &str = "/world/audio-worklet.js";

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioWorkletBlockReceipt {
    pub muted: bool,
    pub worklet_mounted: bool,
    pub sample_rate_hz: f32,
    pub rms: f32,
    pub peak: f32,
    pub aeolian_freq_hz: f32,
    pub rustle_center_hz: f32,
    pub limiter_active: bool,
    pub blocks_rendered: u64,
}

/// Pure-Rust `qualia-audio` spatial + aero-acoustic synthesizer driving `/world/audio-worklet.js`.
pub struct QualiaAudioWorkletEngine {
    muted: bool,
    worklet_mounted: bool,
    sample_rate_hz: f32,
    master_gain: f32,
    listener: SpatialListener,
    canopy_emitter: SpatialEmitter,
    water_emitter: SpatialEmitter,
    fauna_emitter: Option<SpatialEmitter>,
    flutter_synth: FlutterQacSynthesizer,
    flutter_frame: CohortFlutterFrame,
    water_phase: f32,
    fauna_phase: f32,
    fauna_freq_hz: f32,
    fauna_gain: f32,
    blocks_rendered: u64,
    last_receipt: AudioWorkletBlockReceipt,
}

impl Default for QualiaAudioWorkletEngine {
    fn default() -> Self { Self::new(DEFAULT_AUDIO_SAMPLE_RATE_HZ) }
}

impl QualiaAudioWorkletEngine {
    #[must_use]
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            sample_rate_hz
        } else {
            DEFAULT_AUDIO_SAMPLE_RATE_HZ
        };
        let flutter_synth = FlutterQacSynthesizer::new(sr, 0x5745_4249_5A45_4E01)
            .expect("valid sample rate for FlutterQacSynthesizer");
        let mut canopy_emitter = SpatialEmitter::default();
        canopy_emitter.position = [0.0, 9.0, -6.0];
        canopy_emitter.distance_model = DistanceModel::Inverse { ref_distance: 4.0, max_distance: 140.0, rolloff_factor: 0.65 };
        let mut water_emitter = SpatialEmitter::default();
        water_emitter.position = [18.0, 0.9, -12.0];
        water_emitter.distance_model = DistanceModel::Inverse { ref_distance: 3.0, max_distance: 180.0, rolloff_factor: 0.85 };
        let mut flutter_frame = CohortFlutterFrame::default();
        flutter_frame.wind_speed_m_s = 2.4;
        flutter_frame.moisture_turgor_ratio = 0.62;
        flutter_frame.damping_loss_factor = 0.045;
        flutter_frame.radiation_efficiency = DEFAULT_RADIATION_EFFICIENCY;
        Self {
            muted: true, worklet_mounted: false, sample_rate_hz: sr, master_gain: 0.65,
            listener: SpatialListener::default(), canopy_emitter, water_emitter,
            fauna_emitter: None, flutter_synth, flutter_frame,
            water_phase: 0.0, fauna_phase: 0.0, fauna_freq_hz: 1_850.0, fauna_gain: 0.0,
            blocks_rendered: 0,
            last_receipt: AudioWorkletBlockReceipt { muted: true, sample_rate_hz: sr, ..AudioWorkletBlockReceipt::default() },
        }
    }

    #[must_use] pub const fn is_muted(&self) -> bool { self.muted }
    #[must_use] pub const fn is_worklet_mounted(&self) -> bool { self.worklet_mounted }
    #[must_use] pub const fn listener(&self) -> &SpatialListener { &self.listener }
    #[must_use] pub const fn last_receipt(&self) -> AudioWorkletBlockReceipt { self.last_receipt }

    pub fn set_muted(&mut self, muted: bool) { self.muted = muted; self.last_receipt.muted = muted; }
    pub fn set_worklet_mounted(&mut self, mounted: bool) { self.worklet_mounted = mounted; self.last_receipt.worklet_mounted = mounted; }
    pub fn set_master_gain(&mut self, gain: f32) { if gain.is_finite() { self.master_gain = gain.clamp(0.0, 1.0); } }

    /// Update 3D [`SpatialListener`] via `SpatialListener::from_pga_motor_blades`.
    pub fn update_listener_from_camera(&mut self, position: [f32; 3], yaw_rad: f32, velocity: [f32; 3]) {
        if !position.iter().all(|v| v.is_finite()) || !yaw_rad.is_finite() || !velocity.iter().all(|v| v.is_finite()) {
            return;
        }
        let (sy, cy) = (yaw_rad * 0.5).sin_cos();
        let r = [cy, 0.0, sy, 0.0];
        let (hx, hy, hz) = (0.5 * position[0], 0.5 * position[1], 0.5 * position[2]);
        // Exact dual-quaternion `qd = [0, hx, hy, hz] * qr` (`qr = [cy, 0, -sy, 0]`) -> `d = [qd0, -qd3, -qd2, -qd1]`.
        let d = [hy * sy, -(hz * cy - hx * sy), -(hy * cy), -(hx * cy + hz * sy)];
        self.listener = SpatialListener::from_pga_motor_blades(r, d, velocity);
        self.canopy_emitter.position = [position[0], position[1] + 7.5, position[2] - 4.0];
    }

    pub fn update_wind_flutter(
        &mut self,
        wind_speed_m_s: f32,
        moisture_turgor: f32,
        cohort_energy_j: Option<[f32; FLUTTER_ENERGY_COHORT_SLOTS]>,
    ) {
        let u = if wind_speed_m_s.is_finite() { wind_speed_m_s.clamp(0.0, 40.0) } else { 0.0 };
        let m = if moisture_turgor.is_finite() { moisture_turgor.clamp(0.0, 1.0) } else { 0.5 };
        self.flutter_frame.wind_speed_m_s = u;
        self.flutter_frame.moisture_turgor_ratio = m;
        self.flutter_frame.cohort_energy_j = cohort_energy_j.unwrap_or_else(|| [(0.0025 * u * u).clamp(0.0, 4.0); FLUTTER_ENERGY_COHORT_SLOTS]);
    }

    pub fn set_water_anchor(&mut self, position: [f32; 3]) {
        if position.iter().all(|v| v.is_finite()) { self.water_emitter.position = position; }
    }

    pub fn set_fauna_cue(&mut self, position: Option<[f32; 3]>, fundamental_hz: f32, gain: f32) {
        match position {
            Some(pos) if pos.iter().all(|v| v.is_finite()) => {
                let mut em = SpatialEmitter::default();
                em.position = pos;
                em.distance_model = DistanceModel::Inverse { ref_distance: 2.0, max_distance: 120.0, rolloff_factor: 1.0 };
                self.fauna_emitter = Some(em);
                if fundamental_hz.is_finite() { self.fauna_freq_hz = fundamental_hz.clamp(120.0, 8_000.0); }
                if gain.is_finite() { self.fauna_gain = gain.clamp(0.0, 0.5); }
            }
            _ => { self.fauna_emitter = None; self.fauna_gain = 0.0; }
        }
    }

    /// Render one planar stereo quantum (`<= 128` frames). Zero DSP work when muted.
    pub fn render_stereo_block(&mut self, out_left: &mut [f32], out_right: &mut [f32]) -> AudioWorkletBlockReceipt {
        let frames = out_left.len().min(out_right.len()).min(AUDIO_WORKLET_QUANTUM_FRAMES);
        out_left[..frames].fill(0.0);
        out_right[..frames].fill(0.0);
        if self.muted || frames == 0 || self.master_gain <= 0.0 {
            self.last_receipt = AudioWorkletBlockReceipt {
                muted: self.muted, worklet_mounted: self.worklet_mounted, sample_rate_hz: self.sample_rate_hz,
                blocks_rendered: self.blocks_rendered, ..AudioWorkletBlockReceipt::default()
            };
            return self.last_receipt;
        }
        let mut flutter_mono = [0.0f32; AUDIO_WORKLET_QUANTUM_FRAMES];
        let stats = self.flutter_synth.render_block(&self.flutter_frame, &mut flutter_mono[..frames]).unwrap_or_default();
        let mut stereo = [[0.0f32; 2]; AUDIO_WORKLET_QUANTUM_FRAMES];

        let canopy_p = self.canopy_emitter.evaluate_spatial(&self.listener);
        mix_spatial_voice_into(&flutter_mono[..frames], &canopy_p, &mut stereo[..frames]);

        let water_p = self.water_emitter.evaluate_spatial(&self.listener);
        if water_p.gain_left + water_p.gain_right > 1.0e-4 {
            let mut water_mono = [0.0f32; AUDIO_WORKLET_QUANTUM_FRAMES];
            let dt = 1.0 / self.sample_rate_hz;
            for s in &mut water_mono[..frames] {
                self.water_phase = (self.water_phase + dt * 210.0) % 1.0;
                *s = (0.06 * (self.water_phase * core::f32::consts::TAU).sin()
                    + 0.04 * (self.water_phase * core::f32::consts::TAU * 2.73).sin()) * 0.35;
            }
            mix_spatial_voice_into(&water_mono[..frames], &water_p, &mut stereo[..frames]);
        }
        if let Some(ref fauna_em) = self.fauna_emitter {
            if self.fauna_gain > 1.0e-4 {
                let fp = fauna_em.evaluate_spatial(&self.listener);
                let mut fauna_mono = [0.0f32; AUDIO_WORKLET_QUANTUM_FRAMES];
                let step = (self.fauna_freq_hz * fp.pitch_multiplier) / self.sample_rate_hz;
                for s in &mut fauna_mono[..frames] {
                    self.fauna_phase = (self.fauna_phase + step) % 1.0;
                    *s = (self.fauna_phase * core::f32::consts::TAU).sin() * self.fauna_gain;
                }
                mix_spatial_voice_into(&fauna_mono[..frames], &fp, &mut stereo[..frames]);
            }
        }
        let (mut sum_sq, mut peak, mut limiter_active) = (0.0f64, 0.0f32, stats.limiter_active);
        for i in 0..frames {
            let (mut l, mut r) = (stereo[i][0] * self.master_gain, stereo[i][1] * self.master_gain);
            if l.abs() > DEFAULT_SERENE_CEILING_LINEAR || r.abs() > DEFAULT_SERENE_CEILING_LINEAR {
                limiter_active = true;
                l = DEFAULT_SERENE_CEILING_LINEAR * (l / DEFAULT_SERENE_CEILING_LINEAR).tanh();
                r = DEFAULT_SERENE_CEILING_LINEAR * (r / DEFAULT_SERENE_CEILING_LINEAR).tanh();
            }
            out_left[i] = l;
            out_right[i] = r;
            peak = peak.max(l.abs()).max(r.abs());
            sum_sq += 0.5 * (f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r));
        }
        self.blocks_rendered = self.blocks_rendered.saturating_add(1);
        self.last_receipt = AudioWorkletBlockReceipt {
            muted: false, worklet_mounted: self.worklet_mounted, sample_rate_hz: self.sample_rate_hz,
            rms: (sum_sq / (frames as f64)).sqrt() as f32, peak,
            aeolian_freq_hz: stats.aeolian_freq_hz, rustle_center_hz: stats.rustle_center_hz,
            limiter_active, blocks_rendered: self.blocks_rendered,
        };
        self.last_receipt
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm_bridge {
    use super::*;
    use std::cell::RefCell;
    use wasm_bindgen::{JsCast, JsValue};

    #[derive(Default)]
    struct WasmAudioWorkletHost {
        engine: QualiaAudioWorkletEngine,
        ctx: Option<JsValue>,
        node: Option<JsValue>,
        mounting: bool,
    }

    thread_local! {
        static AUDIO_HOST: RefCell<WasmAudioWorkletHost> = RefCell::new(WasmAudioWorkletHost::default());
    }

    fn post_port_msg(node: &JsValue, msg: &js_sys::Object) {
        if let Ok(port) = js_sys::Reflect::get(node, &JsValue::from_str("port")) {
            if let Ok(post) = js_sys::Reflect::get(&port, &JsValue::from_str("postMessage")).and_then(JsCast::dyn_into::<js_sys::Function>) {
                let _ = post.call1(&port, msg);
            }
        }
    }

    fn spawn_worklet_mount() {
        wasm_bindgen_futures::spawn_local(async {
            let mounted = async {
                let win = web_sys::window()?;
                let ctor = js_sys::Reflect::get(&win, &JsValue::from_str("AudioContext")).ok().filter(|v| v.is_function())
                    .or_else(|| js_sys::Reflect::get(&win, &JsValue::from_str("webkitAudioContext")).ok().filter(|v| v.is_function()))?
                    .dyn_into::<js_sys::Function>().ok()?;
                let ctx = js_sys::Reflect::construct(&ctor, &js_sys::Array::new()).ok()?;
                let sr = js_sys::Reflect::get(&ctx, &JsValue::from_str("sampleRate")).ok().and_then(|v| v.as_f64()).unwrap_or(f64::from(DEFAULT_AUDIO_SAMPLE_RATE_HZ)) as f32;
                let worklet = js_sys::Reflect::get(&ctx, &JsValue::from_str("audioWorklet")).ok()?;
                let add_mod: js_sys::Function = js_sys::Reflect::get(&worklet, &JsValue::from_str("addModule")).ok()?.dyn_into().ok()?;
                let prom: js_sys::Promise = add_mod.call1(&worklet, &JsValue::from_str(AUDIO_WORKLET_SCRIPT_URL)).ok()?.dyn_into().ok()?;
                wasm_bindgen_futures::JsFuture::from(prom).await.ok()?;
                let node_ctor: js_sys::Function = js_sys::Reflect::get(&win, &JsValue::from_str("AudioWorkletNode")).ok()?.dyn_into().ok()?;
                let opts = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&opts, &JsValue::from_str("numberOfInputs"), &JsValue::from_f64(0.0));
                let _ = js_sys::Reflect::set(&opts, &JsValue::from_str("numberOfOutputs"), &JsValue::from_f64(1.0));
                let _ = js_sys::Reflect::set(&opts, &JsValue::from_str("outputChannelCount"), &js_sys::Array::of1(&JsValue::from_f64(2.0)));
                let node = js_sys::Reflect::construct(&node_ctor, &js_sys::Array::of3(&ctx, &JsValue::from_str("qualia-audio-processor"), &opts)).ok()?;
                if let (Ok(dest), Ok(conn)) = (js_sys::Reflect::get(&ctx, &JsValue::from_str("destination")), js_sys::Reflect::get(&node, &JsValue::from_str("connect")).and_then(JsCast::dyn_into::<js_sys::Function>)) {
                    let _ = conn.call1(&node, &dest);
                }
                Some((ctx, node, sr))
            }.await;
            AUDIO_HOST.with(|h| {
                let mut host = h.borrow_mut();
                host.mounting = false;
                if let Some((ctx, node, sr)) = mounted {
                    let muted = host.engine.is_muted();
                    host.engine = QualiaAudioWorkletEngine::new(sr);
                    host.engine.set_muted(muted);
                    host.engine.set_worklet_mounted(true);
                    let msg = js_sys::Object::new();
                    let _ = js_sys::Reflect::set(&msg, &JsValue::from_str("type"), &JsValue::from_str("mute"));
                    let _ = js_sys::Reflect::set(&msg, &JsValue::from_str("muted"), &JsValue::from_bool(muted));
                    post_port_msg(&node, &msg);
                    host.ctx = Some(ctx);
                    host.node = Some(node);
                }
            });
        });
    }

    pub(crate) fn set_audio_worklet_muted(muted: bool) {
        let should_mount = AUDIO_HOST.with(|h| {
            let mut host = h.borrow_mut();
            host.engine.set_muted(muted);
            if let Some(ref node) = host.node {
                let msg = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&msg, &JsValue::from_str("type"), &JsValue::from_str("mute"));
                let _ = js_sys::Reflect::set(&msg, &JsValue::from_str("muted"), &JsValue::from_bool(muted));
                post_port_msg(node, &msg);
            }
            if !muted && host.node.is_none() && !host.mounting { host.mounting = true; true } else { false }
        });
        if should_mount { spawn_worklet_mount(); }
    }

    pub(crate) fn step_world_audio_worklet(
        listener_pos: [f32; 3],
        listener_yaw: f32,
        wind_speed_m_s: f32,
        moisture_turgor: f32,
    ) -> AudioWorkletBlockReceipt {
        AUDIO_HOST.with(|h| {
            let mut host = h.borrow_mut();
            host.engine.update_listener_from_camera(listener_pos, listener_yaw, [0.0; 3]);
            host.engine.update_wind_flutter(wind_speed_m_s, moisture_turgor, None);
            if host.engine.is_muted() { return host.engine.last_receipt(); }
            let (mut l, mut r) = ([0.0f32; AUDIO_WORKLET_QUANTUM_FRAMES], [0.0f32; AUDIO_WORKLET_QUANTUM_FRAMES]);
            let receipt = host.engine.render_stereo_block(&mut l, &mut r);
            if let Some(ref node) = host.node {
                let msg = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&msg, &JsValue::from_str("type"), &JsValue::from_str("pcm"));
                let _ = js_sys::Reflect::set(&msg, &JsValue::from_str("left"), &js_sys::Float32Array::from(&l[..]));
                let _ = js_sys::Reflect::set(&msg, &JsValue::from_str("right"), &js_sys::Float32Array::from(&r[..]));
                post_port_msg(node, &msg);
            }
            receipt
        })
    }

    pub(crate) fn audio_worklet_receipt() -> AudioWorkletBlockReceipt {
        AUDIO_HOST.with(|h| h.borrow().engine.last_receipt())
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(unused_imports)]
pub(crate) use wasm_bridge::{audio_worklet_receipt, set_audio_worklet_muted, step_world_audio_worklet};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_worklet_engine_is_muted_by_default_and_preserves_state_updates() {
        let mut engine = QualiaAudioWorkletEngine::default();
        assert!(engine.is_muted() && !engine.is_worklet_mounted());
        engine.update_listener_from_camera([10.0, 2.0, -5.0], 1.23, [0.0; 3]);
        engine.update_wind_flutter(7.5, 0.5, None);
        engine.set_water_anchor([22.0, 0.9, -5.0]);
        assert!((engine.listener().position[0] - 10.0).abs() < 1e-4);
        assert!((engine.listener().position[1] - 2.0).abs() < 1e-4);
        assert!((engine.listener().position[2] + 5.0).abs() < 1e-4);
        let (mut l, mut r) = ([1.0f32; AUDIO_WORKLET_QUANTUM_FRAMES], [1.0f32; AUDIO_WORKLET_QUANTUM_FRAMES]);
        let rec = engine.render_stereo_block(&mut l, &mut r);
        assert!(rec.muted && rec.peak == 0.0 && l.iter().all(|&s| s == 0.0) && r.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn audio_worklet_unmuted_synthesizes_bounded_spatial_qualia_audio_blocks() {
        let mut engine = QualiaAudioWorkletEngine::new(48_000.0);
        engine.set_muted(false);
        engine.update_listener_from_camera([0.0, 1.7, 0.0], 0.0, [0.0; 3]);
        engine.update_wind_flutter(8.0, 0.35, None);
        engine.set_fauna_cue(Some([6.0, 1.7, 0.0]), 1_200.0, 0.35);
        let (mut l, mut r) = ([0.0f32; AUDIO_WORKLET_QUANTUM_FRAMES], [0.0f32; AUDIO_WORKLET_QUANTUM_FRAMES]);
        let (mut peak, mut le, mut re) = (0.0f32, 0.0f64, 0.0f64);
        for _ in 0..8 {
            let rec = engine.render_stereo_block(&mut l, &mut r);
            assert!(!rec.muted && rec.peak <= DEFAULT_SERENE_CEILING_LINEAR + 1e-5);
            peak = peak.max(rec.peak);
            for i in 0..AUDIO_WORKLET_QUANTUM_FRAMES {
                assert!(l[i].is_finite() && r[i].is_finite());
                le += f64::from(l[i]) * f64::from(l[i]);
                re += f64::from(r[i]) * f64::from(r[i]);
            }
        }
        assert!(peak > 1.0e-4 && (re - le).abs() > 1.0e-5);
        engine.set_muted(true);
        assert_eq!(engine.render_stereo_block(&mut l, &mut r).peak, 0.0);
    }
}
