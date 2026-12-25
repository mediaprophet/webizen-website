//! Compass scale pill installation and injected v0.0.3.4+r7 HUD layout stylesheet.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;

pub(super) fn install_compass_scale() -> Result<(), JsValue> {
    let pill = element("native-compass-scale", "aside")?;
    pill.set_attribute("aria-label", "Heading compass, corridor zone, and OCS scale frame")?;
    pill.set_attribute("data-ocs-regime", "LocalEnu")?;
    pill.set_text_content(None);

    let heading = doc().create_element("span")?;
    heading.set_id("native-compass-heading");
    heading.set_class_name("compass-chip");
    heading.set_text_content(Some("N · 000°"));
    pill.append_child(&heading)?;

    let sep1 = doc().create_element("span")?;
    sep1.set_class_name("compass-sep");
    sep1.set_attribute("aria-hidden", "true")?;
    sep1.set_text_content(Some("·"));
    pill.append_child(&sep1)?;

    let zone = doc().create_element("span")?;
    zone.set_id("native-compass-zone");
    zone.set_class_name("compass-chip");
    zone.set_text_content(Some("Field Studio"));
    pill.append_child(&zone)?;

    let sep2 = doc().create_element("span")?;
    sep2.set_class_name("compass-sep");
    sep2.set_attribute("aria-hidden", "true")?;
    sep2.set_text_content(Some("·"));
    pill.append_child(&sep2)?;

    let ocs = doc().create_element("span")?;
    ocs.set_id("native-compass-ocs");
    ocs.set_class_name("compass-chip compass-ocs");
    ocs.set_text_content(Some("5 m"));
    pill.append_child(&ocs)?;

    let sep3 = doc().create_element("span")?;
    sep3.set_class_name("compass-sep");
    sep3.set_attribute("aria-hidden", "true")?;
    sep3.set_text_content(Some("·"));
    pill.append_child(&sep3)?;

    let ver = doc().create_element("span")?;
    ver.set_id("native-hud-ver");
    ver.set_class_name("hud-ver");
    ver.set_attribute("title", "Webizen environment version")?;
    ver.set_text_content(Some("v0.0.3.4+r7"));
    pill.append_child(&ver)?;

    install_hud_layout_styles()?;

    Ok(())
}

fn install_hud_layout_styles() -> Result<(), JsValue> {
    const STYLE_ID: &str = "native-v034-hud-layout";
    const CSS: &str = concat!(
        "header nav { gap: 6px; font-size: 12px; flex-wrap: nowrap; }",
        "header nav a { font-size: 12px; white-space: nowrap; }",
        "#native-mode-bar { bottom: 10px !important; max-height: calc(100dvh - 20px); }",
        "#native-mode-bar .native-pill[aria-pressed=\"true\"], #native-mode-bar #native-play-toggle[aria-pressed=\"true\"], #native-play-toggle[aria-pressed=\"true\"] { background: #d2a866; color: #0e1714 !important; border-color: #f5e5ba; font-weight: 700; }",
        "#native-view-toggle[aria-pressed=\"true\"], #native-freelook-toggle[aria-pressed=\"true\"], #native-rhizosphere-toggle[aria-pressed=\"true\"], #native-explore-dock .native-pill[aria-pressed=\"true\"], #native-explore-dock .native-pill[aria-expanded=\"true\"], #webizen-explorer-bar button[aria-pressed=\"true\"], #webizen-explorer-bar button[aria-expanded=\"true\"] { background: #1d4e46; color: #eef6f2 !important; border-color: rgba(158,216,199,0.55); }",
        "#native-world-map-link, #native-world-map-link:hover, #native-world-map-link:visited { text-decoration: none !important; }",
        "#native-vehicle-cluster .veh-gear-box { display: inline-flex; align-items: baseline; gap: 6px !important; }",
        "#native-tour-drawer { top: 108px !important; max-height: calc(100dvh - 178px) !important; }",
        "#star-taxi-hud, .star-taxi-hud { top: 116px !important; left: 16px !important; right: auto !important; width: min(300px, calc(100vw - 32px)) !important; max-width: 300px !important; max-height: calc(100dvh - 280px) !important; overflow-y: auto !important; }",
        "#star-taxi-cam-bar { display: flex; align-items: center; gap: 5px; margin: 4px 0 8px; flex-wrap: wrap; }",
        "#star-taxi-cam-bar .star-taxi-cam-label { font-size: 10px; font-weight: 700; letter-spacing: 0.08em; color: #b8f0d4; margin-right: 2px; }",
        "#star-taxi-cam-bar .star-taxi-cam-btn { min-height: 24px; padding: 3px 8px; font-size: 10.5px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.28); background: rgba(16, 44, 36, 0.86); color: #eef6f2; cursor: pointer; }",
        "#star-taxi-cam-bar .star-taxi-cam-btn:hover { border-color: rgba(223, 192, 119, 0.6); color: #fff6dc; }",
        "#star-taxi-cam-bar .star-taxi-cam-btn[aria-pressed=\"true\"] { background: #d2a866; color: #0e1714 !important; border-color: #f5e5ba; font-weight: 700; }",
        "#native-fly-controls { right: 16px !important; left: auto !important; bottom: 336px !important; }",
        "#native-radial-orb { width: 280px; height: 280px; position: fixed; z-index: 950; pointer-events: none; transform: translate(-50%, -50%) scale(0.92); opacity: 0; transition: opacity 140ms ease, transform 160ms cubic-bezier(0.22, 1, 0.36, 1); }",
        "#native-radial-orb[data-open=\"true\"] { opacity: 1; transform: translate(-50%, -50%) scale(1); }",
        "#native-radial-orb[hidden], html.clean-view #native-radial-orb { display: none !important; }",
        "#native-radial-orb .radial-orb-ring { position: absolute; left: 50%; top: 50%; width: 214px; height: 214px; transform: translate(-50%, -50%); border-radius: 50%; border: 1px solid rgba(223, 192, 119, 0.30); background: radial-gradient(circle, rgba(16, 46, 38, 0.34) 0%, rgba(9, 26, 21, 0.12) 62%, transparent 74%); box-shadow: 0 0 36px rgba(223, 192, 119, 0.16), inset 0 0 24px rgba(140, 229, 190, 0.08); pointer-events: none; }",
        "#native-radial-orb .radial-orb-epistemic-wrap { position: absolute; left: 50%; bottom: calc(50% + 52px); transform: translateX(-50%); display: flex; flex-direction: column; align-items: center; gap: 2px; pointer-events: none; z-index: 3; max-width: 196px; }",
        "#native-radial-orb .radial-orb-epistemic { display: inline-flex; align-items: center; padding: 2px 8px; border-radius: 999px; font-size: 8.5px; font-weight: 800; letter-spacing: 0.09em; text-transform: uppercase; white-space: nowrap; backdrop-filter: blur(12px) saturate(140%); -webkit-backdrop-filter: blur(12px) saturate(140%); box-shadow: 0 4px 14px rgba(2, 10, 8, 0.62); border: 1px solid rgba(110, 231, 183, 0.58); background: rgba(12, 68, 52, 0.90); color: #6ee7b7; }",
        "#native-radial-orb .radial-orb-epistemic[data-epistemic=\"empirical\"] { border-color: rgba(110, 231, 183, 0.62); background: rgba(10, 62, 48, 0.92); color: #7ef2c4; }",
        "#native-radial-orb .radial-orb-epistemic[data-epistemic=\"model-estimate\"] { border-color: rgba(242, 207, 102, 0.64); background: rgba(74, 58, 16, 0.92); color: #f6d97e; }",
        "#native-radial-orb .radial-orb-epistemic[data-epistemic=\"hypothesis\"] { border-color: rgba(125, 211, 252, 0.64); background: rgba(14, 52, 78, 0.92); color: #9be0ff; }",
        "#native-radial-orb .radial-orb-epistemic[data-epistemic=\"counterfactual\"] { border-color: rgba(196, 181, 253, 0.64); background: rgba(48, 28, 86, 0.92); color: #d6cbff; }",
        "#native-radial-orb .radial-orb-epistemic[data-epistemic=\"fictional\"] { border-color: rgba(249, 168, 212, 0.64); background: rgba(84, 22, 54, 0.92); color: #fbbce0; }",
        "#native-radial-orb .radial-orb-ocs { font: 600 8.5px/1.15 var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace); color: rgba(218, 238, 229, 0.88); background: rgba(7, 20, 16, 0.78); padding: 1px 6px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.22); white-space: nowrap; max-width: 192px; overflow: hidden; text-overflow: ellipsis; }",
        "#native-radial-orb .radial-orb-center { position: absolute; left: 50%; top: 50%; width: 96px; height: 96px; font-size: 10.5px; line-height: 1.2; padding: 8px; transform: translate(-50%, -50%); border-radius: 50%; border: 1.5px solid rgba(223, 192, 119, 0.80); background: radial-gradient(circle at 32% 28%, rgba(34, 84, 68, 0.94), rgba(10, 26, 21, 0.96)); box-shadow: 0 8px 28px rgba(2, 10, 8, 0.74), 0 0 22px rgba(223, 192, 119, 0.28); backdrop-filter: blur(16px) saturate(145%); -webkit-backdrop-filter: blur(16px) saturate(145%); color: #fff7df; pointer-events: auto; cursor: pointer; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; text-align: center; transition: transform 120ms ease, border-color 120ms ease, box-shadow 120ms ease; }",
        "#native-radial-orb .radial-orb-center:hover, #native-radial-orb .radial-orb-center:focus-visible { border-color: #f6e3a8; box-shadow: 0 10px 32px rgba(2, 10, 8, 0.82), 0 0 26px rgba(223, 192, 119, 0.44); transform: translate(-50%, -50%) scale(1.05); outline: none; }",
        "#native-radial-orb .radial-orb-title { font-size: 10.5px; font-weight: 700; line-height: 1.2; color: #fff6dc; max-width: 80px; overflow: hidden; text-overflow: ellipsis; display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; word-break: break-word; }",
        "#native-radial-orb .radial-orb-close { font-size: 12px; line-height: 1; color: #dfc077; font-weight: 700; }",
        "#native-radial-orb .radial-orb-pill { position: absolute; transform: translate(-50%, -50%); pointer-events: auto; padding: 6px 11px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.38); background: rgba(11, 30, 24, 0.92); color: #f6f3e8; font-size: 11px; font-weight: 600; white-space: nowrap; cursor: pointer; box-shadow: 0 8px 22px rgba(2, 10, 8, 0.68), 0 0 14px rgba(223, 192, 119, 0.16); backdrop-filter: blur(14px) saturate(140%); -webkit-backdrop-filter: blur(14px) saturate(140%); transition: background-color 120ms ease, border-color 120ms ease, transform 120ms ease, color 120ms ease; }",
        "#native-radial-orb .radial-orb-pill:hover, #native-radial-orb .radial-orb-pill:focus-visible { background: rgba(210, 168, 102, 0.95); color: #0e1714; border-color: #f6e7bd; transform: translate(-50%, -50%) scale(1.06); outline: none; }",
        "#native-world-status, html.drive-mode #native-world-status, #native-hud-toast, #native-status-toast { left: 50% !important; right: auto !important; bottom: 60px !important; transform: translateX(-50%) !important; text-align: center !important; max-width: min(520px, calc(100vw - 440px)) !important; }",
        "#native-mode-bar button:focus:not(:focus-visible), #native-explore-dock button:focus:not(:focus-visible), #webizen-explorer-bar button:focus:not(:focus-visible), #native-fly-controls button:focus:not(:focus-visible), #native-anatomy-drawer button:focus:not(:focus-visible), #native-atlas-drawer button:focus:not(:focus-visible) { outline: none !important; box-shadow: none !important; }",
        "#native-mode-bar button:focus-visible, #native-explore-dock button:focus-visible, #webizen-explorer-bar button:focus-visible, #native-fly-controls button:focus-visible, #native-anatomy-drawer button:focus-visible, #native-atlas-drawer button:focus-visible { outline: 2.5px solid var(--accent-gold, #dfc077) !important; outline-offset: 2px !important; }",
        "#native-anatomy-drawer { position: fixed; top: 108px; right: 16px; left: auto; z-index: 13; width: min(340px, calc(100vw - 32px)); max-height: calc(100dvh - 184px); overflow-y: auto; padding: 14px 16px; border-radius: 16px; background: rgba(10, 26, 21, 0.92); border: 1px solid rgba(182, 222, 196, 0.24); box-shadow: 0 20px 56px rgba(2, 10, 8, 0.72); backdrop-filter: blur(18px) saturate(145%); -webkit-backdrop-filter: blur(18px) saturate(145%); color: #f4f1e6; font-size: 12px; line-height: 1.45; pointer-events: auto; overscroll-behavior: contain; }",
        "#native-anatomy-drawer .anat-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding-bottom: 9px; margin-bottom: 10px; border-bottom: 1px solid rgba(182, 222, 196, 0.18); }",
        "#native-anatomy-drawer .anat-head h2 { margin: 0; font: 700 17px/1.15 var(--font-serif, Georgia, serif); color: #fff7df; }",
        "#native-anatomy-drawer .anat-close { width: 26px; height: 26px; padding: 0; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.28); background: rgba(20, 58, 48, 0.85); color: #f4f1e6; font-size: 12px; line-height: 1; cursor: pointer; }",
        "#native-anatomy-drawer .anat-subject { display: flex; flex-direction: column; gap: 2px; padding: 8px 10px; margin-bottom: 10px; border-radius: 10px; background: rgba(16, 44, 36, 0.82); border: 1px solid rgba(223, 192, 119, 0.34); }",
        "#native-anatomy-drawer .anat-subject small { font-size: 9.5px; letter-spacing: 0.08em; text-transform: uppercase; color: #dfc077; font-weight: 700; }",
        "#native-anatomy-drawer .anat-subject strong { font-size: 12.5px; color: #fff8e6; }",
        "#native-anatomy-drawer .anat-card { padding: 10px 11px; border-radius: 12px; background: rgba(14, 38, 31, 0.78); border: 1px solid rgba(182, 222, 196, 0.18); display: flex; flex-direction: column; gap: 8px; }",
        "#native-anatomy-drawer .anat-card h3 { margin: 0; font-size: 12px; font-weight: 700; color: #f6e7bd; }",
        "#native-anatomy-drawer .anat-custody { margin: 0; padding: 6px 8px; border-radius: 8px; background: rgba(7, 20, 16, 0.82); border-left: 2.5px solid #8ce5be; font: 500 10.5px/1.4 var(--font-mono, monospace); color: #bfe3d3; }",
        "#native-anatomy-drawer .anat-organ-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; }",
        "#native-anatomy-drawer .anat-organ-btn { padding: 6px 8px; border-radius: 9px; border: 1px solid rgba(182, 222, 196, 0.24); background: rgba(20, 56, 46, 0.86); color: #eef5f0; font-size: 11px; font-weight: 600; text-align: left; cursor: pointer; transition: background-color 110ms ease, border-color 110ms ease; }",
        "#native-anatomy-drawer .anat-organ-btn:hover { background: rgba(31, 82, 67, 0.92); border-color: rgba(223, 192, 119, 0.52); }",
        "#native-anatomy-drawer .anat-organ-btn[aria-pressed=\"true\"] { background: #7f382f; color: #fff1e8; border-color: #f0a899; font-weight: 700; }",
        "#native-anatomy-drawer .anat-organ-btn[data-organ=\"whole-body-ecorche\"] { grid-column: 1 / -1; text-align: center; }",
        "#native-anatomy-drawer .anat-status { margin: 0; font-size: 11px; color: #c2d1c4; }",
        "#native-anatomy-drawer .anat-switch-btn { width: 100%; padding: 7px 11px; border-radius: 999px; border: 1px solid rgba(223, 192, 119, 0.55); background: rgba(223, 192, 119, 0.18); color: #fff4d2; font-size: 11.5px; font-weight: 700; cursor: pointer; }",
        "#native-anatomy-drawer .anat-switch-btn:hover { background: #dfc077; color: #10261f; }",
        "html.clean-view #native-anatomy-drawer { display: none !important; }",
        "#native-atlas-drawer { position: fixed; top: 92px; left: 16px; right: 16px; bottom: 66px; z-index: 48; width: auto; max-height: none; display: flex; flex-direction: column; overflow: hidden; padding: 12px 14px; border-radius: 18px; background: rgba(8, 22, 18, 0.95); border: 1px solid rgba(182, 222, 196, 0.32); box-shadow: 0 24px 64px rgba(2, 10, 8, 0.82); backdrop-filter: blur(20px) saturate(150%); -webkit-backdrop-filter: blur(20px) saturate(150%); color: #f4f1e6; font-size: 12px; line-height: 1.4; pointer-events: auto; overscroll-behavior: contain; }",
        "#native-atlas-drawer[hidden] { display: none !important; }",
        "#native-atlas-drawer .atlas-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding-bottom: 8px; margin-bottom: 8px; border-bottom: 1px solid rgba(182, 222, 196, 0.18); flex-shrink: 0; }",
        "#native-atlas-drawer .atlas-title-wrap { display: flex; align-items: center; flex-wrap: wrap; gap: 8px 14px; min-width: 0; }",
        "#native-atlas-drawer .atlas-head h2 { margin: 0; font: 700 16.5px/1.15 var(--font-serif, Georgia, serif); color: #fff7df; white-space: nowrap; }",
        "#native-atlas-drawer .aus-preset-bar { display: flex; flex-wrap: wrap; gap: 4px; }",
        "#native-atlas-drawer .aus-preset-pill { padding: 3px 8px; border-radius: 999px; border: 1px solid rgba(158, 216, 199, 0.28); background: rgba(18, 52, 43, 0.85); color: #dcf4ea; font-size: 10.5px; font-weight: 600; cursor: pointer; }",
        "#native-atlas-drawer .aus-preset-pill:hover { border-color: #dfc077; color: #fff7df; background: rgba(28, 76, 62, 0.95); }",
        "#native-atlas-drawer .atlas-close { width: 28px; height: 28px; padding: 0; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.3); background: rgba(20, 58, 48, 0.88); color: #f4f1e6; font-size: 13px; line-height: 1; cursor: pointer; flex-shrink: 0; }",
        "#native-atlas-drawer .aus-atlas-body { flex: 1; min-height: 0; display: grid; grid-template-columns: 296px minmax(0, 1fr); gap: 12px; }",
        "#native-atlas-drawer .aus-atlas-sidebar { display: flex; flex-direction: column; gap: 6px; min-height: 0; overflow-y: auto; padding-right: 4px; }",
        "#native-atlas-drawer .atlas-section-title { margin: 2px 0 1px; font-size: 10px; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: #dfc077; }",
        "#native-atlas-drawer .aus-base-switcher { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; }",
        "#native-atlas-drawer .aus-base-btn { padding: 5px 6px; border-radius: 8px; border: 1px solid rgba(158, 216, 199, 0.24); background: rgba(14, 38, 32, 0.82); color: #cbe6da; font-size: 11px; font-weight: 600; cursor: pointer; }",
        "#native-atlas-drawer .aus-base-btn.is-active { background: rgba(42, 112, 88, 0.95); border-color: #dfc077; color: #fff9e8; }",
        "#native-atlas-drawer .aus-layers-list { display: flex; flex-direction: column; gap: 3px; padding: 6px 8px; border-radius: 10px; background: rgba(12, 33, 28, 0.72); border: 1px solid rgba(158, 216, 199, 0.16); }",
        "#native-atlas-drawer .aus-layer-toggle { display: flex; align-items: center; gap: 6px; font-size: 11px; color: #e6f4ed; cursor: pointer; user-select: none; }",
        "#native-atlas-drawer .aus-layer-dot { width: 8px; height: 8px; border-radius: 999px; flex-shrink: 0; }",
        "#native-atlas-drawer .aus-era-bar { display: flex; flex-wrap: wrap; gap: 3px; }",
        "#native-atlas-drawer .aus-era-pill { padding: 2px 7px; border-radius: 999px; border: 1px solid rgba(158, 216, 199, 0.22); background: rgba(14, 38, 32, 0.76); color: #bfdacf; font-size: 10px; font-weight: 600; cursor: pointer; }",
        "#native-atlas-drawer .aus-era-pill.is-active { background: rgba(131, 89, 33, 0.9); border-color: #dfc077; color: #fff8e6; }",
        "#native-atlas-drawer .aus-search-input { width: 100%; box-sizing: border-box; padding: 6px 9px; border-radius: 8px; border: 1px solid rgba(158, 216, 199, 0.28); background: rgba(6, 18, 15, 0.86); color: #f5f9f7; font-size: 11.5px; }",
        "#native-atlas-drawer .aus-zone-count { font-size: 10px; color: #9ed8c7; font-weight: 600; }",
        "#native-atlas-drawer .atlas-zone-list { flex: 1; min-height: 110px; overflow-y: auto; display: flex; flex-direction: column; gap: 4px; padding-right: 2px; }",
        "#native-atlas-drawer .atlas-zone-btn { display: flex; flex-direction: column; align-items: flex-start; gap: 1px; width: 100%; padding: 6px 9px; border-radius: 9px; border: 1px solid rgba(158, 216, 199, 0.2); background: rgba(16, 44, 37, 0.82); color: #f4f7f3; text-align: left; cursor: pointer; }",
        "#native-atlas-drawer .atlas-zone-btn:hover, #native-atlas-drawer .atlas-zone-btn.is-selected { background: rgba(28, 78, 63, 0.95); border-color: rgba(223, 192, 119, 0.75); }",
        "#native-atlas-drawer .atlas-zone-title { font-size: 11.5px; font-weight: 700; color: #fff8e6; }",
        "#native-atlas-drawer .atlas-zone-coords { font: 500 10px/1.25 var(--font-mono, monospace); color: #9be6d2; }",
        "#native-atlas-drawer .atlas-ref-links { display: flex; flex-wrap: wrap; gap: 4px; padding-top: 4px; border-top: 1px solid rgba(182, 222, 196, 0.14); }",
        "#native-atlas-drawer .atlas-ref-link { display: inline-flex; align-items: center; padding: 3px 7px; border-radius: 999px; border: 1px solid rgba(182, 222, 196, 0.22); background: rgba(12, 32, 27, 0.72); color: #bfe3d3; font-size: 10px; text-decoration: none; }",
        "#native-atlas-drawer .atlas-ref-link:hover { border-color: rgba(223, 192, 119, 0.55); color: #fff4d2; }",
        "#native-atlas-drawer .aus-map-stage { position: relative; min-width: 0; min-height: 260px; border-radius: 13px; overflow: hidden; border: 1px solid rgba(158, 216, 199, 0.28); background: #0c2233; }",
        "#native-atlas-drawer .aus-map-canvas { width: 100%; height: 100%; display: block; touch-action: none; cursor: grab; }",
        "#native-atlas-drawer .aus-map-canvas:active { cursor: grabbing; }",
        "#native-atlas-drawer .aus-map-controls { position: absolute; top: 10px; right: 10px; display: flex; flex-direction: column; gap: 5px; z-index: 3; }",
        "#native-atlas-drawer .aus-map-controls button { width: 32px; height: 32px; padding: 0; border-radius: 9px; border: 1px solid rgba(182, 222, 196, 0.36); background: rgba(8, 24, 20, 0.9); color: #fff7df; font-size: 16px; font-weight: 700; cursor: pointer; box-shadow: 0 4px 14px rgba(0,0,0,0.45); }",
        "#native-atlas-drawer .aus-map-controls button:hover { border-color: #dfc077; background: rgba(22, 62, 50, 0.96); }",
        "#native-atlas-drawer .aus-map-inspector { position: absolute; left: 10px; bottom: 34px; max-width: min(430px, calc(100% - 20px)); padding: 10px 12px; border-radius: 12px; background: rgba(8, 22, 19, 0.93); border: 1px solid rgba(223, 192, 119, 0.48); box-shadow: 0 10px 28px rgba(0,0,0,0.6); z-index: 3; display: flex; flex-direction: column; gap: 4px; }",
        "#native-atlas-drawer .aus-map-inspector[hidden] { display: none !important; }",
        "#native-atlas-drawer .aus-insp-title { font-size: 13px; color: #fff6dc; }",
        "#native-atlas-drawer .aus-insp-meta { font: 500 10.5px/1.3 var(--font-mono, monospace); color: #9be6d2; }",
        "#native-atlas-drawer .aus-insp-note { margin: 0; font-size: 11px; color: #d8ebe2; line-height: 1.35; }",
        "#native-atlas-drawer .aus-insp-actions { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 3px; }",
        "#native-atlas-drawer .aus-btn-primary { padding: 5px 10px; border-radius: 8px; border: 1px solid #dfc077; background: linear-gradient(180deg, #2d7a5e, #1d5742); color: #fffaf0; font-size: 11px; font-weight: 700; cursor: pointer; }",
        "#native-atlas-drawer .aus-btn-secondary, #native-atlas-drawer .aus-btn-link { padding: 5px 9px; border-radius: 8px; border: 1px solid rgba(158, 216, 199, 0.32); background: rgba(16, 46, 38, 0.9); color: #d8f2e7; font-size: 11px; font-weight: 600; text-decoration: none; cursor: pointer; }",
        "#native-atlas-drawer .aus-map-hudbar { position: absolute; left: 0; right: 0; bottom: 0; padding: 4px 10px; background: rgba(5, 14, 12, 0.86); border-top: 1px solid rgba(158, 216, 199, 0.18); display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 10.5px; color: #cde6dc; z-index: 2; }",
        "#native-atlas-drawer .aus-scale-pill { padding: 1px 8px; border-left: 2px solid #9be6d2; border-right: 2px solid #9be6d2; border-bottom: 2px solid #9be6d2; font: 600 10px/1.1 var(--font-mono, monospace); color: #fff6dc; }",
        "#native-atlas-drawer .aus-map-attrib { font-size: 10px; color: rgba(205, 230, 220, 0.82); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }",
        "@media (max-width: 860px) { #native-atlas-drawer .aus-atlas-body { grid-template-columns: 1fr; grid-template-rows: minmax(200px, 42%) minmax(0, 1fr); } }",
        "html.clean-view #native-atlas-drawer { display: none !important; }",
        "#native-minimap[hidden] { display: none !important; }",
        "#native-minimap .mm-layer, #native-minimap .mm-arrow-mode { display: none; }",
        "#native-minimap[data-minimap-mode=\"walk\"] { border-color: rgba(186,204,128,0.38) !important; background: rgba(18,22,14,0.86) !important; }",
        "#native-minimap[data-minimap-mode=\"walk\"] #native-minimap-title { color: #cfd990 !important; }",
        "#native-minimap[data-minimap-mode=\"walk\"] #mm-layer-walk, #native-minimap[data-minimap-mode=\"walk\"] #mm-base-chevron { display: inline; }",
        "#native-minimap[data-minimap-mode=\"drive\"] { border-color: rgba(88,196,248,0.42) !important; background: rgba(10,16,24,0.88) !important; }",
        "#native-minimap[data-minimap-mode=\"drive\"] #native-minimap-title { color: #6ad4ff !important; }",
        "#native-minimap[data-minimap-mode=\"drive\"] #mm-layer-drive, #native-minimap[data-minimap-mode=\"drive\"] #mm-drive-cone, #native-minimap[data-minimap-mode=\"drive\"] #mm-base-chevron { display: inline; }",
        "#native-minimap[data-minimap-mode=\"fly\"] { border-color: rgba(126,238,154,0.42) !important; background: rgba(8,19,22,0.88) !important; }",
        "#native-minimap[data-minimap-mode=\"fly\"] #native-minimap-title { color: #8ff5a4 !important; }",
        "#native-minimap[data-minimap-mode=\"fly\"] #mm-layer-fly, #native-minimap[data-minimap-mode=\"fly\"] #mm-fly-vector { display: inline; }",
        "#native-minimap[data-minimap-mode=\"orbit\"] { border-color: rgba(164,170,255,0.46) !important; background: rgba(9,10,24,0.90) !important; }",
        "#native-minimap[data-minimap-mode=\"orbit\"] #native-minimap-title { color: #b8beff !important; }",
        "#native-minimap[data-minimap-mode=\"orbit\"] #mm-layer-orbit, #native-minimap[data-minimap-mode=\"orbit\"] #mm-orbit-craft { display: inline; }",
        "input[type=\"range\"] { accent-color: #d2a866; }",
        "@media (min-width: 1181px) {",
        "  #native-explore-dock { left: 14px; padding: 3px; gap: 2px; flex-wrap: nowrap; max-width: calc(62vw - 96px); }",
        "  #native-explore-dock .native-pill { min-height: 28px; padding: 4px 6.5px; font-size: 11px; gap: 4px; }",
        "  #native-compass-scale { left: 64%; transform: translateX(-50%); min-height: 34px; padding: 5px 10px; gap: 6px; font-size: 11px; max-width: min(260px, 21vw); }",
        "  #webizen-explorer-bar { right: 14px; padding: 3px; gap: 2px; max-width: none; justify-content: flex-start; }",
        "  #webizen-explorer-bar button { min-height: 28px; padding: 4px 9px; font-size: 11.5px; }",
        "}",
        "@media (max-width: 1600px) {",
        "  body > header { padding: 0 12px !important; gap: 8px !important; }",
        "  .brand { gap: 6px; }",
        "  .brand b { font-size: 22px; }",
        "  .brand span { font-size: 14px; }",
        "  .brand small { font-size: 7px; letter-spacing: 0.11em; }",
        "  body > header nav { gap: 4px !important; }",
        "  body > header nav a { padding: 4px 8px !important; font-size: 11.5px !important; }",
        "  body > header nav a.manifold-nav { padding: 4px 8px !important; font-size: 11.5px !important; }",
        "  .locale { padding: 3px 8px !important; font-size: 10px !important; }",
        "  #native-explore-dock { left: 10px; padding: 3px; gap: 2px; max-width: calc(100vw - 336px) !important; }",
        "  #native-explore-dock .native-pill { min-height: 28px; padding: 4px 6.5px; gap: 3px; font-size: 11px; }",
        "  #native-compass-scale { top: 94px !important; left: 50% !important; transform: translateX(-50%) !important; min-height: 30px; padding: 4px 10px; gap: 5px; font-size: 10.5px; max-width: min(340px, calc(100vw - 24px)) !important; }",
        "  #webizen-explorer-bar { right: 10px; padding: 3px; gap: 3px; max-width: none; justify-content: flex-start; }",
        "  #webizen-explorer-bar button { min-height: 28px; padding: 4px 8px; font-size: 11.5px; }",
        "}",
        "@media (max-width: 1120px) {",
        "  body > header { padding: 0 10px !important; gap: 8px !important; }",
        "  .brand { gap: 6px; }",
        "  .brand b { font-size: 20px; }",
        "  .brand span { font-size: 13px; }",
        "  .brand small { font-size: 6.5px; letter-spacing: 0.10em; }",
        "  body > header nav { gap: 4px !important; flex: 1 1 auto; min-width: 0; overflow-x: auto; flex-wrap: nowrap; }",
        "  body > header nav a { font-size: 11px !important; padding: 4px 7px !important; }",
        "  body > header nav a.manifold-nav { font-size: 11px !important; padding: 4px 8px !important; }",
        "  .locale { padding: 3px 7px !important; font-size: 9.5px !important; }",
        "  #native-mode-bar { padding: 3px 5px !important; gap: 2px !important; max-width: calc(100vw - 20px) !important; overflow-x: auto; flex-wrap: nowrap; }",
        "  #native-mode-bar .native-pill, #native-mode-bar #native-play-toggle { min-height: 30px !important; padding: 4px 8px !important; font-size: 11px !important; gap: 4px !important; }",
        "  #native-mode-bar .dock-sep { margin: 0 1px !important; height: 16px !important; }",
        "}",
        "@media (min-width: 821px) and (max-width: 1180px) {",
        "  #native-explore-dock { left: 10px !important; top: 54px; padding: 3px; gap: 2px; max-width: calc(100vw - 336px) !important; overflow-x: auto; flex-wrap: nowrap; }",
        "  #native-explore-dock .native-pill { min-height: 27px; padding: 4px 6px; font-size: 10.5px; gap: 3px; }",
        "  #webizen-explorer-bar { right: 10px !important; top: 54px; padding: 3px; gap: 2px; max-width: min(316px, calc(100vw - 20px)) !important; justify-content: flex-start !important; overflow-x: auto; }",
        "  #webizen-explorer-bar button { min-height: 27px; padding: 4px 7px; font-size: 10.5px; }",
        "  #native-compass-scale { top: 94px !important; left: 50% !important; transform: translateX(-50%) !important; min-height: 30px; padding: 4px 10px; gap: 5px; font-size: 10.5px; max-width: min(320px, calc(100vw - 24px)) !important; }",
        "  #native-tour-drawer, #native-field-guide-drawer, #native-stats-drawer, #native-debug-drawer, #native-world-ui.native-panel, #webizen-explorer-drawer, #native-anatomy-drawer { top: 132px !important; max-height: calc(100dvh - 202px) !important; }",
        "  #star-taxi-hud, .star-taxi-hud { top: 134px !important; }",
        "}",
        "html[data-active-input=\"mouse\"] #native-touch-joystick, html[data-active-input=\"keyboard\"] #native-touch-joystick, html[data-active-input=\"mouse\"] #native-drive-touch, html[data-active-input=\"keyboard\"] #native-drive-touch { display: none !important; }",
        "@media (max-width: 960px) {",
        "  html[data-active-input=\"touch\"] button[data-key]::after { display: none !important; }",
        "}",
        "@media (max-width: 820px) {",
        "  #native-compass-scale { top: 128px !important; max-width: calc(100vw - 20px) !important; }",
        "  #native-hud-toast, #native-status-toast { max-width: calc(100vw - 24px) !important; }",
        "  #native-fly-controls { right: 12px !important; bottom: 62px !important; }",
        "  #native-world-status, html.drive-mode #native-world-status { left: 12px !important; right: 12px !important; bottom: 56px !important; transform: none !important; max-width: calc(100vw - 24px) !important; }",
        "  #native-anatomy-drawer { top: 88px !important; left: 10px !important; right: 10px !important; width: auto !important; max-height: calc(100dvh - 160px) !important; }",
        "  #native-dash-phone { top: 88px !important; left: 10px !important; right: 10px !important; width: auto !important; max-height: max(220px, min(65dvh, calc(100dvh - 160px))) !important; }",
        "}",
        "#star-taxi-hud, #native-tour-drawer, #native-field-guide, #native-field-guide-drawer, #native-world-guide, #native-world-ui, #native-explorer-drawer, #webizen-explorer-drawer, #native-inspect-dialog, #native-play-toolbox, #native-dash-phone, #native-stats-drawer, #native-debug-drawer, #native-anatomy-drawer, #native-atlas-drawer { scrollbar-width: thin; scrollbar-color: rgba(255,255,255,0.28) transparent; }",
        "#star-taxi-hud::-webkit-scrollbar, #native-tour-drawer::-webkit-scrollbar, #native-field-guide::-webkit-scrollbar, #native-field-guide-drawer::-webkit-scrollbar, #native-world-guide::-webkit-scrollbar, #native-world-ui::-webkit-scrollbar, #native-explorer-drawer::-webkit-scrollbar, #webizen-explorer-drawer::-webkit-scrollbar, #native-inspect-dialog::-webkit-scrollbar, #native-play-toolbox::-webkit-scrollbar, #native-dash-phone::-webkit-scrollbar, #native-stats-drawer::-webkit-scrollbar, #native-debug-drawer::-webkit-scrollbar, #native-anatomy-drawer::-webkit-scrollbar, #native-atlas-drawer::-webkit-scrollbar { width: 5px; height: 5px; }",
        "#star-taxi-hud::-webkit-scrollbar-track, #native-tour-drawer::-webkit-scrollbar-track, #native-field-guide::-webkit-scrollbar-track, #native-field-guide-drawer::-webkit-scrollbar-track, #native-world-guide::-webkit-scrollbar-track, #native-world-ui::-webkit-scrollbar-track, #native-explorer-drawer::-webkit-scrollbar-track, #webizen-explorer-drawer::-webkit-scrollbar-track, #native-inspect-dialog::-webkit-scrollbar-track, #native-play-toolbox::-webkit-scrollbar-track, #native-dash-phone::-webkit-scrollbar-track, #native-stats-drawer::-webkit-scrollbar-track, #native-debug-drawer::-webkit-scrollbar-track, #native-anatomy-drawer::-webkit-scrollbar-track, #native-atlas-drawer::-webkit-scrollbar-track { background: transparent; }",
        "#star-taxi-hud::-webkit-scrollbar-thumb, #native-tour-drawer::-webkit-scrollbar-thumb, #native-field-guide::-webkit-scrollbar-thumb, #native-field-guide-drawer::-webkit-scrollbar-thumb, #native-world-guide::-webkit-scrollbar-thumb, #native-world-ui::-webkit-scrollbar-thumb, #native-explorer-drawer::-webkit-scrollbar-thumb, #webizen-explorer-drawer::-webkit-scrollbar-thumb, #native-inspect-dialog::-webkit-scrollbar-thumb, #native-play-toolbox::-webkit-scrollbar-thumb, #native-dash-phone::-webkit-scrollbar-thumb, #native-stats-drawer::-webkit-scrollbar-thumb, #native-debug-drawer::-webkit-scrollbar-thumb, #native-anatomy-drawer::-webkit-scrollbar-thumb, #native-atlas-drawer::-webkit-scrollbar-thumb { background: rgba(255,255,255,0.28); border-radius: 999px; }",
        "#star-taxi-hud::-webkit-scrollbar-thumb:hover, #native-tour-drawer::-webkit-scrollbar-thumb:hover, #native-field-guide::-webkit-scrollbar-thumb:hover, #native-field-guide-drawer::-webkit-scrollbar-thumb:hover, #native-world-guide::-webkit-scrollbar-thumb:hover, #native-world-ui::-webkit-scrollbar-thumb:hover, #native-explorer-drawer::-webkit-scrollbar-thumb:hover, #webizen-explorer-drawer::-webkit-scrollbar-thumb:hover, #native-inspect-dialog::-webkit-scrollbar-thumb:hover, #native-play-toolbox::-webkit-scrollbar-thumb:hover, #native-dash-phone::-webkit-scrollbar-thumb:hover, #native-stats-drawer::-webkit-scrollbar-thumb:hover, #native-debug-drawer::-webkit-scrollbar-thumb:hover, #native-anatomy-drawer::-webkit-scrollbar-thumb:hover, #native-atlas-drawer::-webkit-scrollbar-thumb:hover { background: rgba(255,255,255,0.44); }",
    );
    let d = doc();
    if let Some(existing) = d.get_element_by_id(STYLE_ID) {
        existing.set_text_content(Some(CSS));
        return Ok(());
    }
    let style = d.create_element("style")?;
    style.set_id(STYLE_ID);
    style.set_text_content(Some(CSS));
    if let Some(head) = d.query_selector("head").ok().flatten() {
        head.append_child(&style)?;
    } else if let Some(root) = d.document_element() {
        root.append_child(&style)?;
    }
    Ok(())
}
