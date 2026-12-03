use super::*;

#[cfg(not(target_arch = "wasm32"))]
impl AnvilSpecializerProfile {
    pub fn from_pci_and_np64(
        vendor_id: u16,
        device_id: u16,
        np64_bytes: Option<&[u8]>,
    ) -> Result<Self, String> {
        let hints = anvil_gpu::hints_for_pci(vendor_id, device_id);
        let memory_route = match hints.memory_route {
            anvil_core::MemoryRoute::UnifiedZeroCopyHost => "unified-zero-copy-host",
            anvil_core::MemoryRoute::DiscretePcieDma => "discrete-pcie-dma",
            anvil_core::MemoryRoute::CpuCacheCoherent => "cpu-cache-coherent",
            anvil_core::MemoryRoute::DedicatedAccelerator => "dedicated-accelerator",
        }
        .to_string();

        let (iommu_present, gpu_device_uuid_present, attestation_tier, vault_eligible) =
            if let Some(bytes) = np64_bytes {
                let profile = qualia_core_db::identity::anvil_policy::parse_node_profile(bytes)
                    .map_err(|e| format!("Invalid Anvil NodeProfile64: {e:?}"))?;
                let facts = qualia_core_db::identity::anvil_policy::facts_from_profile(
                    &profile, true,
                );
                (
                    facts.iommu_present,
                    facts.gpu_device_uuid.iter().any(|b| *b != 0),
                    Some(facts.attestation_tier),
                    facts.profile_supports_attestation(),
                )
            } else {
                (false, false, None, false)
            };

        Ok(Self {
            vendor_id,
            device_id,
            workgroup_size: hints.workgroup_size,
            simd_width: hints.simd_width,
            use_dp4a: hints.use_dp4a,
            use_coop_matrix: hints.use_coop_matrix,
            use_hw_rt: hints.use_hw_rt,
            memory_route,
            iommu_present,
            gpu_device_uuid_present,
            attestation_tier,
            hardware_attested_vault_eligible: vault_eligible,
        })
    }
}

pub fn probe_local_host_selection() -> AcceleratorSelectionPlan {
    let topo = qualia_core_db::net::host_topology::probe_host_topology();
    let plan = qualia_core_db::inference::inference_path_selector::resolve_inference_path_plan();
    let first = topo.adapters.first();
    let vendor = first
        .map(|a| {
            let v = GpuVendorHint::from_pci_vendor(a.vendor);
            if v == GpuVendorHint::Other {
                GpuVendorHint::from_adapter_name(&a.name)
            } else {
                v
            }
        })
        .unwrap_or(GpuVendorHint::Other);
    let np64 = qualia_core_db::identity::anvil_policy::default_node_profile_path()
        .and_then(|p| std::fs::read(p).ok());
    let anvil = first.and_then(|a| {
        AnvilSpecializerProfile::from_pci_and_np64(
            a.vendor as u16,
            a.device as u16,
            np64.as_deref(),
        )
        .ok()
    });
    let cuda_available = matches!(
        plan.compute_lane,
        qualia_core_db::inference::inference_path_selector::ComputeLane::CudaAccelerated
    );
    let measured_winner = plan
        .wgpu_backend
        .as_deref()
        .and_then(AcceleratorBackend::from_token);
    let os = HostOsTarget::current();
    let input = AcceleratorProbeInput {
        os,
        vendor,
        vulkan_available: topo.adapters.iter().any(|a| a.backend.eq_ignore_ascii_case("vulkan"))
            || !matches!(os, HostOsTarget::MacOs | HostOsTarget::Ios),
        cuda_available,
        metal_available: matches!(os, HostOsTarget::MacOs | HostOsTarget::Ios)
            || topo.adapters.iter().any(|a| a.backend.eq_ignore_ascii_case("metal")),
        dx12_available: matches!(os, HostOsTarget::Windows)
            || topo.adapters.iter().any(|a| a.backend.eq_ignore_ascii_case("dx12")),
        npu_available: false,
        paired_4242_online: false,
        paired_4242_backend: None,
        paired_4242_compute_lane: None,
        webgpu_available: false,
        webgl2_available: false,
        measured_winner,
        anvil,
    };
    select_accelerator(&input)
}
