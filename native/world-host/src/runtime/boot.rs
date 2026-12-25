use super::*;
use super::stream::selection::unload;
use std::sync::atomic::AtomicBool;

const SPATIAL_GRAPH_VOLUME: &str = "/data/ewm/spatial-graph.q42";
const DEFAULT_PUBLIC_REALM_VOLUME: &str = "/data/ewm/realms/public-field-atlas.q42";
const DEFAULT_CAMP_LOGIC_VOLUME: &str = "/data/ewm/camp.q42";
const DEFAULT_TAXI_PARK_VOLUME: &str = "/data/ewm/space-camp/taxi-park.q42";
const TAXI_PARK_FRAGMENT_IRI: &str = "https://webizen.au/catalog/space-camp-taxi-park";
const SCENE_PLACEMENT_KIND: &str = "https://webizen.au/scene/placement";

/// LW-06: one-line fetch of `/data/ewm/places/<id>.q42` when it differs from the default realm.
pub(super) fn place_scene_volume_if_differs(place_id: &str) -> Option<String> {
    if place_id.is_empty()
        || !place_id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return None;
    }
    let url = format!("/data/ewm/places/{place_id}.q42");
    if url == DEFAULT_PUBLIC_REALM_VOLUME {
        None
    } else {
        Some(url)
    }
}

/// LW-06: admit a logic volume only when it is not the default camp logic volume.
#[allow(dead_code)]
pub(super) fn place_logic_volume_if_differs(url: Option<&str>) -> Option<String> {
    let url = url.filter(|u| !u.is_empty() && *u != DEFAULT_CAMP_LOGIC_VOLUME)?;
    Some(url.to_string())
}

/// Resolve inline `<script type="application/vnd.qualia.vibescript">` (or `application/x-vibe`)
/// when a public website embeds its no-login realm boot script directly in HTML.
fn read_inline_realm_vibescript() -> Option<String> {
    let doc = super::doc();
    if let Some(el) = doc.get_element_by_id("webizen-realm-vibe") {
        let txt = el.text_content().unwrap_or_default();
        if !txt.trim().is_empty() {
            return Some(txt);
        }
    }
    if let Ok(Some(el)) = doc.query_selector(
        "script[type='application/vnd.qualia.vibescript'], script[type='application/x-vibe']",
    ) {
        let txt = el.text_content().unwrap_or_default();
        if !txt.trim().is_empty() {
            return Some(txt);
        }
    }
    None
}

/// SPACE-06 sidecar: Enhancement members from taxi-park.q42 as extra static scene assets.
/// Project the realm scene graph first so taxi index 0 cannot reorder first-paint organs.
fn append_space_camp_enhancement_assets(host: &PoetSnapshot, scene: &mut Scene) {
    let Ok(index) = super::knowledge::QuinIndex::from_host(host) else {
        return;
    };
    let kind_pred = format!("{}kind", super::knowledge::REL);
    for uri in index.rel(TAXI_PARK_FRAGMENT_IRI, "hasEnhancementAsset") {
        let kind = index
            .many(&uri, &kind_pred)
            .into_iter()
            .next()
            .unwrap_or_default();
        if kind != super::knowledge::SCENE_ASSET {
            continue;
        }
        let Ok(id) = index.text(&uri, "id") else {
            continue;
        };
        // Parked ocs-star-taxi is stowed from the active campsite scene (Passat B7 converts to flight);
        // on-disk .10d/.q42 assets remain preserved.
        if id == "ocs-star-taxi" || scene.assets.iter().any(|a| a.id == id) {
            continue;
        }
        let Ok(url) = index.text(&uri, "url") else {
            continue;
        };
        let Ok(sha256) = index.text(&uri, "sha256") else {
            continue;
        };
        let colour = index
            .f32x4(&uri, ["colourR", "colourG", "colourB", "colourA"])
            .unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let mut placements = Vec::new();
        for p_uri in index.rel(&uri, "hasPlacement") {
            let p_kind = index
                .many(&p_uri, &kind_pred)
                .into_iter()
                .next()
                .unwrap_or_default();
            if p_kind != SCENE_PLACEMENT_KIND {
                continue;
            }
            let Ok(pid) = index.text(&p_uri, "id") else {
                continue;
            };
            let Ok(translation) = index.f64x3(&p_uri, "translation") else {
                continue;
            };
            let Ok(rotation) = index.f64x4(
                &p_uri,
                ["rotationX", "rotationY", "rotationZ", "rotationW"],
            ) else {
                continue;
            };
            let Ok(scale) = index.f64x3(&p_uri, "scale") else {
                continue;
            };
            placements.push(super::instances::Placement {
                id: pid,
                translation,
                rotation,
                scale,
            });
        }
        scene.assets.push(Asset {
            id,
            url,
            colour,
            sha256,
            placements,
        });
    }
}

pub(super) fn scene_asset_object(asset: &Asset, raw: &[u8]) -> Result<JsValue, JsValue> {
    let value = js_sys::Object::new();
    js_sys::Reflect::set(&value, &"bytes".into(), &js_sys::Uint8Array::from(raw))?;
    js_sys::Reflect::set(&value, &"id".into(), &asset.id.clone().into())?;
    for (name, channel) in ["r", "g", "b", "a"].iter().zip(asset.colour) {
        js_sys::Reflect::set(&value, &(*name).into(), &JsValue::from_f64(channel as f64))?;
    }
    Ok(value.into())
}

pub async fn boot() -> Result<(), JsValue> {
    super::creation_loader::install(true);
    element("native-world-status", "p")?.set_attribute("role", "status")?;
    text("native-world-status", "Initialising QualiaPortal spatial field view…");
    let canvas = element("native-world", "canvas")?.dyn_into::<HtmlCanvasElement>()?;
    let explicit_vibe_attr = canvas
        .get_attribute("data-boot-vibe")
        .or_else(|| canvas.get_attribute("data-vibe"))
        .filter(|s| !s.trim().is_empty());
    let (source_origin, source_bytes) = if explicit_vibe_attr.as_deref() == Some("inline") {
        let inline_src = read_inline_realm_vibescript()
            .ok_or_else(|| err("data-boot-vibe='inline' specified but no inline VibeScript <script> found"))?;
        ("inline:application/vnd.qualia.vibescript".to_string(), inline_src.into_bytes())
    } else if let Some(url) = explicit_vibe_attr {
        let raw = bytes(&url, 512 * 1024).await?;
        (url, raw)
    } else if let Some(inline_src) = read_inline_realm_vibescript() {
        ("inline:application/vnd.qualia.vibescript".to_string(), inline_src.into_bytes())
    } else if let Ok(raw) = bytes("/realms/public-field-atlas.vibe", 512 * 1024).await {
        ("/realms/public-field-atlas.vibe".to_string(), raw)
    } else {
        let fallback = "/world/field-study.vibe".to_string();
        let raw = bytes(&fallback, 512 * 1024).await?;
        (fallback, raw)
    };
    let runtime_identity = json_file("/pkg/native-world/runtime-identity.json", 512 * 1024).await?;
    if runtime_identity["schema"] != "webizen.native-runtime-identity/v1" {
        return Err(err("Unsupported served native build identity"));
    }
    if let Some(sig_val) = runtime_identity.get("qecp_signature").filter(|v| !v.is_null()) {
        let envelope: crate::qecp_signatures::QecpManifestEnvelope =
            serde_json::from_value(sig_val.clone()).map_err(err)?;
        let mut unsigned_identity = runtime_identity.clone();
        if let Some(obj) = unsigned_identity.as_object_mut() {
            obj.remove("qecp_signature");
        }
        let preimage = crate::qecp_signatures::canonical_json_bytes(&unsigned_identity).map_err(err)?;
        crate::qecp_signatures::verify_manifest_envelope(
            &envelope,
            crate::qecp_signatures::QECP_CTX_RUNTIME_IDENTITY,
            &preimage,
        )
        .map_err(err)?;
    }
    let source = String::from_utf8(source_bytes.clone()).map_err(err)?;
    let q42 = bytes("/publication/world.q42", 16 * 1024 * 1024).await?;
    let q42_hash = hash(&q42);
    let mut host = PoetSnapshot::default();
    super::knowledge::admit(&mut host, &q42, "publication", "world.q42").map_err(err)?;
    let spatial_graph_url = canvas
        .get_attribute("data-spatial-graph")
        .or_else(|| canvas.get_attribute("data-construct-graph"))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| SPATIAL_GRAPH_VOLUME.to_string());
    let mut spatial_graph_sha256 = String::new();
    let mut spatial_graph_admitted = false;
    if let Ok(cg_bytes) = bytes(&spatial_graph_url, 4 * 1024 * 1024).await {
        spatial_graph_sha256 = hash(&cg_bytes);
        spatial_graph_admitted = super::knowledge::admit(
            &mut host,
            &cg_bytes,
            "spatial-graph",
            "spatial-graph.q42",
        )
        .is_ok();
    }
    let graph = graph::from_host(&host).map_err(err)?;
    let settings = policy::evaluate(&mut host, &source, "world_settings", &[]).map_err(err)?;
    let realm_descriptor = policy::evaluate(&mut host, &source, "realm_boot", &[])
        .unwrap_or_else(|_| Value::Null);
    let camera: Camera = serde_json::from_value(settings["camera"].clone()).map_err(err)?;
    camera.validate().map_err(err)?;
    let location = js_sys::Reflect::get(&web_sys::window().unwrap(), &"location".into())?;
    let query = js_sys::Reflect::get(&location, &"search".into())?
        .as_string()
        .unwrap_or_default();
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
    let settings_max_dpr = settings["max_dpr"].as_f64();
    let pre_requested =
        super::graphics::parse_requested_backend(&query, canvas.get_attribute("data-backend").as_deref());
    let pre_budget =
        super::graphics::DeviceTier::pre_init_estimate(pre_requested, super::graphics::detect_mobile_viewport())
            .budget();
    let pre_dpr = super::graphics::clamp_dpr(raw_dpr, settings_max_dpr, &pre_budget);
    let rect = canvas.get_bounding_client_rect();
    let base_w = if rect.width() > 0. { rect.width() } else { 640. };
    let base_h = if rect.height() > 0. { rect.height() } else { 480. };
    let (pre_w, pre_h) = super::graphics::clamp_render_dimensions(
        base_w,
        base_h,
        pre_dpr,
        pre_budget.max_render_dim,
    );
    canvas.set_width(pre_w);
    canvas.set_height(pre_h);
    let mut graphics_init =
        super::graphics::initialise_with_query(canvas.clone(), &query).await?;
    let canvas = graphics_init.canvas.clone();
    let live_boot_raw_dpr = web_sys::window()
        .map(|win| win.device_pixel_ratio())
        .unwrap_or(raw_dpr);
    let dpr = super::graphics::clamp_dpr(
        live_boot_raw_dpr,
        settings_max_dpr,
        &graphics_init.tier_budget,
    );
    let (clamped_w, clamped_h) = super::graphics::clamp_render_dimensions(
        base_w,
        base_h,
        dpr,
        graphics_init.tier_budget.max_render_dim,
    );
    let dpr_changed = clamped_w != canvas.width() || clamped_h != canvas.height();
    if dpr_changed {
        canvas.set_width(clamped_w);
        canvas.set_height(clamped_h);
        graphics_init.report["canvas_width"] = json!(clamped_w);
        graphics_init.report["canvas_height"] = json!(clamped_h);
        super::graphics::publish(&graphics_init.report)?;
    }
    let backend = graphics_init
        .selected_backend
        .as_deref()
        .unwrap_or("");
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
    portal.set_sky_preset(settings["sky_preset"].as_u64().unwrap_or(1) as u32);
    let sun: [f32; 5] = serde_json::from_value(settings["sun"].clone()).map_err(err)?;
    portal.set_lighting(sun[0], sun[1], sun[2], sun[3], sun[4]);
    if let Some(ev) = settings["exposure_ev"].as_f64() {
        if !ev.is_finite() || !(-8.0..=8.0).contains(&ev) {
            return Err(err("Invalid Vibe exposure"));
        }
        portal.set_exposure_compensation(ev as f32);
    }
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
        == super::graphics::DeviceTier::TierA_DesktopWebGPU
        && !graphics_init.is_integrated_laptop
        && backend == "webgpu";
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
    // Gate 4-cascade sun shadow maps and full-screen SSAO strictly on discrete TierA WebGPU
    // so Dell/laptop integrated GPUs, mobile GPUs, and WebGL2 never stall on multi-pass foliage overdraw.
    portal.set_shadows_enabled(shadows_override.unwrap_or(is_discrete_tier_a));
    portal.set_screen_space_ao_enabled(is_discrete_tier_a);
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
    let enable_temporal_cie_xyz = temporal_override
        .unwrap_or(is_discrete_tier_a && !reduced_motion_pre);
    portal.set_auto_temporal_enabled(enable_temporal_cie_xyz);
    super::instances::set_active_instanced_draw_budget(
        super::stream::instanced_draw_budget_for_tier(graphics_init.device_tier.as_str()),
    );
    super::play::configure_plenum_gpu_backend(
        backend == "webgpu",
        graphics_init.is_mobile || graphics_init.is_integrated_laptop,
    );
    if let Some(win) = web_sys::window() {
        if let Ok(val) = js_sys::JSON::parse(&super::play::plenum_gpu_telemetry_json().to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenPlenum".into(), &val);
        }
    }
    let mut scene_url = if let Some(boot_q42) = canvas
        .get_attribute("data-boot-q42")
        .filter(|s| !s.trim().is_empty())
    {
        boot_q42
    } else if (backend == "webgl2"
        || graphics_init.requested_backend == "webgl2"
        || graphics_init.is_mobile)
        && canvas.has_attribute("data-scene-mobile")
    {
        canvas.get_attribute("data-scene-mobile").unwrap_or_default()
    } else {
        canvas.get_attribute("data-scene").unwrap_or_default()
    };
    if scene_url.is_empty() {
        scene_url = realm_descriptor["realm_q42"]
            .as_str()
            .or_else(|| settings["realm_q42"].as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(DEFAULT_PUBLIC_REALM_VOLUME)
            .to_string();
    }
    if scene_url.ends_with(".json") {
        return Err(err(
            "JSON scene manifests are retired; point the spatial field runtime at a .q42 realm volume and .vibe boot script",
        ));
    }
    if !scene_url.ends_with(".q42") {
        return Err(err("Unsupported native world realm volume (expected .q42)"));
    }
    let catalog_bytes = bytes("/data/ewm/catalog.q42", 2 * 1024 * 1024).await?;
    super::knowledge::admit(&mut host, &catalog_bytes, "catalog", "catalog.q42").map_err(err)?;
    if let Ok(species_bytes) = bytes("/data/ewm/species-catalog.q42", 2 * 1024 * 1024).await {
        let _ = super::knowledge::admit(
            &mut host,
            &species_bytes,
            "species-catalog",
            "species-catalog.q42",
        );
    }
    if let Ok(cosmos_bytes) = bytes("/data/ewm/cosmos-catalog.q42", 1024 * 1024).await {
        let _ = super::knowledge::admit(
            &mut host,
            &cosmos_bytes,
            "cosmos-catalog",
            "cosmos-catalog.q42",
        );
    }
    let spatial_dir_url = canvas
        .get_attribute("data-spatial-dir")
        .or_else(|| canvas.get_attribute("data-construct-dir"))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "/data/ewm/spatial-directory.q42".to_string());
    if let Ok(spatial_dir_bytes) = bytes(&spatial_dir_url, 512 * 1024).await {
        let _ = super::knowledge::admit(
            &mut host,
            &spatial_dir_bytes,
            "spatial-directory",
            "spatial-directory.q42",
        );
    }
    let q42_bytes = bytes(&scene_url, 16 * 1024 * 1024).await?;
    let scene_hash = hash(&q42_bytes);
    super::knowledge::admit(&mut host, &q42_bytes, "scene", "scene.q42").map_err(err)?;
    let projected = super::scene_q42::from_host(&host).map_err(err)?;
    // Space-taxi / space-camp sidecar is NOT placed in the Australian bush by default;
    // assets remain preserved in the Permissive Commons library and load only if a realm explicitly requests `taxi_park_q42`.
    let taxi_park_url = realm_descriptor["taxi_park_q42"]
        .as_str()
        .unwrap_or("");
    if !taxi_park_url.is_empty() {
        if let Ok(taxi_park_bytes) = bytes(taxi_park_url, 1024 * 1024).await {
            let _ = super::knowledge::admit(
                &mut host,
                &taxi_park_bytes,
                "taxi-park",
                "taxi-park.q42",
            );
        }
    }
    let catalog = super::catalog::Catalog::from_host(&mut host).map_err(err)?;
    let water_raw = bytes(&projected.water_url, 16 * 1024 * 1024).await?;
    if hash(&water_raw) != projected.water_sha256 {
        return Err(err("Water container digest mismatch"));
    }
    let mut scene = projected.scene;
    if !taxi_park_url.is_empty() {
        append_space_camp_enhancement_assets(&host, &mut scene);
    }
    // Celestial globes Range in when ScaleRegime leaves LocalEnu (with mathematical cold-boot sphere synthesis).
    let mut parsed_water = super::scene_q42::water_from_bytes(&water_raw).map_err(err)?;
    if let Some(ref mut hyd) = parsed_water.hydrology {
        hyd.quality_tier = hyd.quality_tier.min(tier_water_quality);
    }
    let water_format = if water_raw.starts_with(b"QBDL") {
        "hmc"
    } else {
        "10d"
    };
    let water_regime = parsed_water
        .hydrology
        .as_ref()
        .map(|h| h.regime.clone())
        .unwrap_or_else(|| "river".into());
    let water_profile = parsed_water
        .hydrology
        .as_ref()
        .map(|h| h.profile.clone())
        .unwrap_or_else(|| "eucalyptus_blackwater".into());
    let water_obstacles = parsed_water
        .hydrology
        .as_ref()
        .map(|h| h.obstacles_packed.len() / 8)
        .unwrap_or(0);
    let water_emf_bricks = parsed_water
        .hydrology
        .as_ref()
        .map(|h| h.optics_emf_bricks)
        .unwrap_or(0);
    scene.water = Some(parsed_water);
    let scene_graph_receipt = json!({
        "format":"q42",
        "url":scene_url,
        "sha256":scene_hash,
        "reader":"PoetSnapshot::admit_q42_slice",
        "encoding":"q42vol-v4-cbor-ld",
        "engine":"GraphDatabase.sparql",
        "catalog_url":"/data/ewm/catalog.q42",
        "catalog_sha256":hash(&catalog_bytes),
        "gis_terrain":catalog.join.gis_terrain,
        "sparql_hits":catalog.join.sparql_hits,
        "first_paint":catalog.join.first_paint,
        "water_url":projected.water_url,
        "water_sha256":projected.water_sha256,
        "water_format":water_format,
        "water_regime":water_regime,
        "water_profile":water_profile,
        "water_obstacles":water_obstacles,
        "water_emf_bricks":water_emf_bricks,
        "logic_url":projected.logic_url.clone()
    });
    let logic_url = projected.logic_url;
    let admitted_catalog = Some(catalog);
    if scene.schema != "webizen.native-world/v1"
        || scene.assets.is_empty()
        || scene.assets.len() > 512
    {
        return Err(err("Unsupported native world artifact manifest"));
    }
    let macros_live = if ewm_streaming {
        if let Some(url) = logic_url.as_deref() {
            let logic_bytes = bytes(url, 2 * 1024 * 1024).await?;
            let logic_name = url.rsplit('/').next().unwrap_or("logic.q42");
            super::knowledge::admit(&mut host, &logic_bytes, "logic", logic_name).map_err(err)?;
            Some(super::macros::Live::from_world(&mut host, &source).map_err(err)?)
        } else {
            None
        }
    } else {
        None
    };
    let texture_receipts = super::textures::hydrate(&mut portal, &scene.textures).await?;
    if let Some(skipped) = texture_receipts["skipped_count"].as_u64().filter(|&n| n > 0) {
        super::graphics::record_boot_phase(
            "textures-fallback-skipped",
            Some(&format!("skipped={skipped};backend={backend}")),
        );
    }
    let mut total_bytes = 0usize;
    let mut pointer_sha256 = String::new();
    let mut overlapping = Vec::new();
    let mut infosphere = false;
    let mut ewm_live = None;
    let mut regional_assets = None;
    let (uploaded, upload_receipt, asset_receipts, texture_bindings) = if ewm_streaming {
        let catalog = admitted_catalog.ok_or(err("Streaming woodland needs the catalog Q42"))?;
        let paint = super::stream::load_first_paint(&mut portal, &scene, &camera, catalog).await?;
        total_bytes = paint.total_bytes;
        pointer_sha256 = paint.pointer_sha256;
        overlapping = paint.overlapping;
        infosphere = paint.infosphere;
        ewm_live = Some(EwmLive {
            catalog: paint.catalog,
            selection: paint.selection,
            colours: paint.colours,
            textures: scene.textures.clone(),
            // Catchment streaming loop replaces legacy 64-asset white-trunk enhancement
            // immediately after first paint without stalling `ewm.busy` for 30+ seconds.
            enhancement_pending: false,
            catchment_owns_window: settings["catchment_owns_window"]
                .as_bool()
                .unwrap_or_else(|| scene_url.starts_with("/data/ewm/realms/")),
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
        let assets = js_sys::Array::new();
        let mut texture_bindings = 0;
        let mut material_registry = Vec::new();
        let mut asset_receipts = Vec::new();
        for (n, a) in scene.assets.iter().enumerate() {
            text(
                "native-world-status",
                &format!(
                    "Opening the landscape — {} of {}",
                    n + 1,
                    scene.assets.len()
                ),
            );
            let raw = match bytes(&a.url, 64 * 1024 * 1024).await {
                Ok(raw) => raw,
                Err(_) if super::celestial_bodies::is_celestial_mesh_id(&a.id) => continue,
                Err(e) => return Err(e),
            };
            total_bytes += raw.len();
            if total_bytes > 256 * 1024 * 1024 {
                return Err(err("Native world exceeds its asset byte budget"));
            }
            if hash(&raw) != a.sha256 {
                if super::celestial_bodies::is_celestial_mesh_id(&a.id) {
                    continue;
                }
                return Err(err(format!("Asset digest mismatch: {}", a.id)));
            }
            super::admission::check(&a.id, &raw)?;
            if a.id.contains("terrain") {
                super::register_terrain_height_grid_from_10d(&raw);
            }
            texture_bindings +=
                super::textures::verify_asset(&a.id, &raw, &scene.textures, &mut material_registry)?;
            assets.push(&scene_asset_object(a, &raw)?);
            asset_receipts.push(json!({"id":a.id,"sha256":a.sha256}));
        }
        let uploaded = portal.load_scene_assets(&assets)?;
        regional_assets = Some(assets);
        let upload_receipt: Value = serde_json::from_str(
            &js_sys::JSON::stringify(&uploaded)?
                .as_string()
                .ok_or(err("Invalid native upload receipt"))?,
        )
        .map_err(err)?;
        (uploaded, upload_receipt, asset_receipts, texture_bindings)
    };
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
            &mut portal,
            &scene,
            &upload_receipt,
            macros_live.as_ref(),
            camera.target,
            graphics_init.tier_budget.max_resident_triangles,
        )?
    } else {
        super::instances::bind(&mut portal, &scene, &upload_receipt, None)?
    };
    let admitted = portal.scene_render_receipt()?;
    let got_indices = js_sys::Reflect::get(&admitted, &"index_count".into())?
        .as_f64()
        .unwrap_or(0.) as u64;
    let authored_triangles = js_sys::Reflect::get(&uploaded, &"total_triangles".into())?
        .as_f64()
        .unwrap_or(0.) as u64;
    if got_indices != authored_triangles * 3 {
        if backend == "webgpu" {
            return Err(err("Native GPU admission reduced the authored scene; use the reading view while a smaller native scene is prepared"));
        }
        web_sys::console::warn_1(
            &format!(
                "[webizen::boot] WebGL2/fallback mesh decimated from {} to {} indices within fallback cap",
                authored_triangles * 3,
                got_indices
            )
            .into(),
        );
    }
    if !ewm_streaming {
        if let Some(expected) = scene.triangle_count {
            if expected != authored_triangles {
                return Err(err("Native triangle total differs from published manifest"));
            }
        }
        if let Some(expected) = scene.vertex_count {
            let got = js_sys::Reflect::get(&admitted, &"vertex_count".into())?
                .as_f64()
                .unwrap_or(0.) as u64;
            if expected != got {
                return Err(err("Native vertex total differs from published manifest"));
            }
        }
    }
    // Native tensor markers use graph positions; identity stays in the exact graph order.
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
        regional_drive.is_none() && settings["scene_mode"] != "reference-model"
            && settings["markers_visible"].as_bool().unwrap_or(true),
    );
    if let Some(ref water) = scene.water {
        super::apply_scene_water(&mut portal, water, &settings)?;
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
            let rx = super::locomotion::catchment_river_x(z);
            if super::locomotion::catchment_height_at(rx, z) as f32 > water_y + 0.02 {
                occlusion_samples += 1;
            }
        }
        super::rdf_diagnostics::with_timeline_mut(|tl| {
            tl.record_water(
                super::now(),
                &projected.water_url,
                water_format,
                &water_regime,
                &water_profile,
                water_y,
                water_obstacles,
                occlusion_samples,
            );
            for a in &scene.assets {
                let shader_label = if super::rdf_diagnostics::is_flora_asset_id(&a.id, &a.url) {
                    "mesh.wgsl+prospect_d_emf_sggx"
                } else {
                    "mesh.wgsl+emf_4lane"
                };
                tl.record_admitted(
                    super::now(),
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
        super::rdf_diagnostics::publish_dom_n3(super::now());
    }
    let reduced = web_sys::window()
        .unwrap()
        .match_media("(prefers-reduced-motion: reduce)")?
        .map(|m| m.matches())
        .unwrap_or(false);
    portal.set_animation_reduced_motion(reduced);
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
    let ewm_unload = if ewm_streaming {
        unload::V1_UNLOAD
    } else {
        ""
    };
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
    let sanctuary_quarantine = crate::port_4242_bridge::SanctuaryQuarantineLedger::new()
        .public_status_json(crate::port_4242_bridge::BridgeExecutionMode::StandaloneWasmFallback);
    let permissive_commons =
        super::dynamic_world::PermissiveCommonsContractSummary::for_context(
            super::dynamic_world::CommonsUsageContext::PeopleLedCivicsNoCharge,
        );
    let spatial_runtime = json!({
        "spatial_iri": "qualia://spatial/webizen",
        "chora_compatible_iri": "qualia://chora/universe",
        "spatial_graph_q42": {
            "url": spatial_graph_url,
            "sha256": spatial_graph_sha256,
            "admitted": spatial_graph_admitted,
        },
        "boot_vibe_origin": source_origin,
        "realm_q42_url": scene_url,
        "realm_descriptor": realm_descriptor,
        "login_required": false,
        "zero_json_boot": true,
        "sanctuary_quarantine": sanctuary_quarantine,
        "social_credential_seams": [
            "shacl_credential_gate",
            "SD-CBOR-LD",
            "SD-NQuin48",
            "QECP-Ed25519-ML-DSA-87"
        ],
        "permissive_commons": permissive_commons,
    });
    let query_param = |key: &str| -> Option<String> {
        query.trim_start_matches('?').split('&').find_map(|p| {
            let (k, v) = p.split_once('=')?;
            if k == key {
                Some(v.to_string())
            } else {
                None
            }
        })
    };
    if let Some(band_raw) = query_param("emf-band") {
        if let Ok(band_id) = band_raw.parse::<u32>() {
            let stokes_gain = query_param("stokes-gain")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(0.0);
            let stokes_angle = query_param("stokes-angle")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(0.0);
            portal.set_water_emf_band(band_id, stokes_gain, stokes_angle)?;
        }
    }
    let initial_shader_js = portal.shader_pipeline_receipt();
    let initial_shader_str = js_sys::JSON::stringify(&initial_shader_js)
        .ok()
        .and_then(|s| s.as_string())
        .unwrap_or_default();
    if !initial_shader_str.is_empty() {
        let _ = canvas.set_attribute("data-shader-pipeline", &initial_shader_str);
    }
    let initial_shader_receipt: Value = serde_json::from_str(&initial_shader_str).unwrap_or(Value::Null);
    let backend_lbl = initial_shader_receipt["backend"].as_str().unwrap_or("gpu");
    let hdr_lbl = if initial_shader_receipt["hdr_scene_rgba16f"].as_bool().unwrap_or(false) {
        "Rgba16Float CIE-XYZ"
    } else {
        "SDR Dithered"
    };
    let shader_summary_line = format!(
        "{backend_lbl} · {hdr_lbl} · mesh.wgsl+foliage_sggx+PROSPECT-D · water.wgsl+Q42EMF64 · sky.wgsl · emf_volumetric"
    );
    super::rdf_diagnostics::with_timeline_mut(|tl| {
        tl.set_gpu_shader_summary(shader_summary_line);
        let t_now = super::now();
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
                super::rdf_diagnostics::EventKind::ShaderBound,
                pass_id,
                "qualia://etalon/shaders/wesl-emf-v2",
                detail,
            );
        }
    });
    super::rdf_diagnostics::publish_dom_n3(super::now());
    if let Some(win) = web_sys::window() {
        if let Ok(js_spatial) = js_sys::JSON::parse(&spatial_runtime.to_string()) {
            let _ = js_sys::Reflect::set(&win, &"__webizenSpatial".into(), &js_spatial);
        }
        let _ = js_sys::Reflect::set(&win, &"__webizenShaderPipeline".into(), &initial_shader_js);
    }
    let receipt = json!({"schema":"webizen.native-world-receipt/v1","spatial_runtime":spatial_runtime,"shader_pipeline":initial_shader_receipt,"gpu_timing_requested":gpu_timing,"ewm_streaming":ewm_streaming,"ewm_catalog_engine":pointer_sha256,"ewm_overlapping":overlapping,"ewm_infosphere":infosphere,"ewm_live_place":live_place,"ewm_live_place_base":live_place_base,"ewm_unload":ewm_unload,"streaming":{"enabled":ewm_streaming,"default":false},"scene_graph":scene_graph_receipt,"served_build_identity":runtime_identity,"renderer":backend,"requested_backend":graphics_init.requested_backend,"device_tier":graphics_init.device_tier.as_str(),"tier_budget":super::graphics::tier_budget_json(&graphics_init.tier_budget),"is_mobile":graphics_init.is_mobile,"reading_fallback":super::graphics::READING_FALLBACK_URL,"q42_sha256":q42_hash,"q42_rows":graph.rows,"q42_reader":"PoetSnapshot::admit_q42_slice","q42_engine":"GraphDatabase.sparql","vibe_sha256":hash(&source_bytes),"vibe_evaluator":"PoetSnapshot::eval_fn","assets":asset_receipts,"asset_bytes":total_bytes,"default_language":"en-AU","authority":"anonymous-public","controller":"Rust/WASM","upload":upload_receipt,"instances":instance_receipt,"graphics_initialisation":graphics_init.report,"presentation_settings":settings,"textures":texture_receipts,"verified_texture_bindings":texture_bindings,"camp":macros_live.as_ref().map(|live| live.receipt()).unwrap_or(serde_json::Value::Null)});
    let state = Rc::new(RefCell::new(World {
        portal,
        canvas: canvas.clone(),
        host,
        source,
        graph,
        camera: camera.clone(),
        goal: camera,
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
        scene,
        ewm: ewm_live,
        macros: macros_live,
        upload: upload_receipt,
        play_mode: false,
        play_observer: None,
        play_purpose: String::new(),
        play_focus_group: None,
        resident_js_assets: regional_assets.clone(),
        celestial_js_assets: None,
        water_hidden_for_space: false,
    }));
    if let Some(win) = web_sys::window() {
        let emf_state = state.clone();
        let emf_cb = Closure::<dyn FnMut(u32, f32, f32) -> Result<JsValue, JsValue>>::new(
            move |band_id: u32, stokes_gain: f32, analyzer_angle_rad: f32| {
                let mut w = emf_state
                    .try_borrow_mut()
                    .map_err(|_| err("world state busy"))?;
                w.portal
                    .set_water_emf_band(band_id, stokes_gain, analyzer_angle_rad)?;
                w.portal.invalidate_temporal_history();
                let updated = w.portal.shader_pipeline_receipt();
                if let Some(win_inner) = web_sys::window() {
                    let _ = js_sys::Reflect::set(
                        &win_inner,
                        &"__webizenShaderPipeline".into(),
                        &updated,
                    );
                }
                Ok(updated)
            },
        );
        let _ = js_sys::Reflect::set(
            &win,
            &"__webizenSetEmfObserver".into(),
            emf_cb.as_ref().unchecked_ref(),
        );
        emf_cb.forget();
    }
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
    event(
        web_sys::window().unwrap().unchecked_ref(),
        "resize",
        move |_| {
            let Ok(mut w) = s.try_borrow_mut() else {
                return;
            };
            let live_raw_dpr = web_sys::window()
                .map(|win| win.device_pixel_ratio())
                .unwrap_or(1.0);
            let live_dpr = super::graphics::clamp_dpr(
                live_raw_dpr,
                settings_max_dpr,
                &resize_budget,
            ) * super::anvil_output_guard::active_governor_dpr_scale();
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
        },
    )?;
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
