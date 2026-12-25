//! Device capability tiering and budget classification.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::adapter_facts::AdapterProbeFacts;

#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeviceTier {
    TierA_DesktopWebGPU,
    TierB_DesktopWebGL2_MobileWebGPU,
    TierC_MobileWebGL2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TierBudget {
    pub tier_id: &'static str,
    pub max_resident_triangles: u64,
    pub max_gpu_memory_bytes: usize,
    pub max_first_paint_bytes: usize,
    pub max_texture_dim: u32,
    pub max_render_dim: u32,
    pub max_dpr: f64,
    pub enable_ssao: bool,
    pub water_quality: u32,
    pub is_integrated_gpu: bool,
    pub preferred_lod: &'static str,
}

impl DeviceTier {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::TierA_DesktopWebGPU => "tier-a",
            Self::TierB_DesktopWebGL2_MobileWebGPU => "tier-b",
            Self::TierC_MobileWebGL2 => "tier-c",
        }
    }

    pub(crate) const fn budget(self) -> TierBudget {
        match self {
            Self::TierA_DesktopWebGPU => TierBudget {
                tier_id: "tier-a",
                max_resident_triangles: 650_000,
                max_gpu_memory_bytes: 384 * 1024 * 1024,
                max_first_paint_bytes: 24 * 1024 * 1024,
                max_texture_dim: 2048,
                max_render_dim: 4096,
                max_dpr: 1.5,
                enable_ssao: true,
                water_quality: 2,
                is_integrated_gpu: false,
                preferred_lod: "lod0",
            },
            Self::TierB_DesktopWebGL2_MobileWebGPU => TierBudget {
                tier_id: "tier-b",
                max_resident_triangles: 320_000,
                max_gpu_memory_bytes: 192 * 1024 * 1024,
                max_first_paint_bytes: 17 * 1024 * 1024,
                max_texture_dim: 1024,
                max_render_dim: 2560,
                max_dpr: 1.25,
                enable_ssao: false,
                water_quality: 1,
                is_integrated_gpu: true,
                preferred_lod: "lod1",
            },
            Self::TierC_MobileWebGL2 => TierBudget {
                tier_id: "tier-c",
                max_resident_triangles: 150_000,
                max_gpu_memory_bytes: 96 * 1024 * 1024,
                max_first_paint_bytes: 12 * 1024 * 1024,
                max_texture_dim: 512,
                max_render_dim: 1600,
                max_dpr: 1.0,
                enable_ssao: false,
                water_quality: 0,
                is_integrated_gpu: true,
                preferred_lod: "lod1",
            },
        }
    }

    /// Classify capability tier from the honest selected GPU backend and mobile heuristic.
    pub(crate) fn classify(selected_backend: Option<&str>, is_mobile: bool) -> Self {
        match (selected_backend, is_mobile) {
            (Some("webgpu"), false) => Self::TierA_DesktopWebGPU,
            (Some("webgpu"), true) => Self::TierB_DesktopWebGL2_MobileWebGPU,
            (Some("webgl2"), false) => Self::TierB_DesktopWebGL2_MobileWebGPU,
            (Some("webgl2"), true) => Self::TierC_MobileWebGL2,
            (_, false) => Self::TierB_DesktopWebGL2_MobileWebGPU,
            (_, true) => Self::TierC_MobileWebGL2,
        }
    }

    /// Classify capability tier while honouring a deterministic `?backend=webgl2` / `data-backend="webgl2"` cap.
    #[cfg(test)]
    pub(crate) fn classify_with_request(
        selected_backend: Option<&str>,
        requested_backend: &str,
        is_mobile: bool,
    ) -> Self {
        if requested_backend.eq_ignore_ascii_case("webgl2") {
            Self::classify(Some("webgl2"), is_mobile)
        } else {
            Self::classify(selected_backend, is_mobile)
        }
    }

    /// Classify capability tier and fine-grained [`TierBudget`] from live [`AdapterProbeFacts`],
    /// routing integrated/shared-memory/fallback laptops (Dell Intel UHD/Iris Xe/Arc iGPU, AMD APU,
    /// SwiftShader/WARP) to `TierB` while reserving `TierA` strictly for discrete GPUs.
    pub(crate) fn resolve_with_adapter(
        selected_backend: Option<&str>,
        requested_backend: &str,
        is_mobile: bool,
        facts: Option<&AdapterProbeFacts>,
    ) -> (Self, TierBudget, bool) {
        let effective_backend = if requested_backend.eq_ignore_ascii_case("webgl2") {
            Some("webgl2")
        } else {
            selected_backend
        };
        let is_integrated_hw = facts.is_some_and(AdapterProbeFacts::is_integrated_or_shared_laptop_gpu);
        let is_software = facts.is_some_and(AdapterProbeFacts::is_software_or_fallback);

        let (tier, mut budget, is_integrated_laptop) = match (effective_backend, is_mobile) {
            (Some("webgpu"), false) if !is_integrated_hw => {
                let t = Self::TierA_DesktopWebGPU;
                (t, t.budget(), false)
            }
            (Some("webgpu"), false) => {
                let t = Self::TierB_DesktopWebGL2_MobileWebGPU;
                let low_mem_or_sw = is_software
                    || facts
                        .and_then(|f| f.device_memory_gib)
                        .is_some_and(|m| m.is_finite() && m <= 8.0);
                let mut b = t.budget();
                b.max_dpr = if low_mem_or_sw { 1.0 } else { 1.25 };
                b.max_render_dim = if is_software {
                    512
                } else if low_mem_or_sw {
                    1600
                } else {
                    1920
                };
                b.max_texture_dim = if is_software { 512 } else { 1024 };
                if is_software {
                    b.max_resident_triangles = 165_000;
                    b.max_gpu_memory_bytes = 96 * 1024 * 1024;
                }
                b.enable_ssao = false;
                b.water_quality = if is_software { 0 } else { 1 };
                b.is_integrated_gpu = true;
                (t, b, true)
            }
            (Some("webgpu"), true) => {
                let t = Self::TierB_DesktopWebGL2_MobileWebGPU;
                let mut b = t.budget();
                b.max_texture_dim = 512;
                b.max_render_dim = 1600;
                b.max_dpr = 1.25;
                b.enable_ssao = false;
                b.water_quality = 0;
                b.max_resident_triangles = 180_000;
                b.max_gpu_memory_bytes = 128 * 1024 * 1024;
                b.is_integrated_gpu = true;
                (t, b, false)
            }
            (Some("webgl2"), false) => {
                let t = Self::TierB_DesktopWebGL2_MobileWebGPU;
                let mut b = t.budget();
                b.max_dpr = 1.0;
                b.max_render_dim = if is_software { 512 } else { 1280 };
                b.max_texture_dim = if is_software { 512 } else { 1024 };
                if is_software {
                    b.max_resident_triangles = 165_000;
                    b.max_gpu_memory_bytes = 96 * 1024 * 1024;
                } else {
                    b.max_resident_triangles = 320_000;
                    b.max_gpu_memory_bytes = 160 * 1024 * 1024;
                }
                b.enable_ssao = false;
                b.water_quality = 0;
                b.is_integrated_gpu = true;
                (t, b, is_integrated_hw)
            }
            (_, true) => {
                let t = Self::TierC_MobileWebGL2;
                let mut b = t.budget();
                b.max_texture_dim = 512;
                b.max_render_dim = 1600;
                b.max_dpr = 1.0;
                b.enable_ssao = false;
                b.water_quality = 0;
                (t, b, false)
            }
            (_, false) => {
                let t = Self::TierB_DesktopWebGL2_MobileWebGPU;
                let mut b = t.budget();
                b.max_dpr = 1.0;
                b.max_render_dim = 1600;
                b.enable_ssao = false;
                b.water_quality = 0;
                (t, b, is_integrated_hw)
            }
        };

        if let Some(hw_max_dim) = facts.map(|f| f.max_texture_dimension_2d).filter(|&d| d > 0) {
            budget.max_texture_dim = budget.max_texture_dim.min(hw_max_dim);
            budget.max_render_dim = budget.max_render_dim.min(hw_max_dim);
        }

        (tier, budget, is_integrated_laptop)
    }

    /// Conservative pre-initialisation tier used to bound initial canvas framebuffer allocation.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn pre_init_estimate(requested_backend: &str, is_mobile: bool) -> Self {
        if requested_backend.eq_ignore_ascii_case("webgl2") {
            Self::classify(Some("webgl2"), is_mobile)
        } else if is_mobile {
            Self::TierB_DesktopWebGL2_MobileWebGPU
        } else {
            Self::TierB_DesktopWebGL2_MobileWebGPU
        }
    }
}
