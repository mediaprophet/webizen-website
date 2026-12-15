//! Live Anvil H0–H5 Hardware Specialisation & 256 / 256 WESL Archetype Forge HUD.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use super::*;
use crate::runtime::anvil_output_guard::{
    self, AnvilAdapterLimits, AnvilShaderOverrides, ETALON_ANVIL_OVERRIDE_NAMES,
};

struct ForgeEntry {
    id: &'static str,
    label: &'static str,
    wesl_module: &'static str,
    archetype_count: u16,
    archetype_range: &'static str,
    representative_kernels: &'static str,
    l0_l6_layers: &'static str,
    conservation_laws: &'static str,
    budget_contract: &'static str,
    min_anvil_tier: &'static str,
}

const fn fe(
    id: &'static str,
    label: &'static str,
    wesl_module: &'static str,
    archetype_count: u16,
    archetype_range: &'static str,
    representative_kernels: &'static str,
    l0_l6_layers: &'static str,
    conservation_laws: &'static str,
    budget_contract: &'static str,
    min_anvil_tier: &'static str,
) -> ForgeEntry {
    ForgeEntry {
        id,
        label,
        wesl_module,
        archetype_count,
        archetype_range,
        representative_kernels,
        l0_l6_layers,
        conservation_laws,
        budget_contract,
        min_anvil_tier,
    }
}

const PROLOG_SENTINEL_MIB: u32 = 42;
const PRODUCTION16_RING_MIB: u32 = 128;
const PRODUCTION16_GPU_MIB: u32 = 2048;
const PRODUCTION16_PACKAGE_MIB: u32 = 2304;

const PROFILE_OPTIONS: [(&str, &str); 7] = [
    ("detected", "Detected Live Adapter"),
    ("H0", "H0 WebGL2 Safe"),
    ("H1", "H1 WebGPU Compat"),
    ("H2", "H2 Mobile Tile"),
    ("H3", "H3 Desktop Integrated"),
    ("H4", "H4 Desktop Discrete"),
    ("H5", "H5 Workstation Ultra"),
];

const DOMAIN_CATALOG: [ForgeEntry; 11] = [
    fe("OUT", "OUT — Output Adaptation & Mastering (6)", "etalon::domain::out", 6, "OUT-01..OUT-06 (0x00..0x05)",
       "out01_aces_rec2020_agx_tonemap, out05_harding_flash_duty_of_care_clamp, out06_webgl2_single_tu_atlas_uv",
       "L0 Continuum Display & Output Adaptation",
       "ITU-R BT.1702 Harding flash ceiling (< 3.0 Hz, |dY| < 0.10 clamp); Rec.2020 AgX monotonicity; OUT-06 Morton atlas bijection",
       "42 MiB Prolog Sentinel (colour & duty-of-care policy) vs production16 (128 MiB .10d ring / 2 GiB GPU / 2,304 MiB pkg); Sink 0",
       "H0 WebGL2 Safe (5/6 H0-safe; OUT-03 H1+)"),
    fe("BIO", "BIO — Biology, Clinical & Sanctuary (30)", "etalon::domain::bio", 30, "BIO-01..BIO-30 (0x06..0x23)",
       "bio01_ses_connolly_smooth_min, bio24_neohookean_tet_energy_det, bio27_skin_dipole_diffusion_bssrdf, bio30_natural_person_sanctuary_shield",
       "L2 Soft-Body (BIO-24..25), L3 Molecular (BIO-01..06), L4 Cellular & Tissue (BIO-07..30)",
       "Neo-Hookean hyperelastic det(F) > 0; Beer-Lambert & dipole BSSRDF passivity; BIO-30 Sanctuary zero-egress natural-person shield",
       "42 MiB Prolog Sentinel (QECP-87 consent & Sanctuary gate) vs production16 (128 MiB .10d ring / 2 GiB GPU); Sink 0",
       "H0 WebGL2 Safe (30/30)"),
    fe("FAU", "FAU — Fauna Biomechanics & Umwelt (34)", "etalon::domain::fauna", 34, "FAU-01..FAU-34 (0x24..0x45)",
       "fau01_featherstone_aba_joint_accel, fau02_muscular_hydrostat_radius, fau15_marschner_keratin_glint4, fau32_sensory_umwelt_response",
       "L1 Rigid/PGA (01,03,05,10..12), L2 Fluid/Hydrostat (02,04,06..09,13..14), L4 Tissue (15..34), L6QuantumPhysics (FAU-32)",
       "Muscular hydrostat det(F) = 1; Featherstone ABA & PGA rotor norm; Airy/Marschner R+T <= 1; FAU-32 radical-pair spin conservation",
       "42 MiB Prolog Sentinel (ethogram & taxonomy .q42) vs production16 (128 MiB .10d ring / 2 GiB GPU); Sinks 0 & 1",
       "H0 WebGL2 Safe (34/34)"),
    fe("FLO", "FLO — Flora Canopy & PROSPECT-D (28)", "etalon::domain::flora", 28, "FLO-01..FLO-28 (0x46..0x61)",
       "flo02_davinci_pipe_parent_radius, flo05_farquhar_photosynthesis_rate, flo11_cosserat_vogel_streamline_drag, flo20_prospect_leaf_refl_trans4",
       "L2 Cosserat Sway (11..14), L3 Biochem (05,07,15,27), L4 Cellular/Foliar (01..28), L5 Canopy Ecology (08..10,25,28)",
       "White-furnace PROSPECT-D passivity (R + T <= 1.0, 300..1700 nm); Da Vinci pipe area invariant; Vogel wind drag conservation",
       "42 MiB Prolog Sentinel (botanical traits .q42) vs production16 (128 MiB .10d ring / 2 GiB GPU); Sinks 0 & 1 (PAR/NIR/LWIR)",
       "H0 WebGL2 Safe (28/28)"),
    fe("ECO", "ECO — Ecology, Hydrology & Atmosphere (32)", "etalon::domain::eco", 32, "ECO-01..ECO-32 (0x62..0x81)",
       "eco01_df64_sub_rebase, eco12_manning_river_velocity_ms, eco16_water_polarized_brewster_fresnel4, eco21_rayleigh_mie_sky_inscatter4",
       "L0 Continuum (01..03,16..22,29..32), L2 Fluid/Poromech (04..15,23..28), L5 Ecological & Geomorphic (01..32)",
       "Shallow-Water Equations wet-dry positivity & closed-basin mass drift < 1e-5; Stokes passivity sqrt(Q^2+U^2+V^2) <= I",
       "42 MiB Prolog Sentinel (catchment & hydro .q42) vs production16 (128 MiB .10d ring / 2 GiB GPU); Sinks 0 & 1 (ECO-28)",
       "H0 WebGL2 Safe (32/32)"),
    fe("COS", "COS — Cosmos & Relativistic Optics (24)", "etalon::domain::cosmos", 24, "COS-01..COS-24 (0x82..0x99)",
       "cos01_symplectic_kdk_step, cos16_kerr_horizon_isco_radii, cos19_sr_aberration_doppler, cos23_cmb_dipole_temperature_k",
       "L0 Continuum/Relativity (07..09,12..24), L1 Symplectic N-Body (01..04), L2 Coma Fluid (05..06), L5 Planetary (10..11)",
       "Symplectic KDK energy |dH/H0| < 1e-4; Kerr-Newman RK4 null-geodesic |g^{mu nu} k_mu k_nu| < 1e-5; Liouville I/nu^3 invariant",
       "42 MiB Prolog Sentinel (ephemeris & sky-lore .q42) vs production16 (128 MiB .10d ring / 2 GiB GPU); Sink 0",
       "H0 WebGL2 Safe (24/24)"),
    fe("SEN", "SEN — Empirical Sensing & Metrology (14)", "etalon::domain::sense", 14, "SEN-01..SEN-14 (0x9A..0xA7)",
       "sen01_dual_band_lidar_return, sen04_sink2_hyperspectral_unmix4, sen12_sanctuary_spatial_veil, sen14_kulisch_q32_32_add",
       "L0 Continuum Metrology, Epistemic Uncertainty & Verification (SEN-01..14)",
       "Kulisch Q32.32 permutation invariance (0-bit diff); Josang subjective logic b+d+u = 1; Sanctuary spatial veil zero-egress",
       "42 MiB Prolog Sentinel (evidence & epistemic .q42) vs production16 (128 MiB .10d ring / 2 GiB GPU); Sinks 0 & 2",
       "H0 WebGL2 Safe (13/14 H0-safe; SEN-04 Sink 2 H1+)"),
    fe("QNT", "QNT — Quantum Chemistry & Dynamics (14)", "etalon::domain::quantum", 14, "QNT-01..QNT-14 (0xA8..0xB5)",
       "qnt01_cartesian_gto_primitive, qnt02_rys_boys_f0_eri, qnt04_becke_lda_slater_exchange, qnt11_lindblad_qubit_decoherence",
       "L6QuantumPhysics (quantum dynamics, quantum physics & quantum chemistry, QNT-01..14)",
       "Hermitian/unitary norm conservation; Hellmann-Feynman variational consistency; Lindblad trace-preserving CPTP positivity",
       "42 MiB Prolog Sentinel (basis & QForge .q42) vs production16 (128 MiB .10d ring / 2 GiB GPU); Sink 0",
       "H0 WebGL2 Safe (14/14)"),
    fe("POI", "POI — Poiesis Made-World & CAD (22)", "etalon::domain::poiesis", 22, "POI-01..POI-22 (0xB6..0xCB)",
       "poi01_complex_conductor_reflectance4, poi09_garment_xpbd_seam_delta, poi10_cad_sdfb_bijective_region, poi21_kirchhoff_lwir_emission4",
       "L0 Continuum (01..03,05..08,17..20), L1 CAD/Rigid (10..12,16), L2 Cloth/CFD/TSDF (04,09,13..15,21..22), L3 Chemical (08)",
       "Complex Fresnel & Kirchhoff emission reciprocity; XPBD inextensible seam constraint; live photon-loop anti-deepfake residual",
       "42 MiB Prolog Sentinel (BOM/QUDT/CAD .q42) vs production16 (128 MiB .10d ring / 2 GiB GPU); Sinks 0 & 1 (POI-08)",
       "H0 WebGL2 Safe (22/22)"),
    fe("STU", "STU — Studio Storytelling & Grading (28)", "etalon::domain::studio", 28, "STU-01..STU-28 (0xCC..0xE7)",
       "stu01_skl2_pga_blend_and_facs_tension, stu10_rayquery_hero_mis_throughput4, stu21_oklab_shot_continuity_match, stu27_harding_flash_violation_flag",
       "L0 Continuum Grading/Path/AOV (05..08,10..28), L1 Articulated SKL2/Camera (01..04,09)",
       "PGA unit motor norm; Oklab gamut continuity; STU-27 Harding flash audit; Sanctuary AOV/likeness gate (01..04,09,27)",
       "42 MiB Prolog Sentinel (story-bible & C2PA .q42) vs production16 (128 MiB .10d ring / 2 GiB GPU); Sink 0",
       "H0 WebGL2 Safe (28/28)"),
    fe("VEC", "VEC — Vector, Typography & UI (24)", "etalon::domain::vector", 24, "VEC-01..VEC-24 (0xE8..0xFF)",
       "vec01_wang_cubic_segments, vec09_slug_quadratic_band_winding, vec13_sankey_conserved_flow_ribbon, vec24_provenance_disclosure_aura",
       "L0 Continuum 2D Vector, Typography, Cartography & Glass UI (VEC-01..24)",
       "Sankey conserved flow widths; analytical fwidth/winding AA coverage; Oklab linear blend & VEC-24 Sanctuary provenance disclosure",
       "42 MiB Prolog Sentinel (RDF/carto/citation .q42) vs production16 (128 MiB .10d ring / 2 GiB GPU); Sink 0",
       "H0 WebGL2 Safe (24/24)"),
];

const SOTA_ENGINES: [ForgeEntry; 2] = [
    fe("SOTA-A", "SOTA Engine A — Wavefront Path Tracing + ReSTIR DI/GI/PT + 4-Lane Hero-Wavelength Spectral MIS + Stokes/Mueller",
       "etalon::sota::wavefront_restir", 0, "4 compute stages (raygen_4lane_hwss -> intersect_step -> restir_temporal_spatial_reuse -> spectral_resolve)",
       "cs_wavefront_raygen_4lane_hwss, cs_restir_temporal_spatial_reuse, cs_wavefront_spectral_resolve",
       "L0 Continuum Spectral Transport + L6QuantumPhysics Stokes/Mueller Polarization (4-lane HWSS)",
       "Unbiased ReSTIR MIS balance heuristic & shift Jacobian; Stokes passivity sqrt(Q^2+U^2+V^2) <= I; Turquin/Kulla-Conty GGX furnace passivity",
       "42 MiB Prolog Sentinel (scene/light .q42) vs production16 (128 MiB .10d ring / 2 GiB GPU); +1-padded 9x9 tile; 64B 16B-aligned reservoirs",
       "H1+ WebGPU Compute (scales H3 DP4A / H4 HW-RT / H5 Kulisch)"),
    fe("SOTA-B", "SOTA Engine B — Meshlet/Cluster-DAG VisBuffer + Hybrid .10d/3DGS + Adjoint Reverse-Mode AutoDiff",
       "etalon::sota::visbuffer_autodiff", 0, "4 stages (cs_meshlet_hiz_cull_indirect -> vs/fs_visbuffer_encode64 -> cs_hybrid_10d_3dgs_visbuffer_resolve -> cs_adjoint_reverse_autodiff_brdf)",
       "cs_meshlet_hiz_cull_indirect, fs_visbuffer_encode64, cs_hybrid_10d_3dgs_visbuffer_resolve, cs_adjoint_reverse_autodiff_brdf",
       "L0 Continuum VisBuffer/3DGS + L1 Cluster-DAG LOD + L3/L4 Differentiable Material Inversion",
       "Cluster-DAG monotonic LOD cut (eps_parent >= eps_child); Hi-Z occlusion conservatism; exact reverse-mode adjoint Cook-Torrance gradients",
       "42 MiB Prolog Sentinel (DAG/asset .q42) vs production16 (128 MiB .10d ring / 2 GiB GPU); 8B VisBufferPixel64; 64B MeshletClusterDesc",
       "H1+ WebGPU Compute (scales H4 indirect/bindless / H5 Kulisch)"),
];

const TOTAL_DOMAIN_ARCHETYPES: u16 = {
    let (mut sum, mut i) = (0u16, 0usize);
    while i < DOMAIN_CATALOG.len() {
        sum += DOMAIN_CATALOG[i].archetype_count;
        i += 1;
    }
    sum
};
const _: () = assert!(TOTAL_DOMAIN_ARCHETYPES == 256);

fn limits_from_live_receipt(receipt: &Value) -> AnvilAdapterLimits {
    let renderer = receipt["renderer"].as_str().unwrap_or("");
    let is_mobile = receipt["is_mobile"].as_bool().unwrap_or(false);
    let max_tex_dim = receipt["tier_budget"]["max_texture_dim"].as_u64().unwrap_or(0) as u32;
    let hdr_16f = receipt["shader_pipeline"]["hdr_scene_rgba16f"].as_bool().unwrap_or(false);
    let temporal_ready = receipt["shader_pipeline"]["temporal_cie_xyz_ready"].as_bool().unwrap_or(false);
    match renderer {
        "webgl2" => {
            let mut l = AnvilAdapterLimits::webgl2_safe();
            if max_tex_dim > 0 {
                l.max_texture_dimension_2d = max_tex_dim;
            }
            l
        }
        "webgpu" if is_mobile => {
            if temporal_ready { AnvilAdapterLimits::mobile_tile() } else { AnvilAdapterLimits::webgpu_compat() }
        }
        "webgpu" => {
            if max_tex_dim >= 32768 && hdr_16f && temporal_ready {
                AnvilAdapterLimits::workstation_ultra()
            } else if hdr_16f && temporal_ready {
                AnvilAdapterLimits::desktop_native()
            } else if temporal_ready {
                AnvilAdapterLimits::desktop_integrated()
            } else {
                AnvilAdapterLimits::from_core_limits(max_tex_dim.max(4096), 8, false, false)
            }
        }
        _ => match receipt["anvil_output_guard"]["hw_profile"].as_str() {
            Some("H0-webgl2-safe") => AnvilAdapterLimits::webgl2_safe(),
            Some("H1-webgpu-compat") => AnvilAdapterLimits::webgpu_compat(),
            Some("H2-mobile-tile") => AnvilAdapterLimits::mobile_tile(),
            Some("H3-desktop-integrated") => AnvilAdapterLimits::desktop_integrated(),
            Some("H4-desktop-discrete") => AnvilAdapterLimits::desktop_discrete(),
            Some("H5-workstation-ultra") => AnvilAdapterLimits::workstation_ultra(),
            _ => AnvilAdapterLimits::default(),
        },
    }
}

fn specialize_for_selection(selection: &str, receipt: &Value) -> AnvilShaderOverrides {
    let limits = match selection {
        "H0" => AnvilAdapterLimits::webgl2_safe(),
        "H1" => AnvilAdapterLimits::webgpu_compat(),
        "H2" => AnvilAdapterLimits::mobile_tile(),
        "H3" => AnvilAdapterLimits::desktop_integrated(),
        "H4" => AnvilAdapterLimits::desktop_discrete(),
        "H5" => AnvilAdapterLimits::workstation_ultra(),
        _ => limits_from_live_receipt(receipt),
    };
    anvil_output_guard::select_anvil_host_profile(&limits)
}

fn is_bool_override(name: &str) -> bool {
    matches!(
        name,
        "USE_DP4A" | "USE_COOP_MATRIX" | "USE_HW_RT"
            | "ENABLE_SPECTRAL_STOKES_EMF" | "ENABLE_KULISCH_DETERMINISM" | "SANCTUARY_VIS_ONLY_GATE"
    )
}

fn parse_wgsl_u32(wgsl: &str, key: &str) -> Option<u32> {
    let prefix = format!("override {key}: u32 = ");
    wgsl.split_once(&prefix)?.1.split('u').next()?.trim().parse::<u32>().ok()
}

fn find_entry(id: &str) -> &'static ForgeEntry {
    DOMAIN_CATALOG.iter().chain(SOTA_ENGINES.iter()).find(|e| e.id == id).unwrap_or(&DOMAIN_CATALOG[0])
}

fn format_override_rows(overrides: &AnvilShaderOverrides) -> Vec<Vec<String>> {
    ETALON_ANVIL_OVERRIDE_NAMES
        .iter()
        .enumerate()
        .map(|(idx, &name)| {
            let raw = overrides.get(name).unwrap_or(0.0);
            let (ty, val) = if is_bool_override(name) {
                ("bool", if raw >= 0.5 { "true".into() } else { "false".into() })
            } else {
                ("u32", format!("{}u", raw.max(0.0).round() as u32))
            };
            vec![format!("{}", idx + 1), name.into(), ty.into(), val]
        })
        .collect()
}

fn render_live_and_overrides(state: &Lab) -> Result<(), JsValue> {
    let receipt = state.borrow().world.borrow().receipt.clone();
    let guard = &receipt["anvil_output_guard"];
    let live_box = doc().get_element_by_id("native-wesl-live").ok_or(err("Missing live Anvil guard box"))?;
    live_box.set_text_content(None);

    let renderer = receipt["graphics_backend"].as_str().or_else(|| receipt["renderer"].as_str()).unwrap_or("probing");
    let frames = receipt["frames"].as_u64().unwrap_or(0);
    let live_rows = if guard.is_object() {
        let wgsl = guard["wgsl_overrides"].as_str().unwrap_or("");
        let wg = parse_wgsl_u32(wgsl, "WORKGROUP_SIZE").map(|v| format!("{v} threads (y=1)")).unwrap_or_else(|| "n/a".into());
        let (atlas, harding) = (&guard["morton_atlas"], &guard["out05_harding"]);
        vec![
            vec!["Active Anvil profile".into(), format!("{} (ANVIL_HW_PROFILE={}, FIDELITY_TIER={}, ASSURANCE_CLASS={})", guard["hw_profile"].as_str().unwrap_or("unknown"), guard["anvil_hw_profile_u32"].as_u64().unwrap_or(0), guard["fidelity_tier"].as_u64().unwrap_or(0), guard["assurance_class"].as_u64().unwrap_or(0))],
            vec!["Renderer backend".into(), format!("{renderer} (tier={}, mobile={}, frames={frames})", receipt["device_tier"].as_str().unwrap_or("unknown"), receipt["is_mobile"].as_bool().unwrap_or(false))],
            vec!["Texture units & limits".into(), format!("{} units (tier cap {}), {} px 2D, {} storage buffers", guard["max_texture_units"].as_u64().unwrap_or(0), guard["default_max_texture_units"].as_u64().unwrap_or(0), guard["max_texture_dimension_2d"].as_u64().unwrap_or(0), guard["max_storage_buffers"].as_u64().unwrap_or(0))],
            vec!["Workgroup & compute".into(), format!("{wg}, SIMD {}, compute={}, fragment_storage={}", guard["simd_width_override"].as_u64().unwrap_or(0), guard["compute_enabled"].as_bool().unwrap_or(false), guard["supports_fragment_storage_buffers"].as_bool().unwrap_or(false))],
            vec!["OUT-06 Morton atlas".into(), format!("enabled={}, {}x{} tiles ({} cap x {} px), allocated={}, last_morton={}", atlas["enabled"].as_bool().unwrap_or(false), atlas["tiles_per_side"].as_u64().unwrap_or(0), atlas["tiles_per_side"].as_u64().unwrap_or(0), atlas["tile_capacity"].as_u64().unwrap_or(0), atlas["tile_pixel_size"].as_u64().unwrap_or(0), atlas["allocated_tiles"].as_u64().unwrap_or(0), atlas["last_tile_morton_code"].as_u64().unwrap_or(0))],
            vec!["OUT-05 BT.1702 Harding".into(), format!("cap {:.2} Hz (< {:.1} Hz), observed {:.2} Hz, clamped {}/{}", harding["max_flash_hz"].as_f64().unwrap_or(2.95), harding["ceiling_hz"].as_f64().unwrap_or(3.0), harding["observed_flash_hz"].as_f64().unwrap_or(0.0), harding["clamped_frames"].as_u64().unwrap_or(0), harding["total_frames"].as_u64().unwrap_or(0))],
        ]
    } else {
        let probed = specialize_for_selection("detected", &receipt);
        vec![
            vec!["Active Anvil profile".into(), format!("Awaiting frame 2 guard seal (boot probe: {} / ANVIL_HW_PROFILE={})", probed.profile.as_str(), probed.profile.as_u32())],
            vec!["Renderer backend".into(), format!("{renderer} (tier={}, mobile={})", receipt["device_tier"].as_str().unwrap_or("unknown"), receipt["is_mobile"].as_bool().unwrap_or(false))],
            vec!["Probed texture & workgroup".into(), format!("{} texture units, {} px 2D, workgroup {}, morton_atlas={}", probed.max_texture_units, probed.max_texture_dimension_2d, probed.max_workgroup_size, probed.morton_atlas_enabled)],
        ]
    };
    table(&live_box, &["Live guard metric", "Observed state"], &live_rows)?;

    let sel = select_value("native-wesl-profile");
    let selection = if sel.is_empty() { "detected" } else { sel.as_str() };
    let overrides = specialize_for_selection(selection, &receipt);
    let ov_box = doc().get_element_by_id("native-wesl-overrides").ok_or(err("Missing overrides box"))?;
    ov_box.set_text_content(None);
    add(&ov_box, "p", "", &format!("Specialised via select_anvil_host_profile -> {} ({} canonical etalon::anvil::overrides).", overrides.profile.as_str(), ETALON_ANVIL_OVERRIDE_NAMES.len()))?;
    table(&ov_box, &["#", "etalon::anvil::overrides", "Type", "Value"], &format_override_rows(&overrides))?;
    let wgsl_det = add(&ov_box, "details", "", "")?;
    add(&wgsl_det, "summary", "", "Inspect generated WGSL override block (to_wgsl_override_block())")?;
    add(&wgsl_det, "pre", "native-wesl-wgsl-block", &overrides.to_wgsl_override_block())?;
    Ok(())
}

fn render_catalog_selection(state: &Lab) -> Result<(), JsValue> {
    let sel = select_value("native-wesl-domain");
    let entry = find_entry(if sel.is_empty() { "OUT" } else { sel.as_str() });
    let receipt = state.borrow().world.borrow().receipt.clone();
    let visitor_gpu_mib = receipt["tier_budget"]["max_gpu_memory_bytes"].as_u64().map(|b| format!("{:.1} MiB", b as f64 / (1024.0 * 1024.0))).unwrap_or_else(|| "unknown".into());
    let visitor_tris = receipt["tier_budget"]["max_resident_triangles"].as_u64().unwrap_or(0);

    let box_el = doc().get_element_by_id("native-wesl-catalog").ok_or(err("Missing WESL catalog box"))?;
    box_el.set_text_content(None);
    let detail_rows = vec![
        vec!["Selection".into(), entry.label.into()],
        vec!["WESL module".into(), entry.wesl_module.into()],
        vec!["Archetype range / passes".into(), entry.archetype_range.into()],
        vec!["Representative kernels".into(), entry.representative_kernels.into()],
        vec!["L0–L6 multiscale layer".into(), entry.l0_l6_layers.into()],
        vec!["Physical conservation laws".into(), entry.conservation_laws.into()],
        vec!["Memory & GPU budgets".into(), format!("{} | live visitor budget: {} ({visitor_tris} max triangles)", entry.budget_contract, visitor_gpu_mib)],
        vec!["Minimum Anvil tier".into(), entry.min_anvil_tier.into()],
    ];
    table(&box_el, &["Property", "Specification"], &detail_rows)?;

    let summary_det = add(&box_el, "details", "", "")?;
    add(&summary_det, "summary", "", &format!("Complete 11-domain ({TOTAL_DOMAIN_ARCHETYPES} / 256 archetypes) & {} SOTA engines", SOTA_ENGINES.len()))?;
    let overview_rows: Vec<Vec<String>> = DOMAIN_CATALOG
        .iter()
        .chain(SOTA_ENGINES.iter())
        .map(|e| vec![e.id.into(), if e.archetype_count > 0 { format!("{}", e.archetype_count) } else { "SOTA".into() }, e.archetype_range.into(), e.l0_l6_layers.into()])
        .collect();
    table(&summary_det, &["Domain / Engine", "Count", "Archetype range / stages", "L0–L6 layer"], &overview_rows)?;
    Ok(())
}

fn run_and_publish(state: &Lab) -> Result<(), JsValue> {
    if state.borrow().busy {
        return Err(err("Cancel the running benchmark before publishing another receipt"));
    }
    render_live_and_overrides(state)?;
    render_catalog_selection(state)?;

    let world_receipt = state.borrow().world.borrow().receipt.clone();
    let prof_sel = select_value("native-wesl-profile");
    let profile_mode = if prof_sel.is_empty() { "detected" } else { prof_sel.as_str() };
    let dom_sel = select_value("native-wesl-domain");
    let domain_id = if dom_sel.is_empty() { "OUT" } else { dom_sel.as_str() };

    let overrides = specialize_for_selection(profile_mode, &world_receipt);
    let entry = find_entry(domain_id);
    let mut canonical_map = serde_json::Map::new();
    for &name in &ETALON_ANVIL_OVERRIDE_NAMES {
        let raw = overrides.get(name).unwrap_or(0.0);
        let val = if is_bool_override(name) { json!(raw >= 0.5) } else { json!(raw.max(0.0).round() as u32) };
        canonical_map.insert(name.into(), val);
    }
    let mut domain_counts = serde_json::Map::new();
    for d in &DOMAIN_CATALOG {
        domain_counts.insert(d.id.into(), json!(d.archetype_count));
    }

    let receipt = json!({
        "schema": "webizen.wesl-anvil-specialisation/v1",
        "standard": "STD-ETALON-WESL-SOTA-2026-12-12",
        "selected_profile_mode": profile_mode,
        "resolved_hw_profile": overrides.profile.as_str(),
        "anvil_hw_profile_u32": overrides.profile.as_u32(),
        "canonical_overrides_count": ETALON_ANVIL_OVERRIDE_NAMES.len(),
        "canonical_overrides": canonical_map,
        "wgsl_override_block": overrides.to_wgsl_override_block(),
        "live_world_guard": world_receipt["anvil_output_guard"],
        "live_renderer": world_receipt["graphics_backend"].as_str().or_else(|| world_receipt["renderer"].as_str()),
        "live_tier_budget": world_receipt["tier_budget"],
        "catalog_verification": {
            "domain_count": DOMAIN_CATALOG.len(),
            "total_archetypes": TOTAL_DOMAIN_ARCHETYPES,
            "sota_engines": SOTA_ENGINES.len(),
            "domain_counts": domain_counts,
        },
        "selected_entry": {
            "id": entry.id, "label": entry.label, "wesl_module": entry.wesl_module,
            "archetype_count": entry.archetype_count, "archetype_range": entry.archetype_range,
            "representative_kernels": entry.representative_kernels, "l0_l6_layers": entry.l0_l6_layers,
            "conservation_laws": entry.conservation_laws, "budget_contract": entry.budget_contract,
            "min_anvil_tier": entry.min_anvil_tier,
        },
        "memory_budgets": {
            "prolog_sentinel_mib": PROLOG_SENTINEL_MIB,
            "production16_ring_mib": PRODUCTION16_RING_MIB,
            "production16_gpu_mib": PRODUCTION16_GPU_MIB,
            "production16_package_mib": PRODUCTION16_PACKAGE_MIB,
        }
    });

    let summary = format!("Anvil {} specialised ({} canonical overrides) for {} ({TOTAL_DOMAIN_ARCHETYPES} / 256 domain archetypes)", overrides.profile.as_str(), ETALON_ANVIL_OVERRIDE_NAMES.len(), entry.id);
    publish(state, receipt.clone(), &summary)?;

    let results_el = doc().get_element_by_id("native-lab-results").ok_or(err("Missing lab results"))?;
    let rows = vec![
        vec!["Specialised Anvil tier".into(), overrides.profile.as_str().into()],
        vec!["Canonical overrides".into(), format!("{}", ETALON_ANVIL_OVERRIDE_NAMES.len())],
        vec!["WESL domain / engine".into(), entry.label.into()],
        vec!["Catalogue total".into(), format!("{TOTAL_DOMAIN_ARCHETYPES} / 256 + 2 SOTA")],
        vec!["L0–L6 layer".into(), entry.l0_l6_layers.into()],
        vec!["Sentinel vs GPU budget".into(), format!("{PROLOG_SENTINEL_MIB} MiB Prolog vs production16 ({PRODUCTION16_RING_MIB} MiB ring / {PRODUCTION16_GPU_MIB} MiB GPU)")],
    ];
    table(&results_el, &["Aspect", "Verified result"], &rows)?;
    evidence(&results_el, &receipt)?;
    text("native-lab-status", "Anvil specialisation and WESL forge receipt published. Ready to inspect or export.");
    Ok(())
}

pub(super) fn controls(state: &Lab) -> Result<(), JsValue> {
    let root = doc().get_element_by_id("native-lab-wesl").ok_or(err("Missing WESL forge instrument"))?;
    add(&root, "h3", "", "Anvil H0–H5 hardware specialisation & 256 / 256 WESL forge")?;
    add(&root, "p", "", "Inspect the live Anvil output guard from this browser's active GPU adapter, test all 18 canonical etalon::anvil::overrides across H0–H5 hardware profiles, and explore the 11-domain 256-archetype WESL catalogue plus both SOTA wavefront/VisBuffer engines.")?;

    add(&root, "div", "native-wesl-live", "")?;
    let refresh_btn = button(&root, "native-wesl-refresh", "Refresh live adapter snapshot")?;
    let st = state.clone();
    event(refresh_btn.unchecked_ref(), "click", move |_| {
        if let Err(e) = render_live_and_overrides(&st) { error(e); }
    })?;

    let prof_lbl = add(&root, "label", "", "Anvil hardware specialisation profile")?;
    prof_lbl.set_attribute("for", "native-wesl-profile")?;
    let prof_sel = add(&root, "select", "native-wesl-profile", "")?;
    for (val, label) in PROFILE_OPTIONS {
        option(&prof_sel, val, label)?;
    }
    let st = state.clone();
    event(prof_sel.unchecked_ref(), "change", move |_| {
        if let Err(e) = render_live_and_overrides(&st) { error(e); }
    })?;

    add(&root, "div", "native-wesl-overrides", "")?;

    let dom_lbl = add(&root, "label", "", "WESL domain or SOTA engine")?;
    dom_lbl.set_attribute("for", "native-wesl-domain")?;
    let dom_sel = add(&root, "select", "native-wesl-domain", "")?;
    for entry in DOMAIN_CATALOG.iter().chain(SOTA_ENGINES.iter()) {
        option(&dom_sel, entry.id, entry.label)?;
    }
    let st = state.clone();
    event(dom_sel.unchecked_ref(), "change", move |_| {
        if let Err(e) = render_catalog_selection(&st) { error(e); }
    })?;

    add(&root, "div", "native-wesl-catalog", "")?;

    let run_btn = button(&root, "native-wesl-run", "Run Anvil Specialization & Publish Receipt")?;
    let st = state.clone();
    event(run_btn.unchecked_ref(), "click", move |_| {
        if let Err(e) = run_and_publish(&st) { error(e); }
    })?;

    render_live_and_overrides(state)?;
    render_catalog_selection(state)?;
    Ok(())
}
