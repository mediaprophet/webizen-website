//! CustomEvent dispatch, Chora dataset inspection events, atmosphere/celestial sky overlay, and streaming status pill.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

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
        "version": "0.0.3.4+r7",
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
    let ground_spec = preset.spec();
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

fn eval_time_of_day_vibe(preset_id: &str) -> Option<Value> {
    #[cfg(feature = "qualia-runtime")]
    {
        let src = TOD_VIBE_SRC.with(|c| c.borrow().clone())?;
        return TOD_VIBE_HOST.with(|h| {
            crate::policy::evaluate(
                &mut h.borrow_mut(),
                &src,
                "atmosphere_preset",
                &[json!(preset_id)],
            )
            .ok()
        });
    }
    #[cfg(not(feature = "qualia-runtime"))]
    {
        let _ = preset_id;
        None
    }
}

pub(in super::super) fn apply_time_of_day(
    w: &mut World,
    preset: super::super::instruments::species::TimeOfDayPreset,
) {
    use super::super::instruments::species::{
        resolve_atmosphere_for_altitude, set_current_time_of_day, TimeOfDayPreset,
    };

    ensure_time_of_day_vibe_loaded();
    set_current_time_of_day(preset);
    let alt_m = current_altitude_m(w);
    let mut spec = resolve_atmosphere_for_altitude(preset, alt_m);
    let mut vibe_evaluated = false;
    let mut desc = spec.description_en_au.to_string();
    if alt_m < 10_000.0 {
        if let Some(rec) = eval_time_of_day_vibe(preset.as_str()) {
            vibe_evaluated = true;
            if let Some(p) = rec["sky_preset"].as_u64() {
                spec.sky_preset = p as u32;
            }
            if let Some(sun) = rec["sun"].as_array().filter(|a| a.len() >= 5) {
                for i in 0..5 {
                    if let Some(v) = sun[i].as_f64().filter(|v| v.is_finite()) {
                        spec.sun[i] = v as f32;
                    }
                }
            }
            if let Some(ev) = rec["exposure_ev"].as_f64().filter(|v| v.is_finite()) {
                spec.exposure_ev = (ev as f32).clamp(-8.0, 8.0);
            }
            if let Some(sf) = rec["starfield_active"].as_bool() {
                spec.starfield_active = sf;
            }
            if let Some(d) = rec["description_en_au"].as_str().filter(|s| !s.is_empty()) {
                desc = d.to_string();
            }
            w.receipt["atmosphere_vibe"] = rec;
        }
    }
    apply_atmosphere_spec(w, spec);

    for p in TimeOfDayPreset::all() {
        let btn_id = format!("native-time-{}", p.as_str());
        if let Some(btn) = doc().get_element_by_id(&btn_id) {
            let _ = btn.set_attribute("aria-pressed", if *p == preset { "true" } else { "false" });
        }
    }

    text("native-world-status", &desc);
    #[cfg(target_arch = "wasm32")]
    super::super::explorer_ui::sync_time_preset(preset.as_str());
    emit_custom_event(
        "webizen:time-of-day",
        &json!({
            "id": spec.id,
            "label": spec.label,
            "sky_preset": spec.sky_preset,
            "sun": spec.sun,
            "clear_color": spec.clear_color,
            "starfield": spec.starfield_active,
            "vibe_evaluated": vibe_evaluated,
        }),
    );
}
