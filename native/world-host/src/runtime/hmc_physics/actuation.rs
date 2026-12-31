// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Typed VibeScript zone & actuation evaluator backed by `crate::policy::evaluate`
//! and `serde_json` descriptors (zero fragile source string-scraping).

use crate::policy::evaluate;
use qualia_core_db::vibe_host::PoetSnapshot;
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::f64::consts::TAU;

/// Typed runtime actuation state evaluated from VibeScript or structured JSON descriptors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActuationState {
    pub modal_freq_hz: f64,
    pub active_clip: String,
    pub available_clips: Vec<String>,
    pub primary_actuation_rad: f64,
    pub secondary_actuation_rad: f64,
    pub structural_vibration_m: f64,
    pub surface_weathering_factor: f64,
    pub bus_power_active: bool,
    pub thermal_bus_active: bool,
    pub hydrogen_flow: bool,
    pub syn_diesel_out: bool,
    pub pathway: String,
    pub ground_y: f64,
    pub mount: String,
    pub collision_response: String,
}

impl Default for ActuationState {
    fn default() -> Self {
        Self {
            modal_freq_hz: 2.2,
            active_clip: "idle".to_string(),
            available_clips: vec!["idle".to_string()],
            primary_actuation_rad: 0.0,
            secondary_actuation_rad: 0.0,
            structural_vibration_m: 0.0,
            surface_weathering_factor: 0.0,
            bus_power_active: false,
            thermal_bus_active: false,
            hydrogen_flow: false,
            syn_diesel_out: false,
            pathway: String::new(),
            ground_y: 0.0,
            mount: "fixed".to_string(),
            collision_response: "static_stop".to_string(),
        }
    }
}

/// Evaluate a standard `module ...;` VibeScript file (`zone.vibe`, etc.) via `crate::policy::evaluate`.
pub fn evaluate_zone_vibe(
    host: &mut PoetSnapshot,
    source: &str,
    fn_name: &str,
    args: &[JsonValue],
) -> Result<JsonValue, String> {
    evaluate(host, source, fn_name, args)
}

fn actuation_from_json(val: &JsonValue, fallback_time_s: f64) -> Option<ActuationState> {
    let obj = val.as_object()?;
    let modal_freq_hz = obj
        .get("modal_freq_hz")
        .and_then(JsonValue::as_f64)
        .filter(|v| v.is_finite())
        .unwrap_or(2.2);
    let active_clip = obj
        .get("active_clip")
        .and_then(JsonValue::as_str)
        .unwrap_or("idle")
        .to_string();
    let available_clips = obj
        .get("available_clips")
        .and_then(JsonValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec![active_clip.clone()]);
    Some(ActuationState {
        modal_freq_hz,
        active_clip,
        available_clips,
        primary_actuation_rad: obj
            .get("primary_actuation_rad")
            .and_then(JsonValue::as_f64)
            .unwrap_or(0.0),
        secondary_actuation_rad: obj
            .get("secondary_actuation_rad")
            .and_then(JsonValue::as_f64)
            .unwrap_or(0.0),
        structural_vibration_m: obj
            .get("structural_vibration_m")
            .and_then(JsonValue::as_f64)
            .unwrap_or_else(|| 0.0028 * (TAU * modal_freq_hz * fallback_time_s).sin()),
        surface_weathering_factor: obj
            .get("surface_weathering_factor")
            .and_then(JsonValue::as_f64)
            .unwrap_or(0.0),
        bus_power_active: obj
            .get("bus_power_active")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        thermal_bus_active: obj
            .get("thermal_bus_active")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        hydrogen_flow: obj
            .get("hydrogen_flow")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        syn_diesel_out: obj
            .get("syn_diesel_out")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        pathway: obj
            .get("pathway")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_string(),
        ground_y: obj
            .get("ground_y")
            .and_then(JsonValue::as_f64)
            .unwrap_or(0.0),
        mount: obj
            .get("mount")
            .and_then(JsonValue::as_str)
            .unwrap_or("fixed")
            .to_string(),
        collision_response: obj
            .get("collision_response")
            .and_then(JsonValue::as_str)
            .unwrap_or("static_stop")
            .to_string(),
    })
}

/// Evaluate actuation state using typed VibeScript evaluation (`crate::policy::evaluate`)
/// or structured JSON descriptor deserialization (`ActuationState`).
/// When neither a module-headed VibeScript nor a valid JSON descriptor is provided, returns
/// safe typed defaults scaled by the sanitized actuation inputs (no regex or string-scraping).
pub fn evaluate_actuation_vibe(
    host: Option<&mut PoetSnapshot>,
    source: &str,
    actuation_0: f64,
    actuation_1: f64,
    wear_01: f64,
    power_soc_01: f64,
    time_s: f64,
) -> ActuationState {
    let a0 = if actuation_0.is_finite() {
        actuation_0.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let a1 = if actuation_1.is_finite() {
        actuation_1.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let wear = if wear_01.is_finite() {
        wear_01.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let soc = if power_soc_01.is_finite() {
        power_soc_01.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let t = if time_s.is_finite() { time_s } else { 0.0 };

    if let Some(h) = host {
        let trimmed = source.trim_start();
        if trimmed.starts_with("module ")
            || source
                .lines()
                .any(|l| l.trim_start().starts_with("module "))
        {
            let args = [
                JsonValue::from(a0),
                JsonValue::from(a1),
                JsonValue::from(wear),
                JsonValue::from(soc),
                JsonValue::from(t),
            ];
            if let Ok(val) = evaluate(h, source, "evaluate_actuation_state", &args) {
                if let Some(parsed) = actuation_from_json(&val, t) {
                    return parsed;
                }
            }
        }
    }

    if let Ok(val) = serde_json::from_str::<JsonValue>(source) {
        if let Some(mut parsed) = actuation_from_json(&val, t) {
            parsed.primary_actuation_rad = a0 * 0.85;
            parsed.secondary_actuation_rad = a1 * 0.45;
            parsed.surface_weathering_factor = wear;
            parsed.bus_power_active = soc > 0.05;
            return parsed;
        }
    }

    let modal_freq_hz = 2.2;
    ActuationState {
        modal_freq_hz,
        primary_actuation_rad: a0 * 0.85,
        secondary_actuation_rad: a1 * 0.45,
        structural_vibration_m: 0.0028 * (TAU * modal_freq_hz * t).sin(),
        surface_weathering_factor: wear,
        bus_power_active: soc > 0.05,
        ..ActuationState::default()
    }
}
