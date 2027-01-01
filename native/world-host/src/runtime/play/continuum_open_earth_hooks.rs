// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Wave 3 Open Earth (`z0..z20`, `tilt=0°..90°`, 9 default-deny GIS layers, bitemporal clock)
//! and Wave 4 Continuum (`1 cm` -> `38.2 km` `167.48°` limb -> Solar System -> Alpha Centauri
//! 3D parallax -> Milky Way Sgr A*) window hooks and runtime coordination.

#[cfg(target_arch = "wasm32")]
use super::super::celestial_bodies;
#[cfg(target_arch = "wasm32")]
use super::super::gis_layers;
#[cfg(target_arch = "wasm32")]
use super::super::locomotion;
#[cfg(target_arch = "wasm32")]
use super::super::ocs_frames::{
    reconcile_core_and_space_pose, OcsGalacticPose64, ScaleRegime,
};
#[cfg(target_arch = "wasm32")]
use crate::runtime::event;
#[cfg(target_arch = "wasm32")]
use serde_json::{json, Value};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{closure::Closure, JsCast};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use super::super::stellar_octree;
#[cfg(target_arch = "wasm32")]
use super::super::world_grid::{
    open_earth_viewport, zone_routing,
};
#[cfg(target_arch = "wasm32")]
use super::prelude::*;
#[cfg(target_arch = "wasm32")]
use super::*;
#[cfg(target_arch = "wasm32")]
use std::cell::Cell;

#[cfg(target_arch = "wasm32")]
thread_local! {
    static CONTINUUM_HOOKS_INSTALLED: Cell<bool> = const { Cell::new(false) };
}

/// Resolve a region slug and optional `(lat, lon)` override without falling back to Cotter for
/// distant global cities (`Perth`, `Daintree`, `Canberra`, `Melbourne`, `London`, `Tokyo`).
pub(super) fn resolve_global_place_route(
    slug: &str,
    label: &str,
    lat_opt: Option<f64>,
    lon_opt: Option<f64>,
) -> crate::runtime::world_grid::zone_routing::ZoneRouteTarget {
    use crate::runtime::world_grid::zone_routing;
    let clean = slug.trim().trim_start_matches('#').to_ascii_lowercase();
    if let (Some(la), Some(lo)) = (
        lat_opt.filter(|v| v.is_finite()),
        lon_opt.filter(|v| v.is_finite()),
    ) {
        let alt = zone_routing::resolve_named_place_wgs84(&clean)
            .or_else(|| zone_routing::resolve_named_place_wgs84(label))
            .map(|n| n.3)
            .unwrap_or(15.0);
        return zone_routing::route_plenum_zone_wgs84(&clean, label, la, lo, alt);
    }
    if let Some(named) = zone_routing::resolve_zone_route_for_name(&clean, None)
        .or_else(|| zone_routing::resolve_zone_route_for_name(label, None))
    {
        return named;
    }
    match clean.as_str() {
        "omeo-1834" | "omeo" | "hist-lake-omeo-kariwon-1835" => {
            zone_routing::route_plenum_zone_wgs84(&clean, label, -37.100, 147.596, 685.0)
        }
        "sydney" | "sydney-cbd" | "port-jackson" => {
            zone_routing::route_plenum_zone_wgs84(&clean, label, -33.868, 151.209, 18.0)
        }
        "talbingo" | "talbingo-jounama" => {
            zone_routing::route_plenum_zone_wgs84(&clean, label, -35.581, 148.301, 545.0)
        }
        _ => zone_routing::route_plenum_zone_wgs84(
            if clean.is_empty() { "cotter" } else { &clean },
            label,
            zone_routing::COTTER_DATUM_LAT,
            zone_routing::COTTER_DATUM_LON,
            zone_routing::COTTER_DATUM_ALT_M,
        ),
    }
}

#[cfg(target_arch = "wasm32")]
fn js_json(val: &Value) -> JsValue {
    js_sys::JSON::parse(&val.to_string()).unwrap_or(JsValue::NULL)
}

#[cfg(target_arch = "wasm32")]
pub(super) fn publish_region_state_js(region_id: &str, lat_deg: f64, lon_deg: f64, zoom: f64, tilt_deg: f64) {
    let Some(win) = web_sys::window() else { return; };
    let z_u8 = zoom.round().clamp(0.0, 20.0) as u8;
    let tile_zxy = zone_routing::wgs84_to_slippy_zxy(lat_deg, lon_deg, z_u8);
    let mode = open_earth_viewport::projection_mode_for_tilt(tilt_deg);
    let payload = json!({
        "id": region_id,
        "region_id": region_id,
        "lat_deg": lat_deg,
        "lon_deg": lon_deg,
        "zoom": zoom,
        "tilt_deg": tilt_deg,
        "tile_zxy": tile_zxy,
        "projection_mode": mode,
        "ellipsoid": open_earth_viewport::ELLIPSOID_WGS84_GDA2020,
    });
    let _ = js_sys::Reflect::set(&win, &JsValue::from_str("__webizenRegionState"), &js_json(&payload));
}

#[cfg(target_arch = "wasm32")]
fn parse_f64_query_param(name: &str) -> Option<f64> {
    let search = web_sys::window()?.location().search().ok()?;
    let prefix = format!("{name}=");
    for pair in search.trim_start_matches('?').split('&') {
        if let Some(v) = pair.strip_prefix(&prefix) {
            if let Ok(n) = v.parse::<f64>() {
                if n.is_finite() { return Some(n); }
            }
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
fn apply_camera_tilt_to_world(state: &Shared, tilt_deg: f64) -> Value {
    let clamped = tilt_deg.clamp(0.0, 90.0);
    let tel = open_earth_viewport::OPEN_EARTH_VIEWPORT.with(|cell| cell.borrow_mut().set_tilt_deg(clamped));
    let t = clamped / 90.0;
    // tilt=0 deg -> top-down nadir map view; tilt=90 deg -> eye-level 3D street perspective.
    let target_pitch = (-1.52 * (1.0 - t) + (-0.12) * t) as f32;
    let target_zoom = (260.0 * (1.0 - t) + 18.0 * t).max(4.0) as f32;
    let region_id = super::super::world_grid::active_region_id();
    let (lat, lon) = (tel.lat, tel.lon);
    if let Ok(mut w) = state.try_borrow_mut() {
        let _ = locomotion::with_core_mut(|core| {
            core.pitch = target_pitch;
            core.fly_zoom = target_zoom;
        });
        w.camera.pitch = target_pitch;
        w.camera.zoom = target_zoom;
        w.goal = w.camera.clone();
        w.receipt["open_earth"] = serde_json::to_value(&tel).unwrap_or(Value::Null);
        let _ = super::super::set_camera(&mut w);
    }
    publish_region_state_js(&region_id, lat, lon, tel.zoom, clamped);
    serde_json::to_value(&tel).unwrap_or(Value::Null)
}

#[cfg(target_arch = "wasm32")]
fn apply_continuum_stage(state: &Shared, stage: &str, alt_override_m: Option<f64>, target_id: Option<&str>) -> Value {
    let clean = stage.trim().to_ascii_lowercase();
    let (regime, altitude_m, star_target) = match clean.as_str() {
        "local" | "local-1cm" | "local-enu" => (ScaleRegime::LocalEnu, alt_override_m.unwrap_or(1.75), None),
        "earth-limb" | "limb" | "stratosphere" => (ScaleRegime::PlanetaryWgs84, alt_override_m.unwrap_or(38_200.0), None),
        "solar-system" | "heliocentric" | "solar" => (ScaleRegime::HeliocentricIcrf, alt_override_m.unwrap_or(1.496e11), None),
        "alpha-centauri" | "interstellar" => (ScaleRegime::GalacticCosmos, alt_override_m.unwrap_or(4.13e16), Some(target_id.unwrap_or("did:q42:cosmos:alpha-centauri"))),
        "milky-way-sgr-a" | "milky-way" | "galactic" | "sgr-a" => (ScaleRegime::GalacticCosmos, alt_override_m.unwrap_or(2.523e20), Some(target_id.unwrap_or("did:q42:cosmos:sgr-a-star"))),
        _ => (ScaleRegime::PlanetaryWgs84, alt_override_m.unwrap_or(38_200.0), target_id),
    };
    let limb = celestial_bodies::compute_earth_limb_geometry(
        celestial_bodies::EARTH_MEAN_RADIUS_M,
        altitude_m,
    );
    let (near_m, far_m) = celestial_bodies::recommended_camera_near_far_m(altitude_m);

    if let Some(did) = star_target {
        stellar_octree::with_engine_mut(|eng| {
            if let Some(plan) = eng.target_star_by_id(did) {
                let d = plan.target_pos_icrf_pc;
                let s = plan.arrival_standoff_pc;
                eng.observer_icrf_pc = [d[0], d[1], d[2] + s];
                eng.last_warp_speed_mps = stellar_octree::MAX_WARP_SPEED_MPS;
                eng.active_descent = None;
                eng.rebuild_gpu_buffers(4096, 1200);
            }
        });
    } else if matches!(regime, ScaleRegime::LocalEnu | ScaleRegime::PlanetaryWgs84 | ScaleRegime::HeliocentricIcrf) {
        stellar_octree::with_engine_mut(|eng| {
            eng.observer_icrf_pc = [0.0, 0.0, 0.0];
            eng.selected_star_id = None;
            eng.active_descent = None;
            eng.rebuild_gpu_buffers(4096, 1200);
        });
    }

    let mut auth_pose = OcsGalacticPose64::from_local_enu_m([0.0, altitude_m, 0.0], 0.0);
    if regime == ScaleRegime::GalacticCosmos {
        let obs_pc = stellar_octree::with_engine_mut(|eng| eng.observer_icrf_pc);
        let cells_per_pc =
            crate::runtime::ocs_frames::PARSEC_M / crate::runtime::ocs_frames::DEFAULT_POSE_CELL_SIZE_M;
        let mut cells = [0_i64; 3];
        let mut residuals = [0.0_f64; 3];
        for i in 0..3 {
            let c = (obs_pc[i] * cells_per_pc).round() as i64;
            cells[i] = c;
            residuals[i] = (obs_pc[i] - (c as f64) / cells_per_pc)
                * crate::runtime::ocs_frames::PARSEC_M;
        }
        auth_pose = OcsGalacticPose64::from_split(cells, residuals, 0.0);
    }
    let mut core_pos = [0.0_f64; 3];
    let mut space_pos_m = [0.0_f64; 3];
    let _ = locomotion::with_core_mut(|core| {
        core.regime = regime;
        core.pos = [0.0, altitude_m, 0.0];
        core.eye_y = altitude_m;
        core_pos = core.pos;
    });
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        let _ = reconcile_core_and_space_pose(&mut br.floating_origin, auth_pose, &mut core_pos, &mut space_pos_m);
        if matches!(regime, ScaleRegime::PlanetaryWgs84 | ScaleRegime::HeliocentricIcrf) {
            let seeded = celestial_bodies::chase_space_camera_world(&br.ocs_tree, [0.0, altitude_m, 0.0], altitude_m).0;
            space_pos_m = [seeded.x, seeded.y, seeded.z];
        }
        br.convertible_craft.space_pos_m = space_pos_m;
        br.convertible_craft.space_seeded_for_planetary = regime == ScaleRegime::PlanetaryWgs84;
        br.convertible_craft.space_seeded_for_heliocentric = regime == ScaleRegime::HeliocentricIcrf;
    });
    let stellar_tel = stellar_octree::global_telemetry_json();
    let limb_json = json!({
        "stage": clean,
        "altitude_m": altitude_m,
        "planet_radius_m": limb.radius_m,
        "apparent_angular_diameter_deg": limb.angular_diameter_deg,
        "horizon_distance_m": limb.horizon_distance_m,
        "dip_angle_deg": limb.horizon_dip_deg,
        "near_m": near_m,
        "far_is_infinite": far_m.is_infinite(),
    });
    if let Ok(mut w) = state.try_borrow_mut() {
        let _ = super::super::set_space_water_hidden(&mut w, regime != ScaleRegime::LocalEnu);
        match clean.as_str() {
            "earth-limb" | "limb" | "stratosphere" => {
                w.portal.set_sky_preset(0);
                w.portal.set_clear_color(0.02, 0.06, 0.16, 1.0);
                w.portal.set_exposure_compensation(-0.35);
                w.camera.yaw = 0.0;
                w.camera.pitch = 0.42;
                w.camera.zoom = 12.0;
                w.camera.target = [0.0, 0.45, 0.0];
                let earth_mounted = w
                    .scene
                    .assets
                    .iter()
                    .any(|a| a.id.contains("celestial-earth"));
                if !earth_mounted {
                    PLAY_BRIDGE.with(|b| {
                        b.borrow_mut()
                            .celestial_stream_attempted
                            .remove("celestial-earth");
                    });
                }
            }
            "solar-system" | "heliocentric" | "solar" => {
                w.portal.set_sky_preset(0);
                w.portal.set_clear_color(0.004, 0.006, 0.016, 1.0);
                w.portal.set_exposure_compensation(-0.22);
                w.portal.set_lighting(-0.55, 0.52, 0.65, 2.20, 0.46);
                w.camera.yaw = 0.0;
                w.camera.pitch = 0.22;
                w.camera.zoom = 80.0;
                w.camera.target = [0.0, 0.45, 0.0];
            }
            "alpha-centauri" | "interstellar" => {
                w.portal.set_sky_preset(0);
                w.portal.set_clear_color(0.008, 0.010, 0.024, 1.0);
                w.portal.set_exposure_compensation(-0.65);
                w.camera.pitch = 0.12;
                w.camera.zoom = 64.0;
            }
            "milky-way-sgr-a" | "milky-way" | "galactic" | "sgr-a" => {
                w.portal.set_sky_preset(0);
                w.portal.set_clear_color(0.018, 0.010, 0.028, 1.0);
                w.portal.set_exposure_compensation(-0.45);
                w.camera.pitch = 0.38;
                w.camera.zoom = 240.0;
            }
            _ => {
                w.portal.set_sky_preset(2);
                w.portal.set_clear_color(0.42, 0.62, 0.85, 1.0);
                w.portal.set_exposure_compensation(0.0);
                if regime == ScaleRegime::LocalEnu {
                    w.camera.pitch = 0.24;
                    w.camera.zoom = 14.0;
                    w.camera.target = [-18.0, 1.4, 28.0];
                }
            }
        }
        w.goal = w.camera.clone();
        w.receipt["locomotion"]["altitude_m"] = json!(altitude_m);
        w.receipt["locomotion"]["regime"] = json!(regime.as_str());
        w.receipt["earth_limb"] = limb_json.clone();
        w.receipt["stellar_octree"] = stellar_tel.clone();
        let _ = super::super::set_camera(&mut w);
        let clock_s = PLAY_BRIDGE.with(|b| b.borrow().space_clock_s);
        request_celestial_stream(state, &w);
        let _ = apply_celestial_scene_placements(&mut w, clock_s);
        flush_resident_instances(&mut w);
    }
    if let Some(win) = web_sys::window() {
        let _ = js_sys::Reflect::set(&win, &JsValue::from_str("__webizenStellarOctree"), &js_json(&stellar_tel));
    }
    json!({
        "ok": true,
        "stage": clean,
        "regime": regime.as_str(),
        "earth_limb": limb_json,
        "stellar_octree": stellar_tel,
    })
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
fn publish_epistemic_state_js() -> Value {
    let (year, branch) = super::super::plenum_world::with_live_plenum_world(|p| {
        (p.clock.valid_year, p.clock.scenario_branch)
    });
    let tel = super::super::epistemic_grid::epistemic_placement_telemetry_json(year, branch);
    if let Some(win) = web_sys::window() {
        let _ = js_sys::Reflect::set(
            &win,
            &JsValue::from_str("__webizenEpistemicState"),
            &js_json(&tel),
        );
    }
    tel
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
fn apply_epistemic_filter_opts(opts: &JsValue) -> Value {
    let mut policy = super::super::epistemic_grid::active_epistemic_policy();
    for (key, dst) in [
        ("empirical", &mut policy.empirical),
        ("model_estimate", &mut policy.model_estimate),
        ("hypothesis", &mut policy.hypothesis),
        ("counterfactual", &mut policy.counterfactual),
        ("fictional", &mut policy.fictional),
    ] {
        if let Some(b) = js_sys::Reflect::get(opts, &key.into())
            .ok()
            .and_then(|v| v.as_bool())
        {
            *dst = b;
        }
    }
    if let Ok(br_val) = js_sys::Reflect::get(opts, &"scenario_branch".into()) {
        if br_val.is_null() {
            policy.scenario_branch_override = None;
        } else if let Some(raw) = br_val.as_string() {
            policy.scenario_branch_override =
                super::super::epistemic_grid::parse_scenario_branch_token(&raw);
        }
    }
    super::super::epistemic_grid::set_epistemic_policy(policy);
    if let Some(year) = js_sys::Reflect::get(opts, &"valid_year".into())
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
    {
        super::super::plenum_world::set_live_plenum_epoch(&format!("{year:.0}"));
        super::super::instances::set_historical_epoch_year(Some(year.round() as i64));
    }
    super::super::instances::invalidate_fast_pack_cache();
    super::super::stream::request_coalesced_force_tick();
    publish_epistemic_state_js()
}

#[cfg(target_arch = "wasm32")]
pub(super) fn install_continuum_and_open_earth_hooks(state: &Shared, win: &web_sys::Window) -> Result<(), JsValue> {
    if CONTINUUM_HOOKS_INSTALLED.with(|c| c.replace(true)) {
        return Ok(());
    }
    gis_layers::install_gis_layers_window_hooks();
    open_earth_viewport::install_open_earth_window_hooks();

    // Sync initial HYG seed dome into the GPU-instanced 3D HEALPix octree immediately.
    PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        stellar_octree::sync_dome_into_octree(&br.star_dome);
        br.star_dome.render_overlay_dom(false, 0.0, 0.0, 0.0, false);
    });

    // Hydrate initial region & Open Earth viewport from URL query params (`?region=&lat=&lon=&zoom=&tilt=`).
    let query_region = super::super::world_grid::parse_region_query_params();
    let zoom_q = parse_f64_query_param("zoom").unwrap_or(14.0);
    let tilt_q = parse_f64_query_param("tilt").unwrap_or(0.0);
    let (init_id, init_lat, init_lon) = if let Some((slug, la, lo)) = query_region {
        let route = resolve_global_place_route(&slug, &slug, la, lo);
        let id = if route.exact_regional_pack_match { route.regional_pack_id } else { route.zone_id };
        (id, route.target_wgs84[0], route.target_wgs84[1])
    } else {
        let (la, lo) = super::super::world_grid::active_region_lat_lon();
        (super::super::world_grid::active_region_id(), la, lo)
    };
    super::super::world_grid::set_active_region_early(&init_id, init_lat, init_lon);
    open_earth_viewport::OPEN_EARTH_VIEWPORT.with(|c| {
        c.borrow_mut().fly_to(init_lat, init_lon, zoom_q, tilt_q);
    });
    publish_region_state_js(&init_id, init_lat, init_lon, zoom_q, tilt_q);

    // Same-origin hydration of `/data/ewm/gis/geospatial-layers.n3` (zero Rust recompile).
    spawn_local(async move {
        let _ = gis_layers::load_gis_layers_catalog_from_same_origin().await;
    });
    if let Ok(search) = win.location().search() {
        if let Some(stage_q) = search.trim_start_matches('?').split('&').filter_map(|p| p.split_once('=')).find_map(|(k, v)| (k == "continuum" && !v.trim().is_empty()).then_some(v.trim().to_string())) {
            let _ = apply_continuum_stage(state, &stage_q, parse_f64_query_param("alt_m"), None);
        }
    }

    // window.__webizenSetCameraTilt(tiltDeg)
    let s_tilt = state.clone();
    let tilt_cb = Closure::<dyn FnMut(f64) -> JsValue>::new(move |tilt_deg: f64| {
        js_json(&apply_camera_tilt_to_world(&s_tilt, tilt_deg))
    });
    let _ = js_sys::Reflect::set(win, &JsValue::from_str("__webizenSetCameraTilt"), tilt_cb.as_ref());
    tilt_cb.forget();

    // window.__webizenGetStellarOctreeTelemetry()
    let s_stel = state.clone();
    let stel_cb = Closure::<dyn FnMut() -> JsValue>::new(move || {
        let tel = stellar_octree::global_telemetry_json();
        if let Ok(mut w) = s_stel.try_borrow_mut() {
            w.receipt["stellar_octree"] = tel.clone();
        }
        js_json(&tel)
    });
    let _ = js_sys::Reflect::set(win, &JsValue::from_str("__webizenGetStellarOctreeTelemetry"), stel_cb.as_ref());
    stel_cb.forget();

    // window.__webizenSetContinuumStage({ stage, altitude_m, target_id })
    let s_stg = state.clone();
    let stg_cb = Closure::<dyn FnMut(JsValue) -> JsValue>::new(move |opts: JsValue| {
        let stage = js_sys::Reflect::get(&opts, &"stage".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
        let alt = js_sys::Reflect::get(&opts, &"altitude_m".into()).ok().and_then(|v| v.as_f64()).filter(|v| v.is_finite());
        let tid = js_sys::Reflect::get(&opts, &"target_id".into()).ok().and_then(|v| v.as_string());
        js_json(&apply_continuum_stage(&s_stg, &stage, alt, tid.as_deref()))
    });
    let _ = js_sys::Reflect::set(win, &JsValue::from_str("__webizenSetContinuumStage"), stg_cb.as_ref());
    stg_cb.forget();

    // window.__webizenWarpToStar(did)
    let s_warp = state.clone();
    let warp_cb = Closure::<dyn FnMut(String) -> JsValue>::new(move |did: String| {
        let stage = if did.contains("sgr-a") { "milky-way-sgr-a" } else { "alpha-centauri" };
        js_json(&apply_continuum_stage(&s_warp, stage, None, Some(&did)))
    });
    let _ = js_sys::Reflect::set(win, &JsValue::from_str("__webizenWarpToStar"), warp_cb.as_ref());
    warp_cb.forget();

    // CustomEvent: webizen:continuum-stage
    let s_ev_stg = state.clone();
    event(win.unchecked_ref(), "webizen:continuum-stage", move |e| {
        if let Some(d) = event_detail(&e) {
            let stage = detail_str(&d, "stage").unwrap_or_default();
            let alt = detail_f64(&d, "altitude_m");
            let tid = detail_str(&d, "target_id");
            let _ = apply_continuum_stage(&s_ev_stg, &stage, alt, tid.as_deref());
        }
    })?;

    // CustomEvent: webizen:open-earth-fly-to
    let s_ev_fly = state.clone();
    event(win.unchecked_ref(), "webizen:open-earth-fly-to", move |e| {
        if let Some(d) = event_detail(&e) {
            let (Some(lat), Some(lon)) = (detail_f64(&d, "lat"), detail_f64(&d, "lon")) else { return; };
            let zoom = detail_f64(&d, "zoom").unwrap_or(14.0);
            let tilt = detail_f64(&d, "tilt_deg").unwrap_or(0.0);
            let id = detail_str(&d, "id").unwrap_or_else(|| format!("wgs84-{lat:.2}-{lon:.2}"));
            super::super::world_grid::set_active_region_early(&id, lat, lon);
            publish_region_state_js(&id, lat, lon, zoom, tilt);
            let _ = apply_camera_tilt_to_world(&s_ev_fly, tilt);
        }
    })?;

    #[cfg(feature = "qualia-runtime")]
    {
        let _ = publish_epistemic_state_js();
        let epi_get_cb = Closure::<dyn FnMut() -> JsValue>::new(move || {
            js_json(&publish_epistemic_state_js())
        });
        let _ = js_sys::Reflect::set(
            win,
            &JsValue::from_str("__webizenGetEpistemicPlacementTelemetry"),
            epi_get_cb.as_ref(),
        );
        epi_get_cb.forget();

        let epi_set_cb = Closure::<dyn FnMut(JsValue) -> JsValue>::new(move |opts: JsValue| {
            js_json(&apply_epistemic_filter_opts(&opts))
        });
        let _ = js_sys::Reflect::set(
            win,
            &JsValue::from_str("__webizenSetEpistemicFilter"),
            epi_set_cb.as_ref(),
        );
        epi_set_cb.forget();

        event(win.unchecked_ref(), "webizen:epistemic-filter", move |e| {
            if let Some(d) = event_detail(&e) {
                let _ = apply_epistemic_filter_opts(&d);
            }
        })?;
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn install_continuum_and_open_earth_hooks(_state: &Shared, _win: &web_sys::Window) -> Result<(), JsValue> {
    Ok(())
}
