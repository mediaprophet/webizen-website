// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Native spatial world boot orchestrator (`boot::boot`), decomposed into cartridge boot,
//! VibeScript resolution, Q42 admission, and `QualiaPortal` initialization.

mod cartridge_boot;
mod grounds_hydrate;
mod portal_init;
mod q42_admit;
mod realism_rig_status;
mod static_scene_load;
mod vibe_resolve;

use super::stream::selection::unload;
use super::*;
use std::sync::atomic::AtomicBool;

pub(crate) use vibe_resolve::scene_asset_object;
pub(super) use vibe_resolve::place_scene_volume_if_differs;

pub async fn boot() -> Result<(), JsValue> {
    super::creation_loader::install(true);
    element("native-world-status", "p")?.set_attribute("role", "status")?;
    text(
        "native-world-status",
        "Initialising QualiaPortal spatial field view…",
    );
    let canvas = element("native-world", "canvas")?.dyn_into::<HtmlCanvasElement>()?;
    let location = js_sys::Reflect::get(&web_sys::window().unwrap(), &"location".into())?;
    let query = js_sys::Reflect::get(&location, &"search".into())?
        .as_string()
        .unwrap_or_default();

    // Parallelize independent initial boot fetches (vibe source, runtime identity, cartridge metadata)
    // to eliminate serial network waterfalls on startup.
    let vibe_slot: Rc<RefCell<Option<Result<(String, Vec<u8>), JsValue>>>> =
        Rc::new(RefCell::new(None));
    let id_slot: Rc<RefCell<Option<Result<Value, JsValue>>>> = Rc::new(RefCell::new(None));
    let cart_slot: Rc<RefCell<Option<cartridge_boot::BootCartridgeResult>>> =
        Rc::new(RefCell::new(None));

    let vibe_c = canvas.clone();
    let vibe_s = vibe_slot.clone();
    let p_vibe = wasm_bindgen_futures::future_to_promise(async move {
        *vibe_s.borrow_mut() = Some(vibe_resolve::resolve_boot_vibe(&vibe_c).await);
        Ok(JsValue::UNDEFINED)
    });
    let id_s = id_slot.clone();
    let p_id = wasm_bindgen_futures::future_to_promise(async move {
        *id_s.borrow_mut() = Some(q42_admit::load_and_verify_runtime_identity().await);
        Ok(JsValue::UNDEFINED)
    });
    let cart_c = canvas.clone();
    let cart_q = query.clone();
    let cart_s = cart_slot.clone();
    let p_cart = wasm_bindgen_futures::future_to_promise(async move {
        *cart_s.borrow_mut() = Some(cartridge_boot::load_boot_cartridges(&cart_c, &cart_q).await);
        Ok(JsValue::UNDEFINED)
    });
    let boot_promises = js_sys::Array::of3(&p_vibe, &p_id, &p_cart);
    let _ = JsFuture::from(js_sys::Promise::all(&boot_promises)).await;

    let (source_origin, source_bytes) = vibe_slot
        .borrow_mut()
        .take()
        .ok_or_else(|| err("Boot VibeScript fetch dropped"))??;
    let runtime_identity = id_slot
        .borrow_mut()
        .take()
        .ok_or_else(|| err("Runtime identity fetch dropped"))??;
    let cart_res = cart_slot.borrow_mut().take().unwrap_or_default();
    let mounted_cartridges = cart_res.mounted_ids;
    let realism_rig_json = cart_res.realism_rig_json;
    let source = String::from_utf8(source_bytes.clone()).map_err(err)?;
    let mut admitted_graph = q42_admit::admit_initial_graph(&canvas, &source).await?;
    let admitted_cart_q42 =
        cartridge_boot::admit_cartridge_volumes(&mut admitted_graph.host, cart_res.admitted_q42_volumes);
    super::vibe_theme::evaluate_and_apply_vibe_theme(&mut admitted_graph.host, &source, &canvas);
    let gpu_timing = query
        .trim_start_matches('?')
        .split('&')
        .any(|p| p == "gpu-timing=1");
    let ewm_streaming = super::stream::ewm_query_enabled(&query, &canvas);
    super::creation_loader::set_ewm_mode(ewm_streaming);
    let region_url = canvas.get_attribute("data-drive-region");
    let regional_drive = if !ewm_streaming {
        if let Some(url) = region_url.as_deref() {
            Some(Rc::new(super::drive_region::DriveRegion::load(url).await?))
        } else {
            None
        }
    } else {
        None
    };

    let raw_dpr = web_sys::window().unwrap().device_pixel_ratio();
    let settings_max_dpr = admitted_graph.settings["max_dpr"].as_f64();
    let pre_requested = super::graphics::parse_requested_backend(&query, canvas.get_attribute("data-backend").as_deref());
    let pre_budget = super::graphics::DeviceTier::pre_init_estimate(pre_requested, super::graphics::detect_mobile_viewport()).budget();
    let pre_dpr = super::graphics::clamp_dpr(raw_dpr, settings_max_dpr, &pre_budget);
    let (base_w, base_h) = super::graphics::resolve_initial_canvas_css_size(&canvas);
    let (pre_w, pre_h) = super::graphics::clamp_render_dimensions(base_w, base_h, pre_dpr, pre_budget.max_render_dim);
    canvas.set_width(pre_w);
    canvas.set_height(pre_h);
    let mut graphics_init = super::graphics::initialise_with_query(canvas.clone(), &query).await?;
    let canvas = graphics_init.canvas.clone();
    let live_boot_raw_dpr = web_sys::window().map(|win| win.device_pixel_ratio()).unwrap_or(raw_dpr);
    let dpr = super::graphics::clamp_dpr(live_boot_raw_dpr, settings_max_dpr, &graphics_init.tier_budget);
    let (clamped_w, clamped_h) = super::graphics::clamp_render_dimensions(base_w, base_h, dpr, graphics_init.tier_budget.max_render_dim);
    let dpr_changed = clamped_w != canvas.width() || clamped_h != canvas.height();
    if dpr_changed {
        canvas.set_width(clamped_w);
        canvas.set_height(clamped_h);
        graphics_init.report["canvas_width"] = json!(clamped_w);
        graphics_init.report["canvas_height"] = json!(clamped_h);
        super::graphics::publish(&graphics_init.report)?;
    }

    let backend = graphics_init.selected_backend.as_deref().unwrap_or("");
    let mut portal_setup = portal_init::init_portal_for_settings(
        &canvas,
        &graphics_init,
        clamped_w,
        clamped_h,
        dpr_changed,
        gpu_timing,
        &query,
        &admitted_graph.settings,
        realism_rig_json.as_ref(),
        &admitted_graph.camera,
    )?;
    super::instances::set_active_instanced_draw_budget(
        super::stream::instanced_draw_budget_for_tier(graphics_init.device_tier.as_str()),
    );
    super::play::configure_plenum_gpu_backend(
        backend == "webgpu",
        graphics_init.is_mobile || graphics_init.is_integrated_laptop,
    );
    if let Some(win) = web_sys::window() {
        if let Ok(val) = js_sys::JSON::parse(&super::play::plenum_gpu_telemetry_json().to_string())
        {
            let _ = js_sys::Reflect::set(&win, &"__webizenPlenum".into(), &val);
        }
    }

    let bundle = q42_admit::admit_scene_and_catalog(
        &canvas,
        backend,
        graphics_init.requested_backend,
        graphics_init.is_mobile,
        portal_setup.tier_water_quality,
        &admitted_graph.realm_descriptor,
        &admitted_graph.settings,
        &mut admitted_graph.host,
    )
    .await?;

    let macros_live = if ewm_streaming {
        if let Some(url) = bundle.projected.logic_url.as_deref() {
            let logic_bytes = bytes(url, 2 * 1024 * 1024).await?;
            let logic_name = url.rsplit('/').next().unwrap_or("logic.q42");
            super::knowledge::admit(&mut admitted_graph.host, &logic_bytes, "logic", logic_name)
                .map_err(err)?;
            Some(super::macros::Live::from_world(&mut admitted_graph.host, &source).map_err(err)?)
        } else {
            None
        }
    } else {
        None
    };

    let hydrate_textures: Vec<super::textures::Texture> = if ewm_streaming {
        bundle
            .scene
            .textures
            .iter()
            .filter(|t| {
                if !t.url.contains("/cotter-woodland-foliage-assemblage/") {
                    return true;
                }
                let Ok(dig) = crate::runtime::verified_digest::VerifiedSha256::from_hex(&t.sha256)
                else {
                    return true;
                };
                crate::cartridge_bridge::cartridge_texture_candidates(dig.as_bytes()).is_empty()
            })
            .cloned()
            .collect()
    } else {
        bundle.scene.textures.clone()
    };
    let texture_receipts =
        super::textures::hydrate(&mut portal_setup.portal, &canvas, &hydrate_textures).await?;
    if let Some(skipped) = texture_receipts["skipped_count"].as_u64().filter(|&n| n > 0) {
        super::graphics::record_boot_phase(
            "textures-fallback-skipped",
            Some(&format!("skipped={skipped};backend={backend}")),
        );
    }

    let total_bytes: usize;
    let mut ewm_catalog_engine: Option<String> = None;
    let mut overlapping = Vec::new();
    let mut infosphere = false;
    let mut ewm_live = None;
    let mut regional_assets = None;
    let (uploaded, upload_receipt, asset_receipts, texture_bindings) = if ewm_streaming {
        let paint = super::stream::load_first_paint(
            &mut portal_setup.portal,
            &bundle.scene,
            &admitted_graph.camera,
            bundle.catalog,
        )
        .await?;
        total_bytes = paint.total_bytes;
        if paint.pointer_sha256.trim().is_empty() {
            return Err(err(
                "EWM streaming catalog engine identifier missing (fail-closed)",
            ));
        }
        ewm_catalog_engine = Some(paint.pointer_sha256);
        overlapping = paint.overlapping;
        infosphere = paint.infosphere;
        ewm_live = Some(EwmLive {
            catalog: paint.catalog,
            selection: paint.selection,
            colours: paint.colours,
            textures: bundle.scene.textures.clone(),
            enhancement_pending: false,
            catchment_owns_window: admitted_graph.settings["catchment_owns_window"]
                .as_bool()
                .unwrap_or_else(|| bundle.scene_url.starts_with("/data/ewm/realms/")),
            place_volume_pending: false,
            busy: Rc::new(AtomicBool::new(false)),
            abort: Rc::new(RefCell::new(None)),
        });
        (
            paint.uploaded,
            paint.upload_receipt,
            paint.asset_receipts,
            paint.texture_bindings,
        )
    } else {
        let static_load =
            static_scene_load::load_static_scene_assets(&mut portal_setup.portal, &bundle.scene)
                .await?;
        total_bytes = static_load.total_bytes;
        regional_assets = Some(static_load.regional_assets);
        (
            static_load.uploaded,
            static_load.upload_receipt,
            static_load.asset_receipts,
            static_load.texture_bindings,
        )
    };
    portal_init::activate_authored_sky_and_lighting(
        &mut portal_setup.portal,
        &admitted_graph.settings,
    )?;

    js_sys::Reflect::set(
        &web_sys::window().unwrap(),
        &"__webizenNativeUpload".into(),
        &uploaded,
    )?;
    let resident_textures = texture_receipts["native_resident_count"]
        .as_u64()
        .unwrap_or(texture_bindings as u64);
    if backend == "webgpu"
        && resident_textures > 0
        && texture_bindings > 0
        && upload_receipt["material_pipeline"].as_bool() != Some(true)
    {
        return Err(err(
            "Native textured scene could not bind its actual material pipeline",
        ));
    }
    let refused = js_sys::Reflect::get(&uploaded, &"organs_refused".into())?
        .as_f64()
        .unwrap_or(0.);
    if refused != 0. {
        return Err(err(format!("Native scene refused {refused} assets")));
    }
    if canvas
        .get_attribute("data-default-epoch")
        .as_deref()
        .map(|e| e.starts_with("1834"))
        .unwrap_or(false)
    {
        super::instances::set_historical_epoch_year(Some(1834));
    } else {
        super::instances::set_historical_epoch_year(None);
    }
    let instance_receipt = if ewm_streaming {
        super::instances::bind_budgeted_resident(
            &mut portal_setup.portal,
            &bundle.scene,
            &upload_receipt,
            macros_live.as_ref(),
            admitted_graph.camera.target,
            super::stream::instanced_draw_budget_for_tier(graphics_init.device_tier.as_str()),
        )?
    } else {
        super::instances::bind(&mut portal_setup.portal, &bundle.scene, &upload_receipt, None)?
    };

    portal_init::upload_graph_markers_and_water(
        &mut portal_setup.portal,
        &admitted_graph.graph,
        &admitted_graph.settings,
        &bundle.scene,
        regional_drive.is_some(),
        portal_setup.tier_water_quality,
        &bundle.projected.water_url,
        bundle.water_format,
        &bundle.water_regime,
        &bundle.water_profile,
        bundle.water_obstacles,
    )?;

    let reduced = web_sys::window()
        .unwrap()
        .match_media("(prefers-reduced-motion: reduce)")?
        .map(|m| m.matches())
        .unwrap_or(false);
    portal_setup.portal.set_animation_reduced_motion(reduced);
    let live_place = ewm_live.as_ref().map(|e| {
        if e.selection.place_id.is_empty() {
            "field-studio".to_string()
        } else {
            e.selection.place_id.clone()
        }
    });
    let live_place_base = match (&ewm_live, &live_place) {
        (Some(ewm), Some(id)) => ewm.catalog.live_place_base(id),
        _ => Vec::new(),
    };
    let ewm_unload = if ewm_streaming { unload::V1_UNLOAD } else { "" };
    let device_telemetry = frame_telemetry::DeviceTelemetry {
        selected_backend: graphics_init.selected_backend.clone(),
        requested_backend: graphics_init.requested_backend,
        device_tier: graphics_init.device_tier.as_str(),
        tier_budget: frame_telemetry::TierBudgetTelemetry {
            tier_id: graphics_init.tier_budget.tier_id,
            max_resident_triangles: graphics_init.tier_budget.max_resident_triangles,
            max_gpu_memory_bytes: graphics_init.tier_budget.max_gpu_memory_bytes,
            max_first_paint_bytes: graphics_init.tier_budget.max_first_paint_bytes,
            max_texture_dim: graphics_init.tier_budget.max_texture_dim,
            max_dpr: graphics_init.tier_budget.max_dpr,
            preferred_lod: graphics_init.tier_budget.preferred_lod,
        },
        is_mobile: graphics_init.is_mobile,
        reading_fallback: super::graphics::READING_FALLBACK_URL,
    };
    let spatial_runtime = json!({
        "spatial_iri": "qualia://spatial/webizen",
        "chora_compatible_iri": "qualia://chora/universe",
        "spatial_graph_q42": {
            "url": admitted_graph.spatial_graph_url,
            "sha256": admitted_graph.spatial_graph_sha256,
            "admitted": admitted_graph.spatial_graph_admitted,
        },
        "boot_vibe_origin": source_origin,
        "realm_q42_url": bundle.scene_url,
        "realm_descriptor": admitted_graph.realm_descriptor,
        "login_required": false,
        "zero_json_boot": true,
        "cartridges_mounted": mounted_cartridges,
        "cartridge_q42_admitted": admitted_cart_q42,
        "mirror_directory_admitted": cart_res.mirror_directory_admitted,
        "manifest_pins_admitted": cart_res.manifest_pins_admitted,
        "hmc_tocs_probed": cart_res.hmc_tocs_probed,
        "realism_rig": realism_rig_json,
        "realism_rig_status": portal_setup.realism_rig_status.to_receipt_json(),
    });
    let (initial_shader_js, initial_shader_receipt) = portal_init::publish_initial_shader_timeline(
        &portal_setup.portal,
        &canvas,
        portal_setup.enable_temporal_cie_xyz,
    );
    if let Some(win) = web_sys::window() {
        if let Ok(js_spatial) = js_sys::JSON::parse(&spatial_runtime.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenSpatial".into(), &js_spatial);
        }
        let _ = js_sys::Reflect::set(&win, &"__webizenShaderPipeline".into(), &initial_shader_js);
    }
    let receipt = json!({"schema":"webizen.native-world-receipt/v1","spatial_runtime":spatial_runtime,"shader_pipeline":initial_shader_receipt,"gpu_timing_requested":gpu_timing,"ewm_streaming":ewm_streaming,"ewm_catalog_engine":ewm_catalog_engine,"ewm_overlapping":overlapping,"ewm_infosphere":infosphere,"ewm_live_place":live_place,"ewm_live_place_base":live_place_base,"ewm_unload":ewm_unload,"streaming":{"enabled":ewm_streaming,"default":false},"scene_graph":bundle.scene_graph_receipt,"served_build_identity":runtime_identity,"backend":backend,"graphics_backend":backend,"renderer":backend,"evicted_count":0,"ewm_evicted_total":0,"sky_lighting_ready":true,"requested_backend":graphics_init.requested_backend,"device_tier":graphics_init.device_tier.as_str(),"tier_budget":super::graphics::tier_budget_json(&graphics_init.tier_budget),"is_mobile":graphics_init.is_mobile,"reading_fallback":super::graphics::READING_FALLBACK_URL,"q42_sha256":admitted_graph.q42_hash,"q42_rows":admitted_graph.graph.rows,"q42_reader":"PoetSnapshot::admit_q42_slice","q42_engine":"GraphDatabase.sparql","vibe_sha256":hash(&source_bytes),"vibe_evaluator":"PoetSnapshot::eval_fn","assets":asset_receipts,"asset_bytes":total_bytes,"default_language":"en-AU","authority":"anonymous-public","controller":"Rust/WASM","upload":upload_receipt,"instances":instance_receipt,"graphics_initialisation":graphics_init.report,"presentation_settings":admitted_graph.settings,"textures":texture_receipts,"verified_texture_bindings":texture_bindings,"camp":macros_live.as_ref().map(|live| live.receipt()).unwrap_or(serde_json::Value::Null)});
    let state = Rc::new(RefCell::new(World {
        portal: portal_setup.portal,
        canvas: canvas.clone(),
        host: admitted_graph.host,
        source,
        graph: admitted_graph.graph,
        camera: admitted_graph.camera.clone(),
        goal: admitted_graph.camera,
        reduced,
        drag: None,
        last_input: 0.,
        last_frame: now(),
        last_receipt: now(),
        frames: 0,
        timings: frame_telemetry::FrameTelemetry::with_device_context(device_telemetry),
        pending_pick: false,
        pending_pick_age: 0,
        benchmarking: false,
        receipt,
        scene: bundle.scene,
        ewm: ewm_live,
        macros: macros_live,
        upload: upload_receipt,
        play_mode: false,
        play_observer: None,
        play_purpose: String::new(),
        play_focus_group: None,
        resident_js_assets: regional_assets,
        celestial_js_assets: None,
        water_hidden_for_space: false,
    }));
    super::stream::hooks::attach_evict_lru_handles(&state, None, 0);
    set_camera(&mut state.borrow_mut())?;
    ui::install_panel_toggle()?;
    play::install(&state)?;
    ui::install_controls(&state)?;
    input::install_input(&state)?;
    if let Some(region) = regional_drive {
        super::play::install_drive_region(&state, region.clone());
        region.stream(state.clone());
    }
    if ewm_streaming {
        play::init_ewm_bridge(
            &state,
            graphics_init.device_tier.as_str(),
            graphics_init.tier_budget.max_resident_triangles,
            graphics_init.tier_budget.max_gpu_memory_bytes as u64,
        );
        super::stream::spawn_catchment_streaming_loop(
            state.clone(),
            graphics_init.device_tier.as_str().to_string(),
            graphics_init.tier_budget,
        );
        super::hmc_zone_loader::spawn_community_grounds_hmc_streamer(state.clone());
    }
    super::anvil_output_guard::with_shared_runtime_mut(|rt| {
        rt.set_cartridge_harding_max_flash_hz(Some(
            portal_setup.realism_rig_status.harding_flash_guard_hz_max as f32,
        ));
        if let Ok(mut w) = state.try_borrow_mut() {
            let _ = rt.sync_world(&mut w);
            let reduced = w.reduced;
            let water_hidden = w.water_hidden_for_space;
            let canvas_clone = w.canvas.clone();
            rt.apply_portal_policy(&mut w.portal, &canvas_clone, reduced, water_hidden);
            rt.evaluate_world_frame(&mut w, super::now(), 16.67);
            w.receipt["anvil_output_guard"] = rt.to_receipt_json();
        }
    });
    let s = state.clone();
    let resize_budget = graphics_init.tier_budget;
    event(web_sys::window().unwrap().unchecked_ref(), "resize", move |_| {
        let Ok(mut w) = s.try_borrow_mut() else {
            return;
        };
        let live_raw_dpr = web_sys::window()
            .map(|win| win.device_pixel_ratio())
            .unwrap_or(1.0);
        let live_dpr = super::graphics::clamp_dpr(live_raw_dpr, settings_max_dpr, &resize_budget)
            * super::anvil_output_guard::active_governor_dpr_scale();
        let rect = w.canvas.get_bounding_client_rect();
        let (target_w, target_h) = super::graphics::clamp_render_dimensions(
            rect.width(),
            rect.height(),
            live_dpr,
            resize_budget.max_render_dim,
        );
        if target_w != w.canvas.width() || target_h != w.canvas.height() {
            let c = w.canvas.clone();
            if let Err(e) = w.portal.resize(c, target_w, target_h) {
                show_error(e);
            }
        }
    })?;
    text(
        "native-world-status",
        if super::instances::historical_epoch_year().is_some() {
            "1834 · Dr. John Lhotsky's Expedition across the Monaro & Snowy River — no huts, no gaol, no modern vehicles. Use the Epoch & Fire-Ecology bar below to navigate 1834–1866."
        } else {
            "Explore the spatial model. Your chosen path changes the presentation, never your rights."
        },
    );
    let lab_world = state.clone();
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(e) = super::instruments::install(lab_world).await {
            web_sys::console::error_1(&e);
            text(
                "native-lab-status",
                &e.as_string()
                    .unwrap_or("Proof instruments could not load".into()),
            );
        }
    });
    start_frames(state)?;
    Ok(())
}
