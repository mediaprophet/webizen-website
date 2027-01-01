// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! CustomEvent dispatch, Chora dataset inspection events, atmosphere/celestial sky overlay, and streaming status pill.

use super::super::*;
use super::state::{read_js_bool, read_js_string, read_js_usize, CELESTIAL_SKY};

pub(crate) fn emit_custom_event(name: &str, detail: &Value) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(detail_js) = js_sys::JSON::parse(&detail.to_string()) else {
        return;
    };
    let Ok(ctor_val) = js_sys::Reflect::get(&window, &"CustomEvent".into()) else {
        return;
    };
    let Ok(ctor) = ctor_val.dyn_into::<js_sys::Function>() else {
        return;
    };
    let init = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&init, &"detail".into(), &detail_js);
    let _ = js_sys::Reflect::set(&init, &"bubbles".into(), &JsValue::TRUE);
    let _ = js_sys::Reflect::set(&init, &"composed".into(), &JsValue::TRUE);
    let args = js_sys::Array::of2(&JsValue::from_str(name), &init);
    if let Ok(ev_val) = js_sys::Reflect::construct(&ctor, &args) {
        if let Ok(ev) = ev_val.dyn_into::<web_sys::Event>() {
            let _ = doc().dispatch_event(&ev);
        }
    }
}

/// Dispatch a `webizen:inspect-dataset` CustomEvent on `window` so Chora (or a
/// companion tablet host) can intercept and render botany, cooperative funding,
/// and place demographic dataset UI/UX natively.
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
pub(crate) fn dispatch_chora_inspect_dataset(kind: &str, id: &str, payload_json: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(ctor_val) = js_sys::Reflect::get(&window, &"CustomEvent".into()) else {
        return;
    };
    let Ok(ctor) = ctor_val.dyn_into::<js_sys::Function>() else {
        return;
    };
    let payload_val = serde_json::from_str::<Value>(payload_json)
        .unwrap_or_else(|_| json!({ "raw": payload_json }));
    let detail_json = json!({
        "kind": kind,
        "id": id,
        "payload": payload_val,
        "version": "0.0.41.8",
    })
    .to_string();
    let Ok(detail_js) = js_sys::JSON::parse(&detail_json) else {
        return;
    };
    let init = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&init, &"detail".into(), &detail_js);
    let _ = js_sys::Reflect::set(&init, &"bubbles".into(), &JsValue::TRUE);
    let _ = js_sys::Reflect::set(&init, &"composed".into(), &JsValue::TRUE);
    let _ = js_sys::Reflect::set(&init, &"cancelable".into(), &JsValue::TRUE);
    let args = js_sys::Array::of2(&JsValue::from_str("webizen:inspect-dataset"), &init);
    if let Ok(ev_val) = js_sys::Reflect::construct(&ctor, &args) {
        if let Ok(ev) = ev_val.dyn_into::<web_sys::Event>() {
            let _ = window.dispatch_event(&ev);
        }
    }
}

pub(crate) fn apply_atmosphere_spec(
    w: &mut World,
    spec: super::super::instruments::species::AtmosphereLightingSpec,
) {
    w.portal.set_sky_preset(spec.sky_preset);
    w.portal.set_clear_color(
        spec.clear_color[0],
        spec.clear_color[1],
        spec.clear_color[2],
        spec.clear_color[3],
    );
    w.portal
        .set_lighting(spec.sun[0], spec.sun[1], spec.sun[2], spec.sun[3], spec.sun[4]);
    w.portal.set_exposure_compensation(spec.exposure_ev);
    super::super::play::html_class(spec.starfield_active, "orbital-starfield");
    w.receipt["time_of_day"] = json!({
        "id": spec.id,
        "label": spec.label,
        "sky_preset": spec.sky_preset,
        "starfield_active": spec.starfield_active,
        "sun": spec.sun,
        "clear_color": spec.clear_color,
    });
    overlay_celestial_sky(w);
}

fn celestial_mesh_availability(w: &World) -> super::super::celestial_sky::MeshAvailability {
    let has = |id: &str| w.scene.assets.iter().any(|a| a.id == id);
    super::super::celestial_sky::MeshAvailability {
        earth: has(super::super::celestial_sky::MESH_EARTH),
        earth_atmosphere: has(super::super::celestial_sky::MESH_EARTH_ATMOSPHERE),
        moon: has(super::super::celestial_sky::MESH_MOON),
        sun: has(super::super::celestial_sky::MESH_SUN),
        starman: has(super::super::celestial_sky::MESH_STARMAN),
    }
}

/// SPACE-11: starfield / dark clear_color when boarded or regime != LocalEnu.
/// Does not teleport `earth-solar-orbit` to 420 m.
pub(super) fn overlay_celestial_sky(w: &mut World) {
    use super::super::celestial_sky::{GroundAtmosphere, SkyAuthority, SkyTickInput};
    let boarded = super::super::space_taxi::is_boarded()
        || super::super::play::is_convertible_craft_flying();
    let regime = super::super::locomotion::current_regime();
    let altitude_m = current_altitude_m(w);
    let preset = super::super::instruments::species::current_time_of_day();
    let (lat_deg, lon_deg) = super::super::world_grid::active_region_lat_lon();
    #[cfg(feature = "qualia-runtime")]
    let (utc_s, cloud) = (
        SKY_UTC_OVERRIDE_S.with(|c| c.get()).unwrap_or_else(|| preset.reference_utc_s()),
        SKY_CLOUD_COVER.with(|c| c.get()),
    );
    #[cfg(not(feature = "qualia-runtime"))]
    let (utc_s, cloud) = (preset.reference_utc_s(), 0.18_f32);
    let ground_spec = super::super::instruments::species::evaluate_ephemeris_atmosphere(
        lat_deg, lon_deg, utc_s, altitude_m, cloud,
    )
    .lighting;
    let input = SkyTickInput {
        boarded,
        regime,
        altitude_m,
        reduced_motion: w.reduced,
        meshes: celestial_mesh_availability(w),
        ground: GroundAtmosphere {
            sky_preset: ground_spec.sky_preset,
            clear_color: ground_spec.clear_color,
            sun: ground_spec.sun,
            exposure_ev: ground_spec.exposure_ev,
        },
    };
    let frame = CELESTIAL_SKY.with(|s| s.borrow_mut().tick(input));
    if frame.authority != SkyAuthority::Apply {
        return;
    }
    w.portal.set_sky_preset(frame.sky_preset);
    w.portal.set_clear_color(
        frame.clear_color[0],
        frame.clear_color[1],
        frame.clear_color[2],
        frame.clear_color[3],
    );
    w.portal.set_lighting(
        frame.sun[0],
        frame.sun[1],
        frame.sun[2],
        frame.sun[3],
        frame.sun[4],
    );
    w.portal.set_exposure_compensation(frame.exposure_ev);
    super::super::play::html_class(frame.html_class_orbital_starfield, "orbital-starfield");
    w.receipt["celestial_sky"] = json!({
        "sky_preset": frame.sky_preset,
        "starfield_active": frame.starfield_active,
        "star_twinkle": frame.star_twinkle,
        "clear_color": frame.clear_color,
        "ground_atmosphere": frame.ground_atmosphere,
        "celestial_mesh_ids": frame.celestial_mesh_ids,
        "sun_disk_mesh_id": frame.sun_disk_mesh_id,
        "earth_solar_orbit_y_m": frame.earth_solar_orbit_y_m,
        "nav04_option_b_rejected": super::super::celestial_sky::NAV04_OPTION_B_REJECTED,
    });
}

pub(crate) fn refresh_streaming_status_pill(w: &World) {
    let Some(el) = doc().get_element_by_id("native-stream-status") else {
        return;
    };
    let window = web_sys::window();
    let init_obj = window
        .as_ref()
        .and_then(|win| js_sys::Reflect::get(win, &"__webizenNativeInit".into()).ok())
        .unwrap_or(JsValue::UNDEFINED);
    let ewm_obj = window
        .as_ref()
        .and_then(|win| js_sys::Reflect::get(win, &"__webizenEwmState".into()).ok())
        .unwrap_or(JsValue::UNDEFINED);

    let backend = read_js_string(&init_obj, "selected_backend")
        .or_else(|| w.receipt.get("renderer").and_then(Value::as_str).map(str::to_string));
    let tier = read_js_string(&init_obj, "device_tier")
        .or_else(|| w.receipt.get("device_tier").and_then(Value::as_str).map(str::to_string));
    let is_mobile = read_js_bool(&init_obj, "is_mobile")
        .or_else(|| w.receipt.get("is_mobile").and_then(Value::as_bool))
        .unwrap_or(false);

    let loaded_species = super::super::instruments::species::species_count_loaded();
    let ewm_species = read_js_usize(&ewm_obj, "species_count")
        .or_else(|| {
            w.receipt
                .get("catchment_species_count")
                .and_then(Value::as_u64)
                .map(|n| n as usize)
        })
        .unwrap_or(0);
    let species_count = loaded_species.max(ewm_species);

    let ewm_phase = read_js_string(&ewm_obj, "phase")
        .or_else(|| read_js_string(&ewm_obj, "status"))
        .or_else(|| read_js_string(&ewm_obj, "state"));

    let label = super::super::instruments::species::format_streaming_status_pill(
        backend.as_deref(),
        tier.as_deref(),
        is_mobile,
        species_count,
        ewm_phase.as_deref(),
    );
    el.set_text_content(Some(&label));
}

pub(super) fn current_altitude_m(w: &World) -> f64 {
    if super::super::locomotion::current_mode() == super::super::locomotion::MovementMode::ObserveOrbit
    {
        let ground = super::super::locomotion::terrain_datum_at(
            w.camera.target[0] as f64,
            w.camera.target[2] as f64,
        );
        return (w.camera.target[1] as f64 - ground).max(0.0);
    }
    w.receipt
        .get("locomotion")
        .and_then(|l| l.get("altitude_m"))
        .and_then(Value::as_f64)
        .unwrap_or_else(|| (w.camera.target[1] as f64).max(0.0))
}

const TIME_OF_DAY_VIBE_URL: &str = "/world/time-of-day.vibe";

#[cfg(feature = "qualia-runtime")]
thread_local! {
    static TOD_VIBE_SRC: RefCell<Option<String>> = const { RefCell::new(None) };
    static TOD_VIBE_LOADING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static TOD_VIBE_HOST: RefCell<PoetSnapshot> = RefCell::new(PoetSnapshot::default());
    static SKY_UTC_OVERRIDE_S: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
    static SKY_CLOUD_COVER: std::cell::Cell<f32> = const { std::cell::Cell::new(0.18) };
    static SKY_HOOK_INSTALLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn ensure_time_of_day_vibe_loaded() {
    #[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
    {
        let already = TOD_VIBE_SRC.with(|c| c.borrow().is_some())
            || TOD_VIBE_LOADING.with(|c| c.replace(true));
        if already {
            return;
        }
        spawn_local(async move {
            if let Ok(raw) = bytes(TIME_OF_DAY_VIBE_URL, 256 * 1024).await {
                if let Ok(src) = String::from_utf8(raw) {
                    TOD_VIBE_SRC.with(|c| *c.borrow_mut() = Some(src));
                }
            }
            TOD_VIBE_LOADING.with(|c| c.set(false));
        });
    }
}

pub(in super::super) fn parse_utc_query_param() -> Option<f64> {
    #[cfg(target_arch = "wasm32")]
    {
        let search = web_sys::window()?.location().search().ok()?;
        let trimmed = search.trim_start_matches('?');
        for pair in trimmed.split('&') {
            if let Some(raw) = pair.strip_prefix("utc=") {
                if let Ok(v) = raw.parse::<f64>() {
                    if v.is_finite() {
                        return Some(v);
                    }
                }
            }
        }
    }
    None
}

fn eval_ephemeris_vibe(lat_deg: f64, lon_deg: f64, utc_unix_s: f64, cloud_cover: f32) -> Option<Value> {
    #[cfg(feature = "qualia-runtime")]
    {
        let src = TOD_VIBE_SRC.with(|c| c.borrow().clone())?;
        return TOD_VIBE_HOST.with(|h| {
            crate::policy::evaluate(
                &mut h.borrow_mut(),
                &src,
                "ephemeris_atmosphere",
                &[json!(lat_deg), json!(lon_deg), json!(utc_unix_s), json!(cloud_cover as f64)],
            )
            .ok()
        });
    }
    #[cfg(not(feature = "qualia-runtime"))]
    {
        let _ = (lat_deg, lon_deg, utc_unix_s, cloud_cover);
        None
    }
}

fn eval_bitemporal_strata_vibe(valid_time_tai_s: i64, tx_time_s: i64, branch_q: u16) -> Option<Value> {
    #[cfg(feature = "qualia-runtime")]
    {
        let src = TOD_VIBE_SRC.with(|c| c.borrow().clone())?;
        return TOD_VIBE_HOST.with(|h| {
            crate::policy::evaluate(
                &mut h.borrow_mut(),
                &src,
                "bitemporal_strata_policy",
                &[json!(valid_time_tai_s as f64), json!(tx_time_s as f64), json!(branch_q as f64)],
            )
            .ok()
        });
    }
    #[cfg(not(feature = "qualia-runtime"))]
    {
        let _ = (valid_time_tai_s, tx_time_s, branch_q);
        None
    }
}

fn install_utc_time_hook(w_state_utc_s: f64) {
    #[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
    {
        let already = SKY_HOOK_INSTALLED.with(|f| f.replace(true));
        if already {
            return;
        }
        if SKY_UTC_OVERRIDE_S.with(|c| c.get()).is_none() {
            SKY_UTC_OVERRIDE_S.with(|c| c.set(parse_utc_query_param().or(Some(w_state_utc_s))));
        }
        if let Some(win) = web_sys::window() {
            let cb = Closure::<dyn FnMut(f64, JsValue)>::new(move |utc_s: f64, cloud_js: JsValue| {
                if utc_s.is_finite() {
                    SKY_UTC_OVERRIDE_S.with(|c| c.set(Some(utc_s)));
                }
                if let Some(cl) = cloud_js.as_f64().filter(|v| v.is_finite()) {
                    SKY_CLOUD_COVER.with(|c| c.set((cl as f32).clamp(0.0, 1.0)));
                }
                ensure_time_of_day_vibe_loaded();
                let ev_detail = json!({
                    "utc_unix_s": utc_s,
                    "cloud_cover": SKY_CLOUD_COVER.with(|c| c.get()),
                });
                emit_custom_event("webizen:set-time-utc", &ev_detail);
            });
            let _ = js_sys::Reflect::set(&win, &"__webizenSetTimeUtc".into(), cb.as_ref());
            cb.forget();
        }
    }
    #[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
    let _ = w_state_utc_s;
}

pub(in super::super) fn apply_time_of_day_utc(
    w: &mut World,
    lat_deg: f64,
    lon_deg: f64,
    utc_unix_s: f64,
    cloud_cover_01: f32,
) {
    use super::super::instruments::species::{
        evaluate_ephemeris_atmosphere_tuned, AtmosphereVibeTuning, BitemporalStrataClock,
    };
    use super::super::plenum_world::{BitemporalEarthClock, with_live_plenum_world};

    ensure_time_of_day_vibe_loaded();
    install_utc_time_hook(utc_unix_s);
    let base_cloud = cloud_cover_01.clamp(0.0, 1.0);
    SKY_UTC_OVERRIDE_S.with(|c| c.set(Some(utc_unix_s)));
    SKY_CLOUD_COVER.with(|c| c.set(base_cloud));

    let alt_m = current_altitude_m(w);
    let mut vibe_evaluated = false;
    let mut eff_cloud = base_cloud;
    let mut tuning = AtmosphereVibeTuning::default();
    let mut vibe_desc: Option<String> = None;

    if alt_m < 10_000.0 {
        if let Some(rec) = eval_ephemeris_vibe(lat_deg, lon_deg, utc_unix_s, base_cloud) {
            vibe_evaluated = true;
            if let Some(turb) = rec["turbidity"].as_f64().filter(|v| v.is_finite()) {
                tuning.turbidity = Some(turb as f32);
                eff_cloud = (((turb as f32) - 1.55) / 4.8).clamp(base_cloud * 0.5, 1.0);
            }
            if let Some(oz) = rec["ozone_du"].as_f64().filter(|v| v.is_finite()) {
                tuning.ozone_du = Some(oz as f32);
            }
            if let Some(hz) = rec["haze_strength"].as_f64().filter(|v| v.is_finite()) {
                tuning.haze_strength = Some(hz as f32);
            }
            if let Some(wb) = rec["warmth_bias"].as_f64().filter(|v| v.is_finite()) {
                tuning.warmth_bias = Some((wb as f32).clamp(-0.12, 0.16));
            }
            if let Some(ev) = rec["exposure_ev"].as_f64().filter(|v| v.is_finite()) {
                tuning.exposure_ev = Some((ev as f32).clamp(-1.5, 1.5));
            }
            if let Some(d) = rec["description_en_au"].as_str().filter(|s| !s.is_empty()) {
                vibe_desc = Some(d.to_string());
            }
            w.receipt["atmosphere_vibe"] = rec;
        }
    }

    let state = evaluate_ephemeris_atmosphere_tuned(lat_deg, lon_deg, utc_unix_s, alt_m, eff_cloud, tuning);
    super::super::ethology::update_solar_radiative_context(state.ephemeris.solar_elevation_deg, eff_cloud);
    let spec = state.lighting;
    let desc = vibe_desc.unwrap_or_else(|| spec.description_en_au.to_string());
    let live_r_over_b = (spec.clear_color[0] / spec.clear_color[2].max(1.0e-4)) as f32;

    let mut earth_clock = with_live_plenum_world(|p| p.clock);
    earth_clock.transaction_unix_s = utc_unix_s.round() as i64;
    if super::super::world_grid::regional_render::active_region_id() == "omeo-1834" {
        earth_clock = BitemporalEarthClock::new(1834.0, earth_clock.transaction_unix_s, earth_clock.scenario_branch);
    }
    let strata = BitemporalStrataClock::from_earth_clock(earth_clock);
    let strata_vibe = eval_bitemporal_strata_vibe(strata.valid_time_tai_s, strata.tx_time_s, strata.branch_q);

    apply_atmosphere_spec(w, spec);
    let sky_state = json!({
        "utc_unix_s": utc_unix_s,
        "lat_deg": lat_deg,
        "lon_deg": lon_deg,
        "solar_elevation_deg": state.ephemeris.solar_elevation_deg,
        "solar_azimuth_deg": state.ephemeris.solar_azimuth_deg,
        "lunar_phase_rad": state.ephemeris.lunar_phase_rad,
        "lunar_zenith_rad": state.ephemeris.lunar_zenith_rad,
        "lunar_dir_enu": state.ephemeris.lunar_dir_enu,
        "spectral_bands_w_m2_sr": state.spectral_bands_w_m2_sr,
        "par_umol_m2_s": state.par_umol_m2_s,
        "dolp": state.degree_of_linear_polarization,
        "cloud_cover_01": eff_cloud,
        "zenith_sky_mag": state.zenith_sky_mag,
        "r_over_b_ratio": live_r_over_b,
        "clear_color": spec.clear_color,
        "sun": spec.sun,
        "starfield_active": spec.starfield_active,
        "vibe_evaluated": vibe_evaluated,
        "bitemporal_strata": {
            "valid_year": strata.valid_year,
            "valid_time_tai_s": strata.valid_time_tai_s,
            "tx_time_s": strata.tx_time_s,
            "branch_q": strata.branch_q,
            "stratum0_geology_active": strata.stratum0_geology_active,
            "stratum1_fluvial_climate_factor": strata.stratum1_fluvial_climate_factor,
            "stratum2_biosphere_ontogeny_01": strata.stratum2_biosphere_ontogeny_01,
            "stratum3_earthworks_mode03_weight_01": strata.stratum3_earthworks_mode03_weight_01,
            "coherent": strata.is_coherent(),
            "vibe": strata_vibe,
        },
    });
    w.receipt["sky_ephemeris"] = sky_state.clone();
    #[cfg(target_arch = "wasm32")]
    if let (Some(win), Ok(js_val)) = (web_sys::window(), js_sys::JSON::parse(&sky_state.to_string())) {
        let _ = js_sys::Reflect::set(&win, &"__webizenSkyState".into(), &js_val);
    }

    text("native-world-status", &desc);
    emit_custom_event("webizen:time-of-day", &sky_state);
}

pub(in super::super) fn apply_time_of_day(
    w: &mut World,
    preset: super::super::instruments::species::TimeOfDayPreset,
) {
    use super::super::instruments::species::{set_current_time_of_day, TimeOfDayPreset};
    set_current_time_of_day(preset);
    let cloud = SKY_CLOUD_COVER.with(|c| c.get());
    let (lat_deg, lon_deg) = super::super::world_grid::active_region_lat_lon();
    apply_time_of_day_utc(w, lat_deg, lon_deg, preset.reference_utc_s(), cloud);
    for p in TimeOfDayPreset::all() {
        let btn_id = format!("native-time-{}", p.as_str());
        if let Some(btn) = doc().get_element_by_id(&btn_id) {
            let _ = btn.set_attribute("aria-pressed", if *p == preset { "true" } else { "false" });
        }
    }
    #[cfg(target_arch = "wasm32")]
    super::super::explorer_ui::sync_time_preset(preset.as_str());
}
