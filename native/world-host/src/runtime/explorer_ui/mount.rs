//! Async VibeScript loader & DOM mount for the Explorer HUD.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::instruments::civics_kit_hud::{self, TimeViewport};
use super::super::*;
use super::bar_render::render_bar;
use super::events::wire_dom_events;
use super::state::{
    is_embed_mode, is_narrow_viewport, route_zone_slug_from_pathname, save_profile_and_sync,
    storage_get, sync_panel_visibility_classes, CG_STORAGE_KEY, PROFILE_STORAGE_KEY, UI_STATE,
    VIBE_URL,
};

/// Async-load `/world/explorer-character.vibe`, evaluate via `PoetSnapshot`,
/// hydrate saved local preferences, and mount the native Rust/WASM HUD bar & drawer.
pub(in super::super) fn spawn_mount(state: Shared) {
    spawn_local(async move {
        let vibe_source = match super::super::bytes(VIBE_URL, 128 * 1024).await {
            Ok(raw) => String::from_utf8(raw).unwrap_or_default(),
            Err(_) => String::new(),
        };

        let (defaults, options, milestones, presets, postures, nav_routes, construct_meta) =
            if !vibe_source.is_empty() {
                if let Ok(mut w) = state.try_borrow_mut() {
                    let d = crate::policy::evaluate(
                        &mut w.host,
                        &vibe_source,
                        "character_defaults",
                        &[],
                    )
                    .ok();
                    let o = crate::policy::evaluate(
                        &mut w.host,
                        &vibe_source,
                        "character_options",
                        &[],
                    )
                    .ok();
                    let m = crate::policy::evaluate(
                        &mut w.host,
                        &vibe_source,
                        "community_grounds_milestones",
                        &[],
                    )
                    .ok();
                    let t = crate::policy::evaluate(
                        &mut w.host,
                        &vibe_source,
                        "bush_time_presets",
                        &[],
                    )
                    .ok();
                    let p = crate::policy::evaluate(
                        &mut w.host,
                        &vibe_source,
                        "explorer_postures",
                        &[],
                    )
                    .ok();
                    let n = crate::policy::evaluate(
                        &mut w.host,
                        &vibe_source,
                        "site_nav_routes",
                        &[],
                    )
                    .ok();
                    let c = crate::policy::evaluate(
                        &mut w.host,
                        &vibe_source,
                        "spatial_regions",
                        &[],
                    )
                    .ok()
                    .or_else(|| {
                        crate::policy::evaluate(
                            &mut w.host,
                            &vibe_source,
                            "construct_manifolds",
                            &[],
                        )
                        .ok()
                    });
                    (d, o, m, t, p, n, c)
                } else {
                    (None, None, None, None, None, None, None)
                }
            } else {
                (None, None, None, None, None, None, None)
            };

        let narrow = is_narrow_viewport();
        let embed = is_embed_mode();
        let canvas_default_epoch = doc()
            .get_element_by_id("native-world")
            .and_then(|el| el.get_attribute("data-default-epoch"))
            .and_then(|slug| TimeViewport::from_slug(&slug));
        let initial_epoch = web_sys::window()
            .and_then(|w| w.location().search().ok())
            .and_then(|search| civics_kit_hud::parse_query_param(&search, "epoch"))
            .and_then(|slug| TimeViewport::from_slug(&slug))
            .or(canvas_default_epoch);
        if let Some(vp) = initial_epoch {
            civics_kit_hud::set_epoch_silent(vp);
        }
        let route_zone = route_zone_slug_from_pathname();
        UI_STATE.with(|u| {
            let mut s = u.borrow_mut();
            s.vibe_source = vibe_source;
            s.embed_mode = embed;
            if let Some(z) = route_zone {
                s.active_zone = z;
            }
            s.show_radar = !narrow && !embed;
            s.show_tools = !narrow && !embed;
            s.show_lenses = !narrow && !embed;
            s.clean_view = super::super::ui::is_clean_view();
            if let Some(d) = defaults {
                if let Some(v) = d["sex"].as_str() { s.sex = v.into(); }
                if let Some(v) = d["name"].as_str() { s.name = v.into(); }
                if let Some(v) = d["role"].as_str() { s.role = v.into(); }
                if let Some(v) = d["height_scale"].as_f64() { s.height_scale = v; }
                if let Some(v) = d["field_kit"].as_str() { s.field_kit = v.into(); }
            }
            if let Some(o) = options {
                if let Some(arr) = o["roles"].as_array() {
                    let list: Vec<String> = arr
                        .iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect();
                    if !list.is_empty() { s.roles = list; }
                }
                if let Some(arr) = o["kits"].as_array() {
                    let list: Vec<String> = arr
                        .iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect();
                    if !list.is_empty() { s.kits = list; }
                }
            }
            if let Some(Value::Array(arr)) = milestones {
                s.milestones = arr;
            }
            if let Some(Value::Array(arr)) = presets {
                s.time_presets = arr;
            }
            if let Some(Value::Array(arr)) = postures {
                s.postures = arr;
            }
            if let Some(Value::Array(arr)) = nav_routes {
                s.nav_routes = arr;
            }
            if let Some(c) = construct_meta {
                if let Some(uri) = c["spatial_uri"]
                    .as_str()
                    .or_else(|| c["construct_uri"].as_str())
                {
                    if !uri.trim().is_empty() {
                        s.spatial_uri = uri.to_string();
                    }
                }
                if let Some(rules) = c["shared_rules"].as_str() {
                    if !rules.trim().is_empty() {
                        s.shared_rules = rules.to_string();
                    }
                }
                if let Some(Value::Array(arr)) =
                    c.get("regions").or_else(|| c.get("manifolds")).cloned()
                {
                    if !arr.is_empty() {
                        s.manifolds = arr;
                    }
                }
                if let Some(Value::Array(arr)) = c.get("chart_routes").cloned() {
                    if !arr.is_empty() {
                        s.chart_routes = arr;
                    }
                }
            }
            if let Some(raw) = storage_get(PROFILE_STORAGE_KEY) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if let Some(x) = v["sex"].as_str() { s.sex = x.into(); }
                    if let Some(x) = v["name"].as_str() {
                        if !x.trim().is_empty() && x != "Alex" {
                            s.name = x.into();
                        }
                    }
                    if let Some(x) = v["role"].as_str() { s.role = x.into(); }
                    if let Some(x) = v["height_scale"]
                        .as_f64()
                        .or_else(|| v["heightScale"].as_f64())
                    {
                        s.height_scale = x.clamp(0.92, 1.08);
                    }
                    if let Some(x) = v["field_kit"]
                        .as_str()
                        .or_else(|| v["fieldKit"].as_str())
                    {
                        s.field_kit = x.into();
                    }
                }
            }
            if let Some(raw) = storage_get(CG_STORAGE_KEY) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if let Some(arr) = v["completed"].as_array() {
                        for item in arr {
                            if let Some(id) = item.as_str() {
                                s.completed_milestones.insert(id.to_string());
                            }
                        }
                    }
                }
            }
            s.in_car = super::super::play::is_vehicle_active();
        });

        let Ok(bar) = super::super::element("webizen-explorer-bar", "div") else {
            return;
        };
        let _ = bar.set_attribute("role", "region");
        let _ = bar.set_attribute(
            "aria-label",
            "Explorer character, focus switch, Community Grounds, and bush time",
        );
        let Ok(drawer) = super::super::element("webizen-explorer-drawer", "aside") else {
            return;
        };
        let _ = drawer.set_attribute("hidden", "");

        let _ = wire_dom_events(&state, &bar, &drawer);
        sync_panel_visibility_classes();
        save_profile_and_sync(&state);
        render_bar();
        if let Some(vp) = initial_epoch {
            civics_kit_hud::set_epoch(vp);
        }

        if let Some(win) = web_sys::window() {
            if let Ok(search) = win.location().search() {
                if search.contains("stop=community-grounds") {
                    super::super::ui::emit_custom_event(
                        "webizen:tour-stop",
                        &json!({ "stop": "community-grounds" }),
                    );
                }
            }
        }
    });
}
