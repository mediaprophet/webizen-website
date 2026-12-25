//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::cell::RefCell;

use serde_json::Value;
use wasm_bindgen::JsCast;

use super::super::plenum_render_governor::{
    QualityGovernorCeiling, QualityStepAction, GOVERNOR_REDUCED_DPR_SCALE,
};
use super::{
    AnvilAdapterLimits, AnvilFrameLuminanceInput, AnvilHostProfile, AnvilOutputRuntime,
};

thread_local! {
    static SHARED_ANVIL_RUNTIME: RefCell<AnvilOutputRuntime> =
        RefCell::new(AnvilOutputRuntime::new());
}

#[allow(dead_code)]
pub(crate) fn with_shared_runtime_mut<R>(f: impl FnOnce(&mut AnvilOutputRuntime) -> R) -> R {
    SHARED_ANVIL_RUNTIME.with(|rt| f(&mut rt.borrow_mut()))
}

#[allow(dead_code)]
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

impl AnvilOutputRuntime {
    #[allow(dead_code)]
    pub(crate) fn apply_live_water_quality(
        &self,
        portal: &mut qualia_core_db::QualiaPortal,
        quality: u32,
    ) {
        let (rgba, amp, freq) = self.water_surface_base;
        portal.set_water_surface(rgba[0], rgba[1], rgba[2], rgba[3], amp, freq, quality);
    }

    #[allow(dead_code)]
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
        let runtime_tier_u8 = if read_hud_forced_profile().is_none() {
            // Keep automatic browser boot on H1 (IBL + HDR Rgba16Float + Bloom + CSM + SSAO +
            // Temporal CIE-XYZ) without unsolicited WASM32 CPU SAH BVH rebuilds or 3D Froxel fog.
            // Explicit #native-wesl-profile HUD selections unlock H2..H5 on demand.
            match self.overrides.profile {
                AnvilHostProfile::H0WebGl2Safe => 0,
                _ => 1,
            }
        } else {
            match self.overrides.profile {
                AnvilHostProfile::H0WebGl2Safe | AnvilHostProfile::H1WebGpuCompat => 0,
                AnvilHostProfile::H2MobileTile | AnvilHostProfile::H3DesktopIntegrated => 1,
                AnvilHostProfile::H4DesktopDiscrete => 3,
                AnvilHostProfile::H5WorkstationUltra => 4,
            }
        };
        let _ = portal.apply_anvil_runtime_tier(runtime_tier_u8);
        portal.set_screen_space_ao_enabled(self.quality_governor.live_ssao_enabled);
        if self.portal_policy.ssao_sample_count > 0 {
            portal.set_screen_space_ao_sample_count(self.portal_policy.ssao_sample_count);
        }
        portal.set_auto_temporal_enabled(
            self.quality_governor.live_temporal_enabled && !reduced_motion,
        );
        portal.set_shadows_enabled(self.portal_policy.enable_shadows);
        portal.set_max_texture_dimension(self.portal_policy.max_texture_dim);
        if !water_hidden {
            self.apply_live_water_quality(portal, self.quality_governor.live_water_quality);
        }
        self.apply_live_dpr_resize(portal, canvas);
        let _ = canvas.set_attribute("data-anvil-profile", self.overrides.profile.as_str());
    }

    /// Synchronize `AnvilOutputRuntime` with `graphics.rs`'s probed hardware adapter tier
    /// (plus any manual `#native-wesl-profile` override) and apply real `QualiaPortal`
    /// pass/DPR/water/texture-dimension settings whenever the profile changes.
    #[allow(dead_code)]
    pub(crate) fn sync_world(&mut self, w: &mut super::super::World) -> bool {
        self.settings_max_dpr = w.receipt["presentation_settings"]["max_dpr"].as_f64();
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

        // In hardware-detected mode, align DPR, render-target ceiling, water tier, and SSAO
        // strictly with `graphics.rs`'s probed `TierBudget` ceiling.
        if forced_hud.is_none() {
            if let Some(ref session) = probed {
                let b = &session.tier_budget;
                let is_discrete_tier_a =
                    !is_webgl2 && !session.is_mobile && !b.is_integrated_gpu;
                self.active_max_dpr = b.max_dpr;
                self.active_max_render_dim = b.max_render_dim;
                self.portal_policy.max_dpr = b.max_dpr;
                self.portal_policy.max_render_dim = b.max_render_dim;
                self.portal_policy.max_texture_dim = b.max_texture_dim;
                self.portal_policy.enable_shadows = is_discrete_tier_a;
                self.portal_policy.enable_ssao = b.enable_ssao;
                self.portal_policy.enable_temporal_cie_xyz = is_discrete_tier_a;
                self.portal_policy.water_quality = b.water_quality;
                let refined_ceiling = QualityGovernorCeiling {
                    allow_ssao: b.enable_ssao,
                    max_water_quality: b.water_quality,
                    allow_temporal: is_discrete_tier_a,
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
    /// 1. Synchronizes `AnvilHostProfile` with hardware probe / HUD selector;
    /// 2. Steps `PlenumQualityGovernor::step_frame_budget(frame_ms)` and applies any pass/DPR step to `w.portal`;
    /// 3. Evaluates dynamic `2x2`-quadrant luminance/camera-motion/transient flashes in `HardingFlashGuard`
    ///    and regulates `w.portal.set_exposure_compensation`.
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
        let sky = &w.receipt["presentation_settings"]["sky_colour"];
        let sky_rgb = [
            sky.get(0).and_then(Value::as_f64).unwrap_or(0.36) as f32,
            sky.get(1).and_then(Value::as_f64).unwrap_or(0.58) as f32,
            sky.get(2).and_then(Value::as_f64).unwrap_or(0.86) as f32,
        ];
        let sun = &w.receipt["presentation_settings"]["sun"];
        let sun_dir_xyz = [
            sun.get(0).and_then(Value::as_f64).unwrap_or(0.35) as f32,
            sun.get(1).and_then(Value::as_f64).unwrap_or(0.72) as f32,
            sun.get(2).and_then(Value::as_f64).unwrap_or(0.59) as f32,
        ];
        let sun_intensity = sun
            .get(3)
            .and_then(Value::as_f64)
            .unwrap_or(1.0)
            .clamp(0.0, 6.0) as f32;
        let ambient_intensity = sun
            .get(4)
            .and_then(Value::as_f64)
            .unwrap_or(0.35)
            .clamp(0.0, 2.0) as f32;
        let regime = super::super::locomotion::current_regime();
        let regime_luminance_scale = match regime {
            super::super::ocs_frames::ScaleRegime::LocalEnu => 1.0_f32,
            super::super::ocs_frames::ScaleRegime::PlanetaryWgs84 => 0.28_f32,
            super::super::ocs_frames::ScaleRegime::HeliocentricIcrf
            | super::super::ocs_frames::ScaleRegime::GalacticCosmos => 0.08_f32,
        };
        let lightning_intensity = w
            .scene
            .water
            .as_ref()
            .and_then(|wt| wt.hydrology.as_ref())
            .map(|hyd| {
                let rain = hyd.weather[0];
                let gust = hyd.weather[2];
                if rain > 0.75 && gust > 0.65 {
                    (((stamp_ms * 0.017).sin() as f32).max(0.0).powi(12)) * rain * 1.4
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);
        let thruster_transient = if regime != super::super::ocs_frames::ScaleRegime::LocalEnu
            && w.play_mode
        {
            let pulse = (((stamp_ms * 0.012).sin() as f32) * 0.5 + 0.5) * 0.18;
            [pulse * 0.85, pulse * 0.42, pulse * 0.15]
        } else {
            [0.0_f32, 0.0_f32, 0.0_f32]
        };
        let hdr_rgba16f = w.receipt["shader_pipeline"]["hdr_scene_rgba16f"]
            .as_bool()
            .unwrap_or(false);

        let input = AnvilFrameLuminanceInput {
            timestamp_ms: stamp_ms,
            base_exposure_ev: base_ev,
            sky_rgb,
            sun_dir_xyz,
            sun_intensity,
            ambient_intensity,
            camera_yaw_rad: w.camera.yaw,
            camera_pitch_rad: w.camera.pitch,
            camera_zoom_m: w.camera.zoom,
            camera_target_xyz: w.camera.target,
            regime_luminance_scale,
            lightning_intensity,
            transient_rgb: thruster_transient,
            hdr_rgba16f,
        };
        let decision = self.evaluate_frame(&input);
        if decision.clamped {
            w.portal
                .set_exposure_compensation(self.recommended_exposure_ev());
            self.exposure_damped = true;
        } else if self.exposure_damped {
            w.portal.set_exposure_compensation(self.base_exposure_ev);
            self.exposure_damped = false;
        }
    }
}
