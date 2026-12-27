//! `QualiaPortal` creation, lighting, environment probes, and tier policy setup during boot.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;

pub(super) struct PortalBootSetup {
    pub(super) portal: QualiaPortal,
    pub(super) tier_water_quality: u32,
    pub(super) enable_temporal_cie_xyz: bool,
}

pub(super) fn activate_authored_sky_and_lighting(
    portal: &mut QualiaPortal,
    settings: &Value,
) -> Result<(), JsValue> {
    portal.set_sky_preset(settings["sky_preset"].as_u64().unwrap_or(1) as u32);
    let sun: [f32; 5] = serde_json::from_value(settings["sun"].clone()).map_err(err)?;
    portal.set_lighting(sun[0], sun[1], sun[2], sun[3], sun[4]);
    if let Some(rgb) = settings["sky_colour"].as_array() {
        if rgb.len() != 3 {
            return Err(err("Invalid Vibe sky colour"));
        }
        let values: Vec<f32> = rgb
            .iter()
            .map(|v| {
                v.as_f64()
                    .filter(|n| n.is_finite() && (0.0..=1.0).contains(n))
                    .map(|n| n as f32)
                    .ok_or(err("Invalid Vibe sky colour"))
            })
            .collect::<Result<_, _>>()?;
        portal.set_clear_color(values[0] as f64, values[1] as f64, values[2] as f64, 1.);
    }
    Ok(())
}

pub(super) fn init_portal_for_settings(
    canvas: &HtmlCanvasElement,
    graphics_init: &super::super::graphics::GraphicsInit,
    clamped_w: u32,
    clamped_h: u32,
    dpr_changed: bool,
    gpu_timing: bool,
    query: &str,
    settings: &Value,
    realism_rig: Option<&Value>,
    initial_camera: &crate::policy::Camera,
) -> Result<PortalBootSetup, JsValue> {
    let backend = graphics_init.selected_backend.as_deref().unwrap_or("");
    let mut portal = QualiaPortal::new(canvas.clone())?;
    portal.set_max_texture_dimension(graphics_init.tier_budget.max_texture_dim);
    portal.set_camera_far_plane(250_000.0);
    if dpr_changed {
        portal.resize(canvas.clone(), clamped_w, clamped_h)?;
    }
    portal.set_gpu_pass_timing_enabled(gpu_timing);
    portal.set_preserve_authored_frame(true);
    portal.set_tensor_projection_enabled(false);
    portal.set_ambient_enabled(false);
    portal.set_camera_near_plane(0.05);
    // Boot directly into calm sunlit daylight matching `AtmospherePreset::from_id(1)` and `time-of-day.vibe`.
    let sun: [f32; 5] = serde_json::from_value(settings["sun"].clone())
        .unwrap_or(crate::boot_policy::DAYLIGHT_SUN_DEFAULT);
    let boot_preset = settings["sky_preset"]
        .as_u64()
        .map(|v| v as u32)
        .filter(|&p| p != 0)
        .unwrap_or(crate::boot_policy::DAYLIGHT_SKY_PRESET_ID);
    portal.set_sky_preset(boot_preset);
    let sun_intensity = if sun[3] > 0.05 {
        sun[3]
    } else {
        crate::boot_policy::DAYLIGHT_SUN_DEFAULT[3]
    };
    let ambient_intensity = if sun[4] > 0.05 {
        sun[4]
    } else {
        crate::boot_policy::DAYLIGHT_SUN_DEFAULT[4]
    };
    portal.set_lighting(sun[0], sun[1], sun[2], sun_intensity, ambient_intensity);
    portal.set_clear_color(
        crate::boot_policy::DAYLIGHT_CLEAR_RGB[0],
        crate::boot_policy::DAYLIGHT_CLEAR_RGB[1],
        crate::boot_policy::DAYLIGHT_CLEAR_RGB[2],
        1.0,
    );
    let effective_ev = settings["exposure_ev"]
        .as_f64()
        .or_else(|| realism_rig.and_then(|r| r["exposure_ev"].as_f64()));
    if let Some(ev) = effective_ev {
        if !ev.is_finite() || !(-8.0..=8.0).contains(&ev) {
            return Err(err("Invalid Vibe exposure"));
        }
        portal.set_exposure_compensation(ev as f32);
    }
    let _ = portal.set_camera_target(
        initial_camera.yaw,
        initial_camera.pitch,
        initial_camera.zoom,
        initial_camera.target[0],
        initial_camera.target[1],
        initial_camera.target[2],
    );
    let _ = portal.tick(
        canvas.clone(),
        crate::boot_policy::frame_dt_s_to_portal_ms(0.016),
    );
    if !settings["environment_fallback"].is_null() || !settings["environment_probes"].is_null() {
        let rgb: [f32; 3] = if settings["environment_fallback"].is_null() {
            [0.; 3]
        } else {
            serde_json::from_value(settings["environment_fallback"].clone()).map_err(err)?
        };
        if !rgb
            .iter()
            .all(|v| v.is_finite() && (0.0..=16.0).contains(v))
        {
            return Err(err("Invalid Vibe environment fallback radiance"));
        }
        let probes: Vec<Vec<f32>> = if settings["environment_probes"].is_null() {
            Vec::new()
        } else {
            serde_json::from_value(settings["environment_probes"].clone()).map_err(err)?
        };
        if probes.len() > 4
            || probes
                .iter()
                .any(|p| p.len() != 25 || p.iter().any(|v| !v.is_finite()) || p[3] <= 0.)
        {
            return Err(err("Vibe environment probes require up to 4 finite 25-number records with positive radius"));
        }
        let packed: Vec<f32> = probes.into_iter().flatten().collect();
        portal.set_environment_probe_data(&packed, &rgb)?;
    }
    let is_discrete_tier_a = graphics_init.device_tier
        == super::super::graphics::DeviceTier::TierA_DesktopWebGPU
        && !graphics_init.is_integrated_laptop
        && backend == "webgpu";
    let is_tier_b_webgpu = graphics_init.device_tier
        == super::super::graphics::DeviceTier::TierB_DesktopWebGL2_MobileWebGPU
        && !graphics_init.is_mobile
        && backend == "webgpu";
    let rig_shadows = realism_rig
        .and_then(|r| r["soft_directional_shadows"].as_bool())
        .unwrap_or(true);
    let tier_water_quality: u32 = if is_discrete_tier_a {
        2
    } else if backend == "webgpu" && !graphics_init.is_mobile {
        graphics_init.tier_budget.water_quality.min(1)
    } else {
        0
    };
    let shadows_override = query
        .trim_start_matches('?')
        .split('&')
        .find_map(|p| match p {
            "shadows=1" | "shadows=true" => Some(true),
            "shadows=0" | "shadows=false" => Some(false),
            _ => None,
        });
    portal.set_shadows_enabled(
        shadows_override.unwrap_or((is_discrete_tier_a || is_tier_b_webgpu) && rig_shadows),
    );
    portal.set_screen_space_ao_enabled(
        is_discrete_tier_a || (is_tier_b_webgpu && graphics_init.tier_budget.enable_ssao),
    );
    let temporal_override = query
        .trim_start_matches('?')
        .split('&')
        .find_map(|p| match p {
            "temporal=1" | "temporal=true" => Some(true),
            "temporal=0" | "temporal=false" => Some(false),
            _ => None,
        });
    let reduced_motion_pre = web_sys::window()
        .and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok().flatten())
        .map(|m| m.matches())
        .unwrap_or(false);
    let enable_temporal_cie_xyz =
        temporal_override.unwrap_or((is_discrete_tier_a || is_tier_b_webgpu) && !reduced_motion_pre);
    portal.set_auto_temporal_enabled(enable_temporal_cie_xyz);
    Ok(PortalBootSetup {
        portal,
        tier_water_quality,
        enable_temporal_cie_xyz,
    })
}

pub(super) fn publish_initial_shader_timeline(
    portal: &QualiaPortal,
    canvas: &HtmlCanvasElement,
    enable_temporal_cie_xyz: bool,
) -> (JsValue, Value) {
    let initial_shader_js = portal.shader_pipeline_receipt();
    let initial_shader_str = js_sys::JSON::stringify(&initial_shader_js)
        .ok()
        .and_then(|s| s.as_string())
        .unwrap_or_default();
    if !initial_shader_str.is_empty() {
        let _ = canvas.set_attribute("data-shader-pipeline", &initial_shader_str);
    }
    let initial_shader_receipt: Value =
        serde_json::from_str(&initial_shader_str).unwrap_or(Value::Null);
    let backend_lbl = initial_shader_receipt["backend"].as_str().unwrap_or("gpu");
    let hdr_lbl = if initial_shader_receipt["hdr_scene_rgba16f"]
        .as_bool()
        .unwrap_or(false)
    {
        "Rgba16Float CIE-XYZ"
    } else {
        "SDR Dithered"
    };
    let shader_summary_line = format!(
        "{backend_lbl} · {hdr_lbl} · mesh.wgsl+foliage_sggx+PROSPECT-D · water.wgsl+Q42EMF64 · sky.wgsl · emf_volumetric"
    );
    super::super::rdf_diagnostics::with_timeline_mut(|tl| {
        tl.set_gpu_shader_summary(shader_summary_line);
        let t_now = super::super::now();
        for (pass_id, detail) in [
            ("etalon-sky", "sky.wgsl+emf_rayleigh_mie_4lane"),
            ("etalon-mesh", "mesh.wgsl+prospect_d_foliar_emf_sggx_wind"),
            ("etalon-water", "water.wgsl+quan_fry_brewster_stokes_q42emf64"),
            (
                "etalon-temporal-resolve",
                if enable_temporal_cie_xyz {
                    "temporal_resolve.wgsl+cie1931_xyz_rgba16f_r2"
                } else {
                    "temporal_resolve.wgsl+bypassed_mobile_or_webgl2"
                },
            ),
            ("etalon-output-transform", "output_transform.wgsl+rec2020_agx"),
        ] {
            tl.push_event(
                t_now,
                "shader-bind",
                super::super::rdf_diagnostics::EventKind::ShaderBound,
                pass_id,
                "qualia://etalon/shaders/wesl-emf-v2",
                detail,
            );
        }
    });
    super::super::rdf_diagnostics::publish_dom_n3(super::super::now());
    (initial_shader_js, initial_shader_receipt)
}

pub(super) fn upload_graph_markers_and_water(
    portal: &mut QualiaPortal,
    graph: &graph::Graph,
    settings: &Value,
    scene: &Scene,
    regional_drive_active: bool,
    tier_water_quality: u32,
    water_url: &str,
    water_format: &str,
    water_regime: &str,
    water_profile: &str,
    water_obstacles: usize,
) -> Result<(), JsValue> {
    use qualia_core_db::tensor::{
        buffer_export::{write_tensor_buffer, TensorBufferHeader},
        Tensor10D,
    };
    let marker_height = settings["marker_height"].as_f64().unwrap_or(3.) as f32;
    let marker_sigma = settings["marker_sigma"].as_f64().unwrap_or(0.42) as f32;
    let marker_alpha = settings["marker_alpha"].as_f64().unwrap_or(1.) as f32;
    let mut nodes = Vec::new();
    for p in graph.places.as_array().unwrap() {
        let xyz: [f32; 3] = serde_json::from_value(p["position"].clone()).map_err(err)?;
        nodes.push(Tensor10D {
            x: xyz[0],
            y: xyz[1] + marker_height,
            z: xyz[2],
            alpha: marker_alpha,
            sigma: marker_sigma,
            ..Tensor10D::default()
        });
    }
    let mut tensor_bytes = vec![0; TensorBufferHeader::total_bytes(nodes.len())];
    write_tensor_buffer(&nodes, &mut tensor_bytes).map_err(err)?;
    portal.upload_tensor_buffer(&tensor_bytes)?;
    portal.set_temporal_slice(0., 0.08);
    portal.set_tensor_projection_enabled(
        !regional_drive_active
            && settings["scene_mode"] != "reference-model"
            && settings["markers_visible"].as_bool().unwrap_or(true),
    );
    if let Some(ref water) = scene.water {
        super::super::apply_scene_water(portal, water, settings)?;
        if water.hydrology.is_none() {
            let cfg = &settings["water"];
            portal.set_water_surface(
                0.11_f32,
                0.16_f32,
                0.09_f32,
                0.66_f32,
                cfg["amplitude"].as_f64().unwrap_or(0.025).max(0.048) as f32,
                cfg["frequency"].as_f64().unwrap_or(1.0).max(2.15) as f32,
                tier_water_quality,
            );
        }
        let water_y = water.positions.get(1).copied().unwrap_or(0.94);
        let mut occlusion_samples = 0usize;
        for z_i in -80..=80 {
            if z_i % 4 != 0 {
                continue;
            }
            let z = z_i as f64;
            let rx = super::super::locomotion::catchment_river_x(z);
            if super::super::locomotion::catchment_height_at(rx, z) as f32 > water_y + 0.02 {
                occlusion_samples += 1;
            }
        }
        super::super::rdf_diagnostics::with_timeline_mut(|tl| {
            tl.record_water(
                super::super::now(),
                water_url,
                water_format,
                water_regime,
                water_profile,
                water_y,
                water_obstacles,
                occlusion_samples,
            );
            for a in &scene.assets {
                let shader_label = if super::super::rdf_diagnostics::is_flora_asset_id(&a.id, &a.url)
                {
                    "mesh.wgsl+prospect_d_emf_sggx"
                } else {
                    "mesh.wgsl+emf_4lane"
                };
                tl.record_admitted(
                    super::super::now(),
                    "first-paint",
                    &a.id,
                    &a.url,
                    shader_label,
                    a.placements.len().max(1),
                    None,
                    None,
                );
            }
        });
        super::super::rdf_diagnostics::publish_dom_n3(super::super::now());
    }
    Ok(())
}
