//! Spatio-temporal navigator bar, sliders, event pins, and animated brass chronometer.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::data::{resolve_temporal_events, TemporalEventEntry, TimeScale};
use super::story_loader::install_story_drawer_async;
use std::cell::RefCell;
use std::rc::Rc;

pub(super) fn install_history_responsive_styles() {
    const STYLE_ID: &str = "history-dossier-responsive-style";
    const CSS: &str = concat!(
        "#history-epoch-bar { position: fixed; left: 16px; right: 176px; bottom: 122px; z-index: 26; max-height: calc(100dvh - 140px); }",
        "#history-story-drawer { position: fixed; top: 92px; left: 16px; max-height: calc(100dvh - 304px); width: min(460px, calc(100vw - 32px)); z-index: 30; }",
        "@media (min-width: 1080px) { body:has(#history-story-drawer:not([hidden])) #history-epoch-bar { left: 492px !important; right: 20px !important; transform: none !important; width: auto !important; max-width: calc(100vw - 512px) !important; } }",
        "@media (min-width: 821px) and (max-width: 1079px) { #history-story-drawer { max-height: calc(100dvh - 300px) !important; } }",
        "@media (max-width: 820px) {",
        "  #history-epoch-bar { left: 12px !important; right: 12px !important; bottom: 68px !important; max-width: calc(100vw - 24px) !important; max-height: min(36dvh, calc(100dvh - 128px)) !important; overflow-y: auto !important; padding: 6px 9px !important; }",
        "  #history-story-drawer { top: 86px !important; left: 12px !important; right: 12px !important; bottom: auto !important; width: auto !important; max-width: calc(100vw - 24px) !important; max-height: max(220px, min(60dvh, calc(100dvh - 172px))) !important; }",
        "}",
    );
    let d = doc();
    if d.get_element_by_id(STYLE_ID).is_some() {
        return;
    }
    if let Ok(style) = d.create_element("style") {
        style.set_id(STYLE_ID);
        style.set_text_content(Some(CSS));
        if let Some(head) = d.query_selector("head").ok().flatten() {
            let _ = head.append_child(&style);
        } else if let Some(root) = d.document_element() {
            let _ = root.append_child(&style);
        }
    }
}

pub(super) fn fly_camera_to(state: &Shared, target: [f32; 3], yaw: f32, pitch: f32, zoom: f32) {
    if let Ok(mut w_ref) = state.try_borrow_mut() {
        let w = &mut *w_ref;
        w.camera.target = target;
        w.camera.yaw = yaw;
        w.camera.pitch = pitch;
        w.camera.zoom = zoom;
        w.goal = w.camera.clone();
        let _ = super::super::set_camera(w);
    }
}

pub(super) fn apply_time_band_to_world(state: &Shared, scale: TimeScale, v0: i64, v1: i64) {
    let (a, b) = if v0 <= v1 { (v0, v1) } else { (v1, v0) };
    let year_band = match scale {
        TimeScale::Hours | TimeScale::Days | TimeScale::Months => {
            super::super::instances::historical_epoch_band().unwrap_or((1834, 1834))
        }
        TimeScale::Years => (a, b),
        TimeScale::Decades => (a, b + 9),
        TimeScale::Centuries => (a, b + 99),
    };
    super::super::instances::set_historical_epoch_band(Some(year_band));
    let epoch_id = year_band.1.to_string();
    super::super::plenum_world::set_live_plenum_epoch(&epoch_id);
    super::super::hmc_physics::reset_live_epoch_fractures();
    super::super::instances::invalidate_fast_pack_cache();
    if let Ok(mut w_ref) = state.try_borrow_mut() {
        let w = &mut *w_ref;
        w.receipt["plenum_epoch"] = serde_json::json!({
            "band_start_year": year_band.0,
            "band_end_year": year_band.1,
            "active_epoch_id": epoch_id,
        });
        let _ = super::super::instances::bind(&mut w.portal, &w.scene, &w.upload, None);
        // Apply diurnal / seasonal lighting when scrubbing Hours or Months
        match scale {
            TimeScale::Hours => {
                let mid_h = (a + b) as f32 * 0.5;
                let elev = ((mid_h - 6.0) / 12.0 * std::f32::consts::PI)
                    .sin()
                    .clamp(0.08, 0.92);
                let az = ((mid_h - 12.0) / 12.0) * 1.1;
                w.portal.set_lighting(
                    az.sin() * 0.6,
                    elev,
                    az.cos() * 0.5,
                    1.4 + elev * 1.1,
                    0.25 + (1.0 - elev) * 0.25,
                );
            }
            TimeScale::Months => {
                let mid_m = (a + b) as f32 * 0.5;
                // Southern hemisphere: Jan=high sun, Jun/Jul=low winter sun
                let winter = ((mid_m - 1.0) / 12.0 * std::f32::consts::TAU).cos(); // +1 summer, -1 winter
                let elev = 0.48 + 0.24 * winter;
                w.portal.set_lighting(
                    -0.46,
                    elev,
                    0.44,
                    1.85 + 0.35 * winter,
                    0.30 - 0.05 * winter,
                );
            }
            _ => {}
        }
    }
    let band_txt = format!(
        "Time-Band [{}]: {} → {} (3D world filtered to {}–{})",
        scale.label(),
        scale.format_val(a),
        scale.format_val(b),
        year_band.0,
        year_band.1
    );
    text("native-world-status", &band_txt);
    if let Some(el) = doc().get_element_by_id("st-band-readout") {
        el.set_text_content(Some(&format!(
            "{} → {}",
            scale.format_val(a),
            scale.format_val(b)
        )));
    }
    if let Some(badge) = doc().get_element_by_id("st-clock-badge") {
        let short = if a == b {
            scale.format_val(a)
        } else {
            format!("{}–{}", scale.format_val(a), scale.format_val(b))
        };
        badge.set_text_content(Some(&short));
    }
}

pub(super) fn focus_gis_route_on_terrain(
    state: &Shared,
    title: &str,
    gis_bounds: &str,
    year: i64,
    xyz: [f32; 3],
) {
    apply_time_band_to_world(state, TimeScale::Years, year, year);
    fly_camera_to(state, xyz, 0.62, 0.28, 34.0);
    if let Some(d) = doc().get_element_by_id("history-story-drawer") {
        let _ = d.set_attribute("hidden", "");
    }
    text(
        "native-world-status",
        &format!("Following 3D terrain route & GIS survey: {title} [{gis_bounds}] · Year {year}"),
    );
}

pub(super) fn populate_event_pins(
    row3: &web_sys::Element,
    state: &Shared,
    active_scale: &Rc<RefCell<TimeScale>>,
    events: &[TemporalEventEntry],
) -> Result<(), JsValue> {
    row3.set_inner_html("");
    let pin_style = "cursor:pointer;white-space:nowrap;border:1px solid rgba(104,216,192,0.32);border-radius:999px;padding:3px 7px;background:rgba(104,216,192,0.08);color:#c7f5eb;font:600 10.5px/1.1 system-ui,sans-serif;";
    for ev_pin in events {
        let pb = doc().create_element("button")?;
        pb.set_attribute("type", "button")?;
        pb.set_attribute("data-event-date", &ev_pin.date_label)?;
        pb.set_attribute("style", pin_style)?;
        pb.set_text_content(Some(&format!("{} · {}", ev_pin.date_label, ev_pin.title)));
        let s = state.clone();
        let sc_rc = active_scale.clone();
        let y0 = ev_pin.year_start;
        let y1 = ev_pin.year_end;
        let xyz = ev_pin.target_xyz;
        let yaw = ev_pin.yaw;
        let pitch = ev_pin.pitch;
        let zoom = ev_pin.zoom;
        let summary = ev_pin.summary.clone();
        event(pb.unchecked_ref(), "click", move |_| {
            *sc_rc.borrow_mut() = TimeScale::Years;
            for (id, val) in [("st-slider-start", y0), ("st-slider-end", y1)] {
                if let Some(el) = doc().get_element_by_id(id) {
                    let _ = el.set_attribute("min", "1827");
                    let _ = el.set_attribute("max", "1866");
                    let _ = el.set_attribute("step", "1");
                    if let Ok(inp) = el.dyn_into::<web_sys::HtmlInputElement>() {
                        inp.set_value(&val.to_string());
                    }
                }
            }
            apply_time_band_to_world(&s, TimeScale::Years, y0, y1);
            fly_camera_to(&s, xyz, yaw, pitch, zoom);
            text("native-world-status", &summary);
        })?;
        row3.append_child(&pb)?;
    }
    Ok(())
}

pub(in super::super) fn install_spatio_temporal_navigator(state: &Shared) -> Result<(), JsValue> {
    install_history_responsive_styles();
    let body = doc().body().ok_or_else(|| err("Document missing body"))?;
    let _ = body.set_attribute("data-historical-realm", "1");
    let nav = doc().create_element("section")?;
    nav.set_id("history-epoch-bar");
    nav.set_attribute("aria-label", "Multi-Scale Spatio-Temporal Navigator & Fire Ecology")?;
    nav.set_attribute(
        "style",
        "position:fixed;left:16px;right:176px;bottom:122px;max-height:calc(100dvh - 140px);z-index:26;display:flex;flex-direction:column;gap:5px;padding:7px 12px;border-radius:14px;background:rgba(11,19,23,0.90);border:1px solid rgba(212,184,116,0.38);backdrop-filter:blur(12px);font:600 11px/1.2 system-ui,sans-serif;color:#eef2ea;margin:0 auto;max-width:780px;",
    )?;

    let active_scale = Rc::new(RefCell::new(TimeScale::Years));

    // Row 1: Scale Selector + Dual-Handle Readout + Fire Ecology + Story Drawer Toggle
    let row1 = doc().create_element("div")?;
    row1.set_attribute(
        "style",
        "display:flex;flex-wrap:wrap;gap:4px;align-items:center;justify-content:space-between;",
    )?;

    let scales_wrap = doc().create_element("div")?;
    scales_wrap.set_attribute("style", "display:flex;gap:3px;align-items:center;")?;
    let scale_btn_style = "cursor:pointer;border:1px solid rgba(255,255,255,0.16);border-radius:999px;padding:3px 7px;background:rgba(255,255,255,0.06);color:#eef2ea;font:600 10.5px/1.1 system-ui,sans-serif;";

    // Row 2: Dual-End Range Sliders (Start T1 .. End T2)
    let row2 = doc().create_element("div")?;
    row2.set_attribute(
        "style",
        "display:flex;align-items:center;gap:8px;width:100%;",
    )?;
    let lbl_start = doc().create_element("span")?;
    lbl_start.set_attribute("style", "font-size:10.5px;color:#f3d285;white-space:nowrap;")?;
    lbl_start.set_text_content(Some("From:"));
    let slider_a = doc().create_element("input")?;
    slider_a.set_id("st-slider-start");
    slider_a.set_attribute("type", "range")?;
    slider_a.set_attribute("min", "1827")?;
    slider_a.set_attribute("max", "1866")?;
    slider_a.set_attribute("step", "1")?;
    slider_a.set_attribute("value", "1834")?;
    slider_a.set_attribute("aria-label", "Time-band start")?;
    slider_a.set_attribute("style", "flex:1;accent-color:#f3d285;cursor:pointer;")?;

    let readout = doc().create_element("span")?;
    readout.set_id("st-band-readout");
    readout.set_attribute(
        "style",
        "min-width:118px;text-align:center;padding:2px 8px;border-radius:999px;background:rgba(243,210,133,0.14);border:1px solid rgba(243,210,133,0.45);color:#f9e4a8;font:700 11px/1.2 ui-monospace,monospace;white-space:nowrap;",
    )?;
    readout.set_text_content(Some("1834 → 1834"));

    let lbl_end = doc().create_element("span")?;
    lbl_end.set_attribute("style", "font-size:10.5px;color:#f3d285;white-space:nowrap;")?;
    lbl_end.set_text_content(Some("To:"));
    let slider_b = doc().create_element("input")?;
    slider_b.set_id("st-slider-end");
    slider_b.set_attribute("type", "range")?;
    slider_b.set_attribute("min", "1827")?;
    slider_b.set_attribute("max", "1866")?;
    slider_b.set_attribute("step", "1")?;
    slider_b.set_attribute("value", "1834")?;
    slider_b.set_attribute("aria-label", "Time-band end")?;
    slider_b.set_attribute("style", "flex:1;accent-color:#68d8c0;cursor:pointer;")?;

    row2.append_child(&lbl_start)?;
    row2.append_child(&slider_a)?;
    row2.append_child(&readout)?;
    row2.append_child(&lbl_end)?;
    row2.append_child(&slider_b)?;

    // Wire dual sliders
    for sl_id in ["st-slider-start", "st-slider-end"] {
        let s = state.clone();
        let sc_rc = active_scale.clone();
        let el = if sl_id == "st-slider-start" {
            &slider_a
        } else {
            &slider_b
        };
        event(el.unchecked_ref(), "input", move |_| {
            let v0 = doc()
                .get_element_by_id("st-slider-start")
                .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
                .and_then(|i| i.value().parse::<i64>().ok())
                .unwrap_or(1834);
            let v1 = doc()
                .get_element_by_id("st-slider-end")
                .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
                .and_then(|i| i.value().parse::<i64>().ok())
                .unwrap_or(1834);
            apply_time_band_to_world(&s, *sc_rc.borrow(), v0, v1);
        })?;
    }

    // Wire scale buttons
    for sc in [
        TimeScale::Hours,
        TimeScale::Days,
        TimeScale::Months,
        TimeScale::Years,
        TimeScale::Decades,
        TimeScale::Centuries,
    ] {
        let btn = doc().create_element("button")?;
        btn.set_attribute("type", "button")?;
        btn.set_attribute("data-time-scale", sc.label())?;
        btn.set_attribute("style", scale_btn_style)?;
        btn.set_text_content(Some(sc.label()));
        let s = state.clone();
        let sc_rc = active_scale.clone();
        event(btn.unchecked_ref(), "click", move |_| {
            *sc_rc.borrow_mut() = sc;
            let (mn, mx, st, d0, d1) = sc.bounds();
            for (id, def) in [("st-slider-start", d0), ("st-slider-end", d1)] {
                if let Some(el) = doc().get_element_by_id(id) {
                    let _ = el.set_attribute("min", &mn.to_string());
                    let _ = el.set_attribute("max", &mx.to_string());
                    let _ = el.set_attribute("step", &st.to_string());
                    if let Ok(inp) = el.dyn_into::<web_sys::HtmlInputElement>() {
                        inp.set_value(&def.to_string());
                    }
                }
            }
            apply_time_band_to_world(&s, sc, d0, d1);
        })?;
        scales_wrap.append_child(&btn)?;
    }
    row1.append_child(&scales_wrap)?;

    // Fire-Ecology + Story/Maps + Minimize on right side of Row 1
    let right_wrap = doc().create_element("div")?;
    right_wrap.set_id("st-nav-right-wrap");
    right_wrap.set_attribute(
        "style",
        "display:flex;gap:4px;align-items:center;flex-wrap:wrap;",
    )?;
    for &(label, sun, ev, desc) in &[
        ("Unburnt Baseline", [-0.46f32, 0.62, 0.44, 2.05, 0.28], 0.25f32, "Unburnt Alpine-Monaro Woodland Simulation: modelled Eucalyptus pauciflora & pulvigera canopy under Snowy River alpine daylight."),
        ("Cool Burn", [-0.38f32, 0.42, 0.56, 1.85, 0.36], 0.05f32, "Indigenous Cultural Cool Burn (Circular Mosaic Lifecycle): [1] Low-intensity trickle ignition → [2] Wildlife escape corridor preserved → [3] Nutrient ash bed → [4] Fresh herb & tussock regrowth attracting kangaroos & wildlife."),
        ("Hot Bushfire", [-0.25f32, 0.22, 0.65, 2.65, 0.55], -0.35f32, "Hot Crown Bushfire: dense unburnt fuel load igniting Eucalyptus canopy under hot dry wind; wildlife flees valley slopes."),
    ] {
        let fb = doc().create_element("button")?;
        fb.set_attribute("type", "button")?;
        fb.set_attribute("style", scale_btn_style)?;
        fb.set_text_content(Some(label));
        let s = state.clone();
        let d_owned = desc.to_string();
        event(fb.unchecked_ref(), "click", move |_| {
            if let Ok(mut w) = s.try_borrow_mut() {
                w.portal.set_lighting(sun[0], sun[1], sun[2], sun[3], sun[4]);
                w.portal.set_exposure_compensation(ev);
            }
            text("native-world-status", &d_owned);
        })?;
        right_wrap.append_child(&fb)?;
    }
    // Minimize button on right side of Row 1
    let min_btn = doc().create_element("button")?;
    min_btn.set_id("st-nav-minimize");
    min_btn.set_attribute("type", "button")?;
    min_btn.set_attribute("title", "Minimize time navigator to animated clock")?;
    min_btn.set_attribute(
        "style",
        "cursor:pointer;border:1px solid rgba(243,210,133,0.45);border-radius:999px;padding:3px 8px;background:rgba(243,210,133,0.12);color:#f9e4a8;font:700 11px/1 system-ui,sans-serif;",
    )?;
    min_btn.set_text_content(Some("−"));
    event(min_btn.unchecked_ref(), "click", move |_| {
        if let Some(n) = doc().get_element_by_id("history-epoch-bar") {
            let _ = n.set_attribute("hidden", "");
        }
        if let Some(c) = doc().get_element_by_id("history-clock-minimized") {
            let _ = c.remove_attribute("hidden");
        }
    })?;
    right_wrap.append_child(&min_btn)?;
    row1.append_child(&right_wrap)?;

    // Row 3: Clickable Temporal Event Pins (Snap Time-Band + Fly to GIS Point)
    let row3 = doc().create_element("div")?;
    row3.set_id("st-event-pins-row");
    row3.set_attribute(
        "style",
        "display:flex;flex-wrap:wrap;gap:4px;align-items:center;justify-content:center;",
    )?;
    let events = resolve_temporal_events();
    populate_event_pins(&row3, state, &active_scale, &events)?;

    nav.append_child(&row1)?;
    nav.append_child(&row2)?;
    nav.append_child(&row3)?;
    body.append_child(&nav)?;

    // Pure-CSS 3D animated brass chronometer clock icon when minimized (zero JS)
    let style_el = doc().create_element("style")?;
    style_el.set_text_content(Some(
        "@keyframes stClockSpinSec{from{transform:rotate(0deg)}to{transform:rotate(360deg)}}\
         @keyframes stClockSpinMin{from{transform:rotate(30deg)}to{transform:rotate(390deg)}}\
         @keyframes stClockSpinHr{from{transform:rotate(210deg)}to{transform:rotate(570deg)}}\
         @keyframes stClockFloat{0%,100%{transform:perspective(260px) rotateX(10deg) rotateY(-8deg) translateY(0px)}50%{transform:perspective(260px) rotateX(4deg) rotateY(8deg) translateY(-2px)}}\
         #history-clock-minimized{position:fixed;left:16px;bottom:112px;z-index:28;display:flex;align-items:center;gap:9px;padding:6px 12px 6px 8px;border-radius:999px;background:linear-gradient(145deg,rgba(24,34,38,0.94),rgba(10,16,20,0.96));border:1px solid rgba(243,210,133,0.62);box-shadow:0 10px 28px rgba(0,0,0,0.55),inset 0 1px 1px rgba(255,238,186,0.28);color:#f9e4a8;cursor:pointer;font:700 11.5px/1.15 system-ui,sans-serif;}\
         #history-clock-minimized[hidden]{display:none !important;}\
         #history-epoch-bar[hidden]{display:none !important;}\
         body[data-historical-realm=\"1\"] #webizen-explorer-bar{display:none !important;}\
         body[data-historical-realm=\"1\"] #native-mode-drive{display:none !important;}\
         body[data-historical-realm=\"1\"] #native-world-status{bottom:58px !important;max-width:min(740px,88vw) !important;font-size:11px !important;line-height:1.28 !important;padding:6px 14px !important;max-height:56px !important;overflow-y:auto !important;}\
         #history-clock-minimized .st-clock-3d{width:34px;height:34px;display:block;animation:stClockFloat 5.5s ease-in-out infinite;filter:drop-shadow(0 4px 6px rgba(0,0,0,0.6));}\
         #history-clock-minimized .st-hand-sec{transform-origin:24px 24px;animation:stClockSpinSec 12s linear infinite;}\
         #history-clock-minimized .st-hand-min{transform-origin:24px 24px;animation:stClockSpinMin 60s linear infinite;}\
         #history-clock-minimized .st-hand-hr{transform-origin:24px 24px;animation:stClockSpinHr 360s linear infinite;}",
    ));
    body.append_child(&style_el)?;

    let clock_btn = doc().create_element("button")?;
    clock_btn.set_id("history-clock-minimized");
    clock_btn.set_attribute("type", "button")?;
    clock_btn.set_attribute("hidden", "")?;
    clock_btn.set_attribute("aria-label", "Expand spatio-temporal time navigator")?;
    clock_btn.set_inner_html(
        "<svg class=\"st-clock-3d\" viewBox=\"0 0 48 48\" xmlns=\"http://www.w3.org/2000/svg\" aria-hidden=\"true\">\
          <defs>\
            <radialGradient id=\"brassBezel\" cx=\"34%\" cy=\"28%\" r=\"70%\">\
              <stop offset=\"0%\" stop-color=\"#fff1c2\"/><stop offset=\"45%\" stop-color=\"#d6a84f\"/><stop offset=\"100%\" stop-color=\"#6a4a18\"/>\
            </radialGradient>\
            <radialGradient id=\"clockFace\" cx=\"40%\" cy=\"32%\" r=\"68%\">\
              <stop offset=\"0%\" stop-color=\"#27383f\"/><stop offset=\"100%\" stop-color=\"#0b1418\"/>\
            </radialGradient>\
          </defs>\
          <rect x=\"20\" y=\"1.5\" width=\"8\" height=\"4\" rx=\"1.5\" fill=\"url(#brassBezel)\"/>\
          <circle cx=\"24\" cy=\"24\" r=\"20.5\" fill=\"url(#brassBezel)\"/>\
          <circle cx=\"24\" cy=\"24\" r=\"16.8\" fill=\"url(#clockFace)\" stroke=\"#f3d285\" stroke-width=\"1\"/>\
          <g stroke=\"#f3d285\" stroke-width=\"1.2\" stroke-linecap=\"round\">\
            <line x1=\"24\" y1=\"9.5\" x2=\"24\" y2=\"12.2\"/><line x1=\"24\" y1=\"35.8\" x2=\"24\" y2=\"38.5\"/>\
            <line x1=\"9.5\" y1=\"24\" x2=\"12.2\" y2=\"24\"/><line x1=\"35.8\" y1=\"24\" x2=\"38.5\" y2=\"24\"/>\
          </g>\
          <line class=\"st-hand-hr\" x1=\"24\" y1=\"24\" x2=\"24\" y2=\"15.2\" stroke=\"#f9e4a8\" stroke-width=\"2.2\" stroke-linecap=\"round\"/>\
          <line class=\"st-hand-min\" x1=\"24\" y1=\"24\" x2=\"24\" y2=\"11.8\" stroke=\"#68d8c0\" stroke-width=\"1.6\" stroke-linecap=\"round\"/>\
          <line class=\"st-hand-sec\" x1=\"24\" y1=\"26.5\" x2=\"24\" y2=\"10.5\" stroke=\"#f48c42\" stroke-width=\"1\" stroke-linecap=\"round\"/>\
          <circle cx=\"24\" cy=\"24\" r=\"2.1\" fill=\"#f3d285\"/>\
          <ellipse cx=\"19\" cy=\"15\" rx=\"7\" ry=\"3.2\" transform=\"rotate(-25 19 15)\" fill=\"rgba(255,255,255,0.16)\"/>\
        </svg>\
        <span style=\"display:flex;flex-direction:column;align-items:flex-start;\">\
          <span style=\"font-size:9.5px;letter-spacing:0.6px;opacity:0.78;text-transform:uppercase;\">Time Navigator</span>\
          <span id=\"st-clock-badge\" style=\"font:700 12px/1.1 ui-monospace,monospace;color:#fff;\">1834</span>\
        </span>",
    );
    event(clock_btn.unchecked_ref(), "click", move |_| {
        if let Some(c) = doc().get_element_by_id("history-clock-minimized") {
            let _ = c.set_attribute("hidden", "");
        }
        if let Some(n) = doc().get_element_by_id("history-epoch-bar") {
            let _ = n.remove_attribute("hidden");
        }
    })?;
    body.append_child(&clock_btn)?;

    install_story_drawer_async(state.clone());
    Ok(())
}
