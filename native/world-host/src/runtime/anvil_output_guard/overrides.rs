//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::profile::AnvilHostProfile;

/// Resolved Anvil shader specialization overrides and canonical override constant map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnvilShaderOverrides {
    pub profile: AnvilHostProfile,
    pub fidelity_tier: u32,
    pub assurance_class: u32,
    pub max_texture_units: u32,
    pub max_texture_dimension_2d: u32,
    pub max_storage_buffers_per_shader_stage: u32,
    pub max_workgroup_size: u32,
    pub workgroup_size_y: u32,
    pub subgroup_size: u32,
    pub compute_enabled: bool,
    pub use_dp4a: bool,
    pub use_coop_matrix: bool,
    pub enable_ray_query: bool,
    pub enable_f16: bool,
    pub enable_bindless: bool,
    pub enable_mesh_shaders: bool,
    pub enable_spectral_stokes_emf: bool,
    pub enable_kulisch_determinism: bool,
    pub sanctuary_vis_only_gate: bool,
    pub harding_max_flash_hz: f32,
    pub morton_atlas_enabled: bool,
    pub morton_atlas_tiles_per_side_log2: u32,
    pub max_volumetric_steps: u32,
    pub render_lens_mode: u32,
    pub color_output_encoding: u32,
    pub emf_output_sink_mode: u32,
    pub override_map: BTreeMap<String, f64>,
}

impl AnvilShaderOverrides {
    /// Lookup an override constant value by exact `ANVIL_*` or `etalon::anvil::overrides` key.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<f64> {
        self.override_map.get(key).copied()
    }

    /// Emit strictly the 18 canonical `etalon::anvil::overrides` declarations matching `overrides.wesl`.
    #[must_use]
    pub fn to_etalon_overrides_block(&self) -> String {
        format!(
            concat!(
                "override ANVIL_HW_PROFILE: u32 = {}u;\n",
                "override FIDELITY_TIER: u32 = {}u;\n",
                "override ASSURANCE_CLASS: u32 = {}u;\n",
                "override WORKGROUP_SIZE: u32 = {}u;\n",
                "override WORKGROUP_SIZE_X: u32 = {}u;\n",
                "override WORKGROUP_SIZE_Y: u32 = {}u;\n",
                "override SIMD_WIDTH: u32 = {}u;\n",
                "override SIMD_SUBGROUP_WIDTH: u32 = {}u;\n",
                "override USE_DP4A: bool = {};\n",
                "override USE_COOP_MATRIX: bool = {};\n",
                "override USE_HW_RT: bool = {};\n",
                "override ENABLE_SPECTRAL_STOKES_EMF: bool = {};\n",
                "override ENABLE_KULISCH_DETERMINISM: bool = {};\n",
                "override SANCTUARY_VIS_ONLY_GATE: bool = {};\n",
                "override MAX_VOLUMETRIC_STEPS: u32 = {}u;\n",
                "override RENDER_LENS_MODE: u32 = {}u;\n",
                "override COLOR_OUTPUT_ENCODING: u32 = {}u;\n",
                "override EMF_OUTPUT_SINK_MODE: u32 = {}u;\n"
            ),
            self.profile.as_u32(),
            self.fidelity_tier,
            self.assurance_class,
            self.max_workgroup_size,
            self.max_workgroup_size,
            self.workgroup_size_y,
            self.subgroup_size,
            self.subgroup_size,
            self.use_dp4a,
            self.use_coop_matrix,
            self.enable_ray_query,
            self.enable_spectral_stokes_emf,
            self.enable_kulisch_determinism,
            self.sanctuary_vis_only_gate,
            self.max_volumetric_steps,
            self.render_lens_mode,
            self.color_output_encoding,
            self.emf_output_sink_mode,
        )
    }

    /// Emit all 18 canonical `etalon::anvil::overrides` constants plus host `ANVIL_*` diagnostics.
    #[must_use]
    pub fn to_wgsl_override_block(&self) -> String {
        let mut block = self.to_etalon_overrides_block();
        block.push_str(&format!(
            concat!(
                "override ANVIL_MAX_WORKGROUP_SIZE: u32 = {}u;\n",
                "override ANVIL_SUBGROUP_SIZE: u32 = {}u;\n",
                "override ANVIL_ENABLE_RAY_QUERY: bool = {};\n",
                "override ANVIL_ENABLE_F16: bool = {};\n",
                "override ANVIL_ENABLE_BINDLESS: bool = {};\n",
                "override ANVIL_ENABLE_MESH_SHADERS: bool = {};\n",
                "override ANVIL_OUT05_HARDING_MAX_HZ: f32 = {:.4};\n",
                "override ANVIL_OUT06_MORTON_ATLAS: bool = {};\n"
            ),
            self.max_workgroup_size,
            self.subgroup_size,
            self.enable_ray_query,
            self.enable_f16,
            self.enable_bindless,
            self.enable_mesh_shaders,
            self.harding_max_flash_hz,
            self.morton_atlas_enabled,
        ));
        block
    }
}
