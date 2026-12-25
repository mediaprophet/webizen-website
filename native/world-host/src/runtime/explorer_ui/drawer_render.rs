//! Explorer drawer 4-tab HTML rendering (character, grounds, lighting, regions).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::bar_render::render_epoch_and_embed_block;
use super::state::{
    current_manifold_id, current_place_title, default_chart_routes, default_manifolds, esc_html,
    UI_STATE,
};

pub(super) fn render_drawer() {
    let Some(drawer) = doc().get_element_by_id("webizen-explorer-drawer") else {
        return;
    };
    let is_open = UI_STATE.with(|u| u.borrow().drawer_open);
    if !is_open {
        let _ = drawer.set_attribute("hidden", "");
        return;
    }
    let _ = drawer.remove_attribute("hidden");

    let html = UI_STATE.with(|u| {
        let s = u.borrow();
        let body = match s.active_tab.as_str() {
            "character" => render_character_tab(&s),
            "grounds" => render_grounds_tab(&s),
            "nav" => render_nav_tab(&s),
            _ => render_time_tab(&s),
        };

        format!(
            concat!(
                r#"<div class="wex-head"><h2>Explorer &amp; Regions</h2>"#,
                r#"<button type="button" class="wex-close" data-act="close">Close</button></div>"#,
                r#"<div class="wex-tabs wex-tabs-4" role="tablist">"#,
                r#"<button type="button" role="tab" data-tab="character" aria-selected="{}">Explorer</button>"#,
                r#"<button type="button" role="tab" data-tab="grounds" aria-selected="{}">Grounds</button>"#,
                r#"<button type="button" role="tab" data-tab="time" aria-selected="{}">Lighting</button>"#,
                r#"<button type="button" role="tab" data-tab="nav" aria-selected="{}">Regions</button>"#,
                r#"</div>{}"#
            ),
            if s.active_tab == "character" { "true" } else { "false" },
            if s.active_tab == "grounds" { "true" } else { "false" },
            if s.active_tab == "time" { "true" } else { "false" },
            if s.active_tab == "nav" { "true" } else { "false" },
            body,
        )
    });
    drawer.set_inner_html(&html);
}

fn render_character_tab(s: &super::state::ExplorerUiState) -> String {
    let role_opts: String = s
        .roles
        .iter()
        .map(|r| {
            let sel = if *r == s.role { " selected" } else { "" };
            format!(r#"<option value="{0}"{1}>{0}</option>"#, esc_html(r), sel)
        })
        .collect();
    let kit_opts: String = s
        .kits
        .iter()
        .map(|k| {
            let sel = if *k == s.field_kit { " selected" } else { "" };
            format!(r#"<option value="{0}"{1}>{0}</option>"#, esc_html(k), sel)
        })
        .collect();
    let pct = (s.height_scale * 100.0).round() as i32;
    let mut posture_btns = String::new();
    if s.postures.is_empty() {
        for (act, lbl) in [
            ("stand", "Stand Ready"),
            ("crouch", "Crouch (C)"),
            ("sit", "Sit Down (X)"),
            ("jump", "Jump (Space)"),
            ("interact", "Inspect / Work (E)"),
            ("wave", "Wave / Greet (Q)"),
        ] {
            posture_btns.push_str(&format!(
                r#"<button type="button" data-posture="{}">{}</button>"#,
                act, lbl
            ));
        }
    } else {
        for p in &s.postures {
            let act = p["action"].as_str().unwrap_or("stand");
            let lbl = p["label"].as_str().unwrap_or(act);
            posture_btns.push_str(&format!(
                r#"<button type="button" data-posture="{}">{}</button>"#,
                esc_html(act),
                esc_html(lbl)
            ));
        }
    }
    format!(
        concat!(
            r#"<div class="wex-field"><label>Explorer Character</label>"#,
            r#"<div class="wex-seg">"#,
            r#"<button type="button" data-sex="male" aria-pressed="{}">Male Explorer</button>"#,
            r#"<button type="button" data-sex="female" aria-pressed="{}">Female Explorer</button>"#,
            r#"</div></div>"#,
            r#"<div class="wex-field"><label for="wex-name">Name</label>"#,
            r#"<input id="wex-name" type="text" maxlength="32" value="{}"></div>"#,
            r#"<div class="wex-field"><label for="wex-role">Community Role</label>"#,
            r#"<select id="wex-role">{}</select></div>"#,
            r#"<div class="wex-field"><label for="wex-kit">Field Kit</label>"#,
            r#"<select id="wex-kit">{}</select></div>"#,
            r#"<div class="wex-field"><label for="wex-height">Stature: {}%</label>"#,
            r#"<input id="wex-height" type="range" min="0.92" max="1.08" step="0.02" value="{:.2}" style="width:100%"></div>"#,
            r#"<div class="wex-field"><label>Postures &amp; Gestures</label><div class="wex-actions" style="margin-top:0;">{}</div></div>"#,
            r#"<div class="wex-actions">"#,
            r#"<button type="button" data-act="focus-character">Walk On Foot</button>"#,
            r#"<button type="button" data-act="focus-car">Drive Rig (F)</button>"#,
            r#"<button type="button" data-act="toggle-view">1st / 3rd Person (V)</button>"#,
            r#"<button type="button" data-act="goto-grounds">Visit Community Grounds</button>"#,
            r#"</div>"#,
            r#"<p class="wex-note">Controls: <strong>WASD / Arrows</strong> walk, <strong>Shift</strong> sprint, <strong>C</strong> crouch, <strong>X</strong> sit, <strong>Space</strong> hop, <strong>E</strong> inspect, <strong>Q</strong> wave, <strong>V</strong> camera, <strong>F</strong> drive.</p>"#
        ),
        if s.sex == "male" { "true" } else { "false" },
        if s.sex == "female" { "true" } else { "false" },
        esc_html(&s.name),
        role_opts,
        kit_opts,
        pct,
        s.height_scale,
        posture_btns,
    )
}

fn render_grounds_tab(s: &super::state::ExplorerUiState) -> String {
    let active_manifold = current_manifold_id();
    let epoch_embed =
        render_epoch_and_embed_block(active_manifold, &s.active_zone, s.copied_uri_feedback);
    let mut cards = String::new();
    for m in &s.milestones {
        let id = m["id"].as_str().unwrap_or("");
        let title = m["title"].as_str().unwrap_or("");
        let detail = m["detail"].as_str().unwrap_or("");
        let done = s.completed_milestones.contains(id);
        cards.push_str(&format!(
            concat!(
                r#"<div class="wex-cg-card {}"><h4>{}{}</h4><p>{}</p>"#,
                r#"<div class="wex-cg-row">"#,
                r#"<button type="button" data-cg-visit="{}">Visit Station</button>"#,
                r#"<button type="button" data-cg-toggle="{}">{}</button>"#,
                r#"</div></div>"#
            ),
            if done { "done" } else { "" },
            if done { "✓ " } else { "" },
            esc_html(title),
            esc_html(detail),
            esc_html(id),
            esc_html(id),
            if done { "Established ✓" } else { "Establish Here (Work)" },
        ));
    }
    format!(
        concat!(
            r#"<div class="wex-actions" style="margin-top:0;margin-bottom:10px;">"#,
            r#"<button type="button" data-act="goto-grounds">Go to Community Grounds</button>"#,
            r#"<button type="button" data-act="goto-field-studio">Return to Field Studio</button>"#,
            r#"<button type="button" data-act="inspect-kit">Inspect Kit</button>"#,
            r#"<button type="button" data-act="open-noticeboard">Noticeboard</button>"#,
            r#"</div>"#,
            r#"{}"#,
            r#"<p class="wex-note" style="margin-top:0;margin-bottom:10px;"><strong>Establishing the Community Grounds</strong> ({}/{} established) — walk or drive to each station and press <strong>E</strong> or mark it established below.</p>{}"#
        ),
        epoch_embed,
        s.completed_milestones.len(),
        s.milestones.len().max(6),
        cards,
    )
}

fn render_nav_tab(s: &super::state::ExplorerUiState) -> String {
    let active_manifold = current_manifold_id();
    let epoch_embed =
        render_epoch_and_embed_block(active_manifold, &s.active_zone, s.copied_uri_feedback);
    let sex_lbl = if s.sex == "female" { "Female" } else { "Male" };
    let manifolds = if s.manifolds.is_empty() {
        default_manifolds()
    } else {
        s.manifolds.clone()
    };
    let mut manifold_cards = String::new();
    for m in &manifolds {
        let id = m["id"].as_str().unwrap_or("");
        let label = m["label"].as_str().unwrap_or(id);
        let href = m["href"].as_str().unwrap_or("/");
        let desc = m["desc"].as_str().unwrap_or("");
        let is_cur = id == active_manifold;
        let pill_lbl = if is_cur { "Active" } else { "Open Region" };
        manifold_cards.push_str(&format!(
            concat!(
                r#"<button type="button" class="wex-nav-link wex-manifold-card" data-manifold-href="{}"{} aria-current="{}">"#,
                r#"<span class="wex-manifold-card-head"><strong>{}</strong><span class="wex-manifold-pill-cta">{}</span></span>"#,
                r#"<span>{}</span></button>"#
            ),
            esc_html(href),
            if is_cur { r#" data-active="true""# } else { "" },
            if is_cur { "page" } else { "false" },
            esc_html(label),
            pill_lbl,
            esc_html(desc)
        ));
    }
    let chart_routes = if s.chart_routes.is_empty() {
        default_chart_routes()
    } else {
        s.chart_routes.clone()
    };
    let mut chart_btns = String::new();
    for cr in &chart_routes {
        let id = cr["id"].as_str().unwrap_or("");
        let label = cr["label"].as_str().unwrap_or(id);
        let desc = cr["desc"].as_str().unwrap_or("");
        chart_btns.push_str(&format!(
            r#"<button type="button" class="wex-chart-btn" data-chart-route="{}" title="{}">{}</button>"#,
            esc_html(id),
            esc_html(desc),
            esc_html(label)
        ));
    }
    chart_btns.push_str(
        r##"<button type="button" class="wex-chart-btn wex-chart-btn-orbit" data-manifold-href="#earth-solar-orbit" title="Fly directly to Earth & Solar Orbit">Earth &amp; Solar Orbit</button>"##,
    );
    let mut links = String::new();
    if s.nav_routes.is_empty() {
        for (href, label, desc) in [
            ("/publication/reading.html", "Read the publication", "Accessible text & diagrams"),
            ("#community-grounds", "Community Grounds", "Establish the shared river precinct"),
            ("/atlas/", "Ecosystem guide", "Sixteen platform parts, explained"),
            ("/journey/", "The journey", "Overland stages & story"),
            ("/lab/", "Infosphere laboratory", "Native Q42 queries & Synth production"),
        ] {
            links.push_str(&format!(
                r#"<a class="wex-nav-link" href="{}"><strong>{}</strong><span>{}</span></a>"#,
                href, label, desc
            ));
        }
    } else {
        for r in &s.nav_routes {
            let href = r["href"].as_str().unwrap_or("/");
            let label = r["label"].as_str().unwrap_or(href);
            let desc = r["desc"].as_str().unwrap_or("");
            links.push_str(&format!(
                r#"<a class="wex-nav-link" href="{}"><strong>{}</strong><span>{}</span></a>"#,
                esc_html(href),
                esc_html(label),
                esc_html(desc)
            ));
        }
    }
    let active_place = current_place_title(active_manifold);
    format!(
        concat!(
            r#"<div class="wex-construct-header">"#,
            r#"<div class="wex-construct-top"><strong>{}</strong><span class="wex-manifold-badge">Current Region</span></div>"#,
            r#"<div class="wex-construct-explorer">Explorer: <strong>{} ({})</strong></div>"#,
            r#"<p class="wex-construct-rules">{}</p>"#,
            r#"</div>"#,
            r#"<div class="wex-field"><label>Spatial Study Regions</label>"#,
            r#"<div class="wex-nav-list">{}</div></div>"#,
            r#"{}"#,
            r#"<div class="wex-field wex-chart-bar"><label>Solar System Destinations</label>"#,
            r#"<div class="wex-chart-grid">{}</div></div>"#,
            r#"<div class="wex-field"><label>Reading &amp; Reference</label>"#,
            r#"<div class="wex-nav-list">{}</div></div>"#
        ),
        esc_html(active_place),
        esc_html(&s.name),
        sex_lbl,
        esc_html(&s.shared_rules),
        manifold_cards,
        epoch_embed,
        chart_btns,
        links
    )
}

fn render_time_tab(s: &super::state::ExplorerUiState) -> String {
    let mut btns = String::new();
    let mut active_note = String::new();
    for t in &s.time_presets {
        let id = t["id"].as_str().unwrap_or("");
        let label = t["label"].as_str().unwrap_or("");
        let hour = t["hour"].as_str().unwrap_or("");
        let wildlife = t["wildlife"].as_str().unwrap_or("");
        let pressed = id == s.active_time;
        if pressed {
            active_note = format!(
                r#"<strong>{} ({}):</strong> {}"#,
                esc_html(label),
                esc_html(hour),
                esc_html(wildlife)
            );
        }
        btns.push_str(&format!(
            r#"<button type="button" data-time="{}" aria-pressed="{}">{}<br><small style="opacity:.75;font-weight:400">{}</small></button>"#,
            esc_html(id),
            if pressed { "true" } else { "false" },
            esc_html(label),
            esc_html(hour),
        ));
    }
    format!(
        concat!(
            r#"<div class="wex-field"><label>Bush Time of Day</label>"#,
            r#"<div class="wex-time-grid">{}</div></div>"#,
            r#"<p class="wex-note">{}</p>"#,
            r#"<p class="wex-note">In the Australian bush, birds appear intermittently through the day while kangaroos, wallabies, wombats &amp; platypus emerge mainly at <strong>Dawn</strong>, <strong>Golden Hour</strong>, and <strong>Dusk</strong>.</p>"#
        ),
        btns,
        active_note,
    )
}
