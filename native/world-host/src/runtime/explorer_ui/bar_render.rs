//! Explorer HUD bar rendering, 5-epoch embed block, and cross-module state syncers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::instruments::civics_kit_hud::{self, TimeViewport};
use super::super::*;
use super::drawer_render::render_drawer;
use super::state::{
    current_manifold_id, current_origin, current_place_title, default_zone_for_manifold, esc_html,
    manifold_route_slug, open_construct_href, UI_STATE,
};

pub(in super::super) fn is_drawer_open() -> bool {
    UI_STATE.with(|u| u.borrow().drawer_open)
}

pub(in super::super) fn close_drawer() {
    let was_open = UI_STATE.with(|u| {
        let mut s = u.borrow_mut();
        let prev = s.drawer_open;
        s.drawer_open = false;
        prev
    });
    if was_open {
        render_bar();
        render_drawer();
    }
}

pub(in super::super) fn navigate_to_manifold(href: &str) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let loc = win.location();
    let trimmed = href.trim();
    let hash_target = if let Some((_, h)) = trimmed.split_once('#') {
        Some(h)
    } else if trimmed == "/" || trimmed.contains("community-grounds") || trimmed == "/cotter/" {
        Some("community-grounds")
    } else {
        None
    };
    if let Some(h) = hash_target {
        let target_hash = format!("#{h}");
        if loc.hash().unwrap_or_default() != target_hash {
            let _ = loc.set_hash(&target_hash);
        }
        super::super::ui::emit_custom_event("webizen:manifold-select", &json!({ "hash": h }));
        render_bar();
        render_drawer();
        return;
    }
    let _ = loc.assign(trimmed);
}

pub(in super::super) fn sync_focus_state(in_car: bool) {
    let changed = UI_STATE.with(|u| {
        let mut s = u.borrow_mut();
        if s.in_car != in_car {
            s.in_car = in_car;
            true
        } else {
            false
        }
    });
    if changed {
        render_bar();
        render_drawer();
    }
}

pub(in super::super) fn sync_time_preset(preset_id: &str) {
    let changed = UI_STATE.with(|u| {
        let mut s = u.borrow_mut();
        if s.active_time != preset_id {
            s.active_time = preset_id.to_string();
            true
        } else {
            false
        }
    });
    if changed {
        render_bar();
        render_drawer();
    }
}

pub(in super::super) fn sync_clean_view(active: bool) {
    let changed = UI_STATE.with(|u| {
        let mut s = u.borrow_mut();
        let prev = s.clean_view;
        s.clean_view = active;
        if active {
            s.drawer_open = false;
        }
        prev != active || active
    });
    if changed {
        render_bar();
        render_drawer();
    }
}

pub(in super::super) fn refresh_manifolds() {
    let should_render = UI_STATE.with(|u| {
        let s = u.borrow();
        s.drawer_open && s.active_tab == "nav"
    });
    if should_render {
        render_drawer();
    }
}

pub(super) fn render_epoch_and_embed_block(
    manifold_id: &str,
    zone_slug: &str,
    copied_feedback: bool,
) -> String {
    let epoch = civics_kit_hud::current_epoch();
    let origin = current_origin();
    let route_manifold = manifold_route_slug(manifold_id);
    let zone = if zone_slug.trim().is_empty() {
        default_zone_for_manifold(manifold_id)
    } else {
        zone_slug
    };
    let place_uri = civics_kit_hud::build_place_uri(route_manifold, zone, epoch);
    let embed_iframe =
        civics_kit_hud::build_embed_iframe_html(&origin, route_manifold, zone, epoch);
    let mut epoch_btns = String::new();
    for vp in TimeViewport::ALL {
        let pressed = vp == epoch;
        epoch_btns.push_str(&format!(
            r#"<button type="button" class="wex-epoch-pill" data-epoch="{}" aria-pressed="{}" title="{}" style="flex:1 1 auto;min-width:68px;border:1px solid {};background:{};color:#f4f7f2;border-radius:8px;padding:6px 7px;font-size:11px;font-weight:600;cursor:pointer;">{}</button>"#,
            vp.as_slug(),
            if pressed { "true" } else { "false" },
            esc_html(vp.epistemic_note()),
            if pressed { "rgba(154, 232, 179, 0.85)" } else { "rgba(255, 255, 255, 0.18)" },
            if pressed { "rgba(74, 154, 102, 0.45)" } else { "rgba(255, 255, 255, 0.06)" },
            esc_html(vp.short_label()),
        ));
    }
    let copy_status = if copied_feedback {
        r#"<span style="font-size:11px;color:#9edfb3;font-weight:600;">Copied URI &amp; iframe (or select below)</span>"#
    } else {
        ""
    };
    format!(
        concat!(
            r#"<div class="wex-field" style="border:1px solid rgba(164,219,173,0.24);background:rgba(255,255,255,0.03);border-radius:10px;padding:9px 10px;">"#,
            r#"<label>5-Epoch Time Viewport</label>"#,
            r#"<div class="wex-epoch-bar" style="display:flex;flex-wrap:wrap;gap:5px;margin-bottom:6px;">{}</div>"#,
            r#"<p class="wex-note" style="margin:0 0 8px 0;"><strong>{}:</strong> {}</p>"#,
            r#"<div class="civics-uri-row" style="display:flex;flex-wrap:wrap;align-items:center;gap:6px;margin-bottom:6px;">"#,
            r#"<button type="button" data-act="copy-place-uri" style="border:1px solid rgba(154,232,179,0.55);background:rgba(74,154,102,0.34);color:#ffffff;border-radius:8px;padding:6px 10px;font-size:11.5px;font-weight:600;cursor:pointer;">Copy Place URI / dev.civics.au Embed</button>"#,
            r#"{}"#,
            r#"</div>"#,
            r#"<label for="wex-place-uri" style="margin-top:4px;">Place URI</label>"#,
            r#"<input id="wex-place-uri" type="text" readonly value="{}" style="font-size:11px;padding:5px 8px;margin-bottom:6px;">"#,
            r#"<label for="wex-place-embed">dev.civics.au Embed</label>"#,
            r#"<input id="wex-place-embed" type="text" readonly value="{}" style="font-size:11px;padding:5px 8px;">"#,
            r#"</div>"#
        ),
        epoch_btns,
        esc_html(epoch.short_label()),
        esc_html(epoch.epistemic_note()),
        copy_status,
        esc_html(&place_uri),
        esc_html(&embed_iframe),
    )
}

pub(super) fn render_bar() {
    let Some(bar) = doc().get_element_by_id("webizen-explorer-bar") else {
        return;
    };
    let manifold_id = current_manifold_id();
    let epoch = civics_kit_hud::current_epoch();
    let html = UI_STATE.with(|u| {
        let s = u.borrow();
        if s.embed_mode {
            let mut pills = String::new();
            for vp in TimeViewport::ALL {
                let pressed = vp == epoch;
                pills.push_str(&format!(
                    r#"<button type="button" class="wex-epoch-pill" data-epoch="{}" aria-pressed="{}" style="padding:4px 8px;font-size:11px;{};">{}</button>"#,
                    vp.as_slug(),
                    if pressed { "true" } else { "false" },
                    if pressed {
                        "background:#4fa96e;color:#08140d;border-color:rgba(154,232,179,0.9);font-weight:700"
                    } else {
                        "background:rgba(14,21,18,0.86);color:#f4f7f2"
                    },
                    esc_html(vp.embed_pill_label()),
                ));
            }
            let copy_lbl = if s.copied_uri_feedback { "Copied ✓" } else { "Copy URI" };
            let open_href = open_construct_href(manifold_id, epoch);
            return format!(
                concat!(
                    r#"<span class="wex-embed-title" style="padding:4px 10px;border-radius:999px;background:rgba(10,16,13,0.9);border:1px solid rgba(164,219,173,0.36);color:#f4f7f2;font-size:11.5px;font-weight:600;">{}</span>"#,
                    r#"<span class="wex-embed-epochs wex-epoch-bar" role="group" aria-label="Time Viewport Epochs" style="display:inline-flex;gap:3px;align-items:center;flex-wrap:wrap;">{}</span>"#,
                    r#"<button type="button" data-act="copy-place-uri">{}</button>"#,
                    r#"<a href="{}" target="_blank" rel="noopener" style="display:inline-flex;align-items:center;padding:5px 10px;border-radius:999px;background:rgba(14,21,18,0.88);border:1px solid rgba(164,219,173,0.45);color:#cfead6;font-size:11.5px;font-weight:600;text-decoration:none;">Open Spatial View ↗</a>"#
                ),
                esc_html(current_place_title(manifold_id)),
                pills,
                copy_lbl,
                esc_html(&open_href),
            );
        }

        let done_count = s.completed_milestones.len();
        let total_cg = s.milestones.len().max(6);
        let char_open = s.drawer_open && s.active_tab == "character";
        let cg_open = s.drawer_open && s.active_tab == "grounds";
        let nav_open = s.drawer_open && (s.active_tab == "nav" || s.active_tab == "time");
        format!(
            concat!(
                r#"<button type="button" class="wex-desktop-only" data-act="toggle-drawer" data-tab="character" aria-expanded="{}" title="Explorer identity, avatar &amp; posture">Explorer · {}</button>"#,
                r#"<button type="button" class="wex-desktop-only" data-act="toggle-drawer" data-tab="grounds" aria-expanded="{}" title="Community Grounds cooperative milestones">Commons {}/{}</button>"#,
                r#"<button type="button" class="wex-desktop-only" data-act="toggle-drawer" data-tab="nav" aria-expanded="{}" title="5-Epoch viewport, charted routes &amp; URI embed">Epochs &amp; Routes</button>"#,
                r#"<button type="button" class="wex-menu-btn" data-act="toggle-menu" aria-expanded="{}">Profile</button>"#
            ),
            if char_open { "true" } else { "false" },
            esc_html(&s.name),
            if cg_open { "true" } else { "false" },
            done_count,
            total_cg,
            if nav_open { "true" } else { "false" },
            if s.drawer_open { "true" } else { "false" },
        )
    });
    bar.set_inner_html(&html);
}
