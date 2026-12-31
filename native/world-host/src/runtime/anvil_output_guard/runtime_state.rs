// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

#[cfg(test)]
use serde::{Deserialize, Serialize};

use super::super::plenum_render_governor::{PlenumQualityGovernor, QualityStepAction};
use super::adapter_limits::AnvilAdapterLimits;
use super::harding_decision::{ColorPrimaries, HardingFrameDecision, ITU_BT1702_HARDING_CEILING_HZ};
use super::harding_guard::HardingFlashGuard;
use super::harding_readback::{HardingFramebufferRing, HardingReadbackSource};
use super::morton_atlas::{morton_encode_2d, MortonAtlas2D};
use super::overrides::AnvilShaderOverrides;
use super::profile::AnvilPortalPolicy;
use super::profile_select::select_anvil_host_profile;

/// Dynamic per-frame physical luminance & transient stimulus fed into [`AnvilOutputRuntime::evaluate_frame`]
/// (`INST-05`), kept for pure-Rust regression unit tests while live browser frames use [`HardingFramebufferRing`].
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnvilFrameLuminanceInput {
    pub timestamp_ms: f64,
    pub base_exposure_ev: f32,
    pub sky_rgb: [f32; 3],
    pub sun_dir_xyz: [f32; 3],
    pub sun_intensity: f32,
    pub ambient_intensity: f32,
    pub camera_yaw_rad: f32,
    pub camera_pitch_rad: f32,
    pub camera_zoom_m: f32,
    pub camera_target_xyz: [f32; 3],
    pub regime_luminance_scale: f32,
    pub lightning_intensity: f32,
    pub transient_rgb: [f32; 3],
    pub hdr_rgba16f: bool,
}

#[cfg(test)]
impl Default for AnvilFrameLuminanceInput {
    fn default() -> Self {
        Self {
            timestamp_ms: 0.0,
            base_exposure_ev: 0.0,
            sky_rgb: [0.36, 0.58, 0.86],
            sun_dir_xyz: [0.35, 0.72, 0.59],
            sun_intensity: 1.0,
            ambient_intensity: 0.35,
            camera_yaw_rad: 0.0,
            camera_pitch_rad: 0.18,
            camera_zoom_m: 18.0,
            camera_target_xyz: [0.0, 2.0, 0.0],
            regime_luminance_scale: 1.0,
            lightning_intensity: 0.0,
            transient_rgb: [0.0, 0.0, 0.0],
            hdr_rgba16f: false,
        }
    }
}

/// Unified runtime coupling `anvil_core::AnvilHwProfile` (`H0..=H5`) + `AnvilHostProfile`,
/// [`PlenumQualityGovernor`], [`MortonAtlas2D`], and real `16x16` framebuffer [`HardingFramebufferRing`]
/// directly to live `QualiaPortal` GPU pipeline controls (`WP-01`, `WP-19`, `SOTA-04`).
#[derive(Clone, Debug)]
pub struct AnvilOutputRuntime {
    pub overrides: AnvilShaderOverrides,
    pub anvil_core_profile: anvil_core::AnvilHwProfile,
    pub multi_display_rig: bool,
    pub portal_policy: AnvilPortalPolicy,
    pub harding_guard: HardingFlashGuard,
    pub harding_ring: HardingFramebufferRing,
    pub last_readback_source: HardingReadbackSource,
    pub morton_atlas: MortonAtlas2D,
    pub quality_governor: PlenumQualityGovernor,
    pub last_decision: HardingFrameDecision,
    pub last_regulated_rgb: [f32; 3],
    pub last_quad_rgba: [[f32; 4]; 4],
    pub last_quality_action: Option<QualityStepAction>,
    pub(super) prev_presentation_rgb: Option<[f32; 3]>,
    #[cfg(test)]
    pub(super) prev_camera_pose: Option<(f64, f32, f32, f32, [f32; 3])>,
    profile_key: String,
    atlas_keys: Vec<String>,
    pub last_atlas_uv: [f32; 2],
    pub last_subquad_uv: [f32; 2],
    pub last_tile_morton_code: u32,
    pub base_exposure_ev: f32,
    pub base_exposure_captured: bool,
    pub exposure_damped: bool,
    pub water_surface_base: ([f32; 4], f32, f32),
    pub active_max_dpr: f64,
    pub active_max_render_dim: u32,
    pub settings_max_dpr: Option<f64>,
    pub cartridge_harding_max_flash_hz: Option<f32>,
}

impl Default for AnvilOutputRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl AnvilOutputRuntime {
    #[must_use]
    pub fn new() -> Self {
        let overrides = select_anvil_host_profile(&AnvilAdapterLimits::default());
        let anvil_core_profile = overrides.profile.to_anvil_core_hw_profile();
        let portal_policy = overrides.profile.recommended_portal_policy();
        let quality_governor = PlenumQualityGovernor::with_ceiling(
            overrides.profile.render_backend_kind(),
            overrides.profile.governor_ceiling(),
        );
        let harding_guard = HardingFlashGuard::new(overrides.harding_max_flash_hz);
        let morton_atlas = MortonAtlas2D::default().with_gutter_texels(0.5);
        let last_decision = HardingFrameDecision {
            requested_luminance: 0.0,
            emitted_luminance: 0.0,
            clamp_scale: 1.0,
            temporal_blend: 1.0,
            observed_flash_hz: 0.0,
            projected_flash_hz: 0.0,
            transitions_in_window: 0,
            clamped: false,
            luma_flash_clamped: false,
            red_flash_clamped: false,
            red_delta: 0.0,
            emitted_red_excess: 0.0,
            primaries: ColorPrimaries::Bt709,
        };
        Self {
            overrides,
            anvil_core_profile,
            multi_display_rig: false,
            portal_policy,
            harding_guard,
            harding_ring: HardingFramebufferRing::new(),
            last_readback_source: HardingReadbackSource::Unprimed,
            morton_atlas,
            quality_governor,
            last_decision,
            last_regulated_rgb: [0.0, 0.0, 0.0],
            last_quad_rgba: [[0.0, 0.0, 0.0, 1.0]; 4],
            last_quality_action: None,
            prev_presentation_rgb: None,
            #[cfg(test)]
            prev_camera_pose: None,
            profile_key: String::new(),
            atlas_keys: Vec::new(),
            last_atlas_uv: [0.5, 0.5],
            last_subquad_uv: [0.5, 0.5],
            last_tile_morton_code: 0,
            base_exposure_ev: 0.0,
            base_exposure_captured: false,
            exposure_damped: false,
            water_surface_base: ([0.11, 0.16, 0.09, 0.66], 0.048, 2.15),
            active_max_dpr: portal_policy.max_dpr,
            active_max_render_dim: portal_policy.max_render_dim,
            settings_max_dpr: None,
            cartridge_harding_max_flash_hz: None,
        }
    }

    pub fn set_cartridge_harding_max_flash_hz(&mut self, hz: Option<f32>) {
        let clamped = hz
            .filter(|v| v.is_finite() && *v > 0.0)
            .map(|v| v.min(ITU_BT1702_HARDING_CEILING_HZ - 0.05));
        self.cartridge_harding_max_flash_hz = clamped;
        let ceiling = self
            .overrides
            .harding_max_flash_hz
            .min(ITU_BT1702_HARDING_CEILING_HZ - 0.05);
        self.harding_guard.max_flash_hz = clamped.map_or(ceiling, |c| ceiling.min(c));
    }

    /// Synchronize [`super::AnvilHostProfile`], `anvil_core::AnvilHwProfile`, [`AnvilPortalPolicy`],
    /// [`PlenumQualityGovernor`] ceiling, and [`MortonAtlas2D`] tile allocations from resolved [`AnvilAdapterLimits`].
    /// Returns `true` whenever the profile or texture key signature changed.
    pub fn sync_from_limits(
        &mut self,
        limits: &AnvilAdapterLimits,
        texture_keys_and_roles: &[(&str, u8)],
    ) -> bool {
        let resolved = select_anvil_host_profile(limits);
        let key = format!(
            "{}:{}:{}:{}:{}",
            resolved.profile.as_str(),
            resolved.max_texture_dimension_2d,
            resolved.max_storage_buffers_per_shader_stage,
            resolved.subgroup_size,
            texture_keys_and_roles.len()
        );
        if self.profile_key == key {
            return false;
        }
        let first_sync = self.profile_key.is_empty();
        let profile_changed = first_sync || self.overrides.profile != resolved.profile;
        self.profile_key = key;

        self.portal_policy = resolved.profile.recommended_portal_policy();
        self.anvil_core_profile = resolved.profile.to_anvil_core_hw_profile();
        self.active_max_dpr = self.portal_policy.max_dpr;
        self.active_max_render_dim = self
            .portal_policy
            .max_render_dim
            .min(resolved.max_texture_dimension_2d.max(512));
        self.overrides = resolved;

        if profile_changed {
            self.quality_governor.backend = self.overrides.profile.render_backend_kind();
            self.quality_governor.target_frame_ms = self.quality_governor.backend.target_frame_ms();
            self.quality_governor
                .set_ceiling(self.overrides.profile.governor_ceiling());
            self.quality_governor.reset_to_ceiling();
        }
        if first_sync {
            self.harding_guard.reset();
        }
        let ceiling = self
            .overrides
            .harding_max_flash_hz
            .min(ITU_BT1702_HARDING_CEILING_HZ - 0.05);
        self.harding_guard.max_flash_hz = self
            .cartridge_harding_max_flash_hz
            .map_or(ceiling, |c| ceiling.min(c));

        let side_log2 = self.overrides.morton_atlas_tiles_per_side_log2.max(2);
        self.morton_atlas = MortonAtlas2D::new(2048, 2048, side_log2).with_gutter_texels(0.5);
        for old_key in self.atlas_keys.drain(..) {
            let _ = self.morton_atlas.release_tile(&old_key);
        }
        for &(tex_key, role) in texture_keys_and_roles {
            if let Some(slot) = self.morton_atlas.allocate_tile(tex_key) {
                self.atlas_keys.push(tex_key.to_string());
                if let Some(checked) = self.morton_atlas.tile_for_key(tex_key) {
                    if let Some(bounds) = self.morton_atlas.tile_uv_bounds(checked) {
                        self.last_tile_morton_code =
                            morton_encode_2d(bounds.coord.x, bounds.coord.y);
                    }
                    self.last_atlas_uv = self
                        .morton_atlas
                        .try_atlas_uv_for_tile(checked, [0.5, 0.5])
                        .unwrap_or_else(|| self.morton_atlas.atlas_uv_for_tile(checked, [0.5, 0.5]));
                    self.last_subquad_uv =
                        self.morton_atlas
                            .atlas_uv_for_subquadrant(checked, role & 3, [0.5, 0.5]);
                } else {
                    self.last_atlas_uv = self.morton_atlas.atlas_uv_for_tile(slot, [0.5, 0.5]);
                }
            }
        }
        if texture_keys_and_roles.is_empty() {
            if let Some(bounds) = self.morton_atlas.tile_uv_bounds(0) {
                self.last_tile_morton_code = morton_encode_2d(bounds.coord.x, bounds.coord.y);
            }
            self.last_atlas_uv = self
                .morton_atlas
                .try_atlas_uv_for_tile(0, [0.5, 0.5])
                .unwrap_or_else(|| self.morton_atlas.atlas_uv_for_tile(0, [0.5, 0.5]));
            self.last_subquad_uv = self.morton_atlas.atlas_uv_for_subquadrant(0, 0, [0.5, 0.5]);
        }
        profile_changed
    }

    /// Zero-heap per-frame budget evaluation delegating to [`PlenumQualityGovernor::step_frame_budget`].
    pub fn step_frame_budget(&mut self, frame_ms: f64) -> Option<QualityStepAction> {
        let action = self.quality_governor.step_frame_budget(frame_ms);
        if action.is_some() {
            self.last_quality_action = action;
        }
        action
    }
}
