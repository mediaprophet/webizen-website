// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Story, archival GIS maps, epistemic claims, cast, and 12-tile Copernicus drawer DOM.

use super::super::*;
use super::data::{
    build_plate_fallback_svg_uri, escape_html, resolve_archival_plates, EpistemicClaimItem,
    StorySceneItem, TimeScale,
};
use super::navigator::{
    apply_time_band_to_world, fly_camera_to, focus_gis_route_on_terrain,
};

pub(super) fn mount_story_drawer_dom(
    state: &Shared,
    loaded_vaults: usize,
    scenes: &[StorySceneItem],
    claims: &[EpistemicClaimItem],
) -> Result<(), JsValue> {
    super::super::ui::request_vibe_hud_refresh();
    let body = doc().body().ok_or_else(|| err("Document missing body"))?;
    let drawer = doc().create_element("aside")?;
    drawer.set_id("history-story-drawer");
    drawer.set_attribute("aria-label", "Lhotsky & McFarlane Archival Story, GIS Maps & Provenance")?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_attribute(
        "style",
        "position:fixed;top:92px;left:16px;max-height:calc(100dvh - 230px);width:min(460px,calc(100vw - 32px));z-index:30;display:flex;flex-direction:column;border-radius:16px;background:rgba(11,19,23,0.94);border:1px solid rgba(212,184,116,0.42);backdrop-filter:blur(14px);color:#eef2ea;font:13px/1.45 system-ui,sans-serif;overflow:hidden;box-shadow:0 16px 48px rgba(0,0,0,0.55);",
    )?;

    let plates = resolve_archival_plates();
    let header = doc().create_element("div")?;
    header.set_attribute(
        "style",
        "display:flex;align-items:center;justify-content:space-between;padding:10px 14px;border-bottom:1px solid rgba(255,255,255,0.12);background:rgba(212,184,116,0.08);",
    )?;
    header.set_inner_html(&format!(
        "<div><strong style=\"color:#f3d285;font-size:13.5px;\">Beyond the Limits · 1834–1866</strong><div style=\"font-size:11px;opacity:0.78;\">Streamed from {loaded_vaults} sealed .q42 vaults · {} scenes · {} GIS archival maps · {} claims</div></div>",
        scenes.len(),
        plates.len(),
        claims.len()
    ));
    let close_btn = doc().create_element("button")?;
    close_btn.set_attribute("type", "button")?;
    close_btn.set_attribute(
        "style",
        "cursor:pointer;border:1px solid rgba(255,255,255,0.22);border-radius:8px;padding:4px 9px;background:rgba(255,255,255,0.08);color:#fff;font-weight:700;",
    )?;
    close_btn.set_text_content(Some("✕"));
    event(close_btn.unchecked_ref(), "click", move |_| {
        if let Some(el) = doc().get_element_by_id("history-story-drawer") {
            let _ = el.set_attribute("hidden", "");
        }
    })?;
    header.append_child(&close_btn)?;
    drawer.append_child(&header)?;

    let tabs = doc().create_element("div")?;
    tabs.set_attribute(
        "style",
        "display:flex;gap:4px;padding:8px 10px;border-bottom:1px solid rgba(255,255,255,0.1);background:rgba(0,0,0,0.22);",
    )?;
    let content = doc().create_element("div")?;
    content.set_id("history-story-content");
    content.set_attribute("style", "flex:1;overflow-y:auto;padding:12px 14px;")?;

    let mut scenes_html = String::from(
        "<div style=\"margin-bottom:10px;padding:9px 11px;border-radius:10px;background:rgba(243,210,133,0.10);border:1px solid rgba(243,210,133,0.42);\">\
         <div style=\"font-size:11px;color:#f3d285;font-weight:700;\">PASS BRITANNIA TWO-TRACK FORK &amp; MULTI-STORY CORPUS</div>\
         <div style=\"font-size:12px;margin-top:3px;opacity:0.92;\"><strong>Story 01 Trunk (Scenes 01–08):</strong> Sydney Cove → Limestone/Kembery → Kariwon → Pass Britannia.<br>\
         <strong>Track A (1834–1866):</strong> Dr. John Lhotsky (Mutong, Castlereagh St, Hobart, London).<br>\
         <strong>Track B (1834–1860):</strong> James Macfarlane (Currawang, Lake Omeo &amp; Gippsland).<br>\
         <strong>Story 02 (1829–1850):</strong> Twofold Bay, Bourke's Despatches &amp; the 1850 Southern Border (H1/H2/H3).</div></div>",
    );
    for sc in scenes {
        scenes_html.push_str(&format!(
            "<div style=\"margin-bottom:10px;padding:9px 11px;border-radius:10px;background:rgba(255,255,255,0.05);border:1px solid rgba(255,255,255,0.1);\">\
            <div style=\"display:flex;justify-content:space-between;font-size:11px;color:#f3d285;\"><span>{}</span><span>{}</span></div>\
            <div style=\"font-weight:700;margin:2px 0 4px;\">{}</div>\
            <div style=\"font-size:12px;opacity:0.88;\">{}</div></div>",
            escape_html(&sc.track),
            sc.year,
            escape_html(&sc.title),
            escape_html(&sc.desc)
        ));
    }

    let mut claims_html = String::from(
        "<div style=\"margin-bottom:10px;padding:9px 11px;border-radius:10px;background:rgba(104,216,192,0.10);border:1px solid rgba(104,216,192,0.36);\">\
         <div style=\"font-size:11px;color:#8be9d3;font-weight:700;\">1-SIGMA GIS SURVEY RESIDUALS &amp; AUDIENCE PROFILES</div>\
         <div style=\"font-size:11.5px;margin-top:3px;opacity:0.9;\">\
         • <strong>Lhotsky 1834 Mutong offset:</strong> 92.8 km SW dead-reckoning residual vs. GDA2020 Dalgety (preserved as historical evidence).<br>\
         • <strong>Strzelecki 1840 (MCFAR-C05):</strong> Re-anchored to engraved graticule 34.5°S–39.0°S, 145.0°E–150.0°E (declination 9.8° E).<br>\
         • <strong>Arrowsmith 1842:</strong> Magnetic declination 10°20' E at Twofold Bay.<br>\
         • <strong>Profiles (.q42):</strong> Civics General Public · Australian Schools Yr 9–12 · Archival Researcher · Trauma-Safe Calm Clearing.</div></div>",
    );
    for cl in claims {
        claims_html.push_str(&format!(
            "<div style=\"margin-bottom:9px;padding:8px 10px;border-radius:10px;background:rgba(255,255,255,0.05);border:1px solid rgba(255,255,255,0.1);\">\
            <div style=\"display:flex;justify-content:space-between;font-size:11px;\"><strong style=\"color:#f3d285;\">{}</strong><span style=\"padding:1px 6px;border-radius:999px;background:rgba(88,200,145,0.18);color:#9bf2c6;\">{}</span></div>\
            <div style=\"font-size:12px;margin:4px 0;\">{}</div>\
            <div style=\"font-size:11px;opacity:0.72;\">Source: {}</div></div>",
            escape_html(&cl.id),
            escape_html(&cl.status),
            escape_html(&cl.label),
            escape_html(&cl.source)
        ));
    }

    let cast_html = "<div style=\"display:flex;flex-direction:column;gap:9px;\">\
        <div style=\"padding:9px;border-radius:10px;background:rgba(255,255,255,0.05);\"><strong style=\"color:#f3d285;\">Dr. John Lhotsky (1795–1866) &amp; Hired Expedition Men (1834)</strong><div style=\"font-size:12px;opacity:0.88;\">Self-funded Jan–Apr 1834 scientific expedition with 1834 cart, riding &amp; draft horses, brass pocket watch, and botanical/geological collections across Monaro, Kariwon, Mt William, and Pass Britannia.</div></div>\
        <div style=\"padding:9px;border-radius:10px;background:rgba(255,255,255,0.05);\"><strong style=\"color:#f3d285;\">James Macfarlane (1796–1860) &amp; Monaro/Omeo Stockmen (1835–1860)</strong><div style=\"font-size:12px;opacity:0.88;\">Currawang (Kariwon) and Lake Omeo ('McFarlins Sn') pioneer, accompanied by stock horses, colonial working/droving dogs, and cattle/sheep flocks (22,950 cattle &amp; 39,800 sheep recorded in Lhotsky's 1834 30-station census).</div></div>\
        <div style=\"padding:9px;border-radius:10px;background:rgba(255,255,255,0.05);\"><strong style=\"color:#f3d285;\">Ngarigu, Jaithmathang &amp; Bidawal Custodians (ICIP Gate)</strong><div style=\"font-size:12px;opacity:0.88;\">Traditional Custodians of the Bundian Way, Monaro, and Omeo whose pathway and hydrographic intelligence guided colonial expeditions. Cultural performance &amp; audio remain fail-closed under ICIP / TK–BC custody.</div></div>\
        <div style=\"padding:9px;border-radius:10px;background:rgba(255,255,255,0.05);\"><strong style=\"color:#f3d285;\">4 Formal Investigations</strong><div style=\"font-size:12px;opacity:0.88;\">• Chains of Ponds Ecological Shift &amp; Cultural Cool Burn vs. Hot Bushfire<br>• H1: Pre-1836 Squatting Networks beyond the Nineteen Counties<br>• H2: Twofold Bay–Bilgalera Maritime-to-Alpine Corridor<br>• H3: Eden Irish Proposal (1,000 vs. 10,000) &amp; 1850 Border</div></div>\
        </div>".to_string();

    let tab_style = "cursor:pointer;flex:1;border:1px solid rgba(255,255,255,0.16);border-radius:8px;padding:5px 6px;background:rgba(255,255,255,0.06);color:#eef2ea;font:600 11px/1.15 system-ui,sans-serif;";
    content.set_inner_html(&scenes_html);

    // Tab 1: Story Arc
    {
        let tb = doc().create_element("button")?;
        tb.set_attribute("type", "button")?;
        tb.set_attribute("style", tab_style)?;
        tb.set_text_content(Some("Story Arc"));
        let html_owned = scenes_html;
        event(tb.unchecked_ref(), "click", move |_| {
            if let Some(c) = doc().get_element_by_id("history-story-content") {
                c.set_inner_html(&html_owned);
            }
        })?;
        tabs.append_child(&tb)?;
    }

    // Tab 2: 11 GIS Archival Maps (with live "Project onto GIS World" & "Fly to GIS Anchor" buttons!)
    {
        let tb = doc().create_element("button")?;
        tb.set_attribute("type", "button")?;
        tb.set_attribute("style", tab_style)?;
        tb.set_text_content(Some(&format!("{} GIS Maps", plates.len())));
        let s = state.clone();
        event(tb.unchecked_ref(), "click", move |_| {
            let live_plates = resolve_archival_plates();
            if let Some(c) = doc().get_element_by_id("history-story-content") {
                c.set_inner_html("");
                if live_plates.is_empty() {
                    if let Ok(empty) = doc().create_element("p") {
                        let _ = empty.set_attribute("style", "padding:12px;border-radius:10px;background:rgba(255,255,255,0.05);color:#cbd5e1;font-size:12px;");
                        empty.set_text_content(Some("No archival GIS plates mounted yet. Load the Australian History 1834 cartridge (.q42.yaml) to inspect plates."));
                        let _ = c.append_child(&empty);
                    }
                }
                for plate in live_plates {
                    if let Ok(fig) = doc().create_element("figure") {
                        let _ = fig.set_attribute("style", "margin:0 0 12px;padding:9px;border-radius:10px;background:rgba(255,255,255,0.05);border:1px solid rgba(255,255,255,0.12);");
                        if let Ok(img) = doc().create_element("img") {
                            let _ = img.set_attribute("crossorigin", "anonymous");
                            let _ = img.set_attribute("src", &plate.url);
                            let _ = img.set_attribute("alt", &plate.title);
                            let _ = img.set_attribute("loading", "lazy");
                            let _ = img.set_attribute(
                                "style",
                                "width:100%;max-height:165px;object-fit:cover;border-radius:6px;border:1px solid rgba(255,255,255,0.16);display:block;",
                            );
                            let orig_url = plate.url.clone();
                            let alt_url = plate.url.replace(
                                "/beyond_the_limits_lhotsky_mcfarlane/",
                                "/exhibit-01-beyond-the-limits/",
                            );
                            let svg_fallback = build_plate_fallback_svg_uri(&plate);
                            let img_err_ref = img.clone();
                            let _ = event(img.unchecked_ref(), "error", move |_| {
                                let step = img_err_ref
                                    .get_attribute("data-fallback-step")
                                    .unwrap_or_default();
                                if step.is_empty() && alt_url != orig_url {
                                    let _ = img_err_ref.set_attribute("data-fallback-step", "1");
                                    let _ = img_err_ref.set_attribute("src", &alt_url);
                                } else if step != "2" {
                                    let _ = img_err_ref.set_attribute("data-fallback-step", "2");
                                    let _ = img_err_ref.remove_attribute("crossorigin");
                                    let _ = img_err_ref.set_attribute("src", &svg_fallback);
                                }
                            });
                            let _ = fig.append_child(&img);
                        }
                        if let Ok(cap) = doc().create_element("figcaption") {
                            let _ = cap.set_attribute("style", "margin-top:6px;");
                            cap.set_inner_html(&format!(
                                "<strong style=\"color:#f3d285;font-size:12px;\">{}</strong>\
                                 <div style=\"font-size:10.5px;color:#8be9d3;font-family:ui-monospace,monospace;\">{}</div>\
                                 <div style=\"font-size:11px;opacity:0.75;\">{}</div>\
                                 <div style=\"font-size:11.5px;margin-top:3px;opacity:0.9;\">{}</div>",
                                escape_html(&plate.title),
                                escape_html(&plate.gis_bounds),
                                escape_html(&plate.source),
                                escape_html(&plate.note),
                            ));
                            let _ = fig.append_child(&cap);
                        }
                        if let Ok(actions) = doc().create_element("div") {
                            let _ = actions.set_attribute("style", "display:flex;gap:6px;margin-top:7px;");
                            if let Ok(b_route) = doc().create_element("button") {
                                let _ = b_route.set_attribute("type", "button");
                                let _ = b_route.set_attribute("style", "cursor:pointer;flex:1;border:1px solid rgba(243,210,133,0.55);border-radius:8px;padding:4px 8px;background:rgba(243,210,133,0.16);color:#f9e4a8;font:700 11px/1.1 system-ui,sans-serif;");
                                b_route.set_text_content(Some("Follow Route on 3D Terrain"));
                                let s2 = s.clone();
                                let p_title = plate.title.clone();
                                let p_gis = plate.gis_bounds.clone();
                                let yr = plate.year;
                                let xyz = plate.target_xyz;
                                let _ = event(b_route.unchecked_ref(), "click", move |_| {
                                    focus_gis_route_on_terrain(&s2, &p_title, &p_gis, yr, xyz);
                                });
                                let _ = actions.append_child(&b_route);
                            }
                            let _ = fig.append_child(&actions);
                        }
                        let _ = c.append_child(&fig);
                    }
                }
            }
        })?;
        tabs.append_child(&tb)?;
    }

    // Tab 3: Claims & Provenance
    {
        let tb = doc().create_element("button")?;
        tb.set_attribute("type", "button")?;
        tb.set_attribute("style", tab_style)?;
        tb.set_text_content(Some("Claims & Sources"));
        let html_owned = claims_html;
        event(tb.unchecked_ref(), "click", move |_| {
            if let Some(c) = doc().get_element_by_id("history-story-content") {
                c.set_inner_html(&html_owned);
            }
        })?;
        tabs.append_child(&tb)?;
    }

    // Tab 4: Cast & Investigations
    {
        let tb = doc().create_element("button")?;
        tb.set_attribute("type", "button")?;
        tb.set_attribute("style", tab_style)?;
        tb.set_text_content(Some("Cast & Research"));
        let html_owned = cast_html;
        event(tb.unchecked_ref(), "click", move |_| {
            if let Some(c) = doc().get_element_by_id("history-story-content") {
                c.set_inner_html(&html_owned);
            }
        })?;
        tabs.append_child(&tb)?;
    }

    // Tab 5: Regional 12-Tile Copernicus DEM & WGS84 Expedition Map (P3-3)
    {
        let tb = doc().create_element("button")?;
        tb.set_attribute("type", "button")?;
        tb.set_attribute("style", tab_style)?;
        tb.set_text_content(Some("12-Tile GIS"));
        let s = state.clone();
        event(tb.unchecked_ref(), "click", move |_| {
            if let Some(c) = doc().get_element_by_id("history-story-content") {
                c.set_inner_html(
                    "<div style=\"margin-bottom:10px;padding:9px 11px;border-radius:10px;background:rgba(255,255,255,0.05);border:1px solid rgba(104,216,192,0.35);\">\
                     <div style=\"font-size:11px;color:#8be9d3;font-weight:700;\">12-TILE COPERNICUS GLO-30 DEM · SE AUSTRALIA (WGS84 35°S–39°S, 147°E–151°E)</div>\
                     <svg viewBox=\"0 0 360 220\" style=\"width:100%;height:auto;margin-top:8px;border-radius:8px;background:#0b171b;border:1px solid rgba(255,255,255,0.14);\" xmlns=\"http://www.w3.org/2000/svg\">\
                       <g stroke=\"rgba(255,255,255,0.09)\" stroke-width=\"0.7\">\
                         <line x1=\"90\" y1=\"0\" x2=\"90\" y2=\"220\"/><line x1=\"180\" y1=\"0\" x2=\"180\" y2=\"220\"/><line x1=\"270\" y1=\"0\" x2=\"270\" y2=\"220\"/>\
                         <line x1=\"0\" y1=\"55\" x2=\"360\" y2=\"55\"/><line x1=\"0\" y1=\"110\" x2=\"360\" y2=\"110\"/><line x1=\"0\" y1=\"165\" x2=\"360\" y2=\"165\"/>\
                       </g>\
                       <text x=\"6\" y=\"14\" fill=\"#8ba3a8\" font-size=\"8\">147°E</text><text x=\"184\" y=\"14\" fill=\"#8ba3a8\" font-size=\"8\">149°E</text><text x=\"328\" y=\"14\" fill=\"#8ba3a8\" font-size=\"8\">151°E</text>\
                       <text x=\"6\" y=\"52\" fill=\"#8ba3a8\" font-size=\"8\">36°S</text><text x=\"6\" y=\"162\" fill=\"#8ba3a8\" font-size=\"8\">37°S</text>\
                       <path d=\"M 192 22 L 191 84 L 165 112 L 114 108 L 166 154\" fill=\"none\" stroke=\"#f3c668\" stroke-width=\"2.2\" stroke-dasharray=\"5 3\"/>\
                       <path d=\"M 166 154 L 122 146 L 64 134\" fill=\"none\" stroke=\"#e4874b\" stroke-width=\"2.0\" stroke-dasharray=\"4 2\"/>\
                       <path d=\"M 114 108 L 174 164 L 262 168\" fill=\"none\" stroke=\"#98c97a\" stroke-width=\"1.8\" stroke-dasharray=\"3 2\"/>\
                       <line x1=\"112\" y1=\"138\" x2=\"270\" y2=\"198\" stroke=\"rgba(255,110,110,0.65)\" stroke-width=\"1.2\" stroke-dasharray=\"2 3\"/>\
                       <circle cx=\"192\" cy=\"22\" r=\"3.5\" fill=\"#f3d285\"/><text x=\"199\" y=\"25\" fill=\"#f9e4a8\" font-size=\"8.5\">Limestone / Kembery (-35.28°)</text>\
                       <circle cx=\"191\" cy=\"84\" r=\"3.5\" fill=\"#f3d285\"/><text x=\"198\" y=\"87\" fill=\"#f9e4a8\" font-size=\"8.5\">Cooma / Kuma (-36.24°)</text>\
                       <circle cx=\"114\" cy=\"108\" r=\"4\" fill=\"#68d8c0\"/><text x=\"16\" y=\"104\" fill=\"#c7f5eb\" font-size=\"8.5\">Mt Kosciuszko / William IV</text>\
                       <circle cx=\"166\" cy=\"154\" r=\"4\" fill=\"#f48c42\"/><text x=\"172\" y=\"152\" fill=\"#f7b37e\" font-size=\"8.5\">Kariwon (-36.98°)</text>\
                       <circle cx=\"64\" cy=\"134\" r=\"4\" fill=\"#e4874b\"/><text x=\"12\" y=\"148\" fill=\"#f6d186\" font-size=\"8.5\">Lake Omeo (-36.76°)</text>\
                       <circle cx=\"262\" cy=\"168\" r=\"4\" fill=\"#98c97a\"/><text x=\"268\" y=\"171\" fill=\"#d2f5b8\" font-size=\"8.5\">Bilgalera / Twofold Bay</text>\
                     </svg>\
                     <div style=\"font-size:11px;margin-top:6px;opacity:0.86;\">Gold: Lhotsky 1834 · Terracotta: McFarlane 1836 / Strzelecki 1840 · Green: Bundian Way · Red: 1850 NSW–Vic Border.</div></div>",
                );
                for &(label, yr, xyz) in &[
                    ("Fly to Mt William IV / Alps (1834)", 1834i64, [-52.0f32, 24.0, -45.0]),
                    ("Fly to Kariwon Camp & Lhotsky Cart (1834)", 1834i64, [21.0f32, 4.4, 17.0]),
                    ("Fly to McFarlane's Omeo Station (1836)", 1836i64, [-24.0f32, 4.8, 15.0]),
                    ("Fly to Bilgalera / Twofold Bay (1842)", 1842i64, [56.0f32, 4.6, 40.0]),
                    ("Fly to Omeo Log Gaol (1858)", 1858i64, [-33.0f32, 5.2, 11.0]),
                ] {
                    if let Ok(b) = doc().create_element("button") {
                        let _ = b.set_attribute("type", "button");
                        let _ = b.set_attribute("style", "cursor:pointer;display:block;width:100%;margin-bottom:6px;text-align:left;border:1px solid rgba(104,216,192,0.42);border-radius:8px;padding:6px 10px;background:rgba(104,216,192,0.10);color:#c7f5eb;font:600 11.5px/1.2 system-ui,sans-serif;");
                        b.set_text_content(Some(label));
                        let s2 = s.clone();
                        let _ = event(b.unchecked_ref(), "click", move |_| {
                            apply_time_band_to_world(&s2, TimeScale::Years, yr, yr);
                            fly_camera_to(&s2, xyz, 0.60, 0.25, 32.0);
                            if let Some(d) = doc().get_element_by_id("history-story-drawer") {
                                let _ = d.set_attribute("hidden", "");
                            }
                        });
                        let _ = c.append_child(&b);
                    }
                }
            }
        })?;
        tabs.append_child(&tb)?;
    }

    drawer.append_child(&tabs)?;
    drawer.append_child(&content)?;
    body.append_child(&drawer)?;

    // Attach Story/GIS Maps toggle button into #st-nav-right-wrap right before the minimize button
    if let Some(rw) = doc().get_element_by_id("st-nav-right-wrap") {
        let btn = doc().create_element("button")?;
        btn.set_id("history-story-toggle");
        btn.set_attribute("type", "button")?;
        btn.set_attribute(
            "style",
            "cursor:pointer;white-space:nowrap;border:1px solid rgba(243,210,133,0.65);border-radius:999px;padding:3px 8px;background:rgba(243,210,133,0.18);color:#f9e4a8;font:700 10.5px/1.1 system-ui,sans-serif;",
        )?;
        btn.set_text_content(Some(&format!("Story, {} GIS Maps & Sources", plates.len())));
        event(btn.unchecked_ref(), "click", move |_| {
            if let Some(d) = doc().get_element_by_id("history-story-drawer") {
                if d.has_attribute("hidden") {
                    let _ = d.remove_attribute("hidden");
                } else {
                    let _ = d.set_attribute("hidden", "");
                }
            }
        })?;
        if let Some(min_b) = doc().get_element_by_id("st-nav-minimize") {
            let _ = rw.insert_before(&btn, Some(&min_b));
        } else {
            let _ = rw.append_child(&btn);
        }
    }
    Ok(())
}
