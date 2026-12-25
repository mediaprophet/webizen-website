//! Output Adaptation Inspector (`OUT-01..06`) & Anvil host profile snapshot reader.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::runtime::anvil_output_guard::{
    select_anvil_host_profile, AnvilAdapterLimits, AnvilHostProfile, ITU_BT1702_HARDING_CEILING_HZ,
};

pub(super) struct ModeSpec {
    pub(super) code: &'static str,
    pub(super) label: &'static str,
    pub(super) kernel_spec: &'static str,
    pub(super) min_profile: AnvilHostProfile,
    pub(super) req_tu: u32,
    pub(super) req_dim: u32,
    pub(super) req_storage: u32,
    pub(super) req_compute: bool,
    pub(super) req_fs_storage: bool,
    pub(super) notes: &'static str,
}

pub(super) const MODE_SPECS: [ModeSpec; 6] = [
    ModeSpec {
        code: "OUT-01", label: "OUT-01 · Rec.2020 HDR / AgX + IGN",
        kernel_spec: "etalon.out.aces_spectral_gamut_tonemap",
        min_profile: AnvilHostProfile::H1WebGpuCompat,
        req_tu: 2, req_dim: 1024, req_storage: 0, req_compute: false, req_fs_storage: false,
        notes: "CIE XYZ -> Rec.2020 with AgX/ACES/PBR-Neutral & IGN dither. H1+ runs native HDR10/HLG; H0 falls back to SDR sRGB.",
    },
    ModeSpec {
        code: "OUT-02", label: "OUT-02 · Fulldome Fisheye",
        kernel_spec: "etalon.out.exhibition_fulldome_equirect_ledwall",
        min_profile: AnvilHostProfile::H2MobileTile,
        req_tu: 4, req_dim: 4096, req_storage: 0, req_compute: false, req_fs_storage: false,
        notes: "Equidistant/orthographic fulldome ray remap & ICVFX wall frustum. Prefers H2+ (>= 4096 px) & >= 48 march steps.",
    },
    ModeSpec {
        code: "OUT-03", label: "OUT-03 · Plenoptic Quilt / SLM",
        kernel_spec: "etalon.out.plenoptic_5d_quilt_and_slm_cgh",
        min_profile: AnvilHostProfile::H3DesktopIntegrated,
        req_tu: 32, req_dim: 8192, req_storage: 8, req_compute: true, req_fs_storage: true,
        notes: "Multi-view light-field quilt & SLM angular-spectrum CGH. Demands H3+ compute, fragment storage, & >= 8192 px surfaces.",
    },
    ModeSpec {
        code: "OUT-04", label: "OUT-04 · Foveated XR + Chromatic Dispersion",
        kernel_spec: "etalon.out.temporal_upsample_foveated_xr",
        min_profile: AnvilHostProfile::H2MobileTile,
        req_tu: 16, req_dim: 4096, req_storage: 4, req_compute: true, req_fs_storage: false,
        notes: "Gaze-centred radial foveation with lateral R/G/B chromatic dispersion pre-compensation. Needs H2+ compute & >= 16 TUs.",
    },
    ModeSpec {
        code: "OUT-05", label: "OUT-05 · ITU-R BT.1702 Harding < 3.0 Hz Flash Guard",
        kernel_spec: "etalon.out.sensory_overload_duty_of_care_filter",
        min_profile: AnvilHostProfile::H0WebGl2Safe,
        req_tu: 2, req_dim: 1024, req_storage: 0, req_compute: false, req_fs_storage: false,
        notes: "Mandatory ITU-R BT.1702 (< 3.0 Hz) luminance & saturated-red guard across global + 2x2 quadrants on every tier H0..H5.",
    },
    ModeSpec {
        code: "OUT-06", label: "OUT-06 · WebGL2 14-TU Morton Z-Order Atlas",
        kernel_spec: "etalon.out.webgl2_single_tu_compat_atlas",
        min_profile: AnvilHostProfile::H0WebGl2Safe,
        req_tu: 1, req_dim: 2048, req_storage: 0, req_compute: false, req_fs_storage: false,
        notes: "14-TU WebGL2 compat atlas packing 2x2 EMF lanes via 2D Morton Z-order & 0.5 px gutter clamp. Active on H0; usable everywhere.",
    },
];

#[derive(Clone, Copy)]
pub(super) enum HardingStimulus {
    GentleDawn1Hz,
    FullFrame6Hz,
    LocalizedQuadrant12Hz,
    SaturatedRed6Hz,
}

pub(super) const STIMULI: [(HardingStimulus, &str, &str); 4] = [
    (HardingStimulus::GentleDawn1Hz, "gentle_dawn", "1.0 Hz Gentle Dawn"),
    (HardingStimulus::FullFrame6Hz, "full_6hz", "6.0 Hz Full-Frame Strobe"),
    (HardingStimulus::LocalizedQuadrant12Hz, "quadrant_12hz", "12.0 Hz Localised 25% Quadrant Strobe"),
    (HardingStimulus::SaturatedRed6Hz, "red_6hz", "6.0 Hz Saturated-Red Isoluminant Flash"),
];

pub(super) struct ActiveHostSnapshot {
    pub(super) profile: AnvilHostProfile,
    pub(super) profile_label: String,
    pub(super) fidelity_tier: u64,
    pub(super) assurance_class: u64,
    pub(super) max_tu: u32,
    pub(super) max_dim: u32,
    pub(super) max_storage: u32,
    pub(super) compute: bool,
    pub(super) fs_storage: bool,
    pub(super) simd_width: u32,
    pub(super) override_count: u64,
    pub(super) morton_enabled: bool,
    pub(super) allocated_tiles: u64,
    pub(super) tile_capacity: u64,
    pub(super) harding_obs_hz: f64,
    pub(super) harding_max_hz: f64,
    pub(super) harding_clamped: u64,
    pub(super) harding_total: u64,
    pub(super) harding_req_luma: f64,
    pub(super) harding_emit_luma: f64,
    pub(super) from_live_receipt: bool,
}

pub(super) fn read_active_host_snapshot(state: &Lab) -> ActiveHostSnapshot {
    let receipt = state
        .try_borrow()
        .ok()
        .and_then(|lab| lab.world.try_borrow().ok().map(|w| w.receipt.clone()))
        .unwrap_or(Value::Null);
    let guard = &receipt["anvil_output_guard"];
    if guard.is_object() {
        let profile = match guard["anvil_hw_profile_u32"].as_u64().unwrap_or(1) {
            0 => AnvilHostProfile::H0WebGl2Safe,
            1 => AnvilHostProfile::H1WebGpuCompat,
            2 => AnvilHostProfile::H2MobileTile,
            3 => AnvilHostProfile::H3DesktopIntegrated,
            4 => AnvilHostProfile::H4DesktopDiscrete,
            _ => AnvilHostProfile::H5WorkstationUltra,
        };
        let morton = &guard["morton_atlas"];
        let harding = &guard["out05_harding"];
        return ActiveHostSnapshot {
            profile,
            profile_label: guard["hw_profile"].as_str().unwrap_or(profile.as_str()).to_string(),
            fidelity_tier: guard["fidelity_tier"].as_u64().unwrap_or(u64::from(profile.default_fidelity_tier())),
            assurance_class: guard["assurance_class"].as_u64().unwrap_or(3),
            max_tu: guard["max_texture_units"].as_u64().unwrap_or(u64::from(profile.default_max_texture_units())) as u32,
            max_dim: guard["max_texture_dimension_2d"].as_u64().unwrap_or(4096) as u32,
            max_storage: guard["max_storage_buffers"].as_u64().unwrap_or(0) as u32,
            compute: guard["compute_enabled"].as_bool().unwrap_or(false),
            fs_storage: guard["supports_fragment_storage_buffers"].as_bool().unwrap_or(false),
            simd_width: guard["simd_width_override"].as_f64().unwrap_or(0.0) as u32,
            override_count: guard["canonical_override_count"].as_u64().unwrap_or(18),
            morton_enabled: morton["enabled"].as_bool().unwrap_or(false),
            allocated_tiles: morton["allocated_tiles"].as_u64().unwrap_or(0),
            tile_capacity: morton["tile_capacity"].as_u64().unwrap_or(16),
            harding_obs_hz: harding["observed_flash_hz"].as_f64().unwrap_or(0.0),
            harding_max_hz: harding["max_flash_hz"].as_f64().unwrap_or(f64::from(ITU_BT1702_HARDING_CEILING_HZ) - 0.05),
            harding_clamped: harding["clamped_frames"].as_u64().unwrap_or(0),
            harding_total: harding["total_frames"].as_u64().unwrap_or(0),
            harding_req_luma: harding["requested_luminance"].as_f64().unwrap_or(0.0),
            harding_emit_luma: harding["emitted_luminance"].as_f64().unwrap_or(0.0),
            from_live_receipt: true,
        };
    }

    let limits = match (
        receipt["renderer"].as_str().unwrap_or(""),
        receipt["is_mobile"].as_bool().unwrap_or(false),
        receipt["tier_budget"]["max_texture_dim"].as_u64().unwrap_or(0) as u32,
        receipt["shader_pipeline"]["hdr_scene_rgba16f"].as_bool().unwrap_or(false),
        receipt["shader_pipeline"]["temporal_cie_xyz_ready"].as_bool().unwrap_or(false),
    ) {
        ("webgl2", _, max_dim, _, _) => {
            let mut l = AnvilAdapterLimits::webgl2_safe();
            if max_dim > 0 { l.max_texture_dimension_2d = max_dim; }
            l
        }
        ("webgpu", true, _, _, true) => AnvilAdapterLimits::mobile_tile(),
        ("webgpu", true, _, _, false) => AnvilAdapterLimits::webgpu_compat(),
        ("webgpu", false, d, true, true) if d >= 32768 => AnvilAdapterLimits::workstation_ultra(),
        ("webgpu", false, _, true, true) => AnvilAdapterLimits::desktop_native(),
        ("webgpu", false, _, _, true) => AnvilAdapterLimits::desktop_integrated(),
        ("webgpu", false, d, _, _) => AnvilAdapterLimits::from_core_limits(d.max(4096), 8, false, false),
        _ => AnvilAdapterLimits::default(),
    };
    let ov = select_anvil_host_profile(&limits);
    ActiveHostSnapshot {
        profile: ov.profile, profile_label: ov.profile.as_str().to_string(),
        fidelity_tier: u64::from(ov.fidelity_tier), assurance_class: u64::from(ov.assurance_class),
        max_tu: ov.max_texture_units, max_dim: ov.max_texture_dimension_2d,
        max_storage: ov.max_storage_buffers_per_shader_stage, compute: ov.compute_enabled,
        fs_storage: ov.profile.supports_fragment_storage_buffers(), simd_width: ov.subgroup_size,
        override_count: 18, morton_enabled: ov.morton_atlas_enabled, allocated_tiles: 0,
        tile_capacity: 16, harding_obs_hz: 0.0, harding_max_hz: f64::from(ov.harding_max_flash_hz),
        harding_clamped: 0, harding_total: 0, harding_req_luma: 0.0, harding_emit_luma: 0.0,
        from_live_receipt: false,
    }
}

pub(super) fn render_output_inspector(state: &Lab) -> Result<(), JsValue> {
    let Some(host_el) = doc().get_element_by_id("native-output-inspector") else { return Ok(()); };
    host_el.set_text_content(None);
    let selected_code = select_value("native-output-mode");
    let spec = MODE_SPECS.iter().find(|m| m.code == selected_code).unwrap_or(&MODE_SPECS[0]);
    let active = read_active_host_snapshot(state);

    let (tier_ok, tu_ok, dim_ok) = (active.profile >= spec.min_profile, active.max_tu >= spec.req_tu, active.max_dim >= spec.req_dim);
    let stor_ok = active.max_storage >= spec.req_storage && (!spec.req_fs_storage || active.fs_storage);
    let comp_ok = !spec.req_compute || active.compute;
    let verdict = match spec.code {
        "OUT-06" if active.profile == AnvilHostProfile::H0WebGl2Safe => "Active WebGL2 H0 fallback (14-TU Morton packing enabled)",
        "OUT-06" => "Compatibility packing ready (native multi-TU also supported)",
        "OUT-01" if !tier_ok => "SDR fallback active on H0 (HDR Rec.2020 requires H1+)",
        "OUT-02" if !tier_ok => "Clamped projection on H0/H1 (full dome requires H2+)",
        _ if tier_ok && tu_ok && dim_ok && stor_ok && comp_ok => "Supported natively on active Anvil profile",
        _ => "Constrained on active GPU profile — fallback or higher tier required",
    };
    let source_label = if active.from_live_receipt { "world.receipt[\"anvil_output_guard\"]" } else { "Live adapter limits (awaiting frame 2 receipt)" };
    add(&host_el, "p", "", &format!(
        "{} — {verdict}. Active profile: {} (ANVIL_HW_PROFILE={}, fidelity {}, assurance class {}, SIMD {}, {} canonical overrides; source: {source_label}).",
        spec.code, active.profile_label, active.profile.as_u32(), active.fidelity_tier, active.assurance_class, active.simd_width, active.override_count
    ))?;
    add(&host_el, "p", "", spec.notes)?;

    let flag = |ok: bool| if ok { "Pass" } else { "Fallback / Below min" }.to_string();
    let rows = vec![
        vec!["Kernel spec".into(), spec.kernel_spec.into(), active.profile_label.clone(), verdict.into()],
        vec!["Minimum Anvil profile".into(), format!("{} (H{})", spec.min_profile.as_str(), spec.min_profile.as_u32()), format!("{} (H{})", active.profile_label, active.profile.as_u32()), flag(tier_ok)],
        vec!["Texture units".into(), format!(">= {} TU", spec.req_tu), format!("{} TU", active.max_tu), flag(tu_ok)],
        vec!["Max 2D texture dim".into(), format!(">= {} px", spec.req_dim), format!("{} px", active.max_dim), flag(dim_ok)],
        vec!["Storage buffers / FS".into(), format!(">= {} (FS: {})", spec.req_storage, if spec.req_fs_storage { "yes" } else { "opt" }), format!("{} (FS: {})", active.max_storage, active.fs_storage), flag(stor_ok)],
        vec!["Compute dispatch".into(), if spec.req_compute { "Required" } else { "Optional" }.into(), if active.compute { "Enabled" } else { "Disabled" }.into(), flag(comp_ok)],
        vec!["Live OUT-05 / OUT-06 receipt".into(), format!("Harding < {:.2} Hz; Morton 14-TU", ITU_BT1702_HARDING_CEILING_HZ), format!("{:.2}/{:.2} Hz ({}/{} clamped · Y {:.3}->{:.3}) · Morton={} ({}/{})", active.harding_obs_hz, active.harding_max_hz, active.harding_clamped, active.harding_total, active.harding_req_luma, active.harding_emit_luma, active.morton_enabled, active.allocated_tiles, active.tile_capacity), if active.from_live_receipt { "Live" } else { "Pending" }.into()],
    ];
    table(&host_el, &["Capability", "Mode requirement", "Active visitor GPU", "Status"], &rows)
}
