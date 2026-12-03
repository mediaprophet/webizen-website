use super::*;

#[test]
fn apple_silicon_selects_metal_without_wasm() {
    let plan = select_accelerator(&AcceleratorProbeInput {
        os: HostOsTarget::MacOs,
        vendor: GpuVendorHint::Apple,
        metal_available: true,
        vulkan_available: true,
        dx12_available: false,
        ..Default::default()
    });
    assert!(!plan.wasm_active);
    assert_eq!(plan.primary_backend, AcceleratorBackend::Metal);
    assert_eq!(plan.runtime_kind, ExecutionRuntimeKind::NativeDirect);
}

#[test]
fn nvidia_windows_or_linux_selects_vulkan_plus_cuda_lane() {
    let plan = select_accelerator(&AcceleratorProbeInput {
        os: HostOsTarget::Linux,
        vendor: GpuVendorHint::Nvidia,
        vulkan_available: true,
        cuda_available: true,
        dx12_available: false,
        ..Default::default()
    });
    assert!(!plan.wasm_active);
    assert_eq!(plan.primary_backend, AcceleratorBackend::Vulkan);
    assert_eq!(plan.compute_lane, Some(AcceleratorBackend::Cuda));
}

#[test]
fn amd_or_intel_windows_prioritizes_vulkan_and_dx12() {
    let vk = select_accelerator(&AcceleratorProbeInput {
        os: HostOsTarget::Windows,
        vendor: GpuVendorHint::Amd,
        vulkan_available: true,
        dx12_available: true,
        ..Default::default()
    });
    assert_eq!(vk.primary_backend, AcceleratorBackend::Vulkan);
    assert!(vk.fallback_chain.contains(&AcceleratorBackend::Dx12));
    assert!(!vk.wasm_active);

    let dx_measured = select_accelerator(&AcceleratorProbeInput {
        os: HostOsTarget::Windows,
        vendor: GpuVendorHint::Intel,
        vulkan_available: true,
        dx12_available: true,
        measured_winner: Some(AcceleratorBackend::Dx12),
        ..Default::default()
    });
    assert_eq!(dx_measured.primary_backend, AcceleratorBackend::Dx12);
    assert!(!dx_measured.wasm_active);
}

#[test]
fn wasm_target_disables_wasm_when_paired_with_4242_and_falls_back_only_when_unpaired() {
    let paired = select_accelerator(&AcceleratorProbeInput {
        os: HostOsTarget::WebAssembly,
        paired_4242_online: true,
        paired_4242_backend: Some(AcceleratorBackend::Vulkan),
        paired_4242_compute_lane: Some(AcceleratorBackend::Cuda),
        webgpu_available: true,
        webgl2_available: true,
        ..Default::default()
    });
    assert!(!paired.wasm_active);
    assert_eq!(paired.execution_mode, "native-connected");
    assert_eq!(paired.primary_backend, AcceleratorBackend::Vulkan);
    assert_eq!(paired.compute_lane, Some(AcceleratorBackend::Cuda));

    let unpaired_webgpu = select_accelerator(&AcceleratorProbeInput {
        os: HostOsTarget::WebAssembly,
        paired_4242_online: false,
        webgpu_available: true,
        webgl2_available: true,
        ..Default::default()
    });
    assert!(unpaired_webgpu.wasm_active);
    assert_eq!(unpaired_webgpu.execution_mode, "standalone-wasm-fallback");
    assert_eq!(unpaired_webgpu.primary_backend, AcceleratorBackend::WasmWebGpu);

    let unpaired_webgl2 = select_accelerator(&AcceleratorProbeInput {
        os: HostOsTarget::WebAssembly,
        paired_4242_online: false,
        webgpu_available: false,
        webgl2_available: true,
        ..Default::default()
    });
    assert!(unpaired_webgl2.wasm_active);
    assert_eq!(unpaired_webgl2.primary_backend, AcceleratorBackend::WasmWebGl2);
}

#[cfg(all(not(target_arch = "wasm32"), feature = "qualia-runtime"))]
#[test]
fn anvil_specializer_parses_pci_and_node_profile64() {
    let mut ctx = anvil_core::AnvilContext::empty();
    ctx.capabilities.isolation = anvil_core::ISO_VTD_IOMMU;
    ctx.attestation_tier = anvil_core::AttestationTier::DieSerial;
    ctx.bind_gpu_device_uuid([0x42; 16]);
    let profile = anvil_core::NodeProfile64::from_context(&ctx, 0x10DE, 0x2531, 0x00A1, true);
    let spec =
        AnvilSpecializerProfile::from_pci_and_np64(0x10DE, 0x2531, Some(&profile.to_bytes()))
            .unwrap();
    assert_eq!(spec.workgroup_size, 256);
    assert!(spec.use_coop_matrix);
    assert!(spec.iommu_present);
    assert!(spec.gpu_device_uuid_present);
    assert!(spec.hardware_attested_vault_eligible);
}

#[cfg(all(not(target_arch = "wasm32"), feature = "qualia-runtime"))]
#[test]
fn local_host_probe_and_platform_neutral_proof_checks_succeed() {
    let plan = probe_local_host_selection();
    assert!(!plan.wasm_active);
    assert!(plan.primary_backend.is_native_hardware() || plan.primary_backend == AcceleratorBackend::CpuFallback);

    let checks = crate::proof::checks();
    assert_eq!(checks["failed"], 0, "{checks}");

    let mut cam = crate::policy::Camera {
        yaw: 0.25,
        pitch: -0.1,
        zoom: 12.0,
        target: [0.0, 1.0, 0.0],
    };
    assert!(cam.validate().is_ok());
    cam.zoom = -1.0;
    assert!(cam.validate().is_err());
}
