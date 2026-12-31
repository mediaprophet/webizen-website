// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Wires all 12 `CartridgeRealismRig` fields and upstream `QualiaPortal` `0.0.41.7` GPU passes
//! (volumetric fog, correlated wind, SVT texture slots, meshlet DAG LOD, structural cohort deform).

use super::super::super::*;

const DEFAULT_FOG_HEIGHT_FALLOFF: f32 = 0.045;
const DEFAULT_FOG_SCATTERING_ALBEDO: f32 = 0.72;
const DEFAULT_FOG_ANISOTROPY_G: f32 = 0.62;
const DEFAULT_WIND_DIR_X: f32 = 0.84;
const DEFAULT_WIND_DIR_Z: f32 = 0.54;
const DEFAULT_WIND_SPEED_MPS: f32 = 2.8;
const DEFAULT_WIND_GUST_STRENGTH: f32 = 0.45;

/// Summary receipt describing upstream `0.0.41.7` GPU passes configured at boot.
#[derive(Clone, Debug, Default)]
pub(super) struct SotaGpuPassStatus {
    pub(super) fog_density: f32,
    pub(super) wind_enabled: bool,
    pub(super) svt_slots_registered: u32,
    pub(super) meshlet_dag_lod_enabled: bool,
    pub(super) structural_cohort_deform_enabled: bool,
}

impl SotaGpuPassStatus {
    pub(super) fn to_receipt_json(&self) -> Value {
        json!({
            "fog_density": self.fog_density,
            "wind_enabled": self.wind_enabled,
            "svt_slots_registered": self.svt_slots_registered,
            "meshlet_dag_lod_enabled": self.meshlet_dag_lod_enabled,
            "structural_cohort_deform_enabled": self.structural_cohort_deform_enabled,
        })
    }
}

/// Apply all 12 `CartridgeRealismRig` setters directly onto `QualiaPortal` with zero pending fields.
pub(super) fn apply_realism_rig_to_portal(
    portal: &mut QualiaPortal,
    validated_rig: Option<&webizen_cartridge::CartridgeRealismRig>,
    settings: &Value,
    shadows_override: Option<bool>,
    is_discrete_tier_a: bool,
) -> Result<Vec<&'static str>, JsValue> {
    let rig_owned = validated_rig.cloned().unwrap_or_default();
    let effective_ev = settings["exposure_ev"]
        .as_f64()
        .or_else(|| validated_rig.map(|r| f64::from(r.exposure_ev)))
        .unwrap_or_else(|| f64::from(rig_owned.exposure_ev));
    if !effective_ev.is_finite() || !(-8.0..=8.0).contains(&effective_ev) {
        return Err(err("Invalid Vibe exposure"));
    }

    let shadows_enabled = shadows_override.unwrap_or(rig_owned.soft_directional_shadows);
    let bloom_strength = if is_discrete_tier_a {
        rig_owned.emissive_bloom_strength
    } else {
        rig_owned.emissive_bloom_strength.min(0.25)
    };
    let fog_density = rig_owned.volumetric_fog_density.clamp(0.0, 0.25);

    portal.set_exposure_compensation(effective_ev as f32);
    portal.set_shadows_enabled(shadows_enabled);
    portal.set_realism_techniques_active(rig_owned.techniques_active);
    portal.set_aces_filmic_enabled(rig_owned.aces_filmic);
    portal.set_volumetric_fog_density(fog_density);
    portal.set_emissive_bloom_strength(bloom_strength);
    portal.set_water_caustics_enabled(rig_owned.water_caustics);
    portal.set_planar_reflection_enabled(rig_owned.planar_reflection);
    portal.set_two_sided_foliage_cutout(rig_owned.two_sided_foliage_cutout);
    portal.set_spherical_cluster_normals(rig_owned.spherical_cluster_normals);
    portal.set_wind_vertex_animation(rig_owned.wind_vertex_animation);
    portal.set_txvr_mip_hints_enabled(rig_owned.txvr_mip_hints);

    Ok(vec![
        "exposure_ev",
        "soft_directional_shadows",
        "techniques_active",
        "aces_filmic",
        "volumetric_fog_density",
        "emissive_bloom_strength",
        "water_caustics",
        "planar_reflection",
        "two_sided_foliage_cutout",
        "spherical_cluster_normals",
        "wind_vertex_animation",
        "txvr_mip_hints",
    ])
}

/// Configure upstream `QualiaPortal` `0.0.41.7` compute/streaming passes for the active tier.
pub(super) fn configure_upstream_sota_passes(
    portal: &mut QualiaPortal,
    validated_rig: Option<&webizen_cartridge::CartridgeRealismRig>,
    graphics_init: &super::super::super::graphics::GraphicsInit,
    is_discrete_tier_a: bool,
) -> SotaGpuPassStatus {
    let rig = validated_rig.cloned().unwrap_or_default();
    let backend = graphics_init.selected_backend.as_deref().unwrap_or("");
    let is_webgpu = backend.eq_ignore_ascii_case("webgpu");

    let fog_density = if validated_rig.is_some() {
        rig.volumetric_fog_density.clamp(0.0, 0.25)
    } else if is_discrete_tier_a {
        0.0014
    } else if is_webgpu && !graphics_init.is_mobile {
        0.0008
    } else {
        0.0004
    };
    portal.configure_volumetric_fog(
        fog_density,
        DEFAULT_FOG_HEIGHT_FALLOFF,
        DEFAULT_FOG_SCATTERING_ALBEDO,
        DEFAULT_FOG_ANISOTROPY_G,
    );

    let wind_enabled = rig.wind_vertex_animation;
    if wind_enabled {
        portal.configure_correlated_wind(
            DEFAULT_WIND_DIR_X,
            DEFAULT_WIND_DIR_Z,
            DEFAULT_WIND_SPEED_MPS,
            DEFAULT_WIND_GUST_STRENGTH,
            0.0,
        );
    } else {
        portal.configure_correlated_wind(DEFAULT_WIND_DIR_X, DEFAULT_WIND_DIR_Z, 0.0, 0.0, 0.0);
    }

    let mut svt_slots_registered = 0u32;
    if is_webgpu || rig.txvr_mip_hints {
        let dim = graphics_init.tier_budget.max_texture_dim.clamp(256, 4_096);
        let mip_count = (u32::BITS - dim.leading_zeros()).clamp(1, 13);
        for slot_id in [
            "terrain-albedo-atlas",
            "terrain-normal-atlas",
            "foliage-canopy-atlas",
        ] {
            if portal.register_svt_texture_slot(slot_id, dim, dim, mip_count) {
                svt_slots_registered = svt_slots_registered.saturating_add(1);
            }
        }
    }

    let max_error_px = if is_discrete_tier_a {
        1.0
    } else if graphics_init.is_mobile {
        2.5
    } else {
        1.5
    };
    let meshlet_dag_lod_enabled = is_webgpu;
    portal.configure_meshlet_dag_lod(meshlet_dag_lod_enabled, if is_webgpu { max_error_px } else { 4.0 });

    let structural_cohort_deform_enabled = is_webgpu;
    portal.configure_structural_cohort_deform(structural_cohort_deform_enabled);

    SotaGpuPassStatus {
        fog_density,
        wind_enabled,
        svt_slots_registered,
        meshlet_dag_lod_enabled,
        structural_cohort_deform_enabled,
    }
}

/// Pure truthful shader-pass derivation from `QualiaPortal::shader_pipeline_receipt()`.
/// Never claims WebGPU `.wgsl` passes when running on WebGL2 or Canvas2D fallback (`RUNTIME-02`, `ENF-08`).
pub(super) fn build_honest_shader_timeline(
    receipt: &Value,
    probed_backend: Option<&str>,
    _shadows_requested: bool,
) -> (String, Vec<(&'static str, &'static str, &'static str)>) {
    let gpu_active = receipt["gpu_active"].as_bool().unwrap_or(false);
    let receipt_backend = receipt["backend"].as_str().unwrap_or("uninitialized");
    let effective_backend = if receipt_backend != "uninitialized" {
        receipt_backend
    } else {
        probed_backend.unwrap_or("uninitialized")
    };
    let is_webgl2 = effective_backend.eq_ignore_ascii_case("webgl2")
        || receipt["webgl2_es300_active"].as_bool().unwrap_or(false);

    if is_webgl2 {
        let mut passes = vec![
            ("webgl2-mesh", "qualia://etalon/shaders/webgl2-es300", "glsl_es300_pbr_instanced"),
            ("webgl2-sky", "qualia://etalon/shaders/webgl2-es300", "glsl_es300_sky_atmosphere"),
        ];
        let mut summary_parts = vec![
            "webgl2",
            "SDR GLSL ES 3.00",
            "glsl_es300_pbr_instanced",
            "glsl_es300_sky_atmosphere",
        ];
        if receipt["shadows_active"].as_bool().unwrap_or(false) {
            passes.push(("webgl2-shadow", "qualia://etalon/shaders/webgl2-es300", "glsl_es300_sun_shadow_pcf"));
            summary_parts.push("glsl_es300_sun_shadow_pcf");
        }
        return (summary_parts.join(" · "), passes);
    }

    if !gpu_active {
        return (
            "canvas2d · SDR · software_preview".to_string(),
            vec![("canvas2d-fallback", "qualia://etalon/shaders/canvas2d", "canvas2d_software_preview")],
        );
    }

    let hdr_lbl = if receipt["hdr_scene_rgba16f"].as_bool().unwrap_or(false) {
        "Rgba16Float CIE-XYZ"
    } else {
        "SDR Dithered"
    };
    let mut passes: Vec<(&'static str, &'static str, &'static str)> = Vec::new();
    let mut summary_parts: Vec<&'static str> = Vec::new();

    if receipt["sky_wgsl"].as_bool().unwrap_or(false) {
        passes.push(("etalon-sky", "qualia://etalon/shaders/wesl-emf-v2", "sky.wgsl+emf_rayleigh_mie_4lane"));
        summary_parts.push("sky.wgsl");
    }
    if receipt["mesh_wgsl"].as_bool().unwrap_or(false) {
        let detail = if receipt["foliage_wind_sggx"].as_bool().unwrap_or(false)
            && receipt["prospect_d_foliar_emf"].as_bool().unwrap_or(false)
        {
            "mesh.wgsl+prospect_d_foliar_emf_sggx_wind"
        } else {
            "mesh.wgsl"
        };
        passes.push(("etalon-mesh", "qualia://etalon/shaders/wesl-emf-v2", detail));
        summary_parts.push(detail);
    }
    if receipt["water_wgsl"].as_bool().unwrap_or(false) {
        let detail = if receipt["water_emf_v4_admitted"].as_bool().unwrap_or(false) {
            "water.wgsl+quan_fry_brewster_stokes_q42emf64"
        } else {
            "water.wgsl"
        };
        passes.push(("etalon-water", "qualia://etalon/shaders/wesl-emf-v2", detail));
        summary_parts.push(detail);
    }
    if receipt["sun_shadow_wgsl"].as_bool().unwrap_or(false) {
        passes.push(("etalon-sun-shadow", "qualia://etalon/shaders/wesl-emf-v2", "sun_shadow.wgsl+csm_vogel_pcf"));
        summary_parts.push("sun_shadow.wgsl");
    }
    if receipt["ao_prepass_wgsl"].as_bool().unwrap_or(false) {
        passes.push(("etalon-ao-prepass", "qualia://etalon/shaders/wesl-emf-v2", "ao_prepass.wgsl"));
        summary_parts.push("ao_prepass.wgsl");
    }
    if receipt["emf_volumetric_wgsl"].as_bool().unwrap_or(false)
        && receipt["emf_volumetric_field_mounted"].as_bool().unwrap_or(false)
    {
        passes.push(("etalon-emf-volumetric", "qualia://etalon/shaders/wesl-emf-v2", "emf_volumetric.wgsl"));
        summary_parts.push("emf_volumetric.wgsl");
    }
    if receipt["temporal_cie_xyz_resolve"].as_bool().unwrap_or(false) {
        passes.push((
            "etalon-temporal-resolve",
            "qualia://etalon/shaders/wesl-emf-v2",
            "temporal_resolve.wgsl+cie1931_xyz_rgba16f_r2",
        ));
        summary_parts.push("temporal_resolve.wgsl");
    }
    if receipt["wide_gamut_rec2020_agx"].as_bool().unwrap_or(false) {
        passes.push(("etalon-output-transform", "qualia://etalon/shaders/wesl-emf-v2", "output_transform.wgsl+rec2020_agx"));
        summary_parts.push("output_transform.wgsl");
    }

    let summary_line = if summary_parts.is_empty() {
        format!("{effective_backend} · {hdr_lbl}")
    } else {
        format!("{effective_backend} · {hdr_lbl} · {}", summary_parts.join(" · "))
    };
    (summary_line, passes)
}

/// Step the live correlated wind field phase on `QualiaPortal` (callable from frame loop / bridge).
#[allow(dead_code)]
pub(crate) fn step_live_wind_on_portal(portal: &mut QualiaPortal, time_s: f32) {
    let t = if time_s.is_finite() && time_s >= 0.0 {
        time_s
    } else {
        0.0
    };
    let gust = (DEFAULT_WIND_GUST_STRENGTH + 0.18 * (t * 0.43).sin()).clamp(0.1, 1.0);
    let speed = (DEFAULT_WIND_SPEED_MPS + 1.15 * (t * 0.27).sin()).clamp(0.5, 16.0);
    portal.configure_correlated_wind(DEFAULT_WIND_DIR_X, DEFAULT_WIND_DIR_Z, speed, gust, t);
}
