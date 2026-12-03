//! Anvil-routed native accelerator selection and Etalon/WASM fallback policy.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use serde::{Deserialize, Serialize};

#[cfg(all(not(target_arch = "wasm32"), feature = "qualia-runtime"))]
#[path = "native_accelerator_probe.rs"]
mod probe;

#[cfg(all(not(target_arch = "wasm32"), feature = "qualia-runtime"))]
pub use probe::probe_local_host_selection;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HostOsTarget {
    MacOs,
    Ios,
    Windows,
    Linux,
    Android,
    WebAssembly,
}

impl HostOsTarget {
    pub fn current() -> Self {
        if cfg!(target_arch = "wasm32") {
            Self::WebAssembly
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "android") {
            Self::Android
        } else {
            Self::Linux
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MacOs => "macos",
            Self::Ios => "ios",
            Self::Windows => "windows",
            Self::Linux => "linux",
            Self::Android => "android",
            Self::WebAssembly => "wasm32",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GpuVendorHint {
    Nvidia,
    Amd,
    Intel,
    Apple,
    Other,
}

impl GpuVendorHint {
    pub const fn from_pci_vendor(vendor_id: u32) -> Self {
        match vendor_id {
            0x10DE => Self::Nvidia,
            0x1002 | 0x1022 => Self::Amd,
            0x8086 => Self::Intel,
            0x106B => Self::Apple,
            _ => Self::Other,
        }
    }

    pub fn from_adapter_name(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        if lower.contains("nvidia") || lower.contains("geforce") || lower.contains("rtx") {
            Self::Nvidia
        } else if lower.contains("amd") || lower.contains("radeon") {
            Self::Amd
        } else if lower.contains("intel") || lower.contains("arc") || lower.contains("iris") {
            Self::Intel
        } else if lower.contains("apple") {
            Self::Apple
        } else {
            Self::Other
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AcceleratorBackend {
    Metal,
    Vulkan,
    Cuda,
    Dx12,
    Npu,
    #[serde(rename = "webgpu")]
    WasmWebGpu,
    #[serde(rename = "webgl2")]
    WasmWebGl2,
    CpuFallback,
}

impl AcceleratorBackend {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Metal => "metal",
            Self::Vulkan => "vulkan",
            Self::Cuda => "cuda",
            Self::Dx12 => "dx12",
            Self::Npu => "npu",
            Self::WasmWebGpu => "webgpu",
            Self::WasmWebGl2 => "webgl2",
            Self::CpuFallback => "cpu-fallback",
        }
    }

    pub fn from_token(token: &str) -> Option<Self> {
        match token.trim().to_ascii_lowercase().as_str() {
            "metal" | "mtl" => Some(Self::Metal),
            "vulkan" | "vk" => Some(Self::Vulkan),
            "cuda" | "cuda-tc" | "cuda-accelerated" | "cuda_lane" => Some(Self::Cuda),
            "dx12" | "d3d12" | "directx12" => Some(Self::Dx12),
            "npu" => Some(Self::Npu),
            "webgpu" | "browser-webgpu" => Some(Self::WasmWebGpu),
            "webgl2" | "gl" => Some(Self::WasmWebGl2),
            "cpu" | "cpu-fallback" => Some(Self::CpuFallback),
            _ => None,
        }
    }

    pub const fn is_native_hardware(self) -> bool {
        matches!(
            self,
            Self::Metal | Self::Vulkan | Self::Cuda | Self::Dx12 | Self::Npu
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExecutionRuntimeKind {
    NativeDirect,
    NativePaired4242,
    StandaloneWasmFallback,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnvilSpecializerProfile {
    pub vendor_id: u16,
    pub device_id: u16,
    pub workgroup_size: u16,
    pub simd_width: u16,
    pub use_dp4a: bool,
    pub use_coop_matrix: bool,
    pub use_hw_rt: bool,
    pub memory_route: String,
    pub iommu_present: bool,
    pub gpu_device_uuid_present: bool,
    pub attestation_tier: Option<u8>,
    pub hardware_attested_vault_eligible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceleratorProbeInput {
    pub os: HostOsTarget,
    pub vendor: GpuVendorHint,
    pub vulkan_available: bool,
    pub cuda_available: bool,
    pub metal_available: bool,
    pub dx12_available: bool,
    pub npu_available: bool,
    pub paired_4242_online: bool,
    pub paired_4242_backend: Option<AcceleratorBackend>,
    pub paired_4242_compute_lane: Option<AcceleratorBackend>,
    pub webgpu_available: bool,
    pub webgl2_available: bool,
    pub measured_winner: Option<AcceleratorBackend>,
    pub anvil: Option<AnvilSpecializerProfile>,
}

impl Default for AcceleratorProbeInput {
    fn default() -> Self {
        let os = HostOsTarget::current();
        Self {
            os,
            vendor: GpuVendorHint::Other,
            vulkan_available: !matches!(os, HostOsTarget::WebAssembly | HostOsTarget::MacOs | HostOsTarget::Ios),
            cuda_available: false,
            metal_available: matches!(os, HostOsTarget::MacOs | HostOsTarget::Ios),
            dx12_available: matches!(os, HostOsTarget::Windows),
            npu_available: false,
            paired_4242_online: false,
            paired_4242_backend: None,
            paired_4242_compute_lane: None,
            webgpu_available: matches!(os, HostOsTarget::WebAssembly),
            webgl2_available: matches!(os, HostOsTarget::WebAssembly),
            measured_winner: None,
            anvil: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceleratorSelectionPlan {
    pub runtime_kind: ExecutionRuntimeKind,
    pub execution_mode: String,
    pub wasm_active: bool,
    pub primary_backend: AcceleratorBackend,
    pub compute_lane: Option<AcceleratorBackend>,
    pub fallback_chain: Vec<AcceleratorBackend>,
    pub routed_by: String,
    pub anvil: Option<AnvilSpecializerProfile>,
    pub rationale: String,
}

fn push_unique(chain: &mut Vec<AcceleratorBackend>, backend: AcceleratorBackend) {
    if !chain.contains(&backend) {
        chain.push(backend);
    }
}

/// Select the fastest Anvil/Etalon backend; WASM fallback runs only on `wasm32` when unpaired.
pub fn select_accelerator(input: &AcceleratorProbeInput) -> AcceleratorSelectionPlan {
    if input.os == HostOsTarget::WebAssembly {
        if input.paired_4242_online {
            let primary = input
                .paired_4242_backend
                .filter(|b| b.is_native_hardware())
                .unwrap_or(AcceleratorBackend::Vulkan);
            let compute_lane = input
                .paired_4242_compute_lane
                .filter(|b| b.is_native_hardware())
                .or_else(|| (input.cuda_available || primary == AcceleratorBackend::Cuda).then_some(AcceleratorBackend::Cuda));
            let mut fallback = vec![primary];
            push_unique(&mut fallback, AcceleratorBackend::Vulkan);
            return AcceleratorSelectionPlan {
                runtime_kind: ExecutionRuntimeKind::NativePaired4242,
                execution_mode: "native-connected".into(),
                wasm_active: false,
                primary_backend: primary,
                compute_lane,
                fallback_chain: fallback,
                routed_by: "port-4242-anvil-native".into(),
                anvil: input.anvil.clone(),
                rationale: "Browser connected to paired 127.0.0.1:4242 native daemon; WASM disabled".into(),
            };
        }
        let mut chain = Vec::new();
        if input.webgpu_available {
            push_unique(&mut chain, AcceleratorBackend::WasmWebGpu);
        }
        if input.webgl2_available {
            push_unique(&mut chain, AcceleratorBackend::WasmWebGl2);
        }
        push_unique(&mut chain, AcceleratorBackend::CpuFallback);
        return AcceleratorSelectionPlan {
            runtime_kind: ExecutionRuntimeKind::StandaloneWasmFallback,
            execution_mode: "standalone-wasm-fallback".into(),
            wasm_active: true,
            primary_backend: chain[0],
            compute_lane: None,
            fallback_chain: chain,
            routed_by: "wasm32-no-local-runtime-fallback".into(),
            anvil: input.anvil.clone(),
            rationale: "No local native :4242 runtime reachable; running bounded WASM fallback".into(),
        };
    }

    let mut chain = Vec::new();
    if let Some(winner) = input.measured_winner.filter(|b| b.is_native_hardware()) {
        if winner != AcceleratorBackend::Cuda {
            push_unique(&mut chain, winner);
        }
    }
    match input.os {
        HostOsTarget::MacOs | HostOsTarget::Ios => {
            if input.metal_available {
                push_unique(&mut chain, AcceleratorBackend::Metal);
            }
            if input.vulkan_available {
                push_unique(&mut chain, AcceleratorBackend::Vulkan);
            }
        }
        HostOsTarget::Windows => {
            if input.vulkan_available {
                push_unique(&mut chain, AcceleratorBackend::Vulkan);
            }
            if input.dx12_available {
                push_unique(&mut chain, AcceleratorBackend::Dx12);
            }
        }
        HostOsTarget::Linux | HostOsTarget::Android | HostOsTarget::WebAssembly => {
            if input.vulkan_available {
                push_unique(&mut chain, AcceleratorBackend::Vulkan);
            }
        }
    }
    if input.cuda_available && input.vendor == GpuVendorHint::Nvidia && chain.is_empty() {
        push_unique(&mut chain, AcceleratorBackend::Cuda);
    }
    if input.npu_available {
        push_unique(&mut chain, AcceleratorBackend::Npu);
    }
    push_unique(&mut chain, AcceleratorBackend::CpuFallback);

    let compute_lane = if input.vendor == GpuVendorHint::Nvidia && input.cuda_available {
        Some(AcceleratorBackend::Cuda)
    } else if input.measured_winner == Some(AcceleratorBackend::Cuda) && input.cuda_available {
        Some(AcceleratorBackend::Cuda)
    } else {
        None
    };

    let (runtime_kind, execution_mode, routed_by) = if input.paired_4242_online {
        (ExecutionRuntimeKind::NativePaired4242, "native-connected", "port-4242-anvil-native")
    } else {
        (ExecutionRuntimeKind::NativeDirect, "native-direct", "anvil+etalon-wgsl-forge")
    };

    AcceleratorSelectionPlan {
        runtime_kind,
        execution_mode: execution_mode.into(),
        wasm_active: false,
        primary_backend: chain[0],
        compute_lane,
        fallback_chain: chain,
        routed_by: routed_by.into(),
        anvil: input.anvil.clone(),
        rationale: format!(
            "Anvil/Etalon native routing on {} ({:?}) with wasm_active=false",
            input.os.as_str(),
            input.vendor
        ),
    }
}

#[cfg(test)]
#[path = "native_accelerator_tests.rs"]
mod tests;
