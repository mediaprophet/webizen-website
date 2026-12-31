//! Technical statistics drawer (`#native-stats-drawer`) and live telemetry sync.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::drawers::set_active_top_drawer;
use super::state::{
    button, is_driving_now, read_js_bool, read_js_f64, read_js_prop, read_js_string, read_js_u64,
    read_js_usize, read_window_global, HUD_UI,
};

fn add_stat_row(
    parent: &Element,
    label: &str,
    value_id: &str,
    initial: &str,
) -> Result<Element, JsValue> {
    let row = doc().create_element("div")?;
    row.set_class_name("stats-row");
    let dt = doc().create_element("span")?;
    dt.set_class_name("stats-k");
    dt.set_text_content(Some(label));
    let dd = doc().create_element("span")?;
    dd.set_id(value_id);
    dd.set_class_name("stats-v");
    dd.set_text_content(Some(initial));
    row.append_child(&dt)?;
    row.append_child(&dd)?;
    parent.append_child(&row)?;
    Ok(dd)
}

fn add_stat_bar(
    parent: &Element,
    label: &str,
    value_id: &str,
    bar_id: &str,
    initial: &str,
) -> Result<(), JsValue> {
    let wrap = doc().create_element("div")?;
    wrap.set_class_name("stats-bar-wrap");
    let head = doc().create_element("div")?;
    head.set_class_name("stats-row");
    let dt = doc().create_element("span")?;
    dt.set_class_name("stats-k");
    dt.set_text_content(Some(label));
    let dd = doc().create_element("span")?;
    dd.set_id(value_id);
    dd.set_class_name("stats-v");
    dd.set_text_content(Some(initial));
    head.append_child(&dt)?;
    head.append_child(&dd)?;
    let track = doc().create_element("div")?;
    track.set_class_name("stats-bar-track");
    let fill = doc().create_element("div")?;
    fill.set_id(bar_id);
    fill.set_class_name("stats-bar-fill");
    fill.set_attribute("style", "width:0%")?;
    track.append_child(&fill)?;
    wrap.append_child(&head)?;
    wrap.append_child(&track)?;
    parent.append_child(&wrap)?;
    Ok(())
}

pub(super) fn install_stats_drawer() -> Result<(), JsValue> {
    let drawer = element("native-stats-drawer", "aside")?;
    drawer.set_attribute("role", "region")?;
    drawer.set_attribute("aria-label", "Technical Statistics Panel")?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_text_content(None);

    let head = doc().create_element("div")?;
    head.set_class_name("hud-drawer-head");
    let title_wrap = doc().create_element("div")?;
    let h2 = doc().create_element("h2")?;
    h2.set_text_content(Some("Technical Statistics"));
    let sub = doc().create_element("span")?;
    sub.set_id("native-stat-fps-badge");
    sub.set_class_name("stats-fps-badge");
    sub.set_text_content(Some("-- FPS"));
    title_wrap.append_child(&h2)?;
    title_wrap.append_child(&sub)?;
    head.append_child(&title_wrap)?;

    let close_btn = button(&head, "Close")?;
    close_btn.set_id("native-stats-close");
    close_btn.set_class_name("native-pill hud-drawer-close");
    close_btn.set_attribute("aria-label", "Close technical statistics panel (Escape or F3)")?;
    event(close_btn.unchecked_ref(), "click", move |_| {
        set_active_top_drawer(None, true);
    })?;
    drawer.append_child(&head)?;

    let body = doc().create_element("div")?;
    body.set_class_name("stats-sections");

    // 1. Graphics & Timing
    let s1 = doc().create_element("section")?;
    s1.set_class_name("stats-section");
    let h_s1 = doc().create_element("h3")?;
    h_s1.set_text_content(Some("1. Graphics & Timing"));
    s1.append_child(&h_s1)?;
    add_stat_row(&s1, "Backend", "native-stat-backend", "--")?;
    add_stat_row(&s1, "Device Tier", "native-stat-tier", "--")?;
    add_stat_row(&s1, "Live FPS", "native-stat-fps", "--")?;
    add_stat_row(&s1, "Frame avg / p95", "native-stat-framems", "--")?;
    add_stat_row(&s1, "Dropped (>33.3ms)", "native-stat-dropped", "0")?;
    add_stat_row(&s1, "DPR / Canvas", "native-stat-resolution", "--")?;
    body.append_child(&s1)?;

    // 2. Streaming & Residency (Add / Unload)
    let s2 = doc().create_element("section")?;
    s2.set_class_name("stats-section");
    let h_s2 = doc().create_element("h3")?;
    h_s2.set_text_content(Some("2. Streaming & Residency"));
    s2.append_child(&h_s2)?;
    add_stat_row(&s2, "Phase", "native-stat-phase", "first-paint")?;
    add_stat_row(&s2, "Resident Assets", "native-stat-resident", "--")?;
    add_stat_row(&s2, "Streamed In / Evicted", "native-stat-io", "+0 / -0")?;
    add_stat_bar(&s2, "Triangles", "native-stat-tris", "native-stat-tris-bar", "--")?;
    add_stat_bar(&s2, "GPU Memory", "native-stat-gpu", "native-stat-gpu-bar", "--")?;
    add_stat_row(&s2, "Web Worker", "native-stat-worker", "idle")?;
    add_stat_row(&s2, "3×3 Tile / Zone", "native-stat-tile", "(0, 0) · Forest Campsite")?;
    body.append_child(&s2)?;

    // 3. Biosphere & Simulation
    let s3 = doc().create_element("section")?;
    s3.set_class_name("stats-section");
    let h_s3 = doc().create_element("h3")?;
    h_s3.set_text_content(Some("3. Biosphere & Simulation"));
    s3.append_child(&h_s3)?;
    add_stat_row(&s3, "Streamed Species", "native-stat-species", "0 / 17")?;
    add_stat_row(&s3, "Placements", "native-stat-placements", "317")?;
    add_stat_row(&s3, "Rhizosphere X-Ray", "native-stat-rhizo", "Off")?;
    add_stat_row(&s3, "Anatomy X-Ray", "native-stat-anatomy", "Off")?;
    add_stat_row(&s3, "Movement Mode", "native-stat-mode", "Observe")?;
    add_stat_row(&s3, "Vehicle", "native-stat-vehicle", "Parked")?;
    add_stat_row(&s3, "OCS Frame / Origin Err", "native-stat-ocs", "Local ENU · 0.00 m")?;
    body.append_child(&s3)?;

    // 4. Admission & Health
    let s4 = doc().create_element("section")?;
    s4.set_class_name("stats-section");
    let h_s4 = doc().create_element("h3")?;
    h_s4.set_text_content(Some("4. Admission & Health"));
    s4.append_child(&h_s4)?;
    add_stat_row(&s4, "Last Stream Note", "native-stat-note", "Ready")?;
    add_stat_row(&s4, "Refused Count", "native-stat-refused", "0")?;
    let err_el = add_stat_row(&s4, "Health / Error", "native-stat-error", "OK")?;
    err_el.set_attribute("data-health", "ok")?;
    body.append_child(&s4)?;

    drawer.append_child(&body)?;
    Ok(())
}

pub(super) fn format_tier_label(raw: Option<&str>) -> String {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("tier-a") | Some("tiera") | Some("a") => "TierA".to_string(),
        Some("tier-b") | Some("tierb") | Some("b") => "TierB".to_string(),
        Some("tier-c") | Some("tierc") | Some("c") => "TierC".to_string(),
        Some(other) if !other.is_empty() => other.to_string(),
        _ => "TierB".to_string(),
    }
}

pub(super) fn format_backend_label(raw: Option<&str>) -> String {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("webgpu") => "WebGPU".to_string(),
        Some("webgl2") => "WebGL2".to_string(),
        Some(other) if !other.is_empty() => other.to_string(),
        _ => "Pending".to_string(),
    }
}

fn set_bar_percent(bar_id: &str, used: f64, budget: f64) {
    let pct = if budget > 0.0 && used.is_finite() {
        ((used / budget) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    if let Some(el) = doc().get_element_by_id(bar_id) {
        let _ = el.set_attribute("style", &format!("width:{pct:.1}%"));
        let tone = if pct >= 90.0 {
            "high"
        } else if pct >= 70.0 {
            "mid"
        } else {
            "ok"
        };
        let _ = el.set_attribute("data-level", tone);
    }
}

pub(super) fn sync_stats_drawer() {
    let init = read_window_global("__webizenNativeInit");
    let upload = read_window_global("__webizenNativeUpload");
    let frame = read_window_global("__webizenFrameStats");
    let ewm = read_window_global("__webizenEwmState");
    let stream = read_window_global("__webizenStreamStats");
    let veh = read_window_global("__webizenVehicleState");
    let note_global = read_window_global("__webizenCatchmentStreamNote");

    // 1. Graphics & Timing
    let backend = format_backend_label(
        read_js_string(&init, "selected_backend")
            .or_else(|| read_js_string(&init, "backend"))
            .as_deref(),
    );
    let tier = format_tier_label(
        read_js_string(&init, "device_tier")
            .or_else(|| read_js_string(&init, "tier"))
            .as_deref(),
    );
    let fps = read_js_f64(&frame, "fps");
    let avg_ms = read_js_f64(&frame, "avg_ms");
    let p95_ms = read_js_f64(&frame, "p95_ms");
    let dropped = read_js_u64(&frame, "dropped").unwrap_or(0);
    let total_frames = read_js_u64(&frame, "total_frames").unwrap_or(0);

    text("native-stat-backend", &backend);
    text("native-stat-tier", &tier);
    if let Some(f) = fps {
        text("native-stat-fps", &format!("{f:.1} fps ({total_frames} f)"));
        text("native-stat-fps-badge", &format!("{f:.0} FPS"));
    } else {
        text("native-stat-fps", "--");
        text("native-stat-fps-badge", "-- FPS");
    }
    match (avg_ms, p95_ms) {
        (Some(a), Some(p)) => text("native-stat-framems", &format!("{a:.1} / {p:.1} ms")),
        (Some(a), None) => text("native-stat-framems", &format!("{a:.1} ms")),
        _ => text("native-stat-framems", "--"),
    }
    text("native-stat-dropped", &format!("{dropped}"));

    let dpr = web_sys::window()
        .map(|w| w.device_pixel_ratio())
        .unwrap_or(1.0);
    let (cw, ch) = doc()
        .get_element_by_id("native-world")
        .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
        .map(|c| (c.width(), c.height()))
        .unwrap_or((0, 0));
    text("native-stat-resolution", &format!("{dpr:.2}× · {cw}×{ch}"));

    // 2. Streaming & Residency (Add / Unload)
    let phase = read_js_string(&stream, "phase")
        .or_else(|| read_js_string(&ewm, "phase"))
        .or_else(|| read_js_string(&ewm, "status"))
        .unwrap_or_else(|| "first-paint".to_string());
    let resident_assets = read_js_u64(&stream, "resident_assets")
        .or_else(|| read_js_u64(&stream, "resident_count"))
        .or_else(|| read_js_u64(&upload, "resident_assets"))
        .or_else(|| read_js_u64(&upload, "asset_count"))
        .or_else(|| read_js_u64(&ewm, "resident_count"))
        .unwrap_or(0);
    let streamed_in = read_js_u64(&stream, "streamed_in")
        .or_else(|| read_js_u64(&stream, "added_count"))
        .or_else(|| read_js_u64(&stream, "loaded_count"))
        .unwrap_or(0);
    let evicted = read_js_u64(&stream, "evicted")
        .or_else(|| read_js_u64(&stream, "evicted_count"))
        .or_else(|| read_js_u64(&stream, "unloaded_count"))
        .unwrap_or(0);

    let tier_budget = read_js_prop(&init, "tier_budget");
    let res_tris = read_js_u64(&stream, "resident_triangles")
        .or_else(|| read_js_u64(&stream, "triangles"))
        .or_else(|| read_js_u64(&upload, "resident_triangles"))
        .or_else(|| read_js_u64(&upload, "triangles"))
        .unwrap_or(0);
    let max_tris = read_js_u64(&stream, "triangle_budget")
        .or_else(|| read_js_u64(&stream, "max_resident_triangles"))
        .or_else(|| read_js_u64(&tier_budget, "max_resident_triangles"))
        .unwrap_or(320_000);

    let gpu_bytes = read_js_f64(&stream, "gpu_bytes")
        .or_else(|| read_js_f64(&stream, "resident_bytes"))
        .or_else(|| read_js_f64(&upload, "gpu_bytes"))
        .or_else(|| read_js_f64(&upload, "bytes"))
        .unwrap_or(0.0);
    let max_gpu_bytes = read_js_f64(&stream, "gpu_budget_bytes")
        .or_else(|| read_js_f64(&stream, "max_gpu_memory_bytes"))
        .or_else(|| read_js_f64(&tier_budget, "max_gpu_memory_bytes"))
        .unwrap_or(192.0 * 1024.0 * 1024.0);

    let worker_obj = read_js_prop(&stream, "worker");
    let worker_active = read_js_bool(&stream, "worker_active")
        .or_else(|| read_js_bool(&worker_obj, "active"))
        .unwrap_or(false);
    let worker_inflight = read_js_u64(&stream, "worker_inflight")
        .or_else(|| read_js_u64(&worker_obj, "inflight"))
        .unwrap_or(0);
    let worker_completed = read_js_u64(&stream, "worker_completed")
        .or_else(|| read_js_u64(&worker_obj, "completed"))
        .unwrap_or(0);

    let tile_x = read_js_f64(&stream, "tile_x")
        .or_else(|| read_js_f64(&ewm, "tile_x"))
        .map(|v| v.round() as i32)
        .unwrap_or(0);
    let tile_y = read_js_f64(&stream, "tile_y")
        .or_else(|| read_js_f64(&ewm, "tile_y"))
        .map(|v| v.round() as i32)
        .unwrap_or(0);
    let zone = HUD_UI.with(|h| {
        let z = h.borrow().last_zone_text.clone();
        if z.is_empty() {
            "Forest Campsite".to_string()
        } else {
            z
        }
    });

    text("native-stat-phase", &phase);
    text("native-stat-resident", &format!("{resident_assets}"));
    text("native-stat-io", &format!("+{streamed_in} / -{evicted}"));
    text(
        "native-stat-tris",
        &format!("{}k / {}k", res_tris / 1000, max_tris / 1000),
    );
    set_bar_percent("native-stat-tris-bar", res_tris as f64, max_tris as f64);
    text(
        "native-stat-gpu",
        &format!(
            "{:.1} / {:.0} MiB",
            gpu_bytes / (1024.0 * 1024.0),
            max_gpu_bytes / (1024.0 * 1024.0)
        ),
    );
    set_bar_percent("native-stat-gpu-bar", gpu_bytes, max_gpu_bytes);
    text(
        "native-stat-worker",
        &format!(
            "{} · {} in / {} done",
            if worker_active { "active" } else { "idle" },
            worker_inflight,
            worker_completed
        ),
    );
    text("native-stat-tile", &format!("({tile_x}, {tile_y}) · {zone}"));

    // 3. Biosphere & Simulation
    let loaded_species = super::super::instruments::species::species_count_loaded();
    let ewm_species = read_js_usize(&ewm, "species_count")
        .or_else(|| read_js_usize(&stream, "species_count"))
        .unwrap_or(0);
    let species_count = loaded_species.max(ewm_species);
    let placements = read_js_u64(&ewm, "placements")
        .or_else(|| read_js_u64(&stream, "placements"))
        .unwrap_or(317);
    let rhizo = super::super::locomotion::rhizosphere_xray_active();
    let anatomy = super::super::locomotion::anatomy_xray_active();
    let mode_label = if is_driving_now() {
        "Drive"
    } else {
        match super::super::locomotion::current_mode() {
            super::super::locomotion::MovementMode::ObserveOrbit => "Observe",
            super::super::locomotion::MovementMode::WalkExplore => "Walk",
            super::super::locomotion::MovementMode::DriveVehicle => "Drive",
            super::super::locomotion::MovementMode::FlyGlide => "Fly",
        }
    };
    let veh_summary = if is_driving_now() {
        let kmh = read_js_f64(&veh, "speed_kmh")
            .or_else(|| read_js_f64(&veh, "speed_mps").map(|v| v * 3.6))
            .unwrap_or(0.0);
        let gear = read_js_string(&veh, "gear").unwrap_or_else(|| "D".to_string());
        let pitch = read_js_f64(&veh, "pitch_deg").unwrap_or(0.0);
        let roll = read_js_f64(&veh, "roll_deg").unwrap_or(0.0);
        let hitched = read_js_bool(&veh, "hitch_attached")
            .or_else(|| read_js_bool(&veh, "hitched"))
            .unwrap_or(false);
        format!(
            "{:.0} km/h · {} · {:+.1}°/{:+.1}° · {}",
            kmh.abs(),
            gear,
            pitch,
            roll,
            if hitched { "Hitched" } else { "Solo" }
        )
    } else {
        "Parked (press F)".to_string()
    };
    let ocs_text = HUD_UI.with(|h| {
        let s = h.borrow().last_ocs_text.clone();
        if s.is_empty() {
            "Local ENU".to_string()
        } else {
            s
        }
    });
    let origin_err = read_js_f64(&ewm, "floating_origin_error_m")
        .or_else(|| read_js_f64(&stream, "floating_origin_error_m"))
        .unwrap_or(0.0);

    text("native-stat-species", &format!("{species_count} loaded"));
    text("native-stat-placements", &format!("{placements}"));
    text("native-stat-rhizo", if rhizo { "Active" } else { "Off" });
    text("native-stat-anatomy", if anatomy { "Active" } else { "Off" });
    text("native-stat-mode", mode_label);
    text("native-stat-vehicle", &veh_summary);
    text("native-stat-ocs", &format!("{ocs_text} · err {origin_err:.2} m"));

    // 4. Admission & Health
    let last_note = note_global
        .as_string()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| read_js_string(&stream, "last_note"))
        .or_else(|| read_js_string(&ewm, "last_note"))
        .unwrap_or_else(|| "Ready".to_string());
    let refused = read_js_u64(&stream, "refused_count")
        .or_else(|| read_js_u64(&stream, "refused"))
        .or_else(|| read_js_u64(&ewm, "refused_count"))
        .unwrap_or(0);
    let last_err = read_js_string(&stream, "last_error")
        .or_else(|| read_js_string(&ewm, "last_error"))
        .or_else(|| read_js_string(&init, "last_error"));

    text("native-stat-note", &last_note);
    text("native-stat-refused", &format!("{refused}"));
    if let Some(el) = doc().get_element_by_id("native-stat-error") {
        if let Some(msg) = last_err {
            el.set_text_content(Some(&msg));
            let _ = el.set_attribute("data-health", "error");
        } else if refused > 0 {
            el.set_text_content(Some(&format!("Warn ({refused} refused)")));
            let _ = el.set_attribute("data-health", "warn");
        } else {
            el.set_text_content(Some("OK"));
            let _ = el.set_attribute("data-health", "ok");
        }
    }
}
