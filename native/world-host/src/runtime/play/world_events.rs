// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! CustomEvent listeners for character config/actions, time-of-day, space paths, weather, era vehicles, hash nav, and 150-zone WGS84 jumps.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn install_world_config_listeners(state: &Shared, win: &web_sys::Window) -> Result<(), JsValue> {
    // CustomEvent: webizen:character-config (select Male/Female SKL1 explorer, name, height scale)
    let s_char = state.clone();
    event(win.unchecked_ref(), "webizen:character-config", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let (rig, anim_s, summary) = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if let Some(sex_raw) = detail_str(&detail, "sex") {
                let next_sex = if sex_raw.eq_ignore_ascii_case("female") {
                    "female"
                } else {
                    "male"
                };
                if br.player_explorer.sex != next_sex {
                    br.player_explorer.sex = next_sex.into();
                    br.player_explorer.active_clip.clear(); // force clip re-sync on newly active SKL1 rig
                }
            }
            if let Some(name) = detail_str(&detail, "name") {
                if !name.trim().is_empty() {
                    br.player_explorer.name = name.trim().to_string();
                }
            }
            if let Some(hs) = detail_f64(&detail, "height_scale") {
                br.player_explorer.height_scale = hs.clamp(0.88, 1.12);
            }
            let summary = format!(
                "Explorer updated: {} ({}).",
                br.player_explorer.name,
                if br.player_explorer.sex == "female" { "Female" } else { "Male" }
            );
            (br.vehicle.clone(), br.wildlife_clock_s, summary)
        });
        if let Ok(mut w) = s_char.try_borrow_mut() {
            if apply_player_explorer_placement(&mut w, &rig, anim_s) {
                flush_resident_instances(&mut w);
            }
        }
        text("native-world-status", &summary);
    })?;

    // CustomEvent: webizen:character-action (stand, crouch, sit, jump, wave, interact, toggle-perspective)
    let s_act = state.clone();
    event(win.unchecked_ref(), "webizen:character-action", move |e| {
        let Some(action) = event_detail(&e).and_then(|d| detail_str(&d, "action")) else {
            return;
        };
        match action.as_str() {
            "toggle-perspective" => {
                if let Ok(mut w) = s_act.try_borrow_mut() {
                    super::super::locomotion::toggle_perspective(&mut w);
                }
            }
            "stand" => {
                if is_vehicle_active() {
                    set_vehicle_active(&s_act, Some(false));
                }
                super::super::locomotion::set_posture(super::super::locomotion::ExplorerPosture::Standing);
                PLAY_BRIDGE.with(|b| b.borrow_mut().player_explorer.action_override = None);
                text("native-world-status", "Standing ready. WASD walk, Shift run, C crouch, X sit, Space jump.");
            }
            "crouch" => {
                if is_vehicle_active() {
                    set_vehicle_active(&s_act, Some(false));
                }
                if let Ok(mut w) = s_act.try_borrow_mut() {
                    super::super::locomotion::ensure_walk_mode(&mut w);
                }
                let p = super::super::locomotion::toggle_crouch();
                PLAY_BRIDGE.with(|b| b.borrow_mut().player_explorer.action_override = None);
                text(
                    "native-world-status",
                    if p == super::super::locomotion::ExplorerPosture::Crouching {
                        "Crouching. WASD to crouch-walk, C to stand."
                    } else {
                        "Standing up."
                    },
                );
            }
            "sit" => {
                if is_vehicle_active() {
                    set_vehicle_active(&s_act, Some(false));
                }
                if let Ok(mut w) = s_act.try_borrow_mut() {
                    super::super::locomotion::ensure_walk_mode(&mut w);
                }
                let p = super::super::locomotion::toggle_sit();
                PLAY_BRIDGE.with(|b| b.borrow_mut().player_explorer.action_override = None);
                text(
                    "native-world-status",
                    if p == super::super::locomotion::ExplorerPosture::Sitting {
                        "Sitting down. Press X or WASD to stand back up."
                    } else {
                        "Standing up."
                    },
                );
            }
            "jump" => {
                if is_vehicle_active() {
                    set_vehicle_active(&s_act, Some(false));
                }
                if let Ok(mut w) = s_act.try_borrow_mut() {
                    super::super::locomotion::ensure_walk_mode(&mut w);
                }
                super::super::locomotion::trigger_jump();
                PLAY_BRIDGE.with(|b| b.borrow_mut().player_explorer.action_override = None);
            }
            "wave" => {
                PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    let until = br.wildlife_clock_s + 2.0;
                    br.player_explorer.action_override = Some(("wave".into(), until));
                });
                text("native-world-status", "Waving hello.");
            }
            "interact" => {
                PLAY_BRIDGE.with(|b| {
                    let mut br = b.borrow_mut();
                    let until = br.wildlife_clock_s + 2.2;
                    br.player_explorer.action_override = Some(("interact".into(), until));
                });
                if let Ok(mut w) = s_act.try_borrow_mut() {
                    let _ = interact_nearest(&mut w);
                }
            }
            _ => {}
        }
    })?;

    // CustomEvent: webizen:time-of-day-set (sync bush atmosphere & crepuscular wildlife presence)
    let s_tod = state.clone();
    event(win.unchecked_ref(), "webizen:time-of-day-set", move |e| {
        let Some(raw) = event_detail(&e).and_then(|d| detail_str(&d, "preset")) else {
            return;
        };
        let mapped = match raw.trim().to_ascii_lowercase().as_str() {
            "dawn" | "morning" => super::super::instruments::species::TimeOfDayPreset::Dawn,
            "midday" | "day" | "noon" => super::super::instruments::species::TimeOfDayPreset::Midday,
            "golden" | "golden-hour" | "golden_hour" | "afternoon" => {
                super::super::instruments::species::TimeOfDayPreset::GoldenHour
            }
            "dusk" | "evening" | "night" | "twilight" => {
                super::super::instruments::species::TimeOfDayPreset::Dusk
            }
            _ => super::super::instruments::species::TimeOfDayPreset::GoldenHour,
        };
        if let Ok(mut w) = s_tod.try_borrow_mut() {
            super::super::ui::apply_time_of_day(&mut w, mapped);
            let (rig, anim_s) = PLAY_BRIDGE.with(|b| {
                let br = b.borrow();
                (br.vehicle.clone(), br.wildlife_clock_s)
            });
            if apply_wildlife_scene_placements(&mut w, &rig, anim_s) {
                flush_resident_instances(&mut w);
            }
        }
    })?;

    // CustomEvent: webizen:select-space-path (one-click planetary route from Construct Launch Deck)
    event(win.unchecked_ref(), "webizen:select-space-path", move |e| {
        let Some(path_id) = event_detail(&e).and_then(|d| detail_str(&d, "path_id")) else {
            return;
        };
        let clean = path_id.trim();
        if clean.is_empty() {
            return;
        }
        super::super::locomotion::with_core_mut(|core| {
            super::super::space_taxi::ensure_boarded_chase(core);
        });
        if select_charted_path(clean) {
            text(
                "native-world-status",
                &format!("OCS Star Taxi charted route engaged: {clean}. WASD/Arrows yield to free-fly."),
            );
        }
    })?;

    // CustomEvent: webizen:select-weather-regime (live weather regime & sky dome update)
    let s_wx = state.clone();
    event(win.unchecked_ref(), "webizen:select-weather-regime", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let raw = detail_str(&detail, "id")
            .or_else(|| detail_str(&detail, "regime"))
            .or_else(|| detail_str(&detail, "weather"))
            .unwrap_or_default();
        let Some(regime) = parse_weather_regime(&raw) else {
            return;
        };
        let pressure_hpa = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.celestial_sky.weather_model_mut().set_regime(regime);
            let p = regime.nominal_pressure_hpa();
            br.celestial_sky.set_barometric_pressure_hpa(p);
            p
        });
        let (sky_preset, clear_color, exposure_ev) = weather_regime_sky_params(regime);
        if let Ok(mut w) = s_wx.try_borrow_mut() {
            w.portal.set_sky_preset(sky_preset);
            w.portal.set_clear_color(
                clear_color[0],
                clear_color[1],
                clear_color[2],
                clear_color[3],
            );
            w.portal.set_exposure_compensation(exposure_ev);
            w.receipt["weather_regime"] = json!({
                "regime": format!("{regime:?}"),
                "label": regime.label_en_au(),
                "pressure_hpa": pressure_hpa,
                "sky_preset": sky_preset,
            });
        }
        text(
            "native-world-status",
            &format!("Weather: {} — {:.0} hPa", regime.label_en_au(), pressure_hpa),
        );
    })?;

    // CustomEvent: webizen:select-era-vehicle (live 3D era vehicle physics & .10d mesh swap)
    let s_era = state.clone();
    event(win.unchecked_ref(), "webizen:select-era-vehicle", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let raw = detail_str(&detail, "id")
            .or_else(|| detail_str(&detail, "vehicle_id"))
            .or_else(|| detail_str(&detail, "slug"))
            .unwrap_or_default();
        let Some(spec) = resolve_era_vehicle_spec(&raw) else {
            return;
        };
        let desc = spec.to_descriptor();
        let rig = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            br.vehicle.apply_descriptor(&desc);
            br.active_era_vehicle_asset_id = spec.asset_id.map(str::to_string);
            let rig = br.vehicle.clone();
            br.vehicle_camera = GtaChaseCamera::from_camera_spec(desc.camera.clone());
            br.vehicle_camera.snap_to_rig(&rig);
            rig
        });
        if let (Some(asset_id), Some(asset_url)) = (spec.asset_id, spec.asset_url) {
            request_era_vehicle_stream(&s_era, asset_id.to_string(), asset_url.to_string());
        } else if let Ok(mut w) = s_era.try_borrow_mut() {
            sync_vehicle_scene_placements(&mut w, &rig);
        }
        publish_vehicle_state(&rig);
        text(
            "native-world-status",
            &format!("Era Vehicle: {}", spec.toast_label),
        );
    })?;

    // Places & Hash Navigation: ensure #community-grounds / Cotter & Community Grounds and
    // named places reliably relocate the camera/avatar to safe dry ground (P0-08).
    for ev_name in ["hashchange", "webizen:manifold-select"] {
        let s_nav = state.clone();
        event(win.unchecked_ref(), ev_name, move |e| {
            let slug = event_detail(&e)
                .and_then(|d| detail_str(&d, "hash").or_else(|| detail_str(&d, "place")))
                .or_else(|| web_sys::window().and_then(|w| w.location().hash().ok()))
                .unwrap_or_default();
            let clean = slug.trim().trim_start_matches('#').to_ascii_lowercase();
            if clean.is_empty() || clean == "earth-solar-orbit" {
                return;
            }
            if let Some((x, z, yaw, label)) = resolve_place_coords(&clean) {
                relocate_to_place(&s_nav, x, z, yaw, label, Some(&clean), true);
            }
        })?;
    }

    // In-World 3D Zone Navigator Listener (B4-02): keeps every zone jump inside the 3D world.
    let s_zone = state.clone();
    event(win.unchecked_ref(), "webizen:navigate-zone", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let zone_raw = detail_str(&detail, "zone_id")
            .or_else(|| detail_str(&detail, "id"))
            .or_else(|| detail_str(&detail, "zone"))
            .unwrap_or_default();
        let zone_key = zone_raw.trim().trim_start_matches('#').to_ascii_lowercase();
        let label = detail_str(&detail, "label")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if zone_key.is_empty() {
                    "Coordinate Bookmark".to_string()
                } else {
                    zone_key.replace('-', " ")
                }
            });
        let lat = detail_f64(&detail, "lat");
        let lon = detail_f64(&detail, "lon");

        match zone_key.as_str() {
            "field-studio" | "cotter-field-studio" | "campsite" | "campsite-clearing" => {
                #[cfg(target_arch = "wasm32")]
                if !super::super::world_grid::is_cotter_region_active() {
                    let la = super::super::world_grid::zone_routing::COTTER_DATUM_LAT;
                    let lo = super::super::world_grid::zone_routing::COTTER_DATUM_LON;
                    let alt = super::super::world_grid::zone_routing::COTTER_DATUM_ALT_M;
                    super::super::world_grid::set_active_region_early("cotter", la, lo);
                    let route = super::super::world_grid::zone_routing::route_plenum_zone_wgs84(
                        "field-studio",
                        "Field Studio & Camp",
                        la,
                        lo,
                        alt,
                    );
                    super::super::world_grid::stream_regional_pack_for_zone(&s_zone, route);
                    super::super::stream::request_coalesced_force_tick();
                }
                relocate_to_place(
                    &s_zone,
                    CAMPSITE_SPAWN_X,
                    CAMPSITE_SPAWN_Z,
                    CAMPSITE_SPAWN_YAW_RAD,
                    "Field Studio & Camp",
                    Some("field-studio"),
                    true,
                );
            }
            "cotter-campground" | "community-grounds" | "cotter-bend" | "cotter-bend-campground"
            | "community" => {
                #[cfg(target_arch = "wasm32")]
                if !super::super::world_grid::is_cotter_region_active() {
                    let la = super::super::world_grid::zone_routing::COTTER_DATUM_LAT;
                    let lo = super::super::world_grid::zone_routing::COTTER_DATUM_LON;
                    let alt = super::super::world_grid::zone_routing::COTTER_DATUM_ALT_M;
                    super::super::world_grid::set_active_region_early("cotter", la, lo);
                    let route = super::super::world_grid::zone_routing::route_plenum_zone_wgs84(
                        "community-grounds",
                        "Cotter Campground & Community Grounds",
                        la,
                        lo,
                        alt,
                    );
                    super::super::world_grid::stream_regional_pack_for_zone(&s_zone, route);
                    super::super::stream::request_coalesced_force_tick();
                }
                relocate_to_place(
                    &s_zone,
                    52.0,
                    148.0,
                    -0.85,
                    "Cotter Campground & Community Grounds",
                    Some("community-grounds"),
                    true,
                );
            }
            "talbingo-jounama" | "talbingo" | "jounama" | "jounama-pondage" => {
                let la = lat.unwrap_or(-35.581);
                let lo = lon.unwrap_or(148.301);
                let route = super::super::world_grid::zone_routing::route_plenum_zone_wgs84(
                    "talbingo-jounama",
                    "Talbingo & Jounama Pondage",
                    la,
                    lo,
                    545.0,
                );
                #[cfg(target_arch = "wasm32")]
                super::super::world_grid::stream_regional_pack_for_zone(&s_zone, route.clone());
                relocate_to_place(
                    &s_zone,
                    route.local_enu_xz[0],
                    route.local_enu_xz[1],
                    0.0,
                    &route.label,
                    Some(&route.regional_pack_id),
                    true,
                );
                text(
                    "native-world-status",
                    &format!(
                        "{} (WGS84 {:.4}°, {:.4}° · pack: {}) — streaming regional DEM & PMTiles v3",
                        route.label, route.target_wgs84[0], route.target_wgs84[1], route.regional_pack_id
                    ),
                );
            }
            "earth-solar-orbit" | "space" | "orbit" | "solar-orbit" => {
                if let Some(win) = web_sys::window() {
                    let _ = win.location().set_hash("#earth-solar-orbit");
                }
                super::super::ui::emit_custom_event(
                    "webizen:manifold-select",
                    &json!({ "hash": "earth-solar-orbit" }),
                );
                text("native-world-status", "Switching to Earth & Solar Orbit.");
            }
            _ => {
                let (default_la, default_lo, default_alt) = match zone_key.as_str() {
                    "omeo-1834" | "omeo" | "hist-lake-omeo-kariwon-1835" => (-37.100, 147.596, 685.0),
                    "sydney" | "sydney-cbd" | "port-jackson" => (-33.868, 151.209, 18.0),
                    _ => (
                        super::super::world_grid::zone_routing::COTTER_DATUM_LAT,
                        super::super::world_grid::zone_routing::COTTER_DATUM_LON,
                        super::super::world_grid::zone_routing::COTTER_DATUM_ALT_M,
                    ),
                };
                let la = lat.unwrap_or(default_la);
                let lo = lon.unwrap_or(default_lo);
                let route = super::super::world_grid::zone_routing::route_plenum_zone_wgs84(
                    if zone_key.is_empty() { "plenum-zone" } else { &zone_key },
                    &label,
                    la,
                    lo,
                    default_alt,
                );
                #[cfg(target_arch = "wasm32")]
                super::super::world_grid::stream_regional_pack_for_zone(&s_zone, route.clone());
                let (vx, vz, vyaw, vlabel) = if route.uses_cotter_local_mosaic {
                    resolve_place_coords(&zone_key)
                        .map(|(x, z, y, l)| (x, z, y, l.to_string()))
                        .unwrap_or((route.local_enu_xz[0], route.local_enu_xz[1], 0.0, route.label.clone()))
                } else {
                    (route.local_enu_xz[0], route.local_enu_xz[1], 0.0, route.label.clone())
                };
                relocate_to_place(
                    &s_zone,
                    vx,
                    vz,
                    vyaw,
                    &vlabel,
                    Some(&route.regional_pack_id),
                    true,
                );
                text(
                    "native-world-status",
                    &format!(
                        "{} (WGS84 {:.4}°, {:.4}° · pack: {}) — streaming regional DEM & PMTiles v3",
                        route.label, route.target_wgs84[0], route.target_wgs84[1], route.regional_pack_id
                    ),
                );
            }
        }
    })?;

    let s_utc = state.clone();
    event(win.unchecked_ref(), "webizen:set-time-utc", move |e| {
        let Some(detail) = event_detail(&e) else {
            return;
        };
        let Some(utc_s) = detail_f64(&detail, "utc_unix_s").filter(|v| v.is_finite()) else {
            return;
        };
        let cloud = detail_f64(&detail, "cloud_cover").unwrap_or(0.15) as f32;
        let (lat, lon) = super::super::world_grid::active_region_lat_lon();
        if let Ok(mut w) = s_utc.try_borrow_mut() {
            super::super::ui::apply_time_of_day_utc(&mut w, lat, lon, utc_s, cloud);
        }
    })?;
    Ok(())
}
