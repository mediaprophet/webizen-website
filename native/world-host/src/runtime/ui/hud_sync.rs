// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Dynamic HUD synchronization loop for compass, minimap, context prompt, live weather, and Star Taxi status.

use super::super::*;
use super::compass::{
    bearing_deg_from_yaw, format_ocs_scale_label, normalize_ocs_regime_attr,
    resolve_compass_hud_fields,
};
use super::drawers::is_top_drawer_open;
use super::events_sky::{current_altitude_m, overlay_celestial_sky};
use super::mode_bar::sync_mode_ui;
use super::star_taxi_overlay::overlay_star_taxi_cabin_hud;
use super::state::{
    clean_label, is_driving_now, normalize_play_toggle_label, read_js_bool, read_js_f64,
    read_js_string, read_window_global, sync_minimap_visibility, TopDrawer, CELESTIAL_SKY, HUD_UI,
};
use super::stats_drawer::sync_stats_drawer;
use super::vehicle_hud_sync::sync_vehicle_cluster_telemetry;

fn parse_live_weather_regime(raw: &str) -> Option<super::super::celestial_sky::WeatherRegime> {
    use super::super::celestial_sky::WeatherRegime;
    match raw.trim().to_ascii_lowercase().as_str() {
        "clear" | "clear-cirrus" | "clear_cirrus" | "cirrus" => Some(WeatherRegime::ClearCirrus),
        "fair" | "cumulus" | "fair-cumulus" | "fair_cumulus" => Some(WeatherRegime::FairCumulus),
        "overcast" | "stratus" | "overcast-stratus" => Some(WeatherRegime::OvercastStratus),
        "rain" | "squall" | "squall-rain" | "squall_rain" => Some(WeatherRegime::SquallRain),
        "storm" | "thunderstorm" => Some(WeatherRegime::Thunderstorm),
        _ => None,
    }
}

fn sync_live_weather_sky(w: &mut World, stamp_ms: f64) {
    use super::super::celestial_sky::{GroundAtmosphere, SkyTickInput, WeatherRegime};
    let explicit_raw = read_js_string(&read_window_global("__webizenWeatherRegime"), "regime")
        .or_else(|| read_window_global("__webizenWeatherRegime").as_string())
        .or_else(|| w.receipt.get("weather_regime").and_then(Value::as_str).map(str::to_string));
    let desired = explicit_raw
        .as_deref()
        .and_then(parse_live_weather_regime)
        .unwrap_or(WeatherRegime::FairCumulus);
    let regime_now = super::super::locomotion::current_regime();
    let alt_m = current_altitude_m(w);
    if regime_now != super::super::ocs_frames::ScaleRegime::LocalEnu {
        return;
    }
    let frame = CELESTIAL_SKY.with(|cell| {
        let mut s = cell.borrow_mut();
        s.set_weather_regime(desired);
        s.tick_with_weather(
            SkyTickInput {
                boarded: false,
                regime: regime_now,
                altitude_m: alt_m,
                reduced_motion: w.reduced,
                ground: GroundAtmosphere {
                    sun: crate::boot_policy::DAYLIGHT_SUN_DEFAULT,
                    ..GroundAtmosphere::midday()
                },
                ..SkyTickInput::default()
            },
            stamp_ms * 0.001,
        )
    });
    if let Some(ws) = frame.weather {
        w.portal.set_lighting(frame.sun[0], frame.sun[1], frame.sun[2], frame.sun[3], frame.sun[4]);
        // Only override clear colour outside LocalEnu so WebGL2 keeps its analytic sky shader.
        if crate::runtime::locomotion::current_regime() != crate::runtime::ocs_frames::ScaleRegime::LocalEnu {
            w.portal.set_clear_color(frame.clear_color[0], frame.clear_color[1], frame.clear_color[2], frame.clear_color[3]);
        }
        w.receipt["weather_active"] = json!({
            "regime": ws.regime.label_en_au(),
            "cirrus_coverage": ws.clouds.cirrus_coverage,
            "cumulus_coverage": ws.clouds.cumulus_coverage,
            "cumulonimbus_density": ws.clouds.cumulonimbus_density,
            "rain_intensity": ws.rain_intensity,
        });
    }
}

pub(super) fn sync_dynamic_hud(state: &Shared) {
    let ewm = read_window_global("__webizenEwmState");
    let veh = read_window_global("__webizenVehicleState");

    let (yaw_rad, pitch_rad, pos_x, pos_z, alt_fallback, regime_fallback) = match state.try_borrow()
    {
        Ok(w) => (
            w.camera.yaw,
            w.camera.pitch,
            w.camera.target[0] as f64,
            w.camera.target[2] as f64,
            current_altitude_m(&w),
            w.receipt
                .get("ocs_regime")
                .and_then(Value::as_str)
                .map(str::to_string),
        ),
        Err(_) => (0.0, 0.0, -22.0, 28.0, 1.7, None),
    };

    let mode = super::super::locomotion::current_mode();
    let rhizo = super::super::locomotion::rhizosphere_xray_active();
    let is_driving = mode == super::super::locomotion::MovementMode::DriveVehicle
        || super::super::play::is_vehicle_active()
        || read_js_bool(&veh, "active")
            .or_else(|| read_js_bool(&veh, "driving"))
            .unwrap_or(false);

    sync_mode_ui(mode, rhizo);
    normalize_play_toggle_label(&doc());
    sync_minimap_visibility();

    let bearing_deg = if is_driving {
        read_js_f64(&veh, "heading_deg")
            .or_else(|| read_js_f64(&veh, "bearing_deg"))
            .unwrap_or_else(|| bearing_deg_from_yaw(yaw_rad))
    } else {
        bearing_deg_from_yaw(yaw_rad)
    };

    let veh_x = read_js_f64(&veh, "x").unwrap_or(pos_x);
    let veh_z = read_js_f64(&veh, "z").unwrap_or(pos_z);
    let raw_zone = if is_driving {
        read_js_string(&veh, "corridor_zone")
            .or_else(|| read_js_string(&veh, "zone_label"))
            .or_else(|| read_js_string(&ewm, "corridor_zone"))
    } else {
        read_js_string(&ewm, "corridor_zone")
            .or_else(|| read_js_string(&ewm, "zone_label"))
            .or_else(|| read_js_string(&veh, "corridor_zone"))
    };

    let ocs_regime = read_js_string(&ewm, "ocs_regime").or(regime_fallback);
    let alt_m = read_js_f64(&ewm, "altitude_m").unwrap_or(alt_fallback);
    let _ocs_raw_text = format_ocs_scale_label(ocs_regime.as_deref(), alt_m);
    let regime_attr = normalize_ocs_regime_attr(ocs_regime.as_deref(), alt_m).to_string();
    let (raw_heading, raw_zone_resolved, compass_aria) = resolve_compass_hud_fields(
        &regime_attr,
        yaw_rad,
        pitch_rad,
        bearing_deg,
        raw_zone.as_deref(),
        if is_driving { veh_x } else { pos_x },
        if is_driving { veh_z } else { pos_z },
        alt_m,
    );
    let is_space = regime_attr != "LocalEnu";

    let cur_x = if is_driving { veh_x } else { pos_x };
    let cur_z = if is_driving { veh_z } else { pos_z };
    let heading_text = if is_space {
        match regime_attr.as_str() {
            "PlanetaryWgs84" => "Earth Orbit".to_string(),
            "HeliocentricIcrf" => "Solar System".to_string(),
            _ => "Deep Space".to_string(),
        }
    } else {
        raw_heading
    };
    let zone_text = if let Some((y0, y1)) = super::super::instances::historical_epoch_band() {
        if y0 == y1 {
            format!("Snowy River · {y0}")
        } else {
            format!("Snowy River · {y0}–{y1}")
        }
    } else if is_space {
        if alt_m < 1_000_000.0 {
            "Low & Medium Orbit".to_string()
        } else {
            "Heliocentric Space".to_string()
        }
    } else if (cur_x - 52.0).hypot(cur_z - 148.0) <= 62.0 || cur_x >= 260.0 {
        "Community Grounds".to_string()
    } else if raw_zone_resolved == "Forest Campsite" {
        "Field Studio".to_string()
    } else {
        clean_label(&raw_zone_resolved).to_string()
    };
    let safe_alt = if alt_m.is_finite() && alt_m >= 0.0 {
        alt_m
    } else {
        0.0
    };
    let ocs_text = if safe_alt < 1_000.0 {
        format!("{:.0} m", safe_alt)
    } else if safe_alt < 1_000_000.0 {
        format!("{:.0} km", safe_alt / 1_000.0)
    } else if safe_alt < 1.0e10 {
        format!("{:.0}k km", safe_alt / 1_000_000.0)
    } else {
        format!("{:.2} AU", safe_alt / 1.495_978_707e11)
    };

    let craft_flying_now = super::super::play::is_convertible_craft_flying();
    let (minimap_mode, minimap_title) = if safe_alt > 2_000.0 {
        ("orbit", "ORBIT · SPACE")
    } else if mode == super::super::locomotion::MovementMode::FlyGlide || craft_flying_now {
        ("fly", "FLY · VFR")
    } else if is_driving {
        ("drive", "DRIVE · SAT-NAV")
    } else {
        ("walk", "WALK · TOPO")
    };

    let taxi_boarded = super::super::space_taxi::is_boarded();
    if let Some(taxi_btn) = doc().get_element_by_id("native-mode-taxi") {
        let _ = taxi_btn.set_attribute("aria-pressed", if taxi_boarded { "true" } else { "false" });
        taxi_btn.set_text_content(Some(if taxi_boarded {
            "Alight Taxi"
        } else {
            "Star Taxi"
        }));
    }

    HUD_UI.with(|h| {
        let mut st = h.borrow_mut();
        if st.last_heading_text != heading_text {
            text("native-compass-heading", &heading_text);
            if minimap_mode == "orbit" {
                text("native-minimap-celestial", &heading_text);
            }
            st.last_heading_text = heading_text;
        }
        if st.last_zone_text != zone_text {
            text("native-compass-zone", &zone_text);
            st.last_zone_text = zone_text;
        }
        if st.last_ocs_text != ocs_text {
            text("native-compass-ocs", &ocs_text);
            st.last_ocs_text = ocs_text;
        }
        if st.last_minimap_title != minimap_title {
            text("native-minimap-title", minimap_title);
            if let Some(card) = doc().get_element_by_id("native-minimap") {
                let _ = card.set_attribute("data-minimap-mode", minimap_mode);
            }
            if minimap_mode == "orbit" {
                text("native-minimap-celestial", &st.last_heading_text);
            }
            st.last_minimap_title = minimap_title.to_string();
        }
        let (mm_x, mm_y) = if minimap_mode == "orbit" {
            (64, 64)
        } else {
            (
                (64.0 + (cur_x + 22.0) * 0.35).clamp(16.0, 112.0).round() as i32,
                (64.0 + (cur_z - 28.0) * 0.35).clamp(16.0, 112.0).round() as i32,
            )
        };
        let mm_hdg = if bearing_deg.is_finite() {
            bearing_deg.rem_euclid(360.0).round() as i32
        } else {
            0
        };
        let mm_sig = format!("{minimap_mode}:{mm_x},{mm_y},{mm_hdg}");
        if st.last_minimap_sig != mm_sig {
            if let Some(arrow) = doc().get_element_by_id("native-minimap-arrow") {
                let _ = arrow.set_attribute(
                    "transform",
                    &format!("translate({mm_x},{mm_y}) rotate({mm_hdg})"),
                );
            }
            st.last_minimap_sig = mm_sig;
        }
        let regime_changed = st.last_ocs_regime != regime_attr;
        let aria_changed = st.last_compass_aria_space != Some(is_space);
        if regime_changed || aria_changed {
            if let Some(pill) = doc().get_element_by_id("native-compass-scale") {
                if regime_changed {
                    let _ = pill.set_attribute("data-ocs-regime", &regime_attr);
                }
                if aria_changed {
                    let _ = pill.set_attribute("aria-label", compass_aria);
                }
            }
            st.last_ocs_regime = regime_attr;
            st.last_compass_aria_space = Some(is_space);
        }
        let craft_flying = super::super::play::is_convertible_craft_flying();
        st.last_drive_active = Some(is_driving || craft_flying);

        let prox_hint = if !st.clean_view {
            state
                .try_borrow()
                .ok()
                .and_then(|w| super::super::play::proximity_interaction_hint(&w))
        } else {
            None
        };
        let prompt_sig = match &prox_hint {
            Some(p) => format!("{}|{}|{}|{}", p.key_badge, p.label, p.sub_hint, p.action_kind),
            None => String::new(),
        };
        if st.last_prompt_sig != prompt_sig {
            let d = doc();
            if let Some(el) = d.get_element_by_id("native-context-prompt") {
                if let Some(p) = &prox_hint {
                    let _ = el.remove_attribute("hidden");
                    let _ = el.set_attribute("data-action-kind", p.action_kind);
                    el.set_text_content(None);
                    if let Ok(kbd) = d.create_element("kbd") {
                        kbd.set_class_name("ctx-kbd");
                        kbd.set_text_content(Some(p.key_badge));
                        let _ = el.append_child(&kbd);
                    }
                    if let Ok(body) = d.create_element("span") {
                        body.set_class_name("ctx-body");
                        if let Ok(strong) = d.create_element("strong") {
                            strong.set_text_content(Some(clean_label(&p.label)));
                            let _ = body.append_child(&strong);
                        }
                        if let Ok(small) = d.create_element("small") {
                            small.set_text_content(Some(clean_label(&p.sub_hint)));
                            let _ = body.append_child(&small);
                        }
                        let _ = el.append_child(&body);
                    }
                } else {
                    let _ = el.set_attribute("hidden", "");
                }
            }
            if let Some(ret) = d.get_element_by_id("native-reticle") {
                let _ = ret.set_attribute(
                    "data-active-target",
                    if prox_hint.is_some() { "true" } else { "false" },
                );
            }
            st.last_prompt_sig = prompt_sig;
        }

        if is_driving || craft_flying {
            sync_vehicle_cluster_telemetry(&mut st, &veh, craft_flying, pitch_rad);
        }
    });
    if is_driving {
        let h_rad = bearing_deg.to_radians();
        let tr_rad = read_js_f64(&veh, "trailer_yaw_deg").map(f64::to_radians).unwrap_or(h_rad);
        let rig_idx = read_js_f64(&veh, "rig_index").unwrap_or(0.0).clamp(0.0, 2.0) as u8;
        let _ = super::super::drive_region::evaluate_8_point_contacts_live(
            rig_idx, veh_x, veh_z, h_rad, tr_rad,
        );
    }
    if !is_space {
        let spd = read_js_f64(&veh, "speed_kmh").unwrap_or(0.0) / 3.6;
        let _ = super::super::journal::q42j_session::commit_live_waypoint(
            cur_x, safe_alt, cur_z, spd,
        );
    }
    super::vibe_hud::sync_vibe_hud_layout(state, false);
    super::epistemic_hud::sync_audit_telemetry_dom(state);
}

pub(super) fn start_hud_sync_loop(state: &Shared) -> Result<(), JsValue> {
    let Some(win) = web_sys::window() else {
        return Ok(());
    };
    let s = state.clone();
    let last_sync = Rc::new(RefCell::new(0.0f64));
    let last_stats_sync = Rc::new(RefCell::new(0.0f64));
    let cb = Closure::<dyn FnMut()>::new(move || {
        if doc().hidden() {
            return;
        }
        let stamp = now();
        let drive_changed = HUD_UI.with(|h| h.borrow().last_drive_active != Some(is_driving_now()));
        let interval_ms = 200.0;
        let due = {
            let mut prev = last_sync.borrow_mut();
            if drive_changed || (stamp - *prev) >= interval_ms {
                *prev = stamp;
                true
            } else {
                false
            }
        };
            if due {
            sync_dynamic_hud(&s);
            overlay_star_taxi_cabin_hud();
            if let Ok(mut w) = s.try_borrow_mut() {
                sync_live_weather_sky(&mut w, stamp);
                overlay_celestial_sky(&mut w);
            }
        }
        if is_top_drawer_open(TopDrawer::Stats) {
            let stats_due = {
                let mut prev = last_stats_sync.borrow_mut();
                if (stamp - *prev) >= 250.0 {
                    *prev = stamp;
                    true
                } else {
                    false
                }
            };
            if stats_due {
                sync_stats_drawer();
            }
        }
    });
    win.set_interval_with_callback_and_timeout_and_arguments_0(
        cb.as_ref().unchecked_ref(),
        200,
    )?;
    cb.forget();
    Ok(())
}
