//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::{json, Value};

use super::super::plenum_render_governor::QualityStepAction;
#[cfg(test)]
use super::harding_decision::{sanitize_nonneg, ColorPrimaries};
use super::harding_decision::{HardingFrameDecision, ITU_BT1702_HARDING_CEILING_HZ};
use super::profile::ETALON_ANVIL_OVERRIDE_NAMES;
#[cfg(test)]
use super::runtime_state::AnvilFrameLuminanceInput;
use super::runtime_state::AnvilOutputRuntime;

#[cfg(test)]
#[inline]
fn wrap_angle_delta_rad(delta: f32) -> f32 {
    if !delta.is_finite() {
        return 0.0;
    }
    let two_pi = std::f32::consts::TAU;
    let mut d = delta % two_pi;
    if d > std::f32::consts::PI {
        d -= two_pi;
    } else if d < -std::f32::consts::PI {
        d += two_pi;
    }
    d
}

impl AnvilOutputRuntime {
    /// Evaluate a dynamic `2x2` spatial quadrant luminance & saturated-red field incorporating
    /// solar elevation/azimuth glare, camera angular/translational contrast velocity, sky luminance,
    /// water Fresnel glint, and lightning/thruster transients (`INST-05`).
    #[cfg(test)]
    pub fn evaluate_frame(&mut self, input: &AnvilFrameLuminanceInput) -> HardingFrameDecision {
        let now_sec = if input.timestamp_ms.is_finite() && input.timestamp_ms >= 0.0 {
            input.timestamp_ms * 0.001
        } else {
            0.0
        };
        let base_ev = if input.base_exposure_ev.is_finite() {
            input.base_exposure_ev.clamp(-8.0, 8.0)
        } else {
            0.0
        };
        self.base_exposure_ev = base_ev;
        self.base_exposure_captured = true;

        let yaw = if input.camera_yaw_rad.is_finite() {
            input.camera_yaw_rad
        } else {
            0.0
        };
        let pitch = if input.camera_pitch_rad.is_finite() {
            input.camera_pitch_rad.clamp(-1.55, 1.55)
        } else {
            0.0
        };
        let zoom = if input.camera_zoom_m.is_finite() {
            input.camera_zoom_m.max(0.05)
        } else {
            10.0
        };
        let tgt = [
            if input.camera_target_xyz[0].is_finite() {
                input.camera_target_xyz[0]
            } else {
                0.0
            },
            if input.camera_target_xyz[1].is_finite() {
                input.camera_target_xyz[1]
            } else {
                0.0
            },
            if input.camera_target_xyz[2].is_finite() {
                input.camera_target_xyz[2]
            } else {
                0.0
            },
        ];

        let (omega_rad_s, speed_m_s) = if let Some((prev_t, py, pp, pz, pt)) = self.prev_camera_pose
        {
            let dt = ((now_sec - prev_t) as f32).clamp(1.0 / 240.0, 0.5);
            let dy = wrap_angle_delta_rad(yaw - py);
            let dp = pitch - pp;
            let dz = (zoom - pz).abs();
            let dist = ((tgt[0] - pt[0]).powi(2)
                + (tgt[1] - pt[1]).powi(2)
                + (tgt[2] - pt[2]).powi(2))
            .sqrt()
                + dz * 0.5;
            (dy.hypot(dp) / dt, dist / dt)
        } else {
            (0.0, 0.0)
        };
        self.prev_camera_pose = Some((now_sec, yaw, pitch, zoom, tgt));

        let sx = sanitize_nonneg(input.sun_dir_xyz[0] + 10.0) - 10.0;
        let sy = sanitize_nonneg(input.sun_dir_xyz[1] + 10.0) - 10.0;
        let sz = sanitize_nonneg(input.sun_dir_xyz[2] + 10.0) - 10.0;
        let s_len = (sx * sx + sy * sy + sz * sz).sqrt();
        let sun_dir = if s_len > 1.0e-4 {
            [sx / s_len, sy / s_len, sz / s_len]
        } else {
            [0.35, 0.72, 0.59]
        };
        let sun_elev = sun_dir[1].clamp(-1.0, 1.0);
        let sun_gain = sanitize_nonneg(input.sun_intensity).clamp(0.0, 6.0);
        let ambient = sanitize_nonneg(input.ambient_intensity).clamp(0.0, 2.0);
        let daylight = ((sun_elev + 0.14) / 0.64).clamp(0.03, 1.0);
        let horizon_warmth =
            (1.0 - (sun_elev.abs() / 0.30).min(1.0)).max(0.0) * (sun_gain * 0.35).min(0.85);

        let sky = [
            sanitize_nonneg(input.sky_rgb[0]),
            sanitize_nonneg(input.sky_rgb[1]),
            sanitize_nonneg(input.sky_rgb[2]),
        ];
        let regime_scale = sanitize_nonneg(input.regime_luminance_scale).clamp(0.04, 2.0);
        let exp_scale = 2.0_f32.powf(base_ev) * regime_scale;

        // Camera basis vectors for projecting solar glare & horizon contrast into 2x2 quadrants
        let (sin_y, cos_y) = yaw.sin_cos();
        let (sin_p, cos_p) = pitch.sin_cos();
        let fwd = [sin_y * cos_p, -sin_p, cos_y * cos_p];
        let right = [cos_y, 0.0, -sin_y];
        let up = [
            right[1] * fwd[2] - right[2] * fwd[1],
            right[2] * fwd[0] - right[0] * fwd[2],
            right[0] * fwd[1] - right[1] * fwd[0],
        ];
        let sun_x = sun_dir[0] * right[0] + sun_dir[1] * right[1] + sun_dir[2] * right[2];
        let sun_y = sun_dir[0] * up[0] + sun_dir[1] * up[1] + sun_dir[2] * up[2];
        let sun_z = sun_dir[0] * fwd[0] + sun_dir[1] * fwd[1] + sun_dir[2] * fwd[2];
        let motion_excitation =
            ((omega_rad_s - 0.8).max(0.0) / 7.5 + (speed_m_s - 8.0).max(0.0) / 45.0).clamp(0.0, 1.0);
        let heading_phase =
            yaw * 3.0 + pitch * 2.5 + (tgt[0] * 0.12 + tgt[2] * 0.12);
        let lightning = sanitize_nonneg(input.lightning_intensity).min(6.0);
        let transient = [
            sanitize_nonneg(input.transient_rgb[0]).min(6.0),
            sanitize_nonneg(input.transient_rgb[1]).min(6.0),
            sanitize_nonneg(input.transient_rgb[2]).min(6.0),
        ];

        // Quadrant centers: 0 = top-left (-0.5, +0.5), 1 = top-right (+0.5, +0.5),
        // 2 = bottom-left (-0.5, -0.5), 3 = bottom-right (+0.5, -0.5).
        let q_offsets: [(f32, f32); 4] = [(-0.5, 0.5), (0.5, 0.5), (-0.5, -0.5), (0.5, -0.5)];
        let mut quad_rgba = [[0.0f32; 4]; 4];
        let mut mean_rgb = [0.0f32; 3];

        for (qi, &(qx, qy)) in q_offsets.iter().enumerate() {
            // Sky-vs-ground split shifts vertically with camera pitch
            let sky_weight = (0.52 + qy * 0.45 - pitch * 0.42).clamp(0.08, 0.96);
            let canopy_albedo_scale = 0.20 + 0.15 * ambient;
            let base_luma_mix =
                daylight * (sky_weight + (1.0 - sky_weight) * canopy_albedo_scale);

            // Direct solar aureole glare in the sun-facing viewport quadrant
            let glare = if sun_z > 0.05 && sun_elev > -0.08 {
                let dx = sun_x - qx * 0.65;
                let dy = sun_y - qy * 0.65;
                let angular_prox = (1.0 - (dx * dx + dy * dy).sqrt()).max(0.0);
                sun_z.powi(2) * angular_prox * angular_prox * sun_gain * 0.55 * daylight
            } else {
                0.0
            };

            // Specular water-surface Fresnel glint in lower quadrants when looking toward river sun reflection
            let water_glint = if qy < 0.0 && pitch > 0.04 && sun_z > 0.0 && sun_elev > 0.0 {
                let horiz_align = (1.0 - (sun_x - qx * 0.5).abs()).max(0.0);
                horiz_align * sun_z * sun_gain * 0.22 * daylight
            } else {
                0.0
            };

            // Rapid camera sweep across bright sky gaps vs dark forest canopy / horizon silhouettes
            let quad_phase = heading_phase + (qi as f32) * 0.85;
            let motion_chop = 1.0 + motion_excitation * 0.55 * quad_phase.sin();

            // Lightning flash concentrates in upper sky quadrants; thruster/alarm transient in lower/active quadrants
            let lightning_q = lightning * (0.55 + 0.45 * sky_weight);
            let transient_q = if qy < 0.0 { 1.0 } else { 0.65 };

            let r = ((sky[0] * base_luma_mix + glare * (1.0 + horizon_warmth) + water_glint)
                * motion_chop
                + horizon_warmth * sky_weight * 0.4
                + lightning_q * 0.88
                + transient[0] * transient_q)
                * exp_scale;
            let g = ((sky[1] * base_luma_mix + glare * (0.94 - horizon_warmth * 0.25) + water_glint * 0.96)
                * motion_chop
                + lightning_q * 0.94
                + transient[1] * transient_q)
                * exp_scale;
            let b = ((sky[2] * base_luma_mix + glare * (0.85 - horizon_warmth * 0.50) + water_glint)
                * motion_chop
                + lightning_q * 1.05
                + transient[2] * transient_q)
                * exp_scale;

            let clamped_rgb = [
                sanitize_nonneg(r).min(8.0),
                sanitize_nonneg(g).min(8.0),
                sanitize_nonneg(b).min(8.0),
            ];
            quad_rgba[qi] = [clamped_rgb[0], clamped_rgb[1], clamped_rgb[2], 1.0];
            mean_rgb[0] += clamped_rgb[0] * 0.25;
            mean_rgb[1] += clamped_rgb[1] * 0.25;
            mean_rgb[2] += clamped_rgb[2] * 0.25;
        }

        let primaries = if input.hdr_rgba16f {
            ColorPrimaries::Bt2020
        } else {
            ColorPrimaries::Bt709
        };
        let decision =
            self.harding_guard
                .evaluate_rgba_frame_grid(now_sec, 2, 2, &quad_rgba, primaries);
        let regulated = decision.apply_to_rgb(mean_rgb, self.prev_presentation_rgb);
        self.prev_presentation_rgb = Some(regulated);
        self.last_regulated_rgb = regulated;
        self.last_quad_rgba = quad_rgba;
        self.last_decision = decision;
        decision
    }

    /// Drain the latest completed `16x16` GPU framebuffer readback slot from `self.harding_ring`
    /// and regulate exposure & luminance under ITU-R BT.1702 (`<= 2.95 Hz` duty-of-care ceiling).
    pub fn drain_harding_ring(&mut self, base_exposure_ev: f32) -> Option<HardingFrameDecision> {
        let safe_base = if base_exposure_ev.is_finite() {
            base_exposure_ev.clamp(-8.0, 8.0)
        } else {
            0.0
        };
        self.base_exposure_ev = safe_base;
        self.base_exposure_captured = true;
        let eval = self
            .harding_ring
            .drain_and_evaluate(&mut self.harding_guard, safe_base)?;
        let regulated = eval
            .decision
            .apply_to_rgb(eval.mean_linear_rgb, self.prev_presentation_rgb);
        self.prev_presentation_rgb = Some(regulated);
        self.last_regulated_rgb = regulated;
        self.last_quad_rgba = eval.quad_linear_rgba;
        self.last_decision = eval.decision;
        self.last_readback_source = eval.source;
        Some(eval.decision)
    }

    /// Compute the regulated exposure EV to apply to `QualiaPortal::set_exposure_compensation`
    /// when [`super::HardingFlashGuard`] damps an active photosensitive flash.
    #[must_use]
    pub fn recommended_exposure_ev(&self) -> f32 {
        if self.last_decision.clamped {
            let ratio = (self.last_decision.emitted_luminance
                / self.last_decision.requested_luminance.max(1.0e-4))
            .clamp(0.1, 4.0);
            (self.base_exposure_ev + ratio.log2()).clamp(-8.0, 8.0)
        } else {
            self.base_exposure_ev
        }
    }

    /// Emit deterministic receipt JSON compatible with `wesl_forge_hud` and `output_guard_hud`,
    /// augmented with live `anvil_core::AnvilHwProfile`, `portal_policy`, `plenum_quality_governor`,
    /// and real `16x16` framebuffer Harding readback telemetry.
    #[must_use]
    pub fn to_receipt_json(&self) -> Value {
        let d = &self.last_decision;
        let last_action_str = match self.last_quality_action {
            Some(QualityStepAction::SetSsaoEnabled(true)) => Some("ssao-on"),
            Some(QualityStepAction::SetSsaoEnabled(false)) => Some("ssao-off"),
            Some(QualityStepAction::SetWaterQuality(0)) => Some("water-tier-0"),
            Some(QualityStepAction::SetWaterQuality(1)) => Some("water-tier-1"),
            Some(QualityStepAction::SetWaterQuality(_)) => Some("water-tier-2"),
            Some(QualityStepAction::SetDprScale(_)) => Some("dpr-scale-update"),
            Some(QualityStepAction::SetTemporalEnabled(true)) => Some("temporal-on"),
            Some(QualityStepAction::SetTemporalEnabled(false)) => Some("temporal-off"),
            None => None,
        };
        json!({
            "hw_profile": self.overrides.profile.as_str(),
            "anvil_hw_profile_u32": self.overrides.profile.as_u32(),
            "anvil_core_hw_profile_u8": self.anvil_core_profile.as_u8(),
            "anvil_core_step_cap": self.anvil_core_profile.step_cap(),
            "portal_runtime_tier_u8": self.overrides.profile.to_portal_runtime_tier_u8(self.multi_display_rig),
            "fidelity_tier": self.overrides.fidelity_tier,
            "assurance_class": self.overrides.assurance_class,
            "max_texture_units": self.overrides.max_texture_units,
            "default_max_texture_units": self.overrides.profile.default_max_texture_units(),
            "max_texture_dimension_2d": self.overrides.max_texture_dimension_2d,
            "max_storage_buffers": self.overrides.max_storage_buffers_per_shader_stage,
            "compute_enabled": self.overrides.compute_enabled,
            "supports_fragment_storage_buffers": self.overrides.profile.supports_fragment_storage_buffers(),
            "canonical_override_count": ETALON_ANVIL_OVERRIDE_NAMES.len(),
            "canonical_overrides": ETALON_ANVIL_OVERRIDE_NAMES,
            "anvil_hw_profile_override": self.overrides.get("ANVIL_HW_PROFILE"),
            "simd_width_override": self.overrides.get("SIMD_WIDTH"),
            "wgsl_overrides": self.overrides.to_wgsl_override_block(),
            "portal_policy": {
                "enable_ssao": self.quality_governor.live_ssao_enabled,
                "ssao_sample_count": self.portal_policy.ssao_sample_count,
                "enable_temporal_cie_xyz": self.quality_governor.live_temporal_enabled,
                "enable_shadows": self.portal_policy.enable_shadows,
                "water_quality": self.quality_governor.live_water_quality,
                "max_dpr": self.active_max_dpr,
                "dpr_scale": self.quality_governor.live_dpr_scale,
                "max_texture_dim": self.portal_policy.max_texture_dim,
                "max_render_dim": self.active_max_render_dim,
                "ema_frame_ms": self.quality_governor.ema_frame_ms,
                "last_quality_action": last_action_str,
            },
            "morton_atlas": {
                "enabled": self.overrides.morton_atlas_enabled,
                "side_log2": self.overrides.morton_atlas_tiles_per_side_log2,
                "tiles_per_side": self.morton_atlas.tiles_per_side(),
                "tile_capacity": self.morton_atlas.tile_capacity(),
                "tile_pixel_size": self.morton_atlas.tile_pixel_size(),
                "allocated_tiles": self.morton_atlas.allocated_tile_count(),
                "last_tile_morton_code": self.last_tile_morton_code,
                "last_atlas_uv": self.last_atlas_uv,
                "last_subquadrant_uv": self.last_subquad_uv,
            },
            "out05_harding": {
                "ceiling_hz": ITU_BT1702_HARDING_CEILING_HZ,
                "max_flash_hz": self.harding_guard.max_flash_hz,
                "readback_source": self.last_readback_source.as_str(),
                "readback_grid_dim": super::harding_readback::HARDING_GRID_DIM,
                "readback_frames_submitted": self.harding_ring.frames_submitted,
                "readback_frames_evaluated": self.harding_ring.frames_evaluated,
                "total_frames": self.harding_guard.total_frames,
                "clamped_frames": self.harding_guard.clamped_frames,
                "observed_flash_hz": d.observed_flash_hz,
                "projected_flash_hz": d.projected_flash_hz,
                "transitions_in_window": d.transitions_in_window,
                "clamped": d.clamped,
                "luma_flash_clamped": d.luma_flash_clamped,
                "red_flash_clamped": d.red_flash_clamped,
                "requested_luminance": d.requested_luminance,
                "emitted_luminance": d.emitted_luminance,
                "clamp_scale": d.clamp_scale,
                "temporal_blend": d.temporal_blend,
                "red_delta": d.red_delta,
                "emitted_red_excess": d.emitted_red_excess,
                "regulated_rgb": self.last_regulated_rgb,
                "quadrant_rgba": self.last_quad_rgba,
            }
        })
    }
}
