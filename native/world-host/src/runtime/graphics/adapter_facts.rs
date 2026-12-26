//! Hardware capability facts extracted from `GPUAdapter` and browser navigator hints.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

/// Hardware capability facts extracted from `GPUAdapter` (`adapter.info`, `isFallbackAdapter`,
/// `adapter.limits`, `adapter.features`) and browser `navigator` memory/concurrency hints.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct AdapterProbeFacts {
    pub probed: bool,
    pub vendor: String,
    pub architecture: String,
    pub device: String,
    pub description: String,
    pub is_fallback_adapter: bool,
    pub max_buffer_size: u64,
    pub max_storage_buffer_binding_size: u64,
    pub max_texture_dimension_2d: u32,
    pub max_storage_buffers_per_shader_stage: u32,
    pub max_sampled_textures_per_shader_stage: u32,
    pub max_compute_workgroup_size_x: u32,
    pub supports_bc: bool,
    pub supports_etc2: bool,
    pub supports_astc: bool,
    pub supports_f16: bool,
    pub supports_subgroups: bool,
    pub supports_timestamp_query: bool,
    pub device_memory_gib: Option<f64>,
    pub hardware_concurrency: Option<u32>,
}

impl AdapterProbeFacts {
    fn combined_lower(&self) -> String {
        format!(
            "{} {} {} {}",
            self.vendor.to_ascii_lowercase(),
            self.architecture.to_ascii_lowercase(),
            self.device.to_ascii_lowercase(),
            self.description.to_ascii_lowercase()
        )
    }

    /// Return `true` when the WebGPU adapter is a software / CPU fallback rasterizer
    /// (`isFallbackAdapter`, SwiftShader, llvmpipe, Lavapipe, or Microsoft WARP).
    pub(crate) fn is_software_or_fallback(&self) -> bool {
        if self.is_fallback_adapter {
            return true;
        }
        let vendor = self.vendor.to_ascii_lowercase();
        if vendor == "google" {
            return true;
        }
        let text = self.combined_lower();
        [
            "swiftshader",
            "subzero",
            "llvmpipe",
            "lavapipe",
            "microsoft basic render",
            "warp",
            "software adapter",
            "software rasterizer",
        ]
        .iter()
        .any(|needle| text.contains(needle))
    }

    /// Return `true` only when explicit discrete workstation/desktop GPU identifiers are present
    /// (NVIDIA GeForce/RTX/Quadro, AMD Radeon RX/Pro, Intel discrete Arc A7xx/A580/B5xx, or Apple M-Pro/Max/Ultra).
    pub(crate) fn has_discrete_gpu_signature(&self) -> bool {
        if self.is_software_or_fallback() {
            return false;
        }
        let vendor = self.vendor.to_ascii_lowercase();
        let arch = self.architecture.to_ascii_lowercase();
        let text = self.combined_lower();

        let is_nvidia_discrete = (vendor.contains("nvidia")
            || text.contains("geforce")
            || text.contains("rtx")
            || text.contains("gtx ")
            || text.contains("quadro")
            || text.contains("a100")
            || text.contains("h100")
            || text.contains("l40"))
            && !text.contains("tegra");
        if is_nvidia_discrete {
            return true;
        }

        let is_amd_apu = [
            "radeon(tm) graphics",
            "radeon graphics",
            "phoenix",
            "rembrandt",
            "cezanne",
            "barcelo",
            "mendocino",
            "hawk point",
            "strix",
            "780m",
            "760m",
            "740m",
            "680m",
            "660m",
            "610m",
            "880m",
            "890m",
            "gcn-5",
        ]
        .iter()
        .any(|needle| text.contains(needle))
            || (text.contains("vega")
                && !text.contains("rx vega")
                && !text.contains("radeon vii"));
        let is_amd_discrete = !is_amd_apu
            && ([
                "radeon rx",
                "rx 5",
                "rx 6",
                "rx 7",
                "rx 8",
                "rx 9",
                "radeon pro",
                "radeon vii",
                "rx vega",
                "firepro",
                "navi 21",
                "navi 22",
                "navi 23",
                "navi 31",
                "navi 32",
                "navi 33",
            ]
            .iter()
            .any(|needle| text.contains(needle)));
        if is_amd_discrete {
            return true;
        }

        let is_intel_discrete_arc = [
            "arc a7",
            "arc a580",
            "arc b5",
            "a770",
            "a750",
            "a580",
            "b580",
            "b570",
        ]
        .iter()
        .any(|needle| text.contains(needle))
            || ((arch == "xe-hpg" || arch == "xe2-hpg")
                && !text.contains("140v")
                && !text.contains("130v")
                && !text.contains("integrated")
                && self.max_buffer_size >= 1_073_741_824
                && self.device_memory_gib.unwrap_or(16.0) > 8.0);
        if is_intel_discrete_arc {
            return true;
        }

        let is_apple_workstation = [
            "m1 pro", "m1 max", "m1 ultra", "m2 pro", "m2 max", "m2 ultra", "m3 pro", "m3 max",
            "m3 ultra", "m4 pro", "m4 max", "m4 ultra",
        ]
        .iter()
        .any(|needle| text.contains(needle))
            || ((vendor.contains("apple") || arch.contains("metal-3") || arch.contains("common-3"))
                && self.max_texture_dimension_2d >= 16384
                && self.max_buffer_size >= 1_073_741_824);
        if is_apple_workstation {
            return true;
        }

        // Privacy-masked Chrome/Firefox WebGPU adapters leave vendor/device/description blank.
        // Classify strictly on verified hardware limits + modern shader feature support.
        let masked_identity = self.device.trim().is_empty() && self.description.trim().is_empty();
        let high_hw_limits = self.max_buffer_size >= 1_073_741_824
            && self.max_storage_buffer_binding_size >= 134_217_728
            && self.max_compute_workgroup_size_x >= 256
            && (self.supports_f16
                || self.supports_subgroups
                || self.supports_timestamp_query
                || self.supports_bc
                || self.supports_astc);
        masked_identity && high_hw_limits
    }

    /// Detect integrated, shared-memory, mobile-SoC, software-fallback, or privacy-masked
    /// laptop/desktop GPUs. Fail-safe: any adapter lacking a positive [`Self::has_discrete_gpu_signature`]
    /// defaults to `TierB` (`true`) so Dell Intel iGPUs, AMD Ryzen APUs with masked `adapter.info`,
    /// and Mesa/headless adapters can never be promoted to 4-cascade shadow + froxel-fog `TierA`.
    pub(crate) fn is_integrated_or_shared_laptop_gpu(&self) -> bool {
        if self.is_software_or_fallback() {
            return true;
        }
        !self.has_discrete_gpu_signature()
    }

    /// Map probed hardware facts into canonical [`super::super::anvil_output_guard::AnvilAdapterLimits`]
    /// so `DeviceTier` and `AnvilHostProfile` (`H0..=H5`) share one hardware capability authority.
    pub(crate) fn to_anvil_adapter_limits(
        &self,
        selected_backend: Option<&str>,
        is_mobile: bool,
    ) -> super::super::anvil_output_guard::AnvilAdapterLimits {
        use super::super::anvil_output_guard::AnvilAdapterLimits;
        if selected_backend == Some("webgl2") {
            let mut l = AnvilAdapterLimits::webgl2_safe();
            if self.max_texture_dimension_2d > 0 {
                l.max_texture_dimension_2d = self.max_texture_dimension_2d.clamp(1024, 4096);
            }
            return l;
        }
        if self.is_software_or_fallback() {
            return AnvilAdapterLimits::webgpu_compat();
        }
        if is_mobile {
            let mut l = if self.supports_subgroups || self.max_texture_dimension_2d >= 8192 || !self.probed {
                AnvilAdapterLimits::mobile_tile()
            } else {
                AnvilAdapterLimits::webgpu_compat()
            };
            if self.max_texture_dimension_2d > 0 {
                l.max_texture_dimension_2d = self.max_texture_dimension_2d.clamp(4096, 8192);
            }
            if self.max_storage_buffers_per_shader_stage > 0 {
                l.max_storage_buffers_per_shader_stage =
                    self.max_storage_buffers_per_shader_stage.max(4);
            }
            return l;
        }
        if self.is_integrated_or_shared_laptop_gpu() {
            let mut l = AnvilAdapterLimits::desktop_integrated();
            if self.max_texture_dimension_2d > 0 {
                l.max_texture_dimension_2d = self.max_texture_dimension_2d.max(16384);
            }
            if self.max_storage_buffers_per_shader_stage > 0 {
                l.max_storage_buffers_per_shader_stage =
                    self.max_storage_buffers_per_shader_stage.max(8);
            }
            if self.max_compute_workgroup_size_x > 0 {
                l.max_compute_workgroup_size_x =
                    self.max_compute_workgroup_size_x.clamp(128, 256);
            }
            l.supports_f16 = self.supports_f16 || !self.probed;
            return l;
        }
        if self.max_texture_dimension_2d >= 32768
            && self.max_storage_buffers_per_shader_stage >= 32
            && self.max_compute_workgroup_size_x >= 512
        {
            return AnvilAdapterLimits::workstation_ultra();
        }
        let mut l = AnvilAdapterLimits::desktop_discrete();
        if self.max_texture_dimension_2d > 0 {
            l.max_texture_dimension_2d = self.max_texture_dimension_2d.max(16384);
        }
        if self.max_storage_buffers_per_shader_stage > 0 {
            l.max_storage_buffers_per_shader_stage =
                self.max_storage_buffers_per_shader_stage.max(16);
        }
        l
    }
}
