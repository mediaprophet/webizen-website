// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use std::cell::RefCell;

use wasm_bindgen::JsCast;

use super::super::plenum_render_governor::{
    QualityGovernorCeiling, QualityStepAction, GOVERNOR_REDUCED_DPR_SCALE,
};
use super::audio_worklet::step_world_audio_worklet;
use super::harding_readback::{
    HardingReadbackSource, WasmHardingCanvasBlitter, HARDING_STAGING_BYTES,
};
use super::{AnvilAdapterLimits, AnvilHostProfile, AnvilOutputRuntime, ColorPrimaries};

thread_local! {
    static SHARED_ANVIL_RUNTIME: RefCell<AnvilOutputRuntime> =
        RefCell::new(AnvilOutputRuntime::new());
    static SHARED_HARDING_BLITTER: RefCell<WasmHardingCanvasBlitter> =
        RefCell::new(WasmHardingCanvasBlitter::new());
}

pub(crate) fn with_shared_runtime_mut<R>(f: impl FnOnce(&mut AnvilOutputRuntime) -> R) -> R {
    SHARED_ANVIL_RUNTIME.with(|rt| f(&mut rt.borrow_mut()))
}

pub(crate) fn active_governor_dpr_scale() -> f64 {
    SHARED_ANVIL_RUNTIME.with(|rt| {
        rt.try_borrow()
            .map(|r| r.quality_governor.live_dpr_scale.clamp(0.5, 1.0))
            .unwrap_or(1.0)
    })
}

fn read_hud_forced_profile() -> Option<AnvilHostProfile> {
    let win = web_sys::window()?;
    let doc = win.document()?;
    if let Some(sel) = doc
        .get_element_by_id("native-wesl-profile")
        .and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok())
    {
        let val = sel.value();
        if !val.is_empty() && val != "detected" {
            return AnvilHostProfile::from_code(&val);
        }
    }
    None
}

fn read_query_shadows_override() -> Option<bool> {
    let search = web_sys::window()?.location().search().ok()?;
    search
        .trim_start_matches('?')
        .split('&')
        .find_map(|part| match part {
            "shadows=1" | "shadows=true" => Some(true),
            "shadows=0" | "shadows=false" => Some(false),
            _ => None,
        })
}

fn build_wasm_probe(is_webgl2: bool, hdr_rgba16f: bool, limits: &AnvilAdapterLimits) -> anvil_wasm::WasmProbe {
    let mut probe = anvil_wasm::WasmProbe::empty();
    probe.simd128 = cfg!(target_feature = "simd128");
    probe.relaxed_simd = cfg!(target_feature = "relaxed-simd");
    probe.webgpu = !is_webgl2 && !limits.is_webgl2;
    probe.webgl2 = is_webgl2 || limits.is_webgl2;
    probe.ext_color_buffer_half_float = hdr_rgba16f;
    probe
}

impl AnvilOutputRuntime {
    pub(crate) fn apply_live_water_quality(
        &self,
        portal: &mut qualia_core_db::QualiaPortal,
        quality: u32,
    ) {
        let (rgba, amp, freq) = self.water_surface_base;
        portal.set_water_surface(rgba[0], rgba[1], rgba[2], rgba[3], amp, freq, quality);
    }

    pub(crate) fn apply_live_dpr_resize(
        &self,
        portal: &mut qualia_core_db::QualiaPortal,
        canvas: &web_sys::HtmlCanvasElement,
    ) {
        let raw_dpr = web_sys::window()
            .map(|win| win.device_pixel_ratio())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(1.0);
        let settings_cap = self
            .settings_max_dpr
            .filter(|v| v.is_finite())
            .unwrap_or(1.5)
            .clamp(1.0, 2.0);
        let effective_dpr = raw_dpr
            .min(settings_cap)
            .min(self.active_max_dpr)
            * self.quality_governor.live_dpr_scale.clamp(0.5, 1.0);
        let rect = canvas.get_bounding_client_rect();
        let css_w = if rect.width() > 0.0 {
            rect.width()
        } else {
            f64::from(canvas.width().max(1))
        };
        let css_h = if rect.height() > 0.0 {
            rect.height()
        } else {
            f64::from(canvas.height().max(1))
        };
        let (target_w, target_h) = super::super::graphics::clamp_render_dimensions(
            css_w,
            css_h,
            effective_dpr,
            self.active_max_render_dim,
        );
        if target_w != canvas.width() || target_h != canvas.height() {
            let _ = portal.resize(canvas.clone(), target_w, target_h);
        }
    }

    #[allow(dead_code)]
    pub(crate) fn apply_portal_policy(
        &self,
        portal: &mut qualia_core_db::QualiaPortal,
        canvas: &web_sys::HtmlCanvasElement,
        reduced_motion: bool,
        water_hidden: bool,
    ) {
        // Feed canonical `anvil_core::AnvilHwProfile` (`H0`..=`H5` / `H6MultiDisplay`)
        // directly into `QualiaPortal::apply_anvil_runtime_tier` -> `PortalGpu::apply_anvil_profile`
        // with zero artificial tier clamp (H4 discrete & H5 workstation auto-select Tier A).
        let runtime_tier_u8 = self
            .overrides
            .profile
            .to_portal_runtime_tier_u8(self.multi_display_rig);
        let _ = portal.apply_anvil_runtime_tier(runtime_tier_u8);
        portal.set_screen_space_ao_enabled(self.quality_governor.live_ssao_enabled);
        if self.portal_policy.ssao_sample_count > 0 {
            portal.set_screen_space_ao_sample_count(self.portal_policy.ssao_sample_count);
        }
        portal.set_auto_temporal_enabled(
            self.quality_governor.live_temporal_enabled && !reduced_motion,
        );
        let shadows_enabled = read_query_shadows_override().unwrap_or(self.portal_policy.enable_shadows);
        portal.set_shadows_enabled(shadows_enabled);
        portal.set_max_texture_dimension(self.portal_policy.max_texture_dim);
        if !water_hidden {
            self.apply_live_water_quality(portal, self.quality_governor.live_water_quality);
        }
        self.apply_live_dpr_resize(portal, canvas);
        let _ = canvas.set_attribute("data-anvil-profile", self.overrides.profile.as_str());
        let _ = canvas.set_attribute("data-anvil-tier", &runtime_tier_u8.to_string());
    }

    /// Synchronize `AnvilOutputRuntime` with `graphics`'s probed hardware adapter tier,
    /// `anvil_wasm::WasmProbe`, and `anvil_core::AnvilHwProfile` (plus any manual
    /// `#native-wesl-profile` override), then apply live `QualiaPortal` policies.
    pub(crate) fn sync_world(&mut self, w: &mut super::super::World) -> bool {
        self.settings_max_dpr = w.receipt["presentation_settings"]["max_dpr"].as_f64();
        self.multi_display_rig = w
            .canvas
            .get_attribute("data-anvil-multidisplay")
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        if let Some(ref water) = w.scene.water {
            if let Some(ref hyd) = water.hydrology {
                self.water_surface_base =
                    (hyd.colour_rgba, hyd.wave_amplitude, hyd.wave_frequency);
            } else {
                let cfg = &w.receipt["presentation_settings"]["water"];
                let amp = cfg["amplitude"].as_f64().unwrap_or(0.048).max(0.025) as f32;
                let freq = cfg["frequency"].as_f64().unwrap_or(2.15).max(1.0) as f32;
                self.water_surface_base = ([0.11, 0.16, 0.09, 0.66], amp, freq);
            }
        }

        let probed = super::super::graphics::last_probed_graphics_session();
        let renderer = probed
            .as_ref()
            .and_then(|p| p.selected_backend.as_deref())
            .or_else(|| w.receipt["renderer"].as_str())
            .unwrap_or("");
        let is_webgl2 = renderer.eq_ignore_ascii_case("webgl2");
        let forced_hud = read_hud_forced_profile().map(|prof| {
            if is_webgl2 {
                AnvilHostProfile::H0WebGl2Safe
            } else {
                prof
            }
        });

        let limits = if let Some(forced) = forced_hud {
            forced.canonical_adapter_limits()
        } else if let Some(ref session) = probed {
            session.anvil_limits
        } else if is_webgl2 {
            AnvilAdapterLimits::webgl2_safe()
        } else if w.receipt["is_mobile"].as_bool().unwrap_or(false) {
            AnvilAdapterLimits::mobile_tile()
        } else if w.receipt["device_tier"].as_str() == Some("tier-a") {
            AnvilAdapterLimits::desktop_discrete()
        } else {
            AnvilAdapterLimits::desktop_integrated()
        };

        let hdr_rgba16f = w.receipt["shader_pipeline"]["hdr_scene_rgba16f"]
            .as_bool()
            .unwrap_or(false);
        let probe = build_wasm_probe(is_webgl2, hdr_rgba16f, &limits);
        let (hw_profile, _) = AnvilHostProfile::resolve_with_wasm_probe(probe, &limits);

        let tex_refs: Vec<(&str, u8)> = w
            .scene
            .textures
            .iter()
            .map(|t| {
                let key = if t.sha256.is_empty() {
                    t.url.as_str()
                } else {
                    t.sha256.as_str()
                };
                (key, t.role)
            })
            .collect();

        let changed = self.sync_from_limits(&limits, &tex_refs);
        self.anvil_core_profile = hw_profile;

        // In hardware-detected mode, align DPR, render-target ceiling, water tier, and SSAO
        // with `graphics`'s probed `TierBudget` while keeping directional shadows enabled
        // across `H0` (WebGL2), `H1WebGpuCompat`, `H2MobileTile`, `H3DesktopIntegrated`, `H4`, and `H5`.
        if forced_hud.is_none() {
            if let Some(ref session) = probed {
                let b = &session.tier_budget;
                let allow_temporal = !is_webgl2
                    && !session.is_mobile
                    && matches!(
                        self.overrides.profile,
                        AnvilHostProfile::H3DesktopIntegrated
                            | AnvilHostProfile::H4DesktopDiscrete
                            | AnvilHostProfile::H5WorkstationUltra
                    );
                self.active_max_dpr = b.max_dpr;
                self.active_max_render_dim = b.max_render_dim;
                self.portal_policy.max_dpr = b.max_dpr;
                self.portal_policy.max_render_dim = b.max_render_dim;
                self.portal_policy.max_texture_dim = b.max_texture_dim;
                self.portal_policy.enable_shadows = true;
                self.portal_policy.enable_ssao = b.enable_ssao;
                self.portal_policy.enable_temporal_cie_xyz = allow_temporal;
                self.portal_policy.water_quality = b.water_quality;
                let refined_ceiling = QualityGovernorCeiling {
                    allow_ssao: b.enable_ssao,
                    max_water_quality: b.water_quality,
                    allow_temporal,
                    max_dpr_scale: 1.0,
                    min_dpr_scale: GOVERNOR_REDUCED_DPR_SCALE,
                };
                if changed {
                    self.quality_governor.set_ceiling(refined_ceiling);
                    self.quality_governor.reset_to_ceiling();
                } else {
                    self.quality_governor.set_ceiling(refined_ceiling);
                }
            }
        }

        if changed {
            self.apply_portal_policy(
                &mut w.portal,
                &w.canvas,
                w.reduced,
                w.water_hidden_for_space,
            );
        }
        changed
    }

    /// Per-frame live execution hook (`runtime::frame` & `boot`):
    /// 1. Synchronizes `AnvilHwProfile`/`AnvilHostProfile` with hardware probe / HUD selector;
    /// 2. Steps `PlenumQualityGovernor::step_frame_budget(frame_ms)` and applies any pass/DPR step to `w.portal`;
    /// 3. Downsamples the actual rendered GPU framebuffer `<canvas>` into the `16x16` (`1024 B`)
    ///    non-blocking staging ring and enforces ITU-R BT.1702 (`<= 2.95 Hz`) on luminance and
    ///    saturated-red transitions (zero analytical sky-color constant fake);
    /// 4. Steps the muted-by-default `qualia-audio` `AudioWorklet` bridge (no-op while muted).
    #[allow(dead_code)]
    pub(crate) fn evaluate_world_frame(
        &mut self,
        w: &mut super::super::World,
        stamp_ms: f64,
        frame_ms: f64,
    ) {
        if w.frames <= 2 || w.frames % 30 == 0 {
            let _ = self.sync_world(w);
        }

        if let Some(action) = self.step_frame_budget(frame_ms) {
            match action {
                QualityStepAction::SetSsaoEnabled(enabled) => {
                    w.portal.set_screen_space_ao_enabled(enabled);
                }
                QualityStepAction::SetWaterQuality(quality) => {
                    if !w.water_hidden_for_space {
                        self.apply_live_water_quality(&mut w.portal, quality);
                    }
                }
                QualityStepAction::SetTemporalEnabled(enabled) => {
                    w.portal.set_auto_temporal_enabled(enabled && !w.reduced);
                }
                QualityStepAction::SetDprScale(_scale) => {
                    self.apply_live_dpr_resize(&mut w.portal, &w.canvas);
                }
            }
        }

        let base_ev = if self.base_exposure_captured {
            self.base_exposure_ev
        } else {
            w.receipt["presentation_settings"]["exposure_ev"]
                .as_f64()
                .unwrap_or(0.0)
                .clamp(-8.0, 8.0) as f32
        };
        let hdr_rgba16f = w.receipt["shader_pipeline"]["hdr_scene_rgba16f"]
            .as_bool()
            .unwrap_or(false);

        let is_webgpu = w.receipt["graphics_backend"]
            .as_str()
            .or_else(|| w.receipt["backend"].as_str())
            .or_else(|| w.receipt["renderer"].as_str())
            .is_some_and(|b| b.eq_ignore_ascii_case("webgpu"));
        let primaries = if hdr_rgba16f {
            ColorPrimaries::Bt2020
        } else {
            ColorPrimaries::Bt709
        };

        // Optional automated verification test strobe hook (`window.__webizenHardingStrobeHz`).
        // Otherwise prefer async GPU compute `16x16` staging readback (`QualiaPortal`) to avoid
        // main-thread 2D canvas `drawImage`/`getImageData` stalls on WebGPU; keep 2D blit fallback
        // strictly for WebGL2 / Canvas2D paths.
        let injected_strobe_hz = web_sys::window()
            .and_then(|win| js_sys::Reflect::get(&win, &"__webizenHardingStrobeHz".into()).ok())
            .and_then(|v| v.as_f64())
            .filter(|&hz| hz.is_finite() && hz > 0.0);

        let sampled = if let Some(hz) = injected_strobe_hz {
            let phase_on = ((stamp_ms * 0.001 * hz * 2.0).floor() as i64) & 1 != 0;
            let mut rgba8 = [0u8; HARDING_STAGING_BYTES];
            let px_val = if phase_on { [248u8, 248, 248, 255] } else { [20u8, 20, 20, 255] };
            for px in rgba8.chunks_exact_mut(4) {
                px.copy_from_slice(&px_val);
            }
            self.harding_ring.submit_rgba8_16x16(
                stamp_ms,
                &rgba8,
                primaries,
                HardingReadbackSource::SyntheticTestStrobe,
            )
        } else {
            let portal_rgba8 = w.portal.readback_harding_16x16_rgba8();
            if self
                .harding_ring
                .submit_portal_readback_16x16(stamp_ms, portal_rgba8.as_deref(), primaries)
            {
                true
            } else if !is_webgpu {
                SHARED_HARDING_BLITTER.with(|blitter| {
                    blitter.borrow_mut().capture_canvas_into_ring(
                        &w.canvas,
                        stamp_ms,
                        hdr_rgba16f,
                        &mut self.harding_ring,
                    )
                })
            } else {
                false
            }
        };

        if sampled {
            if let Some(decision) = self.drain_harding_ring(base_ev) {
                if decision.clamped {
                    w.portal
                        .set_exposure_compensation(self.recommended_exposure_ev());
                    self.exposure_damped = true;
                } else if self.exposure_damped {
                    w.portal.set_exposure_compensation(self.base_exposure_ev);
                    self.exposure_damped = false;
                }
                if w.frames <= 2 || decision.clamped || w.frames % 60 == 0 {
                    let _ = w.canvas.set_attribute(
                        "data-harding-source",
                        self.last_readback_source.as_str(),
                    );
                    let _ = w.canvas.set_attribute(
                        "data-harding-clamped",
                        if decision.clamped { "1" } else { "0" },
                    );
                }
            }
        }

        // Step opt-in `qualia-audio` worklet bridge (zero-cost no-op while muted by default).
        let wind_m_s = w
            .scene
            .water
            .as_ref()
            .and_then(|wt| wt.hydrology.as_ref())
            .map(|hyd| (hyd.weather[2].max(0.0) * 14.0).max(1.8))
            .unwrap_or(2.4);
        if w.frames == 1 || w.frames % 30 == 0 {
            let t_s = (stamp_ms * 0.001).max(0.0) as f32;
            let gust = (0.45_f32 + 0.18 * (t_s * 0.43).sin()).clamp(0.1, 1.0);
            w.portal.configure_correlated_wind(0.84, 0.54, wind_m_s.max(0.0), gust, t_s);
        }
        let _ = step_world_audio_worklet(w.camera.target, w.camera.yaw, wind_m_s, 0.60);
    }
}
