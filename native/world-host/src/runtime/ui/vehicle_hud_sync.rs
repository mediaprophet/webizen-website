//! Vehicle instrument cluster telemetry DOM synchronization helper.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::compass::{format_drive_camera_label, format_surface_traction};
use super::state::{read_js_bool, read_js_f64, read_js_string, HudUiState};

pub(super) fn sync_vehicle_cluster_telemetry(
    st: &mut HudUiState,
    veh: &JsValue,
    craft_flying: bool,
    pitch_rad: f32,
) {
    let (speed_text, speed_unit, speed_pct, stage_slug, stage_lbl, gear_text, traction_text, warp_on) =
        if craft_flying {
            let (stage, spd_mps, warp_engaged) = super::super::play::convertible_craft_hud_telemetry();
            let (s_txt, s_unit, pct) = if spd_mps >= 2_997_924.58 {
                let c_mult = spd_mps / 299_792_458.0;
                (
                    format!("{:.2}", c_mult),
                    "c",
                    ((c_mult / 3.0).clamp(0.08, 1.0) * 100.0).round() as u8,
                )
            } else if spd_mps >= 1_000.0 {
                let kms = spd_mps / 1_000.0;
                (
                    format!("{:.0}", kms),
                    "km/s",
                    ((kms.ln_1p() / 8.5).clamp(0.10, 1.0) * 100.0).round() as u8,
                )
            } else {
                let kmh = (spd_mps * 3.6).round();
                (
                    format!("{:.0}", kmh),
                    "km/h",
                    ((kmh / 900.0).clamp(0.05, 1.0) * 100.0).round() as u8,
                )
            };
            (
                s_txt,
                s_unit.to_string(),
                pct,
                stage.as_str().to_string(),
                stage.hud_label().to_uppercase(),
                stage.short_gear_badge().to_string(),
                stage.hud_label().to_string(),
                warp_engaged,
            )
        } else {
            let speed_kmh = read_js_f64(veh, "speed_kmh")
                .or_else(|| read_js_f64(veh, "speed_mps").map(|v| v * 3.6))
                .unwrap_or(0.0);
            let raw_surface = read_js_string(veh, "surface")
                .or_else(|| read_js_string(veh, "surface_traction"));
            let pct = ((speed_kmh.abs() / 130.0).clamp(0.0, 1.0) * 100.0).round() as u8;
            (
                format!("{:.0}", speed_kmh.abs().round()),
                "km/h".to_string(),
                pct,
                "ground-drive".to_string(),
                "ROAD DRIVE".to_string(),
                read_js_string(veh, "gear").unwrap_or_else(|| "P".to_string()),
                format_surface_traction(raw_surface.as_deref()).to_string(),
                false,
            )
        };

    if st.last_stage_slug != stage_slug || st.last_stage_label != stage_lbl {
        if let Some(badge) = doc().get_element_by_id("native-veh-stage-badge") {
            badge.set_text_content(Some(&stage_lbl));
            let _ = badge.set_attribute("data-stage", &stage_slug);
        }
        st.last_stage_slug = stage_slug;
        st.last_stage_label = stage_lbl;
    }

    if st.last_speed_pct != speed_pct {
        if let Some(fill) = doc().get_element_by_id("native-veh-speed-fill") {
            let _ = fill.set_attribute("style", &format!("width:{speed_pct}%"));
        }
        st.last_speed_pct = speed_pct;
    }

    if st.last_speed_text != speed_text {
        text("native-veh-speed", &speed_text);
        st.last_speed_text = speed_text;
    }
    if st.last_speed_unit_text != speed_unit {
        text("native-veh-speed-unit", &speed_unit);
        st.last_speed_unit_text = speed_unit;
    }

    if st.last_gear_text != gear_text {
        text("native-veh-gear", &gear_text);
        st.last_gear_text = gear_text;
    }

    let pitch_deg = if craft_flying {
        -(pitch_rad as f64).to_degrees()
    } else {
        read_js_f64(veh, "pitch_deg").unwrap_or(0.0)
    };
    let pitch_text = format!("{pitch_deg:+.1}°");
    if st.last_pitch_text != pitch_text {
        text("native-veh-pitch", &pitch_text);
        st.last_pitch_text = pitch_text;
    }

    let roll_deg = read_js_f64(veh, "roll_deg").unwrap_or(0.0);
    let roll_text = format!("{roll_deg:+.1}°");
    if st.last_roll_text != roll_text {
        text("native-veh-roll", &roll_text);
        st.last_roll_text = roll_text;
    }

    if st.last_traction_text != traction_text {
        if let Some(el) = doc().get_element_by_id("native-veh-traction") {
            el.set_text_content(Some(&traction_text));
            let _ = el.set_attribute("data-surface", &traction_text);
        }
        st.last_traction_text = traction_text;
    }

    if st.last_craft_flight != Some(craft_flying) {
        if let Some(cluster) = doc().get_element_by_id("native-vehicle-cluster") {
            let _ = cluster.set_attribute("data-flying", if craft_flying { "true" } else { "false" });
        }
        if let Some(btn) = doc().get_element_by_id("native-veh-mib") {
            btn.set_text_content(Some(if craft_flying {
                "Road Mode"
            } else {
                "Aero-Flight"
            }));
            let _ = btn.set_attribute("aria-pressed", if craft_flying { "true" } else { "false" });
        }
        st.last_craft_flight = Some(craft_flying);
    }

    if st.last_warp_engaged != Some(warp_on) {
        if let Some(btn) = doc().get_element_by_id("native-veh-warp") {
            btn.set_text_content(Some(if warp_on {
                "Warp: ON"
            } else {
                "Warp"
            }));
            let _ = btn.set_attribute("aria-pressed", if warp_on { "true" } else { "false" });
        }
        st.last_warp_engaged = Some(warp_on);
    }

    let hitched = read_js_bool(veh, "hitch_attached")
        .or_else(|| read_js_bool(veh, "hitched"))
        .unwrap_or(false);
    if st.last_hitch_attached != Some(hitched) {
        if let Some(btn) = doc().get_element_by_id("native-veh-hitch") {
            btn.set_text_content(Some(if hitched { "Unhitch" } else { "Hitch" }));
            let _ = btn.set_attribute("aria-pressed", if hitched { "true" } else { "false" });
        }
        st.last_hitch_attached = Some(hitched);
    }

    let lights = read_js_bool(veh, "headlights")
        .or_else(|| read_js_bool(veh, "headlights_on"))
        .unwrap_or(false);
    if st.last_lights_on != Some(lights) {
        if let Some(btn) = doc().get_element_by_id("native-veh-lights") {
            btn.set_text_content(Some(if lights {
                "Lights: On"
            } else {
                "Lights"
            }));
            let _ = btn.set_attribute("aria-pressed", if lights { "true" } else { "false" });
        }
        st.last_lights_on = Some(lights);
    }

    let raw_cam = read_js_string(veh, "camera_mode")
        .or_else(|| read_js_string(veh, "drive_camera"));
    let cam_text = format_drive_camera_label(raw_cam.as_deref()).to_string();
    if st.last_cam_text != cam_text {
        text("native-veh-cam", &cam_text);
        st.last_cam_text = cam_text;
    }
}
