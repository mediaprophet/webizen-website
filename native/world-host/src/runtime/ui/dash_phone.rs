// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Dashboard Phone Sat-Nav drawer (`#native-dash-phone`): vehicles, Buddy, weather, and WGS84 bookmarks.

use super::super::*;
use super::drawers::{navigate_world_zone, set_active_top_drawer, set_atlas_drawer_open};
use super::events_sky::emit_custom_event;
use super::state::button;
use super::tour_controls::navigate_manifold_href;

pub(super) fn install_dash_phone() -> Result<(), JsValue> {
    const VEHICLES: [(&str, &str, &str); 4] = [
        (
            "peugeot-306-cabriolet",
            "Red 1998 Open-Top Cabriolet",
            "1998 · Open-top touring",
        ),
        (
            "subaru-liberty-1996",
            "1996 White AWD Country Wagon",
            "AWD · Country gravel",
        ),
        (
            "volvo-xc70-2006",
            "2006 Grey Cross-Country Wagon",
            "Cross-country · Solar camper",
        ),
        (
            "audi-a4-avant-2009",
            "2009 Silver Highway Estate",
            "Highway · Telemetry rig",
        ),
    ];
    const WEATHERS: [(&str, &str); 5] = [
        ("clear-cirrus", "Clear Cirrus"),
        ("fair-cumulus", "Fair Cumulus"),
        ("overcast", "Overcast"),
        ("squall-rain", "Squall Rain"),
        ("thunderstorm", "Thunderstorm"),
    ];

    fn veh_btn_style(active: bool) -> &'static str {
        if active {
            "width:100%;box-sizing:border-box;text-align:left;padding:4px 6px;border-radius:8px;cursor:pointer;\
             display:flex;flex-direction:column;gap:1px;color:#f2fffb;\
             background:rgba(82,196,164,0.24);border:1px solid rgba(126,232,202,0.58);"
        } else {
            "width:100%;box-sizing:border-box;text-align:left;padding:4px 6px;border-radius:8px;cursor:pointer;\
             display:flex;flex-direction:column;gap:1px;color:#d6e6e1;\
             background:rgba(255,255,255,0.04);border:1px solid rgba(180,220,210,0.16);"
        }
    }
    fn wx_btn_style(active: bool) -> &'static str {
        if active {
            "padding:3px 7px;border-radius:999px;cursor:pointer;font-size:10px;font-weight:600;line-height:1.2;\
             color:#f2fffb;background:rgba(76,184,218,0.28);border:1px solid rgba(124,224,245,0.62);"
        } else {
            "padding:3px 7px;border-radius:999px;cursor:pointer;font-size:10px;font-weight:500;line-height:1.2;\
             color:#cde0dc;background:rgba(255,255,255,0.05);border:1px solid rgba(180,220,210,0.18);"
        }
    }

    let phone = element("native-dash-phone", "aside")?;
    phone.set_attribute("role", "dialog")?;
    phone.set_attribute("aria-modal", "false")?;
    phone.set_attribute("aria-label", "Dashboard Phone Sat-Nav")?;
    phone.set_attribute("hidden", "")?;
    phone.set_attribute(
        "style",
        "position:fixed;right:16px;top:100px;width:min(336px,calc(100vw - 24px));max-height:max(220px,calc(100dvh - 180px));\
         overflow-y:auto;scrollbar-width:thin;scrollbar-color:rgba(255,255,255,0.28) transparent;\
         z-index:48;padding:7px 10px 9px;border-radius:18px;box-sizing:border-box;\
         background:linear-gradient(180deg,rgba(14,20,26,0.94),rgba(9,14,19,0.96));\
         backdrop-filter:blur(16px);-webkit-backdrop-filter:blur(16px);\
         border:1.5px solid rgba(140,196,184,0.28);\
         box-shadow:0 14px 36px rgba(0,0,0,0.56),inset 0 1px 0 rgba(255,255,255,0.12);\
         color:#eaf2ef;font-family:system-ui,-apple-system,sans-serif;font-size:11px;line-height:1.25;",
    )?;
    phone.set_text_content(None);

    let notch = doc().create_element("div")?;
    notch.set_attribute("aria-hidden", "true")?;
    notch.set_attribute(
        "style",
        "width:44px;height:3px;margin:0 auto 5px;border-radius:999px;background:rgba(200,232,224,0.26);",
    )?;
    phone.append_child(&notch)?;

    let head = doc().create_element("div")?;
    head.set_attribute(
        "style",
        "display:flex;align-items:center;justify-content:space-between;gap:6px;\
         padding-bottom:5px;margin-bottom:6px;border-bottom:1px solid rgba(180,220,210,0.16);",
    )?;
    let title_wrap = doc().create_element("div")?;
    title_wrap.set_attribute("style", "display:flex;align-items:center;gap:6px;")?;
    let title = doc().create_element("strong")?;
    title.set_attribute("style", "font-size:12px;letter-spacing:0.02em;color:#f0fbf7;")?;
    title.set_text_content(Some("Dash Sat-Nav"));
    let ver_badge = doc().create_element("span")?;
    ver_badge.set_attribute(
        "style",
        "font-size:9px;padding:1px 5px;border-radius:999px;\
         background:rgba(94,196,170,0.18);color:#9be6d2;border:1px solid rgba(132,220,196,0.3);",
    )?;
    ver_badge.set_text_content(Some("v0.0.41.7"));
    title_wrap.append_child(&title)?;
    title_wrap.append_child(&ver_badge)?;
    head.append_child(&title_wrap)?;

    let close_btn = button(&head, "✕")?;
    close_btn.set_id("native-dash-phone-close");
    close_btn.set_attribute("aria-label", "Close Dashboard Phone Sat-Nav")?;
    close_btn.set_attribute(
        "style",
        "width:22px;height:22px;padding:0;border-radius:999px;cursor:pointer;\
         border:1px solid rgba(180,220,210,0.24);background:rgba(255,255,255,0.06);\
         color:#d8ece6;font-size:10.5px;line-height:1;",
    )?;
    event(close_btn.unchecked_ref(), "click", move |_| {
        set_active_top_drawer(None, true);
    })?;
    phone.append_child(&head)?;

    // Section 1: Active Vehicle selector (2-column compact grid)
    let veh_sec = doc().create_element("section")?;
    veh_sec.set_attribute("aria-label", "Active era vehicle selector")?;
    veh_sec.set_attribute("style", "margin-bottom:6px;")?;
    let veh_head_row = doc().create_element("div")?;
    veh_head_row.set_attribute(
        "style",
        "display:flex;align-items:center;justify-content:space-between;gap:6px;margin-bottom:4px;",
    )?;
    let veh_head = doc().create_element("div")?;
    veh_head.set_attribute(
        "style",
        "font-size:9.5px;text-transform:uppercase;letter-spacing:0.07em;color:#8ecab8;font-weight:700;flex-shrink:0;",
    )?;
    veh_head.set_text_content(Some("Active Vehicle"));
    veh_head_row.append_child(&veh_head)?;

    let veh_status = doc().create_element("div")?;
    veh_status.set_id("native-dash-vehicle-status");
    veh_status.set_attribute("role", "status")?;
    veh_status.set_attribute("aria-live", "polite")?;
    veh_status.set_attribute(
        "style",
        "font-size:9.5px;color:#9ee6d0;padding:1px 6px;border-radius:999px;\
         background:rgba(46,118,98,0.22);border:1px solid rgba(118,214,186,0.24);\
         overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:212px;",
    )?;
    veh_status.set_text_content(Some("Active: 2011 Gold Touring Wagon"));
    veh_head_row.append_child(&veh_status)?;
    veh_sec.append_child(&veh_head_row)?;

    let veh_list = doc().create_element("div")?;
    veh_list.set_attribute("style", "display:grid;grid-template-columns:1fr 1fr;gap:4px;")?;
    for (idx, (vid, label, sub)) in VEHICLES.iter().enumerate() {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_id(&format!("native-dash-veh-{vid}"));
        let active = idx == 0;
        btn.set_attribute("aria-pressed", if active { "true" } else { "false" })?;
        btn.set_attribute("style", veh_btn_style(active))?;
        let name_el = doc().create_element("span")?;
        name_el.set_attribute("style", "font-size:10.5px;font-weight:600;line-height:1.18;")?;
        name_el.set_text_content(Some(label));
        let sub_el = doc().create_element("small")?;
        sub_el.set_attribute("style", "font-size:9.2px;line-height:1.15;color:#9eb8b2;")?;
        sub_el.set_text_content(Some(sub));
        btn.append_child(&name_el)?;
        btn.append_child(&sub_el)?;
        veh_list.append_child(&btn)?;

        let chosen_id = *vid;
        let chosen_label = *label;
        event(btn.unchecked_ref(), "click", move |_| {
            let d = doc();
            for (other_id, _, _) in VEHICLES {
                if let Some(el) = d.get_element_by_id(&format!("native-dash-veh-{other_id}")) {
                    let is_sel = other_id == chosen_id;
                    let _ = el.set_attribute("aria-pressed", if is_sel { "true" } else { "false" });
                    let _ = el.set_attribute("style", veh_btn_style(is_sel));
                }
            }
            text("native-dash-vehicle-status", &format!("Active: {chosen_label}"));
            emit_custom_event(
                "webizen:select-era-vehicle",
                &json!({
                    "id": chosen_id,
                    "label": chosen_label,
                    "source": "dash-phone",
                }),
            );
        })?;
    }
    veh_sec.append_child(&veh_list)?;
    phone.append_child(&veh_sec)?;

    // Section 2: Buddy Companion status (compact card)
    let buddy_card = doc().create_element("section")?;
    buddy_card.set_attribute("aria-label", "Buddy companion status")?;
    buddy_card.set_attribute(
        "style",
        "margin-bottom:6px;padding:5px 8px;border-radius:9px;\
         background:rgba(36,84,68,0.22);border:1px solid rgba(128,216,184,0.26);",
    )?;
    let buddy_head = doc().create_element("div")?;
    buddy_head.set_attribute(
        "style",
        "display:flex;align-items:center;gap:5px;font-size:9.5px;text-transform:uppercase;\
         letter-spacing:0.07em;color:#8ecab8;font-weight:700;margin-bottom:2px;",
    )?;
    let buddy_dot = doc().create_element("span")?;
    buddy_dot.set_attribute("aria-hidden", "true")?;
    buddy_dot.set_attribute(
        "style",
        "width:6px;height:6px;border-radius:999px;background:#59f2a8;\
         box-shadow:0 0 6px rgba(89,242,168,0.75);display:inline-block;",
    )?;
    let buddy_lbl = doc().create_element("span")?;
    buddy_lbl.set_text_content(Some("Buddy Companion"));
    buddy_head.append_child(&buddy_dot)?;
    buddy_head.append_child(&buddy_lbl)?;
    let buddy_val = doc().create_element("div")?;
    buddy_val.set_id("native-dash-buddy-status");
    buddy_val.set_attribute("style", "font-size:10px;color:#e6f7f0;word-break:break-word;")?;
    buddy_val.set_text_content(Some("did:q42:companion:buddy · Shotgun / Tailgate Ready"));
    buddy_card.append_child(&buddy_head)?;
    buddy_card.append_child(&buddy_val)?;
    phone.append_child(&buddy_card)?;

    // Section 3: Weather Regime selector (2-row flex-wrap pills)
    let wx_sec = doc().create_element("section")?;
    wx_sec.set_attribute("aria-label", "Weather regime selector")?;
    wx_sec.set_attribute("style", "margin-bottom:6px;")?;
    let wx_head_row = doc().create_element("div")?;
    wx_head_row.set_attribute(
        "style",
        "display:flex;align-items:center;justify-content:space-between;gap:6px;margin-bottom:4px;",
    )?;
    let wx_head = doc().create_element("div")?;
    wx_head.set_attribute(
        "style",
        "font-size:9.5px;text-transform:uppercase;letter-spacing:0.07em;color:#8ecab8;font-weight:700;",
    )?;
    wx_head.set_text_content(Some("Weather Regime"));
    wx_head_row.append_child(&wx_head)?;

    let wx_status = doc().create_element("div")?;
    wx_status.set_id("native-dash-weather-status");
    wx_status.set_attribute("role", "status")?;
    wx_status.set_attribute("aria-live", "polite")?;
    wx_status.set_attribute("style", "font-size:9.5px;color:#9bdcf0;")?;
    wx_status.set_text_content(Some("Regime: Clear Cirrus"));
    wx_head_row.append_child(&wx_status)?;
    wx_sec.append_child(&wx_head_row)?;

    let wx_pills = doc().create_element("div")?;
    wx_pills.set_attribute("style", "display:flex;flex-wrap:wrap;gap:4px;")?;
    for (idx, (wid, label)) in WEATHERS.iter().enumerate() {
        let btn = button(&wx_pills, label)?;
        btn.set_id(&format!("native-dash-wx-{wid}"));
        let active = idx == 0;
        btn.set_attribute("aria-pressed", if active { "true" } else { "false" })?;
        btn.set_attribute("style", wx_btn_style(active))?;

        let chosen_id = *wid;
        let chosen_label = *label;
        event(btn.unchecked_ref(), "click", move |_| {
            let d = doc();
            for (other_id, _) in WEATHERS {
                if let Some(el) = d.get_element_by_id(&format!("native-dash-wx-{other_id}")) {
                    let is_sel = other_id == chosen_id;
                    let _ = el.set_attribute("aria-pressed", if is_sel { "true" } else { "false" });
                    let _ = el.set_attribute("style", wx_btn_style(is_sel));
                }
            }
            text("native-dash-weather-status", &format!("Regime: {chosen_label}"));
            emit_custom_event(
                "webizen:select-weather-regime",
                &json!({
                    "id": chosen_id,
                    "label": chosen_label,
                    "source": "dash-phone",
                }),
            );
        })?;
    }
    wx_sec.append_child(&wx_pills)?;
    phone.append_child(&wx_sec)?;

    // Section 4: Coordinate-First Semantic Hypermedia Bookmarks (compact 2-column grid)
    let dest_sec = doc().create_element("section")?;
    dest_sec.set_attribute("aria-label", "Semantic Hypermedia Bookmarks over WGS84 coordinates")?;
    let dest_head = doc().create_element("div")?;
    dest_head.set_attribute(
        "style",
        "font-size:9.5px;text-transform:uppercase;letter-spacing:0.07em;color:#8ecab8;margin-bottom:4px;font-weight:700;",
    )?;
    dest_head.set_text_content(Some("Semantic Hypermedia Bookmarks · WGS84"));
    dest_sec.append_child(&dest_head)?;

    let dest_list = doc().create_element("div")?;
    dest_list.set_attribute("style", "display:grid;grid-template-columns:1fr 1fr;gap:4px;")?;
    let dest_item_style = "display:flex;flex-direction:column;align-items:flex-start;justify-content:center;gap:1px;width:100%;\
         box-sizing:border-box;padding:4px 6px;border-radius:8px;text-decoration:none;\
         text-align:left;cursor:pointer;font-size:10px;font-weight:600;line-height:1.18;color:#e4f2ee;\
         background:rgba(255,255,255,0.045);border:1px solid rgba(180,220,210,0.16);";
    let dest_coord_style = "font-size:8.6px;font-weight:500;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;color:#9ed4c4;";

    for (id, label, coord, href) in [
        (
            "native-dash-jump-studio",
            "Field Studio & Camp →",
            "-35.3250°, 148.9516°",
            "#field-studio",
        ),
        (
            "native-dash-jump-cotter",
            "Cotter Campground →",
            "-35.3250°, 148.9516°",
            "#community-grounds",
        ),
    ] {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_id(id);
        btn.set_attribute("style", dest_item_style)?;
        let title_el = doc().create_element("span")?;
        title_el.set_text_content(Some(label));
        let coord_el = doc().create_element("small")?;
        coord_el.set_attribute("style", dest_coord_style)?;
        coord_el.set_text_content(Some(coord));
        btn.append_child(&title_el)?;
        btn.append_child(&coord_el)?;
        dest_list.append_child(&btn)?;
        let target_href = href.to_string();
        event(btn.unchecked_ref(), "click", move |_| {
            set_active_top_drawer(None, false);
            navigate_manifold_href(&target_href);
        })?;
    }

    {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_id("native-dash-jump-talbingo");
        btn.set_attribute("style", dest_item_style)?;
        let title_el = doc().create_element("span")?;
        title_el.set_text_content(Some("Talbingo / Jounama →"));
        let coord_el = doc().create_element("small")?;
        coord_el.set_attribute("style", dest_coord_style)?;
        coord_el.set_text_content(Some("-35.5850°, 148.3000°"));
        btn.append_child(&title_el)?;
        btn.append_child(&coord_el)?;
        event(btn.unchecked_ref(), "click", move |_| {
            navigate_world_zone(
                "talbingo-jounama",
                "Talbingo / Jounama Pondage",
                -35.5850,
                148.3000,
            );
        })?;
        dest_list.append_child(&btn)?;
    }
    {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_id("native-dash-jump-zones");
        btn.set_attribute("style", dest_item_style)?;
        let title_el = doc().create_element("span")?;
        title_el.set_text_content(Some("150-Zone Timeline Map →"));
        let coord_el = doc().create_element("small")?;
        coord_el.set_attribute("style", dest_coord_style)?;
        coord_el.set_text_content(Some("In-World 3D Atlas · WGS84"));
        btn.append_child(&title_el)?;
        btn.append_child(&coord_el)?;
        event(btn.unchecked_ref(), "click", move |_| {
            set_active_top_drawer(None, false);
            set_atlas_drawer_open(true);
        })?;
        dest_list.append_child(&btn)?;
    }

    for (id, label, coord, href, external) in [
        (
            "native-dash-jump-gallery",
            "148-Model Neural Gallery ↗",
            "Reference Doc",
            "/atlas/world-expansion.html",
            true,
        ),
        (
            "native-dash-jump-civics",
            "civics.au Grounds ↗",
            "Community Realm",
            "https://civics.au/",
            true,
        ),
    ] {
        let a = doc().create_element("a")?;
        a.set_id(id);
        a.set_attribute("href", href)?;
        if external {
            a.set_attribute("target", "_blank")?;
            a.set_attribute("rel", "noopener noreferrer")?;
        }
        a.set_attribute("style", dest_item_style)?;
        let title_el = doc().create_element("span")?;
        title_el.set_text_content(Some(label));
        let coord_el = doc().create_element("small")?;
        coord_el.set_attribute("style", dest_coord_style)?;
        coord_el.set_text_content(Some(coord));
        a.append_child(&title_el)?;
        a.append_child(&coord_el)?;
        dest_list.append_child(&a)?;
    }

    dest_sec.append_child(&dest_list)?;
    let dash_cotter_note = doc().create_element("p")?;
    dash_cotter_note.set_id("native-dash-cotter-note");
    dash_cotter_note.set_attribute(
        "style",
        "margin:5px 0 0;padding:5px 7px;border-radius:8px;font-size:9.3px;line-height:1.3;\
         color:#f2e2c4;background:rgba(210,168,102,0.11);border:1px solid rgba(210,168,102,0.26);",
    )?;
    dash_cotter_note.set_text_content(Some(
        "Cotter Campground · -35.3250°, 148.9516° — Oct–Dec: Grey/orange dome tent pitched beside the Cotter BBQ shelter — before acquiring the vintage fold-out camper trailer in January.",
    ));
    dest_sec.append_child(&dash_cotter_note)?;
    phone.append_child(&dest_sec)?;

    Ok(())
}
