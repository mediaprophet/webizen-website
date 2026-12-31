//! Mode-adaptive corner schematic mini-map (`#native-minimap`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::drawers::set_atlas_drawer_open;
use super::state::button;

pub(super) fn install_corner_minimap() -> Result<(), JsValue> {
    let card = element("native-minimap", "aside")?;
    card.set_attribute("aria-label", "Mode-adaptive corner mini-map")?;
    card.set_attribute("data-minimap-mode", "walk")?;
    card.set_attribute(
        "style",
        "position:fixed;right:16px;top:102px;z-index:30;width:152px;padding:8px;\
         border-radius:14px;background:rgba(12,18,22,0.82);backdrop-filter:blur(12px);\
         -webkit-backdrop-filter:blur(12px);border:1px solid rgba(180,220,210,0.22);\
         box-shadow:0 8px 24px rgba(0,0,0,0.42);color:#e8f1ee;\
         font-family:system-ui,-apple-system,sans-serif;font-size:11px;line-height:1.3;",
    )?;
    card.set_text_content(None);

    let head = doc().create_element("div")?;
    head.set_attribute(
        "style",
        "display:flex;align-items:center;justify-content:space-between;gap:6px;",
    )?;
    let title = doc().create_element("strong")?;
    title.set_id("native-minimap-title");
    title.set_attribute(
        "style",
        "font-size:10.5px;letter-spacing:0.06em;text-transform:uppercase;color:#9ed8c7;",
    )?;
    title.set_text_content(Some("WALK · TOPO"));
    head.append_child(&title)?;

    let toggle = button(&head, "−")?;
    toggle.set_id("native-minimap-collapse");
    toggle.set_attribute("aria-expanded", "true")?;
    toggle.set_attribute("aria-controls", "native-minimap-body")?;
    toggle.set_attribute("title", "Collapse or expand corner mini-map")?;
    toggle.set_attribute(
        "style",
        "width:20px;height:20px;padding:0;border-radius:6px;\
         border:1px solid rgba(180,220,210,0.28);background:rgba(255,255,255,0.06);\
         color:#d8ece6;font-size:12px;line-height:1;cursor:pointer;",
    )?;
    card.append_child(&head)?;

    let body = doc().create_element("div")?;
    body.set_id("native-minimap-body");
    body.set_attribute(
        "style",
        "margin-top:6px;display:flex;flex-direction:column;gap:6px;align-items:center;",
    )?;

    let svg_wrap = doc().create_element("div")?;
    svg_wrap.set_attribute(
        "style",
        "width:128px;height:128px;border-radius:10px;overflow:hidden;\
         border:1px solid rgba(158,216,199,0.22);background:rgba(8,14,18,0.9);",
    )?;
    let is_hist_epoch = super::super::instances::historical_epoch_year().is_some();
    let walk_labels = if is_hist_epoch {
        concat!(
            r##"<path d="M 106 24 Q 88 46, 74 64 T 58 58 Q 42 42, 24 26" fill="none" stroke="#f3c668" stroke-width="1.6" stroke-dasharray="3 2" stroke-linecap="round"/>"##,
            r##"<path d="M 74 64 Q 56 64, 44 62 T 18 82" fill="none" stroke="#e4874b" stroke-width="1.4" stroke-dasharray="2 2" stroke-linecap="round"/>"##,
            r##"<path d="M 74 64 Q 90 76, 108 94" fill="none" stroke="#98c97a" stroke-width="1.2" stroke-dasharray="2 2" stroke-linecap="round"/>"##,
            r##"<text x="24" y="22" text-anchor="middle" fill="#f3c668" font-size="4.8" font-weight="700">MT WILLIAM</text>"##,
            r##"<text x="44.5" y="35" text-anchor="middle" fill="#f6d186" font-size="5.6" font-weight="700" letter-spacing="0.4">OMEO</text>"##,
            r##"<polygon points="31,61 36,69 26,69" fill="rgba(244,132,64,0.45)" stroke="#f48c42" stroke-width="1.1"/>"##,
            r##"<text x="31" y="76" text-anchor="middle" fill="#f7b37e" font-size="5.5" font-weight="700" letter-spacing="0.3">KARIWON</text>"##,
            r##"<text x="72" y="92" text-anchor="middle" fill="#cfd99a" font-size="5.6" font-weight="600" letter-spacing="0.4">SNOWY RIVER</text>"##,
        )
    } else {
        concat!(
            r##"<text x="44.5" y="35" text-anchor="middle" fill="#f6d186" font-size="6" font-weight="700" letter-spacing="0.4">CAMPER</text>"##,
            r##"<polygon points="31,61 36,69 26,69" fill="rgba(244,132,64,0.45)" stroke="#f48c42" stroke-width="1.1"/>"##,
            r##"<text x="31" y="76" text-anchor="middle" fill="#f7b37e" font-size="5.8" font-weight="700" letter-spacing="0.3">TENT</text>"##,
            r##"<text x="72" y="92" text-anchor="middle" fill="#cfd99a" font-size="6" font-weight="600" letter-spacing="0.4">COTTER CAMP</text>"##,
        )
    };
    let minimap_svg = format!(
        concat!(
            r##"<svg viewBox="0 0 128 128" width="128" height="128" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="Mode-adaptive schematic mini-map: Walk Topo, Drive Sat-Nav, Fly VFR, or Orbit Space">"##,
            r##"<defs>"##,
            r##"<radialGradient id="mm-walk-bg" cx="50%" cy="50%" r="58%"><stop offset="0%" stop-color="#2c331f" stop-opacity="0.96"/><stop offset="100%" stop-color="#141910" stop-opacity="0.98"/></radialGradient>"##,
            r##"<linearGradient id="mm-drive-cone-grad" x1="0%" y1="100%" x2="0%" y2="0%"><stop offset="0%" stop-color="#39d5ff" stop-opacity="0.46"/><stop offset="100%" stop-color="#39d5ff" stop-opacity="0.0"/></linearGradient>"##,
            r##"<radialGradient id="mm-orbit-bg" cx="42%" cy="58%" r="65%"><stop offset="0%" stop-color="#101533" stop-opacity="1"/><stop offset="100%" stop-color="#050611" stop-opacity="1"/></radialGradient>"##,
            r##"<radialGradient id="mm-earth-grad" cx="35%" cy="35%" r="65%"><stop offset="0%" stop-color="#58b9ff"/><stop offset="60%" stop-color="#2168b5"/><stop offset="100%" stop-color="#0d2547"/></radialGradient>"##,
            r##"</defs>"##,
            r##"<g id="mm-layer-walk" class="mm-layer">"##,
            r##"<rect width="128" height="128" fill="url(#mm-walk-bg)"/>"##,
            r##"<ellipse cx="58" cy="64" rx="52" ry="44" fill="none" stroke="rgba(196,208,134,0.16)" stroke-width="0.9" stroke-dasharray="4 3"/>"##,
            r##"<ellipse cx="56" cy="64" rx="39" ry="32" fill="none" stroke="rgba(196,208,134,0.24)" stroke-width="1"/>"##,
            r##"<ellipse cx="54" cy="62" rx="24" ry="19" fill="rgba(132,148,86,0.18)" stroke="rgba(210,222,150,0.34)" stroke-width="1"/>"##,
            r##"<path d="M 8 110 Q 34 95, 56 75 T 96 42 Q 110 31, 122 18" fill="none" stroke="rgba(56,178,214,0.26)" stroke-width="9" stroke-linecap="round"/>"##,
            r##"<path d="M 8 110 Q 34 95, 56 75 T 96 42 Q 110 31, 122 18" fill="none" stroke="#4cc9e6" stroke-width="2.8" stroke-linecap="round"/>"##,
            r##"<ellipse cx="86" cy="54" rx="9" ry="4.5" transform="rotate(-28 86 54)" fill="rgba(76,201,230,0.42)" stroke="#7ce0f5" stroke-width="0.8"/>"##,
            r##"<rect x="38" y="39" width="13" height="8" rx="2" fill="rgba(245,186,88,0.28)" stroke="#f5ba58" stroke-width="1.1"/>"##,
            r##"<circle cx="44.5" cy="43" r="1.8" fill="#f7c86a"/>"##,
            "{}",
            r##"<text x="64" y="11" text-anchor="middle" fill="#cfd990" font-size="7.2" font-weight="700">N</text>"##,
            r##"</g>"##,
        ),
        walk_labels
    );
    svg_wrap.set_inner_html(&format!("{}{}", minimap_svg, concat!(
        // Layer 2: DRIVE · SAT-NAV (dark road-map, Cotter loop road curve, active route line)
        r##"<g id="mm-layer-drive" class="mm-layer" style="display:none">"##,
        r##"<rect width="128" height="128" fill="#0b1118"/>"##,
        r##"<path d="M 0 32 H 128 M 0 64 H 128 M 0 96 H 128 M 32 0 V 128 M 64 0 V 128 M 96 0 V 128" stroke="rgba(120,164,204,0.08)" stroke-width="0.8"/>"##,
        r##"<path d="M 10 112 Q 36 96, 56 76 T 102 44" fill="none" stroke="rgba(48,144,186,0.34)" stroke-width="3" stroke-linecap="round"/>"##,
        r##"<path d="M 16 120 C 16 86, 26 42, 56 26 C 84 12, 112 28, 108 60 C 104 90, 74 108, 48 102 C 30 98, 22 86, 26 70" fill="none" stroke="#2c3d4f" stroke-width="8.5" stroke-linecap="round"/>"##,
        r##"<path d="M 16 120 C 16 86, 26 42, 56 26 C 84 12, 112 28, 108 60 C 104 90, 74 108, 48 102 C 30 98, 22 86, 26 70" fill="none" stroke="#18232e" stroke-width="5.6" stroke-linecap="round"/>"##,
        r##"<path d="M 16 120 C 16 86, 26 42, 56 26 C 84 12, 112 28, 108 60 C 104 90, 74 108, 48 102" fill="none" stroke="rgba(218,236,250,0.32)" stroke-width="0.9" stroke-dasharray="3 3"/>"##,
        r##"<path d="M 48 102 C 74 108, 104 90, 108 60 C 110 42, 102 28, 86 24" fill="none" stroke="rgba(57,213,255,0.28)" stroke-width="6" stroke-linecap="round"/>"##,
        r##"<path d="M 48 102 C 74 108, 104 90, 108 60 C 110 42, 102 28, 86 24" fill="none" stroke="#39d5ff" stroke-width="2.4" stroke-linecap="round"/>"##,
        r##"<circle cx="86" cy="24" r="3.4" fill="#ffb84d" stroke="#08141c" stroke-width="1"/>"##,
        r##"<text x="86" y="16" text-anchor="middle" fill="#ffd28a" font-size="6" font-weight="700" letter-spacing="0.4">COTTER LOOP</text>"##,
        r##"<text x="12" y="12" fill="#6ad4ff" font-size="6.5" font-weight="700">N</text>"##,
        r##"<text x="118" y="121" text-anchor="end" fill="rgba(164,218,244,0.78)" font-size="5.8" font-family="ui-monospace,monospace">WGS84</text>"##,
        r##"</g>"##,
        // Layer 3: FLY · VFR (aviation VFR chart, compass cardinal ticks N/E/S/W, 100m/500m range rings)
        r##"<g id="mm-layer-fly" class="mm-layer" style="display:none">"##,
        r##"<rect width="128" height="128" fill="#071419"/>"##,
        r##"<line x1="64" y1="16" x2="64" y2="112" stroke="rgba(141,245,158,0.14)" stroke-width="0.8"/>"##,
        r##"<line x1="16" y1="64" x2="112" y2="64" stroke="rgba(141,245,158,0.14)" stroke-width="0.8"/>"##,
        r##"<circle cx="64" cy="64" r="52" fill="none" stroke="rgba(141,245,158,0.36)" stroke-width="1"/>"##,
        r##"<circle cx="64" cy="64" r="40" fill="none" stroke="rgba(141,245,158,0.28)" stroke-width="0.9" stroke-dasharray="3 3"/>"##,
        r##"<circle cx="64" cy="64" r="20" fill="none" stroke="rgba(141,245,158,0.36)" stroke-width="0.9" stroke-dasharray="2 2"/>"##,
        r##"<path d="M 64 12 V 16 M 64 112 V 116 M 12 64 H 16 M 112 64 H 116 M 90 19 L 88 23 M 109 38 L 105 40 M 109 90 L 105 88 M 90 109 L 88 105 M 38 109 L 40 105 M 19 90 L 23 88 M 19 38 L 23 40 M 38 19 L 40 23" stroke="rgba(141,245,158,0.58)" stroke-width="1"/>"##,
        r##"<text x="64" y="10" text-anchor="middle" fill="#9effb0" font-size="7.2" font-weight="700">N</text>"##,
        r##"<text x="121" y="66.5" text-anchor="middle" fill="#8df59e" font-size="6.8" font-weight="700">E</text>"##,
        r##"<text x="64" y="124" text-anchor="middle" fill="#8df59e" font-size="6.8" font-weight="700">S</text>"##,
        r##"<text x="7" y="66.5" text-anchor="middle" fill="#8df59e" font-size="6.8" font-weight="700">W</text>"##,
        r##"<text x="84" y="54" fill="rgba(164,248,180,0.8)" font-size="5.5" font-family="ui-monospace,monospace">100m</text>"##,
        r##"<text x="95" y="34" fill="rgba(164,248,180,0.72)" font-size="5.5" font-family="ui-monospace,monospace">500m</text>"##,
        r##"</g>"##,
        // Layer 4: ORBIT · SPACE (deep-space orbital reticle, Earth-Moon trajectory arc, celestial coordinates)
        r##"<g id="mm-layer-orbit" class="mm-layer" style="display:none">"##,
        r##"<rect width="128" height="128" fill="url(#mm-orbit-bg)"/>"##,
        r##"<circle cx="16" cy="22" r="0.9" fill="#d8e2ff" opacity="0.7"/><circle cx="34" cy="14" r="0.7" fill="#ffffff" opacity="0.55"/><circle cx="84" cy="18" r="0.8" fill="#c6d4ff" opacity="0.65"/><circle cx="112" cy="54" r="0.9" fill="#ffffff" opacity="0.6"/><circle cx="106" cy="96" r="0.8" fill="#b8c4ff" opacity="0.65"/><circle cx="22" cy="102" r="0.7" fill="#ffffff" opacity="0.5"/><circle cx="72" cy="110" r="0.9" fill="#d2dbff" opacity="0.55"/>"##,
        r##"<circle cx="64" cy="64" r="46" fill="none" stroke="rgba(164,174,255,0.22)" stroke-width="0.9"/>"##,
        r##"<circle cx="64" cy="64" r="26" fill="none" stroke="rgba(164,174,255,0.18)" stroke-width="0.8" stroke-dasharray="2 3"/>"##,
        r##"<path d="M 64 14 V 22 M 64 106 V 114 M 14 64 H 22 M 106 64 H 114" stroke="rgba(182,190,255,0.44)" stroke-width="1"/>"##,
        r##"<path d="M 46 76 Q 66 30, 96 36" fill="none" stroke="#9aa8ff" stroke-width="1.3" stroke-dasharray="3 2.5"/>"##,
        r##"<circle cx="46" cy="76" r="12.5" fill="none" stroke="rgba(96,196,255,0.34)" stroke-width="1.4"/>"##,
        r##"<circle cx="46" cy="76" r="10.2" fill="url(#mm-earth-grad)"/>"##,
        r##"<text x="46" y="96" text-anchor="middle" fill="#9cd2ff" font-size="5.8" font-weight="700" letter-spacing="0.4">EARTH</text>"##,
        r##"<circle cx="96" cy="36" r="4.4" fill="#d8e0ec" stroke="#8a96b2" stroke-width="0.8"/>"##,
        r##"<text x="96" y="28" text-anchor="middle" fill="#dce4f2" font-size="5.8" font-weight="700" letter-spacing="0.4">MOON</text>"##,
        r##"<text x="8" y="12" fill="#b8beff" font-size="5.8" font-family="ui-monospace,monospace">ICRF · E-M ARC</text>"##,
        r##"<text id="native-minimap-celestial" x="64" y="122" text-anchor="middle" fill="#cdd4ff" font-size="5.6" font-family="ui-monospace,monospace">RA 00h00m · Dec +00.0°</text>"##,
        r##"</g>"##,
        // Live heading & mode-adaptive craft/walker arrow
        r##"<g id="native-minimap-arrow" transform="translate(64,64) rotate(0)">"##,
        r##"<path id="mm-drive-cone" class="mm-arrow-mode" d="M 0,0 L -13,-28 A 30,30 0 0,1 13,-28 Z" fill="url(#mm-drive-cone-grad)"/>"##,
        r##"<g id="mm-fly-vector" class="mm-arrow-mode">"##,
        r##"<line x1="0" y1="0" x2="0" y2="-44" stroke="#8df59e" stroke-width="1.3" stroke-dasharray="3 2"/>"##,
        r##"<polygon points="0,-10 6,6 0,2.5 -6,6" fill="#8df59e" stroke="#061412" stroke-width="1"/>"##,
        r##"<circle cx="0" cy="0" r="1.6" fill="#ffffff"/>"##,
        r##"</g>"##,
        r##"<g id="mm-orbit-craft" class="mm-arrow-mode">"##,
        r##"<circle cx="0" cy="0" r="6.5" fill="none" stroke="#c8ceff" stroke-width="1"/>"##,
        r##"<polygon points="0,-9 3.6,0 0,3.6 -3.6,0" fill="#e6eaff" stroke="#080a1c" stroke-width="0.9"/>"##,
        r##"</g>"##,
        r##"<g id="mm-base-chevron" class="mm-arrow-mode">"##,
        r##"<polygon points="0,-9 5.5,6 0,2.6 -5.5,6" fill="#6fffe0" stroke="#081418" stroke-width="1"/>"##,
        r##"<circle cx="0" cy="0" r="1.8" fill="#ffffff"/>"##,
        r##"</g>"##,
        r##"</g></svg>"##,
    )));
    body.append_child(&svg_wrap)?;

    let expand_btn = doc().create_element("button")?;
    expand_btn.set_attribute("type", "button")?;
    expand_btn.set_id("native-minimap-expand");
    expand_btn.set_attribute("aria-controls", "native-atlas-drawer")?;
    expand_btn.set_attribute(
        "aria-label",
        "Open In-World 3D Atlas and 150-Zone Coordinate Navigator",
    )?;
    expand_btn.set_attribute(
        "style",
        "display:block;width:100%;box-sizing:border-box;text-align:center;\
         padding:4px 6px;border-radius:8px;cursor:pointer;\
         background:rgba(94,196,170,0.16);border:1px solid rgba(132,220,196,0.34);\
         color:#d8fff2;font-size:10.5px;font-weight:600;",
    )?;
    expand_btn.set_text_content(Some("Expand 150-Zone Map →"));
    event(expand_btn.unchecked_ref(), "click", move |_| {
        set_atlas_drawer_open(true);
    })?;
    body.append_child(&expand_btn)?;
    card.append_child(&body)?;

    event(toggle.unchecked_ref(), "click", move |_| {
        let d = doc();
        if let Some(b) = d.get_element_by_id("native-minimap-body") {
            let currently_hidden = b.has_attribute("hidden");
            if currently_hidden {
                let _ = b.remove_attribute("hidden");
            } else {
                let _ = b.set_attribute("hidden", "");
            }
            if let Some(btn) = d.get_element_by_id("native-minimap-collapse") {
                btn.set_text_content(Some(if currently_hidden { "−" } else { "+" }));
                let _ = btn.set_attribute(
                    "aria-expanded",
                    if currently_hidden { "true" } else { "false" },
                );
            }
        }
    })?;

    Ok(())
}
