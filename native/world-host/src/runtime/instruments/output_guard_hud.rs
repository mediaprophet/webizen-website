//! Output Guard HUD: `OUT-01..06` Output Adaptation Inspector, `OUT-05` ITU-R BT.1702
//! Harding `< 3.0 Hz` Safe-Strobe Stress Test, and `OUT-06` Morton Z-Order 2D Atlas Explorer.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use crate::runtime::anvil_output_guard::{
    morton_decode_2d, morton_encode_2d, select_anvil_host_profile, AnvilAdapterLimits,
    AnvilHostProfile, ColorPrimaries, HardingFlashGuard, MortonAtlas2D,
    HARDING_DARKER_LUMA_CEILING, HARDING_MIN_LUMA_DELTA, HARDING_MIN_RED_DELTA,
    ITU_BT1702_HARDING_CEILING_HZ,
};
use std::fmt::Write as _;

const STRESS_FRAMES: usize = 24;
const STRESS_FPS: f64 = 24.0;

struct ModeSpec {
    code: &'static str,
    label: &'static str,
    kernel_spec: &'static str,
    min_profile: AnvilHostProfile,
    req_tu: u32,
    req_dim: u32,
    req_storage: u32,
    req_compute: bool,
    req_fs_storage: bool,
    notes: &'static str,
}

const MODE_SPECS: [ModeSpec; 6] = [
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

struct ActiveHostSnapshot {
    profile: AnvilHostProfile,
    profile_label: String,
    fidelity_tier: u64,
    assurance_class: u64,
    max_tu: u32,
    max_dim: u32,
    max_storage: u32,
    compute: bool,
    fs_storage: bool,
    simd_width: u32,
    override_count: u64,
    morton_enabled: bool,
    allocated_tiles: u64,
    tile_capacity: u64,
    harding_obs_hz: f64,
    harding_max_hz: f64,
    harding_clamped: u64,
    harding_total: u64,
    harding_req_luma: f64,
    harding_emit_luma: f64,
    from_live_receipt: bool,
}

fn read_active_host_snapshot(state: &Lab) -> ActiveHostSnapshot {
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

fn render_output_inspector(state: &Lab) -> Result<(), JsValue> {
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

#[derive(Clone, Copy)]
enum HardingStimulus { GentleDawn1Hz, FullFrame6Hz, LocalizedQuadrant12Hz, SaturatedRed6Hz }

const STIMULI: [(HardingStimulus, &str, &str); 4] = [
    (HardingStimulus::GentleDawn1Hz, "gentle_dawn", "1.0 Hz Gentle Dawn"),
    (HardingStimulus::FullFrame6Hz, "full_6hz", "6.0 Hz Full-Frame Strobe"),
    (HardingStimulus::LocalizedQuadrant12Hz, "quadrant_12hz", "12.0 Hz Localised 25% Quadrant Strobe"),
    (HardingStimulus::SaturatedRed6Hz, "red_6hz", "6.0 Hz Saturated-Red Isoluminant Flash"),
];

#[derive(Default)]
struct RawChannelCounter {
    init: bool,
    anchor_y: f32,
    last_luma_dir: i8,
    anchor_red_excess: f32,
    anchor_sat_red: bool,
    last_red_dir: i8,
    luma_transitions: u32,
    red_transitions: u32,
}

impl RawChannelCounter {
    fn observe(&mut self, rgb: [f32; 3]) {
        let y = ColorPrimaries::Bt709.relative_luminance(rgb);
        let red_excess = rgb[0].clamp(0.0, 1.0) - rgb[1].clamp(0.0, 1.0).max(rgb[2].clamp(0.0, 1.0));
        let sum = (rgb[0].max(0.0) + rgb[1].max(0.0) + rgb[2].max(0.0)).max(1.0e-5);
        let sat_red = rgb[0] >= HARDING_MIN_RED_DELTA && (rgb[0] / sum) >= 0.80;
        if !self.init {
            self.init = true;
            self.anchor_y = y;
            self.anchor_red_excess = red_excess;
            self.anchor_sat_red = sat_red;
            return;
        }
        let (dy, dr) = (y - self.anchor_y, red_excess - self.anchor_red_excess);
        if dy.abs() >= HARDING_MIN_LUMA_DELTA && y.min(self.anchor_y) <= HARDING_DARKER_LUMA_CEILING {
            let dir = if dy >= 0.0 { 1 } else { -1 };
            if dir != self.last_luma_dir { self.luma_transitions += 1; self.last_luma_dir = dir; }
            self.anchor_y = y;
        }
        if (sat_red || self.anchor_sat_red) && dr.abs() >= HARDING_MIN_RED_DELTA {
            let dir = if dr >= 0.0 { 1 } else { -1 };
            if dir != self.last_red_dir { self.red_transitions += 1; self.last_red_dir = dir; }
            self.anchor_red_excess = red_excess;
            self.anchor_sat_red = sat_red;
        }
    }
    fn flash_hz(&self) -> f32 { self.luma_transitions.max(self.red_transitions) as f32 * 0.5 }
}

fn frame_rgba_4x4(stimulus: HardingStimulus, frame: usize) -> Vec<[f32; 4]> {
    match stimulus {
        HardingStimulus::GentleDawn1Hz => {
            let u = 0.5 - 0.5 * (std::f32::consts::TAU * (frame as f32 / STRESS_FRAMES as f32)).cos();
            vec![[0.08 + 0.52 * u, 0.10 + 0.48 * u, 0.14 + 0.42 * u, 1.0]; 16]
        }
        HardingStimulus::FullFrame6Hz => {
            let c = if ((frame + 1) / 2) % 2 == 1 { 0.92 } else { 0.04 };
            vec![[c, c, c, 1.0]; 16]
        }
        HardingStimulus::LocalizedQuadrant12Hz => {
            let q0 = if frame % 2 == 1 { 0.42 } else { 0.04 };
            let mut px = vec![[0.04f32, 0.04, 0.04, 1.0]; 16];
            for y in 0..2 { for x in 0..2 { px[y * 4 + x] = [q0, q0, q0, 1.0]; } }
            px
        }
        HardingStimulus::SaturatedRed6Hz => {
            let rgb = if ((frame + 1) / 2) % 2 == 1 { [0.95, 0.02, 0.02, 1.0] } else { [0.02, 0.30, 0.02, 1.0] };
            vec![rgb; 16]
        }
    }
}

fn red_excess_of(rgb: [f32; 3]) -> f32 { rgb[0] - rgb[1].max(rgb[2]) }

fn run_harding_stress_test(state: &Lab) -> Result<(), JsValue> {
    if state.borrow().busy { return Err(err("Finish or cancel the current operation first")); }
    let stim_id = select_value("native-output-harding-stimulus");
    let &(stimulus, stim_slug, stim_label) = STIMULI.iter().find(|s| s.1 == stim_id).unwrap_or(&STIMULI[0]);

    let mut guard = HardingFlashGuard::default();
    let mut raw_counters: [RawChannelCounter; 5] = Default::default();
    let (mut prev_raw, mut prev_reg) = (None::<[f32; 3]>, None::<[f32; 3]>);
    let (mut raw_max_dy, mut reg_clamped_dy, mut post_all_dy) = (0.0f32, 0.0f32, 0.0f32);
    let (mut raw_max_dr, mut reg_clamped_dr) = (0.0f32, 0.0f32);
    let (mut peak_reg_hz, mut peak_proj_hz, mut min_scale) = (0.0f32, 0.0f32, 1.0f32);
    let (mut luma_clamped, mut red_clamped) = (0u32, 0u32);
    let mut trace = Vec::with_capacity(STRESS_FRAMES);

    for f in 0..STRESS_FRAMES {
        let t_sec = f as f64 / STRESS_FPS;
        let pixels = frame_rgba_4x4(stimulus, f);
        let mut means = [[0.0f32; 3]; 5];
        for (idx, p) in pixels.iter().enumerate() {
            let q = ((idx / 4) / 2) * 2 + (idx % 4) / 2;
            for c in 0..3 { means[0][c] += p[c] / 16.0; means[q + 1][c] += p[c] / 4.0; }
        }
        for (c, mean) in raw_counters.iter_mut().zip(means) { c.observe(mean); }
        let q0_rgb = means[1];
        let decision = guard.evaluate_rgba_frame(t_sec, &pixels, ColorPrimaries::Bt709);
        let out_rgb = decision.apply_to_rgb(q0_rgb, prev_reg);
        let (raw_y, out_y) = (ColorPrimaries::Bt709.relative_luminance(q0_rgb), ColorPrimaries::Bt709.relative_luminance(out_rgb));
        let (raw_re, out_re) = (red_excess_of(q0_rgb), red_excess_of(out_rgb));
        if let (Some(pr), Some(po)) = (prev_raw, prev_reg) {
            let (rdy, ody) = ((raw_y - ColorPrimaries::Bt709.relative_luminance(pr)).abs(), (out_y - ColorPrimaries::Bt709.relative_luminance(po)).abs());
            let (rdr, odr) = ((raw_re - red_excess_of(pr)).abs(), (out_re - red_excess_of(po)).abs());
            raw_max_dy = raw_max_dy.max(rdy);
            post_all_dy = post_all_dy.max(ody);
            raw_max_dr = raw_max_dr.max(rdr);
            if decision.luma_flash_clamped { reg_clamped_dy = reg_clamped_dy.max(ody); }
            if decision.red_flash_clamped { reg_clamped_dr = reg_clamped_dr.max(odr); }
        }
        (prev_raw, prev_reg) = (Some(q0_rgb), Some(out_rgb));
        peak_reg_hz = peak_reg_hz.max(decision.observed_flash_hz);
        peak_proj_hz = peak_proj_hz.max(decision.projected_flash_hz);
        luma_clamped += u32::from(decision.luma_flash_clamped);
        red_clamped += u32::from(decision.red_flash_clamped);
        if decision.clamped { min_scale = min_scale.min(decision.clamp_scale); }
        trace.push(json!({
            "frame": f, "t_ms": (t_sec * 1000.0).round() as u32,
            "raw_luma": raw_y, "regulated_luma": out_y,
            "raw_red_excess": raw_re, "regulated_red_excess": out_re,
            "observed_flash_hz": decision.observed_flash_hz, "projected_flash_hz": decision.projected_flash_hz,
            "clamped": decision.clamped, "luma_flash_clamped": decision.luma_flash_clamped,
            "red_flash_clamped": decision.red_flash_clamped, "clamp_scale": decision.clamp_scale,
            "emitted_red_excess": decision.emitted_red_excess,
        }));
    }

    let raw_hz = raw_counters.iter().map(RawChannelCounter::flash_hz).fold(0.0f32, f32::max);
    let safe = peak_reg_hz < ITU_BT1702_HARDING_CEILING_HZ;
    let luma_after = if luma_clamped > 0 { format!("{reg_clamped_dy:.4} (clamped step <= 0.085)") } else { format!("{post_all_dy:.4} (unclamped safe)") };
    let red_after = if red_clamped > 0 { format!("{reg_clamped_dr:.4} ({red_clamped} frames; <= 0.170)") } else { format!("{raw_max_dr:.4} (0 red-clamped frames)") };

    let receipt = json!({
        "schema": "webizen.output-guard-harding-stress/v1",
        "stimulus_id": stim_slug, "stimulus_label": stim_label,
        "frame_count": STRESS_FRAMES, "frame_interval_ms": 1000.0 / STRESS_FPS,
        "ceiling_hz": ITU_BT1702_HARDING_CEILING_HZ, "guard_max_flash_hz": guard.max_flash_hz,
        "raw_flash_hz": raw_hz, "regulated_output_flash_hz": peak_reg_hz,
        "peak_projected_flash_hz": peak_proj_hz, "harding_safe": safe,
        "clamped_frames": guard.clamped_frames, "luma_clamped_frames": luma_clamped,
        "red_clamped_frames": red_clamped, "min_clamp_scale": min_scale,
        "raw_max_luma_delta": raw_max_dy, "regulated_clamped_max_luma_delta": reg_clamped_dy,
        "raw_max_red_excess_delta": raw_max_dr, "regulated_clamped_max_red_excess_delta": reg_clamped_dr,
        "frames": trace,
    });
    let summary_text = format!(
        "{stim_label}: raw {raw_hz:.2} Hz -> regulated {peak_reg_hz:.2} Hz (< {:.1} Hz: {}); {}/{} frames clamped",
        ITU_BT1702_HARDING_CEILING_HZ, if safe { "PASS" } else { "FAIL" }, guard.clamped_frames, STRESS_FRAMES,
    );
    publish(state, receipt.clone(), &summary_text)?;

    let rows = vec![
        vec!["Stimulus".into(), stim_label.into()],
        vec!["Raw input flash rate".into(), format!("{raw_hz:.2} Hz")],
        vec!["Regulated output flash rate".into(), format!("{peak_reg_hz:.2} Hz (< {:.1} Hz ceiling)", ITU_BT1702_HARDING_CEILING_HZ)],
        vec!["Clamped frame count".into(), format!("{} / {} (luma: {luma_clamped}, red: {red_clamped})", guard.clamped_frames, STRESS_FRAMES)],
        vec!["Max luminance delta (before -> after)".into(), format!("{raw_max_dy:.4} -> {luma_after}")],
        vec!["Red-excess clamping (|d(R - max(G,B))|)".into(), format!("{raw_max_dr:.4} -> {red_after}")],
        vec!["Minimum damping scale".into(), format!("{min_scale:.4}")],
    ];
    if let Some(box_el) = doc().get_element_by_id("native-output-harding-summary") {
        box_el.set_text_content(None);
        add(&box_el, "p", "", &summary_text)?;
        table(&box_el, &["Harding guard metric", "Observed result"], &rows)?;
    }
    let results = doc().get_element_by_id("native-lab-results").ok_or(err("Missing lab results"))?;
    table(&results, &["Harding guard metric", "Observed result"], &rows)?;
    evidence(&results, &receipt)?;
    text("native-lab-status", "OUT-05 Harding flash simulation completed and receipt published.");
    Ok(())
}

fn render_morton_explorer(clamp_to_capacity: bool) -> Result<(), JsValue> {
    let view = doc().get_element_by_id("native-output-morton-view").ok_or(err("Missing Morton atlas container"))?;
    view.set_text_content(None);
    let side_log2: u32 = if select_value("native-output-morton-side") == "3" { 3 } else { 2 };
    let atlas = MortonAtlas2D::new(2048, 2048, side_log2).with_gutter_texels(0.5);
    let cap = atlas.tile_capacity();

    let mut tile_index: u32 = input_value("native-output-morton-tile").trim().parse().map_err(|_| err("Enter an integer Morton tile index"))?;
    if clamp_to_capacity && tile_index >= cap { tile_index = cap - 1; }
    if let Some(tile_input) = doc().get_element_by_id("native-output-morton-tile").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
        tile_input.set_max(&(cap - 1).to_string());
        if clamp_to_capacity { tile_input.set_value(&tile_index.to_string()); }
    }
    if tile_index >= cap { return Err(err(format!("Tile index must be between 0 and {}", cap - 1))); }

    let coord = morton_decode_2d(tile_index);
    let morton_code = morton_encode_2d(coord.x, coord.y);
    let bounds = atlas.tile_uv_bounds(tile_index).ok_or(err("Tile index outside Morton atlas"))?;
    let tile_px = atlas.tile_pixel_size();
    let center_uv = atlas.try_atlas_uv_for_tile(tile_index, [0.5, 0.5]).unwrap_or_else(|| atlas.atlas_uv_for_tile(tile_index, [0.5, 0.5]));
    let sub0_uv = atlas.atlas_uv_for_subquadrant(tile_index, 0, [0.5, 0.5]);

    let (side, pad, grid_px) = (atlas.tiles_per_side(), 12.0f32, 296.0f32);
    let cell = grid_px / side as f32;
    let font_px = if side <= 4 { 11 } else { 9 };
    let (mut rects, mut curve_pts, mut labels) = (String::new(), String::new(), String::new());
    for idx in 0..cap {
        let c = morton_decode_2d(idx);
        let (x0, y0) = (pad + f32::from(c.x) * cell, pad + f32::from(c.y) * cell);
        let (cx, cy, sel) = (x0 + cell * 0.5, y0 + cell * 0.5, idx == tile_index);
        let (fill, stroke, sw) = if sel { ("#fde6c4", "#9a3412", "2.2") } else { ("#efe8d4", "#a99e82", "1") };
        let _ = write!(rects, "<rect x=\"{x0:.1}\" y=\"{y0:.1}\" width=\"{cell:.1}\" height=\"{cell:.1}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw}\"/>");
        if sel {
            let g = 3.5f32.min(cell * 0.14);
            let gw = (cell - g * 2.0).max(2.0);
            let _ = write!(rects, "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{gw:.1}\" height=\"{gw:.1}\" fill=\"none\" stroke=\"#c2410c\" stroke-dasharray=\"3 2\" stroke-width=\"1.2\"/>", x0 + g, y0 + g);
        }
        let _ = write!(curve_pts, "{cx:.1},{cy:.1} ");
        let _ = write!(labels, "<text x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"{font_px}\" font-weight=\"{}\" fill=\"{}\">{idx}</text>", cy + 4.0, if sel { "700" } else { "500" }, if sel { "#7c2d12" } else { "#24362e" });
    }
    let (sel_cx, sel_cy) = (pad + (f32::from(coord.x) + 0.5) * cell, pad + (f32::from(coord.y) + 0.5) * cell);
    let svg_wrap = add(&view, "div", "native-output-morton-svg", "")?;
    svg_wrap.set_inner_html(&format!(
        "<svg viewBox=\"0 0 320 320\" width=\"320\" height=\"320\" role=\"img\" aria-label=\"OUT-06 {side}x{side} Morton Z-order curve highlighting tile {tile_index}\" style=\"max-width:100%;height:auto;border:1px solid #d3c9ab;border-radius:8px;background:#f5f0e4;display:block;margin:8px 0;\">{rects}<polyline fill=\"none\" stroke=\"#1c5d46\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\" opacity=\"0.78\" points=\"{curve_pts}\"/><circle cx=\"{sel_cx:.1}\" cy=\"{sel_cy:.1}\" r=\"4\" fill=\"#c2410c\"/>{labels}</svg>"
    ));

    let rows = vec![
        vec!["Selected tile / Morton code".into(), format!("Tile {tile_index} -> code {morton_code} (0x{morton_code:04X})")],
        vec!["Coordinates (tx, ty)".into(), format!("({}, {}) in {side}x{side} grid", coord.x, coord.y)],
        vec!["Atlas & tile resolution".into(), format!("2048x2048 px ({}x{} px per tile)", tile_px[0], tile_px[1])],
        vec!["Raw UV bounds".into(), format!("u=[{:.6}, {:.6}], v=[{:.6}, {:.6}]", bounds.raw_u0, bounds.raw_u1, bounds.raw_v0, bounds.raw_v1)],
        vec!["Half-texel gutter (0.5 px) UV bounds".into(), format!("u=[{:.6}, {:.6}], v=[{:.6}, {:.6}]", bounds.u_min, bounds.u_max, bounds.v_min, bounds.v_max)],
        vec!["Centre & sub-quadrant 0 UV".into(), format!("Tile centre [{:.6}, {:.6}] · Sub-quad 0 [{:.6}, {:.6}]", center_uv[0], center_uv[1], sub0_uv[0], sub0_uv[1])],
    ];
    table(&view, &["OUT-06 Morton atlas field", "Computed value"], &rows)
}

pub(super) fn controls(state: &Lab) -> Result<(), JsValue> {
    let root = doc().get_element_by_id("native-lab-output").ok_or(err("Missing output guard instrument"))?;
    add(&root, "h3", "", "OUT-01..06 Output Adaptation Inspector")?;
    add(&root, "p", "", "Compare each Etalon output adaptation mode against your active Anvil host profile, run the real OUT-05 ITU-R BT.1702 Harding < 3.0 Hz flash guard across 24 frames, and inspect OUT-06 Morton Z-order atlas packing.")?;

    add(&root, "label", "", "Output adaptation mode")?.set_attribute("for", "native-output-mode")?;
    let mode_sel = add(&root, "select", "native-output-mode", "")?;
    for m in &MODE_SPECS { option(&mode_sel, m.code, m.label)?; }
    let sync_btn = button(&root, "native-output-sync", "Refresh active GPU profile")?;
    add(&root, "div", "native-output-inspector", "")?;

    for (target, ev) in [(mode_sel, "change"), (sync_btn, "click")] {
        let st = state.clone();
        event(target.unchecked_ref(), ev, move |_| { if let Err(e) = render_output_inspector(&st) { error(e); } })?;
    }
    if let Some(tab_btn) = doc().get_element_by_id("native-lab-tab-output") {
        let st = state.clone();
        event(tab_btn.unchecked_ref(), "click", move |_| { let _ = render_output_inspector(&st); })?;
    }

    add(&root, "h3", "", "OUT-05 Harding < 3.0 Hz Safe-Strobe Stress Test")?;
    add(&root, "label", "", "Flash stimulus (24 frames @ 24 fps)")?.set_attribute("for", "native-output-harding-stimulus")?;
    let stim_sel = add(&root, "select", "native-output-harding-stimulus", "")?;
    for &(_, id, label) in &STIMULI { option(&stim_sel, id, label)?; }
    let run_btn = button(&root, "native-output-harding-run", "Run Real Harding Guard Simulation")?;
    add(&root, "div", "native-output-harding-summary", "")?;
    let st = state.clone();
    event(run_btn.unchecked_ref(), "click", move |_| { if let Err(e) = run_harding_stress_test(&st) { error(e); } })?;

    add(&root, "h3", "", "OUT-06 Morton Z-Order 2D Atlas Explorer")?;
    add(&root, "label", "", "Atlas grid side")?.set_attribute("for", "native-output-morton-side")?;
    let side_sel = add(&root, "select", "native-output-morton-side", "")?;
    option(&side_sel, "2", "4x4 (16 tiles, 512x512 px)")?;
    option(&side_sel, "3", "8x8 (64 tiles, 256x256 px)")?;

    let tile_in = input(&root, "native-output-morton-tile", "Morton tile index (0..15)", "number", "5")?;
    tile_in.set_min("0");
    tile_in.set_max("15");
    tile_in.set_step("1");
    add(&root, "div", "native-output-morton-view", "")?;

    event(side_sel.unchecked_ref(), "change", move |_| { if let Err(e) = render_morton_explorer(true) { error(e); } })?;
    event(tile_in.unchecked_ref(), "input", move |_| { if let Err(e) = render_morton_explorer(false) { error(e); } })?;
    render_output_inspector(state)?;
    render_morton_explorer(false)?;
    if !read_active_host_snapshot(state).from_live_receipt {
        if let Some(win) = web_sys::window() {
            let st = state.clone();
            let cb = Closure::once(move || {
                if !doc().hidden() {
                    let _ = render_output_inspector(&st);
                }
            });
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), 300);
            cb.forget();
        }
    }
    Ok(())
}
